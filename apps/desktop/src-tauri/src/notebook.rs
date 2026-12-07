use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "notebook";
pub const MENU_ID: &str = "open-notebook";

pub fn open_notebook(app: &AppHandle) -> tauri::Result<()> {
    let window = if let Some(existing) = app.get_webview_window(LABEL) {
        existing
    } else {
        WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("notebook.html".into()))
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
    window.set_focus()
}
