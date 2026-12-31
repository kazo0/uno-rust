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
use uno_element::buttons::{CheckBox, RadioButton, ToggleButton};
use uno_element::dropdowns::combo_box::ComboBox;
use uno_element::keyboard::{VIRTUAL_KEY_MODIFIER_MENU, VIRTUAL_KEY_MODIFIER_SHIFT};
use uno_element::text_editing::TextBox;
use uno_element::access_key_manager;
use uno_element::{
    AccessKeyDisplayDismissedEventArgs, AccessKeyDisplayRequestedEventArgs,
    AccessKeyInvokedEventArgs, Button, CharacterReceivedRoutedEventArgs, ContentControl, EventIndex,
    FocusState, Grid, Panel, RoutedEventArgs, UIElement, UIElementCollection,
    window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_KEY_MENU,
    UNO_INPUT_FLAG_KEY_WAS_DOWN, UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_UIELEMENT_ACCESSKEYDISPLAYDISMISSED, EVENT_UIELEMENT_ACCESSKEYDISPLAYREQUESTED,
    EVENT_UIELEMENT_ACCESSKEYINVOKED, EVENT_UIELEMENT_CHARACTERRECEIVED, PROP_CONTROL_ISENABLED,
    PROP_UIELEMENT_ACCESSKEY, PROP_UIELEMENT_ACCESSKEYSCOPEOWNER,
    PROP_UIELEMENT_EXITDISPLAYMODEONACCESSKEYINVOKED, PROP_UIELEMENT_ISACCESSKEYSCOPE,
    PROP_UIELEMENT_VISIBILITY,
};
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

const DISPLAY_REQUESTED: EventIndex = EventIndex(EVENT_UIELEMENT_ACCESSKEYDISPLAYREQUESTED);
const DISPLAY_DISMISSED: EventIndex = EventIndex(EVENT_UIELEMENT_ACCESSKEYDISPLAYDISMISSED);
const ACCESS_KEY_INVOKED: EventIndex = EventIndex(EVENT_UIELEMENT_ACCESSKEYINVOKED);
const CHARACTER_RECEIVED: EventIndex = EventIndex(EVENT_UIELEMENT_CHARACTERRECEIVED);

const TS: u64 = 1_000_000;
const VK_MENU: u32 = 18;
const VK_B: u32 = 66;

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
    assert_eq!(
        sorted_requests(&take_log()),
        sorted_pairs(&[(a, ""), (b, "")]),
        "AccessKeyDisplayRequested is raised on every element with an AccessKey"
    );

    // Typing "b" invokes the second control only, raises no CharacterReceived, exits display
    // mode and dismisses both controls once each.
    let character = send(&root, &InputEvent::new(InputKind::Character, TS).with_text("b"));
    assert!(character.handled, "the consumed character is reported handled");
    assert!(!access_key_manager::is_display_mode_enabled());
    assert_eq!(changed_count(), 2, "IsDisplayModeEnabledChanged fires once on exit");
    let events = take_log();
    assert_eq!(sorted_invoked(&events), vec![b], "only the second control is invoked");
    assert_eq!(
        sorted_dismissed(&events),
        sorted_ids(&[a, b]),
        "both controls are dismissed once"
    );
    assert!(
        !has_character_event(&events),
        "the consumed character never reaches CharacterReceived"
    );
}

// ---- Task 2 helpers ----

thread_local! {
    static CHANGED_HANDLER_REGISTERED: Cell<bool> = const { Cell::new(false) };
}

fn new_root() -> support::TestRoot {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    CHANGED_HANDLER_REGISTERED.with(|registered| {
        if !registered.get() {
            registered.set(true);
            let _token = access_key_manager::add_is_display_mode_enabled_changed(
                record_changed,
                std::ptr::null_mut(),
            );
        }
    });
    root
}

fn watch(element: &Strong<DependencyObject>) {
    UIElement::add_handler(element, DISPLAY_REQUESTED, record_requested, std::ptr::null_mut(), None, false);
    UIElement::add_handler(element, DISPLAY_DISMISSED, record_dismissed, std::ptr::null_mut(), None, false);
    UIElement::add_handler(element, ACCESS_KEY_INVOKED, record_invoked, std::ptr::null_mut(), None, false);
    UIElement::add_handler(element, CHARACTER_RECEIVED, record_character, std::ptr::null_mut(), None, false);
}

fn set_is_scope(element: &DependencyObject) {
    element
        .set_value(PropertyIndex(PROP_UIELEMENT_ISACCESSKEYSCOPE), Value::Bool(true))
        .expect("IsAccessKeyScope");
}

fn set_scope_owner(element: &DependencyObject, owner: &Strong<DependencyObject>) {
    element
        .set_value(PropertyIndex(PROP_UIELEMENT_ACCESSKEYSCOPEOWNER), Value::Object(owner.clone()))
        .expect("AccessKeyScopeOwner");
}

fn set_exit_display_mode_on_invoked(element: &DependencyObject, value: bool) {
    element
        .set_value(
            PropertyIndex(PROP_UIELEMENT_EXITDISPLAYMODEONACCESSKEYINVOKED),
            Value::Bool(value),
        )
        .expect("ExitDisplayModeOnAccessKeyInvoked");
}

fn set_enabled(element: &DependencyObject, enabled: bool) {
    element
        .set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(enabled))
        .expect("IsEnabled");
}

fn character(text: &str) -> InputEvent<'_> {
    InputEvent::new(InputKind::Character, TS).with_text(text)
}

fn sorted_requests(events: &[Event]) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = events
        .iter()
        .filter_map(|event| match event {
            Event::Requested { element, pressed_keys } => Some((*element, pressed_keys.clone())),
            _ => None,
        })
        .collect();
    out.sort();
    out
}

