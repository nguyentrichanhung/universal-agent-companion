mod common;

use common::TestDir;
use std::{
    env, fs,
    io::{self, BufRead, BufReader, Read, Write},
    net::Shutdown,
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    path::PathBuf,
    process::{Command, Output, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};
use u2ac_companion_core::{Connection, Notice, NoticeKind, NoticeList, UiSnapshot, STALE_MS};
use u2ac_desktop::{
    ingress::{socket_path, spawn, spawn_with_control, ControlMsg, EventInbox, IngressStatus},
    runtime::Runtime,
};
use u2ac_event_protocol::{
    event::{AgentEvent, EventKind as E, Provider, ToolCategory},
    presentation::PresentationState as P,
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
    let _ = isolated_output(name, control, |_| {}, body);
}

fn isolated_output(
    name: &str,
    control: bool,
    configure: impl FnOnce(&mut Command),
    body: impl FnOnce(),
) -> Option<Output> {
    if env::var("U2AC_T6_CASE").as_deref() == Ok(name) {
        body();
        return None;
    }
    let dir = TestDir::new();
    let mut command = test_command(env::current_exe().unwrap(), &dir);
    command
        .args(["--exact", name, "--nocapture"])
        .stdout(fs::File::create(dir.path().join("stdout")).unwrap())
        .stderr(fs::File::create(dir.path().join("stderr")).unwrap());
    command.env("U2AC_T6_CASE", name);
    if control {
        command.env("U2AC_TEST_CONTROL", "1");
    }
    configure(&mut command);
    let mut child = command.spawn().unwrap();
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            let stdout = fs::read(dir.path().join("stdout")).unwrap();
            let stderr = fs::read(dir.path().join("stderr")).unwrap();
            assert!(
                status.success(),
                "{}\n{}",
                String::from_utf8_lossy(&stdout),
                String::from_utf8_lossy(&stderr),
            );
            return Some(Output {
                status,
                stdout,
                stderr,
            });
        }
        if Instant::now() >= until {
            let _ = child.kill();
            let _ = child.wait();
            panic!("ingress test child timed out: {name}");
        }
        thread::sleep(POLL);
    }
}

