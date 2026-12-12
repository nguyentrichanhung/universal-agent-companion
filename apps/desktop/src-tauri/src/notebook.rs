use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const LABEL: &str = "notebook";
pub const MENU_ID: &str = "open-notebook";

#[derive(Default)]
pub struct PendingTab(Mutex<Option<String>>);

#[tauri::command]
pub fn take_notebook_tab(window: WebviewWindow) -> Result<Option<String>, &'static str> {
    crate::require_window(&window, LABEL)?;
    let tab = window.state::<PendingTab>().0.lock().unwrap().take();
    Ok(tab)
}

pub fn open_notebook_at(app: &AppHandle, tab: Option<&str>) -> tauri::Result<()> {
    let window = if let Some(existing) = app.get_webview_window(LABEL) {
        if let Some(tab) = tab {
            *app.state::<PendingTab>().0.lock().unwrap() = Some(tab.to_owned());
            app.emit_to(LABEL, "u2ac://notebook-tab", ())?;
        }
        existing
    } else {
        let path = tab.map_or_else(
            || "notebook.html".to_owned(),
            |tab| format!("notebook.html?tab={tab}"),
        );
        WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App(path.into()))
            .title("Sổ tay Rose")
            .inner_size(760.0, 560.0)
            .decorations(true)
            .transparent(false)
            .always_on_top(false)
            .center()
            .disable_drag_drop_handler()
            .build()?
    };
    window.show()?;
    window.set_focus()?;
    crate::extended_desktop::set_notebook_open(app, true);
    Ok(())
}
