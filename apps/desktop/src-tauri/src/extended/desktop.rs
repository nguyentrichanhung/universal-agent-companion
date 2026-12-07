use crate::{notebook, require_label, Shell, PREFS_EVENT};
use std::{
    future::{poll_fn, Future},
    pin::pin,
    sync::{atomic::Ordering, mpsc, Mutex},
    task::Poll,
};
use tauri::{
    async_runtime::{self, JoinHandle},
    menu::{CheckMenuItem, Submenu},
    AppHandle, Emitter, EventTarget, Manager, WebviewWindow, Wry,
};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use u2ac_companion_core::UiSnapshot;
use u2ac_desktop::{
    extended::{
        CitySearch, CitySearches, Consent, ConsentRequest, HookPublisher, WeatherView,
        HOOK_REVOKE_ERROR, HOOK_WRITE_ERROR, PREFS_SAVE_ERROR,
    },
    growth::service::GrowthService,
    ingress::OwnedSocket,
    prefs::{self, Feature, Prefs},
    weather::{WeatherCity, WeatherClient, WeatherPoll},
};
use u2ac_event_protocol::features::HookFeatures;

const WEATHER_EVENT: &str = "u2ac://weather";
const WEATHER_ERROR: &str = "Không lấy được dữ liệu thời tiết";
const DISPATCH_ERROR: &str = "Không cập nhật được tính năng";
const ROWS: [(Feature, &str, &str, &str); 4] = [
    (Feature::PromptTopics, "extended:prompt", "Chủ đề prompt", "Nội dung chỉ được xem trong bộ nhớ của tiến trình hook, không bao giờ được lưu, ghi log hay gửi đi. Khi tắt, nội dung không được phân loại. Khi bật, hook xét tối đa 4 KiB đầu của prompt và chỉ gửi mã chủ đề và từ khóa meme cho U2AC trên máy này."),
    (Feature::ShellKinds, "extended:shell", "Loại lệnh shell", "Nội dung chỉ được xem trong bộ nhớ của tiến trình hook, không bao giờ được lưu, ghi log hay gửi đi. Khi tắt, nội dung không được phân loại. Khi bật, hook xét tối đa 1 KiB đầu của lệnh shell và chỉ gửi mã review, deploy hoặc debug cho U2AC trên máy này."),
    (Feature::Weather, "extended:weather", "Thời tiết", "Tên thành phố được gửi qua HTTPS cho Open-Meteo khi bạn tìm. Sau khi chọn, U2AC chỉ lưu tên và tọa độ làm tròn 2 chữ số. Khi Rose hiện, chỉ tọa độ được gửi để lấy thời tiết mỗi 30 phút."),
    (Feature::Voice, "extended:voice", "Đọc thoại thành tiếng", "Rose phát tệp MP3 có sẵn trong gói nhân vật. U2AC không gửi dữ liệu đi và không sinh giọng lúc chạy."),
];

pub struct Extended {
    pub menu: Submenu<Wry>,
    rows: Vec<CheckMenuItem<Wry>>,
    consent: Mutex<Consent>,
    hooks: Mutex<HookPublisher>,
    weather: Mutex<WeatherState>,
    client: Option<WeatherClient>,
}

impl Extended {
    pub fn new(app: &AppHandle, prefs: &Prefs) -> tauri::Result<Self> {
        let menu = Submenu::new(app, "Tính năng mở rộng", true)?;
        let mut rows = Vec::new();
        for (feature, id, label, _) in ROWS {
            let item = CheckMenuItem::with_id(
                app,
                id,
                label,
                true,
                prefs.feature_enabled(feature),
                None::<&str>,
            )?;
            menu.append(&item)?;
            rows.push(item);
        }
        let mut weather = WeatherState::default();
        weather.configure(
            prefs.feature_enabled(Feature::Weather),
            prefs.weather_city.clone(),
            false,
        );
        Ok(Self {
            menu,
            rows,
            consent: Mutex::default(),
            hooks: Mutex::default(),
            weather: Mutex::new(weather),
            client: WeatherClient::new(env!("CARGO_PKG_VERSION")).ok(),
        })
    }
}

