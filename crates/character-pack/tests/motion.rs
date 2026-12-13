use serde_json::{json, Value};
use std::{fs, path::Path};
use u2ac_character_pack::{
    install_pack, manifest::load_manifest, motion::validate_motion, pack_view, validate_dir,
    PackError,
};

const FIXTURE: &str = "tests/fixtures/motion-pack";
const MANIFEST: &str = include_str!("fixtures/motion-pack/manifest.json");

#[test]
fn schema_1_0_pack_unchanged() {
    let pack = validate_dir(Path::new("../../characters/test-pack")).unwrap();
    let view = pack_view(&pack, |_| "url".into());
    assert!(view.motion.is_none());
    assert!(serde_json::to_value(view).unwrap().get("motion").is_none());
}

#[test]
fn schema_1_1_motion_pack_valid() {
    let pack = validate_dir(Path::new(FIXTURE)).unwrap();
    let motion = pack.manifest.motion.as_ref().unwrap();
    assert_eq!(motion.rig.as_ref().unwrap().layers.len(), 4);
    assert_eq!(motion.walk.as_deref(), Some("walk"));
    let view = serde_json::to_value(pack_view(&pack, |path| {
        format!("url:{}", path.strip_prefix(&pack.dir).unwrap().display())
    }))
    .unwrap();
    assert_eq!(view["schema_version"], "1.0");
    let mut expected = serde_json::to_value(motion).unwrap();
    for layer in expected["rig"]["layers"].as_array_mut().unwrap() {
        layer["asset"] = json!(format!("url:{}", layer["asset"].as_str().unwrap()));
        for asset in layer["variants"].as_object_mut().unwrap().values_mut() {
            *asset = json!(format!("url:{}", asset.as_str().unwrap()));
        }
    }
    expected["clips"]["walk"]["sheet"] = json!("url:walk.webp");
    assert_eq!(view["motion"], expected);
}

#[test]
fn state_clips_reference_existing_clips_for_known_states() {
    let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["motion"]["state_clips"] = json!({"coding": "walk", "working": "walk"});
    let parsed = load_manifest(&manifest.to_string()).unwrap();
    let clips = &parsed.motion.unwrap().state_clips;
    assert_eq!(clips.get("coding").map(String::as_str), Some("walk"));
    assert_eq!(clips.get("working").map(String::as_str), Some("walk"));
    manifest["motion"]["state_clips"]["working"] = json!("missing");
    assert!(load_manifest(&manifest.to_string())
        .unwrap_err()
        .contains("motion.state_clips.working"));
    manifest["motion"]["state_clips"] = json!({"not_a_state": "walk"});
    assert!(load_manifest(&manifest.to_string())
        .unwrap_err()
        .contains("motion.state_clips.not_a_state"));
}

#[test]
fn walk_transition_requires_an_existing_once_clip() {
    let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["motion"]["walk_transition"] = json!("walk");
    assert!(load_manifest(&manifest.to_string())
        .unwrap_err()
        .contains("motion.walk_transition"));
    manifest["motion"]["clips"]["walk"]["loop_mode"] = json!("once");
    manifest["motion"]["clips"]["walk"]["durations_ms"] = json!([833, 833, 833]);
    let parsed = load_manifest(&manifest.to_string()).unwrap();
    assert_eq!(
        parsed.motion.unwrap().walk_transition.as_deref(),
        Some("walk")
    );
    manifest["motion"]["clips"]["walk"]["durations_ms"] = json!([833, 833, 834]);
    assert!(load_manifest(&manifest.to_string())
        .unwrap_err()
        .contains("motion.walk_transition"));
    manifest["motion"]["walk_transition"] = json!("missing");
    assert!(load_manifest(&manifest.to_string())
        .unwrap_err()
        .contains("motion.walk_transition"));
}

#[test]
fn fidget_references_existing_clip() {
    let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["motion"]["fidget"] = json!("walk");
    assert!(load_manifest(&manifest.to_string()).is_ok());
    manifest["motion"]["fidget"] = json!("missing");
    assert!(load_manifest(&manifest.to_string())
        .unwrap_err()
        .contains("motion.fidget"));
}

