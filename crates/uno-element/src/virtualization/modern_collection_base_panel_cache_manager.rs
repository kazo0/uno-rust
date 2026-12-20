//! `ModernCollectionBasePanel::CacheManager`: the panel's view of its items host (the
//! registered `IGeneratorHost`, its items and the panel's children), the group cache that maps
//! items to groups for a grouped `CollectionViewSource`, and the per-pass focus cache that
//! recycling consults (LAYT-03, CTRL-02).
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
//! Ported in 08-51 (the group cache): `GroupCache` (`:42-49`), the grouping half of
//! `GuaranteeCache` (`:134-187`), `ResetGroupCache` (`:265-277`),
//! `ResetGroupCacheIfGroupCountsMismatch` (`:279-311`), `RenewCacheAfterMutation`
//! (`:316-489`), `GetGroupInformationFromItemIndex` (`:493-537`),
//! `GetGroupHistoryInformationFromItemIndex` (`:541-585`), `GetGroupInformationFromGroupIndex`
//! (`:587-612`), `DataIndexToLayoutIndex`/`LayoutIndexToDataIndex` (`:616-681`),
//! `GetTotalLayoutGroupCount` (`:683-686`), `GetLayoutGroupSizes` (`:753-756`), `GetGroup`
//! (`:825-836`), `GetLastElementInLayout` (`:1013-1049`) and the header accessors
//! (`ModernCollectionBasePanel_Partial.h:404-414`: `Get/PutHidesIfEmpty`,
//! `GetTotalGroupCount`, `GetNonEmptyGroupCount`, `IsGrouping`, `WasGrouping`).
//!
//! Port shape: the cache lives in the panel state ([`GroupCacheState`]); the groups are read
//! from the host's `CollectionView` (`collection_view_source::groups`) before the state is
//! borrowed, so no borrow spans the group-style selector or the source (ADR 0003). The port's
//! grouped view is already the flattened items of every group, so `GetItem`'s
//! `CacheGroup`/`InitCollectionsCache`/`ClearCollectionsCache` (`:758-822`, a per-pass strong
//! reference to the current group's items) collapse into the view lookup below: the item at a
//! flat index is the same object. `GetIndex`'s `ICollectionViewGroup` branch (a header item)
//! has no counterpart because the port's groups are not objects in the view.
//! `UpdateGroupStyle`'s `PutHidesIfEmpty` (`ModernCollectionBasePanel_Partial.cpp:233-263`) is
//! read here while the cache is guaranteed. `GuaranteeCache`'s `SetIsGrouping` write is left to
//! `ListViewBase` (08-08 `update_grouping`), which already follows the grouped source.
//! `GetContainerRecyclingContext` (`:997-1012`) is ListViewBase's `ChoosingItemContainer`.

use uno_base::{Strong, Weak};
use uno_props::{DependencyObject, Value};

use crate::group_style::GroupStyle;
use crate::item_collection::ItemCollection;
use crate::items_control::ItemsControl;
use crate::panel::Panel;
use crate::selectors::collection_view_source::{self, CollectionViewGroup};
use crate::virtualization::modern_collection_base_panel::{ModernCollectionBasePanel, with_state};
use crate::virtualization::modern_collection_base_panel_container_mapper::ElementType;
use crate::visual_tree_helper::VisualTreeHelper;

/// `CacheManager::GroupCache` (`:42-49`): one group's item range `[start, end)` and its index
/// among all groups and among the non-empty groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupCache {
    pub start_item_index: i32,
    pub end_item_index: i32,
    pub index_of_group: i32,
    pub non_empty_index_of_group: i32,
}

impl Default for GroupCache {
    fn default() -> Self {
        GroupCache {
            start_item_index: -1,
            end_item_index: -1,
            index_of_group: -1,
            non_empty_index_of_group: -1,
        }
    }
}

