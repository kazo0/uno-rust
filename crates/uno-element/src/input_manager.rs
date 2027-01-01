//! The per-window input entry (ABI-05, TREE-04): `window_input` validates a host event,
//! queues re-entrant events and dispatches to the pointer state machine and window state.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/ContentRoot/InputManager.cpp
//!   winui@14364e6c src/dxaml/xcp/components/ContentRoot/PointerInputProcessor.cpp
//!   winui@14364e6c src/dxaml/xcp/core/input/InputServices.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/InputManager.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/InputManager.Pointers.cs
//!
//! `window_input` is the one entry a host calls with a platform-neutral [`InputEvent`]
//! (D-04). The event is validated first (`InputEvent::validate`, T-05-08): a malformed event
//! returns `Err` and changes no state. A handler that re-enters `window_input` during a
//! dispatch has its event copied (owned text and clauses) into the root's queue and returns
//! immediately; the queue drains in order after the outer event finishes (T-05-09), so no
//! borrow of the root's input state is held while handlers run (ADR 0003). The core never
//! owns a loop, blocks, reads a clock or spawns a thread (ABI-05).

use std::collections::{BTreeMap, VecDeque};

use uno_host::input_event::{CompositionClause, InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_PRIMARY};
use uno_types::{Point, SizeF};

use crate::content_root::ContentRoot;
use crate::pointer_input::{self, PointerMap};

pub use uno_host::input_event::InputError;

/// The outcome of one `window_input` call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputResult {
    /// Whether a handler marked the event handled (`RoutedEventArgs::handled`).
    pub handled: bool,
}

/// Per-root input state: pointer states, captures, cursor and the nested-event queue.
#[derive(Default)]
pub(crate) struct RootInputState {
    /// Per-pointer state, keyed by host pointer id.
    pub(crate) pointers: PointerMap,
    /// The per-root pointer capture registry (plan 05-06).
    pub(crate) captures: crate::pointer_capture::PointerCaptureRegistry,
    /// The cursor shape last sent to the host for this root (only a change is sent).
    pub(crate) cursor_shape: Option<u32>,
    /// Gesture bookkeeping for this root: last hit source per pointer and the gestures already
    /// raised in the current pointer sequence (plan 05-10).
    pub(crate) gesture: crate::gesture_input::GestureRootState,
    /// Events queued by handlers that re-entered `window_input` during a dispatch.
    queue: VecDeque<OwnedInputEvent>,
    /// Whether a dispatch is currently running for this root.
    dispatching: bool,
    /// The Window receiving host activation events. The Window owns the root.
    pub(crate) window: Option<uno_base::Weak<uno_props::DependencyObject>>,
    /// Whether the host last reported the window as activated.
    pub(crate) activated: bool,
    /// The root's keyboard target: the focused element (plan 05-13 reads it for key routing).
    pub(crate) keyboard_target: Option<uno_base::Weak<uno_props::DependencyObject>>,
    /// The root's tracked keyboard state: key down/locked bits and modifier bits (plan 05-13).
    pub(crate) key_state: crate::key_state::KeyboardStateTracker,
    /// The root's open IME composition state (plan 05-14).
    pub(crate) composition: crate::text_input::CompositionState,
    /// The IME state last sent to the host for this root.
    pub(crate) ime_state: crate::text_input::ImeState,
    /// The root's managed direct manipulations (plan 07-13, Uno `InputManager.PointerManager`).
    pub(crate) direct_manipulations: crate::direct_manipulation::DirectManipulationCollection,
    /// The last pointer update/down/up message, replayed as an update after a scroll moved
    /// content under a resting pointer (WinUI `m_previousPointerPoint`, InputSiteAdapter.h:65).
    previous_pointer_update: Option<OwnedInputEvent>,
    /// `InputDeviceCache::m_eLastInputDeviceType` (InputDeviceCache.cpp): the device of the last
    /// keyboard or pointer input, which `FocusManager` reports as the changing-focus events'
    /// `InputDevice` (`GetLastFocusInputDeviceKind`, focusmgr.cpp:2908).
    pub(crate) last_input_device: crate::focus_events::FocusInputDeviceKind,
    /// `CCoreServices::m_replayPointerUpdateAfterTick` (xcpcore.cpp:1020).
    replay_pointer_update_after_tick: bool,
    /// Whether the message being dispatched is a replay (`InputMessage::IsReplayedMessage`): its
    /// events carry `IsGenerated`.
    pub(crate) is_replaying: bool,
    /// `CCoreServices::m_lastPointerReplayTime`, on the host's frame clock.
    last_pointer_replay_ns: Option<u64>,
    /// Uno `PointerManager._canUnFocusOnNextLeftPointerRelease` (InputManager.Pointers.cs:105):
    /// set by an unhandled left press, cleared by any focus change (focus_manager.rs).
    pub(crate) can_unfocus_on_next_left_pointer_release: bool,
}

