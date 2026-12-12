use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const LABEL: &str = "notebook";
pub const MENU_ID: &str = "open-notebook";

#[derive(Default)]
pub struct PendingTab(Mutex<Option<String>>);

impl PendingTab {
    fn prepare_open(&self, existing: bool, tab: Option<&str>) {
        match (existing, tab) {
            (true, Some(tab)) => *self.0.lock().unwrap() = Some(tab.to_owned()),
            (false, None) => self.clear(),
            _ => {}
        }
    }

    pub fn clear(&self) {
        self.take();
    }

    fn take(&self) -> Option<String> {
        self.0.lock().unwrap().take()
    }
}

#[tauri::command]
pub fn take_notebook_tab(window: WebviewWindow) -> Result<Option<String>, &'static str> {
    crate::require_window(&window, LABEL)?;
    Ok(window.state::<PendingTab>().take())
}

pub fn open_notebook_at(app: &AppHandle, tab: Option<&str>) -> tauri::Result<()> {
    let existing = app.get_webview_window(LABEL);
    app.state::<PendingTab>()
        .prepare_open(existing.is_some(), tab);
    let window = if let Some(existing) = existing {
        if tab.is_some() {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_notebook_reopens_from_menu_without_a_tab_request() {
        let pending = PendingTab::default();
        pending.prepare_open(true, Some("games"));
        pending.clear(); // Notebook destroyed before its webview could read the request.
        assert_eq!(pending.take(), None);
        pending.prepare_open(false, None); // Fresh menu open defaults to Tổng quan.
        assert_eq!(pending.take(), None);
    }

    #[test]
    fn fresh_menu_open_clears_unread_games_request() {
        let pending = PendingTab::default();
        pending.prepare_open(true, Some("games"));
        pending.prepare_open(false, None);
        assert_eq!(pending.take(), None);
    }

    #[test]
    fn focusing_existing_notebook_keeps_games_request_until_webview_reads_it() {
        let pending = PendingTab::default();
        pending.prepare_open(true, Some("games"));
        pending.prepare_open(true, None);
        assert_eq!(pending.take().as_deref(), Some("games"));
        assert_eq!(pending.take(), None);
    }
}
