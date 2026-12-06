mod support;

use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::{
        fs::{symlink, PermissionsExt},
        net::UnixListener,
    },
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use support::{expect, Home, SETUP, VERSION};

struct Fake(Home);

impl Fake {
    fn home(&self) -> &Path {
        self.0.path()
    }
    fn project(&self) -> std::path::PathBuf {
        self.home().join("project")
    }

    fn new(providers: &[&str]) -> Self {
        let home = Home::new();
        let bin = home.0.join("bin");
        fs::create_dir(&bin).unwrap();
        // A child owns the writable fd so parallel setup spawns cannot inherit it.
        assert!(Command::new("/bin/cp")
            .arg(SETUP)
            .arg(bin.join("u2ac-setup"))
            .status()
            .unwrap()
            .success());
        fs::create_dir_all(home.path().join("share/u2ac/plugin")).unwrap();
        fs::write(bin.join("u2ac-hook"), "fake hook for installer tests").unwrap();
        let path = home.0.join("fake-cli");
        fs::create_dir(&path).unwrap();
        for program in providers {
            symlink(scripts().join(program), path.join(program)).unwrap();
        }
        fs::create_dir(home.0.join("project")).unwrap();
        Self(home)
    }

    fn cmd(&self, args: &[&str]) -> Command {
        let path = self.home().join("fake-cli");
        let mut cmd = self.0.command(self.home().join("bin/u2ac-setup"));
        cmd.args(args)
            .current_dir(self.project())
            .env("PATH", format!("{}:/usr/bin:/bin", path.display()))
            .env("FAKE_LOG", self.home().join("argv"))
            .env("FAKE_SCRIPTS", scripts())
            .env("FAKE_VERSION", VERSION)
            .env_remove("FAKE_CLAUDE_MODE")
            .env_remove("FAKE_CODEX_MODE");
        cmd
    }

    fn run(&self, args: &[&str], code: i32) -> String {
        expect(&self.cmd(args).output().unwrap(), code)
    }

