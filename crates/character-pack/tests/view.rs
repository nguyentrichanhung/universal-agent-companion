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
#[cfg(unix)]
#[test]
fn accepts_symlinked_ancestor_of_pack() {
    let d = copy_pack();
    let alias = d.with_extension("alias");
    std::os::unix::fs::symlink(d.parent().unwrap(), &alias).unwrap();
    let result = validate_dir(&alias.join(d.file_name().unwrap()));
    let canonical = d.canonicalize().unwrap();
    std::fs::remove_file(alias).unwrap();
    std::fs::remove_dir_all(d).unwrap();
    assert_eq!(result.unwrap().dir, canonical);
}

#[cfg(unix)]
#[test]
fn rejects_symlink_pack_root() {
    let d = copy_pack();
    let alias = d.with_extension("alias");
    std::os::unix::fs::symlink(&d, &alias).unwrap();
    for path in [alias.clone(), alias.join(".")] {
        let errors = validate_dir(&path).unwrap_err();
        assert!(errors
            .iter()
            .any(|e| e.to_string().contains("liên kết tượng trưng")));
    }
    std::fs::remove_file(alias).unwrap();
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn cli_validate_exit_codes() {
    let bin = env!("CARGO_BIN_EXE_u2ac-pack");
    let ok = std::process::Command::new(bin)
        .args(["validate", "../../characters/test-pack"])
        .output()
        .unwrap();
    assert_eq!(ok.status.code(), Some(0));
    assert!(String::from_utf8(ok.stdout).unwrap().contains("Hợp lệ:"));
    let bad = std::process::Command::new(bin)
        .args(["validate", "/missing-u2ac-pack"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(1));
    assert!(String::from_utf8(bad.stderr)
        .unwrap()
        .contains("không tìm thấy"));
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

#[test]
fn view_survives_pack_move_using_validated_paths() {
    let d = copy_pack();
    let p = validate_dir(&d).unwrap();
    let expected = p.files.clone();
    let canonical = d.canonicalize().unwrap();
    let moved = d.with_extension("moved");
    std::fs::rename(&d, &moved).unwrap();
    let v = pack_view(&p, |path| {
        assert!(expected.iter().any(|file| file == path));
        path.to_string_lossy().into()
    });
    assert_eq!(
        v.states[&S::Coding].asset_url,
        canonical.join("poses/coding.png").to_string_lossy()
    );
    std::fs::remove_dir_all(moved).unwrap();
}
#[test]
fn custom_parent_resolves_to_overridden_pose() {
    let d = copy_pack();
    change_manifest(&d, |m| {
        m["parents"] = serde_json::json!({"reading": "completed"})
    });
    let p = validate_dir(&d).unwrap();
    let v = pack_view(&p, |p| p.to_string_lossy().into());
    assert_eq!(v.states[&S::Reading].from_state, S::Completed);
    assert_eq!(
        v.states[&S::Reading].asset_url,
        d.canonicalize()
            .unwrap()
            .join("poses/completed.png")
            .to_string_lossy()
    );
    std::fs::remove_dir_all(d).unwrap();
}
#[test]
fn rejects_unreferenced_bad_images() {
    for (name, data) in [
        ("extra.png", b"not an image!".to_vec()),
        ("extra.webp", b"not an image!".to_vec()),
        ("wide.png", {
            let mut b = std::fs::read("../../characters/test-pack/poses/idle.png").unwrap();
            b[16..20].copy_from_slice(&300u32.to_be_bytes());
            b
        }),
        ("huge.png", {
            let mut b = std::fs::read("../../characters/test-pack/poses/idle.png").unwrap();
            b[16..20].copy_from_slice(&2049u32.to_be_bytes());
            b[20..24].copy_from_slice(&2049u32.to_be_bytes());
            b
        }),
    ] {
        let d = copy_pack();
        std::fs::write(d.join(name), data).unwrap();
        assert!(validate_dir(&d).is_err(), "accepted {name}");
        std::fs::remove_dir_all(d).unwrap();
    }
}
#[test]
fn cli_manifest_diagnostics_explain_rejection() {
    let d = copy_pack();
    let check = |expected: &str| {
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_u2ac-pack"))
            .arg("validate")
            .arg(&d)
            .output()
            .unwrap();
        assert_eq!(o.status.code(), Some(1));
        let s = String::from_utf8(o.stderr).unwrap();
        assert!(s.contains(expected), "{s}");
    };
    change_manifest(&d, |m| {
        m["parents"] = serde_json::json!({"working": "coding"})
    });
    check("vòng lặp");
    change_manifest(&d, |m| {
        m.as_object_mut().unwrap().remove("parents");
        m["states"]["idle"]["asset"] = "../x.png".into();
    });
    check("states.idle.asset");
    change_manifest(&d, |m| {
        m["states"]["idle"]["asset"] = serde_json::json!(123)
    });
    check("states.idle.asset");
    std::fs::write(d.join("manifest.json"), "{").unwrap();
    check("JSON");
    std::fs::remove_file(d.join("manifest.json")).unwrap();
    check("không đọc được");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn valid_unreferenced_image_is_not_exposed() {
    let d = copy_pack();
    std::fs::copy(d.join("poses/idle.png"), d.join("extra.png")).unwrap();
    let p = validate_dir(&d).unwrap();
    assert_eq!(p.files.len(), 5);
    assert!(!p.files.contains(&p.dir.join("extra.png")));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn cli_rejects_duplicate_manifest_fields_and_trailing_input() {
    let d = copy_pack();
    let path = d.join("manifest.json");
    let original = std::fs::read_to_string(&path).unwrap();
    for (data, expected) in [
        (
            original.replacen(
                "\"schema_version\": \"1.0\"",
                "\"schema_version\": \"2.0\", \"schema_version\": \"1.0\"",
                1,
            ),
            "trùng",
        ),
        (
            original.replacen(
                "\"asset\": \"poses/idle.png\"",
                "\"asset\": \"x.png\", \"asset\": \"poses/idle.png\"",
                1,
            ),
            "trùng",
        ),
        (format!("{original} {{}}"), "JSON"),
    ] {
        std::fs::write(&path, data).unwrap();
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_u2ac-pack"))
            .arg("validate")
            .arg(&d)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(1),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(expected),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn pose_urls_are_resolved() {
    let d = copy_pack();
    std::fs::copy(d.join("poses/idle.png"), d.join("poses/p.png")).unwrap();
    change_manifest(&d, |m| {
        m["poses"] =
            serde_json::json!({ "p": { "asset": "poses/p.png", "animation": "react-soft" } });
        m["interactions"] = serde_json::json!({ "drag": "p", "variants": { "completed": ["p"] }, "dock": {"left": {"pose": "p", "inset": 0.25}}, "menu": [{"id":"feed", "label":"Cho ăn", "poses":["p"], "effect":"hearts"}] });
    });
    let p = validate_dir(&d).unwrap();
    let root = p.dir.clone();
    let v = pack_view(&p, |path| {
        path.strip_prefix(&root).unwrap().to_string_lossy().into()
    });
    assert_eq!(v.poses["p"].asset_url, "poses/p.png");
    assert_eq!(v.poses["p"].animation, "react-soft");
    assert_eq!(v.interactions.drag.as_deref(), Some("p"));
    let json = serde_json::to_value(&v).unwrap();
    assert_eq!(
        json["interactions"]["dock"],
        serde_json::json!({"left": {"pose": "p", "inset": 0.25}})
    );
    assert_eq!(json["interactions"]["menu"][0]["effect"], "hearts");
    let schema =
        serde_json::from_str(include_str!("../../../schemas/pack-view.v1.schema.json")).unwrap();
    assert!(jsonschema::is_valid(
        &schema,
        &serde_json::to_value(&v).unwrap()
    ));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn test_pack_dialogue_variant_serializes() {
    let d = copy_pack();
    let legacy = validate_dir(&d).unwrap();
    let legacy_view =
        serde_json::to_value(pack_view(&legacy, |p| p.to_string_lossy().into())).unwrap();
    assert!(legacy_view.get("dialogue").is_none());
    std::fs::copy(
        "../../characters/test-pack/dialogue.vi.json",
        d.join("dialogue.vi.json"),
    )
    .unwrap();
    change_manifest(&d, |m| {
        m["id"] = serde_json::json!("test-dialogue");
        m["dialogue"] = serde_json::json!({"file":"dialogue.vi.json", "lang":"vi"});
        m["poses"] =
            serde_json::json!({"sample":{"asset":"poses/idle.png", "animation":"breathe-soft"}});
        m["interactions"] = serde_json::json!({
            "zones": [
                {"id":"head", "x0":0, "x1":1, "y0":0, "y1":0.3, "poses":[]},
                {"id":"belly", "x0":0, "x1":1, "y0":0.35, "y1":0.65, "poses":[]},
                {"id":"tail", "x0":0, "x1":1, "y0":0.7, "y1":1, "poses":[]}
            ],
            "menu": [{"id":"sample", "label":"Thử", "poses":["sample"]}],
            "calendar": [{"date":"12-25", "poses":["sample"]}]
        });
    });
    let p = validate_dir(&d).unwrap();
    let v = pack_view(&p, |p| p.to_string_lossy().into());
    assert!(v.warnings.is_empty());
    let dialogue = v.dialogue.as_ref().unwrap();
    assert_eq!(dialogue.address.choices, ["anh", "chị"]);
    let lines = &dialogue.lines;
    let expected = [
        "greet.morning",
        "greet.forenoon",
        "greet.noon",
        "greet.afternoon",
        "greet.evening",
        "greet.comeback",
        "idle.chat",
        "idle.night",
        "click.head",
        "click.belly",
        "click.tail",
        "click.busy",
        "click.burst",
        "menu.sample",
        "drag.start",
        "drag.drop",
        "dock.enter",
        "work.start",
        "work.thinking",
        "work.tool.read",
        "work.tool.code_edit",
        "work.tool.search",
        "work.tool.shell",
        "work.tool.test",
        "work.tool.mcp",
        "work.tool.subagent",
        "work.tool.other",
        "work.success",
        "work.failure",
        "work.long",
        "work.multi",
        "care.late-night",
        "care.stuck",
        "care.sit",
        "festival.sample",
    ];
    assert_eq!(lines.len(), expected.len());
    for key in expected {
        assert_eq!(lines[key].len(), 1, "{key}");
    }
    assert_eq!(lines["click.head"].len(), 1);
    assert_eq!(lines["menu.sample"].len(), 1);
    assert_eq!(lines["festival.sample"].len(), 1);
    assert_eq!(lines["work.tool.mcp"].len(), 1);
    let schema =
        serde_json::from_str(include_str!("../../../schemas/pack-view.v1.schema.json")).unwrap();
    assert!(jsonschema::is_valid(
        &schema,
        &serde_json::to_value(&v).unwrap()
    ));
    std::fs::remove_dir_all(d).unwrap();
}