fn sorted_pairs(pairs: &[(usize, &str)]) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = pairs
        .iter()
        .map(|(element, keys)| (*element, (*keys).to_owned()))
        .collect();
    out.sort();
    out
}

fn sorted_dismissed(events: &[Event]) -> Vec<usize> {
    let mut out: Vec<usize> = events
        .iter()
        .filter_map(|event| match event {
            Event::Dismissed { element } => Some(*element),
            _ => None,
        })
        .collect();
    out.sort();
    out
}

fn sorted_invoked(events: &[Event]) -> Vec<usize> {
    let mut out: Vec<usize> = events
        .iter()
        .filter_map(|event| match event {
            Event::Invoked { element } => Some(*element),
            _ => None,
        })
        .collect();
    out.sort();
    out
}

fn sorted_ids(ids: &[usize]) -> Vec<usize> {
    let mut out = ids.to_vec();
    out.sort();
    out
}

fn has_character_event(events: &[Event]) -> bool {
    events.iter().any(|event| matches!(event, Event::Character { .. }))
}

fn two_controls_tree() -> (
    support::TestRoot,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let root = new_root();
    let grid = Grid::create();
    let control_a = ContentControl::create();
    let control_b = ContentControl::create();
    set_access_key(&control_a, "A");
    set_access_key(&control_b, "B");
    support::append_child(&grid, &control_a);
    support::append_child(&grid, &control_b);
    root.set_content(&grid);
    watch(&grid);
    watch(&control_a);
    watch(&control_b);
    assert!(UIElement::focus(&control_a, FocusState::Programmatic));
    (root, grid, control_a, control_b)
}

struct PanelScopeTree {
    root: support::TestRoot,
    panel: Strong<DependencyObject>,
    child_n: Strong<DependencyObject>,
    child_o: Strong<DependencyObject>,
    sibling_e: Strong<DependencyObject>,
}

/// root Grid > panel Grid (`IsAccessKeyScope`, key "F") > N("N"), O("O"); root sibling E("E").
fn panel_scope_tree() -> PanelScopeTree {
    let root = new_root();
    let grid = Grid::create();
    let panel = Grid::create();
    set_is_scope(&panel);
    set_access_key(&panel, "F");
    let child_n = ContentControl::create();
    let child_o = ContentControl::create();
    set_access_key(&child_n, "N");
    set_access_key(&child_o, "O");
    support::append_child(&panel, &child_n);
    support::append_child(&panel, &child_o);
    let sibling_e = ContentControl::create();
    set_access_key(&sibling_e, "E");
    support::append_child(&grid, &panel);
    support::append_child(&grid, &sibling_e);
    root.set_content(&grid);
    watch(&grid);
    watch(&panel);
    watch(&child_n);
    watch(&child_o);
    watch(&sibling_e);
    assert!(UIElement::focus(&sibling_e, FocusState::Programmatic));
    PanelScopeTree {
        root,
        panel,
        child_n,
        child_o,
        sibling_e,
    }
}

// ---- Task 2 behaviours ----

#[test]
fn scope_owner_enters_scope_and_shows_children() {
    let tree = panel_scope_tree();
    let f = addr(&tree.panel);
    let e = addr(&tree.sibling_e);
    let n = addr(&tree.child_n);
    let o = addr(&tree.child_o);

    enter_display_mode_with_alt(&tree.root);
    assert_eq!(
        sorted_requests(&take_log()),
        sorted_pairs(&[(f, ""), (e, "")]),
        "the root scope shows the scope owner F and the root sibling E, not its children"
    );

    // Typing "f" invokes the scope owner and enters its scope: F and E dismissed, N and O
    // requested.
    send(&tree.root, &character("f"));
    let events = take_log();
    assert_eq!(sorted_invoked(&events), vec![f]);
    assert_eq!(sorted_dismissed(&events), sorted_ids(&[f, e]));
    assert_eq!(
        sorted_requests(&events),
        sorted_pairs(&[(n, ""), (o, "")])
    );
    assert!(access_key_manager::is_display_mode_enabled());

    // Typing "n" invokes N and exits display mode.
    send(&tree.root, &character("n"));
    let events = take_log();
    assert_eq!(sorted_invoked(&events), vec![n]);
    assert_eq!(sorted_dismissed(&events), sorted_ids(&[n, o]));
    assert!(sorted_requests(&events).is_empty());
    assert!(!access_key_manager::is_display_mode_enabled());
    assert!(!has_character_event(&events));
}

#[test]
fn scope_owner_outside_panel_belongs_to_panel_scope() {
    let root = new_root();
    let grid = Grid::create();
    let panel = Grid::create();
    set_is_scope(&panel);
    set_access_key(&panel, "F");
    let child_n = ContentControl::create();
    set_access_key(&child_n, "N");
    support::append_child(&panel, &child_n);
    let sibling_e = ContentControl::create();
    set_access_key(&sibling_e, "E");
    let outsider = ContentControl::create();
    set_access_key(&outsider, "X");
    set_scope_owner(&outsider, &panel);
    support::append_child(&grid, &panel);
    support::append_child(&grid, &sibling_e);
    support::append_child(&grid, &outsider);
    root.set_content(&grid);
    for element in [&grid, &panel, &child_n, &sibling_e, &outsider] {
        watch(element);
    }
    assert!(UIElement::focus(&sibling_e, FocusState::Programmatic));
    let (f, e, n, x) = (
        addr(&panel),
        addr(&sibling_e),
        addr(&child_n),
        addr(&outsider),
    );

    enter_display_mode_with_alt(&root);
    assert_eq!(
        sorted_requests(&take_log()),
        sorted_pairs(&[(f, ""), (e, "")]),
        "an element naming a scope owner is not in the root scope"
    );

    send(&root, &character("f"));
    let events = take_log();
    assert_eq!(
        sorted_requests(&events),
        sorted_pairs(&[(n, ""), (x, "")]),
        "entering F's scope includes the outsider that names the panel as its scope owner"
    );
    assert_eq!(sorted_dismissed(&events), sorted_ids(&[f, e]));

    send(&root, &character("x"));
    let events = take_log();
    assert_eq!(sorted_invoked(&events), vec![x]);
    assert!(!access_key_manager::is_display_mode_enabled());
}

