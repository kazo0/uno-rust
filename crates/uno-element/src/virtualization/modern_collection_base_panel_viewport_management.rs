//! `ModernCollectionBasePanel` viewport management: keeping the viewport on the same content
//! across collection changes, element size changes, viewport size changes and orientation
//! changes, per `ItemsStackPanel.ItemsUpdatingScrollMode` (LAYT-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_ViewportManagement_Partial.cpp
//!
//! Before a change, the first visible element (from the start for `KeepItemsInView`, from the
//! end for `KeepLastItemInView`) is tracked with its offset to the viewport edge; `RunGenerate`
//! regenerates from it and the arrange pass moves the viewport by its shift (coercing the visible
//! window, which `ArrangeOverride` hands to the ScrollViewer). `KeepScrollOffset` tracks nothing.
//! At the end of the list, `KeepLastItemInView` follows the extent's end instead.
//!
//! Ported in 07-27, without grouping: `BeginTrackingFirstVisibleElement` (both overloads,
//! `:20-114`, `:303-482`), `CacheFirstVisibleElementBeforeOrientationChange` (`:116-142`),
//! `BeginTrackingOnOrientationChange` (`:144-228`), `BeginTrackingOnRefresh` (`:230-301`)
//! without the footer load, `BeginTrackingOnCollectionChange`/`OnMeasureChange`/
//! `OnViewportSizeChange` (`:484-534`), `ApplyTrackedElementShift` (`:536-576`),
//! `IsChangeBeforeTrackedElement` (`:578-725`), `TrackLastElement` (`:727-772`),
//! `EndTrackingFirstVisibleElement` (`:774-836`), `GetRealizationWindowAfterViewportShift`
//! (`:838-855`), `GetFirstVisibleElement`/`GetFirstElementInWindow` (`:1020-1143`),
//! `SetTrackedElementOffsetRelativeToViewport` (`:1145-1182`), `GetTrackedElement`
//! (`:1184-1204`), `ElectNewTrackedElement` (`:1206-1256`), `GetNewViewportEdge`
//! (`:1258-1288`) and `UpdateViewportOffsetDelta` (`:1312-1332`).
//!
//! Not ported: `AdjustLayoutTransitions`/`AdjustLayoutTransitionsForElement` and
//! `IsBottomOrRightAligned` (`:857-978`, `:1290-1310`) move layout transitions by the viewport
//! shift; the panel has no transition plumbing yet (08-04, with `IsIgnoringTransitions`). The
//! serialization pair (`GetFirstVisibleElementForSerialization`,
//! `AdjustViewportOffsetForDeserialization`, `:980-1018`) serves ListViewBase's
//! `ListViewPersistenceHelper` (08-04). Sticky headers (`m_lastVisibleWindowClippingHeight`) and
//! group headers land with grouping in 08-04.

use uno_base::Strong;
use uno_props::DependencyObject;
use uno_types::RectF;

use crate::virtualization::layout_strategy_base::{
    Orientation, get_rect_point_v, get_rect_size_v, get_size_v, rect_point_nv, rect_point_v, rect_size_v,
};
use crate::virtualization::modern_collection_base_panel::{
    EDGE_OVERLAY_DISAMBIGUATION_DELTA, are_disjoint, direction, get_bounds_from_element, set_bounds_for_element,
    total_item_count, with_state,
};
use crate::virtualization::modern_collection_base_panel_window_management::{
    self as window_management, ScrollIntoViewAlignment, place_window_around_element_rect,
};

/// `ItemsUpdatingScrollMode::KeepItemsInView`.
pub(crate) const KEEP_ITEMS_IN_VIEW: i64 = 0;
/// `ItemsUpdatingScrollMode::KeepScrollOffset`.
pub(crate) const KEEP_SCROLL_OFFSET: i64 = 1;
/// `ItemsUpdatingScrollMode::KeepLastItemInView`.
pub(crate) const KEEP_LAST_ITEM_IN_VIEW: i64 = 2;

/// The kind of change `BeginTrackingFirstVisibleElement` reacts to (`wfc::CollectionChange`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrackedChange {
    ItemInserted,
    ItemRemoved,
    ItemChanged,
    Reset,
}

