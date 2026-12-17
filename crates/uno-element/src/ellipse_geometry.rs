//! `Microsoft.UI.Xaml.Media.EllipseGeometry`: an ellipse by center and radii (LAYT-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ellipse.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/EllipseGeometry.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionGeometry.skia.cs
//! Implements: Microsoft.UI.Xaml.Media.EllipseGeometry
//!
//! The figure is four kappa cubics winding clockwise from 3 o'clock (`CEllipseGeometry::
//! VisitSinkInternal`, where dashes start; Uno `BuildEllipseGeometry(.., EllipseFigureStart.Right)`).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{
    PROP_ELLIPSEGEOMETRY_CENTER, PROP_ELLIPSEGEOMETRY_RADIUSX, PROP_ELLIPSEGEOMETRY_RADIUSY,
    TYPE_ELLIPSEGEOMETRY,
};
use uno_gfx::{GeometryFillRule, PathCommand, PathData, PointF};
use uno_props::{ClassVTable, DependencyObject, PropertyError, StructValue, Value};
use uno_types::Point;

use crate::geometry::{GEOMETRY_VTABLE, create_node, f32_property, node_validate_set, point_f};

pub(crate) static ELLIPSE_GEOMETRY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ELLIPSEGEOMETRY),
    base: Some(&GEOMETRY_VTABLE),
    create: Some(create_ellipse_geometry),
    validate_set: Some(node_validate_set),
    ..ClassVTable::EMPTY
};

fn create_ellipse_geometry(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_node(type_index, &ELLIPSE_GEOMETRY_VTABLE, false)
}

/// `CIRCLE_BEZIER_KAPPA` (CompositionGeometry.skia.cs:24).
pub(crate) const CIRCLE_BEZIER_KAPPA: f64 = 0.552_284_749_830_793_4;

/// Uno `CompositionGeometry.BuildEllipseGeometry`: four cubics clockwise from anchor `first`
/// (0 = top, 1 = right, 3 = left).
pub(crate) fn ellipse_cubics(center: PointF, radius_x: f32, radius_y: f32, first: usize) -> PathData {
    let kx = (CIRCLE_BEZIER_KAPPA * f64::from(radius_x)) as f32;
    let ky = (CIRCLE_BEZIER_KAPPA * f64::from(radius_y)) as f32;
    let anchors = [
        PointF { x: center.x, y: center.y - radius_y },
        PointF { x: center.x + radius_x, y: center.y },
        PointF { x: center.x, y: center.y + radius_y },
        PointF { x: center.x - radius_x, y: center.y },
    ];
    let tangents = [
        PointF { x: kx, y: 0.0 },
        PointF { x: 0.0, y: ky },
        PointF { x: -kx, y: 0.0 },
        PointF { x: 0.0, y: -ky },
    ];
    let mut commands = vec![PathCommand::MoveTo(anchors[first])];
    for i in 0..4 {
        let from = (first + i) % 4;
        let to = (from + 1) % 4;
        commands.push(PathCommand::CubicTo {
            control1: PointF {
                x: anchors[from].x + tangents[from].x,
                y: anchors[from].y + tangents[from].y,
            },
            control2: PointF {
                x: anchors[to].x - tangents[to].x,
                y: anchors[to].y - tangents[to].y,
            },
            end: anchors[to],
        });
    }
    commands.push(PathCommand::Close);
    PathData {
        commands,
        fill_rule: GeometryFillRule::NonZero,
    }
}

/// The geometry's own path (without `Geometry.Transform`).
pub(crate) fn path(geometry: &DependencyObject) -> PathData {
    ellipse_cubics(
        point_f(geometry, PROP_ELLIPSEGEOMETRY_CENTER),
        f32_property(geometry, PROP_ELLIPSEGEOMETRY_RADIUSX),
        f32_property(geometry, PROP_ELLIPSEGEOMETRY_RADIUSY),
        1,
    )
}

/// Entry points for `Microsoft.UI.Xaml.Media.EllipseGeometry`.
pub struct EllipseGeometry;

impl EllipseGeometry {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ELLIPSE_GEOMETRY_VTABLE
    }

    /// Creates an ellipse geometry (center 0,0, radii 0).
    pub fn create() -> Strong<DependencyObject> {
        create_ellipse_geometry(TypeIndex(TYPE_ELLIPSEGEOMETRY))
    }

    /// Creates an ellipse geometry with `center` and radii.
    pub fn with(center: Point, radius_x: f64, radius_y: f64) -> Result<Strong<DependencyObject>, PropertyError> {
        let geometry = Self::create();
        geometry.set_value(
            uno_meta::metadata_api::PropertyIndex(PROP_ELLIPSEGEOMETRY_CENTER),
            Value::Struct(StructValue::Point(center)),
        )?;
        geometry.set_value(
            uno_meta::metadata_api::PropertyIndex(PROP_ELLIPSEGEOMETRY_RADIUSX),
            Value::F64(radius_x),
        )?;
        geometry.set_value(
            uno_meta::metadata_api::PropertyIndex(PROP_ELLIPSEGEOMETRY_RADIUSY),
            Value::F64(radius_y),
        )?;
        Ok(geometry)
    }
}
