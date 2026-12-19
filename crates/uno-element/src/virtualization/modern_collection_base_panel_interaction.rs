//! `ModernCollectionBasePanel` ListViewBase interaction: keyboard navigation targets and item
//! reorder (Phase 7 D-23 carry-over, CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_Interaction_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_ICTCP_Partial.cpp (NotifyOfItemsReordered, reorder transition context)
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewBase_Partial_Reorder.cpp (ReorderItemsTo, OnKeyboardReorder)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListViewBase/ListViewBase.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListViewBase.cs
//!
//! Ported:
//! - `SupportsKeyNavigationAction` (Interaction_Partial.cpp:19-27): every action.
//! - `GetTargetIndexFromNavigationAction` (:29-155): `First`/`Last`, `Next`/`Previous` by page
//!   (`GetTargetIndexFromNavigationActionByPage` :222-426: the last/first fully visible item,
//!   then one viewport further), and `Left`/`Right`/`Up`/`Down` with the no-wrap check on the
//!   containers' bounds. The arrow targets come from the realised containers' arranged bounds
//!   (the nearest container on the next line in that direction) rather than from the layout
//!   strategy's `GetTargetIndexFromNavigationAction`, which the port's strategies do not carry
//!   yet; for a stacking or wrapping layout both answer the same container.
//! - `ReorderItemsTo` (Reorder.cpp:1427-1552): moves the reordered items (remove + insert,
//!   reverse index order) in `ItemsSource` when it is set, else in `Items`, keeps a moved item
//!   selected and tracks an index across the move; `OnKeyboardReorder` (:1861-1970): the
//!   focused item moves one position and keeps keyboard focus. Indices are validated against
//!   the current collection (T-08-11): an out-of-range source or insert index is refused with a
//!   typed [`ReorderError`] and changes nothing.
//! - `NotifyOfItemsReordered` (ICTCP_Partial.cpp:79-84) and the reorder transition context
//!   (`GetChildTransitionContext` :17-77, :238-300): a single moved item asks for
//!   `SingleReorderList`, several for `MultipleReorderList`.
//!
//! Not ported: the pointer drag-and-drop gesture (`OnDragGesture`/`OnDragOver`/`OnDrop` with a
//! `DataPackage`, drop indicators and edge auto-scroll) — the port has no drag-and-drop service
//! (v2 TREE-10); `CanReorderItems` reorders through the keyboard and [`reorder_items_to`].
//!
//! No borrow is held across the collection mutation or the selection change (ADR 0003).

use std::cell::RefCell;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_ITEMSCONTROL_ITEMSSOURCE, PROP_LISTVIEWBASE_CANREORDERITEMS};
use uno_props::{DependencyObject, Value};
use uno_types::RectF;

use crate::focus_events::FocusState;
use crate::item_collection::ItemCollection;
use crate::items_control::ItemsControl;
use crate::selectors::selector;
use crate::ui_element::UIElement;

/// `KeyNavigationAction` (the subset the panel answers).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyNavigationAction {
    Previous,
    Next,
    First,
    Last,
    Left,
    Right,
    Up,
    Down,
}

/// `KeyboardReorderDirection`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardReorderDirection {
    ToLowerIndex,
    ToHigherIndex,
}

/// Why a reorder was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReorderError {
    /// `CanReorderItems` is false.
    ReorderDisabled,
    /// A reordered index is not in the collection.
    SourceOutOfRange,
    /// The insert index is past the end of the collection.
    InsertOutOfRange,
    /// The items collection cannot be mutated (an `ItemsSource` that is not a vector).
    ReadOnlySource,
}

/// The transition context the panel reports for its next child transition
/// (`ThemeTransitionContext`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionContext {
    None,
    SingleReorderList,
    MultipleReorderList,
}

thread_local! {
    /// `m_itemsReorderedCount` per items host (ICTCP_Partial.cpp:79-84), keyed weakly.
    static REORDERED: RefCell<Vec<(Weak<DependencyObject>, usize, u32)>> = const { RefCell::new(Vec::new()) };
}

/// `SupportsKeyNavigationAction` (Interaction_Partial.cpp:19-27).
pub fn supports_key_navigation_action(_action: KeyNavigationAction) -> bool {
    true
}

