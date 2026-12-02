use crate::reduce::PresentationState;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Component, Path};

#[derive(Debug, Deserialize)]
pub struct PackManifest {
    pub schema_version: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub canvas: Canvas,
    pub anchor: Anchor,
    pub states: BTreeMap<String, StateEntry>,
    pub fallback_state: String,
}

#[derive(Debug, Deserialize)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Deserialize)]
pub struct Anchor {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Deserialize)]
pub struct StateEntry {
    pub asset: String,
    pub animation: String,
    pub duration_ms: Option<u32>,
}

fn safe_asset(asset: &str) -> bool {
    !asset.starts_with('/')
        && !asset.contains("..")
        && !asset.contains([':', '\\'])
        && (asset.ends_with(".webp") || asset.ends_with(".png"))
        && asset
            .rsplit_once('.')
            .is_some_and(|(name, _)| !name.is_empty())
}

pub fn load_manifest(json: &str) -> Result<PackManifest, String> {
    let m: PackManifest = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if m.schema_version != "1.0" || m.fallback_state != "idle" || !m.states.contains_key("idle") {
        return Err("invalid schema version or idle fallback".into());
    }
    if m.canvas.width == 0 || m.canvas.width != m.canvas.height {
        return Err("canvas must be positive and square".into());
    }
    for (state, entry) in &m.states {
        if !safe_asset(&entry.asset)
            || ![
                "none",
                "breathe-soft",
                "sway-soft",
                "hop-soft",
                "react-soft",
            ]
            .contains(&entry.animation.as_str())
        {
            return Err(format!("invalid asset or animation for {state}"));
        }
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
    let mut errors = Vec::new();
    for (state, entry) in &m.states {
        if !safe_asset(&entry.asset) {
            errors.push(format!("{state}: unsafe asset path"));
            continue;
        }
        let mut path = pack_dir.to_path_buf();
        let mut valid = true;
        for component in Path::new(&entry.asset).components() {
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
