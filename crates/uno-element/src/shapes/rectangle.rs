//! `Microsoft.UI.Xaml.Shapes.Rectangle`: a rectangle, optionally rounded by `RadiusX`/`RadiusY`
//! (LAYT-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/rectangle.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Shapes/Rectangle.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionGeometry.skia.cs
//! Implements: Microsoft.UI.Xaml.Shapes.Rectangle
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Shapes/Given_Rectangle.cs
//!
//! Measure is `MeasureRelativeShape` (`CRectangle::MeasureOverride`); arrange draws the
//! rendering area (`ArrangeRelativeShape`, the final size inset by half the stroke) as a plain
//! rectangle, or a rounded one starting at the top-left arc, where WinUI starts dashes
//! (`BuildRoundedRectangleGeometry(.., startAtTopLeftArc: true)`).

use uno_base::Strong;
use uno_gfx::{GeometryFillRule, PathCommand, PathData, PointF};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{PROP_RECTANGLE_RADIUSX, PROP_RECTANGLE_RADIUSY, TYPE_RECTANGLE};
use uno_props::{ClassVTable, DependencyObject};
use uno_types::{RectF, SizeF};

use crate::shapes::shape::{
    Outline, SHAPE_VTABLE, ShapeRender, arrange_relative, create_shape, f32_of, measure_relative,
    set_render, shape_default_value,
};

pub(crate) static RECTANGLE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_RECTANGLE),
    base: Some(&SHAPE_VTABLE),
    create: Some(create_rectangle),
    default_value: Some(shape_default_value),
    measure_override: Some(measure_relative),
    arrange_override: Some(rectangle_arrange),
    ..ClassVTable::EMPTY
};

fn create_rectangle(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_shape(type_index, &RECTANGLE_VTABLE)
}

fn rectangle_arrange(element: &DependencyObject, final_rect: RectF) -> SizeF {
    let final_size = SizeF {
        width: final_rect.width,
        height: final_rect.height,
    };
    let area = arrange_relative(element, final_size);
    let render = (area.width > 0.0 && area.height > 0.0).then(|| ShapeRender {
        outline: Outline::Path(rectangle_outline(
            area,
            f32_of(element, PROP_RECTANGLE_RADIUSX),
            f32_of(element, PROP_RECTANGLE_RADIUSY),
        )),
        fill_outline: None,
        scale: None,
        offset: PointF { x: 0.0, y: 0.0 },
    });
    set_render(element, render);
    final_size
}

/// `CIRCLE_BEZIER_KAPPA` (CompositionGeometry.skia.cs:24).
const KAPPA: f64 = 0.552_284_749_830_793_4;

/// Uno `BuildRectangleGeometry` / `BuildRoundedRectangleGeometry(startAtTopLeftArc: true)`.
pub(crate) fn rectangle_outline(rect: RectF, radius_x: f32, radius_y: f32) -> PathData {
    let (x, y, w, h) = (rect.x, rect.y, rect.width, rect.height);
    if radius_x == 0.0 || radius_y == 0.0 {
        let commands = vec![
            PathCommand::MoveTo(PointF { x, y }),
            PathCommand::LineTo(PointF { x: x + w, y }),
            PathCommand::LineTo(PointF { x: x + w, y: y + h }),
            PathCommand::LineTo(PointF { x, y: y + h }),
            PathCommand::Close,
        ];
        return PathData {
            commands,
            fill_rule: GeometryFillRule::NonZero,
        };
    }
    // `Clamp(value, 0, max)` clamps |value| (CompositionGeometry.skia.cs:167).
    let rx = radius_x.abs().min(w * 0.5);
    let ry = radius_y.abs().min(h * 0.5);
    let bx = ((1.0 - KAPPA) * f64::from(rx)) as f32;
    let by = ((1.0 - KAPPA) * f64::from(ry)) as f32;
    let p = |x: f32, y: f32| PointF { x, y };
    let mut commands = vec![
        PathCommand::MoveTo(p(x, y + ry)),
        PathCommand::CubicTo {
            control1: p(x, y + by),
            control2: p(x + bx, y),
            end: p(x + rx, y),
        },
    ];
    let mut last = p(x + rx, y);
    // Top line, top-right arc.
    last.x += w - 2.0 * rx;
    commands.push(PathCommand::LineTo(last));
    commands.push(PathCommand::CubicTo {
        control1: p(last.x + rx - bx, last.y),
        control2: p(last.x + rx, last.y + by),
        end: p(last.x + rx, last.y + ry),
    });
    last = p(last.x + rx, last.y + ry);
    // Right line, bottom-right arc.
    last.y += h - 2.0 * ry;
    commands.push(PathCommand::LineTo(last));
    commands.push(PathCommand::CubicTo {
        control1: p(last.x, last.y + by),
        control2: p(last.x - bx, last.y + ry),
        end: p(last.x - rx, last.y + ry),
    });
    last = p(last.x - rx, last.y + ry);
    // Bottom line, bottom-left arc.
    last.x -= w - 2.0 * rx;
    commands.push(PathCommand::LineTo(last));
    commands.push(PathCommand::CubicTo {
        control1: p(last.x - rx + bx, last.y),
        control2: p(last.x - rx, last.y - by),
        end: p(last.x - rx, last.y - ry),
    });
    last = p(last.x - rx, last.y - ry);
    // Left line.
    last.y -= h - 2.0 * ry;
    commands.push(PathCommand::LineTo(last));
    commands.push(PathCommand::Close);
    PathData {
        commands,
        fill_rule: GeometryFillRule::NonZero,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Shapes.Rectangle`.
pub struct Rectangle;

impl Rectangle {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &RECTANGLE_VTABLE
    }

    /// Creates a rectangle (`Stretch` Fill, no fill or stroke).
    pub fn create() -> Strong<DependencyObject> {
        create_rectangle(TypeIndex(TYPE_RECTANGLE))
    }
}
