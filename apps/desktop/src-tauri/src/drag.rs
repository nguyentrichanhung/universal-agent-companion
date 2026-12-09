use std::{
    collections::VecDeque,
    sync::atomic::{AtomicU32, Ordering},
};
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

#[derive(Default)]
pub struct FlingGen(AtomicU32);

impl FlingGen {
    pub fn begin(&self) -> u32 {
        self.0.fetch_add(1, Ordering::SeqCst).wrapping_add(1)
    }
    pub fn is_current(&self, generation: u32) -> bool {
        self.0.load(Ordering::SeqCst) == generation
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
    (1..=27)
        .map(|frame| {
            let t = (f64::from(frame) * 16.0 / 420.0).min(1.0);
            let ease = 1.0 - (1.0 - t).powi(3);
            let x = (f64::from(start.0) + dx * ease).round() as i64;
            let y = (f64::from(start.1) + dy * ease).round() as i64;
            (x.clamp(left, right) as i32, y.clamp(top, bottom) as i32)
        })
        .collect()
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
        assert_eq!(path.len(), 27);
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
    fn stale_fling_generation_is_dropped() {
        let generation = FlingGen::default();
        let old = generation.begin();
        assert!(generation.is_current(old));
        let new = generation.begin();
        assert!(!generation.is_current(old));
        assert!(generation.is_current(new));
    }
}
