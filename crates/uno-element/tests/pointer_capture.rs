//! Pointer capture and cursor tests (TREE-04): code-built trees driven through `window_input`
//! (D-02, D-17).
//!
//! Written from WinUI `PointerInputProcessor.cpp` (`SetPointerCapture` :1742,
//! `ReleasePointerCapture` :1579, `ProcessPointerCaptureEnterLeave` :799) and Uno's
//! `PointerCapture.cs` / `UIElement.Pointers.cs` first; the Uno `Given_InputManager` capture
//! and cursor rows are ported in `input_rows.rs`.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    Border, ColumnDefinition, ColumnDefinitionCollection, EventIndex, Grid, InputResult, Pointer,
    PointerDeviceType, PointerRoutedEventArgs, RoutedEventArgs, UIElement, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_POINTERCAPTURELOST, EVENT_UIELEMENT_POINTERENTERED,
    EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERMOVED,
    EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED, PROP_BORDER_BACKGROUND,
    PROP_COLUMNDEFINITION_WIDTH, PROP_GRID_COLUMN,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{GridLength, GridUnitType, SizeF};

const POINTER_ENTERED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERENTERED);
const POINTER_EXITED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTEREXITED);
const POINTER_MOVED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERMOVED);
const POINTER_PRESSED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERPRESSED);
const POINTER_RELEASED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERRELEASED);
const POINTER_CAPTURE_LOST: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERCAPTURELOST);

const TS: u64 = 1_000_000;

fn label(n: usize) -> *mut c_void {
    n as *mut c_void
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Entry {
    event: &'static str,
    label: usize,
    pointer_id: i32,
}

thread_local! {
    static LOG: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
    static CAPTURE_TARGET: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static CAPTURE_RESULT: Cell<Option<bool>> = const { Cell::new(None) };
}

fn take_log() -> Vec<Entry> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn record(event: &'static str, ctx: *mut c_void, args: &RoutedEventArgs) {
    let pointer_args = args
        .payload::<PointerRoutedEventArgs>()
        .expect("PointerRoutedEventArgs payload");
    LOG.with(|log| {
        log.borrow_mut().push(Entry {
            event,
            label: ctx as usize,
            pointer_id: pointer_args.pointer().pointer_id,
        })
    });
}

extern "C" fn on_entered(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("Entered", ctx, args);
}

extern "C" fn on_exited(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("Exited", ctx, args);
}

extern "C" fn on_moved(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("Moved", ctx, args);
}

extern "C" fn on_pressed(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("Pressed", ctx, args);
}

extern "C" fn on_released(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("Released", ctx, args);
}

extern "C" fn on_capture_lost(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("CaptureLost", ctx, args);
}

/// Captures the pointer for `CAPTURE_TARGET` when a pointer is pressed (WinUI/Uno capture is
/// normally requested in a `PointerPressed` handler).
extern "C" fn capture_on_pressed(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("Pressed", ctx, args);
    let pointer = args
        .payload::<PointerRoutedEventArgs>()
        .expect("PointerRoutedEventArgs payload")
        .pointer();
    let target = CAPTURE_TARGET.with(|slot| slot.borrow().clone());
    if let Some(target) = target {
        let captured = UIElement::capture_pointer(&target, &pointer);
        CAPTURE_RESULT.with(|slot| slot.set(Some(captured)));
    }
}

fn attach_all(element: &Strong<DependencyObject>, tag: usize) {
    UIElement::add_handler(element, POINTER_ENTERED, on_entered, label(tag), None, false);
    UIElement::add_handler(element, POINTER_EXITED, on_exited, label(tag), None, false);
    UIElement::add_handler(element, POINTER_MOVED, on_moved, label(tag), None, false);
    UIElement::add_handler(element, POINTER_PRESSED, on_pressed, label(tag), None, false);
    UIElement::add_handler(element, POINTER_RELEASED, on_released, label(tag), None, false);
    UIElement::add_handler(element, POINTER_CAPTURE_LOST, on_capture_lost, label(tag), None, false);
}

fn set_background(element: &DependencyObject) {
    element
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(SolidColorBrush::create()),
        )
        .expect("background");
}

