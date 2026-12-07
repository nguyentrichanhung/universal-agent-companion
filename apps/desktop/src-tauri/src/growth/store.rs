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
const MIGRATION_MARKER: &str = "growth.legacy-checked";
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
            let mut saved = disk.read()?.as_deref().map(parse);
            let interrupted_recovery = saved.is_none() && disk.has_quarantine()?;
            let mut recovered_legacy = false;
            if let Some(path) = legacy {
                let migrated =
                    disk.migrate_legacy(path, saved.is_none() && !interrupted_recovery, || {
                        let mut data = GrowthData::new(now, rng);
                        data.record_recovery(now.unix_ms);
                        data
                    })?;
                if let Some((data, recovered)) = migrated {
                    saved = Some(Ok(data));
                    recovered_legacy = recovered;
                }
            }
            let missing = saved.is_none();
            let (data, recovered, write_warning) = match saved {
                Some(Ok(data)) => (data, false, false),
                invalid_or_missing => {
                    let mut data = GrowthData::new(now, rng);
                    let corrupt = invalid_or_missing.is_some();
                    let recovered = corrupt || interrupted_recovery;
                    if recovered {
                        data.record_recovery(now.unix_ms);
                    }
                    let failed = if corrupt {
                        disk.pending_quarantine = Some(now.unix_ms);
                        disk.finish_quarantine().is_err()
                    } else {
                        false
                    };
                    (data, recovered, failed)
                }
            };
            Ok(Self {
                data,
                disk: Some(disk),
                dirty: missing || recovered,
                last_attempt_ms: 0,
                recovery_warning: recovered || recovered_legacy,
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
    lock: File,
    pending_quarantine: Option<u64>,
}

impl Drop for Disk {
    fn drop(&mut self) {
        // A concurrent fork can keep the lock descriptor alive after we close ours.
        let _ = self.lock.unlock();
    }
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
            lock,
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

    fn migrate_legacy(
        &self,
        legacy: &Path,
        may_copy: bool,
        recover: impl FnOnce() -> GrowthData,
    ) -> io::Result<Option<(GrowthData, bool)>> {
        let marker = self.path.join(MIGRATION_MARKER);
        let mut migrated = None;
        if !existing_file(&marker)? {
            // Make the private directory durable even if its original creation was interrupted.
            File::open(self.path.join(".."))?.sync_all()?;
            if may_copy {
                if let Some(bytes) = read_save(legacy, false)? {
                    let (data, bytes, recovered) = match parse(&bytes) {
                        Ok(data) => (data, bytes, false),
                        Err(_) => {
                            // Leave the legacy file untouched and persist the recovery journal
                            // in the private save before sealing migration.
                            let data = recover();
                            let bytes = serialize(&data).map_err(invalid_data)?;
                            (data, bytes, true)
                        }
                    };
                    atomic_rename(&self.path.join(SAVE_FILE), &bytes, || Ok(()))?;
                    migrated = Some((data, recovered));
                }
            }
            // Never seal migration before the private copy is durable, even if this
            // process is resuming after a prior rename.
            sync_after_rename(&self.dir)?;
            atomic_rename(&marker, b"", || Ok(()))?;
        }
        // Seal even an existing marker before quarantine, in case a prior sync was interrupted.
        sync_after_rename(&self.dir)?;
        Ok(migrated)
    }

    fn has_quarantine(&self) -> io::Result<bool> {
        for entry in fs::read_dir(&self.path)? {
            let name = entry?.file_name();
            let name = name.as_encoded_bytes();
            if name.starts_with(b"growth.corrupt-") && name.ends_with(b".json") {
                return Ok(true);
            }
        }
        Ok(false)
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

    fn now() -> GrowthTime {
        GrowthTime {
            unix_ms: 1_786_521_600_000,
            day: chrono::NaiveDate::from_ymd_opt(2026, 8, 12).unwrap(),
            hour: 8,
        }
    }

    fn legacy_save(root: &Path) {
        let mut legacy = GrowthStore::open(Some(root), now(), &mut || 0.5);
        legacy.data_mut().nickname = "Mây".into();
        legacy.flush(0, true).unwrap();
    }

    #[test]
    fn store_releases_lock_even_if_a_child_still_has_the_descriptor() {
        let dir = TestDir::new();
        let disk = Disk::open(dir.path()).unwrap();
        // Model a concurrent fork that has not yet closed its inherited descriptor.
        let inherited = disk.lock.try_clone().unwrap();
        assert!(
            matches!(Disk::open(dir.path()), Err(err) if err.kind() == io::ErrorKind::WouldBlock)
        );
        drop(disk);
        let reopened = Disk::open(dir.path());
        drop(inherited);
        assert!(reopened.is_ok(), "{:?}", reopened.err());
    }

    #[test]
    fn app_data_unreadable_legacy_stays_ram_only_until_restart() {
        use std::os::unix::fs::symlink;

        let dir = TestDir::new();
        let root = dir.path();
        legacy_save(root);
        let legacy = root.join(SAVE_FILE);
        let original = root.join("original.json");
        fs::rename(&legacy, &original).unwrap();
        // The store refuses symlinks even when the test runs with elevated permissions.
        symlink(&original, &legacy).unwrap();

        let mut current = GrowthStore::open_app_data(Some(root), now(), &mut || 0.5);
        assert!(current.write_warning);
        assert!(current.flush(0, true).is_err());
        assert!(!root.join("growth").join(SAVE_FILE).exists());
        drop(current);

        let mut still_unreadable = GrowthStore::open_app_data(Some(root), now(), &mut || 0.5);
        assert!(still_unreadable.write_warning);
        assert!(!still_unreadable.recovery_warning());
        assert!(still_unreadable.flush(0, true).is_err());
        assert!(!root.join("growth").join(SAVE_FILE).exists());
        drop(still_unreadable);

        fs::rename(&original, &legacy).unwrap();
        let reopened = GrowthStore::open_app_data(Some(root), now(), &mut || 0.5);
        assert_eq!(reopened.data().nickname, "Mây");
    }

    #[test]
    fn app_data_malformed_legacy_recovery_survives_restart_without_a_flush() {
        use u2ac_companion_core::growth::JournalKind;

        let dir = TestDir::new();
        let root = dir.path();
        let legacy = root.join(SAVE_FILE);
        let malformed = b"{\"version\":";
        fs::write(&legacy, malformed).unwrap();

        let current = GrowthStore::open_app_data(Some(root), now(), &mut || 0.5);
        assert!(current.recovery_warning());
        assert!(!current.write_warning);
        assert_eq!(fs::read(&legacy).unwrap(), malformed);
        drop(current); // Stop before any scheduled write.

        let mut later = now();
        later.unix_ms += 1000;
        let mut reopened = GrowthStore::open_app_data(Some(root), later, &mut || 0.5);
        let recovery = reopened.data().journal.last().unwrap();
        assert_eq!(recovery.kind, JournalKind::Recovery);
        assert_eq!(recovery.at_ms, now().unix_ms);
        reopened.data_mut().nickname = "Mây".into();
        reopened.flush(0, true).unwrap();
        drop(reopened);

        let saved = GrowthStore::open_app_data(Some(root), later, &mut || 0.5);
        assert_eq!(saved.data().nickname, "Mây");
        assert_eq!(fs::read(legacy).unwrap(), malformed);
    }

    #[test]
    fn app_data_malformed_legacy_accepts_reset_and_import_without_a_flush() {
        for backup in [false, true] {
            let dir = TestDir::new();
            let root = dir.path();
            let legacy = root.join(SAVE_FILE);
            fs::write(&legacy, b"broken JSON").unwrap();

            let mut current = GrowthStore::open_app_data(Some(root), now(), &mut || 0.5);
            current.data_mut().nickname = "Old".into();
            let mut next = GrowthData::new(now(), &mut || 0.5);
            let expected = if backup { "Mây" } else { "" };
            next.nickname = expected.into();
            current.replace(next, now(), 0, backup).unwrap();
            drop(current);

            let reopened = GrowthStore::open_app_data(Some(root), now(), &mut || 0.5);
            assert_eq!(reopened.data().nickname, expected);
            assert!(reopened.data().journal.is_empty());
            assert_eq!(fs::read(legacy).unwrap(), b"broken JSON");
            drop(reopened);

            fs::remove_file(root.join("growth").join(SAVE_FILE)).unwrap();
            let missing = GrowthStore::open_app_data(Some(root), now(), &mut || 0.5);
            assert!(!missing.recovery_warning());
            assert!(missing.data().journal.is_empty());
        }
    }

    #[test]
    fn app_data_migration_is_durable_at_open_without_a_flush() {
        let dir = TestDir::new();
        let root = dir.path();
        legacy_save(root);
        let current = GrowthStore::open_app_data(Some(root), now(), &mut || 0.5);
        assert_eq!(current.data().nickname, "Mây");
        drop(current);

        assert_eq!(
            parse(&fs::read(root.join("growth").join(SAVE_FILE)).unwrap())
                .unwrap()
                .nickname,
            "Mây"
        );
    }

    #[test]
    fn app_data_missing_private_save_does_not_repeat_completed_migration() {
        let dir = TestDir::new();
        let root = dir.path();
        legacy_save(root);
        let mut current = GrowthStore::open_app_data(Some(root), now(), &mut || 0.5);
        current.flush(0, true).unwrap();
        drop(current);
        fs::remove_file(root.join("growth").join(SAVE_FILE)).unwrap();

        let reopened = GrowthStore::open_app_data(Some(root), now(), &mut || 0.5);
        assert_eq!(reopened.data().nickname, "");
    }

    #[test]
    fn app_data_restart_after_quarantine_recovers_without_replaying_legacy() {
        let dir = TestDir::new();
        let root = dir.path();
        legacy_save(root);
        let mut current = GrowthStore::open_app_data(Some(root), now(), &mut || 0.5);
        current
            .replace(GrowthData::new(now(), &mut || 0.5), now(), 0, false)
            .unwrap();
        drop(current);

        let private_save = root.join("growth").join(SAVE_FILE);
        fs::write(&private_save, b"corrupt after reset").unwrap();
        let recovering = GrowthStore::open_app_data(Some(root), now(), &mut || 0.5);
        assert!(recovering.recovery_warning());
        assert!(!private_save.exists());
        drop(recovering); // Simulate interruption after quarantine, before the first flush.

        let reopened = GrowthStore::open_app_data(Some(root), now(), &mut || 0.5);
        assert_eq!(reopened.data().nickname, "");
        assert!(reopened.recovery_warning());
        assert_eq!(
            reopened.data().journal.last().unwrap().kind,
            u2ac_companion_core::growth::JournalKind::Recovery
        );
    }

    #[test]
    fn app_data_quarantine_from_before_the_marker_also_blocks_legacy_replay() {
        let dir = TestDir::new();
        let root = dir.path();
        legacy_save(root);
        let private = root.join("growth");
        fs::create_dir(&private).unwrap();
        fs::write(
            private.join(format!("growth.corrupt-{}.json", now().unix_ms)),
            b"quarantined by an earlier build",
        )
        .unwrap();

        let reopened = GrowthStore::open_app_data(Some(root), now(), &mut || 0.5);
        assert_eq!(reopened.data().nickname, "");
        assert!(reopened.recovery_warning());
    }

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
