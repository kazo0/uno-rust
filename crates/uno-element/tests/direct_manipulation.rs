//! Managed direct-manipulation tests (LAYT-05): handlers registered through
//! `register_direct_manipulation_handler` driven by `window_input` and pump time (`pump_at`).
//!
//! Port of the Uno layer in `IDirectManipulationHandler.cs`, `DirectManipulation.cs`,
//! `DirectManipulationCollection.cs` and `InputManager.Pointers.ManagedDirectManip.cs`
//! (uno@2644c82a6f), with WinUI's routed-event contract from `PointerInputProcessor.cpp`.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    Border, DirectManipulationHandlerFns, DmCompletedArgs, DmContact, DmDeltaArgs, DmHandlerId,
    DmInertiaStartingArgs, EventIndex, Grid, ManipulationDelta, ManipulationModes,
    PointerDeviceType, PointerRoutedEventArgs, RoutedEventArgs, UIElement,
    MANIPULATION_MODE_TRANSLATE_INERTIA, MANIPULATION_MODE_TRANSLATE_X,
    register_direct_manipulation_handler, unregister_direct_manipulation_handler, window_input,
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
    EVENT_UIELEMENT_POINTERCANCELED, EVENT_UIELEMENT_POINTERCAPTURELOST,
    EVENT_UIELEMENT_POINTERMOVED, EVENT_UIELEMENT_POINTERPRESSED,
    EVENT_UIELEMENT_POINTERRELEASED, PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_PANEL_BACKGROUND,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_types::{Point, SizeF, Thickness};

const MS: u64 = 1_000_000;

#[derive(Clone, Debug, PartialEq)]
enum Event {
    Starting {
        label: usize,
        pointer_id: u32,
        device: PointerDeviceType,
        position: (f64, f64),
    },
    Delta {
        label: usize,
        delta: ManipulationDelta,
        is_inertial: bool,
    },
    InertiaStarting {
        label: usize,
        is_handled: bool,
    },
    Completed {
        label: usize,
        is_inertial: bool,
    },
}

thread_local! {
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    static STARTING_MODE: Cell<ManipulationModes> = const { Cell::new(MANIPULATION_MODE_TRANSLATE_X) };
    static CLAIM_INERTIA: Cell<bool> = const { Cell::new(false) };
    /// When set, handler label 1 consumes at most this many px of x translation and returns
    /// the remainder (0 means consume everything).
    static INNER_CONSUME_LIMIT: Cell<f64> = const { Cell::new(0.0) };
    static FRAME_REQUESTS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static ROUTED_LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static CAPTURE_TARGET: RefCell<Option<Strong<DependencyObject>>> =
        const { RefCell::new(None) };
}

fn reset() {
    EVENTS.with(|events| events.borrow_mut().clear());
    STARTING_MODE.with(|mode| mode.set(MANIPULATION_MODE_TRANSLATE_X));
    CLAIM_INERTIA.with(|claim| claim.set(false));
    INNER_CONSUME_LIMIT.with(|limit| limit.set(0.0));
    FRAME_REQUESTS.with(|frames| frames.borrow_mut().clear());
    ROUTED_LOG.with(|log| log.borrow_mut().clear());
    CAPTURE_TARGET.with(|target| *target.borrow_mut() = None);
}

fn events() -> Vec<Event> {
    EVENTS.with(|events| events.borrow().clone())
}

fn deltas() -> Vec<ManipulationDelta> {
    events()
        .into_iter()
        .filter_map(|event| match event {
            Event::Delta { delta, .. } => Some(delta),
            _ => None,
        })
        .collect()
}

fn set_background(element: &DependencyObject) {
    element
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(SolidColorBrush::create()),
        )
        .expect("background");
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

fn touch(id: u32, kind: InputKind, x: f64, y: f64, ts_ns: u64) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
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

fn translation(x: f64, y: f64) -> ManipulationDelta {
    ManipulationDelta {
        translation: Point { x, y },
        rotation: 0.0,
        scale: 1.0,
        expansion: 0.0,
    }
}

fn label_of(ctx: usize) -> usize {
    ctx
}

fn on_starting(
    ctx: usize,
    _element: &DependencyObject,
    contact: &DmContact,
) -> ManipulationModes {
    EVENTS.with(|events| {
        events.borrow_mut().push(Event::Starting {
            label: label_of(ctx),
            pointer_id: contact.pointer_id,
            device: contact.device,
            position: (contact.position.x, contact.position.y),
        });
    });
    STARTING_MODE.with(Cell::get)
}

