use crate::{body::DockSide, weather::WeatherCity};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::Path,
};
use u2ac_event_protocol::features::HookFeatures;
use u2ac_event_protocol::socket::parent_dir;
use uuid::Uuid;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeechMode {
    #[default]
    Chatty,
    Quiet,
    Silent,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProactiveLevel {
    Off,
    #[default]
    Light,
    Medium,
    Strong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    PromptTopics,
    ShellKinds,
    Weather,
    Voice,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct FeatureFlags {
    pub prompt_topics: bool,
    pub shell_kinds: bool,
    pub weather: bool,
    pub voice: bool,
}

impl FeatureFlags {
    fn flag_mut(&mut self, feature: Feature) -> &mut bool {
        match feature {
            Feature::PromptTopics => &mut self.prompt_topics,
            Feature::ShellKinds => &mut self.shell_kinds,
            Feature::Weather => &mut self.weather,
            Feature::Voice => &mut self.voice,
        }
    }

    pub fn contains(mut self, feature: Feature) -> bool {
        *self.flag_mut(feature)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Prefs {
    pub x: Option<i32>,
    pub y: Option<i32>,
    // Same native coordinate space as x/y; independent of the displayed position.
    pub home: Option<(i32, i32)>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub position_in_points: bool,
    pub click_through: bool,
    pub reduced_motion: bool,
    pub scale: f64,
    pub active_pack: Option<String>,
    pub docked: Option<DockSide>,
    pub keyboard_mode: bool,
    pub speech_mode: SpeechMode,
    pub proactive_level: ProactiveLevel,
    pub speech_address: Option<String>,
    pub features: FeatureFlags,
    pub feature_consents: FeatureFlags,
    pub weather_city: Option<WeatherCity>,
    #[serde(deserialize_with = "voice_volume")]
    pub voice_volume: u8,
}

impl Prefs {
    pub fn avatar_home(&self, fallback: (i32, i32)) -> (i32, i32) {
        self.home.or(self.x.zip(self.y)).unwrap_or(fallback)
    }

    pub fn record_avatar_position(&mut self, (x, y): (i32, i32), user_moved: bool) -> bool {
        let in_points = cfg!(target_os = "macos");
        let home = Some(if user_moved {
            (x, y)
        } else {
            self.avatar_home((x, y))
        });
        let changed = (self.x, self.y, self.position_in_points, self.home)
            != (Some(x), Some(y), in_points, home);
        (self.x, self.y, self.position_in_points, self.home) = (Some(x), Some(y), in_points, home);
        changed
    }
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            home: None,
            position_in_points: false,
            click_through: false,
            reduced_motion: false,
            scale: 1.0,
            active_pack: None,
            docked: None,
            keyboard_mode: false,
            speech_mode: SpeechMode::default(),
            proactive_level: ProactiveLevel::default(),
            speech_address: None,
            features: FeatureFlags::default(),
            feature_consents: FeatureFlags::default(),
            weather_city: None,
            voice_volume: 60,
        }
    }
}

impl Prefs {
    pub fn feature_enabled(&self, feature: Feature) -> bool {
        self.features.contains(feature) && self.feature_consents.contains(feature)
    }

    pub fn set_feature(&mut self, feature: Feature, enabled: bool) {
        *self.features.flag_mut(feature) = enabled;
        if enabled {
            *self.feature_consents.flag_mut(feature) = true;
        }
    }

    pub fn hook_features(&self) -> HookFeatures {
        HookFeatures {
            prompt_topics: self.feature_enabled(Feature::PromptTopics),
            shell_kinds: self.feature_enabled(Feature::ShellKinds),
        }
    }
}

fn voice_volume<'de, D: serde::Deserializer<'de>>(value: D) -> Result<u8, D::Error> {
    i64::deserialize(value).map(|volume| volume.clamp(0, 100) as u8)
}

fn lock_prefs(path: &Path) -> io::Result<File> {
    let mut lock_path = path.as_os_str().to_owned();
    lock_path.push(".lock");
    // Keep the lock file in place: replacing it would let writers lock different inodes.
    (|| {
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)?;
        lock.lock()?;
        Ok(lock)
    })()
    .map_err(|err: io::Error| io::Error::new(err.kind(), "Không khóa được tệp tùy chọn"))
}

pub fn load(path: &Path) -> io::Result<Prefs> {
    let _lock = match lock_prefs(path) {
        Ok(lock) => lock,
        Err(err) if err.kind() == io::ErrorKind::NotFound && !parent_dir(path).is_dir() => {
            return Ok(Prefs::default());
        }
        Err(err) => return Err(err),
    };
    let mut prefs = load_locked(path)?;
    prefs.click_through = false;
    prefs.scale = prefs.scale.clamp(0.5, 2.0);
    Ok(prefs)
}

fn load_locked(path: &Path) -> io::Result<Prefs> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Prefs::default()),
        Err(err) => {
            return Err(io::Error::new(err.kind(), "Không đọc được tệp tùy chọn"));
        }
    };
    match serde_json::from_slice::<Prefs>(&bytes) {
        Ok(prefs) => Ok(prefs),
        Err(_) => {
            let mut backup = path.as_os_str().to_owned();
            backup.push(".bak");
            fs::rename(path, backup).map_err(|err| {
                io::Error::new(err.kind(), "Không sao lưu được tệp tùy chọn bị hỏng")
            })?;
            Ok(Prefs::default())
        }
    }
}

