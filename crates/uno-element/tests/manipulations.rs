//! Manipulation and inertia routed-event tests (TREE-05): code-built trees driven through
//! `window_input` with pump time through `TestRoot::pump_at` (D-02, D-12, D-17).

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::scrolling::ScrollViewer;
use uno_element::{
    Border, ContentControl, Control, ControlTemplate, EventIndex, Grid, ManipulationCompletedRoutedEventArgs, ManipulationDelta,
    ManipulationDeltaRoutedEventArgs, ManipulationInertiaStartingRoutedEventArgs,
    ManipulationStartedRoutedEventArgs, ManipulationStartingRoutedEventArgs, ManipulationVelocities,
    Panel, Pointer, Rectangle, RoutedEventArgs, ScrollContentPresenter, TemplateContext,
    TemplateFactory, UIElement, UIElementCollection, VisualTreeHelper, prepare_frame, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_PRIMARY,
};
use uno_host::services::{
    HOST_SERVICES_ABI_VERSION, HOST_SERVICES_V1_SIZE, HostServices, install,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_MANIPULATIONCOMPLETED, EVENT_UIELEMENT_MANIPULATIONDELTA,
    EVENT_UIELEMENT_MANIPULATIONINERTIASTARTING, EVENT_UIELEMENT_MANIPULATIONSTARTED,
    EVENT_UIELEMENT_MANIPULATIONSTARTING, EVENT_UIELEMENT_POINTEREXITED, PROP_BORDER_BACKGROUND,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_PANEL_BACKGROUND, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED,
    PROP_SCROLLVIEWER_ZOOMMODE, PROP_SHAPE_FILL, PROP_UIELEMENT_MANIPULATIONMODE,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_types::{SizeF, Thickness};

const MANIPULATION_STARTING: EventIndex = EventIndex(EVENT_UIELEMENT_MANIPULATIONSTARTING);
const MANIPULATION_STARTED: EventIndex = EventIndex(EVENT_UIELEMENT_MANIPULATIONSTARTED);
const MANIPULATION_DELTA: EventIndex = EventIndex(EVENT_UIELEMENT_MANIPULATIONDELTA);
const MANIPULATION_INERTIA_STARTING: EventIndex =
    EventIndex(EVENT_UIELEMENT_MANIPULATIONINERTIASTARTING);
const MANIPULATION_COMPLETED: EventIndex = EventIndex(EVENT_UIELEMENT_MANIPULATIONCOMPLETED);
const POINTER_EXITED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTEREXITED);

const MS: u64 = 1_000_000;
const FRAME_STEP: u64 = 40 * MS;

// ManipulationModes values.
const MODE_NONE: i64 = 0;
const MODE_TRANSLATE_X: i64 = 1;
const MODE_TRANSLATE_Y: i64 = 2;
const MODE_TRANSLATE_XY: i64 = 3;
const MODE_SCALE: i64 = 32;
const MODE_TRANSLATE_INERTIA: i64 = 64;
const MODE_SYSTEM: i64 = 65536;
const MODE_ALL: i64 = 65535;

#[derive(Clone, Debug, PartialEq)]
enum Event {
    Starting {
        position: (f64, f64),
        mode: u32,
    },
    Started {
        position: (f64, f64),
        cumulative: ManipulationDelta,
    },
    Delta {
        position: (f64, f64),
        delta: ManipulationDelta,
        cumulative: ManipulationDelta,
        velocities: ManipulationVelocities,
        is_inertial: bool,
    },
    InertiaStarting {
        delta: ManipulationDelta,
        cumulative: ManipulationDelta,
        velocities: ManipulationVelocities,
    },
    Completed {
        position: (f64, f64),
        cumulative: ManipulationDelta,
        velocities: ManipulationVelocities,
        is_inertial: bool,
    },
}

thread_local! {
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    static COMPLETE_ON_DELTA: Cell<bool> = const { Cell::new(false) };
    static DESIRED_DISPLACEMENT_FACTOR: Cell<f64> = const { Cell::new(0.0) };
    static DESIRED_DISPLACEMENT_SET: Cell<f64> = const { Cell::new(0.0) };
    static FRAME_REQUESTS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static EXITED: Cell<bool> = const { Cell::new(false) };
}

fn reset() {
    EVENTS.with(|e| e.borrow_mut().clear());
    COMPLETE_ON_DELTA.with(|c| c.set(false));
    DESIRED_DISPLACEMENT_FACTOR.with(|c| c.set(0.0));
    DESIRED_DISPLACEMENT_SET.with(|c| c.set(0.0));
    FRAME_REQUESTS.with(|f| f.borrow_mut().clear());
    EXITED.with(|e| e.set(false));
}

fn events() -> Vec<Event> {
    EVENTS.with(|e| e.borrow().clone())
}

fn point(position: uno_types::Point) -> (f64, f64) {
    (position.x, position.y)
}

extern "C" fn on_starting(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let args = args
        .payload::<ManipulationStartingRoutedEventArgs>()
        .expect("ManipulationStarting args payload");
    let event = Event::Starting {
        position: point(args.position()),
        mode: args.mode(),
    };
    EVENTS.with(|e| e.borrow_mut().push(event));
}

extern "C" fn on_started(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let args = args
        .payload::<ManipulationStartedRoutedEventArgs>()
        .expect("ManipulationStarted args payload");
    let event = Event::Started {
        position: point(args.position()),
        cumulative: args.cumulative(),
    };
    EVENTS.with(|e| e.borrow_mut().push(event));
}