fn on_delta(ctx: usize, args: &DmDeltaArgs) -> ManipulationDelta {
    EVENTS.with(|events| {
        events.borrow_mut().push(Event::Delta {
            label: label_of(ctx),
            delta: args.delta,
            is_inertial: args.is_inertial,
        });
    });
    // Handler 1 (inner) may stop at its scroll limit and hand the remainder up.
    let limit = INNER_CONSUME_LIMIT.with(Cell::get);
    if ctx == 1 && limit > 0.0 {
        let mut remainder = args.delta;
        let x = remainder.translation.x;
        let consumed = x.clamp(-limit, limit);
        remainder.translation.x = x - consumed;
        return remainder;
    }
    ManipulationDelta::EMPTY
}

fn on_inertia_starting(
    ctx: usize,
    _args: &DmInertiaStartingArgs,
    is_handled: bool,
) -> bool {
    EVENTS.with(|events| {
        events.borrow_mut().push(Event::InertiaStarting {
            label: label_of(ctx),
            is_handled,
        });
    });
    if is_handled {
        return false;
    }
    CLAIM_INERTIA.with(Cell::get)
}

fn on_completed(ctx: usize, args: Option<&DmCompletedArgs>) {
    EVENTS.with(|events| {
        events.borrow_mut().push(Event::Completed {
            label: label_of(ctx),
            is_inertial: args.is_some_and(|args| args.is_inertial),
        });
    });
}

fn handler_fns() -> DirectManipulationHandlerFns {
    DirectManipulationHandlerFns {
        on_starting,
        on_delta,
        on_inertia_starting,
        on_completed,
        on_inertia_interrupted: None,
    }
}

fn dm_root() -> (support::TestRoot, Strong<DependencyObject>) {
    let root = support::TestRoot::new(
        SizeF {
            width: 300.0,
            height: 300.0,
        },
        1.0,
    );
    let border = border_at(0.0, 0.0, 200.0, 200.0);
    root.set_content(&border);
    root.layout().expect("layout");
    (root, border)
}

fn set_panel_background(element: &DependencyObject) {
    element
        .set_value(
            PropertyIndex(PROP_PANEL_BACKGROUND),
            Value::Object(SolidColorBrush::create()),
        )
        .expect("panel background");
}

