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
    Border, ColumnDefinition, ColumnDefinitionCollection, ContentControl, EventIndex, Grid,
    InputCursor, InputResult, InputSystemCursor, InputSystemCursorShape, Panel, Pointer,
    PointerDeviceType, PointerRoutedEventArgs, RoutedEventArgs, UIElement, UIElementCollection,
    resolve_cursor, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_POINTERCANCELED, EVENT_UIELEMENT_POINTERCAPTURELOST,
    EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERMOVED,
    EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED, PROP_BORDER_BACKGROUND,
    PROP_COLUMNDEFINITION_WIDTH, PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_GRID_COLUMN,
    PROP_UIELEMENT_PROTECTEDCURSOR,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{GridLength, GridUnitType, RectF, SizeF, Thickness};

const POINTER_ENTERED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERENTERED);
const POINTER_EXITED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTEREXITED);
const POINTER_MOVED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERMOVED);
const POINTER_PRESSED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERPRESSED);
const POINTER_RELEASED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERRELEASED);
const POINTER_CAPTURE_LOST: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERCAPTURELOST);
const POINTER_CANCELED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERCANCELED);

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

extern "C" fn on_canceled(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("Canceled", ctx, args);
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
    UIElement::add_handler(element, POINTER_CANCELED, on_canceled, label(tag), None, false);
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
fn fixed_border(x: f64, y: f64, width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    set_background(&border);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_thickness(
        &border,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left: x,
            top: y,
            right: 0.0,
            bottom: 0.0,
        },
    );
    border
}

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

fn touch_event(kind: InputKind, id: u32, x: f64, y: f64, contact: bool) -> InputEvent<'static> {
    // Only the first finger is the primary pointer.
    let primary = if id != 11 { UNO_INPUT_FLAG_PRIMARY } else { 0 };
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | primary;
    if contact {
        flags |= UNO_INPUT_FLAG_IN_CONTACT;
    }
    support::pointer_event(kind, id, PointerDeviceKind::Touch, x, y, TS).with_flags(flags)
}

fn send(root: &support::TestRoot, event: &InputEvent<'_>) -> InputResult {
    window_input(&root.content_root(), event).expect("valid input event")
}

// ---- Task 2: capture edge cases ----

#[derive(Clone, Debug, PartialEq)]
enum ServiceCall {
    Cursor(u64, u32),
    Capture(u64, u32, bool),
}

