//! Lifetime tests for the ADR 0003 object storage (`uno-base`).

use std::cell::{Cell, UnsafeCell};

use uno_base::{live_objects, Owner, Strong, Weak};

/// Test node with an owned child list and a weak parent link (no strong cycles).
struct Node {
    children: UnsafeCell<Vec<Strong<Node>>>,
    parent: Cell<Option<Weak<Node>>>,
}

impl Node {
    fn new() -> Strong<Node> {
        Strong::new(Node {
            children: UnsafeCell::new(Vec::new()),
            parent: Cell::new(None),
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
