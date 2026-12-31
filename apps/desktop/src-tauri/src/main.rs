mod bubble;
mod drag;
#[path = "extended/desktop.rs"]
mod extended_desktop;
#[path = "growth/commands.rs"]
mod growth_commands;
mod keyboard;
#[cfg(target_os = "macos")]
mod mac_drag;
#[cfg(any(test, target_os = "macos"))]
mod macos_geometry;
mod notebook;
mod proactive_tray;
#[cfg(target_os = "linux")]
mod x11_drag;

use serde::Serialize;
use std::{
    collections::HashMap,
    env, io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::TrayIconBuilder,
    App, AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, Position, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_dialog::{DialogExt, FilePath};
use u2ac_character_pack::{
    dialogue::Dialogue, recover, validate_dir, PackEntry, PackError, PackView, ValidPack,
    BUNDLED_ID,
};
use u2ac_companion_core::{NoticeList, Source, UiSnapshot};
#[cfg(any(test, not(target_os = "macos")))]
use u2ac_desktop::body::dock_target_on_monitors;
use u2ac_desktop::{
    body::{on_drag_start, resized_position, DockSide, Rect},
    growth::service::{local_time, receipt_time, GrowthService, GrowthSummary},
    ingress::{self, ControlMsg, EventInbox},
    notice::{self, NOTICE_WINDOW},
    packs::{self, PackSnapshots, ASSET_ERROR},
    prefs::{self, Prefs, ProactiveLevel},
    roam::{
        roam_allowed, roam_arrival, roam_path, roam_target, Arrival, RoamKind, RoamState,
        ARRIVAL_TIMEOUT_MS, WALK_FRAME_MS,
    },
    runtime::Runtime,
    user_idle::platform_idle_ms,
};
use u2ac_event_protocol::presentation::PresentationState;

const NOTICES_EVENT: &str = "u2ac://notices";
const GROWTH_EVENT: &str = "u2ac://growth";
const GROWTH_SAVE_WARNING: &str = "Không lưu được dữ liệu trưởng thành; sẽ thử lại";
const SNAPSHOT_EVENT: &str = "u2ac://snapshot";
const AVATAR_VISIBLE_EVENT: &str = "u2ac://avatar-visible";
const PREFS_EVENT: &str = "u2ac://prefs";
const PACK_EVENT: &str = "u2ac://pack";
const IMPORT_PACK: &str = "import-pack";
const PACK_ITEM_PREFIX: &str = "pack:";
const PACK_DIR_ERROR: &str = "Không mở được thư mục gói nhân vật";
static PACK_VERSION: AtomicU64 = AtomicU64::new(1);
const TICK_MS: u64 = 250;
const GROWTH_IDLE_SAMPLE_MS: u64 = 5_000;
const SAVE_DELAY: Duration = Duration::from_millis(500);

struct Shell {
    inbox: EventInbox,
    presentation: Mutex<(Runtime, UiSnapshot)>,
    pack: Mutex<PackOutput>,
    pack_snapshots: Option<PackSnapshots>,
    character_tray: CharacterTray,
    status: MenuItem<tauri::Wry>,
    settings: Mutex<Settings>,
    motion: CheckMenuItem<tauri::Wry>,
    sizes: Vec<CheckMenuItem<tauri::Wry>>,
    keyboard: keyboard::KeyboardTray,
    clicks: AtomicU64,
    avatar_visible: AtomicBool,
    bubble: bubble::Bubble,
    speech_tray: bubble::SpeechTray,
    proactive_tray: proactive_tray::ProactiveTray,
    roam: RoamState,
    extended: extended_desktop::Extended,
    #[cfg(target_os = "linux")]
    resize_position: Mutex<Option<(tauri::PhysicalSize<u32>, PhysicalPosition<i32>)>>,
}

// One or two live values at a time; boxing the view would only add indirection.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Serialize)]
#[serde(untagged)]
enum PackOutput {
    Loaded {
        #[serde(flatten)]
        view: PackView,
        // An override is not a tray pack just because it shares the same ID.
        selectable: bool,
    },
    Missing {
        warnings: Vec<String>,
    },
}

impl PackOutput {
    fn view(&self) -> Option<&PackView> {
        match self {
            Self::Loaded { view, .. } => Some(view),
            Self::Missing { .. } => None,
        }
    }

    fn dialogue(&self) -> Option<&Dialogue> {
        match self {
            Self::Loaded { view, .. } => view.dialogue.as_ref(),
            Self::Missing { .. } => None,
        }
    }

    fn warnings(&self) -> &[String] {
        match self {
            Self::Loaded { view, .. } => &view.warnings,
            Self::Missing { warnings } => warnings,
        }
    }

    fn supports_dock(&self, side: DockSide) -> bool {
        let Self::Loaded { view, .. } = self else {
            return false;
        };
        let dock = &view.interactions.dock;
        match side {
            DockSide::Left => dock.left.is_some(),
            DockSide::Right => dock.right.is_some(),
            DockSide::Bottom => dock.bottom.is_some(),
        }
    }

    fn selected_id(&self) -> Option<&str> {
        match self {
            Self::Loaded {
                view,
                selectable: true,
            } => Some(&view.id),
            _ => None,
        }
    }
}

struct CharacterTray {
    characters: Option<PathBuf>,
    bundled: PathBuf,
    bundled_entry: Mutex<Option<PackEntry>>,
    menu: Submenu<tauri::Wry>,
    import: MenuItem<tauri::Wry>,
    busy: AtomicBool,
    notice: Mutex<Option<String>>,
}

impl CharacterTray {
    fn rebuild(
        &self,
        app: &AppHandle,
        entries: &[PackEntry],
        selected: Option<&str>,
    ) -> tauri::Result<()> {
        let items = entries
            .iter()
            .map(|entry| {
                let row = format!("{PACK_ITEM_PREFIX}{}", entry.id);
                let checked = pack_row_checked(&row, selected);
                CheckMenuItem::with_id(
                    app,
                    row,
                    tray_label(&entry.name),
                    true,
                    checked,
                    None::<&str>,
                )
            })
            .collect::<tauri::Result<Vec<_>>>()?;
        let separator = PredefinedMenuItem::separator(app)?;
        for item in self.menu.items()? {
            self.menu.remove(&item)?;
        }
        for item in items {
            self.menu.append(&item)?;
        }
        self.menu.append_items(&[&separator, &self.import])
    }

    fn restore_checks(&self, selected: Option<&str>, invalid: Option<&str>) {
        let Ok(items) = self.menu.items() else {
            return;
        };
        for item in items {
            if let Some(check) = item.as_check_menuitem() {
                match pack_row_state(check.id().as_ref(), selected, invalid) {
                    Some(checked) => {
                        let _ = check.set_checked(checked);
                    }
                    None => {
                        let _ = self.menu.remove(&item);
                    }
                }
            }
        }
    }

    fn end_action(&self) {
        let _ = self.menu.set_enabled(true);
        self.busy.store(false, Ordering::Relaxed);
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
    fn selected_pack(&self) -> Option<String> {
        self.pack.lock().unwrap().selected_id().map(str::to_owned)
    }

    fn now(&self) -> u64 {
        self.inbox.now_ms()
    }

    fn current_notices(&self) -> NoticeList {
        self.presentation.lock().unwrap().0.current_notices()
    }

    fn demo(&self) {
        self.presentation.lock().unwrap().0.start_demo(self.now());
    }
}

/// Log presentation state only; notice labels belong to the notice window.
fn log_snapshot(snapshot: &UiSnapshot) {
    let source = match snapshot.source {
        Source::Live => "live",
        Source::Preview => "preview",
        Source::Demo => "demo",
    };
    eprintln!("STATE {} source={source}", snapshot.state.as_str());
}

#[tauri::command]
fn get_snapshot(
    window: WebviewWindow,
    shell: tauri::State<'_, Shell>,
) -> Result<UiSnapshot, &'static str> {
    require_window(&window, "main")?;
    Ok(extended_desktop::snapshot_readback(
        shell.presentation.lock().unwrap().1.clone(),
    ))
}

#[tauri::command]
fn get_notices(
    window: WebviewWindow,
    shell: tauri::State<'_, Shell>,
) -> Result<NoticeList, &'static str> {
    require_window(&window, NOTICE_WINDOW)?;
    Ok(shell.current_notices())
}

fn notice_change_event(change: Option<NoticeList>) -> Option<(&'static str, &'static str, ())> {
    // Tauri also delivers targeted events to wildcard listeners in other windows.
    change.map(|_| (NOTICE_WINDOW, NOTICES_EVENT, ()))
}

fn sync_notices(app: &AppHandle) {
    if let (Some(shell), Some(main)) = (app.try_state::<Shell>(), app.get_webview_window("main")) {
        let list = shell.current_notices();
        let visible = shell.avatar_visible.load(Ordering::Relaxed);
        if visible {
            let prefs = shell.settings.lock().unwrap().prefs.clone();
            shell.bubble.sync(&main, &prefs, &list);
        }
        // Give the notice priority before mapping it at its new position.
        notice::sync_visibility(&main, &list, visible);
    }
}

fn set_avatar_visibility(
    app: &AppHandle,
    window: &WebviewWindow,
    visible: bool,
) -> tauri::Result<()> {
    let shell = app.state::<Shell>();
    if visible {
        window.show()?;
    } else {
        cancel_active_roam(app);
        cancel_native_drag(window);
        let _ = keyboard::release(window);
        let _ = shell.bubble.hard_hide();
        // Revoke forecast permission before the native window can disappear.
        extended_desktop::set_visibility(app, false);
        if let Err(error) = window.hide() {
            extended_desktop::set_visibility(app, shell.avatar_visible.load(Ordering::Relaxed));
            return Err(error);
        }
    }
    sync_avatar_visibility(app, visible);
    Ok(())
}

fn sync_avatar_visibility(app: &AppHandle, visible: bool) {
    let shell = app.state::<Shell>();
    let visibility_changed = {
        let state = app.state::<Mutex<GrowthService>>();
        let mut growth = state.lock().unwrap();
        let changed = shell.avatar_visible.swap(visible, Ordering::Relaxed) != visible;
        if changed {
            growth.advance(local_time(), shell.now(), visible);
            if !visible {
                growth.invalidate_dock();
            }
        }
        changed
    };
    if visibility_changed {
        extended_desktop::set_visibility(app, visible);
        let _ = app.emit_to("main", AVATAR_VISIBLE_EVENT, visible);
    }
    sync_notices(app);
}

#[tauri::command]
fn get_pack_view(
    window: WebviewWindow,
    shell: tauri::State<'_, Shell>,
) -> Result<PackOutput, &'static str> {
    require_avatar_or_preview(&window)?;
    Ok(shell.pack.lock().unwrap().clone())
}

#[tauri::command]
fn get_prefs(window: WebviewWindow, shell: tauri::State<'_, Shell>) -> Result<Prefs, &'static str> {
    require_avatar_or_preview(&window).or_else(|_| require_window(&window, notebook::LABEL))?;
    Ok(shell.settings.lock().unwrap().prefs.clone())
}

fn require_avatar_or_preview(window: &WebviewWindow) -> Result<(), &'static str> {
    require_window(window, "main").or_else(|_| require_window(window, "preview"))
}

fn require_window(window: &WebviewWindow, label: &str) -> Result<(), &'static str> {
    require_label(window.label(), label)
}

fn require_label(caller: &str, label: &str) -> Result<(), &'static str> {
    if caller == label {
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

const SIZES: [(f64, &str, &str); 4] = [
    (0.5, "scale:0.5", "Mini"),
    (0.75, "scale:0.75", "Nhỏ"),
    (1.0, "scale:1", "Vừa"),
    (1.5, "scale:1.5", "Lớn"),
];

fn size_index(scale: f64) -> usize {
    SIZES
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| (a.0 - scale).abs().total_cmp(&(b.0 - scale).abs()))
        .map(|(index, _)| index)
        .unwrap_or(2)
}

fn size_fits_work_area(width: u32, height: u32, work_width: u32, work_height: u32) -> bool {
    width <= work_width && height <= work_height
}

fn startup_geometry(
    prefs: &mut Prefs,
    work: Rect,
    scale_factor: f64,
    outer_edge: impl FnOnce(Rect, DockSide) -> bool,
) -> (LogicalSize<f64>, PhysicalPosition<i32>) {
    let logical = |scale| LogicalSize::new(320.0 * scale, 320.0 * scale);
    let fits = |size: tauri::PhysicalSize<u32>| {
        size_fits_work_area(size.width, size.height, work.w, work.h)
    };
    let mut size = logical(prefs.scale);
    let physical = size.to_physical::<u32>(scale_factor);
    let saved = prefs.x.zip(prefs.y);
    prefs.docked = prefs.docked.filter(|&side| {
        saved.is_some_and(|(x, y)| {
            let win = Rect {
                x,
                y,
                w: physical.width,
                h: physical.height,
            };
            work.contains(win) && outer_edge(win, side)
        })
    });
    if !fits(physical) {
        // Startup recovery only: live size changes still reject oversized presets.
        prefs.scale = SIZES
            .iter()
            .rev()
            .map(|&(scale, _, _)| scale)
            .find(|&scale| fits(logical(scale).to_physical::<u32>(scale_factor)))
            .unwrap_or(SIZES[0].0);
        size = logical(prefs.scale);
        if !fits(size.to_physical::<u32>(scale_factor)) {
            // Even Mini cannot fit. Keep the Mini preference but fit this work area.
            let side = (f64::from(work.w.min(work.h)) / scale_factor)
                .floor()
                .max(1.0);
            size = LogicalSize::new(side, side);
        }
    }
    let physical = size.to_physical::<u32>(scale_factor);
    let (x, y) = saved.unwrap_or_else(|| {
        let x = work
            .x
            .saturating_add((work.w.saturating_sub(physical.width) / 2) as i32);
        let y = work
            .y
            .saturating_add((work.h.saturating_sub(physical.height) / 2) as i32);
        (x, y)
    });
    let win = Rect {
        x,
        y,
        w: physical.width,
        h: physical.height,
    };
    let (x, y) = resized_position(win, win.w, win.h, work, None);
    if saved.is_some() {
        (prefs.x, prefs.y) = (Some(x), Some(y));
    }
    (size, PhysicalPosition::new(x, y))
}

