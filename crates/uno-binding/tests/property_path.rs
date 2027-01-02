//! WinUI property path grammar and path listeners (BIND-01 path half, BIND-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPathParser.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPath.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/BinderTests/Given_BindingPath.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/BinderTests/Given_Binder.Indexer.cs

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::ptr;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_CANVAS_LEFT, PROP_FRAMEWORKELEMENT_DATACONTEXT, TYPE_CANVAS, TYPE_DEPENDENCYOBJECT,
    TYPE_FRAMEWORKELEMENT, TYPE_GRID,
};
use uno_props::{
    ClassVTable, CollectionChange, CollectionSource, DependencyObject, Value, VectorChangedFn,
    handler_nesting,
};

use uno_binding::property_path_parser::{PathParseErrorKind, PathStep, parse};
use uno_binding::{
    BindableObject, BindingSource, ExternalObjectReference, IndexKey, PropertyChangeFn,
    PropertyPathListener, SourceError,
};

fn property(name: &str) -> PathStep {
    PathStep::Property { name: Rc::from(name) }
}

fn attached(owner: TypeIndex, name: &str) -> PathStep {
    PathStep::AttachedProperty { owner, name: Rc::from(name) }
}

fn string_indexer(key: &str) -> PathStep {
    PathStep::StringIndexer(Rc::from(key))
}

// --- Ported Given_BindingPath parse rows ----------------------------------------------------

#[test]
fn when_parse_simple_property() {
    let steps = parse("hello_world").unwrap();
    assert_eq!(steps.as_slice(), &[property("hello_world")]);
}

#[test]
fn when_parse_simple_properties() {
    let steps = parse("hello.world.bonjour.le.monde").unwrap();
    assert_eq!(
        steps.as_slice(),
        &[
            property("hello"),
            property("world"),
            property("bonjour"),
            property("le"),
            property("monde"),
        ]
    );
}

#[test]
fn when_parse_attached_property() {
    let steps = parse("(Grid.Column)").unwrap();
    assert_eq!(
        steps.as_slice(),
        &[attached(TypeIndex(TYPE_GRID), "Column")]
    );
}

#[test]
fn when_parse_indexer() {
    let steps = parse("[hello_world]").unwrap();
    assert_eq!(steps.as_slice(), &[string_indexer("hello_world")]);
}

#[test]
fn when_parse_indexers() {
    let steps = parse("[hello][world][bonjour][le][monde]").unwrap();
    assert_eq!(
        steps.as_slice(),
        &[
            string_indexer("hello"),
            string_indexer("world"),
            string_indexer("bonjour"),
            string_indexer("le"),
            string_indexer("monde"),
        ]
    );
}

#[test]
fn when_parse_complex_path() {
    // Uno's row spells the attached step `(bonjour:le.monde)` directly after the indexer; WinUI's
    // grammar requires a '.' before an attached step and uses `(Owner.Property)`, so the ported
    // path is `hello[world].(Grid.Row).value` (D-09).
    let steps = parse("hello[world].(Grid.Row).value").unwrap();
    assert_eq!(
        steps.as_slice(),
        &[
            property("hello"),
            string_indexer("world"),
            attached(TypeIndex(TYPE_GRID), "Row"),
            property("value"),
        ]
    );
}

// --- Grammar shapes -------------------------------------------------------------------------

#[test]
fn attached_property_carries_owner_and_name() {
    let steps = parse("(Canvas.Left)").unwrap();
    assert_eq!(
        steps.as_slice(),
        &[attached(TypeIndex(TYPE_CANVAS), "Left")]
    );
}

#[test]
fn attached_property_mixed_with_property_and_int_indexer() {
    let steps = parse("(Grid.Row).X[2]").unwrap();
    assert_eq!(
        steps.as_slice(),
        &[
            attached(TypeIndex(TYPE_GRID), "Row"),
            property("X"),
            PathStep::IntIndexer(2),
        ]
    );
}

#[test]
fn int_indexer_step() {
    let steps = parse("Items[3]").unwrap();
    assert_eq!(
        steps.as_slice(),
        &[property("Items"), PathStep::IntIndexer(3)]
    );
}

#[test]
fn string_indexer_step() {
    let steps = parse("Map[key]").unwrap();
    assert_eq!(steps.as_slice(), &[property("Map"), string_indexer("key")]);
}

#[test]
fn quoted_string_indexer_step() {
    let steps = parse("Map[\"key\"]").unwrap();
    assert_eq!(steps.as_slice(), &[property("Map"), string_indexer("key")]);
}

#[test]
fn chained_int_indexers() {
    let steps = parse("Nested[0][1]").unwrap();
    assert_eq!(
        steps.as_slice(),
        &[
            property("Nested"),
            PathStep::IntIndexer(0),
            PathStep::IntIndexer(1),
        ]
    );
}

#[test]
fn empty_indexer_is_numeric_zero_like_winui() {
    // WinUI's `IsNumericIndex("")` is true and `_wtoi("")` is 0.
    let steps = parse("Items[]").unwrap();
    assert_eq!(steps.as_slice(), &[property("Items"), PathStep::IntIndexer(0)]);
}

// --- Malformed input: typed errors with offsets, never a panic ------------------------------

