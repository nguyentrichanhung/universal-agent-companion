//! GTK owns the pointer during a Rose drag on X11. A window-manager move grab
//! (notably Mutter's) can discard configure requests until the button is up.

use gtk::{gdk, glib, prelude::*};
use std::{cell::RefCell, time::Duration};
use tauri::{PhysicalPosition, WebviewWindow};

type Point = (i32, i32);

struct Anchor {
    pointer: Point,
    window: Point,
}

impl Anchor {
    fn follow(&mut self, pointer: Point) -> Option<Point> {
        if self.pointer == pointer {
            return None;
        }
        self.window.0 += pointer.0 - self.pointer.0;
        self.window.1 += pointer.1 - self.pointer.1;
        self.pointer = pointer;
        Some(self.window)
    }
}

struct Drag {
    anchor: Anchor,
    seat: gdk::Seat,
    timer: glib::SourceId,
}

thread_local! {
    static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
}

pub fn cancel() {
    if let Some(drag) = DRAG.take() {
        drag.seat.ungrab();
        drag.timer.remove();
    }
}

pub fn start(window: &WebviewWindow) -> Result<bool, &'static str> {
    const FAILED: &str = "Không kéo được cửa sổ";
    let native = window.gtk_window().map_err(|_| FAILED)?;
    let display = WidgetExt::display(&native);
    if display.type_().name() != "GdkX11Display" {
        return Ok(false);
    }
    cancel();
    let surface = native.window().ok_or(FAILED)?;
    let seat = display.default_seat().ok_or(FAILED)?;
    let pointer = seat.pointer().ok_or(FAILED)?;
    let root = display.default_screen().root_window().ok_or(FAILED)?;
    let (_, x, y, buttons) = root.device_position(&pointer);
    if !buttons.contains(gdk::ModifierType::BUTTON1_MASK)
        || seat.grab(
            &surface,
            gdk::SeatCapabilities::POINTER,
            false,
            None,
            None,
            None,
        ) != gdk::GrabStatus::Success
    {
        return Err(FAILED);
    }
    let anchor = Anchor {
        pointer: (x, y),
        window: native.position(),
    };
    let timer = glib::timeout_add_local(Duration::from_millis(16), move || {
        let (_, x, y, buttons) = root.device_position(&pointer);
        if !native.is_visible() || !buttons.contains(gdk::ModifierType::BUTTON1_MASK) {
            if let Some(drag) = DRAG.take() {
                drag.seat.ungrab();
            }
            return glib::ControlFlow::Break;
        }
        let position = DRAG.with_borrow_mut(|drag| drag.as_mut()?.anchor.follow((x, y)));
        if let Some((x, y)) = position {
            native.move_(x, y);
        }
        glib::ControlFlow::Continue
    });
    DRAG.replace(Some(Drag {
        anchor,
        seat,
        timer,
    }));
    Ok(true)
}

pub fn rebase(window: &WebviewWindow, target: PhysicalPosition<i32>) {
    DRAG.with_borrow_mut(|drag| {
        if let (Some(drag), Ok(native)) = (drag, window.gtk_window()) {
            let logical = target.to_logical::<i32>(f64::from(native.scale_factor()));
            drag.anchor.window = (logical.x, logical.y);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::Anchor;

    #[test]
    fn resumed_motion_starts_at_snap_not_at_previous_window_position() {
        let mut anchor = Anchor {
            pointer: (245, 500),
            window: (86, 410),
        };
        assert_eq!(anchor.follow((245, 500)), None);
        anchor.window = (70, 410);
        assert_eq!(anchor.follow((245, 500)), None);
        assert_eq!(anchor.follow((250, 503)), Some((75, 413)));
        assert_eq!(anchor.follow((251, 504)), Some((76, 414)));
    }
}
