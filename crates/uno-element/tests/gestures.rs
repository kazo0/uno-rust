//! Gesture routed-event tests (TREE-05): code-built trees driven through `window_input` with
//! pump time through `TestRoot::pump_at` (D-02, D-12, D-17).
//!
//! Written from WinUI `InputServices.cpp` (gesture raising order) and Uno
//! `UIElement.Pointers.cs` (`RaiseTappedAfterPointerReleased`, `OnRecognizer*`); the Uno
//! `Given_UIElement.GestureEventOrder`, `Given_UIElement.RightTappedUnhandled` and
//! `Given_Border` gesture tests are ported at the end.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    Border, Button, ContentControl, ContextRequestedEventArgs, Control, ControlTemplate,
    EventIndex, FocusManager, FocusState, HoldingRoutedEventArgs, HoldingState,
    PointerRoutedEventArgs, RightTappedRoutedEventArgs, RoutedEventArgs, ScrollContentPresenter,
    StackPanel, TappedRoutedEventArgs, TemplateContext, TemplateFactory, UIElement, window_input,
};
use uno_element::scrolling::ScrollViewer;
use uno_element::text_editing::TextBox;
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_UIELEMENT_CONTEXTREQUESTED, EVENT_UIELEMENT_DOUBLETAPPED, EVENT_UIELEMENT_HOLDING,
    EVENT_UIELEMENT_POINTERCAPTURELOST, EVENT_UIELEMENT_POINTEREXITED,
    EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED, EVENT_UIELEMENT_RIGHTTAPPED,
    EVENT_UIELEMENT_TAPPED, PROP_BORDER_BACKGROUND,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_UIELEMENT_ISDOUBLETAPENABLED,
    PROP_UIELEMENT_ISHOLDINGENABLED, PROP_UIELEMENT_ISRIGHTTAPENABLED, PROP_UIELEMENT_ISTABSTOP,
    PROP_UIELEMENT_ISTAPENABLED, TYPE_TEXTBOX,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_types::SizeF;

const POINTER_PRESSED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERPRESSED);
const POINTER_RELEASED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERRELEASED);
const POINTER_EXITED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTEREXITED);
const POINTER_CAPTURE_LOST: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERCAPTURELOST);
const TAPPED: EventIndex = EventIndex(EVENT_UIELEMENT_TAPPED);
const DOUBLE_TAPPED: EventIndex = EventIndex(EVENT_UIELEMENT_DOUBLETAPPED);
const RIGHT_TAPPED: EventIndex = EventIndex(EVENT_UIELEMENT_RIGHTTAPPED);
const HOLDING: EventIndex = EventIndex(EVENT_UIELEMENT_HOLDING);
const CONTEXT_REQUESTED: EventIndex = EventIndex(EVENT_UIELEMENT_CONTEXTREQUESTED);

const MS: u64 = 1_000_000;