fn parse_error(path: &str) -> (PathParseErrorKind, usize) {
    let error = parse(path).expect_err("malformed path must be rejected");
    (error.kind, error.offset)
}

#[test]
fn rejects_empty_path() {
    assert_eq!(parse_error(""), (PathParseErrorKind::EmptyPath, 0));
}

#[test]
fn rejects_trailing_dot() {
    assert_eq!(
        parse_error("A."),
        (PathParseErrorKind::MissingPropertyAfterDot, 2)
    );
}

#[test]
fn rejects_leading_dot() {
    assert_eq!(
        parse_error(".A"),
        (PathParseErrorKind::MissingPropertyAfterDot, 0)
    );
}

#[test]
fn rejects_double_dot() {
    assert_eq!(
        parse_error("A..B"),
        (PathParseErrorKind::MissingPropertyAfterDot, 2)
    );
}

#[test]
fn rejects_unclosed_indexer() {
    assert_eq!(
        parse_error("A["),
        (PathParseErrorKind::UnclosedIndexer, 1)
    );
}

#[test]
fn rejects_unclosed_attached_property() {
    assert_eq!(
        parse_error("(Unclosed"),
        (PathParseErrorKind::UnclosedAttachedProperty, 0)
    );
}

#[test]
fn rejects_stray_closing_bracket() {
    assert_eq!(
        parse_error("A]B"),
        (PathParseErrorKind::UnexpectedCharacter, 1)
    );
}

#[test]
fn rejects_unknown_attached_owner() {
    assert_eq!(
        parse_error("(NoSuchOwner.Left)"),
        (PathParseErrorKind::UnknownOwnerType, 1)
    );
}

#[test]
fn rejects_unknown_attached_property() {
    assert_eq!(
        parse_error("(Grid.NotAProperty)"),
        (PathParseErrorKind::UnknownAttachedProperty, 1)
    );
}

#[test]
fn rejects_missing_property_after_dot_indexer() {
    assert_eq!(
        parse_error("A.[0]"),
        (PathParseErrorKind::MissingPropertyAfterDot, 2)
    );
}

#[test]
fn whitespace_inside_attached_parens_is_not_trimmed() {
    // WinUI hands the raw text inside the parentheses to the metadata lookup; no trimming.
    assert_eq!(
        parse_error("( Canvas.Left )"),
        (PathParseErrorKind::UnknownOwnerType, 1)
    );
}

// --- Listener test support ------------------------------------------------------------------

thread_local! {
    static DELIVERED: RefCell<Vec<Option<Value>>> = const { RefCell::new(Vec::new()) };
    static REENTRANT_NODE: RefCell<Option<Rc<Node>>> = const { RefCell::new(None) };
    static REENTRANT_DONE: Cell<bool> = const { Cell::new(false) };
}

fn record_callback(_ctx: *mut c_void, value: Option<&Value>) {
    DELIVERED.with(|delivered| delivered.borrow_mut().push(value.cloned()));
}

fn reentrant_listener_callback(_ctx: *mut c_void, value: Option<&Value>) {
    record_callback(_ctx, value);
    if matches!(value, Some(Value::I32(1))) && !REENTRANT_DONE.with(Cell::get) {
        REENTRANT_DONE.with(|done| done.set(true));
        let node = REENTRANT_NODE.with(|slot| slot.borrow().clone());
        if let Some(node) = node {
            node.set_field("Value", Value::I32(2));
        }
    }
}

fn take_delivered() -> Vec<Option<Value>> {
    DELIVERED.with(|delivered| std::mem::take(&mut *delivered.borrow_mut()))
}

#[derive(Clone)]
struct Subscriber {
    token: u64,
    name: String,
    callback: PropertyChangeFn,
    ctx: *mut c_void,
}

/// A hand-written view-model node: named fields, child nodes and manual change notification.
#[derive(Default)]
struct Node {
    fields: RefCell<BTreeMap<String, Value>>,
    children: RefCell<BTreeMap<String, Rc<Node>>>,
    subscribers: RefCell<Vec<Subscriber>>,
    next_token: Cell<u64>,
}

impl Node {
    fn new() -> Rc<Self> {
        Rc::new(Node {
            next_token: Cell::new(1),
            ..Node::default()
        })
    }

    fn set_field(&self, name: &str, value: Value) {
        self.fields.borrow_mut().insert(name.to_string(), value);
        self.notify(name);
    }

    fn get_field(&self, name: &str) -> Option<Value> {
        self.fields.borrow().get(name).cloned()
    }

    fn set_child(&self, name: &str, child: Rc<Node>) {
        self.children.borrow_mut().insert(name.to_string(), child);
        self.notify(name);
    }

    fn clear_child(&self, name: &str) {
        self.children.borrow_mut().remove(name);
        self.notify(name);
    }

    fn notify(&self, name: &str) {
        let snapshot: Vec<Subscriber> = self
            .subscribers
            .borrow()
            .iter()
            .filter(|subscriber| subscriber.name == name)
            .cloned()
            .collect();
        for subscriber in snapshot {
            (subscriber.callback)(subscriber.ctx);
        }
    }
}

