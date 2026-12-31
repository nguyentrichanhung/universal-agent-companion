use std::path::Path;
use u2ac_character_pack::manifest::{asset_for, check_assets, load_manifest};
use u2ac_event_protocol::presentation::PresentationState;

const EXAMPLE: &str = include_str!("../../../characters/rose-chibi/manifest.json");
const LEGACY: &str = include_str!("../../../characters/test-pack/manifest.json");
const SCHEMA: &str = include_str!("../../../schemas/character-pack.v1.schema.json");

fn valid_legacy_fixture() -> (serde_json::Value, serde_json::Value) {
    let schema = serde_json::from_str(SCHEMA).unwrap();
    let fixture = serde_json::from_str(LEGACY).unwrap();
    assert!(jsonschema::is_valid(&schema, &fixture));
    (fixture, schema)
}

#[test]
fn rose_chibi_example_is_valid() {
    let manifest = load_manifest(EXAMPLE).unwrap();
    assert_eq!(manifest.states.len(), 18);
    let poses: std::collections::BTreeSet<_> =
        manifest.states.values().map(|state| &state.asset).collect();
    assert_eq!(poses.len(), 18, "P3 remap gives every state its own pose");
}

#[test]
fn every_presentation_state_maps_to_its_pose() {
    use PresentationState::*;
    let m = load_manifest(EXAMPLE).unwrap();
    for (state, pose, animation) in [
        (Idle, "idle-cute", "breathe-soft"),
        (Greet, "greet", "breathe-soft"),
        (Processing, "thinking", "sway-soft"),
        (Planning, "work-idea", "sway-soft"),
        (Working, "running", "breathe-soft"),
        (Coding, "work-pat", "breathe-soft"),
        (Reading, "curious", "breathe-soft"),
        (Searching, "work-debug", "breathe-soft"),
        (Terminal, "work-deploy", "breathe-soft"),
        (Testing, "work-review", "breathe-soft"),
        (Waiting, "meme-worship", "breathe-soft"),
        (Completed, "success", "hop-soft"),
        (Error, "failure", "react-soft"),
        (Interrupted, "meme-doubt", "react-soft"),
        (Sleeping, "sleep", "breathe-soft"),
        (MultiAgent, "work-boss", "breathe-soft"),
        (Unknown, "abstract", "breathe-soft"),
        (Disconnected, "afk", "breathe-soft"),
    ] {
        let entry = asset_for(&m, state);
        assert_eq!(
            entry.asset,
            format!("assets/generated/dsh-whale-state-{pose}.webp")
        );
        assert_eq!(entry.animation, animation);
        assert_eq!(
            entry.duration_ms,
            if matches!(state, Completed | Interrupted) {
                Some(2000)
            } else {
                None
            }
        );
    }
}

#[test]
fn missing_state_falls_back_to_idle() {
    let mut m = load_manifest(EXAMPLE).unwrap();
    m.states.remove("planning");
    assert_eq!(
        asset_for(&m, PresentationState::Planning).asset,
        m.states["idle"].asset
    );
}

#[test]
fn rejects_unsafe_assets() {
    let (valid, schema) = valid_legacy_fixture();
    for asset in [
        "../x.webp",
        "/etc/x.png",
        "https://a/b.webp",
        "x.svg",
        "x.html",
        "a/../x.webp",
        "a\\x.webp",
    ] {
        let mut json: serde_json::Value = serde_json::from_str(EXAMPLE).unwrap();
        json["states"]["idle"]["asset"] = asset.into();
        assert!(load_manifest(&json.to_string()).is_err(), "{asset}");
        let mut json = valid.clone();
        json["states"]["idle"]["asset"] = asset.into();
        assert!(
            !jsonschema::is_valid(&schema, &json),
            "schema accepted {asset}"
        );
    }
}

#[test]
fn rejects_missing_fallback() {
    let mut json: serde_json::Value = serde_json::from_str(EXAMPLE).unwrap();
    json["fallback_state"] = "nope".into();
    assert!(load_manifest(&json.to_string()).is_err());
}

