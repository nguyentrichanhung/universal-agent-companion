use sha2::{Digest, Sha256};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::{fs, path::PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint {
    pub path: PathBuf,
    pub state: Option<(String, u32)>,
}
pub fn take(paths: &[PathBuf]) -> Vec<Fingerprint> {
    paths
        .iter()
        .map(|path| {
            let state = (|| {
                let data = fs::read(path).ok()?;
                let metadata = fs::metadata(path).ok()?;
                #[cfg(unix)]
                let mode = metadata.permissions().mode() & 0o7777;
                #[cfg(not(unix))]
                let mode = u32::from(metadata.permissions().readonly());
                Some((format!("{:x}", Sha256::digest(data)), mode))
            })();
            Fingerprint {
                path: path.clone(),
                state,
            }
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
