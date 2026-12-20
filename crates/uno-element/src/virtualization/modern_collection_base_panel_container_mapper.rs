//! `ModernCollectionBasePanel::ContainerManager`: the contiguous block of realized ("valid")
//! elements, its mapping onto the panel's `Children` sections, and pinned elements (LAYT-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_ContainerMapper_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_Partial.h (ContainerManager, `:560-900`)
//!
//! `Children` is laid out as WinUI's: `[valid headers][valid containers][garbage]`. Each valid
//! block is a deque of weak element references (a `None` is a sentinel) starting at
//! `indices_of_first_valid_element[type]`; `element_indices_for_children[type]` maps the data
//! index of every non-sentinel valid element to its position in its visual section. A
//! recycled generated element moves to the garbage section and stays in the tree.
//!
//! Ported in 07-26: `GetElementAtValidIndex`/`GetElementAtDataIndex` (`:243-271`),
//! `PlaceInValidElements` (`:336-425`), `RemoveFromValidElements` (`:440-519`), `RemoveAllValidElements` (`:521-560`),
//! `PlaceInGarbageRegionIfNotInChildren` (`:562-577`), `TrimEdgeSentinels` (`:595-628`), `RemoveFromVisualChildren` (`:630-758`),
//! `ElementUnpinned` (`:760-800`), `AddToVisualChildren` (`:802-864`), the pinned-element
//! registry (`GetElementFromPinnedElements` `:1214-1250`, `RegisterPinnedElement` `:1252-1280`,
//! `UnregisterPinnedElement` `:1282-1325`, `FilterPinnedContainers` `:1327-1362`,
//! `GetIsElementPinned` `:1364-1409`, `GetIsIndexPinned` `:1411-1422`), `IICM_ContainerFromIndex`
//! from `Interface_IndexFromElement`'s family (`:911-1157`), and the index helpers of the header.
//! Ported in 07-27: the focused-container slot (`SetFocusedContainer`/`GetFocusedContainer`/
//! `ResetFocusedContainer`, `:1596-1659`), which counts as pinned, `Interface_DataItemFromElement`
//! (`:883-908`) and `Interface_ElementFromDataItem` without the host suggestion and holding area
//! (`:1046-1156`).
//!
//! Also in 07-27: `Reset` without headers (`:63-241`), `IsItemConnected` (`:273-285`),
//! `UpdateDataIndexForFirstValidElement` (`:322-334`), `InsertSentinelElement` (`:427-438`),
//! `UnregisterPinnedElement` (`:1282-1325`) and the data-change handlers `OnDataItemAdded`/
//! `OnDataItemRemoved`/`OnDataItemReplaced` (`:1440-1594`).
//!
//! Not ported yet: `Refresh`/`ClearPinAndFocus` (`:34-61`) with `RefreshImpl` (08-04); the
//! focused-header slot (`:1661-1716`); `HoldForPrepare`/`ResetAfterPrepare` (`:1721-1736`) with ContainerContentChanging in
//! 08-04.

use std::collections::VecDeque;

use uno_base::{Strong, Weak};
use uno_props::{DependencyObject, Value};

use crate::ui_element_collection::UIElementCollection;
use crate::virtualization::modern_collection_base_panel::{element_key, with_state};
use crate::virtualization::modern_collection_base_panel_cache_manager as cache_manager;
use crate::virtualization::modern_collection_base_panel_iicg2 as iicg2;

/// `xaml_controls::ElementType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementType {
    GroupHeader = 0,
    ItemContainer = 1,
}

/// `ContainerManager::PinnedElementInfo` (`:868-909`).
#[derive(Clone)]
pub(crate) struct PinnedElementInfo {
    element: Weak<DependencyObject>,
    index: i32,
}

/// `ContainerManager` (`ModernCollectionBasePanel_Partial.h:560-900`).
#[derive(Default)]
pub(crate) struct ContainerManager {
    valid_elements: [VecDeque<Option<Weak<DependencyObject>>>; 2],
    indices_of_first_valid_element: [i32; 2],
    element_indices_for_children: [VecDeque<i32>; 2],
    pinned_elements: [Vec<PinnedElementInfo>; 2],
    /// `m_focusedContainer`: a focused container kept out of recycling while it is outside the
    /// valid range. It acts as pinned.
    focused_container: Option<PinnedElementInfo>,
    /// `m_lastFoundIndexElements`: where `Interface_IndexFromElement` starts its search.
    last_found_index_elements: [i32; 2],
}

impl ContainerManager {
    pub(crate) fn new() -> Self {
        ContainerManager {
            indices_of_first_valid_element: [-1, -1],
            ..Default::default()
        }
    }

    /// `GetElementAtValidIndex` (`:243-255`).
    pub(crate) fn get_element_at_valid_index(
        &self,
        ty: ElementType,
        index_in_valid_elements: i32,
    ) -> Option<Strong<DependencyObject>> {
        if !self.is_valid_element_index_within_bounds(ty, index_in_valid_elements) {
            return None;
        }
        self.valid_elements[ty as usize][index_in_valid_elements as usize]
            .as_ref()
            .and_then(Weak::upgrade)
    }

