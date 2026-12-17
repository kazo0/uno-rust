//! `Microsoft.UI.Xaml.Controls.Viewbox`: scales its single child to fill the available space
//! (LAYT-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Viewbox.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Viewbox/Viewbox.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Viewbox/Viewbox.Properties.cs
//! Implements: Microsoft.UI.Xaml.Controls.Viewbox
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Viewbox.cs
//!
//! `MeasureOverride` (`Viewbox.cpp:236-267`) measures the child at infinite size, computes the
//! scale with `ComputeScaleFactor` (`Viewbox.cpp:76-162`) from `Stretch` and `StretchDirection`,
//! and returns `scale * childDesired`. `ArrangeOverride` (`Viewbox.cpp:276-315`) recomputes the
//! scale from the final size and pushes it onto the child as a layout transform, then arranges
//! the child at its unscaled desired size.
//!
//! WinUI wraps the child in an internal `Border` carrying a `ScaleTransform`; the port hosts
//! `Child` directly and records the scale as a layout transform on the child's visual
//! (`UIElement::set_layout_transform`), applied by the visual sync. Uno sets the Viewbox's
//! default `HorizontalAlignment`/`VerticalAlignment` to `Center` (`Viewbox.cs:152-155`,
//! `HAS_UNO`), which the default-value hook reproduces to match the oracle.
//!
//! `ComputeScaleFactor`'s `IsCloseReal(contentSize, 0.0f)` guard keeps a zero-size child from
//! producing an infinite scale (T-03-40).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_VIEWBOX_CHILD, PROP_VIEWBOX_STRETCH, PROP_VIEWBOX_STRETCHDIRECTION, TYPE_VIEWBOX,
};
use uno_props::{
    ClassVTable, DependencyObject, PropertyChange, PropertyError, Value,
};
use uno_types::{RectF, SizeF};

use crate::content_control::{
    ContentHostData, content_for_each_child, sync_content_parent, validate_content,
};
use crate::framework_element::{FRAMEWORK_ELEMENT_VTABLE, is_close_real};
use crate::ui_element::UIElement;

/// `Microsoft.UI.Xaml.Media.Stretch` enum values.
const STRETCH_NONE: i64 = 0;
const STRETCH_UNIFORM: i64 = 2;
const STRETCH_UNIFORMTOFILL: i64 = 3;

/// `Microsoft.UI.Xaml.Controls.StretchDirection` enum values.
const DIRECTION_UPONLY: i64 = 0;
const DIRECTION_DOWNONLY: i64 = 1;

/// `Microsoft.UI.Xaml.HorizontalAlignment.Center` / `VerticalAlignment.Center`.
const ALIGNMENT_CENTER: i64 = 1;

pub(crate) static VIEWBOX_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VIEWBOX),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_viewbox),
    validate_set: Some(viewbox_validate_set),
    on_property_changed: Some(viewbox_property_changed),
    default_value: Some(viewbox_default_value),
    for_each_child: Some(viewbox_for_each_child),
    measure_override: Some(viewbox_measure),
    arrange_override: Some(viewbox_arrange),
    ..ClassVTable::EMPTY
};

fn create_viewbox(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &VIEWBOX_VTABLE);
    object.set_class_data(ContentHostData {
        self_weak: object.downgrade(),
    });
    object
}

fn viewbox_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    crate::framework_element::framework_element_validate_set(object, property, value)?;
    validate_content(object, property, PropertyIndex(PROP_VIEWBOX_CHILD), value)
}

fn viewbox_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = VIEWBOX_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    sync_content_parent(object, change, PropertyIndex(PROP_VIEWBOX_CHILD));
}

/// Uno `Viewbox.cs:152-155` (`HAS_UNO`): the Viewbox centers itself in its slot.
fn viewbox_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    if property == PropertyIndex(PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT)
        || property == PropertyIndex(PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT)
    {
        return Some(Value::Enum(ALIGNMENT_CENTER));
    }
    VIEWBOX_VTABLE
        .base
        .and_then(|base| base.default_value)
        .and_then(|hook| hook(object, property))
}

fn viewbox_for_each_child(
    object: &DependencyObject,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    content_for_each_child(object, PropertyIndex(PROP_VIEWBOX_CHILD), f);
}

fn stretch(element: &DependencyObject) -> i64 {
    match element.get_value(PropertyIndex(PROP_VIEWBOX_STRETCH)) {
        Value::Enum(value) => value,
        _ => STRETCH_UNIFORM,
    }
}

fn stretch_direction(element: &DependencyObject) -> i64 {
    match element.get_value(PropertyIndex(PROP_VIEWBOX_STRETCHDIRECTION)) {
        Value::Enum(value) => value,
        _ => 2, // Both
    }
}