pub fn authorize(caller: &str, command: &str) -> Result<(), &'static str> {
    let label = match command {
        "get_weather" => "main",
        "set_extended_feature"
        | "search_weather_city"
        | "select_weather_city"
        | "set_voice_volume" => notebook::LABEL,
        _ => return Err(DISPATCH_ERROR),
    };
    require_label(caller, label)
}

pub fn mask_snapshot(snapshot: &mut UiSnapshot, flags: HookFeatures) {
    if let Some(context) = &mut snapshot.context {
        if !flags.prompt_topics {
            context.topic = None;
            context.keyword_cue = None;
        }
        if !flags.shell_kinds {
            context.tool_kind = None;
            context.tool_run_id = None;
        }
    }
    normalize_context(snapshot);
}

pub fn snapshot_readback(mut snapshot: UiSnapshot) -> UiSnapshot {
    if let Some(context) = &mut snapshot.context {
        context.keyword_cue = None;
    }
    normalize_context(&mut snapshot);
    snapshot
}

fn normalize_context(snapshot: &mut UiSnapshot) {
    if snapshot.context.as_ref().is_some_and(|context| {
        context.topic.is_none()
            && context.keyword_cue.is_none()
            && context.tool_kind.is_none()
            && context.tool_category.is_none()
    }) {
        snapshot.context = None;
    }
}

fn apply_hook_mask(shell: &Shell, growth: &mut GrowthService, flags: HookFeatures) {
    let mut presentation = shell.presentation.lock().unwrap();
    if presentation.0.hook_features() != flags {
        presentation.0.set_hook_features(flags);
        mask_snapshot(&mut presentation.1, flags);
    }
    growth.set_prompt_topics(flags.prompt_topics);
}

pub fn on_bound(app: &AppHandle, socket: OwnedSocket) {
    let shell = app.state::<Shell>();
    let growth = app.state::<Mutex<GrowthService>>();
    let mut growth = growth.lock().unwrap();
    if growth.exiting {
        return;
    }
    let settings = shell.settings.lock().unwrap();
    let mut hooks = shell.extended.hooks.lock().unwrap();
    hooks.bind(socket);
    if hooks.publish(settings.prefs.hook_features()).is_err() {
        eprintln!(
            "{}",
            if hooks.remove().is_ok() {
                HOOK_WRITE_ERROR
            } else {
                HOOK_REVOKE_ERROR
            }
        );
    }
    apply_hook_mask(&shell, &mut growth, hooks.active());
}

pub fn shutdown(shell: &Shell) {
    shell.extended.hooks.lock().unwrap().shutdown();
    let mut weather = shell.extended.weather.lock().unwrap();
    weather.configure(false, None, false);
}

// Use the existing prefs bus for the existing watcher (including its event-before-query ordering).
fn publish_prefs(app: &AppHandle, prefs: &Prefs) {
    let _ = app.emit_filter(PREFS_EVENT, prefs, |target| match target {
        EventTarget::Any => true, // existing JS watchValue uses Any
        EventTarget::WebviewWindow { label }
        | EventTarget::Webview { label }
        | EventTarget::Window { label }
        | EventTarget::AnyLabel { label } => label == "main" || label == notebook::LABEL,
        _ => false,
    });
}

fn synchronize(app: &AppHandle, prefs: &Prefs) {
    let shell = app.state::<Shell>();
    for (i, (feature, ..)) in ROWS.iter().enumerate() {
        let _ = shell.extended.rows[i].set_checked(prefs.feature_enabled(*feature));
    }
    publish_prefs(app, prefs);
}

