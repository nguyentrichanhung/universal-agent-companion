use std::{
    ffi::{CStr, CString, OsStr},
    fs::{self, File},
    io::{self, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{ffi::OsStrExt, fs::MetadataExt},
    },
    path::{Component, Path},
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
fn name(s: &OsStr) -> io::Result<CString> {
    CString::new(s.as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "NUL in path"))
}
fn cvt(n: libc::c_int) -> io::Result<libc::c_int> {
    if n < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(n)
    }
}
fn open_dir_at(parent: libc::c_int, n: &CStr) -> io::Result<File> {
    let fd = cvt(unsafe {
        libc::openat(
            parent,
            n.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    })?;
    Ok(unsafe { File::from_raw_fd(fd) })
}
fn mkdir_at(parent: libc::c_int, n: &CStr) -> io::Result<()> {
    cvt(unsafe { libc::mkdirat(parent, n.as_ptr(), 0o700) }).map(|_| ())
}
fn secure(meta: &fs::Metadata, private: bool) -> io::Result<()> {
    let uid = unsafe { libc::geteuid() };
    let mode = meta.mode();
    let owned = meta.uid() == uid;
    // Root-owned sticky directories (e.g. /tmp) cannot be used to replace our owned child.
    let safe_root = meta.uid() == 0 && (mode & 0o022 == 0 || mode & 0o1000 != 0);
    if (private && (!owned || mode & 0o077 != 0))
        || (!private && !(owned && mode & 0o022 == 0 || safe_root))
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unsafe marketplace parent",
        ));
    }
    Ok(())
}
fn open_parent(path: &Path, create: bool) -> io::Result<File> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    let app_depth = crate::paths::data_dir()
        .filter(|base| absolute.starts_with(base))
        .map(|base| base.components().count());
    let parts: Vec<_> = absolute.components().collect();
    let mut dir = File::open("/")?;
    secure(&dir.metadata()?, false)?;
    for (i, part) in parts.iter().enumerate() {
        let n = match part {
            Component::RootDir | Component::CurDir => continue,
            Component::Normal(s) => name(s)?,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "invalid destination path",
                ))
            }
        };
        let next = match open_dir_at(dir.as_raw_fd(), &n) {
            Ok(d) => d,
            Err(e) if create && e.kind() == io::ErrorKind::NotFound => {
                mkdir_at(dir.as_raw_fd(), &n)?;
                open_dir_at(dir.as_raw_fd(), &n)?
            }
            Err(e) => return Err(e),
        };
        let meta = next.metadata()?;
        let depth = i + 1;
        if app_depth == Some(depth) {
            // P1 shares this directory. It need not be private, but it must be ours.
            // P1 creates it under the user's umask (0775 on Ubuntu): drop group write on
            // our own directory via the fd we hold; anything writable by others is refused.
            let owned = meta.uid() == unsafe { libc::geteuid() };
            let mut mode = meta.mode() & 0o7777;
            // Only our own primary group (Ubuntu user-private group): chmod by a non-member
            // would silently clear setgid on Linux.
            if owned && mode & 0o022 == 0o020 && meta.gid() == unsafe { libc::getegid() } {
                let tightened = (mode & !0o020) as libc::mode_t;
                if unsafe { libc::fchmod(next.as_raw_fd(), tightened) } == 0 {
                    mode = next.metadata()?.mode() & 0o7777;
                }
            }
            if !owned || mode & 0o022 != 0 {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "unsafe app data directory",
                ));
            }
        } else {
            secure(
                &meta,
                app_depth.is_some_and(|d| depth > d) || depth == parts.len(),
            )?;
        }
        dir = next;
    }
    Ok(dir)
}
fn write_at(dir: &File, n: &CStr, bytes: &[u8], mode: u32) -> io::Result<()> {
    let fd = cvt(unsafe {
        libc::openat(
            dir.as_raw_fd(),
            n.as_ptr(),
            libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            mode as libc::c_uint,
        )
    })?;
    let mut file = unsafe { File::from_raw_fd(fd) };
    cvt(unsafe { libc::fchmod(file.as_raw_fd(), mode as libc::mode_t) })?;
    file.write_all(bytes)
}
fn copy_tree(src: &Path, dst: &File, version: &str) -> io::Result<()> {
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let n = name(&entry.file_name())?;
        if ty.is_dir() {
            mkdir_at(dst.as_raw_fd(), &n)?;
            let child = open_dir_at(dst.as_raw_fd(), &n)?;
            copy_tree(&entry.path(), &child, version)?;
        } else if ty.is_file() {
            let bytes = fs::read(entry.path())?;
            let bytes = match String::from_utf8(bytes) {
                Ok(s) => s.replace("@VERSION@", version).into_bytes(),
                Err(e) => e.into_bytes(),
            };
            write_at(dst, &n, &bytes, 0o644)?;
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "unsupported template entry",
            ));
        }
    }
    Ok(())
}
fn child_dir(parent: &File, s: &str) -> io::Result<File> {
    let n = name(OsStr::new(s))?;
    match mkdir_at(parent.as_raw_fd(), &n) {
        Ok(()) => (),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
        Err(e) => return Err(e),
    }
    open_dir_at(parent.as_raw_fd(), &n)
}
// Enumerate the opened directory rather than resolving its path again.
pub(crate) fn for_each_entry(
    dir: &File,
    mut visit: impl FnMut(&CStr) -> io::Result<()>,
) -> io::Result<()> {
    let fd = cvt(unsafe { libc::fcntl(dir.as_raw_fd(), libc::F_DUPFD_CLOEXEC, 0) })?;
    let stream = unsafe { libc::fdopendir(fd) };
    if stream.is_null() {
        unsafe {
            libc::close(fd);
        }
        return Err(io::Error::last_os_error());
    }
    let result = (|| {
        loop {
            // POSIX readdir reports EOF and errors through errno.
            #[cfg(target_os = "linux")]
            unsafe {
                *libc::__errno_location() = 0;
            }
            #[cfg(target_os = "macos")]
            unsafe {
                *libc::__error() = 0;
            }
            let entry = unsafe { libc::readdir(stream) };
            if entry.is_null() {
                let e = io::Error::last_os_error();
                if e.raw_os_error() != Some(0) {
                    return Err(e);
                }
                break;
            }
            let n = unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) };
            if n.to_bytes() == b"." || n.to_bytes() == b".." {
                continue;
            }
            visit(n)?;
        }
        Ok(())
    })();
    unsafe {
        libc::closedir(stream);
    }
    result
}

