//! `Microsoft.UI.Xaml.Automation.Peers.CheckBoxAutomationPeer`: the peer
//! `CheckBox.OnCreateAutomationPeer` returns (CTRL-04, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/CheckBoxAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/CheckBoxAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.CheckBoxAutomationPeer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleCheckBox.cs
//!
//! Derives from `ToggleButtonAutomationPeer` (the Toggle pattern and `ToggleState`) and overrides
//! `GetClassNameCore` (`"CheckBox"`, :59-67) and `GetAutomationControlTypeCore` (`CheckBox`,
//! :69-73). The peer holds its owner weakly; it is not registered for activation by name.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_CHECKBOXAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use super::toggle_button_automation_peer::TOGGLE_BUTTON_AUTOMATION_PEER_VTABLE;
use crate::automation::{AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer};

/// `AutomationControlType.CheckBox`.
const CONTROL_TYPE_CHECK_BOX: i64 = 2;

static CHECK_BOX_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    ..AutomationPeerOverrides::NONE
};

static CHECK_BOX_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CHECKBOXAUTOMATIONPEER),
    base: Some(&TOGGLE_BUTTON_AUTOMATION_PEER_VTABLE),
    overrides: Some(&CHECK_BOX_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetClassNameCore` (CheckBoxAutomationPeer_Partial.cpp:59-67).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("CheckBox".to_owned())
}

/// `GetAutomationControlTypeCore` (CheckBoxAutomationPeer_Partial.cpp:69-73).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_CHECK_BOX)
}

/// `CheckBox::OnCreateAutomationPeer` (CheckBox_Partial.cpp:103-123).
pub(super) fn on_create_automation_peer(check_box: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(check_box, &CHECK_BOX_AUTOMATION_PEER_VTABLE))
}
