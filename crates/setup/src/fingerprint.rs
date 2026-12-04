use sha2::{Digest, Sha256};
#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::{
    fs::OpenOptions,
    io::{self, Read},
    path::PathBuf,
};

const MAX_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint {
    pub path: PathBuf,
    pub state: Option<(String, u32)>,
}
/// Prefer `try_take` when failures need to be reported to the user.
pub fn take(paths: &[PathBuf]) -> Vec<Fingerprint> {
    try_take(paths).expect("cannot fingerprint config file")
}

/// Only a missing path is represented by `None`; all other I/O errors are returned.
pub fn try_take(paths: &[PathBuf]) -> io::Result<Vec<Fingerprint>> {
    paths
        .iter()
        .map(|path| {
            let mut options = OpenOptions::new();
            options.read(true);
            #[cfg(unix)]
            options.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
            let file = match options.open(path) {
                Ok(file) => file,
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    return Ok(Fingerprint {
                        path: path.clone(),
                        state: None,
                    })
                }
                Err(e) => return Err(e),
            };
            let metadata = file.metadata()?;
            if !metadata.is_file() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("not a regular file: {}", path.display()),
                ));
            }
            if metadata.len() > MAX_BYTES {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let mut hash = Sha256::new();
            if io::copy(&mut file.take(MAX_BYTES + 1), &mut hash)? > MAX_BYTES {
                return Err(io::ErrorKind::InvalidData.into());
            }
            #[cfg(unix)]
            let mode = metadata.permissions().mode() & 0o7777;
            #[cfg(not(unix))]
            let mode = u32::from(metadata.permissions().readonly());
            Ok(Fingerprint {
                path: path.clone(),
                state: Some((format!("{:x}", hash.finalize()), mode)),
            })
        })
        .collect()
}
pub fn changed(before: &[Fingerprint], after: &[Fingerprint]) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for item in before.iter().chain(after) {
        if !paths.contains(&item.path)
            && before
                .iter()
                .find(|x| x.path == item.path)
                .map(|x| &x.state)
                != after.iter().find(|x| x.path == item.path).map(|x| &x.state)
        {
            paths.push(item.path.clone());
        }
    }
    paths
}
