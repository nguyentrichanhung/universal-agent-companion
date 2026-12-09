//! Poll CoreGraphics global pointer coordinates in points, not backing pixels.

use std::{ffi::c_void, ptr, thread, time::Instant};
use tauri::WebviewWindow;

use crate::{
    apply_fling_frame, avatar_position, cancel_native_drag, complete_drag,
    drag::{Anchor, VelocityTracker, DRAG_FAILED},
    drag_policy, finish_drag, macos_geometry, DRAG_FRAME, FLING_GENERATION,
};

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
        if drag_policy(window).0 {
            let _ = window.set_position(avatar_position(x, y));
        } else {
            cancel_native_drag(window);
        }
    })
}

pub fn start(window: &WebviewWindow, id: u32, generation: u32) -> Result<(), &'static str> {
    if !primary_button_held() {
        return Err(DRAG_FAILED);
    }
    let position = window.outer_position().map_err(|_| DRAG_FAILED)?;
    let scale = window.scale_factor().map_err(|_| DRAG_FAILED)?;
    let pointer = pointer_position().ok_or(DRAG_FAILED)?;
    let mut anchor = Anchor {
        pointer,
        window: macos_geometry::point_origin(position, scale),
    };
    let started = Instant::now();
    let window = window.clone();
    thread::Builder::new()
        .spawn(move || {
            let mut tracker = VelocityTracker::default();
            tracker.push(0, pointer);
            loop {
                thread::sleep(DRAG_FRAME);
                if !FLING_GENERATION.is_current(generation) {
                    return;
                }
                let held = FLING_GENERATION.is_held(id) && primary_button_held();
                let now = started.elapsed().as_millis() as u64;
                let mut velocity = (0.0, 0.0);
                if let Some(pointer) = pointer_position() {
                    tracker.push(now, pointer);
                    if let Some(position) = anchor.follow(pointer) {
                        if move_window(&window, generation, position).is_err() {
                            return;
                        }
                    }
                    if !held {
                        velocity = tracker.release_velocity(now);
                    }
                }
                if !held {
                    // The final move and the release hit the same ordered main-thread queue.
                    let _ = on_current(&window, generation, move |window| {
                        finish_drag(window, generation, id, velocity);
                    });
                    return;
                }
            }
        })
        .map_err(|_| DRAG_FAILED)?;
    Ok(())
}

pub fn play_fling(window: &WebviewWindow, generation: u32, id: u32, path: Vec<(i32, i32)>) {
    let target = window.clone();
    if thread::Builder::new()
        .spawn(move || {
            let mut frames = path.into_iter();
            while let Some((x, y)) = frames.next() {
                thread::sleep(DRAG_FRAME);
                let last = frames.len() == 0;
                if !FLING_GENERATION.is_current(generation)
                    || on_current(&target, generation, move |window| {
                        apply_fling_frame(window, generation, id, last, || {
                            let _ = window.set_position(avatar_position(x, y));
                        });
                    })
                    .is_err()
                {
                    return;
                }
            }
        })
        .is_err()
    {
        complete_drag(window, generation, id, false);
    }
}
