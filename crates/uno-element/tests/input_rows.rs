//! Ported upstream input rows (TREE-04, D-17): code-built trees driven through `window_input`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Core/Given_InputManager.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FlowDirection.cs
//! Implements: Microsoft.UI.Xaml.UIElement
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Core/Given_InputManager.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FlowDirection.cs
//!
//! The XAML-built upstream trees (Buttons inside a ScrollViewer for the cursor rows, Rectangles
//! for the RTL hit-testing row) are translated to code-built Borders and Grids (D-17); the
//! injected mouse/finger events go through the same `window_input` entry the hosts use (D-02).

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    Border, ColumnDefinition, ColumnDefinitionCollection, EventIndex, Grid, InputResult,
    InputSystemCursor, InputSystemCursorShape, PointerRoutedEventArgs, RowDefinition,
    RowDefinitionCollection, RoutedEventArgs, UIElement, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERPRESSED,
    PROP_BORDER_BACKGROUND, PROP_COLUMNDEFINITION_WIDTH, PROP_FRAMEWORKELEMENT_FLOWDIRECTION,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_GRID_COLUMN, PROP_GRID_ROW, PROP_ROWDEFINITION_HEIGHT,
    PROP_UIELEMENT_PROTECTEDCURSOR,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{GridLength, GridUnitType, SizeF, Thickness};

const POINTER_ENTERED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERENTERED);
const POINTER_EXITED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTEREXITED);
const POINTER_PRESSED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERPRESSED);

const TS: u64 = 1_000_000;

fn label(n: usize) -> *mut c_void {
    n as *mut c_void
}

fn set_background(element: &DependencyObject) {
    element
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(SolidColorBrush::create()),
        )
        .expect("background");
}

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

fn mouse_move(x: f64, y: f64) -> InputEvent<'static> {
    support::pointer_event(InputKind::PointerMove, 1, PointerDeviceKind::Mouse, x, y, TS)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE)
}

