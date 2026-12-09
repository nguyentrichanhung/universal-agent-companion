use crate::{
    notice, packs, require_label, tray_label, window_rect, work_rect, DockSide, Prefs, Rect, Shell,
    PREFS_EVENT,
};
use serde::Serialize;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{
    menu::{CheckMenuItem, Submenu},
    window::Color,
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder,
};
use u2ac_character_pack::dialogue::{
    dialogue_duration_ms, dialogue_text_ok, render_dialogue_text, Dialogue, DialogueAddress,
};
use u2ac_companion_core::{NoticeList, Source, UiSnapshot};
use u2ac_desktop::{
    prefs::{Feature, SpeechMode},
    user_idle::{platform_idle_ms, IdleProbe, IdleSample},
};
use u2ac_event_protocol::presentation::PresentationState;

const WINDOW: &str = "bubble";
const EVENT: &str = "u2ac://bubble";
const SIZE: LogicalSize<f64> = LogicalSize::new(260.0, 96.0);
const GAP: f64 = 8.0;
const FADE: Duration = Duration::from_millis(120);
const NATIVE_ERROR: &str = "Không cập nhật được bong bóng lời thoại";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tail {
    Left,
    Right,
    Down,
}

fn bounds(r: Rect) -> (i64, i64, i64, i64) {
    let (x, y) = (i64::from(r.x), i64::from(r.y));
    (x, y, x + i64::from(r.w), y + i64::from(r.h))
}

fn overlaps(a: Rect, b: Rect) -> bool {
    let (al, at, ar, ab) = bounds(a);
    let (bl, bt, br, bb) = bounds(b);
    al < br && bl < ar && at < bb && bt < ab
}

pub fn place_bubble(
    avatar: Rect,
    work: Rect,
    notice: Option<Rect>,
    size: (u32, u32),
    gap: i32,
    docked: Option<DockSide>,
) -> Option<(Rect, Tail)> {
    let (ax, ay, ar, ab) = bounds(avatar);
    let (wx, wy, wr, wb) = bounds(work);
    let (w, h, gap) = (i64::from(size.0), i64::from(size.1), i64::from(gap));
    let side_y = ay + (ab - ay - h).div_euclid(2);
    let above = (ax + (ar - ax - w).div_euclid(2), ay - h - gap, Tail::Down);
    let left = (ax - w - gap, side_y, Tail::Right);
    let right = (ar + gap, side_y, Tail::Left);
    let candidates: &[_] = match docked {
        Some(DockSide::Left) => &[right],
        Some(DockSide::Right) => &[left],
        Some(DockSide::Bottom) | None => &[above, left, right],
    };
    candidates.iter().find_map(|&(x, y, tail)| {
        if x < wx || y < wy || x + w > wr || y + h > wb {
            return None;
        }
        let rect = Rect {
            x: x.try_into().ok()?,
            y: y.try_into().ok()?,
            w: size.0,
            h: size.1,
        };
        (!overlaps(rect, avatar) && !notice.is_some_and(|n| overlaps(rect, n)))
            .then_some((rect, tail))
    })
}

#[derive(Serialize)]
struct Payload {
    text: String,
    tail: Tail,
    mini: bool,
    reduced_motion: bool,
    visible: bool,
    #[serde(skip)]
    voice_id: Option<u64>,
}

struct Line {
    payload: Payload,
    rect: Rect,
    deadline: Instant,
}

#[derive(Default)]
struct Lifecycle {
    generation: u64,
    active: Option<Line>,
}

impl Lifecycle {
    fn show(
        &mut self,
        ready: bool,
        placement: Option<(Rect, Tail)>,
        mut payload: Payload,
        duration_ms: u64,
        authorize_voice: impl FnOnce() -> Result<Option<u64>, &'static str>,
        publish: impl FnOnce(Rect, &Payload) -> Result<(), &'static str>,
    ) -> Result<Option<u64>, &'static str> {
        let Some((rect, tail)) = placement.filter(|_| ready) else {
            return Ok(None);
        };
        payload.voice_id = authorize_voice()?;
        self.hard_hide();
        payload.tail = tail;
        publish(rect, &payload)?;
        self.generation = self.generation.wrapping_add(1);
        self.active = Some(Line {
            payload,
            rect,
            deadline: Instant::now() + Duration::from_millis(duration_ms),
        });
        Ok(Some(self.generation))
    }

    fn line_mut(&mut self, generation: u64) -> Option<&mut Line> {
        self.active
            .as_mut()
            .filter(|_| self.generation == generation)
    }

    fn begin_fade(&mut self, generation: u64) -> Option<&Payload> {
        let line = self.line_mut(generation)?;
        line.payload.visible = false;
        line.payload.text.clear();
        Some(&line.payload)
    }

    fn clear_generation(&mut self, generation: u64) -> bool {
        self.line_mut(generation).is_some() && self.hard_hide()
    }

    fn voice_id(&self) -> Option<u64> {
        self.active.as_ref().and_then(|line| line.payload.voice_id)
    }

    fn hard_hide(&mut self) -> bool {
        self.active.take().is_some()
    }

    fn reposition(
        &mut self,
        placement: Option<(Rect, Tail)>,
        mini: bool,
        reduced_motion: bool,
        update: impl FnOnce(Rect, Rect, Option<&Payload>) -> Result<(), &'static str>,
    ) -> Result<bool, &'static str> {
        let Some(line) = &mut self.active else {
            return Ok(false);
        };
        let Some((rect, tail)) = placement.filter(|_| line.payload.visible || !reduced_motion)
        else {
            self.hard_hide();
            return Ok(false);
        };
        let redraw = (
            line.payload.tail,
            line.payload.mini,
            line.payload.reduced_motion,
        ) != (tail, mini, reduced_motion);
        line.payload.tail = tail;
        line.payload.mini = mini;
        line.payload.reduced_motion = reduced_motion;
        update(line.rect, rect, redraw.then_some(&line.payload))?;
        line.rect = rect;
        Ok(true)
    }
}