fn clear_unsupported_dock(prefs: &mut Prefs, pack: &PackOutput) -> bool {
    prefs
        .docked
        .take_if(|side| !pack.supports_dock(*side))
        .is_some()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResizeOutcome {
    Unchanged,
    RestoreFailed,
    Resized,
    Positioned,
}

fn safe_resize_position(old: Rect, target: (i32, i32), work: Rect) -> (i32, i32) {
    resized_position(
        Rect {
            x: target.0,
            y: target.1,
            ..old
        },
        old.w,
        old.h,
        work,
        None,
    )
}

fn resize_safely<E>(
    prepare: impl FnOnce() -> Result<(), E>,
    resize: impl FnOnce() -> Result<(), E>,
    finish: impl FnOnce() -> Result<(), E>,
    restore: impl FnOnce() -> Result<(), E>,
) -> ResizeOutcome {
    if prepare().is_err() {
        return ResizeOutcome::Unchanged;
    }
    if resize().is_err() {
        return if restore().is_ok() {
            ResizeOutcome::Unchanged
        } else {
            ResizeOutcome::RestoreFailed
        };
    }
    if finish().is_ok() {
        ResizeOutcome::Positioned
    } else {
        ResizeOutcome::Resized
    }
}

fn update_resize_prefs(
    prefs: &mut Prefs,
    scale: f64,
    resized_dock: Option<DockSide>,
    outcome: ResizeOutcome,
    moved: bool,
    missed_target: bool,
) -> bool {
    let old = prefs.clone();
    if matches!(outcome, ResizeOutcome::Resized | ResizeOutcome::Positioned) {
        prefs.scale = scale;
        prefs.docked = resized_dock;
    }
    if (outcome == ResizeOutcome::RestoreFailed && moved)
        || (outcome == ResizeOutcome::Resized && missed_target)
    {
        prefs.docked = None;
    }
    *prefs != old
}

fn resize_avatar(window: &WebviewWindow, size: LogicalSize<f64>) -> tauri::Result<()> {
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::{BinExt, GtkWindowExt, WidgetExt};
        let native = window.gtk_window()?;
        let (w, h) = (size.width.round() as i32, size.height.round() as i32);
        // GTK's initial default size remains the minimum on a non-resizable window.
        // GTK substitutes 200 px when a child has no minimum requisition.
        if let Some(child) = native.child() {
            child.set_size_request(1, 1);
        }
        native.set_default_size(w, h);
        native.resize(w, h);
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    window.set_size(size)
}

fn apply_scale(app: &AppHandle, scale: f64) {
    let shell = app.state::<Shell>();
    let scale = scale.clamp(0.5, 2.0);
    let result = (|| -> tauri::Result<()> {
        let window = app
            .get_webview_window("main")
            .ok_or_else(|| tauri::Error::WindowNotFound)?;
        let old_pos = window.outer_position()?;
        let old_size = window.outer_size()?;
        let monitor = window
            .current_monitor()?
            .ok_or_else(|| tauri::Error::WindowNotFound)?;
        let logical = LogicalSize::new(320.0 * scale, 320.0 * scale);
        #[cfg(target_os = "macos")]
        let screen = mac_screen(&monitor);
        #[cfg(target_os = "macos")]
        let (work, size) = (screen.work, logical.cast::<u32>());
        #[cfg(not(target_os = "macos"))]
        let (work, size) = (
            work_rect(&monitor),
            logical.to_physical::<u32>(monitor.scale_factor()),
        );
        if !size_fits_work_area(size.width, size.height, work.w, work.h) {
            eprintln!("Kích cỡ không vừa vùng làm việc");
            return Ok(());
        }
        let docked = shell.settings.lock().unwrap().prefs.docked;
        let old = Rect {
            x: old_pos.x,
            y: old_pos.y,
            w: old_size.width,
            h: old_size.height,
        };
        #[cfg(target_os = "macos")]
        let old = macos_geometry::point_rect(old, window.scale_factor()?);
        #[cfg(target_os = "macos")]
        let (target, resized_dock) = {
            let monitors = if docked.is_some() {
                window.available_monitors()?
            } else {
                Vec::new()
            };
            macos_geometry::resize_target(
                old,
                size,
                screen,
                monitors.iter().map(mac_screen),
                docked,
            )
        };
        #[cfg(not(target_os = "macos"))]
        let (target, resized_dock) = (
            resized_position(old, size.width, size.height, work, docked),
            docked,
        );
        let safe = safe_resize_position(old, target, work);
        #[cfg(target_os = "linux")]
        {
            // GTK configure is asynchronous. A move issued while shrinking can be
            // clamped by the WM against the old size, notably at the right/bottom.
            *shell.resize_position.lock().unwrap() =
                (old_size != size).then_some((size, PhysicalPosition::new(target.0, target.1)));
        }
        cancel_active_roam(app);
        cancel_native_drag(&window);
        let outcome = resize_safely(
            || window.set_position(avatar_position(safe.0, safe.1)),
            || resize_avatar(&window, logical),
            || window.set_position(avatar_position(target.0, target.1)),
            || window.set_position(avatar_position(old.x, old.y)),
        );
        if outcome != ResizeOutcome::Positioned {
            #[cfg(target_os = "linux")]
            shell.resize_position.lock().unwrap().take();
            eprintln!("Không đổi được vị trí hoặc kích cỡ cửa sổ");
        }
        let updated = {
            let mut settings = shell.settings.lock().unwrap();
            if update_resize_prefs(
                &mut settings.prefs,
                scale,
                resized_dock,
                outcome,
                safe != (old.x, old.y),
                safe != target,
            ) {
                settings.changed();
                Some(settings.prefs.clone())
            } else {
                None
            }
        };
        if let Some(updated) = updated {
            #[cfg(target_os = "macos")]
            if docked.is_some() && updated.docked.is_none() {
                app.state::<Mutex<GrowthService>>()
                    .lock()
                    .unwrap()
                    .invalidate_dock();
            }
            let _ = app.emit(PREFS_EVENT, updated);
        }
        sync_notices(app);
        Ok(())
    })();
    if result.is_err() {
        eprintln!("Không đổi được kích cỡ cửa sổ");
    }
    let selected = size_index(shell.settings.lock().unwrap().prefs.scale);
    for (index, item) in shell.sizes.iter().enumerate() {
        let _ = item.set_checked(index == selected);
    }
}

fn change_motion(app: &AppHandle, on: bool) {
    let shell = app.state::<Shell>();
    let updated = {
        let mut settings = shell.settings.lock().unwrap();
        settings.prefs.reduced_motion = on;
        settings.changed();
        settings.prefs.clone()
    };
    if on {
        cancel_active_roam(app);
    }
    sync_notices(app);
    let _ = shell.motion.set_checked(on);
    let _ = app.emit(PREFS_EVENT, updated);
}

#[tauri::command]
fn set_reduced_motion(window: WebviewWindow, on: bool) -> Result<(), &'static str> {
    require_window(&window, "preview")?;
    change_motion(window.app_handle(), on);
    Ok(())
}

fn window_rect(window: &WebviewWindow) -> tauri::Result<Rect> {
    let position = window.outer_position()?;
    let size = window.outer_size()?;
    Ok(Rect {
        x: position.x,
        y: position.y,
        w: size.width,
        h: size.height,
    })
}

fn work_rect(monitor: &tauri::Monitor) -> Rect {
    let area = monitor.work_area();
    Rect {
        x: area.position.x,
        y: area.position.y,
        w: area.size.width,
        h: area.size.height,
    }
}

fn monitor_rect(monitor: &tauri::Monitor) -> Rect {
    Rect {
        x: monitor.position().x,
        y: monitor.position().y,
        w: monitor.size().width,
        h: monitor.size().height,
    }
}

#[cfg(target_os = "macos")]
fn mac_screen(monitor: &tauri::Monitor) -> macos_geometry::Screen {
    macos_geometry::Screen::from_backing(
        monitor_rect(monitor),
        work_rect(monitor),
        monitor.scale_factor(),
    )
}

fn avatar_position(x: i32, y: i32) -> Position {
    #[cfg(target_os = "macos")]
    return tauri::LogicalPosition::new(f64::from(x), f64::from(y)).into();
    #[cfg(not(target_os = "macos"))]
    PhysicalPosition::new(x, y).into()
}

fn avatar_origin(window: &tauri::Window) -> tauri::Result<(i32, i32)> {
    let position = window.outer_position()?;
    #[cfg(target_os = "macos")]
    return Ok(macos_geometry::point_origin(
        position,
        window.scale_factor()?,
    ));
    #[cfg(not(target_os = "macos"))]
    Ok((position.x, position.y))
}

fn save_avatar_position(shell: &Shell, position: (i32, i32), user_moved: bool) {
    let mut settings = shell.settings.lock().unwrap();
    if settings.prefs.record_avatar_position(position, user_moved) {
        settings.changed();
    }
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Facing {
    Left,
    Right,
}

#[derive(Serialize)]
struct RoamStarted {
    generation: u32,
    facing: Facing,
    duration_ms: u64,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum RoamEndReason {
    Arrived,
    Cancelled,
}

fn emit_roam_ended(app: &AppHandle, generation: u32, reason: RoamEndReason) {
    #[derive(Clone, Serialize)]
    struct RoamEnded {
        generation: u32,
        reason: RoamEndReason,
    }
    let _ = app.emit_to(
        "main",
        "u2ac://roam-ended",
        RoamEnded { generation, reason },
    );
}

fn cancel_active_roam(app: &AppHandle) {
    if let Some(generation) = app.state::<Shell>().roam.cancel() {
        emit_roam_ended(app, generation, RoamEndReason::Cancelled);
    }
}

#[tauri::command]
fn cancel_roam(window: WebviewWindow, generation: Option<u32>) -> Result<(), &'static str> {
    require_window(&window, "main")?;
    if let Some(generation) = generation {
        if let Some(cancelled) = window.state::<Shell>().roam.cancel_generation(generation) {
            emit_roam_ended(window.app_handle(), cancelled, RoamEndReason::Cancelled);
        }
    } else {
        cancel_active_roam(window.app_handle());
    }
    Ok(())
}

#[tauri::command]
async fn open_games(window: WebviewWindow) -> Result<(), &'static str> {
    require_window(&window, "main")?;
    require_agent_available(&window.state::<Shell>().presentation.lock().unwrap().1)?;
    notebook::open_notebook_at(window.app_handle(), Some("games"))
        .map_err(|_| "Không mở được Sổ tay")
}

fn roam_policy(window: &WebviewWindow, shell: &Shell) -> Result<ProactiveLevel, &'static str> {
    let visible =
        shell.avatar_visible.load(Ordering::Relaxed) && window.is_visible().unwrap_or(false);
    let (level, click_through) = {
        let settings = shell.settings.lock().unwrap();
        let prefs = &settings.prefs;
        roam_allowed(
            prefs.proactive_level,
            shell.bubble.reduced(prefs),
            prefs.docked.is_some(),
            visible,
        )?;
        (prefs.proactive_level, prefs.click_through)
    };
    if click_through {
        return Err("click-through");
    }
    FLING_GENERATION.check_roam()?;
    require_agent_available(&shell.presentation.lock().unwrap().1)?;
    Ok(level)
}

fn require_agent_available(snapshot: &UiSnapshot) -> Result<(), &'static str> {
    use PresentationState::*;
    if snapshot.source == Source::Live
        && matches!(
            snapshot.state,
            Processing
                | Planning
                | Working
                | Coding
                | Reading
                | Searching
                | Terminal
                | Testing
                | MultiAgent
        )
    {
        return Err("busy");
    }
    Ok(())
}

struct RoamPlan {
    start: (i32, i32),
    end: (i32, i32),
    expected_end: (i32, i32),
    path: Vec<(i32, i32)>,
    level: ProactiveLevel,
}

