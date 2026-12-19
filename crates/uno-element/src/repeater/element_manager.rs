//! `ElementManager`: the layout-side helper that keeps a virtualizing layout's realised range,
//! maps data indices to realised indices and keeps that range right across collection changes
//! (LAYT-04, D-07).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ElementManager.cpp
//!   winui@14364e6c src/controls/dev/Repeater/ElementManager.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/ElementManager.cs
//!
//! A layout owns one `ElementManager` in its layout state and hands it its
//! `VirtualizingLayoutContext` with [`ElementManager::set_context`]. The realised range is a
//! contiguous run of data indices starting at `first_realized_data_index`; a `None` slot is a
//! sentinel (an inserted or replaced item whose element is created on first use by
//! [`ElementManager::get_at`]). Elements are realised with `ForceCreate | SuppressAutoRecycle`
//! and recycled through `VirtualizingLayoutContext::RecycleElement`, always from the edges of
//! the range inwards (`ClearRealizedRange`, ElementManager.cpp:118-147).
//!
//! The manager holds its context weakly: it usually lives in the context's `LayoutState`, and a
//! strong reference would form a cycle (WinUI's `tracker_ref` breaks the same cycle).
//!
//! `IsVirtualizingContext` (ElementManager.cpp:498-507) is a context whose realization rect is
//! finite; for a non-virtualizing context (an infinite rect, e.g. `LayoutContextAdapter`)
//! every item is realised and data index equals realised index. WinUI's `MUX_ASSERT`s become
//! `debug_assert!`s; an out-of-range realised index is a layout bug and panics on the slice
//! index as WinUI's vector access would fault.
//!
//! `ScrollOrientation` lives in WinUI's `OrientationBasedMeasures.h`; this file owns it until
//! `OrientationBasedMeasures` is ported with the flow layouts (07-31).

use uno_base::{Strong, Weak};
use uno_props::DependencyObject;
use uno_types::RectF;

use crate::repeater::items_source_view::{NotifyCollectionChangedAction, NotifyCollectionChangedArgs};
use crate::repeater::virtualizing_layout_context::{
    ELEMENT_REALIZATION_FORCE_CREATE, ELEMENT_REALIZATION_SUPPRESS_AUTO_RECYCLE,
    VirtualizingLayoutContext,
};

/// `ScrollOrientation` (OrientationBasedMeasures.h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollOrientation {
    Vertical,
    Horizontal,
}

const FORCE_CREATE_SUPPRESS: i64 =
    ELEMENT_REALIZATION_FORCE_CREATE | ELEMENT_REALIZATION_SUPPRESS_AUTO_RECYCLE;

/// The realised range of a virtualizing layout (ElementManager.h:10-75).
pub struct ElementManager {
    use_layout_bounds: bool,
    realized_elements: Vec<Option<Strong<DependencyObject>>>,
    realized_element_layout_bounds: Vec<RectF>,
    first_realized_data_index: i32,
    context: Option<Weak<DependencyObject>>,
}

impl ElementManager {
    /// `ElementManager(owner, useLayoutBounds)`.
    pub fn new(use_layout_bounds: bool) -> Self {
        ElementManager {
            use_layout_bounds,
            realized_elements: Vec::new(),
            realized_element_layout_bounds: Vec::new(),
            first_realized_data_index: -1,
            context: None,
        }
    }

    fn context(&self) -> Option<Strong<DependencyObject>> {
        self.context.as_ref().and_then(Weak::upgrade)
    }

    fn item_count(&self) -> i32 {
        self.context()
            .map_or(0, |context| VirtualizingLayoutContext::item_count(&context))
    }

    /// `SetContext` (ElementManager.cpp:9-12).
    pub fn set_context(&mut self, context: &Strong<DependencyObject>) {
        self.context = Some(context.downgrade());
    }