struct BubbleWindow {
    window: WebviewWindow,
    ready: Arc<AtomicBool>,
    timer: mpsc::Sender<Wake>,
}

#[derive(Default)]
pub(super) struct Bubble {
    lifecycle: Mutex<Lifecycle>,
    window: Mutex<Option<BubbleWindow>>,
    system_motion: AtomicBool,
    idle: Mutex<IdleProbe>,
}

#[derive(Clone, Copy)]
struct Wake {
    at: Instant,
    generation: u64,
    finish_fade: bool,
}

fn timer(app: AppHandle) -> std::io::Result<mpsc::Sender<Wake>> {
    let (tx, rx) = mpsc::channel::<Wake>();
    thread::Builder::new()
        .name("bubble-timer".into())
        .spawn(move || {
            while let Ok(mut wake) = rx.recv() {
                loop {
                    match rx.recv_timeout(wake.at.saturating_duration_since(Instant::now())) {
                        Ok(next) => wake = next,
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            let handle = app.clone();
                            let _ = app.run_on_main_thread(move || {
                                handle.state::<Shell>().bubble.wake(&handle, wake)
                            });
                            break;
                        }
                    }
                }
            }
        })?;
    Ok(tx)
}

fn mark_ready(ready: &AtomicBool, title: &str) {
    ready.store(title == "u2ac-bubble-ready", Ordering::Relaxed);
}

fn builder(
    app: &AppHandle,
    ready: Arc<AtomicBool>,
) -> WebviewWindowBuilder<'_, tauri::Wry, AppHandle> {
    WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App("bubble.html".into()))
        .title("Lời thoại")
        .on_document_title_changed(move |_, title| mark_ready(&ready, &title))
        .transparent(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .resizable(false)
        .shadow(false)
        .visible(false)
        .disable_drag_drop_handler()
        .background_color(Color(37, 38, 43, 255))
        .inner_size(SIZE.width, SIZE.height)
}

fn build_window(main: &WebviewWindow, ready: Arc<AtomicBool>) -> tauri::Result<WebviewWindow> {
    let app = main.app_handle().clone();
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::{BinExt, WidgetExt};
        let (tx, rx) = mpsc::channel();
        main.with_webview(move |view| {
            let result = builder(&app, ready).with_related_view(view.inner()).build();
            let _ = tx.send(result);
        })?;
        let window = rx
            .try_recv()
            .map_err(|_| tauri::Error::FailedToReceiveMessage)??;
        let result = (|| {
            window.set_focusable(false)?;
            let gtk = window.gtk_window()?;
            // GTK substitutes a 200px minimum for a child with no size request.
            if let Some(child) = gtk.child() {
                child.set_size_request(1, 1);
            }
            gtk.input_shape_combine_region(Some(&gtk::cairo::Region::create()));
            // Tao's ignore request needs a realized GdkWindow and leaves a 1px region.
            gtk.realize();
            if gtk.window().is_none() {
                return Err(tauri::Error::WindowNotFound);
            }
            window.set_ignore_cursor_events(true)?;
            gtk.connect_map(|gtk| {
                if let Some(window) = gtk.window() {
                    window.input_shape_combine_region(&gtk::cairo::Region::create(), 0, 0);
                }
            });
            Ok(())
        })();
        if let Err(error) = result {
            let _ = window.destroy();
            return Err(error);
        }
        Ok(window)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let window = builder(&app, ready).build()?;
        if let Err(error) = window.set_ignore_cursor_events(true) {
            let _ = window.destroy();
            return Err(error);
        }
        Ok(window)
    }
}

fn dispatch(window: &WebviewWindow, payload: &Payload) -> Result<(), &'static str> {
    crate::dispatch_document_event(window, EVENT, payload).map_err(|_| NATIVE_ERROR)
}

