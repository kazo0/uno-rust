//! `Microsoft.UI.Xaml.Controls.Border`: a single-child element with a border thickness and
//! padding (LAYT-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Border.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/Border.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Border/Border.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Border/Border.Layout.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Border/Border.Helpers.cs
//! Implements: Microsoft.UI.Xaml.Controls.Border
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Border.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/BorderTests/Given_Border.cs
//!
//! Layout is `CBorder::MeasureOverride`/`ArrangeOverride` (Border.cpp:206-330) plus
//! `HelperCollapseThickness`, `HelperDeflateRect`, `HelperGetInnerRect`,
//! `HelperGetCombinedThickness` and `GetLayoutRoundedThickness`. The border thickness is
//! layout-rounded per side when `UseLayoutRounding` is set; padding is never rounded (WinUI's
//! comment: padding is not drawn by the border). The helpers are shared with `StackPanel`,
//! which has the same border/padding properties (`CFrameworkElement::GetBorderThickness`/
//! `GetPadding` virtuals). Background and border drawing are plan 03-12.
//!
//! `Child` is a single logical child: the `validate_set` hook refuses an already-parented or
//! cyclic child (`AddLogicalChild`), and the `on_property_changed` hook maintains the parent
//! link and live tree (`sync_content_parent`), as for `ContentControl.Content`.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_BORDER_BORDERTHICKNESS, PROP_BORDER_CHILD, PROP_BORDER_PADDING, PROP_STACKPANEL_BORDERTHICKNESS,
    PROP_STACKPANEL_PADDING, TYPE_BORDER, TYPE_STACKPANEL,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, StructValue, Value};
use uno_types::{RectF, SizeF};

use crate::content_control::{
    ContentHostData, content_for_each_child, sync_content_parent, validate_content,
};
use crate::framework_element::FRAMEWORK_ELEMENT_VTABLE;
use crate::ui_element::{UIElement, is_ui_element, use_layout_rounding};

pub(crate) static BORDER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BORDER),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_border),
    validate_set: Some(border_validate_set),
    on_property_changed: Some(border_property_changed),
    for_each_child: Some(border_for_each_child),
    measure_override: Some(border_measure),
    arrange_override: Some(border_arrange),
    ..ClassVTable::EMPTY
};

fn create_border(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &BORDER_VTABLE);
    object.set_class_data(ContentHostData {
        self_weak: object.downgrade(),
    });
    object
}

fn border_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    validate_content(object, property, PropertyIndex(PROP_BORDER_CHILD), value)
}

fn border_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = BORDER_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    sync_content_parent(object, change, PropertyIndex(PROP_BORDER_CHILD));
}

fn border_for_each_child(
    object: &DependencyObject,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    content_for_each_child(object, PropertyIndex(PROP_BORDER_CHILD), f);
}

fn border_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let combined = helper_get_combined_thickness(element);
    match Border::child(element) {
        Some(child) => {
            let child_available = SizeF {
                width: (available.width - combined.width).max(0.0),
                height: (available.height - combined.height).max(0.0),
            };
            UIElement::measure(&child, child_available);
            let desired = UIElement::desired_size(&child);
            SizeF {
                width: desired.width + combined.width,
                height: desired.height + combined.height,
            }
        }
        None => combined,
    }
}

fn border_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    if let Some(child) = Border::child(element) {
        let inner = helper_get_inner_rect(
            element,
            SizeF {
                width: final_size.width,
                height: final_size.height,
            },
        );
        UIElement::arrange(&child, inner);
    }
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

/// Reads a `Thickness` dependency property as `(left, top, right, bottom)` in `f32` (D-01).
fn thickness(element: &DependencyObject, property: u32) -> (f32, f32, f32, f32) {
    match element.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::Thickness(t)) => {
            (t.left as f32, t.top as f32, t.right as f32, t.bottom as f32)
        }
        _ => (0.0, 0.0, 0.0, 0.0),
    }
}

/// `CFrameworkElement::GetBorderThickness`: `Border` and `StackPanel` carry their own
/// `BorderThickness` property.
pub(crate) fn element_border_thickness(element: &DependencyObject) -> (f32, f32, f32, f32) {
    let type_index = element.type_index();
    if is_assignable_from(TypeIndex(TYPE_BORDER), type_index) {
        thickness(element, PROP_BORDER_BORDERTHICKNESS)
    } else if is_assignable_from(TypeIndex(TYPE_STACKPANEL), type_index) {
        thickness(element, PROP_STACKPANEL_BORDERTHICKNESS)
    } else {
        (0.0, 0.0, 0.0, 0.0)
    }
}

