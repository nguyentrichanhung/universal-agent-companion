use crate::{
    install::Source,
    manifest::{present_option, PackManifest, WEATHER_KINDS},
};
use serde::{de::value::StrDeserializer, Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
};
use u2ac_event_protocol::event::{label_char_ok, Keyword, ToolKind, Topic};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueRef {
    pub file: String,
    pub lang: String,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Dialogue {
    pub schema_version: String,
    pub address: DialogueAddress,
    pub lines: BTreeMap<String, Vec<DialogueLine>>,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueAddress {
    pub default: String,
    pub choices: Vec<String>,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueLine {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pose: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<DialogueWhen>,
    #[serde(
        default,
        deserialize_with = "present_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub audio: Option<DialogueAudio>,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueAudio {
    pub anh: String,
    #[serde(rename = "chị")]
    pub chi: String,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueWhen {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub night: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mood: Option<MoodTier>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bond_min: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub satiety_below: Option<u8>,
    #[serde(
        default,
        deserialize_with = "present_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub topic: Option<Topic>,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MoodTier {
    Low,
    Mid,
    High,
}

pub(crate) const MAX_DIALOGUE_BYTES: u64 = 512 * 1024;

pub(crate) fn load(source: &Source, file: &Path) -> Result<Dialogue, String> {
    let input = source
        .open_file(file)
        .map_err(|_| "không mở được thoại an toàn")?;
    let mut bytes = Vec::new();
    input
        .take(MAX_DIALOGUE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "không đọc được thoại")?;
    if bytes.len() as u64 > MAX_DIALOGUE_BYTES {
        return Err("thoại vượt quá 512 KiB".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "JSON thoại không hợp lệ".into())
}

pub(crate) fn reference_ok(reference: &DialogueRef) -> bool {
    let file = &reference.file;
    !file.contains([':', '\\'])
        && file.ends_with(".json")
        && file != "manifest.json"
        && file
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.') && !part.contains(".."))
        && !reference.lang.is_empty()
        && reference
            .lang
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn char_ok(c: char) -> bool {
    label_char_ok(c) && !matches!(c, '\u{061c}' | '\u{2028}' | '\u{2029}')
}
pub fn dialogue_text_ok(text: &str) -> bool {
    !text.trim().is_empty() && text.chars().count() <= 140 && text.chars().all(char_ok)
}
pub fn render_dialogue_text(text: &str, address: &str) -> String {
    let upper: String = address
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    let rest = address
        .chars()
        .next()
        .map_or("", |c| &address[c.len_utf8()..]);
    let uppercase = upper + rest;
    let mut rendered = String::new();
    let mut remaining = text;
    while let Some(index) = remaining.find('{') {
        rendered.push_str(&remaining[..index]);
        remaining = &remaining[index..];
        if let Some(rest) = remaining.strip_prefix("{Goi}") {
            rendered.push_str(&uppercase);
            remaining = rest;
        } else if let Some(rest) = remaining
            .strip_prefix("{goi}")
            .or_else(|| remaining.strip_prefix("{ten}"))
        {
            rendered.push_str(address);
            remaining = rest;
        } else {
            rendered.push('{');
            remaining = &remaining[1..];
        }
    }
    rendered.push_str(remaining);
    rendered
}
pub fn dialogue_duration_ms(text: &str) -> u64 {
    (2500 + 60 * text.chars().count() as u64).clamp(3000, 8000)
}
fn placeholders_ok(mut text: &str) -> bool {
    while let Some(pos) = text.find(['{', '}']) {
        text = &text[pos..];
        if let Some(rest) = text
            .strip_prefix("{goi}")
            .or_else(|| text.strip_prefix("{Goi}"))
            .or_else(|| text.strip_prefix("{ten}"))
        {
            text = rest;
        } else {
            return false;
        }
    }
    true
}
fn known_key(key: &str, m: &PackManifest) -> bool {
    const KEYS: &[&str] = &[
        "invite.game",
        "greet.morning",
        "greet.forenoon",
        "greet.noon",
        "greet.afternoon",
        "greet.evening",
        "greet.comeback",
        "idle.chat",
        "idle.night",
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
        "click.busy",
        "click.burst",
        "drag.start",
        "drag.drop",
        "dock.enter",
        "work.start",
        "work.thinking",
        "work.success",
        "work.failure",
        "work.long",
        "work.multi",
        "care.late-night",
        "care.stuck",
        "care.sit",
        "work.tool.read",
        "work.tool.code_edit",
        "work.tool.search",
        "work.tool.shell",
        "work.tool.test",
        "work.tool.mcp",
        "work.tool.subagent",
        "work.tool.other",
    ];
    KEYS.contains(&key)
        || key.strip_prefix("keyword.").is_some_and(|id| {
            Keyword::deserialize(StrDeserializer::<serde::de::value::Error>::new(id)).is_ok()
        })
        || key.strip_prefix("work.kind.").is_some_and(|id| {
            ToolKind::deserialize(StrDeserializer::<serde::de::value::Error>::new(id)).is_ok()
        })
        || key
            .strip_prefix("weather.")
            .is_some_and(|kind| WEATHER_KINDS.contains(&kind))
        || key
            .strip_prefix("click.")
            .is_some_and(|id| m.interactions.zones.iter().any(|z| z.id == id))
        || key
            .strip_prefix("menu.")
            .is_some_and(|id| m.interactions.menu.iter().any(|x| x.id == id))
        || key.strip_prefix("festival.").is_some_and(|id| {
            m.interactions
                .calendar
                .iter()
                .any(|x| x.poses.iter().any(|p| p == id))
        })
}
pub(crate) fn validate(dialogue: &Dialogue, m: &PackManifest) -> Result<Vec<String>, String> {
    if dialogue.schema_version != "1.0" {
        return Err("schema_version phải là 1.0".into());
    }
    let valid_address =
        |s: &str| !s.trim().is_empty() && s.chars().count() <= 48 && s.chars().all(char_ok);
    let choices: BTreeSet<_> = dialogue.address.choices.iter().collect();
    if !valid_address(&dialogue.address.default)
        || choices.len() != dialogue.address.choices.len()
        || !choices.contains(&dialogue.address.default)
        || !choices.iter().all(|s| valid_address(s))
    {
        return Err("address không hợp lệ".into());
    }
    let mut count = 0usize;
    let mut warnings = Vec::new();
    for (key, lines) in &dialogue.lines {
        if !known_key(key, m) {
            let escaped: String = key
                .chars()
                .take(80)
                .flat_map(char::escape_default)
                .collect();
            warnings.push(format!("Khóa thoại không nhận biết: {escaped}"));
        }
        count = count.saturating_add(lines.len());
        if count > 2000 {
            return Err("quá 2000 câu thoại".into());
        }
        for line in lines {
            if !dialogue_text_ok(&line.text)
                || !placeholders_ok(&line.text)
                || line.when.as_ref().is_some_and(|when| {
                    (when.night.is_none()
                        && when.mood.is_none()
                        && when.bond_min.is_none()
                        && when.satiety_below.is_none()
                        && when.topic.is_none())
                        || when
                            .bond_min
                            .is_some_and(|level| !(1..=21).contains(&level))
                        || when.satiety_below.is_some_and(|satiety| satiety > 100)
                })
                || line.pose.as_ref().is_some_and(|p| !m.poses.contains_key(p))
                || !choices
                    .iter()
                    .all(|c| dialogue_text_ok(&render_dialogue_text(&line.text, c)))
            {
                return Err("câu thoại không hợp lệ".into());
            }
        }
    }
    Ok(warnings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::load_manifest;

    #[test]
    fn invite_game_is_a_known_dialogue_key() {
        let manifest =
            load_manifest(include_str!("../../../characters/rose-chibi/manifest.json")).unwrap();
        assert!(known_key("invite.game", &manifest));
    }

    #[test]
    fn rose_has_six_valid_invites() {
        let manifest =
            load_manifest(include_str!("../../../characters/rose-chibi/manifest.json")).unwrap();
        let mut dialogue: Dialogue = serde_json::from_str(include_str!(
            "../../../characters/rose-chibi/dialogue.vi.json"
        ))
        .unwrap();
        dialogue.lines.retain(|key, _| key == "invite.game");
        assert_eq!(dialogue.lines.get("invite.game").map(Vec::len), Some(6));
        assert!(validate(&dialogue, &manifest).unwrap().is_empty());
    }
}