/// `PointerUpdateKind.LeftButtonPressed` / `LeftButtonReleased`.
const POINTER_UPDATE_KIND_LEFT_BUTTON_PRESSED: u32 = 1;
const POINTER_UPDATE_KIND_LEFT_BUTTON_RELEASED: u32 = 2;

/// Uno `PointerManager.ProcessPointerDown` (InputManager.Pointers.cs:108-139): an unhandled
/// left press arms the empty-space unfocus.
fn process_pointer_down(root: &ContentRoot, event: &InputEvent<'_>, result: InputResult) {
    if !result.handled && event.update_kind == POINTER_UPDATE_KIND_LEFT_BUTTON_PRESSED {
        root.input_state().borrow_mut().can_unfocus_on_next_left_pointer_release = true;
    }
}

/// Uno `PointerManager.CompletePointerUp` (InputManager.Pointers.cs:167-183): "to ensure focus
/// is properly lost when clicking outside the app's content", an unhandled left release that
/// follows an unhandled left press with no focus change in between, on a pointer that was not
/// captured, clears focus (`UIElement.Unfocus` -> `FocusManager.ClearFocus`). WinUI moves focus to
/// the root ScrollViewer instead, which Uno (and this port) does not have.
fn complete_pointer_up(root: &ContentRoot, event: &InputEvent<'_>, result: InputResult, was_captured: bool) {
    let armed = root.input_state().borrow().can_unfocus_on_next_left_pointer_release;
    if result.handled
        || !armed
        || event.update_kind != POINTER_UPDATE_KIND_LEFT_BUTTON_RELEASED
        || was_captured
    {
        return;
    }
    let focused = crate::focus_manager::FocusManager::get_focused_element(&root.xaml_root());
    if focused.is_some_and(|element| crate::ui_element::is_ui_element(&element)) {
        crate::focus_manager::clear_focus(root.state());
    }
}

/// `MIN_POINTER_REPLAY_PERIOD_IN_MS` (xcpcore.cpp:108): replays are at least 500 ms apart.
const MIN_POINTER_REPLAY_PERIOD_NS: u64 = 500_000_000;

/// `CCoreServices::RequestReplayPreviousPointerUpdate` (xcpcore.cpp:1017-1025): replay the last
/// pointer message after the current tick, so the over state follows content that moved under
/// a resting pointer (`CScrollViewer::OnContentOffsetChanged`, ScrollViewer.cpp:68-70).
pub(crate) fn request_replay_previous_pointer_update(state: &std::cell::RefCell<RootInputState>) {
    state.borrow_mut().replay_pointer_update_after_tick = true;
}

/// The end-of-tick replay (`CCoreServices::Tick`, xcpcore.cpp:6567-6585, then
/// `CJupiterWindow::ReplayPointerUpdate`): the previous pointer message is processed again as a
/// pointer update at its position, throttled to one replay per 500 ms; a throttled request
/// stays pending and asks for another frame. Returns whether another frame is needed.
///
/// Only a pointer the root still tracks and that is not pressed is replayed (a released touch
/// contact has no state left; a pressed contact belongs to its capture or manipulation).
pub(crate) fn replay_previous_pointer_update_after_tick(root: &ContentRoot, now_ns: u64) -> bool {
    let replay = {
        let mut state = root.input_state().borrow_mut();
        if !state.replay_pointer_update_after_tick {
            return false;
        }
        if state.dispatching
            || state.last_pointer_replay_ns.is_some_and(|last| now_ns.saturating_sub(last) < MIN_POINTER_REPLAY_PERIOD_NS)
        {
            return true;
        }
        state.replay_pointer_update_after_tick = false;
        state.last_pointer_replay_ns = Some(now_ns);
        let Some(previous) = state.previous_pointer_update.as_ref() else { return false };
        if !state.pointers.get(&previous.pointer_id).is_some_and(|pointer| !pointer.pressed) {
            return false;
        }
        let mut replay = previous.clone();
        replay.kind = InputKind::PointerMove;
        replay
    };
    // The replayed message passed validation when it first arrived. A replay does not set the
    // last input device (PointerInputProcessor.cpp:217-219: it might tromp on keyboard).
    let last_device = {
        let mut state = root.input_state().borrow_mut();
        state.is_replaying = true;
        state.last_input_device
    };
    let _ = window_input(root, &replay.as_event());
    let mut state = root.input_state().borrow_mut();
    // `window_input` clears it too, unless it refused the event.
    state.is_replaying = false;
    state.last_input_device = last_device;
    false
}

