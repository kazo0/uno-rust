//! `Microsoft.UI.Xaml.Automation.Peers.NavigationViewItemAutomationPeer`: the peer
//! `NavigationViewItem.OnCreateAutomationPeer` returns, with the SelectionItem, ExpandCollapse
//! and Invoke patterns (CTRL-03, SC4).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationViewItemAutomationPeer.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationViewItemAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.NavigationViewItemAutomationPeer
//!
//! `GetNameCore` (:18-42): the base name, else the item's `Content` string, else the
//! `NavigationViewItem` resource default. `GetPatternCore` (:44-57) returns the peer for
//! `PatternInterface.SelectionItem`, for `ExpandCollapse` only when the item has children, and
//! for `Invoke` (the CTRL-03 truth asks the peer to report Invoke as well; WinUI's
//! `GetPatternCore` omits it because of microsoft/microsoft-ui-xaml#2702 while its peer still
//! implements `IInvokeProvider`, and this port follows the plan truth like
//! `TabViewItemAutomationPeer`). `GetClassNameCore` is `"NavigationViewItem"`; the control type
//! is `TabItem` in top mode and `ListItem` in the left pane (:59-79). `GetPositionInSetCore`/
//! `GetSizeOfSetCore` walk the parent repeater's realized items, resetting on headers (:81-85,
//! :291-342); `GetLevelCore` is the item's depth + 1 (:87-107). `Invoke` (:109-124) invokes the
//! owning NavigationView's item (the settings item goes through the same entry).
//! `ExpandCollapseState` is the item's `IsExpanded` (:126-140); `Expand`/`Collapse` (:142-166)
//! set it and raise the `ExpandCollapseState` property change. `IsSelected` is `IsSelected`
//! (:344-354); `SelectionContainer` is the owning NavigationView's peer (:356-370); `Select`/
//! `AddToSelection` invoke and select (:372-399); `RemoveFromSelection` clears `IsSelected`.
//! The peer holds its owner weakly through the base peer.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_CONTENTCONTROL_CONTENT, PROP_UIELEMENT_VISIBILITY, TYPE_ITEMSREPEATER,
    TYPE_NAVIGATIONVIEWITEM, TYPE_NAVIGATIONVIEWITEMAUTOMATIONPEER,
    TYPE_NAVIGATIONVIEWITEMHEADER,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::automation::automation_event_sink::{EVENT_PROPERTY_CHANGED, automation_property};
use crate::automation::uia_pattern_provider::{
    ExpandCollapseProviderFns, InvokeProviderFns, PATTERN_EXPAND_COLLAPSE, PATTERN_INVOKE,
    PATTERN_SELECTION_ITEM, PatternProviders, SelectionItemProviderFns,
};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult,
    FrameworkElementAutomationPeer,
};
use crate::navigation::navigation_view;
use crate::navigation::navigation_view_item::NavigationViewItem;
use crate::navigation::navigation_view_item_base::{
    NavigationViewItemBase, POSITION_LEFT_FOOTER, POSITION_LEFT_NAV,
};
use crate::repeater::ItemsRepeater;
use crate::repeater::items_source_view::ItemsSourceView;

/// `AutomationControlType.ListItem` / `AutomationControlType.TabItem`.
const CONTROL_TYPE_LIST_ITEM: i64 = 7;
const CONTROL_TYPE_TAB_ITEM: i64 = 19;
/// `ExpandCollapseState.Collapsed` / `Expanded`.
const EXPAND_COLLAPSE_COLLAPSED: i64 = 0;
const EXPAND_COLLAPSE_EXPANDED: i64 = 1;
/// `NavigationViewItemDefaultControlName` (en-us Resources.resw).
const DEFAULT_CONTROL_NAME: &str = "NavigationViewItem";

static INVOKE: InvokeProviderFns = InvokeProviderFns { invoke };

static SELECTION_ITEM: SelectionItemProviderFns = SelectionItemProviderFns {
    add_to_selection,
    is_selected,
    remove_from_selection,
    select,
    selection_container,
};

static EXPAND_COLLAPSE: ExpandCollapseProviderFns = ExpandCollapseProviderFns {
    collapse,
    expand,
    expand_collapse_state,
};

static PATTERNS: PatternProviders = PatternProviders {
    invoke: Some(&INVOKE),
    selection_item: Some(&SELECTION_ITEM),
    expand_collapse: Some(&EXPAND_COLLAPSE),
    ..PatternProviders::NONE
};

