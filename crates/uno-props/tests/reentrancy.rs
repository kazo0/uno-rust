//! Re-entrancy torture tests (Pitfall 6, ADR 0003, T-02-02).
//!
//! Ports the scenario of `spikes/s06-reentrancy/src/script.rs` (this repository's SPIKE-06
//! torture script — a local spike, not an upstream file) onto the real `DependencyObject`
//! store. A property-changed callback sets more properties, one invalidates a layout pass,
//! the layout pass sets a property on the parent and attaches a child whose Loaded handler
//! reads the parent back. The callback log must match SPIKE-06's `EXPECTED_ORDER` with zero
//! borrow panics.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr;
use std::rc::Rc;

use uno_base::{ForeignRef, Strong};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{
    ClassVTable, DependencyObject, DependencyProperty, PropertyChange, PropertyMetadata, Value,
};

const EXPECTED_ORDER: &[&str] = &[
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

thread_local! {
    static LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static DIRTY: Cell<bool> = const { Cell::new(false) };
    static PARENT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static PROPS: RefCell<[u32; 5]> = const { RefCell::new([0; 5]) };
    static DEPTH: Cell<u32> = const { Cell::new(0) };
    static VALUES: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
    static DROP_TARGET: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static RELEASES: Cell<u32> = const { Cell::new(0) };
    static TYPE_COUNTER: Cell<u32> = const { Cell::new(0) };
}

fn reset() {
    LOG.with(|l| l.borrow_mut().clear());
    DIRTY.with(|d| d.set(false));
    PARENT.with(|p| *p.borrow_mut() = None);
    PROPS.with(|p| p.borrow_mut().fill(0));
    DEPTH.with(|d| d.set(0));
    VALUES.with(|v| v.borrow_mut().clear());
    DROP_TARGET.with(|t| *t.borrow_mut() = None);
    RELEASES.with(|r| r.set(0));
}

fn log(entry: &'static str) {
    LOG.with(|l| l.borrow_mut().push(entry));
}

fn take_log() -> Vec<&'static str> {
    LOG.with(|l| l.borrow_mut().drain(..).collect())
}

fn prop(index: usize) -> PropertyIndex {
    PropertyIndex(PROPS.with(|p| p.borrow()[index]))
}

static EMPTY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    base: None,
    create: None,
    validate_set: None,
    on_property_changed: None,
    default_value: None,
    drain_class_data: None,
    for_each_child: None,
};

fn new_test_type(prefix: &str) -> TypeIndex {
    let n = TYPE_COUNTER.with(|c| {
        let v = c.get();
        c.set(v + 1);
        v
    });
    register_type(
        &format!("Uno.Props.Tests.Reentrancy.{prefix}.{n}"),
        TypeIndex(TYPE_UIELEMENT),
    )
    .expect("dynamic type name is unique")
}

fn new_object(ty: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(ty, &EMPTY_VTABLE)
}

fn register_f64(
    ty: TypeIndex,
    name: &str,
    changed: Option<uno_props::ChangedFn>,
) -> PropertyIndex {
    DependencyProperty::register(
        ty,
        name,
        VALUE_KIND_F64,
        PropertyMetadata {
            default: Value::F64(0.0),
            create_default: None,
            changed,
        },
        0,
    )
    .unwrap()
}

fn cb_p1(obj: &DependencyObject, _change: &PropertyChange) {
    log("P1.changed");
    obj.set_value(prop(1), Value::F64(2.0)).unwrap();
    obj.set_value(prop(2), Value::F64(3.0)).unwrap();
    obj.set_value(prop(3), Value::F64(4.0)).unwrap();
}

fn cb_p2(_obj: &DependencyObject, _change: &PropertyChange) {
    log("P2.changed");
}

fn cb_p3(_obj: &DependencyObject, _change: &PropertyChange) {
    log("P3.changed");
    log("invalidate_measure");
    DIRTY.with(|d| d.set(true));
}

fn cb_p4(_obj: &DependencyObject, _change: &PropertyChange) {
    log("P4.changed");
}

