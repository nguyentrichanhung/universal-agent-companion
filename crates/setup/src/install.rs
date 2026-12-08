use crate::{
    fingerprint, marketplace, paths,
    provider::{self, CommandError, Marketplace, Provider, VERSION},
    status::{self, StatusReport, CODEX_HINT},
};
use std::{
    fmt::Write,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy)]
pub enum Action {
    Install,
    Uninstall,
}

#[derive(Default)]
pub struct Options {
    /// Set only after the user confirms (or explicitly invokes `--yes`).
    pub confirmed: bool,
}

#[derive(Default)]
pub struct Report {
    pub success: bool,
    pub messages: Vec<String>,
    pub status: Option<StatusReport>,
}

fn on_path(provider: Provider) -> bool {
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| {
            dir.join(provider.program())
                .metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    })
}

/// Preview without invoking either provider: even `--version` can change its files.
pub fn plan(action: Action) -> String {
    let mut text = match action {
        Action::Install => String::from("Kế hoạch cài U2AC cho người dùng hiện tại:\n"),
        Action::Uninstall => String::from("Kế hoạch gỡ U2AC cho người dùng hiện tại:\n"),
    };
    let dir = paths::marketplace_dir();
    let dest = dir
        .as_deref()
        .and_then(Path::to_str)
        .unwrap_or("(không xác định)");
    for p in Provider::ALL {
        if !on_path(p) {
            let _ = writeln!(
                text,
                "- {}: Không tìm thấy CLI trên PATH, sẽ bỏ qua.",
                p.label()
            );
            continue;
        }
        let (description, commands) = match action {
            Action::Install => {
                let mut commands = vec![
                    p.detect_args(),
                    p.list_args(),
                    p.add_marketplace_args(dest),
                    p.install_args(),
                ];
                if let Some(update) = p.update_marketplace_args() {
                    commands.push(update);
                }
                if p.update_args() != p.install_args() {
                    commands.push(p.update_args());
                }
                (
                    "kiểm tra phiên bản, chỉ cài hoặc cập nhật khi cần",
                    commands,
                )
            }
            Action::Uninstall => (
                "gỡ plugin và nguồn plugin cục bộ",
                vec![p.uninstall_args(), p.remove_marketplace_args()],
            ),
        };
        let _ = writeln!(text, "- {}: {description}.", p.label());
        for command in commands {
            let _ = writeln!(text, "  {} {}", p.program(), command.join(" "));
        }
    }
    let _ = writeln!(text, "Thư mục nguồn plugin cục bộ: {dest}");
    if matches!(action, Action::Install) {
        let _ = writeln!(text, "{CODEX_HINT}");
    }
    text
}

fn note(report: &mut Report, message: impl Into<String>) {
    report.messages.push(message.into());
}
fn fail(report: &mut Report, message: impl Into<String>) {
    report.success = false;
    note(report, message);
}

fn confirmed(opts: Options) -> Report {
    let mut report = Report {
        success: opts.confirmed,
        ..Report::default()
    };
    if !opts.confirmed {
        note(&mut report, "Đã hủy; không thay đổi gì.");
    }
    report
}

fn detected(report: &mut Report) -> Vec<provider::Probe> {
    let probes = provider::detect();
    for probe in &probes {
        if let Err(e) = &probe.cli {
            let message = format!("{}: {e}; bỏ qua.", probe.provider.label());
            if *e == CommandError::Missing {
                note(report, message);
            } else {
                fail(report, message);
            }
        }
    }
    probes
}

fn install_provider(provider: Provider, upgrade: bool) -> Result<(), (&'static str, CommandError)> {
    if upgrade {
        if let Some(args) = provider.update_marketplace_args() {
            provider
                .call(args)
                .map_err(|e| ("cập nhật nguồn plugin", e))?;
        }
        provider
            .call(provider.update_args())
            .map_err(|e| ("cập nhật plugin", e))?;
    } else {
        provider
            .call(provider.install_args())
            .map_err(|e| ("cài plugin", e))?;
    }
    Ok(())
}

// Ok(false) means confirmed absent. A conflict or unreadable configuration is not absence.
fn marketplace_owned(provider: Provider, dest: &Path, report: &mut Report) -> Result<bool, ()> {
    let reason = match provider.marketplace(dest) {
        Ok(Marketplace::Owned) => return Ok(true),
        Ok(Marketplace::Absent) => return Ok(false),
        Ok(Marketplace::Foreign) => "trỏ đến nguồn khác",
        Err(_) => "không xác minh được nguồn đã đăng ký",
    };
    fail(
        report,
        format!(
            "{}: giữ nguyên đăng ký u2ac-local; {reason}.",
            provider.label()
        ),
    );
    Err(())
}

