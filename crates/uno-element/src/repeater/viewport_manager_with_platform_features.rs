//! `ViewportManagerWithPlatformFeatures`: the `ItemsRepeater` helper that turns the repeater's
//! effective viewport into the visible and realization windows its layout virtualises against
//! (LAYT-04, D-07).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ViewportManagerWithPlatformFeatures.cpp
//!   winui@14364e6c src/controls/dev/Repeater/ViewportManagerWithPlatformFeatures.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/ViewportManagerWithPlatformFeatures.mux.cs
//!
//! The manager lives in the repeater's class data ([`ViewportManagerState`]); every entry point
//! takes the repeater, reads or updates the state in one short borrow, and calls out
//! (`InvalidateMeasure`, element property writes, subscriptions) only after the borrow ends
//! (ADR 0003). What is ported:
//!
//! - **Viewport.** `EnsureScroller` (`:797-829`) subscribes to the repeater's
//!   `FrameworkElement.EffectiveViewportChanged` (07-14) even when no `IScrollAnchorProvider`
//!   ancestor exists, as WinUI does for a repeater hosted in a Popup (RESEARCH Pitfall 5).
//!   `OnEffectiveViewportChanged`/`UpdateViewport` (`:750-872`) store the effective viewport
//!   as the visible window and invalidate measure when it moves by more than 0.01 px.
//! - **Windows.** `GetLayoutVisibleWindow` (`:109-135`) and `GetLayoutRealizationWindow`
//!   (`:137-149`): with a scroller the visible window is shifted by the layout extent and the
//!   pending shifts and inflated by the cache buffer; without one it is the effective viewport.
//! - **Cache buffer.** `HorizontalCacheLength`/`VerticalCacheLength` (`:76-94`), the
//!   per-arrange 40 px growth up to `cacheLength * viewport / 2` per side (`:449-478`), and the
//!   dispatcher-queued `RegisterCacheBuildWork` (`:969-997`) that re-measures as it grows.
//! - **Extent and shifts.** `SetLayoutExtent` (`:202-249`) and the `LayoutUpdated` fallback
//!   (`:481-509`) for an expected viewport shift that never arrives.
//! - **Anchors.** `OnMakeAnchor` (`:511-526`), `SuggestedAnchor` (`:25-74`), the
//!   prepared -> arranged -> `CanBeScrollAnchor` registration pipeline (`:337-382`,
//!   `:917-967`), `OnBringIntoViewRequested` (`:528-564`) and its
//!   `CompositionTarget.Rendering` reset (`:584-622`, 07-11 `add_rendering_handler`).
//!
//! - **Scroll anchor provider (07-30).** `EnsureScroller` walks the visual parents for an
//!   `IScrollAnchorProvider` (the managed `ScrollViewer`). `SuggestedAnchor` falls back to the
//!   provider's `CurrentAnchor`, mapped to the repeater's direct child. `CanBeScrollAnchor`
//!   changes register/unregister the element with the nearest provider
//!   (`CUIElement::UpdateAnchorCandidateOnParentScrollProvider`, uielement.cpp:934); entering
//!   and leaving the live tree does the same. `HasScroller()` is true once a ScrollViewer
//!   ancestor exists, so the cache buffer grows.
//!
//! Deviations:
//!
//! - **ScrollPresenter anticipation.** WinUI's `ScrollStarting`/`ZoomStarting` anticipation
//!   (`:650-748`) has nothing to subscribe to: ScrollPresenter is not ported (D-01, D-19). The
//!   `ScrollViewer.ViewChanging`/`ViewChanged` subscriptions (`:980-981`) are debug tracing in
//!   WinUI and have no behavioural counterpart.
//! - **Invalid cache length.** WinUI throws `hresult_invalid_argument` for a negative, infinite
//!   or NaN cache length (`:909-915`); the port keeps the previous maximum.
//! - **Bring-into-view target outside the repeater.** WinUI throws `E_FAIL`
//!   (`GetImmediateChildOfRepeater`, `:566-582`); the port leaves the candidates unchanged.

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_UIELEMENT_CANBESCROLLANCHOR;
use uno_props::events::{HandlerToken, RoutedEventArgs};
use uno_props::{DependencyObject, Value};
use uno_types::{PointF, RectF};

use crate::composition_target::{RenderingToken, add_rendering_handler, remove_rendering_handler};
use crate::framework_element::FrameworkElement;
use crate::scrolling::IScrollAnchorProvider;
use crate::repeater::items_repeater::{
    CLEARED_ELEMENTS_ARRANGE_POSITION, link_ctx, repeater_for, with_repeater_data,
};
use crate::repeater::view_manager;
use crate::routed_event_args::{BringIntoViewRequestedEventArgs, EffectiveViewportChangedEventArgs};
use crate::ui_element::UIElement;
use crate::visual_tree_helper::VisualTreeHelper;

