use crate::{
    body::{resized_position, DockSide, Rect},
    prefs::ProactiveLevel,
};
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicU32, Ordering},
    mpsc, Mutex,
};
use std::time::{Duration, Instant};

pub const WALK_SPEED: f64 = 90.0;
pub const WALK_FRAME_MS: u64 = 33;
pub const ARRIVAL_TIMEOUT_MS: u64 = 500;
pub const FOLLOW_STOP: i32 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RoamKind {
    Wander,
    Follow,
    Approach,
    Home,
}

pub fn roam_allowed(
    level: ProactiveLevel,
    reduced: bool,
    docked: bool,
    visible: bool,
) -> Result<(), &'static str> {
    if level == ProactiveLevel::Off {
        Err("off")
    } else if reduced {
        Err("reduced")
    } else if docked {
        Err("docked")
    } else if !visible {
        Err("hidden")
    } else {
        Ok(())
    }
}

pub fn roam_target(
    level: ProactiveLevel,
    kind: RoamKind,
    win: Rect,
    work: Rect,
    home: (i32, i32),
    cursor: Option<(i32, i32)>,
    roll: f64,
) -> Option<(i32, i32)> {
    use ProactiveLevel::{Light, Medium, Off, Strong};
    use RoamKind::{Approach, Follow, Home, Wander};

    if level == Off || win.w > work.w || win.h > work.h {
        return None;
    }

    let place = |x: f64, y: f64, side| {
        let target = Rect {
            x: x.round() as i32,
            y: y.round() as i32,
            ..win
        };
        resized_position(target, win.w, win.h, work, side)
    };
    let half_w = f64::from(win.w) / 2.0;
    let half_h = f64::from(win.h) / 2.0;
    let cursor_target = || cursor.map(|(x, y)| (f64::from(x) - half_w, f64::from(y) - half_h));
    let roll = roll.clamp(0.0, 1.0);
    let span_x = f64::from(work.w - win.w);
    let span_y = f64::from(work.h - win.h);
    let (left, top) = (f64::from(work.x), f64::from(work.y));

    Some(match (level, kind) {
        (_, Home) => place(f64::from(home.0), f64::from(home.1), None),
        (Light, Wander | Approach) => {
            let (hx, _) = place(f64::from(home.0), top, None);
            let band = f64::from(work.w / 6);
            let min_x = (f64::from(hx) - band).max(left);
            let max_x = (f64::from(hx) + band).min(left + span_x);
            let x = if kind == Wander {
                min_x + (max_x - min_x) * roll
            } else {
                cursor_target()?.0.clamp(min_x, max_x)
            };
            place(x, top, Some(DockSide::Bottom))
        }
        (Medium, Wander) => {
            let edge_roll = roll * 3.0;
            if edge_roll < 1.0 {
                place(left + span_x * edge_roll, top, Some(DockSide::Bottom))
            } else if edge_roll < 2.0 {
                place(left, top + span_y * (edge_roll - 1.0), Some(DockSide::Left))
            } else {
                place(
                    left,
                    top + span_y * (edge_roll - 2.0),
                    Some(DockSide::Right),
                )
            }
        }
        (Medium, Approach) => {
            let (x, y) = cursor_target()?;
            [DockSide::Bottom, DockSide::Left, DockSide::Right]
                .map(|side| place(x, y, Some(side)))
                .into_iter()
                .min_by(|&(ax, ay), &(bx, by)| {
                    (f64::from(ax) - x)
                        .hypot(f64::from(ay) - y)
                        .total_cmp(&(f64::from(bx) - x).hypot(f64::from(by) - y))
                })?
        }
        (Strong, Wander) => {
            // Split the roll's fractional bits so the two axes do not trace a diagonal.
            const AXIS_STEPS: u64 = 1 << 26;
            let sample =
                ((roll * (AXIS_STEPS * AXIS_STEPS) as f64) as u64).min(AXIS_STEPS * AXIS_STEPS - 1);
            let x_roll = (sample / AXIS_STEPS) as f64 / (AXIS_STEPS - 1) as f64;
            let y_roll = (sample % AXIS_STEPS) as f64 / (AXIS_STEPS - 1) as f64;
            place(left + span_x * x_roll, top + span_y * y_roll, None)
        }
        (Strong, Approach) => {
            let (x, y) = cursor_target()?;
            place(x, y, None)
        }
        (Medium | Strong, Follow) => {
            let (x, y) = cursor_target()?;
            let (wx, wy) = (f64::from(win.x), f64::from(win.y));
            let stop = f64::from(FOLLOW_STOP);
            if (wx - x).hypot(wy - y) <= stop {
                return None;
            }
            let max = f64::from(i32::MAX);
            let nx = x.clamp(left, (left + span_x).min(max));
            let ny = y.clamp(top, (top + span_y).min(max));
            let (ox, oy) = (nx - x, ny - y);
            let remaining = stop * stop - (ox * ox + oy * oy);
            let (sx, sy) = place(wx, wy, None);
            let (dx, dy) = (f64::from(sx) - nx, f64::from(sy) - ny);
            let length = dx.hypot(dy);
            if remaining <= 0.0 || length == 0.0 {
                return Some(place(nx, ny, None));
            }
            // Intersect the legal segment with the stop circle, measured from its nearest end.
            let (ux, uy) = (dx / length, dy / length);
            let projection = ox * ux + oy * uy;
            let along = ((projection * projection + remaining).sqrt() - projection).min(length);
            place(nx + ux * along, ny + uy * along, None)
        }
        (Light, Follow) | (Off, _) => return None,
    })
}

