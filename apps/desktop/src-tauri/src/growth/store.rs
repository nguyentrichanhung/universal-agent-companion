use super::portable::{parse, serialize, MAX_JSON_BYTES};
use std::{
    fs::{self, DirBuilder, File, Metadata, OpenOptions, Permissions},
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use u2ac_companion_core::growth::{GrowthData, GrowthTime};
use uuid::Uuid;

const SAVE_INTERVAL_MS: u64 = 10_000;
const SAVE_FILE: &str = "growth.json";
static WRITE_WARNING_SHOWN: AtomicBool = AtomicBool::new(false);

pub struct GrowthStore {
    data: GrowthData,
    disk: Option<Disk>,
    dirty: bool,
    last_attempt_ms: u64,
    recovery_warning: bool,
    write_warning: bool,
}

impl GrowthStore {
    pub fn open(dir: Option<&Path>, now: GrowthTime, rng: &mut impl FnMut() -> f64) -> Self {
        Self::open_with_legacy(dir, None, now, rng)
    }

    pub fn open_app_data(
        dir: Option<&Path>,
        now: GrowthTime,
        rng: &mut impl FnMut() -> f64,
    ) -> Self {
        let private = dir.map(|dir| dir.join("growth"));
        let legacy = dir.map(|dir| dir.join(SAVE_FILE));
        Self::open_with_legacy(private.as_deref(), legacy.as_deref(), now, rng)
    }

    fn open_with_legacy(
        dir: Option<&Path>,
        legacy: Option<&Path>,
        now: GrowthTime,
        rng: &mut impl FnMut() -> f64,
    ) -> Self {
        let start = dir.ok_or_else(unavailable).and_then(|dir| {
            let mut disk = Disk::open(dir)?;
            let bytes = disk.read()?;
            let (data, recovered, write_warning) = match bytes.as_deref().map(parse) {
                Some(Ok(data)) => (data, false, false),
                Some(Err(_)) => {
                    let mut data = GrowthData::new(now, rng);
                    data.record_recovery(now.unix_ms);
                    disk.pending_quarantine = Some(now.unix_ms);
                    let failed = disk.finish_quarantine().is_err();
                    (data, true, failed)
                }
                None => {
                    // Snapshot a valid legacy file without changing the root or legacy file.
                    // The new save is authoritative once written; the old copy remains a fallback
                    // until then, including if the app quits before its first flush.
                    let data = legacy
                        .and_then(|path| read_save(path, false).ok().flatten())
                        .and_then(|bytes| parse(&bytes).ok())
                        .unwrap_or_else(|| GrowthData::new(now, rng));
                    (data, false, false)
                }
            };
            Ok(Self {
                data,
                disk: Some(disk),
                dirty: bytes.is_none() || recovered,
                last_attempt_ms: 0,
                recovery_warning: recovered,
                write_warning,
            })
        });
        start.unwrap_or_else(|_| Self {
            data: GrowthData::new(now, rng),
            disk: None,
            dirty: true,
            last_attempt_ms: 0,
            recovery_warning: false,
            write_warning: true,
        })
    }

    pub fn data(&self) -> &GrowthData {
        &self.data
    }

    pub fn data_mut(&mut self) -> &mut GrowthData {
        self.dirty = true;
        &mut self.data
    }

    pub fn recovery_warning(&self) -> bool {
        self.recovery_warning
    }

    pub fn take_write_warning(&mut self) -> bool {
        std::mem::take(&mut self.write_warning)
            && !WRITE_WARNING_SHOWN.swap(true, Ordering::Relaxed)
    }

    pub fn flush(&mut self, monotonic_ms: u64, force: bool) -> io::Result<()> {
        if !self.dirty
            || (!force && monotonic_ms.saturating_sub(self.last_attempt_ms) < SAVE_INTERVAL_MS)
        {
            return Ok(());
        }
        self.last_attempt_ms = monotonic_ms;
        let result = (|| {
            let disk = self.disk.as_mut().ok_or_else(unavailable)?;
            disk.check_directory()?;
            disk.finish_quarantine()?;
            let bytes = serialize(&self.data).map_err(invalid_data)?;
            atomic_rename(&disk.path.join(SAVE_FILE), &bytes, || Ok(()))?;
            sync_after_rename(&disk.dir)?;
            self.dirty = false;
            Ok(())
        })();
        self.write_warning |= result.is_err();
        result
    }

    pub fn replace(
        &mut self,
        next: GrowthData,
        now: GrowthTime,
        monotonic_ms: u64,
        backup: bool,
    ) -> io::Result<()> {
        self.last_attempt_ms = monotonic_ms;
        let result = (|| {
            let bytes = serialize(&next).map_err(invalid_data)?;
            let disk = self.disk.as_mut().ok_or_else(unavailable)?;
            disk.check_directory()?;
            disk.finish_quarantine()?;
            if backup {
                let before = serialize(&self.data).map_err(invalid_data)?;
                let backup = disk.archive_path("before-import", now.unix_ms)?;
                atomic_rename(&backup, &before, || Ok(()))?;
                sync_after_rename(&disk.dir)?;
            }
            atomic_rename(&disk.path.join(SAVE_FILE), &bytes, || Ok(()))?;
            // Rename committed the new value even if the directory sync fails.
            self.data = next;
            self.dirty = true;
            sync_after_rename(&disk.dir)?;
            self.dirty = false;
            Ok(())
        })();
        self.write_warning |= result.is_err();
        result
    }
}

struct Disk {
    path: PathBuf,
    dir: File,
    _lock: File,
    pending_quarantine: Option<u64>,
}

impl Disk {
    fn open(path: &Path) -> io::Result<Self> {
        // Trailing slashes or `/.` would bypass O_NOFOLLOW on a symlink.
        let path: PathBuf = path.components().collect();
        create_private_dir(&path)?;
        let dir = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(&path)?;
        private_mode(&dir, 0o700)?;
        let lock_path = path.join("growth.lock");
        existing_file(&lock_path)?;
        let lock = private_file_options()
            .read(true)
            .write(true)
            .create(true)
            .open(lock_path)?;
        check_regular(&lock.metadata()?)?;
        private_mode(&lock, 0o600)?;
        // Never replace or unlink this inode while a writer may be using it.
        lock.try_lock()?;
        Ok(Self {
            path,
            dir,
            _lock: lock,
            pending_quarantine: None,
        })
    }

    fn check_directory(&self) -> io::Result<()> {
        let path = fs::symlink_metadata(&self.path)?;
        let opened = self.dir.metadata()?;
        if !path.is_dir() || path.ino() != opened.ino() || path.dev() != opened.dev() {
            return Err(invalid_data("growth directory changed"));
        }
        private_mode(&self.dir, 0o700)
    }

    fn read(&self) -> io::Result<Option<Vec<u8>>> {
        read_save(&self.path.join(SAVE_FILE), true)
    }

    fn archive_path(&self, kind: &str, unix_ms: u64) -> io::Result<PathBuf> {
        let candidate = self.path.join(format!("growth.{kind}-{unix_ms}.json"));
        // The lifetime lock serializes archive naming with other app instances.
        match fs::symlink_metadata(&candidate) {
            Ok(_) => Ok(self
                .path
                .join(format!("growth.{kind}-{unix_ms}-{}.json", Uuid::new_v4()))),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(candidate),
            Err(err) => Err(err),
        }
    }

    fn finish_quarantine(&mut self) -> io::Result<()> {
        let Some(unix_ms) = self.pending_quarantine else {
            return Ok(());
        };
        let source = self.path.join(SAVE_FILE);
        if existing_file(&source)? {
            open_private(&source)?.sync_all()?;
            let archive = self.archive_path("corrupt", unix_ms)?;
            fs::rename(&source, archive)?;
        }
        // On a sync failure after rename, retry the sync before creating a new save.
        sync_after_rename(&self.dir)?;
        self.pending_quarantine = None;
        Ok(())
    }
}

fn read_save(path: &Path, enforce_private_mode: bool) -> io::Result<Option<Vec<u8>>> {
    if !existing_file(path)? {
        return Ok(None);
    }
    let file = private_file_options().read(true).open(path)?;
    check_regular(&file.metadata()?)?;
    if enforce_private_mode {
        private_mode(&file, 0o600)?;
    }
    let mut bytes = Vec::new();
    file.take(MAX_JSON_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

fn create_private_dir(path: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.mode(0o700);
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let result = match builder.create(path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound && parent != path => {
            create_private_dir(parent)?;
            builder.create(path)
        }
        result => result,
    };
    match result {
        Ok(()) => File::open(parent)?.sync_all(),
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(err) => Err(err),
    }
}

fn private_file_options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    options
}

fn private_mode(file: &File, expected: u32) -> io::Result<()> {
    if file.metadata()?.permissions().mode() & 0o7777 != expected {
        file.set_permissions(Permissions::from_mode(expected))?;
    }
    Ok(())
}

fn check_regular(meta: &Metadata) -> io::Result<()> {
    if !meta.is_file() || meta.nlink() != 1 {
        return Err(invalid_data("not a private regular growth file"));
    }
    Ok(())
}

fn existing_file(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            check_regular(&meta)?;
            Ok(true)
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err),
    }
}

