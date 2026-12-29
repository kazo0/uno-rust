//! `Microsoft.UI.Xaml.Shapes.Polygon` (LAYT-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/polygon.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Shapes/Polygon.cs
//! Implements: Microsoft.UI.Xaml.Shapes.Polygon
//!
//! A closed figure through `Points`, filled with `FillRule` (`CPolygon::UpdateRenderGeometry`:
//! `DrawLines(.., fIsClosed: TRUE)` with `m_fillMode = m_nFillRule`); laid out by
//! `MeasureAbsoluteShape`/`ArrangeAbsoluteShape`. Uno instead adds a line back to the first point
//! without closing the figure and always fills EvenOdd; this port follows WinUI (D-02,
//! tracking/deviations/03-21-shapes.md).

use uno_base::Strong;
use uno_gfx::{PathCommand, PathData, PointF};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_POLYGON_FILLRULE, PROP_POLYGON_POINTS, TYPE_POLYGON};
use uno_props::{BaseSource, ClassVTable, DependencyObject, Value};
use uno_types::{RectF, SizeF};

use crate::geometry::{GeometryCollections, object_property};
use crate::path_geometry::fill_rule;
use crate::point_collection::PointCollection;
use crate::shapes::shape::{
    SHAPE_VTABLE, arrange_absolute, create_shape, measure_absolute, shape_default_value,
};

pub(crate) static POLYGON_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_POLYGON),
    base: Some(&SHAPE_VTABLE),
    create: Some(create_polygon),
    default_value: Some(shape_default_value),
    measure_override: Some(polygon_measure),
    arrange_override: Some(polygon_arrange),
    ..ClassVTable::EMPTY
};

/// A new Polygon owns an empty `Points` collection (Uno `Polygon()`).
fn create_polygon(type_index: TypeIndex) -> Strong<DependencyObject> {
    let shape = create_shape(type_index, &POLYGON_VTABLE);
    // WinUI makes this collection on demand, as a default value that a Style Setter replaces. The
    // level of the built-in style, which a shape does not have, is the one below a Style.
    // A fresh shape accepts its own collection.
    let points = Value::Object(PointCollection::create());
    let _ = shape.set_value_with_source(PropertyIndex(PROP_POLYGON_POINTS), points, BaseSource::BuiltInStyle);
    shape
}

/// `GetPath`: a closed figure through the points; `None` for fewer than two points.
fn polygon_path(shape: &DependencyObject) -> Option<PathData> {
    let points: Vec<PointF> = object_property(shape, PROP_POLYGON_POINTS)
        .map(|collection| GeometryCollections::points(&collection))
        .unwrap_or_default()
        .into_iter()
        .map(|p| PointF { x: p.x as f32, y: p.y as f32 })
        .collect();
    if points.len() <= 1 {
        return None;
    }
    let mut commands = vec![PathCommand::MoveTo(points[0])];
    commands.extend(points[1..].iter().copied().map(PathCommand::LineTo));
    // `DrawLines(.., fIsClosed: TRUE)`.
    commands.push(PathCommand::Close);
    Some(PathData {
        commands,
        fill_rule: fill_rule(shape, PROP_POLYGON_FILLRULE),
    })
}

fn polygon_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    measure_absolute(element, available, polygon_path(element).as_ref())
}

fn polygon_arrange(element: &DependencyObject, final_rect: RectF) -> SizeF {
    let size = SizeF {
        width: final_rect.width,
        height: final_rect.height,
    };
    arrange_absolute(element, size, polygon_path(element), None)
}

/// Entry points for `Microsoft.UI.Xaml.Shapes.Polygon`.
pub struct Polygon;

impl Polygon {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &POLYGON_VTABLE
    }

    /// Creates a polygon with an empty `Points` collection (`Stretch` None, `FillRule` EvenOdd).
    pub fn create() -> Strong<DependencyObject> {
        create_polygon(TypeIndex(TYPE_POLYGON))
    }

    /// The `Points` collection.
    pub fn points(shape: &DependencyObject) -> Option<Strong<DependencyObject>> {
        object_property(shape, PROP_POLYGON_POINTS)
    }
}
