//! Focus core tests (TREE-06): code-built trees driven through `UIElement::focus` (D-11, D-17).
//!
//! Written from WinUI `focusmgr.cpp` (`SetFocusedElement`, `UpdateFocus`,
//! `RaiseAndProcessGettingAndLosingFocusEvents`, `SetWindowFocus`) and Uno
//! `FocusManager.mux.cs` first; the Uno focus tests that need only what this plan built are
//! ported at the end under their mapped names.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    AsyncStatus, ContentControl, EventIndex, FocusManager, FocusManagerGotFocusEventArgs,
    FocusManagerLostFocusEventArgs, FocusMovementResult, FocusState, GettingFocusEventArgs,
    LosingFocusEventArgs, Page, Panel, RoutedEventArgs, StackPanel, TextBlock, UIElement,
    UIElementCollection, UserControl, window_input,
};
use uno_host::input_event::{InputEvent, InputKind};
use uno_meta::tables::{
    EVENT_FOCUSMANAGER_GETTINGFOCUS, EVENT_FOCUSMANAGER_GOTFOCUS, EVENT_FOCUSMANAGER_LOSINGFOCUS,
    EVENT_FOCUSMANAGER_LOSTFOCUS, EVENT_UIELEMENT_GETTINGFOCUS, EVENT_UIELEMENT_GOTFOCUS,
    EVENT_UIELEMENT_LOSINGFOCUS, EVENT_UIELEMENT_LOSTFOCUS, PROP_CONTROL_ISENABLED,
    PROP_FRAMEWORKELEMENT_ALLOWFOCUSONINTERACTION, PROP_FRAMEWORKELEMENT_ALLOWFOCUSWHENDISABLED,
    PROP_UIELEMENT_ISTABSTOP, PROP_UIELEMENT_TABINDEX,
};
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

const LOST_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_LOSTFOCUS);
const GOT_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_GOTFOCUS);
const LOSING_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_LOSINGFOCUS);
const GETTING_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_GETTINGFOCUS);
const FM_LOST_FOCUS: EventIndex = EventIndex(EVENT_FOCUSMANAGER_LOSTFOCUS);
const FM_GOT_FOCUS: EventIndex = EventIndex(EVENT_FOCUSMANAGER_GOTFOCUS);
const FM_LOSING_FOCUS: EventIndex = EventIndex(EVENT_FOCUSMANAGER_LOSINGFOCUS);
const FM_GETTING_FOCUS: EventIndex = EventIndex(EVENT_FOCUSMANAGER_GETTINGFOCUS);

fn addr(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn label(n: usize) -> *mut c_void {
    n as *mut c_void
}

/// One logged focus event. `label` is the sender's address for element events (0 for the
/// `FocusManager` static events); `old` and `new` are the focused-element addresses (0 when
/// absent).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    name: &'static str,
    label: usize,
    cid: u64,
    cancel: bool,
    old: usize,
    new: usize,
}

