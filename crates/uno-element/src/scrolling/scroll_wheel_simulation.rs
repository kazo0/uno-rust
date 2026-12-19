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

/// Ported `Given_ScrollViewer` rows on the simulation (uno@2644c82a6f
/// src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs:3067-3189). Times are
/// .NET ticks (100 ns) converted to nanoseconds.
#[cfg(test)]
mod tests {
    use super::*;

    const TICKS_PER_SECOND: u64 = 10_000_000;
    const NS_PER_TICK: u64 = 100;
    /// `TimeSpan.TicksPerSecond / 120`, in nanoseconds.
    const FRAME_NS: u64 = TICKS_PER_SECOND / 120 * NS_PER_TICK;

    #[test]
    fn when_wheel_notch_then_follows_the_win_ui_curve() {
        const DISTANCE: f64 = 100.0;
        let mut wheel = ScrollWheelSimulation::default();
        wheel.start(0.0);
        wheel.add_distance(DISTANCE);
        assert_eq!(wheel.projected_end(), DISTANCE, "the notch should target the distance it carries");

        let start = TICKS_PER_SECOND * NS_PER_TICK;
        let mut timestamp = start;
        let mut positions = Vec::new();
        while wheel.tick(timestamp, 0.0, 10_000.0) {
            positions.push(((timestamp - start) as f64 / 1e6, wheel.position()));
            timestamp += FRAME_NS;
        }

        let frame_ms = FRAME_NS as f64 / 1e6;
        let first_at = |share: f64| positions.iter().find(|(_, p)| *p >= DISTANCE * share).expect("reached").0;
        assert!((positions[0].1 - 0.22 * DISTANCE).abs() < 0.001, "the first frame should cover 22% of the distance");
        assert!((first_at(0.5) - 47.0).abs() <= frame_ms, "half-way time {}", first_at(0.5));
        assert!((first_at(0.9) - 145.0).abs() <= frame_ms, "90% time {}", first_at(0.9));
        assert!(positions.len() as f64 * frame_ms <= 225.0, "the curve took {:.0}ms to settle", positions.len() as f64 * frame_ms);
        assert_eq!(wheel.position(), DISTANCE, "the curve should land exactly on the target");
    }

    #[test]
    fn when_wheel_notch_mid_motion_then_restarts_from_the_current_position() {
        let mut wheel = ScrollWheelSimulation::default();
        wheel.start(0.0);
        wheel.add_distance(100.0);
        let mut timestamp = TICKS_PER_SECOND * NS_PER_TICK;
        for _ in 0..5 {
            wheel.tick(timestamp, 0.0, 10_000.0);
            timestamp += FRAME_NS;
        }
        let before = wheel.position();
        wheel.add_distance(100.0);
        wheel.tick(timestamp, 0.0, 10_000.0);

        assert_eq!(wheel.projected_end(), 200.0, "the second notch should add to the target");
        assert!(
            (wheel.position() - (before + 0.22 * (200.0 - before))).abs() < 0.001,
            "the curve should restart from where the motion was"
        );
    }

    #[test]
    fn when_wheel_first_frame_at_zero_timestamp_then_progresses() {
        let mut wheel = ScrollWheelSimulation::default();
        wheel.start(0.0);
        wheel.add_distance(100.0);
        wheel.tick(0, 0.0, 10_000.0);
        wheel.tick(FRAME_NS, 0.0, 10_000.0);
        assert!(wheel.position() > 0.22 * 100.0, "the curve did not advance past its first frame (at {})", wheel.position());
    }

    #[test]
    fn when_wheel_notches_then_land_on_whole_pixels() {
        for frames_per_second in [30u64, 60, 144] {
            let interval = TICKS_PER_SECOND / frames_per_second * NS_PER_TICK;
            let mut timestamp = 0u64;
            let mut settle = |wheel: &mut ScrollWheelSimulation, max: f64| {
                let mut frames = 0;
                loop {
                    timestamp += interval;
                    frames += 1;
                    if !wheel.tick(timestamp, 0.0, max) || frames >= 1000 {
                        break;
                    }
                }
            };

            let mut wheel = ScrollWheelSimulation::default();
            wheel.start(0.0);
            for _ in 0..5 {
                wheel.add_distance(4.0);
            }
            settle(&mut wheel, 1000.0);
            assert_eq!(wheel.position(), 20.0, "Five 4px notches did not land on 20 ({frames_per_second} fps).");

            wheel.start(wheel.position());
            for _ in 0..3 {
                wheel.add_distance(20.0);
            }
            assert_eq!(wheel.projected_end(), 80.0, "Three 20px notches from 20 do not project to 80.");
            settle(&mut wheel, 80.0);
            assert_eq!(wheel.position(), 80.0, "The notches that reach the end of the extent did not land on it.");
        }
    }
}