fn open_private(path: &Path) -> io::Result<File> {
    let file = private_file_options().read(true).open(path)?;
    check_regular(&file.metadata()?)?;
    private_mode(&file, 0o600)?;
    Ok(file)
}

fn atomic_rename(
    path: &Path,
    bytes: &[u8],
    before_rename: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let temp = path.with_file_name(format!(".growth-{}.tmp", Uuid::new_v4()));
    let mut file = private_file_options()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let result = (|| {
        private_mode(&file, 0o600)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        existing_file(path)?;
        before_rename()?;
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn sync_after_rename(dir: &File) -> io::Result<()> {
    dir.sync_all().map_err(|err| {
        io::Error::new(
            err.kind(),
            format!("growth rename completed but durability is uncertain: {err}"),
        )
    })
}

fn invalid_data(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn unavailable() -> io::Error {
    io::Error::other("growth storage unavailable for this session")
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    #[test]
    fn pre_rename_failure_keeps_previous_file_and_removes_temp() {
        let dir = TestDir::new();
        let path = dir.path().join("growth.json");
        fs::write(&path, b"previous file").unwrap();
        let result = atomic_rename(&path, b"next file", || Err(io::Error::other("injected")));
        assert!(result.is_err());
        assert_eq!(fs::read(path).unwrap(), b"previous file");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