impl BindableObject for Node {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        if let Some(value) = self.fields.borrow().get(name) {
            return Ok(Some(value.clone()));
        }
        if let Some(child) = self.children.borrow().get(name) {
            return Ok(Some(Value::Object(ExternalObjectReference::wrap(child.clone()))));
        }
        Ok(None)
    }

    fn set(&self, name: &str, value: Value) -> Result<(), SourceError> {
        self.set_field(name, value);
        Ok(())
    }

    fn subscribe(&self, name: &str, callback: PropertyChangeFn, ctx: *mut c_void) -> u64 {
        let token = self.next_token.get();
        self.next_token.set(token + 1);
        self.subscribers.borrow_mut().push(Subscriber {
            token,
            name: name.to_string(),
            callback,
            ctx,
        });
        token
    }

    fn unsubscribe(&self, _name: &str, token: u64) {
        self.subscribers.borrow_mut().retain(|subscriber| subscriber.token != token);
    }
}

#[derive(Clone)]
struct CollectionObserver {
    token: u64,
    callback: VectorChangedFn,
    ctx: *mut c_void,
}

/// A hand-written view-model collection: indexed reads and `VectorChanged` notification.
#[derive(Default)]
struct CollectionVm {
    items: RefCell<Vec<Value>>,
    observers: RefCell<Vec<CollectionObserver>>,
    next_token: Cell<u64>,
}

impl CollectionVm {
    fn new(items: Vec<Value>) -> Rc<Self> {
        Rc::new(CollectionVm {
            items: RefCell::new(items),
            observers: RefCell::new(Vec::new()),
            next_token: Cell::new(1),
        })
    }

    fn insert(&self, index: u32, value: Value) {
        self.items.borrow_mut().insert(index as usize, value);
        self.notify(CollectionChange::ItemInserted, index);
    }

    fn set(&self, index: u32, value: Value) {
        self.items.borrow_mut()[index as usize] = value;
        self.notify(CollectionChange::ItemChanged, index);
    }

    fn remove(&self, index: u32) {
        self.items.borrow_mut().remove(index as usize);
        self.notify(CollectionChange::ItemRemoved, index);
    }

    fn notify(&self, change: CollectionChange, index: u32) {
        let snapshot: Vec<CollectionObserver> = self.observers.borrow().clone();
        for observer in snapshot {
            (observer.callback)(observer.ctx, change, index);
        }
    }
}

impl BindableObject for CollectionVm {
    fn get(&self, _name: &str) -> Result<Option<Value>, SourceError> {
        Ok(None)
    }

    fn set(&self, _name: &str, _value: Value) -> Result<(), SourceError> {
        Err(SourceError::Unsupported)
    }

    fn subscribe(&self, _name: &str, _callback: PropertyChangeFn, _ctx: *mut c_void) -> u64 {
        0
    }

    fn unsubscribe(&self, _name: &str, _token: u64) {}

    fn get_index(&self, key: &IndexKey) -> Result<Option<Value>, SourceError> {
        match key {
            IndexKey::Int(index) => Ok(self.items.borrow().get(*index as usize).cloned()),
            IndexKey::String(_) => Ok(None),
        }
    }

    fn subscribe_collection(&self, callback: VectorChangedFn, ctx: *mut c_void) -> u64 {
        let token = self.next_token.get();
        self.next_token.set(token + 1);
        self.observers.borrow_mut().push(CollectionObserver { token, callback, ctx });
        token
    }

    fn unsubscribe_collection(&self, token: u64) {
        self.observers.borrow_mut().retain(|observer| observer.token != token);
    }
}

static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

fn framework_element(name: &str) -> Strong<DependencyObject> {
    let ty = register_type(name, TypeIndex(TYPE_FRAMEWORKELEMENT)).expect("type registered once");
    DependencyObject::with_type(ty, &DEPENDENCY_OBJECT_VTABLE)
}

fn wrapped(node: &Rc<Node>) -> BindingSource {
    BindingSource::from_object(&ExternalObjectReference::wrap(node.clone()))
}

// --- Listener behaviour (BIND-02) -----------------------------------------------------------

#[test]
fn listener_updates_on_leaf_change() {
    let node = Node::new();
    node.set_field("Value", Value::I32(1));
    let listener =
        PropertyPathListener::from_path("Value", record_callback, ptr::null_mut()).unwrap();
    listener.start(wrapped(&node));
    assert_eq!(take_delivered(), vec![Some(Value::I32(1))]);

    node.set_field("Value", Value::I32(2));
    assert_eq!(take_delivered(), vec![Some(Value::I32(2))]);
}

#[test]
fn listener_updates_on_intermediate_change() {
    let root = Node::new();
    let first = Node::new();
    first.set_field("Value", Value::I32(1));
    root.set_child("Class1", first.clone());

    let listener =
        PropertyPathListener::from_path("Class1.Value", record_callback, ptr::null_mut()).unwrap();
    listener.start(wrapped(&root));
    assert_eq!(take_delivered(), vec![Some(Value::I32(1))]);

    // Leaf change on the current child.
    first.set_field("Value", Value::I32(2));
    assert_eq!(take_delivered(), vec![Some(Value::I32(2))]);

    // Intermediate change: re-subscribes the leaf against the new child.
    let second = Node::new();
    second.set_field("Value", Value::I32(3));
    root.set_child("Class1", second.clone());
    assert_eq!(take_delivered(), vec![Some(Value::I32(3))]);

    // The old child is no longer subscribed.
    first.set_field("Value", Value::I32(4));
    assert!(take_delivered().is_empty());

    second.set_field("Value", Value::I32(5));
    assert_eq!(take_delivered(), vec![Some(Value::I32(5))]);
}

