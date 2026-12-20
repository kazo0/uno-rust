//! `Microsoft.UI.Xaml.Media.Animation.KeySpline`: a cubic Bezier easing spline with fixed
//! start (0,0) and end (1,1) used by the Spline key frames (ANIM-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/animation/KeySpline.cpp
//!   winui@14364e6c src/dxaml/xcp/core/animation/KeySpline.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/KeySpline.h
//! Implements: Microsoft.UI.Xaml.Media.Animation.KeySpline
//!
//! `GetSplineProgress` is WPF's pseudo-Newton search ported as-is (`KeySpline.cpp:25`): the
//! parametric value `t` is refined until `X(t)` is within `0.001 * dX/dt` of the requested
//! linear progress, then `Y(t)` is evaluated. The last `t` is cached on the object
//! (`m_rLastT`) so consecutive ticks converge quickly.
//!
//! Control points are validated on write (`IsControlPointValid`: x and y in [0, 1]); an invalid
//! spline is refused with `PropertyError::InvalidValue` so a NaN progress never reaches the
//! animation math (T-04-17).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{ClassVTable, DependencyObject, PropertyError, StructValue, Value};
use uno_types::Point;

/// `CKeySpline::m_rLastT`, the cached parameter of the last evaluation.
#[derive(Default)]
struct KeySplineState {
    last_t: f32,
}

/// `CKeySpline::m_ControlPoint2` defaults to (1,1) (`KeySpline.h:143`); ControlPoint1 is (0,0)
/// through the generated struct zero.
fn default_value(_spline: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    (property.0 == PROP_KEYSPLINE_CONTROLPOINT2)
        .then_some(Value::Struct(StructValue::Point(Point { x: 1.0, y: 1.0 })))
}

/// `CKeySpline::IsControlPointValid`: both coordinates must lie in [0, 1].
pub(crate) fn validate_set(
    _spline: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    if matches!(
        property.0,
        PROP_KEYSPLINE_CONTROLPOINT1 | PROP_KEYSPLINE_CONTROLPOINT2
    ) && let Value::Struct(StructValue::Point(point)) = value
        && (!(0.0..=1.0).contains(&point.x) || !(0.0..=1.0).contains(&point.y))
    {
        return Err(PropertyError::InvalidValue);
    }
    Ok(())
}

pub(crate) static KEY_SPLINE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_KEYSPLINE),
    create: Some(create_key_spline),
    validate_set: Some(validate_set),
    default_value: Some(default_value),
    ..ClassVTable::EMPTY
};

fn create_key_spline(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &KEY_SPLINE_VTABLE);
    object.set_class_data(KeySplineState::default());
    object
}

/// Entry points for `KeySpline`; instances are `Strong<DependencyObject>`.
pub struct KeySpline;