fn test_command(program: impl AsRef<std::ffi::OsStr>, dir: &TestDir) -> Command {
    let mut command = Command::new(program);
    command
        .env("HOME", dir.path())
        .env("XDG_CONFIG_HOME", dir.path().join("config"))
        .env("XDG_DATA_HOME", dir.path().join("data"))
        .env("XDG_CACHE_HOME", dir.path().join("cache"))
        .env("XDG_STATE_HOME", dir.path().join("state"))
        .env("XDG_RUNTIME_DIR", dir.path())
        .env("U2AC_SOCKET", dir.path().join("ingress.sock"))
        .env_remove("U2AC_TEST_CONTROL");
    command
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
            // Match u2ac-replay --delay-ms 0: one connection per line, no waits.
            let path = socket_path();
            for line in &fixture {
                writeln!(UnixStream::connect(&path).unwrap(), "{line}").unwrap();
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

fn send_batch(records: &[AgentEvent]) {
    let mut peer = connect();
    peer.set_read_timeout(Some(WAIT)).unwrap();
    for record in records {
        write_record(&mut peer, record).unwrap();
    }
    peer.shutdown(Shutdown::Write).unwrap();
    // A clean EOF means ingress has processed the complete batch before the tick.
    assert_eq!(peer.read(&mut [0]).unwrap(), 0);
}

fn runtime_on_socket() -> (Runtime, EventInbox, Receiver<IngressStatus>) {
    let mut runtime = Runtime::new(0);
    let inbox = runtime.event_inbox();
    let (tx, statuses) = mpsc::channel();
    spawn(socket_path(), inbox.clone(), tx);
    let status = statuses.recv_timeout(WAIT).unwrap();
    assert_eq!(status, IngressStatus::Listening);
    runtime.on_status(status);
    (runtime, inbox, statuses)
}

fn live_tick(runtime: &mut Runtime) -> UiSnapshot {
    runtime.tick(runtime.event_inbox().now_ms()).unwrap()
}

fn assert_waiting(runtime: &mut Runtime, sessions: u32, approvals: u32) {
    let snapshot = live_tick(runtime);
    assert_eq!(snapshot.state, P::Waiting);
    assert_eq!(snapshot.active_sessions, sessions);
    assert_eq!(snapshot.pending_approvals, approvals);
}

fn session_event(session: u64, id: u64, kind: E) -> AgentEvent {
    // Each Claude/Codex pair deliberately shares a wire session ID.
    let mut e = numbered_event(session / 2);
    e.schema_version = "1.1".into();
    e.event_id = format!("00000000-0000-4000-8000-{id:012x}");
    e.event = kind;
    e.provider = if session.is_multiple_of(2) {
        Provider::Claude
    } else {
        Provider::Codex
    };
    e.turn_id = (e.provider == Provider::Codex).then(|| "000000000000000a".into());
    e.session_label = Some(match session {
        0 | 2 => "claude-shared".into(),
        1 | 3 => "codex-shared".into(),
        _ => format!("project-{session}"),
    });
    e
}

fn notice(provider: Provider, label: &str, ordinal: u32, kind: NoticeKind) -> Notice {
    Notice {
        provider,
        label: Some(label.into()),
        ordinal,
        kind,
    }
}

#[test]
fn twelve_sessions_two_providers_over_socket() {
    isolated("twelve_sessions_two_providers_over_socket", false, || {
        let (mut runtime, inbox, _statuses) = runtime_on_socket();

        let mut records: Vec<_> = (0..12)
            .map(|n| session_event(n, n, E::TurnStarted))
            .collect();
        let mut late_end = session_event(3, 12, E::TurnCompleted);
        late_end.turn_id = Some("0000000000000009".into());
        records.push(late_end);
        let tool_event = |session, id, kind, tool, category| {
            let mut e = session_event(session, id, kind);
            e.tool_call_id = Some(format!("{tool:016x}"));
            e.payload.tool_category = Some(category);
            e
        };
        let claude_shell = tool_event(0, 14, E::ToolStarted, 2, ToolCategory::Shell);
        records.extend([
            tool_event(0, 13, E::ToolStarted, 1, ToolCategory::Read),
            claude_shell.clone(),
            tool_event(1, 15, E::ToolStarted, 2, ToolCategory::Shell),
        ]);
        send_batch(&records);
        let working = live_tick(&mut runtime);
        assert_eq!((working.state, working.active_sessions), (P::Terminal, 12));
        assert_eq!(runtime.notices(inbox.now_ms()), Some(NoticeList::empty()));

        // Completing Codex's shell must not clear Claude's shell with the same tool ID.
        send_batch(&[tool_event(1, 16, E::ToolCompleted, 2, ToolCategory::Shell)]);
        let still_shell = live_tick(&mut runtime);
        assert_eq!(
            (
                still_shell.state,
                still_shell.tool_category,
                still_shell.active_sessions
            ),
            (P::Terminal, Some(ToolCategory::Shell), 12)
        );
        assert_eq!(
            still_shell.activity_seq,
            working.activity_seq.map(|n| n + 1)
        );
        // Replay the already-completed Claude tool start with its original event ID.
        send_batch(&[
            tool_event(0, 17, E::ToolCompleted, 2, ToolCategory::Shell),
            claude_shell,
        ]);
        let reading = live_tick(&mut runtime);
        assert_eq!((reading.state, reading.active_sessions), (P::Reading, 12));
        assert_eq!(runtime.notices(inbox.now_ms()), None);

        let approvals: Vec<_> = (0..4)
            .map(|n| tool_event(n, 18 + n, E::ApprovalRequested, 3, ToolCategory::Shell))
            .collect();
        send_batch(&approvals);
        assert_waiting(&mut runtime, 12, 4);
        let list = runtime.notices(inbox.now_ms()).unwrap();
        use NoticeKind::{Approval, Done};
        use Provider::{Claude, Codex};
        assert_eq!(list.items.len(), 3);
        assert_eq!(list.items[0], notice(Claude, "claude-shared", 1, Approval));
        // The two middle rows may tie on the ingress clock.
        assert!(list
            .items
            .contains(&notice(Claude, "claude-shared", 2, Approval)));
        assert!(list
            .items
            .contains(&notice(Codex, "codex-shared", 1, Approval)));
        assert_eq!(list.more, 1);

        // Removing just one approval reveals the fourth; look at all four identities.
        send_batch(&[tool_event(0, 22, E::ToolCompleted, 3, ToolCategory::Shell)]);
        assert_waiting(&mut runtime, 12, 3);
        let list = runtime.notices(inbox.now_ms()).unwrap();
        assert_eq!(list.items.len(), 3);
        for expected in [
            notice(Claude, "claude-shared", 2, Approval),
            notice(Codex, "codex-shared", 1, Approval),
            notice(Codex, "codex-shared", 2, Approval),
        ] {
            assert!(list.items.contains(&expected));
        }
        assert_eq!(list.more, 0);

        send_batch(&[session_event(3, 23, E::TurnCompleted)]);
        assert_waiting(&mut runtime, 11, 2);
        let list = runtime.notices(inbox.now_ms()).unwrap();
        assert_eq!(list.items.len(), 3);
        assert_eq!(list.items[2], notice(Codex, "codex-shared", 2, Done));
        assert!(list.items[..2].contains(&notice(Claude, "claude-shared", 2, Approval)));
        assert!(list.items[..2].contains(&notice(Codex, "codex-shared", 1, Approval)));
        assert_eq!(list.more, 0);
        // The late completion and duplicate both reached the reducer's inbox.
        let stats = inbox.provider_stats();
        assert_eq!(stats.claude.unwrap().0, 13);
        assert_eq!(stats.codex.unwrap().0, 12);
    });
}

#[test]
fn listener_restart_keeps_known_notices() {
    isolated("listener_restart_keeps_known_notices", false, || {
        let (mut runtime, inbox, statuses) = runtime_on_socket();
        let approval = session_event(0, 0, E::ApprovalRequested);
        send_batch(std::slice::from_ref(&approval));
        assert_eq!(live_tick(&mut runtime).state, P::Waiting);
        let saved = runtime.notices(inbox.now_ms()).unwrap();
        let expected = notice(Provider::Claude, "claude-shared", 1, NoticeKind::Approval);
        assert_eq!(saved.items, [expected]);
        assert_eq!(saved.more, 0);

        fs::remove_file(socket_path()).unwrap();
        let error = statuses
            .recv_timeout(RETRY_LIMIT)
            .expect("lost socket status");
        assert!(matches!(error, IngressStatus::Error(_)));
        runtime.on_status(error);
        let disconnected = live_tick(&mut runtime);
        assert_eq!(
            (disconnected.state, disconnected.connection),
            (P::Disconnected, Connection::Error)
        );
        assert_eq!(runtime.notices(inbox.now_ms()), Some(NoticeList::empty()));
        assert_eq!(runtime.current_notices(), NoticeList::empty());

        let status = statuses.recv_timeout(WAIT).expect("rebound socket status");
        assert_eq!(status, IngressStatus::Listening);
        runtime.on_status(status);
        let recovered = live_tick(&mut runtime);
        assert_eq!(
            (recovered.state, recovered.connection),
            (P::Waiting, Connection::Listening)
        );
        assert_eq!(runtime.notices(inbox.now_ms()), Some(saved.clone()));
        assert_eq!(runtime.current_notices(), saved);

        // Replay on the original path: the new endpoint must actually accept events.
        send_batch(&[approval]);
        assert_eq!(inbox.provider_stats().claude.unwrap().0, 2);

        let restarted_at = inbox.now_ms();
        let mut restarted = Runtime::new(restarted_at);
        let fresh = live_tick(&mut restarted);
        assert_eq!((fresh.state, fresh.active_sessions), (P::Idle, 0));
        assert_eq!(restarted.notices(restarted_at), Some(NoticeList::empty()));

        let stale_at = restarted_at + STALE_MS;
        let stale = runtime.tick(stale_at).unwrap();
        assert_eq!(
            (stale.state, stale.connection),
            (P::Unknown, Connection::Listening)
        );
        assert_eq!(runtime.notices(stale_at), Some(NoticeList::empty()));
    });
}

#[test]
fn listener_detects_socket_replaced_in_place() {
    isolated("listener_detects_socket_replaced_in_place", false, || {
        let path = socket_path();
        let (events, statuses) = launch(path.clone());
        listening(&statuses);

        let other_path = path.with_file_name("other.sock");
        let other = UnixListener::bind(&other_path).unwrap();
        // The path never goes missing: only its identity changes.
        fs::rename(other_path, &path).unwrap();
        assert!(matches!(
            statuses
                .recv_timeout(RETRY_LIMIT)
                .expect("replaced socket status"),
            IngressStatus::Error(_)
        ));
        assert!(UnixStream::connect(&path).is_ok());
        fs::remove_file(&path).unwrap();
        drop(other);

        // A retry may have seen the other listener before we released the path.
        let deadline = Instant::now() + WAIT;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if statuses
                .recv_timeout(remaining)
                .expect("rebound socket status")
                == IngressStatus::Listening
            {
                break;
            }
        }
        send_batch(&[event()]);
        assert_eq!(receive(&events, 1), [event()]);
    });
}

#[cfg(target_os = "linux")]
#[test]
fn listener_recovers_after_unlinking_replacement_with_full_backlog() {
    isolated(
        "listener_recovers_after_unlinking_replacement_with_full_backlog",
        false,
        || {
            use std::os::fd::AsRawFd;

            let path = socket_path();
            let (events, statuses) = launch(path.clone());
            listening(&statuses);

            let other_path = path.with_file_name("other.sock");
            let other = UnixListener::bind(&other_path).unwrap();
            // Linux allows exactly one queued connection with a backlog of zero.
            // SAFETY: other keeps the listening socket fd open.
            assert_eq!(unsafe { libc::listen(other.as_raw_fd(), 0) }, 0);
            let _queued_peer = UnixStream::connect(&other_path).unwrap();
            fs::rename(other_path, &path).unwrap();
            assert!(matches!(
                statuses
                    .recv_timeout(RETRY_LIMIT)
                    .expect("replaced socket status"),
                IngressStatus::Error(_)
            ));
            assert!(matches!(
                statuses
                    .recv_timeout(WAIT)
                    .expect("retry must not block on the full backlog"),
                IngressStatus::Error(_)
            ));

            fs::remove_file(&path).unwrap();
            listening(&statuses);
            send_batch(&[event()]);
            assert_eq!(receive(&events, 1), [event()]);
            drop(other);
        },
    );
}

fn build_hook() -> PathBuf {
    // A separate target directory avoids competing for the running test's Cargo lock.
    let target =
        PathBuf::from(env!("CARGO_BIN_EXE_u2ac-companion")).with_file_name("t6-hook-build");
    let output = Command::new("nice")
        .args([
            "-n",
            "19",
            env!("CARGO"),
            "build",
            "--locked",
            "-j",
            "6",
            "-p",
            "u2ac-hook-bridge",
            "--bin",
            "u2ac-hook",
            "--message-format=json",
            "--target-dir",
        ])
        .arg(target)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find_map(|message| {
            if message["reason"] == "compiler-artifact" && message["target"]["name"] == "u2ac-hook"
            {
                message["executable"].as_str().map(PathBuf::from)
            } else {
                None
            }
        })
        .expect("Cargo did not report the hook executable")
}

const MARKER: &str = "-t6-private-marker-";
const HTML: &str = "<img src=x onerror=1>";
const FORBIDDEN: [&str; 5] = [
    "/home",
    "SECRET_PATH",
    MARKER,
    "SECRET_PROMPT",
    "raw-session",
];

fn hostile_input() -> serde_json::Value {
    let mut input: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../crates/event-protocol/tests/data/claude/permission_request.json"
    ))
    .unwrap();
    input["cwd"] = format!("/home/SECRET_PATH/{HTML}\u{202e}{MARKER}{}", "é".repeat(60)).into();
    input
}

