use socket2::{Domain, SockAddr, Socket, Type};
use std::{
    fs::OpenOptions,
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
    time::{Duration, Instant},
};
use u2ac_protocol::{
    event::Provider,
    normalize::{normalize, MAX_INPUT_BYTES},
    socket::socket_path,
};

fn run() -> Option<()> {
    let mut args = std::env::args().skip(1);
    if args.next()?.as_str() != "--provider" {
        return None;
    }
    let (provider, name) = match args.next()?.as_str() {
        "claude" => (Provider::Claude, "claude"),
        "codex" => (Provider::Codex, "codex"),
        _ => return None,
    };
    if args.next().is_some() {
        return None;
    }
    let mut input = Vec::new();
    std::io::stdin()
        .take((MAX_INPUT_BYTES + 1) as u64)
        .read_to_end(&mut input)
        .ok()?;
    if input.len() > MAX_INPUT_BYTES {
        return None;
    }
    if let Some(dir) = std::env::var_os("U2AC_RAW_DIR") {
        if let Ok(dir) = Path::new(&dir).canonicalize() {
            if dir.starts_with("/tmp") && dir != Path::new("/tmp") {
                if let Ok(mut file) = OpenOptions::new()
                    .create(true)
                    .append(true)
                    .mode(0o600)
                    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                    .open(dir.join(format!("{name}.jsonl")))
                {
                    let _ = file.write_all(&input);
                    let _ = file.write_all(b"\n");
                }
            }
        }
    }
    let raw = serde_json::from_slice(&input).ok()?;
    let now = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .ok()?;
    let event = normalize(provider, &raw, &now)?;
    let mut line = serde_json::to_vec(&event).ok()?;
    line.push(b'\n');
    let start = Instant::now();
    let socket = Socket::new(Domain::UNIX, Type::STREAM, None).ok()?;
    socket
        .connect_timeout(
            &SockAddr::unix(socket_path()).ok()?,
            Duration::from_millis(100),
        )
        .ok()?;
    let remaining = Duration::from_millis(100).checked_sub(start.elapsed())?;
    if remaining.is_zero() {
        return None;
    }
    socket.set_write_timeout(Some(remaining)).ok()?;
    let mut stream = socket;
    stream.write_all(&line).ok()?;
    Some(())
}
fn main() {
    let _ = run();
}
