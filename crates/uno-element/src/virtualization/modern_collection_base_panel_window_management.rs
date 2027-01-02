//! `ModernCollectionBasePanel` window management: the visible window, the realization window
//! (visible window plus the `CacheLength` buffer), disconnected-view detection and anchor
//! generation, and the panel extent estimate (LAYT-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_WindowManagement_Partial.cpp
//!
//! `EffectiveViewportChanged` replaces the parent ScrollViewer's
//! `ViewChanging`/`ViewChanged`/`SizeChanged` events as the trigger: `AttachPanelComponents`
//! (`:638-703`) subscribes to it and [`on_effective_viewport_changed`] runs
//! `OnScrollViewChanged`'s body (`:442-503`). The window itself is
//! `CalculateVisibleWindowFromScrollData`'s (`:90-132`): the viewport of the panel's own scroller
//! projected onto the panel, `m_originFromItemsPresenter` included. The event's effective viewport
//! is not that window: outer scrollers and the root clip it, and it is infinite while they hide the
//! panel. The inverse transform from the nearest scroller already accounts for zoom
//! when projecting its viewport into the panel's coordinates. The BuildTree service
//! (`BuildTreeImpl` `:2999-3052`) is a `DispatcherQueue` work item, the same substitute
//! `ItemsRepeater`'s cache build uses.
//!
//! Ported in 07-26: `GetReferenceDirectionFromWindow` (`:30-56`),
//! `CalculateVisibleWindowFromScrollData` (`:90-132`), `SetRealizationWindowFromVisibleWindow`
//! (`:134-284`), `WindowState` (`:303-394`), `AttachPanelComponents` (`:635-703`),
//! `PrimeVisibleWindow` (`:705-769`), `ResetCacheBuffers` (`:771-791`),
//! `DetectAndHandleDisconnectedView` without grouping (`:793-1185`), `GenerateAnchorsForWindow`
//! without grouping (`:1187-1363`), `IsLastElementRealized` (`:1475-1547`), `EstimatePanelExtent` without grouping
//! (`:1549-1644`), `ProcessOrientationChange` (`:1887-1960`), `DetermineWindowAndAnchors`
//! (`:2227-2276`), `DoProcessOrientation` (`:2278-2289`), `RecycleAllContainersAndHeaders`
//! (`:2828-2906`), `CanIncreaseCacheLength` (`:2908-2991`), `IsBuildTreeSuspendedImpl`
//! (`:2993-2997`) and `BuildTreeImpl` (`:2999-3052`).
//!
//! Ported in 07-41: `WindowState::GetCoercedVisibleWindow`/`ApplyAdjustment` (`:336-349`),
//! `CorrectForEstimationErrors` without grouping (`:1646-1825`), `SetScrollViewerOffsetsTo`
//! without animation (`:1827-1885`), its no-op command, and `CanIncreaseCacheLength`'s
//! high-priority-frame check as "the measure was requested by a scroll". With
//! `EnsureRecycleContainerCandidate` (ModernCollectionBasePanel_Partial.cpp) this moves the
//! realization window while scrolling: `OnScrollViewChanged` shifts the window,
//! `DetectAndHandleDisconnectedView` re-anchors far jumps, `Generate` unlinks containers that
//! left the window and reuses them, and arrange publishes the visible/cache indices.
//!
//! Ported in 07-27, for collection resets and viewport tracking: `ScrollItemIntoView` without
//! animation (`:2009-2116`), `DoScrollItemIntoView` without grouping or sticky headers
//! (`:2292-2568`), `GenerateAnchorForItem` without grouping (`:1428-1475`),
//! `PlaceWindowAroundElementRect` (`:2754-2826`) and `m_estimationCorrectionPending`;
//! `DoProcessOrientation` tracks the first visible element (`BeginTrackingOnOrientationChange`),
//! `DetermineWindowAndAnchors` runs `BeginTrackingOnRefresh` and `TrackLastElement`'s command,
//! `OnScrollViewChanged`/`PrimeVisibleWindow` start viewport-size tracking, and the tracking
//! guards of `DetectAndHandleDisconnectedView`, `GenerateAnchorsForWindow` and
//! `CorrectForEstimationErrors`; `RecycleAllContainersAndHeaders` protects focused and
//! non-recyclable containers. The coerced window lands short when the managed ScrollViewer's
//! scrollable size lags this pass's measure (it refreshes after its own arrange); the hand-back
//! is retried once after the next dispatcher turn.
//!
//! Not ported: `ScrollRectIntoView`, `ScrollGroupHeaderIntoView`, `GenerateAnchorForGroup`,
//! the animated `DoScrollItemIntoView`, `FlushWindowStateCommand`, `GetFocusCandidate`
//! (`:1369-1427`, `:1962-2008`, `:2118-2226`, `:2570-2752`), `CoerceWindowToExtent`
//! (`:3054-3095`) and the grouped branches of `DoScrollItemIntoView`. The keyboard navigation of
//! the lists goes without them: `selector::page_target` scrolls back through the ScrollViewer, and
//! `selector::bring_into_view` reaches the items of a grouped list
//! (tracking/deviations/261228-k83-list-page-keys.md).
//! `CanIncreaseCacheLength`'s manipulation, tree-builder and budget checks have no source here
//! (there is no tree-builder registration or budget manager) and pass.

use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_props::DependencyObject;
use uno_props::events::RoutedEventArgs;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::TYPE_SCROLLVIEWER;
use uno_types::{PointF, RectF, SizeF};

use crate::framework_element::FrameworkElement;
use crate::layout_storage::LayoutStorage;
use crate::routed_event_args::EffectiveViewportChangedEventArgs;
use crate::scrolling::ScrollViewer;
use crate::ui_element::UIElement;
use crate::virtualization::layout_strategy_base::{
    EstimationReference, LayoutReference, Orientation, ReferenceIdentity, RelativePosition,
    get_rect_point_v, get_rect_size_v, get_size_v, point_v, reference_direction_from_window, rect_point_v, rect_size_v,
};
use crate::virtualization::modern_collection_base_panel::{
    direction, ensure_recycle_container_candidate, element_key, get_bounds_from_element, items_host, link_ctx, panel_for, set_bounds_for_element,
    set_index_properties, total_item_count, with_state,
};
use crate::virtualization::modern_collection_base_panel_cache_manager as cache_manager;
use crate::virtualization::modern_collection_base_panel_container_mapper::{self as container_mapper, ElementType};
use crate::virtualization::modern_collection_base_panel_iicg2 as iicg2;
use crate::virtualization::modern_collection_base_panel_viewport_management as viewport_management;

