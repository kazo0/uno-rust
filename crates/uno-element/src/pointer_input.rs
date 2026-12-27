//! The pointer state machine (TREE-04): hit testing, the over chain, and pointer routed
//! events in WinUI's order.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/ContentRoot/PointerInputProcessor.cpp
//!   winui@14364e6c src/dxaml/xcp/core/input/InputServices.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/InputManager.Pointers.Managed.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/UIElement.Pointers.cs
//! Implements: Microsoft.UI.Xaml.Input.PointerRoutedEventArgs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Core/Given_InputManager.cs
//!
//! **Order (WinUI `ProcessPointerInput`, PointerInputProcessor.cpp:171).** PointerDown and
//! PointerMove run `ProcessPointerEnterLeave` (:1286) before the routed event: exits are raised
//! on the old over chain from the leaf up to the first element that is still over, then enters
//! are raised on the new chain from the hit element up to the first element that was already
//! over (pass 3 then pass 4). Each Entered/Exited is raised directly on its element
//! (`EventManager::Raise` with `bReFire`), so a shared ancestor receives neither. PointerPressed,
//! PointerMoved, PointerReleased, PointerWheelChanged and PointerCanceled bubble from the hit
//! element with `OriginalSource` set to it (`RaiseRoutedEvent`). PointerUp raises Released on the
//! hit element and then, for touch only, exits the old over chain leaf-first and drops the
//! pointer state (Uno `InputManager.Pointers.Managed.cs` `OnPointerReleasedCore`; a mouse stays
//! over the element). PointerLeave exits the whole over chain and drops the state; PointerCancel
//! raises Canceled on the over chain and drops the state.
//!
//! **Safety (T-05-09, T-05-10, ADR 0003).** Every element list is snapshotted out of the state
//! cell before any handler runs and every element is re-checked (`is_live`, `is_hit_test_visible`)
//! before it receives an event: a handler may remove or collapse an element mid-route. The over
//! chain is stored as weak references, so a removed element is never kept alive. No borrow of
//! the root's input state is held while a routed-event handler runs; a handler that re-enters
//! `window_input` is queued by the input manager and dispatched after the current event.

use std::cell::RefCell;

use uno_base::{Strong, Weak};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_BARREL, UNO_INPUT_FLAG_ERASER, UNO_INPUT_FLAG_IN_CONTACT,
    UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_INVERTED, UNO_INPUT_FLAG_LEFT_BUTTON,
    UNO_INPUT_FLAG_MIDDLE_BUTTON, UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON,
    UNO_INPUT_FLAG_X1_BUTTON, UNO_INPUT_FLAG_X2_BUTTON,
};
use uno_meta::tables::{
    EVENT_UIELEMENT_POINTERCANCELED, EVENT_UIELEMENT_POINTERENTERED,
    EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERMOVED,
    EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED,
    EVENT_UIELEMENT_POINTERWHEELCHANGED,
};
use uno_props::DependencyObject;
use uno_props::events::{EventIndex, RoutedEventArgs};
use uno_types::{Point, Rect};

use crate::content_root::ContentRoot;
use crate::event_manager::{raise_direct_event, raise_routed_event};
use crate::hit_test::{is_hit_test_visible, top_most_element_at};
use crate::input_manager::{InputResult, RootInputState};
use crate::live_tree::is_live;
use crate::pointer::{
    Pointer, PointerDeviceType, PointerPoint, PointerPointProperties, PointerRoutedEventArgs,
};

const ENTERED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERENTERED);
const EXITED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTEREXITED);
const MOVED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERMOVED);
const PRESSED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERPRESSED);
const RELEASED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERRELEASED);
const WHEEL_CHANGED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERWHEELCHANGED);
const CANCELED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERCANCELED);

