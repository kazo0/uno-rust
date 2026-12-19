//! Pointer velocity estimated by a least-squares quadratic over the recent samples, for the
//! ScrollViewer's touch fling (LAYT-05).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollContentPresenter/ScrollVelocityTracker.cs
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
}
