//! The path segment classes and `PathSegmentCollection` (LAYT-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/segment.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/PathSegment.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/LineSegment.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/BezierSegment.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/QuadraticBezierSegment.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/ArcSegment.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/PolyLineSegment.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/PolyBezierSegment.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/PolyQuadraticBezierSegment.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/PathSegmentCollection.cs
//! Implements: Microsoft.UI.Xaml.Media.PathSegment, Microsoft.UI.Xaml.Media.LineSegment, Microsoft.UI.Xaml.Media.BezierSegment, Microsoft.UI.Xaml.Media.QuadraticBezierSegment, Microsoft.UI.Xaml.Media.ArcSegment, Microsoft.UI.Xaml.Media.PolyLineSegment, Microsoft.UI.Xaml.Media.PolyBezierSegment, Microsoft.UI.Xaml.Media.PolyQuadraticBezierSegment, Microsoft.UI.Xaml.Media.PathSegmentCollection
//!
//! WinUI keeps every segment class in `segment.cpp`, so they share this file. Each segment emits
//! its verbs into a figure (Uno `PathGeometry.BuildGeometry`): line, cubic, quadratic and arc;
//! the poly segments consume their `Points` three (cubic), two (quadratic) or one at a time.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_ARCSEGMENT_ISLARGEARC, PROP_ARCSEGMENT_POINT, PROP_ARCSEGMENT_ROTATIONANGLE,
    PROP_ARCSEGMENT_SIZE, PROP_ARCSEGMENT_SWEEPDIRECTION, PROP_BEZIERSEGMENT_POINT1,
    PROP_BEZIERSEGMENT_POINT2, PROP_BEZIERSEGMENT_POINT3, PROP_LINESEGMENT_POINT,
    PROP_POLYBEZIERSEGMENT_POINTS, PROP_POLYLINESEGMENT_POINTS,
    PROP_POLYQUADRATICBEZIERSEGMENT_POINTS, PROP_QUADRATICBEZIERSEGMENT_POINT1,
    PROP_QUADRATICBEZIERSEGMENT_POINT2, TYPE_ARCSEGMENT, TYPE_BEZIERSEGMENT, TYPE_LINESEGMENT,
    TYPE_PATHSEGMENT, TYPE_PATHSEGMENTCOLLECTION, TYPE_POLYBEZIERSEGMENT, TYPE_POLYLINESEGMENT,
    TYPE_POLYQUADRATICBEZIERSEGMENT, TYPE_QUADRATICBEZIERSEGMENT,
};
use uno_gfx::{PathCommand, PointF};
use uno_props::{ClassVTable, DependencyObject, PropertyError, StructValue, Value};
use uno_types::{Point, Size};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::geometry::{
    GeometryCollections, create_node, drain_node, f32_property, node_property_changed,
    node_validate_set, object_property, point_f,
};
use crate::point_collection::PointCollection;

pub(crate) static PATH_SEGMENT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PATHSEGMENT),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    on_property_changed: Some(node_property_changed),
    drain_class_data: Some(drain_node),
    ..ClassVTable::EMPTY
};

macro_rules! segment_vtable {
    ($name:ident, $type:ident, $create:ident) => {
        pub(crate) static $name: ClassVTable = ClassVTable {
            type_index: TypeIndex($type),
            base: Some(&PATH_SEGMENT_VTABLE),
            create: Some($create),
            validate_set: Some(node_validate_set),
            ..ClassVTable::EMPTY
        };
    };
}

segment_vtable!(LINE_SEGMENT_VTABLE, TYPE_LINESEGMENT, create_segment);
segment_vtable!(BEZIER_SEGMENT_VTABLE, TYPE_BEZIERSEGMENT, create_segment);
segment_vtable!(QUADRATIC_BEZIER_SEGMENT_VTABLE, TYPE_QUADRATICBEZIERSEGMENT, create_segment);
segment_vtable!(ARC_SEGMENT_VTABLE, TYPE_ARCSEGMENT, create_segment);
segment_vtable!(POLY_LINE_SEGMENT_VTABLE, TYPE_POLYLINESEGMENT, create_poly_segment);
segment_vtable!(POLY_BEZIER_SEGMENT_VTABLE, TYPE_POLYBEZIERSEGMENT, create_poly_segment);
segment_vtable!(POLY_QUADRATIC_BEZIER_SEGMENT_VTABLE, TYPE_POLYQUADRATICBEZIERSEGMENT, create_poly_segment);