fn mouse_down(x: f64, y: f64) -> InputEvent<'static> {
    support::pointer_event(InputKind::PointerDown, 1, PointerDeviceKind::Mouse, x, y, TS).with_flags(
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

// ---- recording HostServices ----

#[derive(Clone, Debug, PartialEq)]
enum ServiceCall {
    Cursor(u64, u32),
    Capture(u64, u32, bool),
}

thread_local! {
    static CALLS: RefCell<Vec<ServiceCall>> = const { RefCell::new(Vec::new()) };
    static CAPTURE_TARGET: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static ENTERED: RefCell<[usize; 4]> = const { RefCell::new([0; 4]) };
    static EXITED: RefCell<[usize; 4]> = const { RefCell::new([0; 4]) };
    static PRESSED: RefCell<[usize; 4]> = const { RefCell::new([0; 4]) };
    static LAST_CURSOR: Cell<Option<u32>> = const { Cell::new(None) };
}

extern "C" fn rec_cursor(_ctx: *mut c_void, window: u64, shape: u32) {
    LAST_CURSOR.with(|last| last.set(Some(shape)));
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
    LAST_CURSOR.with(|last| last.set(None));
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

fn cursor_calls(calls: &[ServiceCall]) -> Vec<(u64, u32)> {
    calls
        .iter()
        .filter_map(|call| match call {
            ServiceCall::Cursor(window, shape) => Some((*window, *shape)),
            _ => None,
        })
        .collect()
}

fn last_cursor_shape() -> Option<u32> {
    LAST_CURSOR.with(Cell::get)
}

fn set_protected_cursor(element: &DependencyObject, shape: InputSystemCursorShape) {
    element
        .set_value(
            PropertyIndex(PROP_UIELEMENT_PROTECTEDCURSOR),
            Value::Object(InputSystemCursor::create(shape)),
        )
        .expect("ProtectedCursor");
}

fn two_columns() -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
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

// ---- Given_FlowDirection.cs ----

fn two_by_two_grid(width: f64, height: f64, right_to_left: bool) -> Strong<DependencyObject> {
    let grid = Grid::create();
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    grid.set_value(
        PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION),
        Value::Enum(if right_to_left { 1 } else { 0 }),
    )
    .expect("FlowDirection");
    let rows = Grid::row_definitions(&grid);
    for _ in 0..2 {
        let row = RowDefinition::create();
        row.set_value(
            PropertyIndex(PROP_ROWDEFINITION_HEIGHT),
            Value::Struct(StructValue::GridLength(GridLength {
                value: 1.0,
                unit: GridUnitType::Star,
            })),
        )
        .expect("RowDefinition.Height");
        RowDefinitionCollection::append(&rows, Value::Object(row)).expect("row");
    }
    let columns = Grid::column_definitions(&grid);
    for _ in 0..2 {
        let column = ColumnDefinition::create();
        column
            .set_value(
                PropertyIndex(PROP_COLUMNDEFINITION_WIDTH),
                Value::Struct(StructValue::GridLength(GridLength {
                    value: 1.0,
                    unit: GridUnitType::Star,
                })),
            )
            .expect("ColumnDefinition.Width");
        ColumnDefinitionCollection::append(&columns, Value::Object(column)).expect("column");
    }
    grid
}

extern "C" fn on_pressed(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let tag = ctx as usize;
    PRESSED.with(|counts| counts.borrow_mut()[tag] += 1);
}

fn pressed_counts() -> [usize; 4] {
    PRESSED.with(|counts| *counts.borrow())
}

/// Given_FlowDirection.cs `When_RTL_HitTesting`: pressing each quadrant of a mirrored 2x2 Grid
/// reaches the mirrored child (red top-right, green top-left, blue bottom-right, yellow
/// bottom-left). Rectangles are translated to Borders (D-17).
#[test]
fn when_rtl_hit_testing() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let root_grid = Grid::create();
    let grid = two_by_two_grid(200.0, 200.0, true);
    support::append_child(&root_grid, &grid);

    let make = |row: i32, column: i32| {
        let border = fixed_border(0.0, 0.0, 100.0, 100.0);
        border
            .set_value(PropertyIndex(PROP_GRID_ROW), Value::I32(row))
            .expect("Grid.Row");
        border
            .set_value(PropertyIndex(PROP_GRID_COLUMN), Value::I32(column))
            .expect("Grid.Column");
        border
    };
    let red = make(0, 0);
    let green = make(0, 1);
    let blue = make(1, 0);
    let yellow = make(1, 1);
    for (tag, element) in [&red, &green, &blue, &yellow].into_iter().enumerate() {
        support::append_child(&grid, element);
        UIElement::add_handler(element, POINTER_PRESSED, on_pressed, label(tag), None, false);
    }
    root.set_content(&root_grid);
    root.layout().expect("layout");
    PRESSED.with(|counts| *counts.borrow_mut() = [0; 4]);

    // Labels: 0 red, 1 green, 2 blue, 3 yellow. Points are relative to root_grid.
    let targets = [
        ((50.0, 50.0), 1usize),
        ((150.0, 50.0), 0),
        ((50.0, 150.0), 3),
        ((150.0, 150.0), 2),
    ];
    let mut expected = [0usize; 4];
    for ((x, y), target) in targets {
        send(&root, &mouse_move(x, y));
        send(&root, &mouse_down(x, y));
        send(&root, &mouse_up(x, y));
        expected[target] += 1;
        assert_eq!(
            pressed_counts(),
            expected,
            "press at ({x}, {y}) must reach the mirrored quadrant"
        );
    }
}

// ---- Given_InputManager.cs ----

extern "C" fn on_entered(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let tag = ctx as usize;
    ENTERED.with(|counts| counts.borrow_mut()[tag] += 1);
}

extern "C" fn on_exited(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let tag = ctx as usize;
    EXITED.with(|counts| counts.borrow_mut()[tag] += 1);
}

extern "C" fn capture_on_pressed(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let _ = ctx;
    let pointer = args
        .payload::<PointerRoutedEventArgs>()
        .expect("PointerRoutedEventArgs payload")
        .pointer();
    if let Some(target) = CAPTURE_TARGET.with(|slot| slot.borrow().clone()) {
        let _ = UIElement::capture_pointer(&target, &pointer);
    }
}

fn reset_counts() {
    ENTERED.with(|counts| *counts.borrow_mut() = [0; 4]);
    EXITED.with(|counts| *counts.borrow_mut() = [0; 4]);
}