    fn argv(&self) -> Vec<String> {
        fs::read_to_string(self.home().join("argv"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn registry(&self, provider: &str) -> std::path::PathBuf {
        self.home().join(if provider == "claude" {
            ".claude/plugins/known_marketplaces.json"
        } else {
            ".codex/config.toml"
        })
    }

    fn register(&self, provider: &str, source: &Path) {
        let registry = self.registry(provider);
        fs::create_dir_all(registry.parent().unwrap()).unwrap();
        let config = if provider == "claude" {
            serde_json::json!({"u2ac-local": {
                "source": {"source": "directory", "path": source}, "installLocation": source
            }})
            .to_string()
        } else {
            format!("[marketplaces.u2ac-local]\nsource_type = \"local\"\nsource = {source:?}\n")
        };
        fs::write(registry, config).unwrap();
        fs::write(
            self.home().join(format!("{provider}-marketplace")),
            format!("{}\n", source.display()),
        )
        .unwrap();
    }

    fn clear_argv(&self) {
        fs::write(self.home().join("argv"), "").unwrap();
    }
}

fn scripts() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake-cli"))
}
const INSTALL: &[&str] = &["install", "--yes"];
const UNINSTALL: &[&str] = &["uninstall", "--yes"];
const READ_ONLY: &[&str] = &[
    "claude --version",
    "codex --version",
    "claude plugin list --json",
    "codex plugin list --json",
];

#[test]
fn install_runs_provider_commands_in_order() {
    let f = Fake::new(&["claude", "codex"]);
    f.run(INSTALL, 0);
    let p = f.0.marketplace();
    assert_eq!(
        f.argv(),
        READ_ONLY
            .iter()
            .copied()
            .chain([
                &format!("claude plugin marketplace add {}", p.display()),
                "claude plugin install u2ac@u2ac-local",
                &format!("codex plugin marketplace add {}", p.display()),
                "codex plugin add u2ac@u2ac-local",
                "claude plugin list --json",
                "codex plugin list --json",
            ])
            .collect::<Vec<_>>()
    );
    assert!(p.join("plugins/u2ac/bin/u2ac-hook").is_file());
}

#[test]
fn install_requires_confirmation() {
    let f = Fake::new(&["claude", "codex"]);
    let mut child = f
        .cmd(&["install"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child.stdin.take().unwrap().write_all(b"n\n");
    assert!(expect(&child.wait_with_output().unwrap(), 1).contains("Tiếp tục? [y/N]"));
    f.run(&["install"], 1);
    assert!(f.argv().is_empty());
    assert!(!f.0.marketplace().exists());
}

#[test]
fn install_is_idempotent() {
    use std::os::unix::fs::MetadataExt;
    let f = Fake::new(&["claude", "codex"]);
    f.run(INSTALL, 0);
    let inode = fs::metadata(f.0.marketplace()).unwrap().ino();
    f.clear_argv();
    f.run(INSTALL, 0);
    assert_eq!(f.argv(), READ_ONLY);
    assert_eq!(fs::metadata(f.0.marketplace()).unwrap().ino(), inode);
}

#[test]
fn install_upgrades_older_version() {
    let f = Fake::new(&["claude", "codex"]);
    for name in ["claude", "codex"] {
        f.register(name, &f.0.marketplace());
        fs::write(f.home().join(format!("{name}-version")), "0.0.1\n").unwrap();
    }
    f.run(INSTALL, 0);
    assert_eq!(
        f.argv(),
        READ_ONLY
            .iter()
            .copied()
            .chain([
                "claude plugin marketplace update u2ac-local",
                "claude plugin update u2ac@u2ac-local",
                "codex plugin add u2ac@u2ac-local",
                "claude plugin list --json",
                "codex plugin list --json",
            ])
            .collect::<Vec<_>>()
    );
}

#[test]
fn install_skips_missing_cli() {
    let f = Fake::new(&["claude"]);
    assert!(f.run(INSTALL, 0).contains("Không tìm thấy CLI"));
    assert!(f.argv().iter().all(|line| line.starts_with("claude ")));
}

#[test]
fn install_without_any_cli_writes_nothing() {
    let f = Fake::new(&[]);
    assert!(f.run(INSTALL, 1).contains("Không tìm thấy CLI"));
    assert!(!f.0.marketplace().exists());
    assert!(f.argv().is_empty());
}

#[test]
fn install_rolls_back_provider_on_failure() {
    let f = Fake::new(&["claude", "codex"]);
    let out = f
        .cmd(INSTALL)
        .env("FAKE_CODEX_MODE", "fail")
        .output()
        .unwrap();
    assert!(expect(&out, 1).contains("config.toml"));
    assert!(f.argv().windows(3).any(|lines| lines
        == [
            "codex plugin add u2ac@u2ac-local",
            "codex plugin remove u2ac@u2ac-local",
            "codex plugin marketplace remove u2ac-local"
        ]));
    assert!(!f
        .argv()
        .iter()
        .any(|line| line.contains("claude plugin uninstall")));
    assert!(f.home().join("claude-version").is_file());
    assert!(!f.home().join("codex-marketplace").exists());
}

#[test]
#[cfg(feature = "test-cli")]
fn provider_timeout_is_killed() {
    let f = Fake::new(&["codex"]);
    let start = Instant::now();
    let out = f
        .cmd(INSTALL)
        .env("FAKE_CODEX_MODE", "hang")
        .env("U2AC_SETUP_TIMEOUT_MS", "300")
        .output()
        .unwrap();
    assert!(expect(&out, 1).contains("quá thời gian"));
    assert!(start.elapsed() < Duration::from_secs(3));
    let pid = fs::read_to_string(f.home().join("hung-pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert_eq!(unsafe { libc::kill(pid, 0) }, -1);
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ESRCH)
    );
}

#[test]
fn uninstall_removes_only_u2ac() {
    let f = Fake::new(&["claude", "codex"]);
    f.run(INSTALL, 0);
    f.clear_argv();
    f.run(UNINSTALL, 0);
    assert!(!f.0.marketplace().exists());
    assert_eq!(
        f.argv(),
        [
            "claude --version",
            "codex --version",
            "claude plugin uninstall u2ac@u2ac-local",
            "claude plugin marketplace remove u2ac-local",
            "codex plugin remove u2ac@u2ac-local",
            "codex plugin marketplace remove u2ac-local"
        ]
    );
}

#[test]
fn status_without_companion() {
    let f = Fake::new(&[]);
    assert!(f.run(&["status"], 0).contains("companion không chạy"));
}

#[test]
fn status_refuses_insecure_socket() {
    let f = Fake::new(&[]);
    let dir = f.home().join("sock");
    fs::create_dir(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    let listener = UnixListener::bind(dir.join("ingress.sock")).unwrap();
    fs::set_permissions(dir.join("ingress.sock"), fs::Permissions::from_mode(0o600)).unwrap();
    listener.set_nonblocking(true).unwrap();
    assert!(f.run(&["status"], 0).contains("cổng sự kiện sai quyền"));
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn status_reports_activity() {
    let f = Fake::new(&[]);
    let listener = u2ac_event_protocol::socket::bind(&f.home().join("sock/ingress.sock")).unwrap();
    let child = f
        .cmd(&["status", "--json"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    listener.set_nonblocking(true).unwrap();
    let start = Instant::now();
    let mut connection = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    && start.elapsed() < Duration::from_secs(2) =>
            {
                thread::sleep(Duration::from_millis(5))
            }
            Err(e) => panic!("status did not connect: {e}"),
        }
    };
    connection
        .set_read_timeout(Some(Duration::from_secs(1)))
        .unwrap();
    let mut query = String::new();
    BufReader::new(&connection).read_line(&mut query).unwrap();
    assert_eq!(query, "{\"query\":\"status\"}\n");
    connection.write_all(b"{\"providers\":{\"claude\":{\"last_event_ms_ago\":120001,\"events\":3},\"codex\":{\"last_event_ms_ago\":null,\"events\":0}}}\n").unwrap();
    let json: Value = serde_json::from_str(&expect(&child.wait_with_output().unwrap(), 0)).unwrap();
    assert_eq!(json["companion"]["socket"], "ok");
    assert_eq!(json["providers"]["claude"]["activity"]["events"], 3);
    assert_eq!(
        json["providers"]["claude"]["activity"]["last_event_ms_ago"],
        120001
    );
    assert!(json["providers"]["codex"]["activity"]["last_event_ms_ago"].is_null());
}

#[test]
fn status_warns_duplicate_registration() {
    let f = Fake::new(&[]);
    fs::create_dir(f.project().join(".codex")).unwrap();
    fs::write(
        f.project().join(".codex/hooks.json"),
        r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"/opt/u2ac-hook"}]}]}}"#,
    )
    .unwrap();
    assert!(f.run(&["status"], 0).contains("đăng ký hook U2AC trùng"));
}

