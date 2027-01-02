//! Gesture and manipulation routing on `UIElement` (TREE-05, D-12, D-14): per-element
//! recognisers fed from the routed pointer events, draining into WinUI-ordered routed events.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/UIElement.Pointers.cs (GestureRecognizer wire-up)
//!   winui@14364e6c src/dxaml/xcp/core/input/InputServices.cpp (gesture raise order)
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.GestureEventOrder.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.RightTappedUnhandled.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.Manipulations.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_GestureRecognizer.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Core/Given_InputManager.cs
//!
//! **Uno recognises, WinUI routes (D-12).** Recognition thresholds and inertia curves live only
//! in `uno-input`; this module converts a `PointerPoint` into a `PointerSample`, feeds the
//! recogniser of every element on the pointer's route, and raises the queued `GestureEvent`s as
//! routed events in WinUI's order: `PointerReleased` has bubbled to the root before `Tapped`,
//! `RightTapped` or `DoubleTapped` is raised (`RaiseTappedAfterPointerReleased`, Uno
//! `UIElement.Pointers.cs`), and the gesture is raised from the recogniser's owner with the
//! pointer's hit element as `OriginalSource`.
//!
//! **Settings** come from the element's properties: `IsTapEnabled`, `IsDoubleTapEnabled`,
//! `IsRightTapEnabled`, `IsHoldingEnabled` and `ManipulationMode` (`System` and `None` select no
//! manipulation). An element whose settings are empty gets no recogniser.
//!
//! **Once along the route.** A gesture raised from a descendant bubbles through its ancestors;
//! each ancestor's recogniser is suppressed for that pointer sequence so it does not raise the
//! same gesture again (Uno `PrepareManagedGestureEventBubbling` -> `PreventEvents`). Suppression
//! is per pointer id and gesture kind and resets on the next pointer down for that pointer.
//!
//! **Safety (T-05-24, T-05-25, ADR 0003).** Recognisers live in a thread-local registry keyed
//! by a never-reused id and hold their element only through a `Weak` reference; the notify hook
//! carries the id (never a pointer to the element). A dropped or left-tree element's entry is
//! removed, dropping its recogniser and stopping its timers. Events are drained into a local
//! list before any handler runs, and no registry borrow is held while a recogniser is driven or
//! a handler is called. Inertia frames are requested only while a recogniser reports coasting.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_DOUBLETAPPED, EVENT_UIELEMENT_HOLDING, EVENT_UIELEMENT_MANIPULATIONCOMPLETED,
    EVENT_UIELEMENT_MANIPULATIONDELTA, EVENT_UIELEMENT_MANIPULATIONINERTIASTARTING,
    EVENT_UIELEMENT_MANIPULATIONSTARTED, EVENT_UIELEMENT_MANIPULATIONSTARTING,
    EVENT_UIELEMENT_RIGHTTAPPED, EVENT_UIELEMENT_TAPPED, PROP_UIELEMENT_ISDOUBLETAPENABLED,
    PROP_UIELEMENT_ISHOLDINGENABLED, PROP_UIELEMENT_ISRIGHTTAPENABLED, PROP_UIELEMENT_ISTAPENABLED,
    PROP_UIELEMENT_MANIPULATIONMODE,
};
use uno_props::events::{EventIndex, RoutedEventArgs};
use uno_props::{DependencyObject, Value};
use uno_types::Point;

use uno_input::gesture_recognizer::{GestureEvent, GestureRecognizer, HoldingState};
use uno_input::gesture_settings::GestureSettings;
use uno_input::manipulation_types::{ManipulationDelta, ManipulationVelocities};
use uno_input::pointer_sample::{DeviceType, PointerSample};

use crate::content_root::{ContentRootState, root_state_for_element};
use crate::context_menu_processor;
use crate::event_manager::raise_routed_event;
use crate::gesture_events::{
    DoubleTappedRoutedEventArgs, HoldingRoutedEventArgs, ManipulationCompletedRoutedEventArgs,
    ManipulationDeltaRoutedEventArgs, ManipulationInertiaStartingRoutedEventArgs,
    ManipulationStartedRoutedEventArgs, ManipulationStartingRoutedEventArgs,
    RightTappedRoutedEventArgs, TappedRoutedEventArgs,
};
use crate::live_tree::is_live;
use crate::pointer::{
    Pointer, PointerDeviceType, PointerPoint, window_to_element, window_vector_to_element,
};
use crate::pointer_input::can_receive;