thread_local! {
    static EVENT_LOG: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
    static TARGETS: RefCell<Vec<(usize, Strong<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static CANCEL_RESULT: Cell<bool> = const { Cell::new(false) };
    static REDIRECT_RESULT: Cell<bool> = const { Cell::new(false) };
    static REENTRANT_RESULTS: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
    static REENTRANT_CALLS: Cell<u32> = const { Cell::new(0) };
    static ASYNC_RESULT: RefCell<Option<FocusMovementResult>> = const { RefCell::new(None) };
    static REQUESTED_STATE: Cell<Option<FocusState>> = const { Cell::new(None) };
}

fn push(entry: Entry) {
    EVENT_LOG.with(|log| log.borrow_mut().push(entry));
}

fn take_log() -> Vec<Entry> {
    EVENT_LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn take_log_peek() -> Vec<Entry> {
    EVENT_LOG.with(|log| log.borrow().clone())
}

fn names(log: &[Entry]) -> Vec<&'static str> {
    log.iter().map(|entry| entry.name).collect()
}

fn set_target(id: usize, element: &Strong<DependencyObject>) {
    TARGETS.with(|targets| targets.borrow_mut().push((id, element.clone())));
}

fn target_for(id: usize) -> Option<Strong<DependencyObject>> {
    TARGETS.with(|targets| {
        targets
            .borrow()
            .iter()
            .find(|(key, _)| *key == id)
            .map(|(_, element)| element.clone())
    })
}

extern "C" fn record_losing(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let p = args
        .payload::<LosingFocusEventArgs>()
        .expect("LosingFocusEventArgs payload");
    push(Entry {
        name: "losing",
        label: addr(sender),
        cid: p.correlation_id(),
        cancel: p.cancel(),
        old: p.old_focused_element().map(|element| addr(element)).unwrap_or(0),
        new: p.new_focused_element().map(|element| addr(element)).unwrap_or(0),
    });
}

extern "C" fn record_getting(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let p = args
        .payload::<GettingFocusEventArgs>()
        .expect("GettingFocusEventArgs payload");
    REQUESTED_STATE.set(Some(p.focus_state()));
    push(Entry {
        name: "getting",
        label: addr(sender),
        cid: p.correlation_id(),
        cancel: p.cancel(),
        old: p.old_focused_element().map(|element| addr(element)).unwrap_or(0),
        new: p.new_focused_element().map(|element| addr(element)).unwrap_or(0),
    });
}

extern "C" fn record_lost(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    push(Entry {
        name: "lost",
        label: addr(sender),
        cid: 0,
        cancel: false,
        old: 0,
        new: 0,
    });
}

extern "C" fn record_got(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    push(Entry {
        name: "got",
        label: addr(sender),
        cid: 0,
        cancel: false,
        old: 0,
        new: 0,
    });
}

extern "C" fn record_fm_losing(_ctx: *mut c_void, args: &mut RoutedEventArgs) {
    let p = args
        .payload::<LosingFocusEventArgs>()
        .expect("LosingFocusEventArgs payload");
    push(Entry {
        name: "fm_losing",
        label: 0,
        cid: p.correlation_id(),
        cancel: p.cancel(),
        old: p.old_focused_element().map(|element| addr(element)).unwrap_or(0),
        new: p.new_focused_element().map(|element| addr(element)).unwrap_or(0),
    });
}

extern "C" fn record_fm_getting(_ctx: *mut c_void, args: &mut RoutedEventArgs) {
    let p = args
        .payload::<GettingFocusEventArgs>()
        .expect("GettingFocusEventArgs payload");
    push(Entry {
        name: "fm_getting",
        label: 0,
        cid: p.correlation_id(),
        cancel: p.cancel(),
        old: p.old_focused_element().map(|element| addr(element)).unwrap_or(0),
        new: p.new_focused_element().map(|element| addr(element)).unwrap_or(0),
    });
}

extern "C" fn record_fm_lost(_ctx: *mut c_void, args: &mut RoutedEventArgs) {
    let p = args
        .payload::<FocusManagerLostFocusEventArgs>()
        .expect("FocusManagerLostFocusEventArgs payload");
    push(Entry {
        name: "fm_lost",
        label: 0,
        cid: p.correlation_id(),
        cancel: false,
        old: p.old_focused_element().map(|element| addr(element)).unwrap_or(0),
        new: 0,
    });
}

extern "C" fn record_fm_got(_ctx: *mut c_void, args: &mut RoutedEventArgs) {
    let p = args
        .payload::<FocusManagerGotFocusEventArgs>()
        .expect("FocusManagerGotFocusEventArgs payload");
    push(Entry {
        name: "fm_got",
        label: 0,
        cid: p.correlation_id(),
        cancel: false,
        old: 0,
        new: p.new_focused_element().map(|element| addr(element)).unwrap_or(0),
    });
}

fn watch(element: &Strong<DependencyObject>) {
    UIElement::add_handler(element, LOST_FOCUS, record_lost, std::ptr::null_mut(), None, false);
    UIElement::add_handler(element, GOT_FOCUS, record_got, std::ptr::null_mut(), None, false);
    UIElement::add_handler(element, LOSING_FOCUS, record_losing, std::ptr::null_mut(), None, false);
    UIElement::add_handler(element, GETTING_FOCUS, record_getting, std::ptr::null_mut(), None, false);
}

fn watch_manager() {
    FocusManager::add_handler(FM_LOSING_FOCUS, record_fm_losing, std::ptr::null_mut(), None);
    FocusManager::add_handler(FM_GETTING_FOCUS, record_fm_getting, std::ptr::null_mut(), None);
    FocusManager::add_handler(FM_LOST_FOCUS, record_fm_lost, std::ptr::null_mut(), None);
    FocusManager::add_handler(FM_GOT_FOCUS, record_fm_got, std::ptr::null_mut(), None);
}

extern "C" fn cancel_on_losing(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let p = args
        .payload_mut::<LosingFocusEventArgs>()
        .expect("LosingFocusEventArgs payload");
    CANCEL_RESULT.with(|result| result.set(p.try_cancel()));
}

extern "C" fn redirect_on_getting(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let target = target_for(ctx as usize);
    let p = args
        .payload_mut::<GettingFocusEventArgs>()
        .expect("GettingFocusEventArgs payload");
    let accepted = p.try_set_new_focused_element(target.as_ref());
    REDIRECT_RESULT.with(|result| result.set(accepted));
}

extern "C" fn focus_target_on_got(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    REENTRANT_CALLS.with(|calls| calls.set(calls.get() + 1));
    let Some(target) = target_for(ctx as usize) else {
        return;
    };
    let result = UIElement::focus(&target, FocusState::Programmatic);
    REENTRANT_RESULTS.with(|results| results.borrow_mut().push(result));
}

extern "C" fn focus_target_on_losing(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(target) = target_for(ctx as usize) else {
        return;
    };
    let result = UIElement::focus(&target, FocusState::Programmatic);
    REENTRANT_RESULTS.with(|results| results.borrow_mut().push(result));
}

extern "C" fn on_async_focus(ctx: *mut c_void, result: FocusMovementResult) {
    let _ = ctx;
    ASYNC_RESULT.with(|slot| *slot.borrow_mut() = Some(result));
}

/// Two `ContentControl`s in a `StackPanel` under a `TestRoot`.
fn two_controls() -> (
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
    let panel = StackPanel::create();
    let a = ContentControl::create();
    let b = ContentControl::create();
    support::append_child(&panel, &a);
    support::append_child(&panel, &b);
    root.set_content(&panel);
    (root, a, b)
}

/// Three `ContentControl`s in a `StackPanel` under a `TestRoot`.
fn three_controls() -> (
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
    let panel = StackPanel::create();
    let a = ContentControl::create();
    let b = ContentControl::create();
    let c = ContentControl::create();
    support::append_child(&panel, &a);
    support::append_child(&panel, &b);
    support::append_child(&panel, &c);
    root.set_content(&panel);
    (root, a, b, c)
}

fn send_window_event(root: &support::TestRoot, kind: InputKind) {
    let event = InputEvent::new(kind, 1);
    window_input(&root.content_root(), &event).expect("window input");
}

fn is_focused(root: &support::TestRoot, element: &Strong<DependencyObject>) -> bool {
    FocusManager::get_focused_element(&root.content_root().xaml_root())
        .is_some_and(|focused| focused.ptr_eq(element))
}

// ---- tracer test (Task 1) ----

#[test]
fn focus_moves_between_controls_with_focus_state_and_events() {
    let (root, a, b) = two_controls();
    watch(&a);
    watch(&b);
    let xaml_root = root.content_root().xaml_root();

    assert!(UIElement::focus(&a, FocusState::Programmatic), "a is focusable");
    assert_eq!(UIElement::focus_state(&a), FocusState::Pointer);
    assert!(
        FocusManager::get_focused_element(&xaml_root)
            .is_some_and(|focused| focused.ptr_eq(&a)),
        "a is the focused element"
    );
    // LostFocus/GotFocus are raised asynchronously (focusmgr.cpp:2222, 2353).
    root.pump();
    let log = take_log();
    assert_eq!(
        names(&log),
        vec!["getting", "got"],
        "GettingFocus then GotFocus on a (no old element, so no routed LosingFocus)"
    );

    assert!(UIElement::focus(&b, FocusState::Keyboard), "b is focusable");
    assert_eq!(UIElement::focus_state(&a), FocusState::Unfocused);
    assert_eq!(UIElement::focus_state(&b), FocusState::Keyboard);
    assert!(
        FocusManager::get_focused_element(&xaml_root)
            .is_some_and(|focused| focused.ptr_eq(&b)),
        "b is the focused element"
    );
    root.pump();
    let log = take_log();
    assert_eq!(
        log.iter().map(|e| (e.name, e.label)).collect::<Vec<_>>(),
        vec![
            ("losing", addr(&a)),
            ("getting", addr(&b)),
            ("lost", addr(&a)),
            ("got", addr(&b)),
        ],
        "LosingFocus on a, GettingFocus on b, then LostFocus on a and GotFocus on b"
    );

    assert!(
        !UIElement::focus(&a, FocusState::Unfocused),
        "Focus(Unfocused) is refused"
    );
    assert_eq!(UIElement::focus_state(&b), FocusState::Keyboard, "focus is unchanged");
    assert!(
        FocusManager::get_focused_element(&xaml_root)
            .is_some_and(|focused| focused.ptr_eq(&b)),
        "focus is still on b"
    );
}

// ---- Task 2: changing focus events, rules and manager surface ----

#[test]
fn focus_change_event_order_and_correlation_id() {
    let (root, a, b) = two_controls();
    watch(&a);
    watch(&b);
    watch_manager();

    assert!(UIElement::focus(&a, FocusState::Programmatic));
    root.pump();
    let _ = take_log();

    assert!(UIElement::focus(&b, FocusState::Keyboard));
    // The changing-focus pair is synchronous; LostFocus/GotFocus run on the next dispatcher pass.
    assert_eq!(names(&take_log_peek()), vec!["losing", "fm_losing", "getting", "fm_getting"]);
    root.pump();
    let log = take_log();
    assert_eq!(
        names(&log),
        vec![
            "losing",
            "fm_losing",
            "getting",
            "fm_getting",
            "lost",
            "fm_lost",
            "got",
            "fm_got",
        ],
        "WinUI order: LosingFocus, GettingFocus, LostFocus, GotFocus (element then FocusManager)"
    );
    let cid = log[0].cid;
    assert_ne!(cid, 0, "a correlation id is allocated");
    for entry in &log {
        // The element-level LostFocus/GotFocus args are plain RoutedEventArgs (no payload and
        // no correlation id in WinUI either); the changing-focus and FocusManager args carry it.
        if !matches!(entry.name, "lost" | "got") {
            assert_eq!(
                entry.cid, cid,
                "every args of one change shares one correlation id"
            );
        }
    }
    assert_eq!(log[0].old, addr(&a));
    assert_eq!(log[0].new, addr(&b));
    assert_eq!(log[2].old, addr(&a));
    assert_eq!(log[2].new, addr(&b));
    assert_eq!(log[5].old, addr(&a));
    assert_eq!(log[7].new, addr(&b));
}

#[test]
fn losing_focus_cancel_leaves_focus_and_state_unchanged() {
    let (root, a, b) = two_controls();
    watch_manager();
    assert!(UIElement::focus(&a, FocusState::Programmatic));
    let _ = take_log();

    UIElement::add_handler(&a, LOSING_FOCUS, cancel_on_losing, std::ptr::null_mut(), None, false);
    assert!(
        !UIElement::focus(&b, FocusState::Keyboard),
        "a cancelled change reports failure"
    );
    assert!(CANCEL_RESULT.with(Cell::get), "try_cancel returned true");
    assert!(is_focused(&root, &a), "focus stays on a");
    assert_eq!(UIElement::focus_state(&a), FocusState::Pointer);
    assert_eq!(UIElement::focus_state(&b), FocusState::Unfocused);
    let log = take_log();
    assert_eq!(
        names(&log),
        vec!["fm_losing"],
        "only the LosingFocus pair ran; no GettingFocus, LostFocus or GotFocus"
    );
    assert!(log[0].cancel, "the cancel flag is visible to later handlers");
}

#[test]
fn getting_focus_redirect_moves_focus_to_new_element() {
    let (root, a, b, c) = three_controls();
    watch(&a);
    watch(&b);
    watch(&c);
    watch_manager();
    assert!(UIElement::focus(&a, FocusState::Programmatic));
    root.pump();
    let _ = take_log();

    set_target(1, &c);
    UIElement::add_handler(&b, GETTING_FOCUS, redirect_on_getting, label(1), None, false);

    assert!(UIElement::focus(&b, FocusState::Keyboard), "redirected focus succeeds");
    assert!(REDIRECT_RESULT.with(Cell::get), "try_set_new_focused_element returned true");
    assert!(is_focused(&root, &c), "focus ends on the redirected element");
    assert_eq!(UIElement::focus_state(&a), FocusState::Unfocused);
    assert_eq!(UIElement::focus_state(&b), FocusState::Unfocused);
    assert_eq!(UIElement::focus_state(&c), FocusState::Keyboard);
    root.pump();
    let log = take_log();
    assert_eq!(
        names(&log),
        vec![
            "losing",
            "fm_losing",
            "getting",
            "fm_getting",
            "losing",
            "fm_losing",
            "getting",
            "fm_getting",
            "lost",
            "fm_lost",
            "got",
            "fm_got",
        ],
        "a redirected change re-raises the changing-focus pair for the final target"
    );
    assert_eq!(log.last().expect("fm_got").new, addr(&c));
    assert_eq!(log[10].name, "got");
    assert_eq!(log[10].label, addr(&c), "GotFocus is raised on c");
}

#[test]
fn getting_focus_redirect_to_non_focusable_element_is_refused() {
    let (root, a, b) = two_controls();
    let panel = b.parent().expect("panel");
    let non_focusable = StackPanel::create();
    support::append_child(&panel, &non_focusable);
    assert!(UIElement::focus(&a, FocusState::Programmatic));
    let _ = take_log();

    set_target(2, &non_focusable);
    UIElement::add_handler(&b, GETTING_FOCUS, redirect_on_getting, label(2), None, false);

    assert!(UIElement::focus(&b, FocusState::Keyboard));
    assert!(
        !REDIRECT_RESULT.with(Cell::get),
        "try_set_new_focused_element refuses a non-focusable element"
    );
    assert!(is_focused(&root, &b), "the original target gets focus");
    assert_eq!(UIElement::focus_state(&b), FocusState::Keyboard);
    assert_eq!(UIElement::focus_state(&non_focusable), FocusState::Unfocused);
}

#[test]
fn not_focusable_cases_refuse_focus() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();

    let collapsed = ContentControl::create();
    support::set_visibility(&collapsed, false);

    let collapsed_ancestor = StackPanel::create();
    let under_collapsed = ContentControl::create();
    support::append_child(&collapsed_ancestor, &under_collapsed);
    support::set_visibility(&collapsed_ancestor, false);

    let disabled = ContentControl::create();
    disabled
        .set_value(
            uno_meta::metadata_api::PropertyIndex(PROP_CONTROL_ISENABLED),
            Value::Bool(false),
        )
        .expect("IsEnabled");

    let not_a_tab_stop = ContentControl::create();
    not_a_tab_stop
        .set_value(
            uno_meta::metadata_api::PropertyIndex(PROP_UIELEMENT_ISTABSTOP),
            Value::Bool(false),
        )
        .expect("IsTabStop");

    let detached = ContentControl::create();

    for element in [
        &collapsed,
        &collapsed_ancestor,
        &disabled,
        &not_a_tab_stop,
    ] {
        support::append_child(&panel, element);
    }
    root.set_content(&panel);

    for (element, name) in [
        (&collapsed, "collapsed"),
        (&under_collapsed, "under a collapsed ancestor"),
        (&disabled, "disabled Control"),
        (&not_a_tab_stop, "IsTabStop=false leaf"),
        (&detached, "detached element"),
    ] {
        assert!(
            !UIElement::focus(element, FocusState::Programmatic),
            "{name} is not focusable"
        );
        assert_eq!(UIElement::focus_state(element), FocusState::Unfocused);
        assert!(
            FocusManager::get_focused_element(&root.content_root().xaml_root()).is_none(),
            "{name} changed nothing"
        );
    }
}

