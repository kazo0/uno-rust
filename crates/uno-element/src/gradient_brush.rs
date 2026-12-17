//! `Microsoft.UI.Xaml.Media.GradientBrush`: the abstract base of `LinearGradientBrush` (stops,
//! mapping mode, spread method, colour interpolation) (LAYT-08).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/inc/gradient.h
//!   winui@14364e6c src/dxaml/xcp/components/brushes/Brush.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/GradientBrush.cs
//! Implements: Microsoft.UI.Xaml.Media.GradientBrush
//!
//! Uno's constructor gives every gradient brush a fresh `GradientStopCollection`
//! (`GradientBrush()`); the brush owns it weakly back so stop and collection changes repaint the
//! brush's owners (`OnGradientStopsChanged`). `ColorInterpolationMode` is stored but, as in Uno's
//! Skia renderer, stops interpolate in sRGB (WinUI's default `SRgbLinearInterpolation` maps to
//! `CompositionColorSpace::Rgb` too, LinearGradientBrush.cpp:221-224).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_GRADIENTBRUSH_COLORINTERPOLATIONMODE, PROP_GRADIENTBRUSH_GRADIENTSTOPS, PROP_GRADIENTBRUSH_MAPPINGMODE,
    PROP_GRADIENTBRUSH_SPREADMETHOD, TYPE_GRADIENTBRUSH,
};
use uno_props::{Brush, ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};

use crate::brush_paint::{brush_property_changed, drain_brush_data, install_brush_data};
use crate::gradient_stop_collection::GradientStopCollection;

pub(crate) static GRADIENT_BRUSH_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GRADIENTBRUSH),
    base: Some(Brush::class_vtable()),
    on_property_changed: Some(gradient_brush_property_changed),
    drain_class_data: Some(drain_brush_data),
    ..ClassVTable::EMPTY
};

fn gradient_brush_property_changed(object: &DependencyObject, change: &PropertyChange) {
    brush_property_changed(object, change);
}

/// Allocates a gradient brush of `type_index` with `class` and gives it a fresh stop collection.
pub(crate) fn create_gradient_brush(
    type_index: TypeIndex,
    class: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, class);
    install_brush_data(&object);
    let stops = GradientStopCollection::create();
    object
        .set_value(
            PropertyIndex(PROP_GRADIENTBRUSH_GRADIENTSTOPS),
            Value::Object(stops),
        )
        .expect("GradientBrush.GradientStops");
    object
}

/// Entry points for `Microsoft.UI.Xaml.Media.GradientBrush`.
pub struct GradientBrush;

impl GradientBrush {
    /// The class vtable, the base of `LinearGradientBrush`.
    pub const fn class_vtable() -> &'static ClassVTable {
        &GRADIENT_BRUSH_VTABLE
    }

    /// Whether `object` is a `GradientBrush` or a subclass.
    pub fn is_gradient_brush(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_GRADIENTBRUSH), object.type_index())
    }

    /// `GradientStops` (a `GradientStopCollection`), when set.
    pub fn gradient_stops(brush: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match brush.get_value(PropertyIndex(PROP_GRADIENTBRUSH_GRADIENTSTOPS)) {
            Value::Object(stops) => Some(stops),
            _ => None,
        }
    }

    /// Replaces `GradientStops`.
    pub fn set_gradient_stops(
        brush: &DependencyObject,
        stops: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        let value = stops.map_or(Value::Null, |stops| Value::Object(stops.clone()));
        brush.set_value(PropertyIndex(PROP_GRADIENTBRUSH_GRADIENTSTOPS), value)
    }

    /// `MappingMode`: `Absolute = 0`, `RelativeToBoundingBox = 1` (the default).
    pub fn mapping_mode(brush: &DependencyObject) -> i64 {
        match brush.get_value(PropertyIndex(PROP_GRADIENTBRUSH_MAPPINGMODE)) {
            Value::Enum(mode) => mode,
            _ => 1,
        }
    }

    /// Sets `MappingMode`.
    pub fn set_mapping_mode(brush: &DependencyObject, mode: i64) -> Result<(), PropertyError> {
        brush.set_value(PropertyIndex(PROP_GRADIENTBRUSH_MAPPINGMODE), Value::Enum(mode))
    }

    /// `ColorInterpolationMode`: `ScRgbLinearInterpolation = 0`, `SRgbLinearInterpolation = 1`
    /// (the default). Stored only: stops interpolate in sRGB, as in Uno's Skia renderer.
    pub fn color_interpolation_mode(brush: &DependencyObject) -> i64 {
        match brush.get_value(PropertyIndex(PROP_GRADIENTBRUSH_COLORINTERPOLATIONMODE)) {
            Value::Enum(mode) => mode,
            _ => 1,
        }
    }

    /// Sets `ColorInterpolationMode`.
    pub fn set_color_interpolation_mode(
        brush: &DependencyObject,
        mode: i64,
    ) -> Result<(), PropertyError> {
        brush.set_value(
            PropertyIndex(PROP_GRADIENTBRUSH_COLORINTERPOLATIONMODE),
            Value::Enum(mode),
        )
    }

    /// `SpreadMethod`: `Pad = 0` (default), `Reflect = 1`, `Repeat = 2`.
    pub fn spread_method(brush: &DependencyObject) -> i64 {
        match brush.get_value(PropertyIndex(PROP_GRADIENTBRUSH_SPREADMETHOD)) {
            Value::Enum(method) => method,
            _ => 0,
        }
    }

    /// Sets `SpreadMethod`.
    pub fn set_spread_method(brush: &DependencyObject, method: i64) -> Result<(), PropertyError> {
        brush.set_value(PropertyIndex(PROP_GRADIENTBRUSH_SPREADMETHOD), Value::Enum(method))
    }
}
