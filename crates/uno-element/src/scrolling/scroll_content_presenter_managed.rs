//! The managed scrolling half of `ScrollContentPresenter`: offsets set by input, the wheel
//! path and the presenter-to-ScrollViewer notification (LAYT-05).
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
//! (`ScrollContentPresenter.Managed.cs:535-541`).
//!
//! Ported members:
//! - `Set` (`Managed.cs:339-447`): offsets validated against the ScrollViewer's
//!   `ScrollableWidth`/`ScrollableHeight` (the presenter's own extent minus viewport without a
//!   scroller), a wheel-motion-free set stops the wheel motion, and a change (or any wheel frame)
//!   is applied and published.
//! - `Updated`/`UpdateOffsets` (`Managed.cs:450-490`): `ScrollViewer.OnPresenterScrolled` is
//!   called when `(h, v, isIntermediate)` differs from the last published triple.
//! - `PointerWheelScroll` (`ScrollContentPresenter.cs:218-326`) with `GetVerticalScrollWheelDelta`/
//!   `GetHorizontalScrollWheelDelta` (`ScrollContentPresenter.mux.cs:18-26`): 15% of the
//!   presenter's desired size per 120-unit notch, capped at that size; Shift or a horizontal
//!   wheel scrolls horizontally. `Handled` is whether the presenter took the notch, so a notch
//!   with no room left bubbles to an outer ScrollViewer.
//! - `AddWheelImpulse`, `StopWheelMotion` and `OnWheelMotionFrame` (`Managed.cs:756-848`,
//!   `:865-890`) over [`ScrollWheelSimulation`]. The frame
//!   driver is `CompositionTarget.Rendering`, subscribed with `add_rendering_handler` only while
//!   the motion runs and removed when it settles (T-07-09).
//!
//! The wheel handler is subscribed by the ScrollViewer on itself, as Uno's presenter subscribes
//! to `sv.PointerWheelChanged` (`Managed.cs:243-262`): it is the only wheel subscriber, and
//! `ScrollContentPresenter` handles no wheel input of its own.
//!
//! Deferred: Ctrl+wheel zoom (`ScrollContentPresenter.cs:239-270`) and zoom in `Set` to 07-19;
//! touch direct manipulation, fling, animated `ChangeView` and offset intents to 07-40; the
//! `ScrollOffsets`/`InvalidateViewport` effective-viewport update in `UpdateOffsets` to 07-18.
//! `OnUnloaded`'s `StopWheelMotionAndPublishFinalOffsets` (`Managed.cs:206-222`, `:854-863`) goes
//! with the touch unload path in 07-40: until then a presenter unloaded mid-motion finishes its
//! 220 ms curve, and a dropped one ends its subscription on the next frame.
//! The iOS/macOS immediate wheel path (`ScrollContentPresenter.cs:287-299`) and the Uno-only
//! `IsPointerWheelReversed` attached property are not ported.

use std::cell::RefCell;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{PROP_SCROLLVIEWER_SCROLLABLEHEIGHT, PROP_SCROLLVIEWER_SCROLLABLEWIDTH, TYPE_SCROLLVIEWER};
use uno_props::{DependencyObject, RoutedEventArgs, Value};
use uno_types::SizeF;

use crate::composition_target::{RenderingToken, add_rendering_handler, remove_rendering_handler};
use crate::content_presenter::hosted_ui_element_content;
use crate::pointer::PointerRoutedEventArgs;
use crate::scroll_content_presenter::{
    can_horizontally_scroll, can_vertically_scroll, scroll_state, scroll_state_mut, validate_input_offset,
};
use crate::scrolling::scroll_viewer;
use crate::scrolling::scroll_wheel_simulation::ScrollWheelSimulation;
use crate::ui_element::UIElement;

