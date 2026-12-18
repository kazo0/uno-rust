//! Access-key tests (TREE-06): code-built trees driven through `window_input` and the
//! `AccessKeyManager` API (D-02, D-17).
//!
//! No upstream access-key test file exists at the pinned commits (Uno has only the event-args
//! types and an unimplemented `AccessKeyExport`; WinUI's component tests are not in the open
//! repository), so these tests are written from WinUI's C++ and say so: `AccessKeys/`
//! (`ModeContainer.cpp`, `InputInterceptor.h`, `Scope.h`, `ScopeTree.h`, `TreeAnalyzer.h`,
//! `AccessKeysParser.cpp`), `KeyboardInputProcessor.cpp:146, :674-681`, `PointerInputProcessor.cpp`,
//! `focusmgr.cpp:2138`, `uielement.cpp:799, :1014, :1487, :6230`, `depends.cpp:1304` and
//! `AccessKeyManager_partial.cpp`.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_element::keyboard::{VIRTUAL_KEY_MODIFIER_MENU, VIRTUAL_KEY_MODIFIER_SHIFT};
use uno_element::access_key_manager;
use uno_element::{
    AccessKeyDisplayDismissedEventArgs, AccessKeyDisplayRequestedEventArgs,
    AccessKeyInvokedEventArgs, CharacterReceivedRoutedEventArgs, ContentControl, EventIndex,
    FocusState, Grid, RoutedEventArgs, UIElement, window_input,
};
use uno_host::input_event::{InputEvent, InputKind, UNO_INPUT_FLAG_KEY_MENU};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_ACCESSKEYDISPLAYDISMISSED, EVENT_UIELEMENT_ACCESSKEYDISPLAYREQUESTED,
    EVENT_UIELEMENT_ACCESSKEYINVOKED, EVENT_UIELEMENT_CHARACTERRECEIVED, PROP_UIELEMENT_ACCESSKEY,
};
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

const DISPLAY_REQUESTED: EventIndex = EventIndex(EVENT_UIELEMENT_ACCESSKEYDISPLAYREQUESTED);
const DISPLAY_DISMISSED: EventIndex = EventIndex(EVENT_UIELEMENT_ACCESSKEYDISPLAYDISMISSED);
const ACCESS_KEY_INVOKED: EventIndex = EventIndex(EVENT_UIELEMENT_ACCESSKEYINVOKED);
const CHARACTER_RECEIVED: EventIndex = EventIndex(EVENT_UIELEMENT_CHARACTERRECEIVED);

const TS: u64 = 1_000_000;
const VK_MENU: u32 = 18;

fn addr(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn label(n: usize) -> *mut c_void {
    n as *mut c_void
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Event {
    Requested { element: usize, pressed_keys: String },
    Dismissed { element: usize },
    Invoked { element: usize },
    Character { element: usize },
}

thread_local! {
    static LOG: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    static CHANGED: Cell<u32> = const { Cell::new(0) };
    static HANDLE_INVOKE: Cell<bool> = const { Cell::new(false) };
}

fn take_log() -> Vec<Event> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn changed_count() -> u32 {
    CHANGED.with(Cell::get)
}

fn reset_changed() {
    CHANGED.with(|changed| changed.set(0));
}

extern "C" fn record_requested(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let pressed_keys = args
        .payload::<AccessKeyDisplayRequestedEventArgs>()
        .expect("AccessKeyDisplayRequestedEventArgs payload")
        .pressed_keys()
        .to_owned();
    LOG.with(|log| {
        log.borrow_mut().push(Event::Requested {
            element: addr(sender),
            pressed_keys,
        })
    });
}

extern "C" fn record_dismissed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    assert!(args.payload::<AccessKeyDisplayDismissedEventArgs>().is_some());
    LOG.with(|log| {
        log.borrow_mut().push(Event::Dismissed {
            element: addr(sender),
        })
    });
}

extern "C" fn record_invoked(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let invoked = args
        .payload_mut::<AccessKeyInvokedEventArgs>()
        .expect("AccessKeyInvokedEventArgs payload");
    LOG.with(|log| {
        log.borrow_mut().push(Event::Invoked {
            element: addr(sender),
        })
    });
    if HANDLE_INVOKE.with(Cell::get) {
        invoked.set_handled(true);
    }
}

extern "C" fn record_character(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    assert!(args.payload::<CharacterReceivedRoutedEventArgs>().is_some());
    LOG.with(|log| {
        log.borrow_mut().push(Event::Character {
            element: addr(sender),
        })
    });
}

extern "C" fn record_changed(_ctx: *mut c_void) {
    CHANGED.with(|changed| changed.set(changed.get() + 1));
}

fn set_access_key(element: &DependencyObject, key: &str) {
    element
        .set_value(PropertyIndex(PROP_UIELEMENT_ACCESSKEY), Value::Str(Rc::from(key)))
        .expect("AccessKey");
}

fn watch_access_key_events(element: &Strong<DependencyObject>, n: usize) {
    UIElement::add_handler(element, DISPLAY_REQUESTED, record_requested, label(n), None, false);
    UIElement::add_handler(element, DISPLAY_DISMISSED, record_dismissed, label(n), None, false);
    UIElement::add_handler(element, ACCESS_KEY_INVOKED, record_invoked, label(n), None, false);
    UIElement::add_handler(element, CHARACTER_RECEIVED, record_character, label(n), None, false);
}

fn key_event(kind: InputKind, key: u32, modifiers: u32, flags: u32) -> InputEvent<'static> {
    InputEvent::new(kind, TS)
        .with_key(key, 0x1E, 1)
        .with_modifiers(modifiers)
        .with_flags(flags)
}

