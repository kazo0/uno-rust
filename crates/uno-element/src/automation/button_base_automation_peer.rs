//! `Microsoft.UI.Xaml.Automation.Peers.ButtonBaseAutomationPeer`: the base of the button peers
//! (A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ButtonBaseAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/ButtonBaseAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ButtonBaseAutomationPeer
//!
//! WinUI overrides only `GetNameCore` (:56-80): the `FrameworkElementAutomationPeer` name, or,
//! when that is empty, the owner's `Content` unboxed as a string. The class is abstract: the
//! button peers (`RepeatButtonAutomationPeer` in 07-16, `ButtonAutomationPeer` and the toggle
//! peers in Phase 8) derive from [`ButtonBaseAutomationPeer::class_vtable`] and create their
//! peers with `FrameworkElementAutomationPeer::create_with_vtable`. `ButtonBase` itself creates
//! no peer. Uno's extra `GetChildrenCore` (an open `Button.Flyout`'s presenter as a child) is not
//! ported: `Button.Flyout` arrives with the Phase 8 Button.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_CONTENTCONTROL_CONTENT, TYPE_BUTTONBASEAUTOMATIONPEER};
use uno_props::{ClassVTable, DependencyObject, Value};

use super::automation_peer::{AutomationPeerOverrides, AutomationResult};
use super::framework_element_automation_peer::{
    FRAMEWORK_ELEMENT_AUTOMATION_PEER_VTABLE, FrameworkElementAutomationPeer,
};

static BUTTON_BASE_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_name_core: Some(ButtonBaseAutomationPeer::get_name_core),
    ..AutomationPeerOverrides::NONE
};

pub(crate) static BUTTON_BASE_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BUTTONBASEAUTOMATIONPEER),
    base: Some(&FRAMEWORK_ELEMENT_AUTOMATION_PEER_VTABLE),
    overrides: Some(&BUTTON_BASE_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// Entry points for `ButtonBaseAutomationPeer`.
pub struct ButtonBaseAutomationPeer;

impl ButtonBaseAutomationPeer {
    /// The class vtable, the base of the button peer classes.
    pub const fn class_vtable() -> &'static ClassVTable {
        &BUTTON_BASE_AUTOMATION_PEER_VTABLE
    }

    /// `GetNameCore` (ButtonBaseAutomationPeer_Partial.cpp:56-80).
    pub fn get_name_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
        let name = FrameworkElementAutomationPeer::get_name_core(peer)?;
        if !name.is_empty() {
            return Ok(name);
        }
        let owner = FrameworkElementAutomationPeer::owner(peer)?;
        Ok(
            match owner.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT)) {
                Value::Str(text) => text.to_string(),
                _ => String::new(),
            },
        )
    }
}
