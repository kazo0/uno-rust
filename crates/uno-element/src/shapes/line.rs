//! `Microsoft.UI.Xaml.Shapes.Line` (LAYT-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/line.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Shapes/Line.cs
//! Implements: Microsoft.UI.Xaml.Shapes.Line
//!
//! One open figure `(X1, Y1) -> (X2, Y2)`, none when the points coincide; laid out by
//! `MeasureAbsoluteShape`/`ArrangeAbsoluteShape`.

use uno_base::Strong;
use uno_gfx::{GeometryFillRule, PathCommand, PathData, PointF};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{PROP_LINE_X1, PROP_LINE_X2, PROP_LINE_Y1, PROP_LINE_Y2, TYPE_LINE};
use uno_props::{ClassVTable, DependencyObject};
use uno_types::{RectF, SizeF};

use crate::shapes::shape::{
    SHAPE_VTABLE, arrange_absolute, create_shape, f32_of, measure_absolute, shape_default_value,
};

pub(crate) static LINE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LINE),
    base: Some(&SHAPE_VTABLE),
    create: Some(create_line),
    default_value: Some(shape_default_value),
    measure_override: Some(line_measure),
    arrange_override: Some(line_arrange),
    ..ClassVTable::EMPTY
};

fn create_line(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_shape(type_index, &LINE_VTABLE)
}

/// `Line.GetPath`: the segment, or `None` when both ends coincide.
fn line_path(line: &DependencyObject) -> Option<PathData> {
    let (x1, y1) = (f32_of(line, PROP_LINE_X1), f32_of(line, PROP_LINE_Y1));
    let (x2, y2) = (f32_of(line, PROP_LINE_X2), f32_of(line, PROP_LINE_Y2));
    if x1 == x2 && y1 == y2 {
        return None;
    }
    Some(PathData {
        commands: vec![
            PathCommand::MoveTo(PointF { x: x1, y: y1 }),
            PathCommand::LineTo(PointF { x: x2, y: y2 }),
        ],
        fill_rule: GeometryFillRule::EvenOdd,
    })
}

fn line_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    measure_absolute(element, available, line_path(element).as_ref())
}

fn line_arrange(element: &DependencyObject, final_rect: RectF) -> SizeF {
    let size = SizeF {
        width: final_rect.width,
        height: final_rect.height,
    };
    arrange_absolute(element, size, line_path(element), None)
}

/// Entry points for `Microsoft.UI.Xaml.Shapes.Line`.
pub struct Line;

impl Line {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LINE_VTABLE
    }

    /// Creates a line (all coordinates 0, `Stretch` None).
    pub fn create() -> Strong<DependencyObject> {
        create_line(TypeIndex(TYPE_LINE))
    }
}