#[cfg(all(test, target_os = "linux"))]
pub(super) fn dispatch_test_line(app: &AppHandle) {
    dispatch(
        &app.get_webview_window(WINDOW).unwrap(),
        &Payload {
            text: "Chào Mây: \" and ' & <".into(),
            tail: Tail::Down,
            mini: false,
            reduced_motion: true,
            visible: true,
            voice_id: None,
        },
    )
    .unwrap();
}

fn set_rect(
    window: &WebviewWindow,
    old: Option<Rect>,
    rect: Rect,
    scale: f64,
) -> Result<(), &'static str> {
    let position = old
        .is_none_or(|old| (old.x, old.y) != (rect.x, rect.y))
        .then(|| PhysicalPosition::new(rect.x, rect.y));
    let size = old
        .is_none_or(|old| (old.w, old.h) != (rect.w, rect.h))
        .then(|| PhysicalSize::new(rect.w, rect.h));
    notice::set_pane_geometry(window, position, size, scale).map_err(|_| NATIVE_ERROR)
}

type Placement = (Option<(Rect, Tail)>, f64);

fn placement(
    main: &WebviewWindow,
    prefs: &Prefs,
    notices: &NoticeList,
) -> Result<Placement, &'static str> {
    let Some(monitor) = main.current_monitor().map_err(|_| NATIVE_ERROR)? else {
        return Ok((None, 1.0));
    };
    let avatar = window_rect(main).map_err(|_| NATIVE_ERROR)?;
    let notice = notice::notice_rect(main, notices, true).map(|(p, s)| Rect {
        x: p.x,
        y: p.y,
        w: s.width,
        h: s.height,
    });
    let scale = monitor.scale_factor();
    let size = SIZE.to_physical::<u32>(scale);
    let slot = place_bubble(
        avatar,
        work_rect(&monitor),
        notice,
        (size.width, size.height),
        (GAP * scale).round() as i32,
        prefs.docked,
    );
    Ok((slot, scale))
}

fn stop_voice(window: &WebviewWindow, voice_id: Option<u64>) {
    if let Some(id) = voice_id {
        let _ = window.emit_to("main", "u2ac://bubble-hidden", id);
    }
}

fn hide_window(window: &WebviewWindow, voice_id: Option<u64>) -> Result<(), &'static str> {
    let hidden = window.hide().map_err(|_| NATIVE_ERROR);
    stop_voice(window, voice_id);
    let cleared = dispatch(
        window,
        &Payload {
            text: String::new(),
            tail: Tail::Down,
            mini: false,
            reduced_motion: true,
            visible: false,
            voice_id: None,
        },
    );
    hidden.and(cleared)
}

