//! `Microsoft.UI.Xaml.Controls.IconSourceElement`: an icon that hosts the element an
//! `IconSource` creates (CTRL-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/icon.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/IconSourceElement.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/IconSourceElement.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/IconSourceElement.Properties.cs
//! Implements: Microsoft.UI.Xaml.Controls.IconSourceElement
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Icons/Given_IconSourceElement.cs
//!
//! `CIconSourceElement::ApplyTemplate` (icon.cpp:1462-1471) swaps the child in when there is
//! none and `IconSource` is set; `OnPropertyChanged` (:1546-1560) swaps on every `IconSource`
//! change. `SwapIconElements` (:1473-1544) creates the icon element for the source and binds
//! the source's properties to it, binding `Foreground` only when the source sets one locally
//! (so a default source foreground lets the icon inherit from its parent). The port creates
//! the element through `IconSource::create_icon_element`, which registers it in the source's
//! live-link list and copies a non-null foreground; every later source property change then
//! reaches the hosted element through that link.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{PROP_ICONSOURCEELEMENT_ICONSOURCE, TYPE_ICONSOURCE, TYPE_ICONSOURCEELEMENT};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};

use crate::icons::icon_element::{
    ICON_ELEMENT_VTABLE, icon_element_child, icon_element_drain_class_data,
    icon_element_for_each_child, init_icon_element_data, remove_child_element, set_child_element,
};
use crate::icons::icon_source::IconSource;

pub(crate) static ICON_SOURCE_ELEMENT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ICONSOURCEELEMENT),
    base: Some(&ICON_ELEMENT_VTABLE),
    create: Some(create_icon_source_element),
    drain_class_data: Some(icon_element_drain_class_data),
    for_each_child: Some(icon_element_for_each_child),
    on_property_changed: Some(icon_source_element_property_changed),
    on_apply_template: Some(icon_source_element_apply_template),
    ..ClassVTable::EMPTY
};

fn create_icon_source_element(type_index: TypeIndex) -> Strong<DependencyObject> {
    let icon = DependencyObject::with_type(type_index, &ICON_SOURCE_ELEMENT_VTABLE);
    init_icon_element_data(&icon);
    icon
}

fn icon_source_of(icon: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match icon.get_value(PropertyIndex(PROP_ICONSOURCEELEMENT_ICONSOURCE)) {
        Value::Object(source)
            if is_assignable_from(TypeIndex(TYPE_ICONSOURCE), source.type_index()) =>
        {
            Some(source)
        }
        _ => None,
    }
}

/// `CIconSourceElement::ApplyTemplate` (icon.cpp:1462-1471).
fn icon_source_element_apply_template(icon: &Strong<DependencyObject>) {
    if icon_element_child(icon).is_none() && icon_source_of(icon).is_some() {
        swap_icon_elements(icon);
    }
}

/// `CIconSourceElement::SwapIconElements` (icon.cpp:1473-1544): replace the child with the
/// element the current `IconSource` creates.
fn swap_icon_elements(icon: &DependencyObject) {
    remove_child_element(icon);
    let Some(source) = icon_source_of(icon) else {
        return;
    };
    if let Some(element) = IconSource::create_icon_element(&source) {
        set_child_element(icon, element);
    }
}

fn icon_source_element_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = ICON_SOURCE_ELEMENT_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    if change.property.0 == PROP_ICONSOURCEELEMENT_ICONSOURCE {
        swap_icon_elements(object);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.IconSourceElement`.
pub struct IconSourceElement;

impl IconSourceElement {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ICON_SOURCE_ELEMENT_VTABLE
    }

    /// Creates an empty `IconSourceElement`.
    pub fn create() -> Strong<DependencyObject> {
        create_icon_source_element(TypeIndex(TYPE_ICONSOURCEELEMENT))
    }

    /// Sets `IconSourceElement.IconSource` (`None` clears it).
    pub fn set_icon_source(
        element: &DependencyObject,
        source: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        let value = match source {
            Some(source) => Value::Object(source.clone()),
            None => Value::Null,
        };
        element.set_value(PropertyIndex(PROP_ICONSOURCEELEMENT_ICONSOURCE), value)
    }
}
