//! `ModernCollectionBasePanel`'s `IItemContainerGenerator2` side: container generation,
//! preparation and recycling through the owning `ItemsControl`'s `IGeneratorHost` (LAYT-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_IICG2_Partial.cpp
//!
//! Ported in 07-26: `GenerateContainerAtIndexImpl` (`:144-398`) without the
//! `ChoosingItemContainer`/recycling-context and item-template-root paths,
//! `PrepareContainerViaItemsHost` (`:400-445`) without the ContainerContentChanging setup,
//! `RecycleContainerImpl`/`TryRecycleContainerImpl` (`:721-750`), `RecycleLinkedContainer`
//! (`:752-832`), `RecycleAllContainersImpl` (`:834-853`), `LinkContainerToItem` (`:930-944`)
//! and `UnlinkContainerFromItem` (`:958-980`). Ported in 07-41: `FindRecyclingCandidateImpl`
//! without a recycling context (`:2301-2372`). Ported in 07-27: `VerifyStoredFocusedContainer`,
//! `StoredFocusedContainerStillHasFocus` and `ReleaseStoredFocusedContainer` (`:627-719`),
//! and `GetQueueLengthImpl` (`:2374-2379`). `RemoveFromQueue` (`:2381-2402`) is only called
//! by the `ChoosingItemContainer` paths (08-04). Also in 07-27: `NotifyOfItemsChangingImpl`/
//! `NotifyOfItemsChangedImpl` (`:1108-1238`), `OnItemAdded` (`:1319-1435`), `OnItemRemoved`
//! (`:1437-1653`), `OnDataElementReplaced` (`:1916-2046`) and `OnCollectionReset`
//! (`:2048-2223`) without grouping, and `FinishUnlinkingContainer` without the unloading queue
//! (`:2264-2299`). A collection change raised while one is processed (app code called while
//! generating or preparing) is queued and applied after it, where WinUI fails fast.
//!
//! Not ported yet: `ChoosingItemContainer`, `ContainerContentChanging` and the
//! recycling-context selection (`:204-318`, `:421-428`) are ListViewBase features (08-04,
//! `tracking/deviations/07-26-mcbp-listview-only-files.md`); `ReloadUnloadedElements`,
//! the deferred unlink payload and the unloading queue serve unload transitions (08-04, with the
//! transition plumbing); `RefreshImpl` (`:1008-1106`) has no caller until ListViewBase and
//! `ItemsControl` refresh the items host (08-04); the group handlers (`OnGroupAdded`/
//! `OnGroupRemoved`/`OnGroupReset`, `CreateUnlinkedFillersForGroup`) land with grouping; the
//! group cache's `RenewCacheAfterMutation`/`ResetGroupCache` calls in `OnItemAdded`,
//! `OnItemRemoved` and `OnCollectionReset` are wired since 08-51; header generation
//! (`GenerateHeaderAtGroupIndexImpl` `:474-617`, `PrepareHeaderViaItemsHost`, `RecycleHeaderImpl`)
//! lands with grouping in 08-04.

use uno_base::Strong;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_FRAMEWORKELEMENT_DATACONTEXT;
use uno_props::{CollectionChange, DependencyObject, Value};

use crate::items_control::ItemsControl;
use crate::virtualization::modern_collection_base_panel_container_mapper as container_mapper;
use crate::visual_tree_helper::VisualTreeHelper;
use crate::ui_element::UIElement;
use crate::virtualization::layout_strategy_base::{
    LayoutReference, ReferenceIdentity, get_rect_point_v, rect_size_v,
};
use crate::virtualization::modern_collection_base_panel::{
    EDGE_OVERLAY_DISAMBIGUATION_DELTA, VirtualizationInformation, are_disjoint, element_key, get_bounds_from_element,
    get_item, items_host, set_bounds_for_element, set_element_empty_size_in_garbage_section, with_state,
};
use crate::virtualization::modern_collection_base_panel_cache_manager as cache_manager;
use crate::virtualization::modern_collection_base_panel_viewport_management::{
    self as viewport_management, TrackedChange,
};
use crate::virtualization::modern_collection_base_panel_window_management as window_management;
use crate::virtualization::modern_collection_base_panel_container_mapper::ElementType;