/// Per-pointer state on a content root (`CPointerState`, PointerInputProcessor.cpp:249).
pub(crate) struct PointerState {
    /// The device that produced the pointer.
    pub(crate) device: PointerDeviceType,
    /// The over chain, leaf first, held weakly so a removed element is not kept alive (T-05-10).
    pub(crate) over_chain: Vec<Weak<DependencyObject>>,
    /// Whether the pointer is pressed (per pointer, not per button; Uno UIElement.Pointers.cs:1518).
    pub(crate) pressed: bool,
    /// The last point delivered for this pointer.
    pub(crate) last_point: Option<PointerPoint>,
    /// While captured: whether the pointer is publicly over the capture owner.
    pub(crate) capture_over: Option<bool>,
}

impl PointerState {
    fn new(device: PointerDeviceType) -> Self {
        PointerState {
            device,
            over_chain: Vec::new(),
            pressed: false,
            last_point: None,
            capture_over: None,
        }
    }
}

/// The pointer states of one content root.
pub(crate) type PointerMap = std::collections::HashMap<u32, PointerState>;

/// Builds the `Pointer` for an event.
fn pointer_from_event(event: &InputEvent<'_>) -> Pointer {
    Pointer {
        pointer_id: event.pointer_id as i32,
        device_type: PointerDeviceType::from(event.device),
        is_in_contact: event.flags & UNO_INPUT_FLAG_IN_CONTACT != 0,
        is_in_range: event.flags & UNO_INPUT_FLAG_IN_RANGE != 0,
    }
}

/// Builds the `PointerPointProperties` for an event.
fn properties_from_event(event: &InputEvent<'_>) -> PointerPointProperties {
    let has = |flag: u32| event.flags & flag != 0;
    PointerPointProperties {
        is_left_button_pressed: has(UNO_INPUT_FLAG_LEFT_BUTTON),
        is_right_button_pressed: has(UNO_INPUT_FLAG_RIGHT_BUTTON),
        is_middle_button_pressed: has(UNO_INPUT_FLAG_MIDDLE_BUTTON),
        is_xbutton1_pressed: has(UNO_INPUT_FLAG_X1_BUTTON),
        is_xbutton2_pressed: has(UNO_INPUT_FLAG_X2_BUTTON),
        is_barrel_button_pressed: has(UNO_INPUT_FLAG_BARREL),
        is_eraser: has(UNO_INPUT_FLAG_ERASER),
        is_inverted: has(UNO_INPUT_FLAG_INVERTED),
        is_primary: has(UNO_INPUT_FLAG_PRIMARY),
        is_in_range: has(UNO_INPUT_FLAG_IN_RANGE),
        is_canceled: event.kind == InputKind::PointerCancel,
        pressure: event.pressure,
        x_tilt: event.tilt_x,
        y_tilt: event.tilt_y,
        twist: event.twist,
        contact_rect: Rect {
            x: 0.0,
            y: 0.0,
            width: event.contact_width,
            height: event.contact_height,
        },
        mouse_wheel_delta: event.wheel_delta,
        is_horizontal_mouse_wheel: event.kind == InputKind::PointerHWheel,
        pointer_update_kind: event.update_kind,
    }
}

/// Builds the `PointerPoint` for an event.
fn pointer_point_from_event(event: &InputEvent<'_>) -> PointerPoint {
    PointerPoint {
        pointer_id: event.pointer_id as i32,
        device_type: PointerDeviceType::from(event.device),
        timestamp: (event.timestamp_ns / 1000) as i64,
        position: Point {
            x: event.x,
            y: event.y,
        },
        properties: properties_from_event(event),
    }
}

/// Builds the routed-event args carrying the pointer payload. The args of a replayed message are
/// generated (`m_isGenerated = IsReplayedMessage()`, PointerInputProcessor.cpp:373).
fn args_for(state: &RefCell<RootInputState>, event: &InputEvent<'_>, point: PointerPoint) -> RoutedEventArgs {
    let mut pointer_args =
        PointerRoutedEventArgs::new(pointer_from_event(event), event.modifiers, point, vec![point]);
    pointer_args.set_is_generated(state.borrow().is_replaying);
    let mut args = RoutedEventArgs::new();
    args.set_payload(pointer_args);
    args
}

