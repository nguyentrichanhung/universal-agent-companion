use std::{
    fs::File,
    io::{self, BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    time::Duration,
};
use u2ac_event_protocol::socket::socket_path;
fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let file = args
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "expected file"))?;
    let delay = match args.next() {
        None => 400,
        Some(flag) if flag == "--delay-ms" => args
            .next()
            .and_then(|n| n.parse().ok())
            .filter(|_| args.next().is_none())
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "expected delay in milliseconds",
                )
            })?,
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid arguments",
            ))
        }
    };
    let socket = socket_path();
    for (i, line) in BufReader::new(File::open(file)?).lines().enumerate() {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(delay));
        }
        let line = line?;
        writeln!(UnixStream::connect(&socket)?, "{line}")?;
    }
    Ok(())
}
