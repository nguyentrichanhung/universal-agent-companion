use std::path::Path;
use u2ac_character_pack::{pack_view, validate_dir};
use u2ac_event_protocol::presentation::PresentationState as S;
#[test]
fn view_resolves_every_state() {
    let p = validate_dir(Path::new("../../characters/test-pack")).unwrap();
    let v = pack_view(&p, |p| {
        p.strip_prefix(p_root()).unwrap().to_string_lossy().into()
    });
    assert_eq!(v.states.len(), 18);
    assert_eq!(v.states[&S::Waiting].from_state, S::Idle);
    assert_eq!(v.states[&S::Coding].from_state, S::Coding);
    assert_eq!(v.states[&S::Reading].from_state, S::Working);
}
fn p_root() -> std::path::PathBuf {
    std::fs::canonicalize("../../characters/test-pack").unwrap()
}

fn copy_pack() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("u2ac-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(d.join("poses")).unwrap();
    std::fs::copy(
        "../../characters/test-pack/manifest.json",
        d.join("manifest.json"),
    )
    .unwrap();
    for n in ["idle", "processing", "working", "coding", "completed"] {
        std::fs::copy(
            format!("../../characters/test-pack/poses/{n}.png"),
            d.join(format!("poses/{n}.png")),
        )
        .unwrap();
    }
    d
}
fn change_manifest(d: &Path, f: impl FnOnce(&mut serde_json::Value)) {
    let p = d.join("manifest.json");
    let mut m: serde_json::Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
    f(&mut m);
    std::fs::write(p, serde_json::to_vec(&m).unwrap()).unwrap();
}
#[test]
fn rejects_parent_traversal() {
    let d = copy_pack();
    change_manifest(&d, |m| m["states"]["idle"]["asset"] = "../x.png".into());
    assert!(validate_dir(&d).is_err());
    std::fs::remove_dir_all(d).unwrap();
}
#[test]
fn rejects_html_file_in_pack() {
    let d = copy_pack();
    std::fs::write(d.join("x.html"), "x").unwrap();
    assert!(validate_dir(&d).is_err());
    std::fs::remove_dir_all(d).unwrap();
}
#[test]
fn rejects_oversized_file() {
    let d = copy_pack();
    std::fs::File::create(d.join("large.png"))
        .unwrap()
        .set_len(4 * 1024 * 1024 + 1)
        .unwrap();
    assert!(validate_dir(&d).is_err());
    std::fs::remove_dir_all(d).unwrap();
}
#[test]
fn rejects_non_png_magic() {
    let d = copy_pack();
    std::fs::write(d.join("poses/idle.png"), "not an image!").unwrap();
    assert!(validate_dir(&d).is_err());
    std::fs::remove_dir_all(d).unwrap();
}
#[test]
fn rejects_parents_cycle() {
    let d = copy_pack();
    change_manifest(&d, |m| {
        m["parents"] = serde_json::json!({"working":"coding"})
    });
    assert!(validate_dir(&d).is_err());
    std::fs::remove_dir_all(d).unwrap();
}
#[cfg(unix)]
#[test]
fn rejects_symlink_asset() {
    let d = copy_pack();
    std::fs::remove_file(d.join("poses/idle.png")).unwrap();
    std::os::unix::fs::symlink("working.png", d.join("poses/idle.png")).unwrap();
    assert!(validate_dir(&d).is_err());
    std::fs::remove_dir_all(d).unwrap();
}
#[test]
fn cli_validate_exit_codes() {
    let bin = env!("CARGO_BIN_EXE_u2ac-pack");
    assert!(std::process::Command::new(bin)
        .args(["validate", "../../characters/test-pack"])
        .status()
        .unwrap()
        .success());
    assert!(!std::process::Command::new(bin)
        .args(["validate", "/missing-u2ac-pack"])
        .status()
        .unwrap()
        .success());
}
#[test]
fn pack_view_schema() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_u2ac-pack"))
        .args(["view", "../../characters/test-pack"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let instance = serde_json::from_slice(&out.stdout).unwrap();
    let schema =
        serde_json::from_str(include_str!("../../../schemas/pack-view.v1.schema.json")).unwrap();
    assert!(jsonschema::is_valid(&schema, &instance));
}