fn plan_roam(
    window: &WebviewWindow,
    shell: &Shell,
    kind: RoamKind,
) -> Result<RoamPlan, &'static str> {
    let level = roam_policy(window, shell)?;
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .ok_or("no-monitor")?;
    let win = window_rect(window).map_err(|_| "no-position")?;
    #[cfg(target_os = "macos")]
    let (win, work) = (
        macos_geometry::point_rect(win, window.scale_factor().map_err(|_| "no-position")?),
        mac_screen(&monitor).work,
    );
    #[cfg(not(target_os = "macos"))]
    let work = work_rect(&monitor);
    let cursor = if matches!(kind, RoamKind::Follow | RoamKind::Approach) {
        let position = window.cursor_position().map_err(|_| "no-cursor")?;
        // Tao reports the global cursor in primary-screen backing pixels on macOS.
        #[cfg(target_os = "macos")]
        let position = position.to_logical::<f64>(
            window
                .primary_monitor()
                .ok()
                .flatten()
                .ok_or("no-monitor")?
                .scale_factor(),
        );
        Some((position.x.round() as i32, position.y.round() as i32))
    } else {
        None
    };
    let start = (win.x, win.y);
    let home = shell.settings.lock().unwrap().prefs.avatar_home(start);
    const ROLL_STEPS: u128 = 1 << 53;
    let roll = (uuid::Uuid::new_v4().as_u128() % ROLL_STEPS) as f64 / ROLL_STEPS as f64;
    let end = roam_target(level, kind, win, work, home, cursor, roll).ok_or("no-target")?;
    // A manual drop may leave part of the window outside the work area.
    let legal_start = resized_position(win, win.w, win.h, work, None);
    #[cfg(target_os = "macos")]
    let scale = 1.0;
    #[cfg(not(target_os = "macos"))]
    let scale = monitor.scale_factor();
    let path = if legal_start == end && start != end {
        vec![end]
    } else {
        roam_path(legal_start, end, scale)
    };
    if path.is_empty() {
        return Err("no-path");
    }
    #[cfg(target_os = "linux")]
    let expected_end =
        linux_applied_position(end, window.scale_factor().map_err(|_| "no-position")?);
    #[cfg(not(target_os = "linux"))]
    let expected_end = end;
    Ok(RoamPlan {
        start,
        end,
        expected_end,
        path,
        level,
    })
}

fn launch_roam(
    window: &WebviewWindow,
    shell: &Shell,
    generation: u32,
    timer: mpsc::Receiver<()>,
    path: Vec<(i32, i32)>,
    expected_end: (i32, i32),
) -> Result<(), &'static str> {
    let target = window.clone();
    if thread::Builder::new()
        .spawn(move || {
            // Wait for each main-thread frame before arming the next. Ending the roam drops
            // the channel sender, waking the timer even if it is between frames.
            let interval = Duration::from_millis(WALK_FRAME_MS);
            let step = |frame, wait| {
                if timer.recv_timeout(wait) != Err(mpsc::RecvTimeoutError::Timeout) {
                    return false;
                }
                let window = target.clone();
                if target
                    .run_on_main_thread(move || play_roam_frame(&window, generation, frame))
                    .is_err()
                {
                    if target.state::<Shell>().roam.finish(generation) {
                        emit_roam_ended(target.app_handle(), generation, RoamEndReason::Cancelled);
                    }
                    return false;
                }
                timer.recv().is_ok()
            };
            for position in path {
                if !step(RoamFrame::Move(position), interval) {
                    return;
                }
            }
            // A native move request can be asynchronous; keep prefs suppressed until confirmed.
            let deadline = Instant::now() + Duration::from_millis(ARRIVAL_TIMEOUT_MS);
            while step(
                RoamFrame::Confirm {
                    end: expected_end,
                    deadline,
                },
                interval.min(deadline.saturating_duration_since(Instant::now())),
            ) {}
        })
        .is_err()
    {
        shell.roam.finish(generation);
        return Err("no-timer");
    }
    Ok(())
}

#[tauri::command]
fn roam(
    window: WebviewWindow,
    shell: tauri::State<'_, Shell>,
    kind: RoamKind,
) -> Result<RoamStarted, &'static str> {
    require_window(&window, "main")?;
    let plan = plan_roam(&window, &shell, kind)?;
    let duration_ms = (plan.path.len() as u64 + 1) * WALK_FRAME_MS;
    let facing = if plan.end.0 < plan.start.0 {
        Facing::Left
    } else {
        Facing::Right
    };
    cancel_active_roam(window.app_handle());
    let (generation, timer) = shell.roam.start();
    launch_roam(
        &window,
        &shell,
        generation,
        timer,
        plan.path,
        plan.expected_end,
    )?;
    Ok(RoamStarted {
        generation,
        facing,
        duration_ms,
    })
}

#[tauri::command]
fn prepare_roam(
    window: WebviewWindow,
    shell: tauri::State<'_, Shell>,
    kind: RoamKind,
) -> Result<RoamStarted, &'static str> {
    require_window(&window, "main")?;
    let (generation, previous) = shell.roam.reserve_preparation();
    if let Some(previous) = previous {
        emit_roam_ended(window.app_handle(), previous, RoamEndReason::Cancelled);
    }
    let plan = plan_roam(&window, &shell, kind)?;
    let duration_ms = (plan.path.len() as u64 + 1) * WALK_FRAME_MS;
    let facing = if plan.end.0 < plan.start.0 {
        Facing::Left
    } else {
        Facing::Right
    };
    if !shell.roam.prepare(
        generation,
        plan.start,
        plan.path,
        plan.expected_end,
        plan.level,
        Instant::now(),
    ) {
        return Err("stale-roam");
    }
    Ok(RoamStarted {
        generation,
        facing,
        duration_ms,
    })
}

#[tauri::command]
fn start_prepared_roam(
    window: WebviewWindow,
    shell: tauri::State<'_, Shell>,
    generation: u32,
) -> Result<(), &'static str> {
    require_window(&window, "main")?;
    let level = roam_policy(&window, &shell)?;
    let win = window_rect(&window).map_err(|_| "no-position")?;
    #[cfg(target_os = "macos")]
    let win = macos_geometry::point_rect(win, window.scale_factor().map_err(|_| "no-position")?);
    let (generation, timer, plan) = shell
        .roam
        .activate(generation, (win.x, win.y), level, Instant::now())
        .ok_or("stale-roam")?;
    launch_roam(
        &window,
        &shell,
        generation,
        timer,
        plan.path,
        plan.expected_end,
    )
}

#[cfg(target_os = "linux")]
fn linux_applied_position((x, y): (i32, i32), scale: f64) -> (i32, i32) {
    // Tao moves GTK in integer logical coordinates and reads them back as physical pixels.
    let position = avatar_position(x, y)
        .to_logical::<i32>(scale)
        .to_physical::<i32>(scale);
    (position.x, position.y)
}

enum RoamFrame {
    Move((i32, i32)),
    Confirm { end: (i32, i32), deadline: Instant },
}

fn play_roam_frame(window: &WebviewWindow, generation: u32, frame: RoamFrame) {
    let shell = window.state::<Shell>();
    if !shell.roam.gen.is_current(generation) {
        return;
    }
    if roam_policy(window, &shell).is_err() {
        cancel_active_roam(window.app_handle());
        return;
    }
    match frame {
        RoamFrame::Move((x, y)) => {
            if !shell.roam.gen.is_current(generation) {
                return;
            }
            if window.set_position(avatar_position(x, y)).is_ok() {
                shell.roam.acknowledge_frame(generation);
            } else {
                cancel_active_roam(window.app_handle());
            }
        }
        RoamFrame::Confirm { end, deadline } => {
            let native = avatar_origin(&window.as_ref().window()).ok();
            match roam_arrival(end, native, Instant::now() >= deadline) {
                Arrival::Pending => {
                    shell.roam.acknowledge_frame(generation);
                }
                Arrival::Arrived(position) => {
                    if shell.roam.finish(generation) {
                        save_avatar_position(&shell, position, false);
                        emit_roam_ended(window.app_handle(), generation, RoamEndReason::Arrived);
                    }
                }
                Arrival::TimedOut => cancel_active_roam(window.app_handle()),
            }
        }
    }
}

fn monitor_dock_target(
    win: Rect,
    monitor: &tauri::Monitor,
    monitors: &[tauri::Monitor],
    available: &[DockSide],
    threshold: i32,
) -> Option<(DockSide, i32, i32)> {
    #[cfg(target_os = "macos")]
    {
        macos_geometry::dock_target(
            win,
            mac_screen(monitor),
            monitors.iter().map(mac_screen),
            available,
            threshold,
        )
    }
    #[cfg(not(target_os = "macos"))]
    {
        let others = monitors.iter().filter(|other| {
            other.position() != monitor.position() || other.size() != monitor.size()
        });
        let (other_work, other_frames): (Vec<_>, Vec<_>) = others
            .map(|other| (work_rect(other), monitor_rect(other)))
            .unzip();
        dock_target_on_monitors(
            win,
            work_rect(monitor),
            &other_work,
            available,
            threshold,
            monitor_rect(monitor),
            &other_frames,
        )
    }
}

#[tauri::command]
fn dock_on_drop(
    window: WebviewWindow,
    shell: tauri::State<'_, Shell>,
    id: u32,
) -> Result<Option<(i32, i32)>, &'static str> {
    require_window(&window, "main")?;
    if !drag_policy(&window).0 {
        cancel_native_drag(&window);
        return Err("drop-cancelled");
    }
    if !FLING_GENERATION.take_drop(id) {
        return Err("drop-cancelled");
    }
    cancel_active_roam(window.app_handle());
    let monitors = window
        .available_monitors()
        .map_err(|_| "Không tìm được màn hình")?;
    let current_monitor = || window.current_monitor().ok().flatten();
    #[cfg(target_os = "linux")]
    let release = x11_drag::take_release_rect();
    #[cfg(target_os = "linux")]
    let monitor = release
        .and_then(|rect| x11_drag::monitor_at_rect(&window, rect, &monitors))
        .or_else(current_monitor);
    #[cfg(not(target_os = "linux"))]
    let monitor = current_monitor();
    let monitor = monitor.ok_or("Không tìm được màn hình")?;
    let available: Vec<_> = {
        let pack = shell.pack.lock().unwrap();
        [DockSide::Left, DockSide::Right, DockSide::Bottom]
            .into_iter()
            .filter(|&side| pack.supports_dock(side))
            .collect()
    };
    let current_rect = || window_rect(&window).map_err(|_| "Không tìm được cửa sổ");
    #[cfg(target_os = "linux")]
    let win = release.map_or_else(current_rect, |rect| {
        let scale = monitor.scale_factor();
        let pos = tauri::LogicalPosition::new(rect.x, rect.y).to_physical::<i32>(scale);
        let size = LogicalSize::new(rect.w, rect.h).to_physical::<u32>(scale);
        Ok(Rect {
            x: pos.x,
            y: pos.y,
            w: size.width,
            h: size.height,
        })
    })?;
    #[cfg(not(target_os = "linux"))]
    let win = current_rect()?;
    #[cfg(target_os = "macos")]
    let (win, threshold) = (
        macos_geometry::point_rect(
            win,
            window
                .scale_factor()
                .map_err(|_| "Không đọc được tỉ lệ màn hình")?,
        ),
        24,
    );
    #[cfg(not(target_os = "macos"))]
    let threshold = (24.0 * monitor.scale_factor()).round() as i32;
    let target = monitor_dock_target(win, &monitor, &monitors, &available, threshold);
    if let Some((_, x, y)) = target {
        window
            .set_position(avatar_position(x, y))
            .map_err(|_| "Không di chuyển được cửa sổ")?;
    }
    let side = target.map(|(side, _, _)| side);
    let (updated, new_snap) = {
        let mut settings = shell.settings.lock().unwrap();
        let position = target.map_or((win.x, win.y), |(_, x, y)| (x, y));
        settings.prefs.record_avatar_position(position, true);
        let new_snap = side.is_some() && side != settings.prefs.docked;
        settings.prefs.docked = side;
        settings.changed();
        (settings.prefs.clone(), new_snap)
    };
    let growth = window.state::<Mutex<GrowthService>>();
    {
        let mut growth = growth.lock().unwrap();
        if new_snap {
            growth.arm_dock(shell.now());
        } else if side.is_none() {
            growth.invalidate_dock();
        }
    }
    sync_notices(window.app_handle());
    let _ = window.app_handle().emit(PREFS_EVENT, updated);
    Ok(target.map(|(_, x, y)| {
        // Keep the returned position in Tauri’s physical coordinate space.
        #[cfg(target_os = "macos")]
        {
            let pixels = tauri::LogicalPosition::new(f64::from(x), f64::from(y))
                .to_physical::<i32>(monitor.scale_factor());
            (pixels.x, pixels.y)
        }
        #[cfg(not(target_os = "macos"))]
        (x, y)
    }))
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
const DRAG_FRAME: Duration = Duration::from_millis(16);
static FLING_GENERATION: std::sync::LazyLock<drag::FlingGen> =
    std::sync::LazyLock::new(drag::FlingGen::default);

fn drag_policy(window: &WebviewWindow) -> (bool, bool) {
    let shell = window.state::<Shell>();
    let (click_through, reduced) = {
        let settings = shell.settings.lock().unwrap();
        (
            settings.prefs.click_through,
            shell.bubble.reduced(&settings.prefs),
        )
    };
    let visible =
        shell.avatar_visible.load(Ordering::Relaxed) && window.is_visible().unwrap_or(false);
    (visible && !click_through, reduced)
}

