use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use u2ac_character_pack::{install_pack, list_packs, recover, validate_dir, PackEntry, PackError};

const MANIFEST: &str = include_str!("../../../characters/test-pack/manifest.json");
const INVALID_ID: &str = "tên gói không hợp lệ hoặc trùng gói đi kèm";
const BUSY: &str = "đang có một lần nhập gói khác";

struct Fixture {
    root: PathBuf,
    source: PathBuf,
    characters: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("u2ac-import-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let source = root.join("source");
        write_pack(&source, "demo-pack", "1.0.0");
        let characters = root.join("characters");
        Self {
            root,
            source,
            characters,
        }
    }

    fn install(&self) -> PackEntry {
        install_pack(&self.source, &self.characters).unwrap()
    }

    fn assert_clean(&self) {
        for entry in fs::read_dir(&self.characters).unwrap() {
            let name = entry.unwrap().file_name();
            let name = name.to_string_lossy();
            assert!(!name.starts_with(".import-") && !name.starts_with(".old-"));
        }
    }

    fn assert_original(&self) {
        let installed = validate_dir(&self.characters.join("demo-pack")).unwrap();
        assert_eq!(installed.manifest.version, "1.0.0");
        self.assert_clean();
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

fn write_pack(dir: &Path, id: &str, version: &str) {
    let mut manifest: serde_json::Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["id"] = id.into();
    manifest["version"] = version.into();
    fs::create_dir_all(dir.join("poses")).unwrap();
    for state in manifest["states"].as_object().unwrap().values() {
        let asset = state["asset"].as_str().unwrap();
        fs::copy(
            Path::new("../../characters/test-pack").join(asset),
            dir.join(asset),
        )
        .unwrap();
    }
    fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
}

#[test]
fn install_then_list() {
    let f = Fixture::new();
    let installed = f.install();
    let listed = list_packs(&f.characters);
    let [entry] = listed.as_slice() else {
        panic!("{listed:?}")
    };
    assert_eq!(
        (&*entry.id, &*entry.name, &*entry.version),
        ("demo-pack", "Nhân vật thử nghiệm", "1.0.0")
    );
    assert_eq!(installed.id, entry.id);
    assert!(f.characters.join("demo-pack/manifest.json").is_file());
    assert!(f.characters.join(".import.lock").is_file());
    f.assert_clean();
}

#[test]
fn install_copies_only_referenced_files() {
    let f = Fixture::new();
    fs::create_dir(f.source.join("extra")).unwrap();
    let unused = ["index.html", ".hidden", "extra/unused.png"];
    for file in unused {
        fs::write(f.source.join(file), b"extra").unwrap();
    }
    f.install();
    for file in unused {
        assert!(!f.characters.join("demo-pack").join(file).exists());
    }
}

#[test]
fn install_from_installed_dir_keeps_pack() {
    let f = Fixture::new();
    f.install();
    install_pack(&f.characters.join("demo-pack"), &f.characters).unwrap();
    f.assert_original();
}

#[test]
fn reinstall_same_id_replaces() {
    let f = Fixture::new();
    f.install();
    write_pack(&f.source, "demo-pack", "2.0.0");
    assert_eq!(f.install().version, "2.0.0");
    let listed = list_packs(&f.characters);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].version, "2.0.0");
    f.assert_clean();
}

#[cfg(unix)]
#[test]
fn replacing_read_only_old_pack_cleans_up_and_allows_another_install() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let f = Fixture::new();
    f.install();
    let target = f.characters.join("demo-pack");
    let old_poses = fs::File::open(target.join("poses")).unwrap();
    old_poses
        .set_permissions(fs::Permissions::from_mode(0o500))
        .unwrap();
    let old_pack = validate_dir(&target);
    write_pack(&f.source, "demo-pack", "2.0.0");
    let replacement = install_pack(&f.source, &f.characters);
    let old_tree_removed = old_poses.metadata().unwrap().nlink() == 0;
    write_pack(&f.source, "other-pack", "1.0.0");
    let other = install_pack(&f.source, &f.characters);
    // Let the fixture clean up even when the regression strands the old tree.
    if old_poses.metadata().unwrap().nlink() != 0 {
        old_poses
            .set_permissions(fs::Permissions::from_mode(0o700))
            .unwrap();
    }
    assert_eq!(old_pack.unwrap().manifest.version, "1.0.0");
    assert_eq!(replacement.unwrap().version, "2.0.0");
    assert_eq!(other.unwrap().id, "other-pack");
    assert!(old_tree_removed, "replacement left the old tree behind");
    f.assert_clean();
}