fn alt_key_down() -> InputEvent<'static> {
    key_event(InputKind::KeyDown, VK_MENU, VIRTUAL_KEY_MODIFIER_MENU, UNO_INPUT_FLAG_KEY_MENU)
}

fn alt_key_up() -> InputEvent<'static> {
    key_event(InputKind::KeyUp, VK_MENU, 0, 0)
}

fn send(root: &support::TestRoot, event: &InputEvent<'_>) -> uno_element::InputResult {
    window_input(&root.content_root(), event).expect("valid input event")
}

fn enter_display_mode_with_alt(root: &support::TestRoot) {
    send(root, &alt_key_down());
    send(root, &alt_key_up());
}

/// root Grid > ContentControl("A"), ContentControl("B"), watched for every access-key and
/// character event. Labels: grid = 1, A = 2, B = 3.
fn access_key_tree() -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>, Strong<DependencyObject>) {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let grid = Grid::create();
    let control_a = ContentControl::create();
    let control_b = ContentControl::create();
    set_access_key(&control_a, "A");
    set_access_key(&control_b, "B");
    support::append_child(&grid, &control_a);
    support::append_child(&grid, &control_b);
    root.set_content(&grid);
    watch_access_key_events(&grid, 1);
    watch_access_key_events(&control_a, 2);
    watch_access_key_events(&control_b, 3);
    let _token = access_key_manager::add_is_display_mode_enabled_changed(record_changed, std::ptr::null_mut());
    assert!(UIElement::focus(&control_a, FocusState::Programmatic));
    (root, grid, control_a, control_b)
}

// ---- Task 1 tracer ----

#[test]
fn tracer_alt_shows_access_keys_and_typing_b_invokes_the_second_control() {
    let (root, _grid, control_a, control_b) = access_key_tree();
    let a = addr(&control_a);
    let b = addr(&control_b);

    // Alt down alone changes nothing and is not handled.
    let down = send(&root, &alt_key_down());
    assert!(!down.handled);
    assert!(!access_key_manager::is_display_mode_enabled());
    assert!(take_log().is_empty());

    // Alt up enters display mode: both controls with an AccessKey are requested once, and
    // the thread-wide changed event fires once.
    let up = send(&root, &alt_key_up());
    assert!(up.handled, "the Alt up that enters display mode is consumed");
    assert!(access_key_manager::is_display_mode_enabled());
    assert_eq!(changed_count(), 1, "IsDisplayModeEnabledChanged fires once on entry");
    let mut shown = take_log();
    shown.sort_by_key(|event| match event {
        Event::Requested { element, .. } => *element,
        _ => 0,
    });
    assert_eq!(
        shown,
        vec![
            Event::Requested {
                element: a,
                pressed_keys: String::new()
            },
            Event::Requested {
                element: b,
                pressed_keys: String::new()
            },
        ],
        "AccessKeyDisplayRequested is raised on every element with an AccessKey"
    );

    // Typing "b" invokes the second control only, raises no CharacterReceived, exits display
    // mode and dismisses both controls once each.
    let character = send(&root, &InputEvent::new(InputKind::Character, TS).with_text("b"));
    assert!(character.handled, "the consumed character is reported handled");
    assert!(!access_key_manager::is_display_mode_enabled());
    assert_eq!(changed_count(), 2, "IsDisplayModeEnabledChanged fires once on exit");
    let mut events = take_log();
    events.sort_by_key(|event| match event {
        Event::Requested { element, .. } | Event::Dismissed { element } | Event::Invoked { element } | Event::Character { element } => *element,
    });
    assert_eq!(
        events,
        vec![
            Event::Dismissed { element: a },
            Event::Invoked { element: b },
            Event::Dismissed { element: b },
        ],
        "only the second control is invoked; no CharacterReceived; both are dismissed once"
    );
    assert!(
        !events.iter().any(|event| matches!(event, Event::Character { .. })),
        "the consumed character never reaches CharacterReceived"
    );
}