/// `GenerateContainerAtIndexImpl` (`:144-398`): the pinned container for the index, the item
/// itself when it is its own container, a container from the recycle queue, or a new one
/// from `IGeneratorHost::GetContainerForItem`; then linked to its item.
pub(crate) fn generate_container_at_index(
    panel: &Strong<DependencyObject>,
    index_in_item_collection: i32,
) -> Option<Strong<DependencyObject>> {
    let host = items_host(panel)?;
    let item = get_item(panel, index_in_item_collection);

    let pinned = with_state(panel, |state| {
        state
            .container_manager
            .get_container_from_pinned_containers(index_in_item_collection)
    })
    .flatten();

    let container = if let Some(pinned) = pinned {
        // Pinned containers are already linked and prepared.
        pinned
    } else {
        let container = if let Value::Object(own) = &item
            && ItemsControl::is_item_its_own_container(&host, &item)
        {
            with_state(panel, |state| {
                state
                    .virtualization_information
                    .entry(element_key(own))
                    .or_default()
                    .is_generated = false;
            });
            own.clone()
        } else {
            // A container ready in the recycle queue, else a brand new one.
            let suggested = with_state(panel, |state| {
                while let Some(candidate) = state.recycle_queue.pop() {
                    if let Some(candidate) = candidate.upgrade() {
                        return Some(candidate);
                    }
                }
                None
            })
            .flatten();
            match suggested {
                Some(suggested) => suggested,
                None => {
                    let container = ItemsControl::get_container_for_item_for(&host, &item, None);
                    with_state(panel, |state| {
                        state
                            .virtualization_information
                            .entry(element_key(&container))
                            .or_default()
                            .is_generated = true;
                    });
                    // A local null blocks DataContext propagation.
                    let _ = container.set_value(
                        PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
                        Value::Null,
                    );
                    container
                }
            }
        };
        with_state(panel, |state| {
            state
                .virtualization_information
                .entry(element_key(&container))
                .or_default()
                .is_header = false;
        });
        link_container_to_item(panel, &container, item);
        container
    };
    set_element_empty_size_in_garbage_section(panel, &container);
    Some(container)
}

/// `PrepareContainerViaItemsHost` (`:400-445`): `IGeneratorHost::PrepareItemContainer` once per
/// link. The container must already be in the tree.
pub(crate) fn prepare_container_via_items_host(
    panel: &Strong<DependencyObject>,
    _index_in_item_collection: i32,
    container: &Strong<DependencyObject>,
) {
    let Some(host) = items_host(panel) else {
        return;
    };
    let pending = with_state(panel, |state| {
        let info = state.virtualization_information.entry(element_key(container)).or_default();
        if info.is_prepared {
            None
        } else {
            Some(info.item.clone().unwrap_or(Value::Null))
        }
    })
    .flatten();
    if let Some(item) = pending {
        ItemsControl::prepare_item_container(&host, container, &item);
        with_state(panel, |state| {
            state
                .virtualization_information
                .entry(element_key(container))
                .or_default()
                .is_prepared = true;
        });
    }
}

/// `RecycleContainerImpl` -> `TryRecycleContainerImpl` (`:721-750`): pinned containers are not
/// recycled.
pub(crate) fn recycle_container(panel: &Strong<DependencyObject>, container: &Strong<DependencyObject>) -> bool {
    let pinned = with_state(panel, |state| {
        state
            .container_manager
            .get_is_element_pinned(ElementType::ItemContainer, container)
            .is_some()
    })
    .unwrap_or(false);
    if pinned {
        return false;
    }
    recycle_linked_container(panel, container);
    true
}

/// `RecycleLinkedContainer` (`:752-832`): unlink and clear; a generated container goes to the
/// recycle queue and stays in the tree.
pub(crate) fn recycle_linked_container(panel: &Strong<DependencyObject>, container: &Strong<DependencyObject>) {
    let Some(host) = items_host(panel) else {
        return;
    };
    let item = unlink_container_from_item(panel, container);
    let is_own_container = ItemsControl::is_item_its_own_container(&host, &item);
    ItemsControl::clear_container_for_item(&host, container, &item);
    set_element_empty_size_in_garbage_section(panel, container);
    if !is_own_container {
        with_state(panel, |state| {
            // Dead entries never come back; dropping them keeps the queue to live containers.
            state.recycle_queue.retain(|candidate| candidate.upgrade().is_some());
            state.recycle_queue.push(container.downgrade());
        });
    }
}

