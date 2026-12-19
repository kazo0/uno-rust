//! `Microsoft.UI.Xaml.Automation.Peers.NavigationViewAutomationPeer`: the peer
//! `NavigationView.OnCreateAutomationPeer` returns, with the Selection pattern (CTRL-03, SC4).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationViewAutomationPeer.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationViewAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.NavigationViewAutomationPeer
//!
//! `GetPatternCore` returns the peer itself for `PatternInterface.Selection` (:19-26);
//! `CanSelectMultiple` is false and `IsSelectionRequired` false (:28-36); `GetSelection`
//! (:38-50) returns the selected container's peer when one is selected. The peer's children come
//! from the base `FrameworkElementAutomationPeer::GetChildrenCore` walk (the realized item
//! peers). The constructor needs an owner, so the type is not registered for activation by name
//! (07-10 rule). The peer holds its owner weakly through the base peer.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_NAVIGATIONVIEWAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::uia_pattern_provider::{
    PATTERN_SELECTION, PatternProviders, SelectionProviderFns,
};
use crate::automation::{
    AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use crate::navigation::navigation_view;

static SELECTION: SelectionProviderFns = SelectionProviderFns {
    can_select_multiple,
    get_selection,
    is_selection_required,
};

static PATTERNS: PatternProviders = PatternProviders {
    selection: Some(&SELECTION),
    ..PatternProviders::NONE
};

static NAVIGATION_VIEW_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides =
    AutomationPeerOverrides {
        get_pattern_core: Some(get_pattern_core),
        patterns: Some(&PATTERNS),
        ..AutomationPeerOverrides::NONE
    };

static NAVIGATION_VIEW_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NAVIGATIONVIEWAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&NAVIGATION_VIEW_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (NavigationViewAutomationPeer.cpp:19-26).
fn get_pattern_core(
    peer: &Strong<DependencyObject>,
    pattern: i64,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_SELECTION).then(|| peer.clone()))
}

/// `CanSelectMultiple` (:28-31).
fn can_select_multiple(_peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    Ok(false)
}

/// `IsSelectionRequired` (:33-36).
fn is_selection_required(_peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    Ok(false)
}

/// `GetSelection` (:38-50): the selected container's peer, or none.
fn get_selection(peer: &Strong<DependencyObject>) -> AutomationResult<Vec<Strong<DependencyObject>>> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(navigation_view::selected_container(&owner)
        .and_then(|container| FrameworkElementAutomationPeer::create_peer_for_element(&container))
        .into_iter()
        .collect())
}

/// `NavigationView::OnCreateAutomationPeer` (NavigationView_Partial.cpp).
pub(crate) fn on_create_automation_peer(
    nav: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        nav,
        &NAVIGATION_VIEW_AUTOMATION_PEER_VTABLE,
    ))
}

/// Entry points for `Microsoft.UI.Xaml.Automation.Peers.NavigationViewAutomationPeer`.
pub struct NavigationViewAutomationPeer;

impl NavigationViewAutomationPeer {
    /// Creates the peer for `nav`.
    pub fn create(nav: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        FrameworkElementAutomationPeer::create_with_vtable(nav, &NAVIGATION_VIEW_AUTOMATION_PEER_VTABLE)
    }
}
