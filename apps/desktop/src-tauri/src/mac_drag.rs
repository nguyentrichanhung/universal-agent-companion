//! Poll CoreGraphics global pointer coordinates in points, not backing pixels.

use std::{cell::Cell, ffi::c_void, ptr, thread, time::Instant};
use tauri::WebviewWindow;

use crate::{
    avatar_position,
    drag::{Anchor, VelocityTracker},
    emit_drag_released, finish_drag, macos_geometry, DRAG_FRAME, FLING_GENERATION,
};

thread_local! {
    // finish_drag plays the fling on this same worker. Reuse the drag's token
    // so a late release cannot take ownership back from a newer drag.
    static GENERATION: Cell<u32> = const { Cell::new(0) };
}

#[repr(C)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventCreate(source: *const c_void) -> *mut c_void;
    fn CGEventGetLocation(event: *mut c_void) -> CGPoint;
    fn CGEventSourceButtonState(state_id: i32, button: u32) -> bool;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(value: *const c_void);
}

fn pointer_position() -> Option<(i32, i32)> {
    // SAFETY: A null source selects the default event source. A non-null
    // result is an owned CGEvent, read while live and released exactly once.
    unsafe {
        let event = CGEventCreate(ptr::null());
        if event.is_null() {
            return None;
        }
        let point = CGEventGetLocation(event);
        CFRelease(event);
        Some((point.x.round() as i32, point.y.round() as i32))
    }
}

fn primary_button_held() -> bool {
    // SAFETY: Both arguments are valid CoreGraphics enum values; no pointers are involved.
    unsafe { CGEventSourceButtonState(0, 0) } // CombinedSessionState, Left
}

// Tauri dispatches native window actions to the event loop. Check the token
// there, so an already queued move cannot land after another drag starts.
fn on_current(
    window: &WebviewWindow,
    generation: u32,
    action: impl FnOnce(&WebviewWindow) + Send + 'static,
) -> tauri::Result<()> {
    let target = window.clone();
    window.run_on_main_thread(move || {
        if FLING_GENERATION.is_current(generation) {
            action(&target);
        }
    })
}

fn move_window(window: &WebviewWindow, generation: u32, (x, y): (i32, i32)) -> tauri::Result<()> {
    on_current(window, generation, move |window| {
        let _ = window.set_position(avatar_position(x, y));
    })
}

pub fn start(window: &WebviewWindow, id: u32) -> Result<(), &'static str> {
    const FAILED: &str = "Không kéo được cửa sổ";
    let generation = FLING_GENERATION.begin();
    if !primary_button_held() {
        return Err(FAILED);
    }
    let position = window.outer_position().map_err(|_| FAILED)?;
    let scale = window.scale_factor().map_err(|_| FAILED)?;
    let pointer = pointer_position().ok_or(FAILED)?;
    let mut anchor = Anchor {
        pointer,
        window: macos_geometry::point_origin(position, scale),
    };
    let started = Instant::now();
    let window = window.clone();
    thread::Builder::new()
        .spawn(move || {
            GENERATION.set(generation);
            let mut tracker = VelocityTracker::default();
            tracker.push(0, pointer);
            loop {
                thread::sleep(DRAG_FRAME);
                if !FLING_GENERATION.is_current(generation) || !window.is_visible().unwrap_or(false)
                {
                    return;
                }
                let pointer = pointer_position();
                let held = primary_button_held();
                let Some(pointer) = pointer else {
                    if held {
                        continue;
                    }
                    // Button-up is confirmed, but there's no final velocity sample.
                    finish_drag(&window, id, (0.0, 0.0));
                    return;
                };
                let now = started.elapsed().as_millis() as u64;
                tracker.push(now, pointer);
                if let Some(position) = anchor.follow(pointer) {
                    if move_window(&window, generation, position).is_err() {
                        return;
                    }
                }
                if !held {
                    finish_drag(&window, id, tracker.release_velocity(now));
                    return;
                }
            }
        })
        .map_err(|_| FAILED)?;
    Ok(())
}

pub fn play_fling(window: &WebviewWindow, id: u32, path: Vec<(i32, i32)>) {
    let generation = GENERATION.get();
    let flung = !path.is_empty();
    for position in path {
        thread::sleep(DRAG_FRAME);
        if !FLING_GENERATION.is_current(generation) || !window.is_visible().unwrap_or(false) {
            return;
        }
        if move_window(window, generation, position).is_err() {
            return;
        }
    }
    let _ = on_current(window, generation, move |window| {
        emit_drag_released(window, id, flung);
    });
}