/// The cache manager's group members (`ModernCollectionBasePanel_Partial.h:455-471`).
#[derive(Clone, Debug, Default)]
pub struct GroupCacheState {
    interpret_item_collection_reset_as_full_reset: bool,
    metrics_are_cached: bool,
    metrics_were_cached: bool,
    cached_group_information: Vec<GroupCache>,
    cached_history_group_information: Vec<GroupCache>,
    cached_is_grouped: bool,
    cached_was_grouped: bool,
    cached_items_count: i32,
    cached_history_items_count: i32,
    cached_non_empty_groups_count: i32,
    group_sizes: Vec<u32>,
    non_empty_group_sizes: Vec<u32>,
    hides_if_empty: bool,
}

/// `upper_bound(groups, item_index, item_index < group.end)`: the first group whose exclusive
/// end is past `item_index`, so empty groups (start == end) never claim an item.
fn find_group(groups: &[GroupCache], items_count: i32, item_index: i32) -> (i32, i32, i32) {
    if 0 <= item_index && item_index < items_count {
        let position = groups.partition_point(|group| item_index >= group.end_item_index);
        if let Some(group) = groups.get(position) {
            return (
                group.index_of_group,
                item_index - group.start_item_index,
                group.end_item_index - group.start_item_index,
            );
        }
    }
    (-1, -1, -1)
}

impl GroupCacheState {
    /// The grouping half of `GuaranteeCache` (`:134-187`) once the host has been read:
    /// `grouped_sizes` is the size of each `CollectionGroups` entry when the host has a group
    /// style and a grouped collection view, `view_size` the flat `View` size otherwise.
    pub fn guarantee(&mut self, grouped_sizes: Option<&[u32]>, view_size: i32) {
        if self.metrics_are_cached {
            return;
        }
        if grouped_sizes.is_some() {
            self.cached_is_grouped = true;
            self.cached_items_count = 0;
        }
        self.cached_group_information.clear();
        self.group_sizes.clear();
        self.non_empty_group_sizes.clear();

        match grouped_sizes.filter(|_| self.cached_is_grouped) {
            Some(sizes) => {
                let mut empty_groups_so_far = 0;
                self.cached_group_information.reserve(sizes.len());
                for (i, &group_size) in sizes.iter().enumerate() {
                    let group_size = group_size as i32;
                    self.cached_group_information.push(GroupCache {
                        start_item_index: self.cached_items_count,
                        end_item_index: self.cached_items_count + group_size,
                        index_of_group: i as i32,
                        non_empty_index_of_group: i as i32 - empty_groups_so_far,
                    });
                    self.cached_items_count += group_size;
                    if group_size == 0 {
                        empty_groups_so_far += 1;
                    } else {
                        self.non_empty_group_sizes.push(group_size as u32);
                    }
                    self.group_sizes.push(group_size as u32);
                }
                self.cached_non_empty_groups_count = sizes.len() as i32 - empty_groups_so_far;
            }
            None => {
                self.cached_is_grouped = false;
                self.cached_items_count = view_size;
                self.cached_non_empty_groups_count = 0;
            }
        }
        self.metrics_are_cached = true;
    }

    /// `ResetGroupCache` (`:265-277`): the current cache becomes the history and the next
    /// guarantee rebuilds it. "Only call this method if you really mean it."
    pub fn reset_group_cache(&mut self) {
        self.interpret_item_collection_reset_as_full_reset = false;
        self.cached_was_grouped = self.cached_is_grouped;
        self.metrics_were_cached = self.metrics_are_cached;
        self.cached_history_items_count = self.cached_items_count;
        self.cached_history_group_information = std::mem::take(&mut self.cached_group_information);
        self.cached_is_grouped = false;
        self.cached_items_count = 0;
        self.metrics_are_cached = false;
    }

    /// `ResetGroupCacheIfGroupCountsMismatch` (`:279-311`) given the source's group count.
    pub fn reset_group_cache_if_group_counts_mismatch(&mut self, source_group_count: Option<usize>) {
        if self.metrics_are_cached
            && self.cached_is_grouped
            && let Some(size) = source_group_count
            && size as i32 != self.get_total_group_count()
        {
            self.reset_group_cache();
        }
    }