/// `CacheBufferPerSideInflationPixelDelta` (`ModernCollectionBasePanel_Partial.cpp:27`).
pub(crate) const CACHE_BUFFER_PER_SIDE_INFLATION_PIXEL_DELTA: f64 = 40.0;

/// A pending window command (`WindowState::m_command`), a function pointer per command kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum WindowCommand {
    /// `ProcessOrientationChange`'s deferred `DoProcessOrientation` (`:1909-1917`).
    ProcessOrientation,
    /// `CorrectForEstimationErrors`'s no-op command (`:1806-1814`): returns the visible window
    /// so another pass generates up to the edge after the elements shifted.
    KeepVisibleWindow,
    /// `TrackLastElement`'s command (ViewportManagement `:743-760`): the visible window moves by
    /// the extent's growth in the virtualizing direction.
    ShiftVisibleWindow(f32),
    /// `ScrollItemIntoView`'s command (`:2084-2096`): `DoScrollItemIntoView` without animation.
    ScrollItemIntoView {
        index: i32,
        alignment: ScrollIntoViewAlignment,
        offset: f64,
    },
}

/// `xaml_controls::ScrollIntoViewAlignment`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScrollIntoViewAlignment {
    Default,
    Leading,
}

/// `ModernCollectionBasePanel::WindowState` (`ModernCollectionBasePanel_Partial.h`, `:303-394`).
pub(crate) struct WindowState {
    current_realization_window: RectF,
    visible_window_from_scroll_state: RectF,
    /// `m_visibleWindowCoerced`; `None` is WinUI's empty rect.
    visible_window_coerced: Option<RectF>,
    pub(crate) valid_window_calculation: bool,
    pub(crate) last_available_size: SizeF,
    pub(crate) current_cache_buffer_per_side: f64,
    pub(crate) cache_potential_reached: bool,
    pub(crate) allow_window_shift_on_estimation_error_correction: bool,
    pub(crate) command: Option<WindowCommand>,
    /// The viewport of the panel's own scroller at the latest `EffectiveViewportChanged`, in
    /// panel coordinates: the offsets and viewport size `CalculateVisibleWindowFromScrollData`
    /// (`:90-132`) reads. Outer scrollers and the root do not clip it.
    pub(crate) last_scroller_viewport: Option<RectF>,
    /// Set while the pending measure was requested by a scroll (WinUI: a high-priority frame
    /// following input); `CanIncreaseCacheLength` declines then, so the cache only grows in
    /// the idle BuildTree passes. Cleared when the measure completes.
    pub(crate) scroll_requested_measure: bool,
    /// `m_estimationCorrectionPending`: a scroll into view anchored without a reference, so the
    /// next correction re-estimates even when the first container looks in place.
    pub(crate) estimation_correction_pending: bool,
    /// The coerced window's hand-back to the ScrollViewer was deferred once
    /// (`retry_coerced_window_after_layout`).
    pub(crate) coerced_window_retried: bool,
}

impl WindowState {
    /// `WindowState()` (`:303-320`).
    pub(crate) fn new() -> Self {
        WindowState {
            current_realization_window: RectF::default(),
            visible_window_from_scroll_state: RectF::default(),
            visible_window_coerced: None,
            valid_window_calculation: false,
            last_available_size: SizeF {
                width: f32::INFINITY,
                height: f32::INFINITY,
            },
            current_cache_buffer_per_side: 0.0,
            cache_potential_reached: false,
            allow_window_shift_on_estimation_error_correction: false,
            command: None,
            last_scroller_viewport: None,
            scroll_requested_measure: false,
            estimation_correction_pending: false,
            coerced_window_retried: false,
        }
    }

    /// `GetVisibleWindow` (`:351-361`).
    pub(crate) fn get_visible_window(&self) -> RectF {
        self.visible_window_coerced
            .unwrap_or(self.visible_window_from_scroll_state)
    }

    /// `SetScrollStateVisibleWindow` (`:363-384`): returns whether the window changed.
    pub(crate) fn set_scroll_state_visible_window(&mut self, new_window: RectF) -> bool {
        let current = self.get_visible_window();
        let should_invalidate = !are_close(current.x, new_window.x)
            || !are_close(current.y, new_window.y)
            || !are_close(current.width, new_window.width)
            || !are_close(current.height, new_window.height);
        self.visible_window_from_scroll_state = new_window;
        should_invalidate
    }

    /// `SetCoercedVisibleWindow`.
    pub(crate) fn set_coerced_visible_window(&mut self, window: RectF) {
        self.visible_window_coerced = Some(window);
    }

    /// `ClearCoercedWindow` (`:391-394`).
    pub(crate) fn clear_coerced_window(&mut self) {
        self.visible_window_coerced = None;
    }

    /// `GetCoercedVisibleWindow`.
    pub(crate) fn get_coerced_visible_window(&self) -> Option<RectF> {
        self.visible_window_coerced
    }

    /// `ApplyAdjustment` (`:336-349`): shifts the realization window and coerces the visible
    /// window by `correction` (starting from the scroll state when no command coerced it).
    pub(crate) fn apply_adjustment(&mut self, correction: PointF) {
        self.current_realization_window.x += correction.x;
        self.current_realization_window.y += correction.y;
        let coerced = self
            .visible_window_coerced
            .get_or_insert(self.visible_window_from_scroll_state);
        coerced.x += correction.x;
        coerced.y += correction.y;
    }

    /// `GetRealizationWindow`.
    pub(crate) fn get_realization_window(&self) -> RectF {
        self.current_realization_window
    }

    /// `SetRealizationWindow`.
    pub(crate) fn set_realization_window(&mut self, window: RectF) {
        self.current_realization_window = window;
    }
}

/// `DoubleUtil::AreClose` on `f32` window components.
pub(crate) fn are_close(a: f32, b: f32) -> bool {
    if a == b {
        return true;
    }
    let (a, b) = (f64::from(a), f64::from(b));
    let eps = (a.abs() + b.abs() + 10.0) * f64::EPSILON;
    let delta = a - b;
    -eps < delta && eps > delta
}

/// `GetReferenceDirectionFromWindow` (`:30-56`).
pub(crate) fn get_reference_direction_from_window(
    panel: &DependencyObject,
    reference_rect: RectF,
    window: RectF,
) -> RelativePosition {
    reference_direction_from_window(direction(panel), reference_rect, window)
}