/// `RecycleAllContainersImpl` (`:834-853`).
pub(crate) fn recycle_all_containers(panel: &Strong<DependencyObject>) {
    let containers: Vec<_> = with_state(panel, |state| {
        let cm = &state.container_manager;
        (0..cm.get_valid_container_count())
            .filter_map(|index| cm.get_container_at_valid_index(index))
            .collect()
    })
    .unwrap_or_default();
    for container in containers {
        recycle_container(panel, &container);
    }
}

/// `FindRecyclingCandidateImpl` (`:2301-2372`) without a recycling context: whether the recycle
/// queue holds a live container. No container is ever rejected by the app until
/// `ChoosingItemContainer` lands (08-04).
pub(crate) fn find_recycling_candidate(panel: &DependencyObject, _index: i32) -> bool {
    with_state(panel, |state| state.recycle_queue.iter().any(|candidate| candidate.upgrade().is_some()))
        .unwrap_or(false)
}

/// `GetQueueLengthImpl` (`:2374-2379`): the recycle queue's live length.
pub(crate) fn get_queue_length(panel: &DependencyObject) -> usize {
    with_state(panel, |state| {
        state.recycle_queue.retain(|candidate| candidate.upgrade().is_some());
        state.recycle_queue.len()
    })
    .unwrap_or(0)
}

/// `VerifyStoredFocusedContainer` (`:627-641`): a stored focused container that lost focus is
/// released into the recycle queue.
pub(crate) fn verify_stored_focused_container(panel: &Strong<DependencyObject>) {
    if !stored_focused_container_still_has_focus(panel) {
        release_stored_focused_container(panel);
    }
}

/// `StoredFocusedContainerStillHasFocus` (`:643-670`): `FrameworkElement::HasFocus` on the
/// stored container, i.e. the focused element is the container or inside it.
fn stored_focused_container_still_has_focus(panel: &Strong<DependencyObject>) -> bool {
    let Some((_, container)) = with_state(panel, |state| state.container_manager.get_focused_container()).flatten()
    else {
        return false;
    };
    let mut current = crate::focus_manager::focused_element_for(panel);
    while let Some(element) = current {
        if element.ptr_eq(&container) {
            return true;
        }
        current = VisualTreeHelper::get_parent(&element);
    }
    false
}

/// `ReleaseStoredFocusedContainer` (`:672-719`): the stored focused container leaves the focused
/// slot; when it is outside the valid range and not otherwise pinned it is recycled, a
/// non-generated one leaving the tree.
pub(crate) fn release_stored_focused_container(panel: &Strong<DependencyObject>) {
    let Some((item_index, container)) =
        with_state(panel, |state| state.container_manager.get_focused_container()).flatten()
    else {
        return;
    };
    // Reset only the reference: the removal happens below.
    container_mapper::reset_focused_container(panel, false);
    let (in_valid_range, still_pinned) = with_state(panel, |state| {
        let cm = &state.container_manager;
        (
            cm.is_valid_element_index_within_bounds(
                ElementType::ItemContainer,
                cm.get_valid_container_index_from_item_index(item_index),
            ),
            cm.get_is_element_pinned(ElementType::ItemContainer, &container).is_some(),
        )
    })
    .unwrap_or((true, true));
    if !in_valid_range && !still_pinned {
        // Pinned again for the duration of the clear so it maps index to container, then
        // released, removing a non-generated container from the tree.
        container_mapper::set_focused_container(panel, item_index, Some(&container));
        recycle_linked_container(panel, &container);
        container_mapper::reset_focused_container(panel, true);
    }
}

/// `LinkContainerToItem` (`:930-944`).
fn link_container_to_item(panel: &DependencyObject, container: &DependencyObject, item: Value) {
    with_state(panel, |state| {
        let info: &mut VirtualizationInformation =
            state.virtualization_information.entry(element_key(container)).or_default();
        info.item = Some(item);
    });
}

/// `UnlinkContainerFromItem` (`:958-980`): returns the item and clears the link (the
/// container is no longer prepared for it).
fn unlink_container_from_item(panel: &DependencyObject, container: &DependencyObject) -> Value {
    with_state(panel, |state| {
        let info = state.virtualization_information.entry(element_key(container)).or_default();
        info.is_prepared = false;
        info.item.take().unwrap_or(Value::Null)
    })
    .unwrap_or(Value::Null)
}

/// `NotifyOfItemsChangingImpl` (`:1110-1185`): called by the `ItemsControl` before its
/// `OnItemsChanged`; inserts and resets are handled here, removals and replacements once
/// others have processed them.
pub fn notify_of_items_changing(panel: &Strong<DependencyObject>, change: CollectionChange, index: i32) {
    process_collection_change(panel, false, change, index);
}