    /// `GetElementAtDataIndex` (`:257-271`).
    pub(crate) fn get_element_at_data_index(
        &self,
        ty: ElementType,
        data_index: i32,
    ) -> Option<Strong<DependencyObject>> {
        let valid_index = self.get_valid_element_index_from_data_index(ty, data_index);
        self.get_element_at_valid_index(ty, valid_index)
    }

    pub(crate) fn get_container_at_valid_index(&self, index: i32) -> Option<Strong<DependencyObject>> {
        self.get_element_at_valid_index(ElementType::ItemContainer, index)
    }

    pub(crate) fn get_container_at_item_index(&self, item_index: i32) -> Option<Strong<DependencyObject>> {
        self.get_element_at_data_index(ElementType::ItemContainer, item_index)
    }

    /// `GetValidElementCount` (`.h:647`).
    pub(crate) fn get_valid_element_count(&self, ty: ElementType) -> i32 {
        self.valid_elements[ty as usize].len() as i32
    }

    pub(crate) fn get_valid_container_count(&self) -> i32 {
        self.get_valid_element_count(ElementType::ItemContainer)
    }

    /// `GetDataIndexFromValidIndex` (`.h:652-653`).
    pub(crate) fn get_data_index_from_valid_index(&self, ty: ElementType, index_in_valid_elements: i32) -> i32 {
        index_in_valid_elements + self.indices_of_first_valid_element[ty as usize]
    }

    pub(crate) fn get_item_index_from_valid_index(&self, index: i32) -> i32 {
        self.get_data_index_from_valid_index(ElementType::ItemContainer, index)
    }

    /// `GetValidElementIndexFromDataIndex` (`.h:663-668`).
    pub(crate) fn get_valid_element_index_from_data_index(&self, ty: ElementType, data_index: i32) -> i32 {
        let first = self.indices_of_first_valid_element[ty as usize];
        if first == -1 { first } else { data_index - first }
    }

    pub(crate) fn get_valid_container_index_from_item_index(&self, item_index: i32) -> i32 {
        self.get_valid_element_index_from_data_index(ElementType::ItemContainer, item_index)
    }

    /// `IsValidElementIndexWithinBounds` (`.h:673-674`).
    pub(crate) fn is_valid_element_index_within_bounds(&self, ty: ElementType, index: i32) -> bool {
        index >= 0 && index < self.get_valid_element_count(ty)
    }

    /// `TrimEdgeSentinels` (`:595-601`).
    pub(crate) fn trim_edge_sentinels(&mut self) {
        self.trim_edge_sentinels_of(ElementType::GroupHeader);
        self.trim_edge_sentinels_of(ElementType::ItemContainer);
    }

    /// `TrimEdgeSentinels(type)` (`:603-628`).
    fn trim_edge_sentinels_of(&mut self, ty: ElementType) {
        let valid = &mut self.valid_elements[ty as usize];
        while valid.back().is_some_and(Option::is_none) {
            valid.pop_back();
        }
        let mut removal_count = 0;
        while valid.front().is_some_and(Option::is_none) {
            valid.pop_front();
            removal_count += 1;
        }
        self.indices_of_first_valid_element[ty as usize] += removal_count;
    }

    /// `StartOfVisualSection` (`.h:853`): headers first, containers right after.
    pub(crate) fn start_of_visual_section(&self, ty: ElementType) -> i32 {
        match ty {
            ElementType::GroupHeader => 0,
            ElementType::ItemContainer => self.size_of_visual_section(ElementType::GroupHeader),
        }
    }

    /// `SizeOfVisualSection` (`.h:854`).
    pub(crate) fn size_of_visual_section(&self, ty: ElementType) -> i32 {
        self.element_indices_for_children[ty as usize].len() as i32
    }

    /// `StartOfGarbageSection` (`.h:866`).
    pub(crate) fn start_of_garbage_section(&self) -> i32 {
        self.size_of_visual_section(ElementType::GroupHeader)
            + self.size_of_visual_section(ElementType::ItemContainer)
    }

    /// `GetElementFromPinnedElements` (`:1214-1250`).
    pub(crate) fn get_element_from_pinned_elements(
        &self,
        ty: ElementType,
        index: i32,
    ) -> Option<Strong<DependencyObject>> {
        if ty == ElementType::ItemContainer
            && let Some(focused) = self.focused_container.as_ref().filter(|info| info.index == index)
        {
            return focused.element.upgrade();
        }
        self.pinned_elements[ty as usize]
            .iter()
            .find(|info| info.index == index)
            .and_then(|info| info.element.upgrade())
    }

    /// `GetContainerFromPinnedContainers`.
    pub(crate) fn get_container_from_pinned_containers(&self, index: i32) -> Option<Strong<DependencyObject>> {
        self.get_element_from_pinned_elements(ElementType::ItemContainer, index)
    }