/// `CalculateVisibleWindowFromScrollData` (`:90-132`): the scroller's viewport in the
/// virtualizing direction, the last available size in the other.
fn calculate_visible_window_from_scroller_viewport(panel: &DependencyObject, viewport: RectF) -> RectF {
    let orientation = direction(panel);
    let available = with_state(panel, |state| state.window_state.last_available_size).unwrap_or_default();
    let mut window = RectF {
        x: viewport.x,
        y: viewport.y,
        ..RectF::default()
    };
    match orientation {
        Orientation::Horizontal => {
            window.width = viewport.width;
            window.height = available.height;
        }
        Orientation::Vertical => {
            window.width = available.width;
            window.height = viewport.height;
        }
    }
    window
}

/// `SetRealizationWindowFromVisibleWindow` (`:134-284`): the visible window plus the cache
/// buffer, inflated by 40 px per call while `allow_cache` up to `CacheLength * visible / 2`
/// per side, kept within the panel extent once the last element is realized.
pub(crate) fn set_realization_window_from_visible_window(panel: &Strong<DependencyObject>, allow_cache: bool) {
    let (is_last_element_realized, panel_extent) = is_last_element_realized(panel);
    let can_increase = can_increase_cache_length(panel);
    let needs_work = with_state(panel, |state| {
        let orientation = state.strategy.get_virtualization_direction();
        let ws = &mut state.window_state;
        let visible = ws.get_visible_window();
        let visible_window_length = f64::from(get_rect_size_v(orientation, visible));
        let max_cache_buffer_per_side = (state.cache_length * visible_window_length) / 2.0;

        let mut buffer_size = SizeF::default();
        // Mouse-dragging the thumb would reset the buffers here (`:174-182`); the ScrollViewer's
        // thumb state is not reachable from the panel in this port.
        if allow_cache {
            if can_increase {
                ws.current_cache_buffer_per_side += CACHE_BUFFER_PER_SIDE_INFLATION_PIXEL_DELTA;
                ws.current_cache_buffer_per_side = ws.current_cache_buffer_per_side.min(max_cache_buffer_per_side);
                ws.allow_window_shift_on_estimation_error_correction = true;
            }
            match orientation {
                Orientation::Horizontal => buffer_size.width = ws.current_cache_buffer_per_side as f32,
                Orientation::Vertical => buffer_size.height = ws.current_cache_buffer_per_side as f32,
            }
        }

        let mut realization_window = RectF {
            width: visible.width + 2.0 * buffer_size.width,
            height: visible.height + 2.0 * buffer_size.height,
            // A buffer above/left of the visible window, but never negative.
            x: (visible.x - buffer_size.width).max(0.0),
            y: (visible.y - buffer_size.height).max(0.0),
        };

        // The realization window does not exceed the panel's extent once the last element is
        // realized.
        if is_last_element_realized {
            let panel_extent = panel_extent.max(visible_window_length as f32);
            let size = get_rect_size_v(orientation, realization_window).min(panel_extent);
            *rect_size_v(orientation, &mut realization_window) = size;
            let point = get_rect_point_v(orientation, realization_window).min(panel_extent - size);
            *rect_point_v(orientation, &mut realization_window) = point;
        }

        ws.set_realization_window(realization_window);
        ws.cache_potential_reached = ws.current_cache_buffer_per_side >= max_cache_buffer_per_side;
        !ws.cache_potential_reached || !allow_cache
    })
    .unwrap_or(false);
    if needs_work {
        register_build_tree_work(panel);
    }
}