/// Pixel delta by which the cache buffer grows on each side per arrange
/// (`CacheBufferPerSideInflationPixelDelta`, `:15`).
const CACHE_BUFFER_PER_SIDE_INFLATION_PIXEL_DELTA: f64 = 40.0;

/// The manager's fields (ViewportManagerWithPlatformFeatures.h:88-139).
pub(crate) struct ViewportManagerState {
    ensured_scroller: bool,
    scroller: Option<Weak<DependencyObject>>,
    prepared_elements: Vec<Weak<DependencyObject>>,
    prepared_and_arranged_elements: Vec<Weak<DependencyObject>>,
    make_anchor_element: Option<Weak<DependencyObject>>,
    /// Only valid while `make_anchor_element` is set.
    is_anchor_outside_realized_range: bool,
    skip_scroll_anchor_registrations_during_next_measure_pass: bool,
    skip_scroll_anchor_registrations_during_next_arrange_pass: bool,
    cache_build_action_outstanding: bool,
    last_layout_realization_window: RectF,
    visible_window: RectF,
    layout_extent: RectF,
    /// The shift expected from the layout.
    expected_viewport_shift: PointF,
    /// The shift not yet accounted for (the scroller may be unable to perform it).
    pending_viewport_shift: PointF,
    /// A shift no scroller can perform, faked to the layout by this manager.
    unshiftable_shift: PointF,
    maximum_horizontal_cache_length: f64,
    maximum_vertical_cache_length: f64,
    horizontal_cache_buffer_per_side: f64,
    vertical_cache_buffer_per_side: f64,
    is_bring_into_view_in_progress: bool,
    /// A non-virtualizing layout needs no viewport tracking.
    managing_viewport_disabled: bool,
    effective_viewport_changed_token: Option<HandlerToken>,
    layout_updated_token: Option<HandlerToken>,
    rendering_token: Option<RenderingToken>,
}

impl Default for ViewportManagerState {
    fn default() -> Self {
        ViewportManagerState {
            ensured_scroller: false,
            scroller: None,
            prepared_elements: Vec::new(),
            prepared_and_arranged_elements: Vec::new(),
            make_anchor_element: None,
            is_anchor_outside_realized_range: false,
            skip_scroll_anchor_registrations_during_next_measure_pass: false,
            skip_scroll_anchor_registrations_during_next_arrange_pass: false,
            cache_build_action_outstanding: false,
            last_layout_realization_window: RectF::default(),
            visible_window: RectF::default(),
            layout_extent: RectF::default(),
            expected_viewport_shift: PointF::default(),
            pending_viewport_shift: PointF::default(),
            unshiftable_shift: PointF::default(),
            maximum_horizontal_cache_length: 2.0,
            maximum_vertical_cache_length: 2.0,
            horizontal_cache_buffer_per_side: 0.0,
            vertical_cache_buffer_per_side: 0.0,
            is_bring_into_view_in_progress: false,
            managing_viewport_disabled: false,
            effective_viewport_changed_token: None,
            layout_updated_token: None,
            rendering_token: None,
        }
    }
}

impl ViewportManagerState {
    fn has_scroller(&self) -> bool {
        self.scroller.as_ref().is_some_and(|s| s.upgrade().is_some())
    }

    pub(super) fn make_anchor(&self) -> Option<Strong<DependencyObject>> {
        self.make_anchor_element.as_ref().and_then(Weak::upgrade)
    }

    /// `GetLayoutVisibleWindow` (`:109-135`).
    fn layout_visible_window(&self) -> RectF {
        let mut visible_window = self.visible_window;
        if self.make_anchor().is_some() && self.is_anchor_outside_realized_range {
            // The anchor is not laid out yet: protect it from recycling with a window at the
            // origin until layout settles the layout origin.
            visible_window.x = 0.0;
            visible_window.y = 0.0;
        } else if self.has_scroller() {
            visible_window.x +=
                self.layout_extent.x + self.expected_viewport_shift.x + self.unshiftable_shift.x;
            visible_window.y +=
                self.layout_extent.y + self.expected_viewport_shift.y + self.unshiftable_shift.y;
        }
        visible_window
    }

    /// `GetLayoutRealizationWindow` (`:137-149`).
    fn layout_realization_window(&self) -> RectF {
        let mut realization_window = self.layout_visible_window();
        if self.has_scroller() {
            let h = self.horizontal_cache_buffer_per_side as f32;
            let v = self.vertical_cache_buffer_per_side as f32;
            realization_window.x -= h;
            realization_window.y -= v;
            realization_window.width += h * 2.0;
            realization_window.height += v * 2.0;
        }
        realization_window
    }

