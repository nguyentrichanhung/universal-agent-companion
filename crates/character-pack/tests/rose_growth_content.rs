use std::{collections::HashSet, fs, path::PathBuf};
use u2ac_character_pack::{
    dialogue::{dialogue_text_ok, Dialogue},
    manifest::load_manifest,
};

#[test]
fn rose_growth_content() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifest = load_manifest(
        &fs::read_to_string(root.join("schemas/examples/rose-chibi.manifest.v1.json")).unwrap(),
    )
    .unwrap();
    let dialogue: Dialogue = serde_json::from_slice(
        &fs::read(root.join("characters/rose-chibi/dialogue.vi.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(manifest.display_name.as_deref(), Some("Rose"));
    assert_eq!(manifest.interactions.games.memory_faces.len(), 16);
    let keys = [
        "growth.levelup",
        "growth.achievement",
        "growth.signin",
        "growth.quest",
        "growth.hungry",
        "growth.egg",
        "game.win",
        "game.draw",
        "game.lose",
        "game.start",
    ];
    let mut texts = HashSet::new();
    for key in keys {
        let lines = &dialogue.lines[key];
        assert_eq!(lines.len(), 6, "{key}");
        assert!(
            lines.iter().any(|line| line.when.is_none()),
            "fallback {key}"
        );
        for line in lines {
            assert!(dialogue_text_ok(&line.text));
            assert!(!line.text.to_lowercase().contains("đuôi"));
            assert!(line
                .pose
                .as_ref()
                .is_none_or(|pose| manifest.poses.contains_key(pose)));
            assert!(texts.insert(
                line.text
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase()
            ));
        }
    }
    assert_eq!(texts.len(), 60);
    for key in ["idle.chat", "click.head"] {
        assert!(dialogue.lines[key]
            .iter()
            .any(|line| line.when.as_ref().is_some_and(|w| matches!(
                w.mood,
                Some(u2ac_character_pack::dialogue::MoodTier::Low)
            )) && line
                .pose
                .as_ref()
                .is_some_and(|p| manifest.poses.contains_key(p))));
        assert!(dialogue.lines[key].iter().any(|line| line.when.is_none()));
    }
}
