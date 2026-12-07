use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DockSide {
    Left,
    Right,
    Bottom,
}

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

pub fn resized_position(
    old: Rect,
    new_w: u32,
    new_h: u32,
    work: Rect,
    docked: Option<DockSide>,
) -> (i32, i32) {
    let left = i64::from(work.x);
    let top = i64::from(work.y);
    let right = (left + i64::from(work.w) - i64::from(new_w)).max(left);
    let bottom = (top + i64::from(work.h) - i64::from(new_h)).max(top);
    let mut x = i64::from(old.x) + (i64::from(old.w) - i64::from(new_w)) / 2;
    let mut y = i64::from(old.y) + i64::from(old.h) - i64::from(new_h);
    match docked {
        Some(DockSide::Left) => x = left,
        Some(DockSide::Right) => x = right,
        Some(DockSide::Bottom) => y = bottom,
        None => (),
    }
    (
        x.clamp(left, right)
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        y.clamp(top, bottom)
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resize_keeps_bottom_centre() {
        let work = Rect {
            x: 0,
            y: 0,
            w: 1000,
            h: 1000,
        };
        let old = Rect {
            x: 100,
            y: 100,
            w: 320,
            h: 320,
        };
        assert_eq!(resized_position(old, 160, 160, work, None), (180, 260));
    }

    #[test]
    fn resize_keeps_dock_edge_flush() {
        let work = Rect {
            x: -500,
            y: 30,
            w: 1000,
            h: 800,
        };
        let old = Rect {
            x: 0,
            y: 200,
            w: 320,
            h: 320,
        };
        assert_eq!(
            resized_position(old, 160, 160, work, Some(DockSide::Left)).0,
            -500
        );
        assert_eq!(
            resized_position(old, 160, 160, work, Some(DockSide::Right)).0,
            340
        );
        assert_eq!(
            resized_position(old, 160, 160, work, Some(DockSide::Bottom)).1,
            670
        );
    }

    #[test]
    fn resize_clamps_into_work_area() {
        let work = Rect {
            x: 0,
            y: 0,
            w: 1000,
            h: 800,
        };
        let old = Rect {
            x: 840,
            y: 640,
            w: 160,
            h: 160,
        };
        assert_eq!(resized_position(old, 320, 320, work, None), (680, 480));
    }
}