#[test]
fn rose_chibi_assets_exist_when_pack_present() {
    if let Ok(dir) = std::env::var("U2AC_PACK_DIR") {
        let errors = check_assets(&load_manifest(EXAMPLE).unwrap(), Path::new(&dir));
        assert!(errors.is_empty(), "{errors:?}");
    } else {
        eprintln!("skipped: U2AC_PACK_DIR not set");
    }
}

#[test]
fn legacy_pack_validates_against_v1_schema() {
    valid_legacy_fixture();
}

#[test]
fn rejects_invalid_animation_and_version() {
    let (valid, schema) = valid_legacy_fixture();
    for (field, value) in [("schema_version", "2.0"), ("animation", "dance")] {
        let mut json = valid.clone();
        if field == "animation" {
            json["states"]["idle"][field] = value.into();
        } else {
            json[field] = value.into();
        }
        assert!(load_manifest(&json.to_string()).is_err());
        assert!(!jsonschema::is_valid(&schema, &json));
    }
}

#[cfg(unix)]
#[test]
fn check_assets_rejects_missing_oversized_and_symlink_components() {
    use std::os::unix::fs::symlink;
    let dir = std::env::temp_dir().join(format!("u2ac-pack-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(dir.join("real")).unwrap();
    std::fs::write(dir.join("real/large.webp"), vec![0; 4 * 1024 * 1024 + 1]).unwrap();
    symlink("real", dir.join("link")).unwrap();
    symlink("real/large.webp", dir.join("file.webp")).unwrap();
    let mut m = load_manifest(EXAMPLE).unwrap();
    m.states.retain(|k, _| k == "idle");
    for asset in [
        "missing.webp",
        "real/large.webp",
        "link/large.webp",
        "file.webp",
    ] {
        m.states.get_mut("idle").unwrap().asset = asset.into();
        assert!(!check_assets(&m, &dir).is_empty(), "{asset}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn requires_idle_and_positive_square_canvas() {
    let (valid, schema) = valid_legacy_fixture();
    for (width, height, schema_rejects) in [
        (serde_json::json!(0), serde_json::json!(0), true),
        (serde_json::json!(-1), serde_json::json!(512), true),
        (serde_json::json!(1.5), serde_json::json!(512), true),
        (serde_json::json!(512), serde_json::json!(256), false),
    ] {
        let mut json = valid.clone();
        json["canvas"] = serde_json::json!({"width": width, "height": height});
        assert!(load_manifest(&json.to_string()).is_err());
        if schema_rejects {
            assert!(!jsonschema::is_valid(&schema, &json));
        }
    }
    let mut missing_idle = valid.clone();
    missing_idle["states"]
        .as_object_mut()
        .unwrap()
        .remove("idle");
    let mut wrong_fallback = valid;
    wrong_fallback["fallback_state"] = "completed".into();
    for json in [missing_idle, wrong_fallback] {
        assert!(load_manifest(&json.to_string()).is_err());
        assert!(!jsonschema::is_valid(&schema, &json));
    }
}

#[cfg(unix)]
#[test]
fn check_assets_accepts_ancestor_alias_but_rejects_pack_root_symlink() {
    use std::os::unix::fs::symlink;
    let dir = std::env::temp_dir().join(format!("u2ac-assets-{}", uuid::Uuid::new_v4()));
    let pack = dir.join("pack");
    let manifest =
        load_manifest(include_str!("../../../characters/test-pack/manifest.json")).unwrap();
    for item in manifest.states.values() {
        let file = pack.join(&item.asset);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, b"image").unwrap();
    }
    symlink(&dir, dir.join("ancestor")).unwrap();
    symlink(&pack, dir.join("root-link")).unwrap();
    let ancestor = check_assets(&manifest, &dir.join("ancestor/pack"));
    let root = check_assets(&manifest, &dir.join("root-link/."));
    std::fs::remove_dir_all(dir).unwrap();
    assert!(ancestor.is_empty(), "{ancestor:?}");
    assert!(!root.is_empty());
}

struct TempPack(std::path::PathBuf);

impl TempPack {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("u2ac-decode-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("poses")).unwrap();
        std::fs::copy(
            "../../characters/test-pack/manifest.json",
            dir.join("manifest.json"),
        )
        .unwrap();
        for name in ["idle", "processing", "working", "coding", "completed"] {
            std::fs::copy(
                format!("../../characters/test-pack/poses/{name}.png"),
                dir.join(format!("poses/{name}.png")),
            )
            .unwrap();
        }
        Self(dir)
    }

    fn use_idle_webp(&self, bytes: &[u8]) {
        let path = self.0.join("manifest.json");
        let mut manifest: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        manifest["states"]["idle"]["asset"] = "poses/idle.webp".into();
        std::fs::write(path, serde_json::to_vec(&manifest).unwrap()).unwrap();
        std::fs::remove_file(self.0.join("poses/idle.png")).unwrap();
        std::fs::write(self.0.join("poses/idle.webp"), bytes).unwrap();
    }

    fn webp(&self) -> Vec<u8> {
        let image = image::open(self.0.join("poses/idle.png")).unwrap();
        let mut bytes = std::io::Cursor::new(Vec::new());
        image
            .write_to(&mut bytes, image::ImageFormat::WebP)
            .unwrap();
        bytes.into_inner()
    }
}

impl Drop for TempPack {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn truncated_png_is_rejected() {
    let pack = TempPack::new();
    let path = pack.0.join("poses/idle.png");
    let mut bytes = std::fs::read(&path).unwrap();
    bytes.truncate(64);
    std::fs::write(path, bytes).unwrap();
    let errors = u2ac_character_pack::validate_dir(&pack.0).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|e| e.to_string().contains("ảnh không giải mã được")),
        "{errors:?}"
    );
}

#[test]
fn batched_validation_reports_every_truncated_image() {
    let pack = TempPack::new();
    let bytes = std::fs::read(pack.0.join("poses/idle.png")).unwrap();
    let mut expected = std::collections::BTreeSet::new();
    for i in 0..41 {
        let path = pack.0.join(format!("{i}.png"));
        std::fs::write(&path, &bytes[..64]).unwrap();
        expected.insert(path.canonicalize().unwrap());
    }
    let errors = u2ac_character_pack::validate_dir(&pack.0).unwrap_err();
    for error in errors {
        let u2ac_character_pack::PackError::File(path, reason) = error else {
            panic!("unexpected error: {error:?}");
        };
        assert_eq!(reason, "ảnh không giải mã được");
        assert!(expected.remove(&path));
    }
    assert!(expected.is_empty());
}

#[test]
fn corrupt_webp_payload_is_rejected() {
    let pack = TempPack::new();
    let mut bytes = pack.webp();
    let mid = bytes.len() / 2;
    bytes[mid..mid + 32].fill(0xff);
    pack.use_idle_webp(&bytes);
    assert!(u2ac_character_pack::validate_dir(&pack.0).is_err());
}

#[test]
fn webp_bytes_in_png_name_are_rejected() {
    let pack = TempPack::new();
    std::fs::write(pack.0.join("poses/idle.png"), pack.webp()).unwrap();
    assert!(u2ac_character_pack::validate_dir(&pack.0).is_err());
}

#[test]
fn valid_pack_still_passes() {
    let pack = TempPack::new();
    assert!(u2ac_character_pack::validate_dir(&pack.0).is_ok());
}

#[test]
fn valid_webp_passes() {
    let pack = TempPack::new();
    pack.use_idle_webp(&pack.webp());
    assert!(u2ac_character_pack::validate_dir(&pack.0).is_ok());
}

fn with(
    edit: impl FnOnce(&mut serde_json::Value),
) -> Result<u2ac_character_pack::manifest::PackManifest, String> {
    let mut json: serde_json::Value = serde_json::from_str(EXAMPLE).unwrap();
    json["poses"] =
        serde_json::json!({ "p": { "asset": "assets/p.webp", "animation": "react-soft" } });
    edit(&mut json);
    load_manifest(&json.to_string())
}

#[test]
fn manifest_without_interactions_is_valid() {
    let m = load_manifest(include_str!("../../../characters/test-pack/manifest.json")).unwrap();
    assert!(m.poses.is_empty());
    assert!(m.interactions.zones.is_empty());
    assert!(m.interactions.drag.is_none());
}

#[test]
fn interaction_pose_must_exist() {
    assert!(with(|j| j["interactions"] = serde_json::json!({ "drag": "p" })).is_ok());
    let err = with(|j| j["interactions"] = serde_json::json!({ "drag": "nope" })).unwrap_err();
    assert!(err.contains("interactions.drag"), "{err}");
    let err = with(|j| {
        j["interactions"] =
            serde_json::json!({ "menu": [{ "id": "m", "label": "Cho ăn", "poses": ["x"] }] })
    })
    .unwrap_err();
    assert!(err.contains("interactions.menu"), "{err}");
}

#[test]
fn pose_asset_must_be_safe() {
    let err = with(|j| j["poses"]["p"]["asset"] = "../x.webp".into()).unwrap_err();
    assert!(err.contains("poses."), "{err}");
    let err = with(|j| j["poses"]["p"]["animation"] = "spin".into()).unwrap_err();
    assert!(err.contains("poses."), "{err}");
}

#[test]
fn variants_reject_attention_states_and_unknown_states() {
    for bad in ["waiting", "error", "disconnected", "bogus"] {
        assert!(
            with(|j| j["interactions"] = serde_json::json!({ "variants": { bad: ["p"] } }))
                .is_err(),
            "{bad}"
        );
    }
    assert!(
        with(|j| j["interactions"] = serde_json::json!({ "variants": { "completed": ["p"] } }))
            .is_ok()
    );
}

#[test]
fn interaction_limits() {
    let item =
        |i: usize| serde_json::json!({ "id": format!("m{i}"), "label": "Khen", "poses": ["p"] });
    let menu: Vec<_> = (0..7).map(item).collect();
    assert!(with(|j| j["interactions"] = serde_json::json!({ "menu": menu })).is_err());
    let long = "x".repeat(25);
    assert!(with(|j| j["interactions"] =
        serde_json::json!({ "menu": [{ "id": "m", "label": long, "poses": ["p"] }] }))
    .is_err());
    assert!(with(|j| j["interactions"] =
        serde_json::json!({ "menu": [{ "id": "m", "label": "", "poses": ["p"] }] }))
    .is_err());
    let zone = |x0: f64, x1: f64| serde_json::json!({ "zones": [{ "id": "z", "x0": x0, "y0": 0, "x1": x1, "y1": 1, "poses": ["p"] }] });
    assert!(with(|j| j["interactions"] = zone(0.5, 0.4)).is_err());
    assert!(with(|j| j["interactions"] = zone(0.0, 1.5)).is_err());
    assert!(with(|j| j["interactions"] = zone(0.0, 1.0)).is_ok());
    assert!(with(
        |j| j["interactions"] = serde_json::json!({ "idle": [{ "pose": "p", "months": [13] }] })
    )
    .is_err());
    assert!(with(
        |j| j["interactions"] = serde_json::json!({ "idle": [{ "pose": "p", "months": [12, 1] }] })
    )
    .is_ok());
    let cal = |d: &str| serde_json::json!({ "calendar": [{ "date": d, "poses": ["p"] }] });
    for bad in ["02-30", "13-01", "2027-02-29", "12/25", "2027-2-6"] {
        assert!(with(|j| j["interactions"] = cal(bad)).is_err(), "{bad}");
    }
    for ok in ["12-25", "02-29", "2027-02-06", "2028-02-29"] {
        assert!(with(|j| j["interactions"] = cal(ok)).is_ok(), "{ok}");
    }
    let many: Vec<_> = (0..65).map(|_| "p").collect();
    assert!(with(|j| j["interactions"] = serde_json::json!({ "night": many })).is_err());
}

#[test]
fn validate_dir_includes_pose_files() {
    let pack = TempPack::new();
    let path = pack.0.join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    manifest["poses"] =
        serde_json::json!({ "extra": { "asset": "poses/extra.png", "animation": "none" } });
    std::fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    assert!(
        u2ac_character_pack::validate_dir(&pack.0).is_err(),
        "missing pose file must fail"
    );
    assert!(!check_assets(
        &load_manifest(&std::fs::read_to_string(&path).unwrap()).unwrap(),
        &pack.0
    )
    .is_empty());
    std::fs::copy(
        pack.0.join("poses/idle.png"),
        pack.0.join("poses/extra.png"),
    )
    .unwrap();
    let valid = u2ac_character_pack::validate_dir(&pack.0).unwrap();
    assert!(valid.files.iter().any(|f| f.ends_with("poses/extra.png")));
}

#[test]
fn rose_example_reaches_92_poses() {
    let m = load_manifest(EXAMPLE).unwrap();
    let i = &m.interactions;
    let mut ids: Vec<&String> = i.zones.iter().flat_map(|z| &z.poses).collect();
    ids.extend(
        i.busy_click
            .iter()
            .chain(&i.burst)
            .chain(i.drag.iter())
            .chain(&i.night),
    );
    ids.extend(i.menu.iter().flat_map(|x| &x.poses));
    ids.extend(i.idle.iter().map(|x| &x.pose));
    ids.extend(i.calendar.iter().flat_map(|x| &x.poses));
    ids.extend(i.variants.values().flatten());
    ids.extend(
        [&i.dock.left, &i.dock.right, &i.dock.bottom]
            .into_iter()
            .flatten()
            .map(|d| &d.pose),
    );
    let mut assets: std::collections::BTreeSet<&String> =
        m.states.values().map(|s| &s.asset).collect();
    assets.extend(ids.iter().map(|id| &m.poses[*id].asset));
    assert_eq!(assets.len(), 92);
    assert!(assets.iter().all(|a| a.starts_with("assets/generated/")));
    assert_eq!(
        m.poses.len(),
        92 - 18
            + m.poses
                .values()
                .filter(|p| m.states.values().any(|s| s.asset == p.asset))
                .count()
    );
}

#[test]
fn dock_and_effect_are_optional() {
    let m = load_manifest(include_str!("../../../characters/test-pack/manifest.json")).unwrap();
    assert!(m.interactions.dock.left.is_none());
    assert!(m.interactions.dock.right.is_none());
    assert!(m.interactions.dock.bottom.is_none());
    assert!(m.interactions.menu.iter().all(|item| item.effect.is_none()));
    let m = with(|j| {
        j["interactions"] =
            serde_json::json!({"menu":[{"id":"feed","label":"Cho ăn","poses":["p"]}]})
    })
    .unwrap();
    assert!(m.interactions.menu[0].effect.is_none());
}

#[test]
fn dock_rejects_unknown_pose() {
    let err = with(|j| {
        j["interactions"] = serde_json::json!({"dock":{"left":{"pose":"nope","inset":0.1}}})
    })
    .unwrap_err();
    assert!(
        err.contains("interactions.dock.left: tư thế nope không có trong poses"),
        "{err}"
    );
}

#[test]
fn dock_rejects_bad_inset() {
    for inset in [-0.1, 0.5] {
        let err = with(|j| {
            j["interactions"] = serde_json::json!({"dock":{"left":{"pose":"p","inset":inset}}})
        })
        .unwrap_err();
        assert!(err.contains("interactions.dock.left.inset"), "{err}");
    }
}

#[test]
fn dock_rejects_unknown_side() {
    assert!(with(
        |j| j["interactions"] = serde_json::json!({"dock":{"top":{"pose":"p","inset":0.1}}})
    )
    .is_err());
}

#[test]
fn menu_effect_rejects_unknown_value() {
    let err = with(|j| j["interactions"] = serde_json::json!({"menu":[{"id":"feed","label":"Cho ăn","poses":["p"],"effect":"fire"}]})).unwrap_err();
    assert!(err.contains("interactions.menu.feed.effect"), "{err}");
}