fn transition(app: &AppHandle, feature: Feature, enabled: bool) -> Result<Prefs, &'static str> {
    let shell = app.state::<Shell>();
    // Match the growth command lock order; no GUI operations or awaits inside.
    let growth = app.state::<Mutex<GrowthService>>();
    let mut growth = growth.lock().unwrap();
    let mut settings = shell.settings.lock().unwrap();
    let mut hooks = shell.extended.hooks.lock().unwrap();
    let mut next = settings.prefs.clone();
    next.set_feature(feature, enabled);
    if !enabled {
        if feature == Feature::Weather {
            configure_weather(&shell, &next);
        }
        let mut flags = hooks.active();
        match feature {
            Feature::PromptTopics => flags.prompt_topics = false,
            Feature::ShellKinds => flags.shell_kinds = false,
            _ => (),
        }
        apply_hook_mask(&shell, &mut growth, flags);
    }
    let path = settings.path.clone();
    let result = hooks.commit(&mut settings.prefs, next, path.as_deref(), feature, enabled);
    if result.is_ok() {
        settings.save_at = None;
    } else if !enabled {
        settings.changed();
    }
    apply_hook_mask(&shell, &mut growth, hooks.active());
    let prefs = settings.prefs.clone();
    if feature == Feature::Weather && enabled && result.is_ok() {
        configure_weather(&shell, &prefs);
    }
    drop(hooks);
    drop(settings);
    drop(growth);
    publish_weather(app);
    synchronize(app, &prefs);
    result.map(|()| prefs)
}

fn request_feature(
    app: &AppHandle,
    feature: Feature,
    enabled: bool,
    parent: Option<WebviewWindow>,
    done: impl FnOnce(Result<Prefs, &'static str>) + Send + 'static,
) {
    let shell = app.state::<Shell>();
    let prefs = shell.settings.lock().unwrap().prefs.clone();
    let notebook_generation = parent
        .as_ref()
        .map(|_| shell.extended.weather.lock().unwrap().notebook_generation);
    let request = shell
        .extended
        .consent
        .lock()
        .unwrap()
        .request(&prefs, feature, enabled);
    match request {
        ConsentRequest::Apply => done(transition(app, feature, enabled)),
        ConsentRequest::Pending => {
            synchronize(app, &prefs);
            done(Ok(prefs));
        }
        ConsentRequest::Confirm(ticket) => {
            synchronize(app, &prefs);
            let (_, _, label, disclosure) = ROWS[feature as usize];
            let mut dialog = app.dialog().message(disclosure).title(label).buttons(
                MessageDialogButtons::OkCancelCustom("Bật".into(), "Hủy".into()),
            );
            if let Some(parent) = &parent {
                dialog = dialog.parent(parent);
            }
            let app = app.clone();
            dialog.show(move |accepted| {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || {
                    let shell = handle.state::<Shell>();
                    let current = notebook_generation.is_none_or(|generation| {
                        let weather = shell.extended.weather.lock().unwrap();
                        weather.notebook_open && weather.notebook_generation == generation
                    });
                    if shell.extended.consent.lock().unwrap().finish(
                        feature,
                        ticket,
                        accepted && current,
                    ) {
                        done(transition(&handle, feature, true));
                    } else {
                        let prefs = shell.settings.lock().unwrap().prefs.clone();
                        synchronize(&handle, &prefs);
                        done(Ok(prefs));
                    }
                });
            });
        }
    }
}

pub fn tray_event(app: &AppHandle, id: &str) -> bool {
    let Some(&(feature, _, label, _)) = ROWS.iter().find(|row| row.1 == id) else {
        return false;
    };
    let enabled = !app
        .state::<Shell>()
        .settings
        .lock()
        .unwrap()
        .prefs
        .feature_enabled(feature);
    let handle = app.clone();
    request_feature(app, feature, enabled, None, move |result| {
        if let Err(error) = result {
            handle.dialog().message(error).title(label).show(|_| {});
        }
    });
    true
}

