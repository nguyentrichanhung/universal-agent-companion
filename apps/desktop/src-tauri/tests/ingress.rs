mod common;

use common::TestDir;
use std::{
    env, fs,
    io::{self, BufRead, BufReader, Read, Write},
    net::Shutdown,
    os::unix::{fs::PermissionsExt, net::UnixStream},
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};
use u2ac_desktop::{
    ingress::{socket_path, spawn, spawn_with_control, ControlMsg, EventInbox, IngressStatus},
    runtime::Runtime,
};
use u2ac_event_protocol::{
    event::{AgentEvent, Provider},
    socket::MAX_LINE,
};

const WAIT: Duration = Duration::from_secs(12);
const RETRY_LIMIT: Duration = Duration::from_secs(6);
const PEER_LIMIT: Duration = Duration::from_secs(6); // Five seconds plus scheduler tolerance.
const POLL: Duration = Duration::from_millis(20);
const CONTROL: &[u8] =
    b"{\"control\":\"click_through\",\"value\":true}\n{\"control\":\"play_demo\"}\n";

// Process-local env and automatic cleanup of all ingress threads on exit.
fn isolated(name: &str, control: bool, body: impl FnOnce()) {
    if env::var("U2AC_T6_CASE").as_deref() == Ok(name) {
        body();
        return;
    }
    let dir = TestDir::new();
    let mut command = Command::new(env::current_exe().unwrap());
    command
        .args(["--exact", name])
        .stdout(Stdio::piped())
        .env("U2AC_T6_CASE", name)
        .env("U2AC_SOCKET", dir.path().join("ingress.sock"))
        .env_remove("U2AC_TEST_CONTROL");
    if control {
        command.env("U2AC_TEST_CONTROL", "1");
    }
    let mut child = command.spawn().unwrap();
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            let output = child.wait_with_output().unwrap();
            assert!(
                status.success(),
                "{}",
                String::from_utf8_lossy(&output.stdout)
            );
            return;
        }
        if Instant::now() >= until {
            let _ = child.kill();
            let _ = child.wait();
            panic!("ingress test child timed out: {name}");
        }
        thread::sleep(POLL);
    }
}

fn event() -> AgentEvent {
    serde_json::from_str(
        include_str!("../../../../fixtures/synthetic/lifecycle.jsonl")
            .lines()
            .next()
            .unwrap(),
    )
    .unwrap()
}

fn write_event(stream: &mut UnixStream) -> io::Result<()> {
    write_record(stream, &event())
}

fn write_record(stream: &mut UnixStream, event: &AgentEvent) -> io::Result<()> {
    writeln!(stream, "{}", serde_json::to_string(event).unwrap())
}

fn numbered_event(number: u64) -> AgentEvent {
    let mut event = event();
    event.session_id = format!("{number:016x}");
    event
}

fn connect() -> UnixStream {
    let stream = UnixStream::connect(socket_path()).unwrap();
    stream.set_write_timeout(Some(WAIT)).unwrap();
    stream.set_read_timeout(Some(POLL)).unwrap();
    stream
}

fn is_closed(stream: &mut UnixStream) -> bool {
    match stream.read(&mut [0]) {
        Ok(0) => true,
        Err(e) if e.kind() == io::ErrorKind::ConnectionReset => true,
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
            ) =>
        {
            false
        }
        other => panic!("unexpected socket read: {other:?}"),
    }
}

fn launch(path: PathBuf) -> (EventInbox, Receiver<IngressStatus>) {
    let events = EventInbox::default();
    let (status_tx, status) = mpsc::channel();
    spawn(path, events.clone(), status_tx);
    (events, status)
}

fn listening(status: &Receiver<IngressStatus>) {
    assert_eq!(status.recv_timeout(WAIT).unwrap(), IngressStatus::Listening);
}

fn receive(events: &EventInbox, count: usize) -> Vec<AgentEvent> {
    let mut received = Vec::new();
    let until = Instant::now() + WAIT;
    while received.len() < count {
        received.extend(events.drain().into_iter().map(|received| received.event));
        if received.len() < count {
            assert!(
                Instant::now() < until,
                "expected {count} events, got {}",
                received.len()
            );
            thread::sleep(POLL);
        }
    }
    received
}

fn expect_event(events: &EventInbox) {
    assert_eq!(receive(events, 1), [event()]);
}

#[test]
fn delivers_valid_event() {
    isolated("delivers_valid_event", false, || {
        let path = socket_path();
        let (events, status) = launch(path.clone());
        listening(&status);
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        write_event(&mut connect()).unwrap();
        expect_event(&events);
    });
}

