//! `Microsoft.UI.Xaml.Automation.Peers.ItemsControlAutomationPeer` and
//! `SelectorAutomationPeer`: the peer bases of the selector family (A11Y-01, SC4).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ItemsControlAutomationPeer_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/SelectorAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/ItemsControlAutomationPeer.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/SelectorAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ItemsControlAutomationPeer, Microsoft.UI.Xaml.Automation.Peers.SelectorAutomationPeer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleListView.cs
//!
//! - `ItemsControlAutomationPeer` implements the **ItemContainer** pattern
//!   (`GetPatternCore` returns the peer for `PatternInterface.ItemContainer`, and
//!   `FindItemByProperty` resolves the item at or after `startAfter` whose Name matches and
//!   returns its container's peer — `ItemsControlAutomationPeer_Partial.cpp`). Its **Scroll**
//!   pattern is the peer of the `ScrollViewer` around the items host.
//! - `SelectorAutomationPeer` derives from it and implements the **Selection** pattern
//!   (`GetPatternCore` :55-76 returns the peer when `IsSelectionPatternApplicable`, i.e. a
//!   `ListViewBase` whose `SelectionMode` is not `None`, or any `ListBox`;
//!   `GetSelection` :100-151 returns the selected items' peers; `CanSelectMultiple` :153-169;
//!   `IsSelectionRequired` :171-178 is false; control type `List` :78-86).
//! - The item peers' **SelectionItem** provider (`SelectorItemAutomationPeer_Partial.cpp`)
//!   resolves the parent selector peer as `SelectionContainer` and Select/Add/Remove through the
//!   selector's selection engine.

use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::{
    TYPE_ITEMSCONTROLAUTOMATIONPEER, TYPE_LISTVIEWBASE, TYPE_SCROLLVIEWER,
    TYPE_SELECTORAUTOMATIONPEER,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::automation::uia_pattern_provider::{
    ItemContainerProviderFns, PATTERN_ITEM_CONTAINER, PATTERN_SCROLL, PATTERN_SELECTION,
    PATTERN_SELECTION_ITEM, PatternProviders, SelectionItemProviderFns, SelectionProviderFns,
};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use crate::item_collection::ItemCollection;
use crate::items_control::ItemsControl;
use crate::ModernCollectionBasePanel;
use crate::selectors::selector::{self, SelectionModeKind};
use crate::selectors::selector_item::SelectorItem;
use crate::visual_tree_helper::VisualTreeHelper;

type Peer = Strong<DependencyObject>;
type R<T> = AutomationResult<T>;

/// `AutomationControlType.List`.
const CONTROL_TYPE_LIST: i64 = 8;
/// `AutomationControlType.ListItem`.
pub(crate) const CONTROL_TYPE_LIST_ITEM: i64 = 7;

/// `UIA_NamePropertyId` (the automation Name property) and the internal `NAME` id.
const NAME_PROPERTY_ID: i64 = 30005;
const INTERNAL_NAME_PROPERTY_ID: i64 = 12;

static ITEM_CONTAINER: ItemContainerProviderFns = ItemContainerProviderFns {
    find_item_by_property,
};

static SELECTION: SelectionProviderFns = SelectionProviderFns {
    can_select_multiple,
    get_selection,
    is_selection_required,
};

static SELECTION_ITEM: SelectionItemProviderFns = SelectionItemProviderFns {
    add_to_selection: item_add_to_selection,
    is_selected: item_is_selected,
    remove_from_selection: item_remove_from_selection,
    select: item_select,
    selection_container: item_selection_container,
};

static ITEM_CONTAINER_PATTERNS: PatternProviders = PatternProviders {
    item_container: Some(&ITEM_CONTAINER),
    ..PatternProviders::NONE
};

static SELECTION_PATTERNS: PatternProviders = PatternProviders {
    selection: Some(&SELECTION),
    ..PatternProviders::NONE
};

pub(crate) static SELECTION_ITEM_PATTERNS: PatternProviders = PatternProviders {
    selection_item: Some(&SELECTION_ITEM),
    ..PatternProviders::NONE
};

static ITEMS_CONTROL_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(items_control_get_pattern_core),
    patterns: Some(&ITEM_CONTAINER_PATTERNS),
    ..AutomationPeerOverrides::NONE
};

pub(crate) static ITEMS_CONTROL_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMSCONTROLAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&ITEMS_CONTROL_OVERRIDES),
    ..ClassVTable::EMPTY
};

static SELECTOR_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(selector_get_pattern_core),
    get_automation_control_type_core: Some(selector_control_type),
    patterns: Some(&SELECTION_PATTERNS),
    ..AutomationPeerOverrides::NONE
};