thread_local! {
    static LOG: RefCell<Vec<(&'static str, usize)>> = const { RefCell::new(Vec::new()) };
    static SOURCES: RefCell<Vec<(usize, usize)>> = const { RefCell::new(Vec::new()) };
    static HOLDING_STATES: RefCell<Vec<HoldingState>> = const { RefCell::new(Vec::new()) };
    static CAPTURE_TARGET: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static FOCUS_TARGET: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

fn take_log() -> Vec<(&'static str, usize)> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn clear_state() {
    let _ = take_log();
    SOURCES.with(|s| s.borrow_mut().clear());
    HOLDING_STATES.with(|s| s.borrow_mut().clear());
}

fn record(name: &'static str, ctx: *mut c_void) {
    LOG.with(|log| log.borrow_mut().push((name, ctx as usize)));
}

fn label(n: usize) -> *mut c_void {
    n as *mut c_void
}

fn addr(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

// ---- recorders ----

extern "C" fn on_pressed(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    record("pressed", ctx);
}

extern "C" fn on_released(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    record("released", ctx);
}

extern "C" fn on_exited(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    record("exited", ctx);
}

extern "C" fn on_capture_lost(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    record("capture_lost", ctx);
}

extern "C" fn on_tapped(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    assert!(args.payload::<TappedRoutedEventArgs>().is_some(), "Tapped args payload");
    record("tapped", ctx);
}

extern "C" fn on_double_tapped(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    assert!(
        args.payload::<TappedRoutedEventArgs>().is_none(),
        "DoubleTapped does not reuse the Tapped payload"
    );
    record("double_tapped", ctx);
}

extern "C" fn on_right_tapped(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    assert!(
        args.payload::<RightTappedRoutedEventArgs>().is_some(),
        "RightTapped args payload"
    );
    record("right_tapped", ctx);
}

extern "C" fn on_context_requested(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    assert!(
        args.payload::<ContextRequestedEventArgs>().is_some(),
        "ContextRequested args payload"
    );
    record("context_requested", ctx);
}

/// Takes the element under the pointer out of its Border.
extern "C" fn on_context_requested_remove_hit(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    record("context_requested", ctx);
    let hit = args.original_source().expect("the hit element");
    Border::set_child(&hit.parent().expect("its Border"), None).expect("remove the child");
}

extern "C" fn on_holding(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let holding = args
        .payload::<HoldingRoutedEventArgs>()
        .expect("Holding args payload");
    HOLDING_STATES.with(|states| states.borrow_mut().push(holding.holding_state()));
    let name = match holding.holding_state() {
        HoldingState::Started => "holding_started",
        HoldingState::Completed => "holding_completed",
        HoldingState::Canceled => "holding_canceled",
    };
    record(name, ctx);
}

extern "C" fn on_tapped_source(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let source = args
        .original_source()
        .map(|s| addr(s))
        .unwrap_or(0);
    SOURCES.with(|s| s.borrow_mut().push((addr(sender), source)));
    record("tapped", std::ptr::null_mut());
}

extern "C" fn on_tapped_handle(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    record("tapped_handled", ctx);
    args.set_handled(true);
}

extern "C" fn on_tapped_handled_too(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    record("tapped_handled_too", ctx);
}

extern "C" fn on_pressed_capture(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let pointer = args
        .payload::<PointerRoutedEventArgs>()
        .expect("PointerRoutedEventArgs payload")
        .pointer();
    if let Some(target) = CAPTURE_TARGET.with(|t| t.borrow().clone()) {
        assert!(UIElement::capture_pointer(&target, &pointer), "capture on press");
    }
}

/// Moves the focus, and logs whether a TextBox had it before.
extern "C" fn on_tapped_focus_target(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let target = FOCUS_TARGET.with(|t| t.borrow().clone()).expect("focus target");
    let xaml_root = UIElement::xaml_root(&target).expect("XamlRoot");
    let focused = FocusManager::get_focused_element(&xaml_root);
    let in_field = focused.is_some_and(|element| element.type_index() == TypeIndex(TYPE_TEXTBOX));
    record(if in_field { "tapped_with_field_focused" } else { "tapped" }, ctx);
    assert!(UIElement::focus(&target, FocusState::Programmatic), "focus");
}

// ---- trees and input ----

fn set_background(element: &DependencyObject) {
    element
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(SolidColorBrush::create()),
        )
        .expect("background");
}

fn set_bool(element: &DependencyObject, property: u32, value: bool) {
    element
        .set_value(PropertyIndex(property), Value::Bool(value))
        .expect("bool property");
}

fn border_at(x: f64, y: f64, width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    set_background(&border);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_thickness(
        &border,
        PROP_FRAMEWORKELEMENT_MARGIN,
        uno_types::Thickness {
            left: x,
            top: y,
            right: 0.0,
            bottom: 0.0,
        },
    );
    border
}

fn root_of(border: &Strong<DependencyObject>) -> support::TestRoot {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    root.set_content(border);
    root.layout().expect("layout");
    root
}

fn full_border() -> Strong<DependencyObject> {
    let border = Border::create();
    set_background(&border);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    border
}

/// A root Border with a child Border (100x100 at 20,20); the child's center is (70,70).
fn parent_with_child() -> (
    support::TestRoot,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let parent = full_border();
    let child = border_at(20.0, 20.0, 100.0, 100.0);
    Border::set_child(&parent, Some(&child)).expect("child Border");
    let root = root_of(&parent);
    (root, parent, child)
}

/// Uno `CreateTree`: outer Border > owner Border (margin 10) > inner Border (margin 10);
/// inner is 160x160 at (20,20), center (100,100).
fn outer_owner_inner() -> (
    support::TestRoot,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let outer = full_border();
    let owner = border_at(10.0, 10.0, 180.0, 180.0);
    let inner = border_at(10.0, 10.0, 160.0, 160.0);
    Border::set_child(&owner, Some(&inner)).expect("inner");
    Border::set_child(&outer, Some(&owner)).expect("owner");
    let root = root_of(&outer);
    (root, outer, owner, inner)
}

fn hit_recipe(_: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    set_background(&root);
    root
}

fn scroll_viewer_recipe(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    let presenter = ScrollContentPresenter::create();
    cx.register_name("ScrollContentPresenter", &presenter).expect("name");
    Border::set_child(&root, Some(&presenter)).expect("presenter");
    root
}

fn templated(
    control: Strong<DependencyObject>,
    recipe: fn(&mut TemplateContext) -> Strong<DependencyObject>,
) -> Strong<DependencyObject> {
    let template = ControlTemplate::create_for_target(control.type_index(), TemplateFactory::new(recipe));
    Control::set_template(&control, Some(&template)).expect("Template");
    control
}

fn touch(kind: InputKind, x: f64, y: f64, ts_ns: u64) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if kind == InputKind::PointerDown || kind == InputKind::PointerMove {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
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

fn mouse(kind: InputKind, x: f64, y: f64, ts_ns: u64) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if kind == InputKind::PointerDown || kind == InputKind::PointerMove {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    InputEvent::new(kind, ts_ns)
        .with_pointer(1, PointerDeviceKind::Mouse, x, y)
        .with_flags(flags)
}

fn mouse_right(kind: InputKind, x: f64, y: f64, ts_ns: u64) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if kind == InputKind::PointerDown {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_RIGHT_BUTTON;
    }
    InputEvent::new(kind, ts_ns)
        .with_pointer(1, PointerDeviceKind::Mouse, x, y)
        .with_flags(flags)
}

fn send(root: &support::TestRoot, event: &InputEvent<'_>) {
    window_input(&root.content_root(), event).expect("valid input event");
}

fn mouse_tap(root: &support::TestRoot, x: f64, y: f64, ts_ns: u64) {
    send(root, &mouse(InputKind::PointerDown, x, y, ts_ns));
    send(root, &mouse(InputKind::PointerUp, x, y, ts_ns + MS));
}

fn touch_tap(root: &support::TestRoot, x: f64, y: f64, ts_ns: u64) {
    send(root, &touch(InputKind::PointerDown, x, y, ts_ns));
    send(root, &touch(InputKind::PointerUp, x, y, ts_ns + MS));
}

fn attach_all(element: &Strong<DependencyObject>, tag: usize) {
    UIElement::add_handler(element, POINTER_PRESSED, on_pressed, label(tag), None, false);
    UIElement::add_handler(element, POINTER_RELEASED, on_released, label(tag), None, false);
    UIElement::add_handler(element, POINTER_EXITED, on_exited, label(tag), None, false);
    attach_gestures(element, tag);
}

fn attach_gestures(element: &Strong<DependencyObject>, tag: usize) {
    UIElement::add_handler(element, TAPPED, on_tapped, label(tag), None, false);
    UIElement::add_handler(element, DOUBLE_TAPPED, on_double_tapped, label(tag), None, false);
    UIElement::add_handler(element, RIGHT_TAPPED, on_right_tapped, label(tag), None, false);
    UIElement::add_handler(element, HOLDING, on_holding, label(tag), None, false);
}

fn attach_tap_trio(element: &Strong<DependencyObject>, tag: usize) {
    UIElement::add_handler(element, POINTER_PRESSED, on_pressed, label(tag), None, false);
    UIElement::add_handler(element, POINTER_RELEASED, on_released, label(tag), None, false);
    UIElement::add_handler(element, TAPPED, on_tapped, label(tag), None, false);
}

// ---- Task 1 tracer ----

#[test]
fn tracer_finger_tap_records_pressed_released_tapped_in_order() {
    clear_state();
    let border = full_border();
    let root = root_of(&border);
    attach_tap_trio(&border, 1);
    send(&root, &touch(InputKind::PointerDown, 50.0, 50.0, 0));
    send(&root, &touch(InputKind::PointerUp, 50.0, 50.0, MS));
    assert_eq!(
        take_log(),
        vec![("pressed", 1), ("released", 1), ("tapped", 1)]
    );
}

#[test]
fn tracer_finger_drag_past_tap_slop_raises_no_tapped() {
    clear_state();
    let border = full_border();
    let root = root_of(&border);
    attach_tap_trio(&border, 1);
    send(&root, &touch(InputKind::PointerDown, 50.0, 50.0, 0));
    send(&root, &touch(InputKind::PointerMove, 80.0, 50.0, MS));
    send(&root, &touch(InputKind::PointerUp, 80.0, 50.0, 2 * MS));
    assert_eq!(take_log(), vec![("pressed", 1), ("released", 1)]);
}

// ---- Task 2 behaviours ----

#[test]
fn two_quick_taps_raise_tapped_then_double_tapped_bubbling() {
    clear_state();
    let (root, parent, child) = parent_with_child();
    attach_all(&child, 1);
    attach_all(&parent, 2);

    mouse_tap(&root, 70.0, 70.0, 0);
    mouse_tap(&root, 70.0, 70.0, 100 * MS);

    assert_eq!(
        take_log(),
        vec![
            ("pressed", 1),
            ("pressed", 2),
            ("released", 1),
            ("released", 2),
            ("tapped", 1),
            ("tapped", 2),
            ("pressed", 1),
            ("pressed", 2),
            ("double_tapped", 1),
            ("double_tapped", 2),
            ("released", 1),
            ("released", 2),
        ],
        "first tap raises Tapped (bubbled), second tap raises DoubleTapped (bubbled)"
    );
}

#[test]
fn is_double_tap_enabled_false_raises_two_tapped_and_no_double_tapped() {
    clear_state();
    let border = full_border();
    set_bool(&border, PROP_UIELEMENT_ISDOUBLETAPENABLED, false);
    let root = root_of(&border);
    attach_all(&border, 1);

    mouse_tap(&root, 50.0, 50.0, 0);
    mouse_tap(&root, 50.0, 50.0, 100 * MS);

    let log = take_log();
    let tapped = log.iter().filter(|(e, _)| *e == "tapped").count();
    let double_tapped = log.iter().filter(|(e, _)| *e == "double_tapped").count();
    assert_eq!(tapped, 2, "two taps raise two Tapped");
    assert_eq!(double_tapped, 0, "no DoubleTapped when IsDoubleTapEnabled is false");
}

#[test]
fn mouse_right_click_raises_right_tapped_and_no_tapped() {
    clear_state();
    let border = full_border();
    let root = root_of(&border);
    attach_all(&border, 1);

    send(&root, &mouse_right(InputKind::PointerDown, 50.0, 50.0, 0));
    send(&root, &mouse_right(InputKind::PointerUp, 50.0, 50.0, MS));

    let log = take_log();
    assert!(log.contains(&("right_tapped", 1)), "RightTapped raised: {log:?}");
    assert!(!log.iter().any(|(e, _)| *e == "tapped"), "no Tapped on a right click: {log:?}");
}

#[test]
fn is_right_tap_enabled_false_raises_nothing_on_right_click() {
    clear_state();
    let border = full_border();
    set_bool(&border, PROP_UIELEMENT_ISRIGHTTAPENABLED, false);
    let root = root_of(&border);
    attach_gestures(&border, 1);

    send(&root, &mouse_right(InputKind::PointerDown, 50.0, 50.0, 0));
    send(&root, &mouse_right(InputKind::PointerUp, 50.0, 50.0, MS));

    assert!(take_log().is_empty(), "a disabled right tap raises nothing");
}

#[test]
fn touch_hold_past_800ms_raises_holding_started_then_completed_and_right_tapped() {
    clear_state();
    let border = full_border();
    let root = root_of(&border);
    attach_all(&border, 1);

    send(&root, &touch(InputKind::PointerDown, 50.0, 50.0, 0));
    // The holding timer fires at 800 ms of pump time; the notify work item runs on the next pump.
    root.pump_at(800 * MS);
    root.pump_at(800 * MS);
    send(&root, &touch(InputKind::PointerUp, 50.0, 50.0, 900 * MS));

    assert_eq!(
        take_log(),
        vec![
            ("pressed", 1),
            ("holding_started", 1),
            ("released", 1),
            ("holding_completed", 1),
            ("right_tapped", 1),
            ("exited", 1),
        ],
        "Holding Started after 800 ms of pump time; release raises Completed then RightTapped"
    );
}

#[test]
fn is_holding_enabled_false_raises_no_holding() {
    clear_state();
    let border = full_border();
    set_bool(&border, PROP_UIELEMENT_ISHOLDINGENABLED, false);
    let root = root_of(&border);
    attach_all(&border, 1);

    send(&root, &touch(InputKind::PointerDown, 50.0, 50.0, 0));
    root.pump_at(800 * MS);
    root.pump_at(800 * MS);
    send(&root, &touch(InputKind::PointerUp, 50.0, 50.0, 100 * MS));

    let log = take_log();
    assert!(
        !log.iter().any(|(e, _)| e.starts_with("holding")),
        "no Holding when IsHoldingEnabled is false: {log:?}"
    );
    assert!(log.contains(&("tapped", 1)), "a short tap still raises Tapped: {log:?}");
}

#[test]
fn child_and_parent_tap_enabled_raise_one_tapped_bubbled_with_child_original_source() {
    clear_state();
    let (root, parent, child) = parent_with_child();
    UIElement::add_handler(&child, TAPPED, on_tapped_source, std::ptr::null_mut(), None, false);
    UIElement::add_handler(&parent, TAPPED, on_tapped_source, std::ptr::null_mut(), None, false);

    touch_tap(&root, 70.0, 70.0, 0);

    let sources = SOURCES.with(|s| std::mem::take(&mut *s.borrow_mut()));
    assert_eq!(
        sources,
        vec![(addr(&child), addr(&child)), (addr(&parent), addr(&child))],
        "one Tapped raised from the child and bubbled; the parent sees it once with OriginalSource the child"
    );
}

#[test]
fn child_handled_tapped_skips_parent_ordinary_handler() {
    clear_state();
    let (root, parent, child) = parent_with_child();
    UIElement::add_handler(&child, TAPPED, on_tapped_handle, label(1), None, false);
    UIElement::add_handler(&parent, TAPPED, on_tapped, label(2), None, false);
    UIElement::add_handler(&parent, TAPPED, on_tapped_handled_too, label(3), None, true);

    touch_tap(&root, 70.0, 70.0, 0);

    assert_eq!(
        take_log(),
        vec![("tapped_handled", 1), ("tapped_handled_too", 3)],
        "Handled skips the parent's ordinary handler; handledEventsToo still runs"
    );
}

#[test]
fn collapsed_element_between_press_and_release_raises_no_gesture() {
    clear_state();
    let border = full_border();
    let root = root_of(&border);
    attach_all(&border, 1);

    send(&root, &touch(InputKind::PointerDown, 50.0, 50.0, 0));
    support::set_visibility(&border, false);
    send(&root, &touch(InputKind::PointerUp, 50.0, 50.0, MS));

    let log = take_log();
    assert!(
        !log.iter().any(|(e, _)| *e == "tapped" || *e == "double_tapped" || *e == "right_tapped"),
        "no gesture raised on a collapsed element: {log:?}"
    );
}

#[test]
fn is_tap_enabled_false_raises_no_tapped() {
    clear_state();
    let border = full_border();
    set_bool(&border, PROP_UIELEMENT_ISTAPENABLED, false);
    let root = root_of(&border);
    attach_gestures(&border, 1);

    touch_tap(&root, 50.0, 50.0, 0);

    assert!(
        !take_log().iter().any(|(e, _)| *e == "tapped"),
        "a disabled tap is neither recognised nor raised"
    );
}

#[test]
fn double_tap_requires_second_tap_within_delay() {
    clear_state();
    let border = full_border();
    let root = root_of(&border);
    attach_all(&border, 1);

    mouse_tap(&root, 50.0, 50.0, 0);
    // The second down is 700 ms after the first up, beyond Uno's 500 ms multi-tap delay.
    mouse_tap(&root, 50.0, 50.0, 700 * MS);

    let log = take_log();
    assert_eq!(
        log.iter().filter(|(e, _)| *e == "tapped").count(),
        2,
        "two separate taps: {log:?}"
    );
    assert!(
        !log.iter().any(|(e, _)| *e == "double_tapped"),
        "no DoubleTapped past the multi-tap delay"
    );
}

thread_local! {
    static POSITION: RefCell<Option<(f64, f64)>> = const { RefCell::new(None) };
    static POSITION_TARGET: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

extern "C" fn on_tapped_position(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let tapped = args
        .payload::<TappedRoutedEventArgs>()
        .expect("Tapped args payload");
    let target = POSITION_TARGET.with(|t| t.borrow().clone());
    let position = tapped.get_position(target.as_ref());
    POSITION.with(|p| *p.borrow_mut() = Some((position.x, position.y)));
}

#[test]
fn tapped_position_maps_into_relative_element() {
    clear_state();
    let (root, _parent, child) = parent_with_child();
    POSITION_TARGET.with(|t| *t.borrow_mut() = Some(child.clone()));
    UIElement::add_handler(&child, TAPPED, on_tapped_position, std::ptr::null_mut(), None, false);

    touch_tap(&root, 70.0, 70.0, 0);

    let (x, y) = POSITION.with(|p| p.borrow().expect("Tapped raised"));
    assert!((x - 50.0).abs() < 0.001, "x in the child's local space: {x}");
    assert!((y - 50.0).abs() < 0.001, "y in the child's local space: {y}");
    POSITION_TARGET.with(|t| *t.borrow_mut() = None);
}

#[test]
fn pointer_cancel_while_holding_raises_holding_canceled() {
    clear_state();
    let border = full_border();
    let root = root_of(&border);
    attach_all(&border, 1);

    send(&root, &touch(InputKind::PointerDown, 50.0, 50.0, 0));
    root.pump_at(800 * MS);
    root.pump_at(800 * MS);
    send(&root, &touch(InputKind::PointerCancel, 50.0, 50.0, 900 * MS));

    assert_eq!(
        take_log(),
        vec![
            ("pressed", 1),
            ("holding_started", 1),
            ("holding_canceled", 1),
        ]
    );
}

// ---- Ported Uno tests ----

/// Uno `Given_UIElement.GestureEventOrder.When_Tapped_Then_Raised_After_PointerReleased_Bubbled`:
/// mouse and touch, tapped on the hit element or the owner; Tapped follows PointerReleased
/// bubbling to the root and, for touch, precedes PointerExited.
#[test]
fn when_tapped_then_raised_after_pointer_released_bubbled() {
    for device in [PointerDeviceKind::Mouse, PointerDeviceKind::Touch] {
        for tapped_on_hit in [false, true] {
            clear_state();
            let (root, outer, owner, inner) = outer_owner_inner();
            UIElement::add_handler(&inner, POINTER_RELEASED, on_released, label(1), None, false);
            UIElement::add_handler(&owner, POINTER_RELEASED, on_released, label(2), None, true);
            UIElement::add_handler(&outer, POINTER_RELEASED, on_released, label(3), None, true);
            let tapped_target = if tapped_on_hit { &inner } else { &owner };
            UIElement::add_handler(tapped_target, TAPPED, on_tapped, label(4), None, false);
            if device == PointerDeviceKind::Touch {
                UIElement::add_handler(&outer, POINTER_EXITED, on_exited, label(5), None, false);
            }

            match device {
                PointerDeviceKind::Mouse => mouse_tap(&root, 100.0, 100.0, 0),
                _ => touch_tap(&root, 100.0, 100.0, 0),
            }

            let mut expected = vec![("released", 1), ("released", 2), ("released", 3), ("tapped", 4)];
            if device == PointerDeviceKind::Touch {
                expected.push(("exited", 5));
            }
            assert_eq!(
                take_log(),
                expected,
                "Tapped must be raised after PointerReleased bubbled (device {device:?}, tapped_on_hit {tapped_on_hit})"
            );
        }
    }
}

/// Uno `Given_UIElement.GestureEventOrder.When_Tapped_With_Capture_Then_Raised_Before_PointerCaptureLost`.
#[test]
fn when_tapped_with_capture_then_raised_before_pointer_capture_lost() {
    for tapped_on_hit in [false, true] {
        clear_state();
        let (root, outer, owner, inner) = outer_owner_inner();
        CAPTURE_TARGET.with(|t| *t.borrow_mut() = Some(inner.clone()));
        UIElement::add_handler(&inner, POINTER_PRESSED, on_pressed_capture, std::ptr::null_mut(), None, false);
        UIElement::add_handler(&inner, POINTER_CAPTURE_LOST, on_capture_lost, label(1), None, false);
        UIElement::add_handler(&outer, POINTER_RELEASED, on_released, label(2), None, true);
        let tapped_target = if tapped_on_hit { &inner } else { &owner };
        UIElement::add_handler(tapped_target, TAPPED, on_tapped, label(3), None, false);

        mouse_tap(&root, 100.0, 100.0, 0);

        assert_eq!(
            take_log(),
            vec![("released", 2), ("tapped", 3), ("capture_lost", 1)],
            "the capture must be released only after the Tapped (tapped_on_hit {tapped_on_hit})"
        );
        CAPTURE_TARGET.with(|t| *t.borrow_mut() = None);
    }
}

/// Uno `Given_UIElement.GestureEventOrder.When_Tapped_Ancestor_Is_Not_Tapped_Twice`.
#[test]
fn when_tapped_ancestor_is_not_tapped_twice() {
    clear_state();
    let (root, outer, owner, inner) = outer_owner_inner();
    let _ = inner;
    UIElement::add_handler(&owner, TAPPED, on_tapped, label(1), None, false);
    UIElement::add_handler(&outer, TAPPED, on_tapped, label(2), None, false);

    mouse_tap(&root, 100.0, 100.0, 0);

    let log = take_log();
    assert_eq!(
        log.iter().filter(|(e, l)| *e == "tapped" && *l == 1).count(),
        1,
        "owner Tapped once"
    );
    assert_eq!(
        log.iter().filter(|(e, l)| *e == "tapped" && *l == 2).count(),
        1,
        "outer receives the bubbled Tapped once; its own recogniser does not raise it again"
    );
}

/// Uno `Given_UIElement.GestureEventOrder.When_RightTapped_Ancestor_Is_Not_RightTapped_Twice`.
#[test]
fn when_right_tapped_ancestor_is_not_right_tapped_twice() {
    clear_state();
    let (root, outer, owner, _inner) = outer_owner_inner();
    UIElement::add_handler(&owner, RIGHT_TAPPED, on_right_tapped, label(1), None, false);
    UIElement::add_handler(&outer, RIGHT_TAPPED, on_right_tapped, label(2), None, false);
    UIElement::add_handler(&outer, CONTEXT_REQUESTED, on_context_requested, label(2), None, false);

    send(&root, &mouse_right(InputKind::PointerDown, 100.0, 100.0, 0));
    send(&root, &mouse_right(InputKind::PointerUp, 100.0, 100.0, MS));

    let log = take_log();
    assert_eq!(
        log.iter().filter(|(e, l)| *e == "right_tapped" && *l == 1).count(),
        1,
        "owner RightTapped once"
    );
    assert_eq!(
        log.iter().filter(|(e, l)| *e == "right_tapped" && *l == 2).count(),
        1,
        "outer receives the bubbled RightTapped once"
    );
    assert_eq!(
        log.iter().filter(|(e, l)| *e == "context_requested" && *l == 2).count(),
        1,
        "a second RightTapped would request a second context menu"
    );
}

/// Uno `Given_UIElement.GestureEventOrder.When_RightTapped_Then_Raised_After_PointerReleased_Bubbled_And_Before_ContextRequested`.
#[test]
fn when_right_tapped_then_raised_after_pointer_released_bubbled_and_before_context_requested() {
    clear_state();
    let (root, outer, owner, _inner) = outer_owner_inner();
    UIElement::add_handler(&owner, POINTER_RELEASED, on_released, label(1), None, true);
    UIElement::add_handler(&outer, POINTER_RELEASED, on_released, label(2), None, true);
    UIElement::add_handler(&owner, RIGHT_TAPPED, on_right_tapped, label(3), None, false);
    UIElement::add_handler(&owner, CONTEXT_REQUESTED, on_context_requested, label(4), None, false);

    send(&root, &mouse_right(InputKind::PointerDown, 100.0, 100.0, 0));
    send(&root, &mouse_right(InputKind::PointerUp, 100.0, 100.0, MS));

    assert_eq!(
        take_log(),
        vec![("released", 1), ("released", 2), ("right_tapped", 3), ("context_requested", 4)],
        "RightTapped must be raised after PointerReleased has bubbled, then ContextRequested"
    );
}

/// Uno `Given_UIElement.GestureEventOrder.When_Touch_Held_Then_RightTapped_Raised_After_PointerReleased_Bubbled`.
#[test]
fn when_touch_held_then_right_tapped_raised_after_pointer_released_bubbled() {
    clear_state();
    let (root, outer, owner, _inner) = outer_owner_inner();
    UIElement::add_handler(&outer, POINTER_RELEASED, on_released, label(1), None, true);
    UIElement::add_handler(&owner, RIGHT_TAPPED, on_right_tapped, label(2), None, false);

    send(&root, &touch(InputKind::PointerDown, 100.0, 100.0, 0));
    // Injected time 1000 ms later: past the 800 ms holding delay, so the release is a right tap.
    send(&root, &touch(InputKind::PointerMove, 100.0, 100.0, 1000 * MS));
    send(&root, &touch(InputKind::PointerUp, 100.0, 100.0, 1001 * MS));

    assert_eq!(
        take_log(),
        vec![("released", 1), ("right_tapped", 2)],
        "RightTapped must be raised after PointerReleased has bubbled"
    );
}

/// Uno `Given_UIElement.GestureEventOrder.When_ContextRequested_Handler_Throws_Then_Release_Completes`.
/// A Rust handler cannot throw across the callback, so it takes the element under the pointer out
/// of the tree instead.
#[test]
fn when_context_requested_handler_throws_then_release_completes() {
    clear_state();
    let (root, _outer, owner, inner) = outer_owner_inner();
    let hit = border_at(0.0, 0.0, 160.0, 160.0);
    Border::set_child(&inner, Some(&hit)).expect("hit");
    root.layout().expect("layout");
    CAPTURE_TARGET.with(|t| *t.borrow_mut() = Some(inner.clone()));
    UIElement::add_handler(&inner, POINTER_PRESSED, on_pressed_capture, std::ptr::null_mut(), None, false);
    UIElement::add_handler(&inner, POINTER_CAPTURE_LOST, on_capture_lost, label(1), None, false);
    UIElement::add_handler(&owner, CONTEXT_REQUESTED, on_context_requested_remove_hit, label(2), None, false);

    send(&root, &mouse_right(InputKind::PointerDown, 100.0, 100.0, 0));
    send(&root, &mouse_right(InputKind::PointerUp, 100.0, 100.0, MS));

    assert_eq!(
        take_log(),
        vec![("context_requested", 2), ("capture_lost", 1)],
        "the capture must still be released after the ContextRequested handler"
    );
    assert!(UIElement::pointer_captures(&inner).is_empty(), "capture released");
    CAPTURE_TARGET.with(|t| *t.borrow_mut() = None);
}

/// Uno `Given_UIElement.GestureEventOrder.When_Tapped_Handler_Moves_Focus_Outside_ScrollViewer_ScrollViewer_Does_Not_Steal_It`.
/// The ScrollViewer takes the focus on the release and gives it to its first field. That must
/// come before the Tapped handler, or it takes the focus that the handler has just set.
#[test]
fn when_tapped_handler_moves_focus_outside_scroll_viewer_scroll_viewer_does_not_steal_it() {
    for tap in [mouse_tap, touch_tap] {
        clear_state();
        let first_field = templated(TextBox::create(), hit_recipe);
        let tappable_inner = full_border();
        support::set_f64(&tappable_inner, PROP_FRAMEWORKELEMENT_HEIGHT, 60.0);
        let tappable = Border::create();
        Border::set_child(&tappable, Some(&tappable_inner)).expect("tappable");
        let form = StackPanel::create();
        let page = StackPanel::create();
        let scroll_viewer = templated(ScrollViewer::create(), scroll_viewer_recipe);
        // The default style does this (ScrollViewer_themeresources.xaml).
        set_bool(&scroll_viewer, PROP_UIELEMENT_ISTABSTOP, false);
        ContentControl::set_content(&scroll_viewer, Value::Object(form.clone())).expect("content");
        let initial_focus = templated(Button::create(), hit_recipe);
        let focus_target = templated(Button::create(), hit_recipe);
        for control in [&first_field, &initial_focus, &focus_target] {
            support::set_f64(control, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
        }
        support::append_child(&form, &first_field);
        support::append_child(&form, &tappable);
        for child in [&initial_focus, &focus_target, &scroll_viewer] {
            support::append_child(&page, child);
        }
        FOCUS_TARGET.with(|t| *t.borrow_mut() = Some(focus_target.clone()));
        UIElement::add_handler(&tappable, TAPPED, on_tapped_focus_target, label(1), None, false);
        let root = root_of(&page);
        let focused = || FocusManager::get_focused_element(&root.content_root().xaml_root());

        assert!(UIElement::focus(&initial_focus, FocusState::Programmatic));
        assert!(focused().is_some_and(|element| element.ptr_eq(&initial_focus)));

        // Two 30 px Buttons and the 30 px field are above the tappable element.
        tap(&root, 100.0, 120.0, 0);
        support::drain_posted_work();
        assert_eq!(
            take_log(),
            vec![("tapped_with_field_focused", 1)],
            "the ScrollViewer has moved the focus to its first field before the handler runs"
        );
        assert!(
            focused().is_some_and(|element| element.ptr_eq(&focus_target)),
            "the focus set by the Tapped handler must win over the ScrollViewer"
        );
        FOCUS_TARGET.with(|t| *t.borrow_mut() = None);
    }
}

/// Uno `Given_Border.Nested_Element_Tapped` (Button translated to a code-built Border, D-17).
#[test]
fn nested_element_tapped() {
    clear_state();
    let (root, outer, child) = parent_with_child();
    UIElement::add_handler(&outer, TAPPED, on_tapped, label(1), None, false);
    UIElement::add_handler(&outer, RIGHT_TAPPED, on_right_tapped, label(2), None, false);
    // The child's RightTapped handler exists upstream (empty); a recogniser is enabled on the child.
    UIElement::add_handler(&child, RIGHT_TAPPED, on_right_tapped, label(3), None, false);

    mouse_tap(&root, 70.0, 70.0, 0);
    let log = take_log();
    assert_eq!(
        log.iter().filter(|(e, l)| *e == "tapped" && *l == 1).count(),
        1,
        "outer Tapped once after a left click"
    );
    assert!(!log.iter().any(|(e, _)| *e == "right_tapped"), "no RightTapped on a left click");

    send(&root, &mouse_right(InputKind::PointerDown, 70.0, 70.0, 100 * MS));
    send(&root, &mouse_right(InputKind::PointerUp, 70.0, 70.0, 101 * MS));
    let log = take_log();
    assert!(
        !log.iter().any(|(e, _)| *e == "tapped"),
        "no Tapped on a right click"
    );
    assert_eq!(
        log.iter().filter(|(e, l)| *e == "right_tapped" && *l == 2).count(),
        1,
        "outer RightTapped once after a right click"
    );
}

/// Uno `Given_Border.Parent_DoubleTapped_When_Child_Has_Tapped` (Button translated to a
/// code-built Border, D-17). The child's Tapped count is 1, the upstream comment's expected
/// value: a gesture is raised once per interaction along the bubbling route (see
/// `tracking/deviations/05-10-parent-double-tapped-child-taps.md`).
#[test]
fn parent_double_tapped_when_child_has_tapped() {
    clear_state();
    let (root, outer, child) = parent_with_child();
    UIElement::add_handler(&outer, DOUBLE_TAPPED, on_double_tapped, label(1), None, false);
    UIElement::add_handler(&child, TAPPED, on_tapped, label(2), None, false);

    mouse_tap(&root, 70.0, 70.0, 0);
    mouse_tap(&root, 70.0, 70.0, 100 * MS);

    let log = take_log();
    assert_eq!(
        log.iter().filter(|(e, l)| *e == "double_tapped" && *l == 1).count(),
        1,
        "outer DoubleTapped once"
    );
    assert_eq!(
        log.iter().filter(|(e, l)| *e == "tapped" && *l == 2).count(),
        1,
        "child Tapped once (upstream comment: it should be 1)"
    );
}