#[test]
fn drops_invalid_and_oversized_lines() {
    isolated("drops_invalid_and_oversized_lines", false, || {
        let (events, status) = launch(socket_path());
        listening(&status);
        let mut peer = connect();
        let mut invalid = event();
        invalid.host_id = "remote".into();
        writeln!(
            peer,
            "not json\n{}",
            serde_json::to_string(&invalid).unwrap()
        )
        .unwrap();
        // Valid JSON padded beyond the cap, so parsing alone would accept it.
        peer.write_all(&vec![b' '; MAX_LINE]).unwrap();
        write_event(&mut peer).unwrap();
        let mut final_event = event();
        final_event.session_id = "0000000000000002".into();
        writeln!(peer, "{}", serde_json::to_string(&final_event).unwrap()).unwrap();
        assert_eq!(receive(&events, 1), [final_event]);
    });
}

#[test]
fn ingress_reports_error_and_retries() {
    isolated("ingress_reports_error_and_retries", false, || {
        let path = socket_path();
        let dir = path.parent().unwrap().to_path_buf();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        let start = Instant::now();
        let (_events, status) = launch(path);
        assert!(
            matches!(status.recv_timeout(WAIT).unwrap(), IngressStatus::Error(reason) if reason.contains("quyền"))
        );
        let repaired = Instant::now();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(
            status
                .recv_timeout(RETRY_LIMIT.saturating_sub(repaired.elapsed()))
                .unwrap(),
            IngressStatus::Listening
        );
        assert!(repaired.elapsed() <= RETRY_LIMIT);
        assert!(start.elapsed() >= Duration::from_secs(4));
    });
}

#[test]
fn ingress_bounds_connections() {
    isolated("ingress_bounds_connections", false, || {
        let (events, status) = launch(socket_path());
        listening(&status);
        let mut idle: Vec<_> = (0..16).map(|_| connect()).collect();
        let mut rejected = connect();
        let start = Instant::now();
        while !is_closed(&mut rejected) {
            assert!(
                start.elapsed() < Duration::from_secs(4),
                "extra peer was not promptly refused"
            );
        }
        for (n, peer) in idle.iter_mut().enumerate() {
            write_record(peer, &numbered_event(n as u64)).unwrap();
        }
        let mut received = receive(&events, 16);
        received.sort_by(|a, b| a.session_id.cmp(&b.session_id));
        assert_eq!(received, (0..16).map(numbered_event).collect::<Vec<_>>());
        drop(idle);
        let until = Instant::now() + WAIT;
        loop {
            let _ = write_event(&mut connect());
            if let Some(ev) = events.drain().into_iter().next() {
                assert_eq!(ev.event, event());
                break;
            }
            assert!(Instant::now() < until, "no event after idle peers closed");
            thread::sleep(POLL);
        }
    });
}

#[test]
fn ingress_bounds_slow_peer() {
    isolated("ingress_bounds_slow_peer", false, || {
        let (events, status) = launch(socket_path());
        listening(&status);
        let start = Instant::now();
        let mut slow = connect();
        slow.set_write_timeout(Some(POLL)).unwrap();
        slow.write_all(b"{").unwrap();
        write_event(&mut connect()).unwrap();
        expect_event(&events);
        while !is_closed(&mut slow) {
            assert!(
                start.elapsed() < PEER_LIMIT,
                "trickling peer did not hit total deadline"
            );
            match slow.write_all(b" ") {
                Ok(()) => (),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
                    ) =>
                {
                    break
                }
                Err(e) => panic!("unexpected trickle error: {e}"),
            }
        }
        assert!((Duration::from_secs(4)..=PEER_LIMIT).contains(&start.elapsed()));
    });
}

fn control_lines(enabled: bool) {
    let events = EventInbox::default();
    let (status_tx, status) = mpsc::channel();
    let (control_tx, controls) = mpsc::channel();
    spawn_with_control(socket_path(), events.clone(), status_tx, Some(control_tx));
    listening(&status);
    let mut peer = connect();
    peer.write_all(b"{\"control\":\"click_through\",\"value\":1}\n")
        .unwrap();
    peer.write_all(CONTROL).unwrap();
    write_event(&mut peer).unwrap();
    expect_event(&events);
    if enabled {
        assert_eq!(
            controls.try_recv().unwrap(),
            ControlMsg::ClickThrough { value: true }
        );
        assert_eq!(controls.try_recv().unwrap(), ControlMsg::PlayDemo);
    }
    assert!(matches!(
        controls.try_recv(),
        Err(TryRecvError::Empty | TryRecvError::Disconnected)
    ));
}