/// The gesture settings a `ManipulationMode` value selects (`ManipulationModesExtensions.
/// ToGestureSettings`, Uno `ManipulationModes.cs`). `None` (0) and `System` (65536) select none.
fn manipulation_mode_to_settings(mode: u64) -> GestureSettings {
    let mut settings = GestureSettings::NONE;
    if mode & 1 != 0 {
        settings |= GestureSettings::MANIPULATION_TRANSLATE_X;
    }
    if mode & 2 != 0 {
        settings |= GestureSettings::MANIPULATION_TRANSLATE_Y;
    }
    if mode & 4 != 0 {
        settings |= GestureSettings::MANIPULATION_TRANSLATE_RAILS_X;
    }
    if mode & 8 != 0 {
        settings |= GestureSettings::MANIPULATION_TRANSLATE_RAILS_Y;
    }
    if mode & 16 != 0 {
        settings |= GestureSettings::MANIPULATION_ROTATE;
    }
    if mode & 32 != 0 {
        settings |= GestureSettings::MANIPULATION_SCALE;
    }
    if mode & 64 != 0 {
        settings |= GestureSettings::MANIPULATION_TRANSLATE_INERTIA;
    }
    if mode & 128 != 0 {
        settings |= GestureSettings::MANIPULATION_ROTATE_INERTIA;
    }
    if mode & 256 != 0 {
        settings |= GestureSettings::MANIPULATION_SCALE_INERTIA;
    }
    settings
}

/// The element's `ManipulationMode` bits (`System` by default).
fn manipulation_mode(element: &DependencyObject) -> u32 {
    match element.get_value(PropertyIndex(PROP_UIELEMENT_MANIPULATIONMODE)) {
        Value::Enum(value) => value as u32,
        Value::I32(value) => value as u32,
        _ => 65536,
    }
}

/// The gesture settings the element's properties select.
fn element_settings(element: &DependencyObject) -> GestureSettings {
    let enabled = |property: u32| match element.get_value(PropertyIndex(property)) {
        Value::Bool(value) => value,
        _ => true,
    };
    let mut settings = GestureSettings::NONE;
    if enabled(PROP_UIELEMENT_ISTAPENABLED) {
        settings |= GestureSettings::TAP;
    }
    if enabled(PROP_UIELEMENT_ISDOUBLETAPENABLED) {
        settings |= GestureSettings::DOUBLE_TAP;
    }
    if enabled(PROP_UIELEMENT_ISRIGHTTAPENABLED) {
        settings |= GestureSettings::RIGHT_TAP;
    }
    if enabled(PROP_UIELEMENT_ISHOLDINGENABLED) {
        settings |= GestureSettings::HOLD;
    }
    settings |= manipulation_mode_to_settings(u64::from(manipulation_mode(element)));
    settings
}

/// The kind a pointer event feeds into the route's recognisers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FeedKind {
    Down,
    Move,
    Up,
    Cancel,
}

/// Per-root gesture bookkeeping: the last hit element per pointer (`OriginalSource`), the
/// element under the last pointer event (`contact`), the gestures already raised in the current
/// pointer sequence (route suppression), and the route a pressed pointer started on (kept fed
/// while pressed, as Uno's implicit capture does for an active manipulation).
#[derive(Default)]
pub(crate) struct GestureRootState {
    sources: HashMap<u32, Weak<DependencyObject>>,
    contact: Option<Weak<DependencyObject>>,
    raised: HashMap<(u32, u8), usize>,
    pressed_routes: HashMap<u32, Vec<Weak<DependencyObject>>>,
}

const KIND_TAPPED: u8 = 0;
const KIND_DOUBLE_TAPPED: u8 = 1;
const KIND_RIGHT_TAPPED: u8 = 2;
const KIND_HOLDING_STARTED: u8 = 3;
const KIND_HOLDING_COMPLETED: u8 = 4;
const KIND_HOLDING_CANCELED: u8 = 5;
const KIND_MANIPULATION: u8 = 6;

struct RecognizerEntry {
    element: Weak<DependencyObject>,
    recognizer: Option<GestureRecognizer>,
    notify_queued: bool,
}