#[test]
fn escape_inside_scope_returns_to_root_and_at_root_exits() {
    let tree = panel_scope_tree();
    let (f, e, n, o) = (
        addr(&tree.panel),
        addr(&tree.sibling_e),
        addr(&tree.child_n),
        addr(&tree.child_o),
    );
    enter_display_mode_with_alt(&tree.root);
    send(&tree.root, &character("f"));
    take_log();

    // Escape inside F's scope backs out to the root scope: N, O dismissed; F, E requested.
    send(&tree.root, &key_event(InputKind::KeyDown, 27, 0, 0));
    let events = take_log();
    assert_eq!(sorted_dismissed(&events), sorted_ids(&[n, o]));
    assert_eq!(
        sorted_requests(&events),
        sorted_pairs(&[(f, ""), (e, "")])
    );
    assert!(access_key_manager::is_display_mode_enabled());

    // Escape at the root scope exits display mode: F and E dismissed.
    send(&tree.root, &key_event(InputKind::KeyDown, 27, 0, 0));
    let events = take_log();
    assert_eq!(sorted_dismissed(&events), sorted_ids(&[f, e]));
    assert!(sorted_requests(&events).is_empty());
    assert!(!access_key_manager::is_display_mode_enabled());
}

#[test]
fn multi_char_keys_narrow_and_invoke() {
    let root = new_root();
    let grid = Grid::create();
    let ab = ContentControl::create();
    let ac = ContentControl::create();
    let d = ContentControl::create();
    set_access_key(&ab, "AB");
    set_access_key(&ac, "AC");
    set_access_key(&d, "D");
    for control in [&ab, &ac, &d] {
        support::append_child(&grid, control);
        watch(control);
    }
    watch(&grid);
    root.set_content(&grid);
    assert!(UIElement::focus(&d, FocusState::Programmatic));
    let (ab_addr, ac_addr, d_addr) = (addr(&ab), addr(&ac), addr(&d));

    enter_display_mode_with_alt(&root);
    assert_eq!(
        sorted_requests(&take_log()),
        sorted_pairs(&[(ab_addr, ""), (ac_addr, ""), (d_addr, "")])
    );

    // Typing "a" narrows: AB and AC requested with "A", D dismissed.
    send(&root, &character("a"));
    let events = take_log();
    assert_eq!(
        sorted_requests(&events),
        sorted_pairs(&[(ab_addr, "A"), (ac_addr, "A")])
    );
    assert_eq!(sorted_dismissed(&events), vec![d_addr]);
    assert!(access_key_manager::is_display_mode_enabled());

    // Typing "x" matches nothing: the accumulator pops back to "A" and nothing is raised.
    send(&root, &character("x"));
    assert!(take_log().is_empty(), "a no-match character raises no event");
    assert!(access_key_manager::is_display_mode_enabled());

    // Typing "b" now completes AB and invokes it.
    send(&root, &character("b"));
    let events = take_log();
    assert_eq!(sorted_invoked(&events), vec![ab_addr]);
    assert_eq!(
        sorted_dismissed(&events),
        sorted_ids(&[ab_addr, ac_addr, d_addr])
    );
    assert!(!access_key_manager::is_display_mode_enabled());
}

#[test]
fn matching_is_case_insensitive_and_shift_matches() {
    let root = new_root();
    let grid = Grid::create();
    let lower = ContentControl::create();
    let upper = ContentControl::create();
    set_access_key(&lower, "f");
    set_access_key(&upper, "G");
    support::append_child(&grid, &lower);
    support::append_child(&grid, &upper);
    watch(&grid);
    watch(&lower);
    watch(&upper);
    root.set_content(&grid);
    assert!(UIElement::focus(&lower, FocusState::Programmatic));
    let (lower_addr, upper_addr) = (addr(&lower), addr(&upper));

    enter_display_mode_with_alt(&root);
    assert_eq!(
        sorted_requests(&take_log()),
        sorted_pairs(&[(lower_addr, ""), (upper_addr, "")])
    );

    // An uppercase character typed with Shift matches the lowercase property value ("f").
    let shifted = InputEvent::new(InputKind::Character, TS)
        .with_text("F")
        .with_modifiers(VIRTUAL_KEY_MODIFIER_SHIFT);
    send(&root, &shifted);
    let events = take_log();
    assert_eq!(sorted_invoked(&events), vec![lower_addr]);
    assert!(!access_key_manager::is_display_mode_enabled());

    // A lowercase character matches the uppercase key "G".
    enter_display_mode_with_alt(&root);
    take_log();
    send(&root, &character("g"));
    let events = take_log();
    assert_eq!(sorted_invoked(&events), vec![upper_addr]);
    assert!(!access_key_manager::is_display_mode_enabled());
}

