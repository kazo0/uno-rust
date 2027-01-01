//! Pointer input tests (TREE-04): code-built trees driven through `window_input` (D-02, D-17).
//!
//! Written from WinUI `PointerInputProcessor.cpp` (`ProcessPointerInput` :171,
//! `ProcessPointerEnterLeave` :1286, `ProcessPointerLeave` :1469) and
//! `InputServices.cpp:483-708` first; the Uno `Given_InputManager` tests that need only
//! pointer routing and hit testing are ported at the end.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_element::{
    Border, ColumnDefinition, ColumnDefinitionCollection, ContentControl, ContentRoot, EventIndex,
    Grid, InputError, InputResult, Panel, PointerDeviceType, PointerRoutedEventArgs, RoutedEventArgs,
    UIElement, UIElementCollection, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_BARREL, UNO_INPUT_FLAG_ERASER,
    UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_LEFT_BUTTON,
    UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_POINTERCANCELED, EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED,
    EVENT_UIELEMENT_POINTERMOVED, EVENT_UIELEMENT_POINTERPRESSED,
    EVENT_UIELEMENT_POINTERRELEASED, EVENT_UIELEMENT_POINTERWHEELCHANGED, PROP_BORDER_BACKGROUND,
    PROP_COLUMNDEFINITION_WIDTH, PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_GRID_COLUMN,
    PROP_PANEL_BACKGROUND, PROP_UIELEMENT_ISHITTESTVISIBLE, PROP_UIELEMENT_VISIBILITY,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{GridLength, GridUnitType, RectF, SizeF, Thickness};

const POINTER_ENTERED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERENTERED);
const POINTER_EXITED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTEREXITED);
const POINTER_MOVED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERMOVED);
const POINTER_PRESSED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERPRESSED);
const POINTER_RELEASED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERRELEASED);
const POINTER_WHEEL_CHANGED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERWHEELCHANGED);
const POINTER_CANCELED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERCANCELED);

const TS: u64 = 1_000_000;

