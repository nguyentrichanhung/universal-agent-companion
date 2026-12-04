use crate::{paths, run};
use serde_json::Value;
use std::{
    env, io,
    path::{Path, PathBuf},
    time::Duration,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MARKETPLACE: &str = "u2ac-local";
pub const PLUGIN_ID: &str = "u2ac@u2ac-local";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Claude,
    Codex,
}

fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|s| (*s).into()).collect()
}

impl Provider {
    pub const ALL: [Self; 2] = [Self::Claude, Self::Codex];

    pub fn program(&self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
        }
    }
    pub fn detect_args(&self) -> Vec<String> {
        args(&["--version"])
    }
    pub fn add_marketplace_args(&self, dir: &str) -> Vec<String> {
        args(&["plugin", "marketplace", "add", dir])
    }
    pub fn install_args(&self) -> Vec<String> {
        let verb = match self {
            Self::Claude => "install",
            Self::Codex => "add",
        };
        args(&["plugin", verb, PLUGIN_ID])
    }
    pub fn list_args(&self) -> Vec<String> {
        args(&["plugin", "list", "--json"])
    }
    pub fn update_marketplace_args(&self) -> Option<Vec<String>> {
        (*self == Self::Claude).then(|| args(&["plugin", "marketplace", "update", MARKETPLACE]))
    }
    pub fn update_args(&self) -> Vec<String> {
        match self {
            Self::Claude => args(&["plugin", "update", PLUGIN_ID]),
            Self::Codex => self.install_args(),
        }
    }
    pub fn uninstall_args(&self) -> Vec<String> {
        let verb = match self {
            Self::Claude => "uninstall",
            Self::Codex => "remove",
        };
        args(&["plugin", verb, PLUGIN_ID])
    }
    pub fn remove_marketplace_args(&self) -> Vec<String> {
        args(&["plugin", "marketplace", "remove", MARKETPLACE])
    }

    pub(crate) fn marketplace(self, dest: &Path) -> io::Result<Marketplace> {
        let invalid = io::ErrorKind::InvalidData;
        match self {
            Self::Claude => {
                let config = paths::claude_config_dir().ok_or(invalid)?;
                // The marketplace list only covers the registry, not settings declarations.
                let mut found = Marketplace::Absent;
                for (file, container) in [
                    ("plugins/known_marketplaces.json", None),
                    ("settings.json", Some("extraKnownMarketplaces")),
                ] {
                    let Some(data) = paths::read_config(&config.join(file))? else {
                        continue;
                    };
                    let value: Value = serde_json::from_slice(&data)?;
                    let mut entries = value.as_object().ok_or(invalid)?;
                    if let Some(key) = container {
                        let Some(value) = entries.get(key) else {
                            continue;
                        };
                        entries = value.as_object().ok_or(invalid)?;
                    }
                    if let Some(entry) = entries.get(MARKETPLACE) {
                        let source = &entry["source"];
                        if source["source"].as_str().ok_or(invalid)? != "directory"
                            || Path::new(source["path"].as_str().ok_or(invalid)?) != dest
                        {
                            return Ok(Marketplace::Foreign);
                        }
                        found = Marketplace::Owned;
                    }
                }
                Ok(found)
            }
            Self::Codex => {
                // The text listing can fail when the registered directory is missing.
                let home = paths::codex_home().ok_or(invalid)?;
                let config = paths::read_codex_config(&home.join("config.toml"))?;
                let Some(registrations) = config.get("marketplaces") else {
                    return Ok(Marketplace::Absent);
                };
                let Some(entry) = registrations.as_table().ok_or(invalid)?.get(MARKETPLACE) else {
                    return Ok(Marketplace::Absent);
                };
                let source = entry
                    .get("source")
                    .and_then(toml::Value::as_str)
                    .ok_or(invalid)?;
                let local = entry
                    .get("source_type")
                    .is_none_or(|kind| kind.as_str() == Some("local"));
                Ok(if local && Path::new(source) == dest {
                    Marketplace::Owned
                } else {
                    Marketplace::Foreign
                })
            }
        }
    }

    pub(crate) fn config_files(self) -> Vec<PathBuf> {
        match self {
            Self::Claude => paths::claude_settings()
                .into_iter()
                .flat_map(|settings| {
                    let plugins = settings.with_file_name("plugins");
                    [
                        settings,
                        plugins.join("installed_plugins.json"),
                        plugins.join("known_marketplaces.json"),
                    ]
                })
                .collect(),
            Self::Codex => paths::codex_home()
                .into_iter()
                .map(|home| home.join("config.toml"))
                .collect(),
        }
    }

    pub(crate) fn call(self, argv: Vec<String>) -> Result<String, CommandError> {
        let arg_refs: Vec<_> = argv.iter().map(String::as_str).collect();
        let out = run::run(self.program(), &arg_refs, timeout()).map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                CommandError::Missing
            } else {
                CommandError::Launch
            }
        })?;
        if out.timed_out {
            return Err(CommandError::Timeout);
        }
        match out.code {
            Some(0) => Ok(out.stdout),
            _ if arg_refs == self.uninstall_args()
                && out.stderr.contains(&format!(
                    "Plugin \"{PLUGIN_ID}\" not found in installed plugins"
                )) =>
            {
                Err(CommandError::NotRegistered)
            }
            _ if arg_refs == self.remove_marketplace_args()
                && (out
                    .stderr
                    .contains(&format!("Marketplace '{MARKETPLACE}' not found"))
                    || out.stderr.contains(&format!(
                        "marketplace `{MARKETPLACE}` is not configured or installed"
                    ))) =>
            {
                Err(CommandError::NotRegistered)
            }
            code => Err(CommandError::Exit(code)),
        }
    }

    pub(crate) fn detect(self) -> Result<String, CommandError> {
        self.call(self.detect_args()).map(|s| {
            s.split_whitespace()
                .find(|s| version_token(s))
                .unwrap_or("không rõ")
                .into()
        })
    }

    pub(crate) fn list(self) -> Result<Option<Plugin>, CommandError> {
        let json = self.call(self.list_args())?;
        self.parse_list(&json)
    }

    fn parse_list(self, json: &str) -> Result<Option<Plugin>, CommandError> {
        let json: Value = serde_json::from_str(json).map_err(|_| CommandError::InvalidList)?;
        let (items, id) = match self {
            Self::Claude => (&json, "id"),
            Self::Codex => (&json["installed"], "pluginId"),
        };
        let items = items.as_array().ok_or(CommandError::InvalidList)?;
        // An unrecognizable entry might be U2AC. Do not turn it into a
        // confirmed absence: install uses that result to decide on rollback.
        if items
            .iter()
            .any(|item| !item[id].as_str().is_some_and(qualified_plugin_id))
        {
            return Err(CommandError::InvalidList);
        }
        Ok(items
            .iter()
            .find(|item| {
                item[id].as_str() == Some(PLUGIN_ID)
                    && item["scope"].as_str().is_none_or(|scope| scope == "user")
                    && item["installed"].as_bool() != Some(false)
            })
            .map(|item| {
                let version = item["version"]
                    .as_str()
                    .filter(|v| version_token(v))
                    .map(str::to_owned);
                let root = match self {
                    // Claude loads local plugins from the marketplace, not their cached copy.
                    Self::Claude => item["readFromFolder"]
                        .as_str()
                        .or_else(|| item["installPath"].as_str())
                        .map(PathBuf::from),
                    Self::Codex => version.as_ref().and_then(|v| {
                        paths::codex_home().map(|p| p.join("plugins/cache/u2ac-local/u2ac").join(v))
                    }),
                };
                Plugin {
                    version,
                    enabled: item["enabled"].as_bool(),
                    root,
                }
            }))
    }
}