/// `AttachPanelComponents` (`:635-703`): subscribes to `EffectiveViewportChanged` (the
/// scroll state's trigger), then primes a window.
pub(crate) fn attach_panel_components(panel: &Strong<DependencyObject>) {
    let token = UIElement::add_framework_handler(
        panel,
        FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED,
        on_effective_viewport_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    with_state(panel, |state| state.effective_viewport_token = Some(token));
    prime_visible_window(panel, false);
    set_realization_window_from_visible_window(panel, false);
    UIElement::invalidate_measure(panel);
}

/// Whether `AttachPanelComponents` has run (WinUI: `m_wrScrollViewer` resolves).
pub(crate) fn is_attached(panel: &DependencyObject) -> bool {
    with_state(panel, |state| state.effective_viewport_token.is_some()).unwrap_or(false)
}

/// `PrimeVisibleWindow` (`:705-769`): the window from the latest scroll state, or a window of
/// 0 in the virtualizing direction (and an invalid calculation) before there is one; with
/// `allow_tracking_on_viewport_size_change`, a viewport size change starts tracking.
pub(crate) fn prime_visible_window(panel: &Strong<DependencyObject>, allow_tracking_on_viewport_size_change: bool) {
    let viewport = with_state(panel, |state| state.window_state.last_scroller_viewport).flatten();
    let window = match viewport {
        Some(viewport) => {
            let window = calculate_visible_window_from_scroller_viewport(panel, viewport);
            with_state(panel, |state| state.window_state.valid_window_calculation = true);
            window
        }
        None => {
            let orientation = direction(panel);
            let available = with_state(panel, |state| state.window_state.last_available_size).unwrap_or_default();
            with_state(panel, |state| state.window_state.valid_window_calculation = false);
            match orientation {
                Orientation::Horizontal => RectF {
                    height: available.height,
                    ..RectF::default()
                },
                Orientation::Vertical => RectF {
                    width: available.width,
                    ..RectF::default()
                },
            }
        }
    };
    if allow_tracking_on_viewport_size_change {
        let previous = with_state(panel, |state| state.window_state.get_visible_window()).unwrap_or_default();
        viewport_management::begin_tracking_on_viewport_size_change(panel, previous, window);
    }
    with_state(panel, |state| state.window_state.set_scroll_state_visible_window(window));
}

/// `OnScrollViewChanged` (`:442-503`) driven by `EffectiveViewportChanged`.
extern "C" fn on_effective_viewport_changed(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(panel) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    let Some(payload) = args.payload::<EffectiveViewportChangedEventArgs>().copied() else {
        return;
    };
    // The arguments also hold the maximum viewport and the bring-into-view distances, which change
    // with every scroller above, so the event comes while the panel is hidden too.
    let viewport = crate::ui_element::nearest_scroller_viewport(&panel).unwrap_or_else(|| {
        // No scroller above: what the root shows of the panel. Hidden, it is the 0-length window
        // `PrimeVisibleWindow` uses without a ScrollViewer (`:705-769`).
        let shown = payload.effective_viewport;
        if [shown.x, shown.y, shown.width, shown.height].iter().all(|value| value.is_finite()) {
            RectF {
                x: shown.x as f32,
                y: shown.y as f32,
                width: shown.width as f32,
                height: shown.height as f32,
            }
        } else {
            RectF::default()
        }
    });
    // The first viewport replaces the 0-length window primed before there was one:
    // not a viewport size change.
    let had_viewport = with_state(&panel, |state| state.window_state.last_scroller_viewport.is_some()).unwrap_or(false);
    with_state(&panel, |state| {
        state.window_state.last_scroller_viewport = Some(viewport);
        // `CalculateVisibleWindowFromScrollPoint` (`:59-88`) marks the calculation valid.
        state.window_state.valid_window_calculation = true;
    });
    let visible_window = calculate_visible_window_from_scroller_viewport(&panel, viewport);
    let orientation = direction(&panel);
    let previous_window = with_state(&panel, |state| state.window_state.get_visible_window()).unwrap_or_default();
    // `OnScrollViewChanging`'s `UpdateViewportOffsetDelta` and `OnScrollViewChanged`'s
    // `BeginTrackingOnViewportSizeChange`: both run off the same event here.
    if had_viewport {
        viewport_management::update_viewport_offset_delta(&panel, previous_window, visible_window);
        viewport_management::begin_tracking_on_viewport_size_change(&panel, previous_window, visible_window);
    }
    let should_invalidate = with_state(&panel, |state| {
        state.window_state.set_scroll_state_visible_window(visible_window)
    })
    .unwrap_or(false);
    set_realization_window_from_visible_window(&panel, false);
    if should_invalidate {
        // A window past the start means the intent is not "show the beginning of the list".
        if get_rect_point_v(orientation, visible_window) > 0.0 {
            with_state(&panel, |state| {
                state.window_state.allow_window_shift_on_estimation_error_correction = true;
            });
        }
        with_state(&panel, |state| state.window_state.scroll_requested_measure = true);
        UIElement::invalidate_measure(&panel);
    }
}

/// `ResetCacheBuffers` (`:771-791`).
pub(crate) fn reset_cache_buffers(panel: &Strong<DependencyObject>) {
    with_state(panel, |state| {
        state.window_state.current_cache_buffer_per_side = 0.0;
        state.window_state.cache_potential_reached = false;
    });
    register_build_tree_work(panel);
}

/// `DetectAndHandleDisconnectedView` (`:793-1185`) without grouping: when no valid container
/// overlaps the realization window, recycle everything and anchor a new container estimated
/// from the closest realized one (or from the position of the first element).
pub(crate) fn detect_and_handle_disconnected_view(panel: &Strong<DependencyObject>) {
    // A tracked element moves the viewport with it: the view cannot be disconnected
    // (`:814-864`; the group-header gap repair is grouping's, 08-04).
    if with_state(panel, |state| state.viewport_behavior.is_tracking).unwrap_or(false) {
        return;
    }
    let window_to_fill = with_state(panel, |state| state.window_state.get_realization_window()).unwrap_or_default();
    let (count, first, last, first_index, last_index) = with_state(panel, |state| {
        let cm = &state.container_manager;
        let count = cm.get_valid_container_count();
        let first = cm.get_container_at_valid_index(0);
        let last = cm.get_container_at_valid_index(count - 1);
        (count, first, last, cm.get_item_index_from_valid_index(0), cm.get_item_index_from_valid_index(count - 1))
    })
    .unwrap_or((0, None, None, -1, -1));

    let mut disconnected: Option<(i32, RectF)> = None;
    if count > 0 {
        let first_rect = first.as_ref().map(|c| get_bounds_from_element(panel, c)).unwrap_or_default();
        let position = get_reference_direction_from_window(panel, first_rect, window_to_fill);
        if position == RelativePosition::After {
            // The first item is now beyond the window.
            disconnected = Some((first_index, first_rect));
        } else if position == RelativePosition::Before {
            let last_rect = last.as_ref().map(|c| get_bounds_from_element(panel, c)).unwrap_or_default();
            if get_reference_direction_from_window(panel, last_rect, window_to_fill) == RelativePosition::Before {
                // The last item is before the window.
                disconnected = Some((last_index, last_rect));
            }
        }
    } else if total_item_count(panel) > 0 {
        // No container realized but items exist: disconnected from the first element.
        let location = with_state(panel, |state| state.strategy.get_position_of_first_element()).unwrap_or_default();
        disconnected = Some((
            0,
            RectF {
                x: location.x,
                y: location.y,
                width: 0.0,
                height: 0.0,
            },
        ));
    }

    if let Some((element_index, element_bounds)) = disconnected {
        let container_reference = EstimationReference {
            element_index,
            element_bounds,
        };
        recycle_all_containers_and_headers(panel);
        generate_anchors_for_window(panel, window_to_fill, Some(container_reference));
    }
}

/// `GenerateAnchorsForWindow` (`:1187-1363`) without grouping: estimate the anchor item for
/// the window, generate, prepare and measure it, and place it.
pub(crate) fn generate_anchors_for_window(
    panel: &Strong<DependencyObject>,
    window_to_fill: RectF,
    container_reference: Option<EstimationReference>,
) {
    let resolved_container_reference = container_reference.unwrap_or_default();
    // No particular element is tracked in this case.
    with_state(panel, |state| state.viewport_behavior.reset());
    let total = total_item_count(panel);
    if total <= 0 {
        return;
    }
    let Some((target_item_index, container_rect, measure_size)) = with_state(panel, |state| {
        let (index, rect) = state.strategy.estimate_element_index(
            EstimationReference::default(),
            resolved_container_reference,
            window_to_fill,
        );
        // Constrain the index.
        let index = index.max(0).min(total - 1);
        let measure_size = state.strategy.get_element_measure_size(index, window_to_fill);
        (index, rect, measure_size)
    }) else {
        return;
    };

    let Some(container) = iicg2::generate_container_at_index(panel, target_item_index) else {
        return;
    };
    container_mapper::place_in_valid_elements(
        panel,
        container_mapper::ElementType::ItemContainer,
        target_item_index,
        Some(&container),
    );
    iicg2::prepare_container_via_items_host(panel, target_item_index, &container);

    // Measure it for accurate placement.
    UIElement::measure(&container, measure_size);
    let desired = UIElement::desired_size(&container);
    let reference = LayoutReference {
        reference_bounds: container_rect,
        reference_is_header: false,
        relative_location: ReferenceIdentity::Myself,
        ..LayoutReference::default()
    };
    let bounds = with_state(panel, |state| {
        state
            .strategy
            .get_element_bounds(target_item_index, desired, reference, window_to_fill)
    })
    .unwrap_or_default();
    set_bounds_for_element(panel, &container, bounds);
}

/// `IsLastElementRealized` (`:1475-1547`): the last element may be a trailing empty header.
pub(crate) fn is_last_element_realized(panel: &DependencyObject) -> (bool, f32) {
    let total = total_item_count(panel);
    let last = with_state(panel, |state| {
        let cache = &state.group_cache;
        let (index, ty) = cache.get_last_element_in_layout(total);
        let cm = &state.container_manager;
        cm.get_element_at_data_index(ty, cache.data_index_to_layout_index(ty, index))
    }).flatten();
    let Some(last) = last else {
        return (false, 0.0);
    };
    let orientation = direction(panel);
    let bounds = get_bounds_from_element(panel, &last);
    (true, get_rect_point_v(orientation, bounds) + get_rect_size_v(orientation, bounds))
}

/// `EstimatePanelExtent` (`:1549-1644`) uses the last realized header even if its group is empty.
pub(crate) fn estimate_panel_extent(panel: &DependencyObject) -> SizeF {
    let total = total_item_count(panel);
    let last = with_state(panel, |state| {
        let cm = &state.container_manager;
        let count = cm.get_valid_container_count();
        if count > 0 {
            Some((cm.get_container_at_valid_index(count - 1), cm.get_item_index_from_valid_index(count - 1)))
        } else {
            None
        }
    })
    .flatten();
    let reference = last.map(|(child, index)| EstimationReference {
        element_index: index,
        element_bounds: child.map(|c| get_bounds_from_element(panel, &c)).unwrap_or_default(),
    });
    with_state(panel, |state| {
        let cm = &state.container_manager;
        let ty = ElementType::GroupHeader;
        let last = cm.get_valid_element_count(ty) - 1;
        let header = cm.get_element_at_valid_index(ty, last).and_then(|element| {
            Some(EstimationReference {
                element_index: cm.get_data_index_from_valid_index(ty, last),
                element_bounds: state.virtualization_information.get(&element_key(&element))?.bounds,
            })
        });
        let extent = if reference.is_some() || header.is_some() {
            let window = state.window_state.get_realization_window();
            state.strategy.estimate_panel_extent(header.unwrap_or_default(), reference.unwrap_or_default(), window)
        } else {
            SizeF::default()
        };
        state.element_count_at_last_measure = total;
        extent
    })
    .unwrap_or_default()
}

/// `CorrectForEstimationErrors` (`:1646-1825`) without grouping: estimates are inevitably
/// wrong, so when item 0 is realized away from the start, or another first container sits
/// before the position of the first element, every valid element shifts so item 0 lands
/// exactly at the start. With `adjust_window`, the window follows the shift (coercing the
/// visible window, handed to the ScrollViewer in arrange) when the shift is allowed, else a
/// no-op command runs another pass so generation reaches the edge. `m_estimationCorrectionPending`
/// (set by `DoScrollItemIntoView`) forces the re-estimation.
pub(crate) fn correct_for_estimation_errors(panel: &Strong<DependencyObject>, adjust_window: bool) {
    let orientation = direction(panel);
    let first = with_state(panel, |state| {
        let cm = &state.container_manager;
        if cm.get_valid_container_count() > 0 {
            let index = cm.get_item_index_from_valid_index(0);
            Some((index, cm.get_container_at_item_index(index)))
        } else {
            None
        }
    })
    .flatten();

    let mut needed_correction = 0.0_f32;
    if let Some((realized_item_index, container)) = first {
        let first_container_rect = container
            .map(|container| get_bounds_from_element(panel, &container))
            .unwrap_or_default();
        if realized_item_index == 0 {
            needed_correction = -get_rect_point_v(orientation, first_container_rect);
        } else {
            needed_correction = with_state(panel, |state| {
                let mut position_of_first_element = state.strategy.get_position_of_first_element();
                if get_rect_point_v(orientation, first_container_rect)
                    < *point_v(orientation, &mut position_of_first_element)
                    || state.window_state.estimation_correction_pending
                {
                    state.window_state.estimation_correction_pending = false;
                    let container_reference = EstimationReference {
                        element_index: realized_item_index,
                        element_bounds: first_container_rect,
                    };
                    // Ask the strategy how far we are off.
                    let estimated_bounds_of_first_unrealized_container = state.strategy.estimate_element_bounds(
                        0,
                        EstimationReference::default(),
                        container_reference,
                        state.window_state.get_realization_window(),
                    );
                    (-get_rect_point_v(orientation, first_container_rect))
                        .max(-get_rect_point_v(orientation, estimated_bounds_of_first_unrealized_container))
                } else {
                    0.0
                }
            })
            .unwrap_or(0.0);
        }
    }

    // A non-zero correction shifts every valid element's bounds.
    if needed_correction != 0.0 {
        let mut correction = PointF::default();
        *point_v(orientation, &mut correction) = needed_correction;
        with_state(panel, |state| {
            let cm = &state.container_manager;
            for valid_index in 0..cm.get_valid_container_count() {
                if let Some(container) = cm.get_container_at_valid_index(valid_index)
                    && let Some(info) = state.virtualization_information.get_mut(&element_key(&container))
                {
                    info.bounds.x += correction.x;
                    info.bounds.y += correction.y;
                }
            }
            // The tracked bounds move with them.
            if state.viewport_behavior.is_tracking {
                state.viewport_behavior.element_bounds.x += correction.x;
                state.viewport_behavior.element_bounds.y += correction.y;
            }
            if adjust_window {
                let ws = &mut state.window_state;
                if ws.allow_window_shift_on_estimation_error_correction {
                    // Adjust our viewing rect.
                    ws.apply_adjustment(correction);
                } else if (correction.x.abs() > 1.0 || correction.y.abs() > 1.0) && ws.command.is_none() {
                    // The elements moved but the window did not, which could leave a gap: run
                    // another pass to keep generating to the edge.
                    ws.command = Some(WindowCommand::KeepVisibleWindow);
                }
            }
        });
    }
    with_state(panel, |state| {
        state.window_state.allow_window_shift_on_estimation_error_correction = false;
    });
}

/// `SetScrollViewerOffsetsTo` (`:1827-1885`) without animation: scrolls the nearest ScrollViewer
/// ancestor (`m_wrScrollViewer`) so the visible window becomes `target_rect` in the
/// virtualizing direction. The visible window from the scroll state is the scroller's viewport,
/// so the new offset is the current one moved by the difference (`m_originFromItemsPresenter`
/// cancels out; zoom is 1). Returns whether the request is done: the ScrollViewer landed on the
/// target, or there is no ScrollViewer, or the target is outside the panel's extent.
///
/// WinUI's ScrollContentPresenter clamps against the extent its `MeasureOverride` stored, so a
/// window inside an extent that grew in this measure is reachable at once. The managed
/// ScrollViewer refreshes its scrollable size after its own arrange (and its content's desired
/// size may only catch up in the next layout pass), so a target past the stale scrollable size
/// lands short: the caller keeps the coerced window and retries on the next arrange.
pub(crate) fn set_scroll_viewer_offsets_to(panel: &Strong<DependencyObject>, target_rect: RectF) -> bool {
    let Some(scroll_viewer) = scroll_viewer_of(panel) else {
        return true;
    };
    let orientation = direction(panel);
    let from_scroll_state =
        with_state(panel, |state| state.window_state.visible_window_from_scroll_state).unwrap_or_default();
    let delta = f64::from(get_rect_point_v(orientation, target_rect) - get_rect_point_v(orientation, from_scroll_state));
    let current = match orientation {
        Orientation::Horizontal => ScrollViewer::horizontal_offset(&scroll_viewer),
        Orientation::Vertical => ScrollViewer::vertical_offset(&scroll_viewer),
    };
    let target = current + delta;
    let (horizontal, vertical) = match orientation {
        Orientation::Horizontal => (Some(target), None),
        Orientation::Vertical => (None, Some(target)),
    };
    if ScrollViewer::change_view_with_animation(&scroll_viewer, horizontal, vertical, None, true).is_err() {
        return true;
    }
    let landed = match orientation {
        Orientation::Horizontal => ScrollViewer::horizontal_offset(&scroll_viewer),
        Orientation::Vertical => ScrollViewer::vertical_offset(&scroll_viewer),
    };
    if (landed - target).abs() < 0.5 {
        return true;
    }
    // Short of the target: worth a retry only while the target lies within the panel's extent.
    let extent = f64::from(get_size_v(orientation, UIElement::desired_size(panel)));
    let viewport = f64::from(get_rect_size_v(orientation, from_scroll_state));
    !(target >= 0.0 && target <= extent - viewport + 0.5)
}

/// The coerced window landed short because the ScrollViewer's extent lags this layout pass:
/// keep it and arrange again after the dispatcher's next turn, once the ScrollViewer caught up.
pub(crate) fn retry_coerced_window_after_layout(panel: &Strong<DependencyObject>) {
    let Some(link) = with_state(panel, |state| {
        state.window_state.coerced_window_retried = true;
        state.link
    }) else {
        return;
    };
    if let Some(queue) = DispatcherQueue::get_for_current_thread() {
        queue.try_enqueue(DispatcherQueuePriority::Normal, retry_coerced_window, link_ctx(link));
    }
}

extern "C" fn retry_coerced_window(ctx: *mut c_void) {
    if let Some(panel) = panel_for(ctx) {
        UIElement::invalidate_arrange(&panel);
    }
}

/// `m_wrScrollViewer`: the nearest ScrollViewer ancestor.
fn scroll_viewer_of(panel: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let mut current = panel.parent();
    while let Some(node) = current {
        if is_assignable_from(TypeIndex(TYPE_SCROLLVIEWER), node.type_index()) {
            return Some(node);
        }
        current = node.parent();
    }
    None
}

/// `OnCollectionReset`'s fallback (`IICG2_Partial.cpp:2178-2197`): the ScrollViewer goes back to
/// offsets (0, 0) without animation.
pub(crate) fn scroll_to_origin(panel: &DependencyObject) {
    if let Some(scroll_viewer) = scroll_viewer_of(panel) {
        let _ = ScrollViewer::change_view_with_animation(&scroll_viewer, Some(0.0), Some(0.0), None, true);
    }
}

/// `ProcessOrientationChange` (`:1887-1960`): invalidates the window, queues
/// `DoProcessOrientation`, and invalidates measure up to the items host.
pub(crate) fn process_orientation_change(panel: &Strong<DependencyObject>) {
    let host = items_host(panel);
    if host.is_some() {
        with_state(panel, |state| {
            state.window_state.valid_window_calculation = false;
            state.window_state.command = Some(WindowCommand::ProcessOrientation);
        });
    }
    if let Some(host) = host {
        let mut current = panel.parent();
        while let Some(parent) = current {
            UIElement::invalidate_measure(&parent);
            if parent.ptr_eq(&host) {
                break;
            }
            current = parent.parent();
        }
    }
    UIElement::invalidate_measure(panel);
}

/// `DetermineWindowAndAnchors` (`:2227-2276`): run a pending command (it may coerce the
/// visible window), then build the realization window and re-anchor a disconnected view.
pub(crate) fn determine_window_and_anchors(panel: &Strong<DependencyObject>) {
    let command = with_state(panel, |state| state.window_state.command.take()).flatten();
    let new_visible_window = match command {
        Some(WindowCommand::ProcessOrientation) => Some(do_process_orientation(panel)),
        Some(WindowCommand::KeepVisibleWindow) => with_state(panel, |state| {
            state.window_state.allow_window_shift_on_estimation_error_correction = false;
            state.window_state.get_visible_window()
        }),
        Some(WindowCommand::ShiftVisibleWindow(shift)) => with_state(panel, |state| {
            let orientation = state.strategy.get_virtualization_direction();
            let mut window = state.window_state.get_visible_window();
            *rect_point_v(orientation, &mut window) += shift;
            window
        }),
        Some(WindowCommand::ScrollItemIntoView { index, alignment, offset }) => {
            with_state(panel, |state| state.is_scroll_into_view_pending = false);
            let window = do_scroll_item_into_view(panel, index, alignment, offset);
            // The stored focused container is kept only while it is still valid.
            iicg2::verify_stored_focused_container(panel);
            window
        }
        None => viewport_management::begin_tracking_on_refresh(panel),
    };
    if let Some(window) = new_visible_window {
        with_state(panel, |state| state.window_state.set_coerced_visible_window(window));
    }
    set_realization_window_from_visible_window(panel, true);
    // Grouped generation finds the intersecting group before choosing an item anchor.
    if !cache_manager::with_group_cache(panel, |cache| cache.is_grouping()).unwrap_or(false) {
        detect_and_handle_disconnected_view(panel);
    }
}

/// `DoProcessOrientation` (`:2278-2289`): a window keeping the first visible element in place,
/// and the cache is reset.
fn do_process_orientation(panel: &Strong<DependencyObject>) -> RectF {
    let window = viewport_management::begin_tracking_on_orientation_change(panel);
    reset_cache_buffers(panel);
    window
}

/// `ScrollItemIntoView` (`:2009-2116`) without animation: unless layout is running or a
/// focused container is stored, the target's container becomes the stored focused container
/// (generated now when not connected), then a window command runs `DoScrollItemIntoView` in the
/// next measure. `FlushWindowStateCommand`'s synchronous layout is not needed: commands run in
/// order within one measure here.
pub(crate) fn scroll_item_into_view(
    panel: &Strong<DependencyObject>,
    index: i32,
    alignment: ScrollIntoViewAlignment,
    offset: f64,
) {
    let (layout_in_progress, has_focused) = with_state(panel, |state| {
        (state.layout_in_progress, state.container_manager.has_focused_container())
    })
    .unwrap_or((true, true));
    if crate::live_tree::is_live(panel) && items_host(panel).is_some() && !has_focused && !layout_in_progress {
        // Nothing focused: the target is the focus candidate.
        let connected = with_state(panel, |state| {
            let cm = &state.container_manager;
            cm.is_item_connected(index).then(|| cm.get_container_at_item_index(index)).flatten()
        })
        .flatten();
        let container = match connected {
            Some(container) => Some(container),
            None if index >= 0 && index < total_item_count(panel) => {
                // Try on both sides.
                ensure_recycle_container_candidate(panel, index, false);
                ensure_recycle_container_candidate(panel, index, true);
                if with_state(panel, |state| state.container_manager.has_focused_container()).unwrap_or(false) {
                    // Whatever is focused now does not matter: the scrolled item gets focus.
                    iicg2::release_stored_focused_container(panel);
                }
                let container = iicg2::generate_container_at_index(panel, index);
                if let Some(container) = &container {
                    container_mapper::place_in_garbage_region_if_not_in_children(panel, container);
                    iicg2::prepare_container_via_items_host(panel, index, container);
                }
                container
            }
            None => None,
        };
        if let Some(container) = container {
            container_mapper::set_focused_container(panel, index, Some(&container));
        }
    }
    with_state(panel, |state| {
        state.window_state.command = Some(WindowCommand::ScrollItemIntoView { index, alignment, offset });
        state.is_scroll_into_view_pending = true;
    });
    UIElement::invalidate_measure(panel);
}

/// `DoScrollItemIntoView` (`:2292-2568`) without grouping, sticky headers or animation: the
/// visible window placed around the item's container, realized first (re-anchoring every
/// container on it) when it is not connected. `None` for an index outside the items, or a
/// connected item already in view with `Default` alignment.
pub(crate) fn do_scroll_item_into_view(
    panel: &Strong<DependencyObject>,
    item_index: i32,
    alignment: ScrollIntoViewAlignment,
    offset: f64,
) -> Option<RectF> {
    if item_index < 0 || item_index >= total_item_count(panel) {
        return None;
    }
    let window_to_fill = with_state(panel, |state| state.window_state.get_visible_window()).unwrap_or_default();
    let connected = with_state(panel, |state| {
        let cm = &state.container_manager;
        cm.is_item_connected(item_index).then(|| cm.get_container_at_item_index(item_index)).flatten()
    })
    .flatten();
    let container_bounds = match connected {
        Some(container) => {
            let bounds = get_bounds_from_element(panel, &container);
            let visible = window_to_fill;
            if alignment == ScrollIntoViewAlignment::Default
                && visible.x <= bounds.x
                && bounds.x + bounds.width <= visible.x + visible.width
                && visible.y <= bounds.y
                && bounds.y + bounds.height <= visible.y + visible.height
            {
                return None;
            }
            reset_cache_buffers(panel);
            bounds
        }
        None => {
            // The closest realized container is the estimation reference.
            let (container_reference, need_re_estimation) = with_state(panel, |state| {
                let cm = &state.container_manager;
                let count = cm.get_valid_container_count();
                if count > 0 {
                    let first = cm.get_item_index_from_valid_index(0);
                    let last = cm.get_item_index_from_valid_index(count - 1);
                    let reference = if last < item_index { last } else { first };
                    (Some((reference, cm.get_container_at_item_index(reference))), false)
                } else {
                    (None, true)
                }
            })
            .unwrap_or((None, true));
            let container_reference = match container_reference {
                Some((index, element)) => EstimationReference {
                    element_index: index,
                    element_bounds: element.map(|e| get_bounds_from_element(panel, &e)).unwrap_or_default(),
                },
                None => EstimationReference::default(),
            };
            recycle_all_containers_and_headers(panel);
            generate_anchor_for_item(panel, item_index, container_reference);
            let container =
                with_state(panel, |state| state.container_manager.get_container_at_item_index(item_index)).flatten()?;
            let reference = LayoutReference {
                reference_is_header: false,
                relative_location: ReferenceIdentity::Myself,
                reference_bounds: get_bounds_from_element(panel, &container),
                ..LayoutReference::default()
            };
            UIElement::measure(
                &container,
                SizeF {
                    width: f32::INFINITY,
                    height: f32::INFINITY,
                },
            );
            let desired = UIElement::desired_size(&container);
            let bounds = with_state(panel, |state| {
                state.strategy.get_element_bounds(item_index, desired, reference, window_to_fill)
            })
            .unwrap_or_default();
            set_bounds_for_element(panel, &container, bounds);
            with_state(panel, |state| state.window_state.estimation_correction_pending = need_re_estimation);
            bounds
        }
    };
    let window = with_state(panel, |state| state.window_state.get_visible_window()).unwrap_or_default();
    let computed = place_window_around_element_rect(panel, window, container_bounds, alignment, offset);
    with_state(panel, |state| {
        state.window_state.allow_window_shift_on_estimation_error_correction = true;
        state.viewport_behavior.reset();
    });
    Some(computed)
}

/// `GenerateAnchorForItem` (`:1428-1475`) without grouping: the item's container generated as
/// the only valid one at its estimated bounds, then corrected for estimation errors.
fn generate_anchor_for_item(panel: &Strong<DependencyObject>, item_index: i32, container_reference: EstimationReference) {
    let Some((measure_size, container_rect)) = with_state(panel, |state| {
        let window = state.window_state.get_realization_window();
        (
            state.strategy.get_element_measure_size(item_index, window),
            state
                .strategy
                .estimate_element_bounds(item_index, EstimationReference::default(), container_reference, window),
        )
    }) else {
        return;
    };
    let _ = measure_size;
    let Some(container) = iicg2::generate_container_at_index(panel, item_index) else {
        return;
    };
    container_mapper::place_in_valid_elements(panel, ElementType::ItemContainer, item_index, Some(&container));
    iicg2::prepare_container_via_items_host(panel, item_index, &container);
    set_bounds_for_element(panel, &container, container_rect);
    // The anchor must not land outside the valid bounds.
    correct_for_estimation_errors(panel, false);
}

/// `PlaceWindowAroundElementRect` (`:2754-2826`).
pub(crate) fn place_window_around_element_rect(
    panel: &DependencyObject,
    source_window_rect: RectF,
    element_rect_to_align_to: RectF,
    alignment: ScrollIntoViewAlignment,
    offset: f64,
) -> RectF {
    let orientation = direction(panel);
    let mut result = source_window_rect;
    let source_point = get_rect_point_v(orientation, source_window_rect);
    let source_size = get_rect_size_v(orientation, source_window_rect);
    let element_point = get_rect_point_v(orientation, element_rect_to_align_to);
    let element_size = get_rect_size_v(orientation, element_rect_to_align_to);
    let point = rect_point_v(orientation, &mut result);
    match alignment {
        ScrollIntoViewAlignment::Leading => *point = element_point,
        ScrollIntoViewAlignment::Default => {
            // The far edge first; then the near edge if that pushed it out.
            if source_point + source_size < element_point + element_size {
                *point = element_point + element_size - source_size;
            }
            if element_point < *point {
                *point = element_point;
            }
        }
    }
    *point += offset as f32;
    result
}

/// `RecycleAllContainersAndHeaders` (`:2828-2906`) without grouping: the focused container moves
/// to the focused slot and containers the host refuses to recycle are pinned first, so they
/// survive.
pub(crate) fn recycle_all_containers_and_headers(panel: &Strong<DependencyObject>) {
    let host = items_host(panel);
    let valid: Vec<(i32, Option<Strong<DependencyObject>>)> = with_state(panel, |state| {
        let cm = &state.container_manager;
        (0..cm.get_valid_container_count())
            .map(|valid_index| {
                let data_index = cm.get_item_index_from_valid_index(valid_index);
                let protected = cm.get_is_index_pinned(ElementType::ItemContainer, data_index)
                    || cm.get_is_index_focused(ElementType::ItemContainer, data_index);
                (data_index, if protected { None } else { cm.get_container_at_valid_index(valid_index) })
            })
            .collect()
    })
    .unwrap_or_default();
    for (data_index, element) in valid {
        let Some(element) = element else {
            continue;
        };
        if cache_manager::is_focused_child(panel, &element) {
            if with_state(panel, |state| state.container_manager.has_focused_container()).unwrap_or(false) {
                // A stored focused container from a scroll into view that never got focus.
                iicg2::release_stored_focused_container(panel);
            }
            container_mapper::set_focused_container(panel, data_index, Some(&element));
        } else if host
            .as_ref()
            .is_some_and(|host| !crate::items_control::ItemsControl::can_recycle_container(host, &element))
        {
            with_state(panel, |state| {
                state
                    .container_manager
                    .register_pinned_element(ElementType::ItemContainer, data_index, &element);
            });
        }
    }
    iicg2::recycle_all_containers(panel);
    container_mapper::remove_all_valid_containers(panel);
    container_mapper::remove_all_valid_elements(panel, ElementType::GroupHeader);
    reset_cache_buffers(panel);
    set_index_properties(panel, [-1, -1, -1, -1]);
}

/// `CanIncreaseCacheLength` (`:2908-2991`): check 4 (no cache work in a high-priority frame,
/// i.e. a layout requested by input) is the scroll-requested measure; see the module header
/// for the others.
pub(crate) fn can_increase_cache_length(panel: &DependencyObject) -> bool {
    !with_state(panel, |state| state.window_state.scroll_requested_measure).unwrap_or(false)
}

/// `IsBuildTreeSuspendedImpl` (`:2993-2997`).
pub(crate) fn is_build_tree_suspended(panel: &DependencyObject) -> bool {
    crate::ui_element::is_collapsed(panel)
}

/// Registers `BuildTreeImpl` with the dispatcher (`BuildTreeService::RegisterWork`).
fn register_build_tree_work(panel: &DependencyObject) {
    let Some(link) = with_state(panel, |state| {
        if state.is_registered_for_callbacks {
            None
        } else {
            Some(state.link)
        }
    })
    .flatten() else {
        return;
    };
    let queued = DispatcherQueue::get_for_current_thread()
        .is_some_and(|queue| queue.try_enqueue(DispatcherQueuePriority::Normal, build_tree, link_ctx(link)));
    with_state(panel, |state| state.is_registered_for_callbacks = queued);
}

/// `BuildTreeImpl` (`:2999-3052`): while the cache has not reached its potential, invalidate
/// measure so the next measure inflates it; keep the work registered while work is left.
extern "C" fn build_tree(ctx: *mut c_void) {
    let Some(panel) = panel_for(ctx) else {
        return;
    };
    with_state(&panel, |state| state.is_registered_for_callbacks = false);
    if is_build_tree_suspended(&panel) {
        return;
    }
    let measure_dirty = panel.with_layout_storage::<LayoutStorage, _>(|state| state.measure_dirty);
    let work_left = if measure_dirty {
        // The next measure re-evaluates and registers work if the cache must grow.
        false
    } else {
        let reached = with_state(&panel, |state| state.window_state.cache_potential_reached).unwrap_or(true);
        if !reached && can_increase_cache_length(&panel) {
            UIElement::invalidate_measure(&panel);
        }
        !reached && crate::live_tree::is_live(&panel)
    };
    if work_left {
        register_build_tree_work(&panel);
    }
}
