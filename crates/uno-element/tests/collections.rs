//! Observable collections tests (OBJM-07).
//!
//! Covers the non-generic `ObservableVector`, `DependencyObjectCollection` and
//! `ItemCollection`. Observer callbacks are `extern "C"` function pointers with thread-local
//! logs, never boxed closures (binary-size rule).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::rc::Rc;

use uno_base::{ForeignRef, Strong, live_objects};
use uno_element::{
    CollectionChange, CollectionError, DependencyObjectCollection, ItemCollection, ObservableVector,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};

thread_local! {
    static EVENTS: RefCell<Vec<(CollectionChange, u32)>> = const { RefCell::new(Vec::new()) };
    static CALLS: Cell<u32> = const { Cell::new(0) };
    static ORDER: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static SIZE_SEEN: Cell<u32> = const { Cell::new(0) };
    static CURRENT_COLLECTION: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static CURRENT_VECTOR: RefCell<Option<Rc<ObservableVector>>> = const { RefCell::new(None) };
    static SAVED_TOKEN: Cell<u64> = const { Cell::new(0) };
    static NESTED_DONE: Cell<bool> = const { Cell::new(false) };
    static RELEASES: Cell<u32> = const { Cell::new(0) };
    static RELEASE_SIZE: Cell<u32> = const { Cell::new(u32::MAX) };
    static RELEASE_PANICKED: Cell<bool> = const { Cell::new(false) };
    static RELEASE_REMOVES_LAST: Cell<bool> = const { Cell::new(false) };
    static RELEASE_TARGET: Cell<u8> = const { Cell::new(TARGET_VECTOR) };
}

/// Which collection `reentrant_release` re-enters.
const TARGET_VECTOR: u8 = 0;
const TARGET_DO_COLLECTION: u8 = 1;
const TARGET_ITEM_COLLECTION: u8 = 2;

fn reset_release() {
    RELEASES.with(|r| r.set(0));
    RELEASE_SIZE.with(|s| s.set(u32::MAX));
    RELEASE_PANICKED.with(|p| p.set(false));
}

fn reset() {
    reset_release();
    RELEASE_REMOVES_LAST.with(|r| r.set(false));
    RELEASE_TARGET.with(|t| t.set(TARGET_VECTOR));
    EVENTS.with(|e| e.borrow_mut().clear());
    CALLS.with(|c| c.set(0));
    ORDER.with(|o| o.borrow_mut().clear());
    SIZE_SEEN.with(|s| s.set(0));
    CURRENT_COLLECTION.with(|c| *c.borrow_mut() = None);
    CURRENT_VECTOR.with(|c| *c.borrow_mut() = None);
    SAVED_TOKEN.with(|t| t.set(0));
    NESTED_DONE.with(|d| d.set(false));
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

extern "C" fn record_and_read_size(_ctx: *mut c_void, change: CollectionChange, index: u32) {
    let size = CURRENT_VECTOR
        .with(|v| v.borrow().as_ref().map(|v| v.size()))
        .unwrap_or(u32::MAX);
    SIZE_SEEN.with(|s| s.set(size));
    EVENTS.with(|e| e.borrow_mut().push((change, index)));
}

extern "C" fn record_first(_ctx: *mut c_void, change: CollectionChange, index: u32) {
    ORDER.with(|o| o.borrow_mut().push("first"));
    EVENTS.with(|e| e.borrow_mut().push((change, index)));
}

extern "C" fn record_second(_ctx: *mut c_void, change: CollectionChange, index: u32) {
    ORDER.with(|o| o.borrow_mut().push("second"));
    EVENTS.with(|e| e.borrow_mut().push((change, index)));
}

extern "C" fn remove_self_and_append(_ctx: *mut c_void, change: CollectionChange, index: u32) {
    ORDER.with(|o| o.borrow_mut().push("observer"));
    EVENTS.with(|e| e.borrow_mut().push((change, index)));
    let vector = CURRENT_VECTOR.with(|v| v.borrow().clone()).expect("current vector");
    let token = SAVED_TOKEN.with(|t| t.get());
    vector.remove_vector_changed(token);
    vector.append(text("added"));
}

extern "C" fn mutating_observer(_ctx: *mut c_void, _change: CollectionChange, index: u32) {
    ORDER.with(|o| {
        o.borrow_mut()
            .push(if index == 0 { "a:0" } else { "a:1" })
    });
    if !NESTED_DONE.with(|d| d.get()) {
        NESTED_DONE.with(|d| d.set(true));
        let vector = CURRENT_VECTOR.with(|v| v.borrow().clone()).expect("current vector");
        vector.append(text("nested"));
    }
}

extern "C" fn logging_observer(_ctx: *mut c_void, _change: CollectionChange, index: u32) {
    ORDER.with(|o| {
        o.borrow_mut()
            .push(if index == 0 { "b:0" } else { "b:1" })
    });
}

extern "C" fn collection_mutating_observer(
    _ctx: *mut c_void,
    _change: CollectionChange,
    index: u32,
) {
    ORDER.with(|o| {
        o.borrow_mut()
            .push(if index == 0 { "a:0" } else { "a:1" })
    });
    if !NESTED_DONE.with(|d| d.get()) {
        NESTED_DONE.with(|d| d.set(true));
        let collection = CURRENT_COLLECTION
            .with(|c| c.borrow().clone())
            .expect("current collection");
        let brush = SolidColorBrush::create();
        DependencyObjectCollection::append(&collection, Value::Object(brush)).unwrap();
    }
}

fn current_collection() -> Strong<DependencyObject> {
    CURRENT_COLLECTION
        .with(|c| c.borrow().clone())
        .expect("current collection")
}

fn current_vector() -> Rc<ObservableVector> {
    CURRENT_VECTOR
        .with(|v| v.borrow().clone())
        .expect("current vector")
}

fn target_size() -> u32 {
    match RELEASE_TARGET.with(|t| t.get()) {
        TARGET_DO_COLLECTION => DependencyObjectCollection::size(&current_collection()),
        TARGET_ITEM_COLLECTION => ItemCollection::size(&current_collection()),
        _ => current_vector().size(),
    }
}

fn target_get_at(index: u32) -> Result<Value, CollectionError> {
    match RELEASE_TARGET.with(|t| t.get()) {
        TARGET_DO_COLLECTION => DependencyObjectCollection::get_at(&current_collection(), index),
        TARGET_ITEM_COLLECTION => ItemCollection::get_at(&current_collection(), index),
        _ => current_vector().get_at(index),
    }
}

fn target_remove_at(index: u32) -> Result<(), CollectionError> {
    match RELEASE_TARGET.with(|t| t.get()) {
        TARGET_DO_COLLECTION => DependencyObjectCollection::remove_at(&current_collection(), index),
        TARGET_ITEM_COLLECTION => ItemCollection::remove_at(&current_collection(), index),
        _ => current_vector().remove_at(index),
    }
}

/// Foreign release callback that re-enters the current collection: reads its size and, when
/// `RELEASE_REMOVES_LAST` is set, reads and removes the last item (a sentinel). A borrow panic
/// is caught and recorded so the test fails with an assertion instead of aborting at the
/// `extern "C"` boundary.
extern "C" fn reentrant_release(_ud: *mut c_void) {
    RELEASES.with(|r| r.set(r.get() + 1));
    ORDER.with(|o| o.borrow_mut().push("release"));
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let size = target_size();
        if RELEASE_REMOVES_LAST.with(|r| r.get()) && size > 0 {
            target_get_at(size - 1).expect("sentinel readable");
            target_remove_at(size - 1).expect("sentinel removable");
        }
        size
    }));
    match outcome {
        Ok(size) => RELEASE_SIZE.with(|s| s.set(size)),
        Err(_) => RELEASE_PANICKED.with(|p| p.set(true)),
    }
}