#[test]
fn disabled_control_with_allow_focus_when_disabled_accepts_focus() {
    let (root, a, _b) = two_controls();
    a.set_value(
        uno_meta::metadata_api::PropertyIndex(PROP_FRAMEWORKELEMENT_ALLOWFOCUSWHENDISABLED),
        Value::Bool(true),
    )
    .expect("AllowFocusWhenDisabled");
    a.set_value(
        uno_meta::metadata_api::PropertyIndex(PROP_CONTROL_ISENABLED),
        Value::Bool(false),
    )
    .expect("IsEnabled");

    assert!(
        UIElement::focus(&a, FocusState::Programmatic),
        "a disabled control with AllowFocusWhenDisabled accepts focus"
    );
    assert!(is_focused(&root, &a));
    assert_eq!(UIElement::focus_state(&a), FocusState::Pointer);
}

#[test]
fn focusing_focused_element_with_different_state_updates_state() {
    let (root, a, _b) = two_controls();
    watch(&a);
    watch_manager();
    assert!(UIElement::focus(&a, FocusState::Programmatic));
    root.pump();
    let _ = take_log();

    assert!(
        UIElement::focus(&a, FocusState::Keyboard),
        "re-focusing the focused element succeeds"
    );
    assert!(is_focused(&root, &a));
    assert_eq!(UIElement::focus_state(&a), FocusState::Keyboard);
    root.pump();
    let log = take_log();
    assert!(
        log.iter().all(|e| !matches!(e.name, "losing" | "getting" | "lost" | "fm_losing" | "fm_getting" | "fm_lost")),
        "no changing-focus pair and no LostFocus: {:?}",
        names(&log)
    );
    assert!(
        log.iter().any(|e| e.name == "got" || e.name == "fm_got"),
        "focusmgr.cpp raises GotFocus when the state changes"
    );

    // Same state again: nothing raised.
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    root.pump();
    assert!(take_log().is_empty(), "no event when nothing changed");
}

#[test]
fn focused_element_removed_from_tree_releases_focus() {
    let (root, a, b) = two_controls();
    watch(&a);
    watch(&b);
    watch_manager();
    assert!(UIElement::focus(&a, FocusState::Programmatic));
    let _ = take_log();

    let panel = a.parent().expect("panel");
    let children = Panel::children(&panel).expect("children");
    assert!(UIElementCollection::remove(&children, &Value::Object(a.clone())));

    assert!(!is_focused(&root, &a), "the removed element is not focused");
    assert!(is_focused(&root, &b), "focus moves to the next focusable element");
    assert_eq!(UIElement::focus_state(&a), FocusState::Unfocused);
    assert_eq!(UIElement::focus_state(&b), FocusState::Pointer);
    let log = take_log();
    assert!(
        log.iter().all(|e| e.label != addr(&a)),
        "nothing is raised on the removed element: {:?}",
        names(&log)
    );
}

#[test]
fn focused_element_collapsed_releases_focus() {
    let (root, a, b) = two_controls();
    watch(&a);
    watch(&b);
    assert!(UIElement::focus(&a, FocusState::Programmatic));
    root.pump();
    let _ = take_log();

    support::set_visibility(&a, false);
    root.pump();

    assert!(!is_focused(&root, &a), "the collapsed element lost focus");
    assert!(is_focused(&root, &b), "focus moves to the next focusable element");
    assert_eq!(UIElement::focus_state(&a), FocusState::Unfocused);
    assert_eq!(UIElement::focus_state(&b), FocusState::Pointer);
    let log = take_log();
    assert!(log.iter().any(|e| e.name == "losing" && e.label == addr(&a)));
    assert!(log.iter().any(|e| e.name == "lost" && e.label == addr(&a)));
}