#[derive(Default)]
struct Registry {
    next_key: usize,
    entries: HashMap<usize, RecognizerEntry>,
    key_by_element: HashMap<usize, usize>,
}

thread_local! {
    // Thread end: recognizers, their timers and weak references go, which ask for their tables with `try_with`.
    static REGISTRY: RefCell<Registry> = RefCell::new(Registry::default());
}

/// The live tree consults this table on leave, even for an element with no entry.
pub(crate) fn can_leave_tree() -> bool {
    REGISTRY.try_with(|_| ()).is_ok()
}

fn element_address(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

/// Removes the registry entry for `key`; the recogniser drops outside the borrow (stopping its
/// timers and unregistering it from the engine).
fn remove_entry(key: usize) {
    let removed = REGISTRY.with(|r| {
        let mut r = r.borrow_mut();
        let removed = r.entries.remove(&key);
        if let Some(entry) = &removed
            && let Some(element) = entry.element.upgrade()
        {
            let address = element_address(&element);
            if r.key_by_element.get(&address) == Some(&key) {
                r.key_by_element.remove(&address);
            }
        }
        removed
    });
    drop(removed);
}

/// The registry key of the recogniser attached to `element`, if any.
fn entry_key_for(element: &DependencyObject) -> Option<usize> {
    let address = element_address(element);
    REGISTRY.with(|r| {
        let r = r.borrow();
        let key = *r.key_by_element.get(&address)?;
        let alive = r
            .entries
            .get(&key)
            .and_then(|entry| entry.element.upgrade())
            .is_some_and(|entry_element| std::ptr::eq(&*entry_element, element));
        alive.then_some(key)
    })
}

/// Gets or lazily creates the recogniser for `element`, updating its settings.
fn ensure_recognizer(element: &Strong<DependencyObject>, settings: GestureSettings) -> usize {
    let address = element_address(element);
    REGISTRY.with(|r| {
        let mut r = r.borrow_mut();
        if let Some(&key) = r.key_by_element.get(&address) {
            let matches = r
                .entries
                .get(&key)
                .and_then(|entry| entry.element.upgrade())
                .is_some_and(|entry_element| std::ptr::eq(&*entry_element, &**element));
            if matches {
                if let Some(entry) = r.entries.get_mut(&key)
                    && let Some(recognizer) = entry.recognizer.as_mut()
                {
                    recognizer.set_gesture_settings(settings);
                }
                return key;
            }
            r.key_by_element.remove(&address);
            r.entries.remove(&key);
        }
        let key = r.next_key;
        r.next_key += 1;
        let mut recognizer = GestureRecognizer::new();
        recognizer.set_gesture_settings(settings);
        recognizer.set_notify(on_recognizer_notify, key as *mut c_void);
        r.entries.insert(
            key,
            RecognizerEntry {
                element: element.downgrade(),
                recognizer: Some(recognizer),
                notify_queued: false,
            },
        );
        r.key_by_element.insert(address, key);
        key
    })
}

/// Drives the recogniser behind `key` with no registry borrow held (ADR 0003): the recogniser is
/// taken out of the entry for the call and put back afterwards.
fn with_recognizer<R>(key: usize, f: impl FnOnce(&mut GestureRecognizer) -> R) -> Option<R> {
    let mut recognizer = REGISTRY.with(|r| {
        r.borrow_mut()
            .entries
            .get_mut(&key)?
            .recognizer
            .take()
    })?;
    let result = f(&mut recognizer);
    let mut slot = Some(recognizer);
    REGISTRY.with(|r| {
        if let Some(entry) = r.borrow_mut().entries.get_mut(&key) {
            entry.recognizer = slot.take();
        }
    });
    // If the entry disappeared during the call, `slot` drops here and the recogniser stops.
    drop(slot);
    Some(result)
}

/// Removes the recogniser attached to `element` when it leaves the live tree: its timers stop
/// and inertia does not continue on a dead element (T-05-25).
pub(crate) fn on_element_left_tree(element: &DependencyObject) {
    context_menu_processor::on_element_left_tree(element);
    if let Some(key) = entry_key_for(element) {
        remove_entry(key);
    }
}

/// Converts a routed pointer point into the engine's sample record. A touch or pen contact in
/// contact reports the primary (left) button, as Win32's `POINTER_FLAG_FIRSTBUTTON` does and
/// Uno's `GestureRecognizer` expects for a tap (`IsLeftButtonPressed`).
fn sample_from_point(pointer: &Pointer, point: &PointerPoint) -> PointerSample {
    let properties = &point.properties;
    let in_contact_primary =
        pointer.is_in_contact && point.device_type != PointerDeviceType::Mouse;
    PointerSample {
        pointer_id: point.pointer_id.max(0) as u32,
        device: match point.device_type {
            PointerDeviceType::Touch => DeviceType::Touch,
            PointerDeviceType::Pen => DeviceType::Pen,
            PointerDeviceType::Mouse => DeviceType::Mouse,
        },
        timestamp_us: point.timestamp.max(0) as u64,
        position: point.position,
        raw_position: point.position,
        pressure: properties.pressure,
        is_in_contact: pointer.is_in_contact,
        is_left_button: properties.is_left_button_pressed || in_contact_primary,
        is_right_button: properties.is_right_button_pressed,
        is_barrel_button: properties.is_barrel_button_pressed,
        is_eraser: properties.is_eraser,
    }
}

fn pointer_device_type(device: DeviceType) -> PointerDeviceType {
    match device {
        DeviceType::Touch => PointerDeviceType::Touch,
        DeviceType::Pen => PointerDeviceType::Pen,
        DeviceType::Mouse => PointerDeviceType::Mouse,
    }
}

/// Feeds one routed pointer event into the recogniser of every element on `route` (leaf first)
/// that asks for recognition. While a pointer is pressed the route it started on stays fed
/// even when the pointer leaves it (Uno's implicit capture for an active manipulation), so a
/// drag that leaves the element still produces Deltas and Completed. `original_source` is the
/// event's hit element (the leaf), recorded per pointer for the gesture args raised later
/// (including timer-driven events).
pub(crate) fn feed_route(
    root_state: &ContentRootState,
    route: &[Strong<DependencyObject>],
    kind: FeedKind,
    pointer: &Pointer,
    point: &PointerPoint,
) {
    let pointer_id = point.pointer_id.max(0) as u32;
    if kind != FeedKind::Move {
        context_menu_processor::stop_delayed_request();
    }
    let stored_route: Vec<Strong<DependencyObject>> = if kind == FeedKind::Down {
        Vec::new()
    } else {
        let input = root_state.input_state();
        let state = input.borrow();
        state
            .gesture
            .pressed_routes
            .get(&pointer_id)
            .map(|entries| entries.iter().filter_map(Weak::upgrade).collect())
            .unwrap_or_default()
    };
    let mut merged: Vec<Strong<DependencyObject>> = Vec::new();
    for candidate in route.iter().chain(stored_route.iter()) {
        if !merged.iter().any(|existing| existing.ptr_eq(candidate)) {
            merged.push(candidate.clone());
        }
    }
    merged.sort_by_key(|element| std::cmp::Reverse(depth(element)));
    {
        let input = root_state.input_state();
        let mut state = input.borrow_mut();
        match kind {
            FeedKind::Down => {
                state.gesture.raised.retain(|(id, _), _| *id != pointer_id);
                state.gesture.pressed_routes.insert(
                    pointer_id,
                    merged.iter().map(Strong::downgrade).collect(),
                );
            }
            FeedKind::Up | FeedKind::Cancel => {
                state.gesture.pressed_routes.remove(&pointer_id);
            }
            FeedKind::Move => {}
        }
        state.gesture.contact = route.first().map(Strong::downgrade);
        if let Some(leaf) = merged.first() {
            state.gesture.sources.insert(pointer_id, leaf.downgrade());
        }
    }
    let sample = sample_from_point(pointer, point);
    for element in &merged {
        if !can_receive(element) {
            continue;
        }
        let settings = element_settings(element);
        if settings.is_empty() {
            if let Some(key) = entry_key_for(element) {
                remove_entry(key);
            }
            continue;
        }
        let key = ensure_recognizer(element, settings);
        with_recognizer(key, |recognizer| match kind {
            FeedKind::Down => recognizer.process_down_event(sample),
            FeedKind::Move => recognizer.process_move_events(&[sample]),
            FeedKind::Up => recognizer.process_up_event(sample),
            FeedKind::Cancel => recognizer.process_cancel(pointer_id),
        });
    }
}

/// The notify hook registered on each recogniser (timer-driven events and inertia start). It
/// carries the registry key, never a pointer to the element: a dropped element's entry is
/// removed and nothing is delivered (T-05-24).
extern "C" fn on_recognizer_notify(ctx: *mut c_void) {
    let key = ctx as usize;
    let snapshot = REGISTRY.with(|r| {
        let r = r.borrow();
        let entry = r.entries.get(&key)?;
        let element = entry.element.upgrade()?;
        let coasting = entry
            .recognizer
            .as_ref()
            .is_some_and(GestureRecognizer::is_coasting);
        Some((element, coasting))
    });
    let Some((element, coasting)) = snapshot else {
        remove_entry(key);
        return;
    };
    let Some(root_state) = root_state_for_element(&element) else {
        remove_entry(key);
        return;
    };
    if coasting {
        uno_host::services::request_frame(root_state.host_window());
    }
    let enqueue = REGISTRY.with(|r| {
        let mut r = r.borrow_mut();
        match r.entries.get_mut(&key) {
            Some(entry) if !entry.notify_queued => {
                entry.notify_queued = true;
                true
            }
            _ => false,
        }
    });
    if !enqueue {
        return;
    }
    let queued = DispatcherQueue::get_for_current_thread().is_some_and(|queue| {
        queue.try_enqueue(
            DispatcherQueuePriority::Normal,
            raise_pending_work,
            key as *mut c_void,
        )
    });
    if !queued {
        REGISTRY.with(|r| {
            if let Some(entry) = r.borrow_mut().entries.get_mut(&key) {
                entry.notify_queued = false;
            }
        });
        raise_pending(&root_state);
    }
}

/// The dispatcher work item enqueued by [`on_recognizer_notify`].
extern "C" fn raise_pending_work(ctx: *mut c_void) {
    let key = ctx as usize;
    let element = REGISTRY.with(|r| {
        let mut r = r.borrow_mut();
        let entry = r.entries.get_mut(&key)?;
        entry.notify_queued = false;
        entry.element.upgrade()
    });
    let Some(element) = element else {
        remove_entry(key);
        return;
    };
    let Some(root_state) = root_state_for_element(&element) else {
        remove_entry(key);
        return;
    };
    raise_pending(&root_state);
}

fn depth(element: &DependencyObject) -> usize {
    let mut depth = 0;
    let mut current = element.parent();
    while let Some(parent) = current {
        depth += 1;
        current = parent.parent();
    }
    depth
}

/// Drains the queued events of every recogniser belonging to `root_state`, deepest element first
/// (so a descendant's gesture is raised before its ancestors' duplicates are considered).
fn drain_pending_for_root(
    root_state: &ContentRootState,
) -> Vec<(usize, Strong<DependencyObject>, Vec<GestureEvent>)> {
    let candidates: Vec<(usize, usize, Strong<DependencyObject>)> = REGISTRY.with(|r| {
        let mut r = r.borrow_mut();
        let mut stale = Vec::new();
        let mut entries = Vec::new();
        for (&key, entry) in r.entries.iter() {
            let Some(element) = entry.element.upgrade() else {
                stale.push(key);
                continue;
            };
            let Some(entry_root) = root_state_for_element(&element) else {
                // The element left the tree: drop its recogniser (stops inertia, T-05-25).
                stale.push(key);
                continue;
            };
            if std::ptr::eq(Rc::as_ptr(&entry_root), root_state) {
                entries.push((depth(&element), key, element));
            }
        }
        for key in stale {
            if let Some(entry) = r.entries.remove(&key)
                && let Some(element) = entry.element.upgrade()
            {
                let address = element_address(&element);
                if r.key_by_element.get(&address) == Some(&key) {
                    r.key_by_element.remove(&address);
                }
            }
        }
        entries
    });
    let mut ordered = candidates;
    ordered.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut batch = Vec::new();
    for (_, key, element) in ordered {
        let events = with_recognizer(key, |recognizer| {
            let mut events = Vec::new();
            recognizer.drain_events(&mut events);
            events
        })
        .unwrap_or_default();
        if events.is_empty() || !can_receive(&element) {
            continue;
        }
        batch.push((key, element, events));
    }
    batch
}

fn event_pointer_id(event: &GestureEvent) -> u32 {
    match event {
        GestureEvent::Tapped { pointer_id, .. }
        | GestureEvent::RightTapped { pointer_id, .. }
        | GestureEvent::Holding { pointer_id, .. }
        | GestureEvent::Dragging { pointer_id, .. }
        | GestureEvent::ManipulationStarting { pointer_id, .. }
        | GestureEvent::ManipulationStarted { pointer_id, .. }
        | GestureEvent::ManipulationUpdated { pointer_id, .. }
        | GestureEvent::ManipulationInertiaStarting { pointer_id, .. }
        | GestureEvent::ManipulationCompleted { pointer_id, .. } => *pointer_id,
    }
}

fn event_kind(event: &GestureEvent) -> u8 {
    match event {
        GestureEvent::Tapped { tap_count, .. } => {
            if *tap_count >= 2 {
                KIND_DOUBLE_TAPPED
            } else {
                KIND_TAPPED
            }
        }
        GestureEvent::RightTapped { .. } => KIND_RIGHT_TAPPED,
        GestureEvent::Holding { state, .. } => match state {
            HoldingState::Started => KIND_HOLDING_STARTED,
            HoldingState::Completed => KIND_HOLDING_COMPLETED,
            HoldingState::Canceled => KIND_HOLDING_CANCELED,
        },
        GestureEvent::Dragging { .. } => 0xFF,
        GestureEvent::ManipulationStarting { .. }
        | GestureEvent::ManipulationStarted { .. }
        | GestureEvent::ManipulationUpdated { .. }
        | GestureEvent::ManipulationInertiaStarting { .. }
        | GestureEvent::ManipulationCompleted { .. } => KIND_MANIPULATION,
    }
}

fn parent_position(element: &Strong<DependencyObject>, window_position: Point) -> Point {
    match element.parent() {
        Some(parent) => window_to_element(&parent, window_position),
        None => window_position,
    }
}

fn map_delta(element: &Strong<DependencyObject>, delta: ManipulationDelta) -> ManipulationDelta {
    let Some(parent) = element.parent() else {
        return delta;
    };
    ManipulationDelta {
        translation: window_vector_to_element(&parent, delta.translation),
        rotation: delta.rotation,
        scale: delta.scale,
        expansion: delta.expansion,
    }
}

fn map_velocities(
    element: &Strong<DependencyObject>,
    velocities: ManipulationVelocities,
) -> ManipulationVelocities {
    let Some(parent) = element.parent() else {
        return velocities;
    };
    ManipulationVelocities {
        linear: window_vector_to_element(&parent, velocities.linear),
        angular: velocities.angular,
        expansion: velocities.expansion,
    }
}

enum RaiseAction {
    None,
    Complete,
}

fn apply_inertia_behaviours(key: usize, args: &ManipulationInertiaStartingRoutedEventArgs) {
    with_recognizer(key, |recognizer| {
        if let Some(value) = args.desired_displacement() {
            let _ = recognizer.set_desired_displacement(value);
        }
        if let Some(value) = args.desired_displacement_deceleration() {
            let _ = recognizer.set_desired_displacement_deceleration(value);
        }
        if let Some(value) = args.desired_rotation() {
            let _ = recognizer.set_desired_rotation(value);
        }
        if let Some(value) = args.desired_rotation_deceleration() {
            let _ = recognizer.set_desired_rotation_deceleration(value);
        }
        if let Some(value) = args.desired_expansion() {
            let _ = recognizer.set_desired_expansion(value);
        }
        if let Some(value) = args.desired_expansion_deceleration() {
            let _ = recognizer.set_desired_expansion_deceleration(value);
        }
    });
}

/// Completes the recogniser behind `key` and discards the events that completion produces (an
/// ancestor whose duplicate gesture was suppressed stops recognising this sequence).
fn complete_and_discard(key: usize) {
    with_recognizer(key, |recognizer| {
        recognizer.complete_gesture();
        let mut discard = Vec::new();
        recognizer.drain_events(&mut discard);
    });
}

fn raise_one(
    root_state: &ContentRootState,
    key: usize,
    owner: &Strong<DependencyObject>,
    event: GestureEvent,
) -> RaiseAction {
    let pointer_id = event_pointer_id(&event);
    let original_source = {
        let input = root_state.input_state();
        let state = input.borrow();
        state
            .gesture
            .sources
            .get(&pointer_id)
            .and_then(Weak::upgrade)
    };
    let original_source = original_source
        .filter(is_live)
        .unwrap_or_else(|| owner.clone());

    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(original_source));
    let event_index = match event {
        GestureEvent::Tapped {
            pointer_id,
            device,
            position,
            tap_count,
        } => {
            if tap_count >= 2 {
                args.set_payload(DoubleTappedRoutedEventArgs::new(
                    pointer_device_type(device),
                    pointer_id as i32,
                    position,
                ));
                EventIndex(EVENT_UIELEMENT_DOUBLETAPPED)
            } else {
                args.set_payload(TappedRoutedEventArgs::new(
                    pointer_device_type(device),
                    pointer_id as i32,
                    position,
                ));
                EventIndex(EVENT_UIELEMENT_TAPPED)
            }
        }
        GestureEvent::RightTapped {
            pointer_id,
            device,
            position,
        } => {
            args.set_payload(RightTappedRoutedEventArgs::new(
                pointer_device_type(device),
                pointer_id as i32,
                position,
            ));
            EventIndex(EVENT_UIELEMENT_RIGHTTAPPED)
        }
        GestureEvent::Holding {
            pointer_id,
            device,
            position,
            state,
        } => {
            args.set_payload(HoldingRoutedEventArgs::new(
                pointer_device_type(device),
                pointer_id as i32,
                position,
                state,
            ));
            EventIndex(EVENT_UIELEMENT_HOLDING)
        }
        GestureEvent::Dragging { .. } => return RaiseAction::None,
        GestureEvent::ManipulationStarting {
            pointer_id,
            device,
            position,
            ..
        } => {
            args.set_payload(ManipulationStartingRoutedEventArgs::new(
                owner.clone(),
                pointer_device_type(device),
                pointer_id as i32,
                manipulation_mode(owner),
                parent_position(owner, position),
            ));
            EventIndex(EVENT_UIELEMENT_MANIPULATIONSTARTING)
        }
        GestureEvent::ManipulationStarted {
            pointer_id,
            device,
            position,
            cumulative,
        } => {
            args.set_payload(ManipulationStartedRoutedEventArgs::new(
                owner.clone(),
                pointer_device_type(device),
                pointer_id as i32,
                parent_position(owner, position),
                map_delta(owner, cumulative),
            ));
            EventIndex(EVENT_UIELEMENT_MANIPULATIONSTARTED)
        }
        GestureEvent::ManipulationUpdated {
            pointer_id,
            device,
            position,
            delta,
            cumulative,
            velocities,
            is_inertial,
        } => {
            args.set_payload(ManipulationDeltaRoutedEventArgs::new(
                owner.clone(),
                pointer_device_type(device),
                pointer_id as i32,
                parent_position(owner, position),
                map_delta(owner, delta),
                map_delta(owner, cumulative),
                map_velocities(owner, velocities),
                is_inertial,
            ));
            EventIndex(EVENT_UIELEMENT_MANIPULATIONDELTA)
        }
        GestureEvent::ManipulationInertiaStarting {
            pointer_id,
            device,
            position,
            delta,
            cumulative,
            velocities,
            ..
        } => {
            args.set_payload(ManipulationInertiaStartingRoutedEventArgs::new(
                owner.clone(),
                pointer_device_type(device),
                pointer_id as i32,
                parent_position(owner, position),
                map_delta(owner, delta),
                map_delta(owner, cumulative),
                map_velocities(owner, velocities),
            ));
            EventIndex(EVENT_UIELEMENT_MANIPULATIONINERTIASTARTING)
        }
        GestureEvent::ManipulationCompleted {
            pointer_id,
            device,
            position,
            cumulative,
            velocities,
            is_inertial,
        } => {
            args.set_payload(ManipulationCompletedRoutedEventArgs::new(
                owner.clone(),
                pointer_device_type(device),
                pointer_id as i32,
                parent_position(owner, position),
                map_delta(owner, cumulative),
                map_velocities(owner, velocities),
                is_inertial,
            ));
            EventIndex(EVENT_UIELEMENT_MANIPULATIONCOMPLETED)
        }
    };
    raise_routed_event(owner, event_index, &mut args);
    // InputServices.cpp:2472-2475: an unhandled RightTapped raises RightTappedUnhandled.
    if event_index == EventIndex(EVENT_UIELEMENT_RIGHTTAPPED)
        && let Some(payload) = args.payload::<RightTappedRoutedEventArgs>().copied()
    {
        if !args.handled() {
            let mut unhandled = RoutedEventArgs::new();
            unhandled.set_original_source(Some(owner.clone()));
            unhandled.set_payload(payload);
            crate::control::raise_right_tapped_unhandled(owner, &mut unhandled);
        }
        // InputServices.cpp:2476-2490: then the context request of the mouse and the pen, also
        // when RightTapped was handled. A touch asks with a hold.
        if payload.pointer_device_type() != PointerDeviceType::Touch {
            context_menu_processor::raise_context_requested(
                owner,
                args.original_source().cloned(),
                Some(payload.get_position(None)),
            );
        }
    }
    // InputServices.cpp:2453-2459: a touch asks for the context with a hold.
    if let Some(payload) = args.payload::<HoldingRoutedEventArgs>().copied()
        && payload.pointer_device_type() == PointerDeviceType::Touch
    {
        let contact = {
            let input = root_state.input_state();
            let state = input.borrow();
            let contact = state.gesture.contact.as_ref().and_then(Weak::upgrade);
            contact.filter(|_| state.captures.captured_by(pointer_id).is_none())
        };
        context_menu_processor::on_holding(
            root_state,
            contact.filter(is_live),
            owner,
            args.original_source().cloned(),
            payload.get_position(None),
            payload.holding_state(),
        );
    }
    if let Some(delta_args) = args.payload_mut::<ManipulationDeltaRoutedEventArgs>()
        && delta_args.take_complete_request()
    {
        with_recognizer(key, |recognizer| recognizer.complete_gesture());
        return RaiseAction::Complete;
    }
    if let Some(inertia_args) = args.payload::<ManipulationInertiaStartingRoutedEventArgs>() {
        apply_inertia_behaviours(key, inertia_args);
    }
    RaiseAction::None
}