pub(crate) static PATH_SEGMENT_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PATHSEGMENTCOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_segment_collection),
    on_property_changed: Some(node_property_changed),
    drain_class_data: Some(drain_node),
    ..ClassVTable::EMPTY
};

fn vtable_for(type_index: TypeIndex) -> &'static ClassVTable {
    match type_index.0 {
        TYPE_LINESEGMENT => &LINE_SEGMENT_VTABLE,
        TYPE_BEZIERSEGMENT => &BEZIER_SEGMENT_VTABLE,
        TYPE_QUADRATICBEZIERSEGMENT => &QUADRATIC_BEZIER_SEGMENT_VTABLE,
        TYPE_ARCSEGMENT => &ARC_SEGMENT_VTABLE,
        TYPE_POLYLINESEGMENT => &POLY_LINE_SEGMENT_VTABLE,
        TYPE_POLYBEZIERSEGMENT => &POLY_BEZIER_SEGMENT_VTABLE,
        _ => &POLY_QUADRATIC_BEZIER_SEGMENT_VTABLE,
    }
}

fn create_segment(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_node(type_index, vtable_for(type_index), false)
}

/// The poly segments start with an empty `Points` collection (Uno `PolyLineSegment()` etc.).
fn create_poly_segment(type_index: TypeIndex) -> Strong<DependencyObject> {
    let segment = create_segment(type_index);
    let property = points_property(type_index);
    // A fresh segment accepts its own collection.
    let _ = segment.set_value(PropertyIndex(property), Value::Object(PointCollection::create()));
    segment
}

fn points_property(type_index: TypeIndex) -> u32 {
    match type_index.0 {
        TYPE_POLYLINESEGMENT => PROP_POLYLINESEGMENT_POINTS,
        TYPE_POLYBEZIERSEGMENT => PROP_POLYBEZIERSEGMENT_POINTS,
        _ => PROP_POLYQUADRATICBEZIERSEGMENT_POINTS,
    }
}

fn create_segment_collection(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_node(type_index, &PATH_SEGMENT_COLLECTION_VTABLE, true)
}

fn points(segment: &DependencyObject) -> Vec<PointF> {
    object_property(segment, points_property(segment.type_index()))
        .map(|collection| {
            GeometryCollections::points(&collection)
                .into_iter()
                .map(|p| PointF { x: p.x as f32, y: p.y as f32 })
                .collect()
        })
        .unwrap_or_default()
}

/// Appends `segment`'s verbs to a figure (Uno `PathGeometry.BuildGeometry` segment switch).
pub(crate) fn append_segment(segment: &DependencyObject, commands: &mut Vec<PathCommand>) {
    match segment.type_index().0 {
        TYPE_LINESEGMENT => commands.push(PathCommand::LineTo(point_f(segment, PROP_LINESEGMENT_POINT))),
        TYPE_POLYLINESEGMENT => {
            commands.extend(points(segment).into_iter().map(PathCommand::LineTo));
        }
        TYPE_BEZIERSEGMENT => commands.push(PathCommand::CubicTo {
            control1: point_f(segment, PROP_BEZIERSEGMENT_POINT1),
            control2: point_f(segment, PROP_BEZIERSEGMENT_POINT2),
            end: point_f(segment, PROP_BEZIERSEGMENT_POINT3),
        }),
        TYPE_POLYBEZIERSEGMENT => {
            for [control1, control2, end] in points(segment).as_chunks::<3>().0 {
                commands.push(PathCommand::CubicTo {
                    control1: *control1,
                    control2: *control2,
                    end: *end,
                });
            }
        }
        TYPE_QUADRATICBEZIERSEGMENT => commands.push(PathCommand::QuadraticTo {
            control: point_f(segment, PROP_QUADRATICBEZIERSEGMENT_POINT1),
            end: point_f(segment, PROP_QUADRATICBEZIERSEGMENT_POINT2),
        }),
        TYPE_POLYQUADRATICBEZIERSEGMENT => {
            for [control, end] in points(segment).as_chunks::<2>().0 {
                commands.push(PathCommand::QuadraticTo {
                    control: *control,
                    end: *end,
                });
            }
        }
        TYPE_ARCSEGMENT => {
            let size = match segment.get_value(PropertyIndex(PROP_ARCSEGMENT_SIZE)) {
                Value::Struct(StructValue::Size(size)) => size,
                _ => Size::default(),
            };
            commands.push(PathCommand::ArcTo {
                radius: PointF {
                    x: size.width as f32,
                    y: size.height as f32,
                },
                rotation_angle: f32_property(segment, PROP_ARCSEGMENT_ROTATIONANGLE),
                is_large_arc: matches!(
                    segment.get_value(PropertyIndex(PROP_ARCSEGMENT_ISLARGEARC)),
                    Value::Bool(true)
                ),
                clockwise: matches!(
                    segment.get_value(PropertyIndex(PROP_ARCSEGMENT_SWEEPDIRECTION)),
                    Value::Enum(SWEEP_CLOCKWISE)
                ),
                end: point_f(segment, PROP_ARCSEGMENT_POINT),
            });
        }
        _ => {}
    }
}

