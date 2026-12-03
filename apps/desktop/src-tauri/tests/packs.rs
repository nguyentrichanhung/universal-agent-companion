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
    make_pack(&env, "dev");
    make_pack(&active, "chosen");
    let (pack, warnings) = select_pack(Some(&env), dir.path(), Some("chosen"), &bundled()).unwrap();
    assert_eq!(pack.dir, env);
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