#[test]
fn focused_element_disabled_releases_focus() {
    let (root, a, b) = two_controls();
    assert!(UIElement::focus(&a, FocusState::Programmatic));

    a.set_value(
        uno_meta::metadata_api::PropertyIndex(PROP_CONTROL_ISENABLED),
        Value::Bool(false),
    )
    .expect("IsEnabled");

    assert!(!is_focused(&root, &a), "the disabled element lost focus");
    assert!(is_focused(&root, &b), "focus moves to the next focusable element");
    assert_eq!(UIElement::focus_state(&a), FocusState::Unfocused);
}

#[test]
fn focused_element_disabled_with_allow_focus_when_disabled_keeps_focus() {
    let (root, a, _b) = two_controls();
    a.set_value(
        uno_meta::metadata_api::PropertyIndex(PROP_FRAMEWORKELEMENT_ALLOWFOCUSWHENDISABLED),
        Value::Bool(true),
    )
    .expect("AllowFocusWhenDisabled");
    assert!(UIElement::focus(&a, FocusState::Programmatic));

    a.set_value(
        uno_meta::metadata_api::PropertyIndex(PROP_CONTROL_ISENABLED),
        Value::Bool(false),
    )
    .expect("IsEnabled");

    assert!(is_focused(&root, &a), "AllowFocusWhenDisabled keeps focus");
    assert_eq!(UIElement::focus_state(&a), FocusState::Pointer);
}

#[test]
fn reentrant_focus_from_losing_focus_handler_is_rejected() {
    let (root, a, b, c) = three_controls();
    assert!(UIElement::focus(&a, FocusState::Programmatic));

    set_target(3, &c);
    UIElement::add_handler(&a, LOSING_FOCUS, focus_target_on_losing, label(3), None, false);

    assert!(UIElement::focus(&b, FocusState::Keyboard));
    let results = REENTRANT_RESULTS.with(|results| results.borrow().clone());
    assert_eq!(results, vec![false], "the re-entrant request is rejected while focus is changing");
    assert!(is_focused(&root, &b), "the outer change completes on b");
    assert_eq!(UIElement::focus_state(&c), FocusState::Unfocused);
}

#[test]
fn reentrant_focus_from_got_focus_handler_terminates() {
    let (root, a, b) = two_controls();
    assert!(UIElement::focus(&a, FocusState::Programmatic));
    root.pump();
    let _ = take_log();

    // a's GotFocus handler asks for b; b's GotFocus handler asks back for a.
    set_target(4, &b);
    set_target(5, &a);
    UIElement::add_handler(&a, GOT_FOCUS, focus_target_on_got, label(4), None, false);
    UIElement::add_handler(&b, GOT_FOCUS, focus_target_on_got, label(5), None, false);

    assert!(UIElement::focus(&b, FocusState::Keyboard));
    assert_eq!(REENTRANT_CALLS.with(Cell::get), 0, "GotFocus has not run yet");
    assert!(is_focused(&root, &b), "the change itself completes on b");
    assert_eq!(UIElement::focus_state(&b), FocusState::Keyboard);
    assert_eq!(UIElement::focus_state(&a), FocusState::Unfocused);

    // GotFocus runs outside the focus lock on a later dispatcher pass (WinUI raises it
    // asynchronously), so b's handler moves focus back to a. a's own GotFocus is queued for
    // the following pass: each pass runs one hop and the ping-pong never recurses.
    root.pump();
    assert_eq!(REENTRANT_CALLS.with(Cell::get), 1, "one handler per dispatcher pass");
    assert!(is_focused(&root, &a));
    root.pump();
    assert_eq!(REENTRANT_CALLS.with(Cell::get), 2);
    assert!(is_focused(&root, &b));
    let results = REENTRANT_RESULTS.with(|results| results.borrow().clone());
    assert_eq!(results, vec![true, true], "GotFocus handlers may move focus");
}

#[test]
fn focus_manager_static_events_observe_every_change() {
    let (root, a, b) = two_controls();
    watch_manager();

    assert!(UIElement::focus(&a, FocusState::Programmatic));
    root.pump();
    let first = take_log();
    assert_eq!(
        names(&first),
        vec!["fm_losing", "fm_getting", "fm_lost", "fm_got"],
        "the first change has no old element: LosingFocus(old=null), GettingFocus(a), LostFocus(null), GotFocus(a)"
    );
    assert_eq!(first[1].new, addr(&a));
    assert_eq!(first[3].new, addr(&a));
    assert_eq!(first[0].cid, first[1].cid);
    assert_eq!(first[2].cid, first[3].cid);

    assert!(UIElement::focus(&b, FocusState::Keyboard));
    root.pump();
    let second = take_log();
    assert_eq!(
        names(&second),
        vec!["fm_losing", "fm_getting", "fm_lost", "fm_got"]
    );
    assert_eq!(second[0].old, addr(&a));
    assert_eq!(second[1].new, addr(&b));
    assert_eq!(second[2].old, addr(&a));
    assert_eq!(second[3].new, addr(&b));
    assert_ne!(second[0].cid, first[0].cid, "each change gets its own correlation id");
    assert!(is_focused(&root, &b));
}

#[test]
fn window_deactivation_and_activation_remember_focus() {
    let (root, a, b) = two_controls();
    watch(&a);
    watch(&b);
    watch_manager();
    assert!(UIElement::focus(&a, FocusState::Programmatic));
    root.pump();
    let _ = take_log();

    send_window_event(&root, InputKind::Deactivated);
    root.pump();
    assert!(!root.content_root().is_activated());
    assert!(is_focused(&root, &a), "the focused element is remembered while deactivated");
    assert_eq!(
        UIElement::focus_state(&a),
        FocusState::Pointer,
        "deactivation does not change FocusState"
    );
    let log = take_log();
    assert!(
        log.iter().any(|e| e.name == "losing" && e.label == addr(&a)),
        "LosingFocus is raised on deactivation"
    );
    assert!(log.iter().any(|e| e.name == "lost" && e.label == addr(&a)));
    assert!(
        log.iter().any(|e| e.name == "fm_got" && e.new == 0),
        "FocusManager.GotFocus is raised with no element"
    );

    send_window_event(&root, InputKind::Activated);
    root.pump();
    assert!(root.content_root().is_activated());
    assert!(is_focused(&root, &a), "the same element is focused again");
    assert_eq!(UIElement::focus_state(&a), FocusState::Pointer);
    let log = take_log();
    assert!(
        log.iter().any(|e| e.name == "getting" && e.label == addr(&a)),
        "GettingFocus is raised on activation"
    );
    assert!(log.iter().any(|e| e.name == "got" && e.label == addr(&a)));
    assert!(
        log.iter().any(|e| e.name == "fm_lost" && e.old == 0),
        "FocusManager.LostFocus is raised with no element"
    );
}

/// A `Page` holding a non-focusable `TextBlock` then two `ContentControl`s (the Page itself is
/// not a tab stop, like WinUI's `Page`).
fn page_with_controls() -> (
    Strong<DependencyObject>,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let page = Page::create();
    let panel = StackPanel::create();
    support::append_child(&panel, &TextBlock::create());
    let a = ContentControl::create();
    let b = ContentControl::create();
    support::append_child(&panel, &a);
    support::append_child(&panel, &b);
    UserControl::set_content(&page, Value::Object(panel)).expect("Page.Content");
    (page, a, b)
}

/// WinUI `Page::OnLoaded` (Page_Partial.cpp:490-520) / Uno `Page.OnLoaded` (Page.mux.cs:29-72):
/// a Page loaded into an activated window with nothing focused gives its first focusable
/// element programmatic focus, displayed as Pointer before input.
#[test]
fn page_loaded_into_activated_window_focuses_first_focusable() {
    let root = support::TestRoot::new(SizeF { width: 200.0, height: 200.0 }, 1.0);
    send_window_event(&root, InputKind::Activated);
    let (page, a, _b) = page_with_controls();
    root.set_content(&page);
    root.layout().expect("layout");
    root.pump();
    assert!(is_focused(&root, &a), "the first focusable element is focused");
    assert_eq!(UIElement::focus_state(&a), FocusState::Pointer);
}