extern "C" fn record_observer_order(_ctx: *mut c_void, change: CollectionChange, index: u32) {
    ORDER.with(|o| o.borrow_mut().push("observer"));
    EVENTS.with(|e| e.borrow_mut().push((change, index)));
}

fn foreign() -> Value {
    Value::Foreign(Rc::new(ForeignRef::new(ptr::null_mut(), reentrant_release)))
}

/// A `SolidColorBrush` whose header owns a `ForeignRef` with the re-entrant release callback.
/// The returned value holds the only reference, so displacing it frees the object.
fn foreign_backed_brush() -> Value {
    let brush = SolidColorBrush::create();
    brush
        .header()
        .set_foreign_state(ForeignRef::new(ptr::null_mut(), reentrant_release));
    Value::Object(brush)
}

fn assert_released(times: u32, size_seen: u32) {
    assert!(
        !RELEASE_PANICKED.with(|p| p.get()),
        "release callback hit a borrow panic re-entering the collection"
    );
    assert_eq!(RELEASES.with(|r| r.get()), times);
    assert_eq!(RELEASE_SIZE.with(|s| s.get()), size_seen);
}

fn vector_target() -> Rc<ObservableVector> {
    reset();
    let vector = Rc::new(ObservableVector::new());
    CURRENT_VECTOR.with(|v| *v.borrow_mut() = Some(Rc::clone(&vector)));
    vector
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
    let vector = Rc::new(ObservableVector::new());
    CURRENT_VECTOR.with(|v| *v.borrow_mut() = Some(Rc::clone(&vector)));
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
    assert_eq!(vector.size(), 1);
    assert_eq!(vector.get_at(0).unwrap(), text("one"));
}

#[test]
fn observer_sees_mutated_state() {
    reset();
    let vector = Rc::new(ObservableVector::new());
    CURRENT_VECTOR.with(|v| *v.borrow_mut() = Some(Rc::clone(&vector)));
    vector.add_vector_changed(record_and_read_size, ptr::null_mut());

    vector.append(text("one"));
    assert_eq!(SIZE_SEEN.with(|s| s.get()), 1);

    vector.append(text("two"));
    assert_eq!(SIZE_SEEN.with(|s| s.get()), 2);
}

// Ported from uno@2644c82a6f src/Uno.UI.UnitTests/Windows_Foundation_Collections/Given_ObservableVector.cs
// `When_Item_Added_VectorChanged`.
#[test]
fn when_item_added_vector_changed() {
    reset();
    let vector = ObservableVector::new();
    vector.append(text("one"));
    vector.append(text("two"));
    vector.append(text("three"));
    vector.add_vector_changed(record, ptr::null_mut());

    vector.append(text("four"));
    vector.insert_at(0, text("zero")).unwrap();

    assert_eq!(
        take_events(),
        vec![
            (CollectionChange::ItemInserted, 3),
            (CollectionChange::ItemInserted, 0)
        ]
    );
    assert_eq_values(&vector);
}

fn assert_eq_values(vector: &ObservableVector) {
    assert_eq!(vector.size(), 5);
    assert_eq!(vector.get_at(0).unwrap(), text("zero"));
    assert_eq!(vector.get_at(1).unwrap(), text("one"));
    assert_eq!(vector.get_at(4).unwrap(), text("four"));
}

// Ported from `Given_ObservableVector.cs` `When_Item_Added_Through_IList` (the untyped add path
// is the primary path of this non-generic vector).
#[test]
fn when_item_added_through_ilist() {
    reset();
    let vector = ObservableVector::new();
    vector.add_vector_changed(record, ptr::null_mut());

    let index = vector.append(Value::I32(42));

    assert_eq!(index, 0);
    assert_eq!(vector.size(), 1);
    assert_eq!(vector.get_at(0).unwrap(), Value::I32(42));
    assert_eq!(CALLS.with(|c| c.get()), 1);
    assert_eq!(take_events(), vec![(CollectionChange::ItemInserted, 0)]);
}