#[cfg(unix)]
#[test]
fn inaccessible_trash_is_retried_without_blocking_install() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let f = Fixture::new();
    let trash = f.characters.join(".import-trash");
    fs::create_dir_all(&trash).unwrap();
    let outside = f.root.join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("marker"), b"keep").unwrap();
    fs::set_permissions(&outside, fs::Permissions::from_mode(0o500)).unwrap();
    fs::write(trash.join("marker"), b"obsolete").unwrap();
    symlink(&outside, trash.join("linked-dir")).unwrap();
    fs::set_permissions(&trash, fs::Permissions::from_mode(0o000)).unwrap();
    let result = install_pack(&f.source, &f.characters);
    let needs_retry = trash.exists();
    if needs_retry {
        fs::set_permissions(&trash, fs::Permissions::from_mode(0o500)).unwrap();
    }
    let retry = recover(&f.characters);
    if trash.exists() {
        fs::set_permissions(&trash, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let outside_permissions = fs::metadata(&outside).unwrap().permissions();
    fs::set_permissions(&outside, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(result.unwrap().id, "demo-pack");
    retry.unwrap();
    f.assert_clean();
    assert_eq!(outside_permissions.mode() & 0o777, 0o500);
    assert_eq!(fs::read(outside.join("marker")).unwrap(), b"keep");
}

#[test]
fn bundled_id_is_refused() {
    let f = Fixture::new();
    write_pack(&f.source, "test-pack", "1.0.0");
    let errors = install_pack(&f.source, &f.characters).unwrap_err();
    assert!(matches!(&errors[..], [PackError::Manifest(reason)] if reason == INVALID_ID));
    assert!(!f.characters.join("test-pack").exists());
    f.assert_clean();
}

#[test]
fn invalid_id_is_refused() {
    let f = Fixture::new();
    for id in ["", "Bad_Name", "../outside", &"a".repeat(65)] {
        write_pack(&f.source, id, "1.0.0");
        let errors = install_pack(&f.source, &f.characters).unwrap_err();
        assert!(matches!(&errors[..], [PackError::Manifest(reason)] if reason == INVALID_ID));
    }
    f.assert_clean();
}

#[test]
fn broken_source_keeps_old_pack() {
    let f = Fixture::new();
    f.install();
    write_pack(&f.source, "demo-pack", "2.0.0");
    let path = f.source.join("poses/idle.png");
    let bytes = fs::read(&path).unwrap();
    fs::write(path, &bytes[..64]).unwrap();
    assert!(install_pack(&f.source, &f.characters).is_err());
    f.assert_original();
}

#[cfg(unix)]
#[test]
fn failed_copy_keeps_old_pack() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    let asset = f.source.join("poses/working.png");
    fs::set_permissions(&asset, fs::Permissions::from_mode(0o000)).unwrap();
    let probe = fs::File::open(&asset);
    fs::set_permissions(&asset, fs::Permissions::from_mode(0o600)).unwrap();
    match probe {
        Ok(_) => return, // Root (or an equivalent capability) can bypass mode bits.
        Err(e) => assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied),
    }
    f.install();
    write_pack(&f.source, "demo-pack", "2.0.0");
    fs::set_permissions(&asset, fs::Permissions::from_mode(0o000)).unwrap();
    let result = install_pack(&f.source, &f.characters);
    fs::set_permissions(&asset, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(result.is_err());
    f.assert_original();
}

#[cfg(unix)]
#[test]
fn symlinked_source_components_are_refused() {
    use std::os::unix::fs::symlink;
    for relative in ["poses/idle.png", "poses", "manifest.json"] {
        let f = Fixture::new();
        let linked = f.source.join(relative);
        let real = f.root.join("real");
        fs::rename(&linked, &real).unwrap();
        symlink(real, linked).unwrap();
        assert!(
            install_pack(&f.source, &f.characters).is_err(),
            "{relative}"
        );
        f.assert_clean();
    }
}

#[test]
fn concurrent_install_is_refused() {
    let f = Fixture::new();
    fs::create_dir(&f.characters).unwrap();
    let lock = fs::File::create(f.characters.join(".import.lock")).unwrap();
    lock.lock().unwrap();
    let errors = install_pack(&f.source, &f.characters).unwrap_err();
    assert!(matches!(&errors[..], [PackError::Manifest(reason)] if reason == BUSY));
    assert!(!f.characters.join("demo-pack").exists());
    f.assert_clean();
}

#[test]
fn recover_restores_or_drops_old() {
    let f = Fixture::new();
    write_pack(&f.characters.join(".old-a"), "demo-pack", "1.0.0");
    recover(&f.characters).unwrap();
    f.assert_original();
    write_pack(&f.characters.join(".old-b"), "demo-pack", "2.0.0");
    fs::create_dir(f.characters.join(".import-c")).unwrap();
    recover(&f.characters).unwrap();
    f.assert_original();
}

#[test]
fn recover_does_not_remove_in_progress_staging() {
    let f = Fixture::new();
    fs::create_dir_all(f.characters.join(".import-live")).unwrap();
    let lock = fs::File::create(f.characters.join(".import.lock")).unwrap();
    lock.lock().unwrap();
    assert_eq!(
        recover(&f.characters).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert!(f.characters.join(".import-live").is_dir());
}

#[test]
fn list_skips_invalid_and_hidden_and_sorts_by_name_then_id() {
    let f = Fixture::new();
    for (dir, id) in [
        (".old-x", "hidden"),
        ("Bad_Name", "invalid"),
        ("stale", "wrong-id"),
        ("z-pack", "z-pack"),
        ("a-pack", "a-pack"),
    ] {
        write_pack(&f.characters.join(dir), id, "1.0.0");
    }
    let first = f.characters.join("x-pack");
    write_pack(&first, "x-pack", "1.0.0");
    fs::write(
        first.join("manifest.json"),
        MANIFEST
            .replace("test-pack", "x-pack")
            .replace("Nhân vật thử nghiệm", "A"),
    )
    .unwrap();
    fs::create_dir(f.characters.join("broken")).unwrap();
    fs::write(f.characters.join("broken/manifest.json"), b"{").unwrap();
    let listed = list_packs(&f.characters);
    assert_eq!(
        listed.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
        ["x-pack", "a-pack", "z-pack"]
    );
}

#[test]
fn install_cli_reports_success_and_failure_without_paths() {
    let f = Fixture::new();
    let install = || {
        Command::new(env!("CARGO_BIN_EXE_u2ac-pack"))
            .arg("install")
            .arg(&f.source)
            .arg(&f.characters)
            .output()
            .unwrap()
    };
    let output = install();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "Đã cài: Nhân vật thử nghiệm 1.0.0"
    );
    fs::remove_file(f.source.join("poses/idle.png")).unwrap();
    let output = install();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!stderr.trim().is_empty());
    assert!(!stderr.contains(f.root.to_str().unwrap()));

    let key = format!("{}/private-state\nextra-line", f.root.display());
    let mut manifest: serde_json::Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["states"][&key] = manifest["states"]["idle"].clone();
    fs::write(f.source.join("manifest.json"), manifest.to_string()).unwrap();
    let output = install();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!stderr.contains("private-state"), "{stderr}");
    assert!(!stderr.contains(f.root.to_str().unwrap()), "{stderr}");
    assert_eq!(stderr.lines().count(), 1, "{stderr}");

    let validation = Command::new(env!("CARGO_BIN_EXE_u2ac-pack"))
        .arg("validate")
        .arg(&f.source)
        .output()
        .unwrap();
    assert_eq!(validation.status.code(), Some(1));
    assert!(String::from_utf8(validation.stderr).unwrap().contains(&key));
    f.assert_original();
}

