//! Managed direct-manipulation tests (LAYT-05): handlers registered through
//! `register_direct_manipulation_handler` driven by `window_input` and pump time (`pump_at`).
//!
//! Port of the Uno layer in `IDirectManipulationHandler.cs`, `DirectManipulation.cs`,
//! `DirectManipulationCollection.cs` and `InputManager.Pointers.ManagedDirectManip.cs`
//! (uno@2644c82a6f), with WinUI's routed-event contract from `PointerInputProcessor.cpp`.

mod support;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::range::Slider;
use uno_element::scrolling::{RangeBase, ScrollViewer, Thumb};
use uno_element::selectors::list_box::ListBox;
use uno_element::{
    Border, Button, ColumnDefinition, ColumnDefinitionCollection, ContentControl, Control,
    ControlTemplate, DirectManipulationHandlerFns, DmCompletedArgs, DmContact, DmDeltaArgs,
    DmHandlerId, DmInertiaStartingArgs, EventIndex, FlyoutBase, Grid, ItemCollection, ItemsControl,
    ItemsPanelTemplate, ItemsPresenter, ManipulationDelta, ManipulationModes, MenuFlyout,
    MenuFlyoutItem, PointerDeviceType, PointerRoutedEventArgs, Rectangle, RoutedEventArgs,
    ScrollContentPresenter, StackPanel, TemplateContext, TemplateFactory, UIElement,
    MANIPULATION_MODE_NONE,
    MANIPULATION_MODE_SCALE, MANIPULATION_MODE_TRANSLATE_INERTIA, MANIPULATION_MODE_TRANSLATE_X, MANIPULATION_MODE_TRANSLATE_Y,
    register_direct_manipulation_handler, unregister_direct_manipulation_handler, prepare_frame, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_host::services::{
    HOST_SERVICES_ABI_VERSION, HOST_SERVICES_V1_SIZE, HostServices, install,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_UIELEMENT_POINTERCANCELED, EVENT_UIELEMENT_POINTERCAPTURELOST,
    EVENT_UIELEMENT_POINTERMOVED, EVENT_UIELEMENT_POINTERPRESSED,
    EVENT_UIELEMENT_POINTERRELEASED, PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_PANEL_BACKGROUND,
};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, PROP_COLUMNDEFINITION_WIDTH, PROP_CONTROL_BACKGROUND, PROP_GRID_COLUMN,
    PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE,
    PROP_SCROLLVIEWER_ISHORIZONTALRAILENABLED, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED,
    PROP_SCROLLVIEWER_ISVERTICALRAILENABLED, PROP_SCROLLVIEWER_ZOOMMODE, PROP_UIELEMENT_CONTEXTFLYOUT,
    TYPE_LISTBOXITEM,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_styling::{Setter, SetterBaseCollection, Style};
use uno_types::{GridLength, GridUnitType, Point, SizeF, Thickness};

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
    /// What `on_delta` got, for the fields that `Event` does not have (13-04).
    static SAMPLES: RefCell<Vec<DmDeltaArgs>> = const { RefCell::new(Vec::new()) };
    static COMPLETED_AT: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

fn reset() {
    EVENTS.with(|events| events.borrow_mut().clear());
    STARTING_MODE.with(|mode| mode.set(MANIPULATION_MODE_TRANSLATE_X));
    CLAIM_INERTIA.with(|claim| claim.set(false));
    INNER_CONSUME_LIMIT.with(|limit| limit.set(0.0));
    FRAME_REQUESTS.with(|frames| frames.borrow_mut().clear());
    ROUTED_LOG.with(|log| log.borrow_mut().clear());
    CAPTURE_TARGET.with(|target| *target.borrow_mut() = None);
    SAMPLES.with(|samples| samples.borrow_mut().clear());
    COMPLETED_AT.with(|at| at.borrow_mut().clear());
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
    SAMPLES.with(|samples| samples.borrow_mut().push(*args));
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
    COMPLETED_AT.with(|at| at.borrow_mut().extend(args.map(|args| args.timestamp_us)));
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

// ---- Two fingers (13-04) ----

/// The fingers on one window. Each event comes 8 ms after the one before it.
struct Hand<'a> {
    root: &'a support::TestRoot,
    now_ms: Cell<u64>,
    places: RefCell<HashMap<u32, (f64, f64)>>,
    down: support::FingersDown,
}

impl Hand<'_> {
    fn on(root: &support::TestRoot) -> Hand<'_> {
        Hand { root, now_ms: Cell::new(1000), places: RefCell::default(), down: Default::default() }
    }

    fn send(&self, kind: InputKind, id: u32) {
        self.wait(8);
        let (x, y) = self.places.borrow()[&id];
        let mut event = touch(id, kind, x, y, self.now_ms.get() * MS);
        event.flags = event.flags & !UNO_INPUT_FLAG_PRIMARY | self.down.primary_flag(kind, id);
        if event.flags & UNO_INPUT_FLAG_IN_CONTACT != 0 {
            event.flags |= UNO_INPUT_FLAG_LEFT_BUTTON;
        }
        send(self.root, &event);
    }

    /// Lets time pass without an event, so that no finger is fast when it lifts.
    fn wait(&self, ms: u64) {
        self.now_ms.set(self.now_ms.get() + ms);
    }

    fn down(&self, id: u32, (x, y): (f64, f64)) {
        self.places.borrow_mut().insert(id, (x, y));
        self.send(InputKind::PointerDown, id);
    }

    fn by(&self, id: u32, dx: f64, dy: f64) {
        let (x, y) = self.places.borrow()[&id];
        self.places.borrow_mut().insert(id, (x + dx, y + dy));
        self.send(InputKind::PointerMove, id);
    }

    fn up(&self, id: u32) {
        self.send(InputKind::PointerUp, id);
    }

    fn cancel(&self, id: u32) {
        self.send(InputKind::PointerCancel, id);
    }
}

/// The ways a finger leaves.
const ENDS: [InputKind; 2] = [InputKind::PointerUp, InputKind::PointerCancel];

fn starts() -> usize {
    events().iter().filter(|event| matches!(event, Event::Starting { .. })).count()
}

fn completions() -> usize {
    events().iter().filter(|event| matches!(event, Event::Completed { .. })).count()
}

/// How far the deltas went together, and by which factor.
fn total() -> (f64, f64, f64) {
    deltas().iter().fold((0.0, 0.0, 1.0), |(x, y, scale), delta| {
        (x + delta.translation.x, y + delta.translation.y, scale * f64::from(delta.scale))
    })
}