fn invalidate_native_drag() -> Option<u32> {
    let id = FLING_GENERATION.cancel();
    #[cfg(target_os = "linux")]
    x11_drag::cancel();
    id
}

fn cancel_native_drag(window: &WebviewWindow) {
    if let Some(id) = invalidate_native_drag() {
        let _ = window.emit_to("main", "u2ac://drag-cancelled", id);
    }
}

#[tauri::command]
fn drag_button(window: WebviewWindow, id: u32, pressed: bool) -> Result<(), &'static str> {
    require_window(&window, "main")?;
    if pressed {
        cancel_active_roam(window.app_handle());
        if !drag_policy(&window).0 {
            return Err(drag::DRAG_FAILED);
        }
        FLING_GENERATION.press(id);
        #[cfg(target_os = "linux")]
        x11_drag::stop_sampling();
    } else {
        FLING_GENERATION.release(id);
    }
    Ok(())
}

#[tauri::command]
fn start_drag(window: WebviewWindow, id: u32) -> Result<(), &'static str> {
    require_window(&window, "main")?;
    cancel_active_roam(window.app_handle());
    if !drag_policy(&window).0 {
        return Err(drag::DRAG_FAILED);
    }
    let result = FLING_GENERATION.start(
        id,
        |generation| {
            #[cfg(target_os = "linux")]
            let result = x11_drag::start(&window, id, generation);
            #[cfg(target_os = "macos")]
            let result = mac_drag::start(&window, id, generation);
            #[cfg(not(any(target_os = "linux", target_os = "macos")))]
            let result = {
                let _ = generation;
                Err(drag::DRAG_FAILED)
            };
            result
        },
        || {
            window
                .state::<Mutex<GrowthService>>()
                .lock()
                .unwrap()
                .invalidate_dock();
            let shell = window.state::<Shell>();
            let updated = {
                let mut settings = shell.settings.lock().unwrap();
                if on_drag_start(&mut settings.prefs) {
                    settings.changed();
                    Some(settings.prefs.clone())
                } else {
                    None
                }
            };
            if let Some(updated) = updated {
                sync_notices(window.app_handle());
                let _ = window.app_handle().emit(PREFS_EVENT, updated);
            }
        },
    );
    eprintln!("DRAG result={}", if result.is_ok() { "ok" } else { "err" });
    result
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn complete_drag(window: &WebviewWindow, generation: u32, id: u32, flung: bool) {
    if !FLING_GENERATION.complete(generation, id) {
        return;
    }
    if let Ok(position) = avatar_origin(&window.as_ref().window()) {
        save_avatar_position(&window.state::<Shell>(), position, true);
    }
    #[derive(Clone, Serialize)]
    struct Release {
        id: u32,
        flung: bool,
    }
    let _ = window.emit_to("main", "u2ac://drag-released", Release { id, flung });
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn apply_fling_frame(
    window: &WebviewWindow,
    generation: u32,
    id: u32,
    last: bool,
    move_window: impl FnOnce(),
) -> bool {
    use drag::FlingFrame;
    let (interactive, reduced) = drag_policy(window);
    match FLING_GENERATION.frame(generation, interactive, reduced) {
        FlingFrame::Stale => false,
        FlingFrame::Cancel => {
            cancel_native_drag(window);
            false
        }
        FlingFrame::Complete => {
            complete_drag(window, generation, id, false);
            false
        }
        FlingFrame::Move => {
            move_window();
            if last {
                complete_drag(window, generation, id, true);
            }
            !last
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn finish_drag(window: &WebviewWindow, generation: u32, id: u32, velocity: (f64, f64)) {
    if !FLING_GENERATION.is_current(generation) {
        return;
    }
    let (interactive, reduced) = drag_policy(window);
    if !interactive {
        cancel_native_drag(window);
        return;
    }
    let path = (|| {
        #[cfg(target_os = "linux")]
        let (work, start, size) = {
            let release = x11_drag::release_rect()?;
            let monitors = window.available_monitors().ok()?;
            let monitor = x11_drag::monitor_at_rect(window, release, &monitors)?;
            let area = work_rect(&monitor);
            let scale = monitor.scale_factor();
            let origin = PhysicalPosition::new(area.x, area.y).to_logical::<i32>(scale);
            let size = tauri::PhysicalSize::new(area.w, area.h).to_logical::<u32>(scale);
            (
                Rect {
                    x: origin.x,
                    y: origin.y,
                    w: size.width,
                    h: size.height,
                },
                (release.x, release.y),
                (release.w, release.h),
            )
        };
        #[cfg(target_os = "macos")]
        let (work, start, size) = {
            let monitor = window.current_monitor().ok()??;
            let win =
                macos_geometry::point_rect(window_rect(window).ok()?, window.scale_factor().ok()?);
            (mac_screen(&monitor).work, (win.x, win.y), (win.w, win.h))
        };
        Some(drag::fling_path(start, velocity, size, work, reduced))
    })()
    .unwrap_or_default();
    if path.is_empty() {
        complete_drag(window, generation, id, false);
    } else {
        #[cfg(target_os = "linux")]
        x11_drag::play_fling(window, generation, id, path);
        #[cfg(target_os = "macos")]
        mac_drag::play_fling(window, generation, id, path);
    }
}

const POSE_MENU_PREFIX: &str = "pose-menu:";

#[tauri::command]
fn show_pose_menu(
    window: WebviewWindow,
    rose3d: Option<bool>,
    shell: tauri::State<'_, Shell>,
) -> Result<(), &'static str> {
    require_window(&window, "main")?;
    let (items, extras) = match &*shell.pack.lock().unwrap() {
        PackOutput::Loaded { view, selectable } => (
            view.interactions.menu.clone(),
            *selectable && view.id == BUNDLED_ID && rose3d == Some(true),
        ),
        PackOutput::Missing { .. } => (vec![], false),
    };
    let fail = |_| "Không mở được menu nhân vật";
    let menu = Menu::new(window.app_handle()).map_err(fail)?;
    for item in items {
        let entry = MenuItem::with_id(
            window.app_handle(),
            format!("{POSE_MENU_PREFIX}{}", item.id),
            item.label,
            true,
            None::<&str>,
        )
        .map_err(fail)?;
        menu.append(&entry).map_err(fail)?;
    }
    if extras {
        for (id, label) in [
            ("high-five", "Đập tay"),
            ("drum-demo", "Gõ nhịp cùng Rose"),
            ("hum", "Ngân nga"),
            ("sway", "Nhún theo nhịp"),
        ] {
            let entry = MenuItem::with_id(
                window.app_handle(),
                format!("{POSE_MENU_PREFIX}{id}"),
                label,
                true,
                None::<&str>,
            )
            .map_err(fail)?;
            menu.append(&entry).map_err(fail)?;
        }
    }
    let notebook = MenuItem::with_id(
        window.app_handle(),
        notebook::MENU_ID,
        "Sổ tay",
        true,
        None::<&str>,
    )
    .map_err(fail)?;
    menu.append(&notebook).map_err(fail)?;
    let result = window.popup_menu(&menu);
    eprintln!(
        "POSE_MENU result={}",
        if result.is_ok() { "ok" } else { "err" }
    );
    result.map_err(fail)
}

fn dispatch_menu_event(id: &str, open_notebook: impl FnOnce(), other: impl FnOnce(&str)) {
    if id == notebook::MENU_ID {
        open_notebook();
    } else {
        other(id);
    }
}

fn pose_menu_event(app: &AppHandle, id: &str) -> bool {
    let Some(item) = id.strip_prefix(POSE_MENU_PREFIX) else {
        return false;
    };
    eprintln!("POSE_MENU pick={item}");
    let _ = app.emit_to("main", "u2ac://pose-menu", item.to_string());
    true
}

#[tauri::command]
fn report_click(window: WebviewWindow, shell: tauri::State<'_, Shell>) -> Result<(), &'static str> {
    require_window(&window, "main")?;
    cancel_active_roam(window.app_handle());
    eprintln!("CLICK {}", shell.clicks.fetch_add(1, Ordering::Relaxed) + 1);
    Ok(())
}

fn set_click_through(app: &AppHandle, value: Option<bool>) {
    if let Some(window) = app.get_webview_window("main") {
        let shell = app.state::<Shell>();
        let next = value.unwrap_or_else(|| !shell.settings.lock().unwrap().prefs.click_through);
        if window.set_ignore_cursor_events(next).is_ok() {
            if next {
                cancel_active_roam(app);
                cancel_native_drag(&window);
            }
            let updated = {
                let mut settings = shell.settings.lock().unwrap();
                settings.prefs.click_through = next;
                settings.changed();
                settings.prefs.clone()
            };
            if next {
                let _ = shell.bubble.hard_hide();
            }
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

#[derive(Debug, PartialEq, Eq)]
enum ViewSource {
    Snapshot,
    BundledDirect,
    Missing,
}

fn view_source(snapshots: bool, selected: bool, bundled: bool) -> ViewSource {
    match (snapshots, selected, bundled) {
        (true, true, _) => ViewSource::Snapshot,
        (false, _, true) => ViewSource::BundledDirect,
        _ => ViewSource::Missing,
    }
}

fn recover_with_retry(dir: &Path, timeout: Duration) -> Option<&'static str> {
    let start = Instant::now();
    loop {
        match recover(dir) {
            Ok(()) => return None,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                let remaining = timeout.saturating_sub(start.elapsed());
                if remaining.is_zero() {
                    return Some(
                        "Một lần nhập gói khác đang chạy; gói nhân vật có thể chưa cập nhật",
                    );
                }
                thread::sleep(remaining.min(Duration::from_millis(100)));
            }
            Err(_) => return Some("Không khôi phục được gói nhân vật"),
        }
    }
}

fn load_pack(
    window: &WebviewWindow,
    prefs: &Prefs,
    data_dir: Option<&Path>,
    bundled: Result<ValidPack, Vec<PackError>>,
    snapshots: Option<&PackSnapshots>,
    mut warnings: Vec<String>,
) -> PackOutput {
    let env_dir = env::var_os("U2AC_PACK_DIR").map(PathBuf::from);
    let bundled_dir = bundled.as_ref().ok().map(|pack| pack.dir.clone());
    let selected = if snapshots.is_some() {
        packs::select_pack_with_bundled(
            env_dir.as_deref(),
            data_dir.unwrap_or(Path::new("")),
            prefs.active_pack.as_deref().filter(|_| data_dir.is_some()),
            || bundled,
        )
    } else {
        warnings.push(ASSET_ERROR.into());
        packs::select_pack_with_bundled(None, Path::new(""), None, || bundled)
    };
    let (pack, pack_warnings) = match selected {
        Ok(selected) => selected,
        Err(pack_warnings) => {
            warnings.extend(pack_warnings);
            return PackOutput::Missing { warnings };
        }
    };
    let override_selected = snapshots.is_some() && env_dir.is_some() && pack_warnings.is_empty();
    warnings.extend(pack_warnings);
    let is_bundled = bundled_dir.as_deref() == Some(pack.dir.as_path());
    let view = match view_source(snapshots.is_some(), true, is_bundled) {
        ViewSource::Snapshot => snapshots
            .unwrap()
            .prepare_view(&pack, |snapshot| register_snapshot_view(window, snapshot)),
        ViewSource::BundledDirect => register_snapshot_view(window, &pack),
        ViewSource::Missing => Err(ASSET_ERROR),
    };
    match view {
        Ok(mut view) => {
            view.warnings = warnings;
            if env::var("U2AC_TEST_CONTROL").as_deref() == Ok("1") {
                let source = if override_selected {
                    "override"
                } else if is_bundled {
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
            PackOutput::Loaded {
                view,
                selectable: !override_selected || is_bundled,
            }
        }
        Err(reason) => {
            warnings.push(reason.into());
            PackOutput::Missing { warnings }
        }
    }
}

fn register_snapshot_view(
    window: &WebviewWindow,
    pack: &ValidPack,
) -> Result<PackView, &'static str> {
    let version = PACK_VERSION.fetch_add(1, Ordering::Relaxed);
    let urls = pack
        .asset_files()
        .map(|path| {
            window
                .convert_file_src(path, None)
                .map(|url| (path.clone(), packs::asset_url(path, url, version)))
        })
        .collect::<tauri::Result<HashMap<_, _>>>()
        .map_err(|_| ASSET_ERROR)?;
    let scope = window.app_handle().asset_protocol_scope();
    // Voice grants are added individually when a line is actually spoken.
    for path in urls
        .keys()
        .filter(|path| path.extension().is_none_or(|ext| ext != "mp3"))
    {
        scope.allow_file(path).map_err(|_| ASSET_ERROR)?;
    }
    // Do not revoke old grants: the outgoing view may still be decoding an image.
    Ok(packs::pack_view(pack, |path| urls[path].clone()))
}

enum PackAction {
    Select(String),
    Import(Option<FilePath>),
}

fn pack_menu_event(app: &AppHandle, id: &str) {
    let shell = app.state::<Shell>();
    let tray = &shell.character_tray;
    if tray.busy.swap(true, Ordering::Relaxed) {
        let selected = shell.selected_pack();
        tray.restore_checks(selected.as_deref(), None);
        return;
    }
    // `busy` rejects overlapping actions. The import row is never disabled on its own:
    // On GNOME AppIndicator the import row can stay grey after it is re-enabled.
    let _ = tray.menu.set_enabled(false);
    if id == IMPORT_PACK {
        let handle = app.clone();
        app.dialog()
            .file()
            .set_title("Chọn thư mục gói nhân vật")
            .pick_folder(move |selected| {
                run_pack_action(handle, PackAction::Import(selected));
            });
    } else if let Some(id) = id.strip_prefix(PACK_ITEM_PREFIX) {
        run_pack_action(app.clone(), PackAction::Select(id.to_owned()));
    }
}

struct PackActionOutcome {
    result: Result<PackView, Vec<String>>,
    entries: Option<Vec<PackEntry>>,
    invalid_target: Option<String>,
}

fn execute_pack_action(
    action: PackAction,
    characters: Option<&Path>,
    bundled: &Path,
    bundled_entry: &mut Option<PackEntry>,
    snapshots: Option<&PackSnapshots>,
    register: impl FnOnce(&ValidPack) -> Result<PackView, &'static str>,
    save: impl FnOnce(&PackView) -> Result<(), &'static str>,
) -> Option<PackActionOutcome> {
    if matches!(&action, PackAction::Import(None)) {
        return None;
    }
    let mut invalid_target = None;
    let result = if let Some(snapshots) = snapshots {
        let prepare = |pack: &ValidPack| {
            snapshots.prepare_view(pack, |snapshot| {
                let view = register(snapshot)?;
                save(&view)?;
                Ok(view)
            })
        };
        match action {
            PackAction::Import(selected) => {
                packs::install_selected_folder(selected, characters, prepare)?
            }
            PackAction::Select(id) => {
                let candidate = if id == BUNDLED_ID {
                    // Cached metadata is only for menu rebuilds, never for activation.
                    let validated = packs::revalidate(bundled);
                    *bundled_entry = validated.as_ref().ok().map(packs::menu_entry);
                    Some(validated)
                } else {
                    characters.map(|dir| packs::switch_target(dir, &id))
                };
                let candidate = match candidate {
                    // Only source validation can invalidate a tray row, not view preparation.
                    Some(result) => result.inspect_err(|_| invalid_target = Some(id)),
                    None => Err(vec![PACK_DIR_ERROR.into()]),
                };
                candidate.and_then(|pack| prepare(&pack).map_err(|reason| vec![reason.into()]))
            }
        }
    } else {
        Err(vec![ASSET_ERROR.into()])
    };
    Some(PackActionOutcome {
        entries: result
            .is_ok()
            .then(|| packs::menu_entries(characters, bundled_entry.as_ref())),
        result,
        invalid_target,
    })
}

fn run_pack_action(app: AppHandle, action: PackAction) {
    thread::spawn(move || {
        let shell = app.state::<Shell>();
        let tray = &shell.character_tray;
        let imported = matches!(&action, PackAction::Import(_));
        let Some(outcome) = execute_pack_action(
            action,
            tray.characters.as_deref(),
            &tray.bundled,
            &mut tray.bundled_entry.lock().unwrap(),
            shell.pack_snapshots.as_ref(),
            |snapshot| {
                let window = app
                    .get_webview_window("main")
                    .ok_or("Không có cửa sổ nhân vật")?;
                register_snapshot_view(&window, snapshot)
            },
            |view| {
                let path = shell.settings.lock().unwrap().path.clone();
                let active = (view.id != BUNDLED_ID).then_some(view.id.as_str());
                const SAVE_ERROR: &str = "Không lưu được gói đã chọn";
                prefs::save_active_pack(&path.ok_or(SAVE_ERROR)?, active).map_err(|_| SAVE_ERROR)
            },
        ) else {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                let shell = handle.state::<Shell>();
                let tray = &shell.character_tray;
                let selected = shell.selected_pack();
                tray.restore_checks(selected.as_deref(), None);
                tray.end_action();
            });
            return;
        };
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            finish_pack_action(
                &handle,
                imported,
                outcome.result,
                outcome.entries.as_deref(),
                outcome.invalid_target.as_deref(),
            );
        });
    });
}

fn finish_pack_action(
    app: &AppHandle,
    imported: bool,
    result: Result<PackView, Vec<String>>,
    entries: Option<&[PackEntry]>,
    invalid: Option<&str>,
) {
    let shell = app.state::<Shell>();
    let tray = &shell.character_tray;
    let notice = packs::publish_switch(imported, result, |view| {
        cancel_active_roam(app);
        let _ = shell.bubble.hard_hide();
        let active_pack = (view.id != BUNDLED_ID).then(|| view.id.clone());
        let output = PackOutput::Loaded {
            view,
            selectable: true,
        };
        let updated = {
            let mut settings = shell.settings.lock().unwrap();
            settings.prefs.active_pack = active_pack;
            if clear_unsupported_dock(&mut settings.prefs, &output) {
                settings.changed();
                Some(settings.prefs.clone())
            } else {
                None
            }
        };
        {
            let growth = app.state::<Mutex<GrowthService>>();
            let mut growth = growth.lock().unwrap();
            *shell.pack.lock().unwrap() = output.clone();
            growth.pack_changed();
        }
        if let Some(main) = app.get_webview_window("main") {
            update_speech(&main);
        }
        // Flush the renderer's old-pack intents before a prefs update can pump speech.
        let _ = app.emit(PACK_EVENT, output);
        if let Some(prefs) = updated {
            let _ = app.emit(PREFS_EVENT, prefs);
        }
    });
    *tray.notice.lock().unwrap() = Some(notice);
    let selected = shell.selected_pack();
    let selected = selected.as_deref();
    if let Some(entries) = entries {
        if tray.rebuild(app, entries, selected).is_err() {
            eprintln!("Không cập nhật được menu Nhân vật");
            tray.restore_checks(selected, None);
        }
    } else {
        // Native rows toggle before the event; a refused action keeps the previous selection.
        tray.restore_checks(selected, invalid);
    }
    tray.end_action();
    refresh_status(app);
}

fn pack_row_checked(row: &str, selected: Option<&str>) -> bool {
    row.strip_prefix(PACK_ITEM_PREFIX)
        .is_some_and(|id| Some(id) == selected)
}

fn pack_row_state(row: &str, selected: Option<&str>, invalid: Option<&str>) -> Option<bool> {
    if pack_row_checked(row, invalid) {
        return None;
    }
    Some(pack_row_checked(row, selected))
}

fn tray_label(text: &str) -> String {
    text.replace(char::is_control, " ").replace('&', "&&")
}

fn refresh_status(app: &AppHandle) {
    let shell = app.state::<Shell>();
    let save_warning = app
        .state::<Mutex<GrowthService>>()
        .lock()
        .unwrap()
        .save_warning;
    let mut text = {
        let presentation = shell.presentation.lock().unwrap();
        let pack = shell.pack.lock().unwrap();
        let notice = shell.character_tray.notice.lock().unwrap();
        status_text(
            presentation.0.last_error(),
            pack.warnings(),
            notice.as_deref(),
        )
    };
    if save_warning {
        text.push_str(" · ");
        text.push_str(GROWTH_SAVE_WARNING);
    }
    let _ = shell.status.set_text(tray_label(&text));
}

fn status_text(error: Option<&str>, warnings: &[String], pack_notice: Option<&str>) -> String {
    let connection = match error {
        Some(reason) => format!("Không mở được cổng sự kiện: {reason}"),
        None => "Đang nghe sự kiện".into(),
    };
    std::iter::once(connection.as_str())
        .chain(warnings.iter().map(String::as_str))
        .chain(pack_notice)
        .collect::<Vec<_>>()
        .join(" · ")
}

fn update_speech(main: &WebviewWindow) {
    let app = main.app_handle();
    let shell = app.state::<Shell>();
    let address = shell
        .pack
        .lock()
        .unwrap()
        .dialogue()
        .map(|d| d.address.clone());
    let prefs = shell.settings.lock().unwrap().prefs.clone();
    if shell.bubble.set_enabled(main, address.is_some()).is_err() {
        eprintln!("Không tạo hoặc đóng được cửa sổ lời thoại");
    }
    if shell
        .speech_tray
        .rebuild(app, address.as_ref(), &prefs)
        .is_err()
    {
        eprintln!("Không cập nhật được menu Lời thoại");
    }
}

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir().ok();
    let characters = data_dir.as_ref().map(|dir| dir.join("characters"));
    let recovery_warning = characters
        .as_deref()
        .and_then(|dir| recover_with_retry(dir, Duration::from_secs(10)));
    let path = app
        .path()
        .app_config_dir()
        .ok()
        .map(|path| path.join("prefs.json"));
    let (mut settings, mut warnings) = Settings::load(path);
    if let Some(warning) = recovery_warning {
        warnings.push(warning.into());
    }
    let bundled = app
        .path()
        .resource_dir()
        .map(|path| path.join("resources").join(BUNDLED_ID))
        .unwrap_or_default();
    let main = app
        .get_webview_window("main")
        .ok_or_else(|| io::Error::other("Không có cửa sổ nhân vật"))?;
    let pack_snapshots = data_dir
        .as_deref()
        .and_then(|dir| PackSnapshots::new(dir).ok());
    let validated_bundle = validate_dir(&bundled);
    let bundled_entry = validated_bundle.as_ref().ok().map(packs::menu_entry);
    let pack = load_pack(
        &main,
        &settings.prefs,
        data_dir.as_deref(),
        validated_bundle,
        pack_snapshots.as_ref(),
        warnings,
    );
    // Return the pack decoders' temporary buffers to the OS before showing the avatar.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
    let old_prefs = settings.prefs.clone();
    clear_unsupported_dock(&mut settings.prefs, &pack);
    let monitors = main.available_monitors()?;
    #[cfg(target_os = "macos")]
    let saved_monitor = {
        let screens: Vec<_> = monitors.iter().map(mac_screen).collect();
        macos_geometry::restore_screen(&mut settings.prefs, &screens).map(|i| &monitors[i])
    };
    #[cfg(not(target_os = "macos"))]
    let saved_monitor = settings.prefs.x.zip(settings.prefs.y).and_then(|(x, y)| {
        monitors
            .iter()
            .find(|m| monitor_rect(m).contains(Rect { x, y, w: 1, h: 1 }))
    });
    let monitor = match saved_monitor {
        Some(monitor) => Some(monitor.clone()),
        None => main
            .primary_monitor()?
            .or_else(|| monitors.first().cloned()),
    };
    let roam = RoamState::default();
    if let Some(monitor) = monitor {
        #[cfg(target_os = "macos")]
        let (work, scale) = (mac_screen(&monitor).work, 1.0);
        #[cfg(not(target_os = "macos"))]
        let (work, scale) = (work_rect(&monitor), monitor.scale_factor());
        let (size, position) = startup_geometry(&mut settings.prefs, work, scale, |win, side| {
            saved_monitor.is_some()
                && monitor_dock_target(win, &monitor, &monitors, &[side], 2).is_some()
        });
        resize_avatar(&main, size)?;
        // A hidden window can still have the initial monitor's backing scale here.
        main.set_position(avatar_position(position.x, position.y))?;
        settings.prefs.home.get_or_insert((position.x, position.y));
        #[cfg(target_os = "macos")]
        if settings.prefs.x.zip(settings.prefs.y).is_some() {
            settings.prefs.position_in_points = true;
        }
    } else {
        settings.prefs.docked = None;
        let side = 320.0 * settings.prefs.scale;
        resize_avatar(&main, LogicalSize::new(side, side))?;
        main.center()?;
        if let Ok(position) = avatar_origin(&main.as_ref().window()) {
            let home = settings.prefs.avatar_home(position);
            settings.prefs.home.get_or_insert(home);
        }
    }
    if settings.prefs != old_prefs {
        settings.changed();
    }
    let prefs = &settings.prefs;
    notice::create_notice_window(&main)?;
    let mut runtime = Runtime::new(0);
    let initial = runtime.tick(0).expect("first snapshot");
    log_snapshot(&initial);
    let inbox = runtime.event_inbox();
    app.manage(Mutex::new(GrowthService::open_app_data(
        data_dir.as_deref(),
        local_time(),
        inbox.now_ms(),
    )));
    let notebook = MenuItem::with_id(app, notebook::MENU_ID, "Sổ tay", true, None::<&str>)?;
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
    let keyboard_on = prefs.keyboard_mode;
    let keyboard = keyboard::KeyboardTray::new(app.handle(), keyboard_on)?;
    let size_menu = Submenu::new(app, "Kích cỡ", true)?;
    let sizes = SIZES
        .iter()
        .enumerate()
        .map(|(index, (_, id, label))| {
            CheckMenuItem::with_id(
                app,
                *id,
                *label,
                true,
                index == size_index(prefs.scale),
                None::<&str>,
            )
        })
        .collect::<tauri::Result<Vec<_>>>()?;
    for item in &sizes {
        size_menu.append(item)?;
    }
    let status = MenuItem::with_id(app, "status", "Đang mở cổng sự kiện", false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>)?;
    let pack_entries = packs::menu_entries(characters.as_deref(), bundled_entry.as_ref());
    let character_tray = CharacterTray {
        menu: Submenu::new(app, "Nhân vật", true)?,
        import: MenuItem::with_id(app, IMPORT_PACK, "Nhập gói…", true, None::<&str>)?,
        characters,
        bundled,
        bundled_entry: Mutex::new(bundled_entry),
        busy: AtomicBool::new(false),
        notice: Mutex::new(None),
    };
    character_tray.rebuild(app.handle(), &pack_entries, pack.selected_id())?;
    let speech_tray = bubble::SpeechTray::new(app.handle())?;
    let proactive_tray = proactive_tray::ProactiveTray::new(app.handle(), prefs.proactive_level)?;
    let extended = extended_desktop::Extended::new(app.handle(), prefs)?;
    let menu = Menu::with_items(
        app,
        &[
            &click,
            &visibility,
            &preview,
            &notebook,
            &motion,
            &keyboard.mode,
            &keyboard.focus,
            &size_menu,
            &character_tray.menu,
            &speech_tray.menu,
            &proactive_tray.menu,
            &extended.menu,
            &status,
            &quit,
        ],
    )?;
    app.manage(Shell {
        inbox: inbox.clone(),
        presentation: Mutex::new((runtime, initial)),
        pack: Mutex::new(pack),
        pack_snapshots,
        character_tray,
        status,
        settings: Mutex::new(settings),
        motion,
        sizes,
        keyboard,
        clicks: AtomicU64::new(0),
        avatar_visible: AtomicBool::new(false),
        bubble: bubble::Bubble::default(),
        speech_tray,
        proactive_tray,
        roam,
        extended,
        #[cfg(target_os = "linux")]
        resize_position: Mutex::new(None),
    });
    update_speech(&main);
    refresh_status(app.handle());
    app.state::<Shell>()
        .keyboard
        .apply(app.handle(), keyboard_on);
    let icon = app
        .default_window_icon()
        .ok_or_else(|| io::Error::other("Không có biểu tượng khay"))?;
    TrayIconBuilder::new()
        .icon(icon.clone())
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "click" => set_click_through(app, None),
            keyboard::MODE_ITEM => keyboard::toggle(app),
            keyboard::FOCUS_ITEM => keyboard::focus_avatar(app),
            "visibility" => {
                if let Some(window) = app.get_webview_window("main") {
                    let visible = app.state::<Shell>().avatar_visible.load(Ordering::Relaxed);
                    let _ = set_avatar_visibility(app, &window, !visible);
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
            id if SIZES.iter().any(|(_, row, _)| *row == id) => {
                if let Some((scale, _, _)) = SIZES.iter().find(|(_, row, _)| *row == id) {
                    apply_scale(app, *scale);
                }
            }
            "quit" => {
                app.state::<Shell>()
                    .settings
                    .lock()
                    .unwrap()
                    .save_if_due(true);
                app.exit(0);
            }
            id if id == IMPORT_PACK || id.starts_with(PACK_ITEM_PREFIX) => pack_menu_event(app, id),
            id if id.starts_with("proactive:") => {
                let previous = app
                    .state::<Shell>()
                    .settings
                    .lock()
                    .unwrap()
                    .prefs
                    .proactive_level;
                proactive_tray::ProactiveTray::handle_event(app, id);
                let current = app
                    .state::<Shell>()
                    .settings
                    .lock()
                    .unwrap()
                    .prefs
                    .proactive_level;
                if current != previous {
                    if current == ProactiveLevel::Off {
                        cancel_active_roam(app);
                    } else {
                        app.state::<Shell>().roam.invalidate_preparation();
                    }
                }
            }
            id if extended_desktop::tray_event(app, id) => (),
            id => bubble::SpeechTray::handle_event(app, id),
        })
        .build(app)?;

    // Map only after GTK has applied the frameless window configuration.
    set_avatar_visibility(app.handle(), &main, true)?;
    let (status_tx, statuses) = mpsc::channel();
    let (control_tx, controls) = mpsc::channel();
    let bound_app = app.handle().clone();
    ingress::spawn_with_owned_socket(
        ingress::socket_path(),
        inbox,
        status_tx,
        Some(control_tx),
        move |socket| {
            extended_desktop::on_bound(&bound_app, socket);
        },
    );
    let handle = app.handle().clone();
    let mut next_idle_sample_ms = 0;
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
        let ingress_status = statuses.try_iter().last();
        let status_changed = ingress_status.is_some();
        let notebook_open = handle.get_webview_window(notebook::LABEL).is_some();
        let (snapshot, presentation_changed, notices, update, warning_changed, hook_stamp) = {
            let state = handle.state::<Mutex<GrowthService>>();
            let mut growth = state.lock().unwrap();
            if growth.exiting {
                break;
            }
            let monotonic_ms = shell.now();
            let wall = local_time();
            let (snapshot, changed, notices, hook_stamp) = {
                let mut presentation = shell.presentation.lock().unwrap();
                if let Some(incoming) = ingress_status {
                    presentation.0.on_status(incoming);
                }
                let snapshot =
                    presentation
                        .0
                        .tick_with_accepted(monotonic_ms, |event, received_ms| {
                            growth
                                .on_accepted(event, receipt_time(wall, monotonic_ms, received_ms));
                        });
                let changed = snapshot.as_ref().is_some_and(|snapshot| {
                    (presentation.1.state, presentation.1.source)
                        != (snapshot.state, snapshot.source)
                });
                if let Some(snapshot) = &snapshot {
                    presentation.1 = snapshot.clone();
                }
                (
                    snapshot,
                    changed,
                    presentation.0.notices(shell.now()),
                    presentation.0.hook_stamp(),
                )
            };
            growth.advance(
                wall,
                monotonic_ms,
                shell.avatar_visible.load(Ordering::Relaxed),
            );
            let warning_before = growth.save_warning;
            growth.flush(monotonic_ms, false);
            (
                snapshot,
                changed,
                notices,
                growth.take_update(notebook_open),
                warning_before != growth.save_warning,
                hook_stamp,
            )
        };
        if status_changed || warning_changed {
            let app = handle.clone();
            let _ = handle.run_on_main_thread(move || refresh_status(&app));
        }
        if snapshot.is_some() || update.is_some() {
            if snapshot
                .as_ref()
                .is_some_and(|snapshot| require_agent_available(snapshot).is_err())
            {
                cancel_active_roam(&handle);
            }
            if let Some(snapshot) = snapshot.as_ref().filter(|_| presentation_changed) {
                log_snapshot(snapshot);
            }
            let app = handle.clone();
            let _ = handle.run_on_main_thread(move || {
                let shell = app.state::<Shell>();
                let queued_features = shell
                    .presentation
                    .lock()
                    .unwrap()
                    .0
                    .queued_hook_features(hook_stamp);
                if let Some(mut snapshot) = snapshot {
                    extended_desktop::mask_snapshot(&mut snapshot, queued_features);
                    if bubble::attention(&snapshot) {
                        let _ = app.state::<Shell>().bubble.hard_hide();
                    }
                    let _ = app.emit_to("main", SNAPSHOT_EVENT, snapshot);
                }
                if let Some(mut update) = update {
                    // A reset/import or pack replacement may have run while this was queued.
                    let state = app.state::<Mutex<GrowthService>>();
                    let growth = state.lock().unwrap();
                    if !growth.is_current_publication(&update) {
                        return;
                    }
                    growth.filter_outdated_update(&mut update, !queued_features.prompt_topics);
                    drop(growth);
                    publish_growth(&app, &update);
                }
            });
        }
        if let Some((target, name, payload)) = notice_change_event(notices) {
            let _ = handle.emit_to(target, name, payload);
            let app = handle.clone();
            let _ = handle.run_on_main_thread(move || sync_notices(&app));
        }
        let monotonic_ms = shell.now();
        if monotonic_ms >= next_idle_sample_ms {
            next_idle_sample_ms = monotonic_ms.saturating_add(GROWTH_IDLE_SAMPLE_MS);
            let app = handle.clone();
            let _ = handle.run_on_main_thread(move || observe_growth_idle(&app));
        }
        extended_desktop::weather_tick(&handle);
        shell.settings.lock().unwrap().save_if_due(false);
    });
    Ok(())
}