/// The over chain at `point`, leaf first: the hit element followed by its ancestors.
fn chain_at(root: &ContentRoot, point: Point) -> Vec<Strong<DependencyObject>> {
    let Some(hit) = top_most_element_at(root, point) else {
        return Vec::new();
    };
    ancestor_chain(&hit)
}

/// `element` followed by its ancestors, leaf first.
fn ancestor_chain(element: &Strong<DependencyObject>) -> Vec<Strong<DependencyObject>> {
    let mut chain = vec![element.clone()];
    let mut current = element.clone();
    while let Some(parent) = current.parent() {
        chain.push(parent.clone());
        current = parent;
    }
    chain
}

/// Feeds one routed pointer event into the route's gesture recognisers and raises whatever
/// gesture or manipulation events they queued (TREE-05, D-12). Called after the pointer event
/// has been routed, so a tap follows `PointerReleased` bubbling to the root.
fn feed_and_raise(
    root: &ContentRoot,
    route: &[Strong<DependencyObject>],
    kind: crate::gesture_input::FeedKind,
    event: &InputEvent<'_>,
    point: &PointerPoint,
) {
    let pointer = pointer_from_event(event);
    let root_state = root.state();
    crate::gesture_input::feed_route(root_state, route, kind, &pointer, point);
    crate::gesture_input::raise_pending(root_state);
}

/// Upgrades the weak over chain stored for `pointer_id`, dropping dead references.
fn stored_chain(input: &RootInputState, pointer_id: u32) -> Vec<Strong<DependencyObject>> {
    input
        .pointers
        .get(&pointer_id)
        .map(|state| state.over_chain.iter().filter_map(Weak::upgrade).collect())
        .unwrap_or_default()
}

/// Records the over chain and last point for `pointer_id`, creating the state when absent.
fn store_pointer(
    input: &mut RootInputState,
    pointer_id: u32,
    device: PointerDeviceType,
    chain: &[Strong<DependencyObject>],
    point: PointerPoint,
) {
    let state = input
        .pointers
        .entry(pointer_id)
        .or_insert_with(|| PointerState::new(device));
    state.device = device;
    state.over_chain = chain.iter().map(Strong::downgrade).collect();
    state.last_point = Some(point);
}

fn set_pressed(input: &mut RootInputState, pointer_id: u32, device: PointerDeviceType, pressed: bool) {
    let state = input
        .pointers
        .entry(pointer_id)
        .or_insert_with(|| PointerState::new(device));
    state.pressed = pressed;
}

fn remove_pointer(input: &mut RootInputState, pointer_id: u32) {
    input.pointers.remove(&pointer_id);
}

/// The diff of two over chains (leaf first): the elements leaving the chain (old leaf up to the
/// first shared element) and the elements entering it (new leaf up to the first shared element).
fn chain_diff(
    old_chain: &[Strong<DependencyObject>],
    new_chain: &[Strong<DependencyObject>],
) -> (Vec<Strong<DependencyObject>>, Vec<Strong<DependencyObject>>) {
    let in_new = |element: &Strong<DependencyObject>| new_chain.iter().any(|n| n.ptr_eq(element));
    let in_old = |element: &Strong<DependencyObject>| old_chain.iter().any(|o| o.ptr_eq(element));
    let mut exits = Vec::new();
    for element in old_chain {
        if in_new(element) {
            break;
        }
        exits.push(element.clone());
    }
    let mut enters = Vec::new();
    for element in new_chain {
        if in_old(element) {
            break;
        }
        enters.push(element.clone());
    }
    (exits, enters)
}

/// Raises a direct Entered/Exited on `element` (fresh args, `OriginalSource` = the element).
/// Returns whether a handler marked it handled.
fn raise_direct(
    state: &RefCell<RootInputState>,
    element: &Strong<DependencyObject>,
    event: EventIndex,
    input_event: &InputEvent<'_>,
    point: PointerPoint,
) -> bool {
    let mut args = args_for(state, input_event, point);
    args.set_original_source(Some(element.clone()));
    raise_direct_event(element, event, &mut args)
}

