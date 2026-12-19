//! `Microsoft.UI.Xaml.Automation.Peers.ToggleMenuFlyoutItemAutomationPeer`: the peer
//! `ToggleMenuFlyoutItem.OnCreateAutomationPeer` (and `RadioMenuFlyoutItem`'s) returns, with the
//! Toggle pattern (CTRL-04, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToggleMenuFlyoutItemAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/ToggleMenuFlyoutItemAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ToggleMenuFlyoutItemAutomationPeer
//!
//! `GetPatternCore` returns the peer for `PatternInterface.Toggle`; `GetClassNameCore` is
//! `"ToggleMenuFlyoutItem"` and the control type `MenuItem`; `Toggle` fails with
//! `ElementNotEnabled` on a disabled owner and otherwise invokes it; `ToggleState` maps
//! `IsChecked` true/false to On/Off. `RaiseToggleStatePropertyChangedEvent` raises the
//! `ToggleState` property change when the converted states differ.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_MENUFLYOUTITEM_KEYBOARDACCELERATORTEXTOVERRIDE, PROP_MENUFLYOUTITEM_TEXT,
    TYPE_TOGGLEMENUFLYOUTITEMAUTOMATIONPEER,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::automation::automation_event_sink::{EVENT_PROPERTY_CHANGED, automation_property};
use crate::automation::uia_pattern_provider::{PATTERN_TOGGLE, PatternProviders, ToggleProviderFns};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult,
    FrameworkElementAutomationPeer,
};
use crate::menu_flyout_item;
use crate::menu_flyout_item_automation_peer::CONTROL_TYPE_MENU_ITEM;
use crate::menu_flyout_presenter::MenuFlyoutPresenter;

/// `ToggleState` values.
pub(crate) const TOGGLE_STATE_OFF: i64 = 0;
pub(crate) const TOGGLE_STATE_ON: i64 = 1;
pub(crate) const TOGGLE_STATE_INDETERMINATE: i64 = 2;

static TOGGLE: ToggleProviderFns = ToggleProviderFns { toggle, toggle_state };

static PATTERNS: PatternProviders =
    PatternProviders { toggle: Some(&TOGGLE), ..PatternProviders::NONE };

static TOGGLE_MENU_FLYOUT_ITEM_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides =
    AutomationPeerOverrides {
        get_pattern_core: Some(get_pattern_core),
        get_class_name_core: Some(get_class_name_core),
        get_automation_control_type_core: Some(get_automation_control_type_core),
        get_name_core: Some(get_name_core),
        get_accelerator_key_core: Some(get_accelerator_key_core),
        get_position_in_set_core: Some(get_position_in_set_core),
        get_size_of_set_core: Some(get_size_of_set_core),
        patterns: Some(&PATTERNS),
        ..AutomationPeerOverrides::NONE
    };

pub(crate) static TOGGLE_MENU_FLYOUT_ITEM_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TOGGLEMENUFLYOUTITEMAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&TOGGLE_MENU_FLYOUT_ITEM_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (ToggleMenuFlyoutItemAutomationPeer_Partial.cpp:852-871).
fn get_pattern_core(
    peer: &Strong<DependencyObject>,
    pattern: i64,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_TOGGLE).then(|| peer.clone()))
}

/// `GetClassNameCore` (:873-881).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("ToggleMenuFlyoutItem".to_owned())
}

/// `GetAutomationControlTypeCore` (:883-891).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_MENU_ITEM)
}

/// `GetNameCore`: the base name, else the item's `Text`.
fn get_name_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let name = FrameworkElementAutomationPeer::get_name_core(peer)?;
    if !name.is_empty() {
        return Ok(name);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(match owner.get_value(PropertyIndex(PROP_MENUFLYOUTITEM_TEXT)) {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    })
}

/// `GetAcceleratorKeyCore` (:893-910): `AutomationProperties.AcceleratorKey`, else the trimmed
/// `KeyboardAcceleratorTextOverride`.
fn get_accelerator_key_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let key = FrameworkElementAutomationPeer::get_accelerator_key_core(peer)?;
    if !key.is_empty() {
        return Ok(key);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(
        match owner.get_value(PropertyIndex(PROP_MENUFLYOUTITEM_KEYBOARDACCELERATORTEXTOVERRIDE)) {
            Value::Str(text) => text.trim().to_owned(),
            _ => String::new(),
        },
    )
}