fn require_owned(provider: Provider, dest: &Path, report: &mut Report) -> bool {
    match marketplace_owned(provider, dest, report) {
        Ok(true) => true,
        Ok(false) => {
            fail(
                report,
                format!(
                    "{}: giữ nguyên plugin U2AC vì không thấy nguồn đã đăng ký.",
                    provider.label()
                ),
            );
            false
        }
        Err(()) => false,
    }
}

fn remove_step(provider: Provider, report: &mut Report, step: &str, args: Vec<String>) -> bool {
    match provider.call(args) {
        Ok(_) | Err(CommandError::NotRegistered) => true,
        Err(e) => {
            fail(
                report,
                format!("{}: lỗi khi {step}: {e}.", provider.label()),
            );
            false
        }
    }
}

fn remove_owned(
    provider: Provider,
    dest: &Path,
    report: &mut Report,
    plugin: bool,
    registration: bool,
) {
    if plugin
        && (!require_owned(provider, dest, report)
            || !remove_step(provider, report, "gỡ plugin", provider.uninstall_args()))
    {
        return;
    }
    if registration
        && marketplace_owned(provider, dest, report) == Ok(true)
        && remove_step(
            provider,
            report,
            "gỡ nguồn plugin cục bộ",
            provider.remove_marketplace_args(),
        )
        && !matches!(provider.marketplace(dest), Ok(Marketplace::Absent))
    {
        fail(
            report,
            format!(
                "{}: chưa xác nhận đã gỡ đăng ký u2ac-local.",
                provider.label()
            ),
        );
    }
}

fn rollback(
    provider: Provider,
    dest: &str,
    report: &mut Report,
    files: &[PathBuf],
    before: &[fingerprint::Fingerprint],
    plugin_attempted: bool,
    add_attempted: bool,
) {
    let label = provider.label();
    if plugin_attempted || add_attempted {
        note(
            report,
            format!("{label}: thử gỡ phần U2AC mới của CLI này."),
        );
        remove_owned(
            provider,
            Path::new(dest),
            report,
            plugin_attempted,
            add_attempted,
        );
    }
    report_config_changes(label, report, files, before);
}

fn report_config_changes(
    label: &str,
    report: &mut Report,
    files: &[PathBuf],
    before: &[fingerprint::Fingerprint],
) {
    match fingerprint::try_take(files) {
        Ok(after) => {
            let changed = fingerprint::changed(before, &after);
            if changed.is_empty() {
                note(
                    report,
                    format!("{label}: không thấy tệp cấu hình thay đổi."),
                );
            }
            for path in changed {
                note(
                    report,
                    format!("{label}: tệp cấu hình đã thay đổi: {}", path.display()),
                );
            }
        }
        Err(_) => note(
            report,
            format!("{label}: không thể so sánh dấu vân tay tệp cấu hình."),
        ),
    }
}

const UNKNOWN_SETUP_PATH: &str = "Không xác định được vị trí của u2ac-setup.";

fn check_install_path(exe: &Path) -> Result<(), &'static str> {
    let resolved = exe.canonicalize().map_err(|_| UNKNOWN_SETUP_PATH)?;
    check_resolved_install_path(&resolved)
}

fn check_resolved_install_path(exe: &Path) -> Result<(), &'static str> {
    if exe.starts_with("/Volumes")
        || exe
            .components()
            .any(|part| part.as_os_str() == "AppTranslocation")
    {
        return Err("Hãy chép U2AC.app vào /Applications rồi chạy lại.");
    }
    Ok(())
}

