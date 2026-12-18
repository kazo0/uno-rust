//! Gesture routed-event tests (TREE-05): code-built trees driven through `window_input` with
//! pump time through `TestRoot::pump_at` (D-02, D-12, D-17).

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    Border, EventIndex, RoutedEventArgs, TappedRoutedEventArgs, UIElement, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED, EVENT_UIELEMENT_TAPPED,
    PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_types::SizeF;

const POINTER_PRESSED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERPRESSED);
const POINTER_RELEASED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERRELEASED);
const TAPPED: EventIndex = EventIndex(EVENT_UIELEMENT_TAPPED);

const MS: u64 = 1_000_000;

thread_local! {
    static LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

fn take_log() -> Vec<&'static str> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn record(name: &'static str) {
    LOG.with(|log| log.borrow_mut().push(name));
}

extern "C" fn on_pressed(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    record("pressed");
}

extern "C" fn on_released(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    record("released");
}

extern "C" fn on_tapped(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    assert!(args.payload::<TappedRoutedEventArgs>().is_some(), "Tapped args payload");
    record("tapped");
}

fn set_background(element: &DependencyObject) {
    element
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(SolidColorBrush::create()),
        )
        .expect("background");
}

fn full_border() -> Strong<DependencyObject> {
    let border = Border::create();
    set_background(&border);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    border
}

fn root_border() -> (support::TestRoot, Strong<DependencyObject>) {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let border = full_border();
    root.set_content(&border);
    root.layout().expect("layout");
    (root, border)
}

fn attach(element: &Strong<DependencyObject>) {
    UIElement::add_handler(element, POINTER_PRESSED, on_pressed, std::ptr::null_mut(), None, false);
    UIElement::add_handler(element, POINTER_RELEASED, on_released, std::ptr::null_mut(), None, false);
    UIElement::add_handler(element, TAPPED, on_tapped, std::ptr::null_mut(), None, false);
}

fn touch(kind: InputKind, x: f64, y: f64, ts_ns: u64) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if kind == InputKind::PointerDown || kind == InputKind::PointerMove {
        flags |= UNO_INPUT_FLAG_IN_CONTACT;
    }
    let event = InputEvent::new(kind, ts_ns)
        .with_pointer(42, PointerDeviceKind::Touch, x, y)
        .with_flags(flags);
    if kind == InputKind::PointerDown || kind == InputKind::PointerMove {
        event.with_pressure(1.0)
    } else {
        event
    }
}

fn send(root: &support::TestRoot, event: &InputEvent<'_>) {
    window_input(&root.content_root(), event).expect("valid input event");
}

#[test]
fn tracer_finger_tap_records_pressed_released_tapped_in_order() {
    let (root, border) = root_border();
    attach(&border);
    send(&root, &touch(InputKind::PointerDown, 50.0, 50.0, 0));
    send(&root, &touch(InputKind::PointerUp, 50.0, 50.0, MS));
    assert_eq!(take_log(), vec!["pressed", "released", "tapped"]);
}

#[test]
fn tracer_finger_drag_past_tap_slop_raises_no_tapped() {
    let (root, border) = root_border();
    attach(&border);
    send(&root, &touch(InputKind::PointerDown, 50.0, 50.0, 0));
    send(&root, &touch(InputKind::PointerMove, 80.0, 50.0, MS));
    send(&root, &touch(InputKind::PointerUp, 80.0, 50.0, 2 * MS));
    assert_eq!(take_log(), vec!["pressed", "released"]);
}

// Keep the mouse helper referenced for later tasks.
#[allow(dead_code)]
fn mouse_event(kind: InputKind, x: f64, y: f64, ts_ns: u64) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if kind == InputKind::PointerDown || kind == InputKind::PointerMove {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    InputEvent::new(kind, ts_ns)
        .with_pointer(1, PointerDeviceKind::Mouse, x, y)
        .with_flags(flags)
}