#[track_caller]
fn assert_total(expected: (f64, f64, f64), what: &str) {
    let (x, y, scale) = total();
    assert!(
        (x - expected.0).abs() < 0.01 && (y - expected.1).abs() < 0.01 && (scale - expected.2).abs() < 0.01,
        "{what}: moved and scaled by {:?}, expected {expected:?}",
        (x, y, scale)
    );
}

/// The border of `dm_root` with a handler that claims `modes`.
fn claimed_root(modes: ManipulationModes) -> (support::TestRoot, Strong<DependencyObject>) {
    reset();
    STARTING_MODE.with(|mode| mode.set(modes));
    let (root, border) = dm_root();
    register_direct_manipulation_handler(&border, handler_fns(), 7);
    (root, border)
}

const PAN_AND_ZOOM: ManipulationModes = MANIPULATION_MODE_TRANSLATE_X | MANIPULATION_MODE_SCALE;

#[test]
fn two_fingers_are_one_manipulation() {
    let (root, _border) = claimed_root(PAN_AND_ZOOM);
    let hand = Hand::on(&root);
    hand.down(1, (160.0, 100.0));
    hand.down(2, (60.0, 100.0));
    hand.by(1, 10.0, 0.0);
    assert!(deltas().is_empty(), "the start distance is not made up for");
    hand.by(1, 55.0, 0.0);
    hand.by(2, -55.0, 0.0);
    assert_total((0.0, 0.0, 2.0), "from 110 px apart to 220 px");
    let last = *samples().last().expect("delta");
    assert_eq!((last.pointer_count, last.pointer_distance), (2, 220.0));
    assert_eq!(starts(), 1, "the second finger is not offered to the handler that has the first");

    hand.by(1, 40.0, 0.0);
    hand.by(2, 40.0, 0.0);
    assert_total((40.0, 0.0, 2.0), "both fingers 40 px the same way");
}

#[test]
fn a_slow_pinch_starts_by_the_distance_between_the_fingers() {
    let (root, border) = claimed_root(PAN_AND_ZOOM);
    attach_routed(&border);
    let hand = Hand::on(&root);
    let is_lost = || ROUTED_LOG.with(|log| log.borrow().iter().filter(|name| **name == "Canceled").count());
    hand.down(1, (120.0, 100.0));
    hand.down(2, (80.0, 100.0));
    for _ in 0..4 {
        hand.by(1, 1.0, 0.0);
        hand.by(2, -1.0, 0.0);
    }
    assert_eq!(is_lost(), 0, "4 px each are 8 px of distance");
    hand.by(1, 1.0, 0.0);
    hand.by(2, -1.0, 0.0);
    assert_eq!(is_lost(), 2, "5 px each are 10 px of distance: both pointers are cancelled");
    assert!(deltas().is_empty(), "the start distance is not made up for");
    hand.by(1, 1.0, 0.0);
    assert_total((0.5, 0.0, 51.0 / 50.0), "one step of one finger");

    // Without zoom, across the axis of the pan.
    let (root, border) = claimed_root(MANIPULATION_MODE_TRANSLATE_Y);
    attach_routed(&border);
    let hand = Hand::on(&root);
    hand.down(1, (120.0, 100.0));
    hand.down(2, (80.0, 100.0));
    for _ in 0..30 {
        hand.by(1, 1.0, 0.0);
        hand.by(2, -1.0, 0.0);
    }
    assert_eq!((is_lost(), deltas().len()), (0, 0), "nothing starts");
}

// ---- trees for two fingers ----

fn set(element: &DependencyObject, property: u32, value: Value) {
    element.set_value(PropertyIndex(property), value).expect("property");
}

fn sized(element: Strong<DependencyObject>, width: f64, height: f64) -> Strong<DependencyObject> {
    support::set_f64(&element, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&element, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    support::set_enum(&element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    element
}

/// `children` with their left and top in a Grid of this size that can be hit.
fn grid(width: f64, height: f64, children: &[(&Strong<DependencyObject>, f64, f64)]) -> Strong<DependencyObject> {
    let grid = sized(Grid::create(), width, height);
    set_panel_background(&grid);
    for (child, left, top) in children {
        let margin = Thickness { left: *left, top: *top, right: 0.0, bottom: 0.0 };
        support::set_thickness(child, PROP_FRAMEWORKELEMENT_MARGIN, margin);
        support::append_child(&grid, child);
    }
    grid
}

fn templated(
    control: Strong<DependencyObject>,
    template: fn(&mut TemplateContext) -> Strong<DependencyObject>,
) -> Strong<DependencyObject> {
    let template = ControlTemplate::create_for_target(control.type_index(), TemplateFactory::new(template));
    Control::set_template(&control, Some(&template)).expect("Template");
    control
}

fn viewer_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    let presenter = ScrollContentPresenter::create();
    cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
    Border::set_child(&root, Some(&presenter)).expect("child");
    root
}

/// A ScrollViewer that scrolls `content` on both axes when it is larger. Without inertia, so that
/// a test does not depend on how fast a finger lifts.
fn viewer(width: f64, height: f64, content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let viewer = sized(templated(ScrollViewer::create(), viewer_template), width, height);
    ContentControl::set_content(&viewer, Value::Object(content.clone())).expect("Content");
    set(&viewer, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(1));
    set(&viewer, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(1));
    set(&viewer, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, Value::Bool(false));
    // The style does this; the property itself is Enabled.
    set(&viewer, PROP_SCROLLVIEWER_ZOOMMODE, Value::Enum(0));
    viewer
}

fn zoomable(viewer: Strong<DependencyObject>) -> Strong<DependencyObject> {
    set(&viewer, PROP_SCROLLVIEWER_ZOOMMODE, Value::Enum(1));
    viewer
}

fn load(content: &Strong<DependencyObject>) -> support::TestRoot {
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 400.0 }, 1.0);
    root.set_content(content);
    // A list prepares its items in a few rounds.
    for _ in 0..4 {
        root.layout().expect("layout");
        root.pump();
    }
    root
}

fn offsets(root: &support::TestRoot, viewer: &DependencyObject) -> (f64, f64) {
    root.pump();
    root.layout().expect("layout");
    (ScrollViewer::horizontal_offset(viewer), ScrollViewer::vertical_offset(viewer))
}

fn button_template(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    set_background(&root);
    root
}

