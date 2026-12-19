//! Automation family vtables (Phase 7 plans 07-01, 07-15): automation peers, the peer base
//! types and `AutomationProperties` (A11Y-01).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so later Phase 7
//! plans register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared
//! file. Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent)
//! are never registered here.

pub(crate) mod access_key_string_builder;
pub mod automation_event_sink;
pub mod automation_peer;
pub mod automation_properties;
pub mod button_base_automation_peer;
pub mod framework_element_automation_peer;
pub mod uia_pattern_provider;

pub use automation_peer::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult, PeerList,
};
pub use button_base_automation_peer::ButtonBaseAutomationPeer;
pub use framework_element_automation_peer::{FrameworkElementAutomationPeer, window_root_children};

use uno_props::ClassVTable;

static VTABLES: [&ClassVTable; 3] = [
    AutomationPeer::class_vtable(),
    ButtonBaseAutomationPeer::class_vtable(),
    FrameworkElementAutomationPeer::class_vtable(),
];

/// Every class vtable owned by the automation family, sorted by `TypeIndex` for binary search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    &VTABLES
}
