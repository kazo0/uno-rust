//! Closed-form touch fling for the ScrollViewer, evaluated at pump time (LAYT-05).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollContentPresenter/ScrollFlingSimulation.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs
//!
//! Uno-only (WinUI's fling is the closed DirectManipulation component, deviation
//! `tracking/deviations/07-06-no-scroll-presenter.md`). Both curves are analytic in elapsed
//! time, so a late frame lands on the right position instead of accumulating error. The core
//! never reads a clock: the caller passes the seconds elapsed since the first fling frame, taken
//! from `CompositionTarget.Rendering` pump time.
//!
//! `Create` picks Apple's `UIScrollView` drag on Apple platforms and Android's `OverScroller`
//! spline elsewhere, at 160 logical px per inch on Android and 96 elsewhere. The core does not
//! probe the OS: [`ScrollFlingSimulation::create`] uses the non-Apple, 96 px/in curve of the
//! desktop targets Phase 7 runs on, and [`ScrollFlingSimulation::create_with`] takes the
//! family explicitly.

// Android's OverScroller spline (AOSP OverScroller.SplineOverScroller).
const DECELERATION_RATE: f64 = 2.358_201_7; // ln(0.78)/ln(0.9)
const INFLEXION: f64 = 0.35;
const FRICTION: f64 = 0.015;
const START_TENSION: f64 = 0.5;
const END_TENSION: f64 = 1.0;
const P1: f64 = START_TENSION * INFLEXION;
const P2: f64 = 1.0 - END_TENSION * (1.0 - INFLEXION);

/// iOS: `UIScrollView.decelerationRate.normal` is 0.998 per ms, 0.135 per second.
const APPLE_DRAG: f64 = 0.135;

/// A UI stall drains the velocity tracker into an absurd launch: clamp it.
const MAX_LAUNCH_VELOCITY_PER_SECOND: f64 = 5000.0;
const VELOCITY_EPSILON: f64 = 1e-9;

/// Logical pixels per inch off Android (a DIP).
const DESKTOP_LOGICAL_PIXELS_PER_INCH: f64 = 96.0;

/// `ScrollFlingSimulation`: one axis of a fling.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ScrollFlingSimulation {
    start: f64,
    velocity: f64,
    is_apple: bool,
    // Android form.
    duration: f64,
    distance: f64,
}

impl ScrollFlingSimulation {
    /// `Create(start, velocityPerSecond)` on the desktop curve (see the module docs).
    pub(crate) fn create(start: f64, velocity_per_second: f64) -> Self {
        Self::create_with(start, velocity_per_second, false, DESKTOP_LOGICAL_PIXELS_PER_INCH)
    }

    /// `Create(start, velocityPerSecond, isApple, logicalPixelsPerInch)`.
    pub(crate) fn create_with(start: f64, velocity_per_second: f64, is_apple: bool, logical_pixels_per_inch: f64) -> Self {
        let velocity = velocity_per_second.clamp(-MAX_LAUNCH_VELOCITY_PER_SECOND, MAX_LAUNCH_VELOCITY_PER_SECOND);
        if is_apple {
            return ScrollFlingSimulation { start, velocity, is_apple: true, duration: 0.0, distance: 0.0 };
        }
        let physical_coefficient = 9.80665 * 39.37 * logical_pixels_per_inch * 0.84;
        let reference_velocity = FRICTION * physical_coefficient / INFLEXION;
        let magnitude = velocity.abs();
        if magnitude < 1.0 {
            return ScrollFlingSimulation { start, ..Default::default() };
        }
        // getSplineFlingDuration and getSplineFlingDistance, in seconds.
        let duration = (magnitude / reference_velocity).powf(1.0 / (DECELERATION_RATE - 1.0));
        let distance = velocity * INFLEXION * duration;
        ScrollFlingSimulation { start, velocity, is_apple: false, duration, distance }
    }

    /// `Duration`: total time the motion takes, in seconds.
    pub(crate) fn duration(&self) -> f64 {
        if self.is_apple {
            if self.velocity.abs() <= VELOCITY_EPSILON {
                0.0
            } else {
                (1.0 / (self.velocity.abs() + 1.0)).ln() / APPLE_DRAG.ln()
            }
        } else {
            self.duration
        }
    }

    /// `GetPosition(t)`: position `t` seconds after the fling started.
    pub(crate) fn position(&self, t: f64) -> f64 {
        if self.velocity.abs() <= VELOCITY_EPSILON {
            return self.start;
        }
        if self.is_apple {
            return self.start + self.velocity * (APPLE_DRAG.powf(t) - 1.0) / APPLE_DRAG.ln();
        }
        self.start + self.distance * spline(t / self.duration).0
    }

    /// `GetVelocity(t)`, in logical pixels per second.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn velocity(&self, t: f64) -> f64 {
        if self.velocity.abs() <= VELOCITY_EPSILON {
            return 0.0;
        }
        if self.is_apple {
            return self.velocity * APPLE_DRAG.powf(t);
        }
        self.distance / self.duration * spline(t / self.duration).1
    }

    /// `FinalPosition`: where the motion comes to rest, ignoring bounds.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn final_position(&self) -> f64 {
        if self.is_apple { self.start - self.velocity / APPLE_DRAG.ln() } else { self.start + self.distance }
    }
}

