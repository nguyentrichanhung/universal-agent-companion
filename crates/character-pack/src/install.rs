use crate::{
    dialogue::{self, MAX_DIALOGUE_BYTES},
    manifest::{load_manifest, PackManifest},
    validate_dir, voice, PackError, ValidPack, MAX_FILE_BYTES,
};
use std::{
    collections::BTreeSet,
    fs::{self, File, TryLockError},
    io::{self, Read},
    path::{Component, Path, PathBuf},
};
use uuid::Uuid;

pub const BUNDLED_ID: &str = "rose-chibi";
const LOCK: &str = ".import.lock";
const BUSY: &str = "đang có một lần nhập gói khác";
const INVALID_STORE: &str = "kho gói nhân vật không phải thư mục thật";
const INVALID_ID: &str = "tên gói không hợp lệ hoặc trùng gói đi kèm";

impl PackError {
    /// User-facing reason for an import failure, without paths or manifest input.
    pub fn install_message(&self) -> &str {
        match self {
            Self::File(_, reason) => reason,
            Self::Manifest(reason) if matches!(reason.as_str(), BUSY | INVALID_ID) => reason,
            Self::Manifest(_) => "Bản mô tả gói không hợp lệ",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackEntry {
    pub id: String,
    pub name: String,
    pub version: String,
}

impl From<PackManifest> for PackEntry {
    fn from(manifest: PackManifest) -> Self {
        Self {
            id: manifest.id,
            name: manifest.name,
            version: manifest.version,
        }
    }
}

fn installable_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id != BUNDLED_ID
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn install_pack(source: &Path, characters: &Path) -> Result<PackEntry, Vec<PackError>> {
    install_pack_then(source, characters, |_, entry| Ok(entry))
}

/// Prepare activation at the final path while holding the import lock. If it fails,
/// restore the prior directory before returning; only publish the new view on success.
pub fn install_pack_then<T>(
    source: &Path,
    characters: &Path,
    prepare: impl FnOnce(&Path, PackEntry) -> Result<T, Vec<PackError>>,
) -> Result<T, Vec<PackError>> {
    let store = open_store(characters).map_err(|e| file_error(characters, &e.to_string()))?;
    let characters = store.as_path();
    let _lock = lock_import(characters).map_err(|e| {
        if e.kind() == io::ErrorKind::WouldBlock {
            vec![PackError::Manifest(BUSY.into())]
        } else {
            file_error(characters, "không mở được khoá nhập gói")
        }
    })?;
    recover_locked(characters).map_err(|_| file_error(characters, "không khôi phục được gói"))?;

    let source = Source::open(source)
        .map_err(|_| file_error(source, "không mở được thư mục nguồn an toàn"))?;
    let (manifest, json) = read_manifest(&source).map_err(|e| vec![e])?;
    if !installable_id(&manifest.id) {
        return Err(vec![PackError::Manifest(INVALID_ID.into())]);
    }

    let nonce = Uuid::new_v4();
    let staging = characters.join(format!(".import-{nonce}"));
    create_private_dir(&staging).map_err(|_| file_error(&staging, "không tạo được thư mục tạm"))?;
    (|| {
        fs::write(staging.join("manifest.json"), json)
            .map_err(|_| file_error(&staging, "không chép được manifest"))?;
        let assets: BTreeSet<_> = crate::manifest::all_assets(&manifest)
            .map(|(_, asset)| Path::new(asset))
            .collect();
        for asset in assets {
            copy_asset(&source, asset, &staging, MAX_FILE_BYTES).map_err(|_| {
                file_error(asset, "không chép được ảnh an toàn hoặc ảnh vượt quá 4 MiB")
            })?;
        }
        if let Some(dialogue) = &manifest.dialogue {
            let path = Path::new(&dialogue.file);
            let error = |_| file_error(path, "không chép được thoại an toàn");
            copy_asset(&source, path, &staging, MAX_DIALOGUE_BYTES).map_err(error)?;
            // Read the staged dialogue so the copied clips match the metadata we publish.
            let staged_source = Source::open(&staging).map_err(error)?;
            let parsed =
                dialogue::load(&staged_source, path).map_err(|reason| file_error(path, &reason))?;
            let clips = voice::voice_paths(&parsed)?;
            copy_clips(&source, clips.iter().map(PathBuf::as_path), &staging)
                .map_err(|e| vec![e])?;
        }
        let pack = validate_dir(&staging)?;
        let target = characters.join(&pack.manifest.id);
        let backup = characters.join(format!(".old-{}-{nonce}", pack.manifest.id));
        let had_old = promote(&staging, &target, &backup)?;
        match prepare(&target, pack.manifest.into()) {
            Ok(value) => {
                if had_old {
                    discard_backup(&backup, &staging);
                }
                Ok(value)
            }
            Err(mut errors) => {
                // Move the rejected pack out of the way before restoring the old one.
                if fs::rename(&target, &staging).is_err()
                    || (had_old && fs::rename(&backup, &target).is_err())
                {
                    errors.extend(file_error(&target, "không hoàn tác được lần nhập gói"));
                }
                Err(errors)
            }
        }
    })()
    .map_err(|mut errors: Vec<PackError>| {
        if remove_entry(&staging).is_err_and(|e| e.kind() != io::ErrorKind::NotFound) {
            errors.extend(file_error(&staging, "không xoá được gói tạm"));
        }
        errors
    })
}

fn promote(staging: &Path, target: &Path, backup: &Path) -> Result<bool, Vec<PackError>> {
    let had_old = match fs::symlink_metadata(target) {
        Ok(_) => {
            fs::rename(target, backup)
                .map_err(|_| file_error(target, "không di chuyển được gói cũ"))?;
            true
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(_) => return Err(file_error(target, "không kiểm tra được gói cũ")),
    };
    if fs::rename(staging, target).is_err() {
        let mut errors = file_error(target, "không chuyển được gói mới vào chỗ");
        if had_old && fs::rename(backup, target).is_err() {
            errors.extend(file_error(backup, "không khôi phục được gói cũ"));
        }
        return Err(errors);
    }
    Ok(had_old)
}

pub fn list_packs(characters: &Path) -> Vec<PackEntry> {
    let Ok(entries) = open_store(characters).and_then(fs::read_dir) else {
        return Vec::new();
    };
    let mut packs: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let id = name.to_str()?;
            if !installable_id(id) || !entry.file_type().ok()?.is_dir() {
                return None;
            }
            let pack = validate_dir(&entry.path()).ok()?;
            let mut pack_entry = PackEntry::from(pack.manifest);
            pack_entry.id = id.into();
            Some(pack_entry)
        })
        .collect();
    packs.sort_by(|a: &PackEntry, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    packs
}

/// Recover backups and retry obsolete-tree cleanup without interfering with a live import.
/// Failures to discard obsolete entries do not prevent recovery or new imports.
pub fn recover(characters: &Path) -> io::Result<()> {
    let characters = open_store(characters)?;
    let _lock = lock_import(&characters)?;
    recover_locked(&characters)
}

/// Resolve an installed pack's directory without creating the store.
pub fn installed_pack_dir(characters: &Path, id: &str) -> io::Result<PathBuf> {
    if !installable_id(id) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, INVALID_ID));
    }
    store_path(characters, false).map(|path| path.join(id))
}

