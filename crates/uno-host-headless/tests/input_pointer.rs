//! Headless pointer input tests (TREE-04, D-02): the `Finger`/`Mouse`/`Pen` helpers build
//! `InputEvent` values and send them through the same `window_input` entry the Win32 host uses.

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    Border, ColumnDefinition, ColumnDefinitionCollection, EventIndex, Grid, RoutedEventArgs,
    UIElement,
};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERMOVED,
    EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED, EVENT_UIELEMENT_POINTERWHEELCHANGED,
    PROP_BORDER_BACKGROUND, PROP_COLUMNDEFINITION_WIDTH, PROP_GRID_COLUMN,
    PROP_SOLIDCOLORBRUSH_COLOR,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, GridLength, GridUnitType};

const POINTER_ENTERED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERENTERED);
const POINTER_EXITED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTEREXITED);
const POINTER_MOVED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERMOVED);
const POINTER_PRESSED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERPRESSED);
const POINTER_RELEASED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERRELEASED);
const POINTER_WHEEL_CHANGED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERWHEELCHANGED);

thread_local! {
    static LOG: RefCell<Vec<(&'static str, usize)>> = const { RefCell::new(Vec::new()) };
}

fn take_log() -> Vec<(&'static str, usize)> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn record(event: &'static str, ctx: *mut c_void) {
    LOG.with(|log| log.borrow_mut().push((event, ctx as usize)));
}

fn label(n: usize) -> *mut c_void {
    n as *mut c_void
}

extern "C" fn on_entered(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    record("Entered", ctx);
}

extern "C" fn on_exited(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    record("Exited", ctx);
}

extern "C" fn on_moved(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    record("Moved", ctx);
}

extern "C" fn on_pressed(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    record("Pressed", ctx);
}

extern "C" fn on_released(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    record("Released", ctx);
}

extern "C" fn on_wheel(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    record("WheelChanged", ctx);
}

fn attach(element: &Strong<DependencyObject>, tag: usize) {
    UIElement::add_handler(element, POINTER_ENTERED, on_entered, label(tag), None, false);
    UIElement::add_handler(element, POINTER_EXITED, on_exited, label(tag), None, false);
    UIElement::add_handler(element, POINTER_MOVED, on_moved, label(tag), None, false);
    UIElement::add_handler(element, POINTER_PRESSED, on_pressed, label(tag), None, false);
    UIElement::add_handler(element, POINTER_RELEASED, on_released, label(tag), None, false);
    UIElement::add_handler(element, POINTER_WHEEL_CHANGED, on_wheel, label(tag), None, false);
}

fn border() -> Strong<DependencyObject> {
    let border = Border::create();
    let brush = SolidColorBrush::create();
    brush
        .set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(Color {
                a: 0xFF,
                r: 0x2E,
                g: 0x7D,
                b: 0x32,
            })),
        )
        .expect("brush color");
    border
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(brush),
        )
        .expect("background");
    border
}

/// A 200x200 Grid with two star columns; col1 at x 0..100, col2 at x 100..200.
fn two_columns_scene() -> (HeadlessHost, Strong<DependencyObject>, Strong<DependencyObject>) {
    let mut host = HeadlessHost::new(200.0, 200.0, 1.0).expect("headless host");
    let grid = Grid::create();
    let columns = Grid::column_definitions(&grid);
    for _ in 0..2 {
        let definition = ColumnDefinition::create();
        definition
            .set_value(
                PropertyIndex(PROP_COLUMNDEFINITION_WIDTH),
                Value::Struct(StructValue::GridLength(GridLength {
                    value: 1.0,
                    unit: GridUnitType::Star,
                })),
            )
            .expect("column width");
        ColumnDefinitionCollection::append(&columns, Value::Object(definition)).expect("column");
    }
    let col1 = border();
    let col2 = border();
    col2.set_value(PropertyIndex(PROP_GRID_COLUMN), Value::I32(1))
        .expect("column 1");
    let children = uno_element::Panel::children(&grid).expect("grid children");
    uno_element::UIElementCollection::append(&children, Value::Object(col1.clone())).expect("col1");
    uno_element::UIElementCollection::append(&children, Value::Object(col2.clone())).expect("col2");
    host.set_content(grid).expect("set content");
    host.run_until_idle().expect("scene becomes idle");
    (host, col1, col2)
}

