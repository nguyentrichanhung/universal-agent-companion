//! GTK drives window moves during a Rose drag on X11. A window-manager move
//! grab (notably Mutter's) can discard configure requests until button-up.

use gtk::{gdk, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    time::Instant,
};
use tauri::{Monitor, WebviewWindow};
use u2ac_desktop::body::Rect;

use crate::{
    apply_fling_frame, cancel_native_drag, complete_drag,
    drag::{Anchor, VelocityTracker, DRAG_FAILED},
    drag_policy, finish_drag, DRAG_FRAME, FLING_GENERATION,
};

thread_local! {
    static RELEASE_RECT: Cell<Option<Rect>> = const { Cell::new(None) };
    static DRAG_TIMER: RefCell<Option<glib::SourceId>> = const { RefCell::new(None) };
}

pub fn cancel() {
    RELEASE_RECT.set(None);
    stop_sampling();
}

pub fn stop_sampling() {
    if let Some(timer) = DRAG_TIMER.take() {
        timer.remove();
    }
}

pub fn start(window: &WebviewWindow, id: u32, generation: u32) -> Result<(), &'static str> {
    let native = window.gtk_window().map_err(|_| DRAG_FAILED)?;
    let display = WidgetExt::display(&native);
    if display.type_().name() != "GdkX11Display" {
        return Err(DRAG_FAILED);
    }
    use gdk::ModifierType;
    let pointer = display
        .default_seat()
        .and_then(|seat| seat.pointer())
        .ok_or(DRAG_FAILED)?;
    let root = display.default_screen().root_window().ok_or(DRAG_FAILED)?;
    let (_, x, y, buttons) = root.device_position(&pointer);
    if !buttons.contains(ModifierType::BUTTON1_MASK) {
        return Err(DRAG_FAILED);
    }
    RELEASE_RECT.set(None);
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
        if !FLING_GENERATION.is_current(generation) {
            DRAG_TIMER.take();
            return glib::ControlFlow::Break;
        }
        if !drag_policy(&window).0 {
            DRAG_TIMER.take();
            cancel_native_drag(&window);
            return glib::ControlFlow::Break;
        }
        let (_, x, y, buttons) = root.device_position(&pointer);
        let now = started.elapsed().as_millis() as u64;
        let held = FLING_GENERATION.is_held(id) && buttons.contains(ModifierType::BUTTON1_MASK);
        if let Some(velocity) = sample(&mut anchor, &mut tracker, now, (x, y), held, |(x, y)| {
            native.move_(x, y)
        }) {
            let (x, y) = anchor.window;
            let (w, h) = native.size();
            // X11 configure notifications can lag the final move request.
            RELEASE_RECT.set(Some(Rect {
                x,
                y,
                w: w as u32,
                h: h as u32,
            }));
            DRAG_TIMER.take();
            finish_drag(&window, generation, id, velocity);
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
    DRAG_TIMER.replace(Some(timer));
    Ok(())
}

fn sample(
    anchor: &mut Anchor,
    tracker: &mut VelocityTracker,
    now: u64,
    pointer: (i32, i32),
    held: bool,
    move_window: impl FnOnce((i32, i32)),
) -> Option<(f64, f64)> {
    tracker.push(now, pointer);
    if let Some(position) = anchor.follow(pointer) {
        move_window(position);
    }
    (!held).then(|| tracker.release_velocity(now))
}

pub fn release_rect() -> Option<Rect> {
    RELEASE_RECT.get()
}

pub fn take_release_rect() -> Option<Rect> {
    RELEASE_RECT.take()
}

fn largest_overlap(rect: Rect, frames: impl IntoIterator<Item = Rect>) -> Option<usize> {
    let overlap = |start: i32, len: u32, other_start: i32, other_len: u32| {
        let (start, other_start) = (i64::from(start), i64::from(other_start));
        let end = (start + i64::from(len)).min(other_start + i64::from(other_len));
        (end - start.max(other_start)).max(0) as u64
    };
    let mut best = None;
    let mut best_area = 0;
    for (index, frame) in frames.into_iter().enumerate() {
        let area =
            overlap(rect.x, rect.w, frame.x, frame.w) * overlap(rect.y, rect.h, frame.y, frame.h);
        if area > best_area {
            best = Some(index);
            best_area = area;
        }
    }
    best
}

