//! `Microsoft.UI.Xaml.Automation.Peers.ToggleSwitchAutomationPeer`: the peer
//! `ToggleSwitch.OnCreateAutomationPeer` returns, with the Toggle pattern (CTRL-04, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToggleSwitchAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/ToggleSwitchAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ToggleSwitchAutomationPeer
//!
//! Derives from `FrameworkElementAutomationPeer`. `GetPatternCore` (:61-77) returns the peer for
//! `PatternInterface.Toggle`; `GetClassNameCore` is `"ToggleSwitch"` (:79-87), the control type
//! `Button` (:89-94) and the localized control type the en-US UIA_AP_TOGGLESWITCH string
//! `"toggle switch"` (:96-105). `GetNameCore` (:107-186) is the explicit name, else the header
//! text followed by the custom On/OffContent of the current state (the default "On"/"Off"
//! strings add nothing to the ToggleState). `GetClickablePointCore` (:188-194) is the
//! `SwitchThumb` part's clickable point; `Toggle` (:196-216) fails with `ElementNotEnabled` on a
//! disabled owner and otherwise runs `AutomationToggleSwitchOnToggle`; `ToggleState` (:218-241)
//! is On/Off from `IsOn`; `RaiseToggleStatePropertyChangedEvent` (:243-269). The peer holds its
//! owner weakly and is not registered for activation by name.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_TOGGLESWITCH_HEADER, PROP_TOGGLESWITCH_OFFCONTENT, PROP_TOGGLESWITCH_ONCONTENT,
    TYPE_TOGGLESWITCHAUTOMATIONPEER,
};
use uno_props::{ClassVTable, DependencyObject, LocalValue, Value};
use uno_types::Point;

use super::toggle_button_automation_peer::{TOGGLE_STATE_OFF, TOGGLE_STATE_ON, convert_to_toggle_state};
use super::toggle_switch::ToggleSwitch;
use crate::automation::automation_event_sink::{EVENT_PROPERTY_CHANGED, automation_property};
use crate::automation::uia_pattern_provider::{PATTERN_TOGGLE, PatternProviders, ToggleProviderFns};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};

/// `AutomationControlType.Button`.
const CONTROL_TYPE_BUTTON: i64 = 0;

static TOGGLE: ToggleProviderFns = ToggleProviderFns { toggle, toggle_state };

static PATTERNS: PatternProviders = PatternProviders { toggle: Some(&TOGGLE), ..PatternProviders::NONE };

static TOGGLE_SWITCH_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    get_localized_control_type_core: Some(get_localized_control_type_core),
    get_name_core: Some(get_name_core),
    get_clickable_point_core: Some(get_clickable_point_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static TOGGLE_SWITCH_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TOGGLESWITCHAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&TOGGLE_SWITCH_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (ToggleSwitchAutomationPeer_Partial.cpp:61-77).
fn get_pattern_core(peer: &Strong<DependencyObject>, pattern: i64) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_TOGGLE).then(|| peer.clone()))
}

/// `GetClassNameCore` (ToggleSwitchAutomationPeer_Partial.cpp:79-87).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("ToggleSwitch".to_owned())
}

/// `GetAutomationControlTypeCore` (ToggleSwitchAutomationPeer_Partial.cpp:89-94).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_BUTTON)
}

/// `GetLocalizedControlTypeCore` (ToggleSwitchAutomationPeer_Partial.cpp:96-105).
fn get_localized_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("toggle switch".to_owned())
}

/// `FrameworkElement::GetStringFromObject` for the header/content values a peer name uses.
fn string_of(value: &Value) -> String {
    match value {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    }
}

/// `GetNameCore` (ToggleSwitchAutomationPeer_Partial.cpp:107-186).
fn get_name_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let base = FrameworkElementAutomationPeer::get_name_core(peer)?;
    if !base.is_empty() {
        return Ok(base);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let header = string_of(&owner.get_value(PropertyIndex(PROP_TOGGLESWITCH_HEADER)));
    let content = if ToggleSwitch::is_on(&owner) { PROP_TOGGLESWITCH_ONCONTENT } else { PROP_TOGGLESWITCH_OFFCONTENT };
    // Only custom content: the default "On"/"Off" repeats the ToggleState.
    let custom = !matches!(owner.read_local_value(PropertyIndex(content)), LocalValue::Unset);
    let content = if custom { string_of(&owner.get_value(PropertyIndex(content))) } else { String::new() };
    Ok(match (header.is_empty(), content.is_empty()) {
        (false, false) => format!("{header} {content}"),
        (false, true) => header,
        _ => content,
    })
}

/// `GetClickablePointCore` (ToggleSwitchAutomationPeer_Partial.cpp:188-194).
fn get_clickable_point_core(peer: &Strong<DependencyObject>) -> AutomationResult<Point> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let clickable = ToggleSwitch::clickable_element(&owner);
    if clickable.ptr_eq(&owner) {
        return FrameworkElementAutomationPeer::get_clickable_point_core(peer);
    }
    match FrameworkElementAutomationPeer::create_peer_for_element(&clickable) {
        Some(part_peer) => AutomationPeer::get_clickable_point(&part_peer),
        None => FrameworkElementAutomationPeer::get_clickable_point_core(peer),
    }
}

/// `ToggleImpl` (ToggleSwitchAutomationPeer_Partial.cpp:196-216).
fn toggle(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    if !AutomationPeer::is_enabled(peer)? {
        return Err(AutomationError::ElementNotEnabled);
    }
    ToggleSwitch::automation_on_toggle(&FrameworkElementAutomationPeer::owner(peer)?);
    Ok(())
}

/// `get_ToggleStateImpl` (ToggleSwitchAutomationPeer_Partial.cpp:218-241).
fn toggle_state(peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(if ToggleSwitch::is_on(&owner) { TOGGLE_STATE_ON } else { TOGGLE_STATE_OFF })
}

/// The `IsOn` tail of `ToggleSwitch::OnPropertyChanged2` (ToggleSwitch_Partial.cpp:347-368) and
/// `RaiseToggleStatePropertyChangedEvent` (ToggleSwitchAutomationPeer_Partial.cpp:243-269).
pub(crate) fn raise_toggle_state_changed(owner: &Strong<DependencyObject>, old: &Value, new: &Value) {
    if !AutomationPeer::listener_exists(EVENT_PROPERTY_CHANGED) {
        return;
    }
    let Some(peer) = FrameworkElementAutomationPeer::create_peer_for_element(owner) else { return };
    let (old, new) = (convert_to_toggle_state(old), convert_to_toggle_state(new));
    if old != new {
        AutomationPeer::raise_property_changed_event(&peer, automation_property::TOGGLE_STATE, &Value::Enum(old), &Value::Enum(new));
    }
}

/// `ToggleSwitch::OnCreateAutomationPeer` (ToggleSwitch_Partial.cpp:554-575).
pub(super) fn on_create_automation_peer(switch: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(switch, &TOGGLE_SWITCH_AUTOMATION_PEER_VTABLE))
}
