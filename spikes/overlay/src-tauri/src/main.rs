mod ingress;

use serde::Serialize;
use std::{
    io,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, WebviewWindow,
};
use u2ac_protocol::{
    event::AgentEvent,
    pack::{asset_for, check_assets, load_manifest, PackManifest},
    reduce::{PresentationState, Sessions},
    socket::socket_path,
};

const MANIFEST: &str = include_str!("../../../../schemas/examples/rose-chibi.manifest.v1.json");

#[derive(Clone, Serialize)]
struct Pose {
    state: PresentationState,
    asset: PathBuf,
    animation: String,
}

struct Presentation {
    start: Instant,
    sessions: Sessions,
    state: Option<PresentationState>,
    pack: Option<(PathBuf, PackManifest)>,
}

impl Presentation {
    fn pose(&self) -> Option<Pose> {
        let (dir, manifest) = self.pack.as_ref()?;
        let state = self.state?;
        let entry = asset_for(manifest, state);
        Some(Pose {
            state,
            asset: dir.join(&entry.asset),
            animation: entry.animation.clone(),
        })
    }

    fn update(&mut self, app: &AppHandle, event: Option<&AgentEvent>) {
        let now = self.start.elapsed().as_millis() as u64;
        if let Some(event) = event {
            self.sessions.apply(event, now);
        }
        let state = self.sessions.presentation(now);
        if self.state != Some(state) {
            self.state = Some(state);
            eprintln!(
                "STATE {}",
                serde_json::to_value(state).unwrap().as_str().unwrap()
            );
            if let Some(pose) = self.pose() {
                let _ = app.emit_to("main", "u2ac://state", pose);
            }
        }
    }
}

#[tauri::command]
fn current_pose(presentation: tauri::State<'_, Mutex<Presentation>>) -> Option<Pose> {
    presentation.lock().unwrap().pose()
}

#[tauri::command]
fn report_click(clicks: tauri::State<'_, AtomicU64>) {
    eprintln!("CLICK {}", clicks.fetch_add(1, Ordering::Relaxed) + 1);
}

#[tauri::command]
fn start_drag(window: WebviewWindow) -> Result<(), String> {
    // Diagnostic for the Mac drag finding: shows whether the press reached Rust and what tao returned.
    let result = window.start_dragging().map_err(|err| err.to_string());
    eprintln!(
        "DRAG focused={} result={:?}",
        window.is_focused().unwrap_or(false),
        result
    );
    result
}

#[derive(Default)]
struct ClickThrough(Mutex<bool>);

fn set_click_through(app: &AppHandle, value: Option<bool>) {
    if let Some(window) = app.get_webview_window("main") {
        let state = app.state::<ClickThrough>();
        let mut current = state.0.lock().unwrap();
        let next = value.unwrap_or(!*current);
        if window.set_ignore_cursor_events(next).is_ok() {
            *current = next;
        }
    }
}

fn load_pack(app: &AppHandle) -> Option<(PathBuf, PackManifest)> {
    let dir = std::fs::canonicalize(std::env::var_os("U2AC_PACK_DIR")?).ok()?;
    let manifest = load_manifest(MANIFEST).ok()?;
    if dir.to_str().is_none() || !dir.is_dir() || !check_assets(&manifest, &dir).is_empty() {
        return None;
    }
    let scope = app.asset_protocol_scope();
    for entry in manifest.states.values() {
        scope.allow_file(dir.join(&entry.asset)).ok()?;
    }
    Some((dir, manifest))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let start = Instant::now();
    tauri::Builder::default()
        .manage(AtomicU64::new(0))
        .manage(ClickThrough::default())
        .invoke_handler(tauri::generate_handler![
            current_pose,
            report_click,
            start_drag
        ])
        .setup(move |app| {
            let listener = ingress::bind(&socket_path())?;
            let app_handle = app.handle();
            let mut presentation = Presentation {
                start,
                sessions: Sessions::new(),
                state: None,
                pack: load_pack(app_handle),
            };
            presentation.update(app_handle, None);
            app.manage(Mutex::new(presentation));

            let click =
                MenuItem::with_id(app, "click", "Bật/tắt click-through", true, None::<&str>)?;
            let visibility = MenuItem::with_id(app, "visibility", "Ẩn/hiện", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&click, &visibility, &quit])?;
            let icon = app
                .default_window_icon()
                .ok_or_else(|| io::Error::other("missing tray icon"))?;
            TrayIconBuilder::new()
                .icon(icon.clone())
                .menu(&menu)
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
                    "quit" => app.exit(0),
                    _ => (),
                })
                .build(app)?;

            // Map only after GTK has applied the frameless window configuration.
            if let Some(window) = app.get_webview_window("main") {
                window.show()?;
            }
            let handle = app_handle.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_millis(250));
                handle
                    .state::<Mutex<Presentation>>()
                    .lock()
                    .unwrap()
                    .update(&handle, None);
            });
            let handle = app_handle.clone();
            std::thread::spawn(move || ingress::serve(listener, handle));
            Ok(())
        })
        .run(tauri::generate_context!())?;
    Ok(())
}
