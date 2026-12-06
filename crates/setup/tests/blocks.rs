#![cfg(unix)]
use std::{
    fs,
    os::unix::fs::{symlink, PermissionsExt},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use u2ac_setup::{fingerprint, marketplace, run};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        // macOS clocks tick in microseconds: parallel tests need a counter, not just time.
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!(
            "u2ac-blocks-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&p).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o700)).unwrap();
        Self(fs::canonicalize(p).unwrap())
    }
    fn path(&self) -> &Path {
        &self.0
    }
    fn template(&self) -> (PathBuf, PathBuf, PathBuf) {
        let t = self.0.join("template");
        fs::create_dir_all(t.join("plugins/u2ac/hooks")).unwrap();
        fs::write(t.join("manifest.json"), "@VERSION@ and @VERSION@").unwrap();
        fs::write(t.join("plugins/u2ac/hooks/test.json"), "@VERSION@").unwrap();
        let hook = self.0.join("hook");
        fs::write(&hook, "hook binary").unwrap();
        (t, hook, self.0.join("marketplace"))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn build_creates_complete_tree_with_modes() {
    let temp = Temp::new();
    let (template, hook, dest) = temp.template();
    marketplace::build(&template, &hook, &dest, "1.2.3").unwrap();
    assert_eq!(
        fs::read_to_string(dest.join("manifest.json")).unwrap(),
        "1.2.3 and 1.2.3"
    );
    assert_eq!(
        fs::read_to_string(dest.join("plugins/u2ac/hooks/test.json")).unwrap(),
        "1.2.3"
    );
    assert_eq!(
        fs::read(dest.join("plugins/u2ac/bin/u2ac-hook")).unwrap(),
        b"hook binary"
    );
    assert_eq!(
        fs::metadata(dest.join("plugins/u2ac/bin/u2ac-hook"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o755
    );
    for dir in [
        "",
        "plugins",
        "plugins/u2ac",
        "plugins/u2ac/hooks",
        "plugins/u2ac/bin",
    ] {
        assert_eq!(
            fs::metadata(dest.join(dir)).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }
}
#[test]
fn build_replaces_existing_atomically() {
    let temp = Temp::new();
    let (template, hook, dest) = temp.template();
    fs::create_dir(&dest).unwrap();
    fs::set_permissions(&dest, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(dest.join("extra"), "old").unwrap();
    marketplace::build(&template, &hook, &dest, "2").unwrap();
    assert!(!dest.join("extra").exists());
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 3);
}
#[test]
fn build_refuses_symlinked_dest() {
    let temp = Temp::new();
    let (template, hook, dest) = temp.template();
    let target = temp.path().join("target");
    fs::create_dir(&target).unwrap();
    symlink(&target, &dest).unwrap();
    assert!(marketplace::build(&template, &hook, &dest, "1").is_err());
    assert!(target.is_dir());
}
#[test]
fn build_refuses_symlinked_parent() {
    let temp = Temp::new();
    let (template, hook, _) = temp.template();
    let target = temp.path().join("target");
    fs::create_dir(&target).unwrap();
    let link = temp.path().join("link");
    symlink(&target, &link).unwrap();
    assert!(marketplace::build(&template, &hook, &link.join("marketplace"), "1").is_err());
    assert!(!target.join("marketplace").exists());
}
#[test]
fn fingerprint_detects_content_and_mode_change_and_missing_file() {
    let temp = Temp::new();
    let a = temp.path().join("a");
    let b = temp.path().join("b");
    let c = temp.path().join("c");
    for p in [&a, &b, &c] {
        fs::write(p, "before").unwrap();
    }
    fs::set_permissions(&b, fs::Permissions::from_mode(0o640)).unwrap();
    let paths = vec![a.clone(), b.clone(), c.clone()];
    let before = fingerprint::take(&paths);
    fs::write(&a, "after").unwrap();
    fs::set_permissions(&b, fs::Permissions::from_mode(0o600)).unwrap();
    fs::remove_file(&c).unwrap();
    let after = fingerprint::take(&paths);
    assert_eq!(fingerprint::changed(&before, &after), paths);
    assert!(after[2].state.is_none());
}
#[test]
fn run_times_out_and_kills() {
    let temp = Temp::new();
    let pidfile = temp.path().join("pid");
    let start = Instant::now();
    let out = run::run(
        "sh",
        &[
            "-c",
            "echo $$ > \"$1\"; exec sleep 5",
            "sh",
            pidfile.to_str().unwrap(),
        ],
        Duration::from_millis(200),
    )
    .unwrap();
    assert!(out.timed_out);
    assert!(start.elapsed() < Duration::from_secs(1));
    assert!(out.code.is_none());
    let pid: libc::pid_t = fs::read_to_string(pidfile).unwrap().trim().parse().unwrap();
    assert_eq!(unsafe { libc::kill(pid, 0) }, -1);
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ESRCH)
    );
}
#[test]
fn run_captures_exit_code_and_output() {
    let out = run::run(
        "sh",
        &["-c", "printf hello; printf error >&2; exit 7"],
        Duration::from_secs(2),
    )
    .unwrap();
    assert_eq!(out.code, Some(7));
    assert_eq!(out.stdout, "hello");
    assert_eq!(out.stderr, "error");
    assert!(!out.timed_out);
}

#[test]
fn build_refuses_shared_writable_parent() {
    let temp = Temp::new();
    let (template, hook, _) = temp.template();
    let parent = temp.path().join("unsafe");
    fs::create_dir(&parent).unwrap();
    fs::set_permissions(&parent, fs::Permissions::from_mode(0o777)).unwrap();
    fs::write(parent.join("keep"), "untouched").unwrap();
    assert!(marketplace::build(&template, &hook, &parent.join("marketplace"), "1").is_err());
    assert_eq!(
        fs::read_to_string(parent.join("keep")).unwrap(),
        "untouched"
    );
    assert_eq!(fs::read_dir(parent).unwrap().count(), 1);
}
#[test]
fn upgrade_keeps_manifest_continuously_readable() {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    let temp = Temp::new();
    let (template, hook, dest) = temp.template();
    marketplace::build(&template, &hook, &dest, "old").unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let done = stop.clone();
    let manifest = dest.join("manifest.json");
    let reader = std::thread::spawn(move || {
        let mut reads = 0;
        let mut missing = 0;
        while !done.load(Ordering::Relaxed) || missing > 0 {
            match fs::read_to_string(&manifest) {
                Ok(text) => {
                    assert!(text == "old and old" || text == "new and new");
                    missing = 0;
                    reads += 1;
                }
                // Path lookup can enter the old directory just before swap and cleanup.
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                    missing += 1;
                    assert!(missing < 3, "manifest disappeared three times in a row");
                }
                Err(err) => panic!("manifest read failed: {err}"),
            }
        }
        reads
    });
    for _ in 0..100 {
        marketplace::build(&template, &hook, &dest, "new").unwrap();
    }
    stop.store(true, Ordering::Relaxed);
    assert!(reader.join().unwrap() > 0);
}

#[test]
fn fingerprint_try_take_reports_non_file_and_missing() {
    let temp = Temp::new();
    let missing = temp.path().join("missing");
    assert_eq!(fingerprint::try_take(&[missing]).unwrap()[0].state, None);
    assert!(fingerprint::try_take(&[temp.path().to_path_buf()]).is_err());
}

#[test]
fn failed_build_preserves_live_marketplace_and_removes_stage() {
    let temp = Temp::new();
    let (template, hook, dest) = temp.template();
    marketplace::build(&template, &hook, &dest, "old").unwrap();
    fs::remove_file(hook).unwrap();
    assert!(marketplace::build(&template, &temp.path().join("missing"), &dest, "new").is_err());
    assert_eq!(
        fs::read_to_string(dest.join("manifest.json")).unwrap(),
        "old and old"
    );
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 2);
}

#[test]
fn build_refuses_shared_writable_ancestor() {
    let temp = Temp::new();
    let (template, hook, _) = temp.template();
    let ancestor = temp.path().join("shared");
    let parent = ancestor.join("private");
    fs::create_dir_all(&parent).unwrap();
    fs::set_permissions(&ancestor, fs::Permissions::from_mode(0o770)).unwrap();
    fs::set_permissions(&parent, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(marketplace::build(&template, &hook, &parent.join("marketplace"), "1").is_err());
    assert_eq!(fs::read_dir(parent).unwrap().count(), 0);
}