// Ported from `Given_ObservableVector.cs` `When_Item_Removed_VectorChanged`.
#[test]
fn when_item_removed_vector_changed() {
    reset();
    let vector = ObservableVector::new();
    vector.append(text("one"));
    vector.append(text("two"));
    vector.append(text("three"));
    vector.add_vector_changed(record, ptr::null_mut());

    vector.remove_at(2).unwrap();
    assert!(vector.remove(&text("one")));

    assert_eq!(
        take_events(),
        vec![
            (CollectionChange::ItemRemoved, 2),
            (CollectionChange::ItemRemoved, 0)
        ]
    );
    assert_eq!(vector.size(), 1);
    assert_eq!(vector.get_at(0).unwrap(), text("two"));
}

// Ported from `Given_ObservableVector.cs` `When_Item_Set_VectorChanged`.
#[test]
fn when_item_set_vector_changed() {
    reset();
    let vector = ObservableVector::new();
    vector.append(text("one"));
    vector.append(text("two"));
    vector.append(text("three"));
    vector.add_vector_changed(record, ptr::null_mut());

    vector.set_at(1, text("TWO")).unwrap();

    assert_eq!(CALLS.with(|c| c.get()), 1);
    assert_eq!(
        take_events(),
        vec![(CollectionChange::ItemChanged, 1)]
    );
    assert_eq!(vector.get_at(1).unwrap(), text("TWO"));
}

// Ported from `Given_ObservableVector.cs` `When_Same_Item_Set_VectorChanged` (typed and untyped
// handlers are one observer list here, so both sets are seen by the same observer).
#[test]
fn when_same_item_set_vector_changed() {
    reset();
    let two = text("two");
    let vector = ObservableVector::new();
    vector.append(text("one"));
    vector.append(two.clone());
    vector.append(text("three"));
    vector.add_vector_changed(record, ptr::null_mut());

    vector.set_at(1, two.clone()).unwrap();
    vector.set_at(1, two).unwrap();

    assert_eq!(CALLS.with(|c| c.get()), 2);
    assert_eq!(
        take_events(),
        vec![
            (CollectionChange::ItemChanged, 1),
            (CollectionChange::ItemChanged, 1)
        ]
    );
}

// Ported from uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObjectCollection.cs
// `When_Add_CollectionChanged` (Uno's OnCollectionChanged override is the observer here).
#[test]
fn when_add_collection_changed() {
    reset();
    let collection = DependencyObjectCollection::create();
    DependencyObjectCollection::add_vector_changed(&collection, record, ptr::null_mut());

    for _ in 0..3 {
        let brush = SolidColorBrush::create();
        DependencyObjectCollection::append(&collection, Value::Object(brush)).unwrap();
    }

    assert_eq!(CALLS.with(|c| c.get()), 3);
    assert_eq!(
        take_events(),
        vec![
            (CollectionChange::ItemInserted, 0),
            (CollectionChange::ItemInserted, 1),
            (CollectionChange::ItemInserted, 2)
        ]
    );
}

#[test]
fn insert_at_size_appends() {
    reset();
    let vector = ObservableVector::new();
    vector.append(text("one"));
    vector.add_vector_changed(record, ptr::null_mut());

    vector.insert_at(vector.size(), text("two")).unwrap();

    assert_eq!(vector.size(), 2);
    assert_eq!(vector.get_at(1).unwrap(), text("two"));
    assert_eq!(
        take_events(),
        vec![(CollectionChange::ItemInserted, 1)]
    );
}

#[test]
fn insert_at_out_of_range_raises_nothing() {
    reset();
    let vector = ObservableVector::new();
    vector.append(text("one"));
    vector.add_vector_changed(record, ptr::null_mut());

    assert_eq!(
        vector.insert_at(2, text("two")),
        Err(CollectionError::OutOfRange)
    );
    assert_eq!(vector.insert_at(99, text("two")), Err(CollectionError::OutOfRange));
    assert_eq!(vector.size(), 1);
    assert!(take_events().is_empty());
    assert_eq!(CALLS.with(|c| c.get()), 0);
}

#[test]
fn set_at_and_remove_at_out_of_range_raise_nothing() {
    reset();
    let vector = ObservableVector::new();
    vector.add_vector_changed(record, ptr::null_mut());

    assert_eq!(vector.get_at(0), Err(CollectionError::OutOfRange));
    assert_eq!(
        vector.set_at(0, text("one")),
        Err(CollectionError::OutOfRange)
    );
    assert_eq!(vector.remove_at(0), Err(CollectionError::OutOfRange));
    assert_eq!(vector.remove_at_end(), Err(CollectionError::OutOfRange));
    assert!(take_events().is_empty());
}

#[test]
fn clear_raises_reset_including_on_empty() {
    reset();
    let vector = ObservableVector::new();
    vector.add_vector_changed(record, ptr::null_mut());

    vector.clear();
    assert!(take_events() == vec![(CollectionChange::Reset, 0)]);

    vector.append(text("one"));
    vector.append(text("two"));
    let _ = take_events();
    vector.clear();
    assert_eq!(vector.size(), 0);
    assert_eq!(take_events(), vec![(CollectionChange::Reset, 0)]);
}

#[test]
fn replace_all_raises_reset() {
    reset();
    let vector = ObservableVector::new();
    vector.append(text("one"));
    vector.add_vector_changed(record, ptr::null_mut());

    vector.replace_all(vec![text("a"), text("b"), text("c")]);

    assert_eq!(
        take_events(),
        vec![(CollectionChange::Reset, 0)]
    );
    assert_eq!(vector.size(), 3);
    assert_eq!(vector.get_at(2).unwrap(), text("c"));
}

