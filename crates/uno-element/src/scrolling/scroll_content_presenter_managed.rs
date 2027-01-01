//! The managed scrolling half of `ScrollContentPresenter`: offsets set by input, the wheel,
//! touch and animated-scroll drivers, and the presenter-to-ScrollViewer notification (LAYT-05).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollContentPresenter/ScrollContentPresenter.Managed.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollContentPresenter/ScrollContentPresenter.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollContentPresenter/ScrollContentPresenter.mux.cs
//!
//! Uno's managed scroll engine is the one engine (D-01, deviation
//! `tracking/deviations/07-06-no-scroll-presenter.md`): WinUI scrolls through the closed
//! DirectManipulation component, which has no portable source. The WinUI layout half stays in
//! `scroll_content_presenter.rs` (`ScrollContentPresenter_Partial.cpp`); this module keeps the
//! managed state in that file's `ScrollState` and applies offsets through it: the content is
//! arranged at `-offset` where Uno moves the content visual's `AnchorPoint`
//! (`ScrollContentPresenter.Managed.cs:543-551`).
//!
//! Ported members:
//! - `Set` (`Managed.cs:321-451`): offsets validated against the ScrollViewer's
//!   `ScrollableWidth`/`ScrollableHeight` (the presenter's own extent minus viewport without a
//!   scroller) and measured from the target of a running animated scroll; a set that is not a
//!   wheel frame stops the wheel motion, one that is not touch stops the fling, and a change (or
//!   any touch or wheel frame) is applied and published.
//! - `ScrollByPixelDelta` (winui@14364e6c src/dxaml/xcp/dxaml/lib/ScrollViewer_Partial.cpp:6126):
//!   [`scroll_by_pixels`], the one path of a finger and its release, also for a panel that counts
//!   its offset in items.
//! - `Update` (`Managed.cs:491-636`): `DisableAnimation` or touch applies at once; otherwise the
//!   scroll animates on a quartic ease-out of 1.4 ms per physical pixel within [175, 475] ms
//!   (Uno's measurement of WinUI 1.8). Uno runs a composition `AnchorPoint` animation; here the
//!   animation is a `CompositionTarget.Rendering` frame driver that moves the layout offset, and
//!   reports offsets rounded and kept between its start and target, then the exact target as
//!   final. Uno's "keep a nearly finished animation to the same target" branch (:511-540) is
//!   not ported: a replacing set restarts from the drawn offset.
//! - `Updated`/`UpdateOffsets` (`Managed.cs:454-489`): `ScrollViewer.OnPresenterScrolled` is
//!   called for each new view, and for the final one after an intermediate one. [`updated_view`] is
//!   the one way out for all views, and the one end of a gesture
//!   (`tracking/deviations/13-07-view-events.md`).
//! - `PointerWheelScroll` (`ScrollContentPresenter.cs:218-326`) with `GetVerticalScrollWheelDelta`/
//!   `GetHorizontalScrollWheelDelta` (`ScrollContentPresenter.mux.cs:18-26`), and
//!   `AddWheelImpulse`, `StopWheelMotion`, `StopWheelMotionAndPublishFinalOffsets`,
//!   `OnWheelMotionFrame` (`Managed.cs:756-890`) over `ScrollWheelSimulation`.
//! - The `IDirectManipulationHandler` implementation (`Managed.cs:892-1252`), registered on the
//!   presenter through the 07-13 seam (`register_direct_manipulation_handler`): `OnStarting`
//!   (touch and pen only, as `TryEnableDirectManipulation` filters) returns the translate, rail
//!   and inertia modes the ScrollViewer allows; `OnUpdated` moves the offsets by the delta it
//!   can consume, feeds `ScrollVelocityTracker` with input time and passes the remainder on
//!   (scroll chaining honours `IsHorizontal/VerticalScrollChainingEnabled`); `OnInertiaStarting`
//!   applies the release delta, hands out its rest and launches `ScrollFlingSimulation` with the
//!   fitted velocity on the axes the presenter scrolls; `OnCompleted` ends a gesture without a coast.
//! - `StartFling`, `StopFling`, `StopFlingAndPublishFinalOffsets`, `OnFlingFrame`
//!   (`Managed.cs:640-754`) on `CompositionTarget.Rendering` pump time, in steps of pixels
//!   (deviation `tracking/deviations/13-03-fling-steps.md`).
//! - `OnUnloaded` (`Managed.cs:215-232`): stops the wheel and the fling publishing their final
//!   offsets, ends the manipulation and drops a running animated scroll.
//!
//! Differences forced by the 07-13 seam (deviation
//! `tracking/deviations/07-13-managed-direct-manipulation-follows-uno.md`): there is no
//! `OnStarted`, so the velocity tracker is reset in `on_starting`, and the fingers hold the content
//! from their first delta. The handler cannot hold the recogniser's manipulation
//! inertial, so a fling outlives a recogniser coast that completes first (Uno stretches the
//! processor's deceleration to outlast the fling, `Managed.cs:1222-1227`); a press over the
//! fling is offered to `on_inertia_interrupted` (07-25), which stops it, publishes its offsets at
//! once (Uno publishes them when the resumed manipulation completes) and swallows the press, and
//! the press then starts a new manipulation rather than resuming the old one.
//!
//! Every frame driver subscribes to Rendering only while it runs and removes itself when it
//! settles or the ScrollViewer unloads (T-07-09, T-07-43).
//!
//! The wheel and a touch/pen press clear the ScrollViewer's offset intents (`ClearOffsetIntents`,
//! 07-25).
//!
//! Zoom (07-19): `_zoomFactor` with `_minZoomFactor`/`_maxZoomFactor` bounds (`Managed.cs:131-135`),
//! `Set`'s zoom-first clamping (`:342-448`), `OnMin/MaxZoomFactorChanged` (`:289-319`) and Ctrl+wheel
//! zoom toward the viewport centre (`ScrollContentPresenter.cs:236-268`). Two fingers follow WinUI's
//! `HandleManipulationDelta`, not Uno (`tracking/deviations/13-06-pinch-zoom.md`). The ScrollViewer learns
//! the factor with the offsets, as one view; the layout half applies the visual scale.
//!
//! Snap points (07-19): `OnInertiaStarting` claims inertia when a snap type is configured and
//! settles `OptionalSingle`/`MandatorySingle` on the projected end's snap point; the resting
//! snap of `Mandatory` types runs in [`updated_view`].
//!
//! Zoom snap points follow WinUI; Uno has none (`tracking/deviations/13-08-zoom-inertia.md`). After a
//! pinch [`updated_view`] sends the zoom to its point, on the frames of the fling. After a fast one
//! [`start_zoom_inertia`] lets it glide out first, as WinUI does and Uno does not.
//!
//! Deferred: the `ScrollOffsets`/`InvalidateViewport` effective-viewport update in
//! `UpdateOffsets` to 07-18. The iOS/macOS immediate wheel path
//! (`ScrollContentPresenter.cs:287-299`), the iOS and Android inertia decelerations and the
//! Uno-only `IsPointerWheelReversed` are not ported.

use std::cell::RefCell;

use uno_base::{Strong, Weak};
use uno_input::manipulation_types::ManipulationDelta;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_SCROLLVIEWER_ISHORIZONTALRAILENABLED, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED,
    PROP_SCROLLVIEWER_ISVERTICALRAILENABLED, PROP_SCROLLVIEWER_ISZOOMINERTIAENABLED, PROP_SCROLLVIEWER_SCROLLABLEHEIGHT,
    PROP_SCROLLVIEWER_SCROLLABLEWIDTH, PROP_SCROLLVIEWER_ZOOMMODE, TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, RoutedEventArgs, Value};
use uno_types::{Point, SizeF};

use crate::composition_target::{RenderingToken, add_rendering_handler, remove_rendering_handler};
use crate::content_presenter::hosted_ui_element_content;
use crate::content_root::rasterization_scale_for;
use crate::direct_manipulation::{
    DirectManipulationHandlerFns, DmCompletedArgs, DmContact, DmDeltaArgs, DmHandlerId, DmInertiaStartingArgs,
    MANIPULATION_MODE_NONE, MANIPULATION_MODE_SCALE, MANIPULATION_MODE_TRANSLATE_INERTIA,
    MANIPULATION_MODE_TRANSLATE_RAILS_X, MANIPULATION_MODE_TRANSLATE_RAILS_Y,
    MANIPULATION_MODE_TRANSLATE_X, MANIPULATION_MODE_TRANSLATE_Y, ManipulationModes,
};
use crate::input_manager::{register_direct_manipulation_handler, unregister_direct_manipulation_handler};
use crate::layout_manager;
use crate::live_tree;
use crate::pointer::{
    PointerDeviceType, PointerRoutedEventArgs, element_vector_to_window, window_to_element, window_vector_to_element,
};
use crate::scroll_content_presenter::{
    can_horizontally_scroll, can_vertically_scroll, scroll_info_provider, scroll_state, scroll_state_mut,
    space_before, validate_input_offset,
};
use crate::scrolling::scroll_fling_simulation::ScrollFlingSimulation;
use crate::scrolling::scroll_velocity_tracker::ScrollVelocityTracker;
use crate::scrolling::{scroll_viewer, scroll_viewer_scroll_chaining, scroll_viewer_snap_points};
use crate::scrolling::scroll_wheel_simulation::ScrollWheelSimulation;
use crate::ui_element::UIElement;
use crate::virtualization::oriented_virtualizing_panel as ovp;

/// `ScrollViewerDefaultMouseWheelDelta` (`ScrollContentPresenter.mux.cs:18`, WinUser.h
/// `WHEEL_DELTA`).
const SCROLL_VIEWER_DEFAULT_MOUSE_WHEEL_DELTA: f64 = 120.0;
/// `VirtualKeyModifiers.Control` / `Shift`.
const VIRTUAL_KEY_MODIFIER_CONTROL: u32 = 0x1;
const VIRTUAL_KEY_MODIFIER_SHIFT: u32 = 0x4;
/// `FrameIntervalInTicks` for the first fling or animation frame, which is anchored one interval
/// back so it advances by a full step. ponytail: a nominal 60 Hz interval; use the host's real
/// frame interval once the frame clock exposes one.
const FRAME_INTERVAL_NS: u64 = 16_666_667;

/// An animated scroll in flight (`_runningScrollAnimation`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ScrollAnimation {
    from: (f64, f64),
    to: (f64, f64),
    duration_ns: u64,
    /// Anchored on the first frame (`None` until then).
    start_ns: Option<u64>,
    token: RenderingToken,
}

/// `ZoomMode.Disabled` / `ZoomMode.Enabled`.
const ZOOM_MODE_DISABLED: i64 = 0;
const ZOOM_MODE_ENABLED: i64 = 1;
/// [`set`] takes a smaller change of the zoom factor for none.
const ZOOM_EPSILON: f32 = 0.0001;
/// A last finger that leaves later than this after the movement of two does not let the zoom glide.
const ZOOM_INERTIA_MAX_REST_MS: f64 = 100.0;
/// How long the zoom takes to its snap point, in seconds.
const ZOOM_SNAP_DURATION: f64 = 0.25;

