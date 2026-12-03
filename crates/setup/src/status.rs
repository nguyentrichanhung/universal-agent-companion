use crate::{
    fingerprint, paths,
    provider::{self, Plugin, Probe, Provider, PLUGIN_ID},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use socket2::{Domain, SockAddr, Socket, Type};
use std::{
    collections::BTreeMap,
    fmt, fs,
    io::{self, BufRead, BufReader, Read, Write},
    os::{
        fd::OwnedFd,
        unix::{fs::MetadataExt, net::UnixStream},
    },
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use u2ac_event_protocol::socket::{self, DeadlineReader};

pub const CODEX_HINT: &str =
    "Để duyệt hook Codex, dùng /hooks trong CLI, hoặc Settings > Hooks trong app.";

#[derive(Debug, Serialize)]
pub struct StatusReport {
    pub providers: BTreeMap<&'static str, ProviderStatus>,
    pub companion: CompanionStatus,
}

#[derive(Debug, Serialize)]
pub struct ProviderStatus {
    pub cli_version: Option<String>,
    pub plugin: Option<PluginStatus>,
    pub error: Option<String>,
    pub approval: Option<ApprovalStatus>,
    pub duplicate_registrations: Vec<PathBuf>,
    pub activity: Option<Activity>,
}

#[derive(Debug, Serialize)]
pub struct PluginStatus {
    pub version: Option<String>,
    pub enabled: Option<bool>,
    pub bundle_matches: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct ApprovalStatus {
    /// Only attest to on-disk records, not that the current hook content is trusted.
    pub recorded_entries: usize,
}

#[derive(Debug, Serialize)]
pub struct CompanionStatus {
    pub socket: SocketStatus,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SocketStatus {
    Ok,
    Insecure,
    Absent,
    Unresponsive,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Activity {
    pub last_event_ms_ago: Option<u64>,
    pub events: u64,
}

#[derive(Deserialize)]
struct Reply {
    providers: BTreeMap<String, Activity>,
}

pub fn status() -> StatusReport {
    let mut probes = provider::detect();
    for probe in &mut probes {
        probe.refresh_plugin();
    }
    from_probes(probes)
}

pub(crate) fn from_probes(probes: Vec<Probe>) -> StatusReport {
    let (state, mut activity) = companion();
    let codex_config =
        paths::codex_home().and_then(|home| read_codex_config(&home.join("config.toml")).ok());
    let providers = probes
        .into_iter()
        .map(|probe| {
            let provider = probe.provider;
            let (cli_version, mut error) = match probe.cli {
                Ok(version) => (Some(version), None),
                Err(e) => (None, Some(e.to_string())),
            };
            let plugin = match probe.plugin {
                Some(Ok(plugin)) => plugin.map(plugin_status),
                Some(Err(e)) => {
                    error = Some(format!("Không đọc được trạng thái plugin: {e}."));
                    None
                }
                None => None,
            };
            let approval = (provider == Provider::Codex)
                .then(|| codex_config.as_ref().map(approval_status))
                .flatten();
            let duplicate_registrations = duplicates(provider, codex_config.as_ref());
            let activity = activity.remove(provider.program());
            (
                provider.program(),
                ProviderStatus {
                    cli_version,
                    plugin,
                    error,
                    approval,
                    duplicate_registrations,
                    activity,
                },
            )
        })
        .collect();
    StatusReport {
        providers,
        companion: CompanionStatus { socket: state },
    }
}

fn plugin_status(plugin: Plugin) -> PluginStatus {
    let matches = (|| {
        let installed = plugin.root?.join("bin/u2ac-hook");
        let bundled = provider::bundled_hook().ok()?;
        let files = fingerprint::try_take(&[bundled, installed]).ok()?;
        let (bundled, _) = files[0].state.as_ref()?;
        Some(
            files[1]
                .state
                .as_ref()
                .is_some_and(|(hash, _)| hash == bundled),
        )
    })();
    PluginStatus {
        version: plugin.version,
        enabled: plugin.enabled,
        bundle_matches: matches,
    }
}

fn read_codex_config(path: &Path) -> io::Result<toml::Table> {
    match fs::read_to_string(path) {
        Ok(text) => text.parse().map_err(|_| io::ErrorKind::InvalidData.into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(toml::Table::new()),
        Err(e) => Err(e),
    }
}

fn approval_status(config: &toml::Table) -> ApprovalStatus {
    let recorded_entries = config
        .get("hooks")
        .and_then(|hooks| hooks.get("state"))
        .and_then(toml::Value::as_table)
        .map_or(0, |state| {
            state
                .iter()
                .filter(|(key, entry)| {
                    key.strip_prefix(PLUGIN_ID)
                        .is_some_and(|rest| rest.starts_with(':'))
                        && entry
                            .get("trusted_hash")
                            .and_then(toml::Value::as_str)
                            .is_some_and(|hash| !hash.is_empty())
                })
                .count()
        });
    ApprovalStatus { recorded_entries }
}

fn claude_files(dir: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name();
            let name = name.to_str()?;
            (name.starts_with("settings") && name.ends_with(".json")).then(|| entry.path())
        })
}

fn json_hook_command(value: &Value) -> bool {
    match value {
        Value::Object(values) => {
            values
                .get("command")
                .and_then(Value::as_str)
                .is_some_and(is_hook_command)
                || values.values().any(json_hook_command)
        }
        Value::Array(values) => values.iter().any(json_hook_command),
        _ => false,
    }
}

fn toml_hook_command(value: &toml::Value) -> bool {
    match value {
        toml::Value::Table(values) => {
            values
                .get("command")
                .and_then(toml::Value::as_str)
                .is_some_and(is_hook_command)
                || values
                    .iter()
                    .filter(|(key, _)| key.as_str() != "state")
                    .any(|(_, value)| toml_hook_command(value))
        }
        toml::Value::Array(values) => values.iter().any(toml_hook_command),
        _ => false,
    }
}

fn is_hook_command(command: &str) -> bool {
    command.contains("u2ac-hook")
}

fn duplicates(provider: Provider, codex_config: Option<&toml::Table>) -> Vec<PathBuf> {
    let cwd = std::env::current_dir().ok();
    let mut found = Vec::new();
    let candidates: Vec<_> = match provider {
        Provider::Claude => paths::claude_settings()
            .into_iter()
            .chain(cwd.iter().map(|p| p.join(".claude/settings.json")))
            .flat_map(|settings| claude_files(settings.parent().unwrap_or(Path::new("."))))
            .collect(),
        Provider::Codex => paths::codex_home()
            .into_iter()
            .chain(cwd.iter().map(|p| p.join(".codex")))
            .map(|dir| dir.join("hooks.json"))
            .collect(),
    };
    for path in candidates {
        if fs::read(&path)
            .ok()
            .and_then(|data| serde_json::from_slice::<Value>(&data).ok())
            .and_then(|value| value.get("hooks").map(json_hook_command))
            .unwrap_or(false)
        {
            found.push(path);
        }
    }
    if provider == Provider::Codex
        && codex_config
            .and_then(|config| config.get("hooks"))
            .is_some_and(toml_hook_command)
    {
        if let Some(home) = paths::codex_home() {
            found.push(home.join("config.toml"));
        }
    }
    found.sort();
    found.dedup();
    found
}

fn companion() -> (SocketStatus, BTreeMap<String, Activity>) {
    let path = socket::socket_path();
    let empty = |state| (state, BTreeMap::new());
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.mode() & 0o7777 == 0o600 && socket::private_socket_ok(&path) => (),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return empty(SocketStatus::Absent),
        _ => return empty(SocketStatus::Insecure),
    }
    let until = Instant::now() + Duration::from_secs(1);
    let stream = (|| {
        let socket = Socket::new(Domain::UNIX, Type::STREAM, None)?;
        socket.connect_timeout(&SockAddr::unix(path)?, time_left(until)?)?;
        Ok::<UnixStream, io::Error>(OwnedFd::from(socket).into())
    })();
    let stream = match stream {
        Ok(stream) => stream,
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            return empty(SocketStatus::Absent)
        }
        Err(_) => return empty(SocketStatus::Unresponsive),
    };
    if socket::peer_uid(&stream).ok() != Some(unsafe { libc::geteuid() }) {
        return empty(SocketStatus::Insecure);
    }
    match query(stream, until) {
        Ok(reply) => (SocketStatus::Ok, reply.providers),
        Err(_) => empty(SocketStatus::Unresponsive),
    }
}

fn time_left(until: Instant) -> io::Result<Duration> {
    let left = until.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(io::ErrorKind::TimedOut.into());
    }
    Ok(left)
}

fn query(mut stream: UnixStream, until: Instant) -> io::Result<Reply> {
    stream.set_write_timeout(Some(time_left(until)?))?;
    stream.write_all(b"{\"query\":\"status\"}\n")?;
    let mut reader =
        BufReader::new(DeadlineReader { stream, until }).take(socket::MAX_LINE as u64 + 1);
    let mut line = Vec::new();
    reader.read_until(b'\n', &mut line)?;
    if !line.ends_with(b"\n") {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let reply: Reply = serde_json::from_slice(&line)?;
    if Provider::ALL
        .iter()
        .any(|p| !reply.providers.contains_key(p.program()))
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(reply)
}

impl fmt::Display for StatusReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.companion.socket {
            SocketStatus::Ok => writeln!(f, "Companion: đang nghe ở cổng sự kiện.")?,
            SocketStatus::Insecure => writeln!(f, "Companion: cổng sự kiện sai quyền.")?,
            SocketStatus::Absent => writeln!(f, "Trạng thái: companion không chạy.")?,
            SocketStatus::Unresponsive => {
                writeln!(f, "Trạng thái: companion không trả lời truy vấn sự kiện.")?
            }
        }
        for provider in Provider::ALL {
            let status = &self.providers[provider.program()];
            writeln!(f, "{}:", provider.label())?;
            if let Some(version) = &status.cli_version {
                writeln!(f, "  Phiên bản CLI: {version}.")?;
            }
            if let Some(error) = &status.error {
                writeln!(f, "  {error}")?;
            }
            match &status.plugin {
                Some(plugin) => {
                    let enabled = match plugin.enabled {
                        Some(true) => "đang bật",
                        Some(false) => "đang tắt",
                        None => "không rõ đã bật hay chưa",
                    };
                    writeln!(
                        f,
                        "  Plugin đã cài, phiên bản {}, {enabled}.",
                        plugin.version.as_deref().unwrap_or("không rõ")
                    )?;
                    let hook = match plugin.bundle_matches {
                        Some(true) => "khớp bản đi kèm",
                        Some(false) => "không khớp bản đi kèm",
                        None => "chưa kiểm tra được",
                    };
                    writeln!(f, "  Hook: {hook}.")?;
                }
                None if status.error.is_none() => writeln!(f, "  Chưa cài plugin U2AC.")?,
                None => (),
            }
            if provider == Provider::Codex {
                match &status.approval {
                    Some(ApprovalStatus {
                        recorded_entries: 0,
                    }) => writeln!(f, "  Chưa thấy mục duyệt hook U2AC trong cấu hình.")?,
                    Some(approval) => writeln!(
                        f,
                        "  Có {} mục duyệt đã lưu; kiểm tra hook hiện tại qua /hooks.",
                        approval.recorded_entries
                    )?,
                    None => writeln!(f, "  Không đọc được trạng thái duyệt hook Codex.")?,
                }
            }
            for path in &status.duplicate_registrations {
                writeln!(
                    f,
                    "  Cảnh báo: đăng ký hook U2AC trùng ngoài plugin: {}",
                    path.display()
                )?;
            }
            if let Some(activity) = &status.activity {
                if let Some(ago) = activity.last_event_ms_ago {
                    writeln!(
                        f,
                        "  Companion đã nhận sự kiện {} phút trước, kể từ khi app khởi động.",
                        ago / 60_000
                    )?;
                    continue;
                }
                writeln!(f, "  Companion chưa nhận sự kiện nào.")?;
            } else {
                writeln!(f, "  Chưa kiểm tra được sự kiện đã nhận.")?;
            }
            f.write_str("  Hãy chạy một lệnh với agent và thử khởi động lại app Desktop.\n")?;
        }
        writeln!(f, "{CODEX_HINT}")
    }
}