fn bounds_of(control: &DependencyObject, index: i32) -> Option<RectF> {
    let container = ItemsControl::container_from_index(control, index as u32)?;
    UIElement::layout_slot(&container)
}

fn count_of(control: &DependencyObject) -> i32 {
    ItemCollection::size(&ItemsControl::items(control)) as i32
}

/// The nearest realised container from `source` in the arrow direction: on the closest line
/// past the source along that axis, the one whose cross-axis centre is nearest.
fn arrow_target(control: &DependencyObject, source: i32, action: KeyNavigationAction) -> i32 {
    let Some(from) = bounds_of(control, source) else {
        return source;
    };
    let (fx, fy) = (from.x + from.width / 2.0, from.y + from.height / 2.0);
    let mut best: Option<(f32, f32, i32)> = None;
    for index in 0..count_of(control) {
        if index == source {
            continue;
        }
        let Some(to) = bounds_of(control, index) else {
            continue;
        };
        let (tx, ty) = (to.x + to.width / 2.0, to.y + to.height / 2.0);
        let (along, across) = match action {
            KeyNavigationAction::Left => (fx - tx, (ty - fy).abs()),
            KeyNavigationAction::Right => (tx - fx, (ty - fy).abs()),
            KeyNavigationAction::Up => (fy - ty, (tx - fx).abs()),
            KeyNavigationAction::Down => (ty - fy, (tx - fx).abs()),
            _ => return source,
        };
        if along <= 0.5 {
            continue;
        }
        let candidate = (along, across, index);
        best = match best {
            Some(current) if (current.0, current.1) <= (along, across) => Some(current),
            _ => Some(candidate),
        };
    }
    best.map_or(source, |(_, _, index)| index)
}

/// `GetTargetIndexFromNavigationActionByPage` (:222-426): the first/last item of the visible
/// window, or one window further when the source already is that item.
fn page_target(control: &DependencyObject, source: i32, forward: bool, visible: (i32, i32)) -> i32 {
    let (first, last) = visible;
    let count = count_of(control);
    if count == 0 {
        return source;
    }
    let page = (last - first).max(0);
    let target = if forward {
        if source < last { last } else { source + page.max(1) }
    } else if source > first {
        first
    } else {
        source - page.max(1)
    };
    target.clamp(0, count - 1)
}

/// `GetTargetIndexFromNavigationAction` (:29-155) for item containers: the target item index
/// and whether the action moves (`actionValidForSourceIndex`). `visible` is the panel's first
/// and last visible index.
pub fn get_target_index_from_navigation_action(
    control: &DependencyObject,
    source: i32,
    action: KeyNavigationAction,
    visible: (i32, i32),
) -> (i32, bool) {
    let count = count_of(control);
    let target = match action {
        KeyNavigationAction::First => 0,
        KeyNavigationAction::Last => count - 1,
        KeyNavigationAction::Next => page_target(control, source, true, visible),
        KeyNavigationAction::Previous => page_target(control, source, false, visible),
        _ => arrow_target(control, source, action),
    };
    (target, target != source)
}

/// `NotifyOfItemsReordered` (ICTCP_Partial.cpp:79-84): records how many items the next
/// layout transition moves.
pub fn notify_of_items_reordered(host: &DependencyObject, count: u32) {
    let key = std::ptr::from_ref(host).addr();
    REORDERED.with(|list| {
        let mut list = list.borrow_mut();
        list.retain(|(weak, _, _)| weak.upgrade().is_some());
        match list.iter_mut().find(|(_, entry, _)| *entry == key) {
            Some(entry) => entry.2 = count,
            None => {
                if let Some(strong) = Weak::from_ref(host).upgrade() {
                    list.push((strong.downgrade(), key, count));
                }
            }
        }
    });
}

/// `GetChildTransitionContext` for a reorder (ICTCP_Partial.cpp:238-300).
pub fn child_transition_context(host: &DependencyObject) -> TransitionContext {
    let key = std::ptr::from_ref(host).addr();
    let count = REORDERED.with(|list| {
        list.borrow()
            .iter()
            .find(|(_, entry, _)| *entry == key)
            .map_or(0, |(_, _, count)| *count)
    });
    match count {
        0 => TransitionContext::None,
        1 => TransitionContext::SingleReorderList,
        _ => TransitionContext::MultipleReorderList,
    }
}