extern "C" fn on_delta(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let event = {
        let args = args
            .payload::<ManipulationDeltaRoutedEventArgs>()
            .expect("ManipulationDelta args payload");
        Event::Delta {
            position: point(args.position()),
            delta: args.delta(),
            cumulative: args.cumulative(),
            velocities: args.velocities(),
            is_inertial: args.is_inertial(),
        }
    };
    EVENTS.with(|e| e.borrow_mut().push(event));
    if COMPLETE_ON_DELTA.with(Cell::get)
        && let Some(delta_args) = args.payload_mut::<ManipulationDeltaRoutedEventArgs>()
    {
        delta_args.complete();
    }
}

extern "C" fn on_inertia_starting(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let event = {
        let args = args
            .payload::<ManipulationInertiaStartingRoutedEventArgs>()
            .expect("ManipulationInertiaStarting args payload");
        Event::InertiaStarting {
            delta: args.delta(),
            cumulative: args.cumulative(),
            velocities: args.velocities(),
        }
    };
    EVENTS.with(|e| e.borrow_mut().push(event));
    let factor = DESIRED_DISPLACEMENT_FACTOR.with(Cell::get);
    if factor > 0.0
        && let Some(inertia_args) = args.payload_mut::<ManipulationInertiaStartingRoutedEventArgs>()
    {
        let velocities = inertia_args.velocities();
        let v0 = (velocities.linear.x.abs() + velocities.linear.y.abs()) / 2.0;
        let desired = factor * v0;
        inertia_args.set_desired_displacement(desired);
        DESIRED_DISPLACEMENT_SET.with(|d| d.set(desired));
    }
}

extern "C" fn on_completed(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let args = args
        .payload::<ManipulationCompletedRoutedEventArgs>()
        .expect("ManipulationCompleted args payload");
    let event = Event::Completed {
        position: point(args.position()),
        cumulative: args.cumulative(),
        velocities: args.velocities(),
        is_inertial: args.is_inertial(),
    };
    EVENTS.with(|e| e.borrow_mut().push(event));
}

extern "C" fn on_pointer_exited(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    EXITED.with(|e| e.set(true));
}

fn attach_manipulation(element: &Strong<DependencyObject>) {
    UIElement::add_handler(
        element,
        MANIPULATION_STARTING,
        on_starting,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        element,
        MANIPULATION_STARTED,
        on_started,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        element,
        MANIPULATION_DELTA,
        on_delta,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        element,
        MANIPULATION_INERTIA_STARTING,
        on_inertia_starting,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        element,
        MANIPULATION_COMPLETED,
        on_completed,
        std::ptr::null_mut(),
        None,
        false,
    );
}

extern "C" fn on_request_frame(_ctx: *mut c_void, window: u64) {
    FRAME_REQUESTS.with(|f| f.borrow_mut().push(window));
}

fn install_frame_recorder() {
    let table = HostServices {
        size: HOST_SERVICES_V1_SIZE,
        abi_version: HOST_SERVICES_ABI_VERSION,
        ctx: std::ptr::null_mut(),
        request_frame: Some(on_request_frame),
        set_cursor: None,
        set_pointer_capture: None,
        set_ime_state: None,
        get_hover_time_ms: None,
        ..HostServices::EMPTY
    };
    install(table).expect("install host services");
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
        Thickness {
            left: x,
            top: y,
            right: 0.0,
            bottom: 0.0,
        },
    );
    border
}

fn set_mode(element: &DependencyObject, mode: i64) {
    support::set_enum(element, PROP_UIELEMENT_MANIPULATIONMODE, mode);
}

/// A 200x200 Border at the window origin with `mode`, as the root visual.
fn manip_root(mode: i64) -> (support::TestRoot, Strong<DependencyObject>) {
    let root = support::TestRoot::new(
        SizeF {
            width: 300.0,
            height: 300.0,
        },
        1.0,
    );
    let border = border_at(0.0, 0.0, 200.0, 200.0);
    set_mode(&border, mode);
    attach_manipulation(&border);
    root.set_content(&border);
    root.layout().expect("layout");
    (root, border)
}

/// Root Grid 300x300 > parent Border at (20,20) 200x200 > element Border 100x100 at its origin.
/// The element's parent is at (20,20), so parent-space coordinates differ from window ones.
fn manip_in_parent(
    mode: i64,
) -> (
    support::TestRoot,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let root = support::TestRoot::new(
        SizeF {
            width: 300.0,
            height: 300.0,
        },
        1.0,
    );
    let grid = Grid::create();
    set_panel_background(&grid);
    let parent = border_at(20.0, 20.0, 200.0, 200.0);
    let element = border_at(0.0, 0.0, 100.0, 100.0);
    set_mode(&element, mode);
    Border::set_child(&parent, Some(&element)).expect("element");
    support::append_child(&grid, &parent);
    attach_manipulation(&element);
    root.set_content(&grid);
    root.layout().expect("layout");
    (root, parent, element)
}

fn touch(id: u32, kind: InputKind, x: f64, y: f64, ts_ns: u64) -> InputEvent<'static> {
    // Only the first finger is the primary pointer.
    let primary = if ![2, 43, 102].contains(&id) { UNO_INPUT_FLAG_PRIMARY } else { 0 };
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | primary;
    if kind == InputKind::PointerDown || kind == InputKind::PointerMove {
        flags |= UNO_INPUT_FLAG_IN_CONTACT;
    }
    let event = InputEvent::new(kind, ts_ns)
        .with_pointer(id, PointerDeviceKind::Touch, x, y)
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

fn drag(root: &support::TestRoot, id: u32, from: (f64, f64), to: (f64, f64), ts_ns: u64) {
    send(root, &touch(id, InputKind::PointerDown, from.0, from.1, ts_ns));
    send(
        root,
        &touch(id, InputKind::PointerMove, to.0, to.1, ts_ns + 8 * MS),
    );
    send(
        root,
        &touch(id, InputKind::PointerUp, to.0, to.1, ts_ns + 16 * MS),
    );
}