#[test]
fn listener_updates_on_collection_mutation() {
    let collection = CollectionVm::new(vec![Value::I32(10), Value::I32(20)]);
    let listener =
        PropertyPathListener::from_path("[1]", record_callback, ptr::null_mut()).unwrap();
    listener.start(BindingSource::Bindable(collection.clone()));
    assert_eq!(take_delivered(), vec![Some(Value::I32(20))]);

    collection.insert(0, Value::I32(5));
    assert_eq!(take_delivered(), vec![Some(Value::I32(10))]);

    collection.set(1, Value::I32(99));
    assert_eq!(take_delivered(), vec![Some(Value::I32(99))]);

    collection.remove(0);
    assert_eq!(take_delivered(), vec![Some(Value::I32(20))]);
}

#[test]
fn listener_reports_unset_for_null_intermediate() {
    let root = Node::new();
    let listener =
        PropertyPathListener::from_path("Class1.Value", record_callback, ptr::null_mut()).unwrap();
    listener.start(wrapped(&root));
    assert_eq!(take_delivered(), vec![None]);

    let child = Node::new();
    child.set_field("Value", Value::I32(5));
    root.set_child("Class1", child);
    assert_eq!(take_delivered(), vec![Some(Value::I32(5))]);

    root.clear_child("Class1");
    assert_eq!(take_delivered(), vec![None]);
}

#[test]
fn listener_reports_unset_for_empty_collection_index() {
    let collection = CollectionVm::new(Vec::new());
    let listener =
        PropertyPathListener::from_path("[0]", record_callback, ptr::null_mut()).unwrap();
    listener.start(BindingSource::Bindable(collection.clone()));
    assert_eq!(take_delivered(), vec![None]);

    collection.insert(0, Value::I32(7));
    assert_eq!(take_delivered(), vec![Some(Value::I32(7))]);
}

#[test]
fn listener_reentrant_set_is_delivered_after_current_callback() {
    let node = Node::new();
    node.set_field("Value", Value::I32(1));
    REENTRANT_NODE.with(|slot| *slot.borrow_mut() = Some(node.clone()));
    REENTRANT_DONE.with(|done| done.set(false));

    let listener =
        PropertyPathListener::from_path("Value", reentrant_listener_callback, ptr::null_mut())
            .unwrap();
    listener.start(wrapped(&node));

    assert_eq!(node.get_field("Value"), Some(Value::I32(2)));
    assert_eq!(
        take_delivered(),
        vec![Some(Value::I32(1)), Some(Value::I32(2))],
        "the re-entrant change is delivered after the current callback, not dropped"
    );
    REENTRANT_NODE.with(|slot| *slot.borrow_mut() = None);
}

thread_local! {
    static REPORTS: Cell<u32> = const { Cell::new(0) };
    /// What the callback of a loop adds at each delivery, and the delivery that starts a second loop.
    static WRITES: Cell<u32> = const { Cell::new(1) };
    static START_OTHER_AT: Cell<u32> = const { Cell::new(u32::MAX) };
    static OTHER: RefCell<Option<Rc<Node>>> = const { RefCell::new(None) };
    static DELIVERIES: Cell<u32> = const { Cell::new(0) };
    /// The deliveries when the app heard of the stop.
    static REPORTED_AT: Cell<u32> = const { Cell::new(0) };
}

fn count_report(_: &str) -> bool {
    REPORTS.set(REPORTS.get() + 1);
    // The listener is free again when the app hears of the stop.
    if let Some(node) = REENTRANT_NODE.take() {
        REPORTED_AT.set(DELIVERIES.get());
        node.set_field("Value", Value::I32(-1));
    }
    true
}

fn add_one(node: &Node) {
    if let Some(Value::I32(value)) = node.get_field("Value") {
        node.set_field("Value", Value::I32(value + 1));
    }
}

/// Writes its source again at every delivery.
fn loop_callback(_: *mut c_void, value: Option<&Value>) {
    DELIVERIES.set(DELIVERIES.get() + 1);
    assert!(DELIVERIES.get() < 200_000, "this does not end");
    if value == Some(&Value::I32(-1)) {
        return;
    }
    let node = REENTRANT_NODE.with_borrow(Clone::clone).expect("node");
    for _ in 0..WRITES.get() {
        add_one(&node);
    }
    if DELIVERIES.get() == START_OTHER_AT.get()
        && let Some(other) = OTHER.with_borrow(Clone::clone)
    {
        add_one(&other);
    }
}

fn other_loop_callback(_: *mut c_void, _: Option<&Value>) {
    if let Some(node) = OTHER.with_borrow(Clone::clone)
        && node.get_field("Value") != Some(Value::I32(0))
    {
        add_one(&node);
    }
}

/// A listener whose callback always writes the source again.
fn endless_listener() -> Rc<PropertyPathListener> {
    handler_nesting::set_reporter(count_report);
    let node = Node::new();
    node.set_field("Value", Value::I32(1));
    REENTRANT_NODE.set(Some(node.clone()));
    let listener = PropertyPathListener::from_path("Value", loop_callback, ptr::null_mut()).unwrap();
    listener.start(wrapped(&node));
    listener
}

