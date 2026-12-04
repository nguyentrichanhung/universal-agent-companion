mod common;

use common::TestDir;
use std::{
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
};
use u2ac_desktop::packs::select_pack;

fn bundled() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../characters/test-pack")
        .canonicalize()
        .unwrap()
}

fn make_pack(dir: &Path, id: &str) {
    fs::create_dir_all(dir).unwrap();
    fs::copy(bundled().join("poses/idle.png"), dir.join("idle.png")).unwrap();
    fs::write(
        dir.join("manifest.json"),
        format!(
            r#"{{
        "schema_version":"1.0", "id":"{id}", "name":"Nhân vật thử nghiệm", "version":"1.0.0",
        "canvas":{{"width":256,"height":256}}, "anchor":{{"x":0.5,"y":1.0}},
        "states":{{"idle":{{"asset":"idle.png","animation":"none"}}}}, "fallback_state":"idle"
    }}"#
        ),
    )
    .unwrap();
}

#[test]
fn select_pack_env_first() {
    let dir = TestDir::new();
    let env = dir.path().join("dev");
    let active = dir.path().join("characters/chosen");
    make_pack(&env, "override-pack");
    make_pack(&active, "chosen");
    let (pack, warnings) = select_pack(Some(&env), dir.path(), Some("chosen"), &bundled()).unwrap();
    assert_eq!(pack.dir, env);
    assert_eq!(pack.manifest.id, "override-pack");
    assert!(warnings.is_empty());

    fs::remove_file(env.join("manifest.json")).unwrap();
    let (pack, warnings) = select_pack(Some(&env), dir.path(), Some("chosen"), &bundled()).unwrap();
    assert_eq!(pack.dir, active);
    assert!(!warnings.is_empty());
}

#[test]
fn select_pack_falls_back_on_invalid() {
    let dir = TestDir::new();
    let active = dir.path().join("characters/chosen");
    make_pack(&active, "chosen");
    fs::remove_file(active.join("idle.png")).unwrap();
    symlink(bundled().join("poses/idle.png"), active.join("idle.png")).unwrap();
    let (pack, warnings) = select_pack(None, dir.path(), Some("chosen"), &bundled()).unwrap();
    assert_eq!(pack.manifest.id, "test-pack");
    assert!(warnings
        .iter()
        .any(|text| text.contains("liên kết tượng trưng")));
}

#[test]
fn select_pack_rejects_bad_active_name() {
    let dir = TestDir::new();
    fs::create_dir(dir.path().join("characters")).unwrap();
    make_pack(&dir.path().join("x"), "x");
    let (pack, warnings) = select_pack(None, dir.path(), Some("../x"), &bundled()).unwrap();
    assert_eq!(pack.manifest.id, "test-pack");
    assert!(!warnings.is_empty());
    assert!(warnings.iter().all(|text| !text.contains("../x")));
}

#[test]
fn select_pack_reports_missing_bundled_pack() {
    let dir = TestDir::new();
    let warnings = select_pack(None, dir.path(), None, &dir.path().join("missing")).unwrap_err();
    assert!(warnings.iter().any(|text| text.contains("đi kèm")));
}

#[test]
fn legacy_install_can_be_reselected_and_restored_by_its_directory_id() {
    use u2ac_desktop::{
        packs::{pack_view, switch_target, PackSnapshots},
        prefs,
    };

    let dir = TestDir::new();
    let characters = dir.path().join("characters");
    let installed = characters.join("rose-chibi");
    let prefs_file = dir.path().join("prefs.json");
    let bundled = bundled();
    make_pack(&installed, "u2ac-rose-chibi");
    prefs::save_active_pack(&prefs_file, Some("rose-chibi")).unwrap();
    let snapshots = PackSnapshots::new(dir.path()).unwrap();
    let view = |pack: &u2ac_character_pack::ValidPack| {
        snapshots
            .prepare_view(pack, |snapshot| Ok(pack_view(snapshot, |_| String::new())))
            .unwrap()
    };
    let load = || {
        let prefs = prefs::load(&prefs_file).unwrap();
        let (pack, warnings) =
            select_pack(None, dir.path(), prefs.active_pack.as_deref(), &bundled).unwrap();
        assert!(warnings.is_empty());
        view(&pack)
    };

    assert_eq!(load().id, "rose-chibi");
    prefs::save_active_pack(&prefs_file, None).unwrap();
    assert_eq!(load().id, "test-pack");
    let selected = view(&switch_target(&characters, "rose-chibi").unwrap());
    prefs::save_active_pack(&prefs_file, Some(&selected.id)).unwrap();
    assert_eq!(
        prefs::load(&prefs_file).unwrap().active_pack.as_deref(),
        Some("rose-chibi")
    );
    assert_eq!(load().id, "rose-chibi");
    assert_eq!(
        u2ac_character_pack::validate_dir(&installed)
            .unwrap()
            .manifest
            .id,
        "u2ac-rose-chibi"
    );
}

#[test]
fn startup_refuses_a_symlinked_store() {
    let dir = TestDir::new();
    let outside = dir.path().join("outside");
    make_pack(&outside.join("chosen"), "chosen");
    symlink(&outside, dir.path().join("characters")).unwrap();

    let (pack, warnings) = select_pack(None, dir.path(), Some("chosen"), &bundled()).unwrap();
    assert_eq!(pack.manifest.id, "test-pack");
    assert!(warnings
        .iter()
        .any(|warning| warning.contains("kho gói nhân vật")));
    assert!(warnings
        .iter()
        .all(|warning| !warning.contains(dir.path().to_str().unwrap())));
}

#[test]
fn switching_refuses_a_symlinked_store() {
    let dir = TestDir::new();
    let outside = dir.path().join("outside");
    make_pack(&outside.join("chosen"), "chosen");
    let characters = dir.path().join("characters");
    symlink(&outside, &characters).unwrap();

    assert!(u2ac_desktop::packs::switch_target(&characters, "chosen").is_err());
}

#[test]
fn alias_above_store_is_allowed_on_startup_and_switch() {
    let dir = TestDir::new();
    let data = dir.path().join("data");
    make_pack(&data.join("characters/chosen"), "chosen");
    let alias = dir.path().join("alias");
    symlink(&data, &alias).unwrap();

    let (pack, warnings) = select_pack(None, &alias, Some("chosen"), &bundled()).unwrap();
    assert_eq!(pack.manifest.id, "chosen");
    assert!(warnings.is_empty());
    assert_eq!(
        u2ac_desktop::packs::switch_target(&alias.join("characters"), "chosen")
            .unwrap()
            .manifest
            .id,
        "chosen"
    );
}

#[test]
fn looking_up_an_installed_pack_does_not_create_the_store() {
    let dir = TestDir::new();
    let characters = dir.path().join("characters");
    let (pack, _) = select_pack(None, dir.path(), Some("chosen"), &bundled()).unwrap();
    assert_eq!(pack.manifest.id, "test-pack");
    assert!(!characters.exists());
    assert!(u2ac_desktop::packs::switch_target(&characters, "chosen").is_err());
    assert!(!characters.exists());
}
