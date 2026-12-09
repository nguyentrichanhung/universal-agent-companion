use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tauri_plugin_dialog::FilePath;
use u2ac_character_pack::{
    dialogue::Dialogue,
    install::{copy_pack_snapshot, install_pack_then},
    installed_pack_dir, list_packs, validate_dir, PackEntry, PackError, PackView, ValidPack,
    BUNDLED_ID,
};

pub use u2ac_character_pack::pack_view;

pub const ASSET_ERROR: &str = "Không mở được ảnh của gói nhân vật";

const SNAPSHOT_PREFIX: &str = ".pack-views-";
/// A replaced snapshot stays this long: windows may still load its images until they
/// have handled the pack event.
const SNAPSHOT_GRACE: std::time::Duration = std::time::Duration::from_secs(60);
const MAX_SNAPSHOTS: usize = 8;
pub const TOO_FAST: &str = "Đổi gói quá nhanh; hãy thử lại sau ít phút";

/// Published snapshot dirs, oldest first, with the time each was replaced.
type Published = std::collections::VecDeque<(PathBuf, Option<std::time::Instant>)>;

pub struct PackSnapshots(PathBuf, std::sync::Mutex<Published>, std::time::Duration);

impl PackSnapshots {
    pub fn new(data_dir: &Path) -> io::Result<Self> {
        Self::with_grace(data_dir, SNAPSHOT_GRACE)
    }

    fn with_grace(data_dir: &Path, grace: std::time::Duration) -> io::Result<Self> {
        fs::create_dir_all(data_dir)?;
        reclaim_dead_sessions(data_dir);
        let dir = data_dir.join(format!(
            "{SNAPSHOT_PREFIX}{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&dir)?;
        Ok(Self(dir, Default::default(), grace))
    }

    pub fn prepare_view(
        &self,
        pack: &ValidPack,
        prepare: impl FnOnce(&ValidPack) -> Result<PackView, &'static str>,
    ) -> Result<PackView, &'static str> {
        {
            let mut published = self.1.lock().unwrap();
            let grace = self.2;
            // A dir that could not be removed stays tracked, so it still counts toward the cap.
            published.retain(|(old, replaced)| {
                !replaced.is_some_and(|at| at.elapsed() >= grace)
                    || fs::remove_dir_all(old).is_err() && old.exists()
            });
            // Never delete a snapshot a window may still read: refuse instead.
            if published.len() >= MAX_SNAPSHOTS {
                return Err(TOO_FAST);
            }
        }
        let dir = self.0.join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&dir).map_err(|_| ASSET_ERROR)?;
        let result = copy_pack_snapshot(pack, &dir)
            .map_err(|_| ASSET_ERROR)
            .and_then(|snapshot| prepare(&snapshot));
        if result.is_err() {
            let _ = fs::remove_dir_all(dir);
            return result;
        }
        // Success means the selection is saved; start the grace period of the outgoing view.
        let mut published = self.1.lock().unwrap();
        if let Some((_, replaced)) = published.back_mut() {
            *replaced = Some(std::time::Instant::now());
        }
        published.push_back((dir, None));
        result
    }

