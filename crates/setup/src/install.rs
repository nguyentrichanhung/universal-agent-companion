use crate::{
    fingerprint, marketplace, paths,
    provider::{self, CommandError, Provider, VERSION},
    status::{self, StatusReport, CODEX_HINT},
};
use std::{
    fmt::Write,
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

fn install_provider(
    provider: Provider,
    dest: &str,
    upgrade: bool,
) -> Result<(), (&'static str, CommandError)> {
    provider
        .call(provider.add_marketplace_args(dest))
        .map_err(|e| ("thêm nguồn plugin cục bộ", e))?;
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

fn remove_provider(provider: Provider, report: &mut Report) {
    for (step, args) in [
        ("gỡ plugin", provider.uninstall_args()),
        ("gỡ nguồn plugin cục bộ", provider.remove_marketplace_args()),
    ] {
        match provider.call(args) {
            Ok(_) | Err(CommandError::NotRegistered) => (),
            Err(e) => fail(
                report,
                format!("{}: lỗi khi {step}: {e}.", provider.label()),
            ),
        }
    }
}

fn rollback(
    provider: Provider,
    report: &mut Report,
    files: &[PathBuf],
    before: &[fingerprint::Fingerprint],
) {
    let label = provider.label();
    note(report, format!("{label}: thử gỡ phần U2AC của CLI này."));
    remove_provider(provider, report);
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
            format!("{label}: không thể so sánh tệp cấu hình sau khi gỡ."),
        ),
    }
}

pub fn install(opts: Options) -> Report {
    let mut report = confirmed(opts);
    if !report.success {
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

    let mut pending = Vec::new();
    for (index, probe) in probes.iter_mut().enumerate() {
        probe.refresh_plugin();
        let Some(result) = &probe.plugin else {
            continue;
        };
        let label = probe.provider.label();
        let upgrade = match result {
            Ok(Some(plugin)) if plugin.version.as_deref() == Some(VERSION) => {
                note(
                    &mut report,
                    format!("{label}: plugin đã ở phiên bản {VERSION}; không thay đổi."),
                );
                continue;
            }
            Ok(plugin) => plugin.is_some(),
            Err(e) => {
                // No writes yet. Don't remove a possibly working install when list fails.
                fail(
                    &mut report,
                    format!("{label}: lỗi khi kiểm tra plugin: {e}; không thay đổi."),
                );
                continue;
            }
        };
        let files = probe.provider.config_files();
        match fingerprint::try_take(&files) {
            Ok(before) => pending.push((index, upgrade, files, before)),
            Err(_) => fail(
                &mut report,
                format!("{label}: không thể ghi nhận dấu vân tay tệp cấu hình; không thay đổi."),
            ),
        }
    }

    if !pending.is_empty() {
        match build_marketplace() {
            Ok(dest) => {
                let mut refresh = Vec::new();
                for (index, upgrade, files, before) in pending {
                    let provider = probes[index].provider;
                    let label = provider.label();
                    let verify = match install_provider(provider, &dest, upgrade) {
                        Ok(()) => Some((files, before)),
                        Err((step, e)) => {
                            fail(&mut report, format!("{label}: lỗi khi {step}: {e}."));
                            rollback(provider, &mut report, &files, &before);
                            None
                        }
                    };
                    refresh.push((index, verify));
                }
                for (index, verify) in refresh {
                    let probe = &mut probes[index];
                    probe.refresh_plugin();
                    let Some((files, before)) = verify else {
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
                            rollback(probe.provider, &mut report, &files, &before);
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

fn build_marketplace() -> Result<String, &'static str> {
    let template = provider::template()
        .ok_or("Không tìm thấy mẫu plugin trong ../share/u2ac/plugin hoặc integrations/plugin.")?;
    let hook = provider::bundled_hook()
        .ok()
        .filter(|p| p.is_file())
        .ok_or("Không tìm thấy u2ac-hook cạnh u2ac-setup.")?;
    let dest = paths::marketplace_dir()
        .and_then(|p| p.into_os_string().into_string().ok())
        .ok_or("Không xác định được thư mục dữ liệu U2AC có đường dẫn UTF-8.")?;
    marketplace::build(&template, &hook, Path::new(&dest), VERSION).map_err(|_| {
        "Không thể tạo nguồn plugin cục bộ; hãy kiểm tra quyền thư mục dữ liệu U2AC và bộ cài."
    })?;
    Ok(dest)
}

pub fn uninstall(opts: Options) -> Report {
    let mut report = confirmed(opts);
    if !report.success {
        return report;
    }
    for probe in detected(&mut report) {
        if probe.cli.is_ok() {
            remove_provider(probe.provider, &mut report);
        }
    }
    match paths::marketplace_dir().as_deref().map(marketplace::remove) {
        Some(Ok(())) => note(&mut report, "Đã dọn thư mục nguồn plugin cục bộ U2AC."),
        _ => fail(
            &mut report,
            "Không thể dọn thư mục nguồn plugin cục bộ U2AC; hãy kiểm tra quyền.",
        ),
    }
    report
}
