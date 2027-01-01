//! The guard against handlers that start each other without an end (`uno_props::handler_nesting`,
//! OBJM-10): its edges, and the four places that call code of the app. The controls are in
//! `crates/uno-element/tests/app_faults.rs`.
//!
//! Every test that forces a stop begins with `runaway_`.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::hint::black_box;
use std::ptr::{null_mut, without_provenance_mut};
use std::time::{Duration, Instant};

use uno_base::Strong;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{EVENT_UIELEMENT_TAPPED, TYPE_UIELEMENT, VALUE_KIND_F64};
use uno_props::diagnostics::{DiagnosticKind, take_records};
use uno_props::events::{
    add_framework_handler_record, add_handler_record, raise_direct_event, raise_direct_event_to_framework,
};
use uno_props::handler_nesting::{HARD_LEVELS, MAX_NESTED_HANDLERS, deepest, set_reporter, stops};
use uno_props::{
    ChangedFn, ClassVTable, DependencyObject, DependencyProperty, EventIndex, PropertyChange,
    PropertyMetadata, RoutedEventArgs, Value,
};

const TAPPED: EventIndex = EventIndex(EVENT_UIELEMENT_TAPPED);
/// More calls than any stop lets through. A test that gets here does not end by itself.
const ENDLESS: u32 = 20_000;

