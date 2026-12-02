use std::{
    fs,
    io::{Read, Write},
    os::unix::net::UnixListener,
    path::PathBuf,
    process::{Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};
use u2ac_protocol::event::AgentEvent;

static NEXT: AtomicUsize = AtomicUsize::new(0);
fn dir() -> PathBuf {
    let path = PathBuf::from(format!(
        "/tmp/u2ac-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&path).unwrap();
    path
}
fn hook(
    socket: &std::path::Path,
    input: &[u8],
    raw_dir: Option<&std::path::Path>,
) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_u2ac-hook"));
    command
        .args(["--provider", "claude"])
        .env("U2AC_SOCKET", socket)
        .env_remove("U2AC_RAW_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = raw_dir {
        command.env("U2AC_RAW_DIR", dir);
    }
    let mut child = command.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let input = input.to_vec();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&input);
    });
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap();
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    output
}
const PAYLOAD: &[u8] = include_bytes!("../../protocol/tests/data/claude/pre_tool_use.json");
#[test]
fn absent_socket_fails_open() {
    let d = dir();
    let start = Instant::now();
    hook(&d.join("none.sock"), PAYLOAD, None);
    assert!(start.elapsed() < Duration::from_millis(150));
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn stale_socket_fails_open() {
    let d = dir();
    let path = d.join("stale.sock");
    drop(UnixListener::bind(&path).unwrap());
    let start = Instant::now();
    hook(&path, PAYLOAD, None);
    assert!(start.elapsed() < Duration::from_millis(150));
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn oversized_and_malformed_input_fail_open() {
    let d = dir();
    let path = d.join("socket");
    let listener = UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    for input in [vec![b'x'; 2 * 1024 * 1024], b"not json".to_vec(), vec![]] {
        hook(&path, &input, None);
        assert!(listener.accept().is_err());
    }
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn delivers_normalized_event() {
    let d = dir();
    let path = d.join("socket");
    let listener = UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    hook(&path, PAYLOAD, None);
    let (mut stream, _) = listener.accept().expect("hook must connect");
    let mut line = String::new();
    stream.read_to_string(&mut line).unwrap();
    let event: AgentEvent = serde_json::from_str(&line).unwrap();
    assert_eq!(event.provider, u2ac_protocol::event::Provider::Claude);
    assert_eq!(line.lines().count(), 1);
    assert!(!line.contains("SECRET_"));
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn raw_dir_outside_tmp_is_ignored() {
    let d = dir();
    let outside = std::env::current_dir()
        .unwrap()
        .join(format!("raw-test-{}", std::process::id()));
    hook(&d.join("none"), PAYLOAD, Some(&outside));
    assert!(!outside.exists());
    fs::remove_dir_all(d).unwrap();
}

// Raw capture is a Linux-only Phase 0 tool: on macOS /tmp canonicalizes to /private/tmp.
#[cfg(target_os = "linux")]
#[test]
fn raw_capture_inside_tmp_and_symlink_escape() {
    use std::os::unix::fs::symlink;
    let d = dir();
    hook(&d.join("none"), PAYLOAD, Some(&d));
    let mut expected = PAYLOAD.to_vec();
    expected.push(b'\n');
    assert_eq!(fs::read(d.join("claude.jsonl")).unwrap(), expected);
    fs::remove_file(d.join("claude.jsonl")).unwrap();
    let outside = std::env::current_dir()
        .unwrap()
        .join(format!("raw-escape-{}", std::process::id()));
    symlink(&outside, d.join("claude.jsonl")).unwrap();
    hook(&d.join("none"), PAYLOAD, Some(&d));
    assert!(!outside.exists());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn listener_and_replay_filter_control_lines() {
    use std::os::unix::fs::PermissionsExt;
    let d = dir();
    let path = d.join("private/socket");
    let out = d.join("out.jsonl");
    let mut listener = Command::new(env!("CARGO_BIN_EXE_u2ac-listen"))
        .arg(&out)
        .env("U2AC_SOCKET", &path)
        .spawn()
        .unwrap();
    let start = Instant::now();
    while !path.exists() && start.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(path.exists());
    assert_eq!(
        fs::metadata(path.parent().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    {
        let mut stream = std::os::unix::net::UnixStream::connect(&path).unwrap();
        stream.write_all(b"\xff\n").unwrap();
    }
    hook(&path, PAYLOAD, None);
    let start = Instant::now();
    while fs::read_to_string(&out).unwrap_or_default().is_empty()
        && start.elapsed() < Duration::from_secs(3)
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    let event = fs::read_to_string(&out).unwrap();
    assert!(serde_json::from_str::<AgentEvent>(&event).is_ok());
    let input = d.join("replay.jsonl");
    fs::write(&input, format!("{{\"control\":\"ignored\"}}\n{event}")).unwrap();
    assert!(Command::new(env!("CARGO_BIN_EXE_u2ac-replay"))
        .arg(&input)
        .args(["--delay-ms", "0"])
        .env("U2AC_SOCKET", &path)
        .status()
        .unwrap()
        .success());
    let start = Instant::now();
    while fs::read_to_string(&out).unwrap().lines().count() < 2
        && start.elapsed() < Duration::from_secs(3)
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    listener.kill().unwrap();
    listener.wait().unwrap();
    assert_eq!(fs::read_to_string(&out).unwrap().lines().count(), 2);
    fs::remove_dir_all(d).unwrap();
}