fn addr(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn label(n: usize) -> *mut c_void {
    n as *mut c_void
}

// ---- tracer test log (Task 1) ----

#[derive(Clone, Copy, Debug, PartialEq)]
struct PressCall {
    sender: usize,
    original_source: usize,
    point_x: f64,
    point_y: f64,
    pointer_id: i32,
}

thread_local! {
    static PRESS_LOG: RefCell<Vec<PressCall>> = const { RefCell::new(Vec::new()) };
    static TARGET: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

fn take_press_log() -> Vec<PressCall> {
    PRESS_LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

extern "C" fn record_press(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let pointer_args = args
        .payload::<PointerRoutedEventArgs>()
        .expect("PointerRoutedEventArgs payload");
    let point = TARGET.with(|target| {
        let target = target.borrow();
        pointer_args.get_current_point(target.as_ref()).position
    });
    let call = PressCall {
        sender: addr(sender),
        original_source: args.original_source().map(|source| addr(source)).unwrap_or(0),
        point_x: point.x,
        point_y: point.y,
        pointer_id: pointer_args.pointer().pointer_id,
    };
    PRESS_LOG.with(|log| log.borrow_mut().push(call));
}

// ---- full state-machine log (Task 2) ----

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    event: &'static str,
    label: usize,
    sender: usize,
    pointer_id: i32,
    wheel_delta: i32,
    horizontal: bool,
    device: PointerDeviceType,
    eraser: bool,
    barrel: bool,
    pressure: f32,
    tilt_x: f32,
}

thread_local! {
    static LOG: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
    static STRING_LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static NESTED: RefCell<Option<(Rc<ContentRoot>, InputEvent<'static>)>> = const { RefCell::new(None) };
    static REMOVE_TARGET: RefCell<Option<(Strong<DependencyObject>, Strong<DependencyObject>)>> =
        const { RefCell::new(None) };
    static FLAG: Cell<bool> = const { Cell::new(false) };
    static COLLAPSE_ON_EXIT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static ENTERED_WHILE_COLLAPSING: Cell<bool> = const { Cell::new(false) };
}

extern "C" fn set_flag(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    FLAG.with(|flag| flag.set(true));
}

/// Given_InputManager `When_VisibilityChangesWhileDispatching_Then_RecomputeOriginalSource`:
/// col1's PointerExited collapses col2; col2's PointerEntered must not fire.
extern "C" fn collapse_other_on_exit(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    if let Some(other) = COLLAPSE_ON_EXIT.with(|slot| slot.borrow().clone()) {
        support::set_visibility(&other, false);
    }
}

extern "C" fn mark_entered_while_collapsing(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    ENTERED_WHILE_COLLAPSING.with(|flag| flag.set(true));
}

fn record(event: &'static str, ctx: *mut c_void, sender: &DependencyObject, args: &RoutedEventArgs) {
    let pointer_args = args
        .payload::<PointerRoutedEventArgs>()
        .expect("PointerRoutedEventArgs payload");
    let point = pointer_args.get_current_point(None);
    let entry = Entry {
        event,
        label: ctx as usize,
        sender: addr(sender),
        pointer_id: pointer_args.pointer().pointer_id,
        wheel_delta: point.properties.mouse_wheel_delta,
        horizontal: point.properties.is_horizontal_mouse_wheel,
        device: pointer_args.pointer().device_type,
        eraser: point.properties.is_eraser,
        barrel: point.properties.is_barrel_button_pressed,
        pressure: point.properties.pressure,
        tilt_x: point.properties.x_tilt,
    };
    LOG.with(|log| log.borrow_mut().push(entry));
}

extern "C" fn on_entered(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("Entered", ctx, sender, args);
}

extern "C" fn on_exited(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("Exited", ctx, sender, args);
}

extern "C" fn on_moved(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("Moved", ctx, sender, args);
}

extern "C" fn on_pressed(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("Pressed", ctx, sender, args);
}

extern "C" fn on_released(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("Released", ctx, sender, args);
}

extern "C" fn on_wheel(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("WheelChanged", ctx, sender, args);
}

extern "C" fn on_canceled(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("Canceled", ctx, sender, args);
}

extern "C" fn on_pressed_and_handle(
    ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    record("Pressed", ctx, sender, args);
    args.set_handled(true);
}

extern "C" fn scripted_pressed(
    ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    record("Pressed", ctx, sender, args);
    let tag = ctx as usize;
    if tag == 1 {
        STRING_LOG.with(|log| log.borrow_mut().push("outer-start"));
        let nested = NESTED.with(|slot| slot.borrow_mut().take());
        if let Some((root, event)) = nested {
            let _ = window_input(&root, &event);
        }
        STRING_LOG.with(|log| log.borrow_mut().push("outer-end"));
    } else if tag == 2 {
        STRING_LOG.with(|log| log.borrow_mut().push("outer-second"));
    } else if tag == 3 {
        STRING_LOG.with(|log| log.borrow_mut().push("nested"));
    }
}

extern "C" fn remove_child_on_moved(
    ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    record("Moved", ctx, sender, args);
    if let Some((parent, child)) = REMOVE_TARGET.with(|slot| slot.borrow_mut().take())
        && let Some(children) = Panel::children(&parent)
    {
        let _ = UIElementCollection::remove(&children, &Value::Object(child));
    }
}

fn take_log() -> Vec<Entry> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn take_string_log() -> Vec<&'static str> {
    STRING_LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

/// Event-name + label sequence, the assertion used by ordering tests.
fn sequence(entries: &[Entry]) -> Vec<(&'static str, usize)> {
    entries.iter().map(|e| (e.event, e.label)).collect()
}

fn attach_all(element: &Strong<DependencyObject>, tag: usize) {
    UIElement::add_handler(element, POINTER_ENTERED, on_entered, label(tag), None, false);
    UIElement::add_handler(element, POINTER_EXITED, on_exited, label(tag), None, false);
    UIElement::add_handler(element, POINTER_MOVED, on_moved, label(tag), None, false);
    UIElement::add_handler(element, POINTER_PRESSED, on_pressed, label(tag), None, false);
    UIElement::add_handler(element, POINTER_RELEASED, on_released, label(tag), None, false);
    UIElement::add_handler(element, POINTER_WHEEL_CHANGED, on_wheel, label(tag), None, false);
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

fn set_panel_background(element: &DependencyObject) {
    element
        .set_value(
            PropertyIndex(PROP_PANEL_BACKGROUND),
            Value::Object(SolidColorBrush::create()),
        )
        .expect("panel background");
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

/// A 200x200 Grid holding a 100x100 Border at (20,20) (margin 20), laid out.
fn laid_out_border() -> (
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
    let border = fixed_border(20.0, 20.0, 100.0, 100.0);
    support::append_child(&grid, &border);
    root.set_content(&grid);
    root.layout().expect("layout");
    (root, grid, border)
}

/// Root Grid 200x200 > parent Border 200x200 > child Border 100x100 at (20,20).
/// Chain at (50,50): child (1), parent (2), grid (3).
fn parent_child_borders() -> (
    support::TestRoot,
    Strong<DependencyObject>,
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
    set_panel_background(&grid);
    let parent = fixed_border(0.0, 0.0, 200.0, 200.0);
    let child = fixed_border(20.0, 20.0, 100.0, 100.0);
    Border::set_child(&parent, Some(&child)).expect("child Border");
    support::append_child(&grid, &parent);
    root.set_content(&grid);
    root.layout().expect("layout");
    (root, grid, parent, child)
}

/// Root Grid 200x200 with two star columns: col1 (1) at x 0..100, col2 (2) at x 100..200;
/// grid is label 3.
fn two_columns() -> (
    support::TestRoot,
    Strong<DependencyObject>,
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
    set_panel_background(&grid);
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
    (root, grid, col1, col2)
}

/// Two overlapping Borders: behind (2) full size, front (1) 100x100 at (20,20); grid is 3.
fn overlapping_borders() -> (
    support::TestRoot,
    Strong<DependencyObject>,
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
    let behind = fixed_border(0.0, 0.0, 200.0, 200.0);
    let front = fixed_border(20.0, 20.0, 100.0, 100.0);
    support::append_child(&grid, &behind);
    support::append_child(&grid, &front);
    root.set_content(&grid);
    root.layout().expect("layout");
    (root, grid, behind, front)
}

fn mouse_move(x: f64, y: f64) -> InputEvent<'static> {
    support::pointer_event(InputKind::PointerMove, 1, PointerDeviceKind::Mouse, x, y, TS)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE)
}

fn mouse_down(x: f64, y: f64) -> InputEvent<'static> {
    support::pointer_event(InputKind::PointerDown, 1, PointerDeviceKind::Mouse, x, y, TS)
        .with_flags(UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY | UNO_INPUT_FLAG_LEFT_BUTTON)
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

// ---- Task 1 tracer ----

#[test]
fn tracer_pointer_press_through_window_input_reaches_border_handler() {
    let (root, _grid, border) = laid_out_border();
    UIElement::add_handler(&border, POINTER_PRESSED, record_press, std::ptr::null_mut(), None, false);
    TARGET.with(|target| *target.borrow_mut() = Some(border.clone()));

    let result = window_input(&root.content_root(), &mouse_down(50.0, 50.0)).expect("valid event");
    assert_eq!(result, InputResult { handled: false });

    let log = take_press_log();
    assert_eq!(log.len(), 1, "the Border handler runs once");
    assert_eq!(log[0].sender, addr(&border));
    assert_eq!(log[0].original_source, addr(&border), "OriginalSource is the hit Border");
    assert_eq!((log[0].point_x, log[0].point_y), (30.0, 30.0), "element-relative position");
    assert_eq!(log[0].pointer_id, 1);

    // Outside the Border: no press handler call.
    window_input(&root.content_root(), &mouse_down(5.0, 5.0)).expect("valid event");
    assert!(take_press_log().is_empty(), "a press outside the Border invokes nothing");

    // A NaN coordinate is rejected at the boundary and changes nothing.
    let nan = support::pointer_event(InputKind::PointerDown, 1, PointerDeviceKind::Mouse, f64::NAN, 50.0, TS);
    assert_eq!(
        window_input(&root.content_root(), &nan),
        Err(InputError::NonFinite("x"))
    );
    assert!(take_press_log().is_empty(), "a rejected event invokes nothing");
}

// ---- Task 2: full pointer state machine ----

#[test]
fn mouse_move_onto_child_raises_entered_leaf_then_ancestors_then_moved_bubbles() {
    let (root, grid, parent, child) = parent_child_borders();
    attach_all(&child, 1);
    attach_all(&parent, 2);
    attach_all(&grid, 3);

    send(&root, &mouse_move(50.0, 50.0));
    assert_eq!(
        sequence(&take_log()),
        vec![
            ("Entered", 1),
            ("Entered", 2),
            ("Entered", 3),
            ("Moved", 1),
            ("Moved", 2),
            ("Moved", 3),
        ],
        "enters leaf-first, then PointerMoved bubbles from the child"
    );
}

#[test]
fn mouse_move_between_siblings_exits_a_enters_b_shared_parent_gets_neither() {
    let (root, grid, col1, col2) = two_columns();
    attach_all(&col1, 1);
    attach_all(&col2, 2);
    attach_all(&grid, 3);

    send(&root, &mouse_move(50.0, 100.0));
    let _ = take_log();

    send(&root, &mouse_move(150.0, 100.0));
    assert_eq!(
        sequence(&take_log()),
        vec![
            ("Exited", 1),
            ("Entered", 2),
            ("Moved", 2),
            ("Moved", 3),
        ],
        "exit A, enter B, shared parent gets neither enter nor exit"
    );
}

#[test]
fn mouse_press_then_release_enters_presses_releases_and_stays_over() {
    let (root, grid, parent, child) = parent_child_borders();
    attach_all(&child, 1);
    attach_all(&parent, 2);
    attach_all(&grid, 3);

    send(&root, &mouse_down(50.0, 50.0));
    assert_eq!(
        sequence(&take_log()),
        vec![
            ("Entered", 1),
            ("Entered", 2),
            ("Entered", 3),
            ("Pressed", 1),
            ("Pressed", 2),
            ("Pressed", 3),
        ],
        "Entered before Pressed"
    );

    send(&root, &mouse_up(50.0, 50.0));
    assert_eq!(
        sequence(&take_log()),
        vec![("Released", 1), ("Released", 2), ("Released", 3)],
        "a mouse stays over the element after release (no Exited)"
    );

    send(&root, &mouse_move(60.0, 60.0));
    assert_eq!(
        sequence(&take_log()),
        vec![("Moved", 1), ("Moved", 2), ("Moved", 3)],
        "moving inside the same element raises no new Entered"
    );
}

#[test]
fn touch_down_up_raises_entered_pressed_released_exited_and_removes_state() {
    let (root, grid, parent, child) = parent_child_borders();
    attach_all(&child, 1);
    attach_all(&parent, 2);
    attach_all(&grid, 3);

    send(&root, &touch_event(InputKind::PointerDown, 42, 50.0, 50.0, true));
    assert_eq!(
        sequence(&take_log()),
        vec![
            ("Entered", 1),
            ("Entered", 2),
            ("Entered", 3),
            ("Pressed", 1),
            ("Pressed", 2),
            ("Pressed", 3),
        ]
    );

    send(&root, &touch_event(InputKind::PointerUp, 42, 50.0, 50.0, false));
    assert_eq!(
        sequence(&take_log()),
        vec![
            ("Released", 1),
            ("Released", 2),
            ("Released", 3),
            ("Exited", 1),
            ("Exited", 2),
            ("Exited", 3),
        ],
        "touch raises Released then Exited on the over chain, leaf first"
    );

    // The touch pointer's state is gone: the next move enters the chain again.
    send(&root, &touch_event(InputKind::PointerMove, 42, 50.0, 50.0, true));
    assert_eq!(
        sequence(&take_log()),
        vec![
            ("Entered", 1),
            ("Entered", 2),
            ("Entered", 3),
            ("Moved", 1),
            ("Moved", 2),
            ("Moved", 3),
        ],
        "the touch pointer was removed on release"
    );
}

#[test]
fn host_pointer_leave_exits_every_element_leaf_first_and_enter_reenters() {
    let (root, grid, parent, child) = parent_child_borders();
    attach_all(&child, 1);
    attach_all(&parent, 2);
    attach_all(&grid, 3);

    send(&root, &mouse_move(50.0, 50.0));
    let _ = take_log();

    let leave = support::pointer_event(InputKind::PointerLeave, 1, PointerDeviceKind::Mouse, 50.0, 50.0, TS)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE);
    send(&root, &leave);
    assert_eq!(
        sequence(&take_log()),
        vec![("Exited", 1), ("Exited", 2), ("Exited", 3)],
        "PointerLeave exits the whole over chain, leaf first"
    );

    let enter = support::pointer_event(InputKind::PointerEnter, 1, PointerDeviceKind::Mouse, 50.0, 50.0, TS)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE);
    send(&root, &enter);
    assert_eq!(
        sequence(&take_log()),
        vec![("Entered", 1), ("Entered", 2), ("Entered", 3)],
        "PointerEnter re-enters the chain after a leave"
    );
}

#[test]
fn pointer_wheel_and_hwheel_raise_wheel_changed_with_delta_and_horizontal_flag() {
    let (root, grid, parent, child) = parent_child_borders();
    attach_all(&child, 1);
    attach_all(&parent, 2);
    attach_all(&grid, 3);

    send(&root, &mouse_move(50.0, 50.0));
    let _ = take_log();

    let wheel = support::pointer_event(InputKind::PointerWheel, 1, PointerDeviceKind::Mouse, 50.0, 50.0, TS)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE)
        .with_wheel_delta(-120);
    send(&root, &wheel);
    let entries = take_log();
    assert_eq!(
        sequence(&entries),
        vec![("WheelChanged", 1), ("WheelChanged", 2), ("WheelChanged", 3)],
        "PointerWheelChanged bubbles from the hit element"
    );
    assert!(entries.iter().all(|e| e.wheel_delta == -120 && !e.horizontal));

    let hwheel = support::pointer_event(InputKind::PointerHWheel, 1, PointerDeviceKind::Mouse, 50.0, 50.0, TS)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE)
        .with_wheel_delta(40);
    send(&root, &hwheel);
    let entries = take_log();
    assert_eq!(entries.len(), 3);
    assert!(entries.iter().all(|e| e.wheel_delta == 40 && e.horizontal));
}

