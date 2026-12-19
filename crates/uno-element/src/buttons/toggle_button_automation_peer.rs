//! `Microsoft.UI.Xaml.Automation.Peers.ToggleButtonAutomationPeer`: the peer
//! `ToggleButton.OnCreateAutomationPeer` returns, with the Toggle pattern (CTRL-04, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToggleButtonAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/ToggleButtonAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ToggleButtonAutomationPeer
//!
//! Derives from `ButtonBaseAutomationPeer`. `GetPatternCore` (:59-75) returns the peer for
//! `PatternInterface.Toggle`; `GetClassNameCore` is `"ToggleButton"` (:77-85) and the control
//! type `Button` (:87-91). `Toggle` (:93-113) fails with `ElementNotEnabled` on a disabled owner
//! and otherwise runs `AutomationToggleButtonOnToggle` (the virtual `OnClick`); `ToggleState`
//! (:115-146) maps `IsChecked` null/true/false to Indeterminate/On/Off.
//! `RaiseToggleStatePropertyChangedEvent` and `ConvertToToggleState` (:150-199) raise the
//! `ToggleState` property change when the converted states differ. The peer holds its owner
//! weakly (`FrameworkElementAutomationPeer::create_with_vtable`); the constructor needs an owner,
//! so the type is not registered for activation by name (07-10 rule).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{TYPE_RADIOBUTTONAUTOMATIONPEER, TYPE_TOGGLEBUTTONAUTOMATIONPEER};
use uno_props::{ClassVTable, DependencyObject, Value};

use super::toggle_button::{ToggleButton, is_checked};
use crate::automation::automation_event_sink::{EVENT_PROPERTY_CHANGED, automation_property};
use crate::automation::uia_pattern_provider::{PATTERN_TOGGLE, PatternProviders, ToggleProviderFns};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult, ButtonBaseAutomationPeer,
    FrameworkElementAutomationPeer,
};

/// `AutomationControlType.Button`.
const CONTROL_TYPE_BUTTON: i64 = 0;

/// `ToggleState` values.
pub(crate) const TOGGLE_STATE_OFF: i64 = 0;
pub(crate) const TOGGLE_STATE_ON: i64 = 1;
pub(crate) const TOGGLE_STATE_INDETERMINATE: i64 = 2;

static TOGGLE: ToggleProviderFns = ToggleProviderFns { toggle, toggle_state };

static PATTERNS: PatternProviders = PatternProviders { toggle: Some(&TOGGLE), ..PatternProviders::NONE };

static TOGGLE_BUTTON_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

pub(crate) static TOGGLE_BUTTON_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TOGGLEBUTTONAUTOMATIONPEER),
    base: Some(ButtonBaseAutomationPeer::class_vtable()),
    overrides: Some(&TOGGLE_BUTTON_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (ToggleButtonAutomationPeer_Partial.cpp:59-75).
fn get_pattern_core(peer: &Strong<DependencyObject>, pattern: i64) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_TOGGLE).then(|| peer.clone()))
}

/// `GetClassNameCore` (ToggleButtonAutomationPeer_Partial.cpp:77-85).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("ToggleButton".to_owned())
}

/// `GetAutomationControlTypeCore` (ToggleButtonAutomationPeer_Partial.cpp:87-91).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_BUTTON)
}

/// `ToggleImpl` (ToggleButtonAutomationPeer_Partial.cpp:93-113).
fn toggle(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    if !AutomationPeer::is_enabled(peer)? {
        return Err(AutomationError::ElementNotEnabled);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    ToggleButton::automation_on_toggle(&owner);
    Ok(())
}

/// `get_ToggleStateImpl` (ToggleButtonAutomationPeer_Partial.cpp:115-146).
fn toggle_state(peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(to_toggle_state(is_checked(&owner)))
}

fn to_toggle_state(checked: Option<bool>) -> i64 {
    match checked {
        None => TOGGLE_STATE_INDETERMINATE,
        Some(true) => TOGGLE_STATE_ON,
        Some(false) => TOGGLE_STATE_OFF,
    }
}

/// `ConvertToToggleState` (ToggleButtonAutomationPeer_Partial.cpp:176-199).
pub(crate) fn convert_to_toggle_state(value: &Value) -> i64 {
    match value {
        Value::Bool(checked) => to_toggle_state(Some(*checked)),
        _ => TOGGLE_STATE_INDETERMINATE,
    }
}

/// The `IsChecked` tail of `ToggleButton::OnPropertyChanged2` (ToggleButton_Partial.cpp:45-62):
/// with a `PropertyChanged` listener, the owner's peer (unless it is a RadioButton peer, which
/// reports `IsSelected` instead) raises `RaiseToggleStatePropertyChangedEvent` (:150-174).
pub(crate) fn raise_toggle_state_changed(owner: &Strong<DependencyObject>, old: &Value, new: &Value) {
    if !AutomationPeer::listener_exists(EVENT_PROPERTY_CHANGED) {
        return;
    }
    let Some(peer) = FrameworkElementAutomationPeer::create_peer_for_element(owner) else { return };
    if peer.type_index() == TypeIndex(TYPE_RADIOBUTTONAUTOMATIONPEER) {
        return;
    }
    let (old, new) = (convert_to_toggle_state(old), convert_to_toggle_state(new));
    if old != new {
        AutomationPeer::raise_property_changed_event(
            &peer,
            automation_property::TOGGLE_STATE,
            &Value::Enum(old),
            &Value::Enum(new),
        );
    }
}

/// `ToggleButton::OnCreateAutomationPeer` (ToggleButton_Partial.cpp:348-372).
pub(super) fn on_create_automation_peer(button: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(button, &TOGGLE_BUTTON_AUTOMATION_PEER_VTABLE))
}