#[test]
fn index_of_returns_first_match_and_keeps_equal_entries() {
    let vector = ObservableVector::new();
    vector.append(Value::I32(1));
    vector.append(Value::I32(2));
    vector.append(Value::I32(1));

    assert_eq!(vector.size(), 3);
    assert_eq!(vector.index_of(&Value::I32(1)), 0);
    assert_eq!(vector.index_of(&Value::I32(2)), 1);
    assert_eq!(vector.index_of(&Value::I32(9)), -1);
    assert!(vector.remove(&Value::I32(1)));
    assert_eq!(vector.size(), 2);
    assert_eq!(vector.index_of(&Value::I32(1)), 1);
}

#[test]
fn remove_at_end_raises_item_removed() {
    reset();
    let vector = ObservableVector::new();
    vector.append(text("one"));
    vector.append(text("two"));
    vector.add_vector_changed(record, ptr::null_mut());

    vector.remove_at_end().unwrap();

    assert_eq!(
        take_events(),
        vec![(CollectionChange::ItemRemoved, 1)]
    );
    assert_eq!(vector.size(), 1);
}

#[test]
fn unregister_stops_notifications() {
    reset();
    let vector = ObservableVector::new();
    let token = vector.add_vector_changed(record, ptr::null_mut());
    vector.remove_vector_changed(token);

    vector.append(text("one"));

    assert!(take_events().is_empty());
    assert_eq!(CALLS.with(|c| c.get()), 0);
}

#[test]
fn reentrant_observer_removes_self_and_appends() {
    reset();
    let vector = Rc::new(ObservableVector::new());
    CURRENT_VECTOR.with(|v| *v.borrow_mut() = Some(Rc::clone(&vector)));
    let token = vector.add_vector_changed(remove_self_and_append, ptr::null_mut());
    SAVED_TOKEN.with(|t| t.set(token));

    vector.append(text("first"));

    // The outer notification was delivered once; the nested append's notification was queued
    // and drained after the outer dispatch, with the removed observer gone.
    assert_eq!(take_order(), vec!["observer"]);
    assert_eq!(
        take_events(),
        vec![(CollectionChange::ItemInserted, 0)]
    );
    assert_eq!(vector.size(), 2);
    assert_eq!(vector.get_at(0).unwrap(), text("first"));
    assert_eq!(vector.get_at(1).unwrap(), text("added"));
}

#[test]
fn reentrant_mutation_notification_waits_for_outer_dispatch() {
    reset();
    let vector = Rc::new(ObservableVector::new());
    CURRENT_VECTOR.with(|v| *v.borrow_mut() = Some(Rc::clone(&vector)));
    vector.add_vector_changed(mutating_observer, ptr::null_mut());
    vector.add_vector_changed(logging_observer, ptr::null_mut());

    vector.append(text("first"));

    // Both observers finish the outer notification before the nested one starts.
    assert_eq!(take_order(), vec!["a:0", "b:0", "a:1", "b:1"]);
    assert_eq!(vector.size(), 2);
}

#[test]
fn reentrant_observer_on_dependency_object_collection_does_not_borrow_panic() {
    reset();
    let collection = DependencyObjectCollection::create();
    CURRENT_COLLECTION.with(|c| *c.borrow_mut() = Some(collection.clone()));
    DependencyObjectCollection::add_vector_changed(
        &collection,
        collection_mutating_observer,
        ptr::null_mut(),
    );

    let brush = SolidColorBrush::create();
    DependencyObjectCollection::append(&collection, Value::Object(brush)).unwrap();

    assert_eq!(take_order(), vec!["a:0", "a:1"]);
    assert_eq!(DependencyObjectCollection::size(&collection), 2);
}

#[test]
fn dependency_object_collection_rejects_non_do() {
    reset();
    let collection = DependencyObjectCollection::create();
    DependencyObjectCollection::add_vector_changed(&collection, record, ptr::null_mut());

    assert_eq!(
        DependencyObjectCollection::append(&collection, Value::I32(1)),
        Err(CollectionError::TypeMismatch)
    );
    assert_eq!(
        DependencyObjectCollection::insert_at(&collection, 0, text("x")),
        Err(CollectionError::TypeMismatch)
    );
    let brush = SolidColorBrush::create();
    DependencyObjectCollection::append(&collection, Value::Object(brush)).unwrap();
    let _ = take_events();

    assert_eq!(
        DependencyObjectCollection::set_at(&collection, 0, Value::Bool(true)),
        Err(CollectionError::TypeMismatch)
    );
    assert_eq!(
        DependencyObjectCollection::replace_all(&collection, vec![Value::I32(2)]),
        Err(CollectionError::TypeMismatch)
    );

    assert_eq!(DependencyObjectCollection::size(&collection), 1);
    assert!(take_events().is_empty());
}

#[test]
fn dependency_object_collection_drain_releases_all_items() {
    let baseline = live_objects();
    let collection = DependencyObjectCollection::create();
    for _ in 0..3 {
        let brush = SolidColorBrush::create();
        DependencyObjectCollection::append(&collection, Value::Object(brush)).unwrap();
    }
    assert_eq!(live_objects(), baseline + 4);

    drop(collection);
    assert_eq!(live_objects(), baseline);
}

#[test]
fn item_collection_holds_any_value_and_notifies() {
    reset();
    let baseline = live_objects();
    let collection = ItemCollection::create();
    ItemCollection::add_vector_changed(&collection, record, ptr::null_mut());

    ItemCollection::append(&collection, text("one"));
    ItemCollection::append(&collection, Value::I32(2));
    let brush = SolidColorBrush::create();
    ItemCollection::append(&collection, Value::Object(brush));

    assert_eq!(ItemCollection::size(&collection), 3);
    assert_eq!(ItemCollection::get_at(&collection, 0).unwrap(), text("one"));
    assert_eq!(ItemCollection::get_at(&collection, 1).unwrap(), Value::I32(2));
    assert!(matches!(
        ItemCollection::get_at(&collection, 2).unwrap(),
        Value::Object(_)
    ));
    assert_eq!(
        take_events(),
        vec![
            (CollectionChange::ItemInserted, 0),
            (CollectionChange::ItemInserted, 1),
            (CollectionChange::ItemInserted, 2)
        ]
    );

    ItemCollection::set_at(&collection, 1, text("two")).unwrap();
    ItemCollection::remove_at(&collection, 0).unwrap();
    ItemCollection::clear(&collection);
    assert_eq!(
        take_events(),
        vec![
            (CollectionChange::ItemChanged, 1),
            (CollectionChange::ItemRemoved, 0),
            (CollectionChange::Reset, 0)
        ]
    );

    drop(collection);
    assert_eq!(live_objects(), baseline);
}

