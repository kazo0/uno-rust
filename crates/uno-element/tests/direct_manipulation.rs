//! Managed direct-manipulation tests (LAYT-05): handlers registered through
//! `register_direct_manipulation_handler` driven by `window_input` and pump time (`pump_at`).
//!
//! Port of the Uno layer in `IDirectManipulationHandler.cs`, `DirectManipulation.cs`,
//! `DirectManipulationCollection.cs` and `InputManager.Pointers.ManagedDirectManip.cs`
//! (uno@2644c82a6f), with WinUI's routed-event contract from `PointerInputProcessor.cpp`.

mod support;

use std::cell::RefCell;

use uno_base::Strong;
use uno_element::{
    Border, DirectManipulationHandlerFns, DmCompletedArgs, DmContact, DmDeltaArgs, DmHandlerId,
    DmInertiaStartingArgs, ManipulationDelta, ManipulationModes, MANIPULATION_MODE_TRANSLATE_X,
    PointerDeviceType, register_direct_manipulation_handler,
    unregister_direct_manipulation_handler, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH,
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
}

fn reset() {
    EVENTS.with(|events| events.borrow_mut().clear());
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
    MANIPULATION_MODE_TRANSLATE_X
}

fn on_delta(ctx: usize, args: &DmDeltaArgs) -> ManipulationDelta {
    EVENTS.with(|events| {
        events.borrow_mut().push(Event::Delta {
            label: label_of(ctx),
            delta: args.delta,
            is_inertial: args.is_inertial,
        });
    });
    // Consume everything.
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
    false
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
