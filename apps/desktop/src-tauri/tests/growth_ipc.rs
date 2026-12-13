use serde_json::Value;
use std::collections::BTreeSet;

fn strings(value: &Value) -> BTreeSet<&str> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect()
}

#[test]
fn app_commands_are_granted_only_to_their_actual_windows() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let read_json = |name: &str| {
        serde_json::from_str::<Value>(&std::fs::read_to_string(root.join(name)).unwrap()).unwrap()
    };
    let config = read_json("tauri.conf.json");
    let active = strings(&config["app"]["security"]["capabilities"]);
    assert_eq!(
        active,
        BTreeSet::from([
            "default",
            "avatar-commands",
            "preview-commands",
            "notice-commands",
            "notebook-commands"
        ])
    );
    let default = read_json("capabilities/default.json");
    assert_eq!(
        strings(&default["windows"]),
        BTreeSet::from(["main", "notebook", "preview", "notice", "bubble"])
    );
    assert_eq!(
        strings(&default["permissions"]),
        BTreeSet::from([
            "core:event:allow-listen",
            "core:event:allow-unlisten",
            "core:window:allow-theme"
        ])
    );
    let by_window: [(&str, &str, &[&str]); 4] = [
        (
            "main",
            "avatar-commands",
            &[
                "get_snapshot",
                "get_weather",
                "get_pack_view",
                "get_prefs",
                "roam",
                "prepare_roam",
                "start_prepared_roam",
                "cancel_roam",
                "open_games",
                "drag_button",
                "start_drag",
                "report_click",
                "show_pose_menu",
                "dock_on_drop",
                "nudge_window",
                "release_focus",
                "show_bubble",
                "hide_bubble",
                "get_user_idle_ms",
                "get_avatar_visible",
                "set_bubble_system_motion",
                "get_growth_summary",
                "growth_event",
            ],
        ),
        (
            "preview",
            "preview-commands",
            &[
                "get_pack_view",
                "get_prefs",
                "preview_pose",
                "play_demo",
                "set_reduced_motion",
                "try_dialogue",
            ],
        ),
        ("notice", "notice-commands", &["get_notices"]),
        (
            "notebook",
            "notebook-commands",
            &[
                "get_growth_notebook",
                "take_notebook_tab",
                "get_prefs",
                "set_extended_feature",
                "search_weather_city",
                "select_weather_city",
                "set_voice_volume",
                "signin",
                "claim_quest",
                "set_growth_nickname",
                "game_start",
                "game_result",
                "export",
                "preview_growth_import",
                "import",
                "reset",
            ],
        ),
    ];
    let manifest = include_str!("../build.rs");
    for (label, id, names) in by_window {
        let cap = read_json(format!("capabilities/{id}.json").as_str());
        assert_eq!(cap["identifier"], id);
        assert_eq!(strings(&cap["windows"]), BTreeSet::from([label]));
        assert!(cap.get("remote").is_none());
        assert!(cap.get("webviews").is_none());
        let expected = names
            .iter()
            .map(|name| {
                assert!(
                    manifest.contains(&format!("\"{name}\"")),
                    "missing manifest name {name}"
                );
                format!("allow-{}", name.replace('_', "-"))
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(
            strings(&cap["permissions"]),
            expected.iter().map(String::as_str).collect()
        );
    }
}
