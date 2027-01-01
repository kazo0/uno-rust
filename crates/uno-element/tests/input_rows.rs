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

// ---------------------------------------------------------------------------------------------
// Pointer-over after a scroll, ToggleSwitch inside a ScrollViewer (08-24)

mod scrolling_rows {
    use super::support;

    use std::cell::{Cell, RefCell};
    use std::ffi::c_void;

    use uno_base::Strong;
    use uno_element::buttons::ToggleSwitch;
    use uno_element::scrolling::{ScrollViewer, Thumb};
    use uno_element::{
        Border, Button, ColumnDefinition, ColumnDefinitionCollection, ContentControl, Control, ControlTemplate, EventIndex,
        Grid, RoutedEventArgs, ScrollContentPresenter, StackPanel, TemplateContext, TemplateFactory, TranslateTransform,
        UIElement, VisualState, VisualStateGroup, VisualStateManager, prepare_frame, window_input,
    };
    use uno_host::input_event::{
        InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
        UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
    };
    use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
    use uno_meta::tables::{
        EVENT_UIELEMENT_DOUBLETAPPED, EVENT_UIELEMENT_HOLDING, EVENT_UIELEMENT_MANIPULATIONCOMPLETED,
        EVENT_UIELEMENT_MANIPULATIONDELTA, EVENT_UIELEMENT_MANIPULATIONINERTIASTARTING, EVENT_UIELEMENT_MANIPULATIONSTARTED,
        EVENT_UIELEMENT_MANIPULATIONSTARTING, EVENT_UIELEMENT_POINTERCANCELED, EVENT_UIELEMENT_POINTERCAPTURELOST,
        EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERMOVED,
        EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED, EVENT_UIELEMENT_POINTERWHEELCHANGED,
        EVENT_UIELEMENT_RIGHTTAPPED, EVENT_UIELEMENT_TAPPED, PROP_BORDER_BACKGROUND,
        PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
        PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_GRID_COLUMN,
        PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, PROP_SCROLLVIEWER_ZOOMMODE, PROP_TOGGLESWITCH_HEADER,
        PROP_UIELEMENT_MANIPULATIONMODE, PROP_UIELEMENT_RENDERTRANSFORM, TYPE_BUTTON, TYPE_SCROLLVIEWER, TYPE_THUMB,
        TYPE_TOGGLESWITCH,
    };
    use uno_props::{DependencyObject, SolidColorBrush, Value};
    use uno_types::{SizeF, Thickness};

    const FRAME_NS: u64 = 16_666_667;

    fn set(element: &DependencyObject, property: u32, value: Value) {
        element.set_value(PropertyIndex(property), value).expect("property");
    }

    fn hit_testable(element: &DependencyObject, color: &str) {
        set(element, PROP_BORDER_BACKGROUND, Value::Object(SolidColorBrush::from_string(color).expect("brush")));
    }

    fn templated(control: &Strong<DependencyObject>, type_index: u32, factory: fn(&mut TemplateContext) -> Strong<DependencyObject>) {
        let template = ControlTemplate::create_for_target(TypeIndex(type_index), TemplateFactory::new(factory));
        Control::set_template(control, Some(&template)).expect("Template");
    }

