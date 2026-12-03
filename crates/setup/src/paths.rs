use std::path::PathBuf;

pub fn data_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|p| p.join("io.u2ac.companion"))
}
pub fn marketplace_dir() -> Option<PathBuf> {
    data_dir().map(|p| p.join("integrations/marketplace"))
}
pub fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|p| p.join(".codex")))
}
pub fn claude_settings() -> Option<PathBuf> {
    dirs::home_dir().map(|p| p.join(".claude/settings.json"))
}
