use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DockSide {
    Left,
    Right,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    pub fn contains(self, inner: Self) -> bool {
        inner.x >= self.x
            && inner.y >= self.y
            && i64::from(inner.x) + i64::from(inner.w) <= i64::from(self.x) + i64::from(self.w)
            && i64::from(inner.y) + i64::from(inner.h) <= i64::from(self.y) + i64::from(self.h)
    }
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

pub fn nudged_position(win: Rect, work: Rect, dx: i32, dy: i32) -> (i32, i32) {
    let target = Rect {
        x: win.x.saturating_add(dx),
        y: win.y.saturating_add(dy),
        ..win
    };
    resized_position(target, win.w, win.h, work, None)
}

pub fn on_drag_start(prefs: &mut crate::prefs::Prefs) -> bool {
    prefs.docked.take().is_some()
}

pub fn still_docked(win: Rect, work: Rect, side: DockSide) -> bool {
    edge_distance(win, work, side) <= 2
}

fn edge_distance(win: Rect, work: Rect, side: DockSide) -> i64 {
    match side {
        DockSide::Left => (i64::from(win.x) - i64::from(work.x)).abs(),
        DockSide::Right => {
            (i64::from(win.x) + i64::from(win.w) - i64::from(work.x) - i64::from(work.w)).abs()
        }
        DockSide::Bottom => {
            (i64::from(win.y) + i64::from(win.h) - i64::from(work.y) - i64::from(work.h)).abs()
        }
    }
}

pub fn dock_target(
    win: Rect,
    work: Rect,
    others: &[Rect],
    available: &[DockSide],
    threshold: i32,
) -> Option<(DockSide, i32, i32)> {
    let mut best = None;
    for side in [DockSide::Bottom, DockSide::Left, DockSide::Right] {
        let distance = edge_distance(win, work, side);
        if !available.contains(&side) || distance > i64::from(threshold) {
            continue;
        }
        if edge_shared(work, others, side)
            || best.as_ref().is_some_and(|(d, _, _, _)| *d <= distance)
        {
            continue;
        }
        let (px, py) = resized_position(win, win.w, win.h, work, Some(side));
        best = Some((distance, side, px, py));
    }
    best.map(|(_, side, x, y)| (side, x, y))
}

pub fn edge_shared(area: Rect, others: &[Rect], side: DockSide) -> bool {
    let x = i64::from(area.x);
    let y = i64::from(area.y);
    let right = x + i64::from(area.w);
    let bottom = y + i64::from(area.h);
    others.iter().any(|other| {
        let ox = i64::from(other.x);
        let oy = i64::from(other.y);
        let oright = ox + i64::from(other.w);
        let obottom = oy + i64::from(other.h);
        match side {
            DockSide::Left => (oright - x).abs() <= 1 && oy < bottom && obottom > y,
            DockSide::Right => (ox - right).abs() <= 1 && oy < bottom && obottom > y,
            DockSide::Bottom => (oy - bottom).abs() <= 1 && ox < right && oright > x,
        }
    })
}

pub fn dock_target_on_monitors(
    win: Rect,
    work: Rect,
    other_work: &[Rect],
    available: &[DockSide],
    threshold: i32,
    monitor: Rect,
    other_monitors: &[Rect],
) -> Option<(DockSide, i32, i32)> {
    let outer: Vec<_> = available
        .iter()
        .copied()
        .filter(|side| !edge_shared(monitor, other_monitors, *side))
        .collect();
    dock_target(win, work, other_work, &outer, threshold)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, w: u32, h: u32) -> Rect {
        Rect { x, y, w, h }
    }
    #[test]
    fn nudge_clamps_into_work_area() {
        let work = rect(-200, 20, 800, 600);
        assert_eq!(
            nudged_position(rect(-190, 30, 100, 100), work, -40, -40),
            (-200, 20)
        );
        assert_eq!(
            nudged_position(rect(490, 510, 100, 100), work, 40, 40),
            (500, 520)
        );
        assert_eq!(
            nudged_position(rect(0, 100, 100, 100), work, 8, -8),
            (8, 92)
        );
    }

    const SIDES: &[DockSide] = &[DockSide::Left, DockSide::Right, DockSide::Bottom];
    #[test]
    fn dock_left_within_threshold() {
        assert_eq!(
            dock_target(
                rect(20, 100, 100, 100),
                rect(0, 0, 1000, 800),
                &[],
                SIDES,
                24
            ),
            Some((DockSide::Left, 0, 100))
        );
    }
    #[test]
    fn no_dock_beyond_threshold() {
        assert_eq!(
            dock_target(
                rect(25, 100, 100, 100),
                rect(0, 0, 1000, 800),
                &[],
                SIDES,
                24
            ),
            None
        );
    }
    #[test]
    fn dock_only_declared_sides() {
        assert_eq!(
            dock_target(
                rect(1, 100, 100, 100),
                rect(0, 0, 1000, 800),
                &[],
                &[DockSide::Bottom],
                24
            ),
            None
        );
    }
    #[test]
    fn dock_ignores_edge_shared_with_other_monitor() {
        assert_eq!(
            dock_target(
                rect(900, 100, 100, 100),
                rect(0, 0, 1000, 800),
                &[rect(1000, 0, 1000, 800)],
                SIDES,
                24
            ),
            None
        );
    }
    #[test]
    fn physical_shared_edge_is_excluded_when_work_areas_are_inset() {
        let monitor = rect(0, 0, 1000, 800);
        let others = [rect(1000, 0, 1000, 800)];
        let work = rect(0, 0, 1000, 800);
        let other_work = [rect(1010, 0, 990, 800)];
        assert_eq!(
            dock_target_on_monitors(
                rect(900, 100, 100, 100),
                work,
                &other_work,
                SIDES,
                24,
                monitor,
                &others
            ),
            None
        );
        assert_eq!(
            dock_target_on_monitors(
                rect(0, 100, 100, 100),
                work,
                &other_work,
                SIDES,
                24,
                monitor,
                &others
            ),
            Some((DockSide::Left, 0, 100))
        );
        // Also exclude an inset on the current monitor's work area.
        assert_eq!(
            dock_target_on_monitors(
                rect(890, 100, 100, 100),
                rect(0, 0, 990, 800),
                &other_work,
                SIDES,
                24,
                monitor,
                &others
            ),
            None
        );
    }
    #[test]
    fn dock_prefers_nearest_then_bottom() {
        let work = rect(0, 0, 1000, 800);
        assert_eq!(
            dock_target(rect(10, 685, 100, 100), work, &[], SIDES, 24),
            Some((DockSide::Left, 0, 685))
        );
        assert_eq!(
            dock_target(rect(10, 690, 100, 100), work, &[], SIDES, 24),
            Some((DockSide::Bottom, 10, 700))
        );
    }
    #[test]
    fn dock_with_negative_monitor_coordinates() {
        assert_eq!(
            dock_target(
                rect(-1910, 100, 100, 100),
                rect(-1920, 0, 1920, 1080),
                &[],
                SIDES,
                24
            ),
            Some((DockSide::Left, -1920, 100))
        );
    }
    #[test]
    fn dock_window_larger_than_work_area() {
        assert_eq!(
            dock_target(rect(0, 0, 1200, 900), rect(0, 0, 1000, 800), &[], SIDES, 24),
            Some((DockSide::Left, 0, 0))
        );
    }
    #[test]
    fn shared_edge_partial_overlap() {
        assert_eq!(
            dock_target(
                rect(900, 600, 100, 100),
                rect(0, 0, 1000, 800),
                &[rect(1000, 0, 1000, 400)],
                SIDES,
                24
            ),
            None
        );
    }
    #[test]
    fn still_docked_tolerates_2px() {
        let work = rect(0, 0, 1000, 800);
        assert!(still_docked(rect(2, 100, 100, 100), work, DockSide::Left));
        assert!(!still_docked(rect(3, 100, 100, 100), work, DockSide::Left));
    }
    #[test]
    fn start_drag_clears_dock() {
        let mut prefs = crate::prefs::Prefs {
            docked: Some(DockSide::Bottom),
            ..Default::default()
        };
        assert!(on_drag_start(&mut prefs));
        assert_eq!(prefs.docked, None);
        assert!(!on_drag_start(&mut prefs));
    }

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