/// WinUI `CFocusManager::SetWindowFocus` (focusmgr.cpp:3253-3310) / Uno
/// `FocusManager.SetWindowFocus` (FocusManager.mux.cs:2997-3035): a Page that loaded into a
/// window that was not active gets no focus; activating the window then focuses the first
/// focusable element from the root.
#[test]
fn window_activated_after_page_load_focuses_first_focusable() {
    let root = support::TestRoot::new(SizeF { width: 200.0, height: 200.0 }, 1.0);
    let (page, a, _b) = page_with_controls();
    root.set_content(&page);
    root.layout().expect("layout");
    root.pump();
    assert!(
        FocusManager::get_focused_element(&root.content_root().xaml_root()).is_none(),
        "nothing is focused before activation"
    );
    send_window_event(&root, InputKind::Activated);
    root.pump();
    assert!(is_focused(&root, &a), "activation focuses the first focusable element");
    assert_eq!(UIElement::focus_state(&a), FocusState::Pointer);
}

/// `SetWindowFocus` (focusmgr.cpp:3253-3310): with a focused element, re-activation re-raises
/// focus on that element rather than moving to the first focusable one.
#[test]
fn window_reactivated_keeps_focused_element() {
    let root = support::TestRoot::new(SizeF { width: 200.0, height: 200.0 }, 1.0);
    send_window_event(&root, InputKind::Activated);
    let (page, a, b) = page_with_controls();
    root.set_content(&page);
    root.layout().expect("layout");
    root.pump();
    assert!(is_focused(&root, &a));
    assert!(UIElement::focus(&b, FocusState::Keyboard));
    root.pump();
    send_window_event(&root, InputKind::Deactivated);
    send_window_event(&root, InputKind::Activated);
    root.pump();
    assert!(is_focused(&root, &b), "the focused element keeps focus");
    assert_eq!(UIElement::focus_state(&b), FocusState::Keyboard);
    send_window_event(&root, InputKind::Activated);
    root.pump();
    assert!(is_focused(&root, &b), "a repeated activation keeps focus too");
}

#[test]
fn programmatic_focus_reports_request_but_presents_last_input_device() {
    use uno_host::input_event::PointerDeviceKind;

    let (root, a, b) = two_controls();
    watch(&a);
    watch(&b);
    let check = |target: &Strong<DependencyObject>, expected| {
        REQUESTED_STATE.set(None);
        assert!(UIElement::focus(target, FocusState::Programmatic));
        assert_eq!(REQUESTED_STATE.get(), Some(FocusState::Programmatic));
        assert_eq!(UIElement::focus_state(target), expected);
    };
    check(&a, FocusState::Pointer);
    for device in [PointerDeviceKind::Mouse, PointerDeviceKind::Touch, PointerDeviceKind::Pen] {
        let mut event = InputEvent::new(InputKind::PointerMove, 1);
        event.device = device;
        window_input(&root.content_root(), &event).expect("pointer move");
        check(&b, FocusState::Pointer);
        let mut key = InputEvent::new(InputKind::KeyUp, 2);
        key.key = 65;
        window_input(&root.content_root(), &key).expect("keyboard");
        check(&a, FocusState::Keyboard);
    }
    let mut gamepad = InputEvent::new(InputKind::KeyUp, 3);
    gamepad.key = 195;
    window_input(&root.content_root(), &gamepad).expect("gamepad");
    check(&b, FocusState::Keyboard);
}

#[test]
fn pointer_focus_honours_allow_focus_on_interaction() {
    let (root, a, b) = two_controls();
    assert!(UIElement::focus(&a, FocusState::Pointer));
    assert_eq!(UIElement::focus_state(&a), FocusState::Pointer);
    assert!(is_focused(&root, &a));

    b.set_value(
        uno_meta::metadata_api::PropertyIndex(PROP_FRAMEWORKELEMENT_ALLOWFOCUSONINTERACTION),
        Value::Bool(false),
    )
    .expect("AllowFocusOnInteraction");

    assert!(
        !UIElement::focus(&b, FocusState::Pointer),
        "pointer focus is refused when AllowFocusOnInteraction is false"
    );
    assert!(is_focused(&root, &a), "focus stays on a");
    assert_eq!(UIElement::focus_state(&b), FocusState::Unfocused);

    assert!(
        UIElement::focus(&b, FocusState::Programmatic),
        "programmatic focus ignores AllowFocusOnInteraction"
    );
    assert_eq!(UIElement::focus_state(&b), FocusState::Pointer);
}

#[test]
fn try_focus_async_completes_synchronously() {
    // WinUI creates the focus operation without a dispatcher so it completes synchronously
    // (FocusAsyncOperation.h, CreateFocusAsyncOperation).
    let (root, a, b) = two_controls();
    assert!(UIElement::focus(&a, FocusState::Programmatic));
    ASYNC_RESULT.with(|slot| *slot.borrow_mut() = None);

    let operation = FocusManager::try_focus_async(&b, FocusState::Keyboard);
    assert_eq!(operation.status(), AsyncStatus::Completed);
    assert!(is_focused(&root, &b), "focus moved before TryFocusAsync returned");
    operation.set_completed(on_async_focus, std::ptr::null_mut());
    let result = ASYNC_RESULT
        .with(|slot| *slot.borrow())
        .expect("Completed runs at once on a completed operation");
    assert_eq!(operation.get_results(), Some(result));
    assert!(result.succeeded);
    assert!(result.was_moved);
    assert!(is_focused(&root, &b));
    assert_eq!(UIElement::focus_state(&b), FocusState::Keyboard);
    assert_eq!(UIElement::focus_state(&a), FocusState::Unfocused);
}

#[test]
fn try_focus_async_on_non_focusable_element_completes_failed() {
    let (root, a, b) = two_controls();
    assert!(UIElement::focus(&a, FocusState::Programmatic));
    support::set_visibility(&b, false);
    ASYNC_RESULT.with(|slot| *slot.borrow_mut() = None);

    let result = FocusManager::try_focus_async(&b, FocusState::Keyboard)
        .get_results()
        .expect("completed");
    assert!(!result.succeeded);
    assert!(!result.was_moved);
    assert!(is_focused(&root, &a), "focus is unchanged");
}

// ---- Task 3: ported Uno core focus tests (D-17: XAML trees rebuilt in code) ----

thread_local! {
    static ORDER: RefCell<String> = const { RefCell::new(String::new()) };
    static ORDER_NAMES: RefCell<Vec<(usize, &'static str)>> = const { RefCell::new(Vec::new()) };
    static ORDER_CIDS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static ORDER_LAST_CID: Cell<u64> = const { Cell::new(0) };
}

fn reset_order() {
    ORDER.with(|order| order.borrow_mut().clear());
    ORDER_NAMES.with(|names| names.borrow_mut().clear());
    ORDER_CIDS.with(|cids| cids.borrow_mut().clear());
    ORDER_LAST_CID.with(|last| last.set(0));
}

fn set_name(id: usize, name: &'static str) {
    ORDER_NAMES.with(|names| names.borrow_mut().push((id, name)));
}

fn name_for(id: usize) -> &'static str {
    ORDER_NAMES.with(|names| {
        names
            .borrow()
            .iter()
            .find(|(key, _)| *key == id)
            .map(|(_, name)| *name)
            .unwrap_or("?")
    })
}

fn order_append(text: &str) {
    ORDER.with(|order| order.borrow_mut().push_str(text));
}

fn order() -> String {
    ORDER.with(|order| order.borrow().clone())
}

/// `FocusEventOrderingTester.CorrelationIDToLoggedString`: the first time a correlation id is
/// seen it is numbered; a repeat of the immediately-previous id logs nothing.
fn order_cid_suffix(cid: u64) -> String {
    ORDER_CIDS.with(|cids| {
        let mut cids = cids.borrow_mut();
        if let Some(index) = cids.iter().position(|existing| *existing == cid) {
            if ORDER_LAST_CID.with(Cell::get) == cid {
                return String::new();
            }
            ORDER_LAST_CID.with(|last| last.set(cid));
            format!(":{}", index + 1)
        } else {
            cids.push(cid);
            ORDER_LAST_CID.with(|last| last.set(cid));
            format!(":{}", cids.len())
        }
    })
}

