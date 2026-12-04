use serde::Serialize;
use std::{
    collections::HashMap,
    env, io,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::TrayIconBuilder,
    App, AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};
use u2ac_character_pack::PackView;
use u2ac_companion_core::{Source, UiSnapshot};
use u2ac_desktop::{
    ingress::{self, ControlMsg, EventInbox},
    packs,
    prefs::{self, Prefs},
    runtime::Runtime,
};
use u2ac_event_protocol::presentation::PresentationState;

const SNAPSHOT_EVENT: &str = "u2ac://snapshot";
const PREFS_EVENT: &str = "u2ac://prefs";
const TICK_MS: u64 = 250;
const SAVE_DELAY: Duration = Duration::from_millis(500);

struct Shell {
    inbox: EventInbox,
    presentation: Mutex<(Runtime, UiSnapshot)>,
    pack: PackOutput,
    settings: Mutex<Settings>,
    motion: CheckMenuItem<tauri::Wry>,
    clicks: AtomicU64,
}

#[derive(Serialize)]
#[serde(untagged)]
enum PackOutput {
    Loaded(PackView),
    Missing { warnings: Vec<String> },
}

impl PackOutput {
    fn warnings(&self) -> &[String] {
        match self {
            Self::Loaded(view) => &view.warnings,
            Self::Missing { warnings } => warnings,
        }
    }
}

struct Settings {
    path: Option<PathBuf>,
    prefs: Prefs,
    save_at: Option<Instant>,
}

impl Settings {
    fn load(path: Option<PathBuf>) -> (Self, Vec<String>) {
        let (path, prefs, warnings) = match path.as_deref().map(prefs::load) {
            Some(Ok(prefs)) => (path, prefs, vec![]),
            // A transient load error may clear later; never save defaults over that file.
            _ => (
                None,
                Prefs::default(),
                vec!["Không đọc được tùy chọn; đang dùng tùy chọn mặc định trong bộ nhớ".into()],
            ),
        };
        (
            Self {
                path,
                prefs,
                save_at: None,
            },
            warnings,
        )
    }

    fn changed(&mut self) {
        self.save_at = Some(Instant::now() + SAVE_DELAY);
    }

    fn save_if_due(&mut self, flush: bool) {
        if self.save_at.is_some_and(|at| flush || Instant::now() >= at) {
            self.save_at = None;
            if let Some(path) = &self.path {
                if prefs::save(path, &self.prefs).is_err() {
                    eprintln!("Không lưu được tùy chọn");
                }
            }
        }
    }
}

impl Shell {
    fn now(&self) -> u64 {
        self.inbox.now_ms()
    }

    fn demo(&self) {
        self.presentation.lock().unwrap().0.start_demo(self.now());
    }
}

#[tauri::command]
fn get_snapshot(shell: tauri::State<'_, Shell>) -> UiSnapshot {
    shell.presentation.lock().unwrap().1.clone()
}

#[tauri::command]
fn get_pack_view(shell: tauri::State<'_, Shell>) -> &PackOutput {
    &shell.inner().pack
}

#[tauri::command]
fn get_prefs(shell: tauri::State<'_, Shell>) -> Prefs {
    shell.settings.lock().unwrap().prefs.clone()
}

fn require_window(window: &WebviewWindow, label: &str) -> Result<(), &'static str> {
    if window.label() == label {
        Ok(())
    } else {
        Err("Lệnh không khả dụng trong cửa sổ này")
    }
}

#[tauri::command]
fn preview_pose(
    window: WebviewWindow,
    shell: tauri::State<'_, Shell>,
    state: PresentationState,
    ms: u64,
) -> Result<(), &'static str> {
    require_window(&window, "preview")?;
    shell
        .presentation
        .lock()
        .unwrap()
        .0
        .preview(state, ms, shell.now());
    Ok(())
}

