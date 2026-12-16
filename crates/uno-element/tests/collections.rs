//! Observable collections tests (OBJM-07).
//!
//! Covers the non-generic `ObservableVector`, `DependencyObjectCollection` and
//! `ItemCollection`. Observer callbacks are `extern "C"` function pointers with thread-local
//! logs, never boxed closures (binary-size rule).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr;
use std::rc::Rc;

use uno_base::{Strong, live_objects};
use uno_element::{CollectionChange, CollectionError, DependencyObjectCollection, ObservableVector};
use uno_props::{DependencyObject, SolidColorBrush, Value};

thread_local! {
    static EVENTS: RefCell<Vec<(CollectionChange, u32)>> = const { RefCell::new(Vec::new()) };
    static CALLS: Cell<u32> = const { Cell::new(0) };
    static ORDER: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static CURRENT_COLLECTION: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static CURRENT_VECTOR: RefCell<Option<Rc<ObservableVector>>> = const { RefCell::new(None) };
    static SAVED_TOKEN: Cell<u64> = const { Cell::new(0) };
}

fn reset() {
    EVENTS.with(|e| e.borrow_mut().clear());
    CALLS.with(|c| c.set(0));
    ORDER.with(|o| o.borrow_mut().clear());
    CURRENT_COLLECTION.with(|c| *c.borrow_mut() = None);
    CURRENT_VECTOR.with(|c| *c.borrow_mut() = None);
    SAVED_TOKEN.with(|t| t.set(0));
}

fn take_events() -> Vec<(CollectionChange, u32)> {
    EVENTS.with(|e| e.borrow_mut().drain(..).collect())
}

fn take_order() -> Vec<&'static str> {
    ORDER.with(|o| o.borrow_mut().drain(..).collect())
}

fn text(value: &str) -> Value {
    Value::Str(value.into())
}

extern "C" fn record(_ctx: *mut c_void, change: CollectionChange, index: u32) {
    EVENTS.with(|e| e.borrow_mut().push((change, index)));
    CALLS.with(|c| c.set(c.get() + 1));
}

extern "C" fn record_first(_ctx: *mut c_void, change: CollectionChange, index: u32) {
    ORDER.with(|o| o.borrow_mut().push("first"));
    EVENTS.with(|e| e.borrow_mut().push((change, index)));
}

extern "C" fn record_second(_ctx: *mut c_void, change: CollectionChange, index: u32) {
    ORDER.with(|o| o.borrow_mut().push("second"));
    EVENTS.with(|e| e.borrow_mut().push((change, index)));
}

#[test]
fn tracer_dependency_object_collection_insert_raises_vector_changed() {
    reset();
    let baseline = live_objects();

    let collection = DependencyObjectCollection::create();
    let token = DependencyObjectCollection::add_vector_changed(&collection, record, ptr::null_mut());
    let brush = SolidColorBrush::create();
    let index = DependencyObjectCollection::append(&collection, Value::Object(brush)).unwrap();

    assert_eq!(index, 0);
    assert_eq!(DependencyObjectCollection::size(&collection), 1);
    assert_eq!(take_events(), vec![(CollectionChange::ItemInserted, 0)]);

    DependencyObjectCollection::remove_vector_changed(&collection, token);
    drop(collection);
    assert_eq!(live_objects(), baseline);
}

#[test]
fn observers_fire_in_registration_order_with_mutation_already_applied() {
    reset();
    let vector = ObservableVector::new();
    let first = vector.add_vector_changed(record_first, ptr::null_mut());
    let second = vector.add_vector_changed(record_second, ptr::null_mut());
    assert!(first != second);

    vector.append(text("one"));

    assert_eq!(take_order(), vec!["first", "second"]);
    assert_eq!(
        take_events(),
        vec![
            (CollectionChange::ItemInserted, 0),
            (CollectionChange::ItemInserted, 0)
        ]
    );
    // Mutation happens before any observer runs.
    assert_eq!(vector.size(), 1);
    assert_eq!(vector.get_at(0).unwrap(), text("one"));
}