impl Bubble {
    // Mutations that touch a window run on the UI thread.
    pub(super) fn set_enabled(
        &self,
        main: &WebviewWindow,
        enabled: bool,
    ) -> Result<(), &'static str> {
        if !enabled {
            self.hard_hide()?;
        }
        let mut window = self.window.lock().unwrap();
        if enabled && window.is_none() {
            let ready = Arc::new(AtomicBool::new(false));
            let timer = timer(main.app_handle().clone()).map_err(|_| NATIVE_ERROR)?;
            let native = build_window(main, ready.clone()).map_err(|_| NATIVE_ERROR)?;
            *window = Some(BubbleWindow {
                window: native,
                ready,
                timer,
            });
        } else if let Some(native) = window.as_ref().filter(|_| !enabled) {
            native.window.destroy().map_err(|_| NATIVE_ERROR)?;
            *window = None;
        }
        Ok(())
    }

    pub(super) fn hard_hide(&self) -> Result<(), &'static str> {
        let mut state = self.lifecycle.lock().unwrap();
        let voice_id = state.voice_id();
        if state.hard_hide() {
            if let Some(native) = self.window.lock().unwrap().as_ref() {
                hide_window(&native.window, voice_id)?;
            }
        }
        Ok(())
    }

    pub(super) fn reduced(&self, prefs: &Prefs) -> bool {
        prefs.reduced_motion || self.system_motion.load(Ordering::Relaxed)
    }

    fn show(
        &self,
        main: &WebviewWindow,
        prefs: &Prefs,
        notices: &NoticeList,
        text: String,
        duration_ms: u64,
        authorize_voice: impl FnOnce() -> Result<Option<u64>, &'static str>,
    ) -> Result<BubbleAck, &'static str> {
        let mut state = self.lifecycle.lock().unwrap();
        let window = self.window.lock().unwrap();
        let Some(native) = window.as_ref() else {
            return Ok(BubbleAck::default());
        };
        if !native.ready.load(Ordering::Relaxed) {
            return Ok(BubbleAck::default());
        }
        let payload = Payload {
            text,
            tail: Tail::Down,
            mini: prefs.scale <= 0.5,
            reduced_motion: self.reduced(prefs),
            visible: true,
            voice_id: None,
        };
        let old = state.active.as_ref().map(|line| line.rect);
        let old_voice = state.voice_id();
        let (slot, scale) = placement(main, prefs, notices).inspect_err(|_| {
            state.hard_hide();
            let _ = hide_window(&native.window, old_voice);
        })?;
        let generation = state.show(
            true,
            slot,
            payload,
            duration_ms,
            authorize_voice,
            |rect, payload| {
                let publish = || {
                    set_rect(&native.window, old, rect, scale)?;
                    native.window.show().map_err(|_| NATIVE_ERROR)?;
                    dispatch(&native.window, payload)
                };
                publish().inspect_err(|_| {
                    let _ = hide_window(&native.window, old_voice);
                })
            },
        )?;
        let Some(generation) = generation else {
            if state.hard_hide() {
                hide_window(&native.window, old_voice)?;
            }
            return Ok(BubbleAck::default());
        };
        stop_voice(&native.window, old_voice);
        let line = state.line_mut(generation).expect("newly published line");
        let voice_id = line.payload.voice_id;
        if native
            .timer
            .send(Wake {
                at: line.deadline,
                generation,
                finish_fade: false,
            })
            .is_err()
        {
            state.hard_hide();
            let _ = hide_window(&native.window, voice_id);
            return Err(NATIVE_ERROR);
        }
        Ok(BubbleAck {
            displayed: true,
            voice_authorized: voice_id.is_some(),
        })
    }

    pub(super) fn sync(&self, main: &WebviewWindow, prefs: &Prefs, notices: &NoticeList) {
        let mut state = self.lifecycle.lock().unwrap();
        if state.active.is_none() {
            return;
        }
        let window = self.window.lock().unwrap();
        let Some(native) = window.as_ref() else {
            return;
        };
        let voice_id = state.voice_id();
        let result = placement(main, prefs, notices).and_then(|(slot, scale)| {
            state.reposition(
                slot,
                prefs.scale <= 0.5,
                self.reduced(prefs),
                |old, rect, redraw| {
                    set_rect(&native.window, Some(old), rect, scale)?;
                    if let Some(payload) = redraw {
                        dispatch(&native.window, payload)?;
                    }
                    Ok(())
                },
            )
        });
        if result != Ok(true) {
            state.hard_hide();
            let _ = hide_window(&native.window, voice_id);
        }
    }

    fn wake(&self, app: &AppHandle, wake: Wake) {
        let reduced = self.reduced(&app.state::<Shell>().settings.lock().unwrap().prefs);
        let mut state = self.lifecycle.lock().unwrap();
        let window = self.window.lock().unwrap();
        let Some(native) = window.as_ref() else {
            return;
        };
        let voice_id = state.voice_id();
        if wake.finish_fade || reduced {
            if state.clear_generation(wake.generation) {
                let _ = hide_window(&native.window, voice_id);
            }
        } else if let Some(payload) = state.begin_fade(wake.generation) {
            if dispatch(&native.window, payload).is_err()
                || native
                    .timer
                    .send(Wake {
                        at: Instant::now() + FADE,
                        finish_fade: true,
                        ..wake
                    })
                    .is_err()
            {
                state.hard_hide();
                let _ = hide_window(&native.window, voice_id);
            }
        }
    }
}

fn require_main(caller: &str) -> Result<(), &'static str> {
    require_label(caller, "main")
}

fn validate_payload(text: &str, duration_ms: u64) -> Result<(), &'static str> {
    if dialogue_text_ok(text) && (3000..=8000).contains(&duration_ms) {
        Ok(())
    } else {
        Err("Lời thoại hoặc thời lượng không hợp lệ")
    }
}

fn check_show(caller: &str, text: &str, duration_ms: u64) -> Result<(), &'static str> {
    require_main(caller)?;
    validate_payload(text, duration_ms)
}

pub(super) fn attention(snapshot: &UiSnapshot) -> bool {
    matches!(
        snapshot.state,
        PresentationState::Waiting | PresentationState::Error | PresentationState::Disconnected
    )
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct BubbleAck {
    displayed: bool,
    voice_authorized: bool,
}

fn authorize_voice(
    prefs: &Prefs,
    voice: Option<(u64, String)>,
    grant: impl FnOnce(&str) -> Result<(), &'static str>,
) -> Result<Option<u64>, &'static str> {
    // Native prefs may be newer than the overlay's; revoking voice must not discard text.
    if let Some((id, url)) = voice.filter(|_| prefs.feature_enabled(Feature::Voice)) {
        grant(&url)?;
        Ok(Some(id))
    } else {
        Ok(None)
    }
}