#[test]
fn motion_requires_1_1() {
    let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["schema_version"] = json!("1.0");
    assert!(load_manifest(&manifest.to_string())
        .unwrap_err()
        .contains("motion chỉ dùng với schema_version 1.1"));
    manifest["schema_version"] = json!("1.2");
    assert_eq!(
        load_manifest(&manifest.to_string()).unwrap_err(),
        "schema_version phải là 1.0 hoặc 1.1"
    );
}

#[test]
fn schema_1_1_motion_is_optional() {
    let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    manifest.as_object_mut().unwrap().remove("motion");
    assert!(load_manifest(&manifest.to_string())
        .unwrap()
        .motion
        .is_none());
    manifest["motion"] = json!({});
    assert!(load_manifest(&manifest.to_string()).is_ok());
}

#[test]
fn rejects_bad_motion() {
    let fixture: Value = serde_json::from_str(MANIFEST).unwrap();
    let clip_with_frames = |frames| {
        let mut clip = fixture["motion"]["clips"]["walk"].clone();
        clip["columns"] = json!(9);
        clip["frames"] = json!(frames);
        clip["durations_ms"] = json!(vec![80; frames]);
        clip
    };
    let cases = [
        ("duplicate layer", "/rig/layers/1/id", json!("body")),
        ("unknown parent", "/rig/layers/1/parent", json!("missing")),
        ("parent cycle", "/rig/layers/0/parent", json!("eyes")),
        ("duration count", "/clips/walk/durations_ms", json!([80])),
        ("zero duration", "/clips/walk/durations_ms/1", json!(0)),
        ("grid capacity", "/clips/walk/columns", json!(1)),
        ("zero frames", "/clips/walk", clip_with_frames(0)),
        ("too many frames", "/clips/walk", clip_with_frames(65)),
        ("unknown walk", "/walk", json!("missing")),
        ("unknown state clip", "/state_clips/greet", json!("missing")),
        ("unknown state", "/state_clips", json!({"missing": "walk"})),
        ("unknown lock", "/clips/walk/locks/0", json!("missing")),
        ("pivot range", "/rig/layers/0/pivot/0", json!(-0.1)),
        ("anchor range", "/clips/walk/anchor/1", json!(1.1)),
        ("unsafe layer", "/rig/layers/0/asset", json!("../x.webp")),
        (
            "unsafe variant",
            "/rig/layers/2/variants/half",
            json!("../x.webp"),
        ),
        ("unsafe sheet", "/clips/walk/sheet", json!("../x.webp")),
        (
            "missing eye variant",
            "/rig/layers/2/variants",
            json!({"open":"eyes.png", "half":"eyes-half.png"}),
        ),
        (
            "non-eyes variants",
            "/rig/layers/0/variants",
            json!({"open":"body.png"}),
        ),
        ("unknown motion field", "/unexpected", json!(true)),
        ("unknown rig field", "/rig/unexpected", json!(true)),
        (
            "unknown layer field",
            "/rig/layers/0/unexpected",
            json!(true),
        ),
        ("unknown clip field", "/clips/walk/unexpected", json!(true)),
    ];
    for (name, path, replacement) in cases {
        let mut manifest = fixture.clone();
        let (parent, field) = path.rsplit_once('/').unwrap();
        let target = manifest["motion"].pointer_mut(parent).unwrap();
        if let Ok(index) = field.parse::<usize>() {
            target[index] = replacement;
        } else {
            target[field] = replacement;
        }
        assert!(load_manifest(&manifest.to_string()).is_err(), "{name}");
    }
}

#[test]
fn rejects_nonfinite_coordinates() {
    let mut motion = load_manifest(MANIFEST).unwrap().motion.unwrap();
    motion.rig.as_mut().unwrap().layers[0].pivot[0] = f64::NAN;
    assert!(validate_motion(&motion).is_err());
    motion.rig.as_mut().unwrap().layers[0].pivot[0] = 0.5;
    motion.clips.get_mut("walk").unwrap().anchor[0] = f64::INFINITY;
    assert!(validate_motion(&motion).is_err());
}