/// `ViewportBehaviorInfo` (`ModernCollectionBasePanel_Partial.h:1690-1790`); always tracks an
/// item container until grouping (08-04).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ViewportBehavior {
    pub(crate) is_tracking: bool,
    pub(crate) is_tracking_extent_end: bool,
    pub(crate) original_extent: f32,
    pub(crate) current_extent: f32,
    pub(crate) element_bounds: RectF,
    pub(crate) index: i32,
    pub(crate) element_offset: f32,
    pub(crate) initial_viewport_edge: f32,
    pub(crate) is_offset_relative_to_second_edge: bool,
    pub(crate) tracked_element_shift: f32,
    pub(crate) viewport_offset_delta: f32,
}

impl ViewportBehavior {
    pub(crate) fn new() -> Self {
        ViewportBehavior {
            is_tracking: false,
            is_tracking_extent_end: false,
            original_extent: 0.0,
            current_extent: 0.0,
            element_bounds: RectF::default(),
            index: -1,
            element_offset: 0.0,
            initial_viewport_edge: 0.0,
            is_offset_relative_to_second_edge: false,
            tracked_element_shift: 0.0,
            viewport_offset_delta: 0.0,
        }
    }

    /// `Reset`: cancels tracking.
    pub(crate) fn reset(&mut self) {
        *self = ViewportBehavior::new();
    }
}

fn behavior(panel: &DependencyObject) -> ViewportBehavior {
    with_state(panel, |state| state.viewport_behavior).unwrap_or_else(ViewportBehavior::new)
}

fn update_behavior(panel: &DependencyObject, f: impl FnOnce(&mut ViewportBehavior)) {
    with_state(panel, |state| f(&mut state.viewport_behavior));
}

/// `GetItemsUpdatingScrollMode` (ItemsStackPanel's override; the base answers
/// `KeepScrollOffset`).
pub(crate) fn items_updating_scroll_mode(panel: &DependencyObject) -> i64 {
    with_state(panel, |state| state.items_updating_scroll_mode).unwrap_or(KEEP_SCROLL_OFFSET)
}

/// `IsMaintainViewportSupportedAndEnabled` (`ModernCollectionBasePanel_Partial.h:262`).
pub(crate) fn is_maintain_viewport_supported_and_enabled(panel: &DependencyObject) -> bool {
    items_updating_scroll_mode(panel) != KEEP_SCROLL_OFFSET
}

/// `m_wrScrollViewer` resolves: the panel is attached to its scroll state.
fn has_scroll_viewer(panel: &DependencyObject) -> bool {
    window_management::is_attached(panel)
}

/// `BeginTrackingFirstVisibleElement(ignoreIsTrackingExtentEnd)` (`:20-114`): when not tracking
/// yet, start tracking the first visible element (or, for `KeepLastItemInView` at the end of
/// the list, the extent's end).
pub(crate) fn begin_tracking_first_visible_element(panel: &DependencyObject, ignore_is_tracking_extent_end: bool) {
    let current = behavior(panel);
    // Only ItemsStackPanel supports this, and a tracking panel has nothing to do.
    if !is_maintain_viewport_supported_and_enabled(panel)
        || current.is_tracking
        || (!ignore_is_tracking_extent_end && current.is_tracking_extent_end)
        || !has_scroll_viewer(panel)
    {
        return;
    }
    let orientation = direction(panel);
    let mode = items_updating_scroll_mode(panel);
    let (window, estimated_size) =
        with_state(panel, |state| (state.window_state.get_visible_window(), state.estimated_size)).unwrap_or_default();
    let window_first_edge = get_rect_point_v(orientation, window);
    let window_second_edge = window_first_edge + get_rect_size_v(orientation, window);

    // At the very beginning, KeepItemsInView (Keep*First*ItemInView) has nothing to do.
    if mode == KEEP_ITEMS_IN_VIEW && window_first_edge <= 0.0 {
        return;
    }
    // At the very end, KeepLastItemInView follows the new end: symmetric to KeepItemsInView.
    if mode == KEEP_LAST_ITEM_IN_VIEW {
        // `m_estimatedSize`, not the desired size, which accounts for layout rounding.
        let extent = get_size_v(orientation, estimated_size);
        if f64::from(extent) <= f64::from(window_second_edge) + 0.5 {
            update_behavior(panel, |b| {
                b.is_tracking_extent_end = true;
                b.original_extent = extent;
                b.current_extent = extent;
            });
        }
    }

    if let Some((index, element)) = get_first_visible_element(panel) {
        let bounds = get_bounds_from_element(panel, &element);
        update_behavior(panel, |b| {
            b.is_tracking = true;
            b.index = index;
            b.initial_viewport_edge = if mode == KEEP_ITEMS_IN_VIEW { window_first_edge } else { window_second_edge };
            b.element_bounds = bounds;
        });
        set_tracked_element_offset_relative_to_viewport(panel);
    }
}