fn observe_growth_idle(app: &AppHandle) {
    // Native platform observation is independent of speech, pack, and attention.
    let observed = app
        .get_webview_window("main")
        .as_ref()
        .and_then(platform_idle_ms);
    let shell = app.state::<Shell>();
    let state = app.state::<Mutex<GrowthService>>();
    let mut growth = state.lock().unwrap();
    if !growth.exiting {
        growth.observe_idle(observed, shell.now(), local_time());
    }
}

fn publish_growth(app: &AppHandle, update: &GrowthSummary) {
    for label in ["main", notebook::LABEL] {
        if let Some(window) = app.get_webview_window(label) {
            let _ = dispatch_document_event(&window, GROWTH_EVENT, update);
        }
    }
}

fn dispatch_document_event(
    window: &WebviewWindow,
    event: &'static str,
    payload: &impl serde::Serialize,
) -> tauri::Result<()> {
    // Tauri's event bus also matches Any listeners in unrelated windows.
    let payload = serde_json::to_string(payload)?;
    window.eval(format!(
        "document.dispatchEvent(new CustomEvent('{event}', {{detail: {payload}}}));"
    ))
}

/// WebKitGTK settings that cut ~10 MiB PSS for the character window (see PERFORMANCE.md);
/// a value the user already set wins.
#[cfg(target_os = "linux")]
fn webkit_memory_env(is_set: impl Fn(&str) -> bool) -> Vec<(&'static str, &'static str)> {
    [
        ("WEBKIT_DISABLE_DMABUF_RENDERER", "1"),
        ("JSC_useJIT", "false"),
    ]
    .into_iter()
    .filter(|(name, _)| !is_set(name))
    .collect()
}

