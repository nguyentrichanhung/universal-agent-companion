use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use u2ac_character_pack::{
    install::{copy_pack_snapshot, install_pack_then},
    install_pack, pack_view, recover, validate_dir, PackError,
};

const ANH: &str = "voice/anh/clip-a.mp3";
const CHI: &str = "voice/chi/clip-b.mp3";
const ID3: &[u8] = b"ID3\x04\x00\x00\x00\x00\x00\x00";
const MPEG: &[u8] = b"\xff\xf3\x64\xc4";

struct Fixture {
    root: PathBuf,
    source: PathBuf,
    store: PathBuf,
    manifest: Value,
}

impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("u2ac-extended-{}", uuid::Uuid::new_v4()));
        let source = root.join("source");
        let store = root.join("characters");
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
            store,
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
    fn clip(&self, path: &str, bytes: &[u8]) {
        let path = self.source.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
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

fn tree_bytes(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn collect(root: &Path, dir: &Path, result: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect(root, &path, result);
            } else {
                result.insert(
                    path.strip_prefix(root).unwrap().into(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    let mut result = BTreeMap::new();
    collect(dir, dir, &mut result);
    result
}

#[test]
fn audio_is_validated_and_snapshotted() {
    let mut f = Fixture::new();
    let disk_schema = schema(include_str!("../../../schemas/dialogue.v1.schema.json"));
    let view_schema = schema(include_str!("../../../schemas/pack-view.v1.schema.json"));
    let mut data = dialogue(json!({"text": "Chào {goi}!",
        "when": {"topic": "bug", "night": false, "mood": "low", "bond_min": 7, "satiety_below": 30},
        "audio": {"anh": ANH, "chị": CHI}}));
    assert!(disk_schema.is_valid(&data));
    f.write_dialogue(&data);
    f.clip(ANH, ID3);
    f.clip(CHI, MPEG);
    f.clip("voice/anh/unreferenced.mp3", ID3);
    let source = validate_dir(&f.source).unwrap();
    assert!(!source
        .asset_files()
        .any(|path| path.ends_with("unreferenced.mp3")));
    install_pack(&f.source, &f.store).unwrap();
    let installed = f.store.join("extended-pack");
    let pack = validate_dir(&installed).unwrap();
    let dest = f.root.join("snapshot");
    fs::create_dir(&dest).unwrap();
    let snapshot = copy_pack_snapshot(&pack, &dest).unwrap();
    for pack in [&pack, &snapshot] {
        for path in ["dialogue.json", ANH, CHI] {
            assert!(pack.files.contains(&pack.dir.join(path)), "{path}");
        }
        for path in [ANH, CHI] {
            assert!(pack
                .asset_files()
                .any(|asset| *asset == pack.dir.join(path)));
        }
        assert!(!pack.dir.join("voice/anh/unreferenced.mp3").exists());
        let view =
            serde_json::to_value(pack_view(pack, |p| format!("asset://{}?v=7", p.display())))
                .unwrap();
        assert!(view_schema.is_valid(&view));
        for field in ["keyword_poses", "tool_kind_poses", "weather_poses"] {
            assert_eq!(
                view["interactions"][field],
                f.manifest["interactions"][field]
            );
        }
        let lines = &view["dialogue"]["lines"]["work.thinking"];
        assert_eq!(lines[0]["when"], data["lines"]["work.thinking"][0]["when"]);
        assert_eq!(
            lines[0]["audio"],
            json!({
                "anh": format!("asset://{}?v=7", pack.dir.join(ANH).display()),
                "chị": format!("asset://{}?v=7", pack.dir.join(CHI).display())
            })
        );
        assert_eq!(lines[1], data["lines"]["work.thinking"][1]);
        assert_eq!(fs::read(pack.dir.join(ANH)).unwrap(), ID3);
        assert_eq!(fs::read(pack.dir.join(CHI)).unwrap(), MPEG);
    }

    let old = tree_bytes(&installed);
    let original_snapshot = tree_bytes(&dest);
    f.manifest["interactions"]["weather_poses"] = json!({"rain": ["demo"]});
    data["lines"]["work.thinking"][0]["when"]["topic"] = json!("deploy");
    data["lines"]["work.thinking"][0]["audio"]["chị"] = json!("voice/chi/missing.mp3");
    f.write_dialogue(&data);
    assert!(install_pack(&f.source, &f.store).is_err());
    assert_eq!(tree_bytes(&installed), old);

    data["lines"]["work.thinking"][0]["audio"]["chị"] = json!(CHI);
    f.write_dialogue(&data);
    f.clip(ANH, MPEG);
    assert!(install_pack_then(&f.source, &f.store, |path, _| {
        assert_eq!(fs::read(path.join(ANH)).unwrap(), MPEG);
        Err::<(), _>(vec![PackError::Manifest("activation interrupted".into())])
    })
    .is_err());
    assert_eq!(tree_bytes(&installed), old);

    // Simulate an interruption between moving the old directory and promoting staging.
    let nonce = uuid::Uuid::new_v4();
    fs::rename(
        &installed,
        f.store.join(format!(".old-extended-pack-{nonce}")),
    )
    .unwrap();
    let partial = f.store.join(format!(".import-{nonce}"));
    fs::create_dir(&partial).unwrap();
    fs::write(partial.join("dialogue.json"), b"partial").unwrap();
    recover(&f.store).unwrap();
    assert!(!partial.exists());
    assert_eq!(tree_bytes(&installed), old);
    assert_eq!(tree_bytes(&dest), original_snapshot);
    validate_dir(&installed).unwrap();
}

#[test]
fn rejects_unsafe_voice_paths_and_headers() {
    let f = Fixture::new();
    f.clip(ANH, ID3);
    f.clip(CHI, MPEG);
    let valid = json!({"text": "Chào {goi}!", "audio": {"anh": ANH, "chị": CHI}});
    let disk_schema = schema(include_str!("../../../schemas/dialogue.v1.schema.json"));
    let reject = |line: &Value| {
        f.write_dialogue(&dialogue(line.clone()));
        assert!(validate_dir(&f.source).is_err(), "{line}");
        assert!(install_pack(&f.source, &f.store).is_err(), "{line}");
    };
    for path in [
        "../clip.mp3",
        "/voice/anh/clip-a.mp3",
        "voice/anh/clip-a.wav",
        "voice/anh/.clip.mp3",
        "voice/chi/clip-b.mp3",
        "voice/anh/Clip.mp3",
        "voice/anh/clip-a.mp3\n",
        "voice/anh/../anh/clip-a.mp3",
        "voice//anh/clip-a.mp3",
        "voice\\anh\\clip-a.mp3",
        "voice/anh/_clip.mp3",
    ] {
        let mut line = valid.clone();
        line["audio"]["anh"] = json!(path);
        assert!(!disk_schema.is_valid(&dialogue(line.clone())), "{line}");
        reject(&line);
    }
    for audio in [
        json!({"anh": ANH}),
        json!({"anh": ANH, "chi": CHI}),
        json!(null),
    ] {
        let line = json!({"text": "Em đây!", "audio": audio});
        assert!(!disk_schema.is_valid(&dialogue(line.clone())), "{line}");
        reject(&line);
    }
    let mut line = valid.clone();
    line["text"] = json!("Chào {ten}!");
    assert!(!disk_schema.is_valid(&dialogue(line.clone())), "{line}");
    reject(&line);
    line = valid.clone();
    line["audio"]["anh"] = json!("voice/anh/missing.mp3");
    assert!(disk_schema.is_valid(&dialogue(line.clone())));
    reject(&line);

    for bad in [
        b"not mp3".as_slice(),
        b"\xff\xff\xff\xff",
        b"\xff\xfb\xf0\x00",
    ] {
        f.clip(ANH, bad);
        reject(&valid);
    }
    f.clip(ANH, ID3);
    fs::File::options()
        .write(true)
        .open(f.source.join(ANH))
        .unwrap()
        .set_len(256 * 1024 + 1)
        .unwrap();
    reject(&valid);

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        f.clip(ANH, ID3);
        let pack = validate_dir(&f.source).unwrap();
        let outside = f.root.join("outside");
        fs::write(&outside, ID3).unwrap();
        fs::remove_file(f.source.join(ANH)).unwrap();
        symlink(outside, f.source.join(ANH)).unwrap();
        reject(&valid);
        let snapshot = f.root.join("snapshot");
        fs::create_dir(&snapshot).unwrap();
        assert!(copy_pack_snapshot(&pack, &snapshot).is_err());
        fs::remove_file(f.source.join(ANH)).unwrap();
        f.clip(ANH, ID3);
        let outside = f.root.join("outside-dir");
        fs::rename(f.source.join("voice"), &outside).unwrap();
        symlink(outside, f.source.join("voice")).unwrap();
        reject(&valid);
        assert!(copy_pack_snapshot(&pack, &snapshot).is_err());
    }
}

#[test]
fn voice_byte_limits_count_unique_references_and_contribute_to_pack_limit() {
    let f = Fixture::new();
    let set_size = |file: &str, bytes: u64| {
        fs::File::options()
            .write(true)
            .open(f.source.join(file))
            .unwrap()
            .set_len(bytes)
            .unwrap();
    };
    let mut lines = Vec::new();
    // 111 * 256 KiB + 2 * 128 KiB = 28 MiB, without using the per-file cap for the last two.
    for i in 0..57 {
        let stem = if i == 0 {
            "a".repeat(64)
        } else {
            format!("clip-{i}")
        };
        let anh = if i == 56 {
            "voice/anh/clip-1.mp3".into() // shared with the second line
        } else {
            let path = format!("voice/anh/{stem}.mp3");
            f.clip(&path, MPEG);
            set_size(&path, 256 * 1024);
            path
        };
        let chi = format!("voice/chi/{stem}.mp3");
        f.clip(&chi, MPEG);
        set_size(&chi, if i >= 55 { 128 * 1024 } else { 256 * 1024 });
        lines.push(json!({"text": "Em đây!", "audio": {"anh": anh, "chị": chi}}));
    }
    let mut data = dialogue(json!({"text": "Em đây!"}));
    data["lines"]["work.thinking"] = json!(lines);
    f.write_dialogue(&data);
    let pack = validate_dir(&f.source).unwrap();
    let dest = f.root.join("snapshot");
    fs::create_dir(&dest).unwrap();
    let snapshot = copy_pack_snapshot(&pack, &dest).unwrap();
    assert_eq!(snapshot.files.len(), pack.files.len());
    assert!(install_pack(&f.source, &f.store).is_ok());

    set_size("voice/chi/clip-56.mp3", 128 * 1024 + 1);
    for errors in [
        validate_dir(&f.source).unwrap_err(),
        install_pack(&f.source, &f.store).unwrap_err(),
    ] {
        assert!(
            errors.iter().any(|e| e.to_string().contains("28 MiB")),
            "{errors:?}"
        );
    }
    set_size("voice/chi/clip-56.mp3", 128 * 1024);
    let mut remain = (64 * 1024 * 1024)
        - tree_bytes(&f.source)
            .values()
            .map(|b| b.len() as u64)
            .sum::<u64>();
    let mut i = 0;
    while remain > 0 {
        let len = remain.min(4 * 1024 * 1024);
        let file = format!("filler-{i}");
        fs::File::create(f.source.join(&file)).unwrap();
        set_size(&file, len);
        remain -= len;
        i += 1;
    }
    assert!(validate_dir(&f.source).is_ok());
    fs::write(f.source.join("one-more-byte"), b"x").unwrap();
    let errors = validate_dir(&f.source).unwrap_err();
    assert!(
        errors.iter().any(|e| e.to_string().contains("64 MiB")),
        "{errors:?}"
    );
}
