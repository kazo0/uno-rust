//! Design (b): intrusive refcounted nodes with interior mutability.
//!
//! Each node is a heap allocation with an intrusive `strong` count. Property
//! values are per-field `Cell<f64>`; the children list is an `UnsafeCell<Vec>`
//! mutated only inside a single statement, when no reference into it is live.
//! The rule "no `&mut` across a callout" is enforced by structure: every
//! `raw_*` method touches the node through a shared `&RcNode` and returns
//! before the shared `Store::set` / `add_child` / `run_layout` dispatch calls
//! a callback. Only the store's own registry is `&mut` during a callout.
//!
//! Handles are the allocation address as `u64` (no generation). A removed
//! handle is dangling, so this design needs a side table before it can back
//! C ABI handles (SPIKE-08); the arena design gets that for free.

use std::cell::{Cell, UnsafeCell};
use std::ffi::c_void;

use crate::script::{ChangedFn, Handle, LoadedFn, MeasureFn, PROP_COUNT, Store};

struct RcNode {
    props: [Cell<f64>; PROP_COUNT],
    children: UnsafeCell<Vec<Handle>>,
    parent: Cell<Option<Handle>>,
    loaded: Cell<Option<LoadedFn>>,
    measure: Cell<Option<MeasureFn>>,
    dirty: Cell<bool>,
    strong: Cell<u32>,
}

impl RcNode {
    fn new() -> Self {
        Self {
            props: std::array::from_fn(|_| Cell::new(0.0)),
            children: UnsafeCell::new(Vec::new()),
            parent: Cell::new(None),
            loaded: Cell::new(None),
            measure: Cell::new(None),
            dirty: Cell::new(false),
            strong: Cell::new(1),
        }
    }
}

pub struct RcStore {
    /// One owning strong reference per live node.
    nodes: Vec<*mut RcNode>,
    changed: [Option<ChangedFn>; PROP_COUNT],
    log: Vec<String>,
}

impl Default for RcStore {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            changed: [None; PROP_COUNT],
            log: Vec::new(),
        }
    }
}

impl Drop for RcStore {
    fn drop(&mut self) {
        for &p in &self.nodes {
            // Safety: every pointer in `nodes` came from `Box::into_raw` and is
            // removed from the list when released.
            unsafe { drop(Box::from_raw(p)) };
        }
    }
}

/// Recover the node from a handle. The allocation's provenance was exposed
/// when the handle was minted, so this is the sanctioned int-to-pointer path.
fn node(h: Handle) -> &'static RcNode {
    // Safety: `h` came from `create`; callers only pass live handles (a stale
    // handle is dangling by design — see the module note).
    unsafe { &*std::ptr::with_exposed_provenance::<RcNode>(h as usize) }
}

impl Store for RcStore {
    fn raw_create(&mut self) -> Handle {
        let p = Box::into_raw(Box::new(RcNode::new()));
        self.nodes.push(p);
        p.expose_provenance() as u64
    }

    fn raw_set(&mut self, h: Handle, prop: u32, v: f64) -> bool {
        let idx = prop as usize;
        if idx >= PROP_COUNT {
            return false;
        }
        let slot = &node(h).props[idx];
        if slot.get() == v {
            false
        } else {
            slot.set(v);
            true
        }
    }

    fn raw_get(&self, h: Handle, prop: u32) -> f64 {
        let idx = prop as usize;
        if idx >= PROP_COUNT {
            return 0.0;
        }
        node(h).props[idx].get()
    }

    fn raw_add_child(&mut self, parent: Handle, child: Handle) {
        let p = node(parent);
        let c = node(child);
        // Safety: the `&mut Vec` exists only for this statement, so no
        // reference into the children list is live across a callout.
        unsafe { &mut *p.children.get() }.push(child);
        c.parent.set(Some(parent));
    }

    fn raw_parent(&self, h: Handle) -> Option<Handle> {
        node(h).parent.get()
    }

    fn raw_register_changed(&mut self, prop: u32, cb: ChangedFn) {
        if let Some(slot) = self.changed.get_mut(prop as usize) {
            *slot = Some(cb);
        }
    }

    fn raw_changed(&self, prop: u32) -> Option<ChangedFn> {
        self.changed.get(prop as usize).copied().flatten()
    }

    fn raw_set_measure(&mut self, h: Handle, f: MeasureFn) {
        node(h).measure.set(Some(f));
    }

    fn raw_measure(&self, h: Handle) -> Option<MeasureFn> {
        node(h).measure.get()
    }

    fn raw_set_loaded(&mut self, h: Handle, f: LoadedFn) {
        node(h).loaded.set(Some(f));
    }

    fn raw_loaded(&self, h: Handle) -> Option<LoadedFn> {
        node(h).loaded.get()
    }

    fn raw_invalidate(&mut self, h: Handle) {
        node(h).dirty.set(true);
    }

    fn raw_take_dirty(&mut self, h: Handle) -> bool {
        let n = node(h);
        let dirty = n.dirty.get();
        n.dirty.set(false);
        dirty
    }

    fn destroy(&mut self, h: Handle) -> bool {
        let Some(i) = self
            .nodes
            .iter()
            .position(|&p| p.expose_provenance() as u64 == h)
        else {
            return false;
        };
        let p = self.nodes.swap_remove(i);
        // Safety: `p` is live and owned by this store.
        unsafe {
            let n = &*p;
            n.strong.set(n.strong.get().saturating_sub(1));
            if n.strong.get() == 0 {
                drop(Box::from_raw(p));
            }
        }
        true
    }

    fn log_mut(&mut self) -> &mut Vec<String> {
        &mut self.log
    }

    fn log(&self) -> Vec<String> {
        self.log.clone()
    }

    fn ctx(&mut self) -> *mut c_void {
        self as *mut RcStore as *mut c_void
    }
}