thread_local! {
    static CLICKS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn on_click(label: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    CLICKS.with(|clicks| clicks.borrow_mut().push(label as usize));
}

fn clicks() -> Vec<usize> {
    CLICKS.with(|clicks| std::mem::take(&mut *clicks.borrow_mut()))
}

/// A Button that writes its label into `clicks` and its pointer events into `ROUTED_LOG`.
fn button(label: usize, width: f64, height: f64) -> Strong<DependencyObject> {
    let button = sized(templated(Button::create(), button_template), width, height);
    UIElement::add_handler(&button, EventIndex(EVENT_BUTTONBASE_CLICK), on_click, label as *mut c_void, None, false);
    for (event, handler) in [
        (EVENT_UIELEMENT_POINTERCANCELED, on_routed_canceled as extern "C" fn(_, &_, &mut _)),
        (EVENT_UIELEMENT_POINTERCAPTURELOST, on_routed_capture_lost),
    ] {
        UIElement::add_handler(&button, EventIndex(event), handler, std::ptr::null_mut(), None, true);
    }
    button
}

fn routed() -> Vec<&'static str> {
    ROUTED_LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

/// Two buttons side by side, each as high as the content of the ScrollViewer around them. The
/// Border around it counts in `starts` what the handlers are asked, and claims nothing.
struct Buttons {
    root: support::TestRoot,
    viewer: Strong<DependencyObject>,
}

const LEFT: (f64, f64) = (50.0, 100.0);
const RIGHT: (f64, f64) = (150.0, 100.0);

impl Buttons {
    fn new() -> Buttons {
        reset();
        clicks();
        STARTING_MODE.with(|mode| mode.set(MANIPULATION_MODE_NONE));
        let content = grid(200.0, 60_000.0, &[(&button(1, 100.0, 60_000.0), 0.0, 0.0), (&button(2, 100.0, 60_000.0), 100.0, 0.0)]);
        let viewer = viewer(200.0, 200.0, &content);
        let page = border_at(0.0, 0.0, 200.0, 200.0);
        Border::set_child(&page, Some(&viewer)).expect("Child");
        register_direct_manipulation_handler(&page, handler_fns(), 9);
        Buttons { root: load(&page), viewer }
    }

    fn offset(&self) -> f64 {
        offsets(&self.root, &self.viewer).1
    }
}

fn samples() -> Vec<DmDeltaArgs> {
    SAMPLES.with(|samples| samples.borrow().clone())
}

// ---- the fields for the handlers ----

#[test]
fn a_delta_says_how_many_fingers_made_it_and_where_they_were() {
    let (root, _border) = claimed_root(PAN_AND_ZOOM);
    let hand = Hand::on(&root);
    hand.down(1, (100.0, 100.0));
    hand.by(1, 10.0, 0.0);
    hand.by(1, 20.0, 0.0);
    let one = samples()[0];
    assert_eq!((one.pointer_count, one.pointer_distance), (1, 0.0));
    assert_eq!((one.previous_position, one.position), (Point { x: 110.0, y: 100.0 }, Point { x: 130.0, y: 100.0 }));

    hand.down(2, (30.0, 100.0));
    hand.by(2, -20.0, 0.0);
    let two = samples()[1];
    assert_eq!((two.pointer_count, two.pointer_distance), (2, 120.0));
    assert_eq!((two.previous_position, two.position), (Point { x: 80.0, y: 100.0 }, Point { x: 70.0, y: 100.0 }));

    hand.up(2);
    hand.by(1, 5.0, 0.0);
    let last = *samples().last().expect("delta");
    assert_eq!((last.pointer_count, last.pointer_distance), (1, 0.0));
    assert_eq!((last.previous_position.x, last.position.x), (130.0, 135.0));
    hand.wait(100);
    hand.up(1);
    assert_eq!(COMPLETED_AT.with(|at| at.borrow().clone()), [hand.now_ms.get() * 1000], "the time of the release");
}

/// What the inner handler uses does not move the centre that the outer one hears of.
#[test]
fn the_previous_position_is_the_same_for_every_handler() {
    reset();
    INNER_CONSUME_LIMIT.with(|limit| limit.set(30.0));
    let (outer, inner) = (border_at(0.0, 0.0, 200.0, 200.0), border_at(0.0, 0.0, 100.0, 100.0));
    Border::set_child(&outer, Some(&inner)).expect("inner");
    register_direct_manipulation_handler(&outer, handler_fns(), 2);
    register_direct_manipulation_handler(&inner, handler_fns(), 1);
    let root = load(&outer);
    let hand = Hand::on(&root);
    hand.down(1, (50.0, 50.0));
    hand.by(1, 10.0, 0.0);
    hand.by(1, 50.0, 0.0);
    let heard: Vec<_> = samples().iter().map(|args| (args.delta.translation.x, args.previous_position.x)).collect();
    assert_eq!(heard, [(50.0, 60.0), (20.0, 60.0)]);
}

// ---- fingers that come and go ----

#[test]
fn a_second_finger_in_a_long_pan_makes_no_jump() {
    let (root, _border) = claimed_root(PAN_AND_ZOOM);
    let hand = Hand::on(&root);
    hand.down(1, (10.0, 100.0));
    hand.by(1, 10.0, 0.0);
    hand.by(1, 100.0, 0.0);
    hand.by(1, 100.0, 0.0);
    assert_total((200.0, 0.0, 1.0), "the pan of the first finger");
    hand.down(2, (100.0, 100.0));
    hand.by(1, 0.0, 0.0);
    hand.by(2, 0.0, 0.0);
    assert_total((200.0, 0.0, 1.0), "the second finger came, and nobody moved");
    hand.by(1, 1.0, 0.0);
    hand.by(2, 1.0, 0.0);
    assert_total((201.0, 0.0, 1.0), "1 px each");
    assert_eq!((starts(), completions()), (1, 0));
}

#[test]
fn a_second_finger_joins_before_the_first_one_moves() {
    let (root, _border) = claimed_root(PAN_AND_ZOOM);
    let hand = Hand::on(&root);
    hand.down(1, (150.0, 100.0));
    hand.down(2, (50.0, 100.0));
    // The one that is held starts too, by its own distance.
    hand.by(2, -10.0, 0.0);
    assert!(deltas().is_empty());
    hand.by(2, -110.0, 0.0);
    assert_total((-55.0, 0.0, 2.0), "110 px to 220 px by one finger");
    assert_eq!(starts(), 1);
}

#[test]
fn the_pan_goes_on_when_either_finger_lifts() {
    for (leaves, stays, by_cancel) in [(1, 2, false), (2, 1, false), (1, 2, true), (2, 1, true)] {
        let what = format!("finger {leaves} leaves, by a cancel: {by_cancel}");
        let (root, _border) = claimed_root(PAN_AND_ZOOM | MANIPULATION_MODE_TRANSLATE_INERTIA);
        CLAIM_INERTIA.with(|claim| claim.set(true));
        let hand = Hand::on(&root);
        hand.down(1, (150.0, 100.0));
        hand.down(2, (50.0, 100.0));
        hand.by(1, 10.0, 0.0);
        hand.by(1, 20.0, 0.0);
        hand.by(2, 20.0, 0.0);
        let before = total();
        // It lifts 4 px further on: 2 px of the centre.
        if by_cancel {
            hand.cancel(leaves);
            assert_eq!(total(), before, "{what}: a cancel has no movement");
        } else {
            let (x, y) = hand.places.borrow()[&leaves];
            hand.places.borrow_mut().insert(leaves, (x + 4.0, y));
            hand.up(leaves);
            assert!((total().0 - before.0 - 2.0).abs() < 0.01, "{what}: {before:?} to {:?}", total());
        }
        let before = total();
        hand.by(stays, 0.0, 0.0);
        assert_eq!(total(), before, "{what}: the other did not move");
        hand.by(stays, 7.0, 0.0);
        let after = total();
        assert!((after.0 - before.0 - 7.0).abs() < 0.01 && after.2 == before.2, "{what}: {before:?} to {after:?}");
        assert_eq!(samples().last().expect("delta").pointer_count, 1);
        assert_eq!((starts(), completions()), (1, 0), "{what}");

        // Comes back: a scale again.
        hand.down(leaves, (100.0, 40.0));
        let before = total();
        hand.by(leaves, 0.0, -50.0);
        assert!(total().2 > before.2 * 1.1, "{what}: {before:?} to {:?}", total());
        hand.up(leaves);
        assert!(!events().iter().any(|event| matches!(event, Event::InertiaStarting { .. })), "{what}");
        assert_eq!((starts(), completions()), (1, 0), "{what}");

        // The last one, fast.
        for _ in 0..5 {
            hand.by(stays, 15.0, 0.0);
        }
        hand.up(stays);
        let inertias = events().iter().filter(|event| matches!(event, Event::InertiaStarting { .. })).count();
        assert_eq!((inertias, completions()), (1, 0), "{what}: coasts");
    }
}

#[test]
fn the_last_finger_without_speed_completes_once() {
    for (first, last) in [(1, 2), (2, 1)] {
        let (root, _border) = claimed_root(PAN_AND_ZOOM | MANIPULATION_MODE_TRANSLATE_INERTIA);
        CLAIM_INERTIA.with(|claim| claim.set(true));
        let hand = Hand::on(&root);
        hand.down(1, (150.0, 100.0));
        hand.down(2, (50.0, 100.0));
        hand.by(1, 10.0, 0.0);
        hand.by(2, 20.0, 0.0);
        hand.up(first);
        hand.wait(300);
        hand.up(last);
        assert_eq!(completions(), 1);
        assert!(!events().iter().any(|event| matches!(event, Event::InertiaStarting { .. })));
    }
}

#[test]
fn a_third_finger_changes_nothing() {
    let (root, _border) = claimed_root(PAN_AND_ZOOM);
    let hand = Hand::on(&root);
    hand.down(1, (150.0, 100.0));
    hand.down(2, (50.0, 100.0));
    for end in ENDS {
        // Once while the two prepare, once while they run.
        hand.down(3, (100.0, 50.0));
        hand.by(3, 60.0, 60.0);
        hand.send(end, 3);
        assert_eq!((deltas().len(), starts(), completions()), (0, 1, 0));
        hand.by(1, 10.0, 0.0);
        assert!(deltas().is_empty());
        hand.down(3, (100.0, 50.0));
        hand.by(3, 60.0, 60.0);
        hand.send(end, 3);
        assert_eq!((deltas().len(), starts(), completions()), (0, 1, 0));
        hand.up(1);
        hand.up(2);
        reset();
        STARTING_MODE.with(|mode| mode.set(PAN_AND_ZOOM));
        hand.down(1, (150.0, 100.0));
        hand.down(2, (50.0, 100.0));
    }
    // It stays while the others lift, and is still nobody's.
    hand.by(1, 10.0, 0.0);
    hand.down(3, (100.0, 50.0));
    hand.up(1);
    hand.up(2);
    let before = events();
    hand.by(3, 60.0, 0.0);
    hand.up(3);
    assert_eq!(events(), before);
}

/// T-13-10: whatever the order, no id stays, and the next press is the first one again.
#[test]
fn no_finger_stays_when_all_have_left() {
    for is_started in [false, true] {
        for order in [[1, 2, 3], [2, 1, 3], [3, 1, 2], [1, 3, 2], [2, 3, 1], [3, 2, 1]] {
            for (first, second) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                let what = format!("started: {is_started}, {order:?}, {first} {second}");
                let (root, border) = claimed_root(PAN_AND_ZOOM);
                let hand = Hand::on(&root);
                hand.down(1, (150.0, 100.0));
                hand.down(2, (50.0, 100.0));
                if is_started {
                    hand.by(1, 10.0, 0.0);
                }
                hand.down(3, (100.0, 50.0));
                hand.send(ENDS[first], order[0]);
                hand.send(ENDS[second], order[1]);
                hand.send(ENDS[first], order[2]);
                assert_eq!(completions(), usize::from(is_started), "{what}");

                // Each id: below the start distance the elements have it, then it pans.
                attach_routed(&border);
                for id in 1..=3 {
                    EVENTS.with(|events| events.borrow_mut().clear());
                    routed();
                    hand.down(id, (100.0, 100.0));
                    hand.by(id, 5.0, 0.0);
                    assert_eq!(routed(), ["Pressed", "Moved"], "{what}: id {id}");
                    hand.by(id, 5.0, 0.0);
                    hand.by(id, 5.0, 0.0);
                    hand.up(id);
                    assert_eq!((starts(), total().0, completions()), (1, 5.0, 1), "{what}: id {id}");
                }
            }
        }
    }
}