fn show_line(
    main: &WebviewWindow,
    shell: &Shell,
    line: (String, u64),
    audition: bool,
    voice: Option<(u64, String)>,
) -> Result<BubbleAck, &'static str> {
    if !shell.avatar_visible.load(Ordering::Relaxed)
        || shell.pack.lock().unwrap().dialogue().is_none()
    {
        return Ok(BubbleAck::default());
    }
    let prefs = shell.settings.lock().unwrap().prefs.clone();
    if prefs.click_through || !main.is_visible().map_err(|_| NATIVE_ERROR)? {
        return Ok(BubbleAck::default());
    }
    let notices = {
        let presentation = shell.presentation.lock().unwrap();
        if attention(&presentation.1) || (!audition && presentation.1.source != Source::Live) {
            return Ok(BubbleAck::default());
        }
        presentation.0.current_notices()
    };
    shell
        .bubble
        .show(main, &prefs, &notices, line.0, line.1, || {
            authorize_voice(&prefs, voice, |url| {
                let path = shell
                    .pack
                    .lock()
                    .unwrap()
                    .dialogue()
                    .and_then(|dialogue| packs::voice_clip_path(dialogue, url))
                    .ok_or(packs::ASSET_ERROR)?;
                main.app_handle()
                    .asset_protocol_scope()
                    .allow_file(path)
                    .map_err(|_| packs::ASSET_ERROR)
            })
        })
}

#[tauri::command]
pub(super) fn show_bubble(
    window: WebviewWindow,
    shell: State<'_, Shell>,
    text: String,
    duration_ms: u64,
    voice_id: Option<u64>,
    audio_url: Option<String>,
) -> Result<BubbleAck, &'static str> {
    check_show(window.label(), &text, duration_ms)?;
    if voice_id.is_some() != audio_url.is_some() {
        return Err(packs::ASSET_ERROR);
    }
    show_line(
        &window,
        &shell,
        (text, duration_ms),
        false,
        voice_id.zip(audio_url),
    )
}

#[tauri::command]
pub(super) fn hide_bubble(
    window: WebviewWindow,
    shell: State<'_, Shell>,
) -> Result<(), &'static str> {
    require_main(window.label())?;
    shell.bubble.hard_hide()
}

#[tauri::command]
pub(super) fn set_bubble_system_motion(
    window: WebviewWindow,
    shell: State<'_, Shell>,
    on: bool,
) -> Result<(), &'static str> {
    require_main(window.label())?;
    shell.bubble.system_motion.store(on, Ordering::Relaxed);
    crate::sync_notices(window.app_handle());
    Ok(())
}

#[tauri::command]
pub(super) fn get_avatar_visible(window: WebviewWindow) -> Result<bool, &'static str> {
    require_main(window.label())?;
    Ok(window
        .state::<Shell>()
        .avatar_visible
        .load(Ordering::Relaxed))
}

#[tauri::command]
pub(super) fn get_user_idle_ms(
    window: WebviewWindow,
    shell: State<'_, Shell>,
) -> Result<IdleSample, &'static str> {
    require_main(window.label())?;
    let eligible = shell.avatar_visible.load(Ordering::Relaxed)
        && shell.pack.lock().unwrap().dialogue().is_some()
        && window.is_visible().map_err(|_| NATIVE_ERROR)?;
    Ok(shell
        .bubble
        .idle
        .lock()
        .unwrap()
        .sample(shell.now(), eligible, || platform_idle_ms(&window)))
}

fn speech_choices<'a>(
    address: Option<&'a DialogueAddress>,
    preferred: Option<&str>,
) -> (&'a [String], Option<&'a str>) {
    let Some(address) = address else {
        return (&[], None);
    };
    let selected = address
        .choices
        .iter()
        .find(|choice| Some(choice.as_str()) == preferred)
        .unwrap_or(&address.default);
    (&address.choices, Some(selected))
}

fn audition(
    caller: &str,
    dialogue: Option<&Dialogue>,
    address: Option<&str>,
    key: &str,
    roll: f64,
) -> Result<Option<(String, u64)>, &'static str> {
    require_label(caller, "preview")?;
    if !(0.0..1.0).contains(&roll) {
        return Err("Giá trị chọn câu không hợp lệ");
    }
    let Some(dialogue) = dialogue else {
        return Ok(None);
    };
    let Some(lines) = dialogue.lines.get(key) else {
        return Ok(None);
    };
    let Some(line) = lines.get((roll * lines.len() as f64).floor() as usize) else {
        return Ok(None);
    };
    let (_, selected) = speech_choices(Some(&dialogue.address), address);
    let text = render_dialogue_text(&line.text, selected.unwrap_or(&dialogue.address.default));
    let duration = dialogue_duration_ms(&text);
    validate_payload(&text, duration)?;
    Ok(Some((text, duration)))
}

#[tauri::command]
pub(super) fn try_dialogue(
    window: WebviewWindow,
    shell: State<'_, Shell>,
    key: String,
    roll: f64,
) -> Result<bool, &'static str> {
    let address = shell.settings.lock().unwrap().prefs.speech_address.clone();
    let line = audition(
        window.label(),
        shell.pack.lock().unwrap().dialogue(),
        address.as_deref(),
        &key,
        roll,
    )?;
    let Some(line) = line else { return Ok(false) };
    let Some(main) = window.app_handle().get_webview_window("main") else {
        return Ok(false);
    };
    show_line(&main, &shell, line, true, None).map(|ack| ack.displayed)
}