/// A zoom factor with the horizontal and the vertical offset.
type ZoomedView = (f32, f64, f64);

/// The last movement of two fingers.
#[derive(Clone, Copy, Debug)]
struct Pinch {
    /// Their centre in the coordinates of the presenter.
    centre: Point,
    /// Their distance in the window.
    distance: f64,
    time_ms: f64,
}

/// A zoom that moves without fingers, around their last centre.
#[derive(Clone, Copy, Debug)]
struct ZoomInertia {
    from: ZoomedView,
    to: f32,
    centre: Point,
    /// How the distance of the fingers would go on, and `None` for the short way to a snap point.
    way: Option<ScrollFlingSimulation>,
}

impl ZoomInertia {
    /// How much of the way is done after `elapsed` seconds; `None` when all of it is.
    fn progress(&self, elapsed: f64) -> Option<f64> {
        if let Some(way) = self.way {
            return (elapsed < way.duration()).then(|| way.position(elapsed) / way.final_position());
        }
        (elapsed < ZOOM_SNAP_DURATION).then(|| 1.0 - (1.0 - elapsed / ZOOM_SNAP_DURATION).powi(3))
    }
}

/// The managed fields of `ScrollContentPresenter` (`Managed.cs:34-69`), kept in the layout
/// half's `ScrollState`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ManagedScrollState {
    /// What `_lastScrolledEvent` is asked for: the last view was an intermediate one, so a final one
    /// has to come.
    awaits_final_view: bool,
    /// `_wheelMotionH` / `_wheelMotionV`.
    wheel_h: ScrollWheelSimulation,
    wheel_v: ScrollWheelSimulation,
    /// `_wheelMotionTarget`: the Rendering subscription; `Some` is `_isWheelMotionRunning`.
    wheel_token: Option<RenderingToken>,
    /// Fingers of a running gesture are on the content, or the layout at the end of a motion runs.
    is_held: bool,
    /// `DirectManipulationStarted` was raised, and the gesture has not ended.
    is_started: bool,
    /// A motion of an item panel ended inside a layout: the measure that follows has its final view.
    ends_in_measure: bool,
    /// `_velocityTracker`: the movements of one finger.
    velocity_tracker: ScrollVelocityTracker,
    /// The distance of two fingers, as its first coordinate.
    distance_tracker: ScrollVelocityTracker,
    /// The modes this presenter claimed at the start of the gesture.
    claimed_modes: ManipulationModes,
    /// The fingers of the last movement, and their centre in the window.
    pointer_count: u32,
    centre: Point,
    /// The gesture zoomed: where it did last.
    pinch: Option<Pinch>,
    /// The zoom moves on, on the frames of the fling.
    zoom_inertia: Option<ZoomInertia>,
    /// `_flingH` / `_flingV` / `_flingStartTimestamp` (`None` until the first frame).
    fling_h: ScrollFlingSimulation,
    fling_v: ScrollFlingSimulation,
    /// How far each simulation, which starts at 0, had come in the last frame: a frame moves the
    /// content by the difference, because an item panel does not count its offset in pixels.
    fling_position_h: f64,
    fling_position_v: f64,
    fling_start_ns: Option<u64>,
    /// `_flingTarget`: the Rendering subscription of a fling or of `zoom_inertia`.
    fling_token: Option<RenderingToken>,
    /// `_touchInertia is not null`: this presenter owns the coast of the manipulation.
    touch_inertia: bool,
    /// `_runningScrollAnimation`.
    animation: Option<ScrollAnimation>,
    /// `_zoomFactor`, `_minZoomFactor`, `_maxZoomFactor` (`Managed.cs:131-135`).
    pub(crate) zoom_factor: f32,
    min_zoom_factor: f32,
    max_zoom_factor: f32,
}

impl Default for ManagedScrollState {
    fn default() -> Self {
        Self {
            awaits_final_view: false,
            wheel_h: ScrollWheelSimulation::default(),
            wheel_v: ScrollWheelSimulation::default(),
            wheel_token: None,
            is_held: false,
            is_started: false,
            ends_in_measure: false,
            velocity_tracker: ScrollVelocityTracker::default(),
            distance_tracker: ScrollVelocityTracker::default(),
            claimed_modes: MANIPULATION_MODE_NONE,
            pointer_count: 1,
            centre: Point { x: 0.0, y: 0.0 },
            pinch: None,
            zoom_inertia: None,
            fling_h: ScrollFlingSimulation::default(),
            fling_v: ScrollFlingSimulation::default(),
            fling_position_h: 0.0,
            fling_position_v: 0.0,
            fling_start_ns: None,
            fling_token: None,
            touch_inertia: false,
            animation: None,
            zoom_factor: 1.0,
            min_zoom_factor: 0.1,
            max_zoom_factor: 10.0,
        }
    }
}

/// `ScrollOptions` (`Managed.cs:1332`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ScrollOptions {
    pub(crate) disable_animation: bool,
    pub(crate) is_touch: bool,
    pub(crate) is_intermediate: bool,
    pub(crate) is_wheel_motion: bool,
    /// The content moves on its own (`m_isInertial`).
    pub(crate) is_inertial: bool,
    /// The presenter goes away: no snap follows.
    pub(crate) is_abandoned: bool,
}

