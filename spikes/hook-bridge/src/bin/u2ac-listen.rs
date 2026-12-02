use std::{
    fs::OpenOptions,
    io::{self, BufReader, Write},
    os::unix::fs::OpenOptionsExt,
};
use u2ac_protocol::{
    event::{validate, AgentEvent},
    socket::{bind, read_lines, socket_path},
};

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
        let stream = stream?;
        // A peer that never ends its line must not hold the sequential capture listener.
        // macOS returns EINVAL here if the peer already closed; that peer cannot block us anyway.
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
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