    /// `ResetCacheBuffer` (`:881-907`): returns whether cache build work must be registered.
    fn reset_cache_buffer(&mut self, register_cache_build_work: bool) -> bool {
        self.horizontal_cache_buffer_per_side = 0.0;
        self.vertical_cache_buffer_per_side = 0.0;
        !self.managing_viewport_disabled && register_cache_build_work
    }
}

fn with_vm<R>(repeater: &DependencyObject, f: impl FnOnce(&mut ViewportManagerState) -> R) -> Option<R> {
    with_repeater_data(repeater, |data| f(&mut data.viewport))
}

fn link_of(repeater: &DependencyObject) -> u64 {
    with_repeater_data(repeater, |data| data.link).unwrap_or(0)
}

/// `SuggestedAnchor` (`:25-74`): the element made the anchor by `GetOrCreateElement` wins;
/// otherwise the scroller's current anchor, mapped to the repeater's child that contains it.
pub(crate) fn suggested_anchor(repeater: &DependencyObject) -> Option<Strong<DependencyObject>> {
    if let Some(anchor) = with_vm(repeater, |vm| vm.make_anchor()).flatten() {
        return Some(anchor);
    }
    let scroller = with_vm(repeater, |vm| vm.scroller.as_ref().and_then(Weak::upgrade)).flatten()?;
    let anchor = IScrollAnchorProvider::current_anchor(&scroller)?;
    // In case of nested ItemsRepeaters the anchor may not be a direct child: walk up from it to
    // the child of this repeater.
    let mut child = anchor;
    let mut parent = VisualTreeHelper::get_parent(&child);
    while let Some(current) = parent {
        if std::ptr::eq(&*current, repeater) {
            return Some(child);
        }
        parent = VisualTreeHelper::get_parent(&current);
        child = current;
    }
    None
}

/// `GetLayoutVisibleWindow`, the context's `VisibleRect`.
pub(crate) fn layout_visible_window(repeater: &DependencyObject) -> RectF {
    with_vm(repeater, |vm| vm.layout_visible_window()).unwrap_or_default()
}

/// `GetLayoutRealizationWindow`, the context's `RealizationRect`.
pub(crate) fn layout_realization_window(repeater: &DependencyObject) -> RectF {
    with_vm(repeater, |vm| vm.layout_realization_window()).unwrap_or_default()
}

/// `GetLayoutExtent`.
pub(crate) fn layout_extent(repeater: &DependencyObject) -> RectF {
    with_vm(repeater, |vm| vm.layout_extent).unwrap_or_default()
}

fn valid_cache_length(value: f64) -> bool {
    value >= 0.0 && value.is_finite()
}

/// `HorizontalCacheLength(value)` (`:76-84`).
pub(crate) fn set_horizontal_cache_length(repeater: &Strong<DependencyObject>, value: f64) {
    let register = with_vm(repeater, |vm| {
        if vm.maximum_horizontal_cache_length != value && valid_cache_length(value) {
            vm.maximum_horizontal_cache_length = value;
            vm.reset_cache_buffer(true)
        } else {
            false
        }
    })
    .unwrap_or(false);
    if register {
        register_cache_build_work(repeater);
    }
}

/// `VerticalCacheLength(value)` (`:86-94`).
pub(crate) fn set_vertical_cache_length(repeater: &Strong<DependencyObject>, value: f64) {
    let register = with_vm(repeater, |vm| {
        if vm.maximum_vertical_cache_length != value && valid_cache_length(value) {
            vm.maximum_vertical_cache_length = value;
            vm.reset_cache_buffer(true)
        } else {
            false
        }
    })
    .unwrap_or(false);
    if register {
        register_cache_build_work(repeater);
    }
}

/// `SetLayoutExtent` (`:202-249`).
pub(crate) fn set_layout_extent(repeater: &Strong<DependencyObject>, layout_extent: RectF) {
    let (subscribe_layout_updated, scroller) = with_vm(repeater, |vm| {
        vm.expected_viewport_shift.x += vm.layout_extent.x - layout_extent.x;
        vm.expected_viewport_shift.y += vm.layout_extent.y - layout_extent.y;
        // Viewport imprecisions up to 1 px are tolerated to avoid invalidating layout too much.
        let expecting_shift =
            vm.expected_viewport_shift.x.abs() > 1.0 || vm.expected_viewport_shift.y.abs() > 1.0;
        // A shift the scroller cannot perform would never come back as an effective
        // viewport: LayoutUpdated catches that case for this pass.
        let subscribe = expecting_shift && vm.layout_updated_token.is_none();
        vm.layout_extent = layout_extent;
        vm.pending_viewport_shift = vm.expected_viewport_shift;
        (subscribe, vm.scroller.as_ref().and_then(Weak::upgrade))
    })
    .unwrap_or((false, None));
    if subscribe_layout_updated {
        let token = UIElement::add_framework_handler(
            repeater,
            FrameworkElement::LAYOUT_UPDATED,
            on_layout_updated,
            link_ctx(link_of(repeater)),
            None,
            false,
        );
        with_vm(repeater, |vm| vm.layout_updated_token = Some(token));
    }
    // A new extent: the scroller must run its arrange to track the anchor.
    if let Some(scroller) = scroller {
        UIElement::invalidate_arrange(&scroller);
    }
}