/// `InputManager.PointerManager.RegisterDirectManipulationHandler` (Uno
/// `InputManager.Pointers.ManagedDirectManip.cs:57`): registers a direct-manipulation handler on
/// `element`. A pressed contact over the element or its descendants offers `fns.on_starting` the
/// contact before routed pointer dispatch; a handler returning non-empty `ManipulationModes`
/// owns the contact and receives its deltas, inertia and completion.
pub fn register_direct_manipulation_handler(
    element: &uno_base::Strong<uno_props::DependencyObject>,
    fns: crate::direct_manipulation::DirectManipulationHandlerFns,
    ctx: usize,
) -> crate::direct_manipulation::DmHandlerId {
    crate::direct_manipulation::register_handler(element, fns, ctx)
}

/// Removes the direct-manipulation handler `id` names; an unknown or already removed id is
/// ignored.
pub fn unregister_direct_manipulation_handler(id: crate::direct_manipulation::DmHandlerId) {
    crate::direct_manipulation::unregister_handler(id);
}

/// An owned copy of an [`InputEvent`], so a re-entrant event can wait in the root's queue
/// past the borrow of the caller's text and clause slices.
#[derive(Clone)]
struct OwnedInputEvent {
    kind: InputKind,
    timestamp_ns: u64,
    pointer_id: u32,
    device: PointerDeviceKind,
    x: f64,
    y: f64,
    flags: u32,
    update_kind: u32,
    modifiers: u32,
    pressure: f32,
    tilt_x: f32,
    tilt_y: f32,
    twist: f32,
    contact_width: f64,
    contact_height: f64,
    wheel_delta: i32,
    key: u32,
    scan_code: u32,
    repeat_count: u32,
    text: String,
    caret_start: u32,
    caret_len: u32,
    clauses: Vec<CompositionClause>,
    width: f64,
    height: f64,
    scale: f64,
}

impl OwnedInputEvent {
    fn from_event(event: &InputEvent<'_>) -> Self {
        OwnedInputEvent {
            kind: event.kind,
            timestamp_ns: event.timestamp_ns,
            pointer_id: event.pointer_id,
            device: event.device,
            x: event.x,
            y: event.y,
            flags: event.flags,
            update_kind: event.update_kind,
            modifiers: event.modifiers,
            pressure: event.pressure,
            tilt_x: event.tilt_x,
            tilt_y: event.tilt_y,
            twist: event.twist,
            contact_width: event.contact_width,
            contact_height: event.contact_height,
            wheel_delta: event.wheel_delta,
            key: event.key,
            scan_code: event.scan_code,
            repeat_count: event.repeat_count,
            text: event.text.to_owned(),
            caret_start: event.caret_start,
            caret_len: event.caret_len,
            clauses: event.clauses.to_vec(),
            width: event.width,
            height: event.height,
            scale: event.scale,
        }
    }

    fn as_event(&self) -> InputEvent<'_> {
        InputEvent {
            kind: self.kind,
            timestamp_ns: self.timestamp_ns,
            pointer_id: self.pointer_id,
            device: self.device,
            x: self.x,
            y: self.y,
            flags: self.flags,
            update_kind: self.update_kind,
            modifiers: self.modifiers,
            pressure: self.pressure,
            tilt_x: self.tilt_x,
            tilt_y: self.tilt_y,
            twist: self.twist,
            contact_width: self.contact_width,
            contact_height: self.contact_height,
            wheel_delta: self.wheel_delta,
            key: self.key,
            scan_code: self.scan_code,
            repeat_count: self.repeat_count,
            text: &self.text,
            caret_start: self.caret_start,
            caret_len: self.caret_len,
            clauses: &self.clauses,
            width: self.width,
            height: self.height,
            scale: self.scale,
        }
    }
}