#[test]
fn a_manipulation_that_was_cancelled_leaves_no_finger() {
    for (is_started, end) in [(false, ENDS[0]), (true, ENDS[0]), (false, ENDS[1]), (true, ENDS[1])] {
        let (root, border) = claimed_root(PAN_AND_ZOOM);
        let hand = Hand::on(&root);
        hand.down(1, (150.0, 100.0));
        hand.down(2, (50.0, 100.0));
        if is_started {
            hand.by(1, 10.0, 0.0);
        }
        UIElement::cancel_direct_manipulations(&border);
        hand.by(1, 30.0, 0.0);
        hand.by(2, 30.0, 0.0);
        assert!(deltas().is_empty(), "nothing is fed any more");
        hand.send(end, 1);
        hand.send(end, 2);
        assert_eq!(completions(), usize::from(is_started));

        EVENTS.with(|events| events.borrow_mut().clear());
        hand.down(1, (100.0, 100.0));
        hand.by(1, 10.0, 0.0);
        hand.by(1, 5.0, 0.0);
        assert_eq!((starts(), total().0), (1, 5.0), "the next press works");
    }
}

#[test]
fn an_id_that_is_pressed_twice_is_one_finger() {
    for is_started in [false, true] {
        for id in [1, 2, 3] {
            let (root, _border) = claimed_root(PAN_AND_ZOOM);
            let hand = Hand::on(&root);
            for pressed in 1..=id {
                hand.down(pressed, (40.0 * f64::from(pressed), 100.0));
                if is_started && pressed == 1 {
                    hand.by(1, 10.0, 0.0);
                }
            }
            hand.down(id, (140.0, 100.0));
            for lifted in 1..=id {
                hand.up(lifted);
            }
            let (started, ended) = (starts(), completions());
            // An id alone was pressed twice: its first press ended like a cancel.
            assert_eq!(started, if id == 1 { 2 } else { 1 }, "started: {is_started}, id {id}");
            assert_eq!(ended, usize::from(is_started), "started: {is_started}, id {id}");
            hand.down(id, (100.0, 100.0));
            hand.by(id, 10.0, 0.0);
            EVENTS.with(|events| events.borrow_mut().clear());
            hand.by(id, 10.0, 0.0);
            assert_total((10.0, 0.0, 1.0), "one manipulation");
        }
    }
}

