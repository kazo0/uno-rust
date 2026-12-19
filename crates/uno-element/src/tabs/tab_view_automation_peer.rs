//! `Microsoft.UI.Xaml.Automation.Peers.TabViewAutomationPeer`: the peer `TabView.
//! OnCreateAutomationPeer` returns, with the Selection pattern (CTRL-04, SC4).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/TabView/TabViewAutomationPeer.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TabView/TabViewAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.TabViewAutomationPeer
//!
//! `GetPatternCore` returns the peer for `PatternInterface.Selection` (:24-31); the control
//! type is `AutomationControlType.Tab` (:40-44); `CanSelectMultiple` is false, `IsSelectionRequired`
//! true and `GetSelection` returns the selected `TabViewItem`'s peer (:46-73). The constructor
//! needs an owner, so the type is not registered for activation by name (07-10 rule).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_TABVIEWAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::uia_pattern_provider::{
    PATTERN_SELECTION, PatternProviders, SelectionProviderFns,
};
use crate::automation::{
    AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use crate::tabs::tab_view::TabView;

/// `AutomationControlType.Tab`.
const CONTROL_TYPE_TAB: i64 = 18;

static SELECTION: SelectionProviderFns = SelectionProviderFns {
    can_select_multiple,
    get_selection,
    is_selection_required,
};

static PATTERNS: PatternProviders = PatternProviders {
    selection: Some(&SELECTION),
    ..PatternProviders::NONE
};

static TAB_VIEW_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static TAB_VIEW_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TABVIEWAUTOMATIONPEER),
    base: Some(&FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&TAB_VIEW_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (TabViewAutomationPeer.cpp:24-31).
fn get_pattern_core(
    peer: &Strong<DependencyObject>,
    pattern: i64,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_SELECTION).then(|| peer.clone()))
}

/// `GetClassNameCore` (TabViewAutomationPeer.cpp:33-38).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("TabView".to_owned())
}

/// `GetAutomationControlTypeCore` (TabViewAutomationPeer.cpp:40-44).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_TAB)
}

/// `CanSelectMultiple` (TabViewAutomationPeer.cpp:46-49).
fn can_select_multiple(_peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    Ok(false)
}

/// `IsSelectionRequired` (TabViewAutomationPeer.cpp:51-54).
fn is_selection_required(_peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    Ok(true)
}

/// `GetSelection` (TabViewAutomationPeer.cpp:56-73): the selected tab's peer.
fn get_selection(peer: &Strong<DependencyObject>) -> AutomationResult<Vec<Strong<DependencyObject>>> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let selected = TabView::container_from_index(&owner, TabView::selected_index(&owner));
    Ok(selected
        .and_then(|item| FrameworkElementAutomationPeer::create_peer_for_element(&item))
        .into_iter()
        .collect())
}

/// `TabView::OnCreateAutomationPeer` (TabView.cpp:1400-1403).
pub(super) fn on_create_automation_peer(
    tab_view: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        tab_view,
        &TAB_VIEW_AUTOMATION_PEER_VTABLE,
    ))
}