    pub fn cleanup(&self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Removes snapshot roots left by companions that are no longer running.
fn reclaim_dead_sessions(data_dir: &Path) {
    let Ok(entries) = fs::read_dir(data_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(rest) = name.to_str().and_then(|n| n.strip_prefix(SNAPSHOT_PREFIX)) else {
            continue;
        };
        // Only exact `<pid>-<uuid>` roots are ours to reclaim.
        let Some(pid) = rest.split_once('-').and_then(|(pid, id)| {
            let pid = pid.parse::<i32>().ok().filter(|pid| *pid > 0)?;
            let id = uuid::Uuid::try_parse(id).ok()?;
            // Exactly the name PackSnapshots::new generates, nothing else.
            (rest == format!("{pid}-{id}")).then_some(pid)
        }) else {
            continue;
        };
        if !process_alive(pid) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

fn process_alive(pid: i32) -> bool {
    // EPERM still means the process exists.
    pid > 0
        && (unsafe { libc::kill(pid, 0) } == 0
            || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM))
}

/// Returns the warnings alone if no candidate validates, including the bundled pack.
pub fn select_pack(
    env_dir: Option<&Path>,
    data_dir: &Path,
    active: Option<&str>,
    bundled: &Path,
) -> Result<(ValidPack, Vec<String>), Vec<String>> {
    select_pack_with_bundled(env_dir, data_dir, active, || validate_dir(bundled))
}

pub fn select_pack_with_bundled(
    env_dir: Option<&Path>,
    data_dir: &Path,
    active: Option<&str>,
    bundled: impl FnOnce() -> Result<ValidPack, Vec<PackError>>,
) -> Result<(ValidPack, Vec<String>), Vec<String>> {
    let mut warnings = Vec::new();
    if let Some(dir) = env_dir {
        if let Some(pack) = candidate(validate_dir(dir), "Gói nhân vật thử nghiệm", &mut warnings)
        {
            return Ok((pack, warnings));
        }
    }
    if let Some(id) = active.filter(|id| *id != BUNDLED_ID) {
        match installed_pack(&data_dir.join("characters"), id, usize::MAX) {
            Ok(pack) => return Ok((pack, warnings)),
            Err(reasons) => warnings.extend(
                reasons
                    .into_iter()
                    .map(|reason| format!("Gói nhân vật đã chọn: {reason}")),
            ),
        }
    }
    match candidate(bundled(), "Gói nhân vật đi kèm", &mut warnings) {
        Some(pack) => Ok((pack, warnings)),
        None => Err(warnings),
    }
}

fn candidate(
    result: Result<ValidPack, Vec<PackError>>,
    label: &str,
    warnings: &mut Vec<String>,
) -> Option<ValidPack> {
    match result {
        Ok(pack) => Some(pack),
        Err(errors) => {
            warnings.extend(
                user_reasons(&errors, usize::MAX)
                    .into_iter()
                    .map(|reason| format!("{label}: {reason}")),
            );
            None
        }
    }
}

pub fn user_reasons(errors: &[PackError], max: usize) -> Vec<String> {
    let mut reasons = Vec::new();
    for error in errors {
        if reasons.len() == max {
            break;
        }
        // The installer exposes controlled messages, never the file path or manifest input.
        let reason = error.install_message();
        if !reasons.iter().any(|existing| existing == reason) {
            reasons.push(reason.to_owned());
        }
    }
    reasons
}

pub fn asset_url(path: &Path, url: String, version: u64) -> String {
    // The bundled Linux media source treats a query as part of the filename.
    // Voice clips already have unique URLs because each snapshot has its own path.
    if path.extension().is_some_and(|ext| ext == "mp3") {
        url
    } else {
        format!("{url}?v={version}")
    }
}

/// Reverse only an exact audio URL we issued for the current validated pack.
pub fn voice_clip_path(dialogue: &Dialogue, url: &str) -> Option<PathBuf> {
    if !dialogue
        .lines
        .values()
        .flatten()
        .filter_map(|line| line.audio.as_ref())
        .any(|audio| audio.anh == url || audio.chi == url)
    {
        return None;
    }
    // Tauri convert_file_src puts the escaped path after a single slash, on all platforms.
    let uri = url.parse::<tauri::http::Uri>().ok()?;
    let encoded = uri.path().strip_prefix('/')?;
    let path = percent_encoding::percent_decode_str(encoded)
        .decode_utf8()
        .ok()?;
    Some(PathBuf::from(path.into_owned()))
}

pub fn revalidate(path: &Path) -> Result<ValidPack, Vec<String>> {
    validate_dir(path).map_err(|errors| user_reasons(&errors, 3))
}

pub fn switch_target(characters: &Path, id: &str) -> Result<ValidPack, Vec<String>> {
    installed_pack(characters, id, 3)
}

fn installed_pack(
    characters: &Path,
    id: &str,
    max_reasons: usize,
) -> Result<ValidPack, Vec<String>> {
    let dir = installed_pack_dir(characters, id).map_err(|error| vec![error.to_string()])?;
    let mut pack = validate_dir(&dir).map_err(|errors| user_reasons(&errors, max_reasons))?;
    // Legacy installs may have a different manifest ID; prefs and tray rows identify the directory.
    pack.manifest.id = id.to_owned();
    Ok(pack)
}

pub fn install_selected_folder(
    selected: Option<FilePath>,
    characters: Option<&Path>,
    prepare: impl FnOnce(&ValidPack) -> Result<PackView, &'static str>,
) -> Option<Result<PackView, Vec<String>>> {
    selected.map(|folder| {
        let characters =
            characters.ok_or_else(|| vec!["Không mở được thư mục gói nhân vật".into()])?;
        let source = folder
            .into_path()
            .map_err(|_| vec!["Không mở được thư mục đã chọn".into()])?;
        install_pack_then(&source, characters, |dir, entry| {
            let pack = validate_dir(dir)?;
            if pack.manifest.id != entry.id {
                return Err(vec![PackError::File(
                    dir.into(),
                    "Tên gói không khớp với thư mục đã cài".into(),
                )]);
            }
            prepare(&pack).map_err(|reason| vec![PackError::File(dir.into(), reason.into())])
        })
        .map_err(|errors| user_reasons(&errors, 3))
    })
}

pub fn publish_switch(
    imported: bool,
    result: Result<PackView, Vec<String>>,
    publish: impl FnOnce(PackView),
) -> String {
    match result {
        Ok(view) => {
            let message = if imported {
                "Đã nhập và chuyển sang"
            } else {
                "Đã chuyển sang"
            };
            let notice = format!("{message} {}", view.name);
            publish(view);
            notice
        }
        Err(reasons) => {
            let message = if imported {
                "Không nhập được gói"
            } else {
                "Không chuyển sang được gói"
            };
            format!("{message}: {}", reasons.join("; "))
        }
    }
}

pub fn menu_entry(pack: &ValidPack) -> PackEntry {
    PackEntry {
        id: pack.manifest.id.clone(),
        name: pack.manifest.name.clone(),
        version: pack.manifest.version.clone(),
    }
}

pub fn menu_entries(characters: Option<&Path>, bundled: Option<&PackEntry>) -> Vec<PackEntry> {
    let mut entries = characters.map(list_packs).unwrap_or_default();
    entries.retain(|entry| entry.id != BUNDLED_ID);
    entries.extend(bundled.cloned());
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;
    use std::time::Duration;
    use u2ac_character_pack::{install_pack, recover};

    #[test]
    fn installed_copy_of_bundled_id_is_hidden_and_bundled_wins() {
        let data = TestDir::new();
        let characters = data.path().join("characters");
        let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../characters/rose-chibi");
        // Model an install left by an older version, bypassing today's reserved-ID check.
        let installed = characters.join("rose-chibi");
        fs::create_dir(&characters).unwrap();
        assert!(std::process::Command::new("cp")
            .arg("-R")
            .args([&bundled, &installed])
            .status()
            .unwrap()
            .success());

        let (pack, warnings) = select_pack(None, data.path(), Some(BUNDLED_ID), &bundled).unwrap();
        let entries = menu_entries(Some(&characters), Some(&menu_entry(&pack)));
        assert_eq!(entries.iter().filter(|e| e.id == BUNDLED_ID).count(), 1);
        assert_eq!(pack.dir, bundled.canonicalize().unwrap());
        assert!(warnings.is_empty());
        assert!(installed.join("manifest.json").is_file());
    }

    #[test]
    fn user_reasons_hide_paths_and_cap() {
        let reasons = [
            "không tìm thấy tệp",
            "không có quyền truy cập",
            "vượt quá 4 MiB",
            "không đọc được thư mục",
            "không đọc được ảnh",
        ];
        let errors = reasons[..1]
            .iter()
            .chain(&reasons)
            .map(|reason| PackError::File("/private/gói/ảnh.png".into(), (*reason).into()))
            .collect::<Vec<_>>();
        let displayed = user_reasons(&errors, 3);
        assert_eq!(displayed, reasons[..3]);
        assert!(displayed.iter().all(|reason| !reason.contains('/')));
        assert!(user_reasons(&errors, 0).is_empty());
    }

    #[test]
    fn asset_urls_change_on_each_load() {
        let url = "asset://localhost/a.png";
        let path = Path::new("a.png");
        assert_eq!(
            asset_url(path, url.into(), 1),
            "asset://localhost/a.png?v=1"
        );
        assert_ne!(
            asset_url(path, url.into(), 1),
            asset_url(path, url.into(), 2)
        );
    }

    #[test]
    fn voice_asset_url_preserves_the_encoded_snapshot_path_without_a_query() {
        let url = "asset://localhost/%2Fsnapshot%2Fvoice%2Fanh%2Fclip%20%231.mp3";
        assert_eq!(asset_url(Path::new("clip #1.mp3"), url.into(), 1), url);
    }

    #[test]
    fn voice_grant_accepts_only_exact_current_audio_urls() {
        let linux = "asset://localhost/%2Fsnapshot%2Fvoice%2Fanh%2Fclip%20%231.mp3";
        let windows = "http://asset.localhost/C%3A%5Csnapshot%5Cvoice%5Cchi%5Cclip.mp3";
        let dialogue: Dialogue = serde_json::from_value(serde_json::json!({
            "schema_version": "1.0",
            "address": {"default": "anh", "choices": ["anh", "chị"]},
            "lines": {"work.start": [{"text": "Chào anh!", "audio": {"anh": linux, "chị": windows}}]},
        })).unwrap();
        assert_eq!(
            voice_clip_path(&dialogue, linux).unwrap(),
            Path::new("/snapshot/voice/anh/clip #1.mp3")
        );
        assert_eq!(
            voice_clip_path(&dialogue, windows).unwrap(),
            Path::new(r"C:\snapshot\voice\chi\clip.mp3")
        );
        assert!(voice_clip_path(&dialogue, &format!("{linux}?other")).is_none());
        assert!(voice_clip_path(&dialogue, "asset://localhost/%2Fother%2Fclip.mp3").is_none());
    }

    #[test]
    fn switch_to_invalid_pack_keeps_current() {
        let characters = TestDir::new();
        let broken = characters.path().join("broken");
        fs::create_dir(&broken).unwrap();
        fs::write(broken.join("manifest.json"), "{").unwrap();
        let reasons = switch_target(characters.path(), "broken").unwrap_err();
        assert!(!reasons.is_empty());
        assert!(switch_target(characters.path(), "../outside").is_err());
    }

    fn import_source() -> TestDir {
        let source = TestDir::new();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../characters/test-pack");
        let pack = validate_dir(&fixture).unwrap();
        for asset in &pack.files {
            let target = source.path().join(asset.strip_prefix(&pack.dir).unwrap());
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::copy(asset, target).unwrap();
        }
        let mut manifest = pack.manifest;
        manifest.id = "demo-pack".into();
        fs::write(
            source.path().join("manifest.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        source
    }

    fn file_view(pack: &ValidPack) -> PackView {
        pack_view(pack, |path| {
            asset_url(path, path.to_str().unwrap().into(), 1)
        })
    }

    #[test]
    fn selected_folder_installs_and_revalidates_destination() {
        let source = import_source();
        let characters = TestDir::new();
        assert!(install_selected_folder(None, Some(characters.path()), |_| {
            panic!("cancelled selection must not prepare a pack")
        })
        .is_none());
        assert_eq!(fs::read_dir(characters.path()).unwrap().count(), 0);
        let view = install_selected_folder(
            Some(source.path().to_path_buf().into()),
            Some(characters.path()),
            |pack| {
                assert_eq!(pack.dir, characters.path().join("demo-pack"));
                Ok(file_view(pack))
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(view.id, "demo-pack");
    }

    #[test]
    fn failed_same_id_reimport_retains_active_view_assets_and_sends_no_event() {
        use crate::prefs;

        let source = import_source();
        let characters = TestDir::new();
        let config = TestDir::new();
        let prefs_path = config.path().join("prefs.json");
        install_pack(source.path(), characters.path()).unwrap();
        prefs::save_active_pack(&prefs_path, Some("demo-pack")).unwrap();
        let snapshots = PackSnapshots::new(config.path()).unwrap();
        let active = snapshots
            .prepare_view(
                &switch_target(characters.path(), "demo-pack").unwrap(),
                |snapshot| Ok(file_view(snapshot)),
            )
            .unwrap();
        let old_files: Vec<_> = active
            .states
            .values()
            .map(|state| {
                let (path, _) = state.asset_url.split_once('?').unwrap();
                (path, fs::read(path).unwrap())
            })
            .collect();

        let idle = source.path().join("poses/idle.png");
        let replacement = fs::read(source.path().join("poses/coding.png")).unwrap();
        let original = fs::read(&idle).unwrap();
        assert_ne!(original, replacement);
        fs::write(&idle, &replacement).unwrap();
        let manifest_path = source.path().join("manifest.json");
        let mut manifest = validate_dir(source.path()).unwrap().manifest;
        manifest.version = "2.0.0".into();
        fs::write(manifest_path, serde_json::to_vec(&manifest).unwrap()).unwrap();

        let result = install_selected_folder(
            Some(source.path().to_path_buf().into()),
            Some(characters.path()),
            |pack| {
                assert_eq!(pack.manifest.version, "2.0.0");
                assert_eq!(
                    recover(characters.path()).unwrap_err().kind(),
                    std::io::ErrorKind::WouldBlock
                );
                assert_eq!(
                    fs::read(pack.dir.join("poses/idle.png")).unwrap(),
                    replacement
                );
                // The asset protocol opens the URL's path even while activation is pending.
                for (path, bytes) in &old_files {
                    assert!(
                        fs::read(path).unwrap() == *bytes,
                        "active asset changed during prepare: {path}"
                    );
                }
                // A regular file cannot be the parent of a prefs file.
                snapshots.prepare_view(pack, |snapshot| {
                    prefs::save_active_pack(
                        &prefs_path.join("blocked.json"),
                        Some(&snapshot.manifest.id),
                    )
                    .map_err(|_| "Không lưu được gói đã chọn")?;
                    Ok(file_view(snapshot))
                })
            },
        )
        .unwrap();
        let notice = publish_switch(true, result, |_| panic!("emitted a failed switch"));
        assert_eq!(notice, "Không nhập được gói: Không lưu được gói đã chọn");
        for (path, bytes) in old_files {
            assert!(
                fs::read(path).unwrap() == bytes,
                "active asset changed: {path}"
            );
        }
        assert_eq!(
            prefs::load(&prefs_path).unwrap().active_pack.as_deref(),
            Some("demo-pack")
        );
        assert_eq!(list_packs(characters.path())[0].version, "1.0.0");
        assert_eq!(
            fs::read(characters.path().join("demo-pack/poses/idle.png")).unwrap(),
            original
        );
        assert_eq!(fs::read_dir(characters.path()).unwrap().count(), 2); // Pack and lock only.
        assert_eq!(fs::read_dir(&snapshots.0).unwrap().count(), 1); // Only the published snapshot.
    }

    #[test]
    fn successful_reimport_keeps_each_views_own_assets_until_exit() {
        use u2ac_event_protocol::presentation::PresentationState::Idle;

        let source = import_source();
        let runtime = TestDir::new();
        let characters = runtime.path().join("characters");
        let snapshots = PackSnapshots::with_grace(runtime.path(), Duration::ZERO).unwrap();
        let load = || {
            install_selected_folder(
                Some(source.path().to_path_buf().into()),
                Some(&characters),
                |pack| snapshots.prepare_view(pack, |snapshot| Ok(file_view(snapshot))),
            )
            .unwrap()
            .unwrap()
        };
        let first = load();
        let idle = source.path().join("poses/idle.png");
        let original = fs::read(&idle).unwrap();
        let replacement = fs::read(source.path().join("poses/coding.png")).unwrap();
        fs::write(idle, &replacement).unwrap();
        let second = load();
        let asset_path = |view: &PackView| {
            PathBuf::from(view.states[&Idle].asset_url.split_once('?').unwrap().0)
        };
        assert_eq!(fs::read(asset_path(&first)).unwrap(), original);
        assert_eq!(fs::read(asset_path(&second)).unwrap(), replacement);
        let third = load();
        assert!(
            !asset_path(&first).exists(),
            "a replaced snapshot goes once its grace period is over"
        );
        assert!(asset_path(&second).exists() && asset_path(&third).exists());
        snapshots.cleanup();
        assert!(!asset_path(&second).exists());
        assert!(characters.join("demo-pack/poses/idle.png").is_file());
    }

    #[test]
    fn repeated_switches_keep_bounded_snapshots_and_failures_keep_active() {
        let source = import_source();
        let pack = validate_dir(source.path()).unwrap();
        let count = |s: &PackSnapshots| fs::read_dir(&s.0).unwrap().count();

        // Within the grace period nothing a window may read is deleted: switches are refused.
        let runtime = TestDir::new();
        let snapshots = PackSnapshots::new(runtime.path()).unwrap();
        for _ in 0..MAX_SNAPSHOTS {
            snapshots
                .prepare_view(&pack, |snapshot| Ok(file_view(snapshot)))
                .unwrap();
        }
        let refused = snapshots.prepare_view(&pack, |snapshot| Ok(file_view(snapshot)));
        assert_eq!(refused.err(), Some(TOO_FAST));
        assert_eq!(count(&snapshots), MAX_SNAPSHOTS);

        // Once the grace period is over, replaced snapshots go and the active one stays.
        let runtime = TestDir::new();
        let snapshots = PackSnapshots::with_grace(runtime.path(), Duration::ZERO).unwrap();
        for _ in 0..20 {
            snapshots
                .prepare_view(&pack, |snapshot| Ok(file_view(snapshot)))
                .unwrap();
        }
        assert!(snapshots.prepare_view(&pack, |_| Err(ASSET_ERROR)).is_err());
        assert_eq!(count(&snapshots), 1);
    }

    #[test]
    fn startup_reclaims_snapshots_of_dead_sessions_only() {
        let runtime = TestDir::new();
        let id = uuid::Uuid::new_v4();
        let dead = runtime.path().join(format!(".pack-views-999999999-{id}"));
        let live = runtime
            .path()
            .join(format!(".pack-views-{}-{id}", std::process::id()));
        let foreign = [
            runtime.path().join(format!(".pack-views-{id}")),
            runtime.path().join(".pack-views-backup"),
            runtime.path().join(".pack-views-999999999-notes"),
            runtime.path().join(format!(".pack-views-0-{id}")),
            runtime.path().join(format!(".pack-views-+999999999-{id}")),
            runtime.path().join(format!(
                ".pack-views-999999999-{}",
                "abcdefab-cdef-4abc-8def-abcdefabcdef".to_uppercase()
            )),
        ];
        for dir in foreign.iter().chain([&dead, &live]) {
            fs::create_dir_all(dir.join("x")).unwrap();
        }
        let snapshots = PackSnapshots::new(runtime.path()).unwrap();
        assert!(!dead.exists());
        assert!(live.exists() && snapshots.0.exists());
        assert!(foreign.iter().all(|dir| dir.exists()));
    }
}
