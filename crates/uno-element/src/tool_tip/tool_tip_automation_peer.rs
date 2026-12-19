//! `ToolTipAutomationPeer`: the peer `ToolTip.OnCreateAutomationPeer` returns (A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToolTipAutomationPeer_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToolTip_Partial.cpp (OnCreateAutomationPeer)
//!
//! XamlOM declares the class `internal` (tracking/deviations/07-10-internal-automation-peers.md):
//! the vtable borrows the `FrameworkElementAutomationPeer` TypeIndex and is never registered.
//! WinUI overrides only `GetClassNameCore` ("ToolTip") and `GetAutomationControlTypeCore`
//! (`ToolTip`, :20-34).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_FRAMEWORKELEMENTAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::{AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer};

/// `AutomationControlType.ToolTip`.
const CONTROL_TYPE_TOOL_TIP: i64 = 22;

static TOOL_TIP_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    ..AutomationPeerOverrides::NONE
};

static TOOL_TIP_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENTAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&TOOL_TIP_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetClassNameCore` (:20-28).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("ToolTip".to_owned())
}

/// `GetAutomationControlTypeCore` (:30-34).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_TOOL_TIP)
}

/// `ToolTip::OnCreateAutomationPeer` (ToolTip_Partial.cpp:250-262).
pub(super) fn on_create_automation_peer(
    tooltip: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        tooltip,
        &TOOL_TIP_AUTOMATION_PEER_VTABLE,
    ))
}
