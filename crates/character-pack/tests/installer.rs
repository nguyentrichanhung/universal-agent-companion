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
    let poses = m["poses"].as_object().into_iter().flat_map(|p| p.values());
    for entry in m["states"].as_object().unwrap().values().chain(poses) {
        let p = src.join(entry["asset"].as_str().unwrap());
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        image::DynamicImage::new_rgba8(2, 2).save(p).unwrap();
    }
    script(&d.join("bin/pgrep"), "exit 1");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_u2ac-pack"), d.join("bin/u2ac-pack")).unwrap();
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
    fs::remove_file(d.join("bin/u2ac-pack")).unwrap();
    script(
        &d.join("bin/cargo"),
        // The probe `view` succeeds like a current CLI; the real install then fails.
        "printf '%s\\n' \"$@\" > \"$TEST_DIR/args\"; case \" $* \" in *' view '*) echo '{\"poses\":{\"probe\":{}},\"dialogue\":{\"lines\":{\"idle.chat\":[{\"text\":\"probe dialogue\",\"pose\":\"probe\",\"audio\":{\"anh\":\"voice/anh/probe.mp3\",\"chị\":\"voice/chi/probe.mp3\"}}]}}}'; exit 0;; esac; exit 1",
    );
    // An installed u2ac-pack (e.g. from the .deb in /usr/bin) would bypass the fallback,
    // so expose only the tools the script needs.
    for tool in [
        "dirname", "id", "uname", "mkdir", "rm", "mktemp", "cp", "python3", "grep",
    ] {
        let found = ["/usr/bin", "/bin", "/usr/local/bin", "/opt/homebrew/bin"]
            .iter()
            .map(|dir| Path::new(dir).join(tool))
            .find(|p| p.exists())
            .unwrap_or_else(|| panic!("{tool} not found"));
        std::os::unix::fs::symlink(found, d.join("bin").join(tool)).unwrap();
    }
    let output = command(&d, &src)
        .env("PATH", d.join("bin"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    let args = fs::read_to_string(d.join("args")).unwrap();
    assert!(args.lines().any(|s| s == "--locked"), "{args}");
    assert!(args.lines().any(|s| s == "--offline"), "{args}");
    assert!(args.lines().any(|s| s == "install"), "{args}");
    let (data, _) = platform_dirs(&d, cfg!(target_os = "macos"));
    assert_eq!(
        args.lines().last(),
        Some(data.join("characters").to_str().unwrap())
    );
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn concurrent_installer_is_refused_while_import_lock_is_held() {
    let (d, src) = setup();
    let (data, config) = platform_dirs(&d, cfg!(target_os = "macos"));
    let characters = data.join("characters");
    fs::create_dir_all(&characters).unwrap();
    let lock = fs::File::create(characters.join(".import.lock")).unwrap();
    lock.lock().unwrap();
    let output = command(&d, &src).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("đang"));
    assert!(!characters.join("rose-chibi").exists());
    assert!(!config.join("prefs.json").exists());
    drop(lock);
    let output = command(&d, &src).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(characters.join("rose-chibi/manifest.json").is_file());
    assert!(config.join("prefs.json").is_file());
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

#[test]
fn installer_refuses_when_companion_is_running() {
    let (d, src) = setup();
    script(&d.join("bin/pgrep"), "echo 123; exit 0");
    let output = command(&d, &src).output().unwrap();
    let (data, config) = platform_dirs(&d, cfg!(target_os = "macos"));
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Thoát"));
    assert!(!data.join("characters/rose-chibi").exists());
    assert!(!config.join("prefs.json").exists());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn installer_waits_for_app_prefs_lock_and_merges_latest_settings() {
    let (d, src) = setup();
    let (_, config) = platform_dirs(&d, cfg!(target_os = "macos"));
    fs::create_dir_all(&config).unwrap();
    let lock = fs::File::create(config.join("prefs.json.lock")).unwrap();
    lock.lock().unwrap();
    let path = config.join("prefs.json");
    fs::write(&path, br#"{"x":1,"active_pack":"test-pack"}"#).unwrap();
    let mut child = command(&d, &src).spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let (data, _) = platform_dirs(&d, cfg!(target_os = "macos"));
    let installed = data.join("characters/rose-chibi/manifest.json");
    while !installed.exists() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    thread::sleep(Duration::from_millis(300));
    let done_while_locked = child.try_wait().unwrap().is_some();
    fs::write(
        &path,
        br#"{"x":42,"reduced_motion":true,"active_pack":"test-pack"}"#,
    )
    .unwrap();
    drop(lock);
    let output = child.wait_with_output().unwrap();
    assert!(installed.exists());
    assert!(!done_while_locked, "installer bypassed the app's lock");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let prefs: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(
        prefs,
        serde_json::json!({"x":42,"reduced_motion":true,"active_pack":"rose-chibi"})
    );
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn installer_accepts_source_ancestor_symlink_but_rejects_source_root_and_asset_links() {
    use std::os::unix::fs::symlink;
    let (d, src) = setup();
    let alias = d.join("ancestor");
    symlink(&d, &alias).unwrap();
    let output = command(&d, &alias.join("src")).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let root_link = d.join("root-link");
    symlink(&src, &root_link).unwrap();
    assert!(!command(&d, &root_link.join("."))
        .output()
        .unwrap()
        .status
        .success());
    let asset = fs::read_dir(src.join("assets/generated"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let real = d.join("real.png");
    fs::rename(&asset, &real).unwrap();
    symlink(&real, &asset).unwrap();
    assert!(!command(&d, &src).output().unwrap().status.success());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn installer_reports_unreadable_source_asset_without_leaking_its_path() {
    let (d, src) = setup();
    let relative = "assets/generated/dsh-whale-state-idle-cute.webp";
    let asset = src.join(relative);
    fs::set_permissions(&asset, fs::Permissions::from_mode(0o000)).unwrap();
    match fs::File::open(&asset) {
        Ok(_) => {
            // Root (or an equivalent capability) can bypass mode bits.
            fs::remove_dir_all(d).unwrap();
            return;
        }
        Err(e) => assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied),
    }
    let output = command(&d, &src).output().unwrap();
    fs::remove_dir_all(d).unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!stderr.contains("Traceback"), "{stderr}");
    assert!(!stderr.contains(asset.to_str().unwrap()), "{stderr}");
    assert!(
        stderr.contains(&format!("Không đọc được ảnh nguồn của Rose: {relative}")),
        "{stderr}"
    );
}

#[test]
fn old_cli_that_drops_pose_images_is_rejected_before_prefs() {
    let (d, src) = setup();
    fs::remove_file(d.join("bin/u2ac-pack")).unwrap();
    // Mimics the v0.2.0 CLI: copies the manifest and state images only.
    script(
        &d.join("bin/u2ac-pack"),
        r#"mkdir -p "$3/rose-chibi" && cp "$2/manifest.json" "$3/rose-chibi/" && python3 -c "
import json,os,shutil,sys
s,t=sys.argv[1:]
for e in json.load(open(s+'/manifest.json'))['states'].values():
    os.makedirs(os.path.dirname(t+'/'+e['asset']),exist_ok=True); shutil.copy(s+'/'+e['asset'],t+'/'+e['asset'])
" "$2" "$3/rose-chibi""#,
    );
    let output = command(&d, &src).output().unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("u2ac-pack"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!d.join("config/io.u2ac.companion/prefs.json").exists());
    let leftovers = std::process::Command::new("find")
        .arg(d.join("data"))
        .args(["-name", "rose-chibi"])
        .output()
        .unwrap();
    assert!(
        leftovers.stdout.is_empty(),
        "pack written despite old CLI: {}",
        String::from_utf8_lossy(&leftovers.stdout)
    );
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn dialogue_comes_from_repo_and_old_cli_or_missing_dialogue_is_refused() {
    let (d, src) = setup();
    let repo = d.join("repo");
    fs::create_dir_all(repo.join("tools")).unwrap();
    fs::create_dir_all(repo.join("schemas/examples")).unwrap();
    fs::create_dir_all(repo.join("characters/rose-chibi")).unwrap();
    for tool in ["install-rose-chibi.sh", "rose_pack_staging.py"] {
        fs::copy(
            Path::new("../../tools").join(tool),
            repo.join("tools").join(tool),
        )
        .unwrap();
    }
    let mut manifest: serde_json::Value = serde_json::from_str(include_str!(
        "../../../schemas/examples/rose-chibi.manifest.v1.json"
    ))
    .unwrap();
    manifest["dialogue"] = serde_json::json!({"file":"dialogue.vi.json", "lang":"vi"});
    fs::write(
        repo.join("schemas/examples/rose-chibi.manifest.v1.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    let dialogue = r#"{"schema_version":"1.0","address":{"default":"anh","choices":["anh","chị"]},"lines":{"idle.chat":[{"text":"Xin chào"}]}}"#.as_bytes();
    let path = repo.join("characters/rose-chibi/dialogue.vi.json");
    fs::write(&path, dialogue).unwrap();
    fs::write(src.join("dialogue.vi.json"), "wrong source").unwrap();
    let run = || {
        let mut c = command(&d, &src);
        c = {
            let mut x = Command::new(repo.join("tools/install-rose-chibi.sh"));
            x.args(c.get_args())
                .envs(c.get_envs().filter_map(|(k, v)| v.map(|v| (k, v))));
            x
        };
        c.output().unwrap()
    };
    let (data, config) = platform_dirs(&d, cfg!(target_os = "macos"));
    fs::remove_file(d.join("bin/u2ac-pack")).unwrap();
    script(
        &d.join("bin/u2ac-pack"),
        "echo '{\"poses\":{\"probe\":{}}}'",
    );
    assert!(!run().status.success());
    assert!(!data.join("characters/rose-chibi").exists());
    assert!(!config.join("prefs.json").exists());
    fs::remove_file(d.join("bin/u2ac-pack")).unwrap();
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_u2ac-pack"), d.join("bin/u2ac-pack")).unwrap();
    fs::remove_file(&path).unwrap();
    assert!(!run().status.success());
    assert!(!data.join("characters/rose-chibi").exists());
    assert!(!config.join("prefs.json").exists());
    fs::write(&path, dialogue).unwrap();
    let output = run();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read(data.join("characters/rose-chibi/dialogue.vi.json")).unwrap(),
        dialogue
    );
    let audio_dialogue = r#"{"schema_version":"1.0","address":{"default":"anh","choices":["anh","chị"]},"lines":{"idle.chat":[{"text":"Xin chào","audio":{"anh":"voice/anh/a.mp3","chị":"voice/chi/b.mp3"}}]}}"#;
    for clip in ["voice/anh/a.mp3", "voice/chi/b.mp3"] {
        let clip_path = repo.join("characters/rose-chibi").join(clip);
        fs::create_dir_all(clip_path.parent().unwrap()).unwrap();
        fs::write(clip_path, b"ID3fixture").unwrap();
    }
    fs::write(&path, audio_dialogue).unwrap();
    let output = run();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read(data.join("characters/rose-chibi/voice/anh/a.mp3")).unwrap(),
        b"ID3fixture"
    );
    let prefs = fs::read(config.join("prefs.json")).unwrap();
    let clip = repo.join("characters/rose-chibi/voice/anh/a.mp3");
    fs::remove_file(&clip).unwrap();
    std::os::unix::fs::symlink(repo.join("characters/rose-chibi/voice/chi/b.mp3"), &clip).unwrap();
    assert!(!run().status.success());
    assert_eq!(fs::read(config.join("prefs.json")).unwrap(), prefs);
    fs::remove_file(&clip).unwrap();
    fs::write(&clip, b"ID3fixture").unwrap();
    fs::write(
        &path,
        audio_dialogue.replace("voice/anh/a.mp3", "voice/anh/../../escape.mp3"),
    )
    .unwrap();
    assert!(!run().status.success());
    assert_eq!(fs::read(config.join("prefs.json")).unwrap(), prefs);
    fs::write(&path, audio_dialogue).unwrap();
    fs::remove_file(d.join("bin/u2ac-pack")).unwrap();
    script(&d.join("bin/u2ac-pack"), "echo '{\"poses\":{\"probe\":{}},\"dialogue\":{\"lines\":{\"idle.chat\":[{\"text\":\"probe dialogue\",\"pose\":\"probe\"}]}}}'");
    assert!(!run().status.success());
    assert_eq!(fs::read(config.join("prefs.json")).unwrap(), prefs);
    fs::remove_dir_all(d).unwrap();
}