    /// `RegisterPinnedElement` (`:1252-1280`): a no-op when the index is already pinned.
    pub(crate) fn register_pinned_element(
        &mut self,
        ty: ElementType,
        index: i32,
        element: &Strong<DependencyObject>,
    ) {
        if self.get_is_index_pinned(ty, index) {
            return;
        }
        self.pinned_elements[ty as usize].push(PinnedElementInfo {
            element: element.downgrade(),
            index,
        });
    }

    /// `GetIsElementPinned` (`:1364-1409`): the pinned data index of `element`, if pinned.
    /// The focused container counts as pinned.
    pub(crate) fn get_is_element_pinned(&self, ty: ElementType, element: &DependencyObject) -> Option<i32> {
        let is = |info: &&PinnedElementInfo| info.element.upgrade().is_some_and(|pinned| std::ptr::eq(&*pinned, element));
        if ty == ElementType::ItemContainer
            && let Some(focused) = self.focused_container.as_ref().filter(is)
        {
            return Some(focused.index);
        }
        self.pinned_elements[ty as usize].iter().find(is).map(|info| info.index)
    }

    /// `GetFocusedContainer` (`:1619-1636`): the focused slot's item index and container.
    pub(crate) fn get_focused_container(&self) -> Option<(i32, Strong<DependencyObject>)> {
        let info = self.focused_container.as_ref()?;
        Some((info.index, info.element.upgrade()?))
    }

    /// `HasFocusedContainer`.
    pub(crate) fn has_focused_container(&self) -> bool {
        self.focused_container.is_some()
    }

    /// `GetIsIndexFocused`.
    pub(crate) fn get_is_index_focused(&self, ty: ElementType, index: i32) -> bool {
        ty == ElementType::ItemContainer && self.focused_container.as_ref().is_some_and(|info| info.index == index)
    }

    /// `Interface_IndexFromElement` (`:910-1011`) without the preparation holding area and the
    /// focused slot: a fanning-out search of the valid elements from the last found position
    /// (lookups usually hit adjacent elements), then the pinned elements; -1 when not found.
    pub(crate) fn index_from_element(&mut self, ty: ElementType, element: &DependencyObject) -> i32 {
        let valid = &self.valid_elements[ty as usize];
        let len = valid.len() as i32;
        let matches = |index: i32| {
            valid[index as usize]
                .as_ref()
                .and_then(Weak::upgrade)
                .is_some_and(|candidate| std::ptr::eq(&*candidate, element))
        };
        let mut last_found_at_index = self.last_found_index_elements[ty as usize];
        if last_found_at_index < 0 || last_found_at_index >= len {
            // Nothing of use here.
            last_found_at_index = 0;
        }
        let (mut forward, mut reverse) = (last_found_at_index, last_found_at_index - 1);
        let mut found_at_index = -1;
        while forward < len || reverse >= 0 {
            if forward < len {
                if matches(forward) {
                    found_at_index = forward;
                    break;
                }
                forward += 1;
            }
            if reverse >= 0 {
                if matches(reverse) {
                    found_at_index = reverse;
                    break;
                }
                reverse -= 1;
            }
        }
        self.last_found_index_elements[ty as usize] = found_at_index;
        if found_at_index > -1 {
            // In the regular valid elements section.
            self.get_data_index_from_valid_index(ty, found_at_index)
        } else {
            // Could be in the pinned elements.
            self.get_is_element_pinned(ty, element).unwrap_or(-1)
        }
    }

    /// `IsItemConnected` (`:273-285`): a realized container in the valid range for `index`.
    pub(crate) fn is_item_connected(&self, index: i32) -> bool {
        let count = self.get_valid_container_count();
        count > 0
            && index >= self.get_item_index_from_valid_index(0)
            && index <= self.get_item_index_from_valid_index(count - 1)
            && self.get_container_at_item_index(index).is_some()
    }

    /// `UpdateDataIndexForFirstValidElement` (`:322-334`): an insertion or removal before the
    /// valid block moves its data indices.
    pub(crate) fn update_data_index_for_first_valid_element(&mut self, ty: ElementType, data_index: i32) {
        let t = ty as usize;
        let difference = data_index - self.indices_of_first_valid_element[t];
        self.indices_of_first_valid_element[t] = data_index;
        for value in self.element_indices_for_children[t].iter_mut() {
            *value += difference;
        }
    }

    /// `InsertSentinelElement` (`:427-438`): a sentinel inside (or at the edge of) the valid block.
    pub(crate) fn insert_sentinel_element(&mut self, ty: ElementType, data_index: i32) {
        let valid_index = self.get_valid_element_index_from_data_index(ty, data_index);
        self.valid_elements[ty as usize].insert(valid_index.max(0) as usize, None);
    }

    /// `OnDataItemAdded` (`:1440-1482`): indices at or after the insertion move up by one.
    pub(crate) fn on_data_item_added(&mut self, ty: ElementType, index: i32) {
        let t = ty as usize;
        // An insertion in front of the valid block moves its first index.
        if self.get_valid_element_count(ty) > 0 && index <= self.indices_of_first_valid_element[t] {
            self.indices_of_first_valid_element[t] += 1;
        }
        for element in self.element_indices_for_children[t].iter_mut() {
            if index <= *element {
                *element += 1;
            }
        }
        // The focused container acts as pinned.
        if ty == ElementType::ItemContainer
            && let Some(focused) = self.focused_container.as_mut()
            && focused.index >= index
        {
            focused.index += 1;
        }
        for pinned in self.pinned_elements[t].iter_mut() {
            if pinned.index >= index {
                pinned.index += 1;
            }
        }
    }

