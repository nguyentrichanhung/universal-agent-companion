mod common;

use common::TestDir;
use std::{fs, sync::mpsc, thread, time::Duration};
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
    let initial = r#"{"active_pack":"test-pack"}"#;
    fs::write(&path, initial).unwrap();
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
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    assert_eq!(std::io::read_to_string(previous).unwrap(), initial);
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
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);

    fs::remove_dir(&backup).unwrap();
    save(&path, &Prefs::default()).unwrap();
    assert_eq!(fs::read(&backup).unwrap(), b"{broken");
    assert_eq!(load(&path).unwrap(), Prefs::default());
}

#[test]
fn prefs_concurrent_recovery_keeps_original_backup() {
    let dir = TestDir::new();
    let path = dir.path().join("prefs.json");
    let backup = dir.path().join("prefs.json.bak");
    fs::write(&path, b"{original").unwrap();
    thread::scope(|scope| {
        // Hold the first writer's lock while a second writer attempts its save.
        let first = fs::File::create(dir.path().join("prefs.json.lock")).unwrap();
        first.lock().unwrap();
        let (started, start) = mpsc::channel();
        let (finished, finish) = mpsc::channel();
        let (loaded, result) = mpsc::channel();
        let path = &path;
        scope.spawn(move || {
            started.send(()).unwrap();
            let prefs = Prefs {
                x: Some(2),
                ..Prefs::default()
            };
            finished.send(save(path, &prefs)).unwrap();
        });
        scope.spawn(move || loaded.send(load(path)).unwrap());
        start.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(
            finish.recv_timeout(Duration::from_millis(300)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        assert!(matches!(result.try_recv(), Err(mpsc::TryRecvError::Empty)));
        assert_eq!(fs::read(path).unwrap(), b"{original");
        assert!(!backup.exists());

        // Simulate the first writer completing recovery and replacement before releasing the lock.
        fs::rename(path, &backup).unwrap();
        let temp = dir.path().join("first.json");
        fs::write(&temp, br#"{"x":1}"#).unwrap();
        fs::rename(temp, path).unwrap();
        drop(first);
        finish
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap();
        let observed = result
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap();
        assert!(matches!(observed.x, Some(1 | 2)));
    });
    assert_eq!(fs::read(backup).unwrap(), b"{original");
    assert_eq!(load(&path).unwrap().x, Some(2));
}

#[test]
fn prefs_save_preserves_pack_selected_since_load() {
    let dir = TestDir::new();
    let path = dir.path().join("prefs.json");
    fs::write(&path, br#"{"active_pack":"test-pack"}"#).unwrap();
    let mut prefs = load(&path).unwrap();
    fs::write(&path, br#"{"active_pack":"rose-chibi"}"#).unwrap();
    prefs.x = Some(42);
    save(&path, &prefs).unwrap();
    let restarted = load(&path).unwrap();
    assert_eq!(restarted.active_pack.as_deref(), Some("rose-chibi"));
    assert_eq!(restarted.x, Some(42));
}
