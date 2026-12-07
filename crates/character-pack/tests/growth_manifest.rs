use serde_json::{json, Value};
use u2ac_character_pack::manifest::load_manifest;

fn base() -> Value {
    let mut v: Value =
        serde_json::from_str(include_str!("../../../characters/test-pack/manifest.json")).unwrap();
    v["poses"] = json!({"happy": {"asset": "poses/idle.png", "animation": "none"}});
    v["interactions"] = json!({"menu": [{"id":"feed", "label":"Feed", "poses":["happy"], "growth":"feed"}], "bond":{"3":{"idle":["happy"]},"5":{"title":"Rose"},"7":{"egg":"happy"}}, "growth_poses":{"levelup":"happy"}, "games":{"memory_faces":["happy"]}});
    v["display_name"] = json!("Rose");
    v
}
fn load(v: &Value) -> Result<u2ac_character_pack::manifest::PackManifest, String> {
    load_manifest(&v.to_string())
}
#[test]
fn growth_metadata_and_validation() {
    let v = base();
    let parsed = load(&v).unwrap();
    let serialized = serde_json::to_value(parsed).unwrap();
    assert_eq!(serialized["display_name"], "Rose");
    assert_eq!(serialized["interactions"]["menu"][0]["growth"], "feed");
    for (path, value, expected) in [
        ("growth", json!("offer"), "growth"),
        ("egg", json!("missing"), "bond.7.egg"),
        ("faces", json!(["missing"]), "games.memory_faces"),
        ("faces", json!(["happy", "happy"]), "games.memory_faces"),
        ("name", json!("x".repeat(25)), "display_name"),
        ("bond", json!({"4":{}}), "bond"),
    ] {
        let mut bad = v.clone();
        match path {
            "growth" => bad["interactions"]["menu"][0]["growth"] = value,
            "egg" => bad["interactions"]["bond"]["7"]["egg"] = value,
            "faces" => bad["interactions"]["games"]["memory_faces"] = value,
            "name" => bad["display_name"] = value,
            _ => bad["interactions"]["bond"] = value,
        }
        assert!(load(&bad).unwrap_err().contains(expected), "{path}");
    }
    let old: Value =
        serde_json::from_str(include_str!("../../../characters/test-pack/manifest.json")).unwrap();
    assert!(load(&old).is_ok());
    for label in ["A\u{001b}B", "A\u{202e}B"] {
        let mut legacy = v.clone();
        legacy["interactions"]["menu"][0]["label"] = json!(label);
        assert!(load(&legacy).is_ok());
        legacy["display_name"] = json!(label);
        assert!(load(&legacy).is_err());
    }
}

#[test]
fn view_passes_growth_and_omits_empty_metadata() {
    use std::path::PathBuf;
    use u2ac_character_pack::{pack_view, ValidPack};
    let manifest = load(&base()).unwrap();
    let files = manifest
        .states
        .values()
        .map(|s| PathBuf::from(&s.asset))
        .chain(manifest.poses.values().map(|p| PathBuf::from(&p.asset)))
        .collect();
    let pack = ValidPack {
        dir: PathBuf::new(),
        manifest,
        files,
        dialogue: None,
        warnings: Vec::new(),
    };
    let wire =
        serde_json::to_value(pack_view(&pack, |p| p.to_string_lossy().into_owned())).unwrap();
    assert_eq!(wire["display_name"], "Rose");
    assert_eq!(wire["interactions"]["bond"]["7"]["egg"], "happy");
    assert_eq!(
        wire["interactions"]["games"]["memory_faces"],
        json!(["happy"])
    );
    let mut old = base();
    old.as_object_mut().unwrap().remove("display_name");
    old.as_object_mut().unwrap().remove("interactions");
    let manifest = load(&old).unwrap();
    let files = manifest
        .states
        .values()
        .map(|s| PathBuf::from(&s.asset))
        .chain(manifest.poses.values().map(|p| PathBuf::from(&p.asset)))
        .collect();
    let pack = ValidPack {
        dir: PathBuf::new(),
        manifest,
        files,
        dialogue: None,
        warnings: Vec::new(),
    };
    let wire =
        serde_json::to_value(pack_view(&pack, |p| p.to_string_lossy().into_owned())).unwrap();
    assert!(wire.get("display_name").is_none());
    for key in ["bond", "growth_poses", "games"] {
        assert!(wire["interactions"].get(key).is_none());
    }
}

#[test]
fn explicit_null_growth_fields_are_rejected() {
    for path in [
        "display_name",
        "growth",
        "3",
        "5",
        "7",
        "levelup",
        "achievement",
        "hungry",
        "game_win",
        "game_lose",
    ] {
        let mut v = base();
        match path {
            "display_name" => v[path] = Value::Null,
            "growth" => v["interactions"]["menu"][0][path] = Value::Null,
            "3" | "5" | "7" => v["interactions"]["bond"][path] = Value::Null,
            _ => v["interactions"]["growth_poses"][path] = Value::Null,
        }
        assert!(load(&v).is_err(), "accepted null at {path}");
    }
}

#[test]
fn growth_limits_and_nested_fields_are_validated() {
    let mut v = base();
    for title in ["", "x".repeat(25).as_str(), "bad\u{202e}"] {
        v["interactions"]["bond"]["5"]["title"] = json!(title);
        assert!(load(&v).unwrap_err().contains("bond.5.title"));
    }
    v["interactions"]["bond"]["5"]["title"] = json!("🌹".repeat(24));
    assert!(load(&v).is_ok());
    for field in ["levelup", "achievement", "hungry", "game_win", "game_lose"] {
        let mut bad = v.clone();
        bad["interactions"]["growth_poses"][field] = json!("unknown");
        assert!(load(&bad)
            .unwrap_err()
            .contains(&format!("growth_poses.{field}")));
    }
    for field in ["bond", "growth_poses", "games"] {
        let mut bad = v.clone();
        bad["interactions"][field]["unknown"] = json!("bad");
        assert!(load(&bad).is_err(), "{field}");
    }
    let faces: Vec<String> = (0..17).map(|n| format!("face{n}")).collect();
    for face in &faces {
        v["poses"][face] = json!({"asset":"poses/idle.png", "animation":"none"});
    }
    v["interactions"]["games"]["memory_faces"] = json!(&faces[..16]);
    assert!(load(&v).is_ok());
    v["interactions"]["games"]["memory_faces"] = json!(faces);
    assert!(load(&v).unwrap_err().contains("games.memory_faces"));
}
