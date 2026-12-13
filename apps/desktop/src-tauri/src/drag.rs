use std::{collections::VecDeque, sync::Mutex};
use u2ac_desktop::body::Rect;

pub struct Anchor {
    pub pointer: (i32, i32),
    pub window: (i32, i32),
}

impl Anchor {
    pub fn follow(&mut self, pointer: (i32, i32)) -> Option<(i32, i32)> {
        if self.pointer == pointer {
            return None;
        }
        self.window.0 += pointer.0 - self.pointer.0;
        self.window.1 += pointer.1 - self.pointer.1;
        self.pointer = pointer;
        Some(self.window)
    }
}

#[derive(Default)]
pub struct VelocityTracker {
    samples: VecDeque<(u64, (i32, i32))>,
    last_motion: Option<u64>,
}

impl VelocityTracker {
    pub fn push(&mut self, at_ms: u64, pointer: (i32, i32)) {
        if self
            .samples
            .back()
            .is_some_and(|sample| sample.1 != pointer)
        {
            self.last_motion = Some(at_ms);
        }
        self.samples.push_back((at_ms, pointer));
        while self
            .samples
            .front()
            .is_some_and(|sample| at_ms.saturating_sub(sample.0) > 80)
        {
            self.samples.pop_front();
        }
    }

    pub fn release_velocity(&self, at_ms: u64) -> (f64, f64) {
        if !self
            .last_motion
            .is_some_and(|t| at_ms.saturating_sub(t) <= 50)
        {
            return (0.0, 0.0);
        }
        let mut samples = self
            .samples
            .iter()
            .filter(|sample| sample.0 <= at_ms && at_ms - sample.0 <= 80);
        let Some(first) = samples.next() else {
            return (0.0, 0.0);
        };
        let Some(last) = samples.next_back() else {
            return (0.0, 0.0);
        };
        let elapsed = last.0.saturating_sub(first.0);
        if elapsed == 0 {
            return (0.0, 0.0);
        }
        let scale = 1000.0 / elapsed as f64;
        (
            (f64::from(last.1 .0) - f64::from(first.1 .0)) * scale,
            (f64::from(last.1 .1) - f64::from(first.1 .1)) * scale,
        )
    }
}

pub const DRAG_FAILED: &str = "Không kéo được cửa sổ";

#[derive(Default)]
struct Gesture {
    generation: u32,
    pressed: Option<u32>,
    active: Option<u32>,
    drop: Option<u32>,
}

#[derive(Default)]
pub struct FlingGen(Mutex<Gesture>);

#[derive(Debug, PartialEq, Eq)]
pub enum FlingFrame {
    Stale,
    Cancel,
    Complete,
    Move,
}

impl FlingGen {
    pub fn check_roam(&self) -> Result<(), &'static str> {
        let gesture = self.0.lock().unwrap();
        if gesture.pressed.is_some() || gesture.active.is_some() {
            Err("dragging")
        } else {
            Ok(())
        }
    }

    pub fn press(&self, id: u32) -> u32 {
        let mut gesture = self.0.lock().unwrap();
        gesture.generation = gesture.generation.wrapping_add(1);
        gesture.pressed = Some(id);
        gesture.active = None;
        // A completed drop may still finish after a stationary click, but not while held.
        gesture.generation
    }

    pub fn release(&self, id: u32) {
        let mut gesture = self.0.lock().unwrap();
        if gesture.pressed == Some(id) {
            gesture.pressed = None;
        }
    }

    pub fn is_held(&self, id: u32) -> bool {
        self.0.lock().unwrap().pressed == Some(id)
    }

    pub fn start(
        &self,
        id: u32,
        driver: impl FnOnce(u32) -> Result<(), &'static str>,
        on_accepted: impl FnOnce(),
    ) -> Result<(), &'static str> {
        let generation = {
            let gesture = self.0.lock().unwrap();
            if gesture.pressed != Some(id) || gesture.active.is_some() {
                return Err(DRAG_FAILED);
            }
            gesture.generation
        };
        driver(generation)?;
        {
            let mut gesture = self.0.lock().unwrap();
            if gesture.generation != generation {
                return Err(DRAG_FAILED);
            }
            gesture.active = Some(id);
            gesture.drop = None;
        }
        on_accepted();
        Ok(())
    }

    pub fn is_current(&self, generation: u32) -> bool {
        self.0.lock().unwrap().generation == generation
    }

    pub fn frame(&self, generation: u32, interactive: bool, reduced: bool) -> FlingFrame {
        if !self.is_current(generation) {
            FlingFrame::Stale
        } else if !interactive {
            FlingFrame::Cancel
        } else if reduced {
            FlingFrame::Complete
        } else {
            FlingFrame::Move
        }
    }

    pub fn complete(&self, generation: u32, id: u32) -> bool {
        let mut gesture = self.0.lock().unwrap();
        if gesture.generation != generation || gesture.active != Some(id) {
            return false;
        }
        gesture.generation = gesture.generation.wrapping_add(1);
        gesture.pressed = None;
        gesture.active = None;
        gesture.drop = Some(id);
        true
    }

    pub fn take_drop(&self, id: u32) -> bool {
        let mut gesture = self.0.lock().unwrap();
        if gesture.pressed.is_some() || gesture.drop != Some(id) {
            return false;
        }
        gesture.drop = None;
        true
    }

    pub fn cancel(&self) -> Option<u32> {
        let mut gesture = self.0.lock().unwrap();
        let id = gesture.active.or(gesture.drop).or(gesture.pressed);
        *gesture = Gesture {
            generation: gesture.generation.wrapping_add(1),
            ..Gesture::default()
        };
        id
    }
}

