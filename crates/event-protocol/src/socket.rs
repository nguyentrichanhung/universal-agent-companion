use std::{
    fs::{self, DirBuilder, Permissions},
    io::{self, BufRead, Read},
    os::unix::{
        fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    time::Instant,
};

pub const MAX_LINE: usize = 64 * 1024;

pub fn parent_dir(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

pub fn private_dir_ok(dir: &Path) -> bool {
    fs::symlink_metadata(dir).is_ok_and(|meta| {
        meta.is_dir() && meta.mode() & 0o7777 == 0o700 && meta.uid() == unsafe { libc::geteuid() }
    })
}

/// Sender-side check: private parent dir and the endpoint is our own 0600 socket, not a symlink.
pub fn private_socket_ok(path: &Path) -> bool {
    private_socket_ok_for_uid(path, unsafe { libc::geteuid() })
}

fn private_socket_ok_for_uid(path: &Path, uid: u32) -> bool {
    private_dir_ok(parent_dir(path))
        && fs::symlink_metadata(path).is_ok_and(|meta| {
            meta.file_type().is_socket() && meta.uid() == uid && meta.mode() & 0o077 == 0
        })
}

pub fn bind(path: &Path) -> io::Result<UnixListener> {
    let dir = parent_dir(path);
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    if !private_dir_ok(dir) {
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
                    "socket is already active",
                ))
            }
            Err(err) if err.kind() == io::ErrorKind::ConnectionRefused => fs::remove_file(path)?,
            Err(err) => return Err(err),
        },
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "socket path is not a socket",
            ))
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => (),
        Err(err) => return Err(err),
    }
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, Permissions::from_mode(0o600))?;
    Ok(listener)
}

pub fn read_lines(reader: impl BufRead, mut handle: impl FnMut(&[u8])) -> io::Result<()> {
    try_read_lines(reader, |_, line| {
        handle(line);
        Ok(())
    })
}

/// Reads bounded lines and stops immediately if the handler fails.
pub fn try_read_lines<R: BufRead>(
    mut reader: R,
    mut handle: impl FnMut(&mut R, &[u8]) -> io::Result<()>,
) -> io::Result<()> {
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
                handle(&mut reader, &line)?;
            }
            line.clear();
            oversized = false;
        }
    }
}

pub fn socket_path() -> PathBuf {
    if let Some(value) = std::env::var_os("U2AC_SOCKET").filter(|v| !v.is_empty()) {
        return value.into();
    }
    if cfg!(target_os = "linux") {
        if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
            return PathBuf::from(dir).join("u2ac/ingress.sock");
        }
    }
    #[cfg(target_os = "macos")]
    if let Some(dir) = darwin_user_temp_dir() {
        return dir.join("u2ac/ingress.sock");
    }
    if cfg!(target_os = "macos") {
        if let Some(dir) = std::env::var_os("TMPDIR").filter(|v| !v.is_empty()) {
            return PathBuf::from(dir).join("u2ac/ingress.sock");
        }
    }
    PathBuf::from(format!("/tmp/u2ac-{}/ingress.sock", unsafe {
        libc::getuid()
    }))
}
/// Per-user temp dir from the OS (what launchd puts in TMPDIR), so a hook started by an
/// app whose environment lacks TMPDIR still finds the same socket as the companion.
#[cfg(target_os = "macos")]
fn darwin_user_temp_dir() -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let mut buf = vec![0u8; 1024];
    let len = unsafe {
        libc::confstr(
            libc::_CS_DARWIN_USER_TEMP_DIR,
            buf.as_mut_ptr().cast(),
            buf.len(),
        )
    };
    if len == 0 || len > buf.len() {
        return None;
    }
    buf.truncate(len - 1); // drop the trailing NUL
    Some(std::ffi::OsString::from_vec(buf).into())
}

/// Limits the total time a peer can spend sending a stream.
pub struct DeadlineReader {
    pub stream: UnixStream,
    pub until: Instant,
}

impl Read for DeadlineReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        match self.stream.set_read_timeout(Some(left)) {
            Ok(()) => {}
            // macOS may return EINVAL after the peer has closed.
            Err(err) if err.kind() == io::ErrorKind::InvalidInput => {}
            Err(err) => return Err(err),
        }
        self.stream.read(buf)
    }
}

#[cfg(target_os = "linux")]
pub fn peer_uid(stream: &UnixStream) -> io::Result<u32> {
    use std::os::fd::AsRawFd;
    let mut credentials: libc::ucred = unsafe { std::mem::zeroed() };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    let result = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut credentials as *mut libc::ucred).cast(),
            &mut len,
        )
    };
    if result == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(credentials.uid)
}

#[cfg(target_os = "macos")]
pub fn peer_uid(stream: &UnixStream) -> io::Result<u32> {
    use std::os::fd::AsRawFd;
    let mut uid = 0;
    let mut gid = 0;
    if unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) } == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(uid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufReader;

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
    #[test]
    fn rejects_existing_private_directory_owned_by_another_user() {
        let uid = unsafe { libc::geteuid() };
        // These system directories need not be readable to inspect their owner and mode.
        let found = ["/root", "/var/root", "/var/lib/private", "/home"]
            .into_iter()
            .map(Path::new)
            .find(|dir| {
                fs::symlink_metadata(dir).is_ok_and(|meta| {
                    meta.is_dir() && meta.mode() & 0o7777 == 0o700 && meta.uid() != uid
                })
            });
        if let Some(dir) = found {
            assert!(!private_dir_ok(dir));
            eprintln!("rejected foreign 0700 directory: {}", dir.display());
        } else {
            eprintln!("skipped: no foreign 0700 directory available");
        }
    }

    #[test]
    fn socket_owner_must_match_expected_uid() {
        let dir = std::env::temp_dir().join(format!("u2ac-owner-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::set_permissions(&dir, Permissions::from_mode(0o700)).unwrap();
        let path = dir.join("test.sock");
        let _listener = UnixListener::bind(&path).unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o600)).unwrap();
        let uid = unsafe { libc::geteuid() };
        assert!(private_socket_ok(&path));
        assert!(private_socket_ok_for_uid(&path, uid));
        assert!(!private_socket_ok_for_uid(&path, uid.wrapping_add(1)));
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn path_precedence() {
        let names = ["U2AC_SOCKET", "XDG_RUNTIME_DIR", "TMPDIR"];
        let saved = names.map(std::env::var_os);
        for n in names {
            std::env::remove_var(n);
        }
        #[cfg(target_os = "macos")]
        assert_eq!(
            super::socket_path(),
            super::darwin_user_temp_dir()
                .expect("confstr user temp dir")
                .join("u2ac/ingress.sock"),
            "macOS default must not depend on TMPDIR"
        );
        #[cfg(not(target_os = "macos"))]
        assert_eq!(
            super::socket_path(),
            std::path::PathBuf::from(format!("/tmp/u2ac-{}/ingress.sock", unsafe {
                libc::getuid()
            }))
        );
        std::env::set_var("XDG_RUNTIME_DIR", "/run/user/test");
        if cfg!(target_os = "linux") {
            assert_eq!(
                super::socket_path(),
                std::path::PathBuf::from("/run/user/test/u2ac/ingress.sock")
            );
        }
        std::env::set_var("U2AC_SOCKET", "custom.sock");
        assert_eq!(
            super::socket_path(),
            std::path::PathBuf::from("custom.sock")
        );
        for (n, v) in names.into_iter().zip(saved) {
            if let Some(v) = v {
                std::env::set_var(n, v);
            } else {
                std::env::remove_var(n);
            }
        }
    }
}
