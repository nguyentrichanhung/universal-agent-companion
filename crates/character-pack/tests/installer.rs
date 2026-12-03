#![cfg(unix)]
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

fn setup() -> (PathBuf, PathBuf) {
    let d = std::env::temp_dir().join(format!("u2ac-install-test-{}", uuid::Uuid::new_v4()));
    let src = d.join("src");
    fs::create_dir_all(d.join("bin")).unwrap();
    fs::create_dir_all(d.join("home")).unwrap();
    let m: serde_json::Value = serde_json::from_str(include_str!(
        "../../../schemas/examples/rose-chibi.manifest.v1.json"
    ))
    .unwrap();
    for entry in m["states"].as_object().unwrap().values() {
        let p = src.join(entry["asset"].as_str().unwrap());
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::copy("../../characters/test-pack/poses/idle.png", p).unwrap();
    }
    (d, src)
}
fn script(p: &Path, body: &str) {
    fs::write(p, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
}
fn command(d: &Path, src: &Path) -> Command {
    let mut c = Command::new("../../tools/install-rose-chibi.sh");
    c.arg(src)
        .env("HOME", d.join("home"))
        .env("XDG_DATA_HOME", d.join("data"))
        .env("XDG_CONFIG_HOME", d.join("config"))
        .env("PATH", format!("{}:/usr/bin:/bin", d.join("bin").display()))
        .env("TEST_DIR", d)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    c
}
#[test]
fn cargo_fallback_is_locked_and_offline() {
    let (d, src) = setup();
    script(
        &d.join("bin/cargo"),
        "printf '%s\\n' \"$@\" > \"$TEST_DIR/args\"; exit 1",
    );
    let output = command(&d, &src).output().unwrap();
    assert!(!output.status.success());
    let args = fs::read_to_string(d.join("args")).unwrap();
    assert!(args.lines().any(|s| s == "--locked"), "{args}");
    assert!(args.lines().any(|s| s == "--offline"), "{args}");
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn concurrent_installer_is_refused_until_preferences_written() {
    let (d, src) = setup();
    script(&d.join("bin/u2ac-pack"), "touch \"$TEST_DIR/ready\"; while [ ! -f \"$TEST_DIR/release\" ]; do sleep 0.05; done; exit 0");
    let child = command(&d, &src).spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !d.join("ready").exists() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    let ready = d.join("ready").exists();
    let mut second = command(&d, &src).spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut finished = false;
    while Instant::now() < deadline {
        if second.try_wait().unwrap().is_some() {
            finished = true;
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    fs::write(d.join("release"), "").unwrap();
    let first = child.wait_with_output().unwrap();
    let second = second.wait_with_output().unwrap();
    assert!(ready, "first installer did not start");
    assert!(
        finished,
        "second installer was not refused while first held the lock"
    );
    assert!(!second.status.success(), "second installer succeeded");
    assert!(String::from_utf8_lossy(&second.stderr).contains("đang"));
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let (data, config) = platform_dirs(&d, cfg!(target_os = "macos"));
    let dest = data.join("characters/rose-chibi");
    assert!(dest.join("manifest.json").exists());
    assert!(!dest.join(".rose-chibi").exists());
    assert!(config.join("prefs.json").exists());
    fs::remove_dir_all(d).unwrap();
}

fn platform_dirs(d: &Path, macos: bool) -> (PathBuf, PathBuf) {
    if macos {
        let dir = d.join("home/Library/Application Support/io.u2ac.companion");
        (dir.clone(), dir)
    } else {
        (
            d.join("data/io.u2ac.companion"),
            d.join("config/io.u2ac.companion"),
        )
    }
}

#[test]
fn darwin_installer_stays_in_test_home() {
    let (d, src) = setup();
    script(&d.join("bin/uname"), "echo Darwin");
    script(&d.join("bin/u2ac-pack"), "exit 0");
    let output = command(&d, &src).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let (data, config) = platform_dirs(&d, true);
    assert!(data.join("characters/rose-chibi/manifest.json").is_file());
    assert!(config.join("prefs.json").is_file());
    assert!(!d
        .join("data/io.u2ac.companion/characters/rose-chibi")
        .exists());
    fs::remove_dir_all(d).unwrap();
}