/// Raises a bubbling pointer event from `source` with `OriginalSource` = `source`.
fn raise_bubbling(
    state: &RefCell<RootInputState>,
    source: &Strong<DependencyObject>,
    event: EventIndex,
    input_event: &InputEvent<'_>,
    point: PointerPoint,
) -> bool {
    let mut args = args_for(state, input_event, point);
    raise_routed_event(source, event, &mut args)
}

/// Updates the over chain for `pointer_id` from `old_chain` to `new_chain`: raises exits then
/// enters (leaf first), skips elements that are no longer live or hit-test visible, and stores
/// the resulting chain. Returns whether any enter/exit handler marked the event handled.
fn update_enter_exit(
    state: &RefCell<RootInputState>,
    event: &InputEvent<'_>,
    point: PointerPoint,
    old_chain: &[Strong<DependencyObject>],
    new_chain: &[Strong<DependencyObject>],
) -> bool {
    let (exits, enters) = chain_diff(old_chain, new_chain);
    let mut handled = false;

    for element in &exits {
        if can_receive(element) {
            handled |= raise_direct(state, element, EXITED, event, point);
        }
    }

    let mut final_chain: Vec<Strong<DependencyObject>> = Vec::with_capacity(new_chain.len());
    for element in &enters {
        if can_receive(element) {
            handled |= raise_direct(state, element, ENTERED, event, point);
            final_chain.push(element.clone());
        }
    }
    // The shared suffix (elements already over) stays in the chain.
    final_chain.extend(new_chain[enters.len()..].iter().cloned());

    let device = PointerDeviceType::from(event.device);
    let mut input = state.borrow_mut();
    store_pointer(&mut input, event.pointer_id, device, &final_chain, point);
    handled
}

/// Whether `element` can still receive the pointer event being raised on it: it is live and
/// it and every ancestor pass the hit-test gate (`IsEnabledAndVisibleForHitTest`; a disabled
/// `Control` hides its subtree, WinUI `CUIElement::IsHitTestVisible`).
pub(crate) fn can_receive(element: &Strong<DependencyObject>) -> bool {
    if !is_live(element) {
        return false;
    }
    let mut current = Some(element.clone());
    while let Some(node) = current {
        if !is_hit_test_visible(&node) {
            return false;
        }
        current = node.parent();
    }
    true
}

/// The element currently holding capture of `pointer_id`, if any.
fn capture_owner(state: &RefCell<RootInputState>, pointer_id: u32) -> Option<Strong<DependencyObject>> {
    state.borrow().captures.captured_by(pointer_id)
}

/// Updates the public over state while `pointer_id` is captured by `owner` (Uno
/// `RaiseLeaveEnter` capture branch): enter/exit are raised only on `owner` itself as the
/// pointer crosses its bounds; the over chain is kept as the owner's chain while over and
/// emptied while out, so the release reconciles against the real hit chain.
fn update_captured_enter_exit(
    state: &RefCell<RootInputState>,
    event: &InputEvent<'_>,
    point: PointerPoint,
    owner: &Strong<DependencyObject>,
    hit_chain: &[Strong<DependencyObject>],
) -> bool {
    let over = hit_chain.iter().any(|element| element.ptr_eq(owner));
    let was_over = state
        .borrow()
        .pointers
        .get(&event.pointer_id)
        .and_then(|pointer_state| pointer_state.capture_over)
        .unwrap_or(over);
    let mut handled = false;
    if was_over && !over {
        if can_receive(owner) {
            handled |= raise_direct(state, owner, EXITED, event, point);
        }
    } else if !was_over && over && can_receive(owner) {
        handled |= raise_direct(state, owner, ENTERED, event, point);
    }
    let device = PointerDeviceType::from(event.device);
    let mut input = state.borrow_mut();
    let pointer_state = input
        .pointers
        .entry(event.pointer_id)
        .or_insert_with(|| PointerState::new(device));
    pointer_state.device = device;
    pointer_state.capture_over = Some(over);
    pointer_state.over_chain = if over {
        hit_chain.iter().map(Strong::downgrade).collect()
    } else {
        Vec::new()
    };
    pointer_state.last_point = Some(point);
    handled
}

