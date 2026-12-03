use std::{
    ffi::CString,
    fs::{File, OpenOptions},
    io::{self, Read},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{ffi::OsStrExt, fs::OpenOptionsExt},
    },
    path::{Path, PathBuf},
};

pub fn data_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|p| p.join("io.u2ac.companion"))
}
pub fn marketplace_dir() -> Option<PathBuf> {
    data_dir().map(|p| p.join("integrations/marketplace"))
}
pub fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|p| p.join(".codex")))
}
pub fn claude_config_dir() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|p| p.join(".claude")))
}
pub fn claude_settings() -> Option<PathBuf> {
    claude_config_dir().map(|dir| dir.join("settings.json"))
}

const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

pub(crate) fn open_config_dir(dir: &Path) -> io::Result<File> {
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(dir)
}

/// Open relative to the provider's config directory, without following a symlink
/// at either the directory or the candidate entry. O_NONBLOCK protects the open
/// from hanging on a FIFO before the file-type check is possible.
pub(crate) fn read_config(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let result = (|| {
        let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        let parent = open_config_dir(dir)?;
        let name = CString::new(name.as_bytes())?;
        let fd = unsafe {
            libc::openat(
                parent.as_raw_fd(),
                name.as_ptr(),
                libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let file = unsafe { File::from_raw_fd(fd) };
        let meta = file.metadata()?;
        if !meta.is_file() || meta.len() > MAX_CONFIG_BYTES {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut data = Vec::new();
        file.take(MAX_CONFIG_BYTES + 1).read_to_end(&mut data)?;
        if data.len() as u64 > MAX_CONFIG_BYTES {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(data)
    })();
    match result {
        Ok(data) => Ok(Some(data)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

pub(crate) fn read_codex_config(path: &Path) -> io::Result<toml::Table> {
    let Some(data) = read_config(path)? else {
        return Ok(toml::Table::new());
    };
    let text = std::str::from_utf8(&data).map_err(|_| io::ErrorKind::InvalidData)?;
    text.parse().map_err(|_| io::ErrorKind::InvalidData.into())
}