fn entered() -> [usize; 4] {
    ENTERED.with(|counts| *counts.borrow())
}

fn exited() -> [usize; 4] {
    EXITED.with(|counts| *counts.borrow())
}

/// Given_InputManager.cs
/// `When_LeaveElementWithCapture_Then_PointerEnterLeaveOnlyOnCapturedElement_And_EnterRaisedOnCaptureLost`:
/// the middle Border captures on press; enter/exit are raised only on the captured element while
/// captured, and the sibling under the mouse receives PointerEntered when the capture is
/// released. Labels: 0 parent, 1 sut, 2 child, 3 sibling.
#[test]
fn when_leave_element_with_capture_then_pointer_enter_leave_only_on_captured_element_and_enter_raised_on_capture_lost() {
    let root = support::TestRoot::new(
        SizeF {
            width: 128.0,
            height: 128.0,
        },
        1.0,
    );
    let grid = Grid::create();
    let parent = fixed_border(0.0, 46.0, 36.0, 36.0);
    let sut = fixed_border(2.0, 2.0, 32.0, 32.0);
    let child = fixed_border(2.0, 2.0, 28.0, 28.0);
    Border::set_child(&sut, Some(&child)).expect("sut child");
    Border::set_child(&parent, Some(&sut)).expect("parent child");
    let sibling = fixed_border(92.0, 46.0, 36.0, 36.0);
    support::append_child(&grid, &parent);
    support::append_child(&grid, &sibling);
    root.set_content(&grid);
    root.layout().expect("layout");

    for (tag, element) in [&parent, &sut, &child, &sibling].into_iter().enumerate() {
        UIElement::add_handler(element, POINTER_ENTERED, on_entered, label(tag), None, false);
        UIElement::add_handler(element, POINTER_EXITED, on_exited, label(tag), None, false);
    }
    UIElement::add_handler(&sut, POINTER_PRESSED, capture_on_pressed, label(1), None, false);
    CAPTURE_TARGET.with(|slot| *slot.borrow_mut() = Some(sut.clone()));
    reset_counts();

    // Centers: sut/child at (18, 64), sibling at (110, 64).
    send(&root, &mouse_down(18.0, 64.0));
    send(&root, &mouse_move(110.0, 64.0));
    assert_eq!(entered(), [1, 1, 1, 0], "parent, sut and child entered once; sibling not");
    assert_eq!(exited(), [0, 1, 0, 0], "only the captured element is exited");

    send(&root, &mouse_move(18.0, 64.0));
    send(&root, &mouse_move(110.0, 64.0));
    assert_eq!(entered(), [1, 2, 1, 0], "moving back over the capture raises Entered on sut");
    assert_eq!(exited(), [0, 2, 0, 0], "leaving the capture bounds again exits sut");

    send(&root, &mouse_up(110.0, 64.0));
    assert_eq!(
        entered(),
        [1, 2, 1, 1],
        "releasing the capture raises Entered on the element under the mouse"
    );
    assert_eq!(exited(), [0, 2, 0, 0], "no other element is exited on release");
    uno_host::services::uninstall();
}

/// Given_InputManager.cs `When_ProtectedCursor_Basic`: the cursor follows the
/// `ProtectedCursor` of the element under the pointer and falls back to Arrow. Buttons inside a
/// ScrollViewer are translated to two Borders (D-17).
#[test]
fn when_protected_cursor_basic() {
    install_recording();
    let (root, first, second) = two_columns();
    root.content_root().set_host_window(7);
    set_protected_cursor(&first, InputSystemCursorShape::IBeam);

    send(&root, &mouse_move(50.0, 100.0));
    assert_eq!(
        cursor_calls(&take_calls()),
        vec![(7, InputSystemCursorShape::IBeam.as_u32())],
        "moving over the element with IBeam sets the IBeam cursor"
    );

    send(&root, &mouse_move(150.0, 100.0));
    assert_eq!(
        cursor_calls(&take_calls()),
        vec![(7, InputSystemCursorShape::Arrow.as_u32())],
        "moving to an element without a cursor sets Arrow"
    );
    let _ = second;
    uno_host::services::uninstall();
}