    /// `OnBeginMeasure` (ElementManager.cpp:14-44): drops elements laid out outside the
    /// realization rect of a virtualizing context, or sizes the bounds for every item of a
    /// non-virtualizing one.
    pub fn on_begin_measure(&mut self, orientation: ScrollOrientation) {
        debug_assert!(self.use_layout_bounds);
        let Some(context) = self.context() else {
            return;
        };
        if self.is_virtualizing_context() {
            let window = VirtualizingLayoutContext::realization_rect(&context);
            self.discard_elements_outside_window_rect(window, orientation);
        } else {
            let count = VirtualizingLayoutContext::item_count(&context).max(0) as usize;
            if self.realized_element_layout_bounds.len() != count {
                self.realized_element_layout_bounds
                    .resize(count, RectF::default());
            }
        }
    }

    /// `GetFirstRealizedDataIndex`.
    pub fn first_realized_data_index(&self) -> i32 {
        self.first_realized_data_index
    }

    /// `GetRealizedElementCount` (ElementManager.cpp:51-55).
    pub fn realized_element_count(&self) -> i32 {
        if self.is_virtualizing_context() {
            self.realized_elements.len() as i32
        } else {
            self.item_count()
        }
    }

    /// `GetAt(realizedIndex)` (ElementManager.cpp:57-82): creates the element of a sentinel
    /// slot on first use.
    pub fn get_at(&mut self, realized_index: i32) -> Option<Strong<DependencyObject>> {
        let context = self.context()?;
        if self.is_virtualizing_context() {
            let slot = realized_index as usize;
            if self.realized_elements[slot].is_none() {
                let data_index = self.data_index_from_realized_range_index(realized_index);
                let element = VirtualizingLayoutContext::get_or_create_element_at_with_options(
                    &context,
                    data_index,
                    FORCE_CREATE_SUPPRESS,
                );
                self.realized_elements[slot] = element;
            }
            self.realized_elements[slot].clone()
        } else {
            VirtualizingLayoutContext::get_or_create_element_at_with_options(
                &context,
                realized_index,
                FORCE_CREATE_SUPPRESS,
            )
        }
    }

    /// `Add(element, dataIndex)` (ElementManager.cpp:84-99).
    pub fn add(&mut self, element: Option<Strong<DependencyObject>>, data_index: i32) {
        debug_assert!(self.is_virtualizing_context());
        if self.realized_elements.is_empty() {
            self.first_realized_data_index = data_index;
        }
        self.realized_elements.push(element);
        if self.use_layout_bounds {
            self.realized_element_layout_bounds.push(RectF::default());
        }
    }

    /// `Insert(realizedIndex, dataIndex, element)` (ElementManager.cpp:101-116): the bounds of
    /// the inserted slot are unknown, so they start as the invalid rect.
    pub fn insert(
        &mut self,
        realized_index: i32,
        data_index: i32,
        element: Option<Strong<DependencyObject>>,
    ) {
        debug_assert!(self.is_virtualizing_context());
        if realized_index == 0 {
            self.first_realized_data_index = data_index;
        }
        let slot = realized_index as usize;
        self.realized_elements.insert(slot, element);
        if self.use_layout_bounds {
            self.realized_element_layout_bounds.insert(
                slot,
                RectF {
                    x: -1.0,
                    y: -1.0,
                    width: -1.0,
                    height: -1.0,
                },
            );
        }
    }

    /// `ClearRealizedRange(realizedIndex, count)` (ElementManager.cpp:118-147): recycles from
    /// the edges inwards so the repeater keeps its realised indices without walking children.
    pub fn clear_realized_range(&mut self, realized_index: i32, count: i32) {
        debug_assert!(self.is_virtualizing_context());
        let context = self.context();
        for i in 0..count {
            let index = if realized_index == 0 {
                realized_index + i
            } else {
                (realized_index + count - 1) - i
            };
            if let (Some(context), Some(element)) =
                (context.as_ref(), self.realized_elements[index as usize].clone())
            {
                VirtualizingLayoutContext::recycle_element(context, &element);
            }
        }
        let start = realized_index as usize;
        let end = (realized_index + count) as usize;
        self.realized_elements.drain(start..end);
        if self.use_layout_bounds {
            self.realized_element_layout_bounds.drain(start..end);
        }
        if realized_index == 0 {
            self.first_realized_data_index = if self.realized_elements.is_empty() {
                -1
            } else {
                self.first_realized_data_index + count
            };
        }
    }