/// `ReorderItemsTo` (Reorder.cpp:1427-1552): moves the items at `indices` (any order) so they
/// land at `insert_index` in their original relative order. `tracked` is updated to the new
/// index of the item it pointed at. Returns the moved count.
pub fn reorder_items_to(
    control: &Strong<DependencyObject>,
    indices: &[u32],
    insert_index: u32,
    tracked: Option<&mut i32>,
) -> Result<usize, ReorderError> {
    let source = match control.get_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMSSOURCE)) {
        Value::Null => ItemsControl::items(control),
        Value::Object(object) if object.class().find_collection().is_some() => {
            if crate::observable_vector::class_data_vector(&object).is_none() {
                return Err(ReorderError::ReadOnlySource);
            }
            object
        }
        _ => return Err(ReorderError::ReadOnlySource),
    };
    let count = ItemCollection::size(&source);
    if indices.iter().any(|index| *index >= count) {
        return Err(ReorderError::SourceOutOfRange);
    }
    if insert_index > count {
        return Err(ReorderError::InsertOutOfRange);
    }
    let mut sorted: Vec<u32> = indices.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    if let Some(host) = ItemsControl::items_panel_root(control) {
        notify_of_items_reordered(&host, sorted.len() as u32);
    }
    let mut tracked = tracked;
    let mut insert = insert_index as i32;
    let selected = selector::selected_indices(control);
    for (moved_so_far, &index) in sorted.iter().rev().enumerate() {
        let mut real = index as i32;
        if real < insert {
            insert -= 1;
        } else {
            real += moved_so_far as i32;
        }
        if insert != real {
            if let Some(tracked) = tracked.as_deref_mut() {
                // `UpdateTrackedIndex`.
                if *tracked == real {
                    *tracked = insert;
                } else if real < *tracked && *tracked <= insert {
                    *tracked -= 1;
                } else if insert <= *tracked && *tracked < real {
                    *tracked += 1;
                }
            }
            let was_selected = selected.contains(&(real as usize));
            let item = ItemCollection::get_at(&source, real as u32).map_err(|_| ReorderError::SourceOutOfRange)?;
            ItemCollection::remove_at(&source, real as u32).map_err(|_| ReorderError::SourceOutOfRange)?;
            ItemCollection::insert_at(&source, insert as u32, item).map_err(|_| ReorderError::InsertOutOfRange)?;
            if was_selected {
                // `SelectOneItemInternal(insertIndex, item, clearOldSelection = TRUE)`.
                selector::request_set_index(control, insert);
            }
        }
    }
    Ok(sorted.len())
}

/// `OnKeyboardReorder` (Reorder.cpp:1861-1970): moves the focused item one position toward
/// `direction` when `CanReorderItems` is set and refocuses it with keyboard focus. Returns the
/// item's new index.
pub fn on_keyboard_reorder(
    control: &Strong<DependencyObject>,
    focused_index: u32,
    direction: KeyboardReorderDirection,
) -> Result<i32, ReorderError> {
    if !matches!(control.get_value(PropertyIndex(PROP_LISTVIEWBASE_CANREORDERITEMS)), Value::Bool(true)) {
        return Err(ReorderError::ReorderDisabled);
    }
    let count = count_of(control);
    if focused_index as i32 >= count {
        return Err(ReorderError::SourceOutOfRange);
    }
    let insert = match direction {
        KeyboardReorderDirection::ToLowerIndex => focused_index as i32 - 1,
        KeyboardReorderDirection::ToHigherIndex => focused_index as i32 + 2,
    };
    if insert < 0 || insert > count {
        return Ok(focused_index as i32);
    }
    let mut tracked = focused_index as i32;
    reorder_items_to(control, &[focused_index], insert as u32, Some(&mut tracked))?;
    if let Some(container) = ItemsControl::container_from_index(control, tracked as u32) {
        UIElement::focus(&container, FocusState::Keyboard);
    }
    Ok(tracked)
}