/// `NotifyOfItemsChangedImpl` (`:1186-1238`): called from the `ItemsControl`'s base
/// `OnItemsChanged`; removals and replacements.
pub fn notify_of_items_changed(panel: &Strong<DependencyObject>, change: CollectionChange, index: i32) {
    process_collection_change(panel, true, change, index);
}

/// WinUI fails fast (`E_UNEXPECTED`) on a collection change raised while one is processed, which
/// happens when generating or preparing a container calls back into app code that mutates the
/// collection. Here such a change is queued and applied, in order, once the current one is done.
fn process_collection_change(panel: &Strong<DependencyObject>, is_changed: bool, change: CollectionChange, index: i32) {
    let busy = with_state(panel, |state| {
        if state.in_collection_change {
            state.pending_collection_changes.push_back((is_changed, change, index));
            true
        } else {
            state.in_collection_change = true;
            false
        }
    })
    .unwrap_or(true);
    if busy {
        return;
    }
    let mut next = Some((is_changed, change, index));
    while let Some((is_changed, change, index)) = next {
        if is_changed {
            match change {
                CollectionChange::ItemRemoved => on_item_removed(panel, index),
                CollectionChange::ItemChanged => on_data_element_replaced(panel, index),
                // Only removals and replacements are handled after the others.
                CollectionChange::ItemInserted | CollectionChange::Reset => {}
            }
        } else {
            match change {
                CollectionChange::ItemInserted => on_item_added(panel, index),
                CollectionChange::Reset => on_collection_reset(panel),
                // Removals are not handled before others have processed them.
                CollectionChange::ItemRemoved | CollectionChange::ItemChanged => {}
            }
        }
        // `OnCollectionChangeProcessed` (`:1237`); ItemsWrapGrid's override invalidates the
        // wrapping strategy's group locations (ItemsWrapGrid_Partial.cpp:326-341).
        with_state(panel, |state| state.strategy.invalidate_group_cache());
        next = with_state(panel, |state| state.pending_collection_changes.pop_front()).flatten();
    }
    with_state(panel, |state| state.in_collection_change = false);
}

/// `OnItemAdded` (`:1319-1435`) without grouping: indices after the insertion move, an insertion
/// inside the realized block gets a sentinel (generated by the next measure), and one before it
/// re-places the first container one item further.
fn on_item_added(panel: &Strong<DependencyObject>, index: i32) {
    // Caches are no longer valid (`:1336-1351`); an index past the cached count takes the
    // regressed full reset.
    if cache_manager::with_group_cache(panel, |cache| cache.get_total_item_count() < index).unwrap_or(false) {
        cache_manager::reset_group_cache(panel);
    } else {
        cache_manager::renew_cache_after_mutation(panel, index, -1, -1, -1);
    }
    viewport_management::begin_tracking_on_collection_change(panel, index, TrackedChange::ItemInserted);
    let (first_container, tracking) = with_state(panel, |state| {
        let cm = &mut state.container_manager;
        // While the indices are still correct, the pinned containers and the child map learn.
        cm.on_data_item_added(ElementType::ItemContainer, index);
        let count = cm.get_valid_container_count();
        // Only insertions *inside* the block need a sentinel.
        if count > 1
            && cm.get_item_index_from_valid_index(0) < index
            && index <= cm.get_item_index_from_valid_index(count - 1)
        {
            cm.insert_sentinel_element(ElementType::ItemContainer, index);
        }
        let first_container = (cm.size_of_visual_section(ElementType::ItemContainer) > 0
            && index < cm.get_item_index_from_valid_index(0))
        .then(|| cm.get_container_at_valid_index(0))
        .flatten();
        (first_container, state.viewport_behavior.is_tracking)
    })
    .unwrap_or((None, true));
    // Inserted before the block: shift the containers' location by placing the first container
    // after the new item. When tracking, the tracked element shifts instead.
    if let Some(first) = first_container.filter(|_| !tracking) {
        let reference = LayoutReference {
            reference_is_header: false,
            relative_location: ReferenceIdentity::BeforeMe,
            reference_bounds: get_bounds_from_element(panel, &first),
            ..LayoutReference::default()
        };
        let desired = UIElement::desired_size(&first);
        let new_location = with_state(panel, |state| {
            let window = state.window_state.get_realization_window();
            state.strategy.get_element_bounds(index, desired, reference, window)
        })
        .unwrap_or_default();
        set_bounds_for_element(panel, &first, new_location);
    }
    // Always measure again, even outside the window (the extent).
    UIElement::invalidate_measure(panel);
}