    /// `GetIsIndexPinned` (`:1411-1422`).
    pub(crate) fn get_is_index_pinned(&self, ty: ElementType, index: i32) -> bool {
        self.pinned_elements[ty as usize].iter().any(|info| info.index == index)
    }

    /// The pinned containers with their item indices (the input of `FilterPinnedContainers`'s
    /// predicate).
    pub(crate) fn get_pinned_containers(&self) -> Vec<(i32, Strong<DependencyObject>)> {
        self.pinned_elements[ElementType::ItemContainer as usize]
            .iter()
            .filter_map(|info| Some((info.index, info.element.upgrade()?)))
            .collect()
    }

    /// `FilterPinnedContainers` (`:1327-1362`), first half: removes the pinned containers the
    /// filter rejects and returns them for `ElementUnpinned`.
    pub(crate) fn take_unpinned_containers(
        &mut self,
        keep: impl Fn(i32) -> bool,
    ) -> Vec<(i32, Strong<DependencyObject>)> {
        let pinned = &mut self.pinned_elements[ElementType::ItemContainer as usize];
        let mut unpinned = Vec::new();
        pinned.retain(|info| {
            if keep(info.index) {
                return true;
            }
            if let Some(element) = info.element.upgrade() {
                unpinned.push((info.index, element));
            }
            false
        });
        unpinned
    }
}

/// Whether `element` is a generated container (`GetElementIsGenerated`).
fn is_generated(panel: &DependencyObject, element: &DependencyObject) -> bool {
    with_state(panel, |state| {
        state
            .virtualization_information
            .get(&element_key(element))
            .is_some_and(|info| info.is_generated)
    })
    .unwrap_or(false)
}

/// `SetElementIsRealized`.
fn set_element_is_realized(panel: &DependencyObject, element: &DependencyObject, realized: bool) {
    with_state(panel, |state| {
        state
            .virtualization_information
            .entry(element_key(element))
            .or_default()
            .is_realized = realized;
    });
}

fn children(panel: &DependencyObject) -> Option<Strong<DependencyObject>> {
    cache_manager::get_children(panel)
}

fn index_in_children(children: &DependencyObject, element: &Strong<DependencyObject>) -> Option<u32> {
    let index = UIElementCollection::index_of(children, &Value::Object(element.clone()));
    (index >= 0).then_some(index as u32)
}

/// `PlaceInValidElements` (`:336-425`): adds `element` (or a sentinel) for `data_index` to the
/// valid block, then moves or inserts it into its visual section.
pub(crate) fn place_in_valid_elements(
    panel: &Strong<DependencyObject>,
    ty: ElementType,
    data_index: i32,
    element: Option<&Strong<DependencyObject>>,
) {
    let weak = element.map(Strong::downgrade);
    // The element being replaced by a sentinel leaves its visual section first.
    let displaced = with_state(panel, |state| {
        let cm = &mut state.container_manager;
        let t = ty as usize;
        let count = cm.get_valid_element_count(ty);
        let first = cm.indices_of_first_valid_element[t];
        let is_valid_range_insertion = cm.valid_elements[t].is_empty()
            || data_index == first - 1
            || data_index == first + count;
        if is_valid_range_insertion {
            let index_in_valid_elements = if cm.valid_elements[t].is_empty() { 0 } else { data_index - first };
            // A range made only of a sentinel does us no good: no-op.
            if weak.is_some() || !cm.valid_elements[t].is_empty() {
                cm.valid_elements[t].insert(index_in_valid_elements.max(0) as usize, weak.clone());
                if index_in_valid_elements <= 0 {
                    cm.indices_of_first_valid_element[t] = data_index;
                }
            }
            None
        } else {
            let index_in_valid_elements = (data_index - first) as usize;
            let existing = cm.valid_elements[t][index_in_valid_elements]
                .as_ref()
                .and_then(Weak::upgrade);
            if cm.valid_elements[t].len() > 1 || weak.is_some() {
                cm.valid_elements[t][index_in_valid_elements] = weak.clone();
                existing
            } else {
                // Replacing the only element with a sentinel: blow the range away.
                cm.valid_elements[t].clear();
                cm.indices_of_first_valid_element[t] = -1;
                existing
            }
        }
    })
    .flatten();
    if let Some(displaced) = displaced {
        remove_from_visual_children(panel, ty, data_index, Some(&displaced), false);
    }
    add_to_visual_children(panel, ty, data_index, element);
}