/// `GetPositionInSetCoreImpl` (:912-929).
fn get_position_in_set_core(peer: &Strong<DependencyObject>) -> AutomationResult<i32> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(MenuFlyoutPresenter::position_in_set(&owner))
}

/// `GetSizeOfSetCoreImpl` (:931-948).
fn get_size_of_set_core(peer: &Strong<DependencyObject>) -> AutomationResult<i32> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(MenuFlyoutPresenter::size_of_set(&owner))
}

/// `ToggleImpl` (:950-970).
fn toggle(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    if !AutomationPeer::is_enabled(peer)? || !menu_flyout_item::item_is_enabled(&owner) {
        return Err(AutomationError::ElementNotEnabled);
    }
    menu_flyout_item::invoke(&owner);
    Ok(())
}

/// `get_ToggleStateImpl` (:972-995): `IsChecked` of the toggle or radio item.
fn toggle_state(peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let checked = if is_assignable_from(
        TypeIndex(uno_meta::tables::TYPE_RADIOMENUFLYOUTITEM),
        owner.type_index(),
    ) {
        crate::radio_menu_flyout_item::RadioMenuFlyoutItem::is_checked(&owner)
    } else {
        crate::toggle_menu_flyout_item::ToggleMenuFlyoutItem::is_checked(&owner)
    };
    Ok(if checked { TOGGLE_STATE_ON } else { TOGGLE_STATE_OFF })
}

/// `ConvertToToggleState` (:1022-1046).
fn convert_to_toggle_state(value: &Value) -> i64 {
    match value {
        Value::Bool(true) => TOGGLE_STATE_ON,
        Value::Bool(false) => TOGGLE_STATE_OFF,
        _ => TOGGLE_STATE_INDETERMINATE,
    }
}

/// `RaiseToggleStatePropertyChangedEvent` (:997-1020): raises `ToggleState` when the converted
/// old/new values differ.
pub(crate) fn raise_toggle_state_property_changed_event(
    peer: &Strong<DependencyObject>,
    old: &Value,
    new: &Value,
) {
    let (old, new) = (convert_to_toggle_state(old), convert_to_toggle_state(new));
    if old != new {
        AutomationPeer::raise_property_changed_event(
            peer,
            automation_property::TOGGLE_STATE,
            &Value::Enum(old),
            &Value::Enum(new),
        );
    }
}

/// The `IsChecked` property-change tail: with a `PropertyChanged` listener, raises the peer's
/// `ToggleState` property change.
pub(crate) fn raise_toggle_state_changed(owner: &Strong<DependencyObject>, old: &Value, new: &Value) {
    if !AutomationPeer::listener_exists(EVENT_PROPERTY_CHANGED) {
        return;
    }
    let Some(peer) = FrameworkElementAutomationPeer::create_peer_for_element(owner) else {
        return;
    };
    raise_toggle_state_property_changed_event(&peer, old, new);
}

/// `ToggleMenuFlyoutItem::OnCreateAutomationPeer` (ToggleMenuFlyoutItem_Partial.cpp:188-208).
pub(super) fn on_create_automation_peer(
    item: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(create_toggle_peer(item))
}

/// A `ToggleMenuFlyoutItemAutomationPeer` for `item` (also the radio item's peer).
pub(crate) fn create_toggle_peer(item: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    FrameworkElementAutomationPeer::create_with_vtable(
        item,
        &TOGGLE_MENU_FLYOUT_ITEM_AUTOMATION_PEER_VTABLE,
    )
}

/// Entry points for `Microsoft.UI.Xaml.Automation.Peers.ToggleMenuFlyoutItemAutomationPeer`.
pub struct ToggleMenuFlyoutItemAutomationPeer;

impl ToggleMenuFlyoutItemAutomationPeer {
    /// Creates the peer for `item`.
    pub fn create(item: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        create_toggle_peer(item)
    }
}