#[tauri::command]
fn play_demo(window: WebviewWindow, shell: tauri::State<'_, Shell>) -> Result<(), &'static str> {
    require_window(&window, "preview")?;
    shell.demo();
    Ok(())
}

fn change_motion(app: &AppHandle, on: bool) {
    let shell = app.state::<Shell>();
    let updated = {
        let mut settings = shell.settings.lock().unwrap();
        settings.prefs.reduced_motion = on;
        settings.changed();
        settings.prefs.clone()
    };
    let _ = shell.motion.set_checked(on);
    let _ = app.emit(PREFS_EVENT, updated);
}

#[tauri::command]
fn set_reduced_motion(window: WebviewWindow, on: bool) -> Result<(), &'static str> {
    require_window(&window, "preview")?;
    change_motion(window.app_handle(), on);
    Ok(())
}

#[tauri::command]
fn start_drag(window: WebviewWindow) -> Result<(), &'static str> {
    require_window(&window, "main")?;
    let result = window.start_dragging();
    eprintln!("DRAG result={}", if result.is_ok() { "ok" } else { "err" });
    result.map_err(|_| "Không kéo được cửa sổ")
}

#[tauri::command]
fn report_click(window: WebviewWindow, shell: tauri::State<'_, Shell>) {
    if window.label() == "main" {
        eprintln!("CLICK {}", shell.clicks.fetch_add(1, Ordering::Relaxed) + 1);
    }
}

fn set_click_through(app: &AppHandle, value: Option<bool>) {
    if let Some(window) = app.get_webview_window("main") {
        let shell = app.state::<Shell>();
        let next = value.unwrap_or_else(|| !shell.settings.lock().unwrap().prefs.click_through);
        if window.set_ignore_cursor_events(next).is_ok() {
            let updated = {
                let mut settings = shell.settings.lock().unwrap();
                settings.prefs.click_through = next;
                settings.changed();
                settings.prefs.clone()
            };
            let _ = app.emit(PREFS_EVENT, updated);
        }
    }
}

fn open_preview(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("preview") {
        window.show()?;
        return window.set_focus();
    }
    let preview = WebviewWindowBuilder::new(app, "preview", WebviewUrl::App("preview.html".into()))
        .title("Xem trước nhân vật")
        .inner_size(560.0, 640.0)
        .disable_drag_drop_handler()
        .center()
        .visible(false)
        .build()?;
    // Keep the always-on-top character beside the preview controls when there is room.
    if let Some(position) = app
        .get_webview_window("main")
        .and_then(|main| preview_position(&main))
    {
        let _ = preview.set_position(position);
    }
    preview.show()?;
    preview.set_focus()
}

fn preview_position(main: &WebviewWindow) -> Option<PhysicalPosition<i32>> {
    let monitor = main.current_monitor().ok()??;
    let work = monitor.work_area();
    let avatar = main.outer_position().ok()?;
    let avatar_width = main.outer_size().ok()?.width as i32;
    // Include room for the preview window decorations.
    let preview_size = LogicalSize::new(584.0, 700.0).to_physical::<i32>(monitor.scale_factor());
    let gap = (16.0 * monitor.scale_factor()).round() as i32;
    let left = work.position.x;
    let right = left + work.size.width as i32;
    let x = [
        avatar.x + avatar_width + gap,
        avatar.x - gap - preview_size.width,
    ]
    .into_iter()
    .find(|x| *x >= left && *x + preview_size.width <= right)?;
    let y = work.position.y + (work.size.height as i32 - preview_size.height).max(0) / 2;
    Some(PhysicalPosition::new(x, y))
}