#[test]
fn pointer_cancel_raises_canceled_on_over_chain_and_removes_state() {
    let (root, grid, parent, child) = parent_child_borders();
    attach_all(&child, 1);
    attach_all(&parent, 2);
    attach_all(&grid, 3);

    send(&root, &mouse_move(50.0, 50.0));
    let _ = take_log();

    let cancel = support::pointer_event(InputKind::PointerCancel, 1, PointerDeviceKind::Touch, 50.0, 50.0, TS)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE);
    send(&root, &cancel);
    assert_eq!(
        sequence(&take_log()),
        vec![("Canceled", 1), ("Canceled", 2), ("Canceled", 3)],
        "PointerCanceled bubbles from the over-chain leaf"
    );

    // State was removed: moving the same pointer enters the chain again.
    send(&root, &mouse_move(50.0, 50.0));
    assert_eq!(
        sequence(&take_log()),
        vec![
            ("Entered", 1),
            ("Entered", 2),
            ("Entered", 3),
            ("Moved", 1),
            ("Moved", 2),
            ("Moved", 3),
        ],
        "the cancelled pointer's state was removed"
    );
}

#[test]
fn pen_eraser_barrel_pressure_and_tilt_reported_with_pen_device_type() {
    let (root, _grid, parent, child) = parent_child_borders();
    attach_all(&child, 1);
    attach_all(&parent, 2);

    let pen_down = support::pointer_event(InputKind::PointerDown, 7, PointerDeviceKind::Pen, 50.0, 50.0, TS)
        .with_flags(
            UNO_INPUT_FLAG_IN_CONTACT
                | UNO_INPUT_FLAG_IN_RANGE
                | UNO_INPUT_FLAG_PRIMARY
                | UNO_INPUT_FLAG_BARREL
                | UNO_INPUT_FLAG_ERASER,
        )
        .with_pressure(0.8)
        .with_tilt(0.1, -0.2);
    send(&root, &pen_down);

    let pressed: Vec<Entry> = take_log()
        .into_iter()
        .filter(|e| e.event == "Pressed")
        .collect();
    assert_eq!(pressed.len(), 2);
    for entry in &pressed {
        assert_eq!(entry.device, PointerDeviceType::Pen);
        assert!(entry.eraser, "IsEraser set");
        assert!(entry.barrel, "IsBarrelButtonPressed set");
        assert!((entry.pressure - 0.8).abs() < 1e-6);
        assert!((entry.tilt_x - 0.1).abs() < 1e-6);
        assert_eq!(entry.pointer_id, 7);
    }
}