    /// `DiscardElementsOutsideWindow(forward, startIndex)` (ElementManager.cpp:149-166).
    pub fn discard_elements_outside_window(&mut self, forward: bool, start_index: i32) {
        if self.is_data_index_realized(start_index) {
            debug_assert!(self.is_virtualizing_context());
            let range_index = self.realized_range_index_from_data_index(start_index);
            if forward {
                let count = self.realized_element_count() - range_index;
                self.clear_realized_range(range_index, count);
            } else {
                self.clear_realized_range(0, range_index + 1);
            }
        }
    }

    /// `ClearRealizedRange()` (ElementManager.cpp:168-172).
    pub fn clear_all_realized(&mut self) {
        debug_assert!(self.is_virtualizing_context());
        let count = self.realized_element_count();
        self.clear_realized_range(0, count);
    }

    /// `GetLayoutBoundsForDataIndex`.
    pub fn layout_bounds_for_data_index(&self, data_index: i32) -> RectF {
        debug_assert!(self.use_layout_bounds);
        let realized_index = self.realized_range_index_from_data_index(data_index);
        self.realized_element_layout_bounds[realized_index as usize]
    }

    /// `SetLayoutBoundsForDataIndex`.
    pub fn set_layout_bounds_for_data_index(&mut self, data_index: i32, bounds: RectF) {
        debug_assert!(self.use_layout_bounds);
        let realized_index = self.realized_range_index_from_data_index(data_index);
        self.realized_element_layout_bounds[realized_index as usize] = bounds;
    }

    /// `GetLayoutBoundsForRealizedIndex`.
    pub fn layout_bounds_for_realized_index(&self, realized_index: i32) -> RectF {
        debug_assert!(self.use_layout_bounds);
        self.realized_element_layout_bounds[realized_index as usize]
    }

    /// `SetLayoutBoundsForRealizedIndex`.
    pub fn set_layout_bounds_for_realized_index(&mut self, realized_index: i32, bounds: RectF) {
        debug_assert!(self.use_layout_bounds);
        self.realized_element_layout_bounds[realized_index as usize] = bounds;
    }

    /// `IsDataIndexRealized` (ElementManager.cpp:207-222).
    pub fn is_data_index_realized(&self, index: i32) -> bool {
        if self.is_virtualizing_context() {
            let realized_count = self.realized_element_count();
            realized_count > 0
                && self.data_index_from_realized_range_index(0) <= index
                && self.data_index_from_realized_range_index(realized_count - 1) >= index
        } else {
            index >= 0 && index < self.item_count()
        }
    }

    /// `IsIndexValidInData`.
    pub fn is_index_valid_in_data(&self, current_index: i32) -> bool {
        current_index >= 0 && current_index < self.item_count()
    }

    /// `GetRealizedElement(dataIndex)` (ElementManager.cpp:230-235).
    pub fn get_realized_element(&mut self, data_index: i32) -> Option<Strong<DependencyObject>> {
        debug_assert!(self.is_data_index_realized(data_index));
        if self.is_virtualizing_context() {
            let realized_index = self.realized_range_index_from_data_index(data_index);
            self.get_at(realized_index)
        } else {
            let context = self.context()?;
            VirtualizingLayoutContext::get_or_create_element_at_with_options(
                &context,
                data_index,
                FORCE_CREATE_SUPPRESS,
            )
        }
    }

    /// `EnsureElementRealized(forward, dataIndex, layoutId)` (ElementManager.cpp:237-255): adds
    /// at the end going forward, inserts at the front going backward.
    pub fn ensure_element_realized(&mut self, forward: bool, data_index: i32) {
        if self.is_data_index_realized(data_index) {
            return;
        }
        let Some(context) = self.context() else {
            return;
        };
        let element = VirtualizingLayoutContext::get_or_create_element_at_with_options(
            &context,
            data_index,
            FORCE_CREATE_SUPPRESS,
        );
        if forward {
            self.add(element, data_index);
        } else {
            self.insert(0, data_index, element);
        }
        debug_assert!(self.is_data_index_realized(data_index));
    }

