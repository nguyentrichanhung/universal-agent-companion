use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};
use u2ac_character_pack::{pack_view, validate_dir};

struct Fixture {
    root: PathBuf,
    source: PathBuf,
    manifest: Value,
}

impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("u2ac-extended-{}", uuid::Uuid::new_v4()));
        let source = root.join("source");
        let mut manifest: Value =
            serde_json::from_str(include_str!("../../../characters/test-pack/manifest.json"))
                .unwrap();
        manifest["id"] = json!("extended-pack");
        manifest["poses"] = json!({"demo": {"asset": "poses/idle.png", "animation": "none"}});
        manifest["interactions"] = json!({
            "keyword_poses": {"thanks": "demo"},
            "tool_kind_poses": {"review": "demo"},
            "weather_poses": {"sunny": ["demo"]}
        });
        fs::create_dir_all(source.join("poses")).unwrap();
        for state in manifest["states"].as_object().unwrap().values() {
            let asset = state["asset"].as_str().unwrap();
            fs::copy(
                Path::new("../../characters/test-pack").join(asset),
                source.join(asset),
            )
            .unwrap();
        }
        let fixture = Self {
            root,
            source,
            manifest,
        };
        fixture.write_manifest(&fixture.manifest);
        fixture
    }

    fn write_manifest(&self, manifest: &Value) {
        fs::write(self.source.join("manifest.json"), manifest.to_string()).unwrap();
    }

    fn write_dialogue(&self, dialogue: &Value) {
        let mut manifest = self.manifest.clone();
        manifest["dialogue"] = json!({"file": "dialogue.json", "lang": "vi"});
        self.write_manifest(&manifest);
        fs::write(self.source.join("dialogue.json"), dialogue.to_string()).unwrap();
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

fn dialogue(line: Value) -> Value {
    json!({"schema_version": "1.0", "address": {"default": "anh", "choices": ["anh", "chị"]},
        "lines": {"work.thinking": [line, {"text": "Chờ em nhé!"}]}})
}

fn schema(source: &str) -> jsonschema::Validator {
    jsonschema::validator_for(&serde_json::from_str(source).unwrap()).unwrap()
}

#[test]
fn extended_maps_reference_only_poses() {
    let f = Fixture::new();
    let manifest_schema = schema(include_str!(
        "../../../schemas/character-pack.v1.schema.json"
    ));
    let view_schema = schema(include_str!("../../../schemas/pack-view.v1.schema.json"));
    let pack = validate_dir(&f.source).unwrap();
    let view = serde_json::to_value(pack_view(&pack, |_| "asset://test".into())).unwrap();
    assert!(manifest_schema.is_valid(&f.manifest));
    assert!(view_schema.is_valid(&view));
    for (field, invalid) in [
        ("keyword_poses", json!({"unknown": "demo"})),
        ("keyword_poses", json!({"thanks": ["demo"]})),
        ("tool_kind_poses", json!({"read": "demo"})),
        ("tool_kind_poses", json!({"review": false})),
        ("weather_poses", json!({"Sunny": ["demo"]})),
        ("weather_poses", json!({"sunny": "demo"})),
        ("weather_poses", json!({"sunny": vec!["demo"; 65]})),
    ] {
        let mut manifest = f.manifest.clone();
        let mut view = view.clone();
        manifest["interactions"][field] = invalid.clone();
        view["interactions"][field] = invalid;
        f.write_manifest(&manifest);
        assert!(validate_dir(&f.source).is_err(), "{manifest}");
        assert!(!manifest_schema.is_valid(&manifest), "{manifest}");
        assert!(!view_schema.is_valid(&view), "{view}");
    }
    for (field, missing) in [
        ("keyword_poses", json!({"thanks": "missing"})),
        ("tool_kind_poses", json!({"review": "missing"})),
        ("weather_poses", json!({"sunny": ["missing"]})),
    ] {
        let mut manifest = f.manifest.clone();
        manifest["interactions"][field] = missing;
        f.write_manifest(&manifest);
        assert!(validate_dir(&f.source).is_err(), "{manifest}");
    }
}

#[test]
fn topic_uses_the_existing_dialogue_predicate() {
    let f = Fixture::new();
    let view_schema = schema(include_str!("../../../schemas/pack-view.v1.schema.json"));
    let dialogue_schema = schema(include_str!("../../../schemas/dialogue.v1.schema.json"));
    let mut data = dialogue(json!({"text": "Em đây!", "when": {"topic": "bug"}}));
    for key in ["keyword.thanks", "work.kind.review", "weather.sunny"] {
        data["lines"][key] = json!([{"text": "Em đây!"}]);
    }
    f.write_dialogue(&data);
    let pack = validate_dir(&f.source).unwrap();
    let mut view = serde_json::to_value(pack_view(&pack, |_| "asset://test".into())).unwrap();
    assert_eq!(view["dialogue"], data);
    assert_eq!(view["warnings"], json!([]));
    assert!(dialogue_schema.is_valid(&data));
    assert!(view_schema.is_valid(&view));
    for bad in [json!("unknown"), json!(null), json!(7)] {
        data["lines"]["work.thinking"][0]["when"] = json!({"topic": bad, "bond_min": 7});
        f.write_dialogue(&data);
        assert!(validate_dir(&f.source).is_err(), "{data}");
        view["dialogue"] = data.clone();
        assert!(!view_schema.is_valid(&view), "{data}");
        assert!(!dialogue_schema.is_valid(&data), "{data}");
    }
}
