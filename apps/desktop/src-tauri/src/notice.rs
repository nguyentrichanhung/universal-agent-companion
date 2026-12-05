use tauri::{
    window::Color, AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition,
    PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use u2ac_companion_core::NoticeList;

pub const NOTICE_WINDOW: &str = "notice";
const WIDTH: f64 = 360.0;
const GAP: f64 = 8.0;

pub fn notice_height(rows: usize) -> f64 {
    16.0 + 28.0 * rows as f64
}

fn visible_rows(avatar_visible: bool, list: &NoticeList) -> usize {
    if avatar_visible {
        list.items.len() + usize::from(list.more > 0)
    } else {
        0
    }
}

pub fn notice_position(
    avatar: PhysicalPosition<i32>,
    avatar_size: PhysicalSize<u32>,
    work_pos: PhysicalPosition<i32>,
    work_size: PhysicalSize<u32>,
    size: PhysicalSize<u32>,
    gap: i32,
) -> PhysicalPosition<i32> {
    let left = i64::from(work_pos.x);
    let top = i64::from(work_pos.y);
    let max_x = left + i64::from(work_size.width.saturating_sub(size.width));
    let max_y = top + i64::from(work_size.height.saturating_sub(size.height));
    let right_of_avatar = i64::from(avatar.x) + i64::from(avatar_size.width) + i64::from(gap);
    let left_of_avatar = i64::from(avatar.x) - i64::from(size.width) - i64::from(gap);
    let x = if right_of_avatar <= max_x {
        right_of_avatar
    } else {
        left_of_avatar
    };
    PhysicalPosition::new(
        x.clamp(left, max_x).min(i64::from(i32::MAX)) as i32,
        i64::from(avatar.y).clamp(top, max_y) as i32,
    )
}

fn notice_geometry(
    avatar: PhysicalPosition<i32>,
    avatar_size: PhysicalSize<u32>,
    work_pos: PhysicalPosition<i32>,
    work_size: PhysicalSize<u32>,
    rows: usize,
    scale: f64,
) -> (LogicalSize<f64>, LogicalPosition<f64>) {
    let size = LogicalSize::new(WIDTH, notice_height(rows));
    let position = notice_position(
        avatar,
        avatar_size,
        work_pos,
        work_size,
        size.to_physical(scale),
        (GAP * scale).round() as i32,
    );
    (size, position.to_logical(scale))
}

pub fn create_notice_window(main: &WebviewWindow) -> tauri::Result<()> {
    let app = main.app_handle();
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::WidgetExt;
        // The two local panes need not spawn separate WebKit content processes.
        let app = app.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        main.with_webview(move |view| {
            let result = (|| {
                let window = notice_builder(&app)
                    .with_related_view(view.inner())
                    .build()?;
                window.set_focusable(false)?;
                // Tao assumes a realized window and leaves a 1px input region on X11.
                // GTK stores this empty shape now and applies it when the window maps.
                window
                    .gtk_window()?
                    .input_shape_combine_region(Some(&gtk::cairo::Region::create()));
                Ok(())
            })();
            let _ = tx.send(result);
        })?;
        // Setup is on the UI thread: with_webview runs its callback synchronously here.
        rx.try_recv()
            .map_err(|_| tauri::Error::FailedToReceiveMessage)?
    }
    #[cfg(not(target_os = "linux"))]
    notice_builder(app).build()?.set_ignore_cursor_events(true)
}

fn notice_builder(app: &AppHandle) -> WebviewWindowBuilder<'_, tauri::Wry, AppHandle> {
    // Keep the same default macOS Spaces/fullscreen behavior as the character.
    WebviewWindowBuilder::new(app, NOTICE_WINDOW, WebviewUrl::App("notice.html".into()))
        .title("Dòng tin")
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
        .inner_size(WIDTH, notice_height(1))
}

pub fn sync_notice_window(app: &AppHandle, list: &NoticeList) {
    if let Some(main) = app.get_webview_window("main") {
        sync_visibility(&main, list, main.is_visible().unwrap_or(false));
    }
}