/// A fast horizontal flick: down at (50,50), ten 2.5 px moves 1 ms apart, release at 11 ms.
fn flick(root: &support::TestRoot, id: u32) {
    send(root, &touch(id, InputKind::PointerDown, 50.0, 50.0, 0));
    for step in 1..=10u64 {
        send(
            root,
            &touch(
                id,
                InputKind::PointerMove,
                50.0 + 2.5 * step as f64,
                50.0,
                step * MS,
            ),
        );
    }
    send(root, &touch(id, InputKind::PointerUp, 75.0, 50.0, 11 * MS));
}

/// A fast diagonal flick with equal x and y velocity (vx = vy = 2.5 px/ms).
fn diagonal_flick(root: &support::TestRoot, id: u32) {
    send(root, &touch(id, InputKind::PointerDown, 50.0, 50.0, 0));
    for step in 1..=10u64 {
        send(
            root,
            &touch(
                id,
                InputKind::PointerMove,
                50.0 + 2.5 * step as f64,
                50.0 + 2.5 * step as f64,
                step * MS,
            ),
        );
    }
    send(root, &touch(id, InputKind::PointerUp, 75.0, 75.0, 11 * MS));
}

fn translation(x: f64, y: f64) -> ManipulationDelta {
    ManipulationDelta {
        translation: uno_types::Point { x, y },
        rotation: 0.0,
        scale: 1.0,
        expansion: 0.0,
    }
}

fn pump_until_completed(root: &support::TestRoot, max_pumps: usize) -> bool {
    let mut t = FRAME_STEP;
    for _ in 0..max_pumps {
        root.pump_at(t);
        t += FRAME_STEP;
        if events()
            .iter()
            .any(|event| matches!(event, Event::Completed { .. }))
        {
            return true;
        }
    }
    false
}

// ---- behaviours ----

#[test]
fn manipulation_translate_xy_touch_drag_raises_started_deltas_completed_with_cumulative_50() {
    reset();
    let (root, _parent, _element) = manip_in_parent(MODE_TRANSLATE_XY);

    // Two moves: the first crosses the 10 px start threshold (Started carries its travel),
    // the second is a Delta.
    send(&root, &touch(42, InputKind::PointerDown, 70.0, 70.0, 0));
    send(&root, &touch(42, InputKind::PointerMove, 95.0, 70.0, 8 * MS));
    send(&root, &touch(42, InputKind::PointerMove, 120.0, 70.0, 16 * MS));
    send(&root, &touch(42, InputKind::PointerUp, 120.0, 70.0, 24 * MS));

    let events = events();
    let kinds: Vec<&str> = events
        .iter()
        .map(|event| match event {
            Event::Starting { .. } => "starting",
            Event::Started { .. } => "started",
            Event::Delta { .. } => "delta",
            Event::InertiaStarting { .. } => "inertia_starting",
            Event::Completed { .. } => "completed",
        })
        .collect();
    assert_eq!(kinds, vec!["starting", "started", "delta", "completed"]);
    assert_eq!(
        events[0],
        Event::Starting {
            position: (50.0, 50.0),
            mode: MODE_TRANSLATE_XY as u32,
        },
        "Starting position is in the element's parent space (window 70,70 minus parent 20,20)"
    );
    assert_eq!(
        events[1],
        Event::Started {
            position: (50.0, 50.0),
            cumulative: translation(25.0, 0.0),
        }
    );
    match &events[2] {
        Event::Delta {
            delta,
            cumulative,
            is_inertial,
            ..
        } => {
            assert_eq!(*delta, translation(25.0, 0.0));
            assert_eq!(*cumulative, translation(50.0, 0.0));
            assert!(!is_inertial);
        }
        other => panic!("expected Delta, got {other:?}"),
    }
    match &events[3] {
        Event::Completed {
            position,
            cumulative,
            is_inertial,
            ..
        } => {
            assert_eq!(*position, (100.0, 50.0));
            assert_eq!(*cumulative, translation(50.0, 0.0));
            assert!(!is_inertial);
        }
        other => panic!("expected Completed, got {other:?}"),
    }
}

#[test]
fn manipulation_mode_none_or_system_raises_nothing() {
    reset();
    let (root, _element) = manip_root(MODE_NONE);
    drag(&root, 42, (50.0, 50.0), (100.0, 50.0), 0);
    assert!(events().is_empty(), "ManipulationMode=None raises no manipulation events");

    reset();
    let (root, _element) = manip_root(MODE_SYSTEM);
    drag(&root, 42, (50.0, 50.0), (100.0, 50.0), 0);
    assert!(events().is_empty(), "ManipulationMode=System raises no manipulation events");
}

#[test]
fn translate_x_only_delta_translation_y_is_zero() {
    reset();
    let (root, _element) = manip_root(MODE_TRANSLATE_X);

    send(&root, &touch(42, InputKind::PointerDown, 50.0, 50.0, 0));
    send(&root, &touch(42, InputKind::PointerMove, 75.0, 65.0, 8 * MS));
    send(&root, &touch(42, InputKind::PointerMove, 100.0, 80.0, 16 * MS));
    send(&root, &touch(42, InputKind::PointerUp, 100.0, 80.0, 24 * MS));

    let events = events();
    let deltas: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::Delta { delta, cumulative, .. } => Some((*delta, *cumulative)),
            Event::Started { cumulative, .. } => Some((*cumulative, *cumulative)),
            _ => None,
        })
        .collect();
    assert!(!deltas.is_empty(), "translate events raised");
    for (delta, cumulative) in deltas {
        assert_eq!(delta.translation.y, 0.0, "TranslateX only: delta y is zero");
        assert_eq!(cumulative.translation.y, 0.0, "TranslateX only: cumulative y is zero");
        assert!(cumulative.translation.x > 0.0, "x translated");
    }
}