/// `OnLayoutChanged(isVirtualizing)` (`:313-335`).
pub(crate) fn on_layout_changed(repeater: &Strong<DependencyObject>, is_virtualizing: bool) {
    let (revoke, subscribe) = with_vm(repeater, |vm| {
        vm.managing_viewport_disabled = !is_virtualizing;
        vm.layout_extent = RectF::default();
        vm.expected_viewport_shift = PointF::default();
        vm.pending_viewport_shift = PointF::default();
        let revoke = if vm.managing_viewport_disabled {
            vm.effective_viewport_changed_token.take()
        } else {
            None
        };
        let subscribe = !vm.managing_viewport_disabled && vm.effective_viewport_changed_token.is_none();
        (revoke, subscribe)
    })
    .unwrap_or((None, false));
    if let Some(token) = revoke {
        UIElement::remove_handler(repeater, token);
    }
    if subscribe {
        subscribe_effective_viewport(repeater);
    }
    let register = with_vm(repeater, |vm| {
        vm.unshiftable_shift = PointF::default();
        vm.reset_cache_buffer(true)
    })
    .unwrap_or(false);
    if register {
        register_cache_build_work(repeater);
    }
}

fn subscribe_effective_viewport(repeater: &Strong<DependencyObject>) {
    let token = UIElement::add_framework_handler(
        repeater,
        FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED,
        on_effective_viewport_changed,
        link_ctx(link_of(repeater)),
        None,
        false,
    );
    with_vm(repeater, |vm| vm.effective_viewport_changed_token = Some(token));
}

fn same(element: &Weak<DependencyObject>, other: &DependencyObject) -> bool {
    element
        .upgrade()
        .is_some_and(|element| std::ptr::eq(&*element, other))
}

/// `OnElementPrepared` (`:337-352`): a new element becomes an anchor candidate only after it
/// has been arranged once.
pub(crate) fn on_element_prepared(repeater: &DependencyObject, element: &Strong<DependencyObject>) {
    with_vm(repeater, |vm| {
        if !vm.prepared_elements.iter().any(|e| same(e, element)) {
            vm.prepared_elements.push(element.downgrade());
        }
    });
}

/// `OnElementCleared` (`:354-382`).
pub(crate) fn on_element_cleared(repeater: &DependencyObject, element: &Strong<DependencyObject>) {
    with_vm(repeater, |vm| {
        if let Some(position) = vm.prepared_elements.iter().position(|e| same(e, element)) {
            vm.prepared_elements.remove(position);
        }
        if let Some(position) = vm
            .prepared_and_arranged_elements
            .iter()
            .position(|e| same(e, element))
        {
            vm.prepared_and_arranged_elements.remove(position);
        }
    });
    if can_be_scroll_anchor(element) {
        // Unregister the element as an anchor candidate since it was declared as one.
        set_can_be_scroll_anchor(element, false);
    }
}

fn can_be_scroll_anchor(element: &DependencyObject) -> bool {
    matches!(
        element.get_value(PropertyIndex(PROP_UIELEMENT_CANBESCROLLANCHOR)),
        Value::Bool(true)
    )
}

fn set_can_be_scroll_anchor(element: &DependencyObject, value: bool) {
    let _ = element.set_value(PropertyIndex(PROP_UIELEMENT_CANBESCROLLANCHOR), Value::Bool(value));
}

thread_local! {
    /// The provider each element last registered with (`UIElement._registeredScrollAnchorProvider`,
    /// Uno `UIElement.mux.cs:1975`), so an element can unregister even after its parent link
    /// was cleared.
    // ponytail: linear scan with dead-entry pruning; key by element id if candidate counts grow.
    static REGISTERED_PROVIDERS: RefCell<Vec<(Weak<DependencyObject>, Weak<DependencyObject>)>> =
        const { RefCell::new(Vec::new()) };
}