// On GTK show/hide is queued, so use the requested visibility for a tray/close action.
pub fn sync_visibility(main: &WebviewWindow, list: &NoticeList, avatar_visible: bool) {
    let Some(window) = main.app_handle().get_webview_window(NOTICE_WINDOW) else {
        return;
    };
    let rows = visible_rows(avatar_visible, list);
    if rows == 0 || !place_notice(main, &window, rows).unwrap_or(false) {
        let _ = window.hide();
    } else if !window.is_visible().unwrap_or(false) {
        let _ = window.show();
    }
}

fn place_notice(main: &WebviewWindow, window: &WebviewWindow, rows: usize) -> tauri::Result<bool> {
    let Some(monitor) = main.current_monitor()? else {
        return Ok(false);
    };
    let work = monitor.work_area();
    let scale = monitor.scale_factor();
    let (size, position) = notice_geometry(
        main.outer_position()?,
        main.outer_size()?,
        work.position,
        work.size,
        rows,
        scale,
    );
    window.set_size(size)?;
    // The notice can still be on the old monitor; use the avatar monitor's scale.
    window.set_position(position)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::{notice_geometry, notice_height, visible_rows};
    use tauri::{LogicalPosition, LogicalSize, PhysicalPosition as Pos, PhysicalSize as Size};
    use u2ac_companion_core::{Notice, NoticeKind, NoticeList};
    use u2ac_event_protocol::event::Provider;

    fn list() -> NoticeList {
        NoticeList {
            items: vec![
                Notice {
                    provider: Provider::Claude,
                    label: None,
                    ordinal: 1,
                    kind: NoticeKind::Approval,
                };
                3
            ],
            more: 4,
            ..NoticeList::empty()
        }
    }

    #[test]
    fn notice_height_counts_more_row() {
        let mut notices = list();
        assert_eq!(notice_height(visible_rows(true, &notices)), 128.0);
        notices.more = 0;
        assert_eq!(notice_height(visible_rows(true, &notices)), 100.0);
    }

    #[test]
    fn notice_hidden_while_avatar_hidden() {
        let notices = list();
        assert_eq!(visible_rows(false, &notices), 0);
        assert_eq!(visible_rows(true, &notices), 4);
        assert_eq!(visible_rows(true, &NoticeList::empty()), 0);
    }

    #[test]
    fn notice_right_of_avatar_top_aligned() {
        assert_eq!(
            notice_geometry(
                Pos::new(240, 100),
                Size::new(320, 320),
                Pos::new(0, 30),
                Size::new(1920, 1050),
                1,
                1.0,
            ),
            (
                LogicalSize::new(360.0, 44.0),
                LogicalPosition::new(568.0, 100.0)
            )
        );
    }

    #[test]
    fn notice_flips_left_at_right_edge() {
        assert_eq!(
            notice_geometry(
                Pos::new(1600, 100),
                Size::new(320, 320),
                Pos::new(0, 30),
                Size::new(1920, 1050),
                1,
                1.0,
            ),
            (
                LogicalSize::new(360.0, 44.0),
                LogicalPosition::new(1232.0, 100.0)
            )
        );
    }

    #[test]
    fn notice_stays_on_avatar_monitor() {
        assert_eq!(
            notice_geometry(
                Pos::new(2110, 980),
                Size::new(320, 320),
                Pos::new(1920, 75),
                Size::new(800, 925),
                4,
                1.0,
            ),
            (
                LogicalSize::new(360.0, 128.0),
                LogicalPosition::new(1920.0, 872.0)
            )
        );
    }

    #[test]
    fn notice_flips_left_at_double_scale() {
        let (size, position) = notice_geometry(
            Pos::new(3300, 200),
            Size::new(540, 540),
            Pos::new(0, 60),
            Size::new(3840, 2100),
            2,
            2.0,
        );
        assert_eq!(size.to_physical::<u32>(2.0), Size::new(720, 144));
        assert_eq!(position.to_physical::<i32>(2.0), Pos::new(2564, 200));
    }
}
