use crate::{
    manifest::{Anchor, Canvas},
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
    pub version: String,
    pub canvas: Canvas,
    pub anchor: Anchor,
    pub states: BTreeMap<S, ResolvedState>,
    pub warnings: Vec<String>,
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
    PackView {
        schema_version: "1.0".into(),
        id: m.id.clone(),
        name: m.name.clone(),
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
        warnings: vec![],
    }
}
