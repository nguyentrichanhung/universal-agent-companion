//! GTK drives window moves during a Rose drag on X11. A window-manager move
//! grab (notably Mutter's) can discard configure requests until button-up.

use gtk::{gdk, glib, prelude::*};
use std::{cell::RefCell, time::Instant};
use tauri::WebviewWindow;

use crate::{
    drag::{Anchor, VelocityTracker},
    emit_drag_released, finish_drag, DRAG_FRAME, FLING_GENERATION,
};

thread_local! {
    static DRAG_TIMER: RefCell<Option<glib::SourceId>> = const { RefCell::new(None) };
}

pub fn cancel() {
    FLING_GENERATION.begin();
    if let Some(timer) = DRAG_TIMER.take() {
        timer.remove();
    }
}

pub fn start(window: &WebviewWindow, id: u32) -> Result<(), &'static str> {
    const FAILED: &str = "Không kéo được cửa sổ";
    cancel();
    let native = window.gtk_window().map_err(|_| FAILED)?;
    let display = WidgetExt::display(&native);
    if display.type_().name() != "GdkX11Display" {
        return Err(FAILED);
    }
    use gdk::ModifierType;
    let pointer = display
        .default_seat()
        .and_then(|seat| seat.pointer())
        .ok_or(FAILED)?;
    let root = display.default_screen().root_window().ok_or(FAILED)?;
    let (_, x, y, buttons) = root.device_position(&pointer);
    if !buttons.contains(ModifierType::BUTTON1_MASK) {
        return Err(FAILED);
    }
    // Leave the implicit grab of the initiating press with WebKit. Grabbing the
    // seat on the toplevel intercepts ButtonRelease and loses the next press.
    let mut anchor = Anchor {
        pointer: (x, y),
        window: native.position(),
    };
    let started = Instant::now();
    let mut tracker = VelocityTracker::default();
    tracker.push(0, (x, y));
    let window = window.clone();
    let timer = glib::timeout_add_local(DRAG_FRAME, move || {
        let (_, x, y, buttons) = root.device_position(&pointer);
        let now = started.elapsed().as_millis() as u64;
        tracker.push(now, (x, y));
        if !native.is_visible() || !buttons.contains(ModifierType::BUTTON1_MASK) {
            DRAG_TIMER.take();
            finish_drag(&window, id, tracker.release_velocity(now));
            return glib::ControlFlow::Break;
        }
        if let Some((x, y)) = anchor.follow((x, y)) {
            native.move_(x, y);
        }
        glib::ControlFlow::Continue
    });
    DRAG_TIMER.replace(Some(timer));
    Ok(())
}

pub fn play_fling(window: &WebviewWindow, id: u32, path: Vec<(i32, i32)>) {
    let Ok(native) = window.gtk_window() else {
        emit_drag_released(window, id, false);
        return;
    };
    let generation = FLING_GENERATION.begin();
    let window = window.clone();
    let mut frames = path.into_iter();
    glib::timeout_add_local(DRAG_FRAME, move || {
        if !FLING_GENERATION.is_current(generation) || !native.is_visible() {
            return glib::ControlFlow::Break;
        }
        if let Some((x, y)) = frames.next() {
            native.move_(x, y);
        }
        if frames.len() == 0 {
            emit_drag_released(&window, id, true);
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
}
