use u2ac_character_pack::dialogue::{dialogue_duration_ms, dialogue_text_ok, render_dialogue_text};

#[test]
fn dialogue_text_bounds() {
    assert!(dialogue_text_ok(&"ế".repeat(140)));
    assert!(!dialogue_text_ok(&"ế".repeat(141)));
    assert!(!dialogue_text_ok("abc\u{202e}def"));
    assert_eq!(
        render_dialogue_text("{Goi} ơi, em thấy {ten} rồi", "chị"),
        "Chị ơi, em thấy chị rồi"
    );
    assert_eq!(dialogue_duration_ms(&"ế".repeat(100)), 8000);
}

#[test]
fn address_is_inserted_literally_once() {
    assert_eq!(
        render_dialogue_text("{Goi} {goi} {ten}", "{goi}x"),
        "{goi}x {goi}x {goi}x"
    );
    assert_eq!(render_dialogue_text("{goi} {ten}", "{ten}"), "{ten} {ten}");
    assert_eq!(
        render_dialogue_text("literal {wat} and }", "anh"),
        "literal {wat} and }"
    );
}

use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use u2ac_character_pack::install::copy_pack_snapshot;
use u2ac_character_pack::{install_pack, pack_view, validate_dir};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("u2ac-dialogue-{}", uuid::Uuid::new_v4()));
        fn copy(src: &Path, dst: &Path) {
            fs::create_dir_all(dst).unwrap();
            for entry in fs::read_dir(src).unwrap() {
                let e = entry.unwrap();
                if e.file_type().unwrap().is_dir() {
                    copy(&e.path(), &dst.join(e.file_name()));
                } else {
                    fs::copy(e.path(), dst.join(e.file_name())).unwrap();
                }
            }
        }
        copy(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../characters/test-pack"),
            &path,
        );
        let mut m: Value =
            serde_json::from_slice(&fs::read(path.join("manifest.json")).unwrap()).unwrap();
        m.as_object_mut().unwrap().remove("dialogue");
        m["id"] = json!("dialogue-test");
        fs::write(path.join("manifest.json"), serde_json::to_vec(&m).unwrap()).unwrap();
        Self(path)
    }
    fn reference(&self, file: &str) {
        let path = self.0.join("manifest.json");
        let mut m: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        m["dialogue"] = json!({"file": file, "lang":"vi"});
        fs::write(path, serde_json::to_vec(&m).unwrap()).unwrap();
    }
    fn write(&self, bytes: &[u8]) {
        self.reference("dialogue.json");
        fs::write(self.0.join("dialogue.json"), bytes).unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn data() -> Value {
    json!({"schema_version":"1.0", "address":{"default":"anh", "choices":["anh","chị"]}, "lines":{"click.head":[{"text":"Em chào {goi}!"}]}})
}
fn set(f: &Fixture, v: &Value) {
    f.write(&serde_json::to_vec(v).unwrap());
}
#[test]
fn legacy_and_parsed_view() {
    let f = Fixture::new();
    let p = validate_dir(&f.0).unwrap();
    assert!(p.manifest.dialogue.is_none());
    assert!(serde_json::to_value(pack_view(&p, |_| String::new()))
        .unwrap()
        .get("dialogue")
        .is_none());
    set(&f, &data());
    let p = validate_dir(&f.0).unwrap();
    assert_eq!(
        pack_view(&p, |_| String::new()).dialogue.unwrap().lines["click.head"][0].text,
        "Em chào {goi}!"
    );
}
#[test]
fn unknown_key_is_warning() {
    let f = Fixture::new();
    let mut d = data();
    d["lines"] = json!({"topic.demo":[{"text":"Hello"}]});
    set(&f, &d);
    let p = validate_dir(&f.0).unwrap();
    let view = pack_view(&p, |_| String::new());
    assert_eq!(view.warnings.len(), 1);
    assert!(view.dialogue.unwrap().lines.contains_key("topic.demo"));
    let out = Command::new(env!("CARGO_BIN_EXE_u2ac-pack"))
        .arg("validate")
        .arg(&f.0)
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("topic.demo"));
}
#[test]
fn dialogue_invalid_files() {
    let f = Fixture::new();
    for bytes in [vec![b' '; 524289], vec![0xff]] {
        f.write(&bytes);
        assert!(validate_dir(&f.0).is_err());
    }
    let mut cases = Vec::new();
    for text in [
        "".to_owned(),
        " ".to_owned(),
        "x".repeat(141),
        "x\ny".into(),
        "x\u{202e}y".into(),
        "{wat}".into(),
        "{".into(),
    ] {
        let mut d = data();
        d["lines"]["click.head"][0]["text"] = json!(text);
        cases.push(d);
    }
    for line in [
        json!({"text":"hi","pose":"missing"}),
        json!({"text":"hi","when":{"night":"yes"}}),
        json!({"text":"hi","when":{"night":true,"other":true}}),
    ] {
        let mut d = data();
        d["lines"]["click.head"][0] = line;
        cases.push(d);
    }
    for version in [json!("2.0"), json!("1.1"), Value::Null] {
        let mut d = data();
        if version.is_null() {
            d.as_object_mut().unwrap().remove("schema_version");
        } else {
            d["schema_version"] = version;
        }
        cases.push(d);
    }
    for address in [
        json!({"choices":["anh"]}),
        json!({"default":"bad","choices":["anh"]}),
        json!({"default":"anh","choices":["anh","anh"]}),
    ] {
        let mut d = data();
        d["address"] = address;
        cases.push(d);
    }
    let mut d = data();
    d["lines"] = json!({"idle.chat": vec![json!({"text":"ok"}); 1000], "idle.night": vec![json!({"text":"ok"}); 1001]});
    cases.push(d);
    let mut d = data();
    d["address"] = json!({"default":"a".repeat(48),"choices":["a".repeat(48)]});
    d["lines"]["click.head"][0]["text"] = json!(format!("{}{{goi}}", "x".repeat(134)));
    cases.push(d);
    for d in cases {
        set(&f, &d);
        assert!(validate_dir(&f.0).is_err(), "{d}");
    }
    let mut d = data();
    d["lines"] = json!({"idle.chat":vec![json!({"text":"ok"}); 1000], "idle.night":vec![json!({"text":"ok"}); 1000]});
    set(&f, &d);
    assert!(validate_dir(&f.0).is_ok());
    let mut bytes = serde_json::to_vec(&data()).unwrap();
    bytes.resize(524288, b' ');
    f.write(&bytes);
    assert!(validate_dir(&f.0).is_ok());
}
#[test]
fn invalid_address_cannot_escape_template_validation() {
    let f = Fixture::new();
    let template = "{Goi} ơi, em thấy {ten} và {goi}!";
    for good in ["anh", "chị"] {
        assert!(dialogue_text_ok(&render_dialogue_text(template, good)));
    }
    for bad in ["a\u{061c}nh", "a\u{2028}nh", "a\u{2029}nh"] {
        assert!(!dialogue_text_ok(&render_dialogue_text(template, bad)));
        let mut d = data();
        d["lines"]["click.head"][0]["text"] = json!("hello");
        d["address"]["choices"] = json!(["anh", bad]);
        set(&f, &d);
        assert!(validate_dir(&f.0).is_err());
        d["address"]["default"] = json!(bad);
        set(&f, &d);
        assert!(validate_dir(&f.0).is_err());
    }
}
#[test]
fn dialogue_install_rejects_unsafe_or_bad_replacement() {
    let f = Fixture::new();
    set(&f, &data());
    let store = f.0.with_extension("store");
    install_pack(&f.0, &store).unwrap();
    let old = fs::read(store.join("dialogue-test/dialogue.json")).unwrap();
    for path in ["../dialogue.json", "/tmp/dialogue.json"] {
        f.reference(path);
        assert!(install_pack(&f.0, &store).is_err());
        assert_eq!(
            fs::read(store.join("dialogue-test/dialogue.json")).unwrap(),
            old
        );
    }
    f.write(b"bad");
    assert!(install_pack(&f.0, &store).is_err());
    assert_eq!(
        fs::read(store.join("dialogue-test/dialogue.json")).unwrap(),
        old
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        fs::remove_file(f.0.join("dialogue.json")).unwrap();
        symlink(
            store.join("dialogue-test/dialogue.json"),
            f.0.join("dialogue.json"),
        )
        .unwrap();
        assert!(install_pack(&f.0, &store).is_err());
        f.reference("link/dialogue.json");
        symlink(store.join("dialogue-test"), f.0.join("link")).unwrap();
        assert!(install_pack(&f.0, &store).is_err());
        assert_eq!(
            fs::read(store.join("dialogue-test/dialogue.json")).unwrap(),
            old
        );
    }
    fs::remove_dir_all(store).unwrap();
}
#[test]
fn copy_snapshot_keeps_dialogue_off_asset_scope() {
    let f = Fixture::new();
    set(&f, &data());
    let p = validate_dir(&f.0).unwrap();
    let dest = f.0.with_extension("snapshot");
    fs::create_dir(&dest).unwrap();
    let snapshot = copy_pack_snapshot(&p, &dest).unwrap();
    assert!(dest.join("dialogue.json").exists());
    assert!(snapshot.dialogue.is_some());
    assert!(snapshot.files.contains(&snapshot.dir.join("dialogue.json")));
    assert!(snapshot
        .asset_files()
        .all(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("png" | "webp"))));
    fs::remove_dir_all(dest).unwrap();
}