/// `CFrameworkElement::GetPadding`: `Border` and `StackPanel` carry their own `Padding`.
pub(crate) fn element_padding(element: &DependencyObject) -> (f32, f32, f32, f32) {
    let type_index = element.type_index();
    if is_assignable_from(TypeIndex(TYPE_BORDER), type_index) {
        thickness(element, PROP_BORDER_PADDING)
    } else if is_assignable_from(TypeIndex(TYPE_STACKPANEL), type_index) {
        thickness(element, PROP_STACKPANEL_PADDING)
    } else {
        (0.0, 0.0, 0.0, 0.0)
    }
}

/// `CBorder::GetLayoutRoundedThickness` (Border.cpp:376-397): each side layout-rounded at the
/// element's plateau scale.
fn layout_rounded_thickness(
    element: &DependencyObject,
    (left, top, right, bottom): (f32, f32, f32, f32),
) -> (f32, f32, f32, f32) {
    (
        UIElement::layout_round(element, left),
        UIElement::layout_round(element, top),
        UIElement::layout_round(element, right),
        UIElement::layout_round(element, bottom),
    )
}

/// `CBorder::HelperCollapseThickness` (Border.cpp:294-303).
fn collapse_thickness((left, top, right, bottom): (f32, f32, f32, f32)) -> SizeF {
    SizeF {
        width: left + right,
        height: top + bottom,
    }
}

/// `CBorder::HelperDeflateRect` (Border.cpp:314-326): deflates by the thickness, clamping each
/// dimension at 0.
fn deflate_rect(rect: RectF, (left, top, right, bottom): (f32, f32, f32, f32)) -> RectF {
    RectF {
        x: rect.x + left,
        y: rect.y + top,
        width: (rect.width - (left + right)).max(0.0),
        height: (rect.height - (top + bottom)).max(0.0),
    }
}

/// `CBorder::HelperGetCombinedThickness` (Border.cpp:344-373): border (layout-rounded when
/// `UseLayoutRounding`) plus unrounded padding.
pub(crate) fn helper_get_combined_thickness(element: &DependencyObject) -> SizeF {
    let mut border_thickness = element_border_thickness(element);
    if use_layout_rounding(element) {
        border_thickness = layout_rounded_thickness(element, border_thickness);
    }
    let border = collapse_thickness(border_thickness);
    let padding = collapse_thickness(element_padding(element));
    SizeF {
        width: border.width + padding.width,
        height: border.height + padding.height,
    }
}

/// `CBorder::HelperGetInnerRect` (Border.cpp:328-341): the outer size is layout-rounded when
/// `UseLayoutRounding`, deflated by the rounded border thickness and then by the padding.
pub(crate) fn helper_get_inner_rect(element: &DependencyObject, outer_size: SizeF) -> RectF {
    let mut outer = RectF {
        x: 0.0,
        y: 0.0,
        width: outer_size.width,
        height: outer_size.height,
    };
    let mut border_thickness = element_border_thickness(element);
    if use_layout_rounding(element) {
        outer.width = UIElement::layout_round(element, outer.width);
        outer.height = UIElement::layout_round(element, outer.height);
        border_thickness = layout_rounded_thickness(element, border_thickness);
    }
    let inner = deflate_rect(outer, border_thickness);
    deflate_rect(inner, element_padding(element))
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Border`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct Border;

impl Border {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &BORDER_VTABLE
    }

    /// Creates an empty Border.
    pub fn create() -> Strong<DependencyObject> {
        create_border(TypeIndex(TYPE_BORDER))
    }

    /// The current `Child` when it is a `UIElement` (the property's declared type).
    pub fn child(border: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match border.get_value(PropertyIndex(PROP_BORDER_CHILD)) {
            Value::Object(child) if is_ui_element(&child) => Some(child),
            _ => None,
        }
    }

    /// Sets `Child` (`SetValue(ChildProperty, value)`).
    ///
    /// Setting the same child again removes and re-adds it in WinUI (`CBorder::SetChild`), which
    /// re-measures and re-arranges the child (`When_Child_Set_Same_Reference`); the store treats
    /// an equal value as no change, so the re-add invalidation is explicit here.
    pub fn set_child(
        border: &DependencyObject,
        child: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        let value = match child {
            Some(child) => Value::Object(child.clone()),
            None => Value::Null,
        };
        if let (Some(current), Some(new)) = (Border::child(border), child)
            && current.ptr_eq(new)
        {
            UIElement::invalidate_measure(new);
            UIElement::invalidate_measure(border);
            return Ok(());
        }
        border.set_value(PropertyIndex(PROP_BORDER_CHILD), value)
    }
}