#[test]
fn control_lines_ignored_without_env() {
    isolated("control_lines_ignored_without_env", false, || {
        control_lines(false)
    });
}

#[test]
fn control_lines_delivered_when_enabled() {
    isolated("control_lines_delivered_when_enabled", true, || {
        control_lines(true)
    });
}

#[test]
fn ingress_drops_oldest_during_paused_consumer_burst() {
    isolated(
        "ingress_drops_oldest_during_paused_consumer_burst",
        false,
        || {
            let runtime = Runtime::new(0);
            let events = runtime.event_inbox();
            let (status_tx, status) = mpsc::channel();
            spawn(socket_path(), events.clone(), status_tx);
            listening(&status);
            let mut peer = connect();
            for n in 0..300 {
                write_record(&mut peer, &numbered_event(n)).unwrap();
            }
            // EOF from the server confirms that all complete lines were handled.
            peer.shutdown(Shutdown::Write).unwrap();
            let until = Instant::now() + WAIT;
            while !is_closed(&mut peer) {
                assert!(
                    Instant::now() < until,
                    "server did not finish reading the burst"
                );
            }
            assert_eq!(events.dropped(), 44);
            assert_eq!(
                events
                    .drain()
                    .into_iter()
                    .map(|received| received.event)
                    .collect::<Vec<_>>(),
                (44..300).map(numbered_event).collect::<Vec<_>>()
            );
            assert_eq!(events.dropped(), 44);
        },
    );
}

#[test]
fn replay_zero_delay_keeps_fixture_order() {
    isolated("replay_zero_delay_keeps_fixture_order", false, || {
        let fixture: Vec<_> = include_str!("../../../../fixtures/claude/headless-linux.jsonl")
            .lines()
            .collect();
        let expected: Vec<_> = fixture
            .iter()
            .map(|line| serde_json::from_str::<AgentEvent>(line).unwrap().event)
            .collect();
        let (events, status) = launch(socket_path());
        listening(&status);
        for _ in 0..3 {
            // Replay one connection per line with no sleeps. Wait for worker slots
            // only at the admission limit: this fixture is longer than 16 lines.
            for batch in fixture.chunks(16) {
                let mut peers: Vec<_> = batch
                    .iter()
                    .map(|line| {
                        let mut peer = connect();
                        writeln!(peer, "{line}").unwrap();
                        peer.shutdown(Shutdown::Write).unwrap();
                        peer
                    })
                    .collect();
                let until = Instant::now() + WAIT;
                for peer in &mut peers {
                    while !is_closed(peer) {
                        assert!(Instant::now() < until, "replay worker did not finish");
                    }
                }
            }
            let actual: Vec<_> = receive(&events, expected.len())
                .into_iter()
                .map(|event| event.event)
                .collect();
            assert_eq!(actual, expected);
        }
    });
}

#[test]
fn status_query_reports_provider_activity() {
    isolated("status_query_reports_provider_activity", false, || {
        let (events, status) = launch(socket_path());
        listening(&status);
        let mut codex = event();
        codex.provider = Provider::Codex;
        let mut sender = connect();
        write_record(&mut sender, &codex).unwrap();
        sender.shutdown(Shutdown::Write).unwrap();
        let until = Instant::now() + WAIT;
        // Confirm the first worker processed the event without draining the inbox.
        while !is_closed(&mut sender) {
            assert!(Instant::now() < until, "event worker did not finish");
        }

        let peer = connect();
        peer.set_read_timeout(Some(WAIT)).unwrap();
        let mut peer = BufReader::new(peer);
        for count in 1..=2 {
            peer.get_mut()
                .write_all(b"{\"query\":\"status\"}\n")
                .unwrap();
            let mut reply = String::new();
            assert!(peer.read_line(&mut reply).unwrap() > 0, "no status reply");
            let reply: serde_json::Value = serde_json::from_str(&reply).unwrap();
            let age = reply["providers"]["codex"]["last_event_ms_ago"]
                .as_u64()
                .unwrap();
            assert_eq!(
                reply,
                serde_json::json!({"providers": {
                    "claude": {"last_event_ms_ago": null, "events": 0},
                    "codex": {"last_event_ms_ago": age, "events": count}
                }})
            ); // Exact shape also rules out any event or session IDs.
            if count == 1 {
                // Only the exact query is recognized, and the worker keeps reading.
                peer.get_mut()
                    .write_all(b" {\"query\":\"status\"}\n")
                    .unwrap();
                write_record(peer.get_mut(), &codex).unwrap();
            }
        }
        assert_eq!(receive(&events, 2), [codex.clone(), codex]);
    });
}