thread_local! {
    /// Presenters with a frame driver or a direct-manipulation handler, by address (the
    /// handlers' ctx). Dead entries are pruned on insert.
    static PRESENTERS: RefCell<Vec<(usize, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
}

fn address(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

/// Makes `presenter` reachable from its address.
fn track(presenter: &DependencyObject) -> usize {
    let key = address(presenter);
    PRESENTERS.with(|presenters| {
        let mut presenters = presenters.borrow_mut();
        presenters.retain(|(existing, weak)| *existing != key && weak.upgrade().is_some());
        presenters.push((key, Weak::from_ref(presenter)));
    });
    key
}

/// The live presenter at `ctx`, if any.
fn lookup(ctx: usize) -> Option<Strong<DependencyObject>> {
    PRESENTERS.with(|presenters| {
        presenters
            .borrow()
            .iter()
            .find(|(key, _)| *key == ctx)
            .and_then(|(_, weak)| weak.upgrade())
    })
}

/// `Scroller`: the ScrollViewer whose template holds this presenter (`ScrollOwner`, set in
/// `ScrollViewer.OnApplyTemplate`, `ScrollViewer.cs:946-950`).
pub(crate) fn scroller(presenter: &DependencyObject) -> Option<Strong<DependencyObject>> {
    uno_props::namescope::templated_parent(presenter)
        .filter(|owner| is_assignable_from(TypeIndex(TYPE_SCROLLVIEWER), owner.type_index()))
}

fn get_f64(object: &DependencyObject, property: u32) -> f64 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

fn get_bool(object: &DependencyObject, property: u32) -> bool {
    matches!(object.get_value(PropertyIndex(property)), Value::Bool(true))
}

fn get_enum(object: &DependencyObject, property: u32) -> i64 {
    match object.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => 0,
    }
}

/// `ScrollContentPresenter.ZoomFactor` (`Managed.cs:135`).
pub(crate) fn zoom_factor(presenter: &DependencyObject) -> f32 {
    scroll_state(presenter, |state| state.managed.zoom_factor)
}

/// The factor of the scrollable range: the one that was set, before it is drawn, and 1 for an item
/// panel, whose range is a count of items.
pub(crate) fn range_zoom(presenter: &DependencyObject) -> f32 {
    if scroll_info_provider(presenter).is_some() { 1.0 } else { zoom_factor(presenter) }
}

/// The presenter's effective `[_minZoomFactor, _maxZoomFactor]`. Always `min <= max`, so callers
/// can pass the pair to `f32::clamp` (which panics on inverted bounds).
pub(crate) fn zoom_bounds(presenter: &DependencyObject) -> (f32, f32) {
    scroll_state(presenter, |state| {
        let min = state.managed.min_zoom_factor;
        (min, state.managed.max_zoom_factor.max(min))
    })
}

/// `OnMinZoomFactorChanged` (`Managed.cs:289-305`): while zoom is disabled the range stays
/// pinned to 1; otherwise the minimum is at least 0.1 and clamps the current zoom. Uno never
/// raises the maximum here, so a minimum above the current maximum would invert the range;
/// the maximum is lifted to the minimum to keep `min <= max` (CR-01).
pub(crate) fn on_min_zoom_factor_changed(presenter: &DependencyObject, new_value: f32) {
    let disabled = scroller(presenter).is_some_and(|sv| get_enum(&sv, PROP_SCROLLVIEWER_ZOOMMODE) == ZOOM_MODE_DISABLED);
    let new_value = if disabled { 1.0 } else { new_value };
    // A finite f64 above f32::MAX arrives here as f32::INFINITY; saturate it.
    let min = 0.1f32.max(new_value).min(f32::MAX);
    scroll_state_mut(presenter, |state| {
        state.managed.min_zoom_factor = min;
        state.managed.max_zoom_factor = state.managed.max_zoom_factor.max(min);
    });
    if zoom_factor(presenter) < min {
        set(presenter, None, None, Some(min), ScrollOptions { disable_animation: true, ..Default::default() });
    }
}

/// `OnMaxZoomFactorChanged` (`Managed.cs:306-319`).
pub(crate) fn on_max_zoom_factor_changed(presenter: &DependencyObject, new_value: f32) {
    let disabled = scroller(presenter).is_some_and(|sv| get_enum(&sv, PROP_SCROLLVIEWER_ZOOMMODE) == ZOOM_MODE_DISABLED);
    let new_value = if disabled { 1.0 } else { new_value };
    let max = scroll_state(presenter, |state| state.managed.min_zoom_factor).max(new_value).min(f32::MAX);
    scroll_state_mut(presenter, |state| state.managed.max_zoom_factor = max);
    if zoom_factor(presenter) > max {
        set(presenter, None, None, Some(max), ScrollOptions { disable_animation: true, ..Default::default() });
    }
}

/// The panel that scrolls by items on this axis, if there is one.
fn stacking_panel(presenter: &DependencyObject, horizontal: bool) -> Option<Strong<DependencyObject>> {
    scroll_info_provider(presenter).filter(|panel| ovp::is_horizontal(panel) == horizontal)
}

/// `Scroller?.ScrollableWidth ?? Math.Max(0, ExtentWidth - ViewportWidth)` and the vertical twin.
/// For touch the stacking axis of an item panel ends at the item count: its scrollable length is
/// the count less the items in view, which moves with their sizes, and the panel's measure limits
/// the offset with the right items in view.
fn max_offsets(presenter: &DependencyObject, is_touch: bool) -> (f64, f64) {
    let (h, v) = scrollable_lengths(presenter);
    if is_touch && let Some(panel) = scroll_info_provider(presenter) {
        return if ovp::is_horizontal(&panel) { (ovp::extent_width(&panel), v) } else { (h, ovp::extent_height(&panel)) };
    }
    (h, v)
}

fn scrollable_lengths(presenter: &DependencyObject) -> (f64, f64) {
    if let Some(scroller) = scroller(presenter) {
        return (
            get_f64(&scroller, PROP_SCROLLVIEWER_SCROLLABLEWIDTH),
            get_f64(&scroller, PROP_SCROLLVIEWER_SCROLLABLEHEIGHT),
        );
    }
    range_of_set_zoom(presenter)
}

/// The scrollable lengths with the zoom factor that was just set, which the ScrollViewer learns only
/// at its next layout. The extent of an item panel counts items.
fn range_of_set_zoom(presenter: &DependencyObject) -> (f64, f64) {
    let zoom = f64::from(range_zoom(presenter));
    let (extent, viewport) = scroll_state(presenter, |state| (state.extent, state.viewport));
    let child = hosted_ui_element_content(presenter).filter(|_| scroll_info_provider(presenter).is_none());
    let length = |horizontal: bool, extent: f32, view: f32| {
        let extent = match &child {
            Some(child) => scroll_viewer::calculate_extent(presenter, child, horizontal),
            None => f64::from(extent),
        };
        (extent * zoom - f64::from(view)).max(0.0)
    };
    (length(true, extent.width, viewport.width), length(false, extent.height, viewport.height))
}

/// The scrollable length of an axis that counts pixels: the one that [`set`] keeps to. The extent of
/// the presenter does not know the zoom factor.
fn pixel_length(presenter: &DependencyObject, horizontal: bool) -> f64 {
    let (width, height) = scrollable_lengths(presenter);
    if horizontal { width } else { height }
}

/// Where the content is drawn: the layout half's requested offsets, which trail the target
/// while an animated scroll is in flight (`GetDrawnOffsets`).
pub(crate) fn offsets(presenter: &DependencyObject) -> (f64, f64) {
    scroll_state(presenter, |state| (state.offset_x, state.offset_y))
}

/// The managed `HorizontalOffset`/`VerticalOffset` (`TargetHorizontalOffset`/
/// `TargetVerticalOffset`): the target of a running animated scroll, else the drawn offsets. An
/// item panel is never animated, and draws an offset only after its next measure: what was asked
/// of it last counts.
pub(crate) fn target_offsets(presenter: &DependencyObject) -> (f64, f64) {
    if let Some(panel) = scroll_info_provider(presenter) {
        return ovp::requested_offsets(&panel);
    }
    scroll_state(presenter, |state| match state.managed.animation {
        Some(animation) => animation.to,
        None => (state.offset_x, state.offset_y),
    })
}

/// `NumericExtensions.AreClose`.
pub(crate) fn are_close(a: f64, b: f64) -> bool {
    if a == b {
        return true;
    }
    let delta = a - b;
    let epsilon = 2.220_446_049_250_313e-16;
    let tolerance = (a.abs() + b.abs() + 10.0) * epsilon;
    -tolerance < delta && tolerance > delta
}

/// `Set(horizontalOffset, verticalOffset, zoomFactor, options)` (`Managed.cs:321-451`). The zoom
/// factor is applied first: the scrollable range, and therefore the offset clamping, depends
/// on it (`Managed.cs:342-345`). Returns `success`: every requested offset and the zoom factor
/// were in range. A zoom factor that is not a finite number is refused with all the rest.
pub(crate) fn set(
    presenter: &DependencyObject,
    horizontal: Option<f64>,
    vertical: Option<f64>,
    zoom: Option<f32>,
    options: ScrollOptions,
) -> bool {
    if zoom.is_some_and(|zoom| !zoom.is_finite()) {
        return false;
    }
    let mut success = true;
    let mut updated = false;
    let (mut h, mut v) = target_offsets(presenter);

    let mut zoom_updated = false;
    if let Some(requested) = zoom {
        let (min, max) = zoom_bounds(presenter);
        let target = requested.clamp(min, max);
        success &= (target - requested).abs() < ZOOM_EPSILON;
        let current = zoom_factor(presenter);
        if (current - target).abs() > ZOOM_EPSILON {
            scroll_state_mut(presenter, |state| state.managed.zoom_factor = target);
            updated = true;
            zoom_updated = true;
        }
    }

    let (max_h, max_v) =
        if zoom_updated { range_of_set_zoom(presenter) } else { max_offsets(presenter, options.is_touch) };

    if let Some(requested) = horizontal {
        let target = validate_input_offset(requested, 0.0, max_h);
        success &= target == requested;
        if !are_close(h, target) {
            h = target;
            updated = true;
        }
    }
    if let Some(requested) = vertical {
        let target = validate_input_offset(requested, 0.0, max_v);
        success &= target == requested;
        if !are_close(v, target) {
            v = target;
            updated = true;
        }
    }

    // A zoom-only change can shrink the scrollable range below the current offsets
    // (`Managed.cs:379-414`).
    if zoom_updated && horizontal.is_none() {
        let clamped = validate_input_offset(h, 0.0, max_h);
        if !are_close(h, clamped) {
            h = clamped;
            updated = true;
        }
    }
    if zoom_updated && vertical.is_none() {
        let clamped = validate_input_offset(v, 0.0, max_v);
        if !are_close(v, clamped) {
            v = clamped;
            updated = true;
        }
    }

    // A scroll of the app ends a motion also where it stands just now.
    let ends_motion = !options.is_touch && !options.is_wheel_motion && is_coasting(presenter);
    if !options.is_wheel_motion {
        stop_wheel_motion(presenter);
    }
    // `CompleteTouchInertia`: a programmatic scroll ends the coast.
    if !options.is_touch {
        stop_fling(presenter);
        scroll_state_mut(presenter, |state| {
            state.managed.touch_inertia = false;
            if !state.managed.is_held {
                // The app has the last word on the zoom factor.
                state.managed.pinch = None;
            }
        });
    }

    if zoom_updated {
        UIElement::invalidate_arrange(presenter);
    }

    // The touch and wheel drivers publish their final offset with no change at all (`Managed.cs:435`).
    // What has begun also ends when the content is gone.
    let has_begun = scroll_state(presenter, |state| state.managed.is_started || state.managed.awaits_final_view);
    if (updated || ends_motion || options.is_touch || options.is_wheel_motion)
        && (has_begun || hosted_ui_element_content(presenter).is_some())
    {
        update(presenter, h, v, options);
    }
    if zoom_updated {
        // The offsets glide to their place, or there is no content: the zoom factor is new at once.
        let (h, v) = offsets(presenter);
        let is_intermediate = options.is_intermediate || is_scroll_animation_in_progress(presenter);
        updated_view(presenter, h, v, ScrollOptions { is_intermediate, ..options });
    }
    success
}

/// `ScrollViewer::ScrollByPixelDelta` (ScrollViewer_Partial.cpp:6126-6320) for both axes: scrolls
/// by pixels of the presenter, positive towards the end, also when the content counts its offset
/// in items. Returns the pixels used per axis; the rest is for the next ScrollViewer out. WinUI's
/// closed DirectManipulation component keeps that account itself.
pub(crate) fn scroll_by_pixels(presenter: &DependencyObject, dx: f64, dy: f64, options: ScrollOptions) -> (f64, f64) {
    let (h, used_x) = scroll_axis_by_pixels(presenter, true, dx);
    let (v, used_y) = scroll_axis_by_pixels(presenter, false, dy);
    if (used_x != 0.0 || used_y != 0.0) && start_gesture(presenter) {
        return scroll_by_pixels(presenter, dx, dy, options);
    }
    set(presenter, Some(h), Some(v), None, ScrollOptions { is_touch: true, ..options });
    (used_x, used_y)
}

/// One axis of [`scroll_by_pixels`]: the new offset in the unit of the axis, and the pixels used.
/// Changes nothing.
fn scroll_axis_by_pixels(presenter: &DependencyObject, horizontal: bool, delta: f64) -> (f64, f64) {
    let delta = if delta.is_finite() { delta } else { 0.0 };
    let can_scroll = if horizontal { can_horizontally_scroll(presenter) } else { can_vertically_scroll(presenter) };
    if let Some(panel) = stacking_panel(presenter, horizontal) {
        let used = if can_scroll { ovp::limit_pixel_delta(&panel, delta, horizontal) } else { 0.0 };
        let mut rest = used;
        let offset = if horizontal {
            ovp::translate_horizontal_pixel_delta_to_offset(&panel, &mut rest)
        } else {
            ovp::translate_vertical_pixel_delta_to_offset(&panel, &mut rest)
        };
        return (offset, used);
    }
    let (x, y) = if scroll_info_provider(presenter).is_some() { target_offsets(presenter) } else { offsets(presenter) };
    let current = if horizontal { x } else { y };
    if !can_scroll {
        return (current, 0.0);
    }
    // At an edge the offset is the edge itself, else the used pixels are the delta itself: the
    // rounding of a sum leaves rests.
    let offset = current + delta;
    let edge = offset.min(pixel_length(presenter, horizontal)).max(0.0);
    (edge, if edge == offset { delta } else { edge - current })
}

/// [`scroll_by_pixels`] for a finger: takes its movement in the window, and gives back what is left of
/// it in the window.
fn scroll_by_window_pixels(presenter: &Strong<DependencyObject>, pan: Point, options: ScrollOptions) -> Point {
    let pan = window_vector_to_element(presenter, pan);
    let (used_x, used_y) = scroll_by_pixels(presenter, -pan.x, -pan.y, options);
    element_vector_to_window(presenter, Point { x: pan.x + used_x, y: pan.y + used_y })
}

/// `ScrollViewer::HandleManipulationDelta` (ScrollViewer_Partial.cpp:13432) with two fingers: zooms
/// around `centre`, where the fingers were, then pans by their movement. Both are in the coordinates of
/// the presenter. Returns the pan that is left. Uno's `OnUpdated` (`Managed.cs:1002-1028`) is no guide
/// here, see `tracking/deviations/13-06-pinch-zoom.md`.
fn pinch(presenter: &DependencyObject, centre: Point, pan: Point, scale: f32, options: ScrollOptions) -> Point {
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let from = current_view(presenter);
    let Some(((to, h, v), left)) = zoomed_view(presenter, from, from.0 * scale, centre, pan) else {
        return pan;
    };
    if !(to == from.0 && are_close(h, from.1) && are_close(v, from.2)) && start_gesture(presenter) {
        return pinch(presenter, centre, pan, scale, options);
    }
    // One call, so that no picture has the zoom without the offsets.
    set(presenter, Some(h), Some(v), Some(to), options);
    left
}

fn current_view(presenter: &DependencyObject) -> ZoomedView {
    let (h, v) = offsets(presenter);
    (zoom_factor(presenter), h, v)
}

/// The view that [`pinch`] makes of `from` with the zoom factor `to`, and the pan that is left. Changes
/// nothing. `None` without content.
fn zoomed_view(
    presenter: &DependencyObject,
    (from, from_h, from_v): ZoomedView,
    to: f32,
    centre: Point,
    pan: Point,
) -> Option<(ZoomedView, Point)> {
    let child = hosted_ui_element_content(presenter)?;
    let (min, max) = zoom_bounds(presenter);
    let to = to.clamp(min, max);
    // The offsets belong to the factor that `set` will keep.
    let to = if (to - from).abs() > ZOOM_EPSILON { to } else { from };
    let viewport = scroll_state(presenter, |state| state.viewport);
    let axis = |horizontal: bool, offset: f64, centre: f64, pan: f64, view: f32| {
        let (extent, view) = (scroll_viewer::calculate_extent(presenter, &child, horizontal), f64::from(view));
        let space = |zoom: f32| space_before(&child, horizontal, zoom, extent * f64::from(zoom), view);
        let can_scroll = if horizontal { can_horizontally_scroll(presenter) } else { can_vertically_scroll(presenter) };
        let max = if can_scroll { (extent * f64::from(to) - view).max(0.0) } else { 0.0 };
        pinch_axis(offset, centre, pan, (f64::from(from), space(from)), (f64::from(to), space(to)), max)
    };
    let (h, left_x) = axis(true, from_h, centre.x, pan.x, viewport.width);
    let (v, left_y) = axis(false, from_v, centre.y, pan.y, viewport.height);
    Some(((to, h, v), Point { x: left_x, y: left_y }))
}

/// One axis of [`zoomed_view`]: the new offset, and the pan that is left. `from` and `to` are the zoom factor
/// and the space before the content, `max` is the end of the range at the new factor.
fn pinch_axis(offset: f64, centre: f64, pan: f64, from: (f64, f64), to: (f64, f64), max: f64) -> (f64, f64) {
    let point = (offset + centre - from.1) / from.0;
    let zoomed = (point * to.0 - centre + to.1).max(0.0).min(max);
    let wanted = zoomed - pan;
    let panned = wanted.max(0.0).min(max);
    // Nothing is left inside the range: the rounding of a sum leaves rests.
    (panned, if panned == wanted { 0.0 } else { pan - (zoomed - panned) })
}

/// The whole item nearest to `offset` on the stacking axis of an item panel with one of the mandatory
/// kinds of snap points, else `offset`. Such a panel is no provider of snap points, so
/// `resting_snap_offsets` finds none for it (`AdjustLogicalOffsetWithMandatorySnapPoints`,
/// ScrollViewer_Partial.cpp:12301).
fn at_whole_item(presenter: &DependencyObject, horizontal: bool, offset: f64) -> f64 {
    let is_mandatory = stacking_panel(presenter, horizontal)
        .and_then(|_| scroller(presenter))
        .is_some_and(|sv| scroll_viewer_snap_points::mandatory_item_type(&sv, horizontal).is_some());
    if is_mandatory { offset.round() } else { offset }
}

/// The next whole item from `offset` in the direction of `velocity`, that of the pointer, and the
/// nearest one without a velocity. An offset that misses a whole item only by rounding counts as one
/// (the tolerance of ScrollViewer_Partial.cpp:12347).
fn next_item(offset: f64, velocity: f64) -> f64 {
    const TOLERANCE: f64 = 0.00001;
    if velocity < 0.0 {
        (offset + TOLERANCE).floor() + 1.0
    } else if velocity > 0.0 {
        (offset - TOLERANCE).ceil() - 1.0
    } else {
        offset.round()
    }
}

/// Fingers are on the content.
pub(crate) fn hold(presenter: &DependencyObject) {
    scroll_state_mut(presenter, |state| state.managed.is_held = true);
}

/// `DirectManipulationStarted`, at the first movement that this presenter takes. True when it was raised:
/// its handlers may have scrolled, so the caller looks again where the content stands, and the finger
/// goes on from there.
fn start_gesture(presenter: &DependencyObject) -> bool {
    let starts = scroll_state_mut(presenter, |state| {
        let managed = &mut state.managed;
        let starts = managed.is_held && !managed.is_started;
        managed.is_started |= starts;
        starts
    });
    if starts && let Some(scroller) = scroller(presenter) {
        scroll_viewer::raise_direct_manipulation_started(&scroller);
        scroll_viewer::clear_offset_intents(&scroller);
    }
    starts
}

/// The fingers left the content. The gesture ends now, where the content stands or on the item that a
/// mandatory kind asks for, unless the content moves on: then its last frame ends the gesture.
pub(crate) fn lift(presenter: &DependencyObject) {
    let is_open = scroll_state_mut(presenter, |state| {
        let managed = &mut state.managed;
        std::mem::take(&mut managed.is_held)
            && managed.is_started
            && managed.fling_token.is_none()
            && managed.wheel_token.is_none()
            && managed.animation.is_none()
    });
    if is_open {
        let (h, v) = target_offsets(presenter);
        end_motion(presenter, Some(at_whole_item(presenter, true, h)), Some(at_whole_item(presenter, false, v)), false);
    }
}

/// Ends a motion at these offsets, or where it stands, with one final view. An item panel knows a new
/// offset only after its measure (`tracking/deviations/13-05-end-of-a-swipe.md`), so the layout runs
/// first, while the content still counts as held: what the measure publishes is intermediate.
/// The layout runs code of the app, so no state is borrowed over it, and all is read again after it.
fn end_motion(presenter: &DependencyObject, h: Option<f64>, v: Option<f64>, is_inertial: bool) {
    let options = ScrollOptions { disable_animation: true, is_touch: true, ..Default::default() };
    if let Some(panel) = scroll_info_provider(presenter) {
        let (requested_h, requested_v) = ovp::requested_offsets(&panel);
        let (to_h, to_v) = (h.unwrap_or(requested_h), v.unwrap_or(requested_v));
        if !stands_at(&panel, to_h, to_v) {
            hold(presenter);
            start_gesture(presenter);
            set(presenter, Some(to_h), Some(to_v), None, ScrollOptions { is_intermediate: true, ..options });
            let is_in_layout = layout_manager::is_in_layout();
            if !is_in_layout {
                layout_manager::update_layout_of(presenter);
            }
            stop_fling(presenter);
            scroll_state_mut(presenter, |state| {
                state.managed.is_held = false;
                state.managed.ends_in_measure = is_in_layout;
            });
            if !is_in_layout {
                set(presenter, None, None, None, options);
            }
            return;
        }
    }
    stop_fling(presenter);
    scroll_state_mut(presenter, |state| state.managed.is_held = false);
    set(presenter, h, v, None, ScrollOptions { is_inertial, ..options });
}

/// Whether the measure of an item panel has brought it to these offsets.
fn stands_at(panel: &DependencyObject, h: f64, v: f64) -> bool {
    are_close(ovp::horizontal_offset(panel), h) && are_close(ovp::vertical_offset(panel), v)
}

/// Whether the measure that ran just now is the end of a motion; see [`end_motion`].
pub(crate) fn take_end_in_measure(presenter: &DependencyObject) -> bool {
    scroll_state(presenter, |state| state.managed.ends_in_measure)
        && scroll_info_provider(presenter).is_none_or(|panel| {
            let (h, v) = ovp::requested_offsets(&panel);
            stands_at(&panel, h, v)
        })
        && scroll_state_mut(presenter, |state| std::mem::take(&mut state.managed.ends_in_measure))
}

/// Moves the layout half's offsets, which arranges the content at `-offset`. With an
/// `IScrollInfo` provider the offsets are logical and are delegated to it instead.
fn apply_offsets(presenter: &DependencyObject, h: f64, v: f64) {
    if let Some(provider) = scroll_info_provider(presenter) {
        ovp::set_horizontal_offset(&provider, h);
        ovp::set_vertical_offset(&provider, v);
        let ph = ovp::horizontal_offset(&provider);
        let pv = ovp::vertical_offset(&provider);
        scroll_state_mut(presenter, |state| {
            state.offset_x = ph;
            state.offset_y = pv;
            state.computed_x = ph;
            state.computed_y = pv;
        });
        UIElement::invalidate_arrange(presenter);
        return;
    }
    let changed = scroll_state_mut(presenter, |state| {
        let changed = state.offset_x != h || state.offset_y != v;
        state.offset_x = h;
        state.offset_y = v;
        changed
    });
    if changed {
        UIElement::invalidate_arrange(presenter);
    }
}

/// `Update(view, h, v, zoom, options)` (`Managed.cs:491-636`).
fn update(presenter: &DependencyObject, h: f64, v: f64, options: ScrollOptions) {
    // An IScrollInfo provider scrolls synchronously (WinUI calls its Set*Offset directly).
    let provider = scroll_info_provider(presenter).is_some();
    if options.disable_animation || options.is_touch || provider {
        // `_isReplacingScrollAnimation`: the animation cut short publishes nothing.
        stop_animation(presenter);
        apply_offsets(presenter, h, v);
        updated_view(presenter, h, v, options);
    } else {
        start_animation(presenter, h, v);
    }
}

/// `Updated`/`UpdateOffsets` (`Managed.cs:454-489`); always on the UI thread here. Every new view goes
/// through here, that of an item panel after its measure.
///
/// While fingers hold the content each view is an intermediate one (`EnterIntermediateViewChangedMode`,
/// ScrollViewer_Partial.cpp:12957), and so is one with a snap still to come. The first final one after
/// that ends the gesture. As in WinUI (:13002-13006) the ScrollViewer is out of the gesture before that
/// view, so a handler that scrolls again starts a motion of its own.
pub(crate) fn updated_view(presenter: &DependencyObject, h: f64, v: f64, options: ScrollOptions) {
    let (h, v) = match scroll_info_provider(presenter) {
        Some(provider) => (ovp::horizontal_offset(&provider), ovp::vertical_offset(&provider)),
        None => (h, v),
    };
    let Some(scroller) = scroller(presenter) else {
        return;
    };
    let (is_held, is_zooming) = scroll_state(presenter, |state| {
        (state.managed.is_held && state.managed.is_started, state.managed.zoom_inertia.is_some())
    });
    let mut is_intermediate = options.is_intermediate || is_held || is_zooming;
    if !is_intermediate && !options.is_abandoned {
        // The zoom first: the snap points of the offsets depend on it.
        if start_zoom_snap(presenter, &scroller) {
            is_intermediate = true;
        } else if let Some((snap_h, snap_v)) = scroll_viewer_snap_points::resting_snap_offsets(&scroller, (h, v)) {
            set(presenter, Some(snap_h), Some(snap_v), None, ScrollOptions::default());
            is_intermediate = is_scroll_animation_in_progress(presenter);
        }
    }
    let zoom = zoom_factor(presenter);
    let is_new = scroll_viewer::is_new_view(&scroller, (h, v, zoom));
    let (publish, ends) = scroll_state_mut(presenter, |state| {
        let managed = &mut state.managed;
        let publish = is_new || (!is_intermediate && managed.awaits_final_view);
        if publish {
            managed.awaits_final_view = is_intermediate;
        }
        let ends = !is_intermediate && std::mem::take(&mut managed.is_started);
        if ends {
            managed.pinch = None;
        }
        (publish, ends)
    });
    if publish {
        let is_inertial = options.is_inertial || options.is_wheel_motion;
        let end = if is_inertial { resting_view(presenter) } else { None };
        scroll_viewer::on_presenter_scrolled(&scroller, (h, v, zoom), end.unwrap_or((h, v, zoom)), is_inertial, is_intermediate);
    }
    if ends {
        scroll_viewer::raise_direct_manipulation_completed(&scroller);
    }
}

/// Where a motion comes to rest (`m_inertiaEndHorizontalOffset`). Not known for an item panel, which
/// counts items, as in WinUI (`RaiseViewChanging`, ScrollViewer_Partial.cpp:14749).
fn resting_view(presenter: &DependencyObject) -> Option<(f64, f64, f32)> {
    if scroll_info_provider(presenter).is_some() {
        return None;
    }
    let (h, v) = offsets(presenter);
    let managed = scroll_state(presenter, |state| state.managed);
    if let Some(ZoomInertia { from, to, centre, .. }) = managed.zoom_inertia {
        return zoomed_view(presenter, from, to, centre, Point { x: 0.0, y: 0.0 }).map(|((zoom, h, v), _)| (h, v, zoom));
    }
    let (h, v) = if let Some(animation) = managed.animation {
        animation.to
    } else if managed.wheel_token.is_some() {
        (managed.wheel_h.projected_end(), managed.wheel_v.projected_end())
    } else if managed.fling_token.is_some() {
        (
            h + managed.fling_h.final_position() - managed.fling_position_h,
            v + managed.fling_v.final_position() - managed.fling_position_v,
        )
    } else {
        (h, v)
    };
    let (h, v) = (h.min(pixel_length(presenter, true)).max(0.0), v.min(pixel_length(presenter, false)).max(0.0));
    Some((h, v, managed.zoom_factor))
}

// ---- Animated scroll ----

/// The animated branch of `Update` (`Managed.cs:553-621`): a quartic ease-out from the drawn
/// offsets to `(h, v)` over 1.4 ms per physical pixel within [175, 475] ms.
fn start_animation(presenter: &DependencyObject, h: f64, v: f64) {
    stop_animation(presenter);
    let from = offsets(presenter);
    let scale = f64::from(rasterization_scale_for(presenter));
    let physical_distance = (h - from.0).hypot(v - from.1) * scale;
    let duration_ms = (physical_distance * 1.4).clamp(175.0, 475.0);
    let key = track(presenter);
    let token = add_rendering_handler(on_animation_frame, key);
    scroll_state_mut(presenter, |state| {
        state.managed.animation = Some(ScrollAnimation {
            from,
            to: (h, v),
            duration_ns: (duration_ms * 1_000_000.0) as u64,
            start_ns: None,
            token,
        });
    });
}

/// Ends a running animated scroll without publishing (it is replaced or abandoned).
fn stop_animation(presenter: &DependencyObject) {
    if let Some(animation) = scroll_state_mut(presenter, |state| state.managed.animation.take()) {
        remove_rendering_handler(animation.token);
    }
}

/// One frame of the animated scroll (`OnFrame`/`OnStopped`, `Managed.cs:566-611`).
fn on_animation_frame(ctx: usize, rendering_time_ns: u64) {
    let Some(presenter) = lookup(ctx) else {
        return;
    };
    let Some(mut animation) = scroll_state(&presenter, |state| state.managed.animation) else {
        return;
    };
    let start = *animation.start_ns.get_or_insert(rendering_time_ns.saturating_sub(FRAME_INTERVAL_NS));
    let progress = (rendering_time_ns.saturating_sub(start) as f64 / animation.duration_ns as f64).clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - progress).powi(4);
    let (from, to) = (animation.from, animation.to);
    if progress >= 1.0 {
        stop_animation(&presenter);
        apply_offsets(&presenter, to.0, to.1);
        // Having reached its target, it publishes the exact offsets.
        updated_view(&presenter, to.0, to.1, ScrollOptions { is_inertial: true, ..Default::default() });
        return;
    }
    scroll_state_mut(&presenter, |state| state.managed.animation = Some(animation));
    let drawn = (from.0 + (to.0 - from.0) * eased, from.1 + (to.1 - from.1) * eased);
    apply_offsets(&presenter, drawn.0, drawn.1);
    // The drawn pixel, kept between the start and the target so the reported offsets never move back.
    let between = |value: f64, a: f64, b: f64| value.round().clamp(a.min(b), a.max(b));
    let options = ScrollOptions { is_intermediate: true, is_inertial: true, ..Default::default() };
    updated_view(&presenter, between(drawn.0, from.0, to.0), between(drawn.1, from.1, to.1), options);
}