    /// `RenewCacheAfterMutation` (`:316-489`): updates the cache for one mutation, re-reading
    /// only the size of the group the mutated index may belong to (or every group when the
    /// cache had fallen out of step with the source). Only one index is not -1.
    /// `current_sizes` is the source's group sizes when grouped, `view_size` the flat size.
    pub fn renew_cache_after_mutation(
        &mut self,
        item_index_added: i32,
        item_index_removed: i32,
        group_index_added: i32,
        group_index_removed: i32,
        current_sizes: Option<&[u32]>,
        view_size: i32,
    ) {
        self.cached_was_grouped = self.cached_is_grouped;
        self.metrics_were_cached = self.metrics_are_cached;
        self.cached_history_items_count = self.cached_items_count;
        self.cached_history_group_information = self.cached_group_information.clone();

        // Really we only care about the index that was changed (so we know that group is of
        // interest).
        let item_index_of_interest = item_index_added.max(item_index_removed);

        // Only need to do anything if we were already cached; otherwise the next guarantee
        // builds everything.
        if !self.metrics_are_cached {
            return;
        }
        if group_index_added > -1 {
            let at = (group_index_added as usize).min(self.cached_group_information.len());
            self.cached_group_information.insert(
                at,
                GroupCache {
                    index_of_group: group_index_added,
                    ..GroupCache::default()
                },
            );
        }
        if group_index_removed > -1 && (group_index_removed as usize) < self.cached_group_information.len() {
            self.cached_group_information.remove(group_index_removed as usize);
        }

        match current_sizes.filter(|_| self.cached_is_grouped) {
            Some(sizes) => {
                let size = sizes.len();
                let mut empty_groups_so_far = 0;
                self.group_sizes.clear();
                self.non_empty_group_sizes.clear();
                // In some cases we might have missed the group insert/removal event.
                let cache_was_not_consistent = self.cached_group_information.len() != size;
                if cache_was_not_consistent {
                    self.cached_group_information.truncate(size);
                }
                self.cached_items_count = 0;
                for (i, &source_size) in sizes.iter().enumerate() {
                    if cache_was_not_consistent && self.cached_group_information.len() <= i {
                        // Create a cache on the fly.
                        self.cached_group_information.push(GroupCache {
                            index_of_group: i as i32,
                            ..GroupCache::default()
                        });
                    }
                    let cache = &mut self.cached_group_information[i];
                    let mut group_size = cache.end_item_index - cache.start_item_index;
                    // Notice endItemIndex is exclusive: the index may have been appended to this
                    // group or inserted at the start of the next, so ask the source.
                    if (cache.start_item_index <= item_index_of_interest
                        && item_index_of_interest <= cache.end_item_index)
                        || i as i32 == group_index_added
                        || cache_was_not_consistent
                    {
                        group_size = source_size as i32;
                    }
                    cache.start_item_index = self.cached_items_count;
                    cache.end_item_index = self.cached_items_count + group_size;
                    cache.index_of_group = i as i32;
                    cache.non_empty_index_of_group = i as i32 - empty_groups_so_far;
                    self.cached_items_count += group_size;
                    if group_size == 0 {
                        empty_groups_so_far += 1;
                    } else {
                        self.non_empty_group_sizes.push(group_size as u32);
                    }
                    self.group_sizes.push(group_size as u32);
                }
                self.cached_non_empty_groups_count = size as i32 - empty_groups_so_far;
            }
            None => {
                // Some collections do not raise the appropriate amount of events, so the size
                // is always looked up.
                self.cached_items_count = view_size;
            }
        }
    }

    /// `GetGroupInformationFromItemIndex` (`:493-537`): `(index_of_group, index_inside_group,
    /// item_count_in_group)`, -1 each when not grouping or out of range.
    pub fn get_group_information_from_item_index(&self, item_index: i32) -> (i32, i32, i32) {
        if !self.cached_is_grouped {
            return (-1, -1, -1);
        }
        find_group(&self.cached_group_information, self.cached_items_count, item_index)
    }