#[test]
fn hotkey_alt_held_with_character_invokes_without_display_mode() {
    let (root, _grid, control_a, control_b) = two_controls_tree();
    let b = addr(&control_b);

    // Alt held with B: the hot-key message is a key down whose physical status has
    // `IsMenuKeyDown` set (InputInterceptor.h:611-625, ModeContainer.cpp:37-43).
    let hotkey = key_event(InputKind::KeyDown, VK_B, VIRTUAL_KEY_MODIFIER_MENU, UNO_INPUT_FLAG_KEY_MENU);
    let result = send(&root, &hotkey);

    assert!(result.handled, "the hot-key character is consumed");
    assert!(!access_key_manager::is_display_mode_enabled());
    assert_eq!(changed_count(), 0, "hot-key mode never toggles display mode");
    let events = take_log();
    assert_eq!(sorted_invoked(&events), vec![b]);
    assert!(sorted_requests(&events).is_empty(), "nothing is shown in hot-key mode");
    assert!(sorted_dismissed(&events).is_empty(), "nothing is dismissed in hot-key mode");
    assert!(!has_character_event(&events));
    let _ = control_a;
}

#[test]
fn pointer_exit_press_dismisses_display_mode() {
    let (root, _grid, control_a, control_b) = two_controls_tree();
    let (a, b) = (addr(&control_a), addr(&control_b));

    enter_display_mode_with_alt(&root);
    take_log();
    let press = support::pointer_event(InputKind::PointerDown, 1, PointerDeviceKind::Mouse, 10.0, 10.0, TS)
        .with_flags(UNO_INPUT_FLAG_LEFT_BUTTON | UNO_INPUT_FLAG_PRIMARY | UNO_INPUT_FLAG_IN_CONTACT);
    send(&root, &press);
    assert!(!access_key_manager::is_display_mode_enabled());
    assert_eq!(sorted_dismissed(&take_log()), sorted_ids(&[a, b]));

    // Pointer up exits too.
    enter_display_mode_with_alt(&root);
    take_log();
    let up = support::pointer_event(InputKind::PointerUp, 1, PointerDeviceKind::Mouse, 10.0, 10.0, TS);
    send(&root, &up);
    assert!(!access_key_manager::is_display_mode_enabled());
    assert_eq!(sorted_dismissed(&take_log()), sorted_ids(&[a, b]));
}

#[test]
fn window_deactivated_exits_display_mode() {
    let (root, _grid, control_a, control_b) = two_controls_tree();
    let (a, b) = (addr(&control_a), addr(&control_b));

    enter_display_mode_with_alt(&root);
    take_log();
    send(&root, &InputEvent::new(InputKind::Deactivated, TS));

    assert!(!access_key_manager::is_display_mode_enabled());
    assert_eq!(sorted_dismissed(&take_log()), sorted_ids(&[a, b]));
    assert_eq!(changed_count(), 2);
}

#[test]
fn alt_again_exits_display_mode() {
    let (root, _grid, control_a, control_b) = two_controls_tree();
    let (a, b) = (addr(&control_a), addr(&control_b));

    enter_display_mode_with_alt(&root);
    take_log();
    assert!(send(&root, &alt_key_down()).handled, "Alt down while active is consumed");
    send(&root, &alt_key_up());

    assert!(!access_key_manager::is_display_mode_enabled());
    assert_eq!(sorted_dismissed(&take_log()), sorted_ids(&[a, b]));
}

#[test]
fn exit_display_mode_on_access_key_invoked_false_keeps_mode_on() {
    let root = new_root();
    let grid = Grid::create();
    let stays = ContentControl::create();
    let other = ContentControl::create();
    set_access_key(&stays, "A");
    set_exit_display_mode_on_invoked(&stays, false);
    set_access_key(&other, "B");
    support::append_child(&grid, &stays);
    support::append_child(&grid, &other);
    watch(&grid);
    watch(&stays);
    watch(&other);
    root.set_content(&grid);
    assert!(UIElement::focus(&other, FocusState::Programmatic));
    let (a, b) = (addr(&stays), addr(&other));

    enter_display_mode_with_alt(&root);
    assert_eq!(
        sorted_requests(&take_log()),
        sorted_pairs(&[(a, ""), (b, "")])
    );

    send(&root, &character("a"));
    let events = take_log();
    assert_eq!(sorted_invoked(&events), vec![a]);
    assert!(
        access_key_manager::is_display_mode_enabled(),
        "ExitDisplayModeOnAccessKeyInvoked=false keeps display mode on"
    );
    assert_eq!(
        sorted_requests(&events),
        sorted_pairs(&[(a, ""), (b, "")]),
        "the shown keys are refreshed with no pressed keys"
    );
    assert!(sorted_dismissed(&events).is_empty());

    send(&root, &character("b"));
    let events = take_log();
    assert_eq!(sorted_invoked(&events), vec![b]);
    assert!(!access_key_manager::is_display_mode_enabled());
    assert_eq!(sorted_dismissed(&events), sorted_ids(&[a, b]));
}