// ---- Wheel ----

/// `GetVerticalScrollWheelDelta` / `GetHorizontalScrollWheelDelta` (`ScrollContentPresenter.mux.cs:23-26`).
fn scroll_wheel_delta(size: f32, delta: f64) -> f64 {
    let size = f64::from(size);
    (delta * size * 0.15 / SCROLL_VIEWER_DEFAULT_MOUSE_WHEEL_DELTA).clamp(-size, size)
}

/// `PointerWheelScroll` (`ScrollContentPresenter.cs:218-326`), called by the ScrollViewer's
/// `PointerWheelChanged` handler.
pub(crate) fn pointer_wheel_scroll(presenter: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(pointer_args) = args.payload::<PointerRoutedEventArgs>() else {
        return;
    };
    let properties = pointer_args.current_point().properties;
    let modifiers = pointer_args.key_modifiers();
    if hosted_ui_element_content(presenter).is_none() {
        return;
    }
    // Any turn stops the zoom, also one without room to scroll.
    if scroll_state(presenter, |state| state.managed.zoom_inertia.is_some()) {
        stop_fling_and_publish_final_offsets(presenter);
    }
    // Wheel input invalidates any armed offset intent (`ScrollContentPresenter.cs:220-224`).
    if let Some(scroller) = scroller(presenter) {
        scroll_viewer::clear_offset_intents(&scroller);
    }
    let delta = f64::from(properties.mouse_wheel_delta);
    if let Some(provider) = scroll_info_provider(presenter) {
        // The ScrollViewer forwards the wheel to the IScrollInfo provider's MouseWheel methods. They
        // move the panel past `set`, so the coast ends here.
        stop_fling_and_publish_final_offsets(presenter);
        let magnitude = delta.abs() as u32;
        if properties.is_horizontal_mouse_wheel || modifiers == VIRTUAL_KEY_MODIFIER_SHIFT {
            if delta > 0.0 { ovp::mouse_wheel_right(&provider, magnitude) } else { ovp::mouse_wheel_left(&provider, magnitude) }
        } else if delta > 0.0 {
            ovp::mouse_wheel_up(&provider, magnitude)
        } else {
            ovp::mouse_wheel_down(&provider, magnitude)
        }
        args.set_handled(true);
        return;
    }
    let desired: SizeF = UIElement::desired_size(presenter);

    let success = if modifiers == VIRTUAL_KEY_MODIFIER_CONTROL {
        // Ctrl+wheel zooms toward the viewport centre, 10% per wheel tick (`ScrollContentPresenter.cs:236-268`).
        let mut success = false;
        if let Some(sv) = scroller(presenter)
            && get_enum(&sv, PROP_SCROLLVIEWER_ZOOMMODE) == ZOOM_MODE_ENABLED
        {
            let zoom_delta = if delta > 0.0 { 1.1f32 } else { 0.9f32 };
            let current = zoom_factor(presenter);
            let (min, max) = zoom_bounds(presenter);
            let new_zoom = (current * zoom_delta).clamp(min, max);
            if (new_zoom - current).abs() > 0.001 {
                let zoom_ratio = f64::from(new_zoom / current);
                let (viewport_w, viewport_h) =
                    scroll_state(presenter, |state| (f64::from(state.viewport.width), f64::from(state.viewport.height)));
                let (h0, v0) = target_offsets(presenter);
                let new_h = (h0 + viewport_w / 2.0) * zoom_ratio - viewport_w / 2.0;
                let new_v = (v0 + viewport_h / 2.0) * zoom_ratio - viewport_h / 2.0;
                success = set(
                    presenter,
                    Some(new_h),
                    Some(new_v),
                    Some(new_zoom),
                    ScrollOptions { disable_animation: false, ..Default::default() },
                );
            }
        }
        success
    } else if can_horizontally_scroll(presenter)
        && (properties.is_horizontal_mouse_wheel || modifiers == VIRTUAL_KEY_MODIFIER_SHIFT)
    {
        // A horizontal wheel is positive to the right; a Shift-redirected vertical one is
        // positive up, so it is negated.
        let horizontal_delta = if properties.is_horizontal_mouse_wheel { delta } else { -delta };
        add_wheel_impulse(presenter, scroll_wheel_delta(desired.width, horizontal_delta), 0.0)
    } else if can_vertically_scroll(presenter) && !properties.is_horizontal_mouse_wheel {
        add_wheel_impulse(presenter, 0.0, scroll_wheel_delta(desired.height, -delta))
    } else {
        false
    };
    args.set_handled(success);
}