fn open_store(characters: &Path) -> io::Result<PathBuf> {
    store_path(characters, true)
}

fn store_path(characters: &Path, create: bool) -> io::Result<PathBuf> {
    // Inspect the final component itself, even with trailing slashes or `/.`.
    // Ancestors may be aliases (e.g. macOS /var -> /private/var).
    let path: PathBuf = characters.components().collect();
    let metadata = fs::symlink_metadata(&path).or_else(|e| {
        if !create || e.kind() != io::ErrorKind::NotFound {
            return Err(e);
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        match create_private_dir(&path) {
            Ok(()) => (),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e),
        }
        fs::symlink_metadata(&path)
    });
    let metadata =
        metadata.map_err(|e| io::Error::new(e.kind(), "không mở được kho gói nhân vật"))?;
    if !metadata.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotADirectory, INVALID_STORE));
    }
    Ok(path)
}

fn create_private_dir(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(false).create(path)
}

#[derive(Debug)]
struct ImportLock(File);

impl Drop for ImportLock {
    fn drop(&mut self) {
        // A concurrent fork can briefly keep the open description alive after close.
        let _ = self.0.unlock();
    }
}

fn lock_import(characters: &Path) -> io::Result<ImportLock> {
    let lock = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(characters.join(LOCK))?;
    lock.try_lock().map_err(|e| match e {
        TryLockError::WouldBlock => io::Error::new(io::ErrorKind::WouldBlock, BUSY),
        TryLockError::Error(e) => e,
    })?;
    Ok(ImportLock(lock))
}

fn recover_locked(characters: &Path) -> io::Result<()> {
    let entries = fs::read_dir(characters)?.collect::<io::Result<Vec<_>>>()?;
    for entry in entries {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let path = entry.path();
        if name.starts_with(".import-") {
            let _ = remove_entry(&path);
        } else if let Some(id) = backup_destination(&name) {
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let target = characters.join(id);
            match fs::symlink_metadata(&target) {
                Ok(meta) if meta.is_dir() => {
                    let trash = characters.join(format!(".import-{}", Uuid::new_v4()));
                    discard_backup(&path, &trash);
                }
                Ok(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        "không khôi phục được gói: đích không phải thư mục",
                    ))
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => fs::rename(path, target)?,
                Err(e) => return Err(e),
            }
        }
    }
    Ok(())
}

