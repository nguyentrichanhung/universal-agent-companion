use socket2::{Domain, SockAddr, Socket, Type};
use std::{
    io::{Read, Write},
    sync::mpsc,
    time::{Duration, Instant},
};
use u2ac_event_protocol::{
    event::Provider,
    normalize::{normalize, MAX_INPUT_BYTES},
    socket::{private_socket_ok, socket_path},
};

fn run() -> Option<()> {
    let mut args = std::env::args().skip(1);
    if args.next()?.as_str() != "--provider" {
        return None;
    }
    let provider = match args.next()?.as_str() {
        "claude" => Provider::Claude,
        "codex" => Provider::Codex,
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
    let raw = serde_json::from_slice(&input).ok()?;
    let now = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .ok()?;
    let event = normalize(provider, &raw, &now)?;
    let mut line = serde_json::to_vec(&event).ok()?;
    line.push(b'\n');
    let path = socket_path();
    if !private_socket_ok(&path) {
        return None;
    }
    let start = Instant::now();
    let socket = Socket::new(Domain::UNIX, Type::STREAM, None).ok()?;
    socket
        .connect_timeout(&SockAddr::unix(path).ok()?, Duration::from_millis(100))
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
    // Exiting the process also stops the worker if stdin is still waiting for EOF.
    let start = Instant::now();
    let (tx, rx) = mpsc::channel();
    let spawned = std::thread::Builder::new().spawn(move || {
        let _ = tx.send(run());
    });
    if spawned.is_err() {
        return; // fail open: no worker, no event
    }
    let _ = rx.recv_timeout(Duration::from_millis(500).saturating_sub(start.elapsed()));
}