#[test]
fn collapsed_and_hit_test_invisible_elements_receive_nothing_behind_receives() {
    let (root, grid, behind, front) = overlapping_borders();
    attach_all(&front, 1);
    attach_all(&behind, 2);
    attach_all(&grid, 3);

    send(&root, &mouse_move(50.0, 50.0));
    assert_eq!(
        sequence(&take_log()),
        vec![
            ("Entered", 1),
            ("Entered", 3),
            ("Moved", 1),
            ("Moved", 3),
        ],
        "the top Border is hit first"
    );

    // Collapse the front Border: it receives nothing; the element behind receives the events.
    support::set_visibility(&front, false);
    send(&root, &mouse_move(50.0, 50.0));
    let entries = take_log();
    assert!(entries.iter().all(|e| e.label != 1), "collapsed element receives nothing");
    assert!(
        entries.contains(&Entry {
            event: "Entered",
            label: 2,
            sender: addr(&behind),
            pointer_id: 1,
            wheel_delta: 0,
            horizontal: false,
            device: PointerDeviceType::Mouse,
            eraser: false,
            barrel: false,
            pressure: 0.0,
            tilt_x: 0.0,
        }) || sequence(&entries).contains(&("Entered", 2)),
        "the element behind receives Entered"
    );
    assert!(sequence(&entries).contains(&("Moved", 2)));

    // Restore visibility, then make the front Border not hit-test visible.
    support::set_visibility(&front, true);
    send(&root, &mouse_move(50.0, 50.0));
    let _ = take_log();
    front
        .set_value(PropertyIndex(PROP_UIELEMENT_ISHITTESTVISIBLE), Value::Bool(false))
        .expect("IsHitTestVisible");
    send(&root, &mouse_move(50.0, 50.0));
    let entries = take_log();
    assert!(
        entries.iter().all(|e| e.label != 1),
        "IsHitTestVisible=false element receives nothing"
    );
    assert!(sequence(&entries).contains(&("Entered", 2)));
    assert!(sequence(&entries).contains(&("Moved", 2)));
}