/// Sends one host event to a content root (ABI-05, `window_input`).
///
/// The event is validated first: a malformed event returns `Err` without changing any state
/// (T-05-08). Pointer kinds go to the pointer state machine; `Resize` and `ScaleChanged`
/// update the root's size and rasterization scale; `Activated`/`Deactivated` update the
/// root's activation flag; `KeyDown`/`KeyUp` route through the keyboard processor (plan
/// 05-13); character and composition kinds are claimed by plan 05-14.
///
/// A handler that calls `window_input` again for the same root has its event queued and
/// dispatched after the current event completes, in order (T-05-09).
pub fn window_input(
    root: &ContentRoot,
    event: &InputEvent<'_>,
) -> Result<InputResult, InputError> {
    event.validate()?;
    {
        let mut state = root.input_state().borrow_mut();
        if state.dispatching {
            state.queue.push_back(OwnedInputEvent::from_event(event));
            return Ok(InputResult::default());
        }
        state.dispatching = true;
    }

    let result = dispatch(root, event);
    // An event a handler queued during a replay is a real one.
    root.input_state().borrow_mut().is_replaying = false;

    loop {
        let next = {
            let mut state = root.input_state().borrow_mut();
            match state.queue.pop_front() {
                Some(owned) => Some(owned),
                None => {
                    state.dispatching = false;
                    None
                }
            }
        };
        let Some(owned) = next else {
            break;
        };
        let nested = owned.as_event();
        let _ = dispatch(root, &nested);
    }

    Ok(result)
}

/// Cancels the fingers (or pens) that are still down here but must be gone: their release never
/// came, because the host dropped it or `InputEvent::validate` refused it. The first finger of all is
/// the primary one, so no other is down when `press` has that flag; and an id that is pressed again
/// is a new finger. Should a lost one be seen later after all, it does nothing until it lifts.
fn end_lost_contacts(root: &ContentRoot, press: &InputEvent<'_>) {
    if press.device == PointerDeviceKind::Mouse {
        return;
    }
    let is_first = press.flags & UNO_INPUT_FLAG_PRIMARY != 0;
    let mut lost = BTreeMap::new();
    {
        let state = root.input_state().borrow();
        let routed = state.pointers.iter().filter(|(_, pointer)| pointer.pressed && pointer.device == press.device.into());
        lost.extend(routed.filter_map(|(id, pointer)| Some((*id, pointer.last_point?.position))));
        let panning = state.direct_manipulations.contacts().filter(|last| last.device == press.device);
        lost.extend(panning.map(|last| (last.pointer_id, Point { x: last.x, y: last.y })));
    }
    lost.retain(|id, _| is_first || *id == press.pointer_id);
    for (id, at) in lost {
        let cancel = InputEvent::new(InputKind::PointerCancel, press.timestamp_ns)
            .with_pointer(id, press.device, at.x, at.y)
            .with_modifiers(press.modifiers);
        dispatch(root, &cancel);
        if id != press.pointer_id {
            root.input_state().borrow_mut().direct_manipulations.ignored.push(id);
        }
    }
}