/// `CUIElement::UpdateAnchorCandidateOnParentScrollProvider` (uielement.cpp:934): registers or
/// unregisters `element` as an anchor candidate with the nearest `IScrollAnchorProvider`
/// ancestor. Called when `CanBeScrollAnchor` flips and when an element enters or leaves the
/// live tree with the property set.
pub(crate) fn update_anchor_candidate_on_parent_scroll_provider(
    element: &Strong<DependencyObject>,
    add: bool,
) {
    let provider = if add {
        find_nearest_scroll_anchor_provider(element)
    } else {
        REGISTERED_PROVIDERS.with(|registered| {
            registered
                .borrow()
                .iter()
                .find(|(candidate, _)| candidate.upgrade().is_some_and(|c| c.ptr_eq(element)))
                .and_then(|(_, provider)| provider.upgrade())
        })
        .or_else(|| find_nearest_scroll_anchor_provider(element))
    };
    let Some(provider) = provider else {
        return;
    };
    if add {
        IScrollAnchorProvider::register_anchor_candidate(&provider, element);
        REGISTERED_PROVIDERS.with(|registered| {
            let mut registered = registered.borrow_mut();
            registered.retain(|(candidate, _)| candidate.upgrade().is_some());
            registered.push((element.downgrade(), provider.downgrade()));
        });
    } else {
        IScrollAnchorProvider::unregister_anchor_candidate(&provider, element);
        REGISTERED_PROVIDERS.with(|registered| {
            registered
                .borrow_mut()
                .retain(|(candidate, _)| !candidate.upgrade().is_some_and(|c| c.ptr_eq(element)));
        });
    }
}

fn find_nearest_scroll_anchor_provider(
    element: &DependencyObject,
) -> Option<Strong<DependencyObject>> {
    let mut current = VisualTreeHelper::get_parent(element);
    while let Some(parent) = current {
        if IScrollAnchorProvider::is_implemented_by(&parent) {
            return Some(parent);
        }
        current = VisualTreeHelper::get_parent(&parent);
    }
    None
}

/// `UIElement.EnterImpl` (uielement.cpp:1485) anchor registration: an entering element that
/// can be a scroll anchor registers with its provider.
pub(crate) fn on_element_entering_live_tree(element: &Strong<DependencyObject>) {
    if can_be_scroll_anchor(element) {
        update_anchor_candidate_on_parent_scroll_provider(element, true);
    }
}

/// `UIElement.LeaveImpl` (uielement.cpp:1625) anchor unregistration.
pub(crate) fn on_element_leaving_live_tree(element: &Strong<DependencyObject>) {
    if can_be_scroll_anchor(element) {
        update_anchor_candidate_on_parent_scroll_provider(element, false);
    }
}

fn rects_intersect(a: RectF, b: RectF) -> bool {
    // `SharedHelpers::DoRectsIntersect`: touching edges intersect.
    !(b.x > a.x + a.width || b.x + b.width < a.x || b.y > a.y + a.height || b.y + b.height < a.y)
}

/// `OnOwnerMeasuring` (`:384-420`).
pub(crate) fn on_owner_measuring(repeater: &Strong<DependencyObject>) {
    // Registering for the effective viewport during arrange would not raise it (WinUI bug
    // 17411076), so the scroller is ensured from measure.
    ensure_scroller(repeater);

    let register_candidates = with_vm(repeater, |vm| {
        let current = vm.layout_realization_window();
        let last = vm.last_layout_realization_window;
        if (vm.horizontal_cache_buffer_per_side != 0.0 || vm.vertical_cache_buffer_per_side != 0.0)
            && (last.width <= 0.0
                || last.height <= 0.0
                || current.width <= 0.0
                || current.height <= 0.0
                || !rects_intersect(last, current))
        {
            // Two consecutive measures use disconnected windows: regrow the cache from scratch.
            vm.reset_cache_buffer(false);
        }
        vm.last_layout_realization_window = current;

        if vm.skip_scroll_anchor_registrations_during_next_measure_pass {
            vm.skip_scroll_anchor_registrations_during_next_measure_pass = false;
            Vec::new()
        } else if !vm.skip_scroll_anchor_registrations_during_next_arrange_pass {
            std::mem::take(&mut vm.prepared_and_arranged_elements)
        } else {
            Vec::new()
        }
    })
    .unwrap_or_default();
    register_as_scroll_anchor_candidates(repeater, &register_candidates);
}

/// `RegisterPreparedAndArrangedElementsAsScrollAnchorCandidates` (`:942-967`).
fn register_as_scroll_anchor_candidates(repeater: &DependencyObject, candidates: &[Weak<DependencyObject>]) {
    for candidate in candidates.iter().filter_map(Weak::upgrade) {
        if can_be_scroll_anchor(&candidate) {
            continue;
        }
        let held = view_manager::try_get_virtualization_info(repeater, &candidate)
            .is_some_and(|info| info.is_realized() && info.is_held_by_layout());
        if held {
            set_can_be_scroll_anchor(&candidate, true);
        }
    }
}