fn any_coasting_for_root(root_state: &ContentRootState) -> bool {
    REGISTRY.with(|r| {
        let r = r.borrow();
        r.entries.values().any(|entry| {
            let Some(element) = entry.element.upgrade() else {
                return false;
            };
            let Some(entry_root) = root_state_for_element(&element) else {
                return false;
            };
            std::ptr::eq(Rc::as_ptr(&entry_root), root_state)
                && entry
                    .recognizer
                    .as_ref()
                    .is_some_and(GestureRecognizer::is_coasting)
        })
    })
}

/// Drains every recogniser on `root_state` and raises the queued gesture and manipulation routed
/// events (WinUI order and `Handled` rules). Events are drained into a local list before any
/// handler runs; a handler's `Complete()` request completes the gesture and its `Completed` is
/// raised on the next pass. Requests a frame while any recogniser is coasting on inertia.
pub(crate) fn raise_pending(root_state: &ContentRootState) {
    for _ in 0..8 {
        let batch = drain_pending_for_root(root_state);
        if batch.is_empty() {
            break;
        }
        let mut another_round = false;
        for (key, owner, events) in batch {
            for event in events {
                if matches!(event, GestureEvent::Dragging { .. }) {
                    continue;
                }
                if !can_receive(&owner) {
                    continue;
                }
                let pointer_id = event_pointer_id(&event);
                let kind = event_kind(&event);
                let owner_address = element_address(&owner);
                let suppressed = {
                    let input = root_state.input_state();
                    let mut state = input.borrow_mut();
                    match state.gesture.raised.get(&(pointer_id, kind)).copied() {
                        Some(claimed) if claimed != owner_address => true,
                        _ => {
                            state.gesture.raised.insert((pointer_id, kind), owner_address);
                            false
                        }
                    }
                };
                if suppressed {
                    if kind == KIND_MANIPULATION {
                        complete_and_discard(key);
                    }
                    continue;
                }
                if matches!(
                    raise_one(root_state, key, &owner, event),
                    RaiseAction::Complete
                ) {
                    another_round = true;
                }
            }
        }
        if !another_round {
            break;
        }
    }
    if any_coasting_for_root(root_state) {
        uno_host::services::request_frame(root_state.host_window());
    }
}