/// `CViewbox::ComputeScaleFactor` (`Viewbox.cpp:76-162`), verbatim in `f32` (D-01).
fn compute_scale_factor(
    stretch: i64,
    direction: i64,
    available: SizeF,
    content: SizeF,
) -> SizeF {
    let mut scale_x = 1.0f32;
    let mut scale_y = 1.0f32;

    let is_constrained_width = !available.width.is_infinite();
    let is_constrained_height = !available.height.is_infinite();

    // Don't scale if we shouldn't stretch or the scaleX and scaleY are both infinity.
    if stretch != STRETCH_NONE && (is_constrained_width || is_constrained_height) {
        // Compute the individual scaleX and scaleY scale factors.
        scale_x = if is_close_real(content.width, 0.0) {
            0.0
        } else {
            available.width / content.width
        };
        scale_y = if is_close_real(content.height, 0.0) {
            0.0
        } else {
            available.height / content.height
        };

        // Make the scale factors uniform by setting them both equal to the larger or smaller
        // (depending on infinite lengths and the Stretch value).
        if !is_constrained_width {
            scale_x = scale_y;
        } else if !is_constrained_height {
            scale_y = scale_x;
        } else {
            match stretch {
                STRETCH_UNIFORM => {
                    // Use the smaller factor for both.
                    let factor = scale_x.min(scale_y);
                    scale_x = factor;
                    scale_y = factor;
                }
                STRETCH_UNIFORMTOFILL => {
                    // Use the larger factor for both.
                    let factor = scale_x.max(scale_y);
                    scale_x = factor;
                    scale_y = factor;
                }
                _ => {}
            }
        }

        // Prevent scaling in an undesired direction.
        match direction {
            DIRECTION_UPONLY => {
                scale_x = scale_x.max(1.0);
                scale_y = scale_y.max(1.0);
            }
            DIRECTION_DOWNONLY => {
                scale_x = scale_x.min(1.0);
                scale_y = scale_y.min(1.0);
            }
            _ => {}
        }
    }

    SizeF {
        width: scale_x,
        height: scale_y,
    }
}

/// `CViewbox::MeasureOverride` (`Viewbox.cpp:236-267`).
fn viewbox_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let Some(child) = Viewbox::child(element) else {
        return SizeF::default();
    };
    UIElement::measure(
        &child,
        SizeF {
            width: f32::INFINITY,
            height: f32::INFINITY,
        },
    );
    let child_desired = UIElement::desired_size(&child);
    let scale = compute_scale_factor(
        stretch(element),
        stretch_direction(element),
        available,
        child_desired,
    );
    SizeF {
        width: scale.width * child_desired.width,
        height: scale.height * child_desired.height,
    }
}

/// `CViewbox::ArrangeOverride` (`Viewbox.cpp:276-315`).
fn viewbox_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    let Some(child) = Viewbox::child(element) else {
        return SizeF {
            width: final_size.width,
            height: final_size.height,
        };
    };
    let child_desired = UIElement::desired_size(&child);
    let scale = compute_scale_factor(
        stretch(element),
        stretch_direction(element),
        SizeF {
            width: final_size.width,
            height: final_size.height,
        },
        child_desired,
    );

    // Scale the child by the necessary factor (the ScaleTransform on WinUI's container).
    UIElement::set_layout_transform(
        &child,
        Some([scale.width, 0.0, 0.0, scale.height, 0.0, 0.0]),
    );
    // Position the child to fill the Viewbox at its unscaled desired size.
    UIElement::arrange(
        &child,
        RectF {
            x: 0.0,
            y: 0.0,
            width: child_desired.width,
            height: child_desired.height,
        },
    );

    SizeF {
        width: scale.width * child_desired.width,
        height: scale.height * child_desired.height,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Viewbox`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct Viewbox;

impl Viewbox {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &VIEWBOX_VTABLE
    }

    /// Creates an empty Viewbox.
    pub fn create() -> Strong<DependencyObject> {
        create_viewbox(TypeIndex(TYPE_VIEWBOX))
    }

    /// The Viewbox's single `Child` (`CViewbox::GetChild`).
    pub fn child(viewbox: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match viewbox.get_value(PropertyIndex(PROP_VIEWBOX_CHILD)) {
            Value::Object(child) => Some(child),
            _ => None,
        }
    }

    /// Sets `Child` (`CViewbox::SetChild`); `None` clears it.
    pub fn set_child(
        viewbox: &DependencyObject,
        child: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        let value = match child {
            Some(child) => Value::Object(child.clone()),
            None => Value::Null,
        };
        viewbox.set_value(PropertyIndex(PROP_VIEWBOX_CHILD), value)
    }
}