#[test]
fn output_is_vietnamese_and_has_no_hashes() {
    let f = Fake::new(&["claude", "codex"]);
    let out = f
        .cmd(INSTALL)
        .env("FAKE_CODEX_MODE", "fail")
        .output()
        .unwrap();
    let text = expect(&out, 1);
    for phrase in [
        "Kế hoạch",
        "duyệt hook Codex",
        "lỗi",
        "/hooks",
        "Settings > Hooks",
    ] {
        assert!(text.contains(phrase), "{text}");
    }
    let all = [out.stdout, out.stderr].concat();
    assert!(!all
        .windows(64)
        .any(|chunk| chunk.iter().all(u8::is_ascii_hexdigit)));
}

#[test]
fn status_reads_codex_approval_without_editing_it() {
    let f = Fake::new(&["codex"]);
    let config = f.home().join(".codex/config.toml");
    let input = r#"[hooks.state."u2ac@u2ac-local:hooks/codex.json:Stop:0:0"]
trusted_hash = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
[hooks.state."other@market:hooks/other.json:Stop:0:0"]
trusted_hash = "other"
"#;
    fs::create_dir(config.parent().unwrap()).unwrap();
    fs::write(&config, input).unwrap();
    let status: Value = serde_json::from_str(&f.run(&["status", "--json"], 0)).unwrap();
    assert_eq!(
        status["providers"]["codex"]["approval"]["recorded_entries"],
        1
    );
    f.run(UNINSTALL, 0);
    assert_eq!(fs::read_to_string(config).unwrap(), input);
}

#[test]
fn status_bounds_total_read_time() {
    let f = Fake::new(&[]);
    let listener = u2ac_event_protocol::socket::bind(&f.home().join("sock/ingress.sock")).unwrap();
    listener.set_nonblocking(true).unwrap();
    let responder = thread::spawn(move || {
        let start = Instant::now();
        loop {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    stream
                        .set_read_timeout(Some(Duration::from_secs(1)))
                        .unwrap();
                    let mut query = String::new();
                    BufReader::new(&stream).read_line(&mut query).unwrap();
                    for _ in 0..14 {
                        if stream.write_all(b" ").is_err() {
                            break;
                        }
                        thread::sleep(Duration::from_millis(100));
                    }
                    return;
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        && start.elapsed() < Duration::from_secs(2) =>
                {
                    thread::sleep(Duration::from_millis(5))
                }
                Err(e) => panic!("status did not connect: {e}"),
            }
        }
    });
    let start = Instant::now();
    let out = f.run(&["status"], 0);
    let elapsed = start.elapsed();
    responder.join().unwrap();
    assert!(out.contains("companion không trả lời"));
    assert!(elapsed < Duration::from_millis(1300), "{elapsed:?}");
}

#[test]
fn usage_errors_do_not_execute_providers() {
    let f = Fake::new(&["claude", "codex"]);
    f.run(&["status", "--yes"], 2);
    f.run(&["install", "--json"], 2);
    f.run(&[], 2);
    assert!(f.argv().is_empty());
}

#[test]
fn install_prefers_the_packaged_template() {
    let f = Fake::new(&["claude"]);
    let template = f.home().join("share/u2ac/plugin");
    fs::create_dir_all(&template).unwrap();
    fs::write(template.join("packaged"), "@VERSION@").unwrap();
    f.run(INSTALL, 0);
    assert_eq!(
        fs::read_to_string(f.0.marketplace().join("packaged")).unwrap(),
        VERSION
    );
}

#[test]
fn uninstall_never_follows_a_marketplace_symlink() {
    let f = Fake::new(&["claude"]);
    f.run(INSTALL, 0);
    let marketplace = f.0.marketplace();
    let other = f.home().join("other");
    fs::rename(&marketplace, &other).unwrap();
    symlink(&other, &marketplace).unwrap();
    f.run(UNINSTALL, 1);
    assert!(other.join("plugins/u2ac/bin/u2ac-hook").is_file());
    assert!(marketplace.is_symlink());
}

