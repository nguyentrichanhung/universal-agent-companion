use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::Path,
};
use u2ac_event_protocol::socket::parent_dir;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Prefs {
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub click_through: bool,
    pub reduced_motion: bool,
    pub scale: f64,
    pub active_pack: Option<String>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            click_through: false,
            reduced_motion: false,
            scale: 1.0,
            active_pack: None,
        }
    }
}

pub fn load(path: &Path) -> Prefs {
    let Ok(bytes) = fs::read(path) else {
        return Prefs::default();
    };
    match serde_json::from_slice::<Prefs>(&bytes) {
        Ok(mut prefs) => {
            prefs.click_through = false;
            prefs.scale = prefs.scale.clamp(0.5, 2.0);
            prefs
        }
        Err(_) => {
            let mut backup = path.as_os_str().to_owned();
            backup.push(".bak");
            let _ = fs::rename(path, backup);
            Prefs::default()
        }
    }
}

pub fn save(path: &Path, p: &Prefs) -> io::Result<()> {
    let data = serde_json::to_vec_pretty(p)?;
    let dir = parent_dir(path);
    fs::create_dir_all(dir)?;
    let temp = dir.join(format!(".prefs-{}.tmp", Uuid::new_v4()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let result = file.write_all(&data).and_then(|()| file.sync_all());
    drop(file);
    let result = result.and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
