//! `Microsoft.UI.Xaml.Controls.IconElement`: the base class for icon elements (CTRL-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/icon.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/icon.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/IconElement.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/IconElement.Properties.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/IconElement.Uno.cs
//! Implements: Microsoft.UI.Xaml.Controls.IconElement
//!
//! `CIconElement::MeasureOverride` (icon.cpp:96-122) measures its single internal child with the
//! available size and returns the child's desired size; `ArrangeOverride` (icon.cpp:130-146)
//! arranges the child over the final rect. WinUI wraps the child in an internal `Grid` with a
//! transparent background (`AddChildElement`, icon.cpp:148-173); the port hosts the child
//! directly with the same single-child behaviour. `UpdateLinkedChildProperty`
//! (icon.cpp:215-250) copies an icon property onto the child.
//!
//! `Foreground` is an inherited brush (IconElement.Properties.cs:26-37). Its inherited default is
//! the theme's `DefaultTextForegroundThemeBrush` (`GetDefaultInheritedPropertyValue`,
//! xcpcore.cpp:1490-1499), the same default `TextBlock.Foreground` uses; the foreground family
//! mapping (`InheritedProperties.cpp:580-589`) lets an icon's child TextBlock and the icon's
//! parent Control share one foreground value.
//!
//! Icon elements carry no automation peer: WinUI's `CIconElement` and its subclasses do not
//! override `OnCreateAutomationPeer`, so `on_create_automation_peer` stays `None` and
//! `FrameworkElementAutomationPeer::create_peer_for_element` returns `None` for every icon type.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_ICONELEMENT_FOREGROUND, PROP_UIELEMENT_RENDERTRANSFORM, TYPE_ICONELEMENT,
};
use uno_props::{ClassVTable, DependencyObject, Theme, Value};
use uno_types::{RectF, SizeF};

use crate::event_manager::request_raise_loaded_on_next_tick;
use crate::framework_element::{FRAMEWORK_ELEMENT_VTABLE, default_text_foreground};
use crate::live_tree;
use crate::ui_element::UIElement;

pub(crate) static ICON_ELEMENT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ICONELEMENT),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_icon_element),
    default_value: Some(icon_element_default_value),
    drain_class_data: Some(icon_element_drain_class_data),
    for_each_child: Some(icon_element_for_each_child),
    measure_override: Some(icon_element_measure),
    arrange_override: Some(icon_element_arrange),
    ..ClassVTable::EMPTY
};

/// Per-icon state: the single internal child element (WinUI's Grid child) and the `UriSource`
/// of a `BitmapIcon` (`Windows.Foundation.Uri` has no `Value` variant, as on `BitmapImage`).
#[derive(Default)]
struct IconElementData {
    child: Option<Strong<DependencyObject>>,
    uri_source: Option<uno_types::Uri>,
}

fn create_icon_element(type_index: TypeIndex) -> Strong<DependencyObject> {
    let icon = DependencyObject::with_type(type_index, &ICON_ELEMENT_VTABLE);
    init_icon_element_data(&icon);
    icon
}

/// Initializes the icon's class data; every icon subclass's `create` calls it.
pub(crate) fn init_icon_element_data(icon: &DependencyObject) {
    icon.set_class_data(IconElementData::default());
}

fn icon_element_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    if property == PropertyIndex(PROP_ICONELEMENT_FOREGROUND) {
        return default_text_foreground(object);
    }
    None
}

pub(crate) fn icon_element_drain_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    if let Some(Some(child)) = object.class_data_mut::<IconElementData, _>(|data| data.child.take())
    {
        out.push(child);
    }
}

pub(crate) fn icon_element_for_each_child(
    object: &DependencyObject,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    if let Some(child) = icon_element_child(object) {
        f(&child);
    }
}

/// `CIconElement::MeasureOverride` (icon.cpp:96-122): the child is measured with the available
/// size and its desired size is the icon's.
fn icon_element_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    match icon_element_child(element) {
        Some(child) => {
            UIElement::measure(&child, available);
            UIElement::desired_size(&child)
        }
        None => SizeF::default(),
    }
}

/// `CIconElement::ArrangeOverride` (icon.cpp:130-146): the child is arranged over the final rect.
fn icon_element_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    if let Some(child) = icon_element_child(element) {
        UIElement::arrange(
            &child,
            RectF {
                x: 0.0,
                y: 0.0,
                width: final_size.width,
                height: final_size.height,
            },
        );
    }
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

