//! `Microsoft.UI.Xaml.Automation.Peers.AppBarToggleButtonAutomationPeer`: the peer
//! `AppBarToggleButton.OnCreateAutomationPeer` returns, with the Toggle pattern (CTRL-02, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AppBarToggleButtonAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/AppBar/AppBarToggleButton/AppBarToggleButtonAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.AppBarToggleButtonAutomationPeer
//!
//! Derives from `ToggleButtonAutomationPeer` (Toggle, `ToggleState`). `GetClassNameCore` is
//! `"AppBarToggleButton"` (:60-67); `GetNameCore` (:70-86), `GetAcceleratorKeyCore` (:93-108)
//! and `IsKeyboardFocusableCore` (:110-130) match `AppBarButtonAutomationPeer`'s;
//! `GetLocalizedControlTypeCore` is the `UIA_AP_APPBAR_TOGGLEBUTTON` string
//! `"app bar toggle button"` (:88-91, Microsoft.UI.Xaml.Common.rc:178). `Toggle` and
//! `ToggleState` (:132-) are ToggleButton's. The peer holds its owner weakly and is not
//! registered for activation by name (07-10 rule).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_APPBARTOGGLEBUTTONAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use super::app_bar_button_automation_peer::{
    get_accelerator_key_core, get_name_core, get_position_in_set_core, get_size_of_set_core,
    is_keyboard_focusable_core,
};
use crate::automation::{AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer};
use crate::buttons::toggle_button_automation_peer::TOGGLE_BUTTON_AUTOMATION_PEER_VTABLE;

static APP_BAR_TOGGLE_BUTTON_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_class_name_core: Some(get_class_name_core),
    get_name_core: Some(get_name_core),
    get_position_in_set_core: Some(get_position_in_set_core),
    get_size_of_set_core: Some(get_size_of_set_core),
    get_localized_control_type_core: Some(get_localized_control_type_core),
    get_accelerator_key_core: Some(get_accelerator_key_core),
    is_keyboard_focusable_core: Some(is_keyboard_focusable_core),
    ..AutomationPeerOverrides::NONE
};

static APP_BAR_TOGGLE_BUTTON_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPBARTOGGLEBUTTONAUTOMATIONPEER),
    base: Some(&TOGGLE_BUTTON_AUTOMATION_PEER_VTABLE),
    overrides: Some(&APP_BAR_TOGGLE_BUTTON_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("AppBarToggleButton".to_owned())
}

fn get_localized_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("app bar toggle button".to_owned())
}

/// `AppBarToggleButton::OnCreateAutomationPeer` (AppBarToggleButton_Partial.cpp:201-218).
pub(crate) fn on_create_automation_peer(button: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(button, &APP_BAR_TOGGLE_BUTTON_AUTOMATION_PEER_VTABLE))
}