    /// `GetGroupHistoryInformationFromItemIndex` (`:541-585`): the same over the cache as it
    /// was before the last reset or mutation.
    pub fn get_group_history_information_from_item_index(&self, item_index: i32) -> (i32, i32, i32) {
        if !self.cached_was_grouped {
            return (-1, -1, -1);
        }
        find_group(
            &self.cached_history_group_information,
            self.cached_history_items_count,
            item_index,
        )
    }

    /// `GetGroupInformationFromGroupIndex` (`:587-612`): `(start_item_index,
    /// item_count_in_group)`, `(-1, -1)` out of range.
    pub fn get_group_information_from_group_index(&self, group_index: i32) -> (i32, i32) {
        usize::try_from(group_index)
            .ok()
            .and_then(|index| self.cached_group_information.get(index))
            .map_or((-1, -1), |cache| {
                (cache.start_item_index, cache.end_item_index - cache.start_item_index)
            })
    }

    /// `DataIndexToLayoutIndex` (`:616-647`): a group index skips the hidden empty groups.
    pub fn data_index_to_layout_index(&self, element_type: ElementType, index: i32) -> i32 {
        match element_type {
            ElementType::GroupHeader => {
                if self.hides_if_empty && 0 <= index && index < self.get_total_group_count() {
                    let result = self.cached_group_information[index as usize].non_empty_index_of_group;
                    result.min(self.get_total_layout_group_count() - 1)
                } else {
                    index
                }
            }
            ElementType::ItemContainer => index,
        }
    }

    /// `LayoutIndexToDataIndex` (`:649-681`): the last group occupying layout slot `index`.
    pub fn layout_index_to_data_index(&self, element_type: ElementType, index: i32) -> i32 {
        match element_type {
            ElementType::GroupHeader
                if self.hides_if_empty && self.get_total_group_count() != self.get_non_empty_group_count() =>
            {
                let position = self
                    .cached_group_information
                    .partition_point(|group| index >= group.non_empty_index_of_group);
                position as i32 - 1
            }
            _ => index,
        }
    }

    /// `GetTotalLayoutGroupCount` (`:683-686`).
    pub fn get_total_layout_group_count(&self) -> i32 {
        if self.hides_if_empty {
            self.get_non_empty_group_count()
        } else {
            self.get_total_group_count()
        }
    }

    /// `GetLayoutGroupSizes` (`:753-756`).
    pub fn get_layout_group_sizes(&self) -> &[u32] {
        if self.hides_if_empty {
            &self.non_empty_group_sizes
        } else {
            &self.group_sizes
        }
    }

    /// `GetTotalItemCount` (`.h:409`).
    pub fn get_total_item_count(&self) -> i32 {
        self.cached_items_count
    }
    /// `GetTotalGroupCount` (`.h:410`).
    pub fn get_total_group_count(&self) -> i32 {
        self.cached_group_information.len() as i32
    }
    /// `GetNonEmptyGroupCount` (`.h:411`).
    pub fn get_non_empty_group_count(&self) -> i32 {
        self.cached_non_empty_groups_count
    }
    /// `IsGrouping` (`.h:412`).
    pub fn is_grouping(&self) -> bool {
        self.cached_is_grouped
    }
    /// `WasGrouping` (`.h:413`).
    pub fn was_grouping(&self) -> bool {
        self.cached_was_grouped
    }
    /// `GetHidesIfEmpty` (`.h:406`).
    pub fn get_hides_if_empty(&self) -> bool {
        self.hides_if_empty
    }
    /// `PutHidesIfEmpty` (`.h:407`).
    pub fn put_hides_if_empty(&mut self, hides_if_empty: bool) {
        self.hides_if_empty = hides_if_empty;
    }
    /// `RegisterInterpretResetAsFullReset` (`.h:421`).
    pub fn register_interpret_reset_as_full_reset(&mut self) {
        self.interpret_item_collection_reset_as_full_reset = true;
    }
    /// `ShouldInterpretResetAsFullReset` (`.h:422`).
    pub fn should_interpret_reset_as_full_reset(&self) -> bool {
        self.interpret_item_collection_reset_as_full_reset
    }