fn load_pack(
    app: &App,
    window: &WebviewWindow,
    prefs: &Prefs,
    mut warnings: Vec<String>,
) -> PackOutput {
    let env_dir = env::var_os("U2AC_PACK_DIR").map(PathBuf::from);
    let data_dir = app.path().app_data_dir();
    let bundled = app
        .path()
        .resource_dir()
        .map(|path| path.join("resources/test-pack"))
        .unwrap_or_default();
    let (pack, pack_warnings) = match packs::select_pack(
        env_dir.as_deref(),
        data_dir.as_deref().unwrap_or(std::path::Path::new("")),
        prefs.active_pack.as_deref().filter(|_| data_dir.is_ok()),
        &bundled,
    ) {
        Ok(selected) => selected,
        Err(pack_warnings) => {
            warnings.extend(pack_warnings);
            return PackOutput::Missing { warnings };
        }
    };
    // select_pack tries the override first and always warns if it rejects it.
    let override_selected = env_dir.is_some() && pack_warnings.is_empty();
    warnings.extend(pack_warnings);
    let urls = pack
        .files
        .iter()
        .map(|path| {
            window
                .convert_file_src(path, None)
                .map(|url| (path.clone(), url))
        })
        .collect::<tauri::Result<HashMap<_, _>>>();
    if let Ok(urls) = urls {
        let scope = app.asset_protocol_scope();
        if pack.files.iter().all(|path| scope.allow_file(path).is_ok()) {
            let mut view = packs::pack_view(&pack, |path| urls[path].clone());
            view.warnings = warnings;
            if env::var("U2AC_TEST_CONTROL").as_deref() == Ok("1") {
                let matches =
                    |path: &std::path::Path| path.canonicalize().is_ok_and(|path| path == pack.dir);
                let source = if override_selected {
                    "override"
                } else if matches(&bundled) {
                    "bundled"
                } else {
                    "prefs"
                };
                let waiting = if pack.manifest.states.contains_key("waiting") {
                    "direct"
                } else {
                    "fallback"
                };
                eprintln!("PACK source={source} waiting={waiting}");
            }
            return PackOutput::Loaded(view);
        }
        for path in &pack.files {
            let _ = scope.forbid_file(path);
        }
    }
    warnings.push("Không mở được ảnh của gói nhân vật".into());
    PackOutput::Missing { warnings }
}

fn status_text(error: Option<&str>, warnings: &[String]) -> String {
    let connection = match error {
        Some(reason) => format!("Không mở được cổng sự kiện: {reason}"),
        None => "Đang nghe sự kiện".into(),
    };
    std::iter::once(connection.as_str())
        .chain(warnings.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" · ")
}

fn log_snapshot(snapshot: &UiSnapshot) {
    let source = match snapshot.source {
        Source::Live => "live",
        Source::Preview => "preview",
        Source::Demo => "demo",
    };
    eprintln!("STATE {} source={source}", snapshot.state.as_str());
}

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let path = app
        .path()
        .app_config_dir()
        .ok()
        .map(|path| path.join("prefs.json"));
    let (settings, warnings) = Settings::load(path);
    let prefs = &settings.prefs;
    let main = app
        .get_webview_window("main")
        .ok_or_else(|| io::Error::other("Không có cửa sổ nhân vật"))?;
    main.set_size(LogicalSize::new(320.0 * prefs.scale, 320.0 * prefs.scale))?;
    match (prefs.x, prefs.y) {
        (Some(x), Some(y)) => main.set_position(PhysicalPosition::new(x, y))?,
        _ => main.center()?,
    }
    let pack = load_pack(app, &main, prefs, warnings);
    let mut runtime = Runtime::new(0);
    let initial = runtime.tick(0).expect("first snapshot");
    log_snapshot(&initial);
    let inbox = runtime.event_inbox();
    let click = MenuItem::with_id(app, "click", "Bật/tắt click-through", true, None::<&str>)?;
    let visibility = MenuItem::with_id(app, "visibility", "Ẩn/hiện", true, None::<&str>)?;
    let preview = MenuItem::with_id(app, "preview", "Xem trước nhân vật", true, None::<&str>)?;
    let motion = CheckMenuItem::with_id(
        app,
        "motion",
        "Giảm chuyển động",
        true,
        prefs.reduced_motion,
        None::<&str>,
    )?;
    let status = MenuItem::with_id(app, "status", "Đang mở cổng sự kiện", false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&click, &visibility, &preview, &motion, &status, &quit],
    )?;
    app.manage(Shell {
        inbox: inbox.clone(),
        presentation: Mutex::new((runtime, initial)),
        pack,
        settings: Mutex::new(settings),
        motion,
        clicks: AtomicU64::new(0),
    });
    let icon = app
        .default_window_icon()
        .ok_or_else(|| io::Error::other("Không có biểu tượng khay"))?;
    TrayIconBuilder::new()
        .icon(icon.clone())
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "click" => set_click_through(app, None),
            "visibility" => {
                if let Some(window) = app.get_webview_window("main") {
                    if let Ok(visible) = window.is_visible() {
                        let _ = if visible {
                            window.hide()
                        } else {
                            window.show()
                        };
                    }
                }
            }
            "preview" => {
                if open_preview(app).is_err() {
                    eprintln!("Không mở được cửa sổ xem trước");
                }
            }
            "motion" => {
                let next = !app
                    .state::<Shell>()
                    .settings
                    .lock()
                    .unwrap()
                    .prefs
                    .reduced_motion;
                change_motion(app, next);
            }
            "quit" => {
                app.state::<Shell>()
                    .settings
                    .lock()
                    .unwrap()
                    .save_if_due(true);
                app.exit(0);
            }
            _ => (),
        })
        .build(app)?;

    // `focus: false` only prevents initial focus; the X11 overlay needs no keyboard focus.
    #[cfg(target_os = "linux")]
    main.set_focusable(false)?;
    // Map only after GTK has applied the frameless window configuration.
    main.show()?;
    let (status_tx, statuses) = mpsc::channel();
    let (control_tx, controls) = mpsc::channel();
    ingress::spawn_with_control(ingress::socket_path(), inbox, status_tx, Some(control_tx));
    let handle = app.handle().clone();
    thread::spawn(move || loop {
        let shell = handle.state::<Shell>();
        shell
            .inbox
            .wait_for_tick(shell.now().saturating_add(TICK_MS));
        for control in controls.try_iter() {
            match control {
                ControlMsg::PlayDemo => shell.demo(),
                ControlMsg::ClickThrough { value } => {
                    let app = handle.clone();
                    let _ = handle.run_on_main_thread(move || set_click_through(&app, Some(value)));
                }
            }
        }
        let (snapshot, status_update) = {
            let mut presentation = shell.presentation.lock().unwrap();
            let ingress_status = statuses.try_iter().last();
            let status_update = ingress_status.map(|incoming| {
                presentation.0.on_status(incoming);
                status_text(presentation.0.last_error(), shell.pack.warnings())
            });
            let snapshot = presentation.0.tick(shell.now());
            if let Some(snapshot) = &snapshot {
                presentation.1 = snapshot.clone();
            }
            (snapshot, status_update)
        };
        if let Some(text) = status_update {
            let _ = status.set_text(text);
        }
        if let Some(snapshot) = snapshot {
            log_snapshot(&snapshot);
            let _ = handle.emit_to("main", SNAPSHOT_EVENT, snapshot);
        }
        shell.settings.lock().unwrap().save_if_due(false);
    });
    Ok(())
}

