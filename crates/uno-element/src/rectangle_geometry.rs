//! `Microsoft.UI.Xaml.Media.RectangleGeometry`: a rectangle (optionally rounded by `RadiusX`/
//! `RadiusY`) geometry used by `UIElement.Clip` (LAYT-06).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/graphics/RectangleGeometry.cpp
//!   winui@14364e6c src/dxaml/xcp/components/graphics/inc/RectangleGeometry.h
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/geometry.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/RectangleGeometry.cs
//! Implements: Microsoft.UI.Xaml.Media.RectangleGeometry
//!
//! `CRectangleGeometry` holds `Rect`, `RadiusX` and `RadiusY`; a zero radius is an exact
//! rectangle path (`GetSimpleRectangleCompositionGeometry`), a non-zero one a rounded rectangle
//! (`GetRoundedRectangleCompositionGeometry`). Uno's managed `RectangleGeometry` only carries
//! `Rect`; the WinUI model's `RadiusX`/`RadiusY` are ported from the WinUI header.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_RECTANGLEGEOMETRY_RADIUSX, PROP_RECTANGLEGEOMETRY_RADIUSY, PROP_RECTANGLEGEOMETRY_RECT,
    TYPE_RECTANGLEGEOMETRY,
};
use uno_gfx::PathData;
use uno_props::{ClassVTable, DependencyObject, PropertyError, StructValue, Value};
use uno_types::Rect;

use crate::geometry::{
    GEOMETRY_VTABLE, rect_property, rectangle_path, rounded_rectangle_path,
};

pub(crate) static RECTANGLE_GEOMETRY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_RECTANGLEGEOMETRY),
    base: Some(&GEOMETRY_VTABLE),
    create: Some(create_rectangle_geometry),
    validate_set: Some(rectangle_geometry_validate_set),
    ..ClassVTable::EMPTY
};

fn create_rectangle_geometry(type_index: TypeIndex) -> Strong<DependencyObject> {
    crate::geometry::create_node(type_index, &RECTANGLE_GEOMETRY_VTABLE, false)
}

/// Rejects NaN/infinite `Rect`/`RadiusX`/`RadiusY` values (T-03-42).
fn rectangle_geometry_validate_set(
    _object: &DependencyObject,
    _property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    let finite = match value {
        Value::F64(v) => v.is_finite(),
        Value::Struct(StructValue::Rect(r)) => {
            r.x.is_finite() && r.y.is_finite() && r.width.is_finite() && r.height.is_finite()
        }
        _ => true,
    };
    if finite {
        Ok(())
    } else {
        Err(PropertyError::InvalidValue)
    }
}

fn f64_property(element: &DependencyObject, property: u32) -> f32 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value as f32,
        _ => 0.0,
    }
}

/// The geometry's own path (without `Geometry.Transform`, which `Geometry::path` applies).
pub(crate) fn path(geometry: &DependencyObject) -> PathData {
    let rect = rect_property(geometry, PROP_RECTANGLEGEOMETRY_RECT);
    let radius_x = f64_property(geometry, PROP_RECTANGLEGEOMETRY_RADIUSX);
    let radius_y = f64_property(geometry, PROP_RECTANGLEGEOMETRY_RADIUSY);
    if radius_x == 0.0 || radius_y == 0.0 {
        rectangle_path(rect)
    } else {
        rounded_rectangle_path(rect, radius_x, radius_y)
    }
}

/// Entry points for `Microsoft.UI.Xaml.Media.RectangleGeometry`.
pub struct RectangleGeometry;

impl RectangleGeometry {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &RECTANGLE_GEOMETRY_VTABLE
    }

    /// Creates a `RectangleGeometry` with an empty `Rect` and zero radii.
    pub fn create() -> Strong<DependencyObject> {
        create_rectangle_geometry(TypeIndex(TYPE_RECTANGLEGEOMETRY))
    }

    /// Sets `Rect`.
    pub fn set_rect(geometry: &DependencyObject, rect: Rect) -> Result<(), PropertyError> {
        geometry.set_value(
            PropertyIndex(PROP_RECTANGLEGEOMETRY_RECT),
            Value::Struct(StructValue::Rect(rect)),
        )
    }

    /// Sets `RadiusX`.
    pub fn set_radius_x(geometry: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        geometry.set_value(
            PropertyIndex(PROP_RECTANGLEGEOMETRY_RADIUSX),
            Value::F64(value),
        )
    }

    /// Sets `RadiusY`.
    pub fn set_radius_y(geometry: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        geometry.set_value(
            PropertyIndex(PROP_RECTANGLEGEOMETRY_RADIUSY),
            Value::F64(value),
        )
    }
}