#[test]
fn runaway_listener_is_stopped_and_listens_again() {
    let _listener = endless_listener();
    // The first delivery, 250 rounds and the last transfer. Then the write of the report handler.
    assert_eq!(REPORTED_AT.get(), 252);
    assert_eq!((DELIVERIES.get(), handler_nesting::stops(), REPORTS.get()), (253, 1, 1));
}

#[test]
fn runaway_listener_with_three_writes_in_each_round() {
    WRITES.set(3);
    let _listener = endless_listener();
    // The rounds grow by three times each, so their number alone is no limit.
    println!("{} deliveries", DELIVERIES.get());
    assert!(DELIVERIES.get() < 50_000, "{}", DELIVERIES.get());
    assert_eq!((handler_nesting::stops(), REPORTS.get()), (1, 1));
}

#[test]
fn runaway_loop_in_the_last_transfer_gives_no_second_report() {
    let other = Node::new();
    other.set_field("Value", Value::I32(0));
    OTHER.set(Some(other.clone()));
    let second = PropertyPathListener::from_path("Value", other_loop_callback, ptr::null_mut()).unwrap();
    second.start(wrapped(&other));
    START_OTHER_AT.set(252);
    let _listener = endless_listener();
    assert_eq!((handler_nesting::stops(), REPORTS.get()), (2, 1));
}

#[test]
fn runaway_last_transfer_allows_another_listener_to_finish_a_correction() {
    fn correct(_: *mut c_void, value: Option<&Value>) {
        if value == Some(&Value::I32(1)) {
            let node = OTHER.with_borrow(Clone::clone).expect("node");
            add_one(&node);
            add_one(&node);
        }
        record_callback(ptr::null_mut(), value);
    }

    let other = Node::new();
    other.set_field("Value", Value::I32(0));
    OTHER.set(Some(other.clone()));
    let second = PropertyPathListener::from_path("Value", correct, ptr::null_mut()).unwrap();
    second.start(wrapped(&other));
    START_OTHER_AT.set(252);
    let _listener = endless_listener();
    assert_eq!(take_delivered(), [0, 1, 3, 3].map(|n| Some(Value::I32(n))));
    assert_eq!((handler_nesting::stops(), REPORTS.get()), (1, 1));
}

#[test]
fn runaway_nested_listeners_do_not_restart_a_stopped_loop() {
    nested_listeners(1, false);
}

#[test]
fn runaway_branching_final_transfers_do_not_multiply() {
    nested_listeners(500, false);
}

#[test]
fn runaway_later_final_transfer_can_correct_a_listener_that_already_ran() {
    nested_listeners(1, true);
}

fn nested_listeners(fanout: u32, correct_leaf: bool) {
    thread_local! {
        static CORRECT_LEAF: Cell<bool> = const { Cell::new(false) };
        static FANOUT: Cell<u32> = const { Cell::new(1) };
        static SOURCES: [Rc<Node>; 4] = std::array::from_fn(|_| Node::new());
        static CALLS: Cell<[u32; 4]> = const { Cell::new([0; 4]) };
        static ANSWER: Cell<bool> = const { Cell::new(false) };
    }

    fn callback(ctx: *mut c_void, value: Option<&Value>) {
        let index = ctx.addr();
        let mut calls = CALLS.get();
        calls[index] += 1;
        CALLS.set(calls);
        // Stop answering at the cutoff rather than panic across the source's C callback.
        if value == Some(&Value::I32(-2)) {
            SOURCES.with(|sources| add_one(&sources[index]));
        } else if ANSWER.get() && calls.iter().sum::<u32>() < 12_000 {
            SOURCES.with(|sources| {
                // Queue the leaf first. Its parent will correct it after the leaf has run.
                if CORRECT_LEAF.get() && index == 0 && calls[index] == 2 {
                    add_one(&sources[3]);
                }
                if !CORRECT_LEAF.get() || index != 3 || calls[index] <= 251 {
                    add_one(&sources[index]);
                }
                if let Some(next) = sources.get(index + 1) {
                    let writes = if calls[index] == 1 { 1 } else { FANOUT.get() };
                    for _ in 0..writes {
                        add_one(next);
                        if CALLS.get().iter().sum::<u32>() >= 12_000 {
                            break;
                        }
                    }
                }
            });
        }
    }

    handler_nesting::set_reporter(count_report);
    SOURCES.with(|sources| {
        let listeners: Vec<_> = sources.iter().enumerate().map(|(index, source)| {
            source.set_field("Value", Value::I32(0));
            let listener = PropertyPathListener::from_path("Value", callback, index as *mut c_void).unwrap();
            listener.start(wrapped(source));
            listener
        }).collect();
        CALLS.set([0; 4]);
        FANOUT.set(fanout);
        CORRECT_LEAF.set(correct_leaf);
        ANSWER.set(true);
        add_one(&sources[0]);
        ANSWER.set(false);

        // Only the leaf runs to the limit. Each parent transfers once more, and that
        // transfer still reaches every listener below it without restarting replay.
        if correct_leaf {
            assert_eq!(listeners[3].value(), sources[3].get_field("Value"));
        }
        assert_eq!(CALLS.get(), [2, 3, 4, 255 + u32::from(correct_leaf)]);
        assert_eq!((handler_nesting::stops(), REPORTS.get()), (4, 1));
        CALLS.set([0; 4]);
        for (source, listener) in sources.iter().zip(listeners) {
            source.set_field("Value", Value::I32(-2));
            assert_eq!(listener.value(), Some(Value::I32(-1)));
        }
        assert_eq!(CALLS.get(), [2; 4]);
        assert_eq!((handler_nesting::stops(), REPORTS.get()), (4, 1));
    });
}

