use std::{
    cell::RefCell,
    thread,
    time::{Duration, Instant},
};
use tauri::{
    menu::{CheckMenuItem, MenuItem},
    AppHandle, Emitter, Manager, WebviewWindow, Window,
};
use tauri_plugin_global_shortcut::{Error as ShortcutError, GlobalShortcutExt, ShortcutState};
use u2ac_desktop::body::{nudged_position, Rect};

#[cfg(target_os = "macos")]
use crate::{mac_screen, macos_geometry, GrowthService};
#[cfg(not(target_os = "macos"))]
use {crate::work_rect, tauri::LogicalPosition, u2ac_desktop::body::still_docked};

use crate::{
    avatar_position, cancel_active_roam, cancel_native_drag, require_window, save_avatar_position,
    size_fits_work_area, sync_avatar_visibility, window_rect, Shell, PREFS_EVENT,
};

const SHORTCUT: &str = "CommandOrControl+Alt+R";
const FOCUS_TIMEOUT_MS: u64 = 1000;
pub const MODE_ITEM: &str = "keyboard";
pub const FOCUS_ITEM: &str = "focus-rose";

struct FocusRequest {
    started: Instant,
    focused: bool,
    #[cfg(target_os = "linux")]
    previous: Option<gtk::gdk::Window>,
}

// GDK objects are main-thread-only, as are the focus transitions.
thread_local! {
    static REQUEST: RefCell<Option<FocusRequest>> = const { RefCell::new(None) };
}

pub struct KeyboardTray {
    pub mode: CheckMenuItem<tauri::Wry>,
    pub focus: MenuItem<tauri::Wry>,
}

impl KeyboardTray {
    pub fn new(app: &AppHandle, on: bool) -> tauri::Result<Self> {
        Ok(Self {
            mode: CheckMenuItem::with_id(
                app,
                MODE_ITEM,
                tray_label(on, false),
                true,
                on,
                None::<&str>,
            )?,
            focus: MenuItem::with_id(app, FOCUS_ITEM, "Chọn Rose", on, None::<&str>)?,
        })
    }

    pub fn apply(&self, app: &AppHandle, on: bool) {
        let result = set_keyboard_mode(app, on).map_err(|error| {
            eprintln!("Không cập nhật được phím tắt bàn phím: {error}");
        });
        let (enabled, label) = apply_mode_result(on, result);
        let _ = self.mode.set_checked(enabled);
        let _ = self.mode.set_text(label);
        let _ = self.focus.set_enabled(enabled);
        if !enabled {
            if let Some(window) = app.get_webview_window("main") {
                let _ = release(&window);
            }
        }
    }
}

pub fn toggle(app: &AppHandle) {
    let shell = app.state::<Shell>();
    let prefs = {
        let mut settings = shell.settings.lock().unwrap();
        settings.prefs.keyboard_mode = !settings.prefs.keyboard_mode;
        settings.changed();
        settings.prefs.clone()
    };
    shell.keyboard.apply(app, prefs.keyboard_mode);
    let _ = app.emit(PREFS_EVENT, prefs);
}

pub fn tray_label(on: bool, failed: bool) -> &'static str {
    if on && failed {
        "Chế độ bàn phím (phím tắt bị trùng)"
    } else {
        "Chế độ bàn phím"
    }
}

fn apply_mode_result(on: bool, register: Result<(), ()>) -> (bool, &'static str) {
    (on, tray_label(on, register.is_err()))
}

pub fn set_keyboard_mode(app: &AppHandle, on: bool) -> Result<(), ShortcutError> {
    // X11 polls every 50 ms even with no shortcuts. Setup and tray toggles run on the UI thread.
    #[cfg(target_os = "linux")]
    if app
        .try_state::<tauri_plugin_global_shortcut::GlobalShortcut<tauri::Wry>>()
        .is_none()
    {
        if !on {
            return Ok(());
        }
        app.plugin(tauri_plugin_global_shortcut::Builder::new().build())?;
    }
    let shortcuts = app.global_shortcut();
    if on {
        shortcuts.on_shortcut(SHORTCUT, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                focus_avatar(app);
            }
        })
    } else if shortcuts.is_registered(SHORTCUT) {
        shortcuts.unregister(SHORTCUT)
    } else {
        Ok(())
    }
}