/// `ScrollViewerDefaultMouseWheelDelta` (`ScrollContentPresenter.mux.cs:18`, WinUser.h
/// `WHEEL_DELTA`).
const SCROLL_VIEWER_DEFAULT_MOUSE_WHEEL_DELTA: f64 = 120.0;
/// `VirtualKeyModifiers.Control` / `Shift`.
const VIRTUAL_KEY_MODIFIER_CONTROL: u32 = 0x1;
const VIRTUAL_KEY_MODIFIER_SHIFT: u32 = 0x4;

/// The managed fields of `ScrollContentPresenter` (`Managed.cs:34-69`), kept in the layout
/// half's `ScrollState`.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ManagedScrollState {
    /// `_lastScrolledEvent`.
    last_scrolled_event: Option<(f64, f64, bool)>,
    /// `_wheelMotionH` / `_wheelMotionV`.
    wheel_h: ScrollWheelSimulation,
    wheel_v: ScrollWheelSimulation,
    /// `_wheelMotionTarget`: the Rendering subscription; `Some` is `_isWheelMotionRunning`.
    wheel_token: Option<RenderingToken>,
}

/// `ScrollOptions` (`Managed.cs:1332`); `IsTouch` and animations are 07-40's.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ScrollOptions {
    pub(crate) is_intermediate: bool,
    pub(crate) is_wheel_motion: bool,
}