/// `CacheFirstVisibleElementBeforeOrientationChange` (`:116-142`): remembered so the next
/// generation (with the new orientation) puts the visible window back on it.
pub(crate) fn cache_first_visible_element_before_orientation_change(panel: &DependencyObject) {
    let first = get_first_visible_element(panel);
    with_state(panel, |state| {
        state.first_visible_element_before_orientation_change =
            first.map(|(index, element)| (index, element.downgrade()));
    });
}

/// `BeginTrackingOnOrientationChange` (`:144-228`): when the element cached before the
/// orientation change is still realized at its index, estimate where it lands in the new
/// orientation, place the window's start on it and track it. Returns the window (the visible
/// window unchanged otherwise).
pub(crate) fn begin_tracking_on_orientation_change(panel: &DependencyObject) -> RectF {
    let cached = with_state(panel, |state| state.first_visible_element_before_orientation_change.take()).flatten();
    let mut window = with_state(panel, |state| state.window_state.get_visible_window()).unwrap_or_default();
    let Some((index, element)) = cached.and_then(|(index, weak)| Some((index, weak.upgrade()?))) else {
        return window;
    };
    // After mutations, tracking is given up.
    let current = with_state(panel, |state| state.container_manager.get_container_at_item_index(index)).flatten();
    if !current.is_some_and(|current| current.ptr_eq(&element)) {
        return window;
    }
    let element_rect = with_state(panel, |state| {
        state.strategy.estimate_element_bounds(
            index,
            Default::default(),
            Default::default(),
            state.window_state.get_realization_window(),
        )
    })
    .unwrap_or_default();
    set_bounds_for_element(panel, &element, element_rect);
    window = place_window_around_element_rect(panel, window, element_rect, ScrollIntoViewAlignment::Leading, 0.0);
    let orientation = direction(panel);
    *rect_point_nv(orientation, &mut window) = 0.0;
    let mode = items_updating_scroll_mode(panel);
    let bounds = get_bounds_from_element(panel, &element);
    update_behavior(panel, |b| {
        b.is_tracking = true;
        b.index = index;
        b.initial_viewport_edge = if mode == KEEP_LAST_ITEM_IN_VIEW {
            get_rect_point_v(orientation, window) + get_rect_size_v(orientation, window)
        } else {
            get_rect_point_v(orientation, window)
        };
        b.element_bounds = bounds;
    });
    set_tracked_element_offset_relative_to_viewport(panel);
    window
}

/// `BeginTrackingOnRefresh` (`:230-301`) without grouping or the footer load: a
/// `KeepLastItemInView` panel with items but no realized container (first layout, reset)
/// scrolls the last item into view and tracks the extent's end. Returns the window to coerce.
pub(crate) fn begin_tracking_on_refresh(panel: &Strong<DependencyObject>) -> Option<RectF> {
    if behavior(panel).is_tracking {
        return None;
    }
    let total = total_item_count(panel);
    if total == 0 {
        return None;
    }
    // Without a viewport yet (the first pass, before the effective viewport) there is no
    // window to scroll: wait for it.
    let refresh_pending = with_state(panel, |state| {
        state.window_state.valid_window_calculation
            && (state.refresh_pending_layout || state.container_manager.get_valid_container_count() == 0)
    })
    .unwrap_or(false);
    if items_updating_scroll_mode(panel) != KEEP_LAST_ITEM_IN_VIEW || !refresh_pending {
        return None;
    }
    // `GetLastElementInLayout`: the last item.
    let window = window_management::do_scroll_item_into_view(panel, total - 1, ScrollIntoViewAlignment::Default, 0.0);
    let orientation = direction(panel);
    let extent = with_state(panel, |state| get_size_v(orientation, state.estimated_size)).unwrap_or(0.0);
    update_behavior(panel, |b| {
        b.is_tracking_extent_end = true;
        b.original_extent = extent;
        b.current_extent = extent;
    });
    window
}

