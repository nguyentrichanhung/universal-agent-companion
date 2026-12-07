use crate::{require_label, Shell};
use chrono::NaiveDate;
use std::sync::{atomic::Ordering, Mutex};
use tauri::{AppHandle, Manager, State, WebviewWindow};
use u2ac_companion_core::{
    growth::{Game, GameResult, QuestId},
    Source,
};
use u2ac_desktop::growth::service::{
    local_time, GameAck, GrowthService, GrowthSummary, ImportPreview, InteractionAck, NotebookView,
};

pub fn authorize(caller: &str, command: &str) -> Result<(), &'static str> {
    let required = match command {
        "get_growth_summary" | "growth_event" => "main",
        "get_growth_notebook"
        | "signin"
        | "claim_quest"
        | "set_growth_nickname"
        | "game_start"
        | "game_result"
        | "export"
        | "preview_growth_import"
        | "import"
        | "reset" => "notebook",
        _ => return Err("Lệnh trưởng thành không hợp lệ"),
    };
    require_label(caller, required)
}

#[tauri::command]
pub fn get_growth_summary(
    window: WebviewWindow,
    growth: State<'_, Mutex<GrowthService>>,
) -> Result<GrowthSummary, &'static str> {
    authorize(window.label(), "get_growth_summary")?;
    Ok(growth.lock().unwrap().summary())
}

#[tauri::command]
pub fn growth_event(
    window: WebviewWindow,
    app: AppHandle,
    growth: State<'_, Mutex<GrowthService>>,
    kind: &str,
) -> Result<InteractionAck, &'static str> {
    authorize(window.label(), "growth_event")?;
    let shell = app.state::<Shell>();
    let unavailable = "Nhân vật không nhận tương tác lúc này";
    if !window.is_visible().map_err(|_| unavailable)? {
        return Err(unavailable);
    }
    let mut growth = growth.lock().unwrap();
    if !shell.avatar_visible.load(Ordering::Relaxed)
        || shell.settings.lock().unwrap().prefs.click_through
        || shell.presentation.lock().unwrap().1.source != Source::Live
    {
        return Err(unavailable);
    }
    let pack = shell.pack.lock().unwrap();
    growth.interaction(kind, pack.view(), local_time(), shell.now())
}

#[tauri::command]
pub fn get_growth_notebook(
    window: WebviewWindow,
    app: AppHandle,
    growth: State<'_, Mutex<GrowthService>>,
) -> Result<NotebookView, &'static str> {
    authorize(window.label(), "get_growth_notebook")?;
    let shell = app.state::<Shell>();
    let growth = growth.lock().unwrap();
    let reduced_motion = shell.settings.lock().unwrap().prefs.reduced_motion;
    let pack = shell.pack.lock().unwrap();
    Ok(growth.notebook_view(pack.view(), reduced_motion))
}

#[tauri::command]
pub fn signin(
    window: WebviewWindow,
    growth: State<'_, Mutex<GrowthService>>,
) -> Result<(), &'static str> {
    authorize(window.label(), "signin")?;
    growth.lock().unwrap().signin(local_time())
}

#[tauri::command]
pub fn claim_quest(
    window: WebviewWindow,
    growth: State<'_, Mutex<GrowthService>>,
    day: &str,
    id: QuestId,
) -> Result<(), &'static str> {
    authorize(window.label(), "claim_quest")?;
    let day = day
        .parse::<NaiveDate>()
        .map_err(|_| "Ngày nhiệm vụ không hợp lệ")?;
    growth.lock().unwrap().claim_quest(day, id, local_time())
}

#[tauri::command]
pub fn set_growth_nickname(
    window: WebviewWindow,
    growth: State<'_, Mutex<GrowthService>>,
    nickname: &str,
) -> Result<(), &'static str> {
    authorize(window.label(), "set_growth_nickname")?;
    growth.lock().unwrap().set_nickname(nickname)
}

#[tauri::command]
pub fn game_start(
    window: WebviewWindow,
    app: AppHandle,
    growth: State<'_, Mutex<GrowthService>>,
    game: Game,
) -> Result<String, &'static str> {
    authorize(window.label(), "game_start")?;
    let shell = app.state::<Shell>();
    let mut growth = growth.lock().unwrap();
    let pack = shell.pack.lock().unwrap();
    growth
        .start_game(game, pack.view(), shell.now())
        .map(|id| id.to_string())
}

#[tauri::command]
pub fn game_result(
    window: WebviewWindow,
    app: AppHandle,
    growth: State<'_, Mutex<GrowthService>>,
    round_id: &str,
    result: GameResult,
) -> Result<GameAck, &'static str> {
    authorize(window.label(), "game_result")?;
    let round_id = round_id.parse().map_err(|_| "Mã ván chơi không hợp lệ")?;
    let shell = app.state::<Shell>();
    let mut growth = growth.lock().unwrap();
    let pack = shell.pack.lock().unwrap();
    growth.finish_game(round_id, result, pack.view(), local_time(), shell.now())
}

#[tauri::command(rename = "export")]
pub fn export_growth(
    window: WebviewWindow,
    growth: State<'_, Mutex<GrowthService>>,
) -> Result<String, &'static str> {
    authorize(window.label(), "export")?;
    growth.lock().unwrap().export()
}

#[tauri::command]
pub fn preview_growth_import(
    window: WebviewWindow,
    growth: State<'_, Mutex<GrowthService>>,
    code: &str,
) -> Result<ImportPreview, &'static str> {
    authorize(window.label(), "preview_growth_import")?;
    growth.lock().unwrap().preview_import(code)
}

#[tauri::command(rename = "import")]
pub fn import_growth(
    window: WebviewWindow,
    app: AppHandle,
    growth: State<'_, Mutex<GrowthService>>,
    token: &str,
) -> Result<(), &'static str> {
    authorize(window.label(), "import")?;
    let token = token.parse().map_err(|_| "Mã xác nhận không hợp lệ")?;
    let shell = app.state::<Shell>();
    growth
        .lock()
        .unwrap()
        .confirm_import(token, local_time(), shell.now())
}

#[tauri::command]
pub fn reset(
    window: WebviewWindow,
    app: AppHandle,
    growth: State<'_, Mutex<GrowthService>>,
) -> Result<(), &'static str> {
    authorize(window.label(), "reset")?;
    let shell = app.state::<Shell>();
    growth.lock().unwrap().reset(local_time(), shell.now())
}
