fn main() {
    use tauri_build::{AppManifest, Attributes};

    tauri_build::try_build(
        Attributes::new().app_manifest(AppManifest::new().commands(&[
            "get_snapshot",
            "get_pack_view",
            "get_prefs",
            "start_drag",
            "resume_drag",
            "drag_button_held",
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
            "preview_pose",
            "play_demo",
            "set_reduced_motion",
            "try_dialogue",
            "get_notices",
            "get_growth_notebook",
            "signin",
            "claim_quest",
            "set_growth_nickname",
            "game_start",
            "game_result",
            "export",
            "preview_growth_import",
            "import",
            "reset",
        ])),
    )
    .expect("build desktop permissions and resources");
}