/// `AddWheelImpulse` (`Managed.cs:761-815`): feeds a notch into the running wheel motion,
/// starting it if idle. False when there is no room left in the requested direction.
pub(crate) fn add_wheel_impulse(presenter: &DependencyObject, horizontal: f64, vertical: f64) -> bool {
    // A notch that moves nothing is still this presenter's.
    if horizontal == 0.0 && vertical == 0.0 {
        return true;
    }
    let (max_h, max_v) = max_offsets(presenter, false);
    // An animated scroll has moved the target already: the wheel takes over from the drawn offset.
    let (drawn_h, drawn_v) = offsets(presenter);
    let (running, from_h, from_v) = scroll_state(presenter, |state| {
        let managed = &state.managed;
        match managed.wheel_token {
            Some(_) => (true, managed.wheel_h.projected_end(), managed.wheel_v.projected_end()),
            None => (false, drawn_h, drawn_v),
        }
    });

    fn has_room(from: f64, distance: f64, max: f64) -> bool {
        if distance < 0.0 { from > 0.0 } else { distance > 0.0 && from < max }
    }
    if !has_room(from_h, horizontal, max_h) && !has_room(from_v, vertical, max_v) {
        return false;
    }

    if !running {
        let key = track(presenter);
        let token = add_rendering_handler(on_wheel_motion_frame, key);
        scroll_state_mut(presenter, |state| {
            state.managed.wheel_h.start(drawn_h);
            state.managed.wheel_v.start(drawn_v);
            state.managed.wheel_token = Some(token);
        });
    }
    // The wheel motion takes over from a coasting fling.
    stop_fling(presenter);
    scroll_state_mut(presenter, |state| {
        state.managed.touch_inertia = false;
        state.managed.wheel_h.add_distance(horizontal);
        state.managed.wheel_v.add_distance(vertical);
    });
    true
}

/// `StopWheelMotion` (`Managed.cs:832-848`).
pub(crate) fn stop_wheel_motion(presenter: &DependencyObject) {
    let token = scroll_state_mut(presenter, |state| {
        let token = state.managed.wheel_token.take();
        if token.is_some() {
            state.managed.wheel_h.stop();
            state.managed.wheel_v.stop();
        }
        token
    });
    if let Some(token) = token {
        remove_rendering_handler(token);
    }
}