#[test]
fn item_collection_drain_releases_items() {
    let baseline = live_objects();
    let collection = ItemCollection::create();
    let brush = SolidColorBrush::create();
    ItemCollection::append(&collection, Value::Object(brush));
    assert_eq!(live_objects(), baseline + 2);

    drop(collection);
    assert_eq!(live_objects(), baseline);
}

// REVIEW WR-03: a displaced value is dropped after the items borrow ends, so a Foreign release
// callback that re-enters the vector sees the post-mutation state instead of a borrow panic.

#[test]
fn set_at_drops_displaced_foreign_after_borrow_release() {
    let vector = vector_target();
    vector.append(foreign());
    vector.append(text("sentinel"));
    RELEASE_REMOVES_LAST.with(|r| r.set(true));

    vector.set_at(0, text("replacement")).unwrap();

    assert_released(1, 2);
    assert_eq!(vector.size(), 1);
    assert_eq!(vector.get_at(0).unwrap(), text("replacement"));
}

#[test]
fn remove_at_drops_displaced_foreign_after_borrow_release() {
    let vector = vector_target();
    vector.append(foreign());
    vector.append(text("sentinel"));
    RELEASE_REMOVES_LAST.with(|r| r.set(true));

    vector.remove_at(0).unwrap();

    assert_released(1, 1);
    assert_eq!(vector.size(), 0);
}

#[test]
fn remove_at_end_drops_displaced_foreign_after_borrow_release() {
    let vector = vector_target();
    vector.append(text("sentinel"));
    vector.append(foreign());
    RELEASE_REMOVES_LAST.with(|r| r.set(true));

    vector.remove_at_end().unwrap();

    assert_released(1, 1);
    assert_eq!(vector.size(), 0);
}

#[test]
fn clear_drops_displaced_foreign_after_borrow_release() {
    let vector = vector_target();
    vector.append(foreign());
    vector.append(text("sentinel"));

    vector.clear();

    assert_released(1, 0);
    assert_eq!(vector.size(), 0);
}

#[test]
fn replace_all_drops_displaced_foreign_after_borrow_release() {
    let vector = vector_target();
    vector.append(foreign());
    RELEASE_REMOVES_LAST.with(|r| r.set(true));

    vector.replace_all(vec![text("a"), text("sentinel")]);

    assert_released(1, 2);
    assert_eq!(vector.size(), 1);
    assert_eq!(vector.get_at(0).unwrap(), text("a"));
}

// `remove` compares by identity, so the caller's comparand keeps the Foreign alive through
// the removal; the release runs when the comparand drops, with no borrow held.
#[test]
fn remove_displaced_foreign_does_not_borrow_panic() {
    let vector = vector_target();
    let value = foreign();
    vector.append(value.clone());

    assert!(vector.remove(&value));
    assert_eq!(RELEASES.with(|r| r.get()), 0);
    drop(value);

    assert_released(1, 0);
}

#[test]
fn displaced_foreign_release_runs_before_vector_changed_dispatch() {
    let vector = vector_target();
    vector.append(foreign());
    vector.add_vector_changed(record_observer_order, ptr::null_mut());

    vector.remove_at(0).unwrap();

    assert_released(1, 0);
    assert_eq!(take_order(), vec!["release", "observer"]);
    assert_eq!(take_events(), vec![(CollectionChange::ItemRemoved, 0)]);
}

// REVIEW CR-01: a release callback that mutates the vector must have its VectorChanged
// delivered after the outer mutation's, so an observer replaying events stays in sync.

/// Replays `events` against a mirror of `initial` items and returns the mirror's final length,
/// panicking when an event index is out of range for the mirror at that point.
fn replay_len(initial: u32, events: &[(CollectionChange, u32)]) -> u32 {
    let mut len = initial;
    for &(change, index) in events {
        match change {
            CollectionChange::ItemRemoved | CollectionChange::ItemChanged => {
                assert!(index < len, "{change:?}({index}) out of range for mirror len {len}");
                if change == CollectionChange::ItemRemoved {
                    len -= 1;
                }
            }
            CollectionChange::ItemInserted => {
                assert!(index <= len, "ItemInserted({index}) past mirror len {len}");
                len += 1;
            }
            CollectionChange::Reset => panic!("unexpected Reset"),
        }
    }
    len
}

#[test]
fn set_at_reentrant_release_events_arrive_in_mutation_order() {
    let vector = vector_target();
    vector.append(text("a"));
    vector.append(foreign());
    vector.add_vector_changed(record_observer_order, ptr::null_mut());
    RELEASE_REMOVES_LAST.with(|r| r.set(true));

    vector.set_at(1, text("replacement")).unwrap();

    assert_released(1, 2);
    let events = take_events();
    assert_eq!(
        events,
        vec![
            (CollectionChange::ItemChanged, 1),
            (CollectionChange::ItemRemoved, 1)
        ]
    );
    assert_eq!(replay_len(2, &events), vector.size());
}

#[test]
fn remove_at_reentrant_release_events_arrive_in_mutation_order() {
    let vector = vector_target();
    vector.append(foreign());
    vector.append(text("a"));
    vector.append(text("sentinel"));
    vector.add_vector_changed(record_observer_order, ptr::null_mut());
    RELEASE_REMOVES_LAST.with(|r| r.set(true));

    vector.remove_at(0).unwrap();

    assert_released(1, 2);
    let events = take_events();
    assert_eq!(
        events,
        vec![
            (CollectionChange::ItemRemoved, 0),
            (CollectionChange::ItemRemoved, 1)
        ]
    );
    assert_eq!(replay_len(3, &events), vector.size());
    assert_eq!(vector.get_at(0).unwrap(), text("a"));
}