#[test]
fn growth_conditions_are_validated_and_serialized() {
    let f = Fixture::new();
    let load_line_with_when = |when: &str| {
        let mut d = data();
        d["lines"]["click.head"][0]["when"] = serde_json::from_str(when).unwrap();
        set(&f, &d);
        validate_dir(&f.0)
    };
    let condition = r#"{"mood":"low","bond_min":7,"satiety_below":30}"#;
    assert!(load_line_with_when(condition).is_ok());
    for valid in [
        condition,
        r#"{"mood":"mid","bond_min":1,"satiety_below":0}"#,
        r#"{"night":false,"mood":"high","bond_min":21,"satiety_below":100}"#,
    ] {
        let pack = load_line_with_when(valid).unwrap();
        let view = serde_json::to_value(pack_view(&pack, |_| String::new())).unwrap();
        assert_eq!(
            view["dialogue"]["lines"]["click.head"][0]["when"],
            serde_json::from_str::<Value>(valid).unwrap()
        );
    }
    for invalid in [
        r#"{"mood":"sad","bond_min":22,"satiety_below":101}"#,
        r#"{"mood":"sad"}"#,
        r#"{"bond_min":22}"#,
        r#"{"bond_min":0}"#,
        r#"{"satiety_below":101}"#,
        r#"{"satiety_below":-1}"#,
        r#"{}"#,
    ] {
        assert!(load_line_with_when(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn all_growth_and_game_speech_keys_are_recognized() {
    let f = Fixture::new();
    let mut d = data();
    d["lines"] = json!({});
    for key in [
        "growth.levelup",
        "growth.achievement",
        "growth.signin",
        "growth.quest",
        "growth.hungry",
        "growth.egg",
        "game.win",
        "game.draw",
        "game.lose",
        "game.start",
    ] {
        d["lines"][key] = json!([{"text":"Em đây!"}]);
    }
    set(&f, &d);
    assert_eq!(validate_dir(&f.0).unwrap().warnings, Vec::<String>::new());
}
