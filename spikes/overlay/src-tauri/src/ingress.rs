use crate::{set_click_through, Presentation};
use serde::Deserialize;
use std::{
    fs::{self, DirBuilder, Permissions},
    io::{self, BufRead, BufReader},
    os::unix::{
        fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::Path,
    sync::Mutex,
};
use tauri::{AppHandle, Manager};
use u2ac_protocol::event::AgentEvent;

const MAX_LINE: usize = 64 * 1024;

#[derive(Deserialize)]
#[serde(tag = "control", rename_all = "snake_case", deny_unknown_fields)]
enum Control {
    ClickThrough { value: bool },
}

pub fn bind(path: &Path) -> io::Result<UnixListener> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let metadata = fs::symlink_metadata(dir)?;
    if !metadata.is_dir()
        || metadata.mode() & 0o777 != 0o700
        || metadata.uid() != unsafe { libc::geteuid() }
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "socket directory must be owned by this user with mode 0700: {}",
                dir.display()
            ),
        ));
    }
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_socket() => match UnixStream::connect(path) {
            Ok(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::AddrInUse,
                    "overlay socket is already active",
                ))
            }
            Err(err) if err.kind() == io::ErrorKind::ConnectionRefused => fs::remove_file(path)?,
            Err(err) => return Err(err),
        },
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "overlay socket path is not a socket",
            ))
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => (),
        Err(err) => return Err(err),
    }
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, Permissions::from_mode(0o600))?;
    Ok(listener)
}

pub fn serve(listener: UnixListener, app: AppHandle) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let app = app.clone();
        std::thread::spawn(move || {
            let _ = read_lines(BufReader::new(stream), |line| {
                if let Ok(Control::ClickThrough { value }) = serde_json::from_slice(line) {
                    let handle = app.clone();
                    let _ = app.run_on_main_thread(move || set_click_through(&handle, Some(value)));
                } else if let Ok(event) = serde_json::from_slice::<AgentEvent>(line) {
                    if event.schema_version == "1.0" {
                        app.state::<Mutex<Presentation>>()
                            .lock()
                            .unwrap()
                            .update(&app, Some(&event));
                    }
                }
            });
        });
    }
}

fn read_lines(mut reader: impl BufRead, mut handle: impl FnMut(&[u8])) -> io::Result<()> {
    let mut line = Vec::new();
    let mut oversized = false;
    loop {
        let buffer = reader.fill_buf()?;
        if buffer.is_empty() {
            return Ok(());
        }
        let newline = buffer.iter().position(|&byte| byte == b'\n');
        let len = newline.unwrap_or(buffer.len());
        oversized |= line.len() + len > MAX_LINE;
        if !oversized {
            line.extend_from_slice(&buffer[..len]);
        }
        reader.consume(len + usize::from(newline.is_some()));
        if newline.is_some() {
            if !oversized {
                handle(&line);
            }
            line.clear();
            oversized = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_lines_caps_and_drains_oversized_lines() {
        let input = [
            vec![b'x'; MAX_LINE],
            b"\n".to_vec(),
            vec![b'y'; MAX_LINE + 1],
            b"\nok\npartial".to_vec(),
        ]
        .concat();
        let mut lines = Vec::new();
        read_lines(BufReader::with_capacity(1024, input.as_slice()), |line| {
            lines.push(line.to_vec())
        })
        .unwrap();
        assert_eq!(lines, [vec![b'x'; MAX_LINE], b"ok".to_vec()]);
    }
}