/// `BeginTrackingFirstVisibleElement(isCollectionChange, isGroupChange, index, action)`
/// (`:303-482`) without grouping: start tracking if needed, keep the tracked index current
/// across inserts and removals before it (electing a new element when the tracked one goes),
/// and shift its estimated bounds by an average container when the change is before it.
fn begin_tracking_for_change(panel: &DependencyObject, is_collection_change: bool, index: i32, action: TrackedChange) {
    if is_collection_change && action == TrackedChange::Reset {
        return;
    }
    let was_tracking_before_this_call = behavior(panel).is_tracking;
    begin_tracking_first_visible_element(panel, false);

    // Keep the tracked element's index up to date.
    let current = behavior(panel);
    if current.is_tracking && is_collection_change && index <= current.index {
        match action {
            // An item inserted before the tracked element only moves its index.
            TrackedChange::ItemInserted => update_behavior(panel, |b| b.index += 1),
            // Removed before: only the index. The tracked element removed: elect the realized
            // element after it.
            TrackedChange::ItemRemoved => {
                if index == current.index {
                    elect_new_tracked_element(panel);
                    // -1 for the old tracked element, not removed yet.
                    if behavior(panel).is_tracking && items_updating_scroll_mode(panel) == KEEP_ITEMS_IN_VIEW {
                        update_behavior(panel, |b| b.index -= 1);
                    }
                } else {
                    update_behavior(panel, |b| b.index -= 1);
                }
            }
            // Replacing a group header is grouping's (08-04).
            TrackedChange::ItemChanged | TrackedChange::Reset => {}
        }
    }

    // An insertion, removal or size change before the tracked element moves it: re-estimate.
    let current = behavior(panel);
    if current.is_tracking
        && (!is_collection_change || matches!(action, TrackedChange::ItemInserted | TrackedChange::ItemRemoved))
    {
        if is_change_before_tracked_element(panel, is_collection_change, index, action) {
            if is_collection_change {
                // An average container size, else the tracked element's own size.
                let mut shift = with_state(panel, |state| {
                    let strategy: &dyn std::any::Any = state.strategy.as_any();
                    strategy
                        .downcast_ref::<crate::virtualization::stacking_layout_strategy::StackingLayoutStrategy>()
                        .map_or(-1.0, |stacking| stacking.get_average_container_size())
                })
                .unwrap_or(-1.0);
                let orientation = direction(panel);
                if shift < 0.0 {
                    shift = get_rect_size_v(orientation, current.element_bounds);
                }
                update_behavior(panel, |b| {
                    let point = rect_point_v(orientation, &mut b.element_bounds);
                    match action {
                        TrackedChange::ItemInserted => *point += shift,
                        TrackedChange::ItemRemoved => *point = (*point - shift).max(0.0),
                        TrackedChange::ItemChanged | TrackedChange::Reset => {}
                    }
                });
            }
        } else if !(was_tracking_before_this_call || current.is_tracking_extent_end) {
            // The change is after the first visible element: nothing to keep.
            update_behavior(panel, ViewportBehavior::reset);
        }
    }
}

/// `BeginTrackingOnCollectionChange` (`:484-493`).
pub(crate) fn begin_tracking_on_collection_change(panel: &DependencyObject, index: i32, action: TrackedChange) {
    begin_tracking_for_change(panel, true, index, action);
}

/// `BeginTrackingOnMeasureChange` (`:495-500`).
pub(crate) fn begin_tracking_on_measure_change(panel: &DependencyObject, index: i32) {
    begin_tracking_for_change(panel, false, index, TrackedChange::ItemChanged);
}