/// `StopWheelMotionAndPublishFinalOffsets` (`Managed.cs:854-863`).
fn stop_wheel_motion_and_publish_final_offsets(presenter: &DependencyObject) {
    if !is_wheel_motion_running(presenter) {
        return;
    }
    stop_wheel_motion(presenter);
    set(
        presenter,
        None,
        None,
        None,
        ScrollOptions { disable_animation: true, is_wheel_motion: true, ..Default::default() },
    );
}

/// `IsScrollAnimationInProgress`: an animated `ChangeView` is in flight.
pub(crate) fn is_scroll_animation_in_progress(presenter: &DependencyObject) -> bool {
    scroll_state(presenter, |state| state.managed.animation.is_some())
}

/// Whether a wheel motion is running (`_isWheelMotionRunning`).
pub(crate) fn is_wheel_motion_running(presenter: &DependencyObject) -> bool {
    scroll_state(presenter, |state| state.managed.wheel_token.is_some())
}

/// `OnWheelMotionFrame` (`Managed.cs:865-890`), the `CompositionTarget.Rendering` handler.
fn on_wheel_motion_frame(ctx: usize, rendering_time_ns: u64) {
    let Some(presenter) = lookup(ctx) else {
        return;
    };
    // The frame raise captures its handler list, so a motion stopped earlier in this frame
    // must not write back its position.
    if !is_wheel_motion_running(&presenter) {
        return;
    }
    let (max_h, max_v) = max_offsets(&presenter, false);
    let (running, h, v) = scroll_state_mut(&presenter, |state| {
        let running_h = state.managed.wheel_h.tick(rendering_time_ns, 0.0, max_h);
        let running_v = state.managed.wheel_v.tick(rendering_time_ns, 0.0, max_v);
        (running_h || running_v, state.managed.wheel_h.position(), state.managed.wheel_v.position())
    });
    if !running {
        stop_wheel_motion(&presenter);
    }
    set(
        &presenter,
        Some(h),
        Some(v),
        None,
        ScrollOptions { disable_animation: true, is_intermediate: running, is_wheel_motion: true, ..Default::default() },
    );
}

// ---- Touch fling ----

/// `StartFling` (`Managed.cs:640-663`): velocities in logical pixels per second of the pointer. A
/// velocity that is not a finite number starts none, nor does a finger that rested.
fn start_fling(presenter: &DependencyObject, velocity_x: f64, velocity_y: f64) {
    stop_fling(presenter);
    stop_wheel_motion(presenter);
    if !velocity_x.is_finite() || !velocity_y.is_finite() {
        return;
    }
    let fling_h = ScrollFlingSimulation::create(0.0, -velocity_x);
    let fling_v = ScrollFlingSimulation::create(0.0, -velocity_y);
    if fling_h.duration() == 0.0 && fling_v.duration() == 0.0 {
        return;
    }
    let key = track(presenter);
    let token = add_rendering_handler(on_fling_frame, key);
    scroll_state_mut(presenter, |state| {
        state.managed.fling_h = fling_h;
        state.managed.fling_v = fling_v;
        state.managed.fling_position_h = 0.0;
        state.managed.fling_position_v = 0.0;
        state.managed.fling_start_ns = None;
        state.managed.fling_token = Some(token);
    });
}

/// `StopFling` (`Managed.cs:665-679`), and the end of a zoom that moves on.
fn stop_fling(presenter: &DependencyObject) {
    let token = scroll_state_mut(presenter, |state| {
        state.managed.zoom_inertia = None;
        state.managed.fling_token.take()
    });
    if let Some(token) = token {
        remove_rendering_handler(token);
    }
}

/// `StopFlingAndPublishFinalOffsets` (`Managed.cs:685-694`).
pub(crate) fn stop_fling_and_publish_final_offsets(presenter: &DependencyObject) {
    if !is_gliding(presenter) {
        return;
    }
    stop_fling(presenter);
    set(presenter, None, None, None, ScrollOptions { disable_animation: true, is_touch: true, ..Default::default() });
}

/// Whether a touch fling is running (`_isFlingRunning`).
pub(crate) fn is_fling_running(presenter: &DependencyObject) -> bool {
    scroll_state(presenter, |state| state.managed.fling_token.is_some() && state.managed.zoom_inertia.is_none())
}

/// Whether the frames of the fling run, for a pan or for the zoom.
fn is_gliding(presenter: &DependencyObject) -> bool {
    scroll_state(presenter, |state| state.managed.fling_token.is_some())
}

/// Whether the content moves on after a finger or the wheel.
pub(crate) fn is_coasting(presenter: &DependencyObject) -> bool {
    is_gliding(presenter) || is_wheel_motion_running(presenter)
}

/// Less than this of a step in pixels is no movement.
const FLING_STEP_EPSILON: f64 = 0.5;

/// `OnFlingFrame` (`Managed.cs:710-754`), the `CompositionTarget.Rendering` handler. Uno writes the
/// positions of the simulations as offsets; here each frame is a step in pixels, as WinUI's
/// DirectManipulation sends deltas during inertia (`tracking/deviations/13-03-fling-steps.md`).
fn on_fling_frame(ctx: usize, rendering_time_ns: u64) {
    let Some(presenter) = lookup(ctx) else {
        return;
    };
    if !is_gliding(&presenter) {
        return;
    }
    let (managed, start) = scroll_state_mut(&presenter, |state| {
        // One interval back, so the first frame advances by the step the drag was producing.
        let start = *state
            .managed
            .fling_start_ns
            .get_or_insert(rendering_time_ns.saturating_sub(FRAME_INTERVAL_NS));
        (state.managed, start)
    });
    let elapsed = rendering_time_ns.saturating_sub(start) as f64 / 1e9;
    if let Some(zoom) = managed.zoom_inertia {
        zoom_frame(&presenter, zoom, elapsed);
        return;
    }
    // Each axis against its own curve. It ends with its time, or when its content no longer follows.
    let step = |horizontal: bool, fling: ScrollFlingSimulation, last: f64| {
        let position = fling.position(elapsed);
        let wanted = position - last;
        let (offset, used) = scroll_axis_by_pixels(&presenter, horizontal, wanted);
        let runs = elapsed < fling.duration()
            && (wanted.abs() < FLING_STEP_EPSILON || used.abs() >= FLING_STEP_EPSILON);
        // An axis that ended stands: its curve would go on pushing against the edge.
        let (fling, position) = if runs { (fling, position) } else { (ScrollFlingSimulation::default(), 0.0) };
        (offset, runs, fling, position)
    };
    let (h, runs_h, fling_h, position_h) = step(true, managed.fling_h, managed.fling_position_h);
    let (v, runs_v, fling_v, position_v) = step(false, managed.fling_v, managed.fling_position_v);
    scroll_state_mut(&presenter, |state| {
        let managed = &mut state.managed;
        (managed.fling_h, managed.fling_position_h) = (fling_h, position_h);
        (managed.fling_v, managed.fling_position_v) = (fling_v, position_v);
    });
    if runs_h || runs_v {
        set(
            &presenter,
            Some(h),
            Some(v),
            None,
            ScrollOptions {
                disable_animation: true,
                is_touch: true,
                is_intermediate: true,
                is_inertial: true,
                ..Default::default()
            },
        );
    } else {
        // `CompleteTouchInertia`: the recogniser's coast cannot be completed through the seam, so its
        // completion (if later) finds nothing left to do.
        end_motion(&presenter, Some(at_whole_item(&presenter, true, h)), Some(at_whole_item(&presenter, false, v)), true);
    }
}

// ---- Zoom without fingers ----

/// Lets the zoom move to `to`, or to the limit before it. False when it stands there, or cannot move.
fn start_zoom(presenter: &DependencyObject, to: f32, centre: Point, way: Option<ScrollFlingSimulation>) -> bool {
    let from = current_view(presenter);
    let Some(((to, ..), _)) = zoomed_view(presenter, from, to, centre, Point { x: 0.0, y: 0.0 }) else {
        return false;
    };
    if to == from.0 {
        return false;
    }
    stop_fling(presenter);
    stop_wheel_motion(presenter);
    let key = track(presenter);
    let token = add_rendering_handler(on_fling_frame, key);
    scroll_state_mut(presenter, |state| {
        state.managed.zoom_inertia = Some(ZoomInertia { from, to, centre, way });
        state.managed.fling_start_ns = None;
        state.managed.fling_token = Some(token);
    });
    true
}

/// At the end of a gesture that zoomed: sends the zoom to its mandatory snap point, unless it is there.
fn start_zoom_snap(presenter: &DependencyObject, scroller: &DependencyObject) -> bool {
    let pinch = scroll_state(presenter, |state| state.managed.pinch.filter(|_| state.managed.is_started));
    let Some(pinch) = pinch.filter(|_| can_zoom(presenter, scroller)) else {
        return false;
    };
    let to = scroll_viewer_snap_points::adjust_zoom_factor_for_snap_points(scroller, zoom_factor(presenter));
    start_zoom(presenter, to, pinch.centre, None)
}

/// The last finger left: lets the zoom glide out as if the distance of the fingers went on with its
/// speed. It ends inside the limits, and on a snap point where the kind is mandatory. False when the
/// fingers had no speed any more, or something else moves the content.
fn start_zoom_inertia(presenter: &DependencyObject, released_us: u64) -> bool {
    let managed = scroll_state(presenter, |state| state.managed);
    let is_open = managed.is_started
        && managed.fling_token.is_none()
        && managed.wheel_token.is_none()
        && managed.animation.is_none();
    let released_ms = released_us as f64 / 1000.0;
    let Some(pinch) = managed
        .pinch
        .filter(|pinch| is_open && pinch.distance >= 1.0 && released_ms - pinch.time_ms <= ZOOM_INERTIA_MAX_REST_MS)
    else {
        return false;
    };
    let Some(scroller) = scroller(presenter).filter(|scroller| {
        can_zoom(presenter, scroller) && get_bool(scroller, PROP_SCROLLVIEWER_ISZOOMINERTIAENABLED)
    }) else {
        return false;
    };
    // Without the release time: the fingers leave one after the other, and the rest is limited above.
    let Some((speed, _)) = managed.distance_tracker.velocity(None).filter(|(speed, _)| speed.is_finite()) else {
        return false;
    };
    let way = ScrollFlingSimulation::create(0.0, speed * 1000.0);
    if way.duration() == 0.0 {
        return false;
    }
    let (min, max) = zoom_bounds(presenter);
    let scale = (pinch.distance + way.final_position()) / pinch.distance;
    let to = ((f64::from(managed.zoom_factor) * scale) as f32).clamp(min, max);
    let to = scroll_viewer_snap_points::adjust_zoom_factor_for_snap_points(&scroller, to);
    start_zoom(presenter, to, pinch.centre, Some(way))
}

