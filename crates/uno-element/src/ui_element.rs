//! `Microsoft.UI.Xaml.UIElement`: the base class of every element (TREE-01 structure).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp
//!   winui@14364e6c src/dxaml/xcp/components/elements/UIElement.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/UIElement_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/UIElement.cs
//! Implements: Microsoft.UI.Xaml.UIElement
//!
//! Phase 2 lands the object-model slice: the class vtable in the
//! DependencyObject -> UIElement -> FrameworkElement chain and the type check other element
//! classes use. Enter/leave, Loaded and routed events are plan 02-13; layout and rendering are
//! Phase 3 (those members are reported as not present by the port tracker).

use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::TYPE_UIELEMENT;
use uno_props::{ClassVTable, DependencyObject};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

pub(crate) static UI_ELEMENT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_UIELEMENT),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: None,
    on_property_changed: None,
    default_value: None,
    drain_class_data: None,
};

/// Entry points for `Microsoft.UI.Xaml.UIElement`; instances are `Strong<DependencyObject>`
/// like every other object.
pub struct UIElement;

impl UIElement {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &UI_ELEMENT_VTABLE
    }
}

/// Whether `object` is a `UIElement` or a subclass (WinUI `OfTypeByIndex<KnownTypeIndex::UIElement>`).
pub(crate) fn is_ui_element(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_UIELEMENT), object.type_index())
}