fn backup_destination(name: &str) -> Option<&str> {
    let name = name.strip_prefix(".old-")?;
    // The destination ID may contain hyphens, so split off the fixed-width UUID.
    let (id, suffix) = name.split_at_checked(name.len().checked_sub(37)?)?;
    let uuid = suffix.strip_prefix('-')?;
    (installable_id(id) && Uuid::parse_str(uuid).is_ok_and(|parsed| parsed.to_string() == uuid))
        .then_some(id)
}

fn discard_backup(backup: &Path, trash: &Path) {
    // Mark it disposable first so recovery never restores a partially deleted backup.
    if fs::rename(backup, trash).is_ok() {
        let _ = remove_entry(trash);
    }
}

fn remove_entry(path: &Path) -> io::Result<()> {
    if !fs::symlink_metadata(path)?.is_dir() {
        return fs::remove_file(path);
    }
    let result = fs::remove_dir_all(path);
    #[cfg(unix)]
    if matches!(&result, Err(e) if e.kind() == io::ErrorKind::PermissionDenied) {
        make_owned_dirs_removable(rustix::fs::CWD, path)?;
        return fs::remove_dir_all(path);
    }
    result
}

#[cfg(unix)]
fn make_owned_dirs_removable(
    parent: impl std::os::fd::AsFd,
    path: impl rustix::path::Arg,
) -> io::Result<()> {
    use rustix::fs::{fchmod, fstat, openat, statat, AtFlags, Dir, FileType, Mode, OFlags};
    use rustix::process::geteuid;

    // Open each directory without following links, and repair the opened inode only.
    let dir = openat(
        parent,
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let stat = fstat(&dir)?;
    let mode = Mode::from_raw_mode(stat.st_mode);
    if stat.st_uid == geteuid().as_raw() && !mode.contains(Mode::RWXU) {
        fchmod(&dir, mode | Mode::RWXU)?;
    }
    for entry in Dir::read_from(&dir)? {
        let entry = entry?;
        let name = entry.file_name();
        if matches!(name.to_bytes(), b"." | b"..") {
            continue;
        }
        if FileType::from_raw_mode(statat(&dir, name, AtFlags::SYMLINK_NOFOLLOW)?.st_mode)
            == FileType::Directory
        {
            make_owned_dirs_removable(&dir, name)?;
        }
    }
    Ok(())
}

fn file_error(path: &Path, reason: &str) -> Vec<PackError> {
    vec![PackError::File(path.into(), reason.into())]
}

fn read_manifest(source: &Source) -> Result<(PackManifest, String), PackError> {
    let path = Path::new("manifest.json");
    let read_error = |_| {
        PackError::File(
            path.into(),
            "không đọc được manifest an toàn hoặc manifest vượt quá 4 MiB".into(),
        )
    };
    let mut json = String::new();
    let file = source.open_file(path).map_err(read_error)?;
    if file
        .take(MAX_FILE_BYTES + 1)
        .read_to_string(&mut json)
        .map_err(read_error)? as u64
        > MAX_FILE_BYTES
    {
        return Err(read_error(unsafe_file()));
    }
    let manifest = load_manifest(&json).map_err(PackError::Manifest)?;
    Ok((manifest, json))
}

/// Copy only the validated pack's referenced files into an empty, private directory.
/// Validate the copy so a source edit cannot leave a broken snapshot ready to use.
pub fn copy_pack_snapshot(pack: &ValidPack, destination: &Path) -> io::Result<ValidPack> {
    let source = Source::open(&pack.dir)?;
    let dialogue = pack.manifest.dialogue.as_ref().map(|d| Path::new(&d.file));
    let mut clips = Vec::new();
    for path in &pack.files {
        let asset = path.strip_prefix(&pack.dir).map_err(io::Error::other)?;
        if asset.extension().is_some_and(|ext| ext == "mp3") {
            clips.push(asset);
        } else {
            let max = if Some(asset) == dialogue {
                MAX_DIALOGUE_BYTES
            } else {
                MAX_FILE_BYTES
            };
            copy_asset(&source, asset, destination, max)?;
        }
    }
    #[cfg(target_os = "linux")]
    let clips = voice::prefetch(&source, clips.iter().copied(), voice::MAX_CLIP_BYTES);
    copy_clips(&source, clips, destination)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    fs::write(
        destination.join("manifest.json"),
        serde_json::to_vec(&pack.manifest).map_err(io::Error::other)?,
    )?;
    validate_dir(destination).map_err(|_| io::ErrorKind::InvalidData.into())
}

fn copy_asset(source: &Source, asset: &Path, staging: &Path, max_bytes: u64) -> io::Result<()> {
    copy_open_file(source.open_file(asset)?, &staging.join(asset), max_bytes).map(|_| ())
}

fn copy_clips<'a>(
    source: &Source,
    paths: impl IntoIterator<Item = &'a Path>,
    staging: &Path,
) -> Result<(), PackError> {
    let mut remaining = voice::MAX_VOICE_BYTES;
    for path in paths {
        let bad_clip = |_| PackError::File(path.into(), voice::BAD_CLIP.into());
        let over_budget = || PackError::File("voice".into(), voice::VOICE_LIMIT.into());
        let (file, len) = voice::open_clip(source, path).map_err(bad_clip)?;
        if len > remaining {
            return Err(over_budget());
        }
        let copied = copy_open_file(
            file,
            &staging.join(path),
            remaining.min(voice::MAX_CLIP_BYTES),
        )
        .map_err(bad_clip)?;
        remaining -= copied;
    }
    Ok(())
}

