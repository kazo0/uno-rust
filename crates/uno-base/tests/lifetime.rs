//! Lifetime tests for the ADR 0003 object storage (`uno-base`).

use std::cell::{Cell, RefCell, UnsafeCell};
use std::ffi::c_void;
use std::ptr::NonNull;

use uno_base::{
    live_objects, set_tracker_hook, ForeignRef, ForeignSlot, ObjFlags, Owner, Strong, Weak,
};

thread_local! {
    static HOOK_CALLS: RefCell<Vec<(*mut c_void, i32)>> = const { RefCell::new(Vec::new()) };
    static RELEASED: RefCell<Vec<*mut c_void>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_hook(ud: *mut c_void, rooted: i32) {
    HOOK_CALLS.with_borrow_mut(|v| v.push((ud, rooted)));
}

extern "C" fn record_release(ud: *mut c_void) {
    RELEASED.with_borrow_mut(|v| v.push(ud));
}

extern "C" fn reentrant_release(ud: *mut c_void) {
    RELEASED.with_borrow_mut(|v| v.push(ud));
    let node = Node::new();
    let clone = node.clone();
    drop(node);
    drop(clone);
}

extern "C" fn noop_release(_ud: *mut c_void) {}

fn dangling_ud() -> *mut c_void {
    NonNull::<u8>::dangling().as_ptr().cast::<c_void>()
}

fn hook_calls() -> Vec<(*mut c_void, i32)> {
    HOOK_CALLS.with_borrow(Clone::clone)
}

/// Test node with an owned child list, a weak parent link and an optional weak handler context.
struct Node {
    children: UnsafeCell<Vec<Strong<Node>>>,
    parent: Cell<Option<Weak<Node>>>,
    handler_ctx: Cell<Option<Weak<Node>>>,
}

impl Node {
    fn new() -> Strong<Node> {
        Strong::new(Node {
            children: UnsafeCell::new(Vec::new()),
            parent: Cell::new(None),
            handler_ctx: Cell::new(None),
        })
    }
}

impl Owner for Node {
    fn drain_owned(&self, out: &mut Vec<Strong<Node>>) {
        // SAFETY: drain_owned runs only while this node is being freed on the single UI thread,
        // so no other reference into `children` is live.
        let children = unsafe { &mut *self.children.get() };
        out.append(children);
    }
}

/// Tiny safe API over the node's interior-mutable fields, used by the tests.
trait NodeExt {
    fn push_child(&self, child: Strong<Node>);
    fn parent_upgrade(&self) -> Option<Strong<Node>>;
    fn hold_self_weak(&self);
}

impl NodeExt for Strong<Node> {
    fn push_child(&self, child: Strong<Node>) {
        child.parent.set(Some(self.downgrade()));
        // SAFETY: single statement mutating the children list with no live reference into it.
        unsafe { (*self.children.get()).push(child) };
    }

    fn parent_upgrade(&self) -> Option<Strong<Node>> {
        let weak = self.parent.take()?;
        let upgraded = weak.upgrade();
        self.parent.set(Some(weak));
        upgraded
    }

    fn hold_self_weak(&self) {
        self.handler_ctx.set(Some(self.downgrade()));
    }
}

#[test]
fn parent_child_pair_frees_to_baseline() {
    let baseline = live_objects();
    let parent = Node::new();
    let parent_weak = parent.downgrade();
    let child = Node::new();
    let child_weak = child.downgrade();
    parent.push_child(child);
    assert_eq!(live_objects(), baseline + 2);

    drop(parent);
    assert_eq!(live_objects(), baseline);
    assert!(parent_weak.upgrade().is_none());
    assert!(child_weak.upgrade().is_none());
}

#[test]
fn weak_upgrade_tracks_strong_lifetime() {
    let baseline = live_objects();
    let node = Node::new();
    let weak = node.downgrade();
    let clone = node.clone();
    assert!(node.ptr_eq(&clone));
    assert!(weak.upgrade().is_some());

    drop(node);
    assert_eq!(live_objects(), baseline + 1);
    assert!(weak.upgrade().is_some());

    drop(clone);
    assert_eq!(live_objects(), baseline);
    assert!(weak.upgrade().is_none());
    drop(weak);
}

#[test]
fn parent_link_does_not_keep_parent_alive() {
    let baseline = live_objects();
    let parent = Node::new();
    let child = Node::new();
    parent.push_child(child.clone());
    assert!(child.parent_upgrade().is_some());

    drop(parent);
    assert_eq!(live_objects(), baseline + 1);
    assert!(child.parent_upgrade().is_none());

    drop(child);
    assert_eq!(live_objects(), baseline);
}

#[test]
fn wide_tree_drops_iteratively_to_baseline() {
    const WIDE: usize = if cfg!(miri) { 200 } else { 10_000 };
    let baseline = live_objects();
    let root = Node::new();
    for _ in 0..WIDE {
        root.push_child(Node::new());
    }
    assert_eq!(live_objects(), baseline + WIDE + 1);

    drop(root);
    assert_eq!(live_objects(), baseline);
}

#[test]
fn deep_chain_drops_on_small_stack() {
    const DEEP: usize = if cfg!(miri) { 200 } else { 10_000 };
    let handle = std::thread::Builder::new()
        .name("deep-drop".into())
        .stack_size(256 * 1024)
        .spawn(move || {
            let head = Node::new();
            let mut current = head.clone();
            for _ in 0..DEEP {
                let child = Node::new();
                current.push_child(child.clone());
                current = child;
            }
            assert_eq!(live_objects(), DEEP + 1);

            drop(current);
            drop(head);
            assert_eq!(live_objects(), 0);
        })
        .expect("spawn deep-drop thread");
    handle.join().expect("deep-drop thread panicked");
}

#[test]
fn self_weak_handler_context_does_not_leak() {
    let baseline = live_objects();
    let node = Node::new();
    node.hold_self_weak();
    assert_eq!(live_objects(), baseline + 1);

    drop(node);
    assert_eq!(live_objects(), baseline);
}

#[test]
fn tracker_hook_reports_root_flag_transitions() {
    set_tracker_hook(Some(record_hook));
    HOOK_CALLS.with_borrow_mut(Vec::clear);
    let baseline = live_objects();
    let ud = dangling_ud();

    let node = Node::new();
    node.header()
        .set_foreign_state(ForeignRef::new(ud, noop_release));
    node.header().set_flag(ObjFlags::PEGGED);
    assert_eq!(hook_calls(), vec![(ud, 1)]);
    node.header().set_flag(ObjFlags::EXTERNALLY_ROOTED);
    assert_eq!(hook_calls().len(), 1, "already rooted: no transition");
    node.header().clear_flag(ObjFlags::PEGGED);
    assert_eq!(hook_calls().len(), 1, "still rooted: no transition");
    node.header().clear_flag(ObjFlags::EXTERNALLY_ROOTED);
    assert_eq!(hook_calls(), vec![(ud, 1), (ud, 0)]);
    node.header().set_flag(ObjFlags::IN_LIVE_TREE);
    assert_eq!(hook_calls(), vec![(ud, 1), (ud, 0), (ud, 1)]);

    let plain = Node::new();
    let calls_before = hook_calls().len();
    plain.header().set_flag(ObjFlags::PEGGED);
    plain.header().clear_flag(ObjFlags::PEGGED);
    assert_eq!(hook_calls().len(), calls_before, "no foreign slot: no call");

    drop(node);
    drop(plain);
    set_tracker_hook(None);
    assert_eq!(live_objects(), baseline);
}

#[test]
fn foreign_release_runs_once_and_may_reenter() {
    let baseline = live_objects();
    RELEASED.with_borrow_mut(Vec::clear);
    let ud = dangling_ud();

    let node = Node::new();
    node.header()
        .set_foreign_state(ForeignRef::new(ud, record_release));
    let clone = node.clone();
    drop(node);
    assert!(
        RELEASED.with_borrow(Vec::is_empty),
        "clone still alive: not released yet"
    );
    drop(clone);
    assert_eq!(RELEASED.with_borrow(Clone::clone), vec![ud]);
    assert_eq!(live_objects(), baseline);

    let node = Node::new();
    node.header()
        .set_foreign_state(ForeignRef::new(ud, reentrant_release));
    RELEASED.with_borrow_mut(Vec::clear);
    drop(node);
    assert_eq!(RELEASED.with_borrow(Clone::clone), vec![ud]);
    assert_eq!(live_objects(), baseline);

    let node = Node::new();
    node.header()
        .set_foreign_state(ForeignRef::new(ud, record_release));
    RELEASED.with_borrow_mut(Vec::clear);
    let taken = node.header().take_foreign_state();
    assert!(taken.is_some());
    assert!(node.header().take_foreign_state().is_none());
    drop(taken);
    assert_eq!(RELEASED.with_borrow(Clone::clone), vec![ud]);
    drop(node);
    assert_eq!(RELEASED.with_borrow(Clone::clone), vec![ud]);
    assert_eq!(live_objects(), baseline);
}

#[test]
fn foreign_slot_replace_and_take_once() {
    let ud = dangling_ud();
    let slot = ForeignSlot::new();
    RELEASED.with_borrow_mut(Vec::clear);

    slot.set(ForeignRef::new(ud, record_release));
    assert!(RELEASED.with_borrow(Vec::is_empty));
    slot.set(ForeignRef::new(ud, record_release));
    assert_eq!(RELEASED.with_borrow(Clone::clone), vec![ud]);

    slot.clear();
    assert_eq!(RELEASED.with_borrow(Clone::clone), vec![ud, ud]);
    slot.clear();
    assert_eq!(RELEASED.with_borrow(Clone::clone), vec![ud, ud]);
    slot.set(ForeignRef::new(ud, record_release));
    drop(slot);
    assert_eq!(RELEASED.with_borrow(Clone::clone), vec![ud, ud, ud]);
}
