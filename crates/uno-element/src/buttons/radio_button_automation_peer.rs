//! `Microsoft.UI.Xaml.Automation.Peers.RadioButtonAutomationPeer`: the peer
//! `RadioButton.OnCreateAutomationPeer` returns, with the SelectionItem pattern (CTRL-04,
//! A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/RadioButtonAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/RadioButtonAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.RadioButtonAutomationPeer
//!
//! Derives from `ToggleButtonAutomationPeer`, so the peer object still implements `IToggleProvider`
//! (a direct `Toggle` runs `OnClick`), but `GetPatternCore` (:59-74) returns the peer only for
//! `PatternInterface.SelectionItem` and null for every other pattern, Toggle included.
//! `GetClassNameCore` is `"RadioButton"` (:76-84) and the control type `RadioButton` (:86-90).
//! `Select` (:92-111) fails with `ElementNotEnabled` on a disabled owner and otherwise runs
//! `AutomationRadioButtonOnToggle`; `AddToSelection` (:113-138) and `RemoveFromSelection`
//! (:140-166) fail with `InvalidOperation` unless the button is already checked / unchecked;
//! `IsSelected` (:168-190) is `IsChecked == true`; `SelectionContainer` (:192-197) is null.
//! `RaiseIsSelectedPropertyChangedEvent` (:199-218) and the selection events come from
//! `RadioButton::OnPropertyChanged2` (RadioButton_Partial.cpp:76-137).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_RADIOBUTTONAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject, Value};

use super::radio_button::RadioButton;
use super::toggle_button::is_checked;
use super::toggle_button_automation_peer::TOGGLE_BUTTON_AUTOMATION_PEER_VTABLE;
use crate::automation::automation_event_sink::{EVENT_PROPERTY_CHANGED, automation_property};
use crate::automation::uia_pattern_provider::{PATTERN_SELECTION_ITEM, PatternProviders, SelectionItemProviderFns};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};

/// `AutomationControlType.RadioButton`.
const CONTROL_TYPE_RADIO_BUTTON: i64 = 13;

/// `AutomationEvents` values.
const EVENT_ELEMENT_REMOVED_FROM_SELECTION: i64 = 7;
const EVENT_ELEMENT_SELECTED: i64 = 8;

static SELECTION_ITEM: SelectionItemProviderFns =
    SelectionItemProviderFns { add_to_selection, is_selected, remove_from_selection, select, selection_container };

static PATTERNS: PatternProviders = PatternProviders { selection_item: Some(&SELECTION_ITEM), ..PatternProviders::NONE };

static RADIO_BUTTON_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static RADIO_BUTTON_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_RADIOBUTTONAUTOMATIONPEER),
    base: Some(&TOGGLE_BUTTON_AUTOMATION_PEER_VTABLE),
    overrides: Some(&RADIO_BUTTON_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (RadioButtonAutomationPeer_Partial.cpp:59-74).
fn get_pattern_core(peer: &Strong<DependencyObject>, pattern: i64) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_SELECTION_ITEM).then(|| peer.clone()))
}

/// `GetClassNameCore` (RadioButtonAutomationPeer_Partial.cpp:76-84).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("RadioButton".to_owned())
}

/// `GetAutomationControlTypeCore` (RadioButtonAutomationPeer_Partial.cpp:86-90).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_RADIO_BUTTON)
}

fn owner_checked(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(is_checked(&owner) == Some(true))
}

/// `SelectImpl` (RadioButtonAutomationPeer_Partial.cpp:92-111).
fn select(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    if !AutomationPeer::is_enabled(peer)? {
        return Err(AutomationError::ElementNotEnabled);
    }
    RadioButton::automation_on_toggle(&FrameworkElementAutomationPeer::owner(peer)?);
    Ok(())
}

/// `AddToSelectionImpl` (RadioButtonAutomationPeer_Partial.cpp:113-138).
fn add_to_selection(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    if owner_checked(peer)? { Ok(()) } else { Err(AutomationError::InvalidOperation) }
}

/// `RemoveFromSelectionImpl` (RadioButtonAutomationPeer_Partial.cpp:140-166).
fn remove_from_selection(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    if owner_checked(peer)? { Err(AutomationError::InvalidOperation) } else { Ok(()) }
}

/// `get_IsSelectedImpl` (RadioButtonAutomationPeer_Partial.cpp:168-190).
fn is_selected(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    owner_checked(peer)
}

/// `get_SelectionContainerImpl` (RadioButtonAutomationPeer_Partial.cpp:192-197).
fn selection_container(_peer: &Strong<DependencyObject>) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok(None)
}

/// The `IsChecked` case of `RadioButton::OnPropertyChanged2` (RadioButton_Partial.cpp:76-137).
pub(crate) fn raise_selection_events(owner: &Strong<DependencyObject>, old: &Value, new: &Value) {
    let property_changed = AutomationPeer::listener_exists(EVENT_PROPERTY_CHANGED);
    let selected = AutomationPeer::listener_exists(EVENT_ELEMENT_SELECTED);
    let removed = AutomationPeer::listener_exists(EVENT_ELEMENT_REMOVED_FROM_SELECTION);
    if !(property_changed || selected || removed) {
        return;
    }
    let Some(peer) = FrameworkElementAutomationPeer::create_peer_for_element(owner) else { return };
    let (old, new) = (matches!(old, Value::Bool(true)), matches!(new, Value::Bool(true)));
    if old == new {
        return;
    }
    // `RaiseIsSelectedPropertyChangedEvent` (RadioButtonAutomationPeer_Partial.cpp:199-218).
    if property_changed && peer.type_index() == TypeIndex(TYPE_RADIOBUTTONAUTOMATIONPEER) {
        AutomationPeer::raise_property_changed_event(&peer, automation_property::IS_SELECTED, &Value::Bool(old), &Value::Bool(new));
    }
    if selected && new {
        AutomationPeer::raise_automation_event(&peer, EVENT_ELEMENT_SELECTED);
    }
    if removed && !new {
        AutomationPeer::raise_automation_event(&peer, EVENT_ELEMENT_REMOVED_FROM_SELECTION);
    }
}

/// `RadioButton::OnCreateAutomationPeer` (RadioButton_Partial.cpp:541-561).
pub(super) fn on_create_automation_peer(radio: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(radio, &RADIO_BUTTON_AUTOMATION_PEER_VTABLE))
}