    /// `GetLastElementInLayout` (`:1013-1049`) given the flat item count.
    pub fn get_last_element_in_layout(&self, total_item_count: i32) -> (i32, ElementType) {
        if self.is_grouping() {
            let target_group_index = self.layout_index_to_data_index(
                ElementType::GroupHeader,
                self.get_total_layout_group_count() - 1,
            );
            let (first_item_in_anchor_group, item_count_in_anchor_group) =
                self.get_group_information_from_group_index(target_group_index);
            if item_count_in_anchor_group == 0 {
                (target_group_index, ElementType::GroupHeader)
            } else {
                (
                    first_item_in_anchor_group + item_count_in_anchor_group - 1,
                    ElementType::ItemContainer,
                )
            }
        } else {
            (total_item_count - 1, ElementType::ItemContainer)
        }
    }
}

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

/// `get_CollectionView` + `get_CollectionGroups`: the host's groups, when its collection view
/// is grouped.
fn collection_groups(host: &DependencyObject) -> Option<Vec<CollectionViewGroup>> {
    ItemsControl::collection_view(host).and_then(|view| collection_view_source::groups(&view))
}

fn group_sizes(groups: &[CollectionViewGroup]) -> Vec<u32> {
    groups.iter().map(|group| group.count).collect()
}

/// `GetItem` (`:839-864`).
pub(crate) fn get_item(panel: &DependencyObject, index: i32) -> Value {
    items_host(panel)
        .and_then(|host| ItemCollection::get_at(&ItemsControl::view(&host), index as u32).ok())
        .unwrap_or(Value::Null)
}

/// `GetIndex` (`:866-995`) for an item: its index in the host's `View`, which for a grouped
/// source is the group's start plus the index inside the group.
pub(crate) fn get_index(panel: &DependencyObject, item: &Value) -> Option<i32> {
    let host = items_host(panel)?;
    let index = ItemCollection::index_of(&ItemsControl::view(&host), item);
    (index >= 0).then_some(index)
}

/// `GuaranteeCache` (`:106-200`): focus is looked up again once per pass, and the group cache
/// is built when it is not cached. No borrow of the panel state spans the host reads.
pub(crate) fn guarantee_cache(panel: &DependencyObject) {
    with_state(panel, |state| {
        state.focused_child = None;
    });
    let Some(host) = items_host(panel) else {
        return;
    };
    // UpdateGroupStyle's HidesIfEmpty (ModernCollectionBasePanel_Partial.cpp:233-249).
    let group_style = ItemsControl::get_group_style(&host, &Value::Null, 0);
    let hides_if_empty = group_style.as_deref().is_some_and(GroupStyle::hides_if_empty);
    let metrics_are_cached = with_state(panel, |state| {
        state.group_cache.put_hides_if_empty(hides_if_empty);
        state.group_cache.metrics_are_cached
    })
    .unwrap_or(true);
    if metrics_are_cached {
        return;
    }
    // If no GroupStyle is set, then many of our decisions to perform grouped layout make no
    // sense, so the items display as non-grouped (what ICG did for legacy panels).
    let grouped_sizes = group_style
        .is_some()
        .then(|| collection_groups(&host))
        .flatten()
        .map(|groups| group_sizes(&groups));
    let view_size = ItemCollection::size(&ItemsControl::view(&host)) as i32;
    with_state(panel, |state| state.group_cache.guarantee(grouped_sizes.as_deref(), view_size));
}

/// `ResetGroupCache` (`:265-277`).
pub(crate) fn reset_group_cache(panel: &DependencyObject) {
    with_state(panel, |state| state.group_cache.reset_group_cache());
}

