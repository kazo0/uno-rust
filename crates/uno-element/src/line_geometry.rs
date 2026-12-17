//! `Microsoft.UI.Xaml.Media.LineGeometry`: a line segment between two points (LAYT-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/line.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/LineGeometry.cs
//! Implements: Microsoft.UI.Xaml.Media.LineGeometry
//!
//! One open figure `StartPoint -> EndPoint` (Uno `CompositionGeometry.BuildLineGeometry`).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_LINEGEOMETRY_ENDPOINT, PROP_LINEGEOMETRY_STARTPOINT, TYPE_LINEGEOMETRY};
use uno_gfx::{GeometryFillRule, PathCommand, PathData};
use uno_props::{ClassVTable, DependencyObject, PropertyError, StructValue, Value};
use uno_types::Point;

use crate::geometry::{GEOMETRY_VTABLE, create_node, node_validate_set, point_f};

pub(crate) static LINE_GEOMETRY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LINEGEOMETRY),
    base: Some(&GEOMETRY_VTABLE),
    create: Some(create_line_geometry),
    validate_set: Some(node_validate_set),
    ..ClassVTable::EMPTY
};

fn create_line_geometry(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_node(type_index, &LINE_GEOMETRY_VTABLE, false)
}

/// The geometry's own path (without `Geometry.Transform`).
pub(crate) fn path(geometry: &DependencyObject) -> PathData {
    PathData {
        commands: vec![
            PathCommand::MoveTo(point_f(geometry, PROP_LINEGEOMETRY_STARTPOINT)),
            PathCommand::LineTo(point_f(geometry, PROP_LINEGEOMETRY_ENDPOINT)),
        ],
        fill_rule: GeometryFillRule::NonZero,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Media.LineGeometry`.
pub struct LineGeometry;

impl LineGeometry {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LINE_GEOMETRY_VTABLE
    }

    /// Creates a line geometry from `start` to `end`.
    pub fn with(start: Point, end: Point) -> Result<Strong<DependencyObject>, PropertyError> {
        let geometry = create_line_geometry(TypeIndex(TYPE_LINEGEOMETRY));
        geometry.set_value(
            PropertyIndex(PROP_LINEGEOMETRY_STARTPOINT),
            Value::Struct(StructValue::Point(start)),
        )?;
        geometry.set_value(
            PropertyIndex(PROP_LINEGEOMETRY_ENDPOINT),
            Value::Struct(StructValue::Point(end)),
        )?;
        Ok(geometry)
    }
}