/// `BeginTrackingOnViewportSizeChange` (`:502-534`): `KeepLastItemInView` keeps the element at
/// the bottom/right of a viewport that changes size where it is relative to that edge.
pub(crate) fn begin_tracking_on_viewport_size_change(
    panel: &DependencyObject,
    previous_window: RectF,
    current_window: RectF,
) {
    let orientation = direction(panel);
    let size_changed = !are_close(
        f64::from(get_rect_size_v(orientation, previous_window)),
        f64::from(get_rect_size_v(orientation, current_window)),
    );
    if !behavior(panel).is_tracking && items_updating_scroll_mode(panel) == KEEP_LAST_ITEM_IN_VIEW && size_changed {
        begin_tracking_first_visible_element(panel, true);
        // Track the element and its offset to the viewport's end, not the extent's end.
        update_behavior(panel, |b| b.is_tracking_extent_end = false);
    }
}

/// `ApplyTrackedElementShift` (`:536-576`): during generation, every valid element moves by the
/// distance between the tracked element's realized bounds and its tracked bounds.
pub(crate) fn apply_tracked_element_shift(panel: &DependencyObject) {
    let Some(tracked) = get_tracked_element(panel) else {
        return;
    };
    let orientation = direction(panel);
    let current = behavior(panel);
    let shift = get_rect_point_v(orientation, current.element_bounds)
        - get_rect_point_v(orientation, get_bounds_from_element(panel, &tracked));
    with_state(panel, |state| {
        state.viewport_behavior.tracked_element_shift = shift;
        let cm = &state.container_manager;
        for valid_index in 0..cm.get_valid_container_count() {
            if let Some(element) = cm.get_container_at_valid_index(valid_index)
                && let Some(info) = state
                    .virtualization_information
                    .get_mut(&crate::virtualization::modern_collection_base_panel::element_key(&element))
            {
                *rect_point_v(orientation, &mut info.bounds) += shift;
            }
        }
    });
}

/// `IsChangeBeforeTrackedElement` (`:578-725`) for item changes while tracking an item.
fn is_change_before_tracked_element(
    panel: &DependencyObject,
    is_collection_change: bool,
    index: i32,
    action: TrackedChange,
) -> bool {
    let tracked_index = behavior(panel).index;
    if is_collection_change {
        match action {
            TrackedChange::ItemInserted => index < tracked_index,
            // Equality too: the tracked index was already updated.
            TrackedChange::ItemRemoved => index <= tracked_index,
            TrackedChange::ItemChanged | TrackedChange::Reset => false,
        }
    } else {
        // A size change of the tracked element or one before it.
        index <= tracked_index
    }
}

/// `TrackLastElement` (`:727-772`): tracking the extent's end, a grown extent queues a window
/// command moving the visible window by the growth.
pub(crate) fn track_last_element(panel: &Strong<DependencyObject>) {
    if !behavior(panel).is_tracking_extent_end {
        return;
    }
    // From now on only the extent's end is followed.
    update_behavior(panel, |b| b.is_tracking = false);
    let orientation = direction(panel);
    let panel_extent = get_size_v(orientation, window_management::estimate_panel_extent(panel));
    let required_viewport_shift = panel_extent - behavior(panel).current_extent;
    update_behavior(panel, |b| b.current_extent = panel_extent);
    if required_viewport_shift > 0.0 {
        with_state(panel, |state| {
            state.window_state.command = Some(window_management::WindowCommand::ShiftVisibleWindow(
                required_viewport_shift,
            ));
        });
    }
}

/// `EndTrackingFirstVisibleElement` (`:774-836`), during arrange: the viewport follows the
/// tracked element (or the extent's end) by coercing the visible window, then tracking stops.
pub(crate) fn end_tracking_first_visible_element(panel: &DependencyObject) {
    let current = behavior(panel);
    if current.is_tracking_extent_end {
        update_behavior(panel, ViewportBehavior::reset);
    } else if current.is_tracking {
        let Some(tracked) = get_tracked_element(panel) else {
            return;
        };
        let bounds = get_bounds_from_element(panel, &tracked);
        update_behavior(panel, |b| b.element_bounds = bounds);
        let new_viewport_edge = get_new_viewport_edge(panel);
        let orientation = direction(panel);
        let mode = items_updating_scroll_mode(panel);
        let visible_window = with_state(panel, |state| state.window_state.get_visible_window()).unwrap_or_default();
        let visible_edge = if mode == KEEP_ITEMS_IN_VIEW {
            get_rect_point_v(orientation, visible_window)
        } else {
            get_rect_point_v(orientation, visible_window) + get_rect_size_v(orientation, visible_window)
        };
        let window_shift = new_viewport_edge - visible_edge + behavior(panel).viewport_offset_delta;
        update_behavior(panel, ViewportBehavior::reset);
        if window_shift != 0.0 {
            let mut correction = uno_types::PointF::default();
            *crate::virtualization::layout_strategy_base::point_v(orientation, &mut correction) = window_shift;
            // Scroll to the new window by coercing the visible window.
            with_state(panel, |state| state.window_state.apply_adjustment(correction));
        }
    }
}