// APFS rejects non-UTF-8 names, so this case runs where the filesystem allows them.
#[cfg(target_os = "linux")]
#[test]
fn install_cli_accepts_non_utf8_paths() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

    let f = Fixture::new();
    let source = f.root.join(OsStr::from_bytes(b"private-source-\xff"));
    let characters = f.root.join(OsStr::from_bytes(b"private-destination-\xfe"));
    fs::rename(&f.source, &source).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_u2ac-pack"))
        .arg("install")
        .arg(&source)
        .arg(&characters)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", output.status);
    assert!(output.stderr.is_empty());
    assert_eq!(
        output.stdout,
        "Đã cài: Nhân vật thử nghiệm 1.0.0\n".as_bytes()
    );
    assert!(validate_dir(&characters.join("demo-pack")).is_ok());
}

#[test]
fn install_cli_prints_metadata_on_one_line_without_changing_it() {
    let f = Fixture::new();
    let name = "Nhân vật\nthử nghiệm";
    let version = "1.0.0\r\u{1b}\u{2028}beta";
    let mut manifest: serde_json::Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["id"] = "demo-pack".into();
    manifest["name"] = name.into();
    manifest["version"] = version.into();
    fs::write(f.source.join("manifest.json"), manifest.to_string()).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_u2ac-pack"))
        .arg("install")
        .arg(&f.source)
        .arg(&f.characters)
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(
        output.stdout,
        "Đã cài: Nhân vật thử nghiệm 1.0.0   beta\n".as_bytes()
    );
    let installed = validate_dir(&f.characters.join("demo-pack")).unwrap();
    assert_eq!(installed.manifest.name, name);
    assert_eq!(installed.manifest.version, version);
}