/// The host may never hear of a finger again that it lost, so a new one is no second finger.
#[test]
fn no_finger_joins_one_that_the_host_lost() {
    let (root, _border) = claimed_root(PAN_AND_ZOOM);
    let hand = Hand::on(&root);
    hand.down(1, (150.0, 100.0));
    hand.by(1, 10.0, 0.0);
    hand.send(InputKind::PointerCaptureLost, 1);
    hand.down(2, (50.0, 100.0));
    hand.by(2, 10.0, 0.0);
    hand.by(2, 30.0, 0.0);
    assert_total((30.0, 0.0, 1.0), "a pan of its own");
    assert_eq!(starts(), 2);
    hand.up(2);

    // The first one is there after all.
    hand.by(1, 5.0, 0.0);
    hand.down(2, (55.0, 100.0));
    EVENTS.with(|events| events.borrow_mut().clear());
    hand.by(2, -110.0, 0.0);
    assert_total((-55.0, 0.0, 2.0), "a pinch");
}

/// A finger is gone, and its release never came (T-13-31): dropped by the host, or refused. The next
/// first finger taps and pans as if it had come, and the lost one does nothing when it is seen again.
#[test]
fn a_finger_whose_end_got_lost_does_not_stay() {
    for pans in [false, true] {
        // The next finger has a new id, or the same one.
        for next in [2, 1] {
            let what = format!("the first one pans: {pans}, the next one is {next}");
            let buttons = Buttons::new();
            let hand = Hand::on(&buttons.root);
            hand.down(1, LEFT);
            if pans {
                hand.by(1, 0.0, -10.0);
                hand.by(1, 0.0, -20.0);
            }
            hand.down.lift(1);
            let before = buttons.offset();
            assert_eq!(before, if pans { 20.0 } else { 0.0 }, "{what}");

            hand.down(next, RIGHT);
            assert_eq!(routed(), ["Canceled", "CaptureLost"], "{what}: the first button lets go");
            hand.up(next);
            assert_eq!(clicks(), [2], "{what}: a tap");

            hand.down(next, RIGHT);
            hand.by(next, 0.0, -10.0);
            hand.by(next, 0.0, -30.0);
            assert_eq!(buttons.offset(), before + 30.0, "{what}: a pan goes with the finger");
            routed();
            if next != 1 {
                hand.by(1, 0.0, 50.0);
                assert!(routed().is_empty(), "{what}: the lost one comes back");
            }
            hand.by(next, 0.0, -5.0);
            assert_eq!(buttons.offset(), before + 35.0, "{what}");
            hand.up(next);
            routed();
            if next != 1 {
                hand.by(1, 0.0, 50.0);
                hand.up(1);
                assert!(routed().is_empty(), "{what}: the lost one lifts last");
                assert_eq!(buttons.offset(), before + 35.0, "{what}");
            }
            assert!(clicks().is_empty(), "{what}");
            assert!(!ScrollViewer::is_in_manipulation(&buttons.viewer), "{what}");
        }
    }
}

#[test]
fn a_pen_and_a_finger_stay_apart() {
    for pen_first in [true, false] {
        let (root, _border) = claimed_root(PAN_AND_ZOOM);
        let hand = Hand::on(&root);
        let pen = |kind, x| {
            hand.wait(8);
            let mut event = touch(5, kind, x, 100.0, hand.now_ms.get() * MS);
            event.device = PointerDeviceKind::Pen;
            send(&root, &event);
        };
        if pen_first {
            pen(InputKind::PointerDown, 150.0);
            hand.down(1, (50.0, 100.0));
        } else {
            hand.down(1, (50.0, 100.0));
            pen(InputKind::PointerDown, 150.0);
        }
        assert_eq!(starts(), 2, "the pen first: {pen_first}");
        pen(InputKind::PointerMove, 160.0);
        pen(InputKind::PointerMove, 180.0);
        hand.by(1, 10.0, 0.0);
        hand.by(1, 20.0, 0.0);
        assert_total((40.0, 0.0, 1.0), "two pans");
    }
}

#[test]
fn fingers_on_areas_without_a_common_handler_are_two_manipulations() {
    reset();
    let (left, right) = (border_at(0.0, 0.0, 100.0, 200.0), border_at(0.0, 0.0, 100.0, 200.0));
    register_direct_manipulation_handler(&left, handler_fns(), 1);
    register_direct_manipulation_handler(&right, handler_fns(), 2);
    let root = load(&grid(200.0, 200.0, &[(&left, 0.0, 0.0), (&right, 100.0, 0.0)]));
    let hand = Hand::on(&root);
    hand.down(1, LEFT);
    hand.down(2, RIGHT);
    hand.by(1, 10.0, 0.0);
    hand.by(2, -10.0, 0.0);
    hand.by(1, 20.0, 0.0);
    hand.by(2, -30.0, 0.0);
    let heard: Vec<_> = events()
        .into_iter()
        .filter_map(|event| match event {
            Event::Delta { label, delta, .. } => Some((label, delta)),
            _ => None,
        })
        .collect();
    assert_eq!(heard, [(1, translation(20.0, 0.0)), (2, translation(-30.0, 0.0))]);
}

// ---- taps ----

