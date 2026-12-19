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
//! by the `ChoosingItemContainer` paths (08-04).
//!
//! Not ported yet: `ChoosingItemContainer`, `ContainerContentChanging` and the
//! recycling-context selection (`:204-318`, `:421-428`) are ListViewBase features (08-04,
//! `tracking/deviations/07-26-mcbp-listview-only-files.md`); `ReloadUnloadedElements`
//! (the transition unloading queue), `RefreshImpl` and the collection-change handlers
//! (`:1008-2300`) land with 07-27's Task 2; header generation
//! (`GenerateHeaderAtGroupIndexImpl` `:474-617`, `PrepareHeaderViaItemsHost`, `RecycleHeaderImpl`)
//! lands with grouping in 08-04.

use uno_base::Strong;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_FRAMEWORKELEMENT_DATACONTEXT;
use uno_props::{DependencyObject, Value};

use crate::items_control::ItemsControl;
use crate::virtualization::modern_collection_base_panel_container_mapper as container_mapper;
use crate::visual_tree_helper::VisualTreeHelper;
use crate::virtualization::modern_collection_base_panel::{
    VirtualizationInformation, element_key, get_item, items_host, set_element_empty_size_in_garbage_section,
    with_state,
};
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