#[test]
fn disabled_control_and_its_subtree_receive_nothing() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let grid = Grid::create();
    let behind = fixed_border(0.0, 0.0, 200.0, 200.0);
    support::append_child(&grid, &behind);

    let control = ContentControl::create();
    let front = fixed_border(20.0, 20.0, 100.0, 100.0);
    ContentControl::set_content(&control, Value::Object(front.clone())).expect("content");
    support::append_child(&grid, &control);
    root.set_content(&grid);
    root.layout().expect("layout");
    // ContentControl has no layout override; arrange its child at (20,20,100,100) directly.
    UIElement::measure(&front, SizeF { width: 100.0, height: 100.0 });
    UIElement::arrange(
        &front,
        RectF {
            x: 20.0,
            y: 20.0,
            width: 100.0,
            height: 100.0,
        },
    );

    attach_all(&front, 1);
    attach_all(&behind, 2);

    // Enabled first: the front Border is hit.
    send(&root, &mouse_move(50.0, 50.0));
    assert_eq!(
        sequence(&take_log()),
        vec![("Entered", 1), ("Moved", 1)],
        "the enabled Control's child is hit"
    );

    // Disable the Control: its subtree is skipped and the element behind is hit.
    control
        .set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false))
        .expect("IsEnabled");
    send(&root, &mouse_move(50.0, 50.0));
    let entries = take_log();
    assert!(entries.iter().all(|e| e.label != 1), "disabled subtree receives nothing");
    assert!(sequence(&entries).contains(&("Entered", 2)));
    assert!(sequence(&entries).contains(&("Moved", 2)));
}

