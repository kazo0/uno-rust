//! `ScrollWheelSimulation`: the wheel's scroll motion, a fixed 220 ms quadratic ease-out whose
//! first frame covers 22% of the distance (LAYT-05).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollContentPresenter/ScrollWheelSimulation.cs
//!
//! Uno measured the curve on WinUI 3's ScrollViewer, whose wheel motion runs inside the closed
//! DirectManipulation component (deviation `tracking/deviations/07-06-no-scroll-presenter.md`).
//! The curve is closed-form in time, so a late or early frame lands on the right position; the
//! time is the `CompositionTarget.Rendering` pump time in nanoseconds (the core reads no clock).
//! The presenter that owns the motion subscribes to Rendering with `add_rendering_handler` only
//! while it runs (`scroll_content_presenter_managed.rs`).

/// `Duration` (:19), in nanoseconds.
const DURATION_NS: f64 = 220_000_000.0;
/// `FirstFrameShare` (:22).
const FIRST_FRAME_SHARE: f64 = 0.22;

/// One axis of the wheel motion (`ScrollWheelSimulation`, :16-102).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ScrollWheelSimulation {
    is_running: bool,
    position: f64,
    from: f64,
    target: f64,
    /// `_hasStartTimestamp` / `_startTimestampInTicks`: the curve restarts on the first frame
    /// after a notch.
    start_ns: Option<u64>,
}

impl ScrollWheelSimulation {
    /// `Position`.
    pub(crate) fn position(&self) -> f64 {
        self.position
    }

    /// `ProjectedEnd`: where the motion in flight comes to rest, ignoring bounds.
    pub(crate) fn projected_end(&self) -> f64 {
        self.target
    }

    /// `Start(position)` (:41-46).
    pub(crate) fn start(&mut self, position: f64) {
        self.position = position;
        self.target = position;
        self.is_running = false;
    }

    /// `AddDistance(distance)` (:49).
    pub(crate) fn add_distance(&mut self, distance: f64) {
        self.move_target_to(self.target + distance);
    }

    /// `MoveTargetTo(target)` (:52-63): restarts the curve towards exactly `target`.
    pub(crate) fn move_target_to(&mut self, target: f64) {
        if target == self.target {
            return;
        }
        self.is_running = true;
        self.target = target;
        self.from = self.position;
        self.start_ns = None;
    }

    /// `Tick(timestamp, min, max)` (:67-96): advances to `now_ns`, clamped to `[min, max]`.
    /// Returns false once the motion has settled.
    pub(crate) fn tick(&mut self, now_ns: u64, min: f64, max: f64) -> bool {
        if !self.is_running {
            return false;
        }
        let start = *self.start_ns.get_or_insert(now_ns);
        let s = (now_ns.saturating_sub(start) as f64 / DURATION_NS).clamp(0.0, 1.0);
        let progress = FIRST_FRAME_SHARE + (1.0 - FIRST_FRAME_SHARE) * (1.0 - (1.0 - s) * (1.0 - s));
        self.position = self.from + (self.target - self.from) * progress;

        if s >= 1.0 {
            self.position = self.target;
            self.is_running = false;
        }

        // T-07-09: a target beyond the extent clamps and settles at the edge.
        if self.position <= min || self.position >= max {
            self.position = self.position.clamp(min, max);
            self.target = self.position;
            self.is_running = false;
        }

        self.is_running
    }

    /// `Stop()` (:98-102).
    pub(crate) fn stop(&mut self) {
        self.is_running = false;
        self.target = self.position;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_frame_covers_a_fifth_and_the_curve_lands_on_the_target() {
        let mut motion = ScrollWheelSimulation::default();
        motion.start(0.0);
        motion.add_distance(100.0);
        assert!(motion.tick(1_000, 0.0, 1_000.0));
        assert!((motion.position() - 22.0).abs() < 1e-9);
        assert!(!motion.tick(1_000 + 220_000_000, 0.0, 1_000.0));
        assert_eq!(motion.position(), 100.0);
    }

    #[test]
    fn a_target_past_the_extent_clamps_and_stops() {
        let mut motion = ScrollWheelSimulation::default();
        motion.start(90.0);
        motion.add_distance(100.0);
        motion.tick(0, 0.0, 100.0);
        assert!(!motion.tick(200_000_000, 0.0, 100.0));
        assert_eq!(motion.position(), 100.0);
        assert_eq!(motion.projected_end(), 100.0);
    }
}