#[tauri::command]
pub async fn set_extended_feature(
    window: WebviewWindow,
    feature: Feature,
    enabled: bool,
) -> Result<Prefs, String> {
    authorize(window.label(), "set_extended_feature")?;
    let app = window.app_handle().clone();
    let main = app.clone();
    let (tx, rx) = mpsc::channel();
    app.run_on_main_thread(move || {
        request_feature(&main, feature, enabled, Some(window), move |result| {
            let _ = tx.send(result);
        })
    })
    .map_err(|_| DISPATCH_ERROR)?;
    Ok(async_runtime::spawn_blocking(move || rx.recv())
        .await
        .map_err(|_| DISPATCH_ERROR)?
        .map_err(|_| DISPATCH_ERROR)??)
}

pub fn volume_prefs(caller: &str, prefs: &Prefs, volume: u8) -> Result<Prefs, &'static str> {
    authorize(caller, "set_voice_volume")?;
    let mut next = prefs.clone();
    next.voice_volume = volume.min(100);
    Ok(next)
}

#[tauri::command]
pub fn set_voice_volume(window: WebviewWindow, volume: u8) -> Result<Prefs, String> {
    let app = window.app_handle();
    let shell = app.state::<Shell>();
    let mut settings = shell.settings.lock().unwrap();
    let next = volume_prefs(window.label(), &settings.prefs, volume)?;
    persist(&mut settings, &next)?;
    drop(settings);
    publish_prefs(app, &next);
    Ok(next)
}

fn persist(settings: &mut crate::Settings, next: &Prefs) -> Result<(), &'static str> {
    prefs::save(settings.path.as_deref().ok_or(PREFS_SAVE_ERROR)?, next)
        .map_err(|_| PREFS_SAVE_ERROR)?;
    settings.prefs = next.clone();
    settings.save_at = None;
    Ok(())
}

#[derive(Default)]
struct WeatherState {
    enabled: bool,
    visible: bool,
    city: Option<WeatherCity>,
    poll: WeatherPoll,
    published: WeatherView,
    delivery_queued: bool,
    forecast: Option<(u64, JoinHandle<()>)>,
    searches: CitySearches,
    cancel_search: Option<Box<dyn FnOnce() + Send>>,
    notebook_open: bool,
    notebook_generation: u64,
}

impl WeatherState {
    fn cancel_forecast(&mut self) {
        if let Some((_, task)) = self.forecast.take() {
            task.abort();
        }
    }

    fn invalidate_search(&mut self) {
        self.searches.invalidate();
        if let Some(cancel) = self.cancel_search.take() {
            cancel();
        }
    }

    fn configure(&mut self, enabled: bool, city: Option<WeatherCity>, visible: bool) {
        if !enabled {
            self.invalidate_search();
        }
        if !enabled || !visible || self.city != city {
            self.cancel_forecast();
        }
        self.poll.configure(enabled, visible, city.clone());
        (self.enabled, self.city, self.visible) = (enabled, city, visible);
    }

    fn view(&self, now: u64) -> WeatherView {
        WeatherView {
            kind: self.poll.current(now),
            visible: self.visible,
        }
    }

    fn permits_search(&self, id: u64) -> bool {
        self.enabled && self.notebook_open && self.searches.is_current(id)
    }

    fn permits_forecast(&self, ticket: u64) -> bool {
        self.enabled && self.visible && self.forecast.as_ref().is_some_and(|(id, _)| *id == ticket)
    }
}

fn configure_weather(shell: &Shell, prefs: &Prefs) {
    shell.extended.weather.lock().unwrap().configure(
        prefs.feature_enabled(Feature::Weather),
        prefs.weather_city.clone(),
        shell.avatar_visible.load(Ordering::Relaxed),
    );
}

pub fn set_visibility(app: &AppHandle, visible: bool) {
    let shell = app.state::<Shell>();
    let mut weather = shell.extended.weather.lock().unwrap();
    let enabled = weather.enabled;
    let city = weather.city.clone();
    weather.configure(enabled, city, visible);
    drop(weather);
    publish_weather(app);
}

pub fn set_notebook_open(app: &AppHandle, open: bool) {
    let shell = app.state::<Shell>();
    let mut weather = shell.extended.weather.lock().unwrap();
    if !open {
        weather.invalidate_search();
    }
    if weather.notebook_open != open {
        weather.notebook_generation += 1;
        weather.notebook_open = open;
    }
}