fn canceled_suffix(cancel: bool) -> &'static str {
    if cancel { ":Canceled" } else { "" }
}

fn handled_suffix(handled: bool) -> &'static str {
    if handled { ":Handled" } else { "" }
}

extern "C" fn order_losing(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let p = args.payload::<LosingFocusEventArgs>().expect("payload");
    order_append(&format!(
        "[{}LosingFocus{}{}{}]",
        name_for(ctx as usize),
        canceled_suffix(p.cancel()),
        handled_suffix(p.handled()),
        order_cid_suffix(p.correlation_id())
    ));
}

extern "C" fn order_getting(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let p = args.payload::<GettingFocusEventArgs>().expect("payload");
    order_append(&format!(
        "[{}GettingFocus{}{}{}]",
        name_for(ctx as usize),
        canceled_suffix(p.cancel()),
        handled_suffix(p.handled()),
        order_cid_suffix(p.correlation_id())
    ));
}

extern "C" fn order_lost(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    order_append(&format!("[{}LostFocus]", name_for(ctx as usize)));
}

extern "C" fn order_got(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    order_append(&format!("[{}GotFocus]", name_for(ctx as usize)));
}

extern "C" fn order_fm_losing(_ctx: *mut c_void, args: &mut RoutedEventArgs) {
    let p = args.payload::<LosingFocusEventArgs>().expect("payload");
    order_append(&format!(
        "[FocusManagerLosingFocus{}{}{}]",
        canceled_suffix(p.cancel()),
        handled_suffix(p.handled()),
        order_cid_suffix(p.correlation_id())
    ));
}

extern "C" fn order_fm_getting(_ctx: *mut c_void, args: &mut RoutedEventArgs) {
    let p = args.payload::<GettingFocusEventArgs>().expect("payload");
    order_append(&format!(
        "[FocusManagerGettingFocus{}{}{}]",
        canceled_suffix(p.cancel()),
        handled_suffix(p.handled()),
        order_cid_suffix(p.correlation_id())
    ));
}

extern "C" fn order_fm_lost(_ctx: *mut c_void, args: &mut RoutedEventArgs) {
    let p = args
        .payload::<FocusManagerLostFocusEventArgs>()
        .expect("payload");
    order_append(&format!(
        "[FocusManagerLostFocus{}]",
        order_cid_suffix(p.correlation_id())
    ));
}

extern "C" fn order_fm_got(_ctx: *mut c_void, args: &mut RoutedEventArgs) {
    let p = args
        .payload::<FocusManagerGotFocusEventArgs>()
        .expect("payload");
    order_append(&format!(
        "[FocusManagerGotFocus{}]",
        order_cid_suffix(p.correlation_id())
    ));
}

/// `FocusEventOrderingTester` for one element: LosingFocus/GettingFocus with handledEventsToo,
/// LostFocus/GotFocus normal, name logged by `name`.
fn watch_order(element: &Strong<DependencyObject>, id: usize, name: &'static str) {
    set_name(id, name);
    UIElement::add_handler(element, LOSING_FOCUS, order_losing, label(id), None, true);
    UIElement::add_handler(element, GETTING_FOCUS, order_getting, label(id), None, true);
    UIElement::add_handler(element, LOST_FOCUS, order_lost, label(id), None, false);
    UIElement::add_handler(element, GOT_FOCUS, order_got, label(id), None, false);
}

/// `FocusEventOrderingTester.AddEventsToFocusManager`.
fn watch_manager_order() {
    FocusManager::add_handler(FM_LOSING_FOCUS, order_fm_losing, std::ptr::null_mut(), None);
    FocusManager::add_handler(FM_GETTING_FOCUS, order_fm_getting, std::ptr::null_mut(), None);
    FocusManager::add_handler(FM_LOST_FOCUS, order_fm_lost, std::ptr::null_mut(), None);
    FocusManager::add_handler(FM_GOT_FOCUS, order_fm_got, std::ptr::null_mut(), None);
}

extern "C" fn set_cancel_on_getting(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let p = args
        .payload_mut::<GettingFocusEventArgs>()
        .expect("payload");
    p.set_cancel(ctx as usize != 0);
}

extern "C" fn record_losing_called(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    CANCEL_RESULT.with(|called| called.set(true));
}

/// Given_FocusManager.IsTabStop_False_Check_Inner.
#[test]
fn is_tab_stop_false_check_inner() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let outer_control = ContentControl::create();
    outer_control
        .set_value(
            uno_meta::metadata_api::PropertyIndex(PROP_UIELEMENT_ISTABSTOP),
            Value::Bool(false),
        )
        .expect("IsTabStop");
    let content_root = StackPanel::create();
    let text = TextBlock::create();
    let inner_control = ContentControl::create();
    support::append_child(&content_root, &text);
    support::append_child(&content_root, &inner_control);
    ContentControl::set_content(&outer_control, Value::Object(content_root)).expect("content");
    root.set_content(&outer_control);

    assert!(UIElement::focus(&outer_control, FocusState::Programmatic));
    assert!(is_focused(&root, &inner_control));
    assert_eq!(UIElement::focus_state(&outer_control), FocusState::Unfocused);
}

/// Given_FocusManager_DetachedElements.When_Focus_Detached_Element_Should_Fail.
#[test]
fn when_focus_detached_element_should_fail() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let attached = ContentControl::create();
    let removed = ContentControl::create();
    support::append_child(&panel, &attached);
    support::append_child(&panel, &removed);
    root.set_content(&panel);
    assert!(UIElement::focus(&attached, FocusState::Programmatic));

    let children = Panel::children(&panel).expect("children");
    assert!(UIElementCollection::remove(&children, &Value::Object(removed.clone())));
    let never_attached = ContentControl::create();

    assert!(!UIElement::focus(&never_attached, FocusState::Programmatic));
    assert!(!UIElement::focus(&removed, FocusState::Programmatic));
    assert!(is_focused(&root, &attached));
}

/// Given_FocusManager_DetachedElements.When_FindFirstFocusableElement_On_Detached_Subtree_Should_Return_Null.
#[test]
fn when_find_first_focusable_element_on_detached_subtree_should_return_null() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let attached = ContentControl::create();
    let removed_subtree = StackPanel::create();
    support::append_child(&removed_subtree, &ContentControl::create());
    support::append_child(&panel, &attached);
    support::append_child(&panel, &removed_subtree);
    root.set_content(&panel);

    let children = Panel::children(&panel).expect("children");
    assert!(UIElementCollection::remove(
        &children,
        &Value::Object(removed_subtree.clone())
    ));
    let never_attached_subtree = StackPanel::create();
    support::append_child(&never_attached_subtree, &ContentControl::create());

    assert!(FocusManager::find_first_focusable_element(&never_attached_subtree).is_none());
    assert!(FocusManager::find_last_focusable_element(&never_attached_subtree).is_none());
    assert!(FocusManager::find_first_focusable_element(&removed_subtree).is_none());
    assert!(FocusManager::find_last_focusable_element(&removed_subtree).is_none());
}

/// Given_FocusManager_DetachedElements.When_Focused_Loaded_Control_Is_Removed_Should_Not_Remain_Focused.
#[test]
fn when_focused_loaded_control_is_removed_should_not_remain_focused() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let removed = ContentControl::create();
    let next = ContentControl::create();
    support::append_child(&panel, &removed);
    support::append_child(&panel, &next);
    root.set_content(&panel);
    assert!(UIElement::focus(&removed, FocusState::Programmatic));

    let children = Panel::children(&panel).expect("children");
    assert!(UIElementCollection::remove(&children, &Value::Object(removed.clone())));
    root.pump();

    assert!(!is_focused(&root, &removed));
    assert!(is_focused(&root, &next));
}