const MODES: [(SpeechMode, &str, &str); 3] = [
    (SpeechMode::Chatty, "speech:chatty", "Nói nhiều"),
    (SpeechMode::Quiet, "speech:quiet", "Ít nói"),
    (SpeechMode::Silent, "speech:silent", "Im lặng"),
];
const ADDRESS_PREFIX: &str = "address:";

pub(super) struct SpeechTray {
    pub(super) menu: Submenu<tauri::Wry>,
    address: Submenu<tauri::Wry>,
    modes: Vec<CheckMenuItem<tauri::Wry>>,
    displayed_choices: Mutex<Vec<String>>,
}

impl SpeechTray {
    pub(super) fn new(app: &AppHandle) -> tauri::Result<Self> {
        let menu = Submenu::new(app, "Lời thoại", false)?;
        let address = Submenu::new(app, "Gọi bạn là", false)?;
        let modes = MODES
            .iter()
            .map(|(_, id, label)| {
                CheckMenuItem::with_id(app, *id, *label, false, false, None::<&str>)
            })
            .collect::<tauri::Result<Vec<_>>>()?;
        for item in &modes {
            menu.append(item)?;
        }
        menu.append(&address)?;
        Ok(Self {
            menu,
            address,
            modes,
            displayed_choices: Mutex::default(),
        })
    }

    pub(super) fn rebuild(
        &self,
        app: &AppHandle,
        address: Option<&DialogueAddress>,
        prefs: &Prefs,
    ) -> tauri::Result<()> {
        let (choices, selected) = speech_choices(address, prefs.speech_address.as_deref());
        self.displayed_choices.lock().unwrap().clear();
        for item in self.address.items()? {
            self.address.remove(&item)?;
        }
        for (index, choice) in choices.iter().enumerate() {
            let item = CheckMenuItem::with_id(
                app,
                format!("{ADDRESS_PREFIX}{index}"),
                tray_label(choice),
                true,
                Some(choice.as_str()) == selected,
                None::<&str>,
            )?;
            self.address.append(&item)?;
        }
        *self.displayed_choices.lock().unwrap() = choices.to_vec();
        self.menu.set_enabled(address.is_some())?;
        self.address.set_enabled(!choices.is_empty())?;
        for (item, (mode, _, _)) in self.modes.iter().zip(MODES) {
            item.set_enabled(address.is_some())?;
            item.set_checked(mode == prefs.speech_mode)?;
        }
        Ok(())
    }

    pub(super) fn handle_event(app: &AppHandle, id: &str) {
        if !id.starts_with("speech:") && !id.starts_with(ADDRESS_PREFIX) {
            return;
        }
        let shell = app.state::<Shell>();
        let tray = &shell.speech_tray;
        let address = shell
            .pack
            .lock()
            .unwrap()
            .dialogue()
            .map(|d| d.address.clone());
        let updated = {
            let mut settings = shell.settings.lock().unwrap();
            let old = settings.prefs.clone();
            if let Some(address) = &address {
                if let Some((mode, _, _)) = MODES.into_iter().find(|(_, row, _)| id == *row) {
                    settings.prefs.speech_mode = mode;
                } else if let Some(index) = address_index(id) {
                    let displayed = tray.displayed_choices.lock().unwrap();
                    if let Some(choice) = displayed
                        .get(index)
                        .filter(|choice| address.choices.get(index) == Some(choice))
                    {
                        settings.prefs.speech_address = Some(choice.clone());
                    }
                }
            }
            if settings.prefs != old {
                settings.changed();
                Some(settings.prefs.clone())
            } else {
                None
            }
        };
        let prefs = shell.settings.lock().unwrap().prefs.clone();
        let (choices, selected) = speech_choices(address.as_ref(), prefs.speech_address.as_deref());
        for (item, (mode, _, _)) in tray.modes.iter().zip(MODES) {
            let _ = item.set_checked(mode == prefs.speech_mode);
        }
        if let Ok(items) = tray.address.items() {
            for item in items {
                if let Some(check) = item.as_check_menuitem() {
                    let choice =
                        address_index(check.id().as_ref()).and_then(|index| choices.get(index));
                    let _ = check.set_checked(
                        choice.is_some_and(|choice| Some(choice.as_str()) == selected),
                    );
                }
            }
        }
        if let Some(prefs) = updated {
            let _ = shell.bubble.hard_hide();
            let _ = app.emit(PREFS_EVENT, prefs);
        }
    }
}

