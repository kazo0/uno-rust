//! `Microsoft.UI.Xaml.Automation.Peers.TabViewItemAutomationPeer`: the peer `TabViewItem.
//! OnCreateAutomationPeer` returns, with the SelectionItem and Invoke patterns (CTRL-04, SC4).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/TabView/TabViewItemAutomationPeer.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TabView/TabViewItemAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.TabViewItemAutomationPeer
//!
//! `GetPatternCore` returns the peer for `PatternInterface.SelectionItem` (:25-32);
//! `GetClassNameCore` is `"TabViewItem"` (:34-39), the control type `TabItem` (:41-45), and
//! `GetNameCore` falls back to the `Header`'s string representation (:47-62). `IsSelected` reads
//! the item's `IsSelected` (:64-73); `SelectionContainer` is the parent `TabView`'s peer
//! (:75-88); `AddToSelection`/`Select` select the tab (:90-109) and `RemoveFromSelection` is a
//! no-op (:95-99, a TabView cannot be left without a selection). The plan's CTRL-04 truth also
//! asks the peer to expose the Invoke pattern; `Invoke` selects the tab like `Select`.
//!
//! The model base `ListViewItemAutomationPeer` arrives with 08-07, so this wave chains to
//! `FrameworkElementAutomationPeer`; the peer holds its owner weakly through the base peer.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_SELECTORITEM_ISSELECTED, PROP_TABVIEWITEM_HEADER, TYPE_TABVIEWITEMAUTOMATIONPEER,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::automation::uia_pattern_provider::{
    InvokeProviderFns, PATTERN_INVOKE, PATTERN_SELECTION_ITEM, PatternProviders,
    SelectionItemProviderFns,
};
use crate::automation::{
    AutomationError, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use crate::selectors::selector_automation_peer::{item_level, item_position_in_set, item_size_of_set};
use crate::tabs::tab_view_item::TabViewItem;

/// `AutomationControlType.TabItem`.
const CONTROL_TYPE_TAB_ITEM: i64 = 19;

static INVOKE: InvokeProviderFns = InvokeProviderFns { invoke };

static SELECTION_ITEM: SelectionItemProviderFns = SelectionItemProviderFns {
    add_to_selection,
    is_selected,
    remove_from_selection,
    select,
    selection_container,
};

static PATTERNS: PatternProviders = PatternProviders {
    invoke: Some(&INVOKE),
    selection_item: Some(&SELECTION_ITEM),
    ..PatternProviders::NONE
};

static TAB_VIEW_ITEM_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides =
    AutomationPeerOverrides {
        get_pattern_core: Some(get_pattern_core),
        get_position_in_set_core: Some(item_position_in_set),
        get_size_of_set_core: Some(item_size_of_set),
        get_level_core: Some(item_level),
        get_class_name_core: Some(get_class_name_core),
        get_automation_control_type_core: Some(get_automation_control_type_core),
        get_name_core: Some(get_name_core),
        patterns: Some(&PATTERNS),
        ..AutomationPeerOverrides::NONE
    };

static TAB_VIEW_ITEM_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TABVIEWITEMAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&TAB_VIEW_ITEM_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (TabViewItemAutomationPeer.cpp:25-32).
fn get_pattern_core(
    peer: &Strong<DependencyObject>,
    pattern: i64,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_SELECTION_ITEM || pattern == PATTERN_INVOKE).then(|| peer.clone()))
}

/// `GetClassNameCore` (TabViewItemAutomationPeer.cpp:34-39).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("TabViewItem".to_owned())
}

/// `GetAutomationControlTypeCore` (TabViewItemAutomationPeer.cpp:41-45).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_TAB_ITEM)
}

/// `GetNameCore` (TabViewItemAutomationPeer.cpp:47-62): the base name, else the header's string
/// representation.
fn get_name_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let name = FrameworkElementAutomationPeer::get_name_core(peer)?;
    if !name.is_empty() {
        return Ok(name);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(match owner.get_value(PropertyIndex(PROP_TABVIEWITEM_HEADER)) {
        Value::Str(text) => text.to_string(),
        Value::F64(value) => value.to_string(),
        Value::I32(value) => value.to_string(),
        Value::I64(value) => value.to_string(),
        Value::Bool(value) => value.to_string(),
        _ => String::new(),
    })
}

/// `IsSelected` (TabViewItemAutomationPeer.cpp:64-73).
fn is_selected(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(TabViewItem::is_selected(&owner))
}

/// `SelectionContainer` (TabViewItemAutomationPeer.cpp:75-88): the parent TabView's peer.
fn selection_container(
    peer: &Strong<DependencyObject>,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(TabViewItem::parent_tab_view(&owner)
        .and_then(|tab_view| FrameworkElementAutomationPeer::create_peer_for_element(&tab_view)))
}

/// `AddToSelection` (TabViewItemAutomationPeer.cpp:90-93).
fn add_to_selection(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    select(peer)
}

/// `RemoveFromSelection` (TabViewItemAutomationPeer.cpp:95-99): a TabView cannot be left
/// without a selection.
fn remove_from_selection(_peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    Ok(())
}

/// `Select` (TabViewItemAutomationPeer.cpp:101-109).
fn select(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    owner
        .set_value(PropertyIndex(PROP_SELECTORITEM_ISSELECTED), Value::Bool(true))
        .map_err(|_| AutomationError::InvalidOperation)
}

/// `Invoke`: selects the tab (the plan's CTRL-04 truth lists Invoke alongside SelectionItem).
fn invoke(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    select(peer)
}

/// `TabViewItem::OnCreateAutomationPeer` (TabViewItem.cpp:203-206).
pub(super) fn on_create_automation_peer(
    item: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        item,
        &TAB_VIEW_ITEM_AUTOMATION_PEER_VTABLE,
    ))
}