thread_local! {
    static OBJECTS: RefCell<Vec<Strong<DependencyObject>>> = const { RefCell::new(Vec::new()) };
    static PROPERTY: Cell<PropertyIndex> = const { Cell::new(PropertyIndex(0)) };
    static CALLS: Cell<u32> = const { Cell::new(0) };
    static CALL_LIMIT: Cell<u32> = const { Cell::new(ENDLESS) };
    static LAST: Cell<u32> = const { Cell::new(0) };
    static BASE_HOOKS: Cell<u32> = const { Cell::new(0) };
    static LOG: RefCell<String> = const { RefCell::new(String::new()) };
    static REPORTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

// ---- helpers ----

static ELEMENT: ClassVTable = ClassVTable { type_index: TypeIndex(TYPE_UIELEMENT), ..ClassVTable::EMPTY };

fn keep_report(text: &str) -> bool {
    REPORTS.with_borrow_mut(|reports| reports.push(text.to_owned()));
    true
}

fn reports() -> usize {
    REPORTS.with_borrow(Vec::len)
}

/// `count` objects of one type of the app, with one number that reports its changes to `changed`.
fn objects(count: usize, class: &'static ClassVTable, changed: Option<ChangedFn>) {
    set_reporter(keep_report);
    let ty = if class.type_index.0 == TYPE_UIELEMENT {
        register_type("Test.Nesting.Thing", TypeIndex(TYPE_UIELEMENT)).expect("type")
    } else {
        class.type_index
    };
    let metadata = PropertyMetadata { default: Value::F64(0.0), create_default: None, changed };
    PROPERTY.set(DependencyProperty::register(ty, "Number", VALUE_KIND_F64, metadata, 0).expect("property"));
    OBJECTS.replace((0..count).map(|_| DependencyObject::with_type(ty, class)).collect());
}

fn object(index: usize) -> Strong<DependencyObject> {
    OBJECTS.with_borrow(|objects| objects[index].clone())
}

fn index_of(object: &DependencyObject) -> usize {
    OBJECTS.with_borrow(|objects| objects.iter().position(|o| std::ptr::eq(&**o, object)).expect("known"))
}

/// Writes a number that was never written before.
fn write(index: usize) {
    LAST.set(LAST.get() + 1);
    object(index).set_value(PROPERTY.get(), Value::F64(f64::from(LAST.get()))).expect("Number");
}

fn count_call() {
    CALLS.set(CALLS.get() + 1);
    assert!(CALLS.get() < CALL_LIMIT.get(), "{} calls: this does not end", CALLS.get());
}

fn ctx(index: usize) -> *mut c_void {
    without_provenance_mut(index)
}

fn observe(index: usize, callback: uno_props::PropertyChangedCallbackFn, context: usize) {
    object(index).register_property_changed_callback(PROPERTY.get(), callback, ctx(context));
}

/// Writes the object that `context` names.
extern "C" fn write_other(context: *mut c_void, _: *const DependencyObject, _: *const PropertyChange) {
    count_call();
    write(context.addr());
}

extern "C" fn write_other_twice(context: *mut c_void, _: *const DependencyObject, _: *const PropertyChange) {
    count_call();
    write(context.addr());
    write(context.addr());
}

/// Writes every object but the one that `context` names.
extern "C" fn write_all_others(context: *mut c_void, _: *const DependencyObject, _: *const PropertyChange) {
    count_call();
    let count = OBJECTS.with_borrow(Vec::len);
    for other in (0..count).filter(|other| *other != context.addr()) {
        write(other);
    }
}

fn log(entry: char) {
    LOG.with_borrow_mut(|log| log.push(entry));
}

extern "C" fn log_observer(context: *mut c_void, _: *const DependencyObject, _: *const PropertyChange) {
    log(char::from(u8::try_from(context.addr()).expect("letter")));
}

extern "C" fn log_handler(context: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    log(char::from(u8::try_from(context.addr()).expect("letter")));
}

fn raise(object: &DependencyObject) {
    raise_direct_event(object, TAPPED, &mut RoutedEventArgs::new());
}

/// Raises the event of its own sender again until it was called `context` times.
extern "C" fn nest(context: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    CALLS.set(CALLS.get() + 1);
    if (CALLS.get() as usize) < context.addr() {
        raise(sender);
    }
}

fn nested_handler(times: usize) -> Strong<DependencyObject> {
    set_reporter(keep_report);
    CALLS.set(0);
    let object = DependencyObject::new(&ELEMENT);
    add_handler_record(&object, TAPPED, nest, ctx(times), None, false);
    object
}

/// Raises the event of the next object.
extern "C" fn next_object(context: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    CALLS.set(CALLS.get() + 1);
    let next = OBJECTS.with_borrow(|objects| objects.get(context.addr() + 1).cloned());
    if let Some(next) = next {
        raise(&next);
    }
}

/// Raises the event of the first object of a chain of `length` handlers, each another one.
fn chain(length: usize) {
    set_reporter(keep_report);
    CALLS.set(0);
    let objects: Vec<_> = (0..length).map(|_| DependencyObject::new(&ELEMENT)).collect();
    for (index, object) in objects.iter().enumerate() {
        add_handler_record(object, TAPPED, next_object, ctx(index), None, false);
    }
    OBJECTS.replace(objects);
    raise(&object(0));
}

// ---- the limits ----

#[test]
fn two_hundred_and_fifty_nested_handlers_run() {
    raise(&nested_handler(MAX_NESTED_HANDLERS));
    assert_eq!((CALLS.get(), stops(), reports()), (250, 0, 0));
    assert_eq!(deepest().0, 250);
}

#[test]
fn runaway_at_the_next_handler_that_runs_already() {
    raise(&nested_handler(MAX_NESTED_HANDLERS + 1));
    assert_eq!((CALLS.get(), stops(), reports()), (250, 1, 1));
}

#[test]
fn a_chain_of_three_hundred_different_handlers_runs() {
    chain(MAX_NESTED_HANDLERS + HARD_LEVELS);
    assert_eq!((CALLS.get(), stops(), reports()), (300, 0, 0));
}

#[test]
fn runaway_at_the_hard_limit_of_different_handlers() {
    chain(MAX_NESTED_HANDLERS + HARD_LEVELS + 1);
    assert_eq!((CALLS.get(), stops(), reports()), (300, 1, 1));
}

#[test]
fn ten_thousand_handlers_one_after_the_other_stop_nothing() {
    let object = nested_handler(1);
    for _ in 0..10_000 {
        raise(&object);
    }
    assert_eq!((CALLS.get(), stops(), deepest().0), (10_000, 0, 1));
    // Every level is free again.
    raise(&nested_handler(MAX_NESTED_HANDLERS));
    assert_eq!((CALLS.get(), stops()), (250, 0));
}

#[test]
fn nobody_listens() {
    objects(1, &ELEMENT, None);
    raise(&object(0));
    write(0);
    assert_eq!((stops(), deepest()), (0, (0, 0)));
}

// ---- property changes ----

#[test]
fn runaway_observers_write_each_other() {
    objects(2, &ELEMENT, None);
    observe(0, write_other, 1);
    observe(1, write_other, 0);
    write(0);
    assert_eq!((stops(), reports()), (1, 1));
    assert!(CALLS.get() <= 300, "{} calls", CALLS.get());
    let records = take_records();
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].kind, DiagnosticKind::HandlersStopped);
    assert_eq!(records[0].property, Some(PROPERTY.get()));
    assert_eq!(records[0].key_or_path, "Thing.Number");
    // No write is refused: the last one of all is in the store.
    let last = Value::F64(f64::from(LAST.get()));
    assert!((0..2).any(|index| object(index).get_value(PROPERTY.get()) == last));
}

