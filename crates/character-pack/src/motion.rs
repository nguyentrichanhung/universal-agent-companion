use crate::manifest::safe_asset;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use u2ac_event_protocol::presentation::PresentationState;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Motion {
    pub rig: Option<Rig>,
    pub clips: BTreeMap<String, Clip>,
    pub idle_rig: bool,
    pub walk: Option<String>,
    pub walk_transition: Option<String>,
    pub fidget: Option<String>,
    pub state_clips: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rig {
    pub layers: Vec<RigLayer>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RigLayer {
    pub id: String,
    pub asset: String,
    pub parent: Option<String>,
    pub z: i32,
    pub pivot: [f64; 2],
    pub role: LayerRole,
    #[serde(default)]
    pub variants: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerRole {
    Body,
    Head,
    Eyes,
    Tail,
    Arm,
    Other,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub sheet: String,
    pub columns: u32,
    pub frames: u32,
    pub durations_ms: Vec<u32>,
    pub loop_mode: LoopMode,
    pub anchor: [f64; 2],
    #[serde(default)]
    pub locks: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LoopMode {
    Loop,
    Once,
}

pub fn motion_assets(m: &Motion) -> impl Iterator<Item = (String, &String)> {
    m.rig
        .iter()
        .flat_map(|rig| &rig.layers)
        .flat_map(|layer| {
            std::iter::once((format!("motion.rig.{}", layer.id), &layer.asset)).chain(
                layer.variants.iter().map(|(variant, asset)| {
                    (format!("motion.rig.{}.variants.{variant}", layer.id), asset)
                }),
            )
        })
        .chain(
            m.clips
                .iter()
                .map(|(id, clip)| (format!("motion.clips.{id}"), &clip.sheet)),
        )
}

fn unit_point(point: [f64; 2]) -> bool {
    point.into_iter().all(|value| (0.0..=1.0).contains(&value))
}

pub fn validate_motion(m: &Motion) -> Result<(), String> {
    let mut parents = BTreeMap::new();
    if let Some(rig) = &m.rig {
        for layer in &rig.layers {
            let id = layer.id.as_str();
            if parents.insert(id, layer.parent.as_deref()).is_some() {
                return Err(format!("motion.rig.{id}: ID lớp bị trùng"));
            }
            if !unit_point(layer.pivot) {
                return Err(format!("motion.rig.{id}.pivot phải nằm trong [0,1]"));
            }
            if layer.role == LayerRole::Eyes {
                for variant in ["open", "half", "closed"] {
                    if !layer.variants.contains_key(variant) {
                        return Err(format!("motion.rig.{id}.variants thiếu {variant}"));
                    }
                }
            } else if !layer.variants.is_empty() {
                return Err(format!("motion.rig.{id}.variants chỉ dùng cho lớp eyes"));
            }
        }
        let mut pending: BTreeSet<_> = parents.keys().copied().collect();
        for &start in parents.keys() {
            let mut chain = BTreeSet::new();
            let mut current = Some(start);
            while let Some(id) = current {
                if !chain.insert(id) {
                    return Err(format!("motion.rig.{id}.parent: vòng lặp"));
                }
                let parent = parents
                    .get(id)
                    .ok_or_else(|| format!("motion.rig.{start}.parent: lớp {id} không tồn tại"))?;
                if !pending.remove(id) {
                    break;
                }
                current = *parent;
            }
        }
    }
    for (id, clip) in &m.clips {
        let field = format!("motion.clips.{id}");
        if !(1..=64).contains(&clip.frames)
            || u64::from(clip.frames) > u64::from(clip.columns).pow(2)
        {
            return Err(format!("{field}.frames: số khung không hợp lệ"));
        }
        if clip.durations_ms.len() != clip.frames as usize || clip.durations_ms.contains(&0) {
            return Err(format!(
                "{field}.durations_ms: mỗi khung cần thời lượng dương"
            ));
        }
        if !unit_point(clip.anchor) {
            return Err(format!("{field}.anchor phải nằm trong [0,1]"));
        }
        for id in &clip.locks {
            if !parents.contains_key(id.as_str()) {
                return Err(format!("{field}.locks: lớp {id} không tồn tại"));
            }
        }
    }
    if m.walk.as_ref().is_some_and(|id| !m.clips.contains_key(id)) {
        return Err("motion.walk: clip không tồn tại".into());
    }
    if m.walk_transition.as_ref().is_some_and(|id| {
        !m.clips.get(id).is_some_and(|clip| {
            clip.loop_mode == LoopMode::Once
                && clip
                    .durations_ms
                    .iter()
                    .map(|&ms| u64::from(ms))
                    .sum::<u64>()
                    < 2500
        })
    }) {
        return Err("motion.walk_transition: cần clip một lần ngắn hơn 2500 ms".into());
    }
    if m.fidget
        .as_ref()
        .is_some_and(|id| !m.clips.contains_key(id))
    {
        return Err("motion.fidget: clip không tồn tại".into());
    }
    for (state, id) in &m.state_clips {
        if !PresentationState::ALL.iter().any(|s| s.as_str() == state) {
            return Err(format!(
                "motion.state_clips.{state}: trạng thái không hợp lệ"
            ));
        }
        if !m.clips.contains_key(id) {
            return Err(format!("motion.state_clips.{state}: clip không tồn tại"));
        }
    }
    for (label, asset) in motion_assets(m) {
        if !safe_asset(asset) {
            return Err(format!(
                "{label}: đường dẫn không an toàn hoặc sai định dạng"
            ));
        }
    }
    Ok(())
}