    /// The Fluent ScrollViewer's layout: `Root` > Grid > `ScrollContentPresenter`.
    fn scroll_viewer_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let root = Border::create();
        cx.register_name("Root", &root).expect("Root");
        let grid = Grid::create();
        let presenter = ScrollContentPresenter::create();
        cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
        support::append_child(&grid, &presenter);
        Border::set_child(&root, Some(&grid)).expect("child");
        root
    }

    fn scroll_viewer(content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        let sv = ScrollViewer::create();
        templated(&sv, TYPE_SCROLLVIEWER, scroll_viewer_template);
        ContentControl::set_content(&sv, Value::Object(content.clone())).expect("content");
        sv
    }

    /// A hit-testable Border with the Button `CommonStates` group (the WinUI `GoToState` names).
    fn button_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let root = Border::create();
        hit_testable(&root, "#FF0000FF");
        cx.register_name("Root", &root).expect("Root");
        let group = VisualStateGroup::create_named("CommonStates");
        for name in ["Normal", "PointerOver", "Pressed", "Disabled"] {
            VisualStateGroup::add_state(&group, &VisualState::create_named(name)).expect(name);
        }
        VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
        root
    }

    fn common_state(control: &DependencyObject) -> Option<String> {
        let root = Control::template_root(control)?;
        let group = VisualStateManager::visual_state_groups(&root).into_iter().next()?;
        VisualStateGroup::current_state(&group).and_then(|state| VisualState::name(&state))
    }

    fn load(content: &Strong<DependencyObject>, width: f32, height: f32) -> support::TestRoot {
        let root = support::TestRoot::new(SizeF { width, height }, 1.0);
        root.set_content(content);
        root.layout().expect("layout");
        root.pump();
        root
    }

    fn send(root: &support::TestRoot, event: &InputEvent<'_>) {
        window_input(&root.content_root(), event).expect("valid input event");
    }

    /// Runs 60 Hz frames (pump time, then the dispatcher) for `duration_ns` from `*now`.
    fn frames(root: &support::TestRoot, now: &mut u64, duration_ns: u64) {
        let end = *now + duration_ns;
        while *now < end {
            *now += FRAME_NS;
            prepare_frame(&root.content_root(), *now).expect("frame");
            root.pump_at(*now);
        }
    }

    fn centre(element: &Strong<DependencyObject>) -> (f64, f64) {
        let matrix = UIElement::transform_to_visual(element, None);
        let size = UIElement::render_size(element);
        (matrix.offset_x + f64::from(size.width) / 2.0, matrix.offset_y + f64::from(size.height) / 2.0)
    }

    /// `When_Scroll_No_Delay_For_VisualState_Update`: ten Buttons in a 50 px ScrollViewer; the
    /// mouse rests on Button 1, one wheel event scrolls Button 2 under it, and once the scroll has
    /// settled Button 1 is `Normal` and Button 2 `PointerOver` with no further pointer input.
    /// D-17: the Buttons are 6 px tall code-built templates (upstream: "Button N" text in the
    /// Fluent template) so that the -50 wheel delta, which scrolls 0.15 * viewport * 50 / 120 =
    /// 3.125 px in this port's Skia wheel model, moves Button 2 (6-12 px) under the pointer at 3 px.
    #[test]
    fn when_scroll_no_delay_for_visual_state_update() {
        let stack = StackPanel::create();
        let buttons: Vec<_> = (0..10)
            .map(|_| {
                let button = Button::create();
                templated(&button, TYPE_BUTTON, button_template);
                set(&button, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(6.0));
                set(&button, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(80.0));
                support::append_child(&stack, &button);
                button
            })
            .collect();
        let sv = scroll_viewer(&stack);
        set(&sv, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(50.0));
        set(&sv, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(100.0));
        let border = Border::create();
        Border::set_child(&border, Some(&sv)).expect("child");
        set(&border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
        set(&border, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
        let root = load(&border, 200.0, 200.0);
        let (button1, button2) = (&buttons[0], &buttons[1]);

        assert_eq!(common_state(button1).as_deref(), Some("Normal"));
        let (x, y) = centre(button1);
        send(&root, &support::pointer_event(InputKind::PointerMove, 1, PointerDeviceKind::Mouse, x, y, super::TS)
            .with_flags(UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY));
        assert_eq!(common_state(button1).as_deref(), Some("PointerOver"));

        send(&root, &support::pointer_event(InputKind::PointerWheel, 1, PointerDeviceKind::Mouse, x, y, super::TS)
            .with_flags(UNO_INPUT_FLAG_IN_RANGE)
            .with_wheel_delta(-50));
        // Wait for the scroll animation to complete.
        let mut now = 0;
        frames(&root, &mut now, 1_000_000_000);
        assert!(ScrollViewer::vertical_offset(&sv) > 3.0, "the wheel scrolled Button 2 under the pointer");

        assert_eq!(common_state(button1).as_deref(), Some("Normal"));
        assert_eq!(common_state(button2).as_deref(), Some("PointerOver"));
    }

    /// The Fluent ToggleSwitch parts the drag uses: a 40 px `SwitchKnobBounds` with a 20 px
    /// `SwitchKnob` (translated by a `TranslateTransform`) and a `SwitchThumb` spanning the switch.
    fn toggle_switch_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        fn thumb_template(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
            let rect = Border::create();
            hit_testable(&rect, "#00000000");
            rect
        }
        let root = Grid::create();
        set(&root, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(40.0));
        let knob_bounds = Border::create();
        set(&knob_bounds, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(40.0));
        set(&knob_bounds, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(20.0));
        set(&knob_bounds, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
        cx.register_name("SwitchKnobBounds", &knob_bounds).expect("SwitchKnobBounds");
        let knob = Border::create();
        set(&knob, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(20.0));
        set(&knob, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(20.0));
        set(&knob, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
        set(&knob, PROP_UIELEMENT_RENDERTRANSFORM, Value::Object(TranslateTransform::create()));
        cx.register_name("SwitchKnob", &knob).expect("SwitchKnob");
        let thumb = Thumb::create();
        templated(&thumb, TYPE_THUMB, thumb_template);
        cx.register_name("SwitchThumb", &thumb).expect("SwitchThumb");
        for part in [&knob_bounds, &knob, &thumb] {
            support::append_child(&root, part);
        }
        root
    }

    fn finger(kind: InputKind, (x, y): (f64, f64), ts_ms: f64) -> InputEvent<'static> {
        let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
        if kind != InputKind::PointerUp {
            // A touch contact is the first button (POINTER_FLAG_FIRSTBUTTON), as the Win32 host maps it.
            flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
        }
        let event = InputEvent::new(kind, (ts_ms * 1_000_000.0) as u64)
            .with_pointer(7, PointerDeviceKind::Touch, x, y)
            .with_flags(flags);
        if kind == InputKind::PointerUp { event } else { event.with_pressure(1.0) }
    }

    /// `Finger.Drag(from, to, steps)`: press, `steps` moves, release; returns the release time.
    fn drag(root: &support::TestRoot, from: (f64, f64), to: (f64, f64), steps: u32, start_ms: f64) -> f64 {
        send(root, &finger(InputKind::PointerDown, from, start_ms));
        for i in 1..=steps {
            let t = f64::from(i) / f64::from(steps);
            let at = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            send(root, &finger(InputKind::PointerMove, at, start_ms + 16.0 * f64::from(i)));
        }
        let release = start_ms + 16.0 * f64::from(steps) + 100.0;
        send(root, &finger(InputKind::PointerUp, to, release));
        release
    }

    /// `When_ToggleSwitchToggledInScrollViewer_Then_ScrollStillWorks`: a touch drag scrolls a
    /// ScrollViewer, a horizontal touch drag across a ToggleSwitch inside it toggles the switch,
    /// and a touch drag still scrolls the ScrollViewer afterwards.
    #[test]
    fn when_toggle_switch_toggled_in_scroll_viewer_then_scroll_still_works() {
        let toggle = ToggleSwitch::create();
        templated(&toggle, TYPE_TOGGLESWITCH, toggle_switch_template);
        set(&toggle, PROP_TOGGLESWITCH_HEADER, Value::Str("Toggle".into()));
        let filler = Border::create();
        hit_testable(&filler, "#FFD3D3D3");
        set(&filler, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(2000.0));
        let stack = StackPanel::create();
        support::append_child(&stack, &toggle);
        support::append_child(&stack, &filler);
        let sv = scroll_viewer(&stack);
        let grid = Grid::create();
        set(&grid, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(300.0));
        set(&grid, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(300.0));
        set(&grid, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
        set(&grid, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
        support::append_child(&grid, &sv);
        let root = load(&grid, 400.0, 400.0);
        let mut now = 0;
        let settle = |now: &mut u64| frames(&root, now, 1_000_000_000);

        // 1. Scrolling works initially.
        let (cx, cy) = centre(&sv);
        let mut t = drag(&root, (cx, cy), (cx, cy - 100.0), 10, 1000.0);
        settle(&mut now);
        assert!(ScrollViewer::vertical_offset(&sv) > 0.0, "scrolling should work before toggling");

        // 2. Scroll back to the top so the toggle is visible.
        ScrollViewer::change_view_with_animation(&sv, None, Some(0.0), None, true).expect("ChangeView");
        settle(&mut now);
        assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0);

        // 3. Toggle the switch by dragging horizontally across it.
        let initial = ToggleSwitch::is_on(&toggle);
        let matrix = UIElement::transform_to_visual(&toggle, None);
        let size = UIElement::render_size(&toggle);
        let (left, right) = (matrix.offset_x, matrix.offset_x + f64::from(size.width));
        let mid_y = matrix.offset_y + f64::from(size.height) / 2.0;
        t = drag(&root, (left + 10.0, mid_y), (right - 10.0, mid_y), 5, t + 1000.0);
        settle(&mut now);
        assert_ne!(ToggleSwitch::is_on(&toggle), initial, "the horizontal drag should toggle the ToggleSwitch");

        // 4. Scrolling must still work after the toggle.
        ScrollViewer::change_view_with_animation(&sv, None, Some(0.0), None, true).expect("ChangeView");
        settle(&mut now);
        let (cx, cy) = centre(&sv);
        drag(&root, (cx, cy), (cx, cy - 100.0), 10, t + 1000.0);
        settle(&mut now);
        assert!(ScrollViewer::vertical_offset(&sv) > 0.0, "scrolling should still work after toggling a ToggleSwitch");
    }

    // ---- `When_DirectManipulation...` (13-11) ----
    //
    // Upstream awaits nothing between a drag and its asserts, or waits without animations. So no frame
    // runs here unless the test asks for it: `offset` only settles the layout.

    /// `GestureRecognizer.Manipulation.StartTouch.TranslateY`.
    const START_DISTANCE: f64 = 10.0;
    const MODE_SYSTEM: i64 = 65536;
    const MODE_TRANSLATE_XY: i64 = 3;

    /// Uno's `Finger` (`Uno.UI.Extras/DevTools/Input/Finger.cs`) on its `InputInjector`: whole pixels,
    /// `steps` points between start and end, and a press or a release has the time of the event before.
    struct Finger<'a> {
        root: &'a support::TestRoot,
        id: u32,
        at: Cell<(f64, f64)>,
        ms: Cell<f64>,
    }

    impl<'a> Finger<'a> {
        /// The id of `GetFinger()`.
        const FIRST: u32 = 42;

        fn new(root: &'a support::TestRoot, id: u32) -> Finger<'a> {
            Finger { root, id, at: Cell::new((0.0, 0.0)), ms: Cell::new(1000.0) }
        }

        fn inject(&self, kind: InputKind, (x, y): (f64, f64)) {
            let mut event = finger(kind, (x.trunc(), y.trunc()), self.ms.get());
            event.pointer_id = self.id;
            if self.id != Self::FIRST {
                // Another primary finger would say that the first one is gone.
                event.flags &= !UNO_INPUT_FLAG_PRIMARY;
            }
            send(self.root, &event);
        }

        fn press(&self, at: (f64, f64)) {
            self.inject(InputKind::PointerDown, at);
            self.at.set(at);
        }

        fn move_by(&self, (x, y): (f64, f64), steps: u32, step_ms: f64) {
            let from = self.at.get();
            let moves = f64::from(steps + 1);
            for step in 1..=steps + 1 {
                self.ms.set(self.ms.get() + step_ms);
                let part = f64::from(step) / moves;
                self.inject(InputKind::PointerMove, (from.0 + x * part, from.1 + y * part));
            }
            self.at.set((from.0 + x, from.1 + y));
        }

        fn release(&self) {
            self.inject(InputKind::PointerUp, self.at.get());
        }

        /// `Drag(from, from.Offset(by), steps, stepOffsetInMilliseconds)`; the defaults are 10 and 1.
        fn drag(&self, from: (f64, f64), by: (f64, f64), steps: u32, step_ms: f64) {
            self.press(from);
            self.move_by(by, steps, step_ms);
            self.release();
        }
    }

    fn sized(element: Strong<DependencyObject>, width: f64, height: f64) -> Strong<DependencyObject> {
        set(&element, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width));
        set(&element, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(height));
        element
    }

    /// Upstream's content: a coloured Border of this size with a margin of 10.
    fn coloured(width: f64, height: f64) -> Strong<DependencyObject> {
        let border = sized(Border::create(), width, height);
        hit_testable(&border, "#FF00BFFF");
        support::set_thickness(&border, PROP_FRAMEWORKELEMENT_MARGIN, Thickness { left: 10.0, top: 10.0, right: 10.0, bottom: 10.0 });
        border
    }

    fn touch_viewer(content: &Strong<DependencyObject>, has_inertia: bool) -> Strong<DependencyObject> {
        let sv = scroll_viewer(content);
        // The style does this; the property itself is Enabled.
        set(&sv, PROP_SCROLLVIEWER_ZOOMMODE, Value::Enum(0));
        set(&sv, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, Value::Bool(has_inertia));
        sv
    }

    /// The ScrollViewers side by side in a loaded Grid of this size.
    fn load_viewers(viewers: &[&Strong<DependencyObject>], width: f64, height: f64) -> support::TestRoot {
        let root = sized(Grid::create(), width, height);
        let columns = Grid::column_definitions(&root);
        for (index, sv) in viewers.iter().enumerate() {
            ColumnDefinitionCollection::append(&columns, Value::Object(ColumnDefinition::create())).expect("column");
            set(sv, PROP_GRID_COLUMN, Value::I32(index as i32));
            support::append_child(&root, sv);
        }
        load(&root, width as f32, height as f32)
    }

    fn offset(root: &support::TestRoot, sv: &DependencyObject) -> f64 {
        root.pump();
        root.layout().expect("layout");
        ScrollViewer::vertical_offset(sv)
    }

    /// `BeApproximately(expected, precision: 2)`.
    fn assert_near(actual: f64, expected: f64, because: &str) {
        assert!((actual - expected).abs() <= 2.0, "{because}: {actual}, expected {expected}");
    }

    thread_local! {
        static RAISED: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    }

    extern "C" fn on_raised(event: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
        RAISED.with(|raised| raised.borrow_mut().push(event as usize as u32));
    }

    fn record(element: &Strong<DependencyObject>, events: &[u32]) {
        for event in events {
            UIElement::add_handler(element, EventIndex(*event), on_raised, *event as usize as *mut c_void, None, true);
        }
    }

    fn raised(event: u32) -> usize {
        RAISED.with(|raised| raised.borrow().iter().filter(|raised| **raised == event).count())
    }

    /// While the coast runs, a press and its release reach no element.
    #[test]
    fn when_direct_manipulation_inertial_then_all_subsequent_events_ignored() {
        // Upstream's `SubscribeToPointerEvents`.
        const POINTER_EVENTS: [u32; 17] = [
            EVENT_UIELEMENT_POINTERENTERED,
            EVENT_UIELEMENT_POINTEREXITED,
            EVENT_UIELEMENT_POINTERPRESSED,
            EVENT_UIELEMENT_POINTERRELEASED,
            EVENT_UIELEMENT_POINTERMOVED,
            EVENT_UIELEMENT_POINTERCAPTURELOST,
            EVENT_UIELEMENT_POINTERCANCELED,
            EVENT_UIELEMENT_POINTERWHEELCHANGED,
            EVENT_UIELEMENT_TAPPED,
            EVENT_UIELEMENT_DOUBLETAPPED,
            EVENT_UIELEMENT_RIGHTTAPPED,
            EVENT_UIELEMENT_HOLDING,
            EVENT_UIELEMENT_MANIPULATIONSTARTING,
            EVENT_UIELEMENT_MANIPULATIONSTARTED,
            EVENT_UIELEMENT_MANIPULATIONDELTA,
            EVENT_UIELEMENT_MANIPULATIONINERTIASTARTING,
            EVENT_UIELEMENT_MANIPULATIONCOMPLETED,
        ];
        let elt = coloured(800.0, 80000.0);
        let sv = touch_viewer(&elt, true);
        let root = load_viewers(&[&sv], 200.0, 200.0);
        let finger = Finger::new(&root, Finger::FIRST);
        finger.drag((100.0, 100.0), (0.0, -3000.0), 1, 300.0);

        record(&elt, &POINTER_EVENTS);
        record(&sv, &POINTER_EVENTS);
        let mut now = 0;
        frames(&root, &mut now, 5 * FRAME_NS);
        assert!(ScrollViewer::vertical_offset(&sv) > 0.0, "the flick never started scrolling");
        assert!(ScrollViewer::is_fling_running(&sv), "the coast has to run, or the press proves nothing");

        finger.press((100.0, 100.0));
        finger.release();
        offset(&root, &sv);
        RAISED.with(|raised| assert!(raised.borrow().is_empty(), "all pointer events are muted: {:?}", raised.borrow()));

        // The same tap without a coast does reach them.
        finger.press((100.0, 100.0));
        finger.release();
        assert_ne!(raised(EVENT_UIELEMENT_POINTERPRESSED), 0);
    }

    /// A second drag during a coast stops it and scrolls from there.
    #[test]
    fn when_direct_manipulation_inertial_then_subsequent_manipulation_still_passing_through() {
        let sv = touch_viewer(&coloured(800.0, 80000.0), true);
        let root = load_viewers(&[&sv], 200.0, 200.0);
        let finger = Finger::new(&root, Finger::FIRST);
        finger.drag((100.0, 100.0), (0.0, -1000.0), 1, 100.0);
        let after_drag = offset(&root, &sv);
        let mut now = 0;
        frames(&root, &mut now, 5 * FRAME_NS);
        let current = offset(&root, &sv);
        assert!(current > after_drag && ScrollViewer::is_fling_running(&sv), "the coast runs: {after_drag}, {current}");

        finger.drag((100.0, 100.0), (0.0, -100.0), 9, 300.0);
        assert_near(offset(&root, &sv), current + 100.0 - START_DISTANCE, "the press stops the coast, and the slow scroll is applied");
    }

    /// A flick at the top in the direction without room, and at once one the other way: its coast runs
    /// to its end.
    #[test]
    fn when_direct_manipulation_inertial_then_reverse_scroll_works() {
        let sv = touch_viewer(&coloured(800.0, 80000.0), true);
        let root = load_viewers(&[&sv], 200.0, 500.0);
        assert_eq!(offset(&root, &sv), 0.0, "we start at the top");
        let finger = Finger::new(&root, Finger::FIRST);
        finger.drag((100.0, 250.0), (0.0, 200.0), 1, 50.0);
        // No idle in between.
        finger.drag((100.0, 250.0), (0.0, -40.0), 3, 10.0);
        let after_drag = ScrollViewer::vertical_offset(&sv);

        let mut now = 0;
        frames(&root, &mut now, 3_000_000_000);
        let end = offset(&root, &sv);
        assert!(end > 200.0, "the coast goes on beyond the drag: {after_drag} after the drag, {end} at the end");
    }

    /// Two fingers on two ScrollViewers; the one with index `first` goes up first.
    fn two_fingers_run_independently(by: [f64; 2], first: usize) {
        let viewers = [0, 1].map(|_| touch_viewer(&coloured(800.0, 80000.0), true));
        let root = load_viewers(&[&viewers[0], &viewers[1]], 400.0, 200.0);
        let fingers = [Finger::new(&root, Finger::FIRST), Finger::new(&root, 83)];
        fingers[0].press((100.0, 100.0));
        fingers[1].press((300.0, 100.0));
        let offsets = || [0, 1].map(|index| offset(&root, &viewers[index]));

        for (finger, by) in fingers.iter().zip(by) {
            // Moves of exactly the start distance.
            finger.move_by((0.0, -by), (by / START_DISTANCE) as u32 - 1, 1.0);
        }
        for (offset, by) in offsets().into_iter().zip(by) {
            assert_near(offset, by - START_DISTANCE, "each finger scrolls its own ScrollViewer");
        }

        fingers[first].release();
        fingers[1 - first].move_by((0.0, -100.0), 10, 1.0);
        fingers[1 - first].release();
        for offset in offsets() {
            assert_near(offset, 200.0 - START_DISTANCE, "the other finger goes on after the first release");
        }
    }

    #[test]
    fn when_direct_manipulation_multiple_then_runs_independently() {
        two_fingers_run_independently([200.0, 100.0], 0);
    }

    #[test]
    fn when_direct_manipulation_multiple_then_runs_independently_2() {
        two_fingers_run_independently([100.0, 200.0], 1);
    }

    /// Upstream's `elt`, a Border with a manipulation of its own, in a ScrollViewer and around another
    /// one. `by` is the drag from the middle. Returns the offsets of the outer and the inner one, and how
    /// often `elt` raised Starting, Started, Delta and Completed.
    fn mixed_with_element_manipulation(by: (f64, f64), steps: u32) -> ([f64; 2], [usize; 4]) {
        const EVENTS: [u32; 4] = [
            EVENT_UIELEMENT_MANIPULATIONSTARTING,
            EVENT_UIELEMENT_MANIPULATIONSTARTED,
            EVENT_UIELEMENT_MANIPULATIONDELTA,
            EVENT_UIELEMENT_MANIPULATIONCOMPLETED,
        ];
        let inner = touch_viewer(&coloured(2400.0, 2400.0), false);
        let elt = coloured(800.0, 800.0);
        set(&elt, PROP_UIELEMENT_MANIPULATIONMODE, Value::Enum(MODE_TRANSLATE_XY | MODE_SYSTEM));
        Border::set_child(&elt, Some(&inner)).expect("child");
        let outer = touch_viewer(&elt, false);
        record(&elt, &EVENTS);
        let root = load_viewers(&[&outer], 200.0, 200.0);
        Finger::new(&root, Finger::FIRST).drag((100.0, 100.0), by, steps, 1.0);
        let offsets = [offset(&root, &outer), offset(&root, &inner)];
        assert_eq!(ScrollViewer::horizontal_offset(&inner), 0.0, "horizontal scrolling has not been enabled");
        (offsets, EVENTS.map(raised))
    }

    #[test]
    fn when_direct_manipulation_mixed_with_ui_element_manipulation_then_top_most_wins() {
        let ([_, inner], raised) = mixed_with_element_manipulation((0.0, -100.0), 9);
        assert_near(inner, 100.0 - START_DISTANCE, "the inner ScrollViewer scrolls");
        assert_eq!(raised, [1, 0, 0, 0], "the element hears of the press, and the scroll takes the finger");
    }

    #[test]
    fn when_direct_manipulation_mixed_with_ui_element_manipulation_in_different_direction_then_top_most_wins() {
        let (_, [starting, started, delta, completed]) = mixed_with_element_manipulation((-100.0, 0.0), 10);
        assert_eq!((starting, started, completed), (1, 1, 1), "no ScrollViewer can go that way, so the element gets it");
        assert_ne!(delta, 0);
    }

    #[test]
    fn when_direct_manipulation_mixed_with_ui_element_manipulation_then_top_most_wins_and_chaining_works() {
        let ([outer, inner], raised) = mixed_with_element_manipulation((0.0, -8000.0), 10);
        assert_near(outer, 620.0, "the outer ScrollViewer gets the rest");
        assert_near(inner, 1620.0, "the inner ScrollViewer goes to its end");
        assert_eq!(raised, [1, 0, 0, 0]);
    }

    /// An element in the ScrollViewer has a mode without the System bit. Upstream expects that the page
    /// scrolls for TranslateX and TranslateRailsX, which name the other axis. Here it does not, as in
    /// WinUI (`tracking/deviations/07-13-managed-direct-manipulation-follows-uno.md`, update-13-04).
    #[test]
    fn when_direct_manipulation_disabled() {
        for (name, mode) in [
            ("None", 0),
            ("TranslateX", 1),
            ("TranslateY", 2),
            ("TranslateRailsX", 4),
            ("TranslateRailsY", 8),
            ("TranslateInertia", 64),
            ("All", 65535),
        ] {
            let content = coloured(800.0, 800.0);
            set(&content, PROP_UIELEMENT_MANIPULATIONMODE, Value::Enum(mode));
            let sv = touch_viewer(&content, false);
            let root = load_viewers(&[&sv], 200.0, 200.0);
            Finger::new(&root, Finger::FIRST).drag((100.0, 100.0), (0.0, -8000.0), 10, 1.0);
            assert_eq!(offset(&root, &sv), 0.0, "{name}");
        }
        // With the System bit the same finger scrolls it.
        let content = coloured(800.0, 800.0);
        set(&content, PROP_UIELEMENT_MANIPULATIONMODE, Value::Enum(MODE_SYSTEM));
        let sv = touch_viewer(&content, false);
        let root = load_viewers(&[&sv], 200.0, 200.0);
        Finger::new(&root, Finger::FIRST).drag((100.0, 100.0), (0.0, -8000.0), 10, 1.0);
        assert_eq!(offset(&root, &sv), 620.0);
    }
}
