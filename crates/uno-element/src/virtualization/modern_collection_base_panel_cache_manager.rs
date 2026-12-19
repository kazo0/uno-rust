//! `ModernCollectionBasePanel::CacheManager`: the panel's view of its items host (the
//! registered `IGeneratorHost`, its items and the panel's children) and the per-pass focus cache
//! that recycling consults (LAYT-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_CacheManager_Partial.cpp
//!
//! Ported in 07-27: `GetItemsHost` (`:60-81`), `GetChildren` (`:83-104`), the focus half of
//! `GuaranteeCache`/`UnguaranteeCache` (`:106-262`, "force to get focus information once per
//! virtualization"), `GetItem` (`:839-864`), `GetTotalItemCount`, `GetIndex` without
//! grouping (`:866-995`) and `IsFocusedChild` (`:697-751`). WinUI caches strong references to the host
//! and children for the duration of a pass; here every lookup resolves the weak host, which
//! is the same answer without the lifetime guard.
//!
//! Not ported: the group cache (`GroupCache`, `ResetGroupCache*`, `RenewCacheAfterMutation`'s
//! group bookkeeping, `GetGroupInformationFrom*`, `DataIndexToLayoutIndex`/
//! `LayoutIndexToDataIndex`, `GetTotalLayoutGroupCount`, `GetLayoutGroupSizes`,
//! `InitCollectionsCache`/`CacheGroup`/`GetGroup`, `GetLastElementInLayout`'s header branch)
//! lands with grouping in 08-04; without groups `RenewCacheAfterMutation` only invalidates the
//! collection cache, which this port does not keep. `GetContainerRecyclingContext` (`:997-1012`)
//! is ListViewBase's `ChoosingItemContainer` (08-04).

use uno_base::{Strong, Weak};
use uno_props::{DependencyObject, Value};

use crate::item_collection::ItemCollection;
use crate::items_control::ItemsControl;
use crate::panel::Panel;
use crate::virtualization::modern_collection_base_panel::with_state;
use crate::visual_tree_helper::VisualTreeHelper;

/// `m_cacheManager.GetItemsHost` (`:60-81`): the registered items host, alive.
pub(crate) fn items_host(panel: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_state(panel, |state| state.host.as_ref().and_then(Weak::upgrade)).flatten()
}

/// `GetChildren` (`:83-104`).
pub(crate) fn get_children(panel: &DependencyObject) -> Option<Strong<DependencyObject>> {
    Panel::children(panel)
}

/// `GetTotalItemCount`: the size of the host's `View`.
pub(crate) fn total_item_count(panel: &DependencyObject) -> i32 {
    items_host(panel)
        .map(|host| ItemCollection::size(&ItemsControl::view(&host)) as i32)
        .unwrap_or(0)
}

/// `GetItem` (`:839-864`).
pub(crate) fn get_item(panel: &DependencyObject, index: i32) -> Value {
    items_host(panel)
        .and_then(|host| ItemCollection::get_at(&ItemsControl::view(&host), index as u32).ok())
        .unwrap_or(Value::Null)
}

/// `GetIndex` (`:866-995`) without grouping: the item's index in the host's `View`, if any.
pub(crate) fn get_index(panel: &DependencyObject, item: &Value) -> Option<i32> {
    let host = items_host(panel)?;
    let index = ItemCollection::index_of(&ItemsControl::view(&host), item);
    (index >= 0).then_some(index)
}

/// `GuaranteeCache`'s focus reset (`:122-123`): focus is looked up again once per pass.
pub(crate) fn guarantee_cache(panel: &DependencyObject) {
    with_state(panel, |state| {
        state.focused_child = None;
    });
}

/// `IsFocusedChild` (`:697-751`): whether `candidate` is the panel child that contains the
/// focused element. The child is found once per pass (walking up from the focused element to
/// a child of the panel) and cached until the next `guarantee_cache`.
pub(crate) fn is_focused_child(panel: &DependencyObject, candidate: &DependencyObject) -> bool {
    let cached = with_state(panel, |state| state.focused_child.clone()).flatten();
    let focused_child = match cached {
        Some(focused_child) => focused_child,
        None => {
            let focused_child = find_focused_child(panel);
            with_state(panel, |state| state.focused_child = Some(focused_child.clone()));
            focused_child
        }
    };
    focused_child
        .and_then(|child| child.upgrade())
        .is_some_and(|child| std::ptr::eq(&*child, candidate))
}

/// Walks up from the focused element until a child of `panel`; `None` when the focused element
/// is not under the panel (or nothing is focused).
fn find_focused_child(panel: &DependencyObject) -> Option<Weak<DependencyObject>> {
    let mut current = crate::focus_manager::focused_element_for(panel)?;
    loop {
        let parent = VisualTreeHelper::get_parent(&current)?;
        if std::ptr::eq(&*parent, panel) {
            return Some(current.downgrade());
        }
        current = parent;
    }
}