#[test]
fn remove_at_end_reentrant_release_events_arrive_in_mutation_order() {
    let vector = vector_target();
    vector.append(text("sentinel"));
    vector.append(foreign());
    vector.add_vector_changed(record_observer_order, ptr::null_mut());
    RELEASE_REMOVES_LAST.with(|r| r.set(true));

    vector.remove_at_end().unwrap();

    assert_released(1, 1);
    let events = take_events();
    assert_eq!(
        events,
        vec![
            (CollectionChange::ItemRemoved, 1),
            (CollectionChange::ItemRemoved, 0)
        ]
    );
    assert_eq!(replay_len(2, &events), vector.size());
}

#[test]
fn replace_all_reentrant_release_reset_arrives_first() {
    let vector = vector_target();
    vector.append(foreign());
    vector.add_vector_changed(record_observer_order, ptr::null_mut());
    RELEASE_REMOVES_LAST.with(|r| r.set(true));

    vector.replace_all(vec![text("a"), text("sentinel")]);

    assert_released(1, 2);
    assert_eq!(
        take_events(),
        vec![(CollectionChange::Reset, 0), (CollectionChange::ItemRemoved, 1)]
    );
}

#[test]
fn removing_last_object_with_foreign_release_reenters_vector() {
    let baseline = live_objects();
    let vector = vector_target();
    vector.append(foreign_backed_brush());
    vector.append(foreign_backed_brush());
    vector.append(text("sentinel"));
    RELEASE_REMOVES_LAST.with(|r| r.set(true));

    vector.remove_at(0).unwrap();
    assert_released(1, 2);
    assert_eq!(vector.size(), 1);

    reset_release();
    RELEASE_REMOVES_LAST.with(|r| r.set(false));
    vector.set_at(0, text("replacement")).unwrap();
    assert_released(1, 1);

    assert_eq!(live_objects(), baseline);
}

#[test]
fn clear_last_objects_with_foreign_release_reenters_vector() {
    let baseline = live_objects();
    let vector = vector_target();
    vector.append(foreign_backed_brush());
    vector.append(foreign_backed_brush());

    vector.clear();

    assert_released(2, 0);
    assert_eq!(live_objects(), baseline);
}

#[test]
fn dependency_object_collection_removal_of_foreign_backed_object_does_not_panic() {
    reset();
    let baseline = live_objects();
    let collection = DependencyObjectCollection::create();
    CURRENT_COLLECTION.with(|c| *c.borrow_mut() = Some(collection.clone()));
    RELEASE_TARGET.with(|t| t.set(TARGET_DO_COLLECTION));
    for _ in 0..3 {
        DependencyObjectCollection::append(&collection, foreign_backed_brush()).unwrap();
    }

    let plain = Value::Object(SolidColorBrush::create());
    DependencyObjectCollection::set_at(&collection, 0, plain).unwrap();
    assert_released(1, 3);

    reset_release();
    DependencyObjectCollection::remove_at(&collection, 1).unwrap();
    assert_released(1, 2);

    reset_release();
    DependencyObjectCollection::clear(&collection);
    assert_released(1, 0);

    CURRENT_COLLECTION.with(|c| *c.borrow_mut() = None);
    drop(collection);
    assert_eq!(live_objects(), baseline);
}

#[test]
fn item_collection_replace_all_drops_displaced_foreign_after_borrow_release() {
    reset();
    let baseline = live_objects();
    let collection = ItemCollection::create();
    CURRENT_COLLECTION.with(|c| *c.borrow_mut() = Some(collection.clone()));
    RELEASE_TARGET.with(|t| t.set(TARGET_ITEM_COLLECTION));
    ItemCollection::append(&collection, foreign());
    ItemCollection::append(&collection, foreign_backed_brush());
    RELEASE_REMOVES_LAST.with(|r| r.set(true));

    ItemCollection::replace_all(&collection, vec![text("a"), text("s1"), text("s2")]);

    // Each release re-enters and removes one sentinel: the first sees 3 items, the second 2.
    assert_released(2, 2);
    assert_eq!(ItemCollection::size(&collection), 1);
    assert_eq!(ItemCollection::get_at(&collection, 0).unwrap(), text("a"));

    CURRENT_COLLECTION.with(|c| *c.borrow_mut() = None);
    drop(collection);
    assert_eq!(live_objects(), baseline);
}

// ---------------------------------------------------------------------------------------------
// Group header containers (CTRL-02, gap G10).
//
// Port of:
//   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewBaseHeaderItem_Partial.cpp
//   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewBaseHeaderItemAutomationPeer_Partial.cpp
//   winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml:9413-9481

mod support;