#[test]
fn fast_flick_inertia_ticks_only_while_pumping_and_requests_frames() {
    reset();
    install_frame_recorder();
    let (root, _element) = manip_root(MODE_TRANSLATE_XY | MODE_TRANSLATE_INERTIA);
    root.content_root().set_host_window(7);

    flick(&root, 42);

    let after_release = events();
    assert!(
        after_release
            .iter()
            .any(|event| matches!(event, Event::InertiaStarting { .. })),
        "InertiaStarting raised on release: {after_release:?}"
    );
    assert!(
        !after_release.iter().any(|event| matches!(
            event,
            Event::Delta {
                is_inertial: true,
                ..
            }
        )),
        "no inertial Delta arrives before the pump advances"
    );

    assert!(pump_until_completed(&root, 150), "inertia completes while pumping");

    let all = events();
    let inertial_deltas = all
        .iter()
        .filter(|event| matches!(event, Event::Delta { is_inertial: true, .. }))
        .count();
    assert!(inertial_deltas > 0, "inertial Deltas arrived during pump: {all:?}");
    match all.last().expect("events") {
        Event::Completed { is_inertial, .. } => assert!(*is_inertial, "completed by inertia"),
        other => panic!("expected Completed, got {other:?}"),
    }
    let frames = FRAME_REQUESTS.with(|f| f.borrow().clone());
    assert!(!frames.is_empty(), "a frame is requested while inertia runs");
    assert!(frames.iter().all(|window| *window == 7), "frame requests name the host window");
}

#[test]
fn complete_on_delta_raises_completed_and_no_further_delta() {
    reset();
    let (root, _element) = manip_root(MODE_TRANSLATE_XY);
    COMPLETE_ON_DELTA.with(|c| c.set(true));

    send(&root, &touch(42, InputKind::PointerDown, 50.0, 50.0, 0));
    send(&root, &touch(42, InputKind::PointerMove, 75.0, 50.0, 8 * MS));
    send(&root, &touch(42, InputKind::PointerMove, 100.0, 50.0, 16 * MS));
    send(&root, &touch(42, InputKind::PointerMove, 120.0, 50.0, 24 * MS));
    send(&root, &touch(42, InputKind::PointerUp, 120.0, 50.0, 32 * MS));

    let events = events();
    let deltas = events
        .iter()
        .filter(|event| matches!(event, Event::Delta { .. }))
        .count();
    let completed = events
        .iter()
        .filter(|event| matches!(event, Event::Completed { .. }))
        .count();
    assert_eq!(deltas, 1, "the handler's complete() stops further Deltas: {events:?}");
    assert_eq!(completed, 1, "Completed follows complete(): {events:?}");
    let completed_index = events
        .iter()
        .position(|event| matches!(event, Event::Completed { .. }))
        .expect("completed");
    assert_eq!(
        completed_index,
        events.len() - 1,
        "nothing is raised after Completed: {events:?}"
    );
}

#[test]
fn inertia_starting_desired_displacement_ends_inertia_there() {
    reset();
    let (root, _element) = manip_root(MODE_TRANSLATE_XY | MODE_TRANSLATE_INERTIA);
    DESIRED_DISPLACEMENT_FACTOR.with(|c| c.set(500.0));

    diagonal_flick(&root, 42);

    let recorded = events();
    let inertia = recorded
        .iter()
        .find_map(|event| match event {
            Event::InertiaStarting { cumulative, .. } => Some(*cumulative),
            _ => None,
        })
        .expect("InertiaStarting raised");
    let desired = DESIRED_DISPLACEMENT_SET.with(Cell::get);
    assert!(desired > 0.0, "handler set a desired displacement");

    assert!(pump_until_completed(&root, 150), "inertia completes");
    let completed = events()
        .into_iter()
        .rev()
        .find_map(|event| match event {
            Event::Completed { cumulative, .. } => Some(cumulative),
            _ => None,
        })
        .expect("Completed raised");
    let inertial_travel = completed.translation.x - inertia.translation.x;
    assert!(
        (inertial_travel - desired).abs() < 15.0,
        "inertial travel ends at the desired displacement: travel {inertial_travel}, desired {desired}"
    );
}

#[test]
fn two_finger_pinch_scale_delta_reports_scale_greater_than_one() {
    reset();
    let (root, _element) = manip_root(MODE_SCALE);

    send(&root, &touch(42, InputKind::PointerDown, 80.0, 100.0, 0));
    send(&root, &touch(43, InputKind::PointerDown, 120.0, 100.0, MS));
    send(&root, &touch(42, InputKind::PointerMove, 70.0, 100.0, 2 * MS));
    send(&root, &touch(43, InputKind::PointerMove, 130.0, 100.0, 3 * MS));
    send(&root, &touch(42, InputKind::PointerUp, 70.0, 100.0, 4 * MS));
    send(&root, &touch(43, InputKind::PointerUp, 130.0, 100.0, 5 * MS));

    let events = events();
    let max_scale = events
        .iter()
        .filter_map(|event| match event {
            Event::Delta { delta, cumulative, .. } => Some(delta.scale.max(cumulative.scale)),
            _ => None,
        })
        .fold(1.0f32, f32::max);
    assert!(
        max_scale > 1.0,
        "a widening pinch reports scale greater than 1: {max_scale} in {events:?}"
    );
    assert!(
        events.iter().any(|event| matches!(event, Event::Completed { .. })),
        "the pinch completes"
    );
}