    /// `IsWindowConnected` (ElementManager.cpp:258-285): whether `window` intersects the
    /// realised range.
    pub fn is_window_connected(
        &self,
        window: RectF,
        orientation: ScrollOrientation,
        scroll_orientation_same_as_flow: bool,
    ) -> bool {
        debug_assert!(self.is_virtualizing_context());
        debug_assert!(self.use_layout_bounds);
        if self.realized_element_layout_bounds.is_empty() {
            return false;
        }
        let first = self.layout_bounds_for_realized_index(0);
        let last = self.layout_bounds_for_realized_index(self.realized_element_count() - 1);
        let effective = if scroll_orientation_same_as_flow {
            match orientation {
                ScrollOrientation::Vertical => ScrollOrientation::Horizontal,
                ScrollOrientation::Horizontal => ScrollOrientation::Vertical,
            }
        } else {
            orientation
        };
        let vertical = effective == ScrollOrientation::Vertical;
        let window_start = if vertical { window.y } else { window.x };
        let window_end = if vertical {
            window.y + window.height
        } else {
            window.x + window.width
        };
        let first_start = if vertical { first.y } else { first.x };
        let last_end = if vertical {
            last.y + last.height
        } else {
            last.x + last.width
        };
        first_start <= window_end && last_end >= window_start
    }

    /// `DataSourceChanged(source, args)` (ElementManager.cpp:287-352).
    pub fn data_source_changed(&mut self, args: &NotifyCollectionChangedArgs) {
        debug_assert!(self.is_virtualizing_context());
        if self.realized_elements.is_empty() {
            return;
        }
        match args.action {
            NotifyCollectionChangedAction::Add => {
                self.on_items_added(args.new_starting_index, args.new_items_count);
            }
            NotifyCollectionChangedAction::Replace => {
                let old_size = args.old_items_count;
                let new_size = args.new_items_count;
                let old_start = args.old_starting_index;
                let new_start = args.new_starting_index;
                if old_size == new_size
                    && old_start == new_start
                    && self.is_data_index_realized(old_start)
                    && self.is_data_index_realized(old_start + old_size - 1)
                {
                    // A straight replace inside the window: recycle the elements and leave
                    // sentinels so the next measure gets new containers without losing the
                    // anchor.
                    let context = self.context();
                    let start = self.realized_range_index_from_data_index(old_start);
                    for realized_index in start..start + old_size {
                        if let Some(element) = self.realized_elements[realized_index as usize].take()
                            && let Some(context) = context.as_ref()
                        {
                            VirtualizingLayoutContext::recycle_element(context, &element);
                        }
                    }
                } else {
                    self.on_items_removed(old_start, old_size);
                    self.on_items_added(new_start, new_size);
                }
            }
            NotifyCollectionChangedAction::Remove => {
                self.on_items_removed(args.old_starting_index, args.old_items_count);
            }
            NotifyCollectionChangedAction::Reset => self.clear_all_realized(),
            NotifyCollectionChangedAction::Move => {
                let size = args.old_items_count.max(1);
                self.on_items_removed(args.old_starting_index, size);
                self.on_items_added(args.new_starting_index, size);
            }
        }
    }

    /// `GetElementDataIndex(suggestedAnchor)` (ElementManager.cpp:354-362).
    pub fn element_data_index(&self, suggested_anchor: &DependencyObject) -> i32 {
        self.realized_elements
            .iter()
            .position(|slot| {
                slot.as_ref()
                    .is_some_and(|element| std::ptr::eq(&**element, suggested_anchor))
            })
            .map_or(-1, |position| {
                self.data_index_from_realized_range_index(position as i32)
            })
    }

    /// `GetDataIndexFromRealizedRangeIndex` (ElementManager.cpp:364-369).
    pub fn data_index_from_realized_range_index(&self, range_index: i32) -> i32 {
        debug_assert!(range_index >= 0 && range_index < self.realized_element_count());
        if self.is_virtualizing_context() {
            range_index + self.first_realized_data_index
        } else {
            range_index
        }
    }

    /// `GetRealizedRangeIndexFromDataIndex` (ElementManager.cpp:371-376).
    pub fn realized_range_index_from_data_index(&self, data_index: i32) -> i32 {
        debug_assert!(self.is_data_index_realized(data_index));
        if self.is_virtualizing_context() {
            data_index - self.first_realized_data_index
        } else {
            data_index
        }
    }