#[test]
fn overlapping_taps_click_both_buttons() {
    let buttons = Buttons::new();
    let hand = Hand::on(&buttons.root);
    hand.down(1, LEFT);
    hand.down(2, RIGHT);
    hand.up(1);
    assert_eq!(clicks(), [1]);
    assert_eq!(routed(), ["CaptureLost"], "its own release, and only the first one's");
    hand.up(2);
    assert_eq!(clicks(), [2]);
    assert_eq!(routed(), ["CaptureLost"]);
    assert_eq!(starts(), 1);
}

#[test]
fn the_held_finger_goes_up_first() {
    let buttons = Buttons::new();
    let hand = Hand::on(&buttons.root);
    hand.down(1, LEFT);
    hand.down(2, RIGHT);
    hand.up(2);
    hand.up(1);
    assert_eq!(clicks(), [2, 1]);

    hand.down(1, LEFT);
    hand.down(2, RIGHT);
    hand.up(2);
    assert_eq!(clicks(), [2]);
    hand.by(1, 0.0, -10.0);
    assert_eq!(buttons.offset(), 0.0, "the start distance");
    hand.by(1, 0.0, -30.0);
    assert_eq!(buttons.offset(), 30.0, "the area pans as with one finger");
    hand.up(1);
    assert!(clicks().is_empty(), "the finger that pans clicks nothing");
}

#[test]
fn the_first_finger_leaves_while_the_second_is_held() {
    for by_cancel in [false, true] {
        let buttons = Buttons::new();
        let hand = Hand::on(&buttons.root);
        let leave = |id| if by_cancel { hand.cancel(id) } else { hand.up(id) };
        let first_click: &[usize] = if by_cancel { &[] } else { &[1] };

        hand.down(1, LEFT);
        hand.down(2, RIGHT);
        leave(1);
        assert_eq!(clicks(), first_click, "by a cancel: {by_cancel}");
        hand.by(2, 0.0, -8.0);
        hand.up(2);
        assert_eq!(clicks(), [2], "8 px are still a tap");
        assert_eq!((buttons.offset(), starts()), (0.0, 1));

        hand.down(1, LEFT);
        hand.down(2, RIGHT);
        hand.by(2, 0.0, -6.0);
        leave(1);
        clicks();
        hand.by(2, 0.0, -4.0);
        assert_eq!(buttons.offset(), 0.0, "10 px from its own press start");
        hand.by(2, 0.0, -30.0);
        assert_eq!(buttons.offset(), 30.0);
        hand.up(2);
        assert_eq!((clicks().len(), starts()), (0, 2), "one press of each pair is offered");
    }
}

#[test]
fn a_finger_that_stops_a_coast_does_not_click_and_the_second_one_does() {
    let buttons = Buttons::new();
    set(&buttons.viewer, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, Value::Bool(true));
    let hand = Hand::on(&buttons.root);
    hand.down(1, LEFT);
    for _ in 0..8 {
        hand.by(1, 0.0, -20.0);
    }
    hand.up(1);
    assert!(ScrollViewer::is_fling_running(&buttons.viewer));
    prepare_frame(&buttons.root.content_root(), 40 * MS).expect("frame");
    buttons.root.pump_at(40 * MS);
    assert!(ScrollViewer::is_fling_running(&buttons.viewer), "it coasts");
    clicks();

    hand.down(3, LEFT);
    assert!(!ScrollViewer::is_fling_running(&buttons.viewer), "the finger stops it");
    hand.down(4, RIGHT);
    hand.up(4);
    assert_eq!(clicks(), [2]);
    // The first one pans on, and its button hears nothing of it.
    hand.down(4, RIGHT);
    routed();
    let before = buttons.offset();
    hand.by(3, 0.0, 10.0);
    hand.by(3, 0.0, 30.0);
    assert_eq!(buttons.offset(), before - 15.0, "two fingers, one moves");
    assert_eq!(routed(), ["Canceled", "CaptureLost"], "only the second one had a button");
    hand.up(3);
    hand.up(4);
    assert!(clicks().is_empty());
}

#[test]
fn no_finger_of_a_manipulation_clicks() {
    // The second one before the start, and after it.
    for joins_late in [false, true] {
        let buttons = Buttons::new();
        let hand = Hand::on(&buttons.root);
        hand.down(1, LEFT);
        if joins_late {
            hand.by(1, 0.0, -10.0);
            assert_eq!(routed(), ["Canceled", "CaptureLost"]);
            hand.down(2, RIGHT);
            assert_eq!(routed(), ["Canceled"], "it never had a press or a capture");
        } else {
            hand.down(2, RIGHT);
            assert!(routed().is_empty());
            hand.by(1, 0.0, -10.0);
            assert_eq!(routed(), ["Canceled", "CaptureLost", "Canceled", "CaptureLost"]);
        }
        // A third one, under which a button stands too.
        hand.down(3, RIGHT);
        hand.up(3);
        hand.up(1);
        hand.up(2);
        assert_eq!((clicks().len(), routed().len()), (0, 0), "late: {joins_late}");
    }

    // A third one beside two taps.
    let buttons = Buttons::new();
    let hand = Hand::on(&buttons.root);
    hand.down(1, LEFT);
    hand.down(2, RIGHT);
    hand.down(3, RIGHT);
    hand.up(3);
    assert!(clicks().is_empty());
    hand.up(1);
    hand.up(2);
    assert_eq!(clicks(), [1, 2]);
}

// ---- areas in areas ----

/// The Fluent shape of a list: a ScrollViewer around the ItemsPresenter.
fn list_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let viewer = viewer(f64::NAN, f64::NAN, &ItemsPresenter::create());
    for alignment in [PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT] {
        support::set_enum(&viewer, alignment, 3);
    }
    cx.register_name("ScrollViewer", &viewer).expect("ScrollViewer");
    viewer
}

fn stack_panel(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    StackPanel::create()
}

/// A ListBox of 100 x 150 px, `count` items of 30 px high, and its ScrollViewer.
fn list(count: usize) -> Strong<DependencyObject> {
    let list = sized(templated(ListBox::create(), list_template), 100.0, 150.0);
    ItemsControl::set_items_panel(&list, Some(&ItemsPanelTemplate::create(TemplateFactory::new(stack_panel)))).expect("ItemsPanel");
    let style = Style::create_for_target(TypeIndex(TYPE_LISTBOXITEM));
    let height = Setter::create_with(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(30.0));
    SetterBaseCollection::add(&Style::setters(&style), &height).expect("setter");
    ItemsControl::set_item_container_style(&list, Some(&style)).expect("ItemContainerStyle");
    let items = ItemsControl::items(&list);
    for index in 0..count {
        ItemCollection::append(&items, Value::I32(index as i32));
    }
    list
}

fn viewer_of(list: &DependencyObject) -> Strong<DependencyObject> {
    Control::template_root(list).expect("ScrollViewer")
}