/// `RemoveFromValidElements` (`:440-519`): drops the valid slot at `index_in_valid_elements`;
/// removing at an end also trims the sentinels left on that end (bounded by `gate_index`).
pub(crate) fn remove_from_valid_elements(
    panel: &Strong<DependencyObject>,
    ty: ElementType,
    index_in_valid_elements: i32,
    is_for_data_removal: bool,
    gate_index: i32,
) {
    let (data_index, element) = with_state(panel, |state| {
        let cm = &state.container_manager;
        (
            cm.get_data_index_from_valid_index(ty, index_in_valid_elements),
            cm.get_element_at_valid_index(ty, index_in_valid_elements),
        )
    })
    .unwrap_or((-1, None));
    remove_from_visual_children(panel, ty, data_index, element.as_ref(), is_for_data_removal);

    with_state(panel, |state| {
        let cm = &mut state.container_manager;
        let t = ty as usize;
        let len = cm.valid_elements[t].len() as i32;
        if index_in_valid_elements == 0 {
            cm.valid_elements[t].pop_front();
            if !is_for_data_removal {
                cm.indices_of_first_valid_element[t] += 1;
            }
            while cm.valid_elements[t].front().is_some_and(Option::is_none)
                && (gate_index == -1 || cm.indices_of_first_valid_element[t] < gate_index)
            {
                cm.valid_elements[t].pop_front();
                cm.indices_of_first_valid_element[t] += 1;
            }
        } else if index_in_valid_elements == len - 1 {
            loop {
                cm.valid_elements[t].pop_back();
                let first = cm.indices_of_first_valid_element[t];
                let size = cm.valid_elements[t].len() as i32;
                if !(cm.valid_elements[t].back().is_some_and(Option::is_none)
                    && (gate_index == -1 || first + size - 1 > gate_index))
                {
                    break;
                }
            }
        } else {
            cm.valid_elements[t].remove(index_in_valid_elements as usize);
        }

        if is_for_data_removal {
            for element in cm.element_indices_for_children[t].iter_mut() {
                if data_index < *element {
                    *element -= 1;
                }
            }
        }

        if cm.valid_elements[t].is_empty() {
            cm.indices_of_first_valid_element[t] = -1;
        }
    });
}

/// `RemoveFromValidContainers`.
pub(crate) fn remove_from_valid_containers(
    panel: &Strong<DependencyObject>,
    index_in_valid_containers: i32,
    is_for_item_removal: bool,
) {
    remove_from_valid_elements(panel, ElementType::ItemContainer, index_in_valid_containers, is_for_item_removal, -1);
}

/// `RemoveAllValidElements` (`:521-560`): every valid element of `ty` moves to the garbage
/// section (a non-generated, unpinned container leaves the tree).
pub(crate) fn remove_all_valid_elements(panel: &Strong<DependencyObject>, ty: ElementType) {
    let Some(children) = children(panel) else {
        return;
    };
    loop {
        let section = with_state(panel, |state| {
            let cm = &state.container_manager;
            (cm.size_of_visual_section(ty), cm.start_of_visual_section(ty), cm.start_of_garbage_section())
        });
        let Some((size, start, garbage)) = section else {
            return;
        };
        if size <= 0 {
            break;
        }
        let child_collection_index = (start + size - 1) as u32;
        let Ok(Value::Object(child)) = UIElementCollection::get_at(&children, child_collection_index) else {
            break;
        };
        set_element_is_realized(panel, &child, false);
        let pinned = with_state(panel, |state| state.container_manager.get_is_element_pinned(ty, &child).is_some())
            .unwrap_or(false);
        let force_remove = !is_generated(panel, &child) && !pinned;
        // The index map shrinks first, so the garbage section starts one earlier.
        with_state(panel, |state| {
            state.container_manager.element_indices_for_children[ty as usize].pop_back();
        });
        if ty == ElementType::GroupHeader || force_remove {
            if ty == ElementType::GroupHeader {
                super::modern_collection_base_panel_sticky_headers::remove_sticky_header(&child);
            }
            let _ = UIElementCollection::remove_at(&children, child_collection_index);
            with_state(panel, |state| {
                state.virtualization_information.remove(&element_key(&child));
            });
        } else {
            UIElementCollection::move_internal(&children, child_collection_index, (garbage - 1).max(0) as u32);
        }
    }
    with_state(panel, |state| {
        let cm = &mut state.container_manager;
        cm.indices_of_first_valid_element[ty as usize] = -1;
        cm.valid_elements[ty as usize].clear();
    });
}

/// `RemoveAllValidContainers`.
pub(crate) fn remove_all_valid_containers(panel: &Strong<DependencyObject>) {
    remove_all_valid_elements(panel, ElementType::ItemContainer);
}

/// `PlaceInGarbageRegionIfNotInChildren` (`:562-577`).
pub(crate) fn place_in_garbage_region_if_not_in_children(
    panel: &Strong<DependencyObject>,
    element: &Strong<DependencyObject>,
) {
    if let Some(children) = children(panel)
        && index_in_children(&children, element).is_none()
    {
        let _ = UIElementCollection::append(&children, Value::Object(element.clone()));
    }
}