/// Given_InputManager.cs `When_ProtectedCursor_PointerCaptured`: while the pointer is captured
/// the cursor stays the capture owner's shape; after release it follows the element under the
/// pointer again.
#[test]
fn when_protected_cursor_pointer_captured() {
    install_recording();
    let (root, first, _second) = two_columns();
    root.content_root().set_host_window(7);
    set_protected_cursor(&first, InputSystemCursorShape::IBeam);
    UIElement::add_handler(&first, POINTER_PRESSED, capture_on_pressed, label(1), None, false);
    CAPTURE_TARGET.with(|slot| *slot.borrow_mut() = Some(first.clone()));

    send(&root, &mouse_move(50.0, 100.0));
    assert_eq!(last_cursor_shape(), Some(InputSystemCursorShape::IBeam.as_u32()));
    let _ = take_calls();

    send(&root, &mouse_down(50.0, 100.0));
    send(&root, &mouse_move(150.0, 100.0));
    assert_eq_no_cursor_change();

    send(&root, &mouse_up(150.0, 100.0));
    assert_eq!(
        cursor_calls(&take_calls()),
        vec![(7, InputSystemCursorShape::Arrow.as_u32())],
        "after release the cursor follows the element under the pointer"
    );
    uno_host::services::uninstall();
}

fn assert_eq_no_cursor_change() {
    let calls = take_calls();
    assert!(
        cursor_calls(&calls).is_empty(),
        "the captured pointer keeps the owner's cursor shape (no set_cursor call): {calls:?}"
    );
    assert_eq!(
        last_cursor_shape(),
        Some(InputSystemCursorShape::IBeam.as_u32()),
        "the cursor stays the capture owner's IBeam"
    );
}

/// Given_InputManager.cs `When_ProtectedCursor_Disposed`: disposing (closing) the IBeam cursor
/// changes nothing until the pointer moves (as on WinUI); the next move sets the null cursor.
/// The Buttons in a ScrollViewer are translated to two Borders (D-17).
#[test]
fn when_protected_cursor_disposed() {
    install_recording();
    let (root, first, _second) = two_columns();
    root.content_root().set_host_window(7);
    let cursor = InputSystemCursor::create(InputSystemCursorShape::IBeam);
    first
        .set_value(PropertyIndex(PROP_UIELEMENT_PROTECTEDCURSOR), Value::Object(cursor.clone()))
        .expect("ProtectedCursor");

    send(&root, &mouse_move(50.0, 100.0));
    assert_eq!(last_cursor_shape(), Some(InputSystemCursorShape::IBeam.as_u32()));

    InputSystemCursor::close(&cursor);
    let _ = take_calls();
    assert_eq!(
        last_cursor_shape(),
        Some(InputSystemCursorShape::IBeam.as_u32()),
        "closing the cursor does not update the host by itself"
    );

    send(&root, &mouse_move(51.0, 100.0));
    assert_eq!(
        cursor_calls(&take_calls()),
        vec![(7, uno_element::input_cursor::NO_CURSOR)],
        "the next pointer move sets the null cursor"
    );
    uno_host::services::uninstall();
}

/// Given_InputManager.cs `When_ProtectedCursor_Set_Reset`: clearing `ProtectedCursor` and
/// nudging the pointer resets the cursor to Arrow.
#[test]
fn when_protected_cursor_set_reset() {
    install_recording();
    let (root, first, _second) = two_columns();
    root.content_root().set_host_window(7);
    set_protected_cursor(&first, InputSystemCursorShape::IBeam);

    send(&root, &mouse_move(50.0, 100.0));
    assert_eq!(last_cursor_shape(), Some(InputSystemCursorShape::IBeam.as_u32()));

    first
        .set_value(PropertyIndex(PROP_UIELEMENT_PROTECTEDCURSOR), Value::Null)
        .expect("clear ProtectedCursor");
    let _ = take_calls();
    send(&root, &mouse_move(51.0, 100.0));
    assert_eq!(
        cursor_calls(&take_calls()),
        vec![(7, InputSystemCursorShape::Arrow.as_u32())],
        "clearing ProtectedCursor and nudging the pointer resets the cursor to Arrow"
    );
    uno_host::services::uninstall();
}