thread_local! {
    /// The presenters with a running wheel motion, by address (the Rendering handler's ctx).
    static WHEEL_MOTIONS: RefCell<Vec<(usize, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
}

fn address(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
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

/// `Scroller?.ScrollableWidth ?? Math.Max(0, ExtentWidth - ViewportWidth)` and the vertical twin.
fn max_offsets(presenter: &DependencyObject) -> (f64, f64) {
    if let Some(scroller) = scroller(presenter) {
        return (
            get_f64(&scroller, PROP_SCROLLVIEWER_SCROLLABLEWIDTH),
            get_f64(&scroller, PROP_SCROLLVIEWER_SCROLLABLEHEIGHT),
        );
    }
    scroll_state(presenter, |state| {
        (
            (f64::from(state.extent.width) - f64::from(state.viewport.width)).max(0.0),
            (f64::from(state.extent.height) - f64::from(state.viewport.height)).max(0.0),
        )
    })
}

/// The managed `HorizontalOffset`/`VerticalOffset` (the layout half's requested offsets).
pub(crate) fn offsets(presenter: &DependencyObject) -> (f64, f64) {
    scroll_state(presenter, |state| (state.offset_x, state.offset_y))
}

/// `NumericExtensions.AreClose`.
fn are_close(a: f64, b: f64) -> bool {
    if a == b {
        return true;
    }
    let delta = a - b;
    let epsilon = 2.220_446_049_250_313e-16;
    let tolerance = (a.abs() + b.abs() + 10.0) * epsilon;
    -tolerance < delta && tolerance > delta
}

/// `Set(horizontalOffset, verticalOffset, options)` (`Managed.cs:339-447`, zoom deferred to
/// 07-19). Returns `success`: every requested offset was in range.
pub(crate) fn set(presenter: &DependencyObject, horizontal: Option<f64>, vertical: Option<f64>, options: ScrollOptions) -> bool {
    let mut success = true;
    let mut updated = false;
    let (max_h, max_v) = max_offsets(presenter);
    let (mut h, mut v) = offsets(presenter);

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

    if !options.is_wheel_motion {
        stop_wheel_motion(presenter);
    }

    // The wheel driver publishes its final offset with no change at all (`Managed.cs:435`).
    if (updated || options.is_wheel_motion) && hosted_ui_element_content(presenter).is_some() {
        update(presenter, h, v, options);
    }
    success
}

/// `Update(view, h, v, zoom, options)` with `DisableAnimation` (`Managed.cs:493-547`): the
/// offsets go to the layout half, which arranges the content at `-offset`.
fn update(presenter: &DependencyObject, h: f64, v: f64, options: ScrollOptions) {
    let changed = scroll_state_mut(presenter, |state| {
        let changed = state.offset_x != h || state.offset_y != v;
        state.offset_x = h;
        state.offset_y = v;
        changed
    });
    if changed {
        UIElement::invalidate_arrange(presenter);
    }
    updated(presenter, h, v, options.is_intermediate);
}

/// `Updated`/`UpdateOffsets` (`Managed.cs:450-490`); always on the UI thread here.
fn updated(presenter: &DependencyObject, h: f64, v: f64, is_intermediate: bool) {
    let event = (h, v, is_intermediate);
    let publish = scroll_state_mut(presenter, |state| {
        let publish = state.managed.last_scrolled_event != Some(event);
        state.managed.last_scrolled_event = Some(event);
        publish
    });
    if publish && let Some(scroller) = scroller(presenter) {
        scroll_viewer::on_presenter_scrolled(&scroller, h, v, is_intermediate);
    }
}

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
    let delta = f64::from(properties.mouse_wheel_delta);
    let desired: SizeF = UIElement::desired_size(presenter);

    let success = if modifiers == VIRTUAL_KEY_MODIFIER_CONTROL {
        // Ctrl+wheel zooms (07-19).
        false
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

/// `AddWheelImpulse` (`Managed.cs:756-817`): feeds a notch into the running wheel motion,
/// starting it if idle. False when there is no room left in the requested direction.
pub(crate) fn add_wheel_impulse(presenter: &DependencyObject, horizontal: f64, vertical: f64) -> bool {
    // A notch that moves nothing is still this presenter's.
    if horizontal == 0.0 && vertical == 0.0 {
        return true;
    }
    let (max_h, max_v) = max_offsets(presenter);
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
        let key = address(presenter);
        WHEEL_MOTIONS.with(|motions| {
            let mut motions = motions.borrow_mut();
            motions.retain(|(existing, _)| *existing != key);
            motions.push((key, Weak::from_ref(presenter)));
        });
        let token = add_rendering_handler(on_wheel_motion_frame, key);
        scroll_state_mut(presenter, |state| {
            state.managed.wheel_h.start(drawn_h);
            state.managed.wheel_v.start(drawn_v);
            state.managed.wheel_token = Some(token);
        });
    }
    scroll_state_mut(presenter, |state| {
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
        let key = address(presenter);
        WHEEL_MOTIONS.with(|motions| motions.borrow_mut().retain(|(existing, _)| *existing != key));
    }
}

/// Whether a wheel motion is running (`_isWheelMotionRunning`).
pub(crate) fn is_wheel_motion_running(presenter: &DependencyObject) -> bool {
    scroll_state(presenter, |state| state.managed.wheel_token.is_some())
}

/// `OnWheelMotionFrame` (`Managed.cs:865-890`), the `CompositionTarget.Rendering` handler.
fn on_wheel_motion_frame(ctx: usize, rendering_time_ns: u64) {
    let presenter = WHEEL_MOTIONS.with(|motions| {
        motions
            .borrow()
            .iter()
            .find(|(key, _)| *key == ctx)
            .map(|(_, weak)| weak.upgrade())
    });
    let Some(presenter) = presenter.flatten() else {
        // The presenter is gone: nothing can stop this subscription but the frame itself.
        WHEEL_MOTIONS.with(|motions| motions.borrow_mut().retain(|(key, _)| *key != ctx));
        return;
    };
    // The frame raise captures its handler list, so a motion stopped earlier in this frame
    // must not write back its position.
    if !is_wheel_motion_running(&presenter) {
        return;
    }
    let (max_h, max_v) = max_offsets(&presenter);
    let (running, h, v) = scroll_state_mut(&presenter, |state| {
        let running_h = state.managed.wheel_h.tick(rendering_time_ns, 0.0, max_h);
        let running_v = state.managed.wheel_v.tick(rendering_time_ns, 0.0, max_v);
        (running_h || running_v, state.managed.wheel_h.position(), state.managed.wheel_v.position())
    });
    if !running {
        stop_wheel_motion(&presenter);
    }
    set(&presenter, Some(h), Some(v), ScrollOptions { is_intermediate: running, is_wheel_motion: true });
}
