//! Live-tree ordering tests (TREE-01): Enter/Leave, Loaded and Unloaded in WinUI's order,
//! raised through the dispatcher pump.
//!
//! Expectations come from the pinned WinUI C++, not from Uno:
//! - `CDependencyObject::EnterImpl` marks the element live before its children
//!   (depends.cpp:950); `CUIElement::EnterImpl` adds the element's requests after its children
//!   (uielement.cpp:1355-1418), so the Loaded list fills children-first.
//! - `CEventManager::AddRequest` appends to the Loaded list in request order (eventmgr.cpp:440-452);
//!   `RaiseLoadedEvent` walks it on the next tick (:774-830).
//! - The tick raises Loaded only after `UpdateLayout` (xcpcore.cpp:6121, 6166-6177), so the
//!   pumps that expect Loaded follow a layout pass (`layout_and_pump`).
//! - `CFrameworkElement::LeaveImpl` raises Unloaded asynchronously before leaving the children
//!   (framework.cpp:2433-2443).

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{
    Canvas, ContentControl, ContentRoot, FrameworkElement, LiveTreeError, Panel,
    RoutedEventArgs, UIElement, UIElementCollection, is_live, set_live_tree_observer, update_layout,
};
use uno_host::HostCallbacks;
use uno_props::{DependencyObject, Value};

extern "C" fn noop(_: *mut c_void) {}

fn queue() -> DispatcherQueue {
    DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    })
}

fn pump(queue: &DispatcherQueue) {
    queue.pump(0).expect("pump on the UI thread");
}

fn layout_and_pump(root: &ContentRoot, queue: &DispatcherQueue) {
    update_layout(root).expect("layout");
    pump(queue);
}

/// (what, element address): 'E' enter, 'X' leave, 'L' Loaded, 'U' Unloaded.
type Entry = (char, usize);

thread_local! {
    static LOG: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
    static ADD_ON_LOADED: RefCell<Option<(Strong<DependencyObject>, Strong<DependencyObject>)>> =
        const { RefCell::new(None) };
}