#[derive(Debug, PartialEq, Eq)]
enum ClosePolicy {
    HideAvatar,
    DestroyNotebook,
    DestroyChild,
}

fn close_policy(label: &str) -> ClosePolicy {
    match label {
        "main" => ClosePolicy::HideAvatar,
        notebook::LABEL => ClosePolicy::DestroyNotebook,
        _ => ClosePolicy::DestroyChild,
    }
}

fn main() -> tauri::Result<()> {
    // Everything the app creates (its dirs, prefs, the webview's data dir) stays private,
    // whatever the user's umask: u2ac-setup refuses a group-writable data dir it does not own.
    unsafe { libc::umask(0o077) };
    // Before any thread starts; WebKit's helper processes inherit these.
    #[cfg(target_os = "linux")]
    for (name, value) in webkit_memory_env(|name| std::env::var_os(name).is_some()) {
        std::env::set_var(name, value);
    }
    let builder = tauri::Builder::default()
        .manage(notebook::PendingTab::default())
        .plugin(tauri_plugin_dialog::init());
    #[cfg(not(target_os = "linux"))]
    let builder = builder.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    builder
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            get_notices,
            get_pack_view,
            get_prefs,
            preview_pose,
            play_demo,
            set_reduced_motion,
            roam,
            cancel_roam,
            prepare_roam,
            start_prepared_roam,
            open_games,
            notebook::take_notebook_tab,
            drag_button,
            start_drag,
            dock_on_drop,
            keyboard::nudge_window,
            keyboard::release_focus,
            report_click,
            show_pose_menu,
            bubble::show_bubble,
            bubble::hide_bubble,
            bubble::get_user_idle_ms,
            bubble::get_avatar_visible,
            bubble::set_bubble_system_motion,
            bubble::try_dialogue,
            extended_desktop::set_extended_feature,
            extended_desktop::search_weather_city,
            extended_desktop::select_weather_city,
            extended_desktop::set_voice_volume,
            extended_desktop::get_weather,
            growth_commands::get_growth_summary,
            growth_commands::growth_event,
            growth_commands::get_growth_notebook,
            growth_commands::signin,
            growth_commands::claim_quest,
            growth_commands::set_growth_nickname,
            growth_commands::game_start,
            growth_commands::game_result,
            growth_commands::export_growth,
            growth_commands::preview_growth_import,
            growth_commands::import_growth,
            growth_commands::reset,
        ])
        .on_menu_event(|app, event| {
            dispatch_menu_event(
                event.id().as_ref(),
                || {
                    if notebook::open_notebook_at(app, None).is_err() {
                        eprintln!("Không mở được Sổ tay");
                    }
                },
                |id| {
                    pose_menu_event(app, id);
                },
            );
        })
        .on_window_event(|window, event| {
            let policy = close_policy(window.label());
            if policy == ClosePolicy::DestroyNotebook
                && matches!(
                    event,
                    WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed
                )
            {
                if matches!(event, WindowEvent::Destroyed) {
                    window.state::<notebook::PendingTab>().clear();
                }
                extended_desktop::set_notebook_open(window.app_handle(), false);
                window
                    .state::<Mutex<GrowthService>>()
                    .lock()
                    .unwrap()
                    .close_notebook();
            }
            if policy == ClosePolicy::HideAvatar {
                match event {
                    WindowEvent::Focused(focused) => keyboard::on_focus(window, *focused),
                    WindowEvent::Moved(_) => {
                        if let Some(shell) = window
                            .try_state::<Shell>()
                            .filter(|shell| !shell.roam.is_playing())
                        {
                            // A queued Moved payload can precede the position already saved at arrival.
                            if let Ok(position) = avatar_origin(window) {
                                save_avatar_position(&shell, position, false);
                            }
                        }
                        sync_notices(window.app_handle());
                    }
                    #[cfg(target_os = "linux")]
                    WindowEvent::Resized(size) => {
                        if let Some(shell) = window.try_state::<Shell>() {
                            let mut pending = shell.resize_position.lock().unwrap();
                            if let Some((_, position)) =
                                pending.take_if(|(expected, _)| *expected == *size)
                            {
                                drop(pending);
                                let _ = window.set_position(position);
                            }
                        }
                        sync_notices(window.app_handle());
                    }
                    #[cfg(not(target_os = "linux"))]
                    WindowEvent::Resized(_) => sync_notices(window.app_handle()),
                    WindowEvent::ScaleFactorChanged { .. } => {
                        sync_notices(window.app_handle());
                    }
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        let app = window.app_handle();
                        if let Some(main) = app.get_webview_window("main") {
                            let _ = set_avatar_visibility(app, &main, false);
                        }
                    }
                    _ => (),
                }
            }
        })
        .setup(setup)
        .build(tauri::generate_context!())?
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                let shell = app.state::<Shell>();
                {
                    let state = app.state::<Mutex<GrowthService>>();
                    let mut growth = state.lock().unwrap();
                    growth.exiting = true;
                    extended_desktop::shutdown(&shell);
                    growth.advance(local_time(), shell.now(), false);
                    growth.flush(shell.now(), true);
                }
                if let Some(snapshots) = &shell.pack_snapshots {
                    snapshots.cleanup();
                }
            }
        });
    Ok(())
}

