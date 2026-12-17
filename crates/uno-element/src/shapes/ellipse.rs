//! `Microsoft.UI.Xaml.Shapes.Ellipse` (LAYT-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ellipse.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Shapes/Ellipse.cs
//! Implements: Microsoft.UI.Xaml.Shapes.Ellipse
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Shapes/Given_Ellipse.cs
//!
//! Measure is `MeasureRelativeShape` (`CEllipse::MeasureOverride`); arrange draws the ellipse
//! inscribed in the rendering area (`ArrangeRelativeShape`) through the primitive builder's
//! `AddEllipse`, as Uno's `Ellipse.GetGeometry` does.

use uno_base::Strong;
use uno_gfx::PointF;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_ELLIPSE;
use uno_props::{ClassVTable, DependencyObject};
use uno_types::{RectF, SizeF};

use crate::shapes::shape::{
    Outline, SHAPE_VTABLE, ShapeRender, arrange_relative, create_shape, measure_relative,
    set_render, shape_default_value,
};

pub(crate) static ELLIPSE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ELLIPSE),
    base: Some(&SHAPE_VTABLE),
    create: Some(create_ellipse),
    default_value: Some(shape_default_value),
    measure_override: Some(measure_relative),
    arrange_override: Some(ellipse_arrange),
    ..ClassVTable::EMPTY
};

fn create_ellipse(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_shape(type_index, &ELLIPSE_VTABLE)
}

fn ellipse_arrange(element: &DependencyObject, final_rect: RectF) -> SizeF {
    let final_size = SizeF {
        width: final_rect.width,
        height: final_rect.height,
    };
    let area = arrange_relative(element, final_size);
    let render = (area.width > 0.0 && area.height > 0.0).then(|| ShapeRender {
        outline: Outline::Ellipse {
            center: PointF {
                x: area.x + area.width / 2.0,
                y: area.y + area.height / 2.0,
            },
            radius_x: area.width / 2.0,
            radius_y: area.height / 2.0,
        },
        fill_outline: None,
        scale: None,
        offset: PointF { x: 0.0, y: 0.0 },
    });
    set_render(element, render);
    final_size
}

/// Entry points for `Microsoft.UI.Xaml.Shapes.Ellipse`.
pub struct Ellipse;

impl Ellipse {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ELLIPSE_VTABLE
    }

    /// Creates an ellipse (`Stretch` Fill, no fill or stroke).
    pub fn create() -> Strong<DependencyObject> {
        create_ellipse(TypeIndex(TYPE_ELLIPSE))
    }
}
