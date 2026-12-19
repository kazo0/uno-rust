//! `PopupRootAutomationPeer`: the "Light Dismiss" peer of the popup root (A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PopupRootAutomationPeer_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PopupRoot_Partial.cpp
//!
//! XamlOM declares the class `internal` (tracking/deviations/07-10-internal-automation-peers.md):
//! the vtable borrows the `FrameworkElementAutomationPeer` TypeIndex and is never registered.
//!
//! `PopupRoot::OnCreateAutomationPeer` (PopupRoot_Partial.cpp:11-32) creates the peer only while
//! the topmost open popup is in the light-dismiss chain. The peer stands for the light-dismiss
//! layer: it has no children (`GetChildrenCore`, :145-148 — the open popups' peers are the
//! window root's children, `window_root_children`), its name is `UIA_LIGHTDISMISS_NAME`
//! ("Close") and its control type `Button` while the chain holds (:55-111, else the base
//! results), its automation id is `"Light Dismiss"`, it is a control and content element
//! (:113-129), and it exposes Invoke, which closes the topmost popup (`InvokeImpl`, :151-168;
//! `CPopupRoot::CloseTopmostPopup` with `PopupFilter::All` and a programmatic focus state).
//! `GetFlowsFromCore`/`GetFlowsToCore` (:171-217) are the light-dismissing popup's peer.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_FRAMEWORKELEMENTAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::uia_pattern_provider::{InvokeProviderFns, PATTERN_INVOKE, PatternProviders};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult,
    FrameworkElementAutomationPeer, PeerList,
};

/// `AutomationControlType.Button`.
const CONTROL_TYPE_BUTTON: i64 = 0;

type Peer = Strong<DependencyObject>;

static INVOKE_PROVIDER: InvokeProviderFns = InvokeProviderFns { invoke };

static PATTERNS: PatternProviders = PatternProviders {
    invoke: Some(&INVOKE_PROVIDER),
    ..PatternProviders::NONE
};

static POPUP_ROOT_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_name_core: Some(get_name_core),
    get_automation_id_core: Some(get_automation_id_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    is_control_element_core: Some(yes),
    is_content_element_core: Some(yes),
    get_children_core: Some(get_children_core),
    get_flows_from_core: Some(light_dismissing_popup_peer),
    get_flows_to_core: Some(light_dismissing_popup_peer),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static POPUP_ROOT_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENTAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&POPUP_ROOT_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn enabled(peer: &Peer) -> AutomationResult<()> {
    if AutomationPeer::is_enabled(peer)? {
        Ok(())
    } else {
        Err(AutomationError::ElementNotEnabled)
    }
}

fn in_chain(peer: &Peer) -> AutomationResult<bool> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(super::topmost_in_light_dismiss_chain(&owner).is_some())
}

/// `GetPatternCore` (:23-50).
fn get_pattern_core(peer: &Peer, pattern: i64) -> AutomationResult<Option<Peer>> {
    enabled(peer)?;
    Ok((pattern == PATTERN_INVOKE && in_chain(peer)?).then(|| peer.clone()))
}

/// `GetClassNameCore` (:52-55).
fn get_class_name_core(_peer: &Peer) -> AutomationResult<String> {
    Ok("PopupRoot".to_owned())
}

/// `GetNameCore` (:57-76).
fn get_name_core(peer: &Peer) -> AutomationResult<String> {
    Ok(if in_chain(peer)? { "Close".to_owned() } else { String::new() })
}

/// `GetAutomationIdCore` (:78-87).
fn get_automation_id_core(_peer: &Peer) -> AutomationResult<String> {
    Ok("Light Dismiss".to_owned())
}

/// `GetAutomationControlTypeCore` (:89-111): `S_FALSE` outside the chain keeps the base value.
fn get_automation_control_type_core(peer: &Peer) -> AutomationResult<i64> {
    if in_chain(peer)? {
        Ok(CONTROL_TYPE_BUTTON)
    } else {
        Ok(crate::automation::automation_peer::CONTROL_TYPE_CUSTOM)
    }
}

/// `IsControlElementCore` / `IsContentElementCore` (:113-129).
fn yes(_peer: &Peer) -> AutomationResult<bool> {
    Ok(true)
}

/// `GetChildrenCore` (:145-148): none.
fn get_children_core(_peer: &Peer) -> AutomationResult<PeerList> {
    Ok(Vec::new())
}

/// `InvokeImpl` (:151-168).
fn invoke(peer: &Peer) -> AutomationResult<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    super::close_topmost_popup(&owner);
    Ok(())
}

/// `GetFlowsFromCoreImpl` / `GetFlowsToCoreImpl` via `GetLightDismissingPopupAP` (:171-217).
fn light_dismissing_popup_peer(peer: &Peer) -> AutomationResult<PeerList> {
    enabled(peer)?;
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(super::topmost_in_light_dismiss_chain(&owner)
        .and_then(|popup| FrameworkElementAutomationPeer::from_element(&popup))
        .into_iter()
        .collect())
}

/// `PopupRoot::OnCreateAutomationPeer` (PopupRoot_Partial.cpp:11-32).
pub(super) fn on_create_automation_peer(root: &Peer) -> Option<Peer> {
    super::topmost_in_light_dismiss_chain(root)?;
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        root,
        &POPUP_ROOT_AUTOMATION_PEER_VTABLE,
    ))
}