fn publish_weather(app: &AppHandle) {
    let shell = app.state::<Shell>();
    let mut weather = shell.extended.weather.lock().unwrap();
    weather.delivery_queued = false;
    let view = weather.view(shell.now());
    if weather.published == view {
        return;
    }
    weather.published = view;
    drop(weather);
    emit_weather_view(app, view);
}

fn emit_weather_view(app: &AppHandle, view: WeatherView) {
    let (Some(main), Ok(payload)) = (app.get_webview_window("main"), serde_json::to_string(&view))
    else {
        return;
    };
    // Tauri's emit_to still delivers to Any listeners in *other* webviews. Run
    // the same Tauri 2.13 event dispatcher in main only, so ordinary API listen()
    // subscribers work without broadcasting. The Xvfb test guards this bridge.
    let _ = main.eval(format!(
        r#"(() => {{
            const event = '{WEATHER_EVENT}';
            const listeners = window.__internal_unstable_listeners_object_id__?.[event];
            if (!listeners) return;
            const ids = Object.getOwnPropertyNames(listeners).filter(id => {{
                const {{target, handlerId}} = listeners[id];
                return (target.kind === 'Any' || target.label === 'main') &&
                    window.__TAURI_INTERNALS__.callbacks.has(handlerId);
            }}).map(Number);
            window.__internal_unstable_listeners_function_id__({{event, payload: {payload}}}, ids);
        }})();"#
    ));
}

// Check permission in the same critical section as each transport poll, including the
// first one; a future queued before disable cannot start an outbound request after it.
async fn weather_request<T>(
    weather: &Mutex<WeatherState>,
    allowed: impl Fn(&WeatherState) -> bool,
    future: impl Future<Output = T>,
) -> Option<T> {
    let mut future = pin!(future);
    poll_fn(|cx| {
        let weather = weather.lock().unwrap();
        if allowed(&weather) {
            future.as_mut().poll(cx).map(Some)
        } else {
            Poll::Ready(None)
        }
    })
    .await
}

pub fn weather_tick(app: &AppHandle) {
    let shell = app.state::<Shell>();
    let mut state = shell.extended.weather.lock().unwrap();
    let now = shell.now();
    if let Some((ticket, city)) = state.poll.begin(now) {
        let app = app.clone();
        let task = async_runtime::spawn(async move {
            let shell = app.state::<Shell>();
            let weather = &shell.extended.weather;
            let result = weather_request(weather, |state| state.permits_forecast(ticket), async {
                match &shell.extended.client {
                    Some(client) => client.forecast(&city).await,
                    None => Err(u2ac_desktop::weather::WeatherError),
                }
            })
            .await;
            let mut state = weather.lock().unwrap();
            if let Some(result) = result.filter(|_| state.permits_forecast(ticket)) {
                if result.is_err() {
                    eprintln!("{WEATHER_ERROR}");
                }
                state.poll.finish(ticket, shell.now(), result);
                state.forecast = None;
            }
        });
        state.forecast = Some((ticket, task));
    }
    if !state.delivery_queued && state.view(now) != state.published {
        state.delivery_queued = true;
        drop(state);
        let handle = app.clone();
        if app
            .run_on_main_thread(move || publish_weather(&handle))
            .is_err()
        {
            shell.extended.weather.lock().unwrap().delivery_queued = false;
        }
    }
}

