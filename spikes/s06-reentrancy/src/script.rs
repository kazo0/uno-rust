//! Storage-agnostic torture script.
//!
//! WinUI's property system, layout and VSM are saturated with re-entrancy: a
//! property-changed callback sets more properties, one of those invalidates
//! layout, the layout pass calls `MeasureOverride`, which sets a property on
//! its parent and adds a child, whose attach fires `Loaded`. Ported onto
//! `Rc<RefCell<_>>` this shows up as `already borrowed` panics (Pitfall 6).
//!
//! The script fixes the callback order and the log. Each storage design only
//! supplies the low-level operations in [`Store`]; the defaults here define
//! when a callback runs relative to the mutation, and the callbacks are
//! `extern "C"` function pointers with a context pointer (the store), never
//! boxed closures — the binary-size rule from PROJECT.md.

use std::ffi::c_void;

/// Object handle: a generational key (arena) or an allocation address (rc).
pub type Handle = u64;

/// Property ids used by the script.
pub const P1: u32 = 1;
pub const P2: u32 = 2;
pub const P3: u32 = 3;
pub const P4: u32 = 4;
pub const P5: u32 = 5;
/// Property used only by the handle-survives probe.
pub const PROBE: u32 = 9;
/// Property slots every node allocates inline.
pub const PROP_COUNT: usize = 10;

/// Property-changed callback. `ctx` is the store, `h` the object that changed.
pub type ChangedFn = extern "C" fn(ctx: *mut c_void, h: Handle, prop: u32);
/// `MeasureOverride` override. `ctx` is the store, `h` the object measured.
pub type MeasureFn = extern "C" fn(ctx: *mut c_void, h: Handle);
/// `Loaded` callback fired when a child is attached.
pub type LoadedFn = extern "C" fn(ctx: *mut c_void, h: Handle);

/// The hand-written callback order every design must reproduce.
pub const EXPECTED_ORDER: &[&str] = &[
    "P1.changed",
    "P2.changed",
    "P3.changed",
    "invalidate_measure",
    "P4.changed",
    "measure.enter",
    "parent.P5.changed",
    "child.add",
    "child.loaded.read_parent",
    "measure.exit",
];

/// The storage seam. `raw_*` are design-specific primitives; the methods
/// without a prefix are the shared script operations and must not be
/// overridden, because their order is the thing under test.
pub trait Store: Default {
    fn raw_create(&mut self) -> Handle;
    /// Returns `true` when the value actually changed.
    fn raw_set(&mut self, h: Handle, prop: u32, v: f64) -> bool;
    fn raw_get(&self, h: Handle, prop: u32) -> f64;
    fn raw_add_child(&mut self, parent: Handle, child: Handle);
    fn raw_parent(&self, h: Handle) -> Option<Handle>;
    fn raw_register_changed(&mut self, prop: u32, cb: ChangedFn);
    fn raw_changed(&self, prop: u32) -> Option<ChangedFn>;
    fn raw_set_measure(&mut self, h: Handle, f: MeasureFn);
    fn raw_measure(&self, h: Handle) -> Option<MeasureFn>;
    fn raw_set_loaded(&mut self, h: Handle, f: LoadedFn);
    fn raw_loaded(&self, h: Handle) -> Option<LoadedFn>;
    fn raw_invalidate(&mut self, h: Handle);
    /// Returns the dirty flag and clears it.
    fn raw_take_dirty(&mut self, h: Handle) -> bool;
    /// Removes the object. A removed handle must no longer resolve.
    fn destroy(&mut self, h: Handle) -> bool;
    fn log_mut(&mut self) -> &mut Vec<String>;
    fn log(&self) -> Vec<String>;
    /// Context pointer handed to every callback; points at `self`.
    fn ctx(&mut self) -> *mut c_void;

    fn create(&mut self) -> Handle {
        self.raw_create()
    }

    fn get(&self, h: Handle, prop: u32) -> f64 {
        self.raw_get(h, prop)
    }

    fn parent(&self, h: Handle) -> Option<Handle> {
        self.raw_parent(h)
    }

    fn register_changed(&mut self, prop: u32, cb: ChangedFn) {
        self.raw_register_changed(prop, cb);
    }

    /// Set a property, then dispatch its changed callback. The callback runs
    /// after the value mutation has completed and no node borrow is live.
    fn set(&mut self, h: Handle, prop: u32, v: f64) {
        if self.raw_set(h, prop, v) {
            if let Some(cb) = self.raw_changed(prop) {
                let ctx = self.ctx();
                cb(ctx, h, prop);
            }
        }
    }