/// Recomputes the cursor for a mouse or pen pointer after an event and tells the host only when
/// the resolved shape changes (WinUI `UpdateCursor`; TREE-04). Touch pointers never set a cursor.
/// While a pointer is captured the capture owner supplies the cursor even outside its bounds.
fn update_cursor(
    root: &ContentRoot,
    state: &RefCell<RootInputState>,
    event: &InputEvent<'_>,
    owner: Option<&Strong<DependencyObject>>,
    hit: Option<&Strong<DependencyObject>>,
) {
    if event.device == PointerDeviceKind::Touch {
        return;
    }
    let shape = match owner {
        Some(owner) => crate::input_cursor::resolve_cursor(owner),
        None => match hit {
            Some(hit) => crate::input_cursor::resolve_cursor(hit),
            None => crate::input_cursor::ARROW,
        },
    };
    let changed = {
        let mut input = state.borrow_mut();
        if input.cursor_shape == Some(shape) {
            false
        } else {
            input.cursor_shape = Some(shape);
            true
        }
    };
    if changed {
        uno_host::services::set_cursor(root.host_window(), shape);
    }
}

/// Releases the capture held for `event.pointer_id`, raising `PointerCaptureLost` once on the
/// former owner and telling the host. Returns whether a capture was released.
fn release_capture(
    state: &RefCell<RootInputState>,
    host_window: u64,
    pointer_id: u32,
    point: PointerPoint,
) -> Option<bool> {
    crate::pointer_capture::release_for_pointer(state, host_window, pointer_id, Some(point), true)
}

/// Processes one pointer input event against `root`'s pointer state.
pub(crate) fn process_pointer(
    root: &ContentRoot,
    state: &RefCell<RootInputState>,
    event: &InputEvent<'_>,
) -> InputResult {
    // `PointerInputProcessor.cpp:532, 603, 652`: pointer down, up and wheel exit access-key
    // display mode (`AKInputInterceptor::ProcessPointerInput`, the same outcome as
    // `AccessKeyExport::exit_access_key_mode`).
    if matches!(
        event.kind,
        InputKind::PointerDown
            | InputKind::PointerUp
            | InputKind::PointerWheel
            | InputKind::PointerHWheel
    ) {
        crate::access_keys::process_pointer_input(root);
    }
    match event.kind {
        InputKind::PointerEnter => process_enter(root, state, event),
        InputKind::PointerLeave => process_leave(root, state, event),
        InputKind::PointerMove => process_move(root, state, event),
        InputKind::PointerDown => process_down(root, state, event),
        InputKind::PointerUp => process_up(root, state, event),
        InputKind::PointerWheel | InputKind::PointerHWheel => process_wheel(root, state, event),
        InputKind::PointerCancel => process_cancel(root, state, event),
        InputKind::PointerCaptureLost => process_host_capture_lost(root, state, event),
        _ => InputResult::default(),
    }
}

fn event_point(event: &InputEvent<'_>) -> Point {
    Point {
        x: event.x,
        y: event.y,
    }
}

fn process_enter(
    root: &ContentRoot,
    state: &RefCell<RootInputState>,
    event: &InputEvent<'_>,
) -> InputResult {
    let point = pointer_point_from_event(event);
    let owner = capture_owner(state, event.pointer_id);
    let old_chain = stored_chain(&state.borrow(), event.pointer_id);
    let new_chain = chain_at(root, event_point(event));
    let handled = match &owner {
        Some(owner) => update_captured_enter_exit(state, event, point, owner, &new_chain),
        None => update_enter_exit(state, event, point, &old_chain, &new_chain),
    };
    let hit = new_chain.first().filter(|element| can_receive(element)).cloned();
    update_cursor(root, state, event, owner.as_ref(), hit.as_ref());
    InputResult { handled }
}