/// `RenewCacheAfterMutation` (`:316-489`): only one index is not -1.
pub(crate) fn renew_cache_after_mutation(
    panel: &DependencyObject,
    item_index_added: i32,
    item_index_removed: i32,
    group_index_added: i32,
    group_index_removed: i32,
) {
    let host = items_host(panel);
    let current_sizes = host.as_deref().and_then(collection_groups).map(|groups| group_sizes(&groups));
    let view_size = host.map_or(0, |host| ItemCollection::size(&ItemsControl::view(&host)) as i32);
    with_state(panel, |state| {
        state.group_cache.renew_cache_after_mutation(
            item_index_added,
            item_index_removed,
            group_index_added,
            group_index_removed,
            current_sizes.as_deref(),
            view_size,
        );
    });
}

/// Reads the group cache.
pub(crate) fn with_group_cache<R>(panel: &DependencyObject, f: impl FnOnce(&GroupCacheState) -> R) -> Option<R> {
    with_state(panel, |state| f(&state.group_cache))
}

/// The layout groups the strategy reads (`GetGroupInformationFromGroupIndexImpl` over every
/// layout group index): `(start_item_index, item_count)` each.
pub(crate) fn layout_groups(panel: &DependencyObject) -> Vec<(i32, i32)> {
    with_group_cache(panel, |cache| {
        if !cache.is_grouping() {
            return Vec::new();
        }
        (0..cache.get_total_layout_group_count())
            .map(|layout_index| {
                let data_index = cache.layout_index_to_data_index(ElementType::GroupHeader, layout_index);
                cache.get_group_information_from_group_index(data_index)
            })
            .collect()
    })
    .unwrap_or_default()
}

impl ModernCollectionBasePanel {
    /// `IsGrouping`: whether the panel lays out a grouped source (a grouped collection view
    /// with a group style), as of the last cache guarantee.
    pub fn is_grouping(panel: &DependencyObject) -> bool {
        with_group_cache(panel, GroupCacheState::is_grouping).unwrap_or(false)
    }

    /// `GetGroupInformationFromItemIndex`: `(index_of_group, index_inside_group,
    /// item_count_in_group)` in data group indices, -1 each when not grouping.
    pub fn get_group_information_from_item_index(panel: &DependencyObject, item_index: i32) -> (i32, i32, i32) {
        with_group_cache(panel, |cache| cache.get_group_information_from_item_index(item_index))
            .unwrap_or((-1, -1, -1))
    }

    /// `GetGroupInformationFromGroupIndex`: `(start_item_index, item_count_in_group)`.
    pub fn get_group_information_from_group_index(panel: &DependencyObject, group_index: i32) -> (i32, i32) {
        with_group_cache(panel, |cache| cache.get_group_information_from_group_index(group_index))
            .unwrap_or((-1, -1))
    }

    /// The cache manager's `GetGroup` (`:825-836`): the `CollectionViewGroup` at `group_index`
    /// (header generation reads it, 08-47).
    pub fn get_group(panel: &DependencyObject, group_index: i32) -> Option<CollectionViewGroup> {
        let host = items_host(panel)?;
        collection_groups(&host)?.get(usize::try_from(group_index).ok()?).cloned()
    }

    /// The cache manager's `ResetGroupCacheIfGroupCountsMismatch` (`:279-311`).
    pub fn reset_group_cache_if_group_counts_mismatch(panel: &DependencyObject) {
        let count = items_host(panel).and_then(|host| collection_groups(&host)).map(|groups| groups.len());
        with_state(panel, |state| state.group_cache.reset_group_cache_if_group_counts_mismatch(count));
    }

    /// The cache manager's `GetLastElementInLayout`.
    pub fn get_last_element_in_layout(panel: &DependencyObject) -> (i32, ElementType) {
        let total = total_item_count(panel);
        with_group_cache(panel, |cache| cache.get_last_element_in_layout(total))
            .unwrap_or((total - 1, ElementType::ItemContainer))
    }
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