#[test]
fn finger_tap_produces_entered_pressed_released_exited_in_order() {
    let (mut host, col1, col2) = two_columns_scene();
    attach(&col1, 1);
    attach(&col2, 2);

    let mut finger = host.finger();
    finger.tap(&mut host, 50.0, 100.0).expect("tap");

    assert_eq!(
        take_log(),
        vec![
            ("Entered", 1),
            ("Pressed", 1),
            ("Released", 1),
            ("Exited", 1),
        ],
        "a finger tap raises Entered, Pressed, Released, Exited on the tapped Border in order"
    );
}

extern "C" fn record_left_button(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let point = args.payload::<uno_element::PointerRoutedEventArgs>().expect("pointer args").current_point();
    record(if point.properties.is_left_button_pressed { "left" } else { "not left" }, ctx);
}

/// Uno `Finger.GetPress` and `Pen.GetPress` inject `FirstButton`, and the Win32 and browser hosts
/// report it for a contact. ButtonBase ignores a press without it.
#[test]
fn a_contact_of_every_device_presses_the_left_button() {
    let (mut host, col1, _) = two_columns_scene();
    UIElement::add_handler(&col1, POINTER_PRESSED, record_left_button, label(1), None, false);
    for mut pointer in [host.mouse(), host.finger(), host.pen()] {
        pointer.tap(&mut host, 50.0, 100.0).expect("tap");
        assert_eq!(take_log(), vec![("left", 1)]);
    }
}

#[test]
fn mouse_move_to_across_two_borders_produces_enter_exit_pair() {
    let (mut host, col1, col2) = two_columns_scene();
    attach(&col1, 1);
    attach(&col2, 2);

    let mut mouse = host.mouse();
    mouse.move_to(&mut host, 50.0, 100.0).expect("move over col1");
    assert_eq!(take_log(), vec![("Entered", 1), ("Moved", 1)]);

    mouse.move_to(&mut host, 150.0, 100.0).expect("move over col2");
    assert_eq!(
        take_log(),
        vec![("Exited", 1), ("Entered", 2), ("Moved", 2)],
        "moving across both borders raises the exit/enter pair and Moved on the new element"
    );
}

#[test]
fn wheel_helper_sends_wheel_changed_and_scene_still_renders() {
    let (mut host, col1, col2) = two_columns_scene();
    attach(&col1, 1);
    attach(&col2, 2);

    let mut mouse = host.mouse();
    mouse.move_to(&mut host, 50.0, 100.0).expect("move over col1");
    let _ = take_log();
    mouse.wheel(&mut host, -120).expect("wheel");

    assert_eq!(
        take_log(),
        vec![("WheelChanged", 1)],
        "the wheel helper raises PointerWheelChanged on the element under the pointer"
    );

    // The scene still renders through run_until_idle after the injected input.
    host.run_until_idle().expect("scene still becomes idle");
    let pixels = host.pixels();
    assert_eq!(pixels.len(), 200 * 200 * 4, "a frame was rendered");
    assert!(
        pixels.as_chunks::<4>().0.iter().any(|px| px[3] != 0),
        "the rendered frame is not empty"
    );
}

extern "C" fn record_id(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let id = args.payload::<uno_element::PointerRoutedEventArgs>().expect("pointer args").pointer().pointer_id;
    LOG.with(|log| log.borrow_mut().push(("id", id as usize)));
}

/// Uno's `GetFinger(id: 101)`: two fingers are two pointers.
#[test]
fn a_finger_with_an_own_id_is_a_pointer_of_its_own() {
    let (mut host, col1, _) = two_columns_scene();
    for event in [POINTER_PRESSED, POINTER_MOVED, POINTER_RELEASED] {
        UIElement::add_handler(&col1, event, record_id, label(1), None, false);
    }
    let (mut first, mut second) = (host.finger(), host.finger_with_id(7));
    first.press(&mut host, 20.0, 50.0).expect("press");
    second.press(&mut host, 60.0, 50.0).expect("press");
    assert_eq!(take_log(), [("id", 42), ("id", 7)]);
    second.move_to(&mut host, 65.0, 50.0).expect("move");
    first.move_to(&mut host, 25.0, 50.0).expect("move");
    assert_eq!(take_log(), [("id", 7), ("id", 42)]);
    second.release(&mut host).expect("release");
    first.release(&mut host).expect("release");
    assert_eq!(take_log(), [("id", 7), ("id", 42)]);
}