pub fn install(opts: Options) -> Report {
    let mut report = confirmed(opts);
    if !report.success {
        return report;
    }
    let install_path = std::env::current_exe()
        .map_err(|_| UNKNOWN_SETUP_PATH)
        .and_then(|exe| check_install_path(&exe));
    if let Err(message) = install_path {
        fail(&mut report, message);
        return report;
    }
    let mut probes = detected(&mut report);
    if !probes.iter().any(|probe| probe.cli.is_ok()) {
        fail(
            &mut report,
            "Hãy cài Claude Code hoặc Codex và kiểm tra PATH, rồi thử lại.",
        );
        return report;
    }

    let Some(dest) = paths::marketplace_dir().and_then(|p| p.into_os_string().into_string().ok())
    else {
        fail(
            &mut report,
            "Không xác định được thư mục dữ liệu U2AC có đường dẫn UTF-8.",
        );
        return report;
    };
    let mut pending = Vec::new();
    for (index, probe) in probes.iter_mut().enumerate() {
        probe.refresh_plugin();
        let Some(result) = &probe.plugin else {
            continue;
        };
        let label = probe.provider.label();
        let Ok(owned) = marketplace_owned(probe.provider, Path::new(&dest), &mut report) else {
            continue;
        };
        let upgrade = match result {
            Ok(Some(_)) if !owned => {
                fail(
                    &mut report,
                    format!("{label}: giữ nguyên plugin U2AC vì không thấy nguồn đã đăng ký."),
                );
                continue;
            }
            Ok(Some(plugin)) if plugin.version.as_deref() == Some(VERSION) => {
                note(
                    &mut report,
                    format!("{label}: plugin đã ở phiên bản {VERSION}; không thay đổi."),
                );
                continue;
            }
            Ok(plugin) => plugin.is_some(),
            Err(e) => {
                fail(
                    &mut report,
                    format!("{label}: lỗi khi kiểm tra plugin: {e}; không thay đổi."),
                );
                continue;
            }
        };
        let files = probe.provider.config_files();
        match fingerprint::try_take(&files) {
            Ok(before) => pending.push((index, upgrade, owned, files, before)),
            Err(_) => fail(
                &mut report,
                format!("{label}: không thể ghi nhận dấu vân tay tệp cấu hình; không thay đổi."),
            ),
        }
    }

    if !pending.is_empty() {
        let group_writable = || {
            paths::data_dir()
                .and_then(|d| fs::symlink_metadata(d).ok())
                .is_some_and(|m| m.permissions().mode() & 0o020 != 0)
        };
        let was_group_writable = group_writable();
        let built = build_marketplace(&dest);
        if was_group_writable && !group_writable() {
            note(
                &mut report,
                "Đã bỏ quyền ghi nhóm của thư mục dữ liệu U2AC.",
            );
        }
        match built {
            Ok(()) => {
                let mut refresh = Vec::new();
                for (index, upgrade, owned, files, before) in pending {
                    let provider = probes[index].provider;
                    let label = provider.label();
                    let Ok(current) = marketplace_owned(provider, Path::new(&dest), &mut report)
                    else {
                        continue;
                    };
                    if current != owned {
                        fail(
                            &mut report,
                            format!(
                                "{label}: đăng ký u2ac-local đã thay đổi; giữ nguyên, hãy thử lại."
                            ),
                        );
                        continue;
                    }
                    let added = !owned;
                    if added {
                        if let Err(e) = provider.call(provider.add_marketplace_args(&dest)) {
                            fail(
                                &mut report,
                                format!("{label}: lỗi khi thêm nguồn plugin cục bộ: {e}."),
                            );
                            rollback(provider, &dest, &mut report, &files, &before, false, true);
                            refresh.push((index, None));
                            continue;
                        }
                        if !require_owned(provider, Path::new(&dest), &mut report) {
                            report_config_changes(label, &mut report, &files, &before);
                            refresh.push((index, None));
                            continue;
                        }
                    }
                    // A failed upgrade must not uninstall a pre-existing plugin.
                    let verify = match install_provider(provider, upgrade) {
                        Ok(()) => Some((files, before, !upgrade, added)),
                        Err((step, e)) => {
                            fail(&mut report, format!("{label}: lỗi khi {step}: {e}."));
                            rollback(
                                provider,
                                &dest,
                                &mut report,
                                &files,
                                &before,
                                !upgrade,
                                added,
                            );
                            None
                        }
                    };
                    refresh.push((index, verify));
                }
                for (index, verify) in refresh {
                    let probe = &mut probes[index];
                    probe.refresh_plugin();
                    let Some((files, before, plugin_attempted, add_attempted)) = verify else {
                        continue;
                    };
                    let label = probe.provider.label();
                    match probe.plugin.as_ref() {
                        Some(Ok(Some(plugin))) if plugin.version.as_deref() == Some(VERSION) => {
                            note(
                                &mut report,
                                format!(
                                    "{label}: danh sách plugin xác nhận phiên bản U2AC {VERSION}."
                                ),
                            );
                        }
                        Some(Ok(None))
                        | Some(Ok(Some(provider::Plugin {
                            version: Some(_), ..
                        }))) => {
                            fail(&mut report, format!("{label}: không thấy plugin U2AC ở phiên bản {VERSION} sau khi chạy lệnh cài đặt."));
                            rollback(
                                probe.provider,
                                &dest,
                                &mut report,
                                &files,
                                &before,
                                plugin_attempted,
                                add_attempted,
                            );
                            probe.refresh_plugin();
                        }
                        _ => {
                            // Don't undo a potentially successful install on inconclusive evidence.
                            fail(&mut report, format!("{label}: không xác minh được phiên bản plugin U2AC sau khi chạy lệnh cài đặt."));
                        }
                    }
                }
            }
            Err(e) => fail(&mut report, e),
        }
    }
    report.status = Some(status::from_probes(probes));
    report
}