thread_local! {
    static CALLS: RefCell<Vec<ServiceCall>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn rec_cursor(_ctx: *mut c_void, window: u64, shape: u32) {
    CALLS.with(|calls| calls.borrow_mut().push(ServiceCall::Cursor(window, shape)));
}

extern "C" fn rec_capture(_ctx: *mut c_void, window: u64, pointer_id: u32, capture: u32) {
    CALLS.with(|calls| {
        calls
            .borrow_mut()
            .push(ServiceCall::Capture(window, pointer_id, capture != 0))
    });
}

extern "C" fn rec_noop(_ctx: *mut c_void, _window: u64) {}

extern "C" fn rec_hover(_ctx: *mut c_void) -> u32 {
    0
}

fn install_recording() {
    CALLS.with(|calls| calls.borrow_mut().clear());
    uno_host::services::install(uno_host::services::HostServices {
        size: uno_host::services::HOST_SERVICES_V1_SIZE,
        abi_version: uno_host::services::HOST_SERVICES_ABI_VERSION,
        ctx: std::ptr::null_mut(),
        request_frame: Some(rec_noop),
        set_cursor: Some(rec_cursor),
        set_pointer_capture: Some(rec_capture),
        set_ime_state: None,
        get_hover_time_ms: Some(rec_hover),
        ..uno_host::services::HostServices::EMPTY
    })
    .expect("install recording HostServices");
}

fn take_calls() -> Vec<ServiceCall> {
    CALLS.with(|calls| std::mem::take(&mut *calls.borrow_mut()))
}

fn capture_calls(calls: &[ServiceCall]) -> Vec<(u32, bool)> {
    calls
        .iter()
        .filter_map(|call| match call {
            ServiceCall::Capture(_, id, capture) => Some((*id, *capture)),
            _ => None,
        })
        .collect()
}

fn cursor_calls(calls: &[ServiceCall]) -> Vec<(u64, u32)> {
    calls
        .iter()
        .filter_map(|call| match call {
            ServiceCall::Cursor(window, shape) => Some((*window, *shape)),
            _ => None,
        })
        .collect()
}

fn set_protected_cursor(element: &DependencyObject, shape: InputSystemCursorShape) {
    element
        .set_value(
            PropertyIndex(PROP_UIELEMENT_PROTECTEDCURSOR),
            Value::Object(InputSystemCursor::create(shape)),
        )
        .expect("ProtectedCursor");
}

fn mouse_pointer() -> Pointer {
    Pointer {
        pointer_id: 1,
        device_type: PointerDeviceType::Mouse,
        is_in_contact: true,
        is_in_range: true,
    }
}

fn press_and_capture(root: &support::TestRoot, element: &Strong<DependencyObject>, x: f64, y: f64) {
    UIElement::add_handler(element, POINTER_PRESSED, capture_on_pressed, label(1), None, false);
    CAPTURE_TARGET.with(|slot| *slot.borrow_mut() = Some(element.clone()));
    CAPTURE_RESULT.with(|slot| slot.set(None));
    send(root, &mouse_down(x, y));
    assert_eq!(
        CAPTURE_RESULT.with(Cell::get),
        Some(true),
        "capture in the Pressed handler succeeds"
    );
}

#[test]
fn second_element_cannot_hijack_capture() {
    install_recording();
    let (root, col1, col2) = two_columns();
    root.content_root().set_host_window(7);
    attach_all(&col1, 1);
    attach_all(&col2, 2);
    press_and_capture(&root, &col1, 50.0, 100.0);
    let _ = take_calls();
    let _ = take_log();

    let pointer = mouse_pointer();
    assert!(
        !UIElement::capture_pointer(&col2, &pointer),
        "an element cannot steal a pointer another element captured"
    );
    assert_eq!(UIElement::pointer_captures(&col1), vec![pointer]);
    assert!(UIElement::pointer_captures(&col2).is_empty());

    send(&root, &mouse_move(150.0, 100.0));
    let entries = take_log();
    assert!(
        entries.iter().any(|e| e.event == "Moved" && e.label == 1),
        "the owner keeps receiving the captured pointer"
    );
    assert!(
        entries.iter().all(|e| e.label != 2),
        "the would-be hijacker receives nothing"
    );
    assert!(
        take_calls().is_empty(),
        "a refused hijack makes no host capture call"
    );
    uno_host::services::uninstall();
}

#[test]
fn capture_released_when_owner_removed_from_tree() {
    install_recording();
    let (root, col1, col2) = two_columns();
    root.content_root().set_host_window(7);
    attach_all(&col1, 1);
    attach_all(&col2, 2);
    press_and_capture(&root, &col1, 50.0, 100.0);
    assert_eq!(capture_calls(&take_calls()), vec![(1, true)]);
    let _ = take_log();

    let grid = col1.parent().expect("col1 has a parent");
    let children = Panel::children(&grid).expect("grid children");
    assert!(UIElementCollection::remove(&children, &Value::Object(col1.clone())));

    assert_eq!(
        capture_calls(&take_calls()),
        vec![(1, false)],
        "removing the owner clears the host capture"
    );
    let entries = take_log();
    assert!(
        entries.iter().all(|e| e.event != "CaptureLost"),
        "PointerCaptureLost is not raised on a dead element"
    );

    send(&root, &mouse_move(150.0, 100.0));
    let entries = take_log();
    assert!(
        entries.iter().all(|e| e.label != 1),
        "the removed owner receives no further events"
    );
    assert!(
        entries.iter().any(|e| e.event == "Moved" && e.label == 2),
        "the pointer reaches the element under it"
    );
    uno_host::services::uninstall();
}

#[test]
fn capture_released_when_owner_collapsed_or_disabled() {
    install_recording();
    let (root, col1, _col2) = two_columns();
    root.content_root().set_host_window(7);
    attach_all(&col1, 1);
    press_and_capture(&root, &col1, 50.0, 100.0);
    let _ = take_calls();
    let _ = take_log();

    support::set_visibility(&col1, false);
    assert_eq!(
        capture_calls(&take_calls()),
        vec![(1, false)],
        "collapsing the owner clears the host capture"
    );
    assert!(UIElement::pointer_captures(&col1).is_empty(), "collapse releases the capture");
    assert_eq!(
        take_log().iter().filter(|e| e.event == "CaptureLost").count(),
        1,
        "PointerCaptureLost is raised once on collapse"
    );
    send(&root, &mouse_up(50.0, 100.0));
    let _ = take_log();
    support::set_visibility(&col1, true);

    // Disabled Control: the capture is held by the Control itself; press bubbles from its child.
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    root.content_root().set_host_window(7);
    let grid = Grid::create();
    let control = ContentControl::create();
    support::set_f64(&control, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&control, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    let child = fixed_border(0.0, 0.0, 200.0, 200.0);
    ContentControl::set_content(&control, Value::Object(child.clone())).expect("content");
    support::append_child(&grid, &control);
    root.set_content(&grid);
    root.layout().expect("layout");
    UIElement::measure(
        &child,
        SizeF {
            width: 200.0,
            height: 200.0,
        },
    );
    UIElement::arrange(
        &child,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 200.0,
        },
    );
    UIElement::arrange(
        &control,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 200.0,
        },
    );
    attach_all(&control, 1);
    press_and_capture(&root, &control, 100.0, 100.0);
    let _ = take_calls();
    let _ = take_log();

    control
        .set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false))
        .expect("IsEnabled");
    assert_eq!(
        capture_calls(&take_calls()),
        vec![(1, false)],
        "disabling the Control owner clears the host capture"
    );
    assert!(UIElement::pointer_captures(&control).is_empty(), "disable releases the capture");
    assert_eq!(
        take_log().iter().filter(|e| e.event == "CaptureLost").count(),
        1,
        "PointerCaptureLost is raised once on disable"
    );
    uno_host::services::uninstall();
}

