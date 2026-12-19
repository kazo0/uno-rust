//! `Microsoft.UI.Xaml.Controls.Primitives.Selector`: the minimal class vtable that makes
//! `Selector` a subclassable base (ABI-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Selector_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/Selector.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.Selector
//!
//! `Selector` is abstract in the API model, so it is never activated itself; a host subclass
//! (and the Phase 7 ListView/ComboBox ports) chains to this vtable and is created as an
//! `ItemsControl`. Selection (`SelectedIndex`, `SelectedItem`, `SelectionChanged`) is the
//! Phase 7 Selector port.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_SELECTOR;
use uno_props::{ClassVTable, DependencyObject};

use crate::items_control::{ITEMS_CONTROL_VTABLE, ItemsControl};

pub(crate) static SELECTOR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SELECTOR),
    base: Some(&ITEMS_CONTROL_VTABLE),
    create: Some(create_selector),
    // Read directly (not chained): name the ItemsControl hooks this class inherits.
    for_each_child: ITEMS_CONTROL_VTABLE.for_each_child,
    drain_class_data: ITEMS_CONTROL_VTABLE.drain_class_data,
    ..ClassVTable::EMPTY
};

fn create_selector(type_index: TypeIndex) -> Strong<DependencyObject> {
    ItemsControl::create_derived(type_index, &SELECTOR_VTABLE)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.Selector`.
pub struct Selector;

impl Selector {
    /// The class vtable, for base chaining by subclasses.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SELECTOR_VTABLE
    }
}