fn process_leave(
    root: &ContentRoot,
    state: &RefCell<RootInputState>,
    event: &InputEvent<'_>,
) -> InputResult {
    let point = pointer_point_from_event(event);
    let owner = capture_owner(state, event.pointer_id);
    if let Some(owner) = owner {
        {
            let mut input = state.borrow_mut();
            remove_pointer(&mut input, event.pointer_id);
        }
        let mut handled = false;
        if can_receive(&owner) {
            handled |= raise_direct(state, &owner, EXITED, event, point);
        }
        if let Some(released) = release_capture(state, root.host_window(), event.pointer_id, point) {
            handled |= released;
        }
        update_cursor(root, state, event, None, None);
        return InputResult { handled };
    }
    let old_chain = {
        let mut input = state.borrow_mut();
        let chain = stored_chain(&input, event.pointer_id);
        remove_pointer(&mut input, event.pointer_id);
        chain
    };
    let mut handled = false;
    for element in &old_chain {
        if can_receive(element) {
            handled |= raise_direct(state, element, EXITED, event, point);
        }
    }
    update_cursor(root, state, event, None, None);
    InputResult { handled }
}

fn process_move(
    root: &ContentRoot,
    state: &RefCell<RootInputState>,
    event: &InputEvent<'_>,
) -> InputResult {
    let point = pointer_point_from_event(event);
    if let Some(owner) = capture_owner(state, event.pointer_id) {
        let hit_chain = chain_at(root, event_point(event));
        let enter_exit_handled =
            update_captured_enter_exit(state, event, point, &owner, &hit_chain);
        let handled = if can_receive(&owner) {
            raise_bubbling(state, &owner, MOVED, event, point)
        } else {
            enter_exit_handled
        };
        update_cursor(root, state, event, Some(&owner), None);
        feed_and_raise(
            root,
            &ancestor_chain(&owner),
            crate::gesture_input::FeedKind::Move,
            event,
            &point,
        );
        notify_pointer_moved(root, event);
        return InputResult { handled };
    }
    let old_chain = stored_chain(&state.borrow(), event.pointer_id);
    let new_chain = chain_at(root, event_point(event));
    let enter_exit_handled = update_enter_exit(state, event, point, &old_chain, &new_chain);
    let hit = new_chain.first().filter(|element| can_receive(element)).cloned();
    let handled = match &hit {
        Some(hit) => raise_bubbling(state, hit, MOVED, event, point),
        None => enter_exit_handled,
    };
    update_cursor(root, state, event, None, hit.as_ref());
    feed_and_raise(root, &new_chain, crate::gesture_input::FeedKind::Move, event, &point);
    notify_pointer_moved(root, event);
    InputResult { handled }
}

/// `FlyoutBase::OnRootVisualPointerMoved` (FlyoutBase_partial.cpp:2428-2492): a flyout in
/// `TransientWithDismissOnPointerMoveAway` mode closes when the pointer is more than 80px from
/// its presenter.
fn notify_pointer_moved(root: &ContentRoot, event: &InputEvent<'_>) {
    let point = event_point(event);
    crate::flyout_base::on_pointer_moved(
        root.state(),
        uno_types::PointF {
            x: point.x as f32,
            y: point.y as f32,
        },
    );
}

