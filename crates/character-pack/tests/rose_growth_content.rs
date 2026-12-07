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
    let wire = serde_json::to_value(&manifest).unwrap();
    assert_eq!(
        wire["interactions"]["games"]["memory_faces"],
        serde_json::json!([
            "daily-coffee",
            "daily-eat",
            "daily-stretch",
            "daily-pajama",
            "daily-shower",
            "daily-cooking",
            "daily-fishing",
            "daily-gaming",
            "daily-painting",
            "daily-picnic",
            "cool-shades",
            "meme-smug",
            "meme-music",
            "meme-kyun",
            "meme-heart",
            "wink"
        ])
    );
    assert_eq!(
        wire["interactions"]["bond"],
        serde_json::json!({"3":{"idle":["daily-painting","daily-picnic"]},"5":{"title":"Người giữ hoa hồng"},"7":{"egg":"meme-heart"}})
    );
    assert_eq!(
        wire["interactions"]["growth_poses"],
        serde_json::json!({"levelup":"levelup","achievement":"achievement","hungry":"daily-eat","game_win":"game-win","game_lose":"game-lose"})
    );
    for id in ["feed", "poke", "praise"] {
        let item = wire["interactions"]["menu"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == id)
            .unwrap();
        assert_eq!(item["growth"], id);
    }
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

// These reviewed lines describe the player's solo grade, not a match against Rose.
// Changes require another perspective/content review, not just a keyword check.
#[test]
fn reviewed_solo_game_outcome_copy() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../characters/rose-chibi/dialogue.vi.json");
    let dialogue: Dialogue = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let reviewed = [
        (
            "game.win",
            [
                "{Goi} thắng rồi nè! Em xin vỗ tay một cái thật giòn.",
                "Ván này {goi} chơi giỏi quá, em suýt quên cả chớp mắt.",
                "Có một chiến thắng nhỏ! Em cất niềm vui vào góc bàn nhé.",
                "{Goi} đạt kết quả thắng rồi, em đánh dấu vào trang vui nha.",
                "Điểm của {goi} đẹp quá! Cây bút bên cạnh cũng suýt nhảy theo.",
                "Thắng rồi nè, em giơ chiếc cốc lên mừng {goi} nhé.",
            ],
        ),
        (
            "game.draw",
            [
                "Ván này được mức hòa rồi, {goi} nghỉ tay một chút nha.",
                "Kết quả hòa nè, em đặt dấu chấm nhỏ lên trang sổ nhé.",
                "{Goi} vừa xong một ván hòa, em kê lại cái ghế cho dễ ngồi.",
                "Mức hòa rồi nè, {goi} muốn chơi tiếp lúc nào cũng được.",
                "Ván này dừng ở mức hòa, em cất bút sang bên cho rộng bàn.",
                "Em ghi kết quả hòa vào sổ nhé, nét chữ lần này ngay ngắn ghê.",
            ],
        ),
        (
            "game.lose",
            [
                "Ván này {goi} chưa thắng, nghỉ một chút rồi chơi tiếp cũng được nha.",
                "Chưa đạt lần này thôi, em vẫn ngồi đây cùng {goi} nè.",
                "Kết quả chưa như ý rồi, em rót cho {goi} một cốc nước nhé.",
                "Lần này chưa thắng, {goi} cứ thong thả nha. Em dọn bàn một chút.",
                "Em ghi nhớ ván này bằng một nét bút nhỏ, lần sau lại thử nhé.",
                "Chưa được ván này cũng không sao, em chừa chỗ cho {goi} nghỉ tay.",
            ],
        ),
    ];
    for (key, expected) in reviewed {
        let actual: Vec<_> = dialogue.lines[key]
            .iter()
            .map(|line| line.text.as_str())
            .collect();
        assert_eq!(
            actual, expected,
            "{key}: review changes for solo-player outcome perspective"
        );
    }
}
