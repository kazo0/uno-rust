//! `HyperlinkAutomationPeer`: the peer an inline `Documents.Hyperlink` returns, exposing the
//! Invoke pattern and the Hyperlink control type (CTRL-02, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/HyperlinkAutomationPeer_Partial.cpp
//!
//! WinUI's `HyperlinkAutomationPeer` is an internal `AutomationPeer` subclass (the API model has
//! no public type for it), so this vtable borrows `AutomationPeer`'s `TypeIndex` and is never
//! registered for activation (the `popup_root.rs` precedent). `GetClassNameCore` is
//! `"Hyperlink"`, `GetAutomationControlTypeCore` is `Hyperlink`, `IsControlElementCore` is
//! true, `GetNameCore` is the hyperlink's content text (`CHyperlink::GetContentText`), and
//! `IInvokeProvider::Invoke` raises the hyperlink's click (`InvokeImpl` -> `OnClick`). The peer
//! holds its owner weakly.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_AUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::automation_peer::AutomationPeerData;
use crate::automation::uia_pattern_provider::{InvokeProviderFns, PATTERN_INVOKE, PatternProviders};
use crate::automation::{AutomationPeer, AutomationPeerOverrides, AutomationResult};

/// `AutomationControlType.Hyperlink`.
const CONTROL_TYPE_HYPERLINK: i64 = 5;

static INVOKE: InvokeProviderFns = InvokeProviderFns { invoke };

static PATTERNS: PatternProviders = PatternProviders {
    invoke: Some(&INVOKE),
    ..PatternProviders::NONE
};

static HYPERLINK_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    get_name_core: Some(get_name_core),
    is_control_element_core: Some(is_control_element_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static HYPERLINK_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_AUTOMATIONPEER),
    base: Some(AutomationPeer::class_vtable()),
    overrides: Some(&HYPERLINK_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore`: the peer itself for `PatternInterface.Invoke`.
fn get_pattern_core(
    peer: &Strong<DependencyObject>,
    pattern: i64,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_INVOKE).then(|| peer.clone()))
}

/// `GetClassNameCore`: `"Hyperlink"`.
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("Hyperlink".to_owned())
}

/// `GetAutomationControlTypeCore`: `AutomationControlType.Hyperlink`.
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_HYPERLINK)
}

/// `IsControlElementCore`: always true.
fn is_control_element_core(_peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    Ok(true)
}

/// `GetNameCore`: the hyperlink's content text (`CHyperlink::GetContentText`).
fn get_name_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let owner = AutomationPeer::owner(peer)?;
    Ok(super::hyperlink::Hyperlink::content_text(&owner))
}

/// `InvokeImpl`: clicks the hyperlink (`Hyperlink::OnClick`).
fn invoke(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    let owner = AutomationPeer::owner(peer)?;
    super::hyperlink::on_click(&owner);
    Ok(())
}

/// `Hyperlink::OnCreateAutomationPeer`: a `HyperlinkAutomationPeer` owned by `hyperlink`.
pub(super) fn on_create_automation_peer(
    hyperlink: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    let peer = AutomationPeer::create_with_vtable(&HYPERLINK_AUTOMATION_PEER_VTABLE);
    peer.class_data_mut::<AutomationPeerData, _>(|data| data.owner = Some(hyperlink.downgrade()));
    Some(peer)
}