fn build_marketplace(dest: &str) -> Result<(), &'static str> {
    let template = provider::template()
        .ok_or("Không tìm thấy mẫu plugin trong ../share/u2ac/plugin hoặc integrations/plugin.")?;
    let hook = provider::bundled_hook()
        .ok()
        .filter(|p| p.is_file())
        .ok_or("Không tìm thấy u2ac-hook cạnh u2ac-setup.")?;
    marketplace::build(&template, &hook, Path::new(dest), VERSION).map_err(|_| {
        "Không thể tạo nguồn plugin cục bộ; hãy kiểm tra quyền thư mục dữ liệu U2AC và bộ cài."
    })
}

pub fn uninstall(opts: Options) -> Report {
    let mut report = confirmed(opts);
    if !report.success {
        return report;
    }
    let Some(dest) = paths::marketplace_dir() else {
        fail(&mut report, "Không xác định được thư mục dữ liệu U2AC.");
        return report;
    };
    for probe in detected(&mut report) {
        let provider = probe.provider;
        match marketplace_owned(provider, &dest, &mut report) {
            Ok(true) if probe.cli.is_ok() => remove_owned(provider, &dest, &mut report, true, true),
            Ok(true) => fail(
                &mut report,
                format!(
                    "{}: giữ nguyên đăng ký u2ac-local vì không chạy được CLI.",
                    provider.label()
                ),
            ),
            Ok(false) if probe.cli.is_ok() && !matches!(provider.list(), Ok(None)) => {
                fail(
                    &mut report,
                    format!(
                        "{}: giữ nguyên plugin U2AC vì không xác minh được đăng ký.",
                        provider.label()
                    ),
                );
            }
            _ => (),
        }
    }
    if !report.success {
        note(
            &mut report,
            "Giữ lại thư mục nguồn plugin cục bộ U2AC; hãy xử lý lỗi rồi thử gỡ lại.",
        );
        return report;
    }
    match marketplace::remove(&dest) {
        Ok(()) => note(&mut report, "Đã dọn thư mục nguồn plugin cục bộ U2AC."),
        _ => fail(
            &mut report,
            "Không thể dọn thư mục nguồn plugin cục bộ U2AC; hãy kiểm tra quyền.",
        ),
    }
    report
}

#[cfg(test)]
mod packaging_tests {
    use super::*;

    #[test]
    fn refuses_translocated_or_dmg_path() {
        for path in [
            "/Volumes/U2AC/U2AC.app/Contents/MacOS/u2ac-setup",
            "/private/var/folders/x/AppTranslocation/y/U2AC.app/Contents/MacOS/u2ac-setup",
        ] {
            assert!(
                check_resolved_install_path(Path::new(path)).is_err(),
                "{path}"
            );
        }
        assert!(check_resolved_install_path(Path::new(
            "/Applications/U2AC.app/Contents/MacOS/u2ac-setup"
        ))
        .is_ok());
    }

    #[test]
    fn refuses_symlink_into_app_translocation() {
        use std::{
            os::unix::fs::{symlink, DirBuilderExt},
            time::SystemTime,
        };

        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp = std::env::temp_dir().join(format!("u2ac-{}-{nonce}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&temp).unwrap();
        let target = temp.join("AppTranslocation/u2ac-setup");
        fs::create_dir(target.parent().unwrap()).unwrap();
        fs::write(&target, b"").unwrap();
        let link = temp.join("u2ac-setup");
        symlink(&target, &link).unwrap();

        let translocated = check_install_path(&link);
        fs::remove_file(&target).unwrap();
        let dangling = check_install_path(&link);
        fs::remove_dir_all(&temp).unwrap();

        assert_eq!(
            translocated,
            Err("Hãy chép U2AC.app vào /Applications rồi chạy lại.")
        );
        assert_eq!(dangling, Err("Không xác định được vị trí của u2ac-setup."));
    }

    #[test]
    fn setup_version_matches_first_package_release() {
        let tauri: serde_json::Value = serde_json::from_str(include_str!(
            "../../../apps/desktop/src-tauri/tauri.conf.json"
        ))
        .unwrap();
        assert_eq!(VERSION, "0.3.0");
        assert_eq!(tauri["version"], "0.3.0");
    }
}