fn send_hook(mut command: Command, input: &serde_json::Value) {
    let mut hook = command
        .args(["--provider", "claude"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    serde_json::to_writer(hook.stdin.take().unwrap(), input).unwrap();
    assert!(hook.wait().unwrap().success());
}

fn assert_no_private_data(stream: &str, bytes: &[u8]) {
    let text = String::from_utf8_lossy(bytes);
    for forbidden in FORBIDDEN {
        assert!(
            !text.contains(forbidden),
            "private data found in {stream}: {forbidden}"
        );
    }
}

#[test]
fn hostile_hook_label_reaches_notice_without_logging() {
    let output = isolated_output(
        "hostile_hook_label_reaches_notice_without_logging",
        false,
        |command| {
            command.env("U2AC_T6_HOOK", build_hook());
        },
        || {
            let (mut runtime, inbox, _statuses) = runtime_on_socket();
            send_hook(
                Command::new(env::var_os("U2AC_T6_HOOK").unwrap()),
                &hostile_input(),
            );

            // The hook fails open, so success must also be evidenced by a waiting snapshot.
            let now = inbox.now_ms();
            inbox.wait_for_tick(now + WAIT.as_millis() as u64);
            let snapshot = live_tick(&mut runtime);
            assert_eq!(snapshot.state, P::Waiting);
            let list = runtime.notices(inbox.now_ms()).unwrap();
            // HTML (21 code points) and the marker (19) leave eight for é.
            let expected = format!("{HTML}{MARKER}éééééééé");
            assert_eq!(expected.chars().count(), 48);
            assert_eq!(
                list.items,
                [notice(Provider::Claude, &expected, 1, NoticeKind::Approval)]
            );
            assert_eq!(list.more, 0);
            assert_eq!(runtime.current_notices(), list);
            assert_no_private_data("avatar snapshot", &serde_json::to_vec(&snapshot).unwrap());
        },
    );
    if let Some(output) = output {
        assert_no_private_data("ingress test stdout", &output.stdout);
        assert_no_private_data("ingress test stderr", &output.stderr);
    }
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires a dedicated Xvfb display; run with xvfb-run -a"]
fn companion_notice_dispatch_does_not_log_private_data() {
    use std::{path::Path, process::Child};
    use u2ac_event_protocol::socket::private_socket_ok;

    struct Companion(Child);
    impl Drop for Companion {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn wait_for(
        app: &mut Companion,
        stderr: &Path,
        description: &str,
        timeout: Duration,
        ready: impl Fn() -> bool,
    ) {
        let deadline = Instant::now() + timeout;
        loop {
            let status = app.0.try_wait().unwrap();
            assert!(
                status.is_none() && Instant::now() < deadline,
                "companion did not reach {description} ({status:?}); stderr:\n{}",
                fs::read_to_string(stderr).unwrap_or_default(),
            );
            if ready() {
                return;
            }
            thread::sleep(POLL);
        }
    }

    let display = env::var("DISPLAY").expect("run this test under xvfb-run -a");
    assert!(
        display
            .strip_prefix(':')
            .and_then(|display| display.split('.').next()?.parse::<u32>().ok())
            .is_some_and(|number| number > 0),
        "use a dedicated Xvfb display, not {display}"
    );
    let hook = build_hook();
    let dir = TestDir::new();
    let stdout = dir.path().join("stdout");
    let stderr = dir.path().join("stderr");
    let socket = dir.path().join("ingress.sock");
    let mut app = Companion(
        test_command(env!("CARGO_BIN_EXE_u2ac-companion"), &dir)
            .env("GDK_BACKEND", "x11")
            .env("GSETTINGS_BACKEND", "memory")
            .env_remove("WAYLAND_DISPLAY")
            .env("TMPDIR", dir.path())
            .stdin(Stdio::null())
            .stdout(fs::File::create(&stdout).unwrap())
            .stderr(fs::File::create(&stderr).unwrap())
            .spawn()
            .unwrap(),
    );
    // On a fresh D-Bus session, portal activation can delay socket creation.
    wait_for(
        &mut app,
        &stderr,
        "socket ready",
        Duration::from_secs(60),
        || private_socket_ok(&socket),
    );
    let mut input = hostile_input();
    send_hook(test_command(&hook, &dir), &input);
    let waiting = "STATE waiting source=live";
    wait_for(&mut app, &stderr, "live waiting state", WAIT, || {
        fs::read_to_string(&stderr)
            .unwrap()
            .lines()
            .any(|line| line == waiting)
    });

    // The waiting line precedes notice dispatch. A later tick proves dispatch finished.
    input["hook_event_name"] = "SessionEnd".into();
    send_hook(test_command(&hook, &dir), &input);
    wait_for(
        &mut app,
        &stderr,
        "live idle state after waiting",
        WAIT,
        || {
            fs::read_to_string(&stderr)
                .unwrap()
                .lines()
                .skip_while(|line| *line != waiting)
                .skip(1)
                .any(|line| line == "STATE idle source=live")
        },
    );
    drop(app);

    assert_no_private_data("companion stdout", &fs::read(stdout).unwrap());
    assert_no_private_data("companion stderr", &fs::read(stderr).unwrap());
}

#[test]
fn rebind_after_path_loss_keeps_an_occupied_path() {
    isolated(
        "rebind_after_path_loss_keeps_an_occupied_path",
        false,
        || {
            use std::os::unix::fs::MetadataExt;

            let path = socket_path();
            let (events, statuses) = launch(path.clone());
            listening(&statuses);

            // Another owner takes the path; its socket refuses connections (as a full
            // macOS backlog can), but it is not ours to remove.
            let other_path = path.with_file_name("other.sock");
            drop(UnixListener::bind(&other_path).unwrap());
            let inode = fs::metadata(&other_path).unwrap().ino();
            fs::rename(other_path, &path).unwrap();
            for _ in 0..2 {
                assert!(matches!(
                    statuses
                        .recv_timeout(RETRY_LIMIT)
                        .expect("occupied path status"),
                    IngressStatus::Error(_)
                ));
            }
            assert_eq!(fs::metadata(&path).unwrap().ino(), inode);

            fs::remove_file(&path).unwrap();
            let deadline = Instant::now() + WAIT;
            while statuses
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .expect("rebound socket status")
                != IngressStatus::Listening
            {}
            send_batch(&[event()]);
            assert_eq!(receive(&events, 1), [event()]);
        },
    );
}

#[test]
fn startup_and_rebind_publish_only_owned_socket_flags() {
    use std::sync::{Arc, Mutex};
    use u2ac_desktop::{
        extended::HookPublisher,
        prefs::{self, Feature, Prefs},
    };
    use u2ac_event_protocol::features::{read_features, HookFeatures};

    let dir = TestDir::new();
    let socket = dir.path().join("events.sock");
    let flags_file = dir.path().join("features.json");
    fs::write(&socket, "not a socket").unwrap();
    let (tx, rx) = mpsc::channel();
    let publisher = Arc::new(Mutex::new(HookPublisher::default()));
    let mut prefs = Prefs::default();
    prefs.set_feature(Feature::PromptTopics, true);
    let flags = prefs.hook_features();
    let mut unchanged = Prefs::default();
    let path = dir.path().join("prefs.json");
    assert!(publisher
        .lock()
        .unwrap()
        .commit(
            &mut unchanged,
            prefs.clone(),
            Some(&path),
            Feature::PromptTopics,
            true
        )
        .is_err());
    assert!(!unchanged.features.prompt_topics && !unchanged.feature_consents.prompt_topics);
    assert!(!path.exists());
    u2ac_desktop::ingress::spawn_with_owned_socket(
        socket.clone(),
        EventInbox::default(),
        tx,
        None,
        {
            let publisher = Arc::clone(&publisher);
            move |owned| {
                let mut publisher = publisher.lock().unwrap();
                publisher.bind(owned);
                publisher.publish(flags).unwrap();
            }
        },
    );
    assert!(matches!(
        rx.recv_timeout(WAIT).unwrap(),
        IngressStatus::Error(_)
    ));
    assert!(!flags_file.exists());
    fs::remove_file(&socket).unwrap();
    assert_eq!(rx.recv_timeout(WAIT).unwrap(), IngressStatus::Listening);
    assert_eq!(read_features(&socket), flags);
    assert_eq!(
        fs::metadata(&flags_file).unwrap().permissions().mode() & 0o7777,
        0o600
    );

    let (tx2, rx2) = mpsc::channel();
    let competing = u2ac_desktop::ingress::spawn_with_owned_socket(
        socket.clone(),
        EventInbox::default(),
        tx2,
        None,
        |_| panic!("second bind stole the socket"),
    );
    assert!(matches!(
        rx2.recv_timeout(WAIT).unwrap(),
        IngressStatus::Error(_)
    ));
    assert_eq!(read_features(&socket), flags);
    drop(rx2);
    competing.join().unwrap();

    // Rebind on the original thread. A removed path no longer authorizes mutations.
    fs::remove_file(&socket).unwrap();
    assert!(publisher
        .lock()
        .unwrap()
        .publish(HookFeatures::default())
        .is_err());
    assert!(matches!(
        rx.recv_timeout(WAIT).unwrap(),
        IngressStatus::Error(_)
    ));
    assert_eq!(rx.recv_timeout(WAIT).unwrap(), IngressStatus::Listening);
    assert_eq!(read_features(&socket), flags);
    prefs.set_feature(Feature::PromptTopics, false);

    publisher
        .lock()
        .unwrap()
        .commit(
            &mut prefs.clone(),
            prefs.clone(),
            Some(&path),
            Feature::PromptTopics,
            false,
        )
        .unwrap();
    assert_eq!(read_features(&socket), HookFeatures::default());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&fs::read(&flags_file).unwrap()).unwrap()
            ["prompt_topics"],
        false
    );
    assert!(!prefs::load(&path).unwrap().features.prompt_topics);
    let mut next = prefs.clone();
    next.set_feature(Feature::PromptTopics, true);
    let path_cannot_save = socket.join("prefs.json");
    assert!(publisher
        .lock()
        .unwrap()
        .commit(
            &mut prefs,
            next,
            Some(&path_cannot_save),
            Feature::PromptTopics,
            true
        )
        .is_err());
    assert!(!prefs.features.prompt_topics);
    assert_eq!(read_features(&socket), HookFeatures::default());
    publisher.lock().unwrap().shutdown();
    assert!(!flags_file.exists());
}