#[test]
fn collapsed_disabled_and_detached_elements_are_not_shown_or_invoked() {
    let root = new_root();
    let grid = Grid::create();
    let visible = ContentControl::create();
    let collapsed = ContentControl::create();
    let disabled = ContentControl::create();
    let detached = ContentControl::create();
    set_access_key(&visible, "A");
    set_access_key(&collapsed, "B");
    set_access_key(&disabled, "C");
    set_access_key(&detached, "D");
    support::set_visibility(&collapsed, false);
    set_enabled(&disabled, false);
    for control in [&visible, &collapsed, &disabled] {
        support::append_child(&grid, control);
        watch(control);
    }
    watch(&detached);
    watch(&grid);
    root.set_content(&grid);
    assert!(UIElement::focus(&visible, FocusState::Programmatic));
    let (a, b, c, d) = (
        addr(&visible),
        addr(&collapsed),
        addr(&disabled),
        addr(&detached),
    );

    enter_display_mode_with_alt(&root);
    assert_eq!(
        sorted_requests(&take_log()),
        sorted_pairs(&[(a, "")]),
        "collapsed, disabled and detached elements are not shown"
    );

    for key in ["b", "c", "d"] {
        send(&root, &character(key));
        assert!(
            take_log().is_empty(),
            "typing {key:?} raises nothing for an invalid element"
        );
        assert!(access_key_manager::is_display_mode_enabled());
    }

    send(&root, &character("a"));
    let events = take_log();
    assert_eq!(sorted_invoked(&events), vec![a]);
    assert_eq!(sorted_dismissed(&events), vec![a]);
    assert!(!access_key_manager::is_display_mode_enabled());
    let _ = (b, c, d);
}

#[test]
fn scope_updates_when_element_added_or_removed_in_display_mode() {
    let (root, grid, control_a, control_b) = two_controls_tree();
    let (a, b) = (addr(&control_a), addr(&control_b));
    enter_display_mode_with_alt(&root);
    take_log();

    // A new element with an AccessKey enters the tree: it is requested with no keys pressed.
    let added = ContentControl::create();
    set_access_key(&added, "C");
    watch(&added);
    support::append_child(&grid, &added);
    assert_eq!(
        sorted_requests(&take_log()),
        sorted_pairs(&[(addr(&added), "")])
    );
    assert!(access_key_manager::is_display_mode_enabled());

    // Removing a shown element dismisses it once.
    let children = Panel::children(&grid).expect("grid children");
    assert!(UIElementCollection::remove(&children, &Value::Object(control_b.clone())));
    assert_eq!(sorted_dismissed(&take_log()), vec![b]);

    // The removed element is gone from the scope: typing its key does nothing, and after it is
    // freed no event is raised on it.
    drop(control_b);
    send(&root, &character("b"));
    assert!(take_log().is_empty(), "a removed element is not invoked");
    assert!(access_key_manager::is_display_mode_enabled());

    send(&root, &character("a"));
    let events = take_log();
    assert_eq!(sorted_invoked(&events), vec![a]);
    assert_eq!(sorted_dismissed(&events), sorted_ids(&[a, addr(&added)]));
    assert!(!access_key_manager::is_display_mode_enabled());
}

#[test]
fn invalid_key_string_is_rejected() {
    let root = new_root();
    let grid = Grid::create();
    let valid = ContentControl::create();
    let space = ContentControl::create();
    let tab = ContentControl::create();
    let too_long = ContentControl::create();
    set_access_key(&valid, "A");
    set_access_key(&space, " ");
    set_access_key(&tab, "\t");
    set_access_key(&too_long, "ABCDEFG");
    for control in [&valid, &space, &tab, &too_long] {
        support::append_child(&grid, control);
        watch(control);
    }
    watch(&grid);
    root.set_content(&grid);
    assert!(UIElement::focus(&valid, FocusState::Programmatic));
    let a = addr(&valid);

    enter_display_mode_with_alt(&root);
    assert_eq!(
        sorted_requests(&take_log()),
        sorted_pairs(&[(a, "")]),
        "an invalid AccessKey string is rejected by the parser and the element is not shown"
    );

    send(&root, &character("a"));
    let events = take_log();
    assert_eq!(sorted_invoked(&events), vec![a]);
    assert_eq_invalid_not_invoked(&events, &[addr(&space), addr(&tab), addr(&too_long)]);
    assert!(!access_key_manager::is_display_mode_enabled());
}

fn assert_eq_invalid_not_invoked(events: &[Event], invalid: &[usize]) {
    for element in invalid {
        assert!(
            !events.iter().any(|event| matches!(event, Event::Invoked { element: e } | Event::Requested { element: e, .. } | Event::Dismissed { element: e } if e == element)),
            "invalid element {element} received an access-key event"
        );
    }
}

#[test]
fn focus_change_during_display_mode_updates_scope() {
    let tree = panel_scope_tree();
    let (f, e, n, o) = (
        addr(&tree.panel),
        addr(&tree.sibling_e),
        addr(&tree.child_n),
        addr(&tree.child_o),
    );
    enter_display_mode_with_alt(&tree.root);
    assert_eq!(
        sorted_requests(&take_log()),
        sorted_pairs(&[(f, ""), (e, "")])
    );

    // Moving focus into the panel's scope rebuilds the current scope (focusmgr.cpp:2138).
    assert!(UIElement::focus(&tree.child_n, FocusState::Keyboard));
    let events = take_log();
    assert_eq!(sorted_dismissed(&events), sorted_ids(&[f, e]));
    assert_eq!(
        sorted_requests(&events),
        sorted_pairs(&[(n, ""), (o, "")])
    );
    assert!(access_key_manager::is_display_mode_enabled());
}

extern "C" fn remove_self_on_invoke(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(strong) = uno_base::Weak::from_ref(sender).upgrade() else {
        return;
    };
    if let Some(parent) = sender.parent()
        && let Some(children) = Panel::children(&parent)
    {
        let _ = UIElementCollection::remove(&children, &Value::Object(strong));
    }
}

#[test]
fn invoked_handler_removing_element_is_safe() {
    let (root, _grid, control_a, control_b) = two_controls_tree();
    let (a, b) = (addr(&control_a), addr(&control_b));
    UIElement::add_handler(
        &control_a,
        ACCESS_KEY_INVOKED,
        remove_self_on_invoke,
        std::ptr::null_mut(),
        None,
        false,
    );
    enter_display_mode_with_alt(&root);
    take_log();

    send(&root, &character("a"));
    let events = take_log();
    assert_eq!(sorted_invoked(&events), vec![a]);
    assert!(!access_key_manager::is_display_mode_enabled());
    assert!(
        sorted_dismissed(&events).contains(&b),
        "the surviving owner is dismissed when display mode exits"
    );
}