pub fn fling_path(
    start: (i32, i32),
    velocity: (f64, f64),
    size: (u32, u32),
    work: Rect,
    reduced_motion: bool,
) -> Vec<(i32, i32)> {
    if reduced_motion || velocity.0.hypot(velocity.1) < 375.0 {
        return Vec::new();
    }
    const MAX_DISTANCE: u64 = 70;
    let limit = MAX_DISTANCE as f64;
    let dx = (velocity.0 * 0.0384).clamp(-limit, limit);
    let dy = (velocity.1 * 0.0384).clamp(-limit, limit);
    let left = i64::from(work.x);
    let top = i64::from(work.y);
    let right = (left + i64::from(work.w) - i64::from(size.0))
        .max(left)
        .min(i64::from(i32::MAX));
    let bottom = (top + i64::from(work.h) - i64::from(size.1))
        .max(top)
        .min(i64::from(i32::MAX));
    let (x, y) = (i64::from(start.0), i64::from(start.1));
    // A release far outside the work area cannot enter it within the fling cap.
    if x.abs_diff(x.clamp(left, right)) > MAX_DISTANCE
        || y.abs_diff(y.clamp(top, bottom)) > MAX_DISTANCE
    {
        return Vec::new();
    }
    let position = |ease: f64| {
        let x = (x as f64 + dx * ease).round() as i64;
        let y = (y as f64 + dy * ease).round() as i64;
        (x.clamp(left, right) as i32, y.clamp(top, bottom) as i32)
    };
    let end = position(1.0);
    if start == end {
        return Vec::new();
    }
    let mut path = Vec::new();
    for frame in 1..=27 {
        let t = (f64::from(frame) * 16.0 / 420.0).min(1.0);
        let point = position(1.0 - (1.0 - t).powi(3));
        path.push(point);
        if point == end {
            break;
        }
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use u2ac_desktop::body::Rect;

    const WORK: Rect = Rect {
        x: 0,
        y: 0,
        w: 2000,
        h: 2000,
    };

    #[test]
    fn anchor_follows_pointer_delta() {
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

    #[test]
    fn slow_release_does_not_fling() {
        assert!(fling_path((500, 500), (300.0, 0.0), (100, 100), WORK, false).is_empty());
    }

    #[test]
    fn fast_release_glides_70px_max() {
        let path = fling_path((500, 500), (5000.0, 0.0), (100, 100), WORK, false);
        assert!(path.len() <= 27);
        assert_eq!(path.iter().filter(|&&p| p == (570, 500)).count(), 1);
        assert_eq!(path.last(), Some(&(570, 500)));
        assert!(path.windows(2).all(|pair| pair[0].0 <= pair[1].0));
    }

    #[test]
    fn fling_clamps_to_work_area() {
        let path = fling_path((1890, 500), (2000.0, 0.0), (100, 100), WORK, false);
        assert!(path.iter().all(|p| p.0 + 100 <= 2000));
        assert_eq!(path.last(), Some(&(1900, 500)));
    }

    #[test]
    fn roam_rejected_during_press_drag_and_inertia() {
        let drag = FlingGen::default();
        let id = 1;
        assert_eq!(drag.check_roam(), Ok(()));
        let generation = drag.press(id);
        assert_eq!(drag.check_roam(), Err("dragging"));
        drag.start(id, |_| Ok(()), || {}).unwrap();
        assert_eq!(drag.check_roam(), Err("dragging"));
        drag.release(id);
        assert_eq!(drag.frame(generation, true, false), FlingFrame::Move);
        assert_eq!(drag.check_roam(), Err("dragging"));
        assert!(drag.complete(generation, id));
        assert_eq!(drag.check_roam(), Ok(()));
    }

    #[test]
    fn throwing_straight_into_an_edge_has_no_frames() {
        assert!(fling_path((1900, 500), (2000.0, 0.0), (100, 100), WORK, false).is_empty());
    }

    #[test]
    fn fling_ends_at_the_first_frame_that_reaches_the_edge() {
        let path = fling_path((1890, 500), (2000.0, 0.0), (100, 100), WORK, false);
        assert_eq!(path, [(1898, 500), (1900, 500)]);
    }

    #[test]
    fn stationary_before_release_has_zero_velocity() {
        let mut tracker = VelocityTracker::default();
        tracker.push(0, (0, 0));
        tracker.push(100, (100, 0));
        for t in (116..=196).step_by(16) {
            tracker.push(t, (100, 0));
        }
        tracker.push(200, (100, 0));
        assert_eq!(tracker.release_velocity(200), (0.0, 0.0));
    }

    #[test]
    fn movement_older_than_50ms_does_not_contribute_to_release() {
        let mut tracker = VelocityTracker::default();
        tracker.push(100, (0, 0));
        tracker.push(110, (100, 0));
        tracker.push(170, (100, 0));
        assert_eq!(tracker.release_velocity(170), (0.0, 0.0));
    }

    #[test]
    fn velocity_uses_last_80ms() {
        let mut tracker = VelocityTracker::default();
        tracker.push(0, (0, 0));
        tracker.push(100, (10, 0));
        tracker.push(180, (90, 0));
        assert!((tracker.release_velocity(180).0 - 1000.0).abs() < 1.0);
    }

    #[test]
    fn up_and_new_press_between_samples_never_revive_queued_native_work() {
        let state = FlingGen::default();
        let old = state.press(1);
        state.start(1, |_| Ok(()), || {}).unwrap();
        state.release(1);
        assert!(!state.is_held(1)); // Explicit up wins even if the OS has not been sampled yet.
        let new = state.press(2);
        state.release(1); // A delayed old edge cannot release the new gesture.
        assert!(state.is_held(2));
        state.start(2, |_| Ok(()), || {}).unwrap();
        assert!(!state.is_current(old)); // Guards queued native drag moves, too.
        assert_eq!(state.frame(old, true, false), FlingFrame::Stale);
        assert!(!state.complete(old, 1));
        assert!(state.is_current(new));
        assert!(!state.take_drop(1));
    }

    #[test]
    fn policy_is_checked_on_each_fling_frame_and_reduced_motion_completes_once() {
        let state = FlingGen::default();
        let token = state.press(1);
        state.start(1, |_| Ok(()), || {}).unwrap();
        state.release(1);
        assert_eq!(state.frame(token, true, false), FlingFrame::Move);
        assert_eq!(state.frame(token, true, true), FlingFrame::Complete);
        assert!(state.complete(token, 1));
        assert_eq!(state.frame(token, true, false), FlingFrame::Stale);
        assert!(!state.complete(token, 1));
        assert!(state.take_drop(1));
        assert!(!state.take_drop(1));
    }

    #[test]
    fn rejected_native_start_leaves_a_docked_avatar_unchanged() {
        use u2ac_desktop::body::{on_drag_start, DockSide};
        let state = FlingGen::default();
        let mut prefs = u2ac_desktop::prefs::Prefs {
            docked: Some(DockSide::Left),
            ..Default::default()
        };
        state.press(1);
        assert!(state
            .start(
                1,
                |_| Err("rejected"),
                || {
                    on_drag_start(&mut prefs);
                }
            )
            .is_err());
        assert_eq!(prefs.docked, Some(DockSide::Left));
        state.release(1);
        assert!(state
            .start(1, |_| panic!("released before IPC"), || unreachable!())
            .is_err());
        state.press(2);
        state
            .start(
                2,
                |_| Ok(()),
                || {
                    on_drag_start(&mut prefs);
                },
            )
            .unwrap();
        assert_eq!(prefs.docked, None);
    }

    #[test]
    fn pending_drop_cannot_survive_hiding_or_be_consumed_while_pressed() {
        let state = FlingGen::default();
        let token = state.press(1);
        state.start(1, |_| Ok(()), || {}).unwrap();
        assert_eq!(state.frame(token, false, false), FlingFrame::Cancel);
        state.release(1);
        assert!(state.complete(token, 1));
        state.press(2);
        assert!(!state.take_drop(1));
        assert_eq!(state.cancel(), Some(1));
        state.release(2);
        assert!(!state.take_drop(1));
    }
}