pub(crate) static SELECTOR_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SELECTORAUTOMATIONPEER),
    base: Some(&ITEMS_CONTROL_AUTOMATION_PEER_VTABLE),
    overrides: Some(&SELECTOR_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `ItemsControlAutomationPeer::GetPatternCore` (ItemsControlAutomationPeer_Partial.cpp:122-195):
/// ItemContainer, and Scroll from the `ScrollViewer` between the items host and the owner.
fn items_control_get_pattern_core(peer: &Peer, pattern: i64) -> R<Option<Peer>> {
    if pattern == PATTERN_SCROLL {
        let owner = FrameworkElementAutomationPeer::owner(peer)?;
        let mut current = ItemsControl::items_panel_root(&owner);
        while let Some(element) = current.filter(|element| !element.ptr_eq(&owner)) {
            if is_assignable_from(TypeIndex(TYPE_SCROLLVIEWER), element.type_index()) {
                return Ok(FrameworkElementAutomationPeer::create_peer_for_element(&element));
            }
            current = VisualTreeHelper::get_parent(&element);
        }
        return Ok(None);
    }
    Ok((pattern == PATTERN_ITEM_CONTAINER).then(|| peer.clone()))
}

/// `ItemsControlAutomationPeer::FindItemByPropertyImpl`: the peer of the first item at or after
/// `start_after` whose Name equals `value`.
fn find_item_by_property(
    peer: &Peer,
    start_after: Option<&Peer>,
    property_id: i64,
    value: &str,
) -> R<Option<Peer>> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    if property_id != NAME_PROPERTY_ID && property_id != INTERNAL_NAME_PROPERTY_ID {
        return Ok(None);
    }
    let start = start_after
        .and_then(|after| FrameworkElementAutomationPeer::owner(after).ok())
        .and_then(|element| {
            let index = ItemsControl::index_from_container(&owner, &element);
            (index >= 0).then_some(index as usize + 1)
        })
        .unwrap_or(0);
    for (index, item) in selector::item_values(&owner).iter().enumerate().skip(start) {
        let name = match item {
            Value::Str(text) => text.to_string(),
            Value::I32(number) => number.to_string(),
            Value::I64(number) => number.to_string(),
            Value::F64(number) => number.to_string(),
            Value::Object(object) => {
                let container_peer = FrameworkElementAutomationPeer::from_element(object);
                container_peer
                    .and_then(|peer| AutomationPeer::get_name(&peer).ok())
                    .unwrap_or_default()
            }
            _ => String::new(),
        };
        if name == value
            && let Some(container) = ItemsControl::container_from_index(&owner, index as u32)
        {
            return Ok(FrameworkElementAutomationPeer::from_element(&container));
        }
    }
    Ok(None)
}

/// `Selector::IsSelectionPatternApplicable` (ListViewBase_Partial_Selection.cpp:534-536):
/// `ListViewBase` with `SelectionMode.None` has no Selection pattern; `ListBox` always does.
pub(crate) fn selection_pattern_applicable(owner: &DependencyObject) -> bool {
    if is_assignable_from(TypeIndex(TYPE_LISTVIEWBASE), owner.type_index()) {
        selector::selection_mode(owner) != SelectionModeKind::None
    } else {
        true
    }
}

/// `SelectorAutomationPeer::GetPatternCore` (:55-76).
pub(crate) fn selector_get_pattern_core(peer: &Peer, pattern: i64) -> R<Option<Peer>> {
    if pattern == PATTERN_SELECTION {
        let owner = FrameworkElementAutomationPeer::owner(peer)?;
        if selection_pattern_applicable(&owner) {
            return Ok(Some(peer.clone()));
        }
        return Ok(None);
    }
    items_control_get_pattern_core(peer, pattern)
}

/// `SelectorAutomationPeer::GetAutomationControlTypeCore` (:78-86).
fn selector_control_type(_peer: &Peer) -> R<i64> {
    Ok(CONTROL_TYPE_LIST)
}

/// `SelectorAutomationPeer::get_CanSelectMultipleImpl` (:153-169).
fn can_select_multiple(peer: &Peer) -> R<bool> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(matches!(
        selector::selection_mode(&owner),
        SelectionModeKind::Multiple | SelectionModeKind::Extended
    ))
}

/// `SelectorAutomationPeer::GetSelectionImpl` (:100-151): the selected items' container peers.
fn get_selection(peer: &Peer) -> R<Vec<Peer>> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let mut selected = Vec::new();
    for index in selector::selected_indices(&owner) {
        if let Some(container) = ItemsControl::container_from_index(&owner, index as u32)
            && let Some(peer) = FrameworkElementAutomationPeer::create_peer_for_element(&container)
        {
            selected.push(peer);
        }
    }
    Ok(selected)
}

/// `SelectorAutomationPeer::get_IsSelectionRequiredImpl` (:171-178).
fn is_selection_required(_peer: &Peer) -> R<bool> {
    Ok(false)
}

/// `SelectorItemAutomationPeer::GetPatternCore`: SelectionItem when the parent selector has
/// the Selection pattern.
pub(crate) fn item_get_pattern_core(peer: &Peer, pattern: i64) -> R<Option<Peer>> {
    if pattern != PATTERN_SELECTION_ITEM {
        return Ok(None);
    }
    let owner = item_owner(peer)?;
    let Some(selector) = selector::parent_selector(&owner) else {
        return Ok(None);
    };
    Ok(selection_pattern_applicable(&selector).then(|| peer.clone()))
}