/// One frame of the zoom, always from where it began, so that the last one is at the view which
/// [`resting_view`] named in the first. It ends with its time, or when nothing is left to zoom.
fn zoom_frame(presenter: &DependencyObject, zoom: ZoomInertia, elapsed: f64) {
    let token = scroll_state(presenter, |state| state.managed.fling_token);
    let progress = zoom.progress(elapsed);
    let from = f64::from(zoom.from.0);
    let wanted = (from + (f64::from(zoom.to) - from) * progress.unwrap_or(1.0)) as f32;
    // `set` takes no smaller step than this, and the last one has to be exact.
    let near = |zoom: f32| (wanted - zoom).abs() <= ZOOM_EPSILON;
    let current = zoom_factor(presenter);
    let wanted = if near(zoom.to) { zoom.to } else if near(current) { current } else { wanted };
    let next = scroller(presenter)
        .filter(|scroller| can_zoom(presenter, scroller))
        .and_then(|_| zoomed_view(presenter, zoom.from, wanted, zoom.centre, Point { x: 0.0, y: 0.0 }));
    if let Some(((to, h, v), _)) = next {
        let options = ScrollOptions {
            disable_animation: true,
            is_touch: true,
            is_intermediate: true,
            is_inertial: true,
            ..Default::default()
        };
        set(presenter, Some(h), Some(v), Some(to), options);
    }
    // A handler may have stopped it, or begun another motion.
    if (progress.is_none() || next.is_none()) && scroll_state(presenter, |state| state.managed.fling_token) == token {
        end_motion(presenter, None, None, true);
    }
}

// ---- Direct manipulation (IDirectManipulationHandler) ----

/// `ScrollableOffsets` (`Managed.cs:1283-1310`) from `GetScrollableOffsets` (:94-125): `up`
/// and `left` are never positive, `down` and `right` never negative. On the stacking axis of an item
/// panel each is one pixel or what is left of it: its callers ask only whether there is room.
#[derive(Clone, Copy, Debug)]
struct ScrollableOffsets {
    up: f64,
    down: f64,
    left: f64,
    right: f64,
}

impl ScrollableOffsets {
    fn vertically(&self) -> bool {
        self.up < 0.0 || self.down > 0.0
    }

    fn horizontally(&self) -> bool {
        self.left < 0.0 || self.right > 0.0
    }

    /// `IsValid(GetDirection(velocities))`: room in the direction the content is flung.
    fn is_valid(&self, velocity_x: f64, velocity_y: f64) -> bool {
        (velocity_y > 0.0 && self.up < 0.0)
            || (velocity_y < 0.0 && self.down > 0.0)
            || (velocity_x > 0.0 && self.left < 0.0)
            || (velocity_x < 0.0 && self.right > 0.0)
    }
}

fn scrollable_offsets(presenter: &DependencyObject) -> ScrollableOffsets {
    let (h, v) = target_offsets(presenter);
    let room = |horizontal: bool, offset: f64| match stacking_panel(presenter, horizontal) {
        Some(panel) => (ovp::limit_pixel_delta(&panel, -1.0, horizontal), ovp::limit_pixel_delta(&panel, 1.0, horizontal)),
        None => (-offset, pixel_length(presenter, horizontal) - offset),
    };
    let (up, down) = if can_vertically_scroll(presenter) { room(false, v) } else { (0.0, 0.0) };
    let (left, right) = if can_horizontally_scroll(presenter) { room(true, h) } else { (0.0, 0.0) };
    ScrollableOffsets { up, down, left, right }
}

const DM_HANDLER: DirectManipulationHandlerFns = DirectManipulationHandlerFns {
    on_starting: dm_on_starting,
    on_delta: dm_on_delta,
    on_inertia_starting: dm_on_inertia_starting,
    on_completed: dm_on_completed,
    on_inertia_interrupted: Some(dm_on_inertia_interrupted),
};

/// `HookScrollEvents`'s touch half (`Managed.cs:253-257`): registers the presenter's
/// direct-manipulation handler. The ScrollViewer keeps the id and unregisters it.
pub(crate) fn hook_direct_manipulation(presenter: &Strong<DependencyObject>) -> DmHandlerId {
    let key = track(presenter);
    register_direct_manipulation_handler(presenter, DM_HANDLER, key)
}

/// Removes a handler registered by [`hook_direct_manipulation`].
pub(crate) fn unhook_direct_manipulation(id: DmHandlerId) {
    unregister_direct_manipulation_handler(id);
}

/// Whether two fingers zoom the content. An item panel is not zoomed
/// (`tracking/deviations/13-06-pinch-zoom.md`).
fn can_zoom(presenter: &DependencyObject, scroller: &DependencyObject) -> bool {
    get_enum(scroller, PROP_SCROLLVIEWER_ZOOMMODE) == ZOOM_MODE_ENABLED && scroll_info_provider(presenter).is_none()
}

/// `ComputeAcceptedManipulationModes` (`Managed.cs:924-963`). Content that fits can still be zoomed.
fn accepted_manipulation_modes(presenter: &DependencyObject) -> ManipulationModes {
    let mut mode = MANIPULATION_MODE_NONE;
    let scrollable = scrollable_offsets(presenter);
    if scrollable.horizontally() {
        mode |= MANIPULATION_MODE_TRANSLATE_X;
    }
    if scrollable.vertically() {
        mode |= MANIPULATION_MODE_TRANSLATE_Y;
    }
    let Some(sv) = scroller(presenter) else {
        return mode;
    };
    // With nothing to pan the ancestors' handlers have the finger.
    if mode != MANIPULATION_MODE_NONE {
        if get_bool(&sv, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED) {
            mode |= MANIPULATION_MODE_TRANSLATE_INERTIA;
        }
        if get_bool(&sv, PROP_SCROLLVIEWER_ISHORIZONTALRAILENABLED) {
            mode |= MANIPULATION_MODE_TRANSLATE_RAILS_X;
        }
        if get_bool(&sv, PROP_SCROLLVIEWER_ISVERTICALRAILENABLED) {
            mode |= MANIPULATION_MODE_TRANSLATE_RAILS_Y;
        }
    }
    if can_zoom(presenter, &sv) {
        mode |= MANIPULATION_MODE_SCALE;
    }
    mode
}

/// `TryEnableDirectManipulation` (`Managed.cs:892-906`), `OnStarting` (:911-918) and the
/// interrupt half of `OnInertiaInterrupted`/`OnStarted` (:969-987).
fn dm_on_starting(ctx: usize, _element: &DependencyObject, contact: &DmContact) -> ManipulationModes {
    if !matches!(contact.device, PointerDeviceType::Touch | PointerDeviceType::Pen) {
        return MANIPULATION_MODE_NONE;
    }
    let Some(presenter) = lookup(ctx) else {
        return MANIPULATION_MODE_NONE;
    };
    // A touch/pen press invalidates any armed offset intent (`Managed.cs:899-901`).
    if let Some(scroller) = scroller(&presenter) {
        scroll_viewer::clear_offset_intents(&scroller);
        // `DMManipulationStarting` by touch (ScrollViewer_Partial.cpp:12944-12950).
        scroll_viewer::with_scroll_viewer_data(&scroller, |data| data.prefer_mouse_indicators = false);
    }
    // A press stops a wheel motion, and stops a coasting fling where it is.
    stop_wheel_motion_and_publish_final_offsets(&presenter);
    scroll_state_mut(&presenter, |state| state.managed.touch_inertia = false);
    stop_fling_and_publish_final_offsets(&presenter);
    let modes = accepted_manipulation_modes(&presenter);
    scroll_state_mut(&presenter, |state| {
        state.managed.velocity_tracker.reset();
        state.managed.distance_tracker.reset();
        state.managed.pointer_count = 1;
        if !state.managed.is_started {
            state.managed.pinch = None;
        }
        state.managed.claimed_modes = modes;
        state.managed.ends_in_measure = false;
    });
    modes
}

/// `CanAddPointerAt` + `OnInertiaInterrupted` (`Managed.cs:969-987`, `DirectManipulation.cs:177-192`):
/// a touch or pen press on content this presenter is flinging stops the fling where it is
/// (publishing the final offsets) and is swallowed, so nothing under the finger is invoked.
fn dm_on_inertia_interrupted(ctx: usize, contact: &DmContact) -> bool {
    if !matches!(contact.device, PointerDeviceType::Touch | PointerDeviceType::Pen) {
        return false;
    }
    let Some(presenter) = lookup(ctx) else {
        return false;
    };
    if !is_gliding(&presenter) {
        return false;
    }
    stop_fling_and_publish_final_offsets(&presenter);
    true
}

/// `OnUpdated` (`Managed.cs:990-1066`): consumes what the presenter can scroll and returns the
/// remainder for the next handler.
fn dm_on_delta(ctx: usize, args: &DmDeltaArgs) -> ManipulationDelta {
    let mut remainder = args.delta;
    let Some(presenter) = lookup(ctx) else {
        return remainder;
    };
    let Some(sv) = scroller(&presenter) else {
        return remainder;
    };
    // Inertia is settled by the fling, never by the recogniser's processor. The fingers may outlive the
    // place of the ScrollViewer in the tree.
    if remainder.is_empty() || args.is_inertial || !live_tree::is_live(&presenter) {
        return remainder;
    }
    // A scroll of the app during the gesture does not pull the content back after it.
    scroll_viewer::clear_offset_intents(&sv);
    // The zoom may be on its way to its point: the fingers take it over.
    stop_fling(&presenter);
    let (last_count, last_centre, claimed_modes) = scroll_state_mut(&presenter, |state| {
        let managed = &mut state.managed;
        managed.is_held = true;
        // Input time, not dispatch time.
        let time_ms = args.timestamp_us as f64 / 1000.0;
        if managed.pointer_count != args.pointer_count {
            // The position jumps between the one finger and the centre of two.
            managed.velocity_tracker.reset();
            if args.pointer_count > 1 {
                managed.distance_tracker.reset();
            }
        } else if args.pointer_count == 1 {
            managed.velocity_tracker.add_position(time_ms, args.position.x, args.position.y);
        }
        if args.pointer_count > 1 {
            managed.distance_tracker.add_position(time_ms, args.pointer_distance, 0.0);
        }
        (
            std::mem::replace(&mut managed.pointer_count, args.pointer_count),
            std::mem::replace(&mut managed.centre, args.position),
            managed.claimed_modes,
        )
    });
    let options = ScrollOptions { disable_animation: true, is_touch: true, is_intermediate: true, ..Default::default() };
    let mut pan = remainder.translation;
    if args.pointer_count > 1 && can_zoom(&presenter, &sv) {
        // On an axis that nobody claimed, because the content fitted when the gesture began, the
        // recogniser reports no pan. The content may have grown since, so the centre tells it.
        let unreported = |mode: ManipulationModes, reported: f64, last: f64, now: f64| {
            if last_count > 1 && claimed_modes & mode == 0 && reported == 0.0 { now - last } else { 0.0 }
        };
        let previous = args.previous_position;
        let more_x = unreported(MANIPULATION_MODE_TRANSLATE_X, pan.x, last_centre.x, previous.x);
        let more_y = unreported(MANIPULATION_MODE_TRANSLATE_Y, pan.y, last_centre.y, previous.y);
        pan = Point { x: pan.x + more_x, y: pan.y + more_y };
        let centre = window_to_element(&presenter, Point { x: previous.x - more_x, y: previous.y - more_y });
        // Not for a ScrollViewer around the one that took the scale.
        let pinch_now = Pinch {
            centre: window_to_element(&presenter, args.position),
            distance: args.pointer_distance,
            time_ms: args.timestamp_us as f64 / 1000.0,
        };
        scroll_state_mut(&presenter, |state| {
            if remainder.scale != 1.0 || state.managed.pinch.is_some() {
                state.managed.pinch = Some(pinch_now);
            }
        });
        let left = pinch(&presenter, centre, window_vector_to_element(&presenter, pan), remainder.scale, options);
        let left = element_vector_to_window(&presenter, left);
        // This one takes the scale, also at its limits, so no other one zooms.
        remainder.scale = 1.0;
        remainder.expansion = 0.0;
        remainder.translation =
            Point { x: if more_x == 0.0 { left.x } else { 0.0 }, y: if more_y == 0.0 { left.y } else { 0.0 } };
    } else {
        remainder.translation = scroll_by_window_pixels(&presenter, pan, options);
    }

    // Scroll chaining: the remainder goes to the next handler out unless this ScrollViewer opts out.
    scroll_viewer_scroll_chaining::absorb_unchained_remainder(&sv, &mut remainder, (true, true));
    remainder
}