pub fn focus_avatar(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let shell = handle.state::<Shell>();
        if !shell.settings.lock().unwrap().prefs.keyboard_mode {
            return;
        }
        if let Some(window) = handle.get_webview_window("main") {
            if let Err(error) = request_focus(&window) {
                eprintln!("Không chọn được Rose: {error}");
            }
        }
    });
}

fn request_focus(window: &WebviewWindow) -> tauri::Result<()> {
    if window.is_focused()? {
        // On macOS, Esc can blur the DOM without releasing native focus.
        return window.emit_to("main", "u2ac://keyboard-focus", ());
    }
    if REQUEST.with_borrow(Option::is_some) {
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    let gtk_window = window.gtk_window()?;
    #[cfg(target_os = "linux")]
    let previous = {
        use gtk::prelude::WidgetExt;
        active_window(&gtk_window).filter(|active| gtk_window.window().as_ref() != Some(active))
    };

    if !window.is_visible()? {
        // Tauri queues GTK show, but Tao ignores set_focus while GTK is still hidden.
        #[cfg(target_os = "linux")]
        gtk::prelude::WidgetExt::show_all(&gtk_window);
        #[cfg(not(target_os = "linux"))]
        window.show()?;
        sync_avatar_visibility(window.app_handle(), true);
    }
    accept_focus(window, true)?;
    let started = Instant::now();
    REQUEST.with_borrow_mut(|request| {
        *request = Some(FocusRequest {
            started,
            focused: false,
            #[cfg(target_os = "linux")]
            previous,
        });
    });
    if let Err(error) = activate(window) {
        let _ = release(window);
        return Err(error);
    }
    let window = window.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(FOCUS_TIMEOUT_MS));
        let handle = window.app_handle().clone();
        let _ = handle.run_on_main_thread(move || {
            let revert = REQUEST.with_borrow(|request| {
                request.as_ref().is_some_and(|request| {
                    request.started == started
                        && focus_should_revert(
                            0,
                            started.elapsed().as_millis() as u64,
                            request.focused,
                        )
                })
            });
            if revert {
                REQUEST.take();
                let _ = accept_focus(&window, false);
            }
        });
    });
    Ok(())
}

fn activate(window: &WebviewWindow) -> tauri::Result<()> {
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::WidgetExt;
        if let Some(native) = window.gtk_window()?.window() {
            native.focus(focus_timestamp(&native));
            return Ok(());
        }
    }
    window.set_focus()
}

#[cfg(target_os = "linux")]
fn focus_timestamp(window: &gtk::gdk::Window) -> u32 {
    use gtk::{glib::translate::ToGlibPtr, prelude::ObjectExt};

    extern "C" {
        fn gdk_x11_get_server_time(window: *mut gtk::gdk::ffi::GdkWindow) -> u32;
    }
    if window.display().type_().name() == "GdkX11Display" {
        // GDK's X11 activation request needs a current server timestamp because the
        // global shortcut (or AppIndicator callback) isn't a GTK input event.
        unsafe { gdk_x11_get_server_time(window.to_glib_none().0) }
    } else {
        gtk::gdk::ffi::GDK_CURRENT_TIME as u32
    }
}

#[cfg(target_os = "linux")]
fn active_window(window: &gtk::ApplicationWindow) -> Option<gtk::gdk::Window> {
    use gtk::{
        gdk,
        glib::translate::{from_glib_full, ToGlibPtr},
        prelude::WidgetExt,
    };

    let screen = WidgetExt::screen(window)?;
    // gtk-rs omits this deprecated GDK3 API. It returns a nullable, owned reference.
    unsafe {
        from_glib_full(gdk::ffi::gdk_screen_get_active_window(
            screen.to_glib_none().0,
        ))
    }
}

fn end_focus_request<T: PartialEq>(rose: Option<T>, active: Option<T>) -> bool {
    if active.is_some() && rose == active {
        return false;
    }
    REQUEST.take();
    true
}