extern "C" fn exit_mode_on_invoke(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    access_key_manager::exit_display_mode();
}

#[test]
fn invoked_handler_exiting_display_mode_is_safe() {
    let (root, _grid, control_a, control_b) = two_controls_tree();
    let (a, b) = (addr(&control_a), addr(&control_b));
    UIElement::add_handler(
        &control_a,
        ACCESS_KEY_INVOKED,
        exit_mode_on_invoke,
        std::ptr::null_mut(),
        None,
        false,
    );
    enter_display_mode_with_alt(&root);
    take_log();

    send(&root, &character("a"));
    let events = take_log();
    assert_eq!(sorted_invoked(&events), vec![a]);
    assert_eq!(sorted_dismissed(&events), sorted_ids(&[a, b]));
    assert!(!access_key_manager::is_display_mode_enabled());
}

#[test]
fn typing_without_display_mode_reaches_character_received() {
    let (root, grid, control_a, _control_b) = two_controls_tree();
    let (a, grid_addr) = (addr(&control_a), addr(&grid));

    let result = send(&root, &character("b"));

    assert!(!result.handled);
    assert!(!access_key_manager::is_display_mode_enabled());
    assert_eq!(
        take_log(),
        vec![
            Event::Character { element: a },
            Event::Character { element: grid_addr },
        ],
        "without display mode a character reaches CharacterReceived on the focused element"
    );
}

// ---- Task 3 behaviours ----

fn xaml_root_of(root: &support::TestRoot) -> uno_element::XamlRoot {
    root.content_root().xaml_root()
}

#[test]
fn enter_display_mode_api_enters_and_second_call_is_noop() {
    let (root, _grid, control_a, control_b) = two_controls_tree();
    let (a, b) = (addr(&control_a), addr(&control_b));
    let xaml_root = xaml_root_of(&root);

    access_key_manager::enter_display_mode(&xaml_root);
    assert!(access_key_manager::is_display_mode_enabled());
    assert_eq!(changed_count(), 1, "IsDisplayModeEnabledChanged fires once on entry");
    assert_eq!(
        sorted_requests(&take_log()),
        sorted_pairs(&[(a, ""), (b, "")])
    );

    // Calling it again while display mode is on changes nothing and raises no second event.
    access_key_manager::enter_display_mode(&xaml_root);
    assert_eq!(changed_count(), 1, "no second changed event");
    assert!(take_log().is_empty(), "no second DisplayRequested");
}

#[test]
fn exit_display_mode_api_dismisses_once_and_noop_when_off() {
    let (root, _grid, control_a, control_b) = two_controls_tree();
    let (a, b) = (addr(&control_a), addr(&control_b));
    let xaml_root = xaml_root_of(&root);

    // Calling ExitDisplayMode while off does nothing.
    access_key_manager::exit_display_mode();
    assert_eq!(changed_count(), 0);
    assert!(take_log().is_empty());

    access_key_manager::enter_display_mode(&xaml_root);
    take_log();
    access_key_manager::exit_display_mode();
    assert!(!access_key_manager::is_display_mode_enabled());
    assert_eq!(changed_count(), 2);
    assert_eq!(sorted_dismissed(&take_log()), sorted_ids(&[a, b]));

    // Calling it again while off changes nothing and raises nothing.
    access_key_manager::exit_display_mode();
    assert_eq!(changed_count(), 2);
    assert!(take_log().is_empty());
}

#[test]
fn two_content_roots_are_independent_and_display_mode_reports_any() {
    let (root_one, _grid_one, a_one, b_one) = two_controls_tree();
    let (root_two, _grid_two, a_two, b_two) = two_controls_tree();
    let (a1, b1) = (addr(&a_one), addr(&b_one));
    let (a2, b2) = (addr(&a_two), addr(&b_two));
    let xaml_root_one = xaml_root_of(&root_one);
    let xaml_root_two = xaml_root_of(&root_two);

    // Entering on one root leaves the other untouched.
    access_key_manager::enter_display_mode(&xaml_root_one);
    assert!(access_key_manager::is_display_mode_enabled());
    assert_eq!(changed_count(), 1);
    let events = take_log();
    assert_eq!(sorted_requests(&events), sorted_pairs(&[(a1, ""), (b1, "")]));
    assert!(
        !events.iter().any(|event| matches!(
            event,
            Event::Requested { element, .. } | Event::Dismissed { element } if *element == a2 || *element == b2
        )),
        "the second root receives no event"
    );

    // Entering on the second root keeps the thread-wide value true: no changed event.
    access_key_manager::enter_display_mode(&xaml_root_two);
    assert!(access_key_manager::is_display_mode_enabled());
    assert_eq!(changed_count(), 1);
    assert_eq!(
        sorted_requests(&take_log()),
        sorted_pairs(&[(a2, ""), (b2, "")])
    );

    // ExitDisplayMode exits every content root on the thread.
    access_key_manager::exit_display_mode();
    assert!(!access_key_manager::is_display_mode_enabled());
    assert_eq!(changed_count(), 2);
    assert_eq!(
        sorted_dismissed(&take_log()),
        sorted_ids(&[a1, b1, a2, b2])
    );
}