impl KeySpline {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &KEY_SPLINE_VTABLE
    }

    /// `new KeySpline()`.
    pub fn create() -> Strong<DependencyObject> {
        create_key_spline(TypeIndex(TYPE_KEYSPLINE))
    }

    /// `CKeySpline::Create` from a string (core/animation/KeySpline.cpp:9-37) through
    /// `InitFromString` (:39-88): two control points, four numbers separated by whitespace and/or
    /// one comma (`"0.4, 0.0, 0.6, 1.0"`, `"0.4,0 0.6,1"`), with nothing left over. An empty
    /// string keeps the default points. A malformed string or a point outside [0, 1]
    /// (`IsControlPointValid`) is an error.
    pub fn from_string(text: &str) -> Result<Strong<DependencyObject>, String> {
        let spline = Self::create();
        if text.is_empty() {
            return Ok(spline);
        }
        let v = uno_types::array_from_string(text.as_bytes(), 4)
            .map_err(|error| format!("'{text}' is not a valid KeySpline: {error:?}"))?;
        let invalid = |_| format!("'{text}': KeySpline control points must lie in [0, 1]");
        Self::set_control_point1(&spline, Point { x: v[0], y: v[1] }).map_err(invalid)?;
        Self::set_control_point2(&spline, Point { x: v[2], y: v[3] }).map_err(invalid)?;
        Ok(spline)
    }

    /// `KeySpline.ControlPoint1` (default (0,0)).
    pub fn control_point1(spline: &DependencyObject) -> Point {
        match spline.get_value(PropertyIndex(PROP_KEYSPLINE_CONTROLPOINT1)) {
            Value::Struct(StructValue::Point(point)) => point,
            _ => Point::default(),
        }
    }

    /// `KeySpline.ControlPoint2` (default (1,1)).
    pub fn control_point2(spline: &DependencyObject) -> Point {
        match spline.get_value(PropertyIndex(PROP_KEYSPLINE_CONTROLPOINT2)) {
            Value::Struct(StructValue::Point(point)) => point,
            _ => Point { x: 1.0, y: 1.0 },
        }
    }

    /// Sets `KeySpline.ControlPoint1`; a point outside [0,1] is refused.
    pub fn set_control_point1(
        spline: &DependencyObject,
        point: Point,
    ) -> Result<(), PropertyError> {
        spline.set_value(
            PropertyIndex(PROP_KEYSPLINE_CONTROLPOINT1),
            Value::Struct(StructValue::Point(point)),
        )
    }

    /// Sets `KeySpline.ControlPoint2`; a point outside [0,1] is refused.
    pub fn set_control_point2(
        spline: &DependencyObject,
        point: Point,
    ) -> Result<(), PropertyError> {
        spline.set_value(
            PropertyIndex(PROP_KEYSPLINE_CONTROLPOINT2),
            Value::Struct(StructValue::Point(point)),
        )
    }

    /// `CKeySpline::GetSplineProgress`: the spline's Y at the given linear progress.
    pub fn get_spline_progress(spline: &DependencyObject, linear_progress: f32) -> f32 {
        // NOTE: this numerical pseudo-Newton interpolation method was ported 'as-is' from WPF.
        if linear_progress == 0.0 || linear_progress == 1.0 {
            return linear_progress;
        }
        let p1 = KeySpline::control_point1(spline);
        let p2 = KeySpline::control_point2(spline);
        let (x1, y1) = (p1.x as f32, p1.y as f32);
        let (x2, y2) = (p2.x as f32, p2.y as f32);
        // Dynamic search interval to clamp with
        let mut r_bottom = 0.0f32;
        let mut r_top = 1.0f32;
        let r_fuzz = 0.000001f32; // computational zero
        let r_accuracy = 0.001f32; // 1/3 the desired accuracy in X
        // Loop while improving the guess
        let mut r_t = spline
            .class_data::<KeySplineState, f32>(|s| s.last_t)
            .unwrap_or(0.0);
        while r_top - r_bottom > r_fuzz {
            let (r_x, r_delta_x) = get_x_and_delta_x(x1, x2, r_t);
            let r_abs_delta_x = r_delta_x.abs();
            // Clamp down the search interval, relying on the monotonicity of X(t)
            if r_x > linear_progress {
                r_top = r_t; // because parameter > solution
            } else {
                r_bottom = r_t; // because parameter < solution
            }
            // The desired accuracy is in y, not x, so multiply by dx/dy = (dx/dt)/(dy/dt).
            // dy/dt <= 3, so that factor is omitted.
            if (r_x - linear_progress).abs() < r_accuracy * r_abs_delta_x {
                break; // We're there
            }
            if r_abs_delta_x > r_fuzz {
                // Nonzero derivative, use Newton-Raphson to obtain the next guess
                let r_next = r_t - (r_x - linear_progress) / r_delta_x;
                if r_next >= r_top {
                    r_t = (r_t + r_top) / 2.0;
                } else if r_next <= r_bottom {
                    r_t = (r_t + r_bottom) / 2.0;
                } else {
                    // Next guess is inside the search interval, accept it
                    r_t = r_next;
                }
            } else {
                // Zero derivative, halve the search interval
                r_t = (r_bottom + r_top) / 2.0;
            }
        }
        // Cache this value to reduce next iteration search
        spline.class_data_mut::<KeySplineState, _>(|s| s.last_t = r_t);
        // Compute Y as a function of T
        compute_spline_value_y(y1, y2, r_t)
    }
}

/// `CKeySpline::ComputeSplineValueY`: the cubic Bernstein polynomial with P0=(0,0), P3=(1,1).
fn compute_spline_value_y(y1: f32, y2: f32, r_t: f32) -> f32 {
    let one_minus_t = 1.0 - r_t;
    let one_minus_t_squared = one_minus_t * one_minus_t;
    let t_squared = r_t * r_t;
    let t_cubed = r_t * t_squared;
    let b13 = 3.0 * one_minus_t_squared * r_t;
    let b23 = 3.0 * one_minus_t * t_squared;
    let b33 = t_cubed;
    b13 * y1 + b23 * y2 + b33
}

/// `CKeySpline::GetXAndDeltaX`: X(t) and its derivative dX/dt.
fn get_x_and_delta_x(x1: f32, x2: f32, r_t: f32) -> (f32, f32) {
    let one_minus_t = 1.0 - r_t;
    let one_minus_t_squared = one_minus_t * one_minus_t;
    let t_squared = r_t * r_t;
    let t_cubed = r_t * t_squared;
    let b13 = 3.0 * one_minus_t_squared * r_t;
    let b23 = 3.0 * one_minus_t * t_squared;
    let b33 = t_cubed;
    let x = b13 * x1 + b23 * x2 + b33;
    let bx = 3.0 * x1;
    let cx = 3.0 * x2;
    let bx_cx = 2.0 * (cx - bx);
    let r3cx = 3.0 - cx;
    let delta_x = one_minus_t_squared * bx + r_t * one_minus_t * bx_cx + r3cx * t_squared;
    (x, delta_x)
}
