use tauri::{LogicalSize, PhysicalPosition, PhysicalSize};
use u2ac_desktop::{
    body::{dock_target as snap, edge_shared, resized_position, DockSide, Rect},
    prefs::Prefs,
};

#[derive(Clone, Copy)]
pub(crate) struct Screen {
    pub(crate) frame: Rect,
    pub(crate) work: Rect,
    scale: f64,
}

impl Screen {
    pub(crate) fn from_backing(frame: Rect, work: Rect, scale: f64) -> Self {
        // Tao scales each display's global origin by that display's backing scale.
        Self {
            frame: point_rect(frame, scale),
            work: point_rect(work, scale),
            scale,
        }
    }
}

pub(crate) fn point_origin(position: PhysicalPosition<i32>, scale: f64) -> (i32, i32) {
    let points = position.to_logical::<i32>(scale);
    (points.x, points.y)
}

pub(crate) fn point_rect(rect: Rect, scale: f64) -> Rect {
    let (x, y) = point_origin(PhysicalPosition::new(rect.x, rect.y), scale);
    let size = PhysicalSize::new(rect.w, rect.h).to_logical::<u32>(scale);
    Rect {
        x,
        y,
        w: size.width,
        h: size.height,
    }
}

pub(crate) fn restore_screen(prefs: &mut Prefs, screens: &[Screen]) -> Option<usize> {
    let (x, y) = prefs.x.zip(prefs.y)?;
    let (index, x, y) = screens.iter().enumerate().find_map(|(index, screen)| {
        let (x, y) = if prefs.position_in_points {
            (x, y)
        } else {
            // Old prefs have no source scale; try each display's backing space.
            point_origin(PhysicalPosition::new(x, y), screen.scale)
        };
        screen
            .frame
            .contains(Rect { x, y, w: 1, h: 1 })
            .then_some((index, x, y))
    })?;
    (prefs.x, prefs.y, prefs.position_in_points) = (Some(x), Some(y), true);
    Some(index)
}

pub(crate) fn dock_target(
    win: Rect,
    screen: Screen,
    screens: impl IntoIterator<Item = Screen>,
    available: &[DockSide],
    threshold: i32,
) -> Option<(DockSide, i32, i32)> {
    let others: Vec<_> = screens
        .into_iter()
        .map(|other| other.frame)
        .filter(|&frame| frame != screen.frame)
        .collect();
    let outer: Vec<_> = available
        .iter()
        .copied()
        .filter(|&side| {
            let Some((_, x, y)) = snap(win, screen.work, &[], &[side], threshold) else {
                return false;
            };
            // Check only the span the snapped window would occupy along the display edge.
            let span = match side {
                DockSide::Left | DockSide::Right => Rect {
                    y,
                    h: win.h,
                    ..screen.frame
                },
                DockSide::Bottom => Rect {
                    x,
                    w: win.w,
                    ..screen.frame
                },
            };
            !edge_shared(span, &others, side)
        })
        .collect();
    snap(win, screen.work, &[], &outer, threshold)
}

pub(crate) fn nudge_keeps_dock(
    win: Rect,
    screen: Screen,
    screens: impl IntoIterator<Item = Screen>,
    side: DockSide,
) -> bool {
    dock_target(win, screen, screens, &[side], 2).is_some()
}