/// The icon's single internal child (`CIconElement::GetChildElementNoRef`, icon.cpp:188-202).
pub(crate) fn icon_element_child(icon: &DependencyObject) -> Option<Strong<DependencyObject>> {
    icon.class_data::<IconElementData, _>(|data| data.child.clone())
        .flatten()
}

/// `CIconElement::AddChildElement` (icon.cpp:148-173): installs the icon's single child, parents
/// it to the icon and enters it into the live tree when the icon is live.
pub(crate) fn set_child_element(icon: &DependencyObject, child: Strong<DependencyObject>) {
    let Some(host) = Weak::from_ref(icon).upgrade() else {
        return;
    };
    let old = icon
        .class_data_mut::<IconElementData, _>(|data| data.child.replace(child.clone()))
        .flatten();
    if let Some(old) = old {
        if live_tree::is_live(&old) {
            live_tree::leave(&old);
        }
        if old.parent().is_some_and(|parent| parent.ptr_eq(&host)) {
            old.set_parent(None);
        }
    }
    child.set_parent(Some(&host));
    if live_tree::is_live(&host) {
        live_tree::enter(&child);
        let _ = request_raise_loaded_on_next_tick();
    }
    UIElement::invalidate_measure(icon);
}

/// `CIconElement::RemoveChildElement` (icon.cpp:175-186): removes and detaches the child.
#[allow(dead_code)] // used by IconSourceElement (plan 07-21 Task 3)
pub(crate) fn remove_child_element(icon: &DependencyObject) {
    let Some(host) = Weak::from_ref(icon).upgrade() else {
        return;
    };
    let old = icon
        .class_data_mut::<IconElementData, _>(|data| data.child.take())
        .flatten();
    if let Some(old) = old {
        if live_tree::is_live(&old) {
            live_tree::leave(&old);
        }
        if old.parent().is_some_and(|parent| parent.ptr_eq(&host)) {
            old.set_parent(None);
        }
        UIElement::invalidate_measure(icon);
    }
}

/// `CIconElement::UpdateLinkedChildProperty` (icon.cpp:215-250): copies the icon's value of
/// `parent_property` onto its internal child's `child_property`.
pub(crate) fn update_linked_child_property(
    icon: &DependencyObject,
    parent_property: u32,
    child_property: u32,
) {
    if let Some(child) = icon_element_child(icon) {
        let value = icon.get_value(PropertyIndex(parent_property));
        let _ = child.set_value(PropertyIndex(child_property), value);
    }
}

/// The icon's stored `UriSource` (a `BitmapIcon`), `None` when unset.
pub(crate) fn icon_uri_source(icon: &DependencyObject) -> Option<uno_types::Uri> {
    icon.class_data::<IconElementData, _>(|data| data.uri_source.clone())
        .flatten()
}

/// Sets the icon's `UriSource`; returns whether it changed.
pub(crate) fn set_icon_uri_source(icon: &DependencyObject, uri: Option<uno_types::Uri>) -> bool {
    icon.class_data_mut::<IconElementData, _>(|data| {
        let changed = data.uri_source != uri;
        data.uri_source = uri;
        changed
    })
    .unwrap_or(false)
}

/// `CUIElement::IsRightToLeft` (uielement.cpp): the element's effective `FlowDirection` is
/// `RightToLeft` (1).
pub(crate) fn is_right_to_left(element: &DependencyObject) -> bool {
    matches!(
        element.get_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_FLOWDIRECTION)),
        Value::Enum(1)
    )
}

/// The effective theme used to resolve a theme resource default on `element`.
pub(crate) fn resolution_theme(element: &DependencyObject) -> Theme {
    match uno_props::theming::effective_theme(element) {
        Theme::None => uno_styling::framework_theming::effective_base_theme(),
        theme => theme,
    }
}

/// The `ScaleTransform` currently set as `element`'s `RenderTransform`, if any.
pub(crate) fn render_scale_transform(
    element: &DependencyObject,
) -> Option<Strong<DependencyObject>> {
    match element.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM)) {
        Value::Object(transform)
            if transform.type_index() == TypeIndex(uno_meta::tables::TYPE_SCALETRANSFORM) =>
        {
            Some(transform)
        }
        _ => None,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.IconElement`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct IconElement;

impl IconElement {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ICON_ELEMENT_VTABLE
    }

    /// The icon's single internal child element (`GetChildElementNoRef`).
    pub fn child(icon: &DependencyObject) -> Option<Strong<DependencyObject>> {
        icon_element_child(icon)
    }

    /// `IconElement.Foreground` as a brush object, or `None` when unset.
    pub fn foreground(icon: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND)) {
            Value::Object(brush) => Some(brush),
            _ => None,
        }
    }
}