/// Given_FocusManager_DetachedElements.When_Focused_TextBlock_Is_Removed_Should_Not_Remain_Focused.
#[test]
fn when_focused_text_block_is_removed_should_not_remain_focused() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let removed = TextBlock::create();
    removed
        .set_value(
            uno_meta::metadata_api::PropertyIndex(PROP_UIELEMENT_ISTABSTOP),
            Value::Bool(true),
        )
        .expect("IsTabStop");
    support::append_child(&panel, &removed);
    root.set_content(&panel);
    assert!(UIElement::focus(&removed, FocusState::Programmatic));

    let children = Panel::children(&panel).expect("children");
    assert!(UIElementCollection::remove(&children, &Value::Object(removed.clone())));
    root.pump();

    assert!(!UIElement::focus(&removed, FocusState::Programmatic));
    assert!(!is_focused(&root, &removed));
}

/// Given_FocusManager_DetachedElements.When_Focused_Element_Is_Removed_LosingFocus_Cannot_Cancel_Or_Redirect.
///
/// Ported to the parity outcome WinUI defines (the upstream test notes its cancel/redirect
/// mechanics are Uno-only): removing the focused element releases focus without raising
/// anything on the dead element (T-05-29).
#[test]
fn when_focused_element_is_removed_losing_focus_cannot_cancel_or_redirect() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let removed = TextBlock::create();
    removed
        .set_value(
            uno_meta::metadata_api::PropertyIndex(PROP_UIELEMENT_ISTABSTOP),
            Value::Bool(true),
        )
        .expect("IsTabStop");
    support::append_child(&panel, &removed);
    root.set_content(&panel);
    assert!(UIElement::focus(&removed, FocusState::Programmatic));

    CANCEL_RESULT.with(|called| called.set(false));
    UIElement::add_handler(
        &removed,
        LOSING_FOCUS,
        record_losing_called,
        std::ptr::null_mut(),
        None,
        false,
    );

    let children = Panel::children(&panel).expect("children");
    assert!(UIElementCollection::remove(&children, &Value::Object(removed.clone())));
    root.pump();

    assert!(
        !CANCEL_RESULT.with(Cell::get),
        "nothing is raised on the removed element"
    );
    assert!(!is_focused(&root, &removed));
    assert!(!UIElement::focus(&removed, FocusState::Programmatic));
}

/// Given_FocusManager_DetachedElements.When_Focus_Target_Is_Removed_Should_Not_Steal_Focus.
#[test]
fn when_focus_target_is_removed_should_not_steal_focus() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let dialog = StackPanel::create();
    let ok_button = ContentControl::create();
    support::append_child(&dialog, &ok_button);
    let stray_panel = StackPanel::create();
    let stray_button = ContentControl::create();
    support::append_child(&stray_panel, &stray_button);
    support::append_child(&panel, &dialog);
    support::append_child(&panel, &stray_panel);
    root.set_content(&panel);
    assert!(UIElement::focus(&ok_button, FocusState::Programmatic));

    let children = Panel::children(&panel).expect("children");
    assert!(UIElementCollection::remove(&children, &Value::Object(stray_panel.clone())));
    root.pump();

    assert!(!UIElement::focus(&stray_button, FocusState::Programmatic));
    assert!(is_focused(&root, &ok_button));
}

/// Given_FocusManager_DetachedElements.When_Focused_Control_Is_Removed_Before_Loaded_Should_Not_Remain_Focused.
#[test]
fn when_focused_control_is_removed_before_loaded_should_not_remain_focused() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let attached = ContentControl::create();
    support::append_child(&panel, &attached);
    root.set_content(&panel);
    assert!(UIElement::focus(&attached, FocusState::Programmatic));

    let removed = ContentControl::create();
    support::append_child(&panel, &removed);
    assert!(UIElement::focus(&removed, FocusState::Programmatic));

    let children = Panel::children(&panel).expect("children");
    assert!(UIElementCollection::remove(&children, &Value::Object(removed.clone())));
    root.pump();

    assert!(!is_focused(&root, &removed));
}

/// FocusTests.VerifyFindFirstFocusableElement.
#[test]
fn verify_find_first_focusable_element() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let button = ContentControl::create();
    let sp = StackPanel::create();
    let button2 = ContentControl::create();
    let button3 = ContentControl::create();
    support::append_child(&sp, &button2);
    support::append_child(&sp, &button3);
    support::append_child(&panel, &button);
    support::append_child(&panel, &sp);
    root.set_content(&panel);

    assert_eq!(
        FocusManager::find_first_focusable_element(&sp)
            .map(|found| addr(&found)),
        Some(addr(&button2))
    );
}

/// FocusTests.VerifyFindLastFocusableElement.
#[test]
fn verify_find_last_focusable_element() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let button = ContentControl::create();
    let sp = StackPanel::create();
    let button2 = ContentControl::create();
    let button3 = ContentControl::create();
    let button4 = ContentControl::create();
    support::append_child(&sp, &button2);
    support::append_child(&sp, &button3);
    support::append_child(&panel, &button);
    support::append_child(&panel, &sp);
    support::append_child(&panel, &button4);
    root.set_content(&panel);

    assert_eq!(
        FocusManager::find_last_focusable_element(&sp).map(|found| addr(&found)),
        Some(addr(&button3))
    );
}

fn set_tab_index(element: &DependencyObject, index: i32) {
    element
        .set_value(
            uno_meta::metadata_api::PropertyIndex(PROP_UIELEMENT_TABINDEX),
            Value::I32(index),
        )
        .expect("TabIndex");
}

/// FocusTests.VerifyFindAndLastFocusableElementWithTabIndex.
#[test]
fn verify_find_and_last_focusable_element_with_tab_index() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let button = ContentControl::create();
    let sp = StackPanel::create();
    let button2 = ContentControl::create();
    let button3 = ContentControl::create();
    let button4 = ContentControl::create();
    let button5 = ContentControl::create();
    set_tab_index(&button2, 3);
    set_tab_index(&button3, 4);
    set_tab_index(&button4, 1);
    set_tab_index(&button5, 2);
    for child in [&button2, &button3, &button4, &button5] {
        support::append_child(&sp, child);
    }
    support::append_child(&panel, &button);
    support::append_child(&panel, &sp);
    root.set_content(&panel);

    assert_eq!(
        FocusManager::find_first_focusable_element(&sp).map(|found| addr(&found)),
        Some(addr(&button4))
    );
    assert_eq!(
        FocusManager::find_last_focusable_element(&sp).map(|found| addr(&found)),
        Some(addr(&button3))
    );
}

/// FocusTests.VerifyFindAndLastFocusableElementWhenElementAdded.
#[test]
fn verify_find_and_last_focusable_element_when_element_added() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let button = ContentControl::create();
    let button2 = ContentControl::create();
    support::append_child(&panel, &button);
    support::append_child(&panel, &button2);
    root.set_content(&panel);

    assert_eq!(
        FocusManager::find_first_focusable_element(&panel).map(|found| addr(&found)),
        Some(addr(&button))
    );
    assert_eq!(
        FocusManager::find_last_focusable_element(&panel).map(|found| addr(&found)),
        Some(addr(&button2))
    );

    let button3 = ContentControl::create();
    let button4 = ContentControl::create();
    support::append_child(&panel, &button3);
    let children = Panel::children(&panel).expect("children");
    UIElementCollection::insert_at(&children, 0, Value::Object(button4.clone()))
        .expect("insert at 0");

    assert_eq!(
        FocusManager::find_first_focusable_element(&panel).map(|found| addr(&found)),
        Some(addr(&button4))
    );
    assert_eq!(
        FocusManager::find_last_focusable_element(&panel).map(|found| addr(&found)),
        Some(addr(&button3))
    );
}