pub fn monitor_at_rect(
    window: &WebviewWindow,
    rect: Rect,
    monitors: &[Monitor],
) -> Option<Monitor> {
    // Match GTK's largest window/monitor overlap in logical coordinates.
    let frames = monitors.iter().map(|monitor| {
        let scale = monitor.scale_factor();
        let position = monitor.position().to_logical::<i32>(scale);
        let size = monitor.size().to_logical::<u32>(scale);
        Rect {
            x: position.x,
            y: position.y,
            w: size.width,
            h: size.height,
        }
    });
    if let Some(index) = largest_overlap(rect, frames) {
        return Some(monitors[index].clone());
    }
    // With no overlap, use GTK's closest monitor to the window center.
    window
        .monitor_from_point(
            f64::from(rect.x) + f64::from(rect.w / 2),
            f64::from(rect.y) + f64::from(rect.h / 2),
        )
        .ok()
        .flatten()
}

pub fn play_fling(window: &WebviewWindow, generation: u32, id: u32, path: Vec<(i32, i32)>) {
    let Ok(native) = window.gtk_window() else {
        complete_drag(window, generation, id, false);
        return;
    };
    let window = window.clone();
    let mut frames = path.into_iter();
    glib::timeout_add_local(DRAG_FRAME, move || {
        let Some((x, y)) = frames.next() else {
            return glib::ControlFlow::Break;
        };
        if apply_fling_frame(&window, generation, id, frames.len() == 0, || {
            native.move_(x, y);
            RELEASE_RECT.set(release_rect().map(|rect| Rect { x, y, ..rect }));
        }) {
            glib::ControlFlow::Continue
        } else {
            glib::ControlFlow::Break
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use u2ac_desktop::body::{dock_target, DockSide};

    #[test]
    fn staggered_monitors_use_largest_overlap_for_dock_and_fling() {
        use u2ac_desktop::body::dock_target_on_monitors;

        let left = Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        };
        let right = Rect {
            x: 1920,
            y: 900,
            ..left
        };
        let release = Rect {
            x: 1770,
            y: 755,
            w: 320,
            h: 320,
        };
        let monitors = [right, left]; // The center (1930, 915) is on the right.
        let selected = largest_overlap(release, monitors).unwrap();
        assert_eq!(selected, 1); // 48,000 px² left, 29,750 px² right.
        let work = monitors[selected];
        assert_eq!(
            dock_target_on_monitors(
                release,
                work,
                &[right],
                &[DockSide::Bottom],
                24,
                work,
                &[right]
            ),
            Some((DockSide::Bottom, 1600, 760))
        );
        // Even the nearest legal position on the winning monitor is 170 px away.
        // The release must not turn into a first-frame snap larger than the fling cap.
        assert!(crate::drag::fling_path(
            (release.x, release.y),
            (5000.0, 0.0),
            (release.w, release.h),
            work,
            false
        )
        .is_empty());
    }

    #[test]
    fn nudge_during_the_hop_invalidates_the_cached_release() {
        use u2ac_desktop::body::nudged_position;
        let state = &*FLING_GENERATION;
        let token = state.press(1);
        state.start(1, |_| Ok(()), || {}).unwrap();
        state.release(1);
        assert!(state.complete(token, 1));
        let release = Rect {
            x: 10,
            y: 200,
            w: 320,
            h: 320,
        };
        let work = Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        };
        RELEASE_RECT.set(Some(release));
        assert_eq!(
            dock_target(release, work, &[], &[DockSide::Left], 24),
            Some((DockSide::Left, 0, 200))
        );
        let (x, y) = nudged_position(release, work, 40, 0);
        // Same invalidation as an explicit native move (not a delayed X11 configure).
        assert_eq!(crate::invalidate_native_drag(), Some(1));
        assert_eq!(take_release_rect(), None);
        assert!(!state.take_drop(1));
        assert_eq!(
            dock_target(Rect { x, y, ..release }, work, &[], &[DockSide::Left], 24),
            None
        );
    }

    #[test]
    fn button_up_between_ticks_applies_final_delta_before_a_slow_drop() {
        let mut anchor = Anchor {
            pointer: (200, 300),
            window: (28, 200),
        };
        let mut tracker = VelocityTracker::default();
        let mut moves = Vec::new();
        assert_eq!(
            sample(&mut anchor, &mut tracker, 0, (200, 300), true, |p| moves
                .push(p)),
            None
        );
        let velocity = sample(&mut anchor, &mut tracker, 16, (195, 300), false, |p| {
            moves.push(p)
        })
        .unwrap();
        assert_eq!(velocity, (-312.5, 0.0));
        assert_eq!(moves, [(23, 200)]);
        let rect = Rect {
            x: anchor.window.0,
            y: anchor.window.1,
            w: 320,
            h: 320,
        };
        let work = Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        };
        assert!(
            crate::drag::fling_path(anchor.window, velocity, (rect.w, rect.h), work, false)
                .is_empty()
        );
        assert_eq!(
            dock_target(rect, work, &[], &[DockSide::Left], 24),
            Some((DockSide::Left, 0, 200))
        );
    }
}
