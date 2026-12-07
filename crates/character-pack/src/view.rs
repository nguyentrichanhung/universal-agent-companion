use crate::{
    manifest::{Anchor, Canvas, Interactions},
    ValidPack,
};
use serde::Serialize;
use std::{collections::BTreeMap, path::Path};
use u2ac_event_protocol::presentation::PresentationState as S;

pub fn default_parent(s: S) -> Option<S> {
    match s {
        S::Idle => None,
        S::Coding | S::Reading | S::Searching | S::Terminal | S::Testing | S::MultiAgent => {
            Some(S::Working)
        }
        S::Working | S::Planning => Some(S::Processing),
        _ => Some(S::Idle),
    }
}
#[derive(Debug, Clone, Serialize)]
pub struct ResolvedState {
    pub asset_url: String,
    pub animation: String,
    pub duration_ms: Option<u32>,
    pub from_state: S,
}
#[derive(Debug, Clone, Serialize)]
pub struct PackView {
    pub schema_version: String,
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    pub version: String,
    pub canvas: Canvas,
    pub anchor: Anchor,
    pub states: BTreeMap<S, ResolvedState>,
    pub poses: BTreeMap<String, ResolvedPose>,
    pub interactions: Interactions,
    pub warnings: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dialogue: Option<crate::dialogue::Dialogue>,
}
#[derive(Debug, Clone, Serialize)]
pub struct ResolvedPose {
    pub asset_url: String,
    pub animation: String,
}
pub fn pack_view(p: &ValidPack, url_for: impl Fn(&Path) -> String) -> PackView {
    let m = &p.manifest;
    let states = S::ALL
        .into_iter()
        .map(|state| {
            let mut s = state;
            while !m.states.contains_key(s.as_str()) {
                s = m
                    .parents
                    .get(s.as_str())
                    .map(|x| *S::ALL.iter().find(|s| s.as_str() == x).unwrap())
                    .or_else(|| default_parent(s))
                    .unwrap();
            }
            let entry = &m.states[s.as_str()];
            let asset_path = p.dir.join(&entry.asset);
            let path = p
                .files
                .iter()
                .find(|path| **path == asset_path)
                .expect("validated asset");
            (
                state,
                ResolvedState {
                    asset_url: url_for(path),
                    animation: entry.animation.clone(),
                    duration_ms: entry.duration_ms,
                    from_state: s,
                },
            )
        })
        .collect();
    let poses = m
        .poses
        .iter()
        .map(|(id, pose)| {
            let asset_path = p.dir.join(&pose.asset);
            let path = p
                .files
                .iter()
                .find(|path| **path == asset_path)
                .expect("validated asset");
            let resolved = ResolvedPose {
                asset_url: url_for(path),
                animation: pose.animation.clone(),
            };
            (id.clone(), resolved)
        })
        .collect();
    let mut dialogue = p.dialogue.clone();
    if let Some(dialogue) = &mut dialogue {
        for audio in dialogue
            .lines
            .values_mut()
            .flatten()
            .filter_map(|line| line.audio.as_mut())
        {
            audio.anh = url_for(&p.dir.join(&audio.anh));
            audio.chi = url_for(&p.dir.join(&audio.chi));
        }
    }
    PackView {
        schema_version: "1.0".into(),
        id: m.id.clone(),
        name: m.name.clone(),
        display_name: m.display_name.clone(),
        version: m.version.clone(),
        canvas: Canvas {
            width: m.canvas.width,
            height: m.canvas.height,
        },
        anchor: Anchor {
            x: m.anchor.x,
            y: m.anchor.y,
        },
        states,
        poses,
        interactions: m.interactions.clone(),
        warnings: p.warnings.clone(),
        dialogue,
    }
}