#[test]
fn element_removed_while_over_receives_no_further_events() {
    let (root, grid, parent, child) = parent_child_borders();
    attach_all(&child, 1);
    attach_all(&parent, 2);
    attach_all(&grid, 3);

    send(&root, &mouse_move(50.0, 50.0));
    let _ = take_log();

    let children = Panel::children(&grid).expect("grid children");
    assert!(UIElementCollection::remove(&children, &Value::Object(parent.clone())));

    send(&root, &mouse_move(50.0, 50.0));
    let entries = take_log();
    assert!(
        entries.iter().all(|e| e.label != 1 && e.label != 2),
        "removed elements receive no events"
    );
    assert!(
        sequence(&entries).contains(&("Moved", 3)),
        "the next move recomputes the chain without panicking"
    );
}

#[test]
fn element_removed_mid_route_receives_no_further_events() {
    let (root, grid, _parent, child) = parent_child_borders();
    attach_all(&child, 1);
    UIElement::add_handler(&grid, POINTER_MOVED, remove_child_on_moved, label(3), None, false);

    // First move enters child + ancestors; the grid handler removes the parent (and child) mid-route.
    REMOVE_TARGET.with(|slot| {
        *slot.borrow_mut() = Some((grid.clone(), child.parent().expect("child has a parent")));
    });
    send(&root, &mouse_move(50.0, 50.0));
    let first = take_log();
    assert!(sequence(&first).contains(&("Moved", 1)));
    assert!(sequence(&first).contains(&("Moved", 3)));

    // The removed child receives no further events; the next move does not panic.
    send(&root, &mouse_move(50.0, 50.0));
    let entries = take_log();
    assert!(
        entries.iter().all(|e| e.label != 1),
        "an element removed mid-route receives no further events"
    );
    assert!(sequence(&entries).contains(&("Moved", 3)));
}