#[test]
fn list_view_header_item_gets_default_style_and_peer() {
    use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};
    use uno_element::selectors::grid_view_header_item::GridViewHeaderItem;
    use uno_element::selectors::list_view_base_header_item::ListViewBaseHeaderItem;
    use uno_element::selectors::list_view_header_item::ListViewHeaderItem;
    use uno_element::{Control, Grid, activate};
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::{PROP_CONTENTCONTROL_CONTENT, PROP_CONTROL_PADDING, TYPE_LISTVIEWHEADERITEM};
    use uno_props::StructValue;
    use uno_types::{SizeF, Thickness};

    // Activation by name resolves the registered vtable.
    let activated = activate("Microsoft.UI.Xaml.Controls.ListViewHeaderItem").expect("activatable");
    assert_eq!(activated.type_index().0, TYPE_LISTVIEWHEADERITEM);

    let root = support::TestRoot::new(SizeF { width: 300.0, height: 200.0 }, 1.0);
    let grid = Grid::create();
    let header = ListViewHeaderItem::create();
    header.set_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT), text("Group A")).expect("Content");
    let grid_header = GridViewHeaderItem::create();
    support::append_child(&grid, &header);
    support::append_child(&grid, &grid_header);
    root.set_content(&grid);
    root.layout().expect("layout");

    // generic.xaml:9447-9481: the StackPanel template with a named ContentPresenter, and the
    // style's Padding setter.
    for item in [&header, &grid_header] {
        assert!(Control::template_root(item).is_some(), "the default style applied a template");
        assert!(Control::get_template_child(item, "ContentPresenter").is_some());
        assert_eq!(
            item.get_value(PropertyIndex(PROP_CONTROL_PADDING)),
            Value::Struct(StructValue::Thickness(Thickness { left: 12.0, top: 8.0, right: 12.0, bottom: 0.0 })),
        );
    }

    // OnCreateAutomationPeer: the per-type peer over ListViewBaseHeaderItemAutomationPeer.
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&header).expect("peer");
    assert_eq!(AutomationPeer::get_class_name(&peer).expect("class"), "ListViewHeaderItem");
    assert_eq!(AutomationPeer::get_automation_control_type(&peer).expect("type"), 26, "Group");
    assert_eq!(AutomationPeer::get_level(&peer).expect("level"), 1, "headers are level 1");
    assert!(AutomationPeer::get_children(&peer).expect("children").is_empty(), "no parent ListViewBase");
    let grid_peer = FrameworkElementAutomationPeer::create_peer_for_element(&grid_header).expect("peer");
    assert_eq!(AutomationPeer::get_class_name(&grid_peer).expect("class"), "GridViewHeaderItem");

    // SetParent/GetParent hold the owning ListViewBase weakly.
    let owner = uno_element::selectors::list_view::ListView::create();
    ListViewBaseHeaderItem::set_parent(&header, Some(&owner));
    assert!(ListViewBaseHeaderItem::parent(&header).is_some_and(|parent| parent.ptr_eq(&owner)));
    drop(owner);
    assert!(ListViewBaseHeaderItem::parent(&header).is_none(), "the parent is held weakly");
}

// ---------------------------------------------------------------------------------------------
// GroupStyleSelector (CTRL-02, gap G10).
//
// Port of:
//   winui@14364e6c src/dxaml/xcp/dxaml/lib/GroupStyleSelector_Partial.h
//   winui@14364e6c src/dxaml/xcp/dxaml/lib/ItemsControl_Partial.cpp (GetGroupStyle :1967-2023)

/// Selects the style stored in the selector's context for level 1 of the group `"g"`, and
/// nothing otherwise.
fn select_level_one_group_style(
    selector: &DependencyObject,
    group: &Value,
    level: u32,
) -> Option<Strong<DependencyObject>> {
    if level != 1 || *group != text("g") {
        return None;
    }
    uno_element::GroupStyleSelector::ctx(selector)?
        .downcast_ref::<Strong<DependencyObject>>()
        .cloned()
}

static TEST_GROUP_STYLE_SELECTOR_OVERRIDES: uno_element::GroupStyleSelectorOverrides =
    uno_element::GroupStyleSelectorOverrides { select_group_style_core: Some(select_level_one_group_style) };

static TEST_GROUP_STYLE_SELECTOR_VTABLE: uno_props::ClassVTable = uno_props::ClassVTable {
    type_index: uno_meta::metadata_api::TypeIndex(uno_meta::tables::TYPE_GROUPSTYLESELECTOR),
    base: Some(uno_element::GroupStyleSelector::class_vtable()),
    overrides: Some(&TEST_GROUP_STYLE_SELECTOR_OVERRIDES),
    ..uno_props::ClassVTable::EMPTY
};

#[test]
fn group_style_selector_chooses_style_per_level() {
    use uno_element::{GroupStyle, GroupStyleSelector, ItemsControl};
    use uno_meta::metadata_api::TypeIndex;
    use uno_meta::tables::TYPE_GROUPSTYLESELECTOR;

    let control = ItemsControl::create();
    let level0 = GroupStyle::create();
    let level1 = GroupStyle::create();
    let selected = GroupStyle::create();
    let styles = ItemsControl::group_style(&control);
    DependencyObjectCollection::append(&styles, Value::Object(level0.clone())).expect("append");
    DependencyObjectCollection::append(&styles, Value::Object(level1.clone())).expect("append");
    let group = text("g");

    // Without a selector: the GroupStyle collection rule (last entry for deeper levels).
    assert!(ItemsControl::get_group_style(&control, &group, 0).is_some_and(|s| s.ptr_eq(&level0)));
    assert!(ItemsControl::get_group_style(&control, &group, 1).is_some_and(|s| s.ptr_eq(&level1)));
    assert!(ItemsControl::get_group_style(&control, &group, 4).is_some_and(|s| s.ptr_eq(&level1)));

    // The base GroupStyleSelector selects nothing (SelectGroupStyleCoreImpl returns null).
    let base = GroupStyleSelector::create();
    assert!(GroupStyleSelector::select_group_style(&base, &group, 1).is_none());

    // With a selector: SelectGroupStyle(group, level) wins; a null result falls back to the
    // collection.
    let selector = GroupStyleSelector::create_derived(
        TypeIndex(TYPE_GROUPSTYLESELECTOR),
        &TEST_GROUP_STYLE_SELECTOR_VTABLE,
        Some(Rc::new(selected.clone())),
    );
    ItemsControl::set_group_style_selector(&control, Some(&selector)).expect("GroupStyleSelector");
    assert!(ItemsControl::get_group_style(&control, &group, 1).is_some_and(|s| s.ptr_eq(&selected)));
    assert!(ItemsControl::get_group_style(&control, &group, 0).is_some_and(|s| s.ptr_eq(&level0)));
    assert!(ItemsControl::get_group_style(&control, &text("h"), 1).is_some_and(|s| s.ptr_eq(&level1)));

    ItemsControl::set_group_style_selector(&control, None).expect("clear");
    assert!(ItemsControl::get_group_style(&control, &group, 1).is_some_and(|s| s.ptr_eq(&level1)));
}

