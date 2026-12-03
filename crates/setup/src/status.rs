use crate::{
    fingerprint, marketplace, paths,
    provider::{self, Plugin, Probe, Provider, PLUGIN_ID},
};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;
use socket2::{Domain, SockAddr, Socket, Type};
use std::{
    collections::BTreeMap,
    ffi::CString,
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::{
            ffi::OsStrExt,
            fs::{MetadataExt, OpenOptionsExt},
            net::UnixStream,
        },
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
    #[serde(serialize_with = "serialize_display_paths")]
    pub duplicate_registrations: Vec<PathBuf>,
    #[serde(serialize_with = "serialize_display_paths")]
    pub unchecked_config_files: Vec<PathBuf>,
    pub activity: Option<Activity>,
}

// JSON paths are display strings, not filesystem identities. Non-UTF-8 bytes
// use the Unicode replacement character; native paths are kept for I/O.
fn serialize_display_paths<S: Serializer>(
    paths: &[PathBuf],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(paths.iter().map(|path| path.to_string_lossy()))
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
    status_with_companion(|_| {})
}

/// Emit the socket observation before running provider subprocesses.
pub fn status_with_companion(on_companion: impl FnOnce(&CompanionStatus)) -> StatusReport {
    let (socket, activity) = companion();
    let companion = CompanionStatus { socket };
    on_companion(&companion);
    let mut probes = provider::detect();
    for probe in &mut probes {
        probe.refresh_plugin();
    }
    collect_status(probes, companion, activity)
}

pub(crate) fn from_probes(probes: Vec<Probe>) -> StatusReport {
    let (socket, activity) = companion();
    collect_status(probes, CompanionStatus { socket }, activity)
}

fn collect_status(
    probes: Vec<Probe>,
    companion: CompanionStatus,
    mut activity: BTreeMap<String, Activity>,
) -> StatusReport {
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
            let (mut duplicate_registrations, mut unchecked_config_files) = duplicates(provider);
            let approval = if provider == Provider::Codex {
                paths::codex_home().and_then(|home| {
                    let path = home.join("config.toml");
                    match read_codex_config(&path) {
                        Ok(config) => {
                            if config.get("hooks").is_some_and(toml_hook_command) {
                                duplicate_registrations.push(path);
                            }
                            Some(approval_status(&config))
                        }
                        Err(_) => {
                            unchecked_config_files.push(path);
                            None
                        }
                    }
                })
            } else {
                None
            };
            let activity = activity.remove(provider.program());
            (
                provider.program(),
                ProviderStatus {
                    cli_version,
                    plugin,
                    error,
                    approval,
                    duplicate_registrations,
                    unchecked_config_files,
                    activity,
                },
            )
        })
        .collect();
    StatusReport {
        providers,
        companion,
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

const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

fn open_config_dir(dir: &Path) -> io::Result<File> {
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(dir)
}

/// Open relative to the provider's config directory, without following a symlink
/// at either the directory or the candidate entry. O_NONBLOCK protects the open
/// from hanging on a FIFO before the file-type check is possible.
fn read_config(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let result = (|| {
        let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        let parent = open_config_dir(dir)?;
        let name = CString::new(name.as_bytes())?;
        let fd = unsafe {
            libc::openat(
                parent.as_raw_fd(),
                name.as_ptr(),
                libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let file = unsafe { File::from_raw_fd(fd) };
        let meta = file.metadata()?;
        if !meta.is_file() || meta.len() > MAX_CONFIG_BYTES {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut data = Vec::new();
        file.take(MAX_CONFIG_BYTES + 1).read_to_end(&mut data)?;
        if data.len() as u64 > MAX_CONFIG_BYTES {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(data)
    })();
    match result {
        Ok(data) => Ok(Some(data)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn read_codex_config(path: &Path) -> io::Result<toml::Table> {
    let Some(data) = read_config(path)? else {
        return Ok(toml::Table::new());
    };
    let text = std::str::from_utf8(&data).map_err(|_| io::ErrorKind::InvalidData)?;
    text.parse().map_err(|_| io::ErrorKind::InvalidData.into())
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

fn claude_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut candidates = Vec::new();
    marketplace::for_each_entry(&open_config_dir(dir)?, |entry| {
        let name = entry.to_bytes();
        if name.starts_with(b"settings") && name.ends_with(b".json") {
            candidates.push(dir.join(std::ffi::OsStr::from_bytes(name)));
        }
        Ok(())
    })?;
    Ok(candidates)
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

fn duplicates(provider: Provider) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let cwd = std::env::current_dir().ok();
    let mut found = Vec::new();
    let mut unchecked = Vec::new();
    let mut candidates: Vec<_> = match provider {
        Provider::Claude => {
            let mut candidates = Vec::new();
            for dir in paths::claude_config_dir()
                .into_iter()
                .chain(cwd.iter().map(|p| p.join(".claude")))
            {
                match claude_files(&dir) {
                    Ok(paths) => candidates.extend(paths),
                    Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                    Err(_) => unchecked.push(dir),
                }
            }
            candidates
        }
        Provider::Codex => paths::codex_home()
            .into_iter()
            .chain(cwd.iter().map(|p| p.join(".codex")))
            .map(|dir| dir.join("hooks.json"))
            .collect(),
    };
    candidates.sort();
    candidates.dedup();
    for path in candidates {
        match has_json_hook(&path) {
            Ok(true) => found.push(path),
            Ok(false) => (),
            Err(_) => unchecked.push(path),
        }
    }
    unchecked.sort();
    unchecked.dedup();
    (found, unchecked)
}

fn has_json_hook(path: &Path) -> io::Result<bool> {
    let Some(data) = read_config(path)? else {
        return Ok(false);
    };
    let value: Value = serde_json::from_slice(&data)?;
    let settings = value.as_object().ok_or(io::ErrorKind::InvalidData)?;
    Ok(settings.get("hooks").is_some_and(json_hook_command))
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

impl fmt::Display for CompanionStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.socket {
            SocketStatus::Ok => writeln!(f, "Companion: đang nghe ở cổng sự kiện."),
            SocketStatus::Insecure => writeln!(f, "Companion: cổng sự kiện sai quyền."),
            SocketStatus::Absent => writeln!(f, "Trạng thái: companion không chạy."),
            SocketStatus::Unresponsive => {
                writeln!(f, "Trạng thái: companion không trả lời truy vấn sự kiện.")
            }
        }
    }
}

impl fmt::Display for StatusReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.companion, self.providers_display())
    }
}

impl StatusReport {
    pub fn providers_display(&self) -> impl fmt::Display + '_ {
        fmt::from_fn(|f| self.fmt_providers(f))
    }

    fn fmt_providers(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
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
            for path in &status.unchecked_config_files {
                writeln!(f, "  Chưa kiểm tra được tệp cấu hình: {}", path.display())?;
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