#[test]
fn handled_pressed_skips_ancestor_ordinary_handlers_and_returns_handled_true() {
    let (root, grid, parent, child) = parent_child_borders();
    UIElement::add_handler(&child, POINTER_PRESSED, on_pressed_and_handle, label(1), None, false);
    UIElement::add_handler(&parent, POINTER_PRESSED, on_pressed, label(2), None, false);
    UIElement::add_handler(&parent, POINTER_PRESSED, on_pressed, label(3), None, true);
    UIElement::add_handler(&grid, POINTER_PRESSED, on_pressed, label(4), None, false);

    let result = send(&root, &mouse_down(50.0, 50.0));
    assert!(result.handled, "window_input reports the event handled");
    let pressed: Vec<(&'static str, usize)> = take_log()
        .into_iter()
        .filter(|e| e.event == "Pressed")
        .map(|e| (e.event, e.label))
        .collect();
    assert_eq!(
        pressed,
        vec![("Pressed", 1), ("Pressed", 3)],
        "Handled stops ordinary handlers further up; handledEventsToo still runs"
    );
}

#[test]
fn nested_window_input_runs_after_current_event_completes_in_order() {
    let (root, _grid, col1, col2) = two_columns();
    UIElement::add_handler(&col1, POINTER_PRESSED, scripted_pressed, label(1), None, false);
    UIElement::add_handler(&col1, POINTER_PRESSED, scripted_pressed, label(2), None, false);
    UIElement::add_handler(&col2, POINTER_PRESSED, scripted_pressed, label(3), None, false);

    NESTED.with(|slot| {
        let nested = support::pointer_event(
            InputKind::PointerDown,
            2,
            PointerDeviceKind::Mouse,
            150.0,
            100.0,
            TS,
        )
        .with_flags(
            UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY | UNO_INPUT_FLAG_LEFT_BUTTON,
        );
        *slot.borrow_mut() = Some((root.content_root(), nested));
    });

    send(&root, &mouse_down(50.0, 100.0));
    assert_eq!(
        take_string_log(),
        vec!["outer-start", "outer-end", "outer-second", "nested"],
        "the nested event is dispatched after the outer event's handlers complete"
    );
}

#[test]
fn two_touch_pointers_are_routed_independently_by_pointer_id() {
    let (root, grid, col1, col2) = two_columns();
    attach_all(&col1, 1);
    attach_all(&col2, 2);
    attach_all(&grid, 3);

    send(&root, &touch_event(InputKind::PointerDown, 10, 50.0, 100.0, true));
    send(&root, &touch_event(InputKind::PointerDown, 11, 150.0, 100.0, true));
    let _ = take_log();

    send(&root, &touch_event(InputKind::PointerMove, 10, 60.0, 100.0, true));
    send(&root, &touch_event(InputKind::PointerMove, 11, 160.0, 100.0, true));

    let entries = take_log();
    let col1_entries: Vec<&Entry> = entries.iter().filter(|e| e.label == 1).collect();
    let col2_entries: Vec<&Entry> = entries.iter().filter(|e| e.label == 2).collect();
    assert!(!col1_entries.is_empty() && col1_entries.iter().all(|e| e.pointer_id == 10));
    assert!(!col2_entries.is_empty() && col2_entries.iter().all(|e| e.pointer_id == 11));

    let _ = take_log();
    send(&root, &touch_event(InputKind::PointerUp, 10, 60.0, 100.0, false));
    let up_entries = take_log();
    assert!(up_entries.iter().filter(|e| e.label == 1).all(|e| e.pointer_id == 10));
    assert!(up_entries.iter().filter(|e| e.label == 2).all(|e| e.pointer_id == 11));
    assert!(up_entries.iter().filter(|e| e.label == 2).count() == 0);
}

#[test]
fn resize_scale_activation_and_host_window_update_root_state() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let content_root = root.content_root();

    let resize = InputEvent::new(InputKind::Resize, 1).with_size(800.0, 600.0);
    send(&root, &resize);
    assert_eq!(
        content_root.size(),
        SizeF {
            width: 800.0,
            height: 600.0
        }
    );

    let scale = InputEvent::new(InputKind::ScaleChanged, 2).with_scale(1.5);
    send(&root, &scale);
    assert_eq!(content_root.rasterization_scale(), 1.5);

    assert!(!content_root.is_activated());
    send(&root, &InputEvent::new(InputKind::Activated, 3));
    assert!(content_root.is_activated());
    send(&root, &InputEvent::new(InputKind::Deactivated, 4));
    assert!(!content_root.is_activated());

    content_root.set_host_window(7);
    assert_eq!(content_root.host_window(), 7);

    // Key kinds are unhandled until plans 05-13/05-14 claim them.
    let key = send(&root, &InputEvent::new(InputKind::KeyDown, 5).with_key(13, 0, 0));
    assert!(!key.handled);
}

