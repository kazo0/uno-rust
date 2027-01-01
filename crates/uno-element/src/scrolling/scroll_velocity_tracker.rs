//! Pointer velocity estimated by a least-squares quadratic over the recent samples, for the
//! ScrollViewer's touch fling (LAYT-05).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollContentPresenter/ScrollVelocityTracker.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Input/Given_ScrollVelocityTracker.cs
//!
//! Uno-only: WinUI's touch scrolling runs in the closed DirectManipulation component (deviation
//! `tracking/deviations/07-06-no-scroll-presenter.md`). Fitting the whole recent gesture rather
//! than its last two samples keeps one short sampling interval from launching the content
//! thousands of pixels (fling distance grows with the square of the launch velocity).

const HISTORY_SIZE: usize = 20;
const HORIZON_MS: f64 = 100.0;
/// A gap this long means the finger stopped; samples before it describe a different motion.
const ASSUME_STOPPED_MS: f64 = 40.0;
const MIN_SAMPLES: usize = 3;
const DEGREE: usize = 2;
const TERMS: usize = DEGREE + 1;

/// `ScrollVelocityTracker`: a ring of the last 20 `(time ms, x, y)` samples.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ScrollVelocityTracker {
    samples: [(f64, f64, f64); HISTORY_SIZE],
    /// `_index`: the newest sample; meaningless while `count` is 0.
    index: usize,
    count: usize,
}

impl Default for ScrollVelocityTracker {
    fn default() -> Self {
        ScrollVelocityTracker { samples: [(0.0, 0.0, 0.0); HISTORY_SIZE], index: HISTORY_SIZE - 1, count: 0 }
    }
}

impl ScrollVelocityTracker {
    /// `Reset`.
    pub(crate) fn reset(&mut self) {
        *self = ScrollVelocityTracker::default();
    }

    /// `AddPosition`.
    pub(crate) fn add_position(&mut self, time_ms: f64, x: f64, y: f64) {
        self.index = (self.index + 1) % HISTORY_SIZE;
        self.samples[self.index] = (time_ms, x, y);
        if self.count < HISTORY_SIZE {
            self.count += 1;
        }
    }

    /// `GetVelocity`: logical pixels per millisecond, `(0, 0)` when the pointer stopped before
    /// its newest samples, `None` when there is not enough recent motion to tell.
    /// `release_time_ms` only tells whether the pointer rested before lifting.
    pub(crate) fn velocity(&self, release_time_ms: Option<f64>) -> Option<(f64, f64)> {
        if self.count > 0
            && let Some(release) = release_time_ms
            && release - self.samples[self.index].0 > ASSUME_STOPPED_MS
        {
            return Some((0.0, 0.0));
        }
        if self.count < MIN_SAMPLES {
            return None;
        }

        let mut ages = [0.0; HISTORY_SIZE];
        let mut xs = [0.0; HISTORY_SIZE];
        let mut ys = [0.0; HISTORY_SIZE];
        let newest = self.samples[self.index];
        let mut sample_count = 0;
        let mut i = self.index;
        let mut previous_time = newest.0;
        let mut stopped = false;
        for _ in 0..self.count {
            let sample = self.samples[i];
            let age = newest.0 - sample.0;
            let gap = (previous_time - sample.0).abs();
            previous_time = sample.0;
            if gap > ASSUME_STOPPED_MS {
                stopped = true;
                break;
            }
            if age > HORIZON_MS {
                break;
            }
            ages[sample_count] = -age;
            xs[sample_count] = sample.1;
            ys[sample_count] = sample.2;
            sample_count += 1;
            i = (i + HISTORY_SIZE - 1) % HISTORY_SIZE;
        }

        if sample_count < MIN_SAMPLES {
            // A pointer that rested before its newest samples has a known velocity of zero.
            return stopped.then_some((0.0, 0.0));
        }
        let vx = solve_slope(&ages, &xs, sample_count)?;
        let vy = solve_slope(&ages, &ys, sample_count)?;
        Some((vx, vy))
    }
}