pub(crate) fn resize_target(
    old: Rect,
    size: LogicalSize<u32>,
    screen: Screen,
    screens: impl IntoIterator<Item = Screen>,
    docked: Option<DockSide>,
) -> ((i32, i32), Option<DockSide>) {
    let position = |side| resized_position(old, size.width, size.height, screen.work, side);
    if let Some(side) = docked {
        let (x, y) = position(docked);
        let resized = Rect {
            x,
            y,
            w: size.width,
            h: size.height,
        };
        if dock_target(resized, screen, screens, &[side], 0).is_some() {
            return ((x, y), docked);
        }
    }
    (position(None), None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_geometry;
    use tauri::PhysicalPosition;
    use DockSide::{Bottom, Left, Right};

    fn rect(x: i32, y: i32, w: u32, h: u32) -> Rect {
        Rect { x, y, w, h }
    }

    #[test]
    fn mixed_scale_horizontal_seams_are_not_dockable_on_either_display() {
        // Both left/right arrangements, including negative global origins and
        // each choice of primary. The 2x work area stops 20pt before its right edge.
        for (external_x, retina_x, external_side, retina_side) in [
            (-1000, 0, Right, Left),
            (0, 1000, Right, Left),
            (800, 0, Left, Right),
            (0, -800, Left, Right),
        ] {
            let external_frame = rect(external_x, 0, 1000, 800);
            let retina_frame = rect(retina_x * 2, 0, 1600, 1200);
            let external = Screen::from_backing(external_frame, external_frame, 1.0);
            let retina = Screen::from_backing(retina_frame, rect(retina_x * 2, 0, 1560, 1200), 2.0);
            let external_drop = rect(
                external_x + if external_side == Right { 675 } else { 5 },
                100,
                320,
                320,
            );
            let retina_drop = rect(
                retina_x + if retina_side == Right { 455 } else { 5 },
                100,
                320,
                320,
            );
            assert_eq!(
                dock_target(
                    external_drop,
                    external,
                    [external, retina],
                    &[external_side],
                    24
                ),
                None
            );
            assert_eq!(
                dock_target(retina_drop, retina, [external, retina], &[retina_side], 24),
                None
            );
        }
    }

    #[test]
    fn identical_backing_rectangles_do_not_hide_a_shared_edge() {
        let backing = rect(2000, 0, 2000, 1200);
        let retina = Screen::from_backing(backing, backing, 2.0);
        let external = Screen::from_backing(backing, backing, 1.0);
        for (screen, win, side) in [
            (retina, rect(1675, 100, 320, 320), Right),
            (external, rect(2005, 100, 320, 320), Left),
        ] {
            assert_eq!(
                dock_target(win, screen, [retina, external], &[side], 24),
                None
            );
        }
    }

    #[test]
    fn external_above_retina_only_docks_along_unshared_bottom_segment() {
        for (external_x, external_y, retina_frame) in [
            (0, 0, rect(1884, 2880, 2880, 1800)),
            (-942, -1440, rect(0, 0, 2880, 1800)),
        ] {
            let frame = rect(external_x, external_y, 3440, 1440);
            let external =
                Screen::from_backing(frame, rect(external_x, external_y, 3440, 1400), 1.0);
            let retina = Screen::from_backing(retina_frame, retina_frame, 2.0);
            assert_eq!(
                dock_target(
                    rect(external_x + 1551, external_y + 1078, 320, 320),
                    external,
                    [external, retina],
                    &[Bottom],
                    24
                ),
                None
            );
            assert_eq!(
                dock_target(
                    rect(external_x + 2380, external_y + 1078, 320, 320),
                    external,
                    [external, retina],
                    &[Bottom],
                    24
                ),
                None,
                "even a small overlap blocks a snap"
            );
            assert_eq!(
                dock_target(
                    rect(external_x + 3120, external_y + 1078, 320, 320),
                    external,
                    [external, retina],
                    &[Bottom],
                    24
                ),
                Some((Bottom, external_x + 3120, external_y + 1080))
            );
        }
    }

    #[test]
    fn growing_a_bottom_dock_rechecks_the_new_span() {
        let external = Screen::from_backing(rect(0, 0, 3440, 1440), rect(0, 0, 3440, 1400), 1.0);
        let backing = rect(1884, 2880, 2880, 1800);
        let retina = Screen::from_backing(backing, backing, 2.0);
        let screens = [external, retina];
        let old = rect(2400, 1080, 320, 320);
        assert_eq!(
            dock_target(old, external, screens, &[Bottom], 0),
            Some((Bottom, 2400, 1080))
        );
        assert_eq!(
            resize_target(
                old,
                LogicalSize::new(480, 480),
                external,
                screens,
                Some(Bottom)
            ),
            ((2320, 920), None)
        );
        assert_eq!(
            resize_target(
                old,
                LogicalSize::new(240, 240),
                external,
                screens,
                Some(Bottom)
            ),
            ((2440, 1160), Some(Bottom))
        );
    }

    #[test]
    fn nudging_along_a_bottom_dock_clears_it_only_when_crossing_the_seam() {
        use u2ac_desktop::body::nudged_position;

        let external = Screen::from_backing(rect(0, 0, 3440, 1440), rect(0, 0, 3440, 1400), 1.0);
        let backing = rect(1884, 2880, 2880, 1800);
        let retina = Screen::from_backing(backing, backing, 2.0);
        let screens = [external, retina];
        let old = rect(2400, 1080, 320, 320);
        // The shared segment ends at x=2382. Touching is fine; overlapping is not.
        for (dx, expected_x, keeps_dock) in [(-18, 2382, true), (-40, 2360, false)] {
            let (x, y) = nudged_position(old, external.work, dx, 0);
            assert_eq!((x, y), (expected_x, 1080));
            assert_eq!(
                nudge_keeps_dock(Rect { x, y, ..old }, external, screens, Bottom),
                keeps_dock
            );
        }
    }

    #[test]
    fn mixed_scale_saved_positions_restore_and_clamp_in_points() {
        for (external_x, external_y, retina_x, retina_y) in [
            (-3440, 0, 0, 0),
            (0, 0, 3440, 0),
            (1440, 0, 0, 0),
            (0, 0, -1440, 0),
            (0, 0, 942, 1440),
            (-942, -1440, 0, 0),
        ] {
            let external = rect(external_x, external_y, 3440, 1440);
            let retina = rect(retina_x * 2, retina_y * 2, 2880, 1800);
            let retina_work = rect(retina.x, retina.y + 48, 2880, 1712);
            let screens = [
                Screen::from_backing(external, external, 1.0),
                Screen::from_backing(retina, retina_work, 2.0),
            ];
            for (legacy, origin, want) in [
                (
                    false,
                    (retina_x + 609, retina_y + 45),
                    (retina_x + 609, retina_y + 45),
                ),
                (
                    true,
                    (retina_x + 609, retina_y + 45),
                    (retina_x + 609, retina_y + 45),
                ),
                (
                    false,
                    (retina_x + 1430, retina_y + 6),
                    (retina_x + 1120, retina_y + 24),
                ),
                (
                    false,
                    (retina_x + 20, retina_y + 890),
                    (retina_x + 20, retina_y + 560),
                ),
            ] {
                let factor = if legacy { 2 } else { 1 };
                let mut prefs: Prefs = serde_json::from_value(serde_json::json!({
                    "x": origin.0 * factor, "y": origin.1 * factor, "position_in_points": !legacy,
                }))
                .unwrap();
                let i = restore_screen(&mut prefs, &screens).expect("saved Retina display");
                assert_eq!(i, 1);
                let (_, position) =
                    startup_geometry(&mut prefs, screens[i].work, 1.0, |_, _| false);
                assert_eq!(position, PhysicalPosition::new(want.0, want.1));
                assert_eq!((prefs.x, prefs.y), (Some(want.0), Some(want.1)));
                assert_eq!(
                    restore_screen(&mut prefs, &screens),
                    Some(1),
                    "reopen again without migrating twice"
                );
            }
        }
    }
}