// ---- Task 3: ported Uno Given_InputManager pointer tests ----

/// Given_InputManager.cs `Verify_Initialized`: a content root's input manager is initialized
/// and accepts a validated pointer event.
#[test]
fn verify_initialized() {
    let root = support::TestRoot::new(
        SizeF {
            width: 100.0,
            height: 100.0,
        },
        1.0,
    );
    let event = support::pointer_event(InputKind::PointerMove, 1, PointerDeviceKind::Mouse, 10.0, 10.0, TS)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE);
    let result = window_input(&root.content_root(), &event).expect("input manager initialized");
    assert_eq!(result, InputResult::default());
}

/// Given_InputManager.cs `When_VisibilityChangesWhileDispatching_Then_RecomputeOriginalSource`:
/// a finger drags from col1 to col2; col1's PointerExited collapses col2 before col2's
/// PointerEntered would be raised, so col2 must not receive PointerEntered.
#[test]
fn when_visibility_changes_while_dispatching_then_recompute_original_source() {
    let (root, _grid, col1, col2) = two_columns();
    COLLAPSE_ON_EXIT.with(|slot| *slot.borrow_mut() = Some(col2.clone()));
    ENTERED_WHILE_COLLAPSING.with(|flag| flag.set(false));
    UIElement::add_handler(&col1, POINTER_EXITED, collapse_other_on_exit, std::ptr::null_mut(), None, false);
    UIElement::add_handler(&col2, POINTER_ENTERED, mark_entered_while_collapsing, std::ptr::null_mut(), None, false);

    // Uno InputInjectorExtensions.Drag(press -> 10 intermediate steps + final -> release).
    send(&root, &touch_event(InputKind::PointerDown, 42, 50.0, 100.0, true));
    let steps = 11.0;
    for step in 1..=11 {
        let x = 50.0 + (step as f64) * ((150.0 - 50.0) / steps);
        send(&root, &touch_event(InputKind::PointerMove, 42, x, 100.0, true));
    }
    send(&root, &touch_event(InputKind::PointerUp, 42, 150.0, 100.0, false));

    assert_eq!(
        col2.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)),
        Value::Enum(1),
        "col2 was collapsed when the pointer left col1"
    );
    assert!(
        !ENTERED_WHILE_COLLAPSING.with(Cell::get),
        "the pointer must not be dispatched to col2 once it is collapsed"
    );
}

/// Given_InputManager.cs `When_ReleaseOnSibling_Then_GetLeave`: a finger presses col1, moves
/// slightly, then releases over col2; col1 must receive PointerExited as part of the release.
#[test]
fn when_release_on_sibling_then_get_leave() {
    let (root, _grid, col1, _col2) = two_columns();
    FLAG.with(|flag| flag.set(false));
    UIElement::add_handler(&col1, POINTER_EXITED, set_flag, std::ptr::null_mut(), None, false);

    send(&root, &touch_event(InputKind::PointerDown, 42, 50.0, 100.0, true));
    send(&root, &touch_event(InputKind::PointerMove, 42, 51.0, 101.0, true));
    send(&root, &touch_event(InputKind::PointerUp, 42, 150.0, 100.0, false));

    assert!(
        FLAG.with(Cell::get),
        "PointerExited must be raised on col1 as part of the touch release"
    );
}