fn remove_tree_at(parent: &File, n: &CStr) -> io::Result<()> {
    let dir = open_dir_at(parent.as_raw_fd(), n)?;
    for_each_entry(&dir, |n| {
        let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
        cvt(unsafe {
            libc::fstatat(
                dir.as_raw_fd(),
                n.as_ptr(),
                st.as_mut_ptr(),
                libc::AT_SYMLINK_NOFOLLOW,
            )
        })?;
        let st = unsafe { st.assume_init() };
        if st.st_mode & libc::S_IFMT == libc::S_IFDIR {
            remove_tree_at(&dir, n)?;
        } else {
            cvt(unsafe { libc::unlinkat(dir.as_raw_fd(), n.as_ptr(), 0) })?;
        }
        Ok(())
    })?;
    cvt(unsafe { libc::unlinkat(parent.as_raw_fd(), n.as_ptr(), libc::AT_REMOVEDIR) })?;
    Ok(())
}
fn publish(parent: &File, old: &CStr, dest: &CStr, exchange: bool) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    let rc = unsafe {
        libc::renameat2(
            parent.as_raw_fd(),
            old.as_ptr(),
            parent.as_raw_fd(),
            dest.as_ptr(),
            if exchange {
                libc::RENAME_EXCHANGE
            } else {
                libc::RENAME_NOREPLACE
            },
        )
    };
    #[cfg(target_os = "macos")]
    let rc = unsafe {
        libc::renameatx_np(
            parent.as_raw_fd(),
            old.as_ptr(),
            parent.as_raw_fd(),
            dest.as_ptr(),
            if exchange {
                libc::RENAME_SWAP
            } else {
                libc::RENAME_EXCL
            },
        )
    };
    cvt(rc).map(|_| ())
}
pub fn build(template: &Path, hook_bin: &Path, dest: &Path, version: &str) -> io::Result<()> {
    let base = dest
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid destination"))?;
    let dest_name = name(base)?;
    let parent = open_parent(dest.parent().unwrap_or(Path::new(".")), true)?;
    let temp = loop {
        let n = name(OsStr::new(&format!(
            ".u2ac-build-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        )))?;
        match mkdir_at(parent.as_raw_fd(), &n) {
            Ok(()) => break n,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let result = (|| {
        let stage = open_dir_at(parent.as_raw_fd(), &temp)?;
        copy_tree(template, &stage, version)?;
        let plugins = child_dir(&stage, "plugins")?;
        let plugin = child_dir(&plugins, "u2ac")?;
        let bin = child_dir(&plugin, "bin")?;
        write_at(
            &bin,
            &name(OsStr::new("u2ac-hook"))?,
            &fs::read(hook_bin)?,
            0o755,
        )?;
        let exchange = match open_dir_at(parent.as_raw_fd(), &dest_name) {
            Ok(d) => {
                secure(&d.metadata()?, true)?;
                true
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => false,
            Err(e) => return Err(e),
        };
        publish(&parent, &temp, &dest_name, exchange)?;
        if exchange {
            remove_tree_at(&parent, &temp)?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = remove_tree_at(&parent, &temp);
    }
    result
}

/// Remove a published marketplace without following symlinks or creating parents.
pub(crate) fn remove(dest: &Path) -> io::Result<()> {
    let base = dest.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let result = (|| {
        let parent = open_parent(dest.parent().unwrap_or(Path::new(".")), false)?;
        let name = name(base)?;
        secure(&open_dir_at(parent.as_raw_fd(), &name)?.metadata()?, true)?;
        remove_tree_at(&parent, &name)
    })();
    match result {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}