/// `GetRealizationWindowAfterViewportShift` (`:838-855`): while tracking, generation and
/// recycling fill the visible window where the viewport is going to be.
pub(crate) fn get_realization_window_after_viewport_shift(panel: &DependencyObject) -> RectF {
    let orientation = direction(panel);
    let mut realized_window = with_state(panel, |state| state.window_state.get_visible_window()).unwrap_or_default();
    let new_viewport_offset = get_new_viewport_edge(panel)
        - if items_updating_scroll_mode(panel) == KEEP_ITEMS_IN_VIEW {
            0.0
        } else {
            get_rect_size_v(orientation, realized_window)
        };
    *rect_point_v(orientation, &mut realized_window) = new_viewport_offset.max(0.0);
    realized_window
}

/// The window `Generate` fills and `EnsureRecycleContainerCandidate` recycles against.
pub(crate) fn window_to_fill(panel: &DependencyObject) -> RectF {
    if behavior(panel).is_tracking {
        get_realization_window_after_viewport_shift(panel)
    } else {
        with_state(panel, |state| state.window_state.get_realization_window()).unwrap_or_default()
    }
}

/// `GetFirstVisibleElement` (`:1020-1031`).
pub(crate) fn get_first_visible_element(panel: &DependencyObject) -> Option<(i32, Strong<DependencyObject>)> {
    let window = with_state(panel, |state| state.window_state.get_visible_window()).unwrap_or_default();
    get_first_element_in_window(panel, window)
}

/// `GetFirstElementInWindow` (`:1033-1143`) for item containers: the first valid container
/// (from the end for `KeepLastItemInView`) overlapping `window` by more than the edge
/// disambiguation delta, skipping the tracked one.
fn get_first_element_in_window(panel: &DependencyObject, window: RectF) -> Option<(i32, Strong<DependencyObject>)> {
    let orientation = direction(panel);
    let mode = items_updating_scroll_mode(panel);
    let current = behavior(panel);
    let elements: Vec<(i32, Strong<DependencyObject>)> = with_state(panel, |state| {
        let cm = &state.container_manager;
        // The tracked element is ignored: this elects a new one.
        let tracked_valid_index = if current.is_tracking {
            cm.get_valid_container_index_from_item_index(current.index)
        } else {
            -1
        };
        let mut elements: Vec<_> = (0..cm.get_valid_container_count())
            .filter(|valid_index| *valid_index != tracked_valid_index)
            .filter_map(|valid_index| {
                Some((cm.get_item_index_from_valid_index(valid_index), cm.get_container_at_valid_index(valid_index)?))
            })
            .collect();
        if mode == KEEP_LAST_ITEM_IN_VIEW {
            elements.reverse();
        }
        elements
    })
    .unwrap_or_default();
    elements.into_iter().find(|(_, element)| {
        let mut bounds = get_bounds_from_element(panel, element);
        // Elements must not overlap over one line.
        *rect_size_v(orientation, &mut bounds) -= EDGE_OVERLAY_DISAMBIGUATION_DELTA;
        !are_disjoint(bounds, window)
    })
}

/// `SetTrackedElementOffsetRelativeToViewport` (`:1145-1182`).
fn set_tracked_element_offset_relative_to_viewport(panel: &DependencyObject) {
    let orientation = direction(panel);
    let mode = items_updating_scroll_mode(panel);
    update_behavior(panel, |b| {
        // `trackedElementShift` is zero outside measure/arrange.
        let effective_viewport = b.initial_viewport_edge + b.tracked_element_shift;
        let bounds = b.element_bounds;
        let point = get_rect_point_v(orientation, bounds);
        let size = get_rect_size_v(orientation, bounds);
        let bounds_first_edge = if mode == KEEP_LAST_ITEM_IN_VIEW { point + size } else { point };
        // The offset is relative to an edge, the first or second from the top/left.
        if mode != KEEP_LAST_ITEM_IN_VIEW || bounds_first_edge <= effective_viewport {
            b.is_offset_relative_to_second_edge = false;
            b.element_offset = effective_viewport - bounds_first_edge;
        } else {
            let bounds_second_edge = if mode == KEEP_LAST_ITEM_IN_VIEW { point } else { point + size };
            b.is_offset_relative_to_second_edge = true;
            b.element_offset = effective_viewport - bounds_second_edge;
        }
    });
}