/// `OnItemRemoved` (`:1437-1653`) without grouping or the unload transition: the removed item's
/// container leaves the valid range and is recycled; a removal before the block moves its
/// first index, and the (new) first container is re-placed where the removed one started.
fn on_item_removed(panel: &Strong<DependencyObject>, index: i32) {
    // Caches are no longer valid (`:1447-1448`).
    cache_manager::renew_cache_after_mutation(panel, -1, index, -1, -1);
    viewport_management::begin_tracking_on_collection_change(panel, index, TrackedChange::ItemRemoved);
    let pinned = with_state(panel, |state| {
        state.container_manager.get_element_from_pinned_elements(ElementType::ItemContainer, index)
    })
    .flatten();
    // While the indices are still correct, the pinned containers learn.
    container_mapper::on_data_item_removed(panel, ElementType::ItemContainer, index);
    let in_block = with_state(panel, |state| {
        let cm = &state.container_manager;
        let valid_index = cm.get_valid_container_index_from_item_index(index);
        cm.is_valid_element_index_within_bounds(ElementType::ItemContainer, valid_index)
            .then(|| (valid_index, cm.get_container_at_valid_index(valid_index)))
    })
    .flatten();
    match in_block {
        Some((valid_index, old_container)) => {
            container_mapper::remove_from_valid_containers(panel, valid_index, true);
            if let Some(old_container) = old_container {
                finish_unlinking_container(panel, &old_container);
            }
        }
        None => {
            // Removed in front of the valid range.
            with_state(panel, |state| {
                let cm = &mut state.container_manager;
                if cm.get_valid_container_count() > 0 && index < cm.get_item_index_from_valid_index(0) {
                    let first = cm.get_item_index_from_valid_index(0);
                    cm.update_data_index_for_first_valid_element(ElementType::ItemContainer, first - 1);
                }
            });
            if let Some(pinned) = pinned {
                // A pinned container outside the valid range.
                recycle_container(panel, &pinned);
            }
        }
    }

    // The first container may now be placed wrongly: redo its layout based on itself. When
    // tracking, the tracked element shifts instead.
    let first = with_state(panel, |state| {
        let cm = &state.container_manager;
        if state.viewport_behavior.is_tracking
            || cm.get_valid_container_count() == 0
            || index > cm.get_item_index_from_valid_index(0)
        {
            return None;
        }
        Some((cm.get_item_index_from_valid_index(0), cm.get_container_at_valid_index(0)?))
    })
    .flatten();
    if let Some((first_index, first)) = first {
        let reference = LayoutReference {
            reference_is_header: false,
            relative_location: ReferenceIdentity::AfterMe,
            reference_bounds: get_bounds_from_element(panel, &first),
            ..LayoutReference::default()
        };
        let desired = UIElement::desired_size(&first);
        let new_location = with_state(panel, |state| {
            let window = state.window_state.get_realization_window();
            state.strategy.get_element_bounds(first_index, desired, reference, window)
        })
        .unwrap_or_default();
        set_bounds_for_element(panel, &first, new_location);
    }
    // Always measure again, even outside the window (the extent).
    UIElement::invalidate_measure(panel);
}