#[test]
fn element_removed_during_inertia_stops_completed_not_raised_and_no_frame_requests() {
    reset();
    install_frame_recorder();
    let root = support::TestRoot::new(
        SizeF {
            width: 300.0,
            height: 300.0,
        },
        1.0,
    );
    root.content_root().set_host_window(7);
    let grid = Grid::create();
    set_panel_background(&grid);
    let child = border_at(0.0, 0.0, 200.0, 200.0);
    set_mode(&child, MODE_TRANSLATE_XY | MODE_TRANSLATE_INERTIA);
    attach_manipulation(&child);
    support::append_child(&grid, &child);
    root.set_content(&grid);
    root.layout().expect("layout");

    flick(&root, 42);
    assert!(
        events()
            .iter()
            .any(|event| matches!(event, Event::InertiaStarting { .. })),
        "inertia started"
    );

    let children = Panel::children(&grid).expect("grid children");
    assert!(
        UIElementCollection::remove(&children, &Value::Object(child.clone())),
        "remove child"
    );
    let frames_at_removal = FRAME_REQUESTS.with(|f| f.borrow().len());

    let mut t = FRAME_STEP;
    for _ in 0..20 {
        root.pump_at(t);
        t += FRAME_STEP;
    }

    let events = events();
    assert!(
        !events.iter().any(|event| matches!(event, Event::Completed { .. })),
        "Completed is not raised on a removed element: {events:?}"
    );
    assert!(
        !events.iter().any(|event| matches!(
            event,
            Event::Delta {
                is_inertial: true,
                ..
            }
        )),
        "no inertial Delta after removal: {events:?}"
    );
    let frames_after = FRAME_REQUESTS.with(|f| f.borrow().len());
    assert_eq!(
        frames_after, frames_at_removal,
        "no frame requests continue after the element is removed"
    );
}

#[test]
fn cancel_direct_manipulations_and_try_start_direct_manipulation_return_false() {
    let border = border_at(0.0, 0.0, 100.0, 100.0);
    let pointer = Pointer {
        pointer_id: 1,
        device_type: uno_element::PointerDeviceType::Touch,
        is_in_contact: true,
        is_in_range: true,
    };
    assert!(!UIElement::cancel_direct_manipulations(&border));
    assert!(!UIElement::try_start_direct_manipulation(&border, &pointer));
}

// ---- Ported Uno tests ----

/// Uno `Given_UIElement.When_ManipulationEvents_Then_PositionIsRelative`: the element's parent
/// (the window here, as the element is the root) space is reported for every Position.
#[test]
fn when_manipulation_events_then_position_is_relative() {
    reset();
    let (root, _element) = manip_root(MODE_TRANSLATE_XY);

    send(&root, &touch(42, InputKind::PointerDown, 10.0, 10.0, 0));
    send(&root, &touch(42, InputKind::PointerMove, -45.0, 10.0, 8 * MS));
    send(&root, &touch(42, InputKind::PointerMove, -100.0, 10.0, 16 * MS));
    send(&root, &touch(42, InputKind::PointerUp, -100.0, 10.0, 24 * MS));

    let events = events();
    let started = events
        .iter()
        .find_map(|event| match event {
            Event::Started { position, .. } => Some(*position),
            _ => None,
        })
        .expect("ManipulationStarted");
    let delta = events
        .iter()
        .rev()
        .find_map(|event| match event {
            Event::Delta { position, .. } => Some(*position),
            _ => None,
        })
        .expect("ManipulationDelta");
    let completed = events
        .iter()
        .find_map(|event| match event {
            Event::Completed { position, .. } => Some(*position),
            _ => None,
        })
        .expect("ManipulationCompleted");

    assert!(started.0 >= -101.0 && started.0 <= 11.0, "started.x {}", started.0);
    assert!((started.1 - 10.0).abs() <= 1.0, "started.y {}", started.1);
    assert!(delta.0 >= -101.0 && delta.0 <= 11.0, "delta.x {}", delta.0);
    assert!((delta.1 - 10.0).abs() <= 1.0, "delta.y {}", delta.1);
    assert!((completed.0 - -100.0).abs() <= 1.0, "completed.x {}", completed.0);
    assert!((completed.1 - 10.0).abs() <= 1.0, "completed.y {}", completed.1);
}

/// Uno `Given_GestureRecognizer.When_ManipulateWithVelocity_Then_InertiaKicksIn`: a fast
/// 25 px vertical drag over 10 steps starts a manipulation, the release starts inertia, and
/// inertial Deltas arrive until Completed.
#[test]
fn when_manipulate_with_velocity_then_inertia_kicks_in() {
    reset();
    let (root, _element) = manip_root(MODE_ALL);
    let element = _element;

    send(&root, &touch(42, InputKind::PointerDown, 100.0, 100.0, 0));
    for step in 1..=10u64 {
        send(
            &root,
            &touch(
                42,
                InputKind::PointerMove,
                100.0,
                100.0 + 2.5 * step as f64,
                step * MS,
            ),
        );
    }
    let started = events()
        .iter()
        .any(|event| matches!(event, Event::Started { .. }));
    assert!(started, "Manipulation should have started.");

    send(&root, &touch(42, InputKind::PointerUp, 100.0, 125.0, 11 * MS));
    let inertia_started = events()
        .iter()
        .any(|event| matches!(event, Event::InertiaStarting { .. }));
    assert!(inertia_started, "inertia must start on release of the flick");

    assert!(pump_until_completed(&root, 150), "manipulation completes");
    let all = events();
    assert!(
        all.iter().any(|event| matches!(
            event,
            Event::Delta {
                is_inertial: true,
                ..
            }
        )),
        "inertial delta after InertiaStarting: {all:?}"
    );
    assert!(
        all.iter().any(|event| matches!(event, Event::Completed { .. })),
        "completed"
    );
    // Keep the element alive for the whole gesture.
    let _ = element;
}