fn dispatch(root: &ContentRoot, event: &InputEvent<'_>) -> InputResult {
    update_key_state(root, event);
    match event.kind {
        InputKind::PointerEnter
        | InputKind::PointerLeave
        | InputKind::PointerMove
        | InputKind::PointerDown
        | InputKind::PointerUp
        | InputKind::PointerWheel
        | InputKind::PointerHWheel
        | InputKind::PointerCancel
        | InputKind::PointerCaptureLost => {
            if event.kind == InputKind::PointerDown {
                end_lost_contacts(root, event);
                // A pointer press closes an open tooltip and cancels a pending show. It runs
                // before pointer routing so a touch press, which starts the touch tooltip's
                // own timer on the enter it raises, is not cancelled by itself.
                crate::tool_tip_service::on_root_pointer_pressed(root.state());
            }
            // Uno's managed direct-manipulation layer (plan 07-13) runs inside the one input
            // path: a press is offered to registered handlers before routed dispatch, and once
            // a manipulation starts it owns the contact (no routed pointer events).
            // The message a later replay re-processes (WinBrowserHost.cpp:1069-1073 counts
            // update, down and up messages as replayable).
            if matches!(event.kind, InputKind::PointerMove | InputKind::PointerDown | InputKind::PointerUp) {
                root.input_state().borrow_mut().previous_pointer_update = Some(OwnedInputEvent::from_event(event));
            }
            if let Some(result) = crate::direct_manipulation::before_pointer_dispatch(root, event)
            {
                return result;
            }
            let was_captured = event.kind == InputKind::PointerUp
                && root.input_state().borrow().captures.captured_by(event.pointer_id).is_some();
            let result = pointer_input::process_pointer(root, root.input_state(), event);
            match event.kind {
                InputKind::PointerDown => process_pointer_down(root, event, result),
                InputKind::PointerUp => complete_pointer_up(root, event, result, was_captured),
                _ => {}
            }
            result
        }
        InputKind::Resize => {
            let old_size = root.size();
            let new_size = SizeF {
                width: event.width as f32,
                height: event.height as f32,
            };
            root.set_size(new_size);
            // `Popup::OnXamlRootChanged` (Popup_Partial.cpp:622-655): a size change closes open
            // light-dismiss-enabled popups.
            if old_size != new_size {
                crate::popup_root::on_window_size_changed(root.state());
            }
            InputResult::default()
        }
        InputKind::ScaleChanged => {
            root.set_rasterization_scale(event.scale as f32);
            InputResult::default()
        }
        InputKind::Activated => {
            crate::focus_manager::set_window_focus(root, true);
            InputResult::default()
        }
        InputKind::Deactivated => {
            // Earlier Window.Activated subscribers observe the popup before light dismissal.
            crate::window::Window::on_host_deactivated(root);
            // Window deactivation exits access-key display mode (plan 05-22 must-have; the
            // pinned upstream has no deactivation call site, the nearest is ProcessWindowMove).
            crate::access_keys::exit_access_key_mode(root);
            // `Popup::OnWindowActivated` -> `OnXamlLostFocus` (Popup_Partial.cpp:424-469):
            // window deactivation closes open light-dismiss-enabled popups with a child.
            crate::popup_root::on_window_deactivated(root.state());
            crate::tool_tip_service::on_root_deactivated(root.state());
            crate::focus_manager::set_window_focus(root, false);
            InputResult::default()
        }
        InputKind::KeyDown => {
            // Any key down closes an open tooltip and cancels a pending show (before key
            // routing, so a Tab that moves focus to an owner does not cancel the new timer).
            crate::tool_tip_service::on_root_key_down(root.state());
            InputResult {
                handled: crate::keyboard::process_key_down(root, event),
            }
        }
        InputKind::KeyUp => InputResult {
            handled: crate::keyboard::process_key_up(root, event),
        },
        InputKind::Character => InputResult {
            handled: crate::keyboard::process_character(root, event),
        },
        InputKind::CompositionStart
        | InputKind::CompositionUpdate
        | InputKind::CompositionCommit
        | InputKind::CompositionCancel => crate::text_input::dispatch_composition(root, event),
    }
}

/// `XboxUtility::IsGamepadNavigationInput`: the `VirtualKey::Gamepad*` range (195-218).
fn is_gamepad_navigation_input(key: u32) -> bool {
    (195..=218).contains(&key)
}

/// Updates the root's tracked keyboard state before dispatching (plan 05-13): the modifier bits
/// are repaired from every event (`InputManager.Keyboard.cs` `SyncModifierStates`), key down/up
/// are applied to the tracker, and deactivation clears every key.
fn update_key_state(root: &ContentRoot, event: &InputEvent<'_>) {
    let mut state = root.input_state().borrow_mut();
    if event.kind == InputKind::Deactivated {
        state.key_state.reset();
        return;
    }
    state.key_state.sync_modifier_bits(event.modifiers);
    // `SetLastInputDeviceType` (KeyboardInputProcessor.cpp:97-105, PointerInputProcessor.cpp:
    // 229-246): gamepad navigation keys are GamepadOrRemote, other keys Keyboard, and pointer
    // messages their pointer's device.
    use crate::focus_events::FocusInputDeviceKind;
    match event.kind {
        InputKind::KeyDown | InputKind::KeyUp | InputKind::Character => {
            state.last_input_device = if is_gamepad_navigation_input(event.key) {
                FocusInputDeviceKind::GameController
            } else {
                FocusInputDeviceKind::Keyboard
            };
        }
        InputKind::PointerEnter
        | InputKind::PointerLeave
        | InputKind::PointerMove
        | InputKind::PointerDown
        | InputKind::PointerUp
        | InputKind::PointerWheel
        | InputKind::PointerHWheel
        | InputKind::PointerCancel
        | InputKind::PointerCaptureLost => {
            state.last_input_device = match event.device {
                PointerDeviceKind::Touch => FocusInputDeviceKind::Touch,
                PointerDeviceKind::Pen => FocusInputDeviceKind::Pen,
                PointerDeviceKind::Mouse => FocusInputDeviceKind::Mouse,
            };
        }
        _ => {}
    }
    match event.kind {
        InputKind::KeyDown => state.key_state.on_key_down(event.key),
        InputKind::KeyUp => state.key_state.on_key_up(event.key),
        _ => {}
    }
}