pub fn save(path: &Path, p: &Prefs) -> io::Result<()> {
    update(path, |stored| Prefs {
        // Pack selection is saved separately, including by the external installer.
        active_pack: stored.active_pack,
        ..p.clone()
    })
}

pub fn save_active_pack(path: &Path, id: Option<&str>) -> io::Result<()> {
    update(path, |stored| Prefs {
        active_pack: id.map(str::to_owned),
        ..stored
    })
}

fn update(path: &Path, change: impl FnOnce(Prefs) -> Prefs) -> io::Result<()> {
    let dir = parent_dir(path);
    fs::create_dir_all(dir)?;
    let _lock = lock_prefs(path)?;
    let data = serde_json::to_vec_pretty(&change(load_locked(path)?))?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    #[test]
    fn proactive_level_defaults_round_trips_and_backs_up_invalid_prefs() {
        let dir = TestDir::new();
        let path = dir.path().join("prefs.json");
        fs::write(&path, r#"{"scale":1.5}"#).unwrap();
        let mut prefs = load(&path).unwrap();
        assert_eq!(prefs.proactive_level, ProactiveLevel::Light);
        prefs.proactive_level = ProactiveLevel::Strong;
        save(&path, &prefs).unwrap();
        assert!(fs::read_to_string(&path)
            .unwrap()
            .contains(r#""proactive_level": "strong""#));
        assert_eq!(load(&path).unwrap().proactive_level, ProactiveLevel::Strong);
        fs::write(&path, r#"{"proactive_level":"wild"}"#).unwrap();
        assert_eq!(load(&path).unwrap().proactive_level, ProactiveLevel::Light);
        assert!(path.with_extension("json.bak").exists());
    }

    #[test]
    fn old_speech_prefs_defaults_and_round_trip() {
        let mut prefs: Prefs =
            serde_json::from_str(r#"{"scale":1.5,"docked":"left","reduced_motion":true}"#).unwrap();
        assert_eq!(prefs.speech_mode, SpeechMode::Chatty);
        assert_eq!(prefs.speech_address, None);
        prefs.speech_mode = SpeechMode::Quiet;
        prefs.speech_address = Some("chị".into());
        let dir = TestDir::new();
        let path = dir.path().join("prefs.json");
        save(&path, &prefs).unwrap();
        assert_eq!(load(&path).unwrap(), prefs);
    }

    #[test]
    fn old_prefs_without_new_fields_load() {
        let prefs: Prefs = serde_json::from_str(r#"{"scale":1.5}"#).unwrap();
        assert_eq!(prefs.docked, None);
        assert!(!prefs.keyboard_mode);
    }

    #[test]
    fn save_active_pack_keeps_other_settings() {
        let dir = TestDir::new();
        let path = dir.path().join("prefs.json");
        let settings = Prefs {
            reduced_motion: true,
            scale: 1.5,
            ..Prefs::default()
        };
        save(&path, &settings).unwrap();
        save_active_pack(&path, Some("demo-pack")).unwrap();
        assert_eq!(
            load(&path).unwrap(),
            Prefs {
                active_pack: Some("demo-pack".into()),
                ..settings.clone()
            }
        );
        save(&path, &settings).unwrap();
        assert_eq!(
            load(&path).unwrap().active_pack.as_deref(),
            Some("demo-pack")
        );
        save_active_pack(&path, None).unwrap();
        assert_eq!(load(&path).unwrap(), settings);
    }
}