fn main() -> tauri::Result<()> {
    // Everything the app creates (its dirs, prefs, the webview's data dir) stays private,
    // whatever the user's umask: u2ac-setup refuses a group-writable data dir it does not own.
    unsafe { libc::umask(0o077) };
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            get_pack_view,
            get_prefs,
            preview_pose,
            play_demo,
            set_reduced_motion,
            start_drag,
            report_click
        ])
        .on_window_event(|window, event| {
            if window.label() == "main" {
                match event {
                    WindowEvent::Moved(position) => {
                        if let Some(shell) = window.try_state::<Shell>() {
                            let mut settings = shell.settings.lock().unwrap();
                            let prefs = &mut settings.prefs;
                            if (prefs.x, prefs.y) != (Some(position.x), Some(position.y)) {
                                (prefs.x, prefs.y) = (Some(position.x), Some(position.y));
                                settings.changed();
                            }
                        }
                    }
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                    _ => (),
                }
            }
        })
        .setup(setup)
        .run(tauri::generate_context!())
}

#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod common;

#[cfg(test)]
mod tests {
    use super::{common::TestDir, Settings};
    use std::fs;

    #[test]
    fn failed_load_cannot_overwrite_a_recovered_prefs_file() {
        let dir = TestDir::new();
        let path = dir.path().join("prefs.json");
        fs::create_dir(&path).unwrap();
        let (mut settings, warnings) = Settings::load(Some(path.clone()));
        assert!(!warnings.is_empty());

        fs::remove_dir(&path).unwrap();
        let original = br#"{"active_pack":"chosen","reduced_motion":true}"#;
        fs::write(&path, original).unwrap();
        settings.prefs.x = Some(450);
        settings.changed();
        settings.save_if_due(true);
        assert_eq!(fs::read(path).unwrap(), original);
    }
}