/// Uno `Given_InputManager.When_LeaveElementWhileManipulating_Then_CaptureNotLost`: a finger
/// drags down across the element (raising PointerExited) and keeps driving manipulation events.
#[test]
fn when_leave_element_while_manipulating_then_capture_not_lost() {
    reset();
    let root = support::TestRoot::new(
        SizeF {
            width: 128.0,
            height: 512.0,
        },
        1.0,
    );
    let grid = Grid::create();
    set_panel_background(&grid);
    let sut = Border::create();
    set_background(&sut);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 16.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    support::set_enum(&sut, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 1);
    support::set_enum(&sut, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 1);
    set_mode(&sut, MODE_TRANSLATE_Y);
    attach_manipulation(&sut);
    UIElement::add_handler(&sut, POINTER_EXITED, on_pointer_exited, std::ptr::null_mut(), None, false);
    support::append_child(&grid, &sut);
    root.set_content(&grid);
    root.layout().expect("layout");

    // Element center is (64, 256); it spans y 241..271. A fast 50 px move leaves it.
    send(&root, &touch(42, InputKind::PointerDown, 64.0, 256.0, 0));
    send(&root, &touch(42, InputKind::PointerMove, 64.0, 306.0, MS));
    assert!(EXITED.with(Cell::get), "the fast move raises PointerExited");
    let before = events()
        .iter()
        .rev()
        .find_map(|event| match event {
            Event::Started { cumulative, .. } => Some(cumulative.translation.y),
            Event::Delta { cumulative, .. } => Some(cumulative.translation.y),
            _ => None,
        })
        .expect("manipulation started");
    assert_ne!(before, 0.0, "Manipulation should have started");

    // Another 50 px while outside the element: the manipulation still receives events.
    send(&root, &touch(42, InputKind::PointerMove, 64.0, 356.0, 2 * MS));
    let after = events()
        .iter()
        .rev()
        .find_map(|event| match event {
            Event::Delta { cumulative, .. } => Some(cumulative.translation.y),
            _ => None,
        })
        .expect("delta after");
    assert!(
        (after - before - 50.0).abs() < 2.0,
        "manipulation continues after the leave: {before} -> {after}"
    );
    send(&root, &touch(42, InputKind::PointerUp, 64.0, 356.0, 3 * MS));
}

/// Uno `Given_InputManager.When_ManipulableElementReleasedAndRemoved_Then_Collected`: after a
/// manipulable element is released and leaves the visual tree, nothing retains it.
#[test]
fn when_manipulable_element_released_and_removed_then_collected() {
    reset();
    let weak = {
        let root = support::TestRoot::new(
            SizeF {
                width: 200.0,
                height: 200.0,
            },
            1.0,
        );
        let border = border_at(0.0, 0.0, 100.0, 100.0);
        set_mode(&border, MODE_ALL);
        attach_manipulation(&border);
        root.set_content(&border);
        root.layout().expect("layout");

        send(&root, &touch(42, InputKind::PointerDown, 50.0, 50.0, 0));
        send(&root, &touch(42, InputKind::PointerUp, 50.0, 50.0, MS));
        assert!(
            events()
                .iter()
                .any(|event| matches!(event, Event::Starting { .. })),
            "the press registered the element's gesture recognizer"
        );

        let weak = border.downgrade();
        root.content_root()
            .set_root_visual(None)
            .expect("clear window content");
        root.pump_at(FRAME_STEP);
        weak
    };
    assert!(
        weak.upgrade().is_none(),
        "the element is no longer in the visual tree and nothing retains it"
    );
}

// ---- A ScrollViewer around the element (13-04) ----

fn viewer_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    let presenter = ScrollContentPresenter::create();
    cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
    Border::set_child(&root, Some(&presenter)).expect("child");
    root
}

/// A ScrollViewer of this size that scrolls `content` vertically.
fn viewer(size: f64, content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let viewer = ScrollViewer::create();
    let template = ControlTemplate::create_for_target(viewer.type_index(), TemplateFactory::new(viewer_template));
    Control::set_template(&viewer, Some(&template)).expect("Template");
    ContentControl::set_content(&viewer, Value::Object(content.clone())).expect("Content");
    top_left(&viewer, size, size);
    // The style does this; the property itself is Enabled.
    support::set_enum(&viewer, PROP_SCROLLVIEWER_ZOOMMODE, 0);
    viewer.set_value(PropertyIndex(PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED), Value::Bool(false)).expect("inertia");
    viewer
}