    /// `DiscardElementsOutsideWindow(window, orientation)` (ElementManager.cpp:378-435):
    /// clears realised elements from both ends up to the first element that intersects the
    /// window, tolerating one element outside it.
    fn discard_elements_outside_window_rect(
        &mut self,
        window: RectF,
        orientation: ScrollOrientation,
    ) {
        debug_assert!(self.is_virtualizing_context());
        debug_assert!(self.use_layout_bounds);
        debug_assert_eq!(
            self.realized_elements.len(),
            self.realized_element_layout_bounds.len()
        );
        let realized_range_size = self.realized_element_count();
        let mut front_cutoff_index = -1;
        let mut back_cutoff_index = realized_range_size;

        let mut i = 0;
        while i < realized_range_size
            && !intersects(window, self.realized_element_layout_bounds[i as usize], orientation)
        {
            front_cutoff_index += 1;
            i += 1;
        }

        let mut i = realized_range_size - 1;
        while i >= 0
            && !intersects(window, self.realized_element_layout_bounds[i as usize], orientation)
        {
            back_cutoff_index -= 1;
            i -= 1;
        }

        if back_cutoff_index < realized_range_size - 1 {
            self.clear_realized_range(
                back_cutoff_index + 1,
                realized_range_size - back_cutoff_index - 1,
            );
        }
        if front_cutoff_index > 0 {
            let count = front_cutoff_index.min(self.realized_element_count());
            self.clear_realized_range(0, count);
        }
    }

    /// `OnItemsAdded(index, count)` (ElementManager.cpp:448-476): an insert inside the range
    /// adds sentinels to keep the mapping contiguous; an insert before it shifts the range.
    fn on_items_added(&mut self, index: i32, count: i32) {
        let last_realized_data_index =
            self.first_realized_data_index + self.realized_element_count() - 1;
        let new_starting_index = index;
        if new_starting_index >= self.first_realized_data_index
            && new_starting_index <= last_realized_data_index
        {
            let insert_range_start_index = new_starting_index - self.first_realized_data_index;
            for i in 0..count {
                self.insert(insert_range_start_index + i, new_starting_index + i, None);
            }
        } else if index <= self.first_realized_data_index {
            self.first_realized_data_index += count;
        }
    }

    /// `OnItemsRemoved(index, count)` (ElementManager.cpp:478-496).
    fn on_items_removed(&mut self, index: i32, count: i32) {
        let last_realized_data_index =
            self.first_realized_data_index + self.realized_elements.len() as i32 - 1;
        let start_index = self.first_realized_data_index.max(index);
        let end_index = last_realized_data_index.min(index + count - 1);
        let remove_affects_first_realized_data_index = index <= self.first_realized_data_index;

        if end_index >= start_index {
            let realized_index = self.realized_range_index_from_data_index(start_index);
            self.clear_realized_range(realized_index, end_index - start_index + 1);
        }

        if remove_affects_first_realized_data_index && self.first_realized_data_index != -1 {
            self.first_realized_data_index -= count;
        }
    }

    /// `IsVirtualizingContext` (ElementManager.cpp:498-507): a context with a finite
    /// realization rect.
    fn is_virtualizing_context(&self) -> bool {
        self.context().is_some_and(|context| {
            let rect = VirtualizingLayoutContext::realization_rect(&context);
            !(rect.height == f32::INFINITY || rect.width == f32::INFINITY)
        })
    }
}

/// `Intersects(lhs, rhs, orientation)` (ElementManager.cpp:438-446).
fn intersects(lhs: RectF, rhs: RectF, orientation: ScrollOrientation) -> bool {
    let vertical = orientation == ScrollOrientation::Vertical;
    let lhs_start = if vertical { lhs.y } else { lhs.x };
    let lhs_end = if vertical {
        lhs.y + lhs.height
    } else {
        lhs.x + lhs.width
    };
    let rhs_start = if vertical { rhs.y } else { rhs.x };
    let rhs_end = if vertical {
        rhs.y + rhs.height
    } else {
        rhs.x + rhs.width
    };
    lhs_end >= rhs_start && lhs_start <= rhs_end
}