extern "C" fn on_request_frame(_ctx: *mut c_void, window: u64) {
    FRAME_REQUESTS.with(|frames| frames.borrow_mut().push(window));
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

/// A fast horizontal flick: down at (50,50), ten 2.5 px moves 1 ms apart, release at 11 ms
/// (the same input shape `manipulations.rs` uses to start inertia).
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

#[test]
fn handler_claims_contact_and_receives_delta() {
    reset();
    let (root, border) = dm_root();
    let id: DmHandlerId = register_direct_manipulation_handler(&border, handler_fns(), 7);

    // Press at (50,50), move 10 px to cross the start threshold, then move 50 px.
    send(&root, &touch(42, InputKind::PointerDown, 50.0, 50.0, 0));
    send(&root, &touch(42, InputKind::PointerMove, 60.0, 50.0, 8 * MS));
    send(&root, &touch(42, InputKind::PointerMove, 110.0, 50.0, 16 * MS));
    send(&root, &touch(42, InputKind::PointerUp, 110.0, 50.0, 24 * MS));

    let recorded = events();
    assert_eq!(
        recorded[0],
        Event::Starting {
            label: 7,
            pointer_id: 42,
            device: PointerDeviceType::Touch,
            position: (50.0, 50.0),
        },
        "on_starting saw the pressed contact before routed dispatch"
    );
    assert_eq!(
        deltas(),
        vec![translation(50.0, 0.0)],
        "on_delta received the 50 px translation"
    );
    assert!(recorded.iter().any(|event| matches!(
        event,
        Event::Completed {
            label: 7,
            is_inertial: false
        }
    )));
    unregister_direct_manipulation_handler(id);
    assert_eq!(
        events().len(),
        recorded.len(),
        "unregistering keeps the recorded events"
    );
}

#[test]
fn fling_release_coasts_to_completion_on_pump_time() {
    reset();
    install_frame_recorder();
    CLAIM_INERTIA.with(|claim| claim.set(true));
    STARTING_MODE.with(|mode| {
        mode.set(MANIPULATION_MODE_TRANSLATE_X | MANIPULATION_MODE_TRANSLATE_INERTIA)
    });
    let (root, border) = dm_root();
    let _id = register_direct_manipulation_handler(&border, handler_fns(), 7);

    flick(&root, 42);

    assert!(
        events()
            .iter()
            .any(|event| matches!(event, Event::InertiaStarting { label: 7, is_handled: false })),
        "the release offered inertia to the handler"
    );

    let mut completed = false;
    let mut t = 40 * MS;
    for _ in 0..200 {
        root.pump_at(t);
        t += 40 * MS;
        if events()
            .iter()
            .any(|event| matches!(event, Event::Completed { label: 7, .. }))
        {
            completed = true;
            break;
        }
    }
    assert!(completed, "the fling coasted to completion on pump time");
    assert!(
        events()
            .iter()
            .any(|event| matches!(event, Event::Delta { label: 7, is_inertial: true, .. })),
        "the handler received inertial deltas"
    );
    assert!(events().iter().any(|event| matches!(
        event,
        Event::Completed {
            label: 7,
            is_inertial: true
        }
    )));
    assert!(
        !FRAME_REQUESTS.with(|frames| frames.borrow().is_empty()),
        "frames were requested while coasting"
    );
}

#[test]
fn second_press_cancels_running_inertia() {
    reset();
    CLAIM_INERTIA.with(|claim| claim.set(true));
    STARTING_MODE.with(|mode| {
        mode.set(MANIPULATION_MODE_TRANSLATE_X | MANIPULATION_MODE_TRANSLATE_INERTIA)
    });
    let (root, border) = dm_root();
    let _id = register_direct_manipulation_handler(&border, handler_fns(), 7);

    flick(&root, 42);
    root.pump_at(40 * MS);
    assert!(
        !events()
            .iter()
            .any(|event| matches!(event, Event::Completed { .. })),
        "the first manipulation is still coasting"
    );

    send(&root, &touch(43, InputKind::PointerDown, 100.0, 100.0, 100 * MS));
    send(&root, &touch(43, InputKind::PointerUp, 100.0, 100.0, 108 * MS));

    let recorded = events();
    assert!(
        recorded.iter().any(|event| matches!(
            event,
            Event::Completed {
                label: 7,
                is_inertial: true
            }
        )),
        "the new press force-completed the inertial manipulation"
    );
    assert!(
        recorded
            .iter()
            .any(|event| matches!(event, Event::Starting { pointer_id: 43, .. })),
        "the new press was offered to the handler"
    );
}

#[test]
fn inner_handler_remainder_passes_to_outer_handler() {
    reset();
    INNER_CONSUME_LIMIT.with(|limit| limit.set(30.0));
    let root = support::TestRoot::new(
        SizeF {
            width: 300.0,
            height: 300.0,
        },
        1.0,
    );
    let grid = Grid::create();
    set_panel_background(&grid);
    let outer = border_at(0.0, 0.0, 200.0, 200.0);
    let inner = border_at(0.0, 0.0, 100.0, 100.0);
    Border::set_child(&outer, Some(&inner)).expect("inner");
    support::append_child(&grid, &outer);
    let _outer_id = register_direct_manipulation_handler(&outer, handler_fns(), 2);
    let _inner_id = register_direct_manipulation_handler(&inner, handler_fns(), 1);
    root.set_content(&grid);
    root.layout().expect("layout");

    send(&root, &touch(42, InputKind::PointerDown, 50.0, 50.0, 0));
    send(&root, &touch(42, InputKind::PointerMove, 60.0, 50.0, 8 * MS));
    send(&root, &touch(42, InputKind::PointerMove, 110.0, 50.0, 16 * MS));
    send(&root, &touch(42, InputKind::PointerUp, 110.0, 50.0, 24 * MS));

    let delivered: Vec<(usize, ManipulationDelta)> = events()
        .into_iter()
        .filter_map(|event| match event {
            Event::Delta { label, delta, .. } => Some((label, delta)),
            _ => None,
        })
        .collect();
    assert_eq!(
        delivered,
        vec![
            (1, translation(50.0, 0.0)),
            (2, translation(20.0, 0.0)),
        ],
        "the inner handler consumes 30 px and hands the 20 px remainder to the outer handler"
    );
}

extern "C" fn on_routed_pressed(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    ROUTED_LOG.with(|log| log.borrow_mut().push("Pressed"));
    let target = CAPTURE_TARGET.with(|target| target.borrow().clone());
    if let Some(target) = target {
        let pointer = args
            .payload::<PointerRoutedEventArgs>()
            .expect("PointerRoutedEventArgs payload")
            .pointer();
        UIElement::capture_pointer(&target, &pointer);
    }
}

extern "C" fn on_routed_moved(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    ROUTED_LOG.with(|log| log.borrow_mut().push("Moved"));
}

extern "C" fn on_routed_released(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    ROUTED_LOG.with(|log| log.borrow_mut().push("Released"));
}

extern "C" fn on_routed_canceled(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    ROUTED_LOG.with(|log| log.borrow_mut().push("Canceled"));
}

extern "C" fn on_routed_capture_lost(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    ROUTED_LOG.with(|log| log.borrow_mut().push("CaptureLost"));
}

fn attach_routed(element: &Strong<DependencyObject>) {
    UIElement::add_handler(
        element,
        EventIndex(EVENT_UIELEMENT_POINTERPRESSED),
        on_routed_pressed,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        element,
        EventIndex(EVENT_UIELEMENT_POINTERMOVED),
        on_routed_moved,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        element,
        EventIndex(EVENT_UIELEMENT_POINTERRELEASED),
        on_routed_released,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        element,
        EventIndex(EVENT_UIELEMENT_POINTERCANCELED),
        on_routed_canceled,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        element,
        EventIndex(EVENT_UIELEMENT_POINTERCAPTURELOST),
        on_routed_capture_lost,
        std::ptr::null_mut(),
        None,
        false,
    );
}

#[test]
fn routed_pointer_canceled_and_capture_lost_when_manipulation_starts() {
    reset();
    let (root, border) = dm_root();
    CAPTURE_TARGET.with(|target| *target.borrow_mut() = Some(border.clone()));
    attach_routed(&border);
    let _id = register_direct_manipulation_handler(&border, handler_fns(), 7);

    send(&root, &touch(42, InputKind::PointerDown, 50.0, 50.0, 0));
    // Crossing the start threshold steals the pointer: PointerCanceled and PointerCaptureLost
    // are raised, and the move itself is no longer routed.
    send(&root, &touch(42, InputKind::PointerMove, 60.0, 50.0, 8 * MS));
    send(&root, &touch(42, InputKind::PointerMove, 110.0, 50.0, 16 * MS));
    send(&root, &touch(42, InputKind::PointerUp, 110.0, 50.0, 24 * MS));

    let log = ROUTED_LOG.with(|log| log.borrow().clone());
    assert_eq!(
        log,
        vec!["Pressed", "Canceled", "CaptureLost"],
        "the manipulation cancels the routed pointer and releases the capture; moves and the release are not routed"
    );
    assert_eq!(deltas(), vec![translation(50.0, 0.0)]);
}

#[test]
fn routed_events_continue_while_manipulation_is_preparing() {
    reset();
    let (root, border) = dm_root();
    attach_routed(&border);
    let _id = register_direct_manipulation_handler(&border, handler_fns(), 7);

    // A 5 px move stays below the 10 px start threshold: the manipulation is only preparing, so
    // routed pointer events still reach the element.
    send(&root, &touch(42, InputKind::PointerDown, 50.0, 50.0, 0));
    send(&root, &touch(42, InputKind::PointerMove, 55.0, 50.0, 8 * MS));
    send(&root, &touch(42, InputKind::PointerUp, 55.0, 50.0, 16 * MS));

    let log = ROUTED_LOG.with(|log| log.borrow().clone());
    assert_eq!(
        log,
        vec!["Pressed", "Moved", "Released"],
        "routed pointer events still reach the element before the manipulation starts"
    );
    assert!(deltas().is_empty(), "no delta is delivered before the start threshold");
    assert!(
        !events()
            .iter()
            .any(|event| matches!(event, Event::Completed { .. })),
        "a press that never started does not complete a manipulation"
    );
}

#[test]
fn cancel_direct_manipulations_cancels_registered_manipulation() {
    reset();
    let (root, border) = dm_root();
    let _id = register_direct_manipulation_handler(&border, handler_fns(), 7);

    send(&root, &touch(42, InputKind::PointerDown, 50.0, 50.0, 0));
    send(&root, &touch(42, InputKind::PointerMove, 60.0, 50.0, 8 * MS));
    send(&root, &touch(42, InputKind::PointerMove, 110.0, 50.0, 16 * MS));
    assert_eq!(deltas(), vec![translation(50.0, 0.0)]);

    assert!(
        UIElement::cancel_direct_manipulations(&border),
        "the active manipulation was cancelled"
    );
    send(&root, &touch(42, InputKind::PointerMove, 160.0, 50.0, 24 * MS));
    assert_eq!(
        deltas(),
        vec![translation(50.0, 0.0)],
        "a cancelled manipulation stops receiving deltas"
    );
    send(&root, &touch(42, InputKind::PointerUp, 160.0, 50.0, 32 * MS));
    assert!(
        events().iter().any(|event| matches!(
            event,
            Event::Completed {
                label: 7,
                is_inertial: false
            }
        )),
        "the cancelled manipulation completes on release"
    );
}