/// A row captures nothing, and hears once that its finger is gone: of a pan, and of a finger that the
/// system takes away. A handler cannot capture the pointer then (PointerInputProcessor.cpp:423-470).
#[test]
fn a_row_hears_that_its_finger_was_taken() {
    extern "C" fn capture(_: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
        let pointer = args.payload::<PointerRoutedEventArgs>().expect("a pointer").pointer();
        let row = uno_base::Weak::from_ref(sender).upgrade().expect("the row");
        assert!(!UIElement::capture_pointer(&row, &pointer), "the finger is gone");
    }
    for pan in [true, false] {
        reset();
        let list = list(100);
        let root = load(&list);
        // The finger is over the next row when the pan starts.
        let rows = [0, 1].map(|index| {
            templated(ItemsControl::container_from_index(&list, index).expect("a row"), button_template)
        });
        root.layout().expect("layout");
        attach_routed(&rows[0]);
        UIElement::add_handler(&rows[0], EventIndex(EVENT_UIELEMENT_POINTERCAPTURELOST), capture, std::ptr::null_mut(), None, false);
        let hand = Hand::on(&root);
        hand.down(1, (50.0, 25.0));
        if pan {
            hand.by(1, 0.0, 20.0);
            hand.by(1, 0.0, -40.0);
            hand.up(1);
        } else {
            hand.cancel(1);
        }
        let heard = routed();
        assert_eq!(heard.first(), Some(&"Pressed"), "by a pan: {pan}");
        assert_eq!(heard.iter().filter(|name| **name == "CaptureLost").count(), 1, "by a pan: {pan}: {heard:?}");
        assert!(!heard.contains(&"Released"), "by a pan: {pan}: {heard:?}");
    }
}

#[test]
fn fingers_on_two_lists_of_one_page_stay_apart() {
    let (left, right) = (list(100), list(100));
    let page = zoomable(viewer(200.0, 200.0, &grid(200.0, 1000.0, &[(&left, 0.0, 0.0), (&right, 100.0, 0.0)])));
    let root = load(&page);
    let (left, right) = (viewer_of(&left), viewer_of(&right));
    assert_eq!(ScrollViewer::scrollable_height(&left), 100.0 * 30.0 - 150.0);
    ScrollViewer::change_view_with_animation(&right, None, Some(300.0), None, true).expect("ChangeView");
    assert_eq!(offsets(&root, &right).1, 300.0);

    let hand = Hand::on(&root);
    hand.down(1, LEFT);
    hand.down(2, RIGHT);
    for _ in 0..5 {
        hand.by(1, 0.0, -10.0);
        hand.by(2, 0.0, 10.0);
    }
    assert_eq!(offsets(&root, &left).1, 40.0, "the first list follows the finger that goes up");
    assert_eq!(offsets(&root, &right).1, 260.0, "the second one follows the one that goes down");
    assert_eq!(offsets(&root, &page).1, 0.0);
    assert_eq!(ScrollViewer::zoom_factor(&page), 1.0);
}

#[test]
fn fingers_on_two_lists_without_a_scroll_range_join_at_the_page() {
    let (left, right) = (list(2), list(2));
    let page = zoomable(viewer(200.0, 200.0, &grid(200.0, 1000.0, &[(&left, 0.0, 0.0), (&right, 100.0, 0.0)])));
    let root = load(&page);
    assert_eq!(ItemsControl::container_from_index(&left, 1).map(|item| UIElement::render_size(&item).height), Some(30.0));
    assert_eq!(ScrollViewer::scrollable_height(&viewer_of(&left)), 0.0);
    let hand = Hand::on(&root);
    hand.down(1, (50.0, 20.0));
    hand.down(2, (150.0, 20.0));
    hand.by(1, -10.0, 0.0);
    hand.by(1, -55.0, 0.0);
    hand.by(2, 55.0, 0.0);
    root.pump();
    let zoom = ScrollViewer::zoom_factor(&page);
    assert!((zoom - 2.0).abs() < 0.01, "110 px to 220 px: {zoom}");
}

#[test]
fn a_finger_outside_does_not_zoom_the_inner_area() {
    for inner_first in [true, false] {
        let inner = zoomable(viewer(100.0, 150.0, &grid(100.0, 1000.0, &[])));
        let outer = zoomable(viewer(200.0, 200.0, &grid(200.0, 1000.0, &[(&inner, 0.0, 0.0)])));
        let root = load(&outer);
        let hand = Hand::on(&root);
        if inner_first {
            hand.down(1, LEFT);
            hand.down(2, RIGHT);
        } else {
            hand.down(2, RIGHT);
            hand.down(1, LEFT);
        }
        for _ in 0..5 {
            hand.by(1, -5.0, -10.0);
            hand.by(2, 5.0, 10.0);
        }
        root.pump();
        assert_eq!(ScrollViewer::zoom_factor(&inner), 1.0, "the inner one first: {inner_first}");
        assert_eq!(ScrollViewer::zoom_factor(&outer), 1.0, "the inner one first: {inner_first}");
        assert_eq!(offsets(&root, &inner).1, 40.0, "it pans by its own finger");
    }
}

// ---- controls that are dragged ----

/// The horizontal half of the Fluent Slider template.
fn slider_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    let container = Grid::create();
    cx.register_name("SliderContainer", &container).expect("SliderContainer");
    set_panel_background(&container);
    support::append_child(&root, &container);
    let track = Grid::create();
    cx.register_name("HorizontalTemplate", &track).expect("HorizontalTemplate");
    for unit in [GridUnitType::Auto, GridUnitType::Auto, GridUnitType::Star] {
        let column = ColumnDefinition::create();
        let length = GridLength { value: 1.0, unit };
        set(&column, PROP_COLUMNDEFINITION_WIDTH, Value::Struct(StructValue::GridLength(length)));
        ColumnDefinitionCollection::append(&Grid::column_definitions(&track), Value::Object(column)).expect("column");
    }
    let decrease = Rectangle::create();
    cx.register_name("HorizontalDecreaseRect", &decrease).expect("HorizontalDecreaseRect");
    support::append_child(&track, &decrease);
    let thumb = thumb();
    cx.register_name("HorizontalThumb", &thumb).expect("HorizontalThumb");
    set(&thumb, PROP_GRID_COLUMN, Value::I32(1));
    support::append_child(&track, &thumb);
    support::append_child(&container, &track);
    root
}

fn thumb() -> Strong<DependencyObject> {
    let thumb = sized(Thumb::create(), 20.0, 20.0);
    set(&thumb, PROP_CONTROL_BACKGROUND, Value::Object(SolidColorBrush::create()));
    thumb
}

