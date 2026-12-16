//! `Microsoft.UI.Xaml.FrameworkElement`: the layout and naming base of elements (TREE-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp
//!   winui@14364e6c src/dxaml/xcp/components/elements/FrameworkElement.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FrameworkElement_Partial.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/FrameworkElement.cs
//! Implements: Microsoft.UI.Xaml.FrameworkElement
//!
//! Phase 2 lands the object-model slice: the class vtable in the
//! UIElement -> FrameworkElement -> Panel/Control chain and the `Loaded`/`Unloaded` events.
//! Their timing (Loaded on the next tick in request order, Unloaded queued parent first by
//! `LeaveImpl`, framework.cpp:2433-2443) lives in `event_manager` and `live_tree`.
//! Measure/arrange and template application are Phase 3 and Phase 4.

use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{
    EVENT_FRAMEWORKELEMENT_LOADED, EVENT_FRAMEWORKELEMENT_UNLOADED, TYPE_FRAMEWORKELEMENT,
};
use uno_props::ClassVTable;

use crate::routed_event::EventIndex;
use crate::ui_element::UI_ELEMENT_VTABLE;

pub(crate) static FRAMEWORK_ELEMENT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(&UI_ELEMENT_VTABLE),
    create: None,
    on_property_changed: None,
    default_value: None,
    drain_class_data: None,
    for_each_child: None,
};

/// Entry points for `Microsoft.UI.Xaml.FrameworkElement`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct FrameworkElement;

impl FrameworkElement {
    /// The class vtable, for base chaining.
    pub const fn class_vtable() -> &'static ClassVTable {
        &FRAMEWORK_ELEMENT_VTABLE
    }

    /// `FrameworkElement.Loaded`: raised on the next tick after the element enters a live tree.
    pub const LOADED: EventIndex = EventIndex(EVENT_FRAMEWORKELEMENT_LOADED);

    /// `FrameworkElement.Unloaded`: captured when the element leaves the live tree and raised
    /// on the next tick, parent before children.
    pub const UNLOADED: EventIndex = EventIndex(EVENT_FRAMEWORKELEMENT_UNLOADED);
}