fn item_owner(peer: &Peer) -> R<Strong<DependencyObject>> {
    FrameworkElementAutomationPeer::owner(peer)
}

fn item_index(peer: &Peer) -> R<(Strong<DependencyObject>, usize)> {
    let owner = item_owner(peer)?;
    let selector = selector::parent_selector(&owner).ok_or(AutomationError::ElementNotAvailable)?;
    let index = ItemsControl::index_from_container(&selector, &owner);
    if index < 0 {
        return Err(AutomationError::ElementNotAvailable);
    }
    Ok((selector, index as usize))
}

/// WinUI ItemAutomationPeer_Partial.cpp:869-965 and ItemsControlAutomationPeer_Partial.cpp:1011-1110.
/// The container peer also plays the item peer here. Read the current mapping on each query:
/// a recycled container can change indices or lose its index without changing its peer.
fn item_set(peer: &Peer) -> (i32, i32) {
    let Ok((list, index)) = item_index(peer) else {
        return (-1, -1);
    };
    if !ItemsControl::is_grouping(&list) {
        return (index as i32 + 1, ItemCollection::size(&ItemsControl::items(&list)) as i32);
    }
    if let Some(panel) = ItemsControl::items_panel_root(&list)
        && ModernCollectionBasePanel::is_modern_collection_base_panel(&panel)
    {
        let (_, within, count) =
            ModernCollectionBasePanel::get_group_information_from_item_index(&panel, index as i32);
        if within >= 0 {
            return (within + 1, count);
        }
    }
    (-1, -1)
}

pub(crate) fn item_position_in_set(peer: &Peer) -> R<i32> {
    let position = FrameworkElementAutomationPeer::get_position_in_set_core(peer)?;
    Ok(if position == -1 { item_set(peer).0 } else { position })
}

pub(crate) fn item_size_of_set(peer: &Peer) -> R<i32> {
    let size = FrameworkElementAutomationPeer::get_size_of_set_core(peer)?;
    Ok(if size == -1 { item_set(peer).1 } else { size })
}

pub(crate) fn item_level(peer: &Peer) -> R<i32> {
    let level = FrameworkElementAutomationPeer::get_level_core(peer)?;
    if level == -1 && item_index(peer).is_ok_and(|(list, _)| ItemsControl::is_grouping(&list)) {
        return Ok(2);
    }
    Ok(level)
}

/// `SelectorItemAutomationPeer::IsSelectedImpl`.
pub(crate) fn item_is_selected(peer: &Peer) -> R<bool> {
    let owner = item_owner(peer)?;
    Ok(SelectorItem::is_selected(&owner))
}

/// `SelectorItemAutomationPeer::SelectImpl`.
fn item_select(peer: &Peer) -> R<()> {
    let (selector, index) = item_index(peer)?;
    if selector::selection_mode(&selector) == SelectionModeKind::None {
        return Err(AutomationError::InvalidOperation);
    }
    selector::request_set_index(&selector, index as i32);
    Ok(())
}

/// `SelectorItemAutomationPeer::AddToSelectionImpl`.
pub(crate) fn item_add_to_selection(peer: &Peer) -> R<()> {
    let (selector, index) = item_index(peer)?;
    if matches!(
        selector::selection_mode(&selector),
        SelectionModeKind::None | SelectionModeKind::Single
    ) {
        return Err(AutomationError::InvalidOperation);
    }
    if !selector::selected_indices(&selector).contains(&index) {
        selector::request_toggle(&selector, index);
    }
    Ok(())
}

/// `SelectorItemAutomationPeer::RemoveFromSelectionImpl`.
pub(crate) fn item_remove_from_selection(peer: &Peer) -> R<()> {
    let (selector, index) = item_index(peer)?;
    if selector::selected_indices(&selector).contains(&index) {
        selector::request_toggle(&selector, index);
    }
    Ok(())
}

/// `SelectorItemAutomationPeer::get_SelectionContainerImpl`.
pub(crate) fn item_selection_container(peer: &Peer) -> R<Option<Peer>> {
    let owner = item_owner(peer)?;
    Ok(selector::parent_selector(&owner)
        .and_then(|selector| FrameworkElementAutomationPeer::from_element(&selector)))
}

/// Entry points for `ItemsControlAutomationPeer`.
pub struct ItemsControlAutomationPeer;

impl ItemsControlAutomationPeer {
    /// The class vtable, the base of the selector peers.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEMS_CONTROL_AUTOMATION_PEER_VTABLE
    }
}

/// Entry points for `SelectorAutomationPeer`.
pub struct SelectorAutomationPeer;

impl SelectorAutomationPeer {
    /// The class vtable, the base of the ListBox/ListViewBase peers.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SELECTOR_AUTOMATION_PEER_VTABLE
    }
}
