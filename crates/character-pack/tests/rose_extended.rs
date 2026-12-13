use serde_json::Value;
use u2ac_character_pack::manifest::PackManifest;
use u2ac_event_protocol::event::ToolKind;

#[test]
fn rose_maps_and_lines_cover_extended_keys() {
    let manifest: PackManifest =
        serde_json::from_str(include_str!("../../../characters/rose-chibi/manifest.json")).unwrap();
    let raw: Value =
        serde_json::from_str(include_str!("../../../characters/rose-chibi/manifest.json")).unwrap();
    let dialogue: Value = serde_json::from_str(include_str!(
        "../../../characters/rose-chibi/dialogue.vi.json"
    ))
    .unwrap();
    let i = manifest.interactions;
    assert_eq!(i.keyword_poses.len(), 30);
    assert_eq!(i.tool_kind_poses.len(), 3);
    assert_eq!(i.weather_poses.len(), 9);
    assert_eq!(i.tool_kind_poses[&ToolKind::Review], "work-review");
    for (map, prefix) in [
        ("keyword_poses", "keyword"),
        ("tool_kind_poses", "work.kind"),
        ("weather_poses", "weather"),
    ] {
        assert_eq!(
            dialogue["lines"]
                .as_object()
                .unwrap()
                .keys()
                .filter(|k| k.starts_with(&format!("{prefix}.")))
                .count(),
            raw["interactions"][map].as_object().unwrap().len()
        );
        for (key, poses) in raw["interactions"][map].as_object().unwrap() {
            assert!(!dialogue["lines"][format!("{prefix}.{key}")]
                .as_array()
                .unwrap()
                .is_empty());
            for pose in poses
                .as_array()
                .cloned()
                .unwrap_or_else(|| vec![poses.clone()])
            {
                assert!(raw["poses"].get(pose.as_str().unwrap()).is_some());
            }
        }
    }
    for key in [
        "work.thinking",
        "work.tool.shell",
        "work.tool.code_edit",
        "work.tool.read",
        "work.tool.search",
        "work.tool.test",
        "work.tool.mcp",
        "work.tool.subagent",
        "work.tool.other",
        "work.start",
        "work.success",
        "work.failure",
        "work.long",
        "work.multi",
    ] {
        assert!(dialogue["lines"][key]
            .as_array()
            .unwrap()
            .iter()
            .any(|line| line.get("when").and_then(|w| w.get("topic")).is_none()));
    }
    for topic in [
        "code", "bug", "deploy", "data", "write", "research", "general",
    ] {
        for key in ["work.thinking", "work.tool.shell"] {
            assert!(dialogue["lines"][key]
                .as_array()
                .unwrap()
                .iter()
                .any(|l| l["when"]["topic"] == topic));
        }
    }
}

#[test]
fn rose_motion_valid() {
    use std::path::Path;
    use u2ac_character_pack::{motion::LoopMode, validate::validate_dir};

    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../characters/rose-chibi");
    // validate_dir enforces the 64 MiB limit on the entire pack directory.
    let pack = validate_dir(&dir).expect("Rose pack must validate");
    assert_eq!(pack.manifest.schema_version, "1.1");
    let menu_item = pack
        .manifest
        .interactions
        .menu
        .iter()
        .find(|item| item.id == "lion-dance")
        .expect("Rose must offer the lion dance");
    assert!(menu_item.poses.is_empty());
    assert_eq!(menu_item.clip.as_deref(), Some("lion-dance"));
    let motion = pack.manifest.motion.expect("Rose must ship motion");
    assert!(motion.idle_rig);
    assert_eq!(motion.walk.as_deref(), Some("walk"));
    assert_eq!(motion.walk_transition.as_deref(), Some("stand"));
    assert_eq!(motion.rig.expect("Rose must ship a rig").layers.len(), 3);
    let walk = motion
        .clips
        .get("walk")
        .expect("Rose must ship a walk clip");
    assert_eq!(walk.sheet, "assets/clips/walk.webp");
    assert_eq!((walk.columns, walk.frames), (4, 16));
    assert!((800..=1000).contains(&walk.durations_ms.iter().sum::<u32>()));
    assert_eq!(walk.loop_mode, LoopMode::Loop);
    let stand = &motion.clips["stand"];
    assert_eq!(stand.sheet, "assets/clips/stand.webp");
    assert_eq!((stand.columns, stand.frames), (4, 16));
    assert_eq!(stand.durations_ms, vec![65; 16]);
    assert_eq!(stand.loop_mode, LoopMode::Once);
    assert_eq!(stand.anchor, walk.anchor);
    let typing = &motion.clips["typing"];
    assert_eq!(typing.sheet, "assets/clips/typing.webp");
    assert_eq!((typing.columns, typing.frames), (4, 16));
    assert_eq!(typing.durations_ms, vec![100; 16]);
    assert_eq!(typing.loop_mode, LoopMode::Loop);
    assert_eq!(typing.anchor, walk.anchor);
    assert_eq!(motion.state_clips.len(), 2);
    for state in ["coding", "working"] {
        assert_eq!(motion.state_clips[state], "typing");
    }
    let fidget = motion
        .clips
        .get("fidget")
        .expect("Rose must ship the seated fidget");
    assert_eq!(fidget.sheet, "assets/clips/fidget.webp");
    assert_eq!((fidget.columns, fidget.frames), (4, 16));
    assert_eq!(fidget.durations_ms, vec![60; 16]);
    assert_eq!(fidget.loop_mode, LoopMode::Loop);
    let lion = &motion.clips["lion-dance"];
    assert_eq!(lion.sheet, "assets/clips/lion-dance.webp");
    assert_eq!(lion.columns, 8);
    assert_eq!(lion.frames, 64);
    assert_eq!(lion.durations_ms, vec![83; 64]);
    assert_eq!(lion.loop_mode, LoopMode::Once);
    assert!((4500..=5500).contains(&lion.durations_ms.iter().sum::<u32>()));
}