pub fn focus_should_revert(requested_at_ms: u64, now_ms: u64, focused: bool) -> bool {
    !focused && now_ms.saturating_sub(requested_at_ms) >= FOCUS_TIMEOUT_MS
}

pub fn on_focus(window: &Window, focused: bool) {
    if focused {
        REQUEST.with_borrow_mut(|request| {
            if let Some(request) = request {
                request.focused = true;
            }
        });
    } else {
        #[cfg(target_os = "linux")]
        let (rose, active) = {
            use gtk::prelude::WidgetExt;
            window
                .gtk_window()
                .ok()
                .map(|native| (native.window(), active_window(&native)))
                .unwrap_or_default()
        };
        #[cfg(not(target_os = "linux"))]
        let (rose, active) = (None::<()>, None);
        // A pose menu can grab focus while Rose remains the active X11 toplevel.
        if !end_focus_request(rose, active) {
            return;
        }
        let _ = window.set_focusable(false);
    }
}

pub fn release(window: &WebviewWindow) -> tauri::Result<()> {
    let request = REQUEST.take();
    #[cfg(target_os = "linux")]
    if let Some(previous) = request.and_then(|request| request.previous) {
        if !previous.is_destroyed() {
            // Get the server time from our own GDK window, which receives property
            // notifications. Querying it on a foreign window may block the GTK loop.
            use gtk::prelude::WidgetExt;
            let time = window
                .gtk_window()?
                .window()
                .as_ref()
                .map_or(0, focus_timestamp);
            previous.focus(time);
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = request;
    // Tauri does not expose NSApp.deactivate; on macOS only the overlay control blurs.
    accept_focus(window, false)
}

fn accept_focus(window: &WebviewWindow, on: bool) -> tauri::Result<()> {
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::GtkWindowExt;
        window.gtk_window()?.set_accept_focus(on);
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    window.set_focusable(on)
}

#[tauri::command]
pub fn release_focus(window: WebviewWindow) -> Result<(), &'static str> {
    require_window(&window, "main")?;
    let handle = window.app_handle().clone();
    handle
        .run_on_main_thread(move || {
            if let Err(error) = release(&window) {
                eprintln!("Không bỏ được focus khỏi Rose: {error}");
            }
        })
        .map_err(|_| "Không bỏ được focus khỏi Rose")
}

fn nudge_ok(dx: i32, dy: i32) -> bool {
    (-40..=40).contains(&dx) && (-40..=40).contains(&dy)
}

#[tauri::command]
pub fn nudge_window(
    window: WebviewWindow,
    shell: tauri::State<'_, Shell>,
    dx: i32,
    dy: i32,
) -> Result<(), &'static str> {
    require_window(&window, "main")?;
    if !nudge_ok(dx, dy) {
        return Err("Bước di chuyển quá lớn");
    }
    cancel_active_roam(window.app_handle());
    let monitor = window
        .current_monitor()
        .map_err(|_| "Không tìm được màn hình")?
        .ok_or("Không tìm được màn hình")?;
    let win = window_rect(&window).map_err(|_| "Không tìm được cửa sổ")?;
    let scale = window
        .scale_factor()
        .map_err(|_| "Không đọc được tỉ lệ màn hình")?;
    #[cfg(target_os = "macos")]
    let screen = mac_screen(&monitor);
    #[cfg(target_os = "macos")]
    let (win, work) = (macos_geometry::point_rect(win, scale), screen.work);
    #[cfg(not(target_os = "macos"))]
    let work = work_rect(&monitor);
    if !size_fits_work_area(win.w, win.h, work.w, work.h) {
        return Err("Kích cỡ không vừa vùng làm việc");
    }
    #[cfg(not(target_os = "macos"))]
    let (dx, dy) = {
        let delta = LogicalPosition::new(dx, dy).to_physical::<i32>(scale);
        (delta.x, delta.y)
    };
    cancel_native_drag(&window);
    let (x, y) = nudged_position(win, work, dx, dy);
    if (x, y) == (win.x, win.y) {
        return Ok(());
    }
    let moved = Rect { x, y, ..win };
    #[cfg(target_os = "macos")]
    let monitors = if shell.settings.lock().unwrap().prefs.docked.is_some() {
        window
            .available_monitors()
            .map_err(|_| "Không tìm được màn hình")?
    } else {
        Vec::new()
    };
    #[cfg(target_os = "macos")]
    let keeps_dock = |side| {
        macos_geometry::nudge_keeps_dock(moved, screen, monitors.iter().map(mac_screen), side)
    };
    #[cfg(not(target_os = "macos"))]
    let keeps_dock = |side| still_docked(moved, work, side);
    window
        .set_position(avatar_position(x, y))
        .map_err(|_| "Không di chuyển được cửa sổ")?;
    save_avatar_position(&shell, (x, y), true);
    let updated = {
        let mut settings = shell.settings.lock().unwrap();
        if settings.prefs.docked.is_some_and(|side| !keeps_dock(side)) {
            settings.prefs.docked = None;
            settings.changed();
            Some(settings.prefs.clone())
        } else {
            None
        }
    };
    if let Some(prefs) = updated {
        #[cfg(target_os = "macos")]
        window
            .state::<std::sync::Mutex<GrowthService>>()
            .lock()
            .unwrap()
            .invalidate_dock();
        let _ = window.app_handle().emit(PREFS_EVENT, prefs);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{apply_mode_result, focus_should_revert, nudge_ok};

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires a disposable Xvfb display; run with xvfb-run -a"]
    fn shortcut_plugin_starts_on_first_enable_and_survives_toggles() {
        use super::*;
        use tauri_plugin_global_shortcut::GlobalShortcut;

        assert!(std::env::var("DISPLAY")
            .ok()
            .and_then(|s| s.strip_prefix(':')?.split('.').next()?.parse::<u32>().ok())
            .is_some_and(|display| display > 0));
        let mut context = tauri::generate_context!();
        context.config_mut().app.windows.clear();
        let app = tauri::Builder::default()
            .any_thread()
            .build(context)
            .unwrap();
        let handle = app.handle();
        set_keyboard_mode(handle, false).unwrap();
        assert!(handle.try_state::<GlobalShortcut<tauri::Wry>>().is_none());
        for on in [true, false, true, false] {
            set_keyboard_mode(handle, on).unwrap();
            assert_eq!(handle.global_shortcut().is_registered(SHORTCUT), on);
        }
    }

    #[test]
    fn keeps_menu_grab_but_releases_request_when_no_toplevel_is_active() {
        use super::{end_focus_request, FocusRequest, REQUEST};
        REQUEST.with_borrow_mut(|request| {
            *request = Some(FocusRequest {
                started: std::time::Instant::now(),
                focused: true,
                #[cfg(target_os = "linux")]
                previous: None,
            });
        });
        assert!(!end_focus_request(Some(1), Some(1)));
        assert!(REQUEST.with_borrow(Option::is_some));
        assert!(end_focus_request(Some(1), None));
        // A subsequent shortcut is no longer blocked by the old request.
        assert!(!REQUEST.with_borrow(Option::is_some));
    }

    #[test]
    fn nudge_rejects_large_steps() {
        assert!(nudge_ok(-40, 40));
        assert!(!nudge_ok(41, 0));
        assert!(!nudge_ok(0, -41));
        assert!(!nudge_ok(i32::MIN, 0));
    }

    #[test]
    fn shortcut_failure_keeps_mode_on_and_flags_tray() {
        assert_eq!(
            apply_mode_result(true, Err(())),
            (true, "Chế độ bàn phím (phím tắt bị trùng)")
        );
        assert_eq!(apply_mode_result(true, Ok(())), (true, "Chế độ bàn phím"));
        assert_eq!(
            apply_mode_result(false, Err(())),
            (false, "Chế độ bàn phím")
        );
    }

    #[test]
    fn focus_reverts_when_never_gained() {
        assert!(!focus_should_revert(0, 999, false));
        assert!(focus_should_revert(0, 1000, false));
        assert!(!focus_should_revert(0, 5000, true));
    }
}