fn copy_open_file(file: File, dest: &Path, max_bytes: u64) -> io::Result<u64> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut output = File::create(dest)?;
    let copied = io::copy(&mut file.take(max_bytes + 1), &mut output)?;
    if copied > max_bytes {
        return Err(unsafe_file());
    }
    Ok(copied)
}

pub(crate) struct Source {
    #[cfg(unix)]
    root: File,
    #[cfg(not(unix))]
    root: PathBuf,
}

impl Source {
    pub(crate) fn open(path: &Path) -> io::Result<Self> {
        #[cfg(unix)]
        let root = {
            use rustix::fs::{open, Mode, OFlags};
            let path: PathBuf = path.components().collect();
            File::from(open(
                path,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
            )?)
        };
        #[cfg(not(unix))]
        let root = crate::validate::pack_root(path).map_err(|_| unsafe_file())?;
        Ok(Self { root })
    }

    pub(crate) fn open_file(&self, path: &Path) -> io::Result<File> {
        #[cfg(unix)]
        let mut parent: Option<File> = None;
        #[cfg(not(unix))]
        let mut candidate = self.root.clone();
        let mut components = path.components().peekable();
        while let Some(component) = components.next() {
            let Component::Normal(part) = component else {
                return Err(unsafe_file());
            };
            if part.to_string_lossy().starts_with('.') {
                return Err(unsafe_file());
            }
            let last = components.peek().is_none();
            #[cfg(unix)]
            let file = {
                use rustix::fs::{openat, Mode, OFlags};
                // Resolve every component relative to an open directory, not a checked path.
                let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
                let flags = flags
                    | if last {
                        OFlags::NONBLOCK
                    } else {
                        OFlags::DIRECTORY
                    };
                let file = File::from(openat(
                    parent.as_ref().unwrap_or(&self.root),
                    part,
                    flags,
                    Mode::empty(),
                )?);
                if !last {
                    parent = Some(file);
                    continue;
                }
                file
            };
            #[cfg(not(unix))]
            let file = {
                candidate.push(part);
                let meta = fs::symlink_metadata(&candidate)?;
                if (!last && !meta.is_dir()) || (last && !meta.is_file()) {
                    return Err(unsafe_file());
                }
                if !last {
                    continue;
                }
                File::open(&candidate)?
            };
            let meta = file.metadata()?;
            return if meta.is_file() && meta.len() <= MAX_FILE_BYTES {
                Ok(file)
            } else {
                Err(unsafe_file())
            };
        }
        Err(unsafe_file())
    }
}

fn unsafe_file() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "tệp không an toàn hoặc vượt quá 4 MiB",
    )
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn import_lock_releases_even_with_a_duplicated_descriptor() {
        let dir = std::env::temp_dir().join(format!("u2ac-lock-{}", Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let lock = lock_import(&dir).unwrap();
        // Simulate the descriptor inherited by a child between fork and exec.
        let inherited = lock.0.try_clone().unwrap();
        drop(lock);
        let next = lock_import(&dir);
        drop(inherited);
        fs::remove_dir_all(dir).unwrap();
        assert!(next.is_ok(), "{next:?}");
    }

    #[test]
    fn failed_promotion_restores_backup() {
        let dir = std::env::temp_dir().join(format!("u2ac-rollback-{}", Uuid::new_v4()));
        let target = dir.join("demo-pack");
        let backup = dir.join(".old-test");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("marker"), b"old pack").unwrap();
        let result = promote(&dir.join("missing-staging"), &target, &backup);
        let marker = fs::read(target.join("marker"));
        let backup_exists = backup.exists();
        fs::remove_dir_all(dir).unwrap();
        assert!(result.is_err());
        assert_eq!(marker.unwrap(), b"old pack");
        assert!(!backup_exists);
    }
}