#[test]
fn host_capture_lost_event_releases_capture_and_raises_once() {
    install_recording();
    let (root, col1, _col2) = two_columns();
    root.content_root().set_host_window(7);
    attach_all(&col1, 1);
    press_and_capture(&root, &col1, 50.0, 100.0);
    let _ = take_calls();
    let _ = take_log();

    let lost = support::pointer_event(
        InputKind::PointerCaptureLost,
        1,
        PointerDeviceKind::Mouse,
        50.0,
        100.0,
        TS,
    )
    .with_flags(UNO_INPUT_FLAG_IN_RANGE);
    send(&root, &lost);
    assert_eq!(capture_calls(&take_calls()), vec![(1, false)]);
    assert!(UIElement::pointer_captures(&col1).is_empty());
    assert_eq!(
        take_log().iter().filter(|e| e.event == "CaptureLost" && e.label == 1).count(),
        1,
        "the host capture-lost releases the capture and raises PointerCaptureLost once"
    );

    send(&root, &lost);
    assert!(take_calls().is_empty(), "a second host capture-lost is a no-op");
    assert_eq!(
        take_log().iter().filter(|e| e.event == "CaptureLost").count(),
        0,
        "no second PointerCaptureLost is raised"
    );
    uno_host::services::uninstall();
}