/// Root Grid 200x200 with two star columns: col1 at x 0..100, col2 at x 100..200.
fn two_columns() -> (
    support::TestRoot,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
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
    let col1 = Border::create();
    set_background(&col1);
    let col2 = Border::create();
    set_background(&col2);
    col2.set_value(PropertyIndex(PROP_GRID_COLUMN), Value::I32(1))
        .expect("column 1");
    support::append_child(&grid, &col1);
    support::append_child(&grid, &col2);
    root.set_content(&grid);
    root.layout().expect("layout");
    (root, col1, col2)
}

fn mouse_move(x: f64, y: f64) -> InputEvent<'static> {
    support::pointer_event(InputKind::PointerMove, 1, PointerDeviceKind::Mouse, x, y, TS)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE)
}

fn mouse_down(x: f64, y: f64) -> InputEvent<'static> {
    support::pointer_event(InputKind::PointerDown, 1, PointerDeviceKind::Mouse, x, y, TS)
        .with_flags(
            UNO_INPUT_FLAG_IN_CONTACT
                | UNO_INPUT_FLAG_IN_RANGE
                | UNO_INPUT_FLAG_PRIMARY
                | UNO_INPUT_FLAG_LEFT_BUTTON,
        )
}

fn mouse_up(x: f64, y: f64) -> InputEvent<'static> {
    support::pointer_event(InputKind::PointerUp, 1, PointerDeviceKind::Mouse, x, y, TS)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY)
}

fn send(root: &support::TestRoot, event: &InputEvent<'_>) -> InputResult {
    window_input(&root.content_root(), event).expect("valid input event")
}

// ---- Task 1 tracer ----

#[test]
fn tracer_captured_pointer_routes_to_owner_and_releases_with_capture_lost() {
    let (root, col1, col2) = two_columns();
    attach_all(&col1, 1);
    attach_all(&col2, 2);
    UIElement::add_handler(&col1, POINTER_PRESSED, capture_on_pressed, label(1), None, false);
    CAPTURE_TARGET.with(|slot| *slot.borrow_mut() = Some(col1.clone()));
    CAPTURE_RESULT.with(|slot| slot.set(None));

    send(&root, &mouse_move(50.0, 100.0));
    let _ = take_log();

    send(&root, &mouse_down(50.0, 100.0));
    assert_eq!(
        CAPTURE_RESULT.with(Cell::get),
        Some(true),
        "capture_pointer succeeds for a pressed pointer in its Pressed handler"
    );
    let _ = take_log();

    // Move over sibling B while A holds the capture: A receives PointerMoved, B nothing.
    send(&root, &mouse_move(150.0, 100.0));
    let entries = take_log();
    assert!(
        entries.iter().any(|e| e.event == "Moved" && e.label == 1),
        "the capture owner receives PointerMoved"
    );
    assert!(
        entries.iter().all(|e| e.label != 2),
        "the sibling under the pointer receives nothing while captured"
    );

    // Release over B: A receives PointerReleased then PointerCaptureLost.
    let _ = take_log();
    send(&root, &mouse_up(150.0, 100.0));
    let entries = take_log();
    let owner_events: Vec<(&'static str, usize)> = entries
        .iter()
        .filter(|e| e.label == 1)
        .map(|e| (e.event, e.label))
        .collect();
    assert_eq!(
        owner_events,
        vec![("Released", 1), ("CaptureLost", 1)],
        "the owner receives PointerReleased then PointerCaptureLost once"
    );
    let lost_count = entries.iter().filter(|e| e.event == "CaptureLost").count();
    assert_eq!(lost_count, 1, "PointerCaptureLost is raised exactly once");

    // A later move over B reaches B.
    let _ = take_log();
    send(&root, &mouse_move(160.0, 100.0));
    let entries = take_log();
    assert!(
        entries.iter().any(|e| e.event == "Moved" && e.label == 2),
        "after release the pointer reaches the element under it"
    );
    assert!(
        entries.iter().all(|e| e.label != 1),
        "the former owner receives no further events"
    );
}

#[test]
fn capture_pointer_returns_false_when_pointer_not_pressed() {
    let (root, col1, _col2) = two_columns();
    let pointer = Pointer {
        pointer_id: 1,
        device_type: PointerDeviceType::Mouse,
        is_in_contact: true,
        is_in_range: true,
    };
    // Pointer 1 was never pressed (no state at all).
    assert!(!UIElement::capture_pointer(&col1, &pointer));

    // Hover only: the pointer has state but is not pressed.
    send(&root, &mouse_move(50.0, 100.0));
    assert!(!UIElement::capture_pointer(&col1, &pointer));
    assert!(UIElement::pointer_captures(&col1).is_empty());
}