fn validate_changed_fixture(change: impl FnOnce(&Path)) -> Result<(), Vec<PackError>> {
    let dir = std::env::temp_dir().join(format!("u2ac-motion-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&dir).unwrap();
    for entry in fs::read_dir(FIXTURE).unwrap() {
        let entry = entry.unwrap();
        fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
    }
    change(&dir);
    let result = validate_dir(&dir).map(|_| ());
    fs::remove_dir_all(&dir).unwrap();
    result
}

#[test]
fn rejects_non_square_sheet() {
    let errors = validate_changed_fixture(|dir| {
        image::RgbImage::new(512, 256)
            .save(dir.join("walk.webp"))
            .unwrap();
    })
    .unwrap_err();
    assert!(errors.iter().any(|error| matches!(error,
        PackError::File(path, reason) if path.ends_with("walk.webp") && reason.contains("kích thước")
    )));
}

#[test]
fn rejects_rig_images_that_do_not_match_canvas() {
    let errors = validate_changed_fixture(|dir| {
        for name in ["body.png", "eyes-half.png"] {
            image::RgbaImage::new(32, 32).save(dir.join(name)).unwrap();
        }
    })
    .unwrap_err();
    for name in ["body.png", "eyes-half.png"] {
        assert!(
            errors.iter().any(|error| matches!(error,
                PackError::File(path, reason) if path.ends_with(name) && reason.contains("64×64")
            )),
            "{name}"
        );
    }
}

#[test]
fn accepts_pose_image_that_does_not_match_canvas() {
    validate_changed_fixture(|dir| {
        image::RgbaImage::new(32, 32)
            .save(dir.join("idle.png"))
            .unwrap();
    })
    .unwrap();
}

#[test]
fn rejects_sheet_not_divisible_by_columns() {
    let errors = validate_changed_fixture(|dir| {
        let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
        manifest["motion"]["clips"]["walk"]["columns"] = json!(3);
        fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
    })
    .unwrap_err();
    assert!(errors.iter().any(|error| matches!(error,
        PackError::File(path, reason) if path.ends_with("walk.webp") && reason.contains("chia hết cho 3")
    )));
}

#[test]
fn installer_copies_motion_assets() {
    let store = std::env::temp_dir().join(format!("u2ac-motion-{}", uuid::Uuid::new_v4()));
    let result = install_pack(Path::new(FIXTURE), &store);
    let pack = validate_dir(&store.join("motion-pack"));
    fs::remove_dir_all(&store).unwrap();
    result.unwrap();
    let pack = pack.unwrap();
    for name in ["body.png", "eyes-closed.png", "walk.webp"] {
        assert!(
            pack.asset_files().any(|path| path.ends_with(name)),
            "{name}"
        );
    }
}

#[test]
fn menu_clip_references_existing_schema_1_1_clip() {
    let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["interactions"]["menu"] =
        json!([{ "id": "dance", "label": "Múa", "poses": [], "clip": "walk" }]);
    let mut no_clip = manifest.clone();
    no_clip["interactions"]["menu"][0]
        .as_object_mut()
        .unwrap()
        .remove("clip");
    assert!(load_manifest(&no_clip.to_string()).is_err());
    no_clip["schema_version"] = json!("1.0");
    no_clip.as_object_mut().unwrap().remove("motion");
    assert!(load_manifest(&no_clip.to_string()).is_ok());
    let parsed = load_manifest(&manifest.to_string()).unwrap();
    assert_eq!(
        serde_json::to_value(&parsed.interactions).unwrap()["menu"][0]["clip"],
        "walk"
    );
    manifest["interactions"]["menu"][0]["clip"] = json!("missing");
    assert!(load_manifest(&manifest.to_string())
        .unwrap_err()
        .contains("menu.dance.clip"));
    manifest["interactions"]["menu"][0]["clip"] = json!(null);
    assert!(load_manifest(&manifest.to_string()).is_err());
    manifest["interactions"]["menu"][0]["clip"] = json!("walk");
    manifest["schema_version"] = json!("1.0");
    manifest.as_object_mut().unwrap().remove("motion");
    assert!(load_manifest(&manifest.to_string()).is_err());
}
