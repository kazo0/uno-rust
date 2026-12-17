//! `Microsoft.UI.Xaml.Media.LinearGradientBrush`: a gradient along the line from `StartPoint` to
//! `EndPoint` (LAYT-08).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/brushes/LinearGradientBrush.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/LinearGradientBrush_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/LinearGradientBrush.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionLinearGradientBrush.skia.cs
//! Implements: Microsoft.UI.Xaml.Media.LinearGradientBrush
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml_Media/Given_LinearGradientBrush.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_LinearGradientBrush_UITest.cs
//!
//! Painting follows `CLinearGradientBrush::ApplyWUCBrushProperties` (LinearGradientBrush.cpp:
//! 168-275) through Uno's `CompositionLinearGradientBrush.TryBuildShader`: relative points are
//! scaled by the painted bounds, absolute points used as-is, the spread method becomes the
//! extend mode (Pad -> Clamp, Reflect -> Mirror, Repeat -> Wrap), the stops carry
//! `Brush.Opacity` in their alphas, and the brush transform (`GetBrushTransform`: relative
//! transform over the bounds, then `Transform`) is the shader's local matrix. The angle
//! constructor is `EndPointFromAngle` (LinearGradientBrush_Partial.cpp:12-20, `f32` trig).
//! The composition-only facade properties (`CenterPoint`, `Rotation`, `Scale`, `TransformMatrix`,
//! `Translation`) are not applied, as in Uno.

use uno_base::Strong;
use uno_gfx::{DrawingFactory, PointF, RectF};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_LINEARGRADIENTBRUSH_ENDPOINT, PROP_LINEARGRADIENTBRUSH_STARTPOINT,
    TYPE_LINEARGRADIENTBRUSH,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, StructValue, Value};
use uno_types::Point;

use crate::brush_paint::{Paint, brush_transform, stop_arrays, tile_mode};
use crate::gradient_brush::{GRADIENT_BRUSH_VTABLE, GradientBrush, create_gradient_brush};

pub(crate) static LINEAR_GRADIENT_BRUSH_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LINEARGRADIENTBRUSH),
    base: Some(&GRADIENT_BRUSH_VTABLE),
    create: Some(create_linear_gradient_brush),
    ..ClassVTable::EMPTY
};

fn create_linear_gradient_brush(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_gradient_brush(type_index, &LINEAR_GRADIENT_BRUSH_VTABLE)
}

fn point(brush: &DependencyObject, property: u32) -> Point {
    match brush.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::Point(point)) => point,
        _ => Point::default(),
    }
}

/// `LinearGradientBrush::EndPointFromAngleMultiplier` (LinearGradientBrush_Partial.cpp:10).
/// WinUI writes `0.0055555555555555558 * 3.1415926535897931`; the second factor is `f64::PI`.
#[allow(clippy::excessive_precision)]
const END_POINT_FROM_ANGLE_MULTIPLIER: f64 = 0.005_555_555_555_555_555_8 * std::f64::consts::PI;

/// `LinearGradientBrush::EndPointFromAngle`: `(cosf(r), sinf(r))` with `r` narrowed to `f32`.
pub(crate) fn end_point_from_angle(angle: f64) -> Point {
    let radians = (angle * END_POINT_FROM_ANGLE_MULTIPLIER) as f32;
    Point {
        x: f64::from(radians.cos()),
        y: f64::from(radians.sin()),
    }
}

/// The shader this brush paints over `bounds` (`CompositionLinearGradientBrush.TryBuildShader`).
/// No stops paint nothing (transparent); one stop paints its colour.
pub(crate) fn paint(
    brush: &DependencyObject,
    bounds: RectF,
    factory: &dyn DrawingFactory,
) -> Option<Paint> {
    let stops = GradientBrush::gradient_stops(brush)?;
    let (colors, positions) = stop_arrays(&stops, uno_props::Brush::opacity(brush));
    if colors.is_empty() {
        return None;
    }
    let start = point(brush, PROP_LINEARGRADIENTBRUSH_STARTPOINT);
    let end = point(brush, PROP_LINEARGRADIENTBRUSH_ENDPOINT);
    let (mut sx, mut sy, mut ex, mut ey) = (start.x as f32, start.y as f32, end.x as f32, end.y as f32);
    if GradientBrush::mapping_mode(brush) != 0 {
        sx *= bounds.width;
        sy *= bounds.height;
        ex *= bounds.width;
        ey *= bounds.height;
    }
    let shader = factory
        .create_linear_gradient_shader(
            PointF {
                x: sx + bounds.x,
                y: sy + bounds.y,
            },
            PointF {
                x: ex + bounds.x,
                y: ey + bounds.y,
            },
            &colors,
            &positions,
            tile_mode(GradientBrush::spread_method(brush)),
            &brush_transform(brush, bounds),
        )
        .ok()?;
    Some(Paint::Shader(shader))
}

/// Entry points for `Microsoft.UI.Xaml.Media.LinearGradientBrush`.
pub struct LinearGradientBrush;

impl LinearGradientBrush {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LINEAR_GRADIENT_BRUSH_VTABLE
    }

    /// `LinearGradientBrush()`: StartPoint (0,0), EndPoint (1,1), an empty stop collection.
    pub fn create() -> Strong<DependencyObject> {
        create_linear_gradient_brush(TypeIndex(TYPE_LINEARGRADIENTBRUSH))
    }

    /// `LinearGradientBrush(GradientStopCollection, Double angle)`: the given stops and an end
    /// point on the unit circle at `angle` degrees.
    pub fn with_stops_and_angle(
        stops: &Strong<DependencyObject>,
        angle: f64,
    ) -> Strong<DependencyObject> {
        let brush = Self::create();
        // A fresh brush accepts a collection and a point.
        let _ = GradientBrush::set_gradient_stops(&brush, Some(stops));
        let _ = Self::set_end_point(&brush, end_point_from_angle(angle));
        brush
    }

    /// `StartPoint` (default 0,0).
    pub fn start_point(brush: &DependencyObject) -> Point {
        point(brush, PROP_LINEARGRADIENTBRUSH_STARTPOINT)
    }

    /// Sets `StartPoint`.
    pub fn set_start_point(brush: &DependencyObject, value: Point) -> Result<(), PropertyError> {
        brush.set_value(
            PropertyIndex(PROP_LINEARGRADIENTBRUSH_STARTPOINT),
            Value::Struct(StructValue::Point(value)),
        )
    }

    /// `EndPoint` (default 1,1).
    pub fn end_point(brush: &DependencyObject) -> Point {
        point(brush, PROP_LINEARGRADIENTBRUSH_ENDPOINT)
    }

    /// Sets `EndPoint`.
    pub fn set_end_point(brush: &DependencyObject, value: Point) -> Result<(), PropertyError> {
        brush.set_value(
            PropertyIndex(PROP_LINEARGRADIENTBRUSH_ENDPOINT),
            Value::Struct(StructValue::Point(value)),
        )
    }
}
