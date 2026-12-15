//! Design (a): arena plus generational handles.
//!
//! Nodes live in a `slotmap`; a handle is `KeyData::as_ffi()`, so it carries a
//! generation and a removed object's handle never resolves to a later tenant.
//! The borrow rule is structural: every `raw_*` method takes the node borrow,
//! mutates, and returns. `Store::set` / `add_child` / `run_layout` dispatch
//! callbacks only after those borrows have ended.

use std::ffi::c_void;

use slotmap::{DefaultKey, Key, KeyData, SlotMap};

use crate::script::{ChangedFn, Handle, LoadedFn, MeasureFn, PROP_COUNT, Store};

#[derive(Default)]
struct Node {
    props: [f64; PROP_COUNT],
    children: Vec<Handle>,
    parent: Option<Handle>,
    loaded: Option<LoadedFn>,
    measure: Option<MeasureFn>,
    dirty: bool,
}

#[derive(Default)]
pub struct ArenaStore {
    nodes: SlotMap<DefaultKey, Node>,
    changed: [Option<ChangedFn>; PROP_COUNT],
    log: Vec<String>,
}

impl ArenaStore {
    fn key(h: Handle) -> DefaultKey {
        KeyData::from_ffi(h).into()
    }
}

impl Store for ArenaStore {
    fn raw_create(&mut self) -> Handle {
        self.nodes.insert(Node::default()).data().as_ffi()
    }

    fn raw_set(&mut self, h: Handle, prop: u32, v: f64) -> bool {
        let idx = prop as usize;
        if idx >= PROP_COUNT {
            return false;
        }
        let Some(node) = self.nodes.get_mut(Self::key(h)) else {
            return false;
        };
        let slot = &mut node.props[idx];
        if *slot == v {
            false
        } else {
            *slot = v;
            true
        }
    }

    fn raw_get(&self, h: Handle, prop: u32) -> f64 {
        let idx = prop as usize;
        if idx >= PROP_COUNT {
            return 0.0;
        }
        self.nodes
            .get(Self::key(h))
            .map_or(0.0, |node| node.props[idx])
    }

    fn raw_add_child(&mut self, parent: Handle, child: Handle) {
        if let Some(p) = self.nodes.get_mut(Self::key(parent)) {
            p.children.push(child);
        }
        if let Some(c) = self.nodes.get_mut(Self::key(child)) {
            c.parent = Some(parent);
        }
    }

    fn raw_parent(&self, h: Handle) -> Option<Handle> {
        self.nodes.get(Self::key(h)).and_then(|node| node.parent)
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
        if let Some(node) = self.nodes.get_mut(Self::key(h)) {
            node.measure = Some(f);
        }
    }

    fn raw_measure(&self, h: Handle) -> Option<MeasureFn> {
        self.nodes.get(Self::key(h)).and_then(|node| node.measure)
    }

    fn raw_set_loaded(&mut self, h: Handle, f: LoadedFn) {
        if let Some(node) = self.nodes.get_mut(Self::key(h)) {
            node.loaded = Some(f);
        }
    }

    fn raw_loaded(&self, h: Handle) -> Option<LoadedFn> {
        self.nodes.get(Self::key(h)).and_then(|node| node.loaded)
    }

    fn raw_invalidate(&mut self, h: Handle) {
        if let Some(node) = self.nodes.get_mut(Self::key(h)) {
            node.dirty = true;
        }
    }

    fn raw_take_dirty(&mut self, h: Handle) -> bool {
        let Some(node) = self.nodes.get_mut(Self::key(h)) else {
            return false;
        };
        let dirty = node.dirty;
        node.dirty = false;
        dirty
    }

    fn destroy(&mut self, h: Handle) -> bool {
        self.nodes.remove(Self::key(h)).is_some()
    }

    fn log_mut(&mut self) -> &mut Vec<String> {
        &mut self.log
    }

    fn log(&self) -> Vec<String> {
        self.log.clone()
    }

    fn ctx(&mut self) -> *mut c_void {
        self as *mut ArenaStore as *mut c_void
    }
}