/// FocusTests.VerifyFocusEventOrderOnUIElement.
#[test]
fn verify_focus_event_order_on_uielement() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let inner1 = StackPanel::create();
    let inner2 = StackPanel::create();
    let inner3 = StackPanel::create();
    for (element, is_tab_stop) in [(&inner1, true), (&inner2, false), (&inner3, true)] {
        element
            .set_value(
                uno_meta::metadata_api::PropertyIndex(PROP_UIELEMENT_ISTABSTOP),
                Value::Bool(is_tab_stop),
            )
            .expect("IsTabStop");
        support::append_child(&panel, element);
    }
    root.set_content(&panel);
    assert!(UIElement::focus(&inner1, FocusState::Keyboard));
    root.pump();

    reset_order();
    watch_order(&inner1, 1, "innerSP1");
    watch_order(&inner3, 3, "innerSP3");
    watch_manager_order();

    // innerSP2 is not focusable, so Focus does not move.
    assert!(!UIElement::focus(&inner2, FocusState::Keyboard));
    assert!(is_focused(&root, &inner1));

    assert!(UIElement::focus(&inner3, FocusState::Keyboard));
    assert!(is_focused(&root, &inner3));
    root.pump();
    assert_eq!(
        order(),
        "[innerSP1LosingFocus:1][FocusManagerLosingFocus][innerSP3GettingFocus][FocusManagerGettingFocus][innerSP1LostFocus][FocusManagerLostFocus][innerSP3GotFocus][FocusManagerGotFocus]"
    );
}

#[derive(Clone, Copy)]
enum AsyncTarget {
    Control,
    StackPanel,
    TextBlock,
}

fn focus_async_validation(
    target: AsyncTarget,
    should_cancel: bool,
    expected_order: &str,
) -> bool {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let element1 = ContentControl::create();
    let sp = StackPanel::create();
    let element2 = match target {
        AsyncTarget::Control => ContentControl::create(),
        AsyncTarget::StackPanel => {
            let element = StackPanel::create();
            element
                .set_value(
                    uno_meta::metadata_api::PropertyIndex(PROP_UIELEMENT_ISTABSTOP),
                    Value::Bool(true),
                )
                .expect("IsTabStop");
            element
        }
        AsyncTarget::TextBlock => {
            let element = TextBlock::create();
            element
                .set_value(
                    uno_meta::metadata_api::PropertyIndex(PROP_UIELEMENT_ISTABSTOP),
                    Value::Bool(true),
                )
                .expect("IsTabStop");
            element
        }
    };
    let third = ContentControl::create();
    let fourth = ContentControl::create();
    support::append_child(&sp, &element2);
    support::append_child(&sp, &third);
    support::append_child(&panel, &element1);
    support::append_child(&panel, &sp);
    support::append_child(&panel, &fourth);
    root.set_content(&panel);

    assert!(UIElement::focus(&element1, FocusState::Keyboard));
    // FocusHelper.EnsureFocusAsync waits for the queued GotFocus.
    root.pump();
    reset_order();
    watch_order(&element1, 1, "element1");
    watch_order(&element2, 2, "element2");
    watch_manager_order();
    UIElement::add_handler(
        &element2,
        GETTING_FOCUS,
        set_cancel_on_getting,
        label(should_cancel as usize),
        None,
        false,
    );

    let result = FocusManager::try_focus_async(&element2, FocusState::Keyboard)
        .get_results()
        .expect("TryFocusAsync completes synchronously");
    root.pump();

    assert_eq!(result.succeeded, !should_cancel);
    if should_cancel {
        assert!(is_focused(&root, &element1));
    } else {
        assert!(is_focused(&root, &element2));
    }
    assert_eq!(order(), expected_order);
    result.succeeded
}

const ASYNC_SUCCESS_ORDER: &str = "[element1LosingFocus:1][FocusManagerLosingFocus][element2GettingFocus][FocusManagerGettingFocus][element1LostFocus][FocusManagerLostFocus][element2GotFocus][FocusManagerGotFocus]";
const ASYNC_CANCEL_ORDER: &str =
    "[element1LosingFocus:1][FocusManagerLosingFocus][element2GettingFocus][FocusManagerGettingFocus:Canceled]";

/// FocusTests.VerifyTryFocusAsync.
#[test]
fn verify_try_focus_async() {
    assert!(focus_async_validation(AsyncTarget::Control, false, ASYNC_SUCCESS_ORDER));
}

/// FocusTests.VerifyTryFocusAsyncForStackPanel.
#[test]
fn verify_try_focus_async_for_stack_panel() {
    assert!(focus_async_validation(AsyncTarget::StackPanel, false, ASYNC_SUCCESS_ORDER));
}

/// FocusTests.VerifyTryFocusAsyncForTextBlock.
#[test]
fn verify_try_focus_async_for_text_block() {
    assert!(focus_async_validation(AsyncTarget::TextBlock, false, ASYNC_SUCCESS_ORDER));
}

/// FocusTests.VerifyTryFocusAsyncUnsuccessful.
#[test]
fn verify_try_focus_async_unsuccessful() {
    assert!(!focus_async_validation(AsyncTarget::Control, true, ASYNC_CANCEL_ORDER));
}

/// FocusTests.VerifyTryFocusAsyncUnsuccessfulForStackPanel.
#[test]
fn verify_try_focus_async_unsuccessful_for_stack_panel() {
    assert!(!focus_async_validation(AsyncTarget::StackPanel, true, ASYNC_CANCEL_ORDER));
}

/// FocusTests.VerifyTryFocusAsyncUnsuccessfulForTextBlock.
#[test]
fn verify_try_focus_async_unsuccessful_for_text_block() {
    assert!(!focus_async_validation(AsyncTarget::TextBlock, true, ASYNC_CANCEL_ORDER));
}

/// FocusTests.VerifyTryFocusAsyncFailsOnNonFocusableElements.
#[test]
fn verify_try_focus_async_fails_on_non_focusable_elements() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let button = ContentControl::create();
    let sp = StackPanel::create();
    let button2 = ContentControl::create();
    let button3 = ContentControl::create();
    let button4 = ContentControl::create();
    support::append_child(&sp, &button2);
    support::append_child(&sp, &button3);
    support::append_child(&panel, &button);
    support::append_child(&panel, &sp);
    support::append_child(&panel, &button4);
    root.set_content(&panel);
    assert!(UIElement::focus(&button2, FocusState::Keyboard));

    let result = FocusManager::try_focus_async(&panel, FocusState::Keyboard)
        .get_results()
        .expect("completed");
    assert!(!result.succeeded);
    assert!(is_focused(&root, &button2));
}

/// FocusTests.ElementMovesToCorrectElementWhenFocusedElementCollapsed.
#[test]
fn element_moves_to_correct_element_when_focused_element_collapsed() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let first = ContentControl::create();
    let nested = StackPanel::create();
    let collapsed_button = ContentControl::create();
    let not_collapsed_button = ContentControl::create();
    let last = ContentControl::create();
    support::append_child(&nested, &collapsed_button);
    support::append_child(&nested, &not_collapsed_button);
    support::append_child(&panel, &first);
    support::append_child(&panel, &nested);
    support::append_child(&panel, &last);
    root.set_content(&panel);
    assert!(UIElement::focus(&collapsed_button, FocusState::Keyboard));

    support::set_visibility(&collapsed_button, false);
    root.pump();

    assert!(is_focused(&root, &not_collapsed_button));
}

/// FocusTests.VerifyFocusBehaviorWithFocusDisabledUIElement.
#[test]
fn verify_focus_behavior_with_focus_disabled_uielement() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let outer_sp_button = ContentControl::create();
    let inner_sp = StackPanel::create();
    let inner_sp_button = ContentControl::create();
    support::append_child(&inner_sp, &inner_sp_button);
    support::append_child(&panel, &outer_sp_button);
    support::append_child(&panel, &inner_sp);
    root.set_content(&panel);

    assert!(UIElement::focus(&outer_sp_button, FocusState::Programmatic));
    // Default IsTabStop is false for UIElements: focusing the inner StackPanel focuses its
    // first focusable child.
    assert!(UIElement::focus(&inner_sp, FocusState::Programmatic));
    assert!(is_focused(&root, &inner_sp_button));

    inner_sp
        .set_value(
            uno_meta::metadata_api::PropertyIndex(PROP_UIELEMENT_ISTABSTOP),
            Value::Bool(true),
        )
        .expect("IsTabStop");
    assert!(UIElement::focus(&inner_sp, FocusState::Programmatic));
    assert!(is_focused(&root, &inner_sp));
}