fn top_left(element: &DependencyObject, width: f64, height: f64) {
    support::set_f64(element, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(element, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    support::set_enum(element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
}

fn load(content: &Strong<DependencyObject>) -> support::TestRoot {
    let root = support::TestRoot::new(SizeF { width: 300.0, height: 300.0 }, 1.0);
    root.set_content(content);
    root.layout().expect("layout");
    root.pump();
    root
}

fn offset(root: &support::TestRoot, viewer: &DependencyObject) -> f64 {
    root.pump();
    root.layout().expect("layout");
    ScrollViewer::vertical_offset(viewer)
}

/// Uno `When_PinchOnScaleGrid_InsideScrollViewer_Then_ManipulationDoesNotCompletePrematurely`.
#[test]
fn when_pinch_on_scale_grid_inside_scroll_viewer_then_manipulation_does_not_complete_prematurely() {
    reset();
    // The content is larger than the viewport, and the fingers are on a child of the Scale Grid.
    let rectangle = Rectangle::create();
    top_left(&rectangle, 300.0, 300.0);
    let red = SolidColorBrush::from_string("#FFFF0000").expect("brush");
    rectangle.set_value(PropertyIndex(PROP_SHAPE_FILL), Value::Object(red)).expect("Fill");
    let grid = Grid::create();
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_WIDTH, 600.0);
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_HEIGHT, 600.0);
    set_panel_background(&grid);
    set_mode(&grid, MODE_SCALE);
    support::append_child(&grid, &rectangle);
    attach_manipulation(&grid);
    let root = load(&viewer(300.0, &grid));

    let (x, y) = (150.0, 150.0);
    let now = Cell::new(1000);
    let at = |id: u32, kind: InputKind, (x, y): (f64, f64)| {
        now.set(now.get() + 8);
        send(&root, &touch(id, kind, x, y, now.get() * MS));
        root.pump_at(now.get() * MS);
    };
    // `Finger.MoveTo(position, steps: 5)`.
    let move_to = |id: u32, from: (f64, f64), to: (f64, f64)| {
        for step in 1..=5 {
            let part = f64::from(step) / 5.0;
            at(id, InputKind::PointerMove, (from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part));
        }
    };
    let deltas = || events().iter().filter(|event| matches!(event, Event::Delta { .. })).count();

    let (mut finger1, mut finger2) = ((x - 20.0, y), (x + 20.0, y));
    at(101, InputKind::PointerDown, finger1);
    at(102, InputKind::PointerDown, finger2);
    // The fingers spread, and drift down: the threshold of a vertical pan is crossed on the way.
    const STAGE_COUNT: u32 = 60;
    let mut stages_with_deltas = 0;
    for stage in 1..=STAGE_COUNT {
        let before = deltas();
        let stage = f64::from(stage);
        let spread = stage * 25.0;
        let to = (x - 20.0 - spread - stage * 3.0, y + stage * 2.0);
        move_to(101, finger1, to);
        finger1 = to;
        let to = (x + 20.0 + spread, y + stage);
        move_to(102, finger2, to);
        finger2 = to;
        if deltas() > before {
            stages_with_deltas += 1;
        }
    }
    let completed_during_gesture = events().iter().any(|event| matches!(event, Event::Completed { .. }));
    at(102, InputKind::PointerUp, finger2);
    at(101, InputKind::PointerUp, finger1);

    let max_scale_deviation = events()
        .iter()
        .filter_map(|event| match event {
            Event::Delta { delta, .. } => Some((delta.scale - 1.0).abs()),
            _ => None,
        })
        .fold(0.0, f32::max);
    assert!(deltas() > 0, "ManipulationDelta fires at least at the start of the pinch");
    assert!(max_scale_deviation > 0.1, "a widening pinch reports a scale: {max_scale_deviation}");
    assert!(!completed_during_gesture, "ManipulationCompleted while both fingers are still pressed");
    assert_eq!(stages_with_deltas, STAGE_COUNT, "ManipulationDelta fires in every stage");
}

/// A 100x100 Grid with `mode` (`None`: its own default) and a 50x50 child, at the top left of a
/// ScrollViewer that scrolls vertically.
fn keeper_in_viewer(mode: Option<i64>) -> (support::TestRoot, Strong<DependencyObject>) {
    let keeper = Grid::create();
    top_left(&keeper, 100.0, 100.0);
    set_panel_background(&keeper);
    if let Some(mode) = mode {
        set_mode(&keeper, mode);
    }
    support::append_child(&keeper, &border_at(0.0, 0.0, 50.0, 50.0));
    let page = Grid::create();
    top_left(&page, 200.0, 1000.0);
    set_panel_background(&page);
    support::append_child(&page, &keeper);
    let viewer = viewer(200.0, &page);
    (load(&viewer), viewer)
}

/// The start distance and then `by` px upwards, 8 ms apart.
fn pan_up(root: &support::TestRoot, id: u32, (x, y): (f64, f64), by: f64, ms: u64) {
    send(root, &touch(id, InputKind::PointerDown, x, y, ms * MS));
    send(root, &touch(id, InputKind::PointerMove, x, y - 10.0, (ms + 8) * MS));
    send(root, &touch(id, InputKind::PointerMove, x, y - 10.0 - by, (ms + 16) * MS));
}

/// WinUI's `SystemManipulationModes` (InputServices.cpp:4920-4977): an element whose
/// ManipulationMode has no System bit hands no finger to an area above it.
#[test]
fn an_element_without_system_mode_keeps_its_finger() {
    const CHILD: (f64, f64) = (25.0, 45.0);
    const KEEPER: (f64, f64) = (75.0, 90.0);
    const PAGE: (f64, f64) = (150.0, 150.0);

    for (mode, pans) in [
        (Some(MODE_NONE), false),
        (Some(MODE_SCALE), false),
        (Some(MODE_TRANSLATE_X), false),
        (Some(MODE_TRANSLATE_Y), false),
        (Some(MODE_ALL), false),
        (Some(MODE_SYSTEM | MODE_TRANSLATE_X), true),
        (Some(MODE_SYSTEM), true),
        (None, true),
    ] {
        for place in [CHILD, KEEPER] {
            let (root, viewer) = keeper_in_viewer(mode);
            pan_up(&root, 1, place, 30.0, 1000);
            let expected = if pans { 30.0 } else { 0.0 };
            assert_eq!(offset(&root, &viewer), expected, "mode {mode:?}, finger at {place:?}");
            send(&root, &touch(1, InputKind::PointerUp, place.0, place.1 - 40.0, 1024 * MS));

            // A finger that pans already goes on; the one on the element does not join it.
            let (root, viewer) = keeper_in_viewer(mode);
            pan_up(&root, 1, PAGE, 30.0, 1000);
            pan_up(&root, 2, (place.0, place.1 - 30.0), 0.0, 1100);
            let before = offset(&root, &viewer);
            send(&root, &touch(1, InputKind::PointerMove, PAGE.0, PAGE.1 - 60.0, 1200 * MS));
            let expected = if pans { 10.0 } else { 20.0 };
            assert_eq!(offset(&root, &viewer) - before, expected, "mode {mode:?}, finger at {place:?} and one on the page");
            send(&root, &touch(2, InputKind::PointerMove, place.0, place.1 - 80.0, 1208 * MS));
            assert_eq!(offset(&root, &viewer) - before, expected + if pans { 20.0 } else { 0.0 }, "mode {mode:?}");
        }
    }

    // Without a mode of its own, both fingers on it are the area's.
    let (root, viewer) = keeper_in_viewer(None);
    send(&root, &touch(1, InputKind::PointerDown, KEEPER.0, KEEPER.1, 1000 * MS));
    send(&root, &touch(2, InputKind::PointerDown, CHILD.0, CHILD.1, 1008 * MS));
    send(&root, &touch(1, InputKind::PointerMove, KEEPER.0, KEEPER.1 - 10.0, 1016 * MS));
    send(&root, &touch(1, InputKind::PointerMove, KEEPER.0, KEEPER.1 - 30.0, 1024 * MS));
    send(&root, &touch(2, InputKind::PointerMove, CHILD.0, CHILD.1 - 20.0, 1032 * MS));
    assert_eq!(offset(&root, &viewer), 20.0, "20 px each are one pan of 20 px");

    // The mode of the area's own element counts for the areas above it only.
    let page = Grid::create();
    top_left(&page, 200.0, 1000.0);
    set_panel_background(&page);
    let inner = self::viewer(200.0, &page);
    set_mode(&inner, MODE_NONE);
    let outer_page = Grid::create();
    top_left(&outer_page, 200.0, 1000.0);
    support::append_child(&outer_page, &inner);
    let outer = self::viewer(200.0, &outer_page);
    let root = load(&outer);
    pan_up(&root, 1, PAGE, 30.0, 1000);
    assert_eq!((offset(&root, &inner), offset(&root, &outer)), (30.0, 0.0));
    // The way back is longer than the inner area can use.
    send(&root, &touch(1, InputKind::PointerMove, PAGE.0, PAGE.1 + 50.0, 1100 * MS));
    send(&root, &touch(1, InputKind::PointerUp, PAGE.0, PAGE.1 + 50.0, 1500 * MS));
    pan_up(&root, 1, PAGE, 900.0, 2000);
    assert_eq!((offset(&root, &inner), offset(&root, &outer)), (800.0, 0.0), "no rest goes to the outer one");
}

/// A ScrollViewer with inertia, 12 px before its end, in an outer one. Returns the offsets of both
/// when a finger has lifted 30 px further on, at once and after the glide. `modes` are those of the
/// root of the inner one's template, of the inner one, of an element between the two and of the outer one.
fn release_past_the_end(modes: [Option<i64>; 4]) -> [(f64, f64); 2] {
    let page = Grid::create();
    top_left(&page, 200.0, 1000.0);
    set_panel_background(&page);
    let inner = viewer(200.0, &page);
    inner.set_value(PropertyIndex(PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED), Value::Bool(true)).expect("inertia");
    let between = Grid::create();
    support::append_child(&between, &inner);
    let outer_page = Grid::create();
    top_left(&outer_page, 200.0, 1000.0);
    support::append_child(&outer_page, &between);
    let outer = viewer(200.0, &outer_page);
    let root = load(&outer);
    let part = VisualTreeHelper::get_child(&inner, 0).expect("root of the template");
    for (element, mode) in [&part, &inner, &between, &outer].into_iter().zip(modes) {
        if let Some(mode) = mode {
            set_mode(element, mode);
        }
    }
    ScrollViewer::change_view_with_animation(&inner, None, Some(758.0), None, true).expect("ChangeView");
    assert_eq!(offset(&root, &inner), 758.0);

    pan_up(&root, 1, (100.0, 190.0), 30.0, 1000);
    assert_eq!((offset(&root, &inner), offset(&root, &outer)), (788.0, 0.0), "12 px before its end");
    send(&root, &touch(1, InputKind::PointerUp, 100.0, 120.0, 1024 * MS));
    let at_once = (offset(&root, &inner), offset(&root, &outer));
    for frame in 1..=120 {
        let now = 1024 * MS + frame * FRAME_STEP;
        prepare_frame(&root.content_root(), now).expect("frame");
        root.pump_at(now);
    }
    [at_once, (offset(&root, &inner), offset(&root, &outer))]
}

/// Truth 32 of 13-VERIFICATION.md: the movement that comes with the release follows the rule too.
#[test]
fn a_release_stops_at_an_element_without_system_mode() {
    for mode in [MODE_NONE, MODE_SCALE, MODE_TRANSLATE_X, MODE_TRANSLATE_Y, MODE_ALL] {
        for keeper in 0..3 {
            let mut modes = [None; 4];
            modes[keeper] = Some(mode);
            assert_eq!(release_past_the_end(modes), [(800.0, 0.0); 2], "element {keeper} keeps it, mode {mode}");
        }
    }
    for mode in [None, Some(MODE_SYSTEM), Some(MODE_SYSTEM | MODE_TRANSLATE_X)] {
        assert_eq!(release_past_the_end([mode, mode, mode, None]), [(800.0, 18.0); 2], "the rest goes on, mode {mode:?}");
    }
    // The mode of the outer area counts for the areas above it only.
    assert_eq!(release_past_the_end([None, None, None, Some(MODE_NONE)]), [(800.0, 18.0); 2]);
}

/// A movement that did not come from a finger of ours goes past it, as in Uno.
#[test]
fn a_movement_of_a_descendant_goes_past_an_element_without_system_mode() {
    let (root, viewer) = keeper_in_viewer(Some(MODE_NONE));
    let page = ContentControl::content(&viewer);
    let Value::Object(page) = page else { panic!("the page") };
    let keeper = VisualTreeHelper::get_child(&page, 0).expect("keeper");
    let child = VisualTreeHelper::get_child(&keeper, 0).expect("child");
    assert!(ScrollViewer::chain_scroll_from_descendant(&child, 0.0, 30.0, false, false).did_scroll);
    assert_eq!(offset(&root, &viewer), 30.0);
}
