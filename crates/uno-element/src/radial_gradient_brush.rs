//! `Microsoft.UI.Xaml.Media.RadialGradientBrush`: an elliptical gradient with a movable origin,
//! a `XamlCompositionBrushBase` subclass (LAYT-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/RadialGradientBrush/RadialGradientBrush.cpp
//!   winui@14364e6c src/controls/dev/RadialGradientBrush/RadialGradientBrush.idl
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/RadialGradientBrush.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionRadialGradientBrush.skia.cs
//! Implements: Microsoft.UI.Xaml.Media.RadialGradientBrush
//!
//! WinUI's `OnConnected` builds a `CompositionRadialGradientBrush` from the properties
//! (`EnsureCompositionBrush`): `EllipseCenter = Center`, `EllipseRadius = (RadiusX, RadiusY)`,
//! `GradientOriginOffset = GradientOrigin - Center` (`UpdateCompositionGradientOrigin`), the
//! stops, the mapping mode and the spread method as extend mode. The origin therefore lands on
//! `GradientOrigin` in brush space, which is what Uno's Skia shader receives (it passes
//! `GradientOrigin` as the absolute origin, `CompositionRadialGradientBrush.TryBuildShader`).
//! This port builds that shader directly at record time; relative values scale by the painted
//! bounds, `Brush.Opacity` is folded into the stop alphas (Uno `ConvertGradientColorStops`) and
//! the brush transform is the local matrix. `GradientStops` is an observable vector owned by the
//! brush: a get-only property, not a DP. `InterpolationSpace` is not modelled (`[NotImplemented]` in Uno).

use uno_base::Strong;
use uno_gfx::{DrawingFactory, PointF, RectF};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_RADIALGRADIENTBRUSH_CENTER, PROP_RADIALGRADIENTBRUSH_GRADIENTORIGIN,
    PROP_RADIALGRADIENTBRUSH_GRADIENTSTOPS,
    PROP_RADIALGRADIENTBRUSH_MAPPINGMODE, PROP_RADIALGRADIENTBRUSH_RADIUSX,
    PROP_RADIALGRADIENTBRUSH_RADIUSY, PROP_RADIALGRADIENTBRUSH_SPREADMETHOD,
    TYPE_RADIALGRADIENTBRUSH,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, StructValue, Value};
use uno_types::Point;

use crate::brush_paint::{
    BrushClassData, Paint, brush_transform, drain_brush_data, install_brush_data, stop_arrays,
    tile_mode,
};
use crate::gradient_stop_collection::{GradientStopCollection, set_owner};
use crate::xaml_composition_brush_base::XAML_COMPOSITION_BRUSH_BASE_VTABLE;

pub(crate) static RADIAL_GRADIENT_BRUSH_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_RADIALGRADIENTBRUSH),
    base: Some(&XAML_COMPOSITION_BRUSH_BASE_VTABLE),
    create: Some(create_radial_gradient_brush),
    drain_class_data: Some(drain_brush_data),
    default_value: Some(radial_gradient_brush_default_value),
    ..ClassVTable::EMPTY
};

/// The get-only `GradientStops`: a read returns the collection the brush was created with, so
/// XAML and the C ABI add to it.
fn radial_gradient_brush_default_value(brush: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    (property.0 == PROP_RADIALGRADIENTBRUSH_GRADIENTSTOPS)
        .then(|| Value::Object(RadialGradientBrush::gradient_stops(brush)))
}

fn create_radial_gradient_brush(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &RADIAL_GRADIENT_BRUSH_VTABLE);
    install_brush_data(&object);
    let stops = GradientStopCollection::create();
    set_owner(&stops, Some(object.downgrade()));
    object.class_data_mut::<BrushClassData, _>(|data| data.gradient_stops = Some(stops));
    object
}

fn point(brush: &DependencyObject, property: u32) -> Point {
    match brush.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::Point(point)) => point,
        _ => Point { x: 0.5, y: 0.5 },
    }
}

fn f64_value(brush: &DependencyObject, property: u32) -> f64 {
    match brush.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.5,
    }
}

fn enum_value(brush: &DependencyObject, property: u32, default: i64) -> i64 {
    match brush.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => default,
    }
}

