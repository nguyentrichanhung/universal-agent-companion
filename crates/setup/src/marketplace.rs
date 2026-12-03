#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);

fn private_dir(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    builder.mode(0o700);
    builder.create(path)
}
fn private_dir_all(path: &Path) -> io::Result<()> {
    if path.as_os_str().is_empty() || path.is_dir() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        private_dir_all(parent)?;
    }
    match private_dir(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists && path.is_dir() => Ok(()),
        Err(e) => Err(e),
    }
}
fn check_path(path: &Path) -> io::Result<()> {
    let data_dir = crate::paths::data_dir();
    let boundary = data_dir.as_deref().filter(|base| path.starts_with(base));
    for ancestor in path.ancestors() {
        match fs::symlink_metadata(ancestor) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "symlink in destination path",
                ))
            }
            Ok(_) => (),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
        if boundary == Some(ancestor) {
            break;
        }
    }
    Ok(())
}
fn copy_tree(src: &Path, dst: &Path, version: &str) -> io::Result<()> {
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let target = dst.join(entry.file_name());
        if ty.is_dir() {
            private_dir(&target)?;
            copy_tree(&entry.path(), &target, version)?;
        } else if ty.is_file() {
            let bytes = fs::read(entry.path())?;
            let bytes = match String::from_utf8(bytes) {
                Ok(s) => s.replace("@VERSION@", version).into_bytes(),
                Err(e) => e.into_bytes(),
            };
            fs::write(target, bytes)?;
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "unsupported template entry",
            ));
        }
    }
    Ok(())
}
fn unique(parent: &Path, label: &str) -> io::Result<PathBuf> {
    loop {
        let p = parent.join(format!(
            ".u2ac-{label}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match private_dir(&p) {
            Ok(()) => return Ok(p),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}
pub fn build(template: &Path, hook_bin: &Path, dest: &Path, version: &str) -> io::Result<()> {
    check_path(dest)?;
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    private_dir_all(parent)?;
    check_path(dest)?;
    let temp = unique(parent, "build")?;
    let result = (|| {
        copy_tree(template, &temp, version)?;
        let bin = temp.join("plugins/u2ac/bin");
        private_dir_all(&bin)?;
        #[cfg(unix)]
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o700))?;
        let target = bin.join("u2ac-hook");
        fs::copy(hook_bin, &target)?;
        #[cfg(unix)]
        fs::set_permissions(&target, fs::Permissions::from_mode(0o755))?;
        check_path(dest)?;
        if dest.exists() {
            if !dest.is_dir() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "destination is not a directory",
                ));
            }
            let backup = unique(parent, "old")?;
            fs::remove_dir(&backup)?;
            fs::rename(dest, &backup)?;
            if let Err(e) = fs::rename(&temp, dest) {
                let _ = fs::rename(&backup, dest);
                return Err(e);
            }
            fs::remove_dir_all(backup)?;
        } else {
            fs::rename(&temp, dest)?;
        }
        Ok(())
    })();
    if temp.exists() {
        let _ = fs::remove_dir_all(temp);
    }
    result
}