fn burst_callback(_: *mut c_void, value: Option<&Value>) {
    record_callback(ptr::null_mut(), value);
    if value == Some(&Value::I32(1)) {
        let node = REENTRANT_NODE.with_borrow(Clone::clone).expect("node");
        for value in 2..=1_001 {
            node.set_field("Value", Value::I32(value));
        }
    }
}

#[test]
fn a_thousand_writes_from_one_callback_are_all_delivered() {
    let node = Node::new();
    node.set_field("Value", Value::I32(1));
    REENTRANT_NODE.set(Some(node.clone()));
    let listener = PropertyPathListener::from_path("Value", burst_callback, ptr::null_mut()).unwrap();
    listener.start(wrapped(&node));
    let delivered = take_delivered();
    assert_eq!(delivered.len(), 1_001, "one delivery for each change");
    assert_eq!(delivered[0], Some(Value::I32(1)));
    // A delivery reads the source, which has its last value by then.
    assert!(delivered[1..].iter().all(|value| *value == Some(Value::I32(1_001))));
    assert_eq!(handler_nesting::stops(), 0);
}

#[test]
fn two_hundred_and_fifty_rounds_are_allowed() {
    fn callback(_: *mut c_void, value: Option<&Value>) {
        record_callback(ptr::null_mut(), value);
        if value != Some(&Value::I32(251)) {
            add_one(&REENTRANT_NODE.with_borrow(Clone::clone).expect("node"));
        }
    }
    let node = Node::new();
    node.set_field("Value", Value::I32(1));
    REENTRANT_NODE.set(Some(node.clone()));
    let listener = PropertyPathListener::from_path("Value", callback, ptr::null_mut()).unwrap();
    listener.start(wrapped(&node));
    let expected: Vec<_> = (1..=251).map(|value| Some(Value::I32(value))).collect();
    assert_eq!(take_delivered(), expected);
    assert_eq!(handler_nesting::stops(), 0);
}

#[test]
fn listener_delivers_repeated_equal_notifications_in_order() {
    let node = Node::new();
    node.set_field("Value", Value::I32(1));
    let listener =
        PropertyPathListener::from_path("Value", record_callback, ptr::null_mut()).unwrap();
    listener.start(wrapped(&node));
    assert_eq!(take_delivered(), vec![Some(Value::I32(1))]);

    node.set_field("Value", Value::I32(1));
    node.set_field("Value", Value::I32(1));
    assert_eq!(
        take_delivered(),
        vec![Some(Value::I32(1)), Some(Value::I32(1))],
        "equal repeated notifications are separate events, never merged"
    );
}

#[test]
fn listener_stop_unsubscribes() {
    let node = Node::new();
    node.set_field("Value", Value::I32(1));
    let listener =
        PropertyPathListener::from_path("Value", record_callback, ptr::null_mut()).unwrap();
    listener.start(wrapped(&node));
    assert_eq!(take_delivered(), vec![Some(Value::I32(1))]);

    listener.stop();
    node.set_field("Value", Value::I32(2));
    assert!(take_delivered().is_empty());
    assert!(listener.value().is_none());
}

#[test]
fn listener_from_path_rejects_malformed_path() {
    let error = PropertyPathListener::from_path("A.", record_callback, ptr::null_mut())
        .err()
        .expect("malformed path is a typed error");
    assert_eq!(error.kind, PathParseErrorKind::MissingPropertyAfterDot);
}

// --- DependencyObject sources through the listener ------------------------------------------

#[test]
fn listener_dependency_object_data_context_path() {
    let first = Node::new();
    first.set_field("Name", Value::Str(Rc::from("Ada")));
    let object = framework_element("Uno.Binding.PathTests.DataContextPath");
    object
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
            Value::Object(ExternalObjectReference::wrap(first.clone())),
        )
        .unwrap();

    let listener =
        PropertyPathListener::from_path("DataContext.Name", record_callback, ptr::null_mut())
            .unwrap();
    listener.start(BindingSource::from_object(&object));
    assert_eq!(take_delivered(), vec![Some(Value::Str(Rc::from("Ada")))]);

    first.set_field("Name", Value::Str(Rc::from("Grace")));
    assert_eq!(take_delivered(), vec![Some(Value::Str(Rc::from("Grace")))]);

    let second = Node::new();
    second.set_field("Name", Value::Str(Rc::from("Linus")));
    object
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
            Value::Object(ExternalObjectReference::wrap(second.clone())),
        )
        .unwrap();
    assert_eq!(take_delivered(), vec![Some(Value::Str(Rc::from("Linus")))]);

    first.set_field("Name", Value::Str(Rc::from("Ignored")));
    assert!(take_delivered().is_empty());
}