/// `GetSpline`: the OverScroller cubic Bezier solved exactly by bisection. Returns the
/// distance fraction at `time_fraction` and its derivative over the time fraction.
fn spline(time_fraction: f64) -> (f64, f64) {
    if time_fraction >= 1.0 {
        return (1.0, 0.0);
    }
    let time_fraction = time_fraction.max(0.0);
    let (mut lo, mut hi, mut x) = (0.0, 1.0, 0.0);
    for _ in 0..40 {
        x = (lo + hi) / 2.0;
        if bezier(x, P1, P2) > time_fraction {
            hi = x;
        } else {
            lo = x;
        }
    }
    let slope = bezier_slope(x, START_TENSION, 1.0) / bezier_slope(x, P1, P2);
    (bezier(x, START_TENSION, 1.0), slope)
}

fn bezier(x: f64, c1: f64, c2: f64) -> f64 {
    3.0 * x * (1.0 - x) * ((1.0 - x) * c1 + x * c2) + x * x * x
}

fn bezier_slope(x: f64, c1: f64, c2: f64) -> f64 {
    3.0 * (1.0 - x) * (1.0 - x) * c1 + 6.0 * x * (1.0 - x) * (c2 - c1) + 3.0 * x * x * (1.0 - c2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(expected: f64, actual: f64, delta: f64, message: &str) {
        assert!((expected - actual).abs() <= delta, "{message}: expected {expected}, got {actual}");
    }

    #[test]
    fn when_fling_launch_velocity_is_absurd_then_distance_is_bounded() {
        let clamped = ScrollFlingSimulation::create(0.0, 5000.0);
        let absurd = ScrollFlingSimulation::create(0.0, 5_000_000.0);
        assert_close(clamped.final_position(), absurd.final_position(), 0.001, "An absurd launch is not clamped");
        assert!(absurd.final_position().abs() < 10_000.0, "An absurd launch is still unbounded");
        let backwards = ScrollFlingSimulation::create(0.0, -5_000_000.0);
        assert_close(-clamped.final_position(), backwards.final_position(), 0.001, "backwards");
    }

    #[test]
    fn when_fling_starts_then_it_leaves_from_its_launch() {
        const START: f64 = 120.0;
        const VELOCITY: f64 = 2000.0;
        for is_apple in [false, true] {
            let fling = ScrollFlingSimulation::create_with(START, VELOCITY, is_apple, DESKTOP_LOGICAL_PIXELS_PER_INCH);
            assert_close(START, fling.position(0.0), 0.001, "The fling did not start where the drag ended.");
            assert_close(VELOCITY, fling.velocity(0.0), 0.001, "The fling did not start at its launch velocity.");
            const H: f64 = 1e-4;
            let slope = (fling.position(H) - fling.position(0.0)) / H;
            assert_close(VELOCITY, slope, VELOCITY * 0.01, "The curve does not leave at its reported velocity");
        }
    }

    #[test]
    fn when_android_fling_then_it_follows_over_scroller() {
        for velocity in [300.0_f64, 2000.0, -4500.0] {
            // Reference values from AOSP OverScroller.SplineOverScroller, in dp.
            let physical_coefficient = 9.80665 * 39.37 * 160.0 * 0.84;
            let l = (INFLEXION * velocity.abs() / (FRICTION * physical_coefficient)).ln();
            let expected_duration = (l / (DECELERATION_RATE - 1.0)).exp();
            let expected_distance = velocity.signum()
                * FRICTION
                * physical_coefficient
                * (DECELERATION_RATE / (DECELERATION_RATE - 1.0) * l).exp();

            let fling = ScrollFlingSimulation::create_with(0.0, velocity, false, 160.0);
            assert_close(expected_duration, fling.duration(), expected_duration * 1e-6, "duration");
            assert_close(expected_distance, fling.final_position(), expected_distance.abs() * 1e-6, "distance");
            assert_close(expected_distance, fling.position(fling.duration()), 1e-6, "end position");
            assert_close(0.0, fling.velocity(fling.duration()), 1e-6, "end velocity");
            assert_close(velocity, fling.velocity(0.0), velocity.abs() * 1e-6, "launch velocity");

            // OverScroller samples the spline into SPLINE_POSITION (NB_SAMPLES = 100) with this loop.
            let mut spline_position = [0.0_f64; 101];
            let mut x_min = 0.0_f32;
            for (i, slot) in spline_position.iter_mut().enumerate().take(100) {
                let alpha = i as f32 / 100.0;
                let mut x_max = 1.0_f32;
                let (x, coef) = loop {
                    let x = x_min + (x_max - x_min) / 2.0;
                    let coef = 3.0 * x * (1.0 - x);
                    let tx = coef * ((1.0 - x) * 0.175 + x * 0.35) + x * x * x;
                    if (tx - alpha).abs() < 1e-5 {
                        break (x, coef);
                    }
                    if tx > alpha {
                        x_max = x;
                    } else {
                        x_min = x;
                    }
                };
                *slot = f64::from(coef * ((1.0 - x) * 0.5 + x) + x * x * x);
            }
            spline_position[100] = 1.0;
            for (i, expected) in spline_position.iter().enumerate() {
                let t = i as f64 / 100.0 * expected_duration;
                assert_close(
                    expected * expected_distance,
                    fling.position(t),
                    expected_distance.abs() * 1e-4,
                    &format!("The fling leaves OverScroller's spline at {i}%"),
                );
            }
        }
    }
}