fn process_down(
    root: &ContentRoot,
    state: &RefCell<RootInputState>,
    event: &InputEvent<'_>,
) -> InputResult {
    let point = pointer_point_from_event(event);
    let device = PointerDeviceType::from(event.device);
    if let Some(owner) = capture_owner(state, event.pointer_id) {
        let hit_chain = chain_at(root, event_point(event));
        let enter_exit_handled =
            update_captured_enter_exit(state, event, point, &owner, &hit_chain);
        set_pressed(&mut state.borrow_mut(), event.pointer_id, device, true);
        let handled = if can_receive(&owner) {
            raise_bubbling(state, &owner, PRESSED, event, point)
        } else {
            enter_exit_handled
        };
        update_cursor(root, state, event, Some(&owner), None);
        feed_and_raise(
            root,
            &ancestor_chain(&owner),
            crate::gesture_input::FeedKind::Down,
            event,
            &point,
        );
        return InputResult { handled };
    }
    let old_chain = stored_chain(&state.borrow(), event.pointer_id);
    let new_chain = chain_at(root, event_point(event));
    let enter_exit_handled = update_enter_exit(state, event, point, &old_chain, &new_chain);
    set_pressed(&mut state.borrow_mut(), event.pointer_id, device, true);
    let hit = new_chain.first().filter(|element| can_receive(element)).cloned();
    // A press whose original source is the popup root hit the light-dismiss layer
    // (`CPopupRoot::OnPointerPressed`, Popup.cpp:5139-5152): it closes the topmost light-dismiss
    // popup and is handled when one closed, so the content beneath never sees the press.
    if let Some(hit_element) = &hit
        && crate::popup_root::is_popup_root(hit_element)
    {
        let handled = crate::popup_root::handle_pointer_pressed(root.state());
        update_cursor(root, state, event, None, hit.as_ref());
        return InputResult { handled };
    }
    // A press that passed through a flyout's light-dismiss layer closes the flyout and reaches
    // the content beneath (`ShouldEventCloseFlyout`, PointerInputProcessor.cpp:1153-1174).
    if let Some(hit_element) = &hit {
        let point = event_point(event);
        crate::popup_root::close_pass_through_on_pointer_down(
            root.state(),
            uno_types::PointF {
                x: point.x as f32,
                y: point.y as f32,
            },
            hit_element,
        );
    }
    let handled = match &hit {
        Some(hit) => raise_bubbling(state, hit, PRESSED, event, point),
        None => enter_exit_handled,
    };
    update_cursor(root, state, event, None, hit.as_ref());
    feed_and_raise(root, &new_chain, crate::gesture_input::FeedKind::Down, event, &point);
    InputResult { handled }
}

fn process_up(
    root: &ContentRoot,
    state: &RefCell<RootInputState>,
    event: &InputEvent<'_>,
) -> InputResult {
    let point = pointer_point_from_event(event);
    let device = PointerDeviceType::from(event.device);
    let owner = capture_owner(state, event.pointer_id);
    let old_chain = {
        let mut input = state.borrow_mut();
        let chain = stored_chain(&input, event.pointer_id);
        set_pressed(&mut input, event.pointer_id, device, false);
        chain
    };

    let hit = top_most_element_at(root, event_point(event));
    let release_source = owner.clone().or_else(|| match hit {
        Some(element) if can_receive(&element) => Some(element),
        _ => old_chain.first().filter(|e| can_receive(e)).cloned(),
    });

    let mut handled = false;
    let up_route: Vec<Strong<DependencyObject>> = release_source
        .as_ref()
        .map(ancestor_chain)
        .unwrap_or_default();
    if let Some(source) = &release_source {
        handled = raise_bubbling(state, source, RELEASED, event, point);
    }
    // Gestures recognised for the release are raised after PointerReleased has bubbled to the
    // root, and before the capture is released and touch exits (Uno
    // RaiseTappedAfterPointerReleased; WinUI InputServices.cpp). The route may be empty when
    // the pointer was released outside the element; the pressed route is still fed.
    feed_and_raise(
        root,
        &up_route,
        crate::gesture_input::FeedKind::Up,
        event,
        &point,
    );

    if owner.is_some() {
        // The release ends the capture after PointerReleased (WinUI CleanPointerProcessingState).
        if let Some(released) = release_capture(state, root.host_window(), event.pointer_id, point) {
            handled |= released;
        }
    }

    if device == PointerDeviceType::Touch {
        // A touch pointer leaves after its release: exit the old over chain leaf-first and
        // drop the pointer state (Uno OnPointerReleasedCore; WinUI ProcessPointerLeave).
        {
            let mut input = state.borrow_mut();
            remove_pointer(&mut input, event.pointer_id);
        }
        for element in &old_chain {
            if can_receive(element) {
                handled |= raise_direct(state, element, EXITED, event, point);
            }
        }
    } else if owner.is_some() {
        // Recompute the over chain by hit test now that the capture is gone; an element under
        // the pointer that was never publicly entered receives PointerEntered (Uno
        // `RaiseLeaveEnter` after `ReleaseCaptures`).
        let new_chain = chain_at(root, event_point(event));
        handled |= update_enter_exit(state, event, point, &old_chain, &new_chain);
    }

    let hit_after = top_most_element_at(root, event_point(event)).filter(can_receive);
    update_cursor(root, state, event, None, hit_after.as_ref());
    InputResult { handled }
}