#[test]
fn listener_attached_property_on_dependency_object() {
    let object = framework_element("Uno.Binding.PathTests.AttachedProperty");
    let listener =
        PropertyPathListener::from_path("(Canvas.Left)", record_callback, ptr::null_mut())
            .unwrap();
    listener.start(BindingSource::from_object(&object));
    assert_eq!(take_delivered(), vec![Some(Value::F64(0.0))]);

    object
        .set_value(PropertyIndex(PROP_CANVAS_LEFT), Value::F64(10.0))
        .unwrap();
    assert_eq!(take_delivered(), vec![Some(Value::F64(10.0))]);
}

// --- DependencyObject collection source (type-erased VectorChanged hook) --------------------

struct TestVector {
    items: RefCell<Vec<Value>>,
    observers: RefCell<Vec<CollectionObserver>>,
    next_token: Cell<u64>,
}

impl TestVector {
    fn new(items: Vec<Value>) -> Rc<Self> {
        Rc::new(TestVector {
            items: RefCell::new(items),
            observers: RefCell::new(Vec::new()),
            next_token: Cell::new(1),
        })
    }

    fn insert(&self, index: u32, value: Value) {
        self.items.borrow_mut().insert(index as usize, value);
        let snapshot: Vec<CollectionObserver> = self.observers.borrow().clone();
        for observer in snapshot {
            (observer.callback)(observer.ctx, CollectionChange::ItemInserted, index);
        }
    }
}

impl CollectionSource for TestVector {
    fn size(&self) -> u32 {
        self.items.borrow().len() as u32
    }

    fn get_at(&self, index: u32) -> Option<Value> {
        self.items.borrow().get(index as usize).cloned()
    }

    fn set_at(&self, index: u32, value: Value) -> bool {
        let mut items = self.items.borrow_mut();
        match items.get_mut(index as usize) {
            Some(slot) => {
                *slot = value;
                true
            }
            None => false,
        }
    }

    fn add_vector_changed(&self, callback: VectorChangedFn, ctx: *mut c_void) -> u64 {
        let token = self.next_token.get();
        self.next_token.set(token + 1);
        self.observers.borrow_mut().push(CollectionObserver { token, callback, ctx });
        token
    }

    fn remove_vector_changed(&self, token: u64) {
        self.observers.borrow_mut().retain(|observer| observer.token != token);
    }
}

fn test_collection_hook(object: &DependencyObject) -> Option<Rc<dyn CollectionSource>> {
    object.class_data::<Rc<TestVector>, _>(|vector| Rc::clone(vector) as Rc<dyn CollectionSource>)
}

static COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    collection: Some(test_collection_hook),
    ..ClassVTable::EMPTY
};

#[test]
fn listener_dependency_object_collection_indexer() {
    let ty = register_type(
        "Uno.Binding.PathTests.CollectionObject",
        TypeIndex(TYPE_DEPENDENCYOBJECT),
    )
    .expect("type registered once");
    let object = DependencyObject::with_type(ty, &COLLECTION_VTABLE);
    let vector = TestVector::new(vec![Value::I32(10), Value::I32(20)]);
    object.set_class_data(vector.clone());

    let listener =
        PropertyPathListener::from_path("[1]", record_callback, ptr::null_mut()).unwrap();
    listener.start(BindingSource::from_object(&object));
    assert_eq!(take_delivered(), vec![Some(Value::I32(20))]);

    vector.insert(0, Value::I32(5));
    assert_eq!(take_delivered(), vec![Some(Value::I32(10))]);
}

// --- Ported Given_Binder.Indexer rows (read-only indexers) ----------------------------------

struct RowVm;

impl BindableObject for RowVm {
    fn get(&self, _name: &str) -> Result<Option<Value>, SourceError> {
        Ok(None)
    }

    fn set(&self, _name: &str, _value: Value) -> Result<(), SourceError> {
        Err(SourceError::Unsupported)
    }

    fn subscribe(&self, _name: &str, _callback: PropertyChangeFn, _ctx: *mut c_void) -> u64 {
        0
    }

    fn unsubscribe(&self, _name: &str, _token: u64) {}

    fn get_index(&self, key: &IndexKey) -> Result<Option<Value>, SourceError> {
        Ok(match key {
            IndexKey::Int(_) => Some(Value::I32(42)),
            IndexKey::String(name) if name.as_ref() == "MyColumn" => Some(Value::I32(42)),
            IndexKey::String(_) => None,
        })
    }
}

struct TableVm {
    rows: Vec<Rc<RowVm>>,
}

impl BindableObject for TableVm {
    fn get(&self, _name: &str) -> Result<Option<Value>, SourceError> {
        Ok(None)
    }

    fn set(&self, _name: &str, _value: Value) -> Result<(), SourceError> {
        Err(SourceError::Unsupported)
    }

    fn subscribe(&self, _name: &str, _callback: PropertyChangeFn, _ctx: *mut c_void) -> u64 {
        0
    }

    fn unsubscribe(&self, _name: &str, _token: u64) {}

