//! Routed-event engine tests (TREE-03): bubbling, `OriginalSource`, `Handled`,
//! `handledEventsToo`, registration order, direct events and re-entrant handler changes.
//!
//! Written from WinUI `eventmgr.cpp` `RaiseRoutedEventBubbling` (:1309-1395) first; the Uno
//! `Given_TappedRoutedEvent` tests that only exercise a synthetic raise are ported below with
//! `Canvas` standing in for `Border` (not a Phase 2 type).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    Canvas, EventIndex, HandlerToken, Panel, RoutedEventArgs, UIElement, UIElementCollection,
    raise_direct_event, raise_routed_event,
};
use uno_meta::tables::{EVENT_FRAMEWORKELEMENT_LOADED, EVENT_UIELEMENT_TAPPED};
use uno_props::{DependencyObject, Value};

const TAPPED: EventIndex = EventIndex(EVENT_UIELEMENT_TAPPED);
const LOADED: EventIndex = EventIndex(EVENT_FRAMEWORKELEMENT_LOADED);

/// One handler call: (label from ctx, sender address, original source address).
type Call = (usize, usize, usize);

thread_local! {
    static LOG: RefCell<Vec<Call>> = const { RefCell::new(Vec::new()) };
    static TO_REMOVE: Cell<Option<HandlerToken>> = const { Cell::new(None) };
    static TO_ADD_ON: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

fn addr(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn label(n: usize) -> *mut c_void {
    n as *mut c_void
}

fn record(ctx: *mut c_void, sender: &DependencyObject, args: &RoutedEventArgs) {
    let source = args.original_source().map(|s| addr(s)).unwrap_or(0);
    LOG.with(|log| log.borrow_mut().push((ctx as usize, addr(sender), source)));
}

fn take_log() -> Vec<Call> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

extern "C" fn log_handler(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record(ctx, sender, args);
}

extern "C" fn log_and_handle(
    ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    record(ctx, sender, args);
    args.set_handled(true);
}

extern "C" fn remove_marked(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record(ctx, sender, args);
    if let Some(token) = TO_REMOVE.with(Cell::take) {
        assert!(UIElement::remove_handler(sender, token));
    }
}

extern "C" fn add_new_handler(
    ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    record(ctx, sender, args);
    if let Some(element) = TO_ADD_ON.with(|cell| cell.borrow_mut().take()) {
        UIElement::add_handler(&element, TAPPED, log_handler, label(99), None, false);
    }
}

fn add_child(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append child");
}

/// root > mid > leaf, all Canvas.
fn chain() -> (Strong<DependencyObject>, Strong<DependencyObject>, Strong<DependencyObject>) {
    let root = Canvas::create();
    let mid = Canvas::create();
    let leaf = Canvas::create();
    add_child(&root, &mid);
    add_child(&mid, &leaf);
    (root, mid, leaf)
}

// ---- Task 1 tracer ----

#[test]
fn routed_event_bubbles_leaf_to_root_with_original_source_handled_and_handled_events_too() {
    let (root, mid, leaf) = chain();
    UIElement::add_handler(&leaf, TAPPED, log_handler, label(1), None, false);
    UIElement::add_handler(&mid, TAPPED, log_and_handle, label(2), None, false);
    UIElement::add_handler(&root, TAPPED, log_handler, label(3), None, false);
    UIElement::add_handler(&root, TAPPED, log_handler, label(4), None, true);

    let mut args = RoutedEventArgs::new();
    let handled = raise_routed_event(&leaf, TAPPED, &mut args);

    assert!(handled);
    assert_eq!(
        take_log(),
        vec![
            (1, addr(&leaf), addr(&leaf)),
            (2, addr(&mid), addr(&leaf)),
            (4, addr(&root), addr(&leaf)),
        ],
        "root's ordinary handler (3) must not run after mid set Handled"
    );
    assert!(args.original_source().is_some_and(|s| s.ptr_eq(&leaf)));
}

#[test]
fn handlers_on_one_element_run_in_registration_order() {
    let (_root, _mid, leaf) = chain();
    for n in [5, 3, 8] {
        UIElement::add_handler(&leaf, TAPPED, log_handler, label(n), None, false);
    }
    raise_routed_event(&leaf, TAPPED, &mut RoutedEventArgs::new());
    let labels: Vec<usize> = take_log().into_iter().map(|c| c.0).collect();
    assert_eq!(labels, vec![5, 3, 8]);
}

#[test]
fn handled_stops_later_ordinary_handlers_on_the_same_element() {
    let (_root, _mid, leaf) = chain();
    UIElement::add_handler(&leaf, TAPPED, log_and_handle, label(1), None, false);
    UIElement::add_handler(&leaf, TAPPED, log_handler, label(2), None, false);
    UIElement::add_handler(&leaf, TAPPED, log_handler, label(3), None, true);
    raise_routed_event(&leaf, TAPPED, &mut RoutedEventArgs::new());
    let labels: Vec<usize> = take_log().into_iter().map(|c| c.0).collect();
    assert_eq!(labels, vec![1, 3]);
}

#[test]
fn direct_event_invokes_only_the_elements_own_handlers() {
    let (root, mid, leaf) = chain();
    UIElement::add_handler(&leaf, LOADED, log_handler, label(1), None, false);
    UIElement::add_handler(&mid, LOADED, log_handler, label(2), None, false);
    UIElement::add_handler(&root, LOADED, log_handler, label(3), None, true);
    raise_direct_event(&leaf, LOADED, &mut RoutedEventArgs::new());
    assert_eq!(take_log(), vec![(1, addr(&leaf), 0)]);
}

#[test]
fn handler_removed_during_raise_is_not_called_later_in_that_raise() {
    let (_root, _mid, leaf) = chain();
    UIElement::add_handler(&leaf, TAPPED, remove_marked, label(1), None, false);
    let doomed = UIElement::add_handler(&leaf, TAPPED, log_handler, label(2), None, false);
    TO_REMOVE.with(|c| c.set(Some(doomed)));
    raise_routed_event(&leaf, TAPPED, &mut RoutedEventArgs::new());
    let labels: Vec<usize> = take_log().into_iter().map(|c| c.0).collect();
    assert_eq!(labels, vec![1]);
}

#[test]
fn handler_added_during_raise_runs_from_the_next_element_visit() {
    let (root, _mid, leaf) = chain();
    UIElement::add_handler(&leaf, TAPPED, add_new_handler, label(1), None, false);
    // Adding on the leaf itself during its own visit: the snapshot excludes it this raise.
    TO_ADD_ON.with(|cell| *cell.borrow_mut() = Some(leaf.clone()));
    raise_routed_event(&leaf, TAPPED, &mut RoutedEventArgs::new());
    assert_eq!(take_log().len(), 1);

    // Adding on the root during the leaf's visit: the root is visited later, so it runs.
    TO_ADD_ON.with(|cell| *cell.borrow_mut() = Some(root.clone()));
    raise_routed_event(&leaf, TAPPED, &mut RoutedEventArgs::new());
    let labels: Vec<usize> = take_log().into_iter().map(|c| c.0).collect();
    assert_eq!(labels, vec![1, 99, 99]);
}

// ---- Ported: uno@2644c82a6f src/Uno.UI.UnitTests/RoutedEventTests/Given_TappedRoutedEvent.cs ----

#[test]
fn when_subscribing_on_control_directly() {
    let root = Canvas::create();
    UIElement::add_handler(&root, TAPPED, log_handler, label(1), None, false);
    let mut evt1 = RoutedEventArgs::new();
    assert!(!raise_routed_event(&root, TAPPED, &mut evt1));
    assert_eq!(take_log(), vec![(1, addr(&root), addr(&root))]);
}

#[test]
fn when_using_managed_with_no_handlers() {
    let root = Canvas::create();
    let mut evt1 = RoutedEventArgs::new();
    assert!(!raise_routed_event(&root, TAPPED, &mut evt1));
    assert!(take_log().is_empty());
}

#[test]
fn when_subscribing_using_add_handler() {
    let root = Canvas::create();
    UIElement::add_handler(&root, TAPPED, log_handler, label(1), None, false);
    assert!(!raise_routed_event(&root, TAPPED, &mut RoutedEventArgs::new()));
    assert_eq!(take_log(), vec![(1, addr(&root), addr(&root))]);
}

#[test]
fn when_subscribing_using_add_handler_and_unregister() {
    let root = Canvas::create();
    let token = UIElement::add_handler(&root, TAPPED, log_handler, label(1), None, false);
    assert!(!raise_routed_event(&root, TAPPED, &mut RoutedEventArgs::new()));
    assert_eq!(take_log().len(), 1);

    assert!(UIElement::remove_handler(&root, token));
    assert!(!raise_routed_event(&root, TAPPED, &mut RoutedEventArgs::new()));
    assert!(take_log().is_empty());
}

#[test]
fn when_subscribing_using_add_handler_twice_and_unregister() {
    let root = Canvas::create();
    let first = UIElement::add_handler(&root, TAPPED, log_handler, label(1), None, false);
    UIElement::add_handler(&root, TAPPED, log_handler, label(1), None, false);
    assert!(UIElement::remove_handler(&root, first));
    assert!(!raise_routed_event(&root, TAPPED, &mut RoutedEventArgs::new()));
    assert_eq!(take_log().len(), 1);
}

#[test]
fn when_subscribing_using_add_handler_and_bubbling_in_managed_code() {
    let (root, child1, child2) = chain();
    UIElement::add_handler(&root, TAPPED, log_and_handle, label(1), None, false);
    UIElement::add_handler(&child1, TAPPED, log_and_handle, label(1), None, false);
    assert!(raise_routed_event(&child2, TAPPED, &mut RoutedEventArgs::new()));
    assert_eq!(take_log(), vec![(1, addr(&child1), addr(&child2))]);
}

#[test]
fn when_subscribing_using_add_handler_with_handles_too_and_bubbling_in_managed_code() {
    let (root, child1, child2) = chain();
    UIElement::add_handler(&root, TAPPED, log_and_handle, label(1), None, true);
    UIElement::add_handler(&child1, TAPPED, log_and_handle, label(1), None, false);
    assert!(raise_routed_event(&child2, TAPPED, &mut RoutedEventArgs::new()));
    let senders: Vec<usize> = take_log().into_iter().map(|c| c.1).collect();
    assert_eq!(senders, vec![addr(&child1), addr(&root)]);
}