#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod common;

#[cfg(test)]
mod tests {
    use super::{common::TestDir, Settings};
    use std::fs;

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_roam_arrival_matches_gtk_integer_logical_position() {
        let expected = super::linux_applied_position((103, 203), 2.0);
        assert_eq!(expected, (104, 204));
        assert_eq!(
            super::roam_arrival(expected, Some(expected), false),
            super::Arrival::Arrived(expected)
        );
    }

    #[test]
    fn notebook_menu_selection_dispatches_open_and_other_ids_do_not() {
        use std::cell::RefCell;
        let calls = RefCell::new(Vec::new());
        for id in ["open-notebook", "pose-menu:feed", "other"] {
            super::dispatch_menu_event(
                id,
                || calls.borrow_mut().push("open".to_string()),
                |id| calls.borrow_mut().push(format!("pose:{id}")),
            );
        }
        assert_eq!(
            calls.into_inner(),
            ["open", "pose:pose-menu:feed", "pose:other"]
        );
    }

    #[test]
    fn child_close_does_not_stop_the_runtime() {
        use super::{close_policy, ClosePolicy};
        assert_eq!(close_policy("preview"), ClosePolicy::DestroyChild);
        assert_eq!(close_policy("notebook"), ClosePolicy::DestroyNotebook);
        assert_eq!(close_policy("main"), ClosePolicy::HideAvatar);
    }

    #[test]
    fn growth_command_guards_reject_other_windows() {
        use super::growth_commands::authorize;
        assert!(authorize("main", "export").is_err());
        assert!(authorize("notebook", "growth_event").is_err());
        assert!(authorize("bubble", "get_growth_notebook").is_err());
        assert!(authorize("main", "get_growth_summary").is_ok());
        assert!(authorize("notebook", "export").is_ok());
        assert!(authorize("notebook", "unknown").is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires a disposable Xvfb display; run with xvfb-run -a"]
    fn private_delivery_excludes_preview_even_with_any_listeners() {
        use super::*;
        assert!(env::var("DISPLAY")
            .ok()
            .and_then(|s| s.strip_prefix(':')?.split('.').next()?.parse::<u32>().ok())
            .is_some_and(|display| display > 0));

        let profile = TestDir::new();
        let dir = profile.path().to_owned();
        let (tx, rx) = mpsc::channel();
        let mut context = tauri::generate_context!();
        context.config_mut().app.windows.clear();
        let app = tauri::Builder::default()
            .any_thread()
            .setup(move |app| {
                for label in ["main", notebook::LABEL, "preview", "bubble"] {
                    let titles = tx.clone();
                    WebviewWindowBuilder::new(app, label, WebviewUrl::App("bubble.html".into()))
                        .visible(false)
                        .data_directory(dir.join(label))
                        .on_document_title_changed(move |_, title| {
                            let _ = titles.send((label, title));
                        })
                        .on_page_load(move |window, page| {
                            if page.event() != tauri::webview::PageLoadEvent::Finished {
                                return;
                            }
                            window.eval(match label {
                                "preview" => r#"
                                    window.privateCounts = {growth: 0, bubble: 0};
                                    Promise.all(['growth', 'bubble'].map(kind => {
                                        const event = 'u2ac://' + kind;
                                        document.addEventListener(event, () => ++window.privateCounts[kind]);
                                        return window.__TAURI_INTERNALS__.invoke('plugin:event|listen', {
                                            event, target: {kind: 'Any'},
                                            handler: window.__TAURI_INTERNALS__.transformCallback(() => {
                                                document.title = 'any-' + kind + '-' + ++window.privateCounts[kind];
                                            })
                                        });
                                    })).then(() => document.title = 'ready', error => document.title = 'ipc-error: ' + String(error));
                                "#,
                                "bubble" => r#"
                                    document.addEventListener('u2ac://bubble', ({detail}) => {
                                        document.title = detail.text === 'Chào Mây: " and \' & <' ? 'received' : 'invalid';
                                    });
                                    document.title = 'ready';
                                "#,
                                _ => r#"
                                    document.addEventListener('u2ac://growth', ({detail}) => {
                                        document.title = detail.nickname === 'quote: " and \' & <' ? 'received' : 'invalid';
                                    });
                                    document.title = 'ready';
                                "#,
                            }).unwrap();
                        })
                        .build()?;
                }
                Ok(())
            })
            .build(context)
            .unwrap();
        let handle = app.handle().clone();
        struct ExitOnDrop(AppHandle);
        impl Drop for ExitOnDrop {
            fn drop(&mut self) {
                self.0.exit(0);
            }
        }
        let check = thread::spawn(move || {
            let _exit = ExitOnDrop(handle.clone());
            let timeout = Duration::from_secs(20);
            let wait_for = |expected: &[(&str, &str)]| {
                let deadline = Instant::now() + timeout;
                let mut missing = expected.to_vec();
                while !missing.is_empty() {
                    let (label, title) = rx
                        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                        .unwrap_or_else(|_| panic!("missing webview results: {missing:?}"));
                    assert!(!title.starts_with("ipc-error:"), "{label}: {title}");
                    missing.retain(|&(l, t)| l != label || t != title);
                }
            };
            wait_for(&[
                ("main", "ready"),
                ("notebook", "ready"),
                ("preview", "ready"),
                ("bubble", "ready"),
            ]);
            // Positive control: the preview really does receive Tauri Any events.
            handle.emit(GROWTH_EVENT, ()).unwrap();
            wait_for(&[("preview", "any-growth-1")]);
            handle.emit("u2ac://bubble", ()).unwrap();
            wait_for(&[("preview", "any-bubble-1")]);
            let app = handle.clone();
            handle
                .run_on_main_thread(move || {
                    let mut summary = GrowthService::open(None, local_time(), 0).summary();
                    summary.nickname = "quote: \" and ' & <".into();
                    publish_growth(&app, &summary);
                    bubble::dispatch_test_line(&app);
                    app.get_webview_window("preview")
                        .unwrap()
                        .eval("document.title = 'count-' + window.privateCounts.growth + '-' + window.privateCounts.bubble;")
                        .unwrap();
                })
                .unwrap();
            wait_for(&[
                ("main", "received"),
                ("notebook", "received"),
                ("bubble", "received"),
                ("preview", "count-1-1"),
            ]);
        });
        app.run_return(|_, _| {});
        check.join().unwrap();
    }

    #[test]
    fn startup_revalidates_saved_dock_and_recovers_visible_geometry() {
        use super::{startup_geometry, DockSide, Prefs, Rect};
        use tauri::PhysicalPosition;

        let work = Rect {
            x: 0,
            y: 27,
            w: 1000,
            h: 773,
        };
        let mut prefs = Prefs {
            x: Some(680),
            y: Some(400),
            docked: Some(DockSide::Right),
            ..Prefs::default()
        };
        let (_, pos) = startup_geometry(&mut prefs, work, 1.0, |_, _| true);
        assert_eq!(prefs.docked, Some(DockSide::Right));
        assert_eq!(pos, PhysicalPosition::new(680, 400));

        startup_geometry(&mut prefs, work, 1.0, |win, side| {
            let monitor = Rect {
                x: 0,
                y: 0,
                w: 1000,
                h: 800,
            };
            let neighbour = Rect { x: 1000, ..monitor };
            let neighbour_work = Rect {
                x: 1020,
                w: 980,
                ..work
            };
            super::dock_target_on_monitors(
                win,
                work,
                &[neighbour_work],
                &[side],
                2,
                monitor,
                &[neighbour],
            )
            .is_some()
        });
        assert_eq!(prefs.docked, None, "new shared seam");

        prefs.y = Some(650);
        prefs.docked = Some(DockSide::Right);
        let (_, pos) = startup_geometry(&mut prefs, work, 1.0, |_, _| true);
        assert_eq!(prefs.docked, None, "rectangle extends below work area");
        assert_eq!(pos, PhysicalPosition::new(680, 480));

        let smaller = Rect {
            w: 800,
            h: 400,
            ..work
        };
        prefs.scale = 1.5;
        prefs.x = Some(0);
        prefs.docked = Some(DockSide::Left);
        let (size, pos) = startup_geometry(&mut prefs, smaller, 1.0, |_, _| true);
        assert_eq!(prefs.docked, None);
        assert_eq!(prefs.scale, 1.0);
        assert_eq!(size.width, 320.0);
        assert_eq!(pos, PhysicalPosition::new(0, 107));

        let tiny = Rect {
            w: 90,
            h: 80,
            ..work
        };
        let (size, pos) = startup_geometry(&mut prefs, tiny, 1.0, |_, _| true);
        assert_eq!(prefs.scale, 0.5);
        assert_eq!(size, tauri::LogicalSize::new(80.0, 80.0));
        assert_eq!(pos, PhysicalPosition::new(0, 27));
    }

    #[test]
    fn webview_can_distinguish_an_override_with_the_same_pack_id() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../characters/test-pack");
        let pack = super::packs::revalidate(&path).unwrap();
        for selectable in [true, false] {
            let output = super::PackOutput::Loaded {
                view: super::packs::pack_view(&pack, |_| String::new()),
                selectable,
            };
            let data = serde_json::to_value(output).unwrap();
            assert_eq!(data["id"], "test-pack");
            assert_eq!(data["selectable"], selectable);
        }
    }

    #[test]
    fn switching_to_non_docking_pack_restores_bottom_centre_resize_anchor() {
        use super::{clear_unsupported_dock, resized_position, DockSide, PackOutput, Prefs, Rect};

        let mut prefs = Prefs {
            docked: Some(DockSide::Right),
            ..Prefs::default()
        };
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../characters/test-pack");
        let pack = super::packs::revalidate(&path).unwrap();
        let current = PackOutput::Loaded {
            view: super::packs::pack_view(&pack, |_| String::new()),
            selectable: true,
        };
        let work = Rect {
            x: 0,
            y: 0,
            w: 1000,
            h: 800,
        };
        let win = Rect {
            x: 680,
            y: 300,
            w: 320,
            h: 320,
        };
        assert!(clear_unsupported_dock(&mut prefs, &current));
        assert_eq!(
            resized_position(win, 160, 160, work, prefs.docked),
            (760, 460)
        );
        assert!(!clear_unsupported_dock(&mut prefs, &current));
    }

    #[test]
    fn oversized_scale_is_rejected() {
        assert!(!super::size_fits_work_area(480, 480, 1000, 400));
        assert!(!super::size_fits_work_area(480, 480, 400, 1000));
        assert!(super::size_fits_work_area(480, 480, 480, 480));
    }

    #[test]
    fn resize_near_right_edge_stays_inside_when_moves_fail() {
        use super::{Rect, ResizeOutcome};
        use std::cell::{Cell, RefCell};
        let old = Rect {
            x: 840,
            y: 100,
            w: 160,
            h: 160,
        };
        let work = Rect {
            x: 0,
            y: 0,
            w: 1000,
            h: 800,
        };
        let target = super::resized_position(old, 320, 320, work, None);
        let safe = super::safe_resize_position(old, target, work);
        assert_eq!(safe.0, 680);
        let x = Cell::new(old.x);
        let width = Cell::new(old.w);
        let calls = RefCell::new(Vec::new());
        let outcome = super::resize_safely(
            || {
                calls.borrow_mut().push("prepare");
                x.set(safe.0);
                Ok::<_, ()>(())
            },
            || {
                calls.borrow_mut().push("resize");
                width.set(320);
                Ok(())
            },
            || {
                calls.borrow_mut().push("finish");
                Err(())
            },
            || panic!("must not restore"),
        );
        assert_eq!(outcome, ResizeOutcome::Resized);
        assert_eq!(*calls.borrow(), ["prepare", "resize", "finish"]);
        assert!(x.get() + width.get() as i32 <= 1000);

        let outcome = super::resize_safely(
            || Err::<(), ()>(()),
            || panic!("must not resize"),
            || panic!("must not finish"),
            || panic!("must not restore"),
        );
        assert_eq!(outcome, ResizeOutcome::Unchanged);
    }

    #[test]
    fn docked_resize_failure_restores_position_or_clears_dock() {
        use super::{Rect, ResizeOutcome};
        use std::cell::Cell;
        use u2ac_desktop::{body::DockSide, prefs::Prefs};
        let old = Rect {
            x: 840,
            y: 100,
            w: 160,
            h: 160,
        };
        let work = Rect {
            x: 0,
            y: 0,
            w: 1000,
            h: 800,
        };
        let target = super::resized_position(old, 320, 320, work, Some(DockSide::Right));
        let safe = super::safe_resize_position(old, target, work);
        for restore_ok in [true, false] {
            let x = Cell::new(old.x);
            let result = super::resize_safely(
                || {
                    x.set(safe.0);
                    Ok::<_, ()>(())
                },
                || Err(()),
                || panic!("must not finish"),
                || {
                    if restore_ok {
                        x.set(old.x);
                        Ok(())
                    } else {
                        Err(())
                    }
                },
            );
            let mut prefs = Prefs {
                docked: Some(DockSide::Right),
                ..Prefs::default()
            };
            super::update_resize_prefs(
                &mut prefs,
                1.5,
                Some(DockSide::Right),
                result,
                safe != (old.x, old.y),
                safe != target,
            );
            assert_eq!(prefs.scale, 1.0);
            if restore_ok {
                assert_eq!(result, ResizeOutcome::Unchanged);
                assert_eq!(x.get(), 840);
                assert_eq!(prefs.docked, Some(DockSide::Right));
            } else {
                assert_eq!(result, ResizeOutcome::RestoreFailed);
                assert_eq!(x.get(), 680);
                assert_eq!(prefs.docked, None);
            }
        }
    }

    #[test]
    fn shrinking_uses_a_position_that_fits_old_and_new_sizes() {
        use super::Rect;
        let old = Rect {
            x: 680,
            y: 480,
            w: 320,
            h: 320,
        };
        let work = Rect {
            x: 0,
            y: 0,
            w: 1000,
            h: 800,
        };
        let target = super::resized_position(old, 160, 160, work, None);
        assert_eq!(target, (760, 640));
        assert_eq!(super::safe_resize_position(old, target, work), (680, 480));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn webkit_memory_env_keeps_user_values() {
        use super::webkit_memory_env;
        assert_eq!(
            webkit_memory_env(|_| false),
            [
                ("WEBKIT_DISABLE_DMABUF_RENDERER", "1"),
                ("JSC_useJIT", "false")
            ]
        );
        assert_eq!(
            webkit_memory_env(|name| name == "JSC_useJIT"),
            [("WEBKIT_DISABLE_DMABUF_RENDERER", "1")]
        );
    }

    #[test]
    fn notice_command_only_answers_the_notice_window() {
        use super::{require_label, NOTICE_WINDOW};
        assert!(require_label("notice", NOTICE_WINDOW).is_ok());
        for caller in ["main", "preview", "", "notice2"] {
            assert!(require_label(caller, NOTICE_WINDOW).is_err(), "{caller}");
        }
    }

    #[test]
    fn wildcard_listener_in_another_window_receives_no_notice_label() {
        use super::notice_change_event;
        use u2ac_companion_core::{Notice, NoticeKind, NoticeList};
        use u2ac_event_protocol::event::Provider;

        let notices = NoticeList {
            items: vec![Notice {
                provider: Provider::Claude,
                label: Some("private-project".into()),
                ordinal: 1,
                kind: NoticeKind::Approval,
            }],
            ..NoticeList::empty()
        };
        let (target, name, payload) = notice_change_event(Some(notices)).unwrap();
        assert_eq!((target, name), ("notice", "u2ac://notices"));
        // Tauri also forwards the same wire payload to wildcard listeners in main/preview.
        assert_eq!(
            serde_json::to_value(payload).unwrap(),
            serde_json::Value::Null
        );
    }

    #[test]
    fn recovery_waits_for_import_and_warns_on_timeout() {
        let dir = TestDir::new();
        let lock_path = dir.path().join(".import.lock");
        let lock = fs::File::create(lock_path).unwrap();
        lock.try_lock().unwrap();
        let release = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            drop(lock);
        });
        assert_eq!(
            super::recover_with_retry(dir.path(), std::time::Duration::from_secs(2)),
            None
        );
        release.join().unwrap();
        let lock = fs::File::open(dir.path().join(".import.lock")).unwrap();
        lock.try_lock().unwrap();
        assert_eq!(
            super::recover_with_retry(dir.path(), std::time::Duration::from_millis(200)),
            Some("Một lần nhập gói khác đang chạy; gói nhân vật có thể chưa cập nhật")
        );
    }

