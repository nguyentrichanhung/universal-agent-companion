use std::{
    fs::OpenOptions,
    io::{self, BufReader, Read, Write},
    os::unix::{fs::OpenOptionsExt, net::UnixStream},
    time::{Duration, Instant},
};
use u2ac_protocol::{
    event::{validate, AgentEvent},
    socket::{bind, read_lines, socket_path},
};

/// A capture peer gets this long in total; the listener is sequential, so a slow or
/// never-ending peer must not hold it.
const CONNECTION_DEADLINE: Duration = Duration::from_secs(5);

struct Deadline {
    stream: UnixStream,
    until: Instant,
}

impl Read for Deadline {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        match self.stream.set_read_timeout(Some(left)) {
            Ok(()) => {}
            // macOS: EINVAL once the peer has closed; reads then hit EOF and cannot block.
            Err(err) if err.kind() == io::ErrorKind::InvalidInput => {}
            // No limit could be set: do not enter a read that might block forever.
            Err(err) => return Err(err),
        }
        self.stream.read(buf)
    }
}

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
        let stream = Deadline {
            stream: stream?,
            until: Instant::now() + CONNECTION_DEADLINE,
        };
        let _ = read_lines(BufReader::new(stream), |line| {
            if result.is_ok() {
                if let Ok(event) = serde_json::from_slice::<AgentEvent>(line) {
                    if validate(&event).is_ok() {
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
