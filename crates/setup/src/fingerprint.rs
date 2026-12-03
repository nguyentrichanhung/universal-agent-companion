use sha2::{Digest, Sha256};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::{
    fs::File,
    io::{self, Read},
    path::PathBuf,
};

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
            let mut file = match File::open(path) {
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
            let mut data = Vec::new();
            file.read_to_end(&mut data)?;
            #[cfg(unix)]
            let mode = metadata.permissions().mode() & 0o7777;
            #[cfg(not(unix))]
            let mode = u32::from(metadata.permissions().readonly());
            Ok(Fingerprint {
                path: path.clone(),
                state: Some((format!("{:x}", Sha256::digest(data)), mode)),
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