fn changed_writes_the_other(object: &DependencyObject, _: &PropertyChange) {
    count_call();
    write(1 - index_of(object));
}

#[test]
fn runaway_metadata_callbacks_write_each_other() {
    objects(2, &ELEMENT, Some(changed_writes_the_other));
    write(0);
    assert_eq!((stops(), reports()), (1, 1));
    assert!(CALLS.get() <= 300, "{} calls", CALLS.get());
}

fn built_in_hook(_: &DependencyObject, _: &PropertyChange) {
    BASE_HOOKS.set(BASE_HOOKS.get() + 1);
}

static BUILT_IN: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_UIELEMENT),
    on_property_changed: Some(built_in_hook),
    ..ClassVTable::EMPTY
};

fn app_hook(object: &DependencyObject, change: &PropertyChange) {
    count_call();
    built_in_hook(object, change);
    write(1 - index_of(object));
}

/// A class of the app over [`BUILT_IN`].
fn app_class(hook: Option<uno_props::class_vtable::PropertyChangedHookFn>) -> &'static ClassVTable {
    let ty = register_type("Test.Nesting.AppThing", TypeIndex(TYPE_UIELEMENT)).expect("type");
    Box::leak(Box::new(ClassVTable {
        type_index: ty,
        base: Some(&BUILT_IN),
        on_property_changed: hook,
        ..ClassVTable::EMPTY
    }))
}

#[test]
fn runaway_hooks_of_a_class_of_the_app_write_each_other() {
    objects(2, app_class(Some(app_hook)), None);
    write(0);
    assert_eq!((stops(), reports()), (1, 1));
    assert!(CALLS.get() <= 300, "{} calls", CALLS.get());
    // The built-in class heard of every change, also of the one that the app did not hear of.
    assert_eq!(BASE_HOOKS.get(), LAST.get());
    assert_eq!(LAST.get(), CALLS.get() + 1);
}

fn built_in_hook_that_nests(object: &DependencyObject, _: &PropertyChange) {
    CALLS.set(CALLS.get() + 1);
    if CALLS.get() < 400 {
        write(index_of(object));
    }
}

#[test]
fn the_hook_of_a_built_in_class_is_never_refused() {
    static NESTS: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_UIELEMENT),
        on_property_changed: Some(built_in_hook_that_nests),
        ..ClassVTable::EMPTY
    };
    // The object has a type of the app, but the hook is the one of the built-in class.
    objects(1, &NESTS, None);
    write(0);
    assert_eq!((CALLS.get(), stops(), deepest().0), (400, 0, 0));
}

#[test]
fn a_class_of_the_app_without_a_hook_has_the_one_of_its_base() {
    objects(1, app_class(None), None);
    write(0);
    assert_eq!((BASE_HOOKS.get(), stops(), deepest().0), (1, 0, 0));
}

// ---- the time of a stop ----

