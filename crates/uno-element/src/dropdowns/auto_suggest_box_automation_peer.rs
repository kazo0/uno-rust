//! `Microsoft.UI.Xaml.Automation.Peers.AutoSuggestBoxAutomationPeer` (CTRL-04, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AutoSuggestBoxAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/AutoSuggestBox/AutoSuggestBoxAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.AutoSuggestBoxAutomationPeer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_AutoSuggestBox.cs
//!
//! WinUI's peer derives from `FrameworkElementAutomationPeer`, reports the Group control type
//! and class name `"AutoSuggestBox"`, and implements the **Invoke** pattern
//! (`ProgrammaticSubmitQuery`). The **Value** pattern is added here per the CTRL-04 pattern map
//! (RESEARCH §Automation pattern map lists AutoSuggestBox among the Value controls): `Value` is
//! the control's `Text`, `IsReadOnly` is true when the control is disabled, and `SetValue`
//! writes `Text` (failing with `InvalidOperation` when disabled).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{PROP_AUTOSUGGESTBOX_TEXT, TYPE_AUTOSUGGESTBOXAUTOMATIONPEER};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::automation::uia_pattern_provider::{
    InvokeProviderFns, PATTERN_INVOKE, PATTERN_VALUE, PatternProviders, ValueProviderFns,
};
use crate::automation::{
    AutomationError, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use crate::dropdowns::auto_suggest_box;

type Peer = Strong<DependencyObject>;
type R<T> = AutomationResult<T>;

/// `AutomationControlType.Group`.
const CONTROL_TYPE_GROUP: i64 = 26;

static INVOKE: InvokeProviderFns = InvokeProviderFns { invoke };

static VALUE: ValueProviderFns = ValueProviderFns {
    is_read_only,
    set_value,
    value,
};

static PATTERNS: PatternProviders = PatternProviders {
    invoke: Some(&INVOKE),
    value: Some(&VALUE),
    ..PatternProviders::NONE
};

static AUTO_SUGGEST_BOX_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static AUTO_SUGGEST_BOX_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_AUTOSUGGESTBOXAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&AUTO_SUGGEST_BOX_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (AutoSuggestBoxAutomationPeer_Partial.cpp:74-89): Invoke, plus Value.
fn get_pattern_core(peer: &Peer, pattern: i64) -> R<Option<Peer>> {
    Ok((pattern == PATTERN_INVOKE || pattern == PATTERN_VALUE).then(|| peer.clone()))
}

/// `GetClassNameCore` (:61-70): `"AutoSuggestBox"`.
fn get_class_name_core(_peer: &Peer) -> R<String> {
    Ok("AutoSuggestBox".to_owned())
}

/// `GetAutomationControlTypeCore` (:72-79): `AutomationControlType.Group`.
fn get_automation_control_type_core(_peer: &Peer) -> R<i64> {
    Ok(CONTROL_TYPE_GROUP)
}

/// `InvokeImpl` (:91-99): submit the query programmatically.
fn invoke(peer: &Peer) -> R<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    auto_suggest_box::programmatic_submit_query(&owner);
    Ok(())
}

/// `IValueProvider.IsReadOnly`: the control is read-only while disabled.
fn is_read_only(peer: &Peer) -> R<bool> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(!auto_suggest_box::is_enabled(&owner))
}

/// `IValueProvider.SetValue`: writes `Text`; a disabled control rejects the write.
fn set_value(peer: &Peer, value: &str) -> R<()> {
    if is_read_only(peer)? {
        return Err(AutomationError::InvalidOperation);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    auto_suggest_box::AutoSuggestBox::set_text(&owner, value)
        .map_err(|_| AutomationError::InvalidOperation)
}

/// `IValueProvider.Value`: the control's `Text`.
fn value(peer: &Peer) -> R<String> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(match owner.get_value(uno_meta::metadata_api::PropertyIndex(PROP_AUTOSUGGESTBOX_TEXT)) {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    })
}

/// `AutoSuggestBox::OnCreateAutomationPeer` (AutoSuggestBox_Partial.cpp:2699-2723).
pub(super) fn on_create_automation_peer(
    control: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        control,
        &AUTO_SUGGEST_BOX_AUTOMATION_PEER_VTABLE,
    ))
}

/// Entry points for `Microsoft.UI.Xaml.Automation.Peers.AutoSuggestBoxAutomationPeer`.
pub struct AutoSuggestBoxAutomationPeer;

impl AutoSuggestBoxAutomationPeer {
    /// Creates the peer for `control` (`AutoSuggestBox::OnCreateAutomationPeer`).
    pub fn create(control: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        FrameworkElementAutomationPeer::create_with_vtable(control, &AUTO_SUGGEST_BOX_AUTOMATION_PEER_VTABLE)
    }
}