/// `RemoveFromVisualChildren` (`:630-758`): a realized element leaves its visual section,
/// either to the garbage section or out of `Children`.
pub(crate) fn remove_from_visual_children(
    panel: &Strong<DependencyObject>,
    ty: ElementType,
    index: i32,
    element: Option<&Strong<DependencyObject>>,
    is_for_element_removal: bool,
) {
    let Some(element) = element else {
        return;
    };
    let Some(children) = children(panel) else {
        return;
    };
    let found = with_state(panel, |state| {
        let cm = &mut state.container_manager;
        let map = &mut cm.element_indices_for_children[ty as usize];
        let position = map.binary_search(&index).ok()?;
        let child_index = cm.start_of_visual_section(ty) + position as i32;
        Some((position, child_index))
    })
    .flatten();
    let Some((position, child_index)) = found else {
        return;
    };
    let is_pinned = with_state(panel, |state| state.container_manager.get_is_element_pinned(ty, element).is_some())
        .unwrap_or(false);
    let generated = is_generated(panel, element);
    // Item containers that are being removed, or non-generated unpinned ones, leave the tree.
    let remove_item_container =
        ty == ElementType::ItemContainer && (is_for_element_removal || (!generated && !is_pinned));
    // Release obsolete headers separately from the item recycle queue.
    let remove_group_header = ty == ElementType::GroupHeader && !is_pinned;

    // The index map entry goes first so the garbage section boundary is current.
    with_state(panel, |state| {
        state.container_manager.element_indices_for_children[ty as usize].remove(position);
    });
    let mut removed = false;
    if remove_item_container || remove_group_header {
        if remove_group_header {
            super::modern_collection_base_panel_sticky_headers::remove_sticky_header(element);
        }
        let _ = UIElementCollection::remove_at(&children, child_index as u32);
        removed = true;
    } else {
        let garbage = with_state(panel, |state| state.container_manager.start_of_garbage_section()).unwrap_or(0);
        // `MoveInternal(childIndex, StartOfGarbageSection())`: the element ends up first in the
        // garbage section, i.e. at the new start of garbage.
        UIElementCollection::move_internal(&children, child_index as u32, garbage as u32);
    }
    if !is_pinned || removed {
        set_element_is_realized(panel, element, false);
    }
    if removed {
        with_state(panel, |state| {
            if remove_group_header || !state.virtualization_information.get(&element_key(element)).is_some_and(|i| i.is_generated) {
                state.virtualization_information.remove(&element_key(element));
            }
        });
    }
}

/// `ElementUnpinned` (`:760-800`).
pub(crate) fn element_unpinned(
    panel: &Strong<DependencyObject>,
    ty: ElementType,
    index: i32,
    element: &Strong<DependencyObject>,
    remove_non_generated_container: bool,
) {
    let outside = with_state(panel, |state| {
        let cm = &state.container_manager;
        cm.get_is_element_pinned(ty, element).is_none()
            && state.window_state.valid_window_calculation
            && !cm.is_valid_element_index_within_bounds(ty, cm.get_valid_element_index_from_data_index(ty, index))
    })
    .unwrap_or(false);
    if !outside {
        return;
    }
    if remove_non_generated_container
        && !is_generated(panel, element)
        && let Some(children) = children(panel)
        && let Some(found) = index_in_children(&children, element)
    {
        // Moved to the garbage section to keep focus; now it leaves the tree.
        let _ = UIElementCollection::remove_at(&children, found);
    }
    set_element_is_realized(panel, element, false);
}

/// `SetFocusedContainer` (`:1598-1617`): `element` takes the focused slot for `item_index`
/// (`None` with -1 clears it). The previous occupant is unpinned first.
pub(crate) fn set_focused_container(
    panel: &Strong<DependencyObject>,
    item_index: i32,
    element: Option<&Strong<DependencyObject>>,
) {
    reset_focused_container(panel, true);
    if let Some(element) = element.filter(|_| item_index >= 0) {
        with_state(panel, |state| {
            state.container_manager.focused_container = Some(PinnedElementInfo {
                element: element.downgrade(),
                index: item_index,
            });
        });
    }
}

/// `ResetFocusedContainer` (`:1638-1659`): clears the focused slot and unpins its container.
pub(crate) fn reset_focused_container(panel: &Strong<DependencyObject>, remove_non_generated_container: bool) {
    let previous = with_state(panel, |state| state.container_manager.focused_container.take()).flatten();
    if let Some(previous) = previous
        && let Some(element) = previous.element.upgrade()
    {
        element_unpinned(panel, ElementType::ItemContainer, previous.index, &element, remove_non_generated_container);
    }
}

/// `UnregisterPinnedElement` (`:1282-1325`): unpins the element at `index`, if any.
pub(crate) fn unregister_pinned_element(panel: &Strong<DependencyObject>, ty: ElementType, index: i32) {
    let removed = with_state(panel, |state| {
        let pinned = &mut state.container_manager.pinned_elements[ty as usize];
        let position = pinned.iter().position(|info| info.index == index)?;
        pinned.remove(position).element.upgrade()
    })
    .flatten();
    if let Some(removed) = removed {
        element_unpinned(panel, ty, index, &removed, true);
    }
}