#[tauri::command]
pub async fn search_weather_city(
    window: WebviewWindow,
    name: String,
) -> Result<CitySearch, String> {
    authorize(window.label(), "search_weather_city")?;
    let app = window.app_handle();
    let shell = app.state::<Shell>();
    let empty = |search_id| CitySearch {
        search_id,
        candidates: Vec::new(),
    };
    let (id, task) = {
        let mut state = shell.extended.weather.lock().unwrap();
        state.invalidate_search();
        let allowed = state.enabled && state.notebook_open;
        let app = app.clone();
        let Some((id, task)) = state.searches.begin(allowed, |id| {
            async_runtime::spawn(async move {
                let shell = app.state::<Shell>();
                weather_request(
                    &shell.extended.weather,
                    |state| state.permits_search(id),
                    async {
                        match &shell.extended.client {
                            Some(client) => client.geocode(&name).await,
                            None => Err(u2ac_desktop::weather::WeatherError),
                        }
                    },
                )
                .await
            })
        }) else {
            return Ok(empty(0));
        };
        let abort = task.inner().abort_handle();
        state.cancel_search = Some(Box::new(move || abort.abort()));
        (id, task)
    };
    let result = task.await.ok().flatten();
    let mut state = shell.extended.weather.lock().unwrap();
    if !state.permits_search(id) {
        return Ok(empty(id));
    }
    state.cancel_search = None;
    let candidates = match result {
        Some(Ok(candidates)) => candidates,
        _ => {
            eprintln!("{WEATHER_ERROR}");
            Vec::new()
        }
    };
    Ok(state
        .searches
        .finish(id, candidates)
        .unwrap_or_else(|| empty(id)))
}

#[tauri::command]
pub fn select_weather_city(
    window: WebviewWindow,
    search_id: u64,
    index: usize,
) -> Result<Prefs, String> {
    authorize(window.label(), "select_weather_city")?;
    let app = window.app_handle();
    let shell = app.state::<Shell>();
    let mut settings = shell.settings.lock().unwrap();
    let mut state = shell.extended.weather.lock().unwrap();
    let mut next = settings.prefs.clone();
    if !state.permits_search(search_id) {
        return Ok(next);
    }
    let Some(city) = state.searches.candidate(search_id, index) else {
        return Ok(next);
    };
    next.weather_city = Some(city.clone());
    persist(&mut settings, &next)?;
    state.invalidate_search();
    let visible = state.visible;
    state.configure(true, next.weather_city.clone(), visible);
    drop(state);
    drop(settings);
    publish_weather(app);
    publish_prefs(app, &next);
    Ok(next)
}

