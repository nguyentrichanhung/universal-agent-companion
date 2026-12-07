use std::{
    fs,
    io::{Read, Write},
    os::unix::{
        fs::{symlink, DirBuilderExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};
use u2ac_event_protocol::event::AgentEvent;

static NEXT: AtomicUsize = AtomicUsize::new(0);
fn dir() -> PathBuf {
    let path = PathBuf::from(format!(
        "/tmp/u2ac-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
    path
}
fn command(socket: &std::path::Path) -> Command {
    provider_command(socket, "claude")
}
fn provider_command(socket: &std::path::Path, provider: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_u2ac-hook"));
    command
        .args(["--provider", provider])
        .env("U2AC_SOCKET", socket)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}
fn hook(socket: &std::path::Path, input: &[u8]) -> std::process::Output {
    run_hook(command(socket), input)
}
fn run_hook(mut command: Command, input: &[u8]) -> std::process::Output {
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
    assert!(output.stderr.is_empty());
    output
}
/// Like the real listener/overlay: socket 0600, otherwise the hook refuses to send.
fn bind_private(path: &std::path::Path) -> UnixListener {
    let listener = UnixListener::bind(path).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
    listener
}
const PAYLOAD: &[u8] = include_bytes!("../../event-protocol/tests/data/claude/pre_tool_use.json");
#[test]
fn absent_socket_fails_open() {
    let d = dir();
    let socket = d.join("none.sock");
    // A baseline run of the same binary accounts for process startup on slow runners.
    let start = Instant::now();
    hook(&socket, b"not json");
    let baseline = start.elapsed();
    let start = Instant::now();
    hook(&socket, PAYLOAD);
    let elapsed = start.elapsed().saturating_sub(baseline);
    assert!(
        elapsed < Duration::from_millis(150),
        "hook overhead: {elapsed:?}"
    );
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn stale_socket_fails_open() {
    let d = dir();
    let path = d.join("stale.sock");
    drop(bind_private(&path));
    let start = Instant::now();
    hook(&path, PAYLOAD);
    assert!(start.elapsed() < Duration::from_millis(150));
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn oversized_and_malformed_input_fail_open() {
    let d = dir();
    let path = d.join("socket");
    let listener = bind_private(&path);
    listener.set_nonblocking(true).unwrap();
    for input in [vec![b'x'; 2 * 1024 * 1024], b"not json".to_vec(), vec![]] {
        hook(&path, &input);
        assert!(listener.accept().is_err());
    }
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn delivers_normalized_event() {
    let d = dir();
    let path = d.join("socket");
    let listener = bind_private(&path);
    listener.set_nonblocking(true).unwrap();
    hook(&path, PAYLOAD);
    let (mut stream, _) = listener.accept().expect("hook must connect");
    let mut line = String::new();
    stream.read_to_string(&mut line).unwrap();
    let event: AgentEvent = serde_json::from_str(&line).unwrap();
    assert_eq!(event.provider, u2ac_event_protocol::event::Provider::Claude);
    assert_eq!(line.lines().count(), 1);
    assert!(!line.contains("/home"));
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn open_stdin_exits_successfully_without_sending() {
    let d = dir();
    let path = d.join("socket");
    let listener = bind_private(&path);
    listener.set_nonblocking(true).unwrap();
    let start = Instant::now();
    let mut child = command(&path).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(PAYLOAD).unwrap();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(1) {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("hook exceeded stdin deadline");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    assert!(listener.accept().is_err());
    drop(stdin);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn sender_and_listener_reject_existing_unsafe_directory() {
    let d = dir();
    let path = d.join("socket");
    let listener = bind_private(&path);
    listener.set_nonblocking(true).unwrap();
    let alias = d.join("alias");
    symlink(&d, &alias).unwrap();
    for (index, unsafe_path) in [alias.join("socket"), path.clone()].iter().enumerate() {
        if index == 1 {
            fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).unwrap();
        }
        hook(unsafe_path, PAYLOAD);
        assert!(listener.accept().is_err());
        let output = Command::new(env!("CARGO_BIN_EXE_u2ac-listen"))
            .arg(d.join(format!("out-{index}.jsonl")))
            .env("U2AC_SOCKET", unsafe_path)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("PermissionDenied"));
        assert!(path.exists());
    }
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn sender_rejects_symlink_at_socket_name() {
    let d = dir();
    let real = d.join("real.sock");
    let listener = bind_private(&real);
    listener.set_nonblocking(true).unwrap();
    let alias = d.join("alias.sock");
    symlink(&real, &alias).unwrap();
    hook(&alias, PAYLOAD);
    assert!(listener.accept().is_err());
    hook(&real, PAYLOAD);
    assert!(listener.accept().is_ok());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn sender_rejects_socket_open_to_others() {
    let d = dir();
    let path = d.join("socket");
    let listener = bind_private(&path);
    listener.set_nonblocking(true).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o666)).unwrap();
    hook(&path, PAYLOAD);
    assert!(listener.accept().is_err());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    hook(&path, PAYLOAD);
    assert!(listener.accept().is_ok());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn listener_drops_peer_that_never_ends_its_line() {
    let d = dir();
    let path = d.join("private/socket");
    let out = d.join("out.jsonl");
    let _listener = Capture(
        Command::new(env!("CARGO_BIN_EXE_u2ac-listen"))
            .arg(&out)
            .env("U2AC_SOCKET", &path)
            .spawn()
            .unwrap(),
    );
    let start = Instant::now();
    while !path.exists() && start.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(10));
    }
    // Trickle bytes without a newline, keeping the connection open past the deadline.
    let mut slow = UnixStream::connect(&path).unwrap();
    let trickle = std::thread::spawn(move || {
        for _ in 0..80 {
            if slow.write_all(b" ").is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });
    std::thread::sleep(Duration::from_millis(200));
    hook(&path, PAYLOAD);
    let start = Instant::now();
    while fs::read_to_string(&out).unwrap_or_default().is_empty()
        && start.elapsed() < Duration::from_secs(10)
    {
        std::thread::sleep(Duration::from_millis(50));
    }
    let waited = start.elapsed();
    assert_eq!(fs::read_to_string(&out).unwrap().lines().count(), 1);
    assert!(waited < Duration::from_secs(7), "waited {waited:?}");
    trickle.join().unwrap();
    fs::remove_dir_all(d).unwrap();
}

struct Capture(Child);
impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn listener_and_replay_filter_control_lines() {
    let d = dir();
    let path = d.join("private/socket");
    let out = d.join("out.jsonl");
    let listener = Capture(
        Command::new(env!("CARGO_BIN_EXE_u2ac-listen"))
            .arg(&out)
            .env("U2AC_SOCKET", &path)
            .spawn()
            .unwrap(),
    );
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
    assert_eq!(
        fs::metadata(&out).unwrap().permissions().mode() & 0o777,
        0o600
    );
    {
        let mut stream = UnixStream::connect(&path).unwrap();
        stream.write_all(b"\xff\n").unwrap();
    }
    hook(&path, PAYLOAD);
    let start = Instant::now();
    while !fs::read_to_string(&out).unwrap_or_default().ends_with('\n')
        && start.elapsed() < Duration::from_secs(3)
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    let event = fs::read_to_string(&out).unwrap();
    assert!(serde_json::from_str::<AgentEvent>(&event).is_ok());
    {
        let mut stream = UnixStream::connect(&path).unwrap();
        let mut invalid: serde_json::Value = serde_json::from_str(&event).unwrap();
        invalid["host_id"] = "SECRET_CONTEXT!".into();
        writeln!(stream, "{invalid}").unwrap();
        // Oversized but otherwise valid input must not be parsed or recorded.
        writeln!(stream, "{}{}", " ".repeat(65537), event.trim()).unwrap();
        writeln!(stream, "  {}  ", event.trim()).unwrap();
    }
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
    while fs::read(&out)
        .unwrap()
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
        < 3
        && start.elapsed() < Duration::from_secs(3)
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    drop(listener);
    assert_eq!(fs::read_to_string(&out).unwrap(), event.repeat(3));
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn paced_replay_sends_one_event_per_deadline_bound_connection() {
    use std::io::{BufReader, ErrorKind};
    use u2ac_event_protocol::socket::{bind, read_lines, DeadlineReader};

    let d = dir();
    let path = d.join("socket");
    let listener = bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    let input = d.join("replay.jsonl");
    let expected: Vec<_> = include_str!("../../../fixtures/synthetic/lifecycle.jsonl")
        .lines()
        .take(3)
        .collect();
    fs::write(&input, format!("{}\n", expected.join("\n"))).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_u2ac-replay"))
        .arg(&input)
        .args(["--delay-ms", "5"])
        .env("U2AC_SOCKET", &path)
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output);
    let mut connections = Vec::new();
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                let reader = DeadlineReader {
                    stream,
                    until: Instant::now() + Duration::from_secs(5),
                };
                let mut lines = Vec::new();
                read_lines(BufReader::new(reader), |line| {
                    lines.push(String::from_utf8(line.to_vec()).unwrap());
                })
                .unwrap();
                connections.push(lines);
            }
            Err(err) if err.kind() == ErrorKind::WouldBlock => break,
            Err(err) => panic!("{err}"),
        }
    }
    fs::remove_dir_all(d).unwrap();
    assert_eq!(
        connections,
        expected
            .into_iter()
            .map(|line| vec![line])
            .collect::<Vec<_>>()
    );
}

#[test]
fn hook_sends_only_cwd_basename() {
    let d = dir();
    let path = d.join("socket");
    let listener = bind_private(&path);
    let mut input: serde_json::Value = serde_json::from_slice(PAYLOAD).unwrap();
    input["cwd"] = "/home/SECRET_PATH/proj".into();
    hook(&path, &serde_json::to_vec(&input).unwrap());
    let (mut stream, _) = listener.accept().unwrap();
    let mut line = String::new();
    stream.read_to_string(&mut line).unwrap();
    let event: AgentEvent = serde_json::from_str(&line).unwrap();
    assert_eq!(event.session_label.as_deref(), Some("proj"));
    assert!(!line.contains("SECRET_PATH"));
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn capture_omits_session_label_and_parent_path() {
    let d = dir();
    let path = d.join("private/socket");
    let out = d.join("out.jsonl");
    let listener = Capture(
        Command::new(env!("CARGO_BIN_EXE_u2ac-listen"))
            .arg(&out)
            .env("U2AC_SOCKET", &path)
            .spawn()
            .unwrap(),
    );
    let start = Instant::now();
    while !path.exists() && start.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut input: serde_json::Value = serde_json::from_slice(PAYLOAD).unwrap();
    input["cwd"] = "/home/SECRET_PARENT/PRIVATE_PROJECT".into();
    hook(&path, &serde_json::to_vec(&input).unwrap());
    let start = Instant::now();
    while !fs::read_to_string(&out).unwrap_or_default().ends_with('\n')
        && start.elapsed() < Duration::from_secs(3)
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    drop(listener);
    let captured = fs::read_to_string(&out).unwrap();
    let event: AgentEvent = serde_json::from_str(&captured).unwrap();
    assert!(u2ac_event_protocol::event::validate(&event).is_ok());
    assert_eq!(event.session_label, None);
    assert!(!captured.contains("PRIVATE_PROJECT"));
    assert!(!captured.contains("SECRET_PARENT"));
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn legacy_bytes_and_no_content() {
    use u2ac_event_protocol::{
        event::{Keyword, ToolKind, Topic},
        features::{write_features, HookFeatures},
    };
    const CLAUDE_PROMPT: &[u8] =
        include_bytes!("../../event-protocol/tests/data/claude/user_prompt_submit.json");
    const CODEX_PROMPT: &[u8] =
        include_bytes!("../../event-protocol/tests/data/codex/user_prompt_submit.json");
    const CODEX_TOOL: &[u8] =
        include_bytes!("../../event-protocol/tests/data/codex/pre_tool_use.json");
    use std::hash::{BuildHasher, RandomState};
    let prompt_tail = format!("synthetic-prompt-{:016x}", RandomState::new().hash_one(0));
    let command_tail = format!("synthetic-command-{:016x}", RandomState::new().hash_one(0));
    let d = dir();
    let socket = d.join("socket");
    let listener = bind_private(&socket);
    listener.set_nonblocking(true).unwrap();
    for flags in [
        None,
        Some(HookFeatures::default()),
        Some(HookFeatures {
            prompt_topics: true,
            shell_kinds: true,
        }),
    ] {
        if let Some(flags) = flags {
            write_features(&socket, flags).unwrap();
        }
        for (provider, prompt_fixture, tool_fixture) in [
            ("claude", CLAUDE_PROMPT, PAYLOAD),
            ("codex", CODEX_PROMPT, CODEX_TOOL),
        ] {
            for (fixture, name, event_name, category, tool_id) in [
                (
                    prompt_fixture,
                    "UserPromptSubmit",
                    "turn.started",
                    "null",
                    "null",
                ),
                (
                    tool_fixture,
                    "PreToolUse",
                    "tool.started",
                    r#""shell""#,
                    r#""d9bb7493e6062224""#,
                ),
                (
                    tool_fixture,
                    "PostToolUse",
                    "tool.completed",
                    r#""shell""#,
                    r#""d9bb7493e6062224""#,
                ),
            ] {
                let mut raw: serde_json::Value = serde_json::from_slice(fixture).unwrap();
                raw["hook_event_name"] = name.into();
                raw["prompt"] = format!("cảm ơn, deploy {prompt_tail}").into();
                raw["tool_input"] =
                    serde_json::json!({"command": format!("git diff {command_tail}")});
                run_hook(
                    provider_command(&socket, provider),
                    &serde_json::to_vec(&raw).unwrap(),
                );
                let (mut stream, _) = listener.accept().expect("hook should deliver a line");
                let mut line = String::new();
                stream.read_to_string(&mut line).unwrap();
                let event: AgentEvent = serde_json::from_str(&line).unwrap();
                let on = flags.is_some_and(|flags| flags.prompt_topics);
                if on && name == "UserPromptSubmit" {
                    assert_eq!(event.schema_version, "1.2");
                    assert_eq!(event.payload.topic, Some(Topic::Deploy));
                    assert_eq!(event.payload.keywords, [Keyword::Thanks]);
                    assert_eq!(event.payload.tool_kind, None);
                } else if on && name == "PreToolUse" {
                    assert_eq!(event.schema_version, "1.2");
                    assert_eq!(event.payload.tool_kind, Some(ToolKind::Review));
                    assert_eq!(event.payload.topic, None);
                    assert!(event.payload.keywords.is_empty());
                } else {
                    let (id, time) = (&event.event_id, &event.occurred_at);
                    let turn = if provider == "codex" {
                        r#""0f22562dac571d0b""#
                    } else {
                        "null"
                    };
                    let expected = format!(
                        concat!(
                            r#"{{"schema_version":"1.1","event_id":"{0}","provider":"{1}","host_id":"local","session_id":"485e67c5a376c861","turn_id":{2},"tool_call_id":{3},"event":"{4}","occurred_at":"{5}","payload":{{"tool_category":{6}}},"session_label":"SECRET_PATH"}}"#,
                            "\n"
                        ),
                        id, provider, turn, tool_id, event_name, time, category
                    );
                    assert_eq!(line.as_bytes(), expected.as_bytes());
                }
                for fragment in [
                    &prompt_tail,
                    &command_tail,
                    "synthetic-prompt",
                    "synthetic-command",
                    "cảm ơn",
                    "git diff",
                ] {
                    assert!(!line.contains(fragment));
                }
                assert_eq!(line.lines().count(), 1);
                assert!(line.ends_with('\n'));
            }
        }
    }
    fs::remove_dir_all(d).unwrap();
}