pub fn roam_path(start: (i32, i32), end: (i32, i32), scale: f64) -> Vec<(i32, i32)> {
    walk_path(start, end, WALK_SPEED * scale, WALK_FRAME_MS)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Arrival {
    Pending,
    Arrived((i32, i32)),
    TimedOut,
}

pub fn roam_arrival(target: (i32, i32), native: Option<(i32, i32)>, timed_out: bool) -> Arrival {
    if timed_out {
        Arrival::TimedOut
    } else if native == Some(target) {
        Arrival::Arrived(target)
    } else {
        Arrival::Pending
    }
}

pub fn walk_path(
    start: (i32, i32),
    end: (i32, i32),
    speed_px_s: f64,
    frame_ms: u64,
) -> Vec<(i32, i32)> {
    if start == end || !speed_px_s.is_finite() || speed_px_s <= 0.0 || frame_ms == 0 {
        return Vec::new();
    }
    let (x, y) = (f64::from(start.0), f64::from(start.1));
    let (dx, dy) = (f64::from(end.0) - x, f64::from(end.1) - y);
    let frames = (dx.hypot(dy) / speed_px_s * 1000.0 / frame_ms as f64).ceil();
    // Reject paths over 512 KiB rather than silently changing the walking speed.
    const MAX_FRAMES: usize = 65_536;
    if frames > MAX_FRAMES as f64 {
        return Vec::new();
    }
    let frames = (frames as usize).max(1);
    (1..=frames)
        .map(|frame| {
            let t = frame as f64 / frames as f64;
            ((x + dx * t).round() as i32, (y + dy * t).round() as i32)
        })
        .collect()
}

#[derive(Default)]
pub struct RoamGen(AtomicU32);

impl RoamGen {
    pub fn start(&self) -> u32 {
        self.0.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
    }

    pub fn cancel(&self) {
        self.start();
    }

    pub fn is_current(&self, g: u32) -> bool {
        self.0.load(Ordering::Relaxed) == g
    }
}

pub struct PreparedRoam {
    pub start: (i32, i32),
    pub path: Vec<(i32, i32)>,
    pub expected_end: (i32, i32),
    level: ProactiveLevel,
    expires: Instant,
    id: u32,
}

#[derive(Default)]
struct RoamPlayback {
    active: Option<(u32, mpsc::Sender<()>)>,
    prepared: Option<PreparedRoam>,
}

#[derive(Default)]
pub struct RoamState {
    pub gen: RoamGen,
    playback: Mutex<RoamPlayback>,
}

impl RoamState {
    pub fn start(&self) -> (u32, mpsc::Receiver<()>) {
        let mut playback = self.playback.lock().unwrap();
        let generation = self.gen.start();
        let (send, receive) = mpsc::channel();
        playback.prepared = None;
        playback.active = Some((generation, send));
        (generation, receive)
    }

    pub fn reserve_preparation(&self) -> (u32, Option<u32>) {
        let mut playback = self.playback.lock().unwrap();
        let active = playback.active.take().map(|(id, _)| id);
        playback.prepared = None;
        (self.gen.start(), active)
    }

    pub fn prepare(
        &self,
        id: u32,
        start: (i32, i32),
        path: Vec<(i32, i32)>,
        expected_end: (i32, i32),
        level: ProactiveLevel,
        now: Instant,
    ) -> bool {
        let mut playback = self.playback.lock().unwrap();
        if !self.gen.is_current(id) || playback.active.is_some() {
            return false;
        }
        playback.prepared = Some(PreparedRoam {
            start,
            path,
            expected_end,
            level,
            expires: now + Duration::from_secs(3),
            id,
        });
        true
    }

    pub fn activate(
        &self,
        id: u32,
        position: (i32, i32),
        level: ProactiveLevel,
        now: Instant,
    ) -> Option<(u32, mpsc::Receiver<()>, PreparedRoam)> {
        let mut playback = self.playback.lock().unwrap();
        if playback.prepared.as_ref()?.id != id {
            return None;
        }
        let prepared = playback.prepared.take()?;
        if prepared.start != position || prepared.level != level || now >= prepared.expires {
            return None;
        }
        let (send, receive) = mpsc::channel();
        playback.active = Some((id, send));
        Some((id, receive, prepared))
    }

    pub fn is_playing(&self) -> bool {
        self.playback.lock().unwrap().active.is_some()
    }

    pub fn acknowledge_frame(&self, generation: u32) -> bool {
        self.playback
            .lock()
            .unwrap()
            .active
            .as_ref()
            .is_some_and(|(active, timer)| *active == generation && timer.send(()).is_ok())
    }

    pub fn finish(&self, generation: u32) -> bool {
        self.stop(Some(generation)).is_some()
    }

    pub fn cancel(&self) -> Option<u32> {
        self.stop(None)
    }

    pub fn cancel_generation(&self, generation: u32) -> Option<u32> {
        let mut playback = self.playback.lock().unwrap();
        if !self.gen.is_current(generation) {
            return None;
        }
        playback.prepared = None;
        let active = playback.active.take().map(|(id, _)| id);
        self.gen.cancel();
        active
    }

    pub fn invalidate_preparation(&self) {
        let mut playback = self.playback.lock().unwrap();
        if playback.active.is_none() {
            playback.prepared = None;
            self.gen.cancel();
        }
    }

    fn stop(&self, generation: Option<u32>) -> Option<u32> {
        let mut playback = self.playback.lock().unwrap();
        if generation.is_none() {
            playback.prepared = None;
            self.gen.cancel();
        }
        let active = playback.active.as_ref()?.0;
        if generation.is_some_and(|expected| expected != active) {
            return None;
        }
        self.gen.cancel();
        playback.active = None;
        Some(active)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{body::Rect, prefs::ProactiveLevel::*};

    #[test]
    fn roam_allowed_rejects_disabled_motion_and_hidden_or_docked_windows() {
        assert_eq!(roam_allowed(Off, true, true, false), Err("off"));
        assert_eq!(roam_allowed(Light, true, true, false), Err("reduced"));
        assert_eq!(roam_allowed(Medium, false, true, false), Err("docked"));
        assert_eq!(roam_allowed(Strong, false, false, false), Err("hidden"));
        assert_eq!(roam_allowed(Light, false, false, true), Ok(()));
    }

    #[test]
    fn roam_arrival_waits_for_native_position_or_times_out() {
        let target = (100, 200);
        assert_eq!(
            roam_arrival(target, Some((98, 200)), false),
            Arrival::Pending
        );
        assert_eq!(roam_arrival(target, None, false), Arrival::Pending);
        assert_eq!(
            roam_arrival(target, Some(target), false),
            Arrival::Arrived(target)
        );
        assert_eq!(
            roam_arrival(target, Some((98, 200)), true),
            Arrival::TimedOut
        );
        assert_eq!(roam_arrival(target, Some(target), true), Arrival::TimedOut);
    }

    #[test]
    fn roam_arrival_rejects_the_penultimate_frame() {
        let target = (103, 203);
        let path = roam_path((100, 200), target, 1.0);
        let penultimate = path[path.len() - 2];
        assert_eq!(penultimate, (102, 202));
        assert_eq!(
            roam_arrival(target, Some(penultimate), false),
            Arrival::Pending
        );
    }

    #[test]
    fn roam_path_at_double_dpi_preserves_timing() {
        let normal = roam_path((100, 100), (190, 100), 1.0);
        let double = roam_path((200, 200), (380, 200), 2.0);
        assert_eq!(normal.len(), 31);
        assert_eq!(double.len(), normal.len());
        assert_eq!(double.last(), Some(&(380, 200)));
    }

    #[test]
    fn home_survives_restart_after_roam_arrival() {
        use crate::prefs::Prefs;
        let mut prefs: Prefs = serde_json::from_str(r#"{"x":750,"y":400}"#).unwrap();
        assert_eq!(prefs.avatar_home((0, 0)), (750, 400));
        assert!(prefs.record_avatar_position((800, 400), true));
        assert!(prefs.record_avatar_position((980, 400), false));
        let restored: Prefs = serde_json::from_value(serde_json::to_value(prefs).unwrap()).unwrap();
        assert_eq!(restored.x.zip(restored.y), Some((980, 400)));
        let home = restored.avatar_home((980, 400));
        assert_eq!(
            roam_target(Light, RoamKind::Home, WIN, WORK, home, None, 0.5),
            Some((800, 400))
        );
        assert_eq!(
            roam_target(Light, RoamKind::Wander, WIN, WORK, home, None, 1.0),
            roam_target(Light, RoamKind::Wander, WIN, WORK, (800, 400), None, 1.0)
        );
    }

    #[test]
    fn cancelling_playback_disconnects_timer_and_rejects_queued_frames() {
        let roam = RoamState::default();
        let (generation, timer) = roam.start();
        assert_eq!(roam.cancel(), Some(generation));
        assert_eq!(roam.cancel(), None);
        assert_eq!(timer.try_recv(), Err(mpsc::TryRecvError::Disconnected));
        let (next, _) = roam.start();
        assert!(!roam.gen.is_current(generation));
        assert!(!roam.acknowledge_frame(generation));
        assert!(!roam.finish(generation));
        assert!(roam.gen.is_current(next));
    }

    const WORK: Rect = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1040,
    };
    const HOME: (i32, i32) = (800, 784);
    const WIN: Rect = Rect {
        x: HOME.0,
        y: HOME.1,
        w: 256,
        h: 256,
    };
    const KINDS: [RoamKind; 4] = [
        RoamKind::Wander,
        RoamKind::Follow,
        RoamKind::Approach,
        RoamKind::Home,
    ];

    fn rolls() -> impl Iterator<Item = f64> {
        (0..100).map(|i| f64::from(i) / 99.0)
    }

    fn assert_inside(work: Rect, (x, y): (i32, i32)) {
        assert!(work.contains(Rect { x, y, ..WIN }));
    }

    #[test]
    fn off_never_moves() {
        for kind in KINDS {
            assert_eq!(
                roam_target(Off, kind, WIN, WORK, HOME, Some((100, 100)), 0.5),
                None
            );
        }
    }

    #[test]
    fn light_wander_stays_in_band() {
        for roll in rolls() {
            let (x, y) = roam_target(Light, RoamKind::Wander, WIN, WORK, HOME, None, roll).unwrap();
            assert_eq!(y, HOME.1);
            assert!((x - HOME.0).abs() <= 320);
            assert_inside(WORK, (x, y));
        }
    }

    #[test]
    fn light_approach_stays_in_band() {
        assert_eq!(
            roam_target(
                Light,
                RoamKind::Approach,
                WIN,
                WORK,
                HOME,
                Some((100, 100)),
                0.5
            ),
            Some((480, 784))
        );
    }

    #[test]
    fn light_wanders_and_approaches_along_bottom_even_when_home_is_mid_screen() {
        let home = (800, 400);
        assert_eq!(
            roam_target(Light, RoamKind::Wander, WIN, WORK, home, None, 1.0),
            Some((1120, 784))
        );
        assert_eq!(
            roam_target(
                Light,
                RoamKind::Approach,
                WIN,
                WORK,
                home,
                Some((100, 100)),
                0.5
            ),
            Some((480, 784))
        );
        assert_eq!(
            roam_target(Light, RoamKind::Home, WIN, WORK, home, None, 0.5),
            Some(home)
        );
    }

    #[test]
    fn medium_wander_on_edges() {
        for roll in rolls() {
            let (x, y) =
                roam_target(Medium, RoamKind::Wander, WIN, WORK, HOME, None, roll).unwrap();
            assert!(x == 0 || x == 1664 || y == 784);
            assert_inside(WORK, (x, y));
        }
    }

    #[test]
    fn strong_wander_anywhere_inside() {
        let mut reaches_interior = false;
        for roll in rolls() {
            let (x, y) =
                roam_target(Strong, RoamKind::Wander, WIN, WORK, HOME, None, roll).unwrap();
            reaches_interior |= x > 0 && x < 1664 && y > 0 && y < 784;
            assert_inside(WORK, (x, y));
        }
        assert!(reaches_interior);
    }

    #[test]
    fn approach_uses_nearest_allowed_position() {
        let cursor = Some((1600, 600));
        assert_eq!(
            roam_target(Medium, RoamKind::Approach, WIN, WORK, HOME, cursor, 0.5),
            Some((1664, 472))
        );
        assert_eq!(
            roam_target(Strong, RoamKind::Approach, WIN, WORK, HOME, cursor, 0.5),
            Some((1472, 472))
        );
    }

    #[test]
    fn follow_stops_short() {
        let cursor = (1325, 448);
        for level in [Medium, Strong] {
            let (x, y) =
                roam_target(level, RoamKind::Follow, WIN, WORK, HOME, Some(cursor), 0.5).unwrap();
            let distance = f64::from(x + 128 - cursor.0).hypot(f64::from(y + 128 - cursor.1));
            assert!((distance - f64::from(FOLLOW_STOP)).abs() <= 1.0);
            assert_eq!(
                roam_target(
                    level,
                    RoamKind::Follow,
                    WIN,
                    WORK,
                    HOME,
                    Some((900, 900)),
                    0.5
                ),
                None
            );
        }
        assert_eq!(
            roam_target(Light, RoamKind::Follow, WIN, WORK, HOME, Some(cursor), 0.5),
            None
        );
    }

    #[test]
    fn follow_reaches_stop_radius_near_edges() {
        let cases = [
            ((0, 572), (28, 200), (0, 138)),
            ((1664, 572), (1892, 200), (1664, 138)),
            ((200, 572), (28, 200), (14, 108)),
        ];
        for level in [Medium, Strong] {
            for ((x, y), cursor, expected) in cases {
                let win = Rect { x, y, ..WIN };
                let target =
                    roam_target(level, RoamKind::Follow, win, WORK, HOME, Some(cursor), 0.5)
                        .unwrap();
                assert_eq!(target, expected);
                assert_inside(WORK, target);
                let distance = f64::from(target.0 + 128 - cursor.0)
                    .hypot(f64::from(target.1 + 128 - cursor.1));
                assert!((distance - f64::from(FOLLOW_STOP)).abs() <= 1.0);
            }
        }
    }

    #[test]
    fn follow_uses_nearest_position_when_stop_radius_is_unreachable() {
        assert_eq!(
            roam_target(Strong, RoamKind::Follow, WIN, WORK, HOME, Some((0, 0)), 0.5),
            Some((0, 0))
        );
    }

    #[test]
    fn cursor_kinds_require_cursor() {
        for kind in [RoamKind::Follow, RoamKind::Approach] {
            assert_eq!(roam_target(Strong, kind, WIN, WORK, HOME, None, 0.5), None);
        }
    }

    #[test]
    fn negative_monitor() {
        let work = Rect {
            x: -1920,
            y: -200,
            w: 1920,
            h: 1080,
        };
        let win = Rect {
            x: -1120,
            y: 624,
            ..WIN
        };
        for level in [Light, Medium, Strong] {
            for kind in KINDS {
                if let Some(target) = roam_target(
                    level,
                    kind,
                    win,
                    work,
                    (win.x, win.y),
                    Some((-1600, 100)),
                    0.45,
                ) {
                    assert_inside(work, target);
                } else {
                    assert_eq!((level, kind), (Light, RoamKind::Follow));
                }
            }
        }
    }

    #[test]
    fn home_clamps_to_work_area() {
        assert_eq!(
            roam_target(Medium, RoamKind::Home, WIN, WORK, (-1, 1000), None, 0.5),
            Some((0, 784))
        );
    }

    #[test]
    fn window_larger_than_work() {
        let win = Rect {
            w: WORK.w + 1,
            ..WIN
        };
        for kind in KINDS {
            assert_eq!(
                roam_target(Strong, kind, win, WORK, HOME, Some((100, 100)), 0.5),
                None
            );
        }
    }

    #[test]
    fn walk_path_has_even_steps_and_includes_end() {
        let path = walk_path((0, 0), (90, 0), WALK_SPEED, WALK_FRAME_MS);
        assert!((31..=32).contains(&path.len()));
        assert_eq!(path.last(), Some(&(90, 0)));
        let mut last = 0;
        for (x, y) in path {
            assert!((2..=3).contains(&(x - last)));
            assert_eq!(y, 0);
            last = x;
        }
        assert!(walk_path(HOME, HOME, WALK_SPEED, WALK_FRAME_MS).is_empty());
    }

    #[test]
    fn walk_path_rejects_invalid_timing() {
        for speed in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(walk_path((0, 0), (90, 0), speed, WALK_FRAME_MS).is_empty());
        }
        assert!(walk_path((0, 0), (90, 0), WALK_SPEED, 0).is_empty());
    }

    #[test]
    fn walk_path_rejects_excessive_frame_count() {
        assert!(walk_path((0, 0), (90, 0), 1e-15, WALK_FRAME_MS).is_empty());
    }

    #[test]
    fn prepared_roam_is_stationary_until_started_and_cannot_be_reused() {
        use std::time::{Duration, Instant};
        let state = RoamState::default();
        let now = Instant::now();
        let make = || {
            let (id, _) = state.reserve_preparation();
            assert!(state.prepare(id, (10, 20), vec![(12, 20)], (12, 20), Strong, now));
            id
        };
        let id = make();
        assert!(!state.is_playing());
        assert!(state.activate(id, (10, 20), Strong, now).is_some());
        assert!(state.is_playing());
        assert!(state.activate(id, (10, 20), Strong, now).is_none());
        state.cancel();
        let id = make();
        assert!(state.activate(id, (11, 20), Strong, now).is_none());
        let id = make();
        assert!(state
            .activate(id, (10, 20), Strong, now + Duration::from_secs(4))
            .is_none());
        let id = make();
        state.cancel();
        assert!(state.activate(id, (10, 20), Strong, now).is_none());
        let id = make();
        assert!(state.activate(id, (10, 20), Medium, now).is_none());
        let old = make();
        let new = make();
        assert!(state.activate(old, (10, 20), Strong, now).is_none());
        assert!(!state.is_playing());
        assert!(state.activate(new, (10, 20), Strong, now).is_some());
        state.cancel();
        let (reserved, _) = state.reserve_preparation();
        state.cancel();
        assert!(!state.prepare(reserved, (10, 20), vec![(12, 20)], (12, 20), Strong, now));
    }

    #[test]
    fn scoped_cancel_and_level_change_leave_new_or_active_roams_alone() {
        let state = RoamState::default();
        let now = Instant::now();
        let (old, _) = state.reserve_preparation();
        assert!(state.prepare(old, (0, 0), vec![(1, 0)], (1, 0), Strong, now));
        let (new, _) = state.reserve_preparation();
        assert!(state.prepare(new, (0, 0), vec![(1, 0)], (1, 0), Strong, now));
        assert_eq!(state.cancel_generation(old), None);
        assert!(state.activate(new, (0, 0), Strong, now).is_some());
        state.invalidate_preparation();
        assert!(state.is_playing());
        assert_eq!(state.cancel_generation(old), None);
        assert_eq!(state.cancel_generation(new), Some(new));
        let (pending, _) = state.reserve_preparation();
        state.invalidate_preparation();
        assert!(!state.prepare(pending, (0, 0), vec![(1, 0)], (1, 0), Strong, now));
    }

    #[test]
    fn roam_gen_invalidates_previous_walks() {
        let gen = RoamGen::default();
        let first = gen.start();
        assert!(gen.is_current(first));
        gen.cancel();
        assert!(!gen.is_current(first));
        let second = gen.start();
        let third = gen.start();
        assert!(!gen.is_current(second));
        assert!(gen.is_current(third));
    }
}