#[tauri::command]
pub fn get_weather(window: WebviewWindow) -> Result<WeatherView, String> {
    authorize(window.label(), "get_weather")?;
    let shell = window.state::<Shell>();
    let view = shell.extended.weather.lock().unwrap().view(shell.now());
    Ok(view)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, future::ready};
    use u2ac_desktop::weather::WeatherKind;

    #[test]
    fn weather_transport_checks_live_permission_before_polling() {
        let city = WeatherCity::new("Town".into(), 0., 0.).unwrap();
        let mut state = WeatherState {
            notebook_open: true,
            ..WeatherState::default()
        };
        state.configure(true, Some(city.clone()), true);
        let (id, ()) = state.searches.begin(true, |_| ()).unwrap();
        let state = Mutex::new(state);
        let polls = Cell::new(0);
        let transport = || async {
            polls.set(polls.get() + 1);
            ready(WeatherKind::Rain).await
        };
        assert_eq!(
            async_runtime::block_on(weather_request(
                &state,
                |s| s.permits_search(id),
                transport()
            )),
            Some(WeatherKind::Rain)
        );
        state.lock().unwrap().configure(false, Some(city), true);
        assert_eq!(
            async_runtime::block_on(weather_request(
                &state,
                |s| s.permits_search(id),
                transport()
            )),
            None
        );
        assert_eq!(polls.get(), 1);
        assert_eq!(
            state.lock().unwrap().view(0),
            WeatherView {
                kind: None,
                visible: true
            }
        );
        state.lock().unwrap().configure(false, None, false);
        assert_eq!(
            state.lock().unwrap().view(0),
            WeatherView {
                kind: None,
                visible: false
            }
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires a disposable Xvfb display; run with xvfb-run -a"]
    fn weather_updates_reach_only_main_tauri_listeners() {
        use std::{env, thread, time::Duration};
        use tauri::{WebviewUrl, WebviewWindowBuilder};

        assert!(env::var("DISPLAY")
            .ok()
            .and_then(|s| s.strip_prefix(':')?.split('.').next()?.parse::<u32>().ok())
            .is_some_and(|display| display > 0));

        let profile = crate::common::TestDir::new();
        let dir = profile.path().to_owned();
        let (tx, rx) = mpsc::channel();
        let mut context = tauri::generate_context!();
        context.config_mut().app.windows.clear();
        let app = tauri::Builder::default()
            .any_thread()
            .setup(move |app| {
                for label in ["main", "preview"] {
                    let tx = tx.clone();
                    WebviewWindowBuilder::new(app, label, WebviewUrl::App("bubble.html".into()))
                        .visible(false)
                        .data_directory(dir.join(label))
                        .on_document_title_changed(move |_, title| {
                            let _ = tx.send((label, title));
                        })
                        .on_page_load(move |window, page| {
                            if page.event() == tauri::webview::PageLoadEvent::Finished {
                                window.eval(r#"
                                    window.weatherEvents = [];
                                    window.__TAURI_INTERNALS__.invoke('plugin:event|listen', {
                                        event: 'u2ac://weather', target: {kind: 'Any'},
                                        handler: window.__TAURI_INTERNALS__.transformCallback(({event, payload}) => {
                                            if (event === 'u2ac://weather') window.weatherEvents.push(payload);
                                        })
                                    }).then(() => document.title = 'ready', error => document.title = 'ipc-error: ' + String(error));
                                "#).unwrap();
                            }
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
            let mut ready = std::collections::BTreeSet::new();
            while ready.len() < 2 {
                let (label, title) = rx.recv_timeout(Duration::from_secs(15)).unwrap();
                assert!(!title.starts_with("ipc-error:"), "{label}: {title}");
                if title != "ready" {
                    continue;
                }
                ready.insert(label);
            }
            let app = handle.clone();
            handle
                .run_on_main_thread(move || {
                    // A new subscriber observes both visibility and later forecasts.
                    for view in [
                        WeatherView {
                            kind: None,
                            visible: true,
                        },
                        WeatherView {
                            kind: Some(WeatherKind::Rain),
                            visible: true,
                        },
                        WeatherView {
                            kind: Some(WeatherKind::Rain),
                            visible: false,
                        },
                    ] {
                        emit_weather_view(&app, view);
                    }
                    for label in ["main", "preview"] {
                        app.get_webview_window(label)
                            .unwrap()
                            .eval("document.title = JSON.stringify(window.weatherEvents);")
                            .unwrap();
                    }
                })
                .unwrap();
            let mut events = std::collections::BTreeMap::new();
            for _ in 0..2 {
                let (label, title) = rx.recv_timeout(Duration::from_secs(15)).unwrap();
                events.insert(
                    label,
                    serde_json::from_str::<serde_json::Value>(&title).unwrap(),
                );
            }
            assert_eq!(
                events["main"],
                serde_json::json!([
                    {"kind": null, "visible": true},
                    {"kind": "rain", "visible": true},
                    {"kind": "rain", "visible": false},
                ])
            );
            assert_eq!(events["preview"], serde_json::json!([]));
        });
        app.run_return(|_, _| {});
        check.join().unwrap();
    }
}

#[cfg(test)]
#[test]
fn queued_hook_snapshots_survive_unrelated_revocations_and_stay_schema_valid() {
    use u2ac_companion_core::growth::AchievementId::Thanks;
    use u2ac_desktop::runtime::{HookStamp, Runtime};
    use u2ac_event_protocol::event::{Keyword, ToolKind, Topic};

    let validate = jsonschema::validator_for(
        &serde_json::from_str(include_str!(
            "../../../../../schemas/ui-snapshot.v1.schema.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let mut runtime = Runtime::new(0);
    let now = u2ac_desktop::growth::service::local_time();
    let mut growth = GrowthService::open(None, now, 0);
    let both = HookFeatures {
        prompt_topics: true,
        shell_kinds: true,
    };
    runtime.set_hook_features(both);
    growth.set_prompt_topics(true);
    let script = u2ac_companion_core::demo_script();
    let mut prompt = script[1].1.clone();
    prompt.schema_version = "1.2".into();
    prompt.payload.topic = Some(Topic::Code);
    prompt.payload.keywords = vec![Keyword::Thanks];
    let mut tool = script
        .iter()
        .find(|(_, event)| event.event == u2ac_event_protocol::event::EventKind::ToolStarted)
        .unwrap()
        .1
        .clone();
    tool.schema_version = "1.2".into();
    tool.payload.tool_kind = Some(ToolKind::Review);
    tool.payload.tool_category = Some(u2ac_event_protocol::event::ToolCategory::Shell);
    let queue = |runtime: &mut Runtime, on_event: &mut dyn FnMut(&_, u64)| {
        runtime.set_hook_features(both);
        runtime.on_event(prompt.clone());
        runtime.on_event(tool.clone());
        runtime.tick_with_accepted(0, on_event).unwrap()
    };
    let queued = queue(&mut runtime, &mut |event, _| growth.on_accepted(event, now));
    let mut update = growth.take_update(true).unwrap();
    let stamp = runtime.hook_stamp();
    let deliver = |runtime: &Runtime, stamp: HookStamp, snapshot: &UiSnapshot| {
        let mut snapshot = snapshot.clone();
        mask_snapshot(&mut snapshot, runtime.queued_hook_features(stamp));
        let json = serde_json::to_value(snapshot).unwrap();
        assert!(validate.is_valid(&json), "{json}");
        json
    };
    let outbound = |runtime: &Runtime| deliver(runtime, stamp, &queued);
    assert_eq!(outbound(&runtime)["context"]["tool_kind"], "review");
    assert_eq!(
        outbound(&runtime)["context"]["keyword_cue"]["ids"][0],
        "thanks"
    );
    assert!(update.newly_unlocked.contains(&Thanks));
    runtime.set_hook_features(HookFeatures {
        shell_kinds: false,
        ..both
    });
    let shell_off = outbound(&runtime);
    assert!(shell_off["context"].get("tool_run_id").is_none());
    assert_eq!(shell_off["context"]["keyword_cue"]["ids"][0], "thanks");
    growth.filter_outdated_update(
        &mut update,
        !runtime.queued_hook_features(stamp).prompt_topics,
    );
    assert!(update.newly_unlocked.contains(&Thanks));
    runtime.set_hook_features(both);
    assert!(outbound(&runtime)["context"].get("tool_kind").is_none());

    // Check the other ordering against a separately queued snapshot from the same events.
    let mut prompt_runtime = Runtime::new(0);
    let queued_prompt = queue(&mut prompt_runtime, &mut |_, _| {});
    let prompt_stamp = prompt_runtime.hook_stamp();
    let prompt_output = |runtime: &Runtime| deliver(runtime, prompt_stamp, &queued_prompt);
    prompt_runtime.set_hook_features(HookFeatures {
        prompt_topics: false,
        ..both
    });
    let prompt_off = prompt_output(&prompt_runtime);
    assert_eq!(prompt_off["context"]["tool_kind"], "review");
    assert!(prompt_off["context"].get("tool_run_id").is_some());
    assert!(prompt_off["context"].get("topic").is_none());
    assert!(prompt_off["context"].get("keyword_cue").is_none());
    prompt_runtime.set_hook_features(both);
    assert_eq!(prompt_output(&prompt_runtime), prompt_off);
    growth.filter_outdated_update(
        &mut update,
        !prompt_runtime
            .queued_hook_features(prompt_stamp)
            .prompt_topics,
    );
    assert!(!update.newly_unlocked.contains(&Thanks));

    let mut keyword_only = queued;
    let context = keyword_only.context.as_mut().unwrap();
    context.tool_kind = None;
    context.tool_category = None;
    context.tool_run_id = None;
    context.topic = None;
    let readback = serde_json::to_value(snapshot_readback(keyword_only)).unwrap();
    assert!(readback.get("context").is_none());
    assert!(validate.is_valid(&readback), "{readback}");
}