/// `OnOwnerArranged` (`:422-479`).
pub(crate) fn on_owner_arranged(repeater: &Strong<DependencyObject>) {
    let register = with_vm(repeater, |vm| {
        if !vm.skip_scroll_anchor_registrations_during_next_measure_pass {
            if vm.skip_scroll_anchor_registrations_during_next_arrange_pass {
                vm.skip_scroll_anchor_registrations_during_next_arrange_pass = false;
            } else {
                // `RegisterPreparedElementsAsArranged` (`:917-940`).
                let prepared = std::mem::take(&mut vm.prepared_elements);
                for element in prepared {
                    let known = element.upgrade().is_some_and(|e| {
                        vm.prepared_and_arranged_elements.iter().any(|a| same(a, &e))
                    });
                    if !known {
                        vm.prepared_and_arranged_elements.push(element);
                    }
                }
            }
        }

        vm.expected_viewport_shift = PointF::default();

        if vm.managing_viewport_disabled || !vm.has_scroller() {
            return false;
        }
        let maximum_horizontal =
            vm.maximum_horizontal_cache_length * vm.visible_window.width as f64 / 2.0;
        let maximum_vertical = vm.maximum_vertical_cache_length * vm.visible_window.height as f64 / 2.0;
        let continue_building_cache = vm.horizontal_cache_buffer_per_side < maximum_horizontal
            || vm.vertical_cache_buffer_per_side < maximum_vertical;
        if continue_building_cache {
            vm.horizontal_cache_buffer_per_side = (vm.horizontal_cache_buffer_per_side
                + CACHE_BUFFER_PER_SIDE_INFLATION_PIXEL_DELTA)
                .min(maximum_horizontal);
            vm.vertical_cache_buffer_per_side = (vm.vertical_cache_buffer_per_side
                + CACHE_BUFFER_PER_SIDE_INFLATION_PIXEL_DELTA)
                .min(maximum_vertical);
            // The buffer grows at the end of arrange, so work is registered even when it just
            // reached its potential.
        }
        continue_building_cache
    })
    .unwrap_or(false);
    if register {
        register_cache_build_work(repeater);
    }
}

/// `OnLayoutUpdated` (`:481-509`): an expected shift that never came is assumed unshiftable.
extern "C" fn on_layout_updated(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(repeater) = repeater_for(ctx) else {
        return;
    };
    let token = with_vm(&repeater, |vm| vm.layout_updated_token.take()).flatten();
    if let Some(token) = token {
        UIElement::remove_handler(&repeater, token);
    }
    let invalidate = with_vm(&repeater, |vm| {
        if vm.managing_viewport_disabled {
            return false;
        }
        let pending = vm.pending_viewport_shift;
        if pending.x != 0.0 || pending.y != 0.0 {
            vm.unshiftable_shift.x += pending.x;
            vm.unshiftable_shift.y += pending.y;
            vm.pending_viewport_shift = PointF::default();
            vm.expected_viewport_shift = PointF::default();
            true
        } else {
            false
        }
    })
    .unwrap_or(false);
    if invalidate {
        try_invalidate_measure(&repeater);
    }
}

/// `OnMakeAnchor(anchor, isAnchorOutsideRealizedRange)` (`:511-526`).
pub(crate) fn on_make_anchor(
    repeater: &DependencyObject,
    anchor: Option<&Strong<DependencyObject>>,
    is_anchor_outside_realized_range: bool,
) {
    with_vm(repeater, |vm| {
        vm.make_anchor_element = anchor.map(Strong::downgrade);
        vm.is_anchor_outside_realized_range = is_anchor_outside_realized_range;
    });
}

/// `OnBringIntoViewRequested(args)` (`:528-564`): only the brought-in child may be the anchor
/// until the next frame renders.
pub(crate) fn on_bring_into_view_requested(repeater: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    let (disabled, outside) = with_vm(repeater, |vm| {
        (vm.managing_viewport_disabled, vm.is_anchor_outside_realized_range)
    })
    .unwrap_or((true, false));
    if disabled {
        return;
    }
    let Some(payload) = args.payload_mut::<BringIntoViewRequestedEventArgs>() else {
        return;
    };
    // A disconnected anchor is not animated: the blank space would show.
    if outside {
        payload.animation_desired = false;
    }
    let target = payload.target_element.clone();
    let Some(target_child) = immediate_child_of_repeater(repeater, &target) else {
        return;
    };
    unregister_scroll_anchor_candidates(repeater, Some(&target_child), false);

    let link = link_of(repeater);
    let register = with_vm(repeater, |vm| {
        vm.is_bring_into_view_in_progress = true;
        vm.rendering_token.is_none()
    })
    .unwrap_or(false);
    if register {
        let token = add_rendering_handler(on_composition_target_rendering, link as usize);
        with_vm(repeater, |vm| vm.rendering_token = Some(token));
    }
}

