//! `Microsoft.UI.Xaml.Controls.Canvas`: a Panel that positions children by attached
//! `Left`/`Top`/`ZIndex` properties (TREE-01, LAYT-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/canvas.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Canvas/Canvas.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Canvas/Canvas.Layout.cs
//! Implements: Microsoft.UI.Xaml.Controls.Canvas
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Canvas.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Canvas_Measurement.cs
//!
//! `MeasureOverride` (canvas.cpp:20-41) measures every measure-dirty child with infinite size
//! and always returns 0x0. `ArrangeOverride` (canvas.cpp:43-78) arranges every arrange-dirty
//! child at `(Canvas.Left, Canvas.Top)` with its desired size. A `Canvas.Left`/`Canvas.Top`
//! change invalidates the parent's arrange (Uno `OnLeftChanged`/`OnTopChanged`), handled in the
//! `UIElement` property-changed hook. `ZIndex` ordering and `UpdateLayoutClip` are plan 03-12.
//!
//! T-03-20: a NaN `Canvas.Left`/`Canvas.Top` is treated as 0 so a child can never be arranged at
//! a NaN position.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_CANVAS_LEFT, PROP_CANVAS_TOP, TYPE_CANVAS};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{RectF, SizeF};

use crate::live_tree::children_of;
use crate::panel::{
    PANEL_VTABLE, create_panel_object, drain_panel_class_data, panel_default_value,
    panel_for_each_child,
};
use crate::ui_element::UIElement;

pub(crate) static CANVAS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CANVAS),
    base: Some(&PANEL_VTABLE),
    create: Some(create_canvas),
    // Canvas inherits Panel's `Children` default and class-data release explicitly.
    default_value: Some(panel_default_value),
    drain_class_data: Some(drain_panel_class_data),
    for_each_child: Some(panel_for_each_child),
    measure_override: Some(canvas_measure),
    arrange_override: Some(canvas_arrange),
    ..ClassVTable::EMPTY
};

fn create_canvas(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_panel_object(type_index, &CANVAS_VTABLE)
}

/// `CCanvas::MeasureOverride` (canvas.cpp:20-41): infinite child constraint, desired 0x0.
fn canvas_measure(element: &DependencyObject, _available: SizeF) -> SizeF {
    let child_constraint = SizeF {
        width: f32::INFINITY,
        height: f32::INFINITY,
    };
    for child in children_of(element) {
        if UIElement::requires_measure(&child) {
            UIElement::measure(&child, child_constraint);
        }
    }
    SizeF::default()
}

/// `CCanvas::ArrangeOverride` (canvas.cpp:43-78): each child is arranged at its attached offset
/// with its desired size. Unlike WinUI's `GetIsArrangeDirty` guard, every child is visited, as
/// in Uno's `Canvas.Layout.cs`: a `Canvas.Left`/`Canvas.Top` change only dirties the canvas's
/// arrange, and `UIElement::arrange` itself early-outs a clean child whose slot is unchanged.
fn canvas_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    for child in children_of(element) {
        let desired = UIElement::desired_size(&child);
        let child_rect = RectF {
            x: attached_offset(&child, PROP_CANVAS_LEFT),
            y: attached_offset(&child, PROP_CANVAS_TOP),
            width: desired.width,
            height: desired.height,
        };
        UIElement::arrange(&child, child_rect);
    }
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

/// `CUIElement::GetOffsetX`/`GetOffsetY` (components/elements/UIElement.cpp:426-439) converted
/// to `f32` (D-01); NaN is treated as 0 (T-03-20).
fn attached_offset(child: &DependencyObject, property: u32) -> f32 {
    match child.get_value(PropertyIndex(property)) {
        Value::F64(value) if !value.is_nan() => value as f32,
        _ => 0.0,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Canvas`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct Canvas;

impl Canvas {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &CANVAS_VTABLE
    }

    /// Creates an empty Canvas.
    pub fn create() -> Strong<DependencyObject> {
        create_canvas(TypeIndex(TYPE_CANVAS))
    }
}
