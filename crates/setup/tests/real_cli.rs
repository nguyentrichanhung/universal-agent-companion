mod support;

use serde_json::Value;
use std::{fs, path::Path};
use support::{expect, Home, SETUP, VERSION};
use u2ac_setup::fingerprint;

#[test]
#[ignore = "requires real Claude Code, Codex and a sibling u2ac-hook (cargo build -p u2ac-hook-bridge --bin u2ac-hook)"]
fn real_install_uninstall_in_temp_home() {
    let h = Home::new();
    fs::create_dir(h.path().join(".codex")).unwrap();
    fs::create_dir(h.path().join(".claude")).unwrap();
    assert!(
        Path::new(SETUP).with_file_name("u2ac-hook").is_file(),
        "cargo build -p u2ac-hook-bridge --bin u2ac-hook"
    );
    let paths = [
        ".claude/settings.json",
        ".claude/plugins/known_marketplaces.json",
        ".claude/plugins/installed_plugins.json",
        ".codex/config.toml",
    ]
    .map(|path| h.path().join(path));
    fs::write(&paths[0], r#"{"alwaysThinkingEnabled":false}"#).unwrap();
    fs::write(&paths[3], "model = \"test-model\"\n").unwrap();
    let before = fingerprint::take(&paths);
    let run = |args: &[&str]| expect(&h.command(SETUP).args(args).output().unwrap(), 0);
    run(&["install", "--yes"]);
    let status: Value = serde_json::from_str(&run(&["status", "--json"])).unwrap();
    for provider in ["claude", "codex"] {
        let plugin = &status["providers"][provider]["plugin"];
        assert_eq!(plugin["version"], VERSION, "{status}");
        assert_eq!(plugin["bundle_matches"], true, "{status}");
    }
    let installed = fingerprint::take(&paths);
    let hook = h.marketplace().join("plugins/u2ac/bin/u2ac-hook");
    let modified = std::fs::metadata(&hook).unwrap().modified().unwrap();
    run(&["install", "--yes"]);
    assert!(fingerprint::changed(&installed, &fingerprint::take(&paths)).is_empty());
    assert_eq!(
        std::fs::metadata(&hook).unwrap().modified().unwrap(),
        modified
    );
    run(&["uninstall", "--yes"]);
    assert!(!h.marketplace().exists());
    let claude: Value = serde_json::from_slice(&fs::read(&paths[0]).unwrap()).unwrap();
    assert_eq!(claude["alwaysThinkingEnabled"], false);
    let codex: toml::Table = fs::read_to_string(&paths[3]).unwrap().parse().unwrap();
    assert_eq!(codex["model"].as_str(), Some("test-model"));
    let status: Value = serde_json::from_str(&run(&["status", "--json"])).unwrap();
    for provider in ["claude", "codex"] {
        assert!(status["providers"][provider]["error"].is_null(), "{status}");
        assert!(
            status["providers"][provider]["plugin"].is_null(),
            "{status}"
        );
    }
    for path in fingerprint::changed(&before, &fingerprint::take(&paths)) {
        eprintln!(
            "Provider-managed file changed: {}",
            path.strip_prefix(h.path()).unwrap().display()
        );
    }
}