/// `GetImmediateChildOfRepeater` (`:566-582`).
fn immediate_child_of_repeater(
    repeater: &DependencyObject,
    descendant: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    let mut target_child = descendant.clone();
    let mut parent = VisualTreeHelper::get_parent(descendant);
    while let Some(current) = parent {
        if std::ptr::eq(&*current, repeater) {
            return Some(target_child);
        }
        parent = VisualTreeHelper::get_parent(&current);
        target_child = current;
    }
    None
}

/// `OnCompositionTargetRendering` (`:584-622`): the bring-into-view is done, so the anchor
/// provider may pick any held child again.
fn on_composition_target_rendering(ctx: usize, _rendering_time_ns: u64) {
    let Some(repeater) = repeater_for(link_ctx(ctx as u64)) else {
        return;
    };
    let (token, invalidate) = with_vm(&repeater, |vm| {
        let token = vm.rendering_token.take();
        vm.is_bring_into_view_in_progress = false;
        let mut invalidate = false;
        if vm.make_anchor_element.take().is_some() && vm.is_anchor_outside_realized_range {
            vm.is_anchor_outside_realized_range = false;
            // The anchor was held at the window origin during the bring-into-view; its final
            // position may need different items.
            invalidate = true;
        }
        (token, invalidate)
    })
    .unwrap_or((None, false));
    if let Some(token) = token {
        remove_rendering_handler(token);
    }
    if invalidate {
        try_invalidate_measure(&repeater);
    }
    for child in view_manager::all_children(&repeater) {
        if can_be_scroll_anchor(&child) {
            continue;
        }
        let held = view_manager::try_get_virtualization_info(&repeater, &child)
            .is_some_and(|info| info.is_realized() && info.is_held_by_layout());
        if held {
            set_can_be_scroll_anchor(&child, true);
        }
    }
}

/// `ResetScrollers` (`:624-633`).
pub(crate) fn reset_scrollers(repeater: &Strong<DependencyObject>) {
    let token = with_vm(repeater, |vm| {
        vm.scroller = None;
        vm.skip_scroll_anchor_registrations_during_next_measure_pass = false;
        vm.skip_scroll_anchor_registrations_during_next_arrange_pass = false;
        vm.ensured_scroller = false;
        vm.is_anchor_outside_realized_range = false;
        vm.expected_viewport_shift = PointF::default();
        vm.pending_viewport_shift = PointF::default();
        vm.unshiftable_shift = PointF::default();
        vm.effective_viewport_changed_token.take()
    })
    .flatten();
    if let Some(token) = token {
        UIElement::remove_handler(repeater, token);
    }
}

/// `ResetLayoutRealizationWindowCacheBuffer` (`:874-879`).
pub(crate) fn reset_layout_realization_window_cache_buffer(repeater: &DependencyObject) {
    with_vm(repeater, |vm| vm.reset_cache_buffer(false));
}

/// `OnCacheBuildActionCompleted` (`:635-648`), run from the dispatcher queue.
extern "C" fn on_cache_build_action_completed(ctx: *mut c_void) {
    let Some(repeater) = repeater_for(ctx) else {
        return;
    };
    let invalidate = with_vm(&repeater, |vm| {
        vm.cache_build_action_outstanding = false;
        !vm.managing_viewport_disabled
    })
    .unwrap_or(false);
    if invalidate {
        UIElement::invalidate_measure(&repeater);
    }
}

/// `OnEffectiveViewportChanged` (`:750-795`).
extern "C" fn on_effective_viewport_changed(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(repeater) = repeater_for(ctx) else {
        return;
    };
    let Some(payload) = args.payload::<EffectiveViewportChangedEventArgs>().copied() else {
        return;
    };
    let viewport = payload.effective_viewport;
    let effective_viewport = RectF {
        x: viewport.x as f32,
        y: viewport.y as f32,
        width: viewport.width as f32,
        height: viewport.height as f32,
    };
    let invalidated_measure = update_viewport(&repeater, effective_viewport);
    let (invalidate_measure, token) = with_vm(&repeater, |vm| {
        let mut invalidate = false;
        if vm.pending_viewport_shift != PointF::default() {
            vm.pending_viewport_shift = PointF::default();
            invalidate = true;
        }
        if vm.unshiftable_shift != PointF::default() {
            vm.unshiftable_shift = PointF::default();
            invalidate = true;
        }
        if vm.visible_window == RectF::default() && vm.layout_extent != RectF::default() {
            // We got cleared.
            vm.layout_extent = RectF::default();
            invalidate = true;
        }
        // A new viewport: no need to wait for LayoutUpdated for the pending shift.
        (invalidate, vm.layout_updated_token.take())
    })
    .unwrap_or((false, None));
    if invalidate_measure && !invalidated_measure {
        try_invalidate_measure(&repeater);
    }
    if let Some(token) = token {
        UIElement::remove_handler(&repeater, token);
    }
}

