mod common;

use common::TestDir;
use std::fs;
use u2ac_desktop::prefs::{load, save, Prefs};

#[test]
fn prefs_corrupt_file_backed_up() {
    let dir = TestDir::new();
    let path = dir.path().join("prefs.json");
    for bad in [b"{".as_slice(), b"\xff".as_slice()] {
        fs::write(&path, bad).unwrap();
        assert_eq!(load(&path).unwrap(), Prefs::default());
        assert!(!path.exists());
        assert_eq!(fs::read(dir.path().join("prefs.json.bak")).unwrap(), bad);
    }
}

#[test]
fn prefs_click_through_reset_on_load() {
    let dir = TestDir::new();
    let path = dir.path().join("prefs.json");
    fs::write(&path, r#"{"click_through":true}"#).unwrap();
    assert_eq!(load(&path).unwrap(), Prefs::default());
    assert!(!dir.path().join("prefs.json.bak").exists());
}

#[test]
fn prefs_scale_clamped() {
    let dir = TestDir::new();
    let path = dir.path().join("prefs.json");
    for (input, expected) in [(0.1, 0.5), (1.5, 1.5), (8.0, 2.0)] {
        fs::write(&path, format!(r#"{{"scale":{input}}}"#)).unwrap();
        assert_eq!(load(&path).unwrap().scale, expected);
    }
    assert_eq!(Prefs::default().scale, 1.0);
}

#[test]
fn prefs_save_is_atomic() {
    let dir = TestDir::new();
    let path = dir.path().join("prefs.json");
    fs::write(&path, b"{}").unwrap();
    let previous = fs::File::open(&path).unwrap();
    let prefs = Prefs {
        x: Some(-25),
        y: Some(200),
        reduced_motion: true,
        scale: 1.25,
        active_pack: Some("test-pack".into()),
        ..Prefs::default()
    };
    save(&path, &prefs).unwrap();
    assert_eq!(load(&path).unwrap(), prefs);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    assert_eq!(std::io::read_to_string(previous).unwrap(), "{}");
}

#[test]
fn prefs_failed_backup_surfaces_error_and_blocks_replacement() {
    let dir = TestDir::new();
    let path = dir.path().join("prefs.json");
    let backup = dir.path().join("prefs.json.bak");
    fs::write(&path, b"{broken").unwrap();
    fs::create_dir(&backup).unwrap();
    assert!(load(&path).unwrap_err().to_string().contains("sao lưu"));
    assert!(save(&path, &Prefs::default())
        .unwrap_err()
        .to_string()
        .contains("sao lưu"));
    assert_eq!(fs::read(&path).unwrap(), b"{broken");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);

    fs::remove_dir(&backup).unwrap();
    save(&path, &Prefs::default()).unwrap();
    assert_eq!(fs::read(&backup).unwrap(), b"{broken");
    assert_eq!(load(&path).unwrap(), Prefs::default());
}