#[test]
fn status_marks_unsafe_and_malformed_configs_unchecked() {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let f = Fake::new(&[]);
    let claude = f.project().join(".claude");
    fs::create_dir(&claude).unwrap();
    let fifo = claude.join("settings.fifo.json");
    let c_fifo = CString::new(fifo.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c_fifo.as_ptr(), 0o600) }, 0);
    let malformed = claude.join("settings.broken.json");
    fs::write(&malformed, "not json").unwrap();
    let unrelated = f.home().join("not-config");
    let hook_json = r#"{"hooks":{"Stop":[{"command":"/opt/u2ac-hook"}]}}"#;
    fs::write(&unrelated, hook_json).unwrap();
    let link = claude.join("settings.link.json");
    symlink(&unrelated, &link).unwrap();
    let oversized = claude.join("settings.huge.json");
    let huge = fs::File::create(&oversized).unwrap();
    huge.set_len(16 * 1024 * 1024).unwrap();
    let codex_home = f.home().join(".codex");
    fs::create_dir(&codex_home).unwrap();
    let codex_config = codex_home.join("config.toml");
    symlink(&unrelated, &codex_config).unwrap();
    // Also reject a symlink at the project configuration directory itself.
    let project_codex = f.project().join(".codex");
    fs::write(codex_home.join("hooks.json"), hook_json).unwrap();
    symlink(&codex_home, &project_codex).unwrap();

    let mut child = f
        .cmd(&["status", "--json"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    let mut timed_out = false;
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() >= Duration::from_secs(3) {
            timed_out = true;
            let _ = child.kill();
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().unwrap();
    assert!(!timed_out, "status was blocked by a FIFO");
    let json: Value = serde_json::from_str(&expect(&output, 0)).unwrap();
    let claude = &json["providers"]["claude"];
    assert_eq!(claude["duplicate_registrations"], serde_json::json!([]));
    for path in [fifo, malformed, link, oversized] {
        assert!(
            claude["unchecked_config_files"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!(path)),
            "{json}"
        );
    }
    let codex = &json["providers"]["codex"];
    assert!(codex["approval"].is_null());
    assert_eq!(
        codex["duplicate_registrations"],
        serde_json::json!([codex_home.join("hooks.json")])
    );
    assert!(codex["unchecked_config_files"]
        .as_array()
        .unwrap()
        .contains(&serde_json::json!(codex_config)));
    assert!(codex["unchecked_config_files"]
        .as_array()
        .unwrap()
        .contains(&serde_json::json!(project_codex.join("hooks.json"))));
    assert!(f
        .run(&["status"], 0)
        .contains("Chưa kiểm tra được tệp cấu hình"));
}

#[test]
fn human_status_surfaces_absent_socket_before_stalled_provider() {
    use std::{io::Read, sync::mpsc};
    let f = Fake::new(&["claude"]);
    let mut child = f
        .cmd(&["status"])
        .env("FAKE_CLAUDE_MODE", "stall-version")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let pipe = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    let reader = thread::spawn(move || {
        let mut stream = BufReader::new(pipe);
        let mut first = String::new();
        stream.read_line(&mut first).unwrap();
        let _ = tx.send(first);
        let mut rest = String::new();
        stream.read_to_string(&mut rest).unwrap();
        rest
    });
    let first = rx.recv_timeout(Duration::from_secs(1));
    let result = child.wait().unwrap();
    let remaining = reader.join().unwrap();
    assert!(result.success());
    assert!(first
        .expect("socket diagnostic exceeded 1 s")
        .contains("companion không chạy"));
    assert!(!remaining.contains("companion không chạy"));
    assert!(remaining.contains("Claude Code"));
}

#[test]
fn install_rolls_back_an_unchanged_plugin_list_after_success() {
    for installed in [None, Some("0.0.1\n")] {
        let f = Fake::new(&["claude", "codex"]);
        if let Some(version) = installed {
            f.register("codex", &f.0.marketplace());
            fs::write(f.home().join("codex-version"), version).unwrap();
        }
        let out = f
            .cmd(INSTALL)
            .env("FAKE_CODEX_MODE", "unchanged")
            .output()
            .unwrap();
        assert!(expect(&out, 1).contains("không thấy plugin U2AC ở phiên bản"));
        assert!(f.home().join("claude-version").is_file());
        assert_eq!(
            f.home().join("codex-marketplace").exists(),
            installed.is_some()
        );
        assert_eq!(
            f.argv().windows(2).any(|cmds| cmds
                == [
                    "codex plugin remove u2ac@u2ac-local",
                    "codex plugin marketplace remove u2ac-local"
                ]),
            installed.is_none()
        );
    }
}

#[test]
fn install_reports_failed_verification_without_removing_an_unknown_install() {
    let f = Fake::new(&["codex"]);
    let out = f
        .cmd(INSTALL)
        .env("FAKE_CODEX_MODE", "unknown")
        .output()
        .unwrap();
    assert!(expect(&out, 1).contains("không xác minh được phiên bản plugin U2AC"));
    assert!(f.home().join("codex-version").is_file());
    assert!(!f.argv().iter().any(|cmd| cmd.contains(" remove ")));
}

#[test]
fn claude_profile_override_drives_status_and_install_fingerprints() {
    let f = Fake::new(&["claude"]);
    let profile = f.home().join("claude-profile");
    fs::create_dir(&profile).unwrap();
    let settings = profile.join("settings.json");
    fs::write(
        &settings,
        r#"{"hooks":{"Stop":[{"command":"/opt/u2ac-hook"}]}}"#,
    )
    .unwrap();
    let out = f
        .cmd(&["status", "--json"])
        .env("CLAUDE_CONFIG_DIR", &profile)
        .output()
        .unwrap();
    let json: Value = serde_json::from_str(&expect(&out, 0)).unwrap();
    assert_eq!(
        json["providers"]["claude"]["duplicate_registrations"],
        serde_json::json!([settings])
    );
    let out = f
        .cmd(INSTALL)
        .env("FAKE_CLAUDE_MODE", "fail")
        .env("CLAUDE_CONFIG_DIR", &profile)
        .output()
        .unwrap();
    assert!(expect(&out, 1).contains(&format!("tệp cấu hình đã thay đổi: {}", settings.display())));
    assert!(!f.home().join(".claude").exists());
}

#[test]
#[cfg(not(feature = "test-cli"))]
fn ordinary_binary_ignores_timeout_override() {
    let f = Fake::new(&["codex"]);
    let out = f
        .cmd(&["status", "--json"])
        .env("FAKE_CODEX_MODE", "stall-version")
        .env("U2AC_SETUP_TIMEOUT_MS", "100")
        .output()
        .unwrap();
    let json: Value = serde_json::from_str(&expect(&out, 0)).unwrap();
    assert!(json["providers"]["codex"]["error"].is_null(), "{json}");
    assert!(
        json["providers"]["codex"]["cli_version"].is_string(),
        "{json}"
    );
}

#[test]
fn relocated_binary_refuses_to_install_without_packaged_template() {
    let f = Fake::new(&["claude"]);
    let _ = fs::remove_dir_all(f.home().join("share"));
    assert!(Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../integrations/plugin")
        .exists());
    // Even inherited Cargo markers don't make a relocated executable a dev binary.
    let out = f
        .cmd(INSTALL)
        .env("CARGO", env!("CARGO"))
        .env("CARGO_MANIFEST_DIR", env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(expect(&out, 1).contains("Không tìm thấy mẫu plugin"));
    assert!(!f.0.marketplace().exists());
    assert_eq!(f.argv(), ["claude --version", "claude plugin list --json"]);
}

#[test]
fn install_preserves_mutations_when_refresh_has_ambiguous_plugin_ids() {
    for (provider, mode, entry) in [
        ("codex", "FAKE_CODEX_MODE", r#"{"version":"0.1.0"}"#),
        ("codex", "FAKE_CODEX_MODE", r#"{"pluginId":42}"#),
        ("claude", "FAKE_CLAUDE_MODE", r#"{"id":""}"#),
        ("claude", "FAKE_CLAUDE_MODE", r#"{"id":"unqualified"}"#),
        ("claude", "FAKE_CLAUDE_MODE", r#"{"id":"u2ac@@u2ac-local"}"#),
        (
            "codex",
            "FAKE_CODEX_MODE",
            r#"{"pluginId":"u2ac@u2ac@u2ac-local"}"#,
        ),
    ] {
        let f = Fake::new(&[provider]);
        let out = f
            .cmd(INSTALL)
            .env(mode, "ambiguous")
            .env("FAKE_LIST_ENTRY", entry)
            .output()
            .unwrap();
        assert!(expect(&out, 1).contains("không xác minh được phiên bản plugin U2AC"));
        assert!(f.home().join(format!("{provider}-version")).is_file());
        assert!(f.home().join(format!("{provider}-marketplace")).is_file());
        assert!(!f
            .argv()
            .iter()
            .any(|cmd| cmd.contains(" remove ") || cmd.contains(" uninstall ")));
    }
}

// Linux only: APFS refuses non-UTF-8 file names (EILSEQ), so macOS cannot have them.
#[test]
#[cfg(target_os = "linux")]
fn status_json_preserves_the_report_with_non_utf8_config_paths() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let f = Fake::new(&["claude", "codex"]);
    let dir = f.project().join(".claude");
    fs::create_dir(&dir).unwrap();
    let duplicate = dir.join(OsStr::from_bytes(b"settings.duplicate-\xff.json"));
    let unchecked = dir.join(OsStr::from_bytes(b"settings.broken-\xfe.json"));
    fs::write(
        &duplicate,
        r#"{"hooks":{"Stop":[{"command":"/opt/u2ac-hook"}]}}"#,
    )
    .unwrap();
    fs::write(&unchecked, "not JSON").unwrap();
    let report: Value = serde_json::from_str(&f.run(&["status", "--json"], 0)).unwrap();
    assert_eq!(report["companion"]["socket"], "absent");
    assert_eq!(report["providers"]["claude"]["cli_version"], "9.8.7");
    assert_eq!(report["providers"]["codex"]["cli_version"], "9.8.7");
    assert_eq!(
        report["providers"]["claude"]["duplicate_registrations"],
        serde_json::json!([duplicate.to_string_lossy()])
    );
    assert_eq!(
        report["providers"]["claude"]["unchecked_config_files"],
        serde_json::json!([unchecked.to_string_lossy()])
    );
}

#[test]
fn fx1_foreign_marketplace_survives_uninstall_and_install_collision() {
    for (provider, _) in PROVIDER_MODES {
        let f = Fake::new(&[provider]);
        let registration = f.home().join(format!("{provider}-marketplace"));
        let unrelated = format!("{}/other market\n", f.home().display());
        f.register(provider, &f.home().join("other market"));
        for action in [UNINSTALL, INSTALL] {
            assert!(f.run(action, 1).contains("giữ nguyên"));
            assert_eq!(fs::read_to_string(&registration).unwrap(), unrelated);
            assert!(!f.0.marketplace().exists());
            assert_no_mutations(&f);
        }
    }
}

const PROVIDER_MODES: [(&str, &str); 2] =
    [("claude", "FAKE_CLAUDE_MODE"), ("codex", "FAKE_CODEX_MODE")];

fn assert_no_mutations(f: &Fake) {
    assert!(
        f.argv()
            .iter()
            .all(|cmd| cmd.contains(" --version") || cmd.contains(" list")),
        "{:?}",
        f.argv()
    );
}

#[test]
fn fx1_unknown_marketplace_is_not_changed() {
    for (provider, _) in PROVIDER_MODES {
        let f = Fake::new(&[provider]);
        f.run(INSTALL, 0);
        f.clear_argv();
        fs::write(f.registry(provider), "malformed config").unwrap();
        for action in [UNINSTALL, INSTALL] {
            let output = f.cmd(action).output().unwrap();
            assert!(expect(&output, 1).contains("giữ nguyên"));
            assert!(f.home().join(format!("{provider}-version")).is_file());
            assert!(f.home().join(format!("{provider}-marketplace")).is_file());
            assert!(f.0.marketplace().is_dir());
            assert_no_mutations(&f);
        }
    }
}

#[test]
fn fx1_rollback_preserves_foreign_marketplace_appearing_during_add() {
    for (provider, mode) in PROVIDER_MODES {
        let f = Fake::new(&[provider]);
        let output = f.cmd(INSTALL).env(mode, "add-race").output().unwrap();
        assert!(expect(&output, 1).contains("giữ nguyên"));
        assert_eq!(
            fs::read_to_string(f.home().join(format!("{provider}-marketplace"))).unwrap(),
            format!("{}/other market\n", f.home().display())
        );
        assert!(!f
            .argv()
            .iter()
            .any(|cmd| cmd.contains(" remove ") || cmd.contains(" uninstall ")));
    }
}

#[test]
fn fx1_accepts_shared_p1_root_without_removing_character_pack() {
    let f = Fake::new(&["claude"]);
    let marketplace = f.0.marketplace();
    let integrations = marketplace.parent().unwrap();
    let app = integrations.parent().unwrap();
    let character = app.join("characters/p1-pack");
    fs::create_dir_all(character.parent().unwrap()).unwrap();
    fs::write(&character, "test character").unwrap();
    fs::set_permissions(app.parent().unwrap(), fs::Permissions::from_mode(0o755)).unwrap();
    // Writable by others: refused, left untouched.
    fs::set_permissions(app, fs::Permissions::from_mode(0o777)).unwrap();
    f.run(INSTALL, 1);
    assert!(!marketplace.exists());
    assert_eq!(
        fs::metadata(app).unwrap().permissions().mode() & 0o777,
        0o777
    );
    // Group-writable (P1 under umask 0002): group write is dropped, install proceeds.
    fs::set_permissions(app, fs::Permissions::from_mode(0o775)).unwrap();
    assert!(f.run(INSTALL, 0).contains("Đã bỏ quyền ghi nhóm"));
    assert_eq!(
        fs::metadata(app).unwrap().permissions().mode() & 0o777,
        0o755
    );
    for dir in [integrations, &marketplace] {
        assert_eq!(
            fs::metadata(dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }
    f.run(UNINSTALL, 0);
    assert!(!marketplace.exists());
    assert_eq!(fs::read_to_string(character).unwrap(), "test character");
}

#[test]
#[cfg(feature = "test-cli")]
fn fx1_timeout_kills_worker_before_rollback() {
    let f = Fake::new(&["codex"]);
    let output = f
        .cmd(INSTALL)
        .env("FAKE_CODEX_MODE", "fork-worker")
        .env("U2AC_SETUP_TIMEOUT_MS", "300")
        .output()
        .unwrap();
    let text = expect(&output, 1);
    thread::sleep(Duration::from_millis(1100));
    assert!(text.contains("quá thời gian"));
    assert!(!f.home().join("codex-marketplace").exists());
    assert!(
        !f.home().join("late-worker").exists(),
        "worker wrote after rollback"
    );
}

#[test]
fn fx1_failed_uninstall_keeps_live_source_for_retry() {
    for mode in ["uninstall-fail", "marketplace-remove-fail"] {
        let f = Fake::new(&["claude", "codex"]);
        f.run(INSTALL, 0);
        let output = f
            .cmd(UNINSTALL)
            .env("FAKE_CLAUDE_MODE", mode)
            .output()
            .unwrap();
        expect(&output, 1);
        assert!(f
            .0
            .marketplace()
            .join("plugins/u2ac/bin/u2ac-hook")
            .is_file());
        assert!(f.home().join("claude-marketplace").exists());
        assert!(!f.home().join("codex-marketplace").exists());
        assert!(!f.home().join("codex-version").exists());
        if mode == "uninstall-fail" {
            assert!(f.home().join("claude-version").exists());
            assert!(!f
                .argv()
                .iter()
                .any(|cmd| cmd == "claude plugin marketplace remove u2ac-local"));
        }
        f.run(UNINSTALL, 0);
        assert!(!f.0.marketplace().exists());
    }
}

fn make_fifo(path: &Path) {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let name = CString::new(path.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
}

fn bounded_output(cmd: &mut Command) -> std::process::Output {
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            let _ = child.kill();
            child.wait().unwrap();
            panic!("setup blocked while fingerprinting");
        }
        thread::sleep(Duration::from_millis(10));
    }
    child.wait_with_output().unwrap()
}

#[test]
fn fx1_install_does_not_fingerprint_config_fifo() {
    let f = Fake::new(&["claude"]);
    let plugins = f.home().join(".claude/plugins");
    fs::create_dir_all(&plugins).unwrap();
    make_fifo(&plugins.join("installed_plugins.json"));
    assert!(expect(&bounded_output(&mut f.cmd(INSTALL)), 1).contains("dấu vân tay"));
    assert_no_mutations(&f);
    assert!(!f.0.marketplace().exists());
}

#[test]
fn fx1_status_marks_unsafe_hook_fingerprints_unchecked() {
    for kind in ["fifo", "symlink", "oversize"] {
        let f = Fake::new(&["claude"]);
        f.run(INSTALL, 0);
        let root = f.0.marketplace().join("plugins/u2ac");
        let hook = root.join("bin/u2ac-hook");
        fs::remove_file(&hook).unwrap();
        match kind {
            "fifo" => make_fifo(&hook),
            "symlink" => symlink(f.home().join("bin/u2ac-hook"), &hook).unwrap(),
            _ => fs::File::create(&hook)
                .unwrap()
                .set_len(16 * 1024 * 1024 + 1)
                .unwrap(),
        }
        let output = bounded_output(
            f.cmd(&["status", "--json"])
                .env("FAKE_CLAUDE_PLUGIN_ROOT", root),
        );
        let json: Value = serde_json::from_str(&expect(&output, 0)).unwrap();
        let plugin = &json["providers"]["claude"]["plugin"];
        assert_eq!(plugin["version"], VERSION);
        assert!(plugin["bundle_matches"].is_null(), "{kind}: {plugin}");
    }
}

#[test]
fn fx1_claude_settings_collision_is_not_hidden_by_the_local_registry() {
    let f = Fake::new(&["claude"]);
    let settings = f.home().join(".claude/settings.json");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    let config = serde_json::json!({"extraKnownMarketplaces": {"u2ac-local": {
        "source": {"source": "directory", "path": f.home().join("other market")}
    }}})
    .to_string();
    fs::write(&settings, &config).unwrap();
    // A settings declaration can exist before Claude has materialized its registry;
    // a stale registry can also disagree with settings.
    for known in [false, true] {
        if known {
            f.register("claude", &f.0.marketplace());
        }
        for action in [INSTALL, UNINSTALL] {
            assert!(f.run(action, 1).contains("giữ nguyên"));
            assert_no_mutations(&f);
            assert_eq!(fs::read_to_string(&settings).unwrap(), config);
        }
    }
}

#[test]
fn fx1_does_not_install_from_foreign_source_after_reported_add_success() {
    for (provider, mode) in PROVIDER_MODES {
        let f = Fake::new(&[provider]);
        let out = f
            .cmd(INSTALL)
            .env(mode, "add-foreign-success")
            .output()
            .unwrap();
        let text = expect(&out, 1);
        assert!(text.contains("giữ nguyên"));
        assert!(
            text.contains(&format!(
                "tệp cấu hình đã thay đổi: {}",
                f.registry(provider).display()
            )),
            "{text}"
        );
        assert!(!f
            .argv()
            .iter()
            .any(|cmd| cmd.contains(" remove ") || cmd.contains(" uninstall ")));
        assert!(!f.home().join(format!("{provider}-version")).exists());
        assert_eq!(
            fs::read_to_string(f.home().join(format!("{provider}-marketplace"))).unwrap(),
            format!("{}/other market\n", f.home().display())
        );
    }
}

#[test]
fn fx1_uninstall_keeps_source_if_claude_settings_still_declare_it() {
    for registered in [true, false] {
        let f = Fake::new(&["claude", "codex"]);
        f.run(INSTALL, 0);
        let marketplace = f.0.marketplace();
        let settings = f.home().join(".claude/settings.json");
        let config = serde_json::json!({"extraKnownMarketplaces": {"u2ac-local": {
            "source": {"source": "directory", "path": marketplace}
        }}})
        .to_string();
        fs::write(&settings, &config).unwrap();
        if !registered {
            fs::remove_file(f.registry("claude")).unwrap();
            fs::remove_file(f.home().join("claude-marketplace")).unwrap();
        }
        let text = f.run(UNINSTALL, 1);
        assert!(text.contains("Giữ lại thư mục nguồn plugin cục bộ"));
        assert_eq!(fs::read_to_string(&settings).unwrap(), config);
        assert!(marketplace.join("plugins/u2ac/bin/u2ac-hook").is_file());
        assert!(!f.home().join("claude-marketplace").exists());
        assert!(!f.home().join("codex-marketplace").exists());
        assert!(!f.home().join("codex-version").exists());

        // Once the declaration is gone a retry can clean up the shared source.
        fs::write(&settings, "{}").unwrap();
        f.run(UNINSTALL, 0);
        assert!(!marketplace.exists());
    }
}

#[test]
fn fx1_uninstall_keeps_source_if_post_remove_config_is_unreadable() {
    let f = Fake::new(&["codex"]);
    f.run(INSTALL, 0);
    let out = f
        .cmd(UNINSTALL)
        .env("FAKE_CODEX_MODE", "marketplace-remove-bad-config")
        .output()
        .unwrap();
    assert!(expect(&out, 1).contains("Giữ lại thư mục nguồn plugin cục bộ"));
    assert!(f
        .0
        .marketplace()
        .join("plugins/u2ac/bin/u2ac-hook")
        .is_file());
    assert!(!f.home().join("codex-marketplace").exists());
}

#[test]
fn app_root_in_a_foreign_group_is_refused_untouched() {
    use std::os::unix::fs::MetadataExt;
    // Only our own primary group is safe to repair: chmod by a non-member clears setgid on Linux.
    let mut groups = vec![0 as libc::gid_t; 64];
    let n = unsafe { libc::getgroups(64, groups.as_mut_ptr()) };
    let egid = unsafe { libc::getegid() };
    let Some(&other) = groups[..n.max(0) as usize].iter().find(|g| **g != egid) else {
        eprintln!("skipped: no supplementary group");
        return;
    };
    let f = Fake::new(&["claude"]);
    let marketplace = f.0.marketplace();
    let app = marketplace.parent().unwrap().parent().unwrap();
    fs::create_dir_all(app).unwrap();
    fs::set_permissions(app.parent().unwrap(), fs::Permissions::from_mode(0o755)).unwrap();
    std::os::unix::fs::chown(app, None, Some(other)).unwrap();
    fs::set_permissions(app, fs::Permissions::from_mode(0o2775)).unwrap();
    f.run(INSTALL, 1);
    assert!(!marketplace.exists());
    let meta = fs::metadata(app).unwrap();
    assert_eq!(meta.permissions().mode() & 0o7777, 0o2775);
    assert_eq!(meta.gid(), other);
}

#[test]
fn install_refuses_to_run_from_app_translocation() {
    let f = Fake::new(&["claude", "codex"]);
    let bin = f.home().join("AppTranslocation/x/bin");
    fs::create_dir_all(&bin).unwrap();
    assert!(Command::new("/bin/cp")
        .arg(SETUP)
        .arg(bin.join("u2ac-setup"))
        .status()
        .unwrap()
        .success());
    let mut cmd = Command::new(bin.join("u2ac-setup"));
    let base = f.cmd(INSTALL);
    for (key, value) in base.get_envs() {
        if let Some(value) = value {
            cmd.env(key, value);
        }
    }
    let output = cmd
        .args(INSTALL)
        .current_dir(f.project())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stdout).to_string()
        + &String::from_utf8_lossy(&output.stderr);
    assert!(
        text.contains("Hãy chép U2AC.app vào /Applications rồi chạy lại."),
        "{text}"
    );
    assert!(f.argv().is_empty(), "no provider may run: {:?}", f.argv());
}