#[test]
fn spike_06_torture_order_on_real_store() {
    reset();
    let ty = new_test_type("spike06");
    let p1 = register_f64(ty, "P1", Some(cb_p1));
    let p2 = register_f64(ty, "P2", Some(cb_p2));
    let p3 = register_f64(ty, "P3", Some(cb_p3));
    let p4 = register_f64(ty, "P4", Some(cb_p4));
    let p5 = register_f64(ty, "P5", None);
    PROPS.with(|p| {
        let mut p = p.borrow_mut();
        p[0] = p1.0;
        p[1] = p2.0;
        p[2] = p3.0;
        p[3] = p4.0;
        p[4] = p5.0;
    });

    let grandparent = new_object(ty);
    let root = new_object(ty);
    PARENT.with(|p| *p.borrow_mut() = Some(grandparent.clone()));

    // The root's property change cascades into P2, P3 (which invalidates measure) and P4.
    root.set_value(p1, Value::F64(1.0)).unwrap();

    // Run the layout pass: only when measure was invalidated, set P5 on the parent, attach a
    // child and let the child's Loaded handler read the parent back.
    if DIRTY.with(|d| d.replace(false)) {
        log("measure.enter");
        let parent = PARENT.with(|p| p.borrow().clone()).expect("parent exists");
        parent.set_value(p5, Value::F64(5.0)).unwrap();
        log("parent.P5.changed");
        let _child = new_object(ty);
        log("child.add");
        let _ = parent.get_value(p1);
        log("child.loaded.read_parent");
        log("measure.exit");
    }

    assert_eq!(take_log(), EXPECTED_ORDER.to_vec());
}

fn reentrant_same_property(obj: &DependencyObject, change: &PropertyChange) {
    let depth = DEPTH.with(|d| {
        let value = d.get();
        d.set(value + 1);
        value
    });
    if let Value::I32(value) = change.new_value {
        VALUES.with(|v| v.borrow_mut().push(value));
    }
    if depth < 3 {
        obj.set_value(change.property, Value::I32(depth as i32 + 2))
            .unwrap();
    }
}

#[test]
fn observer_sets_same_property_reentrantly() {
    reset();
    let ty = new_test_type("same_property");
    let p = DependencyProperty::register(
        ty,
        "P",
        VALUE_KIND_I32,
        PropertyMetadata {
            default: Value::I32(0),
            create_default: None,
            changed: Some(reentrant_same_property),
        },
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.set_value(p, Value::I32(1)).unwrap();
    assert_eq!(obj.get_value(p), Value::I32(4));
    VALUES.with(|v| assert_eq!(*v.borrow(), vec![1, 2, 3, 4]));
}

extern "C" fn count_release(_ud: *mut c_void) {
    RELEASES.with(|r| r.set(r.get() + 1));
}

fn drop_object_during_dispatch(obj: &DependencyObject, _change: &PropertyChange) {
    // Drop an object that owns a Foreign value while the sender's callout is in progress.
    let target = DROP_TARGET.with(|t| t.borrow_mut().take());
    drop(target);
    // The sender is still usable after the nested drop.
    let _ = obj.get_value(prop(0));
}

#[test]
fn callback_may_drop_objects_during_dispatch() {
    reset();
    let ty = new_test_type("drop_during_dispatch");
    let p = DependencyProperty::register(
        ty,
        "P",
        VALUE_KIND_I32,
        PropertyMetadata {
            default: Value::I32(0),
            create_default: None,
            changed: Some(drop_object_during_dispatch),
        },
        0,
    )
    .unwrap();
    PROPS.with(|props| props.borrow_mut()[0] = p.0);

    let victim_type = new_test_type("victim");
    let foreign_property = DependencyProperty::register(
        victim_type,
        "Payload",
        VALUE_KIND_FOREIGN,
        PropertyMetadata::default(),
        0,
    )
    .unwrap();
    let victim = new_object(victim_type);
    victim
        .set_value(
            foreign_property,
            Value::Foreign(Rc::new(ForeignRef::new(ptr::null_mut(), count_release))),
        )
        .unwrap();
    DROP_TARGET.with(|t| *t.borrow_mut() = Some(victim));

    let obj = new_object(ty);
    obj.set_value(p, Value::I32(1)).unwrap();
    assert_eq!(RELEASES.get(), 1, "the dropped object released its Foreign value once");
    assert_eq!(obj.get_value(p), Value::I32(1));
}
