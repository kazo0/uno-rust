//! The pointer state machine (TREE-04): hit testing, the over chain, and pointer routed
//! events in WinUI's order.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/ContentRoot/PointerInputProcessor.cpp
//!   winui@14364e6c src/dxaml/xcp/core/input/InputServices.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/InputManager.Pointers.Managed.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/UIElement.Pointers.cs
//! Implements: Microsoft.UI.Xaml.Input.PointerRoutedEventArgs

use std::cell::RefCell;
use std::collections::HashMap;

use uno_base::{Strong, Weak};
use uno_host::input_event::{
    InputEvent, InputKind, UNO_INPUT_FLAG_BARREL, UNO_INPUT_FLAG_ERASER, UNO_INPUT_FLAG_IN_CONTACT,
    UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_INVERTED, UNO_INPUT_FLAG_LEFT_BUTTON,
    UNO_INPUT_FLAG_MIDDLE_BUTTON, UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON,
    UNO_INPUT_FLAG_X1_BUTTON, UNO_INPUT_FLAG_X2_BUTTON,
};
use uno_meta::tables::EVENT_UIELEMENT_POINTERPRESSED;
use uno_props::DependencyObject;
use uno_props::events::{EventIndex, RoutedEventArgs};
use uno_types::{Point, Rect};

use crate::content_root::ContentRoot;
use crate::event_manager::raise_routed_event;
use crate::hit_test::top_most_element_at;
use crate::input_manager::InputResult;
use crate::pointer::{
    Pointer, PointerDeviceType, PointerPoint, PointerPointProperties, PointerRoutedEventArgs,
};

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
}

impl PointerState {
    fn new(device: PointerDeviceType) -> Self {
        PointerState {
            device,
            over_chain: Vec::new(),
            pressed: false,
            last_point: None,
        }
    }
}

/// The pointer states of one content root.
pub(crate) type PointerMap = HashMap<u32, PointerState>;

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

/// Builds the routed-event args carrying the pointer payload.
fn args_for(event: &InputEvent<'_>, point: PointerPoint) -> RoutedEventArgs {
    let mut args = RoutedEventArgs::new();
    args.set_payload(PointerRoutedEventArgs::new(
        pointer_from_event(event),
        event.modifiers,
        point,
        vec![point],
    ));
    args
}

/// The over chain at `point`, leaf first: the hit element followed by its ancestors.
fn chain_at(root: &ContentRoot, point: Point) -> Vec<Strong<DependencyObject>> {
    let Some(hit) = top_most_element_at(root, point) else {
        return Vec::new();
    };
    let mut chain = vec![hit.clone()];
    let mut current = hit;
    while let Some(parent) = current.parent() {
        chain.push(parent.clone());
        current = parent;
    }
    chain
}

/// Upgrades the weak over chain stored for `pointer_id`, dropping dead references.
fn stored_chain(pointers: &PointerMap, pointer_id: u32) -> Vec<Strong<DependencyObject>> {
    pointers
        .get(&pointer_id)
        .map(|state| {
            state
                .over_chain
                .iter()
                .filter_map(Weak::upgrade)
                .collect()
        })
        .unwrap_or_default()
}

/// Records the chain and last point for `pointer_id`, creating the state when absent.
fn update_pointer(
    pointers: &mut PointerMap,
    pointer_id: u32,
    device: PointerDeviceType,
    chain: &[Strong<DependencyObject>],
    point: PointerPoint,
) {
    let state = pointers
        .entry(pointer_id)
        .or_insert_with(|| PointerState::new(device));
    state.over_chain = chain.iter().map(Strong::downgrade).collect();
    state.last_point = Some(point);
}

/// Removes all state for `pointer_id`.
fn remove_pointer(pointers: &mut PointerMap, pointer_id: u32) {
    pointers.remove(&pointer_id);
}

/// Processes one pointer input event against `root`'s pointer state.
pub(crate) fn process_pointer(
    root: &ContentRoot,
    state: &RefCell<crate::input_manager::RootInputState>,
    event: &InputEvent<'_>,
) -> InputResult {
    match event.kind {
        InputKind::PointerDown => process_down(root, state, event),
        _ => InputResult::default(),
    }
}

fn process_down(
    root: &ContentRoot,
    state: &RefCell<crate::input_manager::RootInputState>,
    event: &InputEvent<'_>,
) -> InputResult {
    let point = pointer_point_from_event(event);
    let device = PointerDeviceType::from(event.device);
    let chain = chain_at(
        root,
        Point {
            x: event.x,
            y: event.y,
        },
    );
    let Some(hit) = chain.first().cloned() else {
        return InputResult::default();
    };
    {
        let mut input = state.borrow_mut();
        update_pointer(&mut input.pointers, event.pointer_id, device, &chain, point);
        if let Some(pointer) = input.pointers.get_mut(&event.pointer_id) {
            pointer.pressed = true;
        }
    }
    let mut args = args_for(event, point);
    let handled = raise_routed_event(&hit, EventIndex(EVENT_UIELEMENT_POINTERPRESSED), &mut args);
    InputResult { handled }
}