    /// Attach a child, then fire the child's `Loaded` callback.
    fn add_child(&mut self, parent: Handle, child: Handle) {
        self.raw_add_child(parent, child);
        self.log_mut().push("child.add".to_owned());
        if let Some(f) = self.raw_loaded(child) {
            let ctx = self.ctx();
            f(ctx, child);
        }
    }

    /// Run the layout pass: only if measure was invalidated, call the root's
    /// `MeasureOverride` fn pointer.
    fn run_layout(&mut self, root: Handle) {
        if !self.raw_take_dirty(root) {
            return;
        }
        self.log_mut().push("measure.enter".to_owned());
        if let Some(f) = self.raw_measure(root) {
            let ctx = self.ctx();
            f(ctx, root);
        }
        self.log_mut().push("measure.exit".to_owned());
    }
}

// --- the script's callbacks, as fn pointers -----------------------------

extern "C" fn cb_p1<S: Store>(ctx: *mut c_void, h: Handle, _prop: u32) {
    let s = unsafe { &mut *(ctx as *mut S) };
    s.log_mut().push("P1.changed".to_owned());
    s.set(h, P2, 2.0);
    s.set(h, P3, 3.0);
    s.set(h, P4, 4.0);
}

extern "C" fn cb_p2<S: Store>(ctx: *mut c_void, _h: Handle, _prop: u32) {
    let s = unsafe { &mut *(ctx as *mut S) };
    s.log_mut().push("P2.changed".to_owned());
}

extern "C" fn cb_p3<S: Store>(ctx: *mut c_void, h: Handle, _prop: u32) {
    let s = unsafe { &mut *(ctx as *mut S) };
    s.log_mut().push("P3.changed".to_owned());
    s.log_mut().push("invalidate_measure".to_owned());
    s.raw_invalidate(h);
}

extern "C" fn cb_p4<S: Store>(ctx: *mut c_void, _h: Handle, _prop: u32) {
    let s = unsafe { &mut *(ctx as *mut S) };
    s.log_mut().push("P4.changed".to_owned());
}

extern "C" fn measure_override<S: Store>(ctx: *mut c_void, h: Handle) {
    let s = unsafe { &mut *(ctx as *mut S) };
    let parent = s.parent(h).expect("measure root has a parent");
    // Re-entrant across objects: set a property on the parent, then attach a
    // child, which fires that child's Loaded callback back into the store.
    s.set(parent, P5, 5.0);
    s.log_mut().push("parent.P5.changed".to_owned());
    let child = s.raw_create();
    s.raw_set_loaded(child, loaded_cb::<S>);
    s.add_child(h, child);
}

extern "C" fn loaded_cb<S: Store>(ctx: *mut c_void, h: Handle) {
    let s = unsafe { &mut *(ctx as *mut S) };
    if let Some(p) = s.parent(h) {
        let _ = s.get(p, P1);
    }
    s.log_mut().push("child.loaded.read_parent".to_owned());
}

fn new_node<S: Store>(s: &mut S) -> Handle {
    let h = s.raw_create();
    s.raw_set_loaded(h, loaded_cb::<S>);
    s.raw_set_measure(h, measure_override::<S>);
    h
}

/// Wire the script onto an existing store and return the callback log.
pub fn run_torture_on<S: Store>(s: &mut S) -> Vec<String> {
    s.register_changed(P1, cb_p1::<S>);
    s.register_changed(P2, cb_p2::<S>);
    s.register_changed(P3, cb_p3::<S>);
    s.register_changed(P4, cb_p4::<S>);

    let grandparent = new_node::<S>(s);
    let root = new_node::<S>(s);
    // Setup uses the primitive so it does not pollute the log.
    s.raw_add_child(grandparent, root);
    s.log_mut().clear();

    s.set(root, P1, 1.0);
    s.run_layout(root);
    s.log()
}

/// Run the script on a fresh store of the given design.
pub fn run_torture<S: Store>() -> Vec<String> {
    let mut s = S::default();
    run_torture_on(&mut s)
}

/// Foreign-holder invariant: a handle obtained before the run must still
/// resolve to the same object afterwards.
pub fn handle_survives<S: Store>() -> bool {
    let mut s = S::default();
    let keeper = new_node::<S>(&mut s);
    s.set(keeper, PROBE, 42.0);
    let _ = run_torture_on(&mut s);
    s.get(keeper, PROBE) == 42.0 && s.parent(keeper).is_none()
}