/// `GetTrackedElement` (`:1184-1204`): the tracked container, if realized.
pub(crate) fn get_tracked_element(panel: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let index = behavior(panel).index;
    with_state(panel, |state| state.container_manager.get_container_at_item_index(index)).flatten()
}

/// `ElectNewTrackedElement` (`:1206-1256`): the tracked element is going away; track the first
/// element after (or, for `KeepLastItemInView`, before) it, if it is still in the visible
/// window, else stop tracking.
fn elect_new_tracked_element(panel: &DependencyObject) {
    let Some(old_tracked) = get_tracked_element(panel) else {
        update_behavior(panel, ViewportBehavior::reset);
        return;
    };
    let orientation = direction(panel);
    let visible_window = with_state(panel, |state| state.window_state.get_visible_window()).unwrap_or_default();
    let mut window_starting_at_old_tracked_element = visible_window;
    let old_point = get_rect_point_v(orientation, get_bounds_from_element(panel, &old_tracked));
    *rect_point_v(orientation, &mut window_starting_at_old_tracked_element) =
        if items_updating_scroll_mode(panel) == KEEP_ITEMS_IN_VIEW {
            old_point
        } else {
            old_point - get_rect_size_v(orientation, visible_window)
        };
    let elected = get_first_element_in_window(panel, window_starting_at_old_tracked_element)
        .map(|(index, element)| (index, get_bounds_from_element(panel, &element)))
        .filter(|(_, bounds)| !are_disjoint(*bounds, visible_window));
    match elected {
        Some((index, bounds)) => {
            update_behavior(panel, |b| {
                b.index = index;
                b.element_bounds = bounds;
            });
            set_tracked_element_offset_relative_to_viewport(panel);
        }
        // Elements outside the visible window cannot be protected from recycling.
        None => update_behavior(panel, ViewportBehavior::reset),
    }
}

/// `GetNewViewportEdge` (`:1258-1288`): where the viewport goes to follow the tracked element.
fn get_new_viewport_edge(panel: &DependencyObject) -> f32 {
    let orientation = direction(panel);
    let mode = items_updating_scroll_mode(panel);
    let b = behavior(panel);
    let point = get_rect_point_v(orientation, b.element_bounds);
    let size = get_rect_size_v(orientation, b.element_bounds);
    if b.is_offset_relative_to_second_edge {
        let bounds_second_edge = if mode == KEEP_LAST_ITEM_IN_VIEW { point } else { point + size };
        bounds_second_edge + b.element_offset
    } else {
        let bounds_first_edge = if mode == KEEP_LAST_ITEM_IN_VIEW { point + size } else { point };
        bounds_first_edge + b.element_offset
    }
}

/// `UpdateViewportOffsetDelta` (`:1312-1332`): a scroll between the start of tracking (a
/// collection change) and the layout that consumes it is added to the arrange-time shift.
pub(crate) fn update_viewport_offset_delta(panel: &DependencyObject, old_visible_window: RectF, new_visible_window: RectF) {
    let measure_dirty =
        panel.with_layout_storage::<crate::layout_storage::LayoutStorage, _>(|storage| storage.measure_dirty);
    let orientation: Orientation = direction(panel);
    update_behavior(panel, |b| {
        if b.is_tracking && b.viewport_offset_delta == 0.0 && measure_dirty {
            b.viewport_offset_delta =
                get_rect_point_v(orientation, new_visible_window) - get_rect_point_v(orientation, old_visible_window);
        }
    });
}

/// `DoubleUtil::AreClose`.
fn are_close(a: f64, b: f64) -> bool {
    if a == b {
        return true;
    }
    let eps = (a.abs() + b.abs() + 10.0) * f64::EPSILON;
    let delta = a - b;
    -eps < delta && eps > delta
}