#[test]
fn runaway_two_writes_in_each_handler() {
    objects(2, &ELEMENT, None);
    CALL_LIMIT.set(10_000);
    observe(0, write_other_twice, 1);
    observe(1, write_other_twice, 0);
    let start = Instant::now();
    write(0);
    println!("two writes: {} calls in {:?}", CALLS.get(), start.elapsed());
    assert!(CALLS.get() < 1_000, "{} calls", CALLS.get());
    assert!(start.elapsed() < Duration::from_secs(1), "{:?}", start.elapsed());
    assert_eq!((stops(), reports()), (1, 1));
}

#[test]
fn runaway_twelve_handlers_that_all_write_each_other() {
    objects(12, &ELEMENT, None);
    for index in 0..12 {
        observe(index, write_all_others, index);
    }
    let start = Instant::now();
    write(0);
    println!("twelve handlers: {} calls in {:?}", CALLS.get(), start.elapsed());
    assert!(start.elapsed() < Duration::from_secs(2), "{:?}", start.elapsed());
    assert_eq!((stops(), reports()), (1, 1));
}

// ---- who is called after a stop ----

/// Starts the endless pair 0 and 1, and then writes object 2, which is no part of it.
extern "C" fn click(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    write(0);
    assert_eq!((stops(), reports()), (1, 0), "the app hears of it when its handler has returned");
    write(2);
}

#[test]
fn runaway_inside_a_click() {
    objects(3, &ELEMENT, None);
    observe(0, write_other, 1);
    observe(1, write_other, 0);
    observe(2, log_observer, usize::from(b'x'));
    let button = DependencyObject::new(&ELEMENT);
    add_handler_record(&button, TAPPED, click, null_mut(), None, false);
    raise(&button);
    assert_eq!(LOG.take(), "x");
    assert_eq!((stops(), reports()), (1, 1));
}

#[test]
fn runaway_keeps_the_order_of_the_others() {
    let object = nested_handler(usize::MAX);
    add_handler_record(&object, TAPPED, log_handler, ctx(usize::from(b'b')), None, false);
    add_handler_record(&object, TAPPED, log_handler, ctx(usize::from(b'c')), None, false);
    raise(&object);
    // 250 times the handler that nests, and once more the event without it.
    assert_eq!(CALLS.get(), 250);
    assert_eq!(LOG.take(), "bc".repeat(251));
}

/// Raises the event of object 1 again until `context` of these handlers run, and writes object 0
/// in the last one. An event needs less of the stack than a write, so that the levels are reached
/// before the bytes in a debug build too.
extern "C" fn nest_and_write(context: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    LAST.set(LAST.get() + 1);
    if (LAST.get() as usize) < context.addr() {
        raise(sender);
    } else {
        write(0);
    }
}

/// Starts handlers up to level 250; the write in the last one calls this observer again.
extern "C" fn observe_again_at_level_251(_: *mut c_void, _: *const DependencyObject, _: *const PropertyChange) {
    CALLS.set(CALLS.get() + 1);
    if CALLS.get() == 1 {
        LAST.set(0);
        raise(&object(1));
    }
}

fn two_objects_with_handlers_up_to_level_250() {
    objects(2, &ELEMENT, None);
    CALLS.set(0);
    let others = MAX_NESTED_HANDLERS - 1;
    add_handler_record(&object(1), TAPPED, nest_and_write, ctx(others), None, false);
}

#[test]
fn a_listener_of_the_port_is_called_at_level_251() {
    set_reporter(keep_report);
    let tapped = DependencyObject::new(&ELEMENT);
    add_framework_handler_record(&tapped, TAPPED, nest, ctx(251), None, false);
    raise(&tapped);
    assert_eq!((CALLS.get(), stops(), deepest().0), (251, 0, 251));

    two_objects_with_handlers_up_to_level_250();
    object(0).register_framework_callback(PROPERTY.get(), observe_again_at_level_251, null_mut());
    write(0);
    assert_eq!((CALLS.get(), stops(), deepest().0), (2, 0, 251));
}