    fn get_index(&self, key: &IndexKey) -> Result<Option<Value>, SourceError> {
        match key {
            IndexKey::Int(index) => Ok(self.rows.get(*index as usize).map(|row| {
                Value::Object(ExternalObjectReference::wrap(row.clone() as Rc<dyn BindableObject>))
            })),
            IndexKey::String(_) => Ok(None),
        }
    }
}

struct IntOnlyIndexer;

impl BindableObject for IntOnlyIndexer {
    fn get(&self, _name: &str) -> Result<Option<Value>, SourceError> {
        Ok(None)
    }

    fn set(&self, _name: &str, _value: Value) -> Result<(), SourceError> {
        Err(SourceError::Unsupported)
    }

    fn subscribe(&self, _name: &str, _callback: PropertyChangeFn, _ctx: *mut c_void) -> u64 {
        0
    }

    fn unsubscribe(&self, _name: &str, _token: u64) {}

    fn get_index(&self, key: &IndexKey) -> Result<Option<Value>, SourceError> {
        Ok(match key {
            IndexKey::Int(index) => Some(Value::I32((*index + 1) as i32)),
            IndexKey::String(_) => None,
        })
    }
}

struct StringOnlyIndexer;

impl BindableObject for StringOnlyIndexer {
    fn get(&self, _name: &str) -> Result<Option<Value>, SourceError> {
        Ok(None)
    }

    fn set(&self, _name: &str, _value: Value) -> Result<(), SourceError> {
        Err(SourceError::Unsupported)
    }

    fn subscribe(&self, _name: &str, _callback: PropertyChangeFn, _ctx: *mut c_void) -> u64 {
        0
    }

    fn unsubscribe(&self, _name: &str, _token: u64) {}

    fn get_index(&self, key: &IndexKey) -> Result<Option<Value>, SourceError> {
        // Uno's string-only indexer coerces an integer index to its string form.
        let text = match key {
            IndexKey::Int(index) => index.to_string(),
            IndexKey::String(key) => key.to_string(),
        };
        Ok(Some(Value::Str(Rc::from(format!("{text}1")))))
    }
}

struct IntStringIndexer;

impl BindableObject for IntStringIndexer {
    fn get(&self, _name: &str) -> Result<Option<Value>, SourceError> {
        Ok(None)
    }

    fn set(&self, _name: &str, _value: Value) -> Result<(), SourceError> {
        Err(SourceError::Unsupported)
    }

    fn subscribe(&self, _name: &str, _callback: PropertyChangeFn, _ctx: *mut c_void) -> u64 {
        0
    }

    fn unsubscribe(&self, _name: &str, _token: u64) {}

    fn get_index(&self, key: &IndexKey) -> Result<Option<Value>, SourceError> {
        Ok(match key {
            IndexKey::Int(index) => Some(Value::I32((*index + 1) as i32)),
            IndexKey::String(key) => Some(Value::Str(Rc::from(format!("{key}1")))),
        })
    }
}

fn first_delivery(source: BindingSource, path: &str) -> Option<Value> {
    let listener =
        PropertyPathListener::from_path(path, record_callback, ptr::null_mut()).unwrap();
    listener.start(source);
    take_delivered().into_iter().next().flatten()
}

#[test]
fn when_binding_data_table_with_integer_indexer() {
    let table = TableVm {
        rows: vec![Rc::new(RowVm)],
    };
    let value = first_delivery(BindingSource::Bindable(Rc::new(table)), "[0][0]");
    assert_eq!(value, Some(Value::I32(42)));
}

#[test]
fn when_binding_data_table_with_string_indexer() {
    let table = TableVm {
        rows: vec![Rc::new(RowVm)],
    };
    let value = first_delivery(BindingSource::Bindable(Rc::new(table)), "[0][MyColumn]");
    assert_eq!(value, Some(Value::I32(42)));
}

#[test]
fn when_binding_integer_only_indexer_readonly() {
    let value = first_delivery(BindingSource::Bindable(Rc::new(IntOnlyIndexer)), "[42]");
    assert_eq!(value, Some(Value::I32(43)));
}

#[test]
fn when_binding_integer_only_indexer_readonly_and_invalid() {
    let value = first_delivery(BindingSource::Bindable(Rc::new(IntOnlyIndexer)), "[toto]");
    assert_eq!(value, None);
}

#[test]
fn when_binding_string_only_indexer_readonly_and_integer() {
    let value = first_delivery(BindingSource::Bindable(Rc::new(StringOnlyIndexer)), "[42]");
    assert_eq!(value, Some(Value::Str(Rc::from("421"))));
}

#[test]
fn when_binding_string_only_indexer_readonly_and_string() {
    let value = first_delivery(BindingSource::Bindable(Rc::new(StringOnlyIndexer)), "[toto]");
    assert_eq!(value, Some(Value::Str(Rc::from("toto1"))));
}

#[test]
fn when_binding_test_int_string_indexer_readonly_and_integer() {
    let value = first_delivery(BindingSource::Bindable(Rc::new(IntStringIndexer)), "[42]");
    assert_eq!(value, Some(Value::I32(43)));
}

#[test]
fn when_binding_test_int_string_indexer_readonly_and_string() {
    let value = first_delivery(BindingSource::Bindable(Rc::new(IntStringIndexer)), "[toto]");
    assert_eq!(value, Some(Value::Str(Rc::from("toto1"))));
}