#[test]
fn pointer_cancel_releases_capture_and_raises_capture_lost_once() {
    install_recording();
    let (root, col1, _col2) = two_columns();
    root.content_root().set_host_window(7);
    attach_all(&col1, 1);
    press_and_capture(&root, &col1, 50.0, 100.0);
    let _ = take_calls();
    let _ = take_log();

    let cancel = support::pointer_event(
        InputKind::PointerCancel,
        1,
        PointerDeviceKind::Mouse,
        50.0,
        100.0,
        TS,
    )
    .with_flags(UNO_INPUT_FLAG_IN_RANGE);
    send(&root, &cancel);
    assert_eq!(capture_calls(&take_calls()), vec![(1, false)]);
    assert!(UIElement::pointer_captures(&col1).is_empty());
    let entries = take_log();
    assert!(
        entries.iter().any(|e| e.event == "Canceled" && e.label == 1),
        "PointerCanceled is raised on the capture owner"
    );
    assert_eq!(
        entries.iter().filter(|e| e.event == "CaptureLost").count(),
        1,
        "PointerCaptureLost is raised once on cancel"
    );
    uno_host::services::uninstall();
}

#[test]
fn two_pointers_captured_by_one_element_listed_and_released() {
    install_recording();
    let (root, col1, _col2) = two_columns();
    root.content_root().set_host_window(7);
    attach_all(&col1, 1);
    send(&root, &touch_event(InputKind::PointerDown, 10, 50.0, 100.0, true));
    send(&root, &touch_event(InputKind::PointerDown, 11, 60.0, 100.0, true));

    let p10 = Pointer {
        pointer_id: 10,
        device_type: PointerDeviceType::Touch,
        is_in_contact: true,
        is_in_range: true,
    };
    let p11 = Pointer {
        pointer_id: 11,
        device_type: PointerDeviceType::Touch,
        is_in_contact: true,
        is_in_range: true,
    };
    assert!(UIElement::capture_pointer(&col1, &p10));
    assert!(UIElement::capture_pointer(&col1, &p11));
    let captures = UIElement::pointer_captures(&col1);
    assert_eq!(captures.len(), 2, "pointer_captures lists both captured pointers");
    assert!(captures.contains(&p10) && captures.contains(&p11));
    assert_eq!(capture_calls(&take_calls()), vec![(10, true), (11, true)]);
    let _ = take_log();

    UIElement::release_pointer_captures(&col1);
    assert!(UIElement::pointer_captures(&col1).is_empty(), "release_pointer_captures releases both");
    assert_eq!(
        capture_calls(&take_calls()),
        vec![(10, false), (11, false)],
        "the host is cleared for both pointers"
    );
    assert_eq!(
        take_log().iter().filter(|e| e.event == "CaptureLost").count(),
        2,
        "PointerCaptureLost is raised once per released pointer"
    );
    uno_host::services::uninstall();
}

#[test]
fn capture_and_release_twice_are_idempotent_and_host_calls_stay_paired() {
    install_recording();
    let (root, col1, _col2) = two_columns();
    root.content_root().set_host_window(7);
    attach_all(&col1, 1);
    press_and_capture(&root, &col1, 50.0, 100.0);
    assert_eq!(capture_calls(&take_calls()), vec![(1, true)]);
    let _ = take_log();

    let pointer = mouse_pointer();
    assert!(UIElement::capture_pointer(&col1, &pointer), "re-capturing returns true");
    assert!(take_calls().is_empty(), "re-capturing makes no second host call");
    assert_eq!(UIElement::pointer_captures(&col1), vec![pointer]);

    UIElement::release_pointer_capture(&col1, &pointer);
    assert_eq!(capture_calls(&take_calls()), vec![(1, false)]);
    assert_eq!(
        take_log().iter().filter(|e| e.event == "CaptureLost").count(),
        1,
        "PointerCaptureLost raised once on the first release"
    );

    UIElement::release_pointer_capture(&col1, &pointer);
    assert!(take_calls().is_empty(), "a second release is a no-op");
    assert_eq!(
        take_log().iter().filter(|e| e.event == "CaptureLost").count(),
        0,
        "no second PointerCaptureLost on a repeated release"
    );
    uno_host::services::uninstall();
}