#[test]
fn runaway_the_same_listener_of_the_app_is_refused() {
    raise(&nested_handler(251));
    assert_eq!((CALLS.get(), stops()), (250, 1));

    two_objects_with_handlers_up_to_level_250();
    observe(0, observe_again_at_level_251, 0);
    write(0);
    assert_eq!((CALLS.get(), stops(), deepest().0), (1, 2, 250));
}

#[test]
fn runaway_a_listener_of_the_port_ends_at_the_hard_limit() {
    set_reporter(keep_report);
    let object = DependencyObject::new(&ELEMENT);
    add_framework_handler_record(&object, TAPPED, nest, ctx(usize::MAX), None, false);
    raise(&object);
    assert_eq!((CALLS.get(), stops(), reports()), (300, 1, 1));
}

// ---- the report ----

#[test]
fn runaway_twice_gives_two_reports() {
    for expected in 1..=2 {
        raise(&nested_handler(usize::MAX));
        assert_eq!((stops() as usize, reports()), (expected, expected));
    }
}

fn report_that_loops(text: &str) -> bool {
    REPORTS.with_borrow_mut(|reports| reports.push(text.to_owned()));
    raise(&object(0));
    false
}

#[test]
fn runaway_report_that_loops_itself_is_called_once() {
    let object = nested_handler(usize::MAX);
    OBJECTS.replace(vec![object.clone()]);
    set_reporter(report_that_loops);
    raise(&object);
    // The stop inside the report is recorded and not reported.
    assert_eq!((stops(), reports(), take_records().len()), (2, 1, 2));
}

/// Calls `then` with `bytes` more of the stack in use.
#[inline(never)]
fn with_stack(bytes: usize, then: &dyn Fn()) {
    let buffer = [0_u8; 4096];
    black_box(&buffer);
    if bytes > buffer.len() {
        with_stack(bytes - buffer.len(), then);
    } else {
        then();
    }
    black_box(&buffer);
}

#[test]
fn runaway_too_deep_for_any_handler_is_reported_by_the_next_one() {
    let object = nested_handler(1);
    with_stack(800 * 1024, &|| {
        raise(&object);
        raise(&object);
    });
    assert_eq!((CALLS.get(), stops(), reports()), (0, 1, 0));
    raise(&object);
    assert_eq!((CALLS.get(), stops(), reports()), (1, 1, 1));
}

#[test]
fn runaway_while_the_thread_ends() {
    /// Raises the event of its object when the thread drops it.
    struct AtThreadEnd(Strong<DependencyObject>);
    impl Drop for AtThreadEnd {
        fn drop(&mut self) {
            CALLS.set(0);
            raise(&self.0);
            assert_eq!((CALLS.get(), stops()), (250, 1));
        }
    }
    thread_local! {
        static LAST_OBJECT: RefCell<Option<AtThreadEnd>> = const { RefCell::new(None) };
    }
    std::thread::spawn(|| {
        // What is used last is dropped first, so the names of the types and the list of records are
        // gone before the object.
        LAST_OBJECT.set(None);
        let ty = register_type("Test.Nesting.Last", TypeIndex(TYPE_UIELEMENT)).expect("type");
        let object = DependencyObject::with_type(ty, &ELEMENT);
        add_handler_record(&object, TAPPED, nest, ctx(usize::MAX), None, false);
        LAST_OBJECT.set(Some(AtThreadEnd(object)));
        assert!(take_records().is_empty());
    })
    .join()
    .expect("no panic");
}

#[test]
fn an_event_for_the_port_only() {
    let object = DependencyObject::new(&ELEMENT);
    for letter in "aBcD".chars() {
        let add = if letter.is_uppercase() { add_framework_handler_record } else { add_handler_record };
        add(&object, TAPPED, log_handler, ctx(letter as usize), None, false);
    }
    raise(&object);
    assert_eq!(LOG.take(), "aBcD", "the order in which they were added");
    raise_direct_event_to_framework(&object, TAPPED, &mut RoutedEventArgs::new());
    assert_eq!(LOG.take(), "BD");
}
