//! `Microsoft.UI.Xaml.Controls.StackPanel`: arranges children in a single line, vertically or
//! horizontally, with `Spacing` and its own border/padding (LAYT-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/StackPanel.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/StackPanel/StackPanel.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/StackPanel/StackPanel.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/StackPanel/StackPanel.Properties.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/StackPanel/StackPanel.uno.cs
//! Implements: Microsoft.UI.Xaml.Controls.StackPanel
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_StackPanel.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_StackPanel.Layout.cs
//!
//! `MeasureOverride` (StackPanel.cpp:24-88): each child is measured with infinite space on the
//! stacking axis and the available size minus the combined border/padding on the other axis;
//! the desired size is the sum on the stacking axis plus `Spacing * (visibleChildren - 1)`, the
//! maximum on the cross axis, plus the combined thickness. `ArrangeOverride` (StackPanel.cpp:90-140)
//! starts from `CBorder::HelperGetInnerRect`, gives each child its desired size on the stacking
//! axis (and at least the inner size on the cross axis), and advances by the child's desired
//! size plus spacing after a visible child. A collapsed child measures 0x0 (`UIElement::measure`),
//! so it takes no space and adds no spacing. Virtualization and snap points are Phase 7.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_STACKPANEL_ORIENTATION, PROP_STACKPANEL_SPACING, TYPE_STACKPANEL,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{RectF, SizeF};

use crate::border::{helper_get_combined_thickness, helper_get_inner_rect};
use crate::live_tree::children_of;
use crate::panel::{
    PANEL_VTABLE, create_panel_object, drain_panel_class_data, panel_default_value,
    panel_for_each_child,
};
use crate::ui_element::{UIElement, is_collapsed};

/// `DirectUI::Orientation` enum values (`Microsoft.UI.Xaml.Controls.Orientation`).
const ORIENTATION_VERTICAL: i64 = 0;

pub(crate) static STACK_PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_STACKPANEL),
    base: Some(&PANEL_VTABLE),
    create: Some(create_stack_panel),
    // StackPanel inherits Panel's `Children` default, class-data release and child walk.
    default_value: Some(panel_default_value),
    drain_class_data: Some(drain_panel_class_data),
    for_each_child: Some(panel_for_each_child),
    measure_override: Some(stack_panel_measure),
    arrange_override: Some(stack_panel_arrange),
    ..ClassVTable::EMPTY
};

fn create_stack_panel(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_panel_object(type_index, &STACK_PANEL_VTABLE)
}

fn orientation(element: &DependencyObject) -> i64 {
    match element.get_value(PropertyIndex(PROP_STACKPANEL_ORIENTATION)) {
        Value::Enum(value) => value,
        _ => ORIENTATION_VERTICAL,
    }
}

fn spacing(element: &DependencyObject) -> f32 {
    match element.get_value(PropertyIndex(PROP_STACKPANEL_SPACING)) {
        Value::F64(value) => value as f32,
        _ => 0.0,
    }
}

/// `CUIElement::IsVisible` (components/elements/UIElement.cpp:1657): Visibility == Visible.
fn is_visible(element: &DependencyObject) -> bool {
    !is_collapsed(element)
}

/// `CStackPanel::MeasureOverride` (StackPanel.cpp:24-88).
fn stack_panel_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let vertical = orientation(element) == ORIENTATION_VERTICAL;
    let combined = helper_get_combined_thickness(element);
    let child_constraint = if vertical {
        SizeF {
            width: available.width - combined.width,
            height: f32::INFINITY,
        }
    } else {
        SizeF {
            width: f32::INFINITY,
            height: available.height - combined.height,
        }
    };

    let mut stack = SizeF::default();
    let mut visible_children: u32 = 0;
    for child in children_of(element) {
        UIElement::measure(&child, child_constraint);
        let desired = UIElement::desired_size(&child);
        if vertical {
            stack.width = stack.width.max(desired.width);
            stack.height += desired.height;
        } else {
            stack.width += desired.width;
            stack.height = stack.height.max(desired.height);
        }
        if is_visible(&child) {
            visible_children += 1;
        }
    }

    stack.width += combined.width;
    stack.height += combined.height;
    if visible_children > 1 {
        let combined_spacing = spacing(element) * (visible_children - 1) as f32;
        if vertical {
            stack.height += combined_spacing;
        } else {
            stack.width += combined_spacing;
        }
    }
    stack
}

/// `CStackPanel::ArrangeOverride` (StackPanel.cpp:90-140).
fn stack_panel_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    let vertical = orientation(element) == ORIENTATION_VERTICAL;
    let spacing = spacing(element);
    let mut arrange_rect = helper_get_inner_rect(
        element,
        SizeF {
            width: final_size.width,
            height: final_size.height,
        },
    );

    for child in children_of(element) {
        let desired = UIElement::desired_size(&child);
        if vertical {
            arrange_rect.height = desired.height;
            arrange_rect.width = arrange_rect.width.max(desired.width);
        } else {
            arrange_rect.width = desired.width;
            arrange_rect.height = arrange_rect.height.max(desired.height);
        }
        UIElement::arrange(&child, arrange_rect);
        if is_visible(&child) {
            if vertical {
                arrange_rect.y += arrange_rect.height + spacing;
            } else {
                arrange_rect.x += arrange_rect.width + spacing;
            }
        }
    }

    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.StackPanel`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct StackPanel;

impl StackPanel {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &STACK_PANEL_VTABLE
    }

    /// Creates an empty StackPanel.
    pub fn create() -> Strong<DependencyObject> {
        create_stack_panel(TypeIndex(TYPE_STACKPANEL))
    }
}