#[test]
fn capture_and_cursor_logic_run_without_host_services() {
    uno_host::services::uninstall();
    let (root, col1, col2) = two_columns();
    set_protected_cursor(&col1, InputSystemCursorShape::Hand);
    attach_all(&col1, 1);
    attach_all(&col2, 2);
    press_and_capture(&root, &col1, 50.0, 100.0);
    send(&root, &mouse_move(150.0, 100.0));
    send(&root, &mouse_up(150.0, 100.0));
    assert!(UIElement::pointer_captures(&col1).is_empty());
    let _ = take_log();
}

// ---- Task 2: cursor resolution through ProtectedCursor ----

#[test]
fn cursor_resolves_protected_cursor_up_ancestor_chain_without_redundant_calls() {
    install_recording();
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    root.content_root().set_host_window(7);
    let grid = Grid::create();
    let parent = fixed_border(0.0, 0.0, 100.0, 100.0);
    let child = fixed_border(20.0, 20.0, 60.0, 60.0);
    Border::set_child(&parent, Some(&child)).expect("child Border");
    let sibling = fixed_border(100.0, 0.0, 100.0, 100.0);
    support::append_child(&grid, &parent);
    support::append_child(&grid, &sibling);
    root.set_content(&grid);
    root.layout().expect("layout");
    set_protected_cursor(&parent, InputSystemCursorShape::Hand);

    // The cursor object reports its shape and the resolution walks to the ancestor.
    let cursor = InputSystemCursor::create(InputSystemCursorShape::Hand);
    assert_eq!(InputSystemCursor::cursor_shape(&cursor), InputSystemCursorShape::Hand.as_u32());
    assert_eq!(InputSystemCursor::cursor_shape(&cursor), 3);
    assert!(InputCursor::is_cursor(&cursor));
    assert_eq!(resolve_cursor(&child), InputSystemCursorShape::Hand.as_u32());
    assert_eq!(resolve_cursor(&sibling), InputSystemCursorShape::Arrow.as_u32());

    // Moving over the child resolves the parent's Hand and sends it once.
    send(&root, &mouse_move(50.0, 50.0));
    assert_eq!(cursor_calls(&take_calls()), vec![(7, 3)], "set_cursor called with Hand");

    // Moving within the same element (same resolved shape) makes no further call.
    send(&root, &mouse_move(55.0, 55.0));
    assert!(cursor_calls(&take_calls()).is_empty(), "no set_cursor call for a move within one element");

    // Moving to an element with no cursor in its chain sends Arrow.
    send(&root, &mouse_move(150.0, 50.0));
    assert_eq!(
        cursor_calls(&take_calls()),
        vec![(7, 0)],
        "set_cursor called with Arrow when the chain has no cursor"
    );
    uno_host::services::uninstall();
}

#[test]
fn cursor_stays_owner_shape_while_pointer_captured_outside() {
    install_recording();
    let (root, col1, col2) = two_columns();
    root.content_root().set_host_window(7);
    set_protected_cursor(&col1, InputSystemCursorShape::IBeam);
    attach_all(&col1, 1);
    attach_all(&col2, 2);

    // Hover the plain sibling first: Arrow.
    send(&root, &mouse_move(150.0, 100.0));
    assert_eq!(cursor_calls(&take_calls()), vec![(7, 0)]);

    // Press on col1 and capture: IBeam.
    press_and_capture(&root, &col1, 50.0, 100.0);
    assert_eq!(cursor_calls(&take_calls()), vec![(7, 5)]);

    // Move outside the owner while captured: the cursor stays the owner's (no Arrow call).
    send(&root, &mouse_move(150.0, 100.0));
    assert!(
        cursor_calls(&take_calls()).is_empty(),
        "the cursor stays the capture owner's shape while captured outside it"
    );

    // Release over the sibling: the capture ends and the cursor follows the hit element again.
    send(&root, &mouse_up(150.0, 100.0));
    assert_eq!(
        cursor_calls(&take_calls()),
        vec![(7, 0)],
        "after release the cursor follows the element under the pointer"
    );
    uno_host::services::uninstall();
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