fn addr(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn push(what: char, object: &DependencyObject) {
    LOG.with(|log| log.borrow_mut().push((what, addr(object))));
}

fn take_log() -> Vec<Entry> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn observe(element: &DependencyObject, entering: bool) {
    push(if entering { 'E' } else { 'X' }, element);
}

extern "C" fn on_loaded(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    push('L', sender);
}

extern "C" fn on_unloaded(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    push('U', sender);
}

/// Loaded handler that appends a prepared child (with its own Loaded handler) to a panel.
extern "C" fn on_loaded_add_child(
    _: *mut c_void,
    sender: &DependencyObject,
    _: &mut RoutedEventArgs,
) {
    push('L', sender);
    if let Some((panel, child)) = ADD_ON_LOADED.with(|cell| cell.borrow_mut().take()) {
        add_child(&panel, &child);
    }
}

fn add_child(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append child");
}

fn remove_child(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    assert!(UIElementCollection::remove(&children, &Value::Object(child.clone())));
}

fn loaded(element: &Strong<DependencyObject>) {
    UIElement::add_handler(element, FrameworkElement::LOADED, on_loaded, std::ptr::null_mut(), None, false);
}

fn unloaded(element: &Strong<DependencyObject>) {
    UIElement::add_handler(element, FrameworkElement::UNLOADED, on_unloaded, std::ptr::null_mut(), None, false);
}

/// root > (a > a1), b
struct Tree {
    root: Strong<DependencyObject>,
    a: Strong<DependencyObject>,
    a1: Strong<DependencyObject>,
    b: Strong<DependencyObject>,
}

fn tree() -> Tree {
    let t = Tree { root: Canvas::create(), a: Canvas::create(), a1: Canvas::create(), b: Canvas::create() };
    add_child(&t.a, &t.a1);
    add_child(&t.root, &t.a);
    add_child(&t.root, &t.b);
    t
}

#[test]
fn enter_is_synchronous_pre_order_and_loaded_waits_for_the_pump() {
    let queue = queue();
    let t = tree();
    for e in [&t.root, &t.a, &t.a1, &t.b] {
        loaded(e);
    }
    let content_root = ContentRoot::new();
    set_live_tree_observer(Some(observe));
    content_root.set_root_visual(Some(t.root.clone())).unwrap();
    set_live_tree_observer(None);

    assert_eq!(
        take_log(),
        vec![('E', addr(&t.root)), ('E', addr(&t.a)), ('E', addr(&t.a1)), ('E', addr(&t.b))],
        "Enter runs synchronously in pre-order and raises no Loaded"
    );
    for e in [&t.root, &t.a, &t.a1, &t.b] {
        assert!(is_live(e));
    }

    layout_and_pump(&content_root, &queue);
    // Requests are added after each element's children: the Loaded list is post-order.
    assert_eq!(
        take_log(),
        vec![('L', addr(&t.a1)), ('L', addr(&t.a)), ('L', addr(&t.b)), ('L', addr(&t.root))]
    );
    pump(&queue);
    assert!(take_log().is_empty(), "Loaded fires once per element");
}

#[test]
fn loaded_handlers_added_while_live_fire_in_registration_order_on_the_next_request() {
    let queue = queue();
    let t = tree();
    let content_root = ContentRoot::new();
    content_root.set_root_visual(Some(t.root.clone())).unwrap();
    layout_and_pump(&content_root, &queue);

    // Registered leaf first, then root: AddRequest appends in that order.
    loaded(&t.a1);
    loaded(&t.root);
    pump(&queue);
    assert!(
        take_log().is_empty(),
        "adding a Loaded handler to a live element does not by itself request the raise"
    );

    // Adding a live child requests the raise (UIElementCollection.cpp:92).
    let c = Canvas::create();
    add_child(&t.b, &c);
    layout_and_pump(&content_root, &queue);
    assert_eq!(take_log(), vec![('L', addr(&t.a1)), ('L', addr(&t.root))]);
}

#[test]
fn leave_is_synchronous_and_unloaded_is_raised_parent_first_on_the_next_pump() {
    let queue = queue();
    let t = tree();
    for e in [&t.a, &t.a1] {
        unloaded(e);
    }
    let content_root = ContentRoot::new();
    content_root.set_root_visual(Some(t.root.clone())).unwrap();
    pump(&queue);
    take_log();

    set_live_tree_observer(Some(observe));
    remove_child(&t.root, &t.a);
    set_live_tree_observer(None);
    assert_eq!(take_log(), vec![('X', addr(&t.a)), ('X', addr(&t.a1))]);
    assert!(!is_live(&t.a) && !is_live(&t.a1));
    assert!(is_live(&t.root) && is_live(&t.b));

    pump(&queue);
    assert_eq!(take_log(), vec![('U', addr(&t.a)), ('U', addr(&t.a1))]);
}

#[test]
fn element_added_and_removed_before_the_pump_gets_unloaded_but_not_loaded() {
    let queue = queue();
    let root = Canvas::create();
    let content_root = ContentRoot::new();
    content_root.set_root_visual(Some(root.clone())).unwrap();
    pump(&queue);

    let child = Canvas::create();
    loaded(&child);
    unloaded(&child);
    add_child(&root, &child);
    remove_child(&root, &child);
    pump(&queue);
    // Leave removed the Loaded request (RemoveFromLoadedEventList); Unloaded was raised
    // asynchronously from LeaveImpl with the requests registered at that moment.
    assert_eq!(take_log(), vec![('U', addr(&child))]);
}

#[test]
fn child_added_by_a_loaded_handler_is_loaded_in_the_same_pump() {
    let queue = queue();
    let root = Canvas::create();
    UIElement::add_handler(&root, FrameworkElement::LOADED, on_loaded_add_child, std::ptr::null_mut(), None, false);
    let child = Canvas::create();
    loaded(&child);
    ADD_ON_LOADED.with(|cell| *cell.borrow_mut() = Some((root.clone(), child.clone())));

    let content_root = ContentRoot::new();
    content_root.set_root_visual(Some(root.clone())).unwrap();
    layout_and_pump(&content_root, &queue);
    // RaiseLoadedEvent re-reads the list length, so the appended child is raised in this pass.
    assert_eq!(take_log(), vec![('L', addr(&root)), ('L', addr(&child))]);
    pump(&queue);
    assert!(take_log().is_empty());
}

#[test]
fn in_live_tree_is_set_after_enter_and_cleared_after_leave_for_every_element() {
    let queue = queue();
    let t = tree();
    let all = [&t.root, &t.a, &t.a1, &t.b];
    for e in all {
        assert!(!is_live(e));
    }
    let content_root = ContentRoot::new();
    content_root.set_root_visual(Some(t.root.clone())).unwrap();
    for e in all {
        assert!(is_live(e));
    }
    content_root.set_root_visual(None).unwrap();
    for e in all {
        assert!(!is_live(e));
    }
    pump(&queue);
}

#[test]
fn set_root_visual_rejects_root_of_another_content_root() {
    let queue = queue();
    let root = Canvas::create();
    let a = ContentRoot::new();
    let b = ContentRoot::new();
    set_live_tree_observer(Some(observe));
    a.set_root_visual(Some(root.clone())).unwrap();
    take_log();

    assert_eq!(
        b.set_root_visual(Some(root.clone())),
        Err(LiveTreeError::AlreadyLive)
    );
    assert!(take_log().is_empty(), "a rejected root changes nothing");
    assert!(
        a.root_visual().is_some_and(|current| current.ptr_eq(&root)),
        "A still owns the root"
    );

    a.set_root_visual(None).unwrap();
    b.set_root_visual(Some(root.clone())).unwrap();
    assert_eq!(take_log(), vec![('X', addr(&root)), ('E', addr(&root))]);
    set_live_tree_observer(None);
    pump(&queue);
}

#[test]
fn setting_the_same_root_visual_again_is_a_no_op() {
    let queue = queue();
    let t = tree();
    let content_root = ContentRoot::new();
    loaded(&t.root);
    unloaded(&t.root);
    set_live_tree_observer(Some(observe));
    content_root.set_root_visual(Some(t.root.clone())).unwrap();
    layout_and_pump(&content_root, &queue);
    take_log();

    assert_eq!(content_root.set_root_visual(Some(t.root.clone())), Ok(()));
    assert!(take_log().is_empty(), "re-setting the current root changes nothing");
    pump(&queue);
    assert!(
        take_log().is_empty(),
        "re-setting the current root raises no Unloaded or Loaded"
    );
    set_live_tree_observer(None);
}

#[test]
fn dropping_a_content_root_leaves_its_root_visual() {
    let queue = queue();
    let t = tree();
    let a = ContentRoot::new();
    set_live_tree_observer(Some(observe));
    a.set_root_visual(Some(t.root.clone())).unwrap();
    pump(&queue);
    take_log();

    drop(a);
    assert_eq!(
        take_log(),
        vec![
            ('X', addr(&t.root)),
            ('X', addr(&t.a)),
            ('X', addr(&t.a1)),
            ('X', addr(&t.b)),
        ],
        "dropping the content root leaves its root visual's live tree"
    );
    for e in [&t.root, &t.a, &t.a1, &t.b] {
        assert!(!is_live(e));
    }

    let b = ContentRoot::new();
    b.set_root_visual(Some(t.root.clone())).unwrap();
    assert_eq!(
        take_log(),
        vec![
            ('E', addr(&t.root)),
            ('E', addr(&t.a)),
            ('E', addr(&t.a1)),
            ('E', addr(&t.b)),
        ],
        "a dropped root's element can become another content root's root"
    );
    set_live_tree_observer(None);
    drop(b);
}

#[test]
fn attaching_without_a_dispatcher_queue_returns_an_error() {
    std::thread::spawn(|| {
        let root = Canvas::create();
        let content_root = ContentRoot::new();
        assert_eq!(
            content_root.set_root_visual(Some(root.clone())),
            Err(LiveTreeError::NoDispatcherQueue)
        );
        assert!(!is_live(&root));
        assert!(content_root.root_visual().is_none());
    })
    .join()
    .expect("no panic");
}

#[test]
fn live_child_change_without_a_dispatcher_queue_returns_an_error() {
    let root = Canvas::create();
    let content_root = ContentRoot::new();
    {
        let _queue = queue();
        content_root.set_root_visual(Some(root.clone())).unwrap();
    }
    // The queue is gone; the tree is still live.
    let children = Panel::children(&root).unwrap();
    assert_eq!(
        UIElementCollection::append(&children, Value::Object(Canvas::create())),
        Err(uno_element::CollectionError::NoDispatcherQueue)
    );
    assert_eq!(UIElementCollection::size(&children), 0);
}

#[test]
fn live_clear_without_a_dispatcher_queue_returns_an_error() {
    let root = Canvas::create();
    let child = Canvas::create();
    let content_root = ContentRoot::new();
    {
        let _queue = queue();
        content_root.set_root_visual(Some(root.clone())).unwrap();
        let children = Panel::children(&root).unwrap();
        UIElementCollection::append(&children, Value::Object(child.clone())).unwrap();
    }
    // The queue is gone; the tree is still live.
    let children = Panel::children(&root).unwrap();
    assert_eq!(
        UIElementCollection::clear(&children),
        Err(uno_element::CollectionError::NoDispatcherQueue)
    );
    assert_eq!(UIElementCollection::size(&children), 1);
    assert!(child.parent().expect("child keeps parent").ptr_eq(&root));
}

#[test]
fn content_of_a_live_content_control_enters_and_leaves() {
    let queue = queue();
    let host = ContentControl::create();
    let content = Canvas::create();
    loaded(&content);
    unloaded(&content);
    let content_root = ContentRoot::new();
    content_root.set_root_visual(Some(host.clone())).unwrap();
    layout_and_pump(&content_root, &queue);

    ContentControl::set_content(&host, Value::Object(content.clone())).unwrap();
    assert!(is_live(&content));
    layout_and_pump(&content_root, &queue);
    assert_eq!(take_log(), vec![('L', addr(&content))]);

    ContentControl::set_content(&host, Value::Null).unwrap();
    assert!(!is_live(&content));
    pump(&queue);
    assert_eq!(take_log(), vec![('U', addr(&content))]);
}

#[test]
fn moving_a_child_between_live_parents_raises_unloaded_then_loaded() {
    let queue = queue();
    let t = tree();
    let content_root = ContentRoot::new();
    content_root.set_root_visual(Some(t.root.clone())).unwrap();
    layout_and_pump(&content_root, &queue);
    loaded(&t.a1);
    unloaded(&t.a1);

    remove_child(&t.a, &t.a1);
    add_child(&t.b, &t.a1);
    layout_and_pump(&content_root, &queue);
    assert_eq!(take_log(), vec![('U', addr(&t.a1)), ('L', addr(&t.a1))]);
}