/// The shader this brush paints over `bounds` (`CompositionRadialGradientBrush.TryBuildShader`).
pub(crate) fn paint(
    brush: &DependencyObject,
    bounds: RectF,
    factory: &dyn DrawingFactory,
) -> Option<Paint> {
    let stops = RadialGradientBrush::gradient_stops(brush);
    let (colors, positions) = stop_arrays(&stops, uno_props::Brush::opacity(brush));
    if colors.is_empty() {
        return None;
    }
    let center = point(brush, PROP_RADIALGRADIENTBRUSH_CENTER);
    let origin = point(brush, PROP_RADIALGRADIENTBRUSH_GRADIENTORIGIN);
    let (mut cx, mut cy) = (center.x as f32, center.y as f32);
    let (mut ox, mut oy) = (origin.x as f32, origin.y as f32);
    let mut rx = f64_value(brush, PROP_RADIALGRADIENTBRUSH_RADIUSX) as f32;
    let mut ry = f64_value(brush, PROP_RADIALGRADIENTBRUSH_RADIUSY) as f32;
    // BrushMappingMode: Absolute = 0, RelativeToBoundingBox = 1 (the default).
    if enum_value(brush, PROP_RADIALGRADIENTBRUSH_MAPPINGMODE, 1) != 0 {
        cx *= bounds.width;
        cy *= bounds.height;
        ox *= bounds.width;
        oy *= bounds.height;
        rx *= bounds.width;
        ry *= bounds.height;
    }
    let shader = factory
        .create_radial_gradient_shader(
            PointF {
                x: cx + bounds.x,
                y: cy + bounds.y,
            },
            PointF {
                x: ox + bounds.x,
                y: oy + bounds.y,
            },
            rx,
            ry,
            &colors,
            &positions,
            tile_mode(enum_value(brush, PROP_RADIALGRADIENTBRUSH_SPREADMETHOD, 0)),
            &brush_transform(brush, bounds),
        )
        .ok()?;
    Some(Paint::Shader(shader))
}

/// Entry points for `Microsoft.UI.Xaml.Media.RadialGradientBrush`.
pub struct RadialGradientBrush;

impl RadialGradientBrush {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &RADIAL_GRADIENT_BRUSH_VTABLE
    }

    /// `RadialGradientBrush()`: Center and GradientOrigin (0.5, 0.5), radii 0.5, no stops.
    pub fn create() -> Strong<DependencyObject> {
        create_radial_gradient_brush(TypeIndex(TYPE_RADIALGRADIENTBRUSH))
    }

    /// `GradientStops`: the brush's own `GradientStopCollection`.
    pub fn gradient_stops(brush: &DependencyObject) -> Strong<DependencyObject> {
        brush
            .class_data::<BrushClassData, _>(|data| data.gradient_stops.clone())
            .flatten()
            .expect("a RadialGradientBrush carries its GradientStops")
    }

    /// Sets `Center`.
    pub fn set_center(brush: &DependencyObject, value: Point) -> Result<(), PropertyError> {
        brush.set_value(
            PropertyIndex(PROP_RADIALGRADIENTBRUSH_CENTER),
            Value::Struct(StructValue::Point(value)),
        )
    }

    /// Sets `GradientOrigin`.
    pub fn set_gradient_origin(brush: &DependencyObject, value: Point) -> Result<(), PropertyError> {
        brush.set_value(
            PropertyIndex(PROP_RADIALGRADIENTBRUSH_GRADIENTORIGIN),
            Value::Struct(StructValue::Point(value)),
        )
    }

    /// Sets `RadiusX`.
    pub fn set_radius_x(brush: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        brush.set_value(PropertyIndex(PROP_RADIALGRADIENTBRUSH_RADIUSX), Value::F64(value))
    }

    /// Sets `RadiusY`.
    pub fn set_radius_y(brush: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        brush.set_value(PropertyIndex(PROP_RADIALGRADIENTBRUSH_RADIUSY), Value::F64(value))
    }

    /// Sets `MappingMode` (`Absolute = 0`, `RelativeToBoundingBox = 1`).
    pub fn set_mapping_mode(brush: &DependencyObject, mode: i64) -> Result<(), PropertyError> {
        brush.set_value(PropertyIndex(PROP_RADIALGRADIENTBRUSH_MAPPINGMODE), Value::Enum(mode))
    }

    /// Sets `SpreadMethod` (`Pad = 0`, `Reflect = 1`, `Repeat = 2`).
    pub fn set_spread_method(brush: &DependencyObject, method: i64) -> Result<(), PropertyError> {
        brush.set_value(PropertyIndex(PROP_RADIALGRADIENTBRUSH_SPREADMETHOD), Value::Enum(method))
    }
}