#[test]
fn are_key_tips_enabled_defaults_true_and_stores_false() {
    assert!(
        access_key_manager::are_key_tips_enabled(),
        "AreKeyTipsEnabled defaults to true"
    );
    access_key_manager::set_are_key_tips_enabled(false);
    assert!(!access_key_manager::are_key_tips_enabled());
    access_key_manager::set_are_key_tips_enabled(true);
    assert!(access_key_manager::are_key_tips_enabled());
}

#[test]
fn handled_invoked_stops_further_default_processing() {
    let (root, _grid, control_a, control_b) = two_controls_tree();
    let (a, b) = (addr(&control_a), addr(&control_b));
    // Start with focus on B so an unhandled invoke of A would visibly move focus to A.
    assert!(UIElement::focus(&control_b, FocusState::Programmatic));
    HANDLE_INVOKE.with(|handle| handle.set(true));

    enter_display_mode_with_alt(&root);
    take_log();
    send(&root, &character("a"));

    let events = take_log();
    assert_eq!(sorted_invoked(&events), vec![a]);
    assert_eq!(
        UIElement::focus_state(&control_a),
        FocusState::Unfocused,
        "a handled AccessKeyInvoked does not focus the element"
    );
    assert_eq!(UIElement::focus_state(&control_b), FocusState::Pointer);
    assert_eq!(sorted_dismissed(&events), sorted_ids(&[a, b]));
    assert!(!access_key_manager::is_display_mode_enabled());
}

#[test]
fn unhandled_invoked_focuses_focusable_element_without_an_action() {
    let (root, _grid, control_a, control_b) = two_controls_tree();
    let (a, b) = (addr(&control_a), addr(&control_b));
    assert!(UIElement::focus(&control_b, FocusState::Programmatic));

    enter_display_mode_with_alt(&root);
    take_log();
    send(&root, &character("a"));

    let events = take_log();
    assert_eq!(sorted_invoked(&events), vec![a]);
    assert_eq!(
        UIElement::focus_state(&control_a),
        FocusState::Keyboard,
        "an unhandled invoke of an element without a default action focuses the element"
    );
    assert_eq!(UIElement::focus_state(&control_b), FocusState::Unfocused);
    assert_eq!(sorted_dismissed(&events), sorted_ids(&[a, b]));
    assert!(!access_key_manager::is_display_mode_enabled());
}

// ---- The default action (AccessKeysOwner.h:57-60) ----

thread_local! {
    static CLICKS: Cell<u32> = const { Cell::new(0) };
    static ON_CLICK: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

extern "C" fn count_click(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    CLICKS.with(|clicks| clicks.set(clicks.get() + 1));
    if let Some(on_click) = ON_CLICK.with(|slot| slot.borrow_mut().take()) {
        on_click();
    }
}

/// Grid > `target` with the access key A, and a ContentControl that has the focus.
fn default_action_tree(
    target: &Strong<DependencyObject>,
) -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
    let root = new_root();
    let grid = Grid::create();
    let other = ContentControl::create();
    set_access_key(target, "A");
    support::append_child(&grid, target);
    support::append_child(&grid, &other);
    root.set_content(&grid);
    root.layout().expect("layout");
    root.pump();
    UIElement::add_handler(target, EventIndex(EVENT_BUTTONBASE_CLICK), count_click, std::ptr::null_mut(), None, false);
    UIElement::add_handler(target, ACCESS_KEY_INVOKED, record_invoked, std::ptr::null_mut(), None, false);
    assert!(UIElement::focus(&other, FocusState::Programmatic));
    CLICKS.with(|clicks| clicks.set(0));
    take_log();
    (root, grid, other)
}

/// Alt with the A key, held for one repeat. The letter comes up while Alt is down, and that key
/// up has no was-down flag: both hosts send it like this.
fn press_alt_a(root: &support::TestRoot) -> bool {
    let down = key_event(InputKind::KeyDown, 65, VIRTUAL_KEY_MODIFIER_MENU, UNO_INPUT_FLAG_KEY_MENU);
    send(root, &alt_key_down());
    let handled = send(root, &down).handled;
    let flags = UNO_INPUT_FLAG_KEY_MENU | UNO_INPUT_FLAG_KEY_WAS_DOWN;
    send(root, &key_event(InputKind::KeyDown, 65, VIRTUAL_KEY_MODIFIER_MENU, flags));
    send(root, &key_event(InputKind::KeyUp, 65, VIRTUAL_KEY_MODIFIER_MENU, UNO_INPUT_FLAG_KEY_MENU));
    send(root, &alt_key_up());
    handled
}

fn clicks() -> u32 {
    CLICKS.with(Cell::get)
}

/// The Button is clicked once, by Alt and its key and by its key in display mode. The focus does
/// not move: `ProcessNormalKey` sets it only when no pattern was found (ScopeTree.h:705-715).
#[test]
fn an_access_key_clicks_a_button_and_leaves_the_focus() {
    let button = Button::create();
    let (root, _grid, other) = default_action_tree(&button);

    assert!(press_alt_a(&root));
    assert_eq!((sorted_invoked(&take_log()), clicks()), (vec![addr(&button)], 1));
    assert_ne!(UIElement::focus_state(&other), FocusState::Unfocused);
    assert_eq!(UIElement::focus_state(&button), FocusState::Unfocused);

    enter_display_mode_with_alt(&root);
    assert!(access_key_manager::is_display_mode_enabled());
    send(&root, &character("a"));
    assert_eq!(clicks(), 2);
    assert!(!access_key_manager::is_display_mode_enabled());
    assert_ne!(UIElement::focus_state(&other), FocusState::Unfocused);
}