fn address_index(id: &str) -> Option<usize> {
    id.strip_prefix(ADDRESS_PREFIX)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, w: u32, h: u32) -> Rect {
        Rect { x, y, w, h }
    }

    #[test]
    fn os_only_reduced_motion_suppresses_native_fling_frames() {
        let bubble = Bubble::default();
        let prefs = Prefs {
            reduced_motion: false,
            ..Prefs::default()
        };
        let work = rect(0, 0, 1920, 1080);
        let path = || {
            crate::drag::fling_path(
                (500, 300),
                (2000.0, 0.0),
                (320, 320),
                work,
                bubble.reduced(&prefs),
            )
        };
        assert!(!path().is_empty());
        bubble.system_motion.store(true, Ordering::Relaxed);
        assert!(path().is_empty());
    }

    #[test]
    fn main_only_validated_speech_commands() {
        for label in ["preview", "notice", "bubble"] {
            assert!(check_show(label, "Em đây!", 3000).is_err());
            // Hide, idle, visibility and system motion use this same guard.
            assert!(require_main(label).is_err());
        }
        assert!(require_main("main").is_ok());
        assert!(check_show("main", "Em đây!", 3000).is_ok());
        assert!(check_show("main", &"ế".repeat(140), 8000).is_ok());
        assert!(check_show("main", &"ế".repeat(141), 8000).is_err());
        assert!(check_show("main", "x\u{202e}y", 8000).is_err());
        assert!(check_show("main", "Em đây!", 8001).is_err());
        assert!(check_show("main", "Em đây!", 2999).is_err());
    }

    #[test]
    fn stale_voiced_request_still_publishes_text_without_granting_audio() {
        let mut prefs = Prefs::default();
        prefs.set_feature(Feature::Voice, true);
        let request = Some((42, "asset://voice.mp3".into()));
        prefs.set_feature(Feature::Voice, false);
        let mut state = Lifecycle::default();
        let text = "Chào bạn!";
        let generation = state
            .show(
                true,
                Some((rect(0, 0, 260, 96), Tail::Down)),
                payload(text),
                3000,
                || {
                    authorize_voice(&prefs, request, |_| {
                        panic!("revoked voice must not grant access to the clip")
                    })
                },
                |_, payload| {
                    assert!(payload.visible);
                    assert_eq!(payload.text, text);
                    Ok(())
                },
            )
            .unwrap();
        assert!(
            generation.is_some(),
            "voice revocation must not suppress the bubble"
        );
        assert_eq!(state.voice_id(), None);
    }

    #[test]
    fn suppressed_bubble_does_not_grant_voice() {
        let mut prefs = Prefs::default();
        prefs.set_feature(Feature::Voice, true);
        let slot = Some((rect(0, 0, 260, 96), Tail::Down));
        for (ready, placement) in [(false, slot), (true, None)] {
            let mut state = Lifecycle::default();
            let generation = state
                .show(
                    ready,
                    placement,
                    payload("Chào bạn!"),
                    3000,
                    || {
                        authorize_voice(&prefs, Some((42, "asset://voice.mp3".into())), |_| {
                            panic!("suppressed bubble must not grant access to the clip")
                        })
                    },
                    |_, _| panic!("suppressed show"),
                )
                .unwrap();
            assert!(generation.is_none());
            assert!(state.active.is_none());
        }
    }

    #[test]
    fn centers_above_and_obeys_dock_side() {
        let candidate = |(x, y), notice, docked| {
            place_bubble(
                rect(x, y, 320, 320),
                rect(0, 0, 1200, 900),
                notice,
                (260, 96),
                8,
                docked,
            )
            .map(|(r, t)| ((r.x, r.y), t))
        };
        assert_eq!(
            candidate((500, 300), None, None),
            Some(((530, 196), Tail::Down))
        );
        assert_eq!(
            candidate((0, 300), None, Some(DockSide::Left)),
            Some(((328, 412), Tail::Left))
        );
        assert_eq!(
            candidate((880, 300), None, Some(DockSide::Right)),
            Some(((612, 412), Tail::Right))
        );
        assert_eq!(
            candidate((500, 580), None, Some(DockSide::Bottom)),
            Some(((530, 476), Tail::Down))
        );
        assert_eq!(
            candidate(
                (0, 300),
                Some(rect(328, 412, 260, 96)),
                Some(DockSide::Left)
            ),
            None
        );
        assert_eq!(
            candidate(
                (880, 300),
                Some(rect(612, 412, 260, 96)),
                Some(DockSide::Right)
            ),
            None
        );
    }

    #[test]
    fn negative_origin_and_notice_wins() {
        let avatar = rect(-660, 40, 320, 320);
        let place = |work, notice| place_bubble(avatar, work, notice, (520, 192), 16, None);
        assert!(place(rect(-980, 30, 980, 650), None).is_none());
        let work = rect(-1900, 30, 1900, 650);
        assert!(place(work, Some(rect(-1222, 40, 520, 88))).is_none());
        let (slot, tail) = place(work, None).unwrap();
        assert_eq!(tail, Tail::Right);
        assert_eq!((slot.x, slot.y, slot.w, slot.h), (-1196, 104, 520, 192));
    }

    fn payload(text: &str) -> Payload {
        Payload {
            text: text.into(),
            tail: Tail::Down,
            mini: false,
            reduced_motion: false,
            visible: true,
            voice_id: None,
        }
    }

    #[test]
    fn latest_bubble_wins() {
        let mut state = Lifecycle::default();
        let slot = rect(0, 0, 260, 96);
        let a = state
            .show(
                true,
                Some((slot, Tail::Down)),
                payload("A"),
                3000,
                || Ok(None),
                |_, _| Ok(()),
            )
            .unwrap()
            .unwrap();
        let b = state
            .show(
                true,
                Some((slot, Tail::Down)),
                payload("B"),
                3000,
                || Ok(None),
                |_, _| Ok(()),
            )
            .unwrap()
            .unwrap();
        assert!(state.begin_fade(a).is_none()); // stale expiry
        assert!(!state.clear_generation(a)); // stale fade completion
        assert_eq!(state.line_mut(b).unwrap().payload.text, "B");
        assert!(!state.begin_fade(b).unwrap().visible);
        state.hard_hide();
        assert!(state.begin_fade(b).is_none());
        assert!(!state.clear_generation(b));
        assert!(state.active.is_none());
    }

    #[test]
    fn notice_interrupts_active_bubble_when_only_slot_taken() {
        let mut state = Lifecycle::default();
        let avatar = rect(-660, 40, 320, 320);
        let work = rect(-1900, 30, 1900, 650);
        let place = |notice| place_bubble(avatar, work, notice, (520, 192), 16, None);
        let line = state
            .show(
                true,
                place(None),
                payload("A"),
                3000,
                || Ok(None),
                |_, _| Ok(()),
            )
            .unwrap()
            .unwrap();
        assert!(state.line_mut(line).is_some());
        assert!(!state
            .reposition(
                place(Some(rect(-1222, 40, 520, 88))),
                false,
                false,
                |_, _, _| panic!("overlap")
            )
            .unwrap());
        assert!(state.active.is_none());
    }

    #[test]
    fn moving_the_bubble_updates_its_tail_without_extending_the_deadline() {
        let mut state = Lifecycle::default();
        let rect = rect(0, 0, 260, 96);
        let generation = state
            .show(
                true,
                Some((rect, Tail::Down)),
                payload("A"),
                3000,
                || Ok(None),
                |_, _| Ok(()),
            )
            .unwrap()
            .unwrap();
        let deadline = state.line_mut(generation).unwrap().deadline;
        let moved = Rect { x: 40, ..rect };
        assert!(state
            .reposition(Some((moved, Tail::Left)), true, true, |_, _, _| Ok(()))
            .unwrap());
        let line = state.line_mut(generation).unwrap();
        assert_eq!(line.deadline, deadline);
        assert_eq!((line.rect.x, line.payload.tail), (40, Tail::Left));
        assert!(line.payload.mini && line.payload.reduced_motion);
    }

    #[test]
    fn show_without_ready_or_placement_is_not_acknowledged() {
        let mut state = Lifecycle::default();
        let slot = Some((rect(0, 0, 260, 96), Tail::Down));
        for (ready, placement) in [(false, slot), (true, None)] {
            assert!(state
                .show(
                    ready,
                    placement,
                    payload("A"),
                    3000,
                    || Ok(None),
                    |_, _| panic!("suppressed show")
                )
                .unwrap()
                .is_none());
            assert!(state.active.is_none());
        }
        let ready = AtomicBool::new(false);
        mark_ready(&ready, "u2ac-bubble-ready");
        assert!(ready.load(Ordering::Relaxed));
        assert!(state.active.is_none());
        assert!(state
            .show(
                true,
                slot,
                payload("A"),
                3000,
                || Ok(None),
                |_, _| Err("native failure")
            )
            .is_err());
        assert!(state.active.is_none());
    }

    fn dialogue() -> Dialogue {
        serde_json::from_str(r#"{"schema_version":"1.0","address":{"default":"bạn","choices":["bạn"]},"lines":{"idle.chat":[{"text":"Chào {goi}!"},{"text":"{Goi} ơi!","when":{"night":true}}]}}"#).unwrap()
    }

    #[test]
    fn speech_tray_uses_pack_default_and_valid_choices() {
        let dialogue = dialogue();
        assert_eq!(
            speech_choices(Some(&dialogue.address), Some("anh")),
            (&["bạn".to_owned()][..], Some("bạn"))
        );
        assert_eq!(speech_choices(None, Some("anh")), (&[][..], None));
    }

    #[test]
    fn try_dialogue_selects_current_pack_only() {
        let dialogue = dialogue();
        assert_eq!(
            audition("preview", Some(&dialogue), Some("anh"), "idle.chat", 0.5),
            Ok(Some(("Bạn ơi!".into(), 3000)))
        );
        assert_eq!(
            audition("preview", Some(&dialogue), None, "nope", 0.5),
            Ok(None)
        );
        assert_eq!(audition("preview", None, None, "idle.chat", 0.5), Ok(None));
        assert!(audition("main", Some(&dialogue), None, "idle.chat", 0.5).is_err());
        for roll in [f64::NAN, f64::INFINITY, -0.1, 1.0] {
            assert!(audition("preview", Some(&dialogue), None, "idle.chat", roll).is_err());
        }
    }
}