/// Whether `element` implements `IScrollAnchorProvider` (the managed ScrollViewer).
fn is_scroll_anchor_provider(element: &DependencyObject) -> bool {
    IScrollAnchorProvider::is_implemented_by(element)
}

/// `EnsureScroller` (`:797-829`).
fn ensure_scroller(repeater: &Strong<DependencyObject>) {
    if with_vm(repeater, |vm| vm.ensured_scroller).unwrap_or(true) {
        return;
    }
    reset_scrollers(repeater);

    let mut parent = VisualTreeHelper::get_parent(repeater);
    let mut scroller = None;
    while let Some(current) = parent {
        if is_scroll_anchor_provider(&current) {
            scroller = Some(current.downgrade());
            break;
        }
        parent = VisualTreeHelper::get_parent(&current);
    }
    let subscribe = with_vm(repeater, |vm| {
        vm.scroller = scroller;
        vm.ensured_scroller = true;
        // A repeater in a Popup has no scroller but still gets EffectiveViewportChanged.
        !vm.managing_viewport_disabled
    })
    .unwrap_or(false);
    if subscribe {
        let previous = with_vm(repeater, |vm| vm.effective_viewport_changed_token.take()).flatten();
        if let Some(token) = previous {
            UIElement::remove_handler(repeater, token);
        }
        subscribe_effective_viewport(repeater);
    }
}

/// `UpdateViewport` (`:832-872`): returns whether the visible window changed and measure was
/// invalidated.
fn update_viewport(repeater: &Strong<DependencyObject>, effective_viewport: RectF) -> bool {
    let changed = with_vm(repeater, |vm| {
        if -effective_viewport.x <= CLEARED_ELEMENTS_ARRANGE_POSITION.x
            && -effective_viewport.y <= CLEARED_ELEMENTS_ARRANGE_POSITION.y
        {
            // We got cleared.
            vm.visible_window = RectF::default();
            false
        } else {
            const ROUNDING_TOLERANCE: f32 = 0.01;
            let current = vm.visible_window;
            if (current.x - effective_viewport.x).abs() > ROUNDING_TOLERANCE
                || (current.y - effective_viewport.y).abs() > ROUNDING_TOLERANCE
                || (current.width - effective_viewport.width).abs() > ROUNDING_TOLERANCE
                || (current.height - effective_viewport.height).abs() > ROUNDING_TOLERANCE
            {
                vm.visible_window = effective_viewport;
                true
            } else {
                false
            }
        }
    })
    .unwrap_or(false);
    if changed {
        try_invalidate_measure(repeater);
    }
    changed
}

/// `RegisterCacheBuildWork` (`:969-997`): queues `OnCacheBuildActionCompleted` once.
fn register_cache_build_work(repeater: &Strong<DependencyObject>) {
    if with_vm(repeater, |vm| vm.cache_build_action_outstanding).unwrap_or(true) {
        return;
    }
    let ctx = link_ctx(link_of(repeater));
    let queued = DispatcherQueue::get_for_current_thread().is_some_and(|queue| {
        queue.try_enqueue(DispatcherQueuePriority::Normal, on_cache_build_action_completed, ctx)
    });
    with_vm(repeater, |vm| vm.cache_build_action_outstanding = queued);
}

/// `TryInvalidateMeasure` (`:999-1011`): not with an invalid (empty) window.
fn try_invalidate_measure(repeater: &DependencyObject) {
    if with_vm(repeater, |vm| vm.visible_window != RectF::default()).unwrap_or(false) {
        UIElement::invalidate_measure(repeater);
    }
}

/// `UnregisterScrollAnchorCandidates(exceptionElement, registerAsPreparedAndArrangedElements)`
/// (`:1013-1029`).
fn unregister_scroll_anchor_candidates(
    repeater: &DependencyObject,
    exception_element: Option<&Strong<DependencyObject>>,
    register_as_prepared_and_arranged_elements: bool,
) {
    for child in view_manager::all_children(repeater) {
        let is_exception = exception_element.is_some_and(|e| e.ptr_eq(&child));
        if can_be_scroll_anchor(&child) && !is_exception {
            set_can_be_scroll_anchor(&child, false);
            if register_as_prepared_and_arranged_elements {
                with_vm(repeater, |vm| vm.prepared_and_arranged_elements.push(child.downgrade()));
            }
        }
    }
}