/// `SweepDirection.Clockwise`.
pub const SWEEP_CLOCKWISE: i64 = 1;

fn set_point(segment: &DependencyObject, property: u32, point: Point) -> Result<(), PropertyError> {
    segment.set_value(PropertyIndex(property), Value::Struct(StructValue::Point(point)))
}

/// Entry points for the path segment classes and `PathSegmentCollection`.
pub struct PathSegments;

impl PathSegments {
    /// Whether `object` is a `PathSegment`.
    pub fn is_segment(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_PATHSEGMENT), object.type_index())
    }

    /// An empty `PathSegmentCollection`.
    pub fn collection() -> Strong<DependencyObject> {
        create_segment_collection(TypeIndex(TYPE_PATHSEGMENTCOLLECTION))
    }

    /// `LineSegment { Point }`.
    pub fn line(point: Point) -> Result<Strong<DependencyObject>, PropertyError> {
        let segment = create_segment(TypeIndex(TYPE_LINESEGMENT));
        set_point(&segment, PROP_LINESEGMENT_POINT, point)?;
        Ok(segment)
    }

    /// `BezierSegment { Point1, Point2, Point3 }`.
    pub fn bezier(p1: Point, p2: Point, p3: Point) -> Result<Strong<DependencyObject>, PropertyError> {
        let segment = create_segment(TypeIndex(TYPE_BEZIERSEGMENT));
        set_point(&segment, PROP_BEZIERSEGMENT_POINT1, p1)?;
        set_point(&segment, PROP_BEZIERSEGMENT_POINT2, p2)?;
        set_point(&segment, PROP_BEZIERSEGMENT_POINT3, p3)?;
        Ok(segment)
    }

    /// `QuadraticBezierSegment { Point1, Point2 }`.
    pub fn quadratic(p1: Point, p2: Point) -> Result<Strong<DependencyObject>, PropertyError> {
        let segment = create_segment(TypeIndex(TYPE_QUADRATICBEZIERSEGMENT));
        set_point(&segment, PROP_QUADRATICBEZIERSEGMENT_POINT1, p1)?;
        set_point(&segment, PROP_QUADRATICBEZIERSEGMENT_POINT2, p2)?;
        Ok(segment)
    }

    /// `ArcSegment { Point, Size, RotationAngle, IsLargeArc, SweepDirection }`.
    pub fn arc(
        point: Point,
        size: Size,
        rotation_angle: f64,
        is_large_arc: bool,
        clockwise: bool,
    ) -> Result<Strong<DependencyObject>, PropertyError> {
        let segment = create_segment(TypeIndex(TYPE_ARCSEGMENT));
        set_point(&segment, PROP_ARCSEGMENT_POINT, point)?;
        segment.set_value(PropertyIndex(PROP_ARCSEGMENT_SIZE), Value::Struct(StructValue::Size(size)))?;
        segment.set_value(PropertyIndex(PROP_ARCSEGMENT_ROTATIONANGLE), Value::F64(rotation_angle))?;
        segment.set_value(PropertyIndex(PROP_ARCSEGMENT_ISLARGEARC), Value::Bool(is_large_arc))?;
        segment.set_value(
            PropertyIndex(PROP_ARCSEGMENT_SWEEPDIRECTION),
            Value::Enum(if clockwise { SWEEP_CLOCKWISE } else { 0 }),
        )?;
        Ok(segment)
    }

    /// `PolyLineSegment`, `PolyBezierSegment` or `PolyQuadraticBezierSegment` with `points`.
    pub fn poly(type_index: u32, points: &[(f64, f64)]) -> Strong<DependencyObject> {
        let segment = create_poly_segment(TypeIndex(type_index));
        let _ = segment.set_value(
            PropertyIndex(points_property(TypeIndex(type_index))),
            Value::Object(PointCollection::from_points(points)),
        );
        segment
    }
}