/// `OnDataItemRemoved` (`:1484-1531`): the pinned or focused element of the removed item goes,
/// and later pinned indices move down by one.
pub(crate) fn on_data_item_removed(panel: &Strong<DependencyObject>, ty: ElementType, index: i32) {
    unregister_pinned_element(panel, ty, index);
    if ty == ElementType::ItemContainer {
        let focused_index =
            with_state(panel, |state| state.container_manager.focused_container.as_ref().map(|info| info.index))
                .flatten();
        match focused_index {
            Some(focused) if focused > index => with_state(panel, |state| {
                if let Some(info) = state.container_manager.focused_container.as_mut() {
                    info.index -= 1;
                }
            })
            .unwrap_or(()),
            // Unregistering a pin does not reset focus: the focused container may be pinned
            // for another reason.
            Some(focused) if focused == index => reset_focused_container(panel, true),
            _ => {}
        }
    }
    with_state(panel, |state| {
        for pinned in state.container_manager.pinned_elements[ty as usize].iter_mut() {
            if pinned.index > index {
                pinned.index -= 1;
            }
        }
    });
}

/// `OnDataItemReplaced` (`:1533-1594`): `new_element` takes the replaced element's valid slot
/// and child position; the old one leaves for the garbage section (a non-generated container
/// leaves the tree).
pub(crate) fn on_data_item_replaced(
    panel: &Strong<DependencyObject>,
    ty: ElementType,
    index: i32,
    new_element: &Strong<DependencyObject>,
) {
    let Some(children) = children(panel) else {
        return;
    };
    let old = with_state(panel, |state| {
        let cm = &mut state.container_manager;
        let valid_index = cm.get_valid_element_index_from_data_index(ty, index);
        if !cm.is_valid_element_index_within_bounds(ty, valid_index) {
            return (None, cm.start_of_garbage_section());
        }
        let old = cm.valid_elements[ty as usize][valid_index as usize]
            .as_ref()
            .and_then(Weak::upgrade);
        cm.valid_elements[ty as usize][valid_index as usize] = Some(new_element.downgrade());
        let position = match cm.element_indices_for_children[ty as usize].binary_search(&index) {
            Ok(position) | Err(position) => position,
        };
        (old, cm.start_of_visual_section(ty) + position as i32)
    });
    let Some((old, mut child_index)) = old else {
        return;
    };
    if let Some(old) = &old {
        let garbage = with_state(panel, |state| state.container_manager.start_of_garbage_section()).unwrap_or(0);
        if ty == ElementType::ItemContainer && !is_generated(panel, old) {
            // A container that is its own item leaves the children (the remove transition).
            let _ = UIElementCollection::remove_at(&children, child_index as u32);
        } else {
            // `MoveInternal(childIndex, StartOfGarbageSection())`: the section still counts the old
            // element, so it moves to the section's last slot; the new element's insertion
            // below makes that the first garbage slot.
            UIElementCollection::move_internal(&children, child_index as u32, (garbage - 1).max(0) as u32);
        }
        set_element_is_realized(panel, old, false);
    } else {
        child_index = with_state(panel, |state| state.container_manager.start_of_garbage_section()).unwrap_or(0);
    }
    match index_in_children(&children, new_element) {
        None => {
            let _ = UIElementCollection::insert_at(&children, child_index as u32, Value::Object(new_element.clone()));
        }
        Some(found) => UIElementCollection::move_internal(&children, found, child_index as u32),
    }
    set_element_is_realized(panel, new_element, true);
}

