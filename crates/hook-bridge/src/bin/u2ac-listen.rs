use std::{
    fs::OpenOptions,
    io::{self, BufReader, Write},
    os::unix::fs::OpenOptionsExt,
    time::{Duration, Instant},
};
use u2ac_event_protocol::{
    event::{validate, AgentEvent},
    socket::{bind, read_lines, socket_path, DeadlineReader},
};

/// A capture peer gets this long in total; the listener is sequential, so a slow or
/// never-ending peer must not hold it.
const CONNECTION_DEADLINE: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let output = args
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "expected output file"))?;
    if args.next().is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "unexpected argument",
        ));
    }
    let mut out = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(output)?;
    let listener = bind(&socket_path())?;
    for stream in listener.incoming() {
        let mut result = Ok(());
        // A peer that disconnects mid-line must not stop the capture listener.
        let stream = DeadlineReader {
            stream: stream?,
            until: Instant::now() + CONNECTION_DEADLINE,
        };
        let _ = read_lines(BufReader::new(stream), |line| {
            if result.is_ok() {
                if let Ok(mut event) = serde_json::from_slice::<AgentEvent>(line) {
                    if validate(&event).is_ok() {
                        event.session_label = None;
                        result = serde_json::to_vec(&event)
                            .map_err(io::Error::from)
                            .and_then(|mut line| {
                                line.push(b'\n');
                                out.write_all(&line)
                            });
                    }
                }
            }
        });
        result?;
    }
    Ok(())
}