    #[test]
    fn view_source_requires_snapshot_or_valid_bundled_pack() {
        use super::ViewSource::*;
        for (snapshots, selected, bundled, expected) in [
            (true, true, true, Snapshot),
            (true, true, false, Snapshot),
            (true, false, true, Missing),
            (true, false, false, Missing),
            (false, true, true, BundledDirect),
            (false, false, true, BundledDirect),
            (false, true, false, Missing),
            (false, false, false, Missing),
        ] {
            assert_eq!(super::view_source(snapshots, selected, bundled), expected);
        }
    }

    #[test]
    fn unavailable_snapshots_reject_actions_before_touching_store_but_allow_cancel() {
        use super::{execute_pack_action, PackAction, ASSET_ERROR};
        let dir = TestDir::new();
        let store = dir.path().join("characters");
        let fixture_path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../characters/test-pack");
        let fixture = u2ac_character_pack::validate_dir(&fixture_path).unwrap();
        let source = dir.path().join("source");
        for asset in &fixture.files {
            let target = source.join(asset.strip_prefix(&fixture.dir).unwrap());
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::copy(asset, target).unwrap();
        }
        let mut manifest = fixture.manifest;
        manifest.id = "demo-pack".into();
        fs::write(
            source.join("manifest.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        u2ac_character_pack::validate_dir(&source).unwrap();
        let register = |_: &super::ValidPack| panic!("must not register without snapshots");
        let save = |_: &super::PackView| panic!("must not save without snapshots");
        let execute = |action| {
            execute_pack_action(
                action,
                Some(&store),
                &dir.path().join("bundled"),
                &mut None,
                None,
                register,
                save,
            )
        };
        assert!(execute(PackAction::Import(None)).is_none());
        for action in [
            PackAction::Import(Some(source.into())),
            PackAction::Select("missing".into()),
        ] {
            let outcome = execute(action).unwrap();
            assert_eq!(outcome.result.unwrap_err(), vec![ASSET_ERROR]);
            assert!(
                !store.exists(),
                "a refusal must not create the store or its lock"
            );
            assert!(outcome.entries.is_none());
            assert_eq!(outcome.invalid_target, None);
        }
    }

    #[test]
    fn failed_registration_keeps_the_reselected_row_checked_without_rescan() {
        use super::{
            execute_pack_action, pack_row_state, packs, PackAction, PackOutput, PackSnapshots,
            ASSET_ERROR,
        };

        let dir = TestDir::new();
        let fixture =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../characters/test-pack");
        let store = dir.path().join("characters");
        u2ac_character_pack::install_pack(&fixture, &store).unwrap();
        let pack = packs::switch_target(&store, "test-pack").unwrap();
        let snapshots = PackSnapshots::new(dir.path()).unwrap();
        let current = PackOutput::Loaded {
            view: snapshots
                .prepare_view(&pack, |snapshot| {
                    Ok(packs::pack_view(snapshot, |_| String::new()))
                })
                .unwrap(),
            selectable: true,
        };

        let mut registration_attempted = false;
        let outcome = execute_pack_action(
            PackAction::Select("test-pack".into()),
            Some(&store),
            &dir.path().join("bundled"),
            &mut None,
            Some(&snapshots),
            |snapshot| {
                registration_attempted = true;
                assert_eq!(snapshot.manifest.id, "test-pack");
                assert!(snapshot
                    .files
                    .iter()
                    .all(|file| file.starts_with(dir.path()) && file.is_file()));
                Err(ASSET_ERROR)
            },
            |_| panic!("cannot save when registration fails"),
        )
        .unwrap();

        assert!(
            registration_attempted,
            "the valid source must reach registration"
        );
        assert_eq!(outcome.result.unwrap_err(), vec![ASSET_ERROR]);
        assert!(
            outcome.entries.is_none(),
            "a refusal must not rebuild the menu"
        );
        assert_eq!(
            pack_row_state(
                "pack:test-pack",
                current.selected_id(),
                outcome.invalid_target.as_deref()
            ),
            Some(true),
            "keep and check the row of the still-running pack",
        );
    }

    #[test]
    fn pack_actions_reuse_bundle_metadata_until_explicit_validation_fails() {
        use super::{execute_pack_action, packs, PackAction, PackSnapshots, BUNDLED_ID};
        use u2ac_character_pack::{install::copy_pack_snapshot, install_pack};

        let dir = TestDir::new();
        let fixture =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../characters/test-pack");
        let store = dir.path().join("characters");
        install_pack(&fixture, &store).unwrap();
        let bundled = dir.path().join("bundled");
        let mut source = packs::revalidate(&fixture).unwrap();
        source.manifest.id = BUNDLED_ID.into();
        fs::create_dir(&bundled).unwrap();
        let validated = copy_pack_snapshot(&source, &bundled).unwrap();
        let mut bundled_entry = Some(packs::menu_entry(&validated));
        let snapshots = PackSnapshots::new(dir.path()).unwrap();

        // A tray rebuild should not check the file system for the bundle again.
        fs::remove_file(&validated.files[0]).unwrap();
        let mut execute = |id: &str| {
            execute_pack_action(
                PackAction::Select(id.into()),
                Some(&store),
                &bundled,
                &mut bundled_entry,
                Some(&snapshots),
                |snapshot| Ok(packs::pack_view(snapshot, |_| String::new())),
                |_| Ok(()),
            )
            .unwrap()
        };
        let entries = execute("test-pack").entries.unwrap();
        assert!(entries.iter().any(|entry| entry.id == BUNDLED_ID));

        // Explicit selection still validates the files, and the invalid row stays gone.
        let rejected = execute(BUNDLED_ID);
        assert!(rejected.result.is_err());
        assert_eq!(rejected.invalid_target.as_deref(), Some(BUNDLED_ID));
        let entries = execute("test-pack").entries.unwrap();
        assert!(!entries.iter().any(|entry| entry.id == BUNDLED_ID));
    }

    #[test]
    fn invalid_source_removes_its_row_without_rescan() {
        use super::{execute_pack_action, pack_row_state, PackAction, PackSnapshots};
        let dir = TestDir::new();
        let store = dir.path().join("characters");
        fs::create_dir_all(store.join("removed-pack")).unwrap();
        let snapshots = PackSnapshots::new(dir.path()).unwrap();
        let outcome = execute_pack_action(
            PackAction::Select("removed-pack".into()),
            Some(&store),
            &dir.path().join("bundled"),
            &mut None,
            Some(&snapshots),
            |_| panic!("cannot register an invalid source"),
            |_| panic!("cannot save an invalid source"),
        )
        .unwrap();
        assert!(outcome.result.is_err());
        assert!(outcome.entries.is_none());
        let invalid = outcome.invalid_target.as_deref();
        assert_eq!(
            pack_row_state("pack:removed-pack", Some("test-pack"), invalid),
            None
        );
        assert_eq!(
            pack_row_state("pack:test-pack", Some("test-pack"), invalid),
            Some(true)
        );
    }

    #[test]
    fn refused_switch_checks_only_the_actual_selection() {
        let rows = ["pack:test-pack", "pack:rose-chibi", "import-pack"];
        let checked = |selected| rows.map(|row| super::pack_row_checked(row, selected));
        assert_eq!(checked(Some("test-pack")), [true, false, false]);
        assert_eq!(checked(Some("rose-chibi")), [false, true, false]);
        assert_eq!(checked(None), [false, false, false]);
    }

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

#[cfg(test)]
#[test]
fn extended_command_guards_and_volume() {
    use extended_desktop::{authorize, volume_prefs};
    for command in [
        "set_extended_feature",
        "search_weather_city",
        "select_weather_city",
        "set_voice_volume",
        "get_weather",
    ] {
        for label in ["main", "notebook", "preview", "bubble", "notice"] {
            assert_eq!(
                authorize(label, command).is_ok(),
                label
                    == if command == "get_weather" {
                        "main"
                    } else {
                        "notebook"
                    }
            );
        }
    }
    assert_eq!(
        volume_prefs("notebook", &Prefs::default(), 101)
            .unwrap()
            .voice_volume,
        100
    );
    assert!(volume_prefs("main", &Prefs::default(), 101).is_err());
}
