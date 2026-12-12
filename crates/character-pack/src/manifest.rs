use crate::motion::{motion_assets, validate_motion, Motion};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Component, Path};
use u2ac_event_protocol::{
    event::{Keyword, ToolKind},
    presentation::PresentationState,
};

pub(crate) fn present_option<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

#[derive(Debug, Deserialize, Serialize)]
pub struct PackManifest {
    pub schema_version: String,
    pub id: String,
    pub name: String,
    #[serde(
        default,
        deserialize_with = "present_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub display_name: Option<String>,
    pub version: String,
    pub canvas: Canvas,
    pub anchor: Anchor,
    pub states: BTreeMap<String, StateEntry>,
    pub fallback_state: String,
    #[serde(default)]
    pub parents: BTreeMap<String, String>,
    #[serde(default)]
    pub poses: BTreeMap<String, PoseEntry>,
    #[serde(default)]
    pub interactions: Interactions,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dialogue: Option<crate::dialogue::DialogueRef>,
    #[serde(
        default,
        deserialize_with = "present_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub motion: Option<Motion>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PoseEntry {
    pub asset: String,
    pub animation: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Zone {
    pub id: String,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub poses: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MenuItem {
    pub id: String,
    pub label: String,
    pub poses: Vec<String>,
    pub effect: Option<String>,
    #[serde(
        default,
        deserialize_with = "present_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub clip: Option<String>,
    #[serde(
        default,
        deserialize_with = "present_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub growth: Option<MenuGrowth>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MenuGrowth {
    Feed,
    Poke,
    Praise,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bond {
    #[serde(
        rename = "3",
        deserialize_with = "present_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub lv3: Option<BondIdle>,
    #[serde(
        rename = "5",
        deserialize_with = "present_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub lv5: Option<BondTitle>,
    #[serde(
        rename = "7",
        deserialize_with = "present_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub lv7: Option<BondEgg>,
}
impl Bond {
    fn is_empty(&self) -> bool {
        self.lv3.is_none() && self.lv5.is_none() && self.lv7.is_none()
    }
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BondIdle {
    pub idle: Vec<String>,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BondTitle {
    pub title: String,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BondEgg {
    pub egg: String,
}
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct GrowthPoses {
    #[serde(
        deserialize_with = "present_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub levelup: Option<String>,
    #[serde(
        deserialize_with = "present_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub achievement: Option<String>,
    #[serde(
        deserialize_with = "present_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub hungry: Option<String>,
    #[serde(
        deserialize_with = "present_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub game_win: Option<String>,
    #[serde(
        deserialize_with = "present_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub game_lose: Option<String>,
}
impl GrowthPoses {
    fn is_empty(&self) -> bool {
        self.levelup.is_none()
            && self.achievement.is_none()
            && self.hungry.is_none()
            && self.game_win.is_none()
            && self.game_lose.is_none()
    }
}
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Games {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub memory_faces: Vec<String>,
}
impl Games {
    fn is_empty(&self) -> bool {
        self.memory_faces.is_empty()
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DockPose {
    pub pose: String,
    pub inset: f64,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Dock {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<DockPose>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right: Option<DockPose>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bottom: Option<DockPose>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct IdleEntry {
    pub pose: String,
    #[serde(default)]
    pub months: Vec<u8>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CalendarEntry {
    pub date: String,
    pub poses: Vec<String>,
}

/// Optional pack-declared interaction rules; every field defaults to empty.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Interactions {
    #[serde(skip_serializing_if = "Bond::is_empty")]
    pub bond: Bond,
    #[serde(skip_serializing_if = "GrowthPoses::is_empty")]
    pub growth_poses: GrowthPoses,
    #[serde(skip_serializing_if = "Games::is_empty")]
    pub games: Games,
    pub dock: Dock,
    pub zones: Vec<Zone>,
    pub busy_click: Vec<String>,
    pub burst: Vec<String>,
    pub drag: Option<String>,
    pub menu: Vec<MenuItem>,
    pub idle: Vec<IdleEntry>,
    pub night: Vec<String>,
    pub calendar: Vec<CalendarEntry>,
    pub variants: BTreeMap<String, Vec<String>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub keyword_poses: BTreeMap<Keyword, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub tool_kind_poses: BTreeMap<ToolKind, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub weather_poses: BTreeMap<String, Vec<String>>,
}

const ANIMATIONS: [&str; 5] = [
    "none",
    "breathe-soft",
    "sway-soft",
    "hop-soft",
    "react-soft",
];
pub(crate) const WEATHER_KINDS: &[&str] = &[
    "sunny", "cloudy", "rain", "snow", "thunder", "fog", "hot", "cold", "wind",
];
const MAX_POSES: usize = 128;
const MAX_ZONES: usize = 16;
const MAX_LIST: usize = 64;
const MAX_MENU: usize = 6;
const MAX_LABEL: usize = 24;

fn valid_date(date: &str) -> bool {
    let parts: Vec<&str> = date.split('-').collect();
    let (year, month, day) = match parts.as_slice() {
        [m, d] => (None, *m, *d),
        [y, m, d] if y.len() == 4 && y.bytes().all(|b| b.is_ascii_digit()) => (Some(*y), *m, *d),
        _ => return false,
    };
    let num = |s: &str| {
        (s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<u32>().unwrap())
    };
    let (Some(month), Some(day)) = (num(month), num(day)) else {
        return false;
    };
    let leap = year.is_none_or(|y| {
        let y: u32 = y.parse().unwrap_or(1);
        y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400))
    });
    let days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    (1..=12).contains(&month) && day >= 1 && day <= days[month as usize - 1]
}

fn valid_growth_text(s: &str) -> bool {
    (1..=24).contains(&s.chars().count())
        && !s.chars().any(|c| {
            c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}

fn check_interactions(m: &PackManifest) -> Result<(), String> {
    if m.poses.len() > MAX_POSES {
        return Err(format!("poses: tối đa {MAX_POSES} tư thế"));
    }
    for (id, pose) in &m.poses {
        if !safe_asset(&pose.asset) {
            return Err(format!(
                "poses.{id}.asset: đường dẫn không an toàn hoặc sai định dạng"
            ));
        }
        if !ANIMATIONS.contains(&pose.animation.as_str()) {
            return Err(format!("poses.{id}.animation: hiệu ứng không hợp lệ"));
        }
    }
    let i = &m.interactions;
    let list = |field: &str, ids: &[String]| -> Result<(), String> {
        if ids.len() > MAX_LIST {
            return Err(format!("interactions.{field}: tối đa {MAX_LIST} mục"));
        }
        match ids.iter().find(|id| !m.poses.contains_key(*id)) {
            Some(id) => Err(format!(
                "interactions.{field}: tư thế {id} không có trong poses"
            )),
            None => Ok(()),
        }
    };
    if m.display_name
        .as_deref()
        .is_some_and(|s| !valid_growth_text(s))
    {
        return Err("display_name: phải có 1–24 ký tự an toàn".into());
    }
    if let Some(bond) = &i.bond.lv3 {
        list("bond.3.idle", &bond.idle)?;
    }
    if let Some(bond) = &i.bond.lv5 {
        if !valid_growth_text(&bond.title) {
            return Err("interactions.bond.5.title: phải có 1–24 ký tự an toàn".into());
        }
    }
    if let Some(bond) = &i.bond.lv7 {
        list("bond.7.egg", std::slice::from_ref(&bond.egg))?;
    }
    for (name, pose) in [
        ("levelup", &i.growth_poses.levelup),
        ("achievement", &i.growth_poses.achievement),
        ("hungry", &i.growth_poses.hungry),
        ("game_win", &i.growth_poses.game_win),
        ("game_lose", &i.growth_poses.game_lose),
    ] {
        list(&format!("growth_poses.{name}"), pose.as_slice())?;
    }
    let faces = &i.games.memory_faces;
    if faces.len() > 16
        || faces.iter().collect::<std::collections::HashSet<_>>().len() != faces.len()
    {
        return Err("interactions.games.memory_faces: tối đa 16 tư thế khác nhau".into());
    }
    list("games.memory_faces", faces)?;
    for (side, dock) in [
        ("left", &i.dock.left),
        ("right", &i.dock.right),
        ("bottom", &i.dock.bottom),
    ] {
        if let Some(dock) = dock {
            list(&format!("dock.{side}"), std::slice::from_ref(&dock.pose))?;
            if !(0.0..0.5).contains(&dock.inset) {
                return Err(format!(
                    "interactions.dock.{side}.inset: phải từ 0 đến dưới 0.5"
                ));
            }
        }
    }
    if i.zones.len() > MAX_ZONES {
        return Err(format!("interactions.zones: tối đa {MAX_ZONES} vùng"));
    }
    for z in &i.zones {
        let unit = |v: f64| (0.0..=1.0).contains(&v);
        if !(unit(z.x0) && unit(z.x1) && unit(z.y0) && unit(z.y1) && z.x0 < z.x1 && z.y0 < z.y1) {
            return Err(format!(
                "interactions.zones.{}: toạ độ phải trong 0..1 và x0 < x1, y0 < y1",
                z.id
            ));
        }
        list(&format!("zones.{}", z.id), &z.poses)?;
    }
    list("busy_click", &i.busy_click)?;
    list("burst", &i.burst)?;
    list("drag", i.drag.as_slice())?;
    if i.menu.len() > MAX_MENU {
        return Err(format!("interactions.menu: tối đa {MAX_MENU} mục"));
    }
    for item in &i.menu {
        let len = item.label.chars().count();
        if len == 0 || len > MAX_LABEL {
            return Err(format!(
                "interactions.menu.{}: nhãn phải có 1–{MAX_LABEL} ký tự",
                item.id
            ));
        }
        list(&format!("menu.{}", item.id), &item.poses)?;
        if m.schema_version == "1.1" && item.poses.is_empty() && item.clip.is_none() {
            return Err(format!(
                "interactions.menu.{}: cần tư thế hoặc clip",
                item.id
            ));
        }
        if let Some(clip) = &item.clip {
            if m.schema_version != "1.1"
                || !m
                    .motion
                    .as_ref()
                    .is_some_and(|motion| motion.clips.contains_key(clip))
            {
                return Err(format!(
                    "interactions.menu.{}.clip: clip không tồn tại hoặc schema không hợp lệ",
                    item.id
                ));
            }
        }
        if item
            .effect
            .as_deref()
            .is_some_and(|effect| !["hearts", "anger", "sparkle"].contains(&effect))
        {
            return Err(format!(
                "interactions.menu.{}.effect: hiệu ứng không hợp lệ",
                item.id
            ));
        }
    }
    if i.idle.len() > MAX_LIST || i.calendar.len() > MAX_LIST {
        return Err(format!("interactions.idle/calendar: tối đa {MAX_LIST} mục"));
    }
    for entry in &i.idle {
        list("idle", std::slice::from_ref(&entry.pose))?;
        if entry.months.len() > 12 || entry.months.iter().any(|m| !(1..=12).contains(m)) {
            return Err(format!(
                "interactions.idle.{}: tháng phải từ 1 đến 12",
                entry.pose
            ));
        }
    }
    list("night", &i.night)?;
    for entry in &i.calendar {
        if !valid_date(&entry.date) {
            return Err(format!(
                "interactions.calendar: ngày {} không hợp lệ (MM-DD hoặc YYYY-MM-DD)",
                entry.date
            ));
        }
        list("calendar", &entry.poses)?;
    }
    for pose in i.keyword_poses.values() {
        list("keyword_poses", std::slice::from_ref(pose))?;
    }
    for pose in i.tool_kind_poses.values() {
        list("tool_kind_poses", std::slice::from_ref(pose))?;
    }
    for (kind, ids) in &i.weather_poses {
        if !WEATHER_KINDS.contains(&kind.as_str()) {
            return Err("interactions.weather_poses: loại thời tiết không hợp lệ".into());
        }
        list(&format!("weather_poses.{kind}"), ids)?;
    }
    for (state, ids) in &i.variants {
        let allowed = PresentationState::ALL.iter().any(|s| s.as_str() == state)
            && !["waiting", "error", "disconnected"].contains(&state.as_str());
        if !allowed {
            return Err(format!(
                "interactions.variants.{state}: trạng thái không hợp lệ hoặc không được có biến thể"
            ));
        }
        list(&format!("variants.{state}"), ids)?;
    }
    Ok(())
}

/// Every image path referenced by the pack, paired with a diagnostic label.
pub fn all_assets(m: &PackManifest) -> impl Iterator<Item = (String, &String)> {
    m.states
        .iter()
        .map(|(k, e)| (k.clone(), &e.asset))
        .chain(m.poses.iter().map(|(k, p)| (k.clone(), &p.asset)))
        .chain(m.motion.iter().flat_map(motion_assets))
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Anchor {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct StateEntry {
    pub asset: String,
    pub animation: String,
    pub duration_ms: Option<u32>,
}

pub(crate) fn safe_asset(asset: &str) -> bool {
    !asset.starts_with('/')
        && !asset.contains("..")
        && !asset.contains([':', '\\'])
        && (asset.ends_with(".webp") || asset.ends_with(".png"))
        && asset
            .rsplit_once('.')
            .is_some_and(|(name, _)| !name.is_empty())
}

pub fn load_manifest(json: &str) -> Result<PackManifest, String> {
    let mut deserializer = serde_json::Deserializer::from_str(json);
    let m: PackManifest = serde_path_to_error::deserialize(&mut deserializer).map_err(|e| {
        let inner = e.inner();
        if inner.is_syntax() || inner.is_eof() {
            return format!(
                "JSON sai cú pháp tại dòng {}, cột {}",
                inner.line(),
                inner.column()
            );
        }
        let text = inner.to_string();
        if let Some(field) = text
            .strip_prefix("missing field `")
            .and_then(|s| s.split('`').next())
        {
            format!("{}: thiếu trường {field}", e.path())
        } else if let Some(field) = text
            .strip_prefix("duplicate field `")
            .and_then(|s| s.split('`').next())
        {
            format!("{}: trường {field} bị trùng", e.path())
        } else {
            format!("{}: cấu trúc hoặc kiểu dữ liệu không hợp lệ", e.path())
        }
    })?;
    deserializer.end().map_err(|e| {
        format!(
            "JSON có dữ liệu thừa hoặc sai cú pháp tại dòng {}, cột {}",
            e.line(),
            e.column()
        )
    })?;
    if !matches!(m.schema_version.as_str(), "1.0" | "1.1") {
        return Err("schema_version phải là 1.0 hoặc 1.1".into());
    }
    if let Some(motion) = &m.motion {
        if m.schema_version != "1.1" {
            return Err("motion chỉ dùng với schema_version 1.1".into());
        }
        validate_motion(motion)?;
    }
    if m.fallback_state != "idle" {
        return Err("fallback_state phải là idle".into());
    }
    if !m.states.contains_key("idle") {
        return Err("states thiếu idle".into());
    }
    if m.canvas.width == 0 || m.canvas.width != m.canvas.height {
        return Err("canvas phải có kích thước dương và vuông".into());
    }
    for (state, entry) in &m.states {
        if !safe_asset(&entry.asset) {
            return Err(format!(
                "states.{state}.asset: đường dẫn không an toàn hoặc sai định dạng"
            ));
        }
        if !ANIMATIONS.contains(&entry.animation.as_str()) {
            return Err(format!("states.{state}.animation: hiệu ứng không hợp lệ"));
        }
    }
    for state in m
        .states
        .keys()
        .chain(m.parents.keys())
        .chain(m.parents.values())
    {
        if !PresentationState::ALL.iter().any(|s| s.as_str() == state) {
            return Err(format!(
                "states hoặc parents: trạng thái {state} không hợp lệ"
            ));
        }
    }
    for state in PresentationState::ALL {
        let mut seen = std::collections::HashSet::new();
        let mut current = state;
        loop {
            if !seen.insert(current.as_str()) {
                return Err(format!(
                    "parents: vòng lặp tại trạng thái {}",
                    current.as_str()
                ));
            }
            if current == PresentationState::Idle {
                break;
            }
            current = if let Some(parent) = m.parents.get(current.as_str()) {
                *PresentationState::ALL
                    .iter()
                    .find(|s| s.as_str() == parent)
                    .unwrap()
            } else {
                crate::default_parent(current).unwrap()
            };
        }
    }
    if m.parents.contains_key("idle") {
        return Err("parents.idle không được có trạng thái cha".into());
    }
    check_interactions(&m)?;
    if m.dialogue
        .as_ref()
        .is_some_and(|reference| !crate::dialogue::reference_ok(reference))
    {
        return Err("dialogue: đường dẫn hoặc ngôn ngữ không hợp lệ".into());
    }
    Ok(m)
}

pub fn asset_for(m: &PackManifest, state: PresentationState) -> &StateEntry {
    let key = serde_json::to_value(state).expect("presentation state serializes");
    m.states
        .get(key.as_str().expect("presentation state is a string"))
        .unwrap_or(&m.states[&m.fallback_state])
}

pub fn check_assets(m: &PackManifest, pack_dir: &Path) -> Vec<String> {
    let pack_dir = match crate::validate::pack_root(pack_dir) {
        Ok(dir) => dir,
        Err(err) => return vec![err.to_string()],
    };
    let mut errors = Vec::new();
    for (state, asset) in all_assets(m) {
        if !safe_asset(asset) {
            errors.push(format!("{state}: unsafe asset path"));
            continue;
        }
        let mut path = pack_dir.clone();
        let mut valid = true;
        for component in Path::new(asset).components() {
            if let Component::Normal(part) = component {
                path.push(part);
                match std::fs::symlink_metadata(&path) {
                    Ok(meta) if !meta.file_type().is_symlink() => {}
                    _ => {
                        valid = false;
                        break;
                    }
                }
            }
        }
        if !valid
            || !std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= 4 * 1024 * 1024)
        {
            errors.push(format!(
                "{state}: missing, symlinked, non-file or oversized asset"
            ));
        }
    }
    errors
}