/// `OnInertiaStarting` (`Managed.cs:1069-1233`): with a single snap type (`OptionalSingle` /
/// `MandatorySingle`) the projected end of the coast is snapped and animated to
/// (`Managed.cs:1139-1180`); otherwise the release delta is applied and the fling launched with
/// the fitted velocity, whose final publish settles on a mandatory snap point.
fn dm_on_inertia_starting(ctx: usize, args: &DmInertiaStartingArgs, is_handled: bool) -> bool {
    let Some(presenter) = lookup(ctx) else {
        return false;
    };
    let claims = !is_handled
        && live_tree::is_live(&presenter)
        && (start_coast(&presenter, args) || start_zoom_inertia(&presenter, args.timestamp_us));
    lift(&presenter);
    claims
}

/// The coast of [`dm_on_inertia_starting`]: whether this presenter takes it.
fn start_coast(presenter: &Strong<DependencyObject>, args: &DmInertiaStartingArgs) -> bool {
    let Some(sv) = scroller(presenter) else {
        return false;
    };
    if !get_bool(&sv, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED) {
        return false;
    }
    let linear = window_vector_to_element(presenter, args.velocities.linear);
    let scrollable = scrollable_offsets(presenter);
    // `hasValidSnapPoints`: a configured snap type lets the presenter settle inertia even when
    // there is no room left to scroll (a drag that ends mid-item still snaps to a boundary).
    let has_snap_points = (scroll_viewer_snap_points::snap_points_type(&sv, true)
        != scroll_viewer_snap_points::SNAP_POINTS_TYPE_NONE
        && scroll_viewer_snap_points::axis_has_snap_points(&sv, true))
        || (scroll_viewer_snap_points::snap_points_type(&sv, false)
            != scroll_viewer_snap_points::SNAP_POINTS_TYPE_NONE
            && scroll_viewer_snap_points::axis_has_snap_points(&sv, false));
    if !scrollable.is_valid(linear.x, linear.y) && !has_snap_points {
        // Nothing to scroll in that direction: another handler may take the inertia.
        return false;
    }

    // The stacking axis of an item panel provides no snap points, so its type decides: only
    // `MandatorySingle` keeps the flick from running.
    let should_snap = |horizontal: bool, velocity: f64| {
        if stacking_panel(presenter, horizontal).is_some() {
            velocity != 0.0
                && scroll_viewer_snap_points::mandatory_item_type(&sv, horizontal)
                    == Some(scroll_viewer_snap_points::SNAP_POINTS_TYPE_MANDATORY_SINGLE)
        } else {
            scroll_viewer_snap_points::is_single_snap_points_type(scroll_viewer_snap_points::snap_points_type(
                &sv, horizontal,
            ))
        }
    };
    let should_snap_horizontally = scrollable.horizontally() && should_snap(true, linear.x);
    let should_snap_vertically = scrollable.vertically() && should_snap(false, linear.y);

    // Fitted over the recent gesture; the release time reveals a finger that rested.
    let fitted = scroll_state(presenter, |state| {
        state.managed.velocity_tracker.velocity(Some(args.timestamp_us as f64 / 1000.0))
    });
    let speed =
        fitted.map_or(linear, |(x, y)| window_vector_to_element(presenter, Point { x, y }));
    // Only along the axes the gesture moves this content (a railed axis has a zero velocity).
    let velocity_x = if scrollable.horizontally() && linear.x != 0.0 { speed.x * 1000.0 } else { 0.0 };
    let velocity_y = if scrollable.vertically() && linear.y != 0.0 { speed.y * 1000.0 } else { 0.0 };

    scroll_state_mut(presenter, |state| {
        state.managed.touch_inertia = true;
        state.managed.is_held = true;
    });

    // The release's own delta is committed by the recogniser without an update. No other handler sees
    // it once this one claims the coast, so its rest is handed out here. A finger that lifts in place
    // leaves a running animated scroll alone.
    let mut rest = args.delta;
    if rest.translation.x != 0.0 || rest.translation.y != 0.0 {
        rest.translation = scroll_by_window_pixels(
            presenter,
            rest.translation,
            ScrollOptions { disable_animation: true, is_intermediate: true, ..Default::default() },
        );
        scroll_viewer_scroll_chaining::absorb_unchained_remainder(&sv, &mut rest, (true, true));
        scroll_viewer_scroll_chaining::chain_release_from_descendant(&sv, -rest.translation.x, -rest.translation.y);
    }
    let should_snap = should_snap_horizontally || should_snap_vertically;
    if should_snap {
        // The snap points are looked up from the offsets of the ScrollViewer.
        scroll_viewer::apply_pending_update(&sv);
    }
    // A handler may have scrolled programmatically, ending the hand-off.
    if !scroll_state(presenter, |state| state.managed.touch_inertia) {
        return true;
    }

    // The zoom glides out, unless the last finger of a pinch went on with a speed of its own.
    let pans = fitted.is_some() && velocity_x.hypot(velocity_y) >= 1.0;
    if !pans && start_zoom_inertia(presenter, args.timestamp_us) {
        return true;
    }

    if should_snap {
        let (h, v) = target_offsets(presenter);
        let is_item_panel = scroll_info_provider(presenter).is_some();
        let projected = |horizontal: bool, start: f64, velocity: f64| {
            if stacking_panel(presenter, horizontal).is_some() {
                next_item(start, velocity)
            } else {
                ScrollFlingSimulation::create(start, -velocity).final_position()
            }
        };
        let mut horizontal = should_snap_horizontally.then(|| projected(true, h, velocity_x));
        let mut vertical = should_snap_vertically.then(|| projected(false, v, velocity_y));
        scroll_viewer_snap_points::adjust_offsets_for_snap_points(
            &sv,
            &mut horizontal,
            &mut vertical,
            None,
            false,
        );
        if is_item_panel {
            // Never animated.
            end_motion(presenter, horizontal, vertical, false);
            return true;
        }
        // Uno completes the gesture first so a parent scroller does not also claim the coast;
        // the port leaves the recogniser's inertia unclaimed by the offsets, and its completion
        // (inertial) is ignored by `dm_on_completed`.
        set(presenter, horizontal, vertical, None, ScrollOptions::default());
    } else {
        start_fling(presenter, velocity_x, velocity_y);
    }
    // The content may move only now.
    if is_scroll_animation_in_progress(presenter)
        || (is_fling_running(presenter) && scrollable.is_valid(velocity_x, velocity_y))
    {
        start_gesture(presenter);
    }
    true
}

/// `OnCompleted` (`Managed.cs:1236-1252`). After a coast there is nothing to do: the fingers left when it
/// began, and what moves the content ends the gesture. A new press may be on the content already.
fn dm_on_completed(ctx: usize, args: Option<&DmCompletedArgs>) {
    let Some(presenter) = lookup(ctx) else {
        return;
    };
    if args.is_some_and(|args| args.is_inertial) {
        return;
    }
    if let Some(args) = args.filter(|args| !args.is_cancelled)
        && live_tree::is_live(&presenter)
    {
        start_zoom_inertia(&presenter, args.timestamp_us);
    }
    lift(&presenter);
}

// ---- Lifetime ----

/// `OnUnloaded` (`Managed.cs:215-232`): everything ends where the content stands. An item panel runs no
/// layout for it.
pub(crate) fn on_unloaded(presenter: &DependencyObject) {
    let publishes = scroll_state_mut(presenter, |state| {
        let managed = &mut state.managed;
        managed.is_held = false;
        managed.touch_inertia = false;
        managed.is_started || managed.wheel_token.is_some() || managed.fling_token.is_some()
    });
    stop_wheel_motion(presenter);
    stop_fling(presenter);
    stop_animation(presenter);
    if publishes {
        let options =
            ScrollOptions { disable_animation: true, is_touch: true, is_abandoned: true, ..Default::default() };
        set(presenter, None, None, None, options);
    }
}

/// `IsInMotion` (`Managed.cs:44-48`): a touch manipulation, a fling, a wheel motion or an
/// animated scroll owns the offsets.
pub(crate) fn is_in_motion(presenter: &DependencyObject) -> bool {
    scroll_state(presenter, |state| {
        let managed = &state.managed;
        managed.is_started
            || managed.fling_token.is_some()
            || managed.wheel_token.is_some()
            || managed.animation.is_some()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scroll_content_presenter::ScrollContentPresenter;

    #[test]
    fn a_speed_that_is_not_finite_starts_no_fling() {
        let presenter = ScrollContentPresenter::create();
        for (x, y) in [(f64::NAN, 0.0), (0.0, f64::NAN), (f64::INFINITY, 0.0), (100.0, f64::NEG_INFINITY)] {
            start_fling(&presenter, x, y);
            assert!(!is_fling_running(&presenter), "({x}, {y})");
        }
        start_fling(&presenter, 0.0, 100.0);
        assert!(is_fling_running(&presenter));
        stop_fling(&presenter);
    }

    #[test]
    fn set_refuses_a_zoom_that_is_not_finite() {
        let presenter = ScrollContentPresenter::create();
        let now = ScrollOptions { disable_animation: true, ..Default::default() };
        assert!(set(&presenter, None, None, Some(2.0), now));
        for zoom in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(!set(&presenter, Some(5.0), Some(5.0), Some(zoom), now), "{zoom}");
            assert_eq!(zoom_factor(&presenter), 2.0, "after {zoom}");
        }
        assert!(set(&presenter, None, None, Some(3.0), now), "the next valid call works");
        assert_eq!(zoom_factor(&presenter), 3.0);
    }
}