/// `OnDataElementReplaced` (`:1916-2046`) for item containers: a realized, pinned or focused
/// container of the replaced item is recycled and a container for the new item takes its place,
/// bounds, pin and focus.
fn on_data_element_replaced(panel: &Strong<DependencyObject>, index: i32) {
    let old_element = container_mapper::container_from_index(panel, index);
    let (was_focused, was_pinned) = with_state(panel, |state| {
        let cm = &state.container_manager;
        (
            cm.get_is_index_focused(ElementType::ItemContainer, index),
            cm.get_is_index_pinned(ElementType::ItemContainer, index),
        )
    })
    .unwrap_or((false, false));
    if was_focused {
        container_mapper::reset_focused_container(panel, true);
    }
    if was_pinned {
        container_mapper::unregister_pinned_element(panel, ElementType::ItemContainer, index);
    }
    if old_element.is_some() || was_focused || was_pinned {
        // Animations need a new element rather than new content: recycle the old one and
        // generate a replacement at the same location.
        viewport_management::begin_tracking_on_collection_change(panel, index, TrackedChange::ItemChanged);
        let old_bounds = old_element
            .as_ref()
            .map(|old| get_bounds_from_element(panel, old))
            .unwrap_or_default();
        if let Some(new_element) = generate_container_at_index(panel, index) {
            // Updates the replaced element in the realized range and the children.
            container_mapper::on_data_item_replaced(panel, ElementType::ItemContainer, index, &new_element);
            set_bounds_for_element(panel, &new_element, old_bounds);
            if let Some(old) = &old_element {
                recycle_container(panel, old);
            }
            prepare_container_via_items_host(panel, index, &new_element);
            // The focus and pin carry over.
            if was_focused {
                container_mapper::set_focused_container(panel, index, Some(&new_element));
            }
            if was_pinned
                && !with_state(panel, |state| state.container_manager.get_is_index_pinned(ElementType::ItemContainer, index))
                    .unwrap_or(true)
            {
                with_state(panel, |state| {
                    state
                        .container_manager
                        .register_pinned_element(ElementType::ItemContainer, index, &new_element);
                });
            }
        }
    }
    UIElement::invalidate_measure(panel);
}

/// `OnCollectionReset` (`:2048-2223`) without grouping or sticky headers: indices are no longer
/// trusted, so the first visible container's item is looked up in the new collection; every
/// container is recycled (keeping the focused one), the pins are re-indexed, and the panel
/// scrolls that item back to the same offset from the top of the viewport (or to the start when
/// it is gone).
fn on_collection_reset(panel: &Strong<DependencyObject>) {
    // `:2078`: the groups are read again on the next guarantee.
    cache_manager::reset_group_cache(panel);
    if items_host(panel).is_some() {
        let orientation = crate::virtualization::modern_collection_base_panel::direction(panel);
        let window = with_state(panel, |state| state.window_state.get_visible_window()).unwrap_or_default();
        let containers: Vec<Strong<DependencyObject>> = with_state(panel, |state| {
            let cm = &state.container_manager;
            (0..cm.get_valid_container_count())
                .filter_map(|valid_index| cm.get_container_at_valid_index(valid_index))
                .collect()
        })
        .unwrap_or_default();
        // The first container in the visible window is the only one that matters: the valid
        // range is ordered by data index.
        let mut start = None;
        for element in containers {
            let mut bounds = get_bounds_from_element(panel, &element);
            // Elements must not overlap over one line.
            *rect_size_v(orientation, &mut bounds) -= EDGE_OVERLAY_DISAMBIGUATION_DELTA;
            if !are_disjoint(bounds, window) {
                let item = container_mapper::interface_data_item_from_element(panel, &element);
                if let Some(new_index) = cache_manager::get_index(panel, &item) {
                    let offset_from_top = get_rect_point_v(orientation, window) - get_rect_point_v(orientation, bounds);
                    start = Some((new_index, f64::from(offset_from_top)));
                    break;
                }
            }
        }
        // Nothing may be tracked now; reset before recycling.
        with_state(panel, |state| {
            state.viewport_behavior.reset();
            state.first_visible_element_before_orientation_change = None;
        });
        // Recycling stores the focused container, so it comes before the container manager's
        // reset, which re-indexes the focused and pinned elements.
        window_management::recycle_all_containers_and_headers(panel);
        container_mapper::reset(panel);
        if window_management::is_attached(panel) {
            match start {
                Some((index, offset)) => window_management::scroll_item_into_view(
                    panel,
                    index,
                    window_management::ScrollIntoViewAlignment::Leading,
                    offset,
                ),
                None => window_management::scroll_to_origin(panel),
            }
        }
    }
    UIElement::invalidate_measure(panel);
}

/// `FinishUnlinkingContainer` (`:2264-2299`) without the unloading queue: the removed container is
/// recycled and, when it went to the recycle queue, it rejoins the children (the garbage section).
fn finish_unlinking_container(panel: &Strong<DependencyObject>, container: &Strong<DependencyObject>) {
    recycle_container(panel, container);
    let queued = with_state(panel, |state| {
        state
            .recycle_queue
            .iter()
            .rev()
            .any(|candidate| candidate.upgrade().is_some_and(|candidate| candidate.ptr_eq(container)))
    })
    .unwrap_or(false);
    if queued {
        container_mapper::place_in_garbage_region_if_not_in_children(panel, container);
    }
}
