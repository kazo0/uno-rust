//! `Microsoft.UI.Xaml.Automation.Peers.ThumbAutomationPeer`: the peer `Thumb.OnCreateAutomationPeer`
//! returns (CTRL-04, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ThumbAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/ThumbAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ThumbAutomationPeer
//!
//! `GetClassNameCore` is `"Thumb"` (:59-67) and `GetAutomationControlTypeCore` is
//! `AutomationControlType.Thumb` (:69-73); no pattern. The constructor needs an owner
//! (`CreateInstanceWithOwner`), so the type is not registered for activation by name (07-10
//! rule).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_THUMBAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::{AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer};

/// `AutomationControlType.Thumb`.
const CONTROL_TYPE_THUMB: i64 = 27;

static THUMB_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    ..AutomationPeerOverrides::NONE
};

static THUMB_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_THUMBAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&THUMB_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetClassNameCore` (ThumbAutomationPeer_Partial.cpp:59-67).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("Thumb".to_owned())
}

/// `GetAutomationControlTypeCore` (ThumbAutomationPeer_Partial.cpp:69-73).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_THUMB)
}

/// `Thumb::OnCreateAutomationPeer` (Thumb_Partial.cpp:513-532).
pub(super) fn on_create_automation_peer(thumb: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(thumb, &THUMB_AUTOMATION_PEER_VTABLE))
}
