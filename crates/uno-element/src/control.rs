//! `Microsoft.UI.Xaml.Controls.Control`: the base of templated controls (TREE-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Control.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Control_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Control/Control.cs
//! Implements: Microsoft.UI.Xaml.Controls.Control
//!
//! Phase 2 lands the object-model slice: the class vtable chained to FrameworkElement. The
//! API model marks `Control` abstract (XamlOM reads WinUI's protected constructor), so
//! `activate` refuses the static type; derived controls such as `ContentControl` and
//! `UserControl` chain to this vtable. Template application and measure/arrange are Phase 4
//! and Phase 3.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_CONTROL;
use uno_props::{ClassVTable, DependencyObject};

use crate::framework_element::FRAMEWORK_ELEMENT_VTABLE;

pub(crate) static CONTROL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CONTROL),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_control),
    validate_set: None,
    on_property_changed: None,
    default_value: None,
    drain_class_data: None,
    for_each_child: None,
};

fn create_control(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &CONTROL_VTABLE)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Control`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct Control;

impl Control {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &CONTROL_VTABLE
    }
}