#[test]
fn an_access_key_toggles_selects_and_opens() {
    let check_box = CheckBox::create();
    let (root, _grid, _other) = default_action_tree(&check_box);
    press_alt_a(&root);
    assert_eq!(ToggleButton::is_checked(&check_box), Some(true), "CheckBox");
    press_alt_a(&root);
    assert_eq!(ToggleButton::is_checked(&check_box), Some(false), "CheckBox, second time");
    drop(root);

    let radio = RadioButton::create();
    let (root, _grid, _other) = default_action_tree(&radio);
    press_alt_a(&root);
    assert_eq!(ToggleButton::is_checked(&radio), Some(true), "RadioButton");
    press_alt_a(&root);
    assert_eq!(ToggleButton::is_checked(&radio), Some(true), "RadioButton, second time");
    drop(root);

    let combo = ComboBox::create();
    let (root, _grid, _other) = default_action_tree(&combo);
    press_alt_a(&root);
    assert!(ComboBox::is_drop_down_open(&combo), "ComboBox");
}

/// A TextBox has none of the four patterns, so its access key moves the focus to it.
#[test]
fn an_access_key_focuses_a_text_box() {
    let text_box = TextBox::create();
    let (root, _grid, other) = default_action_tree(&text_box);
    assert!(press_alt_a(&root));
    assert_eq!(UIElement::focus_state(&text_box), FocusState::Keyboard);
    assert_eq!(UIElement::focus_state(&other), FocusState::Unfocused);
}

#[test]
fn a_handled_access_key_does_not_click() {
    let button = Button::create();
    let (root, _grid, other) = default_action_tree(&button);
    HANDLE_INVOKE.with(|handle| handle.set(true));
    assert!(press_alt_a(&root));
    assert_eq!((sorted_invoked(&take_log()), clicks()), (vec![addr(&button)], 0));
    assert_ne!(UIElement::focus_state(&other), FocusState::Unfocused);
}

/// T-14-20: a Button that a person cannot press is not pressed by its access key either. In
/// display mode the Button becomes so after its key is on the screen.
#[test]
fn an_access_key_does_not_click_a_button_that_nobody_can_press() {
    for display_mode in [false, true] {
        for case in ["disabled", "hidden", "in a disabled control", "in a hidden control", "removed"] {
            let button = Button::create();
            let (root, grid, other) = default_action_tree(&button);
            let children = Panel::children(&grid).expect("children");
            let parent = ContentControl::create();
            if case.starts_with("in a") {
                UIElementCollection::remove_at(&children, 0).expect("remove");
                ContentControl::set_content(&parent, Value::Object(button.clone())).expect("Content");
                support::append_child(&grid, &parent);
                root.layout().expect("layout");
                root.pump();
                assert!(press_alt_a(&root));
                assert_eq!(clicks(), 1, "{case}: a click before it");
                CLICKS.with(|clicks| clicks.set(0));
            }
            if display_mode {
                enter_display_mode_with_alt(&root);
                assert!(access_key_manager::is_display_mode_enabled());
            }
            match case {
                "disabled" => set_enabled(&button, false),
                "hidden" => support::set_enum(&button, PROP_UIELEMENT_VISIBILITY, 1),
                "in a disabled control" => set_enabled(&parent, false),
                "in a hidden control" => support::set_enum(&parent, PROP_UIELEMENT_VISIBILITY, 1),
                _ => UIElementCollection::remove_at(&children, 0).expect("remove"),
            }
            root.layout().expect("layout");
            if display_mode {
                send(&root, &character("a"));
            } else {
                press_alt_a(&root);
            }
            let message = format!("{case}, display mode: {display_mode}");
            assert_eq!(clicks(), 0, "{message}");
            assert_eq!(UIElement::focus_state(&button), FocusState::Unfocused, "{message}");
            assert_ne!(UIElement::focus_state(&other), FocusState::Unfocused, "{message}");
            access_key_manager::exit_display_mode();
        }
    }
}

/// T-14-22: the click handler removes the Button, takes the content of the window away, or moves
/// the focus, which changes the scope of the access keys during the call.
#[test]
fn a_click_handler_can_change_the_tree_or_the_focus() {
    for display_mode in [false, true] {
        for case in ["remove", "clear the window", "move the focus"] {
            let button = Button::create();
            let (root, grid, _other) = default_action_tree(&button);
            let target = ContentControl::create();
            support::append_child(&grid, &target);
            root.layout().expect("layout");
            let content_root = root.content_root();
            let (weak_grid, weak_button, focus_target) = (grid.downgrade(), button.downgrade(), target.clone());
            drop((grid, button));
            ON_CLICK.with(|slot| {
                *slot.borrow_mut() = Some(Box::new(move || match case {
                    "remove" => {
                        let children = Panel::children(&weak_grid.upgrade().expect("grid")).expect("children");
                        UIElementCollection::remove_at(&children, 0).expect("remove");
                    }
                    "clear the window" => content_root.set_root_visual(None).expect("set root visual"),
                    _ => assert!(UIElement::focus(&focus_target, FocusState::Programmatic)),
                }));
            });
            let press = || {
                if display_mode {
                    enter_display_mode_with_alt(&root);
                    send(&root, &character("a"));
                } else {
                    press_alt_a(&root);
                }
            };
            let message = format!("{case}, display mode: {display_mode}");
            press();
            assert_eq!(clicks(), 1, "{message}");
            assert!(!access_key_manager::is_display_mode_enabled(), "{message}");
            let moved = case == "move the focus";
            assert_eq!(UIElement::focus_state(&target) != FocusState::Unfocused, moved, "{message}");
            press();
            assert_eq!(clicks(), if moved { 2 } else { 1 }, "{message}, second time");
            assert_eq!(weak_button.upgrade().is_some(), moved, "{message}");
        }
    }
}
