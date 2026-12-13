use crate::{Shell, PREFS_EVENT};
use tauri::{
    menu::{CheckMenuItem, Submenu},
    AppHandle, Emitter, Manager,
};
use u2ac_desktop::prefs::ProactiveLevel;

const LEVELS: [(ProactiveLevel, &str, &str); 4] = [
    (ProactiveLevel::Off, "proactive:off", "Tắt"),
    (ProactiveLevel::Light, "proactive:light", "Nhẹ"),
    (ProactiveLevel::Medium, "proactive:medium", "Vừa"),
    (ProactiveLevel::Strong, "proactive:strong", "Mạnh"),
];

pub(super) struct ProactiveTray {
    pub(super) menu: Submenu<tauri::Wry>,
    levels: Vec<CheckMenuItem<tauri::Wry>>,
}

impl ProactiveTray {
    pub(super) fn new(app: &AppHandle, selected: ProactiveLevel) -> tauri::Result<Self> {
        let menu = Submenu::new(app, "Mức chủ động", true)?;
        let levels = LEVELS
            .iter()
            .map(|(level, id, label)| {
                CheckMenuItem::with_id(app, *id, *label, true, *level == selected, None::<&str>)
            })
            .collect::<tauri::Result<Vec<_>>>()?;
        for item in &levels {
            menu.append(item)?;
        }
        Ok(Self { menu, levels })
    }

    pub(super) fn handle_event(app: &AppHandle, id: &str) {
        let Some((level, _, _)) = LEVELS.into_iter().find(|(_, row, _)| id == *row) else {
            return;
        };
        let shell = app.state::<Shell>();
        let updated = {
            let mut settings = shell.settings.lock().unwrap();
            if settings.prefs.proactive_level != level {
                settings.prefs.proactive_level = level;
                settings.changed();
                Some(settings.prefs.clone())
            } else {
                None
            }
        };
        for (item, (choice, _, _)) in shell.proactive_tray.levels.iter().zip(LEVELS) {
            let _ = item.set_checked(choice == level);
        }
        if let Some(prefs) = updated {
            let _ = app.emit(PREFS_EVENT, prefs);
        }
    }
}