pub(crate) enum Marketplace {
    Absent,
    Owned,
    Foreign,
}

fn qualified_plugin_id(id: &str) -> bool {
    id.split_once('@').is_some_and(|(name, marketplace)| {
        !name.is_empty()
            && !marketplace.is_empty()
            && !marketplace.contains('@')
            && !id.chars().any(|c| c.is_whitespace() || c.is_control())
    })
}

fn version_token(s: &str) -> bool {
    let s = s.strip_prefix('v').unwrap_or(s);
    s.len() <= 48
        && s.starts_with(|c: char| c.is_ascii_digit())
        && s.contains('.')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".+-".contains(&b))
}

// A cold `codex plugin list --json` took 105 s (Linux) and 114 s (macOS) on real configs.
const TIMEOUT: Duration = Duration::from_secs(300);

fn timeout() -> Duration {
    #[cfg(feature = "test-cli")]
    if let Some(ms) = env::var("U2AC_SETUP_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
    {
        return Duration::from_millis(ms).min(TIMEOUT);
    }
    TIMEOUT
}

pub(crate) fn bundled_hook() -> io::Result<PathBuf> {
    Ok(env::current_exe()?.with_file_name("u2ac-hook"))
}

pub(crate) fn template() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    let dir = exe.parent()?;
    let packaged = dir.join("../share/u2ac/plugin");
    if packaged.is_dir() {
        return Some(packaged);
    }
    // Require Cargo's runtime markers and the actual development executable location.
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    if env::var_os("CARGO").is_none()
        || env::var_os("CARGO_MANIFEST_DIR").as_deref() != Some(manifest.as_os_str())
        || Path::new(env!("U2AC_CARGO_PROFILE_DIR"))
            .canonicalize()
            .ok()?
            .as_path()
            != dir
    {
        return None;
    }
    let repo = manifest.join("../../integrations/plugin");
    repo.is_dir().then_some(repo)
}

pub(crate) struct Plugin {
    pub version: Option<String>,
    pub enabled: Option<bool>,
    pub root: Option<PathBuf>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CommandError {
    Missing,
    Launch,
    Timeout,
    NotRegistered,
    InvalidList,
    Exit(Option<i32>),
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Provider stdout/stderr may contain config data or hashes; never relay them.
        match self {
            Self::Missing => f.write_str("Không tìm thấy CLI trên PATH"),
            Self::Launch => f.write_str("không thể chạy CLI"),
            Self::Timeout => f.write_str("CLI quá thời gian chờ và đã bị dừng"),
            Self::NotRegistered => f.write_str("không tìm thấy đăng ký U2AC"),
            Self::InvalidList => f.write_str("không đọc được danh sách plugin"),
            Self::Exit(Some(code)) => write!(f, "CLI thoát với mã {code}"),
            Self::Exit(None) => f.write_str("CLI bị dừng bất thường"),
        }
    }
}

pub(crate) struct Probe {
    pub provider: Provider,
    pub cli: Result<String, CommandError>,
    pub plugin: Option<Result<Option<Plugin>, CommandError>>,
}

pub(crate) fn detect() -> Vec<Probe> {
    Provider::ALL
        .into_iter()
        .map(|provider| Probe {
            provider,
            cli: provider.detect(),
            plugin: None,
        })
        .collect()
}

impl Probe {
    pub fn refresh_plugin(&mut self) {
        if self.cli.is_ok() {
            self.plugin = Some(self.provider.list());
        }
    }
}
