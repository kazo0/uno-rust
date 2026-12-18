//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Input/WinRT/ManipulationDelta.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Input/WinRT/ManipulationVelocities.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Input/WinRT/GestureRecognizer.Manipulation.cs (Thresholds and tables)
//!
//! The manipulation value types and Uno's threshold tables (D-12), carried verbatim.
//!
//! Uno's `Windows.Foundation.Point` stores `float _x`, `float _y` internally and exposes them as
//! `double`; every point written into manipulation state is therefore rounded through `f32`.
//! [`point_f32`] reproduces that storage so the engine matches Uno's arithmetic bit for bit.

use std::ops::Add;

use uno_types::Point;

/// A point as Uno's `Windows.Foundation.Point` stores it: rounded through `f32`.
pub(crate) fn point_f32(x: f64, y: f64) -> Point {
    Point { x: x as f32 as f64, y: y as f32 as f64 }
}

/// `ManipulationDelta`: one change of a manipulation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ManipulationDelta {
    pub translation: Point,
    pub rotation: f32,
    pub scale: f32,
    pub expansion: f32,
}

impl ManipulationDelta {
    /// A manipulation that does nothing. Unlike a zeroed struct this has `scale` 1.
    pub const EMPTY: ManipulationDelta = ManipulationDelta {
        translation: Point { x: 0.0, y: 0.0 },
        rotation: 0.0,
        scale: 1.0,
        expansion: 0.0,
    };

    /// Uno's `IsEmpty`: no translation, rotation or expansion and a unit scale.
    pub fn is_empty(&self) -> bool {
        self.translation == Point { x: 0.0, y: 0.0 }
            && self.rotation == 0.0
            && self.scale == 1.0
            && self.expansion == 0.0
    }

    /// Uno's `IsSignificant`: any component reaches its threshold (inclusive).
    pub fn is_significant(&self, thresholds: Thresholds) -> bool {
        self.translation.x.abs() >= thresholds.translate_x
            || self.translation.y.abs() >= thresholds.translate_y
            || (self.rotation as f64).abs() >= thresholds.rotate
            || (self.expansion as f64).abs() >= thresholds.expansion
    }
}

impl Default for ManipulationDelta {
    /// A zeroed delta has scale 0; Uno's neutral value is [`ManipulationDelta::EMPTY`].
    fn default() -> ManipulationDelta {
        ManipulationDelta::EMPTY
    }
}

/// Uno's `ManipulationDelta.Add`: translations and rotations add, scales multiply.
impl Add for ManipulationDelta {
    type Output = ManipulationDelta;

    fn add(self, right: ManipulationDelta) -> ManipulationDelta {
        ManipulationDelta {
            translation: point_f32(
                self.translation.x + right.translation.x,
                self.translation.y + right.translation.y,
            ),
            rotation: self.rotation + right.rotation,
            scale: self.scale * right.scale,
            expansion: self.expansion + right.expansion,
        }
    }
}

/// `ManipulationVelocities`: linear (px/ms), angular (degrees/ms) and expansion (px/ms) rates.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ManipulationVelocities {
    pub linear: Point,
    pub angular: f32,
    pub expansion: f32,
}

impl ManipulationVelocities {
    /// Uno's `ManipulationVelocities.Empty`.
    pub const EMPTY: ManipulationVelocities = ManipulationVelocities {
        linear: Point { x: 0.0, y: 0.0 },
        angular: 0.0,
        expansion: 0.0,
    };

    /// Uno's `IsAnyAbove`: any component strictly exceeds its threshold.
    pub fn is_any_above(&self, thresholds: Thresholds) -> bool {
        self.linear.x.abs() > thresholds.translate_x
            || self.linear.y.abs() > thresholds.translate_y
            || (self.angular as f64).abs() > thresholds.rotate
            || (self.expansion as f64).abs() > thresholds.expansion
    }

    /// Uno's `Apply`: advance a point by the linear velocity over `delta_time_ms`.
    pub fn apply(&self, point: Point, delta_time_ms: f64) -> Point {
        point_f32(
            point.x + self.linear.x * delta_time_ms,
            point.y + self.linear.y * delta_time_ms,
        )
    }
}

/// Uno's `Thresholds` record: the per-axis dead-zone / significance thresholds.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Thresholds {
    pub translate_x: f64,
    pub translate_y: f64,
    pub rotate: f64,
    pub expansion: f64,
}

// Start thresholds ("dead-zone"): movement required to promote a press to a manipulation.
pub const START_TOUCH: Thresholds =
    Thresholds { translate_x: 10.0, translate_y: 10.0, rotate: 5.0, expansion: 10.0 };
pub const START_PEN: Thresholds =
    Thresholds { translate_x: 10.0, translate_y: 10.0, rotate: 5.0, expansion: 10.0 };
pub const START_MOUSE: Thresholds =
    Thresholds { translate_x: 4.0, translate_y: 4.0, rotate: 1.0, expansion: 4.0 };

// Delta thresholds: minimum movement for a ManipulationUpdated to be raised.
pub const DELTA_TOUCH: Thresholds =
    Thresholds { translate_x: 2.0, translate_y: 2.0, rotate: 0.1, expansion: 1.0 };
pub const DELTA_PEN: Thresholds =
    Thresholds { translate_x: 2.0, translate_y: 2.0, rotate: 0.1, expansion: 1.0 };
pub const DELTA_MOUSE: Thresholds =
    Thresholds { translate_x: 1.0, translate_y: 1.0, rotate: 0.1, expansion: 1.0 };

// Inertia thresholds, in unit / millisecond (logical px or degree).
pub const INERTIA_TOUCH: Thresholds = Thresholds {
    translate_x: 15.0 / 1000.0,
    translate_y: 15.0 / 1000.0,
    rotate: 5.0 / 1000.0,
    expansion: 15.0 / 1000.0,
};
pub const INERTIA_PEN: Thresholds = INERTIA_TOUCH;
pub const INERTIA_MOUSE: Thresholds = INERTIA_TOUCH;

// Velocity thresholds used to promote a starting manipulation on velocity alone.
pub const VELOCITIES_TOUCH: Thresholds =
    Thresholds { translate_x: 3.0, translate_y: 3.0, rotate: 0.1, expansion: 1.0 };
pub const VELOCITIES_PEN: Thresholds = VELOCITIES_TOUCH;
pub const VELOCITIES_MOUSE: Thresholds =
    Thresholds { translate_x: 1.0, translate_y: 1.0, rotate: 0.1, expansion: 1.0 };