#[test]
fn grouped_list_view_realizes_a_header_per_group() {
    use uno_element::selectors::collection_view_source::CollectionViewSource;
    use uno_element::selectors::grid_view::GridView;
    use uno_element::selectors::grid_view_item::GridViewItem;
    use uno_element::selectors::list_view::ListView;
    use uno_element::selectors::list_view_item::ListViewItem;
    use uno_element::{ContentControl, GroupStyle, ItemsControl, ModernCollectionBasePanel as Panel, UIElement};
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::{
        PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_GRIDVIEWHEADERITEM, TYPE_LISTVIEWHEADERITEM,
    };
    use uno_types::SizeF;

    for (list, expected) in [
        (ListView::create(), TYPE_LISTVIEWHEADERITEM),
        (GridView::create(), TYPE_GRIDVIEWHEADERITEM),
    ] {
        let source = ItemCollection::create();
        let mut groups = Vec::new();
        for items in [vec!["Apple", "Pear"], vec![], vec!["Rice"]] {
            let group = ItemCollection::create();
            for item in items {
                // Without the catalog's Fluent theme, default item containers can measure
                // zero. Give both layouts real rows so overlap would fail this test.
                let row = if expected == TYPE_LISTVIEWHEADERITEM {
                    ListViewItem::create()
                } else {
                    GridViewItem::create()
                };
                ContentControl::set_content(&row, text(item)).expect("item");
                row.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(60.0)).expect("width");
                row.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(30.0)).expect("height");
                ItemCollection::append(&group, Value::Object(row));
            }
            ItemCollection::append(&source, Value::Object(group.clone()));
            groups.push(Value::Object(group));
        }
        let cvs = CollectionViewSource::create();
        CollectionViewSource::set_is_source_grouped(&cvs, true).expect("grouped");
        CollectionViewSource::set_source(&cvs, Value::Object(source.clone())).expect("source");
        let style = GroupStyle::create();
        GroupStyle::set_hides_if_empty(&style, false).expect("show empty groups");
        DependencyObjectCollection::append(&ItemsControl::group_style(&list), Value::Object(style.clone())).expect("style");
        ItemsControl::set_items_source(&list, Value::Object(cvs)).expect("view");
        let root = support::TestRoot::new(SizeF { width: 400.0, height: 600.0 }, 1.0);
        root.set_content(&list);
        let settle = || {
            for _ in 0..4 {
                root.layout().expect("layout");
                root.pump();
            }
        };
        settle();
        let panel = ItemsControl::items_panel_root(&list).expect("panel");
        let mut bottom = 0.0;
        for (index, group) in groups.iter().enumerate() {
            let header = Panel::header_from_index(&panel, index as i32).expect("header");
            assert_eq!(header.type_index().0, expected);
            assert_eq!(ContentControl::content(&header), *group);
            assert_eq!(Panel::index_from_header(&panel, &header, false), index as i32);
            assert!(Panel::header_from_group(&panel, group).expect("mapping").ptr_eq(&header));
            let slot = UIElement::layout_slot(&header).expect("header slot");
            assert!(slot.height > 0.0 && slot.y >= bottom, "{slot:?} after {bottom}");
            bottom = slot.y + slot.height;
            let (first, count) = Panel::get_group_information_from_group_index(&panel, index as i32);
            for i in first..first + count {
                let item = Panel::container_from_index(&panel, i).expect("container");
                assert!(Panel::group_header_container_from_item_container(&panel, &item).expect("owner").ptr_eq(&header));
                let item_slot = UIElement::layout_slot(&item).expect("item slot");
                assert_eq!(item_slot.height, 30.0);
                assert!(item_slot.y >= slot.y + slot.height, "{item_slot:?} below {slot:?}");
                if expected == TYPE_GRIDVIEWHEADERITEM {
                    assert_eq!(item_slot.x, (i - first) as f32 * 60.0, "each group starts a new row");
                } else {
                    assert!(item_slot.y >= bottom, "stacked items do not overlap");
                }
                bottom = bottom.max(item_slot.y + item_slot.height);
            }
        }
        assert!(Panel::header_from_index(&panel, -1).is_none());
        assert!(Panel::header_from_index(&panel, 3).is_none());
        ItemCollection::append(&source, Value::Object(ItemCollection::create()));
        settle();
        assert!(Panel::header_from_index(&panel, 3).is_some(), "trailing empty group");
        GroupStyle::set_hides_if_empty(&style, true).expect("hide empty groups");
        UIElement::invalidate_measure(&panel);
        settle();
        assert!(Panel::header_from_index(&panel, 1).is_none());
        assert!(Panel::header_from_index(&panel, 3).is_none());
        let header = Panel::header_from_index(&panel, 2).expect("second visible group");
        assert_eq!(Panel::group_from_header(&panel, &header), groups[2]);
        assert_eq!(Panel::index_from_header(&panel, &header, true), 1);
        assert_eq!(Panel::index_from_header(&panel, &header, false), 2);

        ItemCollection::clear(&source);
        ItemCollection::append(&source, Value::Object(ItemCollection::create()));
        settle();
        assert_eq!(Panel::index_from_header(&panel, &header, false), -1);
        assert!(Panel::header_from_index(&panel, 0).is_none());
        GroupStyle::set_hides_if_empty(&style, false).expect("show the only group");
        UIElement::invalidate_measure(&panel);
        settle();
        let only_header = Panel::header_from_index(&panel, 0).expect("header-only view");
        assert!(UIElement::layout_slot(&only_header).expect("slot").height > 0.0);
        assert_eq!(Panel::realized_container_count(&panel), 0);
    }
}
