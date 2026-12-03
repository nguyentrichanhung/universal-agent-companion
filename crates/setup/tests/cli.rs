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
        fs::hard_link(SETUP, bin.join("u2ac-setup"))
            .or_else(|_| fs::copy(SETUP, bin.join("u2ac-setup")).map(|_| ()))
            .unwrap();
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
        fs::write(f.home().join(format!("{name}-version")), "0.0.1\n").unwrap();
    }
    f.run(INSTALL, 0);
    let p = f.0.marketplace();
    assert_eq!(
        f.argv(),
        READ_ONLY
            .iter()
            .copied()
            .chain([
                &format!("claude plugin marketplace add {}", p.display()),
                "claude plugin marketplace update u2ac-local",
                "claude plugin update u2ac@u2ac-local",
                &format!("codex plugin marketplace add {}", p.display()),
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
#[cfg(debug_assertions)]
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