/// `Reset` (`:63-241`) without headers: indices are no longer trusted, but the links between
/// containers and items are. Each pinned (and the focused) container whose item is still in
/// the collection is regenerated at the item's new index; the others are unpinned and recycled.
pub(crate) fn reset(panel: &Strong<DependencyObject>) {
    // The focused container is set aside so it does not count as pinned meanwhile.
    let mut focused =
        with_state(panel, |state| state.container_manager.focused_container.take()).flatten();
    let pinned: Vec<PinnedElementInfo> = with_state(panel, |state| {
        std::mem::take(&mut state.container_manager.pinned_elements[ElementType::ItemContainer as usize])
    })
    .unwrap_or_default();
    let mut kept = Vec::new();
    for info in pinned {
        let Some(old_container) = info.element.upgrade() else {
            continue;
        };
        let is_pinned_container_also_focused =
            focused.as_ref().is_some_and(|f| f.element.upgrade().is_some_and(|e| e.ptr_eq(&old_container)));
        if is_pinned_container_also_focused {
            // Avoid a double reset of this container.
            focused = None;
        }
        let item = interface_data_item_from_element(panel, &old_container);
        match cache_manager::get_index(panel, &item) {
            Some(new_item_index) => {
                // Recycling does not work while pinned: it is out of the list here.
                iicg2::recycle_container(panel, &old_container);
                let Some(new_container) = iicg2::generate_container_at_index(panel, new_item_index) else {
                    continue;
                };
                if !new_container.ptr_eq(&old_container) {
                    // Items are measured in the tree, though not in the valid part.
                    place_in_garbage_region_if_not_in_children(panel, &new_container);
                }
                iicg2::prepare_container_via_items_host(panel, new_item_index, &new_container);
                let info = PinnedElementInfo {
                    element: new_container.downgrade(),
                    index: new_item_index,
                };
                if is_pinned_container_also_focused {
                    with_state(panel, |state| state.container_manager.focused_container = Some(info.clone()));
                }
                kept.push(info);
            }
            None => {
                // Not in the new collection.
                element_unpinned(panel, ElementType::ItemContainer, info.index, &old_container, true);
                iicg2::recycle_container(panel, &old_container);
            }
        }
    }
    with_state(panel, |state| {
        let pinned = &mut state.container_manager.pinned_elements[ElementType::ItemContainer as usize];
        kept.append(pinned);
        *pinned = kept;
    });

    // The focused container acts as pinned without being in the pinned list.
    let Some(focused) = focused else {
        return;
    };
    let Some(container) = focused.element.upgrade() else {
        return;
    };
    let item = interface_data_item_from_element(panel, &container);
    match cache_manager::get_index(panel, &item) {
        Some(new_item_index) => {
            let mut info = focused.clone();
            info.index = new_item_index;
            let also_pinned = with_state(panel, |state| {
                state
                    .container_manager
                    .get_is_element_pinned(ElementType::ItemContainer, &container)
                    .is_some()
            })
            .unwrap_or(false);
            if !also_pinned {
                iicg2::recycle_linked_container(panel, &container);
                if let Some(new_container) = iicg2::generate_container_at_index(panel, new_item_index) {
                    if !new_container.ptr_eq(&container) {
                        place_in_garbage_region_if_not_in_children(panel, &new_container);
                        info.element = new_container.downgrade();
                    }
                    iicg2::prepare_container_via_items_host(panel, new_item_index, &new_container);
                }
            }
            with_state(panel, |state| state.container_manager.focused_container = Some(info));
        }
        // Not in the new collection.
        None => iicg2::recycle_linked_container(panel, &container),
    }
}

/// `AddToVisualChildren` (`:802-864`): inserts `element` into its visual section in data
/// order, moving it out of the garbage section when it is already a child.
pub(crate) fn add_to_visual_children(
    panel: &Strong<DependencyObject>,
    ty: ElementType,
    index: i32,
    element: Option<&Strong<DependencyObject>>,
) {
    let Some(element) = element else {
        return;
    };
    let Some(children) = children(panel) else {
        return;
    };
    let destination = with_state(panel, |state| {
        let cm = &state.container_manager;
        let map = &cm.element_indices_for_children[ty as usize];
        let position = match map.binary_search(&index) {
            Ok(position) | Err(position) => position,
        };
        (position, cm.start_of_visual_section(ty) + position as i32)
    });
    let Some((position, destination_child_index)) = destination else {
        return;
    };
    set_element_is_realized(panel, element, true);
    match index_in_children(&children, element) {
        None => {
            let _ = UIElementCollection::insert_at(&children, destination_child_index as u32, Value::Object(element.clone()));
        }
        Some(found) => {
            UIElementCollection::move_internal(&children, found, destination_child_index as u32);
        }
    }
    with_state(panel, |state| {
        state.container_manager.element_indices_for_children[ty as usize].insert(position, index);
    });
}

/// `Interface_DataItemFromElement` (`:883-908`): the item linked to `element`, `Null` for an
/// element the panel has nothing to do with.
pub(crate) fn interface_data_item_from_element(panel: &DependencyObject, element: &DependencyObject) -> Value {
    with_state(panel, |state| {
        state
            .virtualization_information
            .get(&element_key(element))
            .and_then(|info| info.item.clone())
    })
    .flatten()
    .unwrap_or(Value::Null)
}

/// `Interface_ElementFromDataItem` (`:1046-1156`) without the host's suggestion and the
/// preparation holding area (ListViewBase, 08-04): the valid element linked to `item`, else a
/// pinned one, else the focused container.
pub(crate) fn interface_element_from_data_item(
    panel: &DependencyObject,
    ty: ElementType,
    item: &Value,
) -> Option<Strong<DependencyObject>> {
    let candidates = with_state(panel, |state| {
        let cm = &state.container_manager;
        let mut candidates: Vec<Strong<DependencyObject>> = cm.valid_elements[ty as usize]
            .iter()
            .filter_map(|weak| weak.as_ref().and_then(Weak::upgrade))
            .collect();
        candidates.extend(cm.pinned_elements[ty as usize].iter().filter_map(|info| info.element.upgrade()));
        if ty == ElementType::ItemContainer
            && let Some((_, focused)) = cm.get_focused_container()
        {
            candidates.push(focused);
        }
        candidates
    })
    .unwrap_or_default();
    candidates
        .into_iter()
        .find(|candidate| interface_data_item_from_element(panel, candidate) == *item)
}

/// `IICM_ContainerFromIndex`: the realized container for `index`, valid or pinned.
pub(crate) fn container_from_index(panel: &DependencyObject, index: i32) -> Option<Strong<DependencyObject>> {
    with_state(panel, |state| {
        let cm = &state.container_manager;
        cm.get_container_at_item_index(index)
            .or_else(|| cm.get_container_from_pinned_containers(index))
    })
    .flatten()
}