/// `SolveSlope`: the first-derivative coefficient of a least-squares polynomial through the
/// samples, by Gram-Schmidt QR on the Vandermonde matrix. `None` when the fit is degenerate.
fn solve_slope(time: &[f64; HISTORY_SIZE], value: &[f64; HISTORY_SIZE], count: usize) -> Option<f64> {
    let mut a = [[0.0; HISTORY_SIZE]; TERMS];
    for row in 0..count {
        a[0][row] = 1.0;
        for term in 1..TERMS {
            a[term][row] = a[term - 1][row] * time[row];
        }
    }
    let mut q = [[0.0; HISTORY_SIZE]; TERMS];
    let mut r = [[0.0; TERMS]; TERMS];
    for j in 0..TERMS {
        q[j][..count].copy_from_slice(&a[j][..count]);
        for i in 0..j {
            let dot: f64 = (0..count).map(|h| q[i][h] * q[j][h]).sum();
            for h in 0..count {
                q[j][h] -= dot * q[i][h];
            }
        }
        let norm = (0..count).map(|h| q[j][h] * q[j][h]).sum::<f64>().sqrt();
        if norm < 1e-6 {
            return None;
        }
        for cell in &mut q[j][..count] {
            *cell /= norm;
        }
        for i in 0..TERMS {
            let dot: f64 = (0..count).map(|h| q[j][h] * a[i][h]).sum();
            r[j][i] = if i < j { 0.0 } else { dot };
        }
    }
    let mut coefficients = [0.0; TERMS];
    for i in (0..TERMS).rev() {
        let mut acc: f64 = (0..count).map(|h| q[i][h] * value[h]).sum();
        for j in (i + 1..TERMS).rev() {
            acc -= r[i][j] * coefficients[j];
        }
        if r[i][i].abs() < 1e-12 {
            return None;
        }
        coefficients[i] = acc / r[i][i];
    }
    Some(coefficients[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A constant 1 px/ms motion fits to 1 px/ms.
    #[test]
    fn constant_motion_fits_its_speed() {
        let mut tracker = ScrollVelocityTracker::default();
        for i in 0..10 {
            let t = f64::from(i) * 8.0;
            tracker.add_position(t, 0.0, t);
        }
        let (vx, vy) = tracker.velocity(None).expect("velocity");
        assert!(vx.abs() < 1e-9 && (vy - 1.0).abs() < 1e-9, "{vx} {vy}");
    }

    /// A finger that rested 50 ms before lifting has stopped.
    #[test]
    fn rest_before_release_is_zero() {
        let mut tracker = ScrollVelocityTracker::default();
        for i in 0..10 {
            tracker.add_position(f64::from(i) * 8.0, 0.0, f64::from(i) * 8.0);
        }
        assert_eq!(tracker.velocity(Some(72.0 + 50.0)), Some((0.0, 0.0)));
        assert_eq!(ScrollVelocityTracker::default().velocity(None), None);
    }

    // ---- Given_ScrollVelocityTracker ----

    const TOLERANCE: f64 = 1e-6;

    /// A tracker with a sample of `position` at each of `times`.
    fn tracked(times: impl IntoIterator<Item = f64>, position: impl Fn(f64) -> (f64, f64)) -> ScrollVelocityTracker {
        let mut tracker = ScrollVelocityTracker::default();
        for t in times {
            let (x, y) = position(t);
            tracker.add_position(t, x, y);
        }
        tracker
    }

    /// `0, step, 2 * step, ...` up to `last`.
    fn every(step: u32, last: u32) -> impl Iterator<Item = f64> {
        (0..=last / step).map(move |i| f64::from(i * step))
    }

    fn assert_velocity(actual: Option<(f64, f64)>, expected: (f64, f64)) {
        let (x, y) = actual.expect("Expected a velocity.");
        assert!((x - expected.0).abs() <= TOLERANCE && (y - expected.1).abs() <= TOLERANCE, "({x}, {y}), not {expected:?}");
    }

    #[test]
    fn when_less_than_min_samples_then_no_velocity() {
        assert_eq!(tracked(every(8, 8), |t| (0.0, 2.0 * t)).velocity(None), None);
    }

    #[test]
    fn when_linear_motion_then_velocity_is_the_slope() {
        assert_velocity(tracked(every(8, 80), |t| (-1.5 * t, 2.0 * t)).velocity(None), (-1.5, 2.0));
    }

    #[test]
    fn when_accelerating_motion_then_velocity_is_the_instantaneous_one_at_the_newest_sample() {
        // y = t + 0.01t^2, so dy/dt = 1 + 0.02t
        assert_velocity(tracked(every(8, 80), |t| (0.0, t + 0.01 * t * t)).velocity(None), (0.0, 1.0 + 0.02 * 80.0));
    }

    #[test]
    fn when_gap_longer_than_assume_stopped_then_older_samples_are_ignored() {
        // A fast motion, then the finger rests for 50ms, then a slow one.
        let mut tracker = tracked(every(8, 40), |t| (0.0, 10.0 * t));
        for i in 0..=4 {
            let later = f64::from(i) * 8.0;
            tracker.add_position(90.0 + later, 0.0, 400.0 + later);
        }
        assert_velocity(tracker.velocity(None), (0.0, 1.0));
    }

    #[test]
    fn when_pointer_rests_before_the_newest_sample_then_velocity_is_zero() {
        // A fast motion, then a move 100ms later where the finger had stopped: no move is sent while still.
        let mut tracker = tracked(every(8, 40), |t| (0.0, 10.0 * t));
        tracker.add_position(140.0, 0.0, 400.0);
        assert_velocity(tracker.velocity(None), (0.0, 0.0));
    }

    #[test]
    fn when_release_shortly_after_the_last_move_then_velocity_is_the_motion_slope() {
        for release_delay_ms in [2.0, 6.0, 12.0] {
            let tracker = tracked(every(8, 32), |t| (0.0, 100.0 - 2.0 * t));
            assert_velocity(tracker.velocity(Some(32.0 + release_delay_ms)), (0.0, -2.0));
        }
    }

    #[test]
    fn when_short_flick_released_shortly_after_the_last_move_then_velocity_keeps_its_direction() {
        let mut tracker = ScrollVelocityTracker::default();
        for (t, y) in [(0.0, 100.0), (8.0, 84.0), (16.0, 64.0)] {
            tracker.add_position(t, 0.0, y);
        }
        assert!(tracker.velocity(Some(26.0)).expect("Expected a velocity.").1 < 0.0);
    }

    #[test]
    fn when_release_long_after_the_last_move_then_velocity_is_zero() {
        assert_velocity(tracked(every(8, 40), |t| (0.0, 10.0 * t)).velocity(Some(100.0)), (0.0, 0.0));
    }

    #[test]
    fn when_samples_older_than_the_horizon_then_they_are_ignored() {
        let tracker = tracked(every(16, 160), |t| (0.0, if t < 48.0 { 10.0 * t } else { 480.0 + (t - 48.0) }));
        assert_velocity(tracker.velocity(None), (0.0, 1.0));
    }

    #[test]
    fn when_duplicate_timestamps_then_no_velocity() {
        let mut tracker = ScrollVelocityTracker::default();
        for i in 0..5 {
            tracker.add_position(10.0, 0.0, f64::from(i) * 5.0);
        }
        assert_eq!(tracker.velocity(None), None);
    }

    #[test]
    fn when_reset_then_no_velocity() {
        let mut tracker = tracked(every(8, 80), |t| (0.0, 2.0 * t));
        tracker.reset();
        assert_eq!(tracker.velocity(None), None);
    }
}
