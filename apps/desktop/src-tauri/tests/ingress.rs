mod common;

use common::TestDir;
use std::{
    env, fs,
    io::{self, Read, Write},
    os::unix::{fs::PermissionsExt, net::UnixStream},
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};
use u2ac_desktop::ingress::{socket_path, spawn, spawn_with_control, ControlMsg, IngressStatus};
use u2ac_event_protocol::{event::AgentEvent, socket::MAX_LINE};

const WAIT: Duration = Duration::from_secs(12);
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
    writeln!(stream, "{}", serde_json::to_string(&event()).unwrap())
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

fn launch(path: PathBuf) -> (Receiver<AgentEvent>, Receiver<IngressStatus>) {
    let (event_tx, events) = mpsc::channel();
    let (status_tx, status) = mpsc::channel();
    spawn(path, event_tx, status_tx);
    (events, status)
}

fn listening(status: &Receiver<IngressStatus>) {
    assert_eq!(status.recv_timeout(WAIT).unwrap(), IngressStatus::Listening);
}

fn expect_event(events: &Receiver<AgentEvent>) {
    assert_eq!(events.recv_timeout(WAIT).unwrap(), event());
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
        assert_eq!(events.recv_timeout(WAIT).unwrap(), final_event);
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
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        listening(&status);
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
        // At least one admitted peer still works while all 16 are held open.
        write_event(&mut idle[0]).unwrap();
        expect_event(&events);
        drop(idle);
        let until = Instant::now() + WAIT;
        loop {
            let _ = write_event(&mut connect());
            match events.recv_timeout(POLL) {
                Ok(ev) => {
                    assert_eq!(ev, event());
                    break;
                }
                Err(mpsc::RecvTimeoutError::Timeout) if Instant::now() < until => (),
                other => panic!("no event after idle peers closed: {other:?}"),
            }
        }
    });
}

#[test]
fn ingress_bounds_slow_peer() {
    isolated("ingress_bounds_slow_peer", false, || {
        let (events, status) = launch(socket_path());
        listening(&status);
        let mut slow = connect();
        let start = Instant::now();
        slow.write_all(b"{").unwrap();
        write_event(&mut connect()).unwrap();
        expect_event(&events);
        while !is_closed(&mut slow) {
            assert!(
                start.elapsed() < WAIT,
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
        assert!(start.elapsed() >= Duration::from_secs(4));
    });
}

fn control_lines(enabled: bool) {
    let (event_tx, events) = mpsc::channel();
    let (status_tx, status) = mpsc::channel();
    let (control_tx, controls) = mpsc::channel();
    spawn_with_control(socket_path(), event_tx, status_tx, Some(control_tx));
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