fn is_capture_lost() -> bool {
    routed().contains(&"CaptureLost")
}

#[test]
fn a_second_finger_does_not_end_a_drag() {
    // The control in a page that scrolls vertically, and the second finger on the page.
    let dragged = |control: &Strong<DependencyObject>| {
        reset();
        UIElement::add_handler(control, EventIndex(EVENT_UIELEMENT_POINTERCAPTURELOST), on_routed_capture_lost, std::ptr::null_mut(), None, true);
        load(&viewer(200.0, 200.0, &grid(200.0, 1000.0, &[(control, 0.0, 50.0)])))
    };

    let slider = sized(templated(Slider::create(), slider_template), 200.0, 20.0);
    let root = dragged(&slider);
    let hand = Hand::on(&root);
    hand.down(1, (60.0, 60.0));
    let pressed = RangeBase::value(&slider);
    hand.down(2, (100.0, 150.0));
    hand.by(2, 0.0, -30.0);
    hand.by(2, 0.0, -10.0);
    hand.by(1, 40.0, 0.0);
    let (moved, clickable) = (RangeBase::value(&slider) - pressed, 200.0 - 20.0);
    assert!((moved - 40.0 / clickable * 100.0).abs() <= 1.0, "the Slider follows its finger: {moved}");
    hand.up(2);
    hand.by(1, 40.0, 0.0);
    let moved = RangeBase::value(&slider) - pressed;
    assert!((moved - 80.0 / clickable * 100.0).abs() <= 1.0, "also after the second one lifted: {moved}");
    assert!(!is_capture_lost());

    let thumb = thumb();
    let root = dragged(&thumb);
    let hand = Hand::on(&root);
    hand.down(1, (10.0, 60.0));
    hand.down(2, (100.0, 150.0));
    hand.by(2, 0.0, -30.0);
    hand.by(2, 0.0, -10.0);
    hand.by(1, 40.0, 0.0);
    assert!(Thumb::is_dragging(&thumb));
    assert!(!is_capture_lost());
    hand.up(1);
    hand.up(2);

    // The finger on the control second: it does not take part either.
    hand.down(1, (100.0, 150.0));
    hand.by(1, 0.0, -10.0);
    let at = UIElement::transform_to_visual(&thumb, None);
    hand.down(2, (at.offset_x + 10.0, at.offset_y + 10.0));
    routed();
    hand.by(1, 0.0, -10.0);
    hand.by(2, 40.0, 0.0);
    assert!(Thumb::is_dragging(&thumb));
    assert!(!is_capture_lost());
}

// ---- the rest ----

extern "C" fn count_opened(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    ROUTED_LOG.with(|log| log.borrow_mut().push("Opened"));
}

#[test]
fn a_second_finger_stops_a_long_press() {
    for with_second in [false, true] {
        reset();
        let target = button(1, 100.0, 1000.0);
        let flyout = MenuFlyout::create();
        ItemCollection::append(&MenuFlyout::items(&flyout), Value::Object(MenuFlyoutItem::create()));
        FlyoutBase::add_opened_handler(&flyout, count_opened, std::ptr::null_mut(), None);
        set(&target, PROP_UIELEMENT_CONTEXTFLYOUT, Value::Object(flyout));
        let root = load(&viewer(200.0, 200.0, &grid(200.0, 1000.0, &[(&target, 0.0, 0.0)])));
        let hand = Hand::on(&root);
        let run_to = |ms: u64| {
            for at in (0..=ms).step_by(50) {
                root.pump_at(at * MS);
                support::drain_posted_work();
            }
        };
        run_to(1000);
        hand.down(1, LEFT);
        root.pump_at(1800 * MS);
        support::drain_posted_work();
        if with_second {
            hand.wait(850);
            hand.down(2, RIGHT);
        }
        for at in [1900, 2300, 2500, 2700] {
            root.pump_at(at * MS);
            support::drain_posted_work();
        }
        assert_eq!(routed().contains(&"Opened"), !with_second, "with a second finger: {with_second}");
    }
}

#[test]
fn the_finger_that_is_left_pans_on_both_axes() {
    for leaves in [1, 2] {
        let area = viewer(200.0, 200.0, &grid(1000.0, 1000.0, &[]));
        set(&area, PROP_SCROLLVIEWER_ISHORIZONTALRAILENABLED, Value::Bool(true));
        set(&area, PROP_SCROLLVIEWER_ISVERTICALRAILENABLED, Value::Bool(true));
        let root = load(&area);
        let hand = Hand::on(&root);
        hand.down(1, LEFT);
        hand.down(2, RIGHT);
        hand.by(1, 0.0, -10.0);
        hand.up(leaves);
        assert_eq!(offsets(&root, &area), (0.0, 0.0));
        hand.by(3 - leaves, -30.0, 0.0);
        hand.by(3 - leaves, 0.0, -30.0);
        assert_eq!(offsets(&root, &area), (30.0, 30.0), "finger {leaves} left");
    }
}

extern "C" fn remove_child(holder: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    // SAFETY: the test keeps the Strong that this points to until its end.
    let holder = unsafe { &*holder.cast::<Strong<DependencyObject>>() };
    Border::set_child(holder, None).expect("Child");
}

/// T-13-12: the start takes both pointers away, and a handler of the app removes the area.
#[test]
fn a_handler_may_remove_the_area_when_the_manipulation_starts() {
    reset();
    let content = border_at(0.0, 0.0, 200.0, 1000.0);
    let area = viewer(200.0, 200.0, &content);
    let holder = border_at(0.0, 0.0, 200.0, 200.0);
    Border::set_child(&holder, Some(&area)).expect("Child");
    UIElement::add_handler(
        &content,
        EventIndex(EVENT_UIELEMENT_POINTERCANCELED),
        remove_child,
        std::ptr::from_ref(&holder).cast_mut().cast(),
        None,
        false,
    );
    let root = load(&holder);
    let hand = Hand::on(&root);
    hand.down(1, LEFT);
    hand.down(2, RIGHT);
    hand.by(1, 0.0, -10.0);
    drop((area, content));
    root.pump();
    root.layout().expect("layout");
    hand.by(1, 0.0, -10.0);
    hand.down(3, LEFT);
    hand.by(2, 0.0, -10.0);
    hand.up(3);
    hand.up(2);
    hand.up(1);

    register_direct_manipulation_handler(&holder, handler_fns(), 7);
    hand.down(1, LEFT);
    hand.down(2, RIGHT);
    hand.by(2, 10.0, 0.0);
    hand.by(2, 10.0, 0.0);
    assert_total((5.0, 0.0, 1.0), "the next press works");
    assert_eq!(starts(), 1);
}