static NAVIGATION_VIEW_ITEM_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides =
    AutomationPeerOverrides {
        get_name_core: Some(get_name_core),
        get_pattern_core: Some(get_pattern_core),
        get_class_name_core: Some(get_class_name_core),
        get_automation_control_type_core: Some(get_automation_control_type_core),
        get_position_in_set_core: Some(get_position_in_set_core),
        get_size_of_set_core: Some(get_size_of_set_core),
        get_level_core: Some(get_level_core),
        patterns: Some(&PATTERNS),
        ..AutomationPeerOverrides::NONE
    };

static NAVIGATION_VIEW_ITEM_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NAVIGATIONVIEWITEMAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&NAVIGATION_VIEW_ITEM_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetNameCore` (NavigationViewItemAutomationPeer.cpp:18-42).
fn get_name_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let name = FrameworkElementAutomationPeer::get_name_core(peer)?;
    if !name.is_empty() {
        return Ok(name);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let content = match owner.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT)) {
        Value::Str(text) => text.to_string(),
        Value::F64(value) => value.to_string(),
        Value::I32(value) => value.to_string(),
        Value::I64(value) => value.to_string(),
        Value::Bool(value) => value.to_string(),
        _ => String::new(),
    };
    if !content.is_empty() {
        return Ok(content);
    }
    Ok(DEFAULT_CONTROL_NAME.to_owned())
}

/// `GetPatternCore` (:44-57).
fn get_pattern_core(
    peer: &Strong<DependencyObject>,
    pattern: i64,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    if pattern == PATTERN_SELECTION_ITEM || pattern == PATTERN_INVOKE {
        return Ok(Some(peer.clone()));
    }
    if pattern == PATTERN_EXPAND_COLLAPSE {
        let owner = FrameworkElementAutomationPeer::owner(peer)?;
        if NavigationViewItem::has_children(&owner) {
            return Ok(Some(peer.clone()));
        }
    }
    Ok(None)
}

/// `GetClassNameCore` (:59-62).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("NavigationViewItem".to_owned())
}

/// `GetAutomationControlTypeCore` (:64-79).
fn get_automation_control_type_core(peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let position = NavigationViewItemBase::position(&owner);
    Ok(if position == POSITION_LEFT_NAV || position == POSITION_LEFT_FOOTER {
        CONTROL_TYPE_LIST_ITEM
    } else {
        CONTROL_TYPE_TAB_ITEM
    })
}

/// The nearest ancestor `ItemsRepeater` of `element` (`GetParentItemsRepeater`, :268-281).
fn parent_items_repeater(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let mut current = element.parent();
    while let Some(node) = current {
        if is_assignable_from(TypeIndex(TYPE_ITEMSREPEATER), node.type_index()) {
            return Some(node);
        }
        current = node.parent();
    }
    None
}

/// `GetPositionOrSetCountHelper` (:291-342).
fn position_or_set_count(peer: &Strong<DependencyObject>, size: bool) -> AutomationResult<i32> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let Some(repeater) = parent_items_repeater(&owner) else {
        return Ok(0);
    };
    let Some(view) = ItemsRepeater::items_source_view(&repeater) else {
        return Ok(0);
    };
    let count = ItemsSourceView::count(&view);
    let mut value = 0;
    let mut found = false;
    for index in 0..count {
        let Some(child) = ItemsRepeater::try_get_element(&repeater, index) else {
            continue;
        };
        if is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMHEADER), child.type_index()) {
            if size && found {
                break;
            }
            value = 0;
        } else if is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEM), child.type_index())
            && !matches!(child.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(1))
        {
            value += 1;
            let child_peer = FrameworkElementAutomationPeer::create_peer_for_element(&child);
            if child_peer.as_ref().is_some_and(|child_peer| child_peer.ptr_eq(peer)) {
                if !size {
                    break;
                }
                found = true;
            }
        }
    }
    Ok(value)
}

/// `GetPositionInSetCore` (:81-85).
fn get_position_in_set_core(peer: &Strong<DependencyObject>) -> AutomationResult<i32> {
    position_or_set_count(peer, false)
}

/// `GetSizeOfSetCore` (:87-91).
fn get_size_of_set_core(peer: &Strong<DependencyObject>) -> AutomationResult<i32> {
    position_or_set_count(peer, true)
}

/// `GetLevelCore` (:93-107): `1` for a top-level item, else the nesting depth + 1.
fn get_level_core(peer: &Strong<DependencyObject>) -> AutomationResult<i32> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(NavigationViewItemBase::depth(&owner) + 1)
}

fn parent_navigation_view(
    peer: &Strong<DependencyObject>,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(NavigationViewItemBase::navigation_view(&owner))
}

/// `Invoke` (:109-124): invokes the owning NavigationView's item.
fn invoke(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let Some(nav) = parent_navigation_view(peer)? else {
        return Ok(());
    };
    if !AutomationPeer::is_enabled(peer)? {
        return Err(AutomationError::ElementNotEnabled);
    }
    navigation_view::on_item_clicked(&nav, &owner);
    Ok(())
}

/// `ExpandCollapseState` (:126-140).
fn expand_collapse_state(peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(if NavigationViewItem::is_expanded(&owner) {
        EXPAND_COLLAPSE_EXPANDED
    } else {
        EXPAND_COLLAPSE_COLLAPSED
    })
}

fn raise_expand_collapse_automation_event(peer: &Strong<DependencyObject>, new_state: i64) {
    if !AutomationPeer::listener_exists(EVENT_PROPERTY_CHANGED) {
        return;
    }
    let old_state = if new_state == EXPAND_COLLAPSE_EXPANDED {
        EXPAND_COLLAPSE_COLLAPSED
    } else {
        EXPAND_COLLAPSE_EXPANDED
    };
    AutomationPeer::raise_property_changed_event(
        peer,
        automation_property::EXPAND_COLLAPSE_STATE,
        &Value::Enum(old_state),
        &Value::Enum(new_state),
    );
}

/// `Collapse` (:142-150).
fn collapse(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let _ = NavigationViewItem::set_is_expanded(&owner, false);
    raise_expand_collapse_automation_event(peer, EXPAND_COLLAPSE_COLLAPSED);
    Ok(())
}

/// `Expand` (:152-160).
fn expand(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let _ = NavigationViewItem::set_is_expanded(&owner, true);
    raise_expand_collapse_automation_event(peer, EXPAND_COLLAPSE_EXPANDED);
    Ok(())
}

/// `IsSelected` (:344-354).
fn is_selected(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(NavigationViewItemBase::is_selected(&owner))
}

/// `SelectionContainer` (:356-370): the owning NavigationView's peer.
fn selection_container(
    peer: &Strong<DependencyObject>,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok(parent_navigation_view(peer)?
        .and_then(|nav| FrameworkElementAutomationPeer::create_peer_for_element(&nav)))
}

/// `ChangeSelection` (:372-399): selecting invokes the item like a user click, then sets
/// `IsSelected`.
fn change_selection(peer: &Strong<DependencyObject>, selected: bool) -> AutomationResult<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    if !AutomationPeer::is_enabled(peer)? {
        return Err(AutomationError::ElementNotEnabled);
    }
    if selected {
        invoke(peer)?;
    }
    let _ = owner.set_value(
        PropertyIndex(uno_meta::tables::PROP_NAVIGATIONVIEWITEMBASE_ISSELECTED),
        Value::Bool(selected),
    );
    Ok(())
}

/// `AddToSelection` (:372-375).
fn add_to_selection(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    change_selection(peer, true)
}

/// `Select` (:377-380).
fn select(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    change_selection(peer, true)
}

/// `RemoveFromSelection` (:382-385).
fn remove_from_selection(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    change_selection(peer, false)
}

/// `NavigationViewItem::OnCreateAutomationPeer`.
pub(crate) fn on_create_automation_peer(
    item: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        item,
        &NAVIGATION_VIEW_ITEM_AUTOMATION_PEER_VTABLE,
    ))
}

/// Entry points for `Microsoft.UI.Xaml.Automation.Peers.NavigationViewItemAutomationPeer`.
pub struct NavigationViewItemAutomationPeer;

impl NavigationViewItemAutomationPeer {
    /// Creates the peer for `item`.
    pub fn create(item: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        FrameworkElementAutomationPeer::create_with_vtable(
            item,
            &NAVIGATION_VIEW_ITEM_AUTOMATION_PEER_VTABLE,
        )
    }
}
