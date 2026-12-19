//! `Microsoft.UI.Xaml.Automation.Peers.NumberBoxAutomationPeer`: a Spinner exposing the
//! RangeValue pattern over `Value`/`Minimum`/`Maximum`/`SmallChange`/`LargeChange` (CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NumberBox/NumberBoxAutomationPeer.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NumberBox/NumberBoxAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.NumberBoxAutomationPeer
//!
//! `GetPatternCore` returns the peer for `RangeValue` (:19-27); `GetClassNameCore` is the full
//! type name; `GetNameCore` falls back to the header string; `GetAutomationControlTypeCore` is
//! `Spinner` (:51). The RangeValue provider is writable (`IsReadOnly` false, `SetValue` writes
//! `Value`), and `RaiseValueChangedEvent` (:97-102) raises the RangeValue.Value property change.
//! The textual value is the inner TextBox's own Value pattern (its TextBoxAutomationPeer), as in
//! WinUI.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_NUMBERBOX_HEADER, TYPE_NUMBERBOXAUTOMATIONPEER};
use uno_props::{ClassVTable, DependencyObject, Value};

use super::NumberBox;
use crate::automation::automation_event_sink::{EVENT_PROPERTY_CHANGED, automation_property};
use crate::automation::uia_pattern_provider::{PATTERN_RANGE_VALUE, PatternProviders, RangeValueProviderFns};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};

/// `AutomationControlType.Spinner`.
const CONTROL_TYPE_SPINNER: i64 = 16;

static RANGE_VALUE: RangeValueProviderFns = RangeValueProviderFns {
    is_read_only: |_| Ok(false),
    large_change: |peer| owner_value(peer, NumberBox::large_change),
    maximum: |peer| owner_value(peer, NumberBox::maximum),
    minimum: |peer| owner_value(peer, NumberBox::minimum),
    set_value,
    small_change: |peer| owner_value(peer, NumberBox::small_change),
    value: |peer| owner_value(peer, NumberBox::value),
};

static PATTERNS: PatternProviders = PatternProviders {
    range_value: Some(&RANGE_VALUE),
    ..PatternProviders::NONE
};

static NUMBER_BOX_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(|_| Ok("Microsoft.UI.Xaml.Controls.NumberBox".to_owned())),
    get_name_core: Some(get_name_core),
    get_automation_control_type_core: Some(|_| Ok(CONTROL_TYPE_SPINNER)),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static NUMBER_BOX_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NUMBERBOXAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&NUMBER_BOX_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn owner_value(peer: &Strong<DependencyObject>, read: fn(&DependencyObject) -> f64) -> AutomationResult<f64> {
    Ok(read(&*FrameworkElementAutomationPeer::owner(peer)?))
}

/// `GetPatternCore` (:19-27).
fn get_pattern_core(peer: &Strong<DependencyObject>, pattern: i64) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_RANGE_VALUE).then(|| peer.clone()))
}

/// `GetNameCore` (:34-48): the base name, else the header's string form.
fn get_name_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let name = FrameworkElementAutomationPeer::get_name_core(peer)?;
    if !name.is_empty() {
        return Ok(name);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(match owner.get_value(PropertyIndex(PROP_NUMBERBOX_HEADER)) {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    })
}

/// `SetValue` (:92-95).
fn set_value(peer: &Strong<DependencyObject>, value: f64) -> AutomationResult<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    NumberBox::set_value(&owner, value).map_err(|_| AutomationError::InvalidArgument)
}

/// `RaiseValueChangedEvent` (:97-102), when a client listens.
pub(crate) fn raise_value_changed(owner: &Strong<DependencyObject>, old: f64, new: f64) {
    if !AutomationPeer::listener_exists(EVENT_PROPERTY_CHANGED) {
        return;
    }
    let Some(peer) = FrameworkElementAutomationPeer::from_element(owner) else {
        return;
    };
    AutomationPeer::raise_property_changed_event(
        &peer,
        automation_property::RANGE_VALUE_VALUE,
        &Value::F64(old),
        &Value::F64(new),
    );
}

/// `NumberBox::OnCreateAutomationPeer`.
pub(super) fn on_create_automation_peer(number_box: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(number_box, &NUMBER_BOX_AUTOMATION_PEER_VTABLE))
}