fn process_wheel(root: &ContentRoot, state: &RefCell<RootInputState>, event: &InputEvent<'_>) -> InputResult {
    let point = pointer_point_from_event(event);
    if let Some(owner) = capture_owner(state, event.pointer_id) {
        let handled = if can_receive(&owner) {
            raise_bubbling(state, &owner, WHEEL_CHANGED, event, point)
        } else {
            false
        };
        update_cursor(root, state, event, Some(&owner), None);
        return InputResult { handled };
    }
    let hit = top_most_element_at(root, event_point(event)).filter(can_receive);
    let handled = match &hit {
        Some(hit) => raise_bubbling(state, hit, WHEEL_CHANGED, event, point),
        None => false,
    };
    update_cursor(root, state, event, None, hit.as_ref());
    InputResult { handled }
}

fn process_cancel(
    root: &ContentRoot,
    state: &RefCell<RootInputState>,
    event: &InputEvent<'_>,
) -> InputResult {
    let point = pointer_point_from_event(event);
    let owner = capture_owner(state, event.pointer_id);
    let old_chain = {
        let mut input = state.borrow_mut();
        let chain = stored_chain(&input, event.pointer_id);
        remove_pointer(&mut input, event.pointer_id);
        chain
    };
    let source = owner
        .clone()
        .or_else(|| old_chain.first().cloned());
    let leaf = source.filter(can_receive);
    let mut handled = false;
    let cancel_route = leaf.as_ref().map(ancestor_chain).unwrap_or_default();
    if let Some(leaf) = &leaf {
        handled = raise_bubbling(state, leaf, CANCELED, event, point);
    }
    feed_and_raise(
        root,
        &cancel_route,
        crate::gesture_input::FeedKind::Cancel,
        event,
        &point,
    );
    if owner.is_some()
        && let Some(released) = release_capture(state, root.host_window(), event.pointer_id, point)
    {
        handled |= released;
    }
    let hit = top_most_element_at(root, event_point(event)).filter(can_receive);
    update_cursor(root, state, event, None, hit.as_ref());
    InputResult { handled }
}

/// Host-reported capture loss (`WM_POINTERCAPTURECHANGED`): releases the core capture and
/// raises `PointerCaptureLost` once on the former owner (WinUI `ProcessPointerInput` :442-470).
fn process_host_capture_lost(
    root: &ContentRoot,
    state: &RefCell<RootInputState>,
    event: &InputEvent<'_>,
) -> InputResult {
    let point = pointer_point_from_event(event);
    let hit = top_most_element_at(root, event_point(event)).filter(can_receive);
    // The finger is gone, so its hold and the context request of it end (:430-438).
    feed_and_raise(root, hit.as_slice(), crate::gesture_input::FeedKind::Cancel, event, &point);
    let handled = release_capture(state, root.host_window(), event.pointer_id, point).unwrap_or(false);
    let hit = top_most_element_at(root, event_point(event)).filter(can_receive);
    update_cursor(root, state, event, None, hit.as_ref());
    InputResult { handled }
}
