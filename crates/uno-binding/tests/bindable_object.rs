//! BindableObject trait seam and ExternalObjectReference (BIND-02, D-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ExternalObjectReference_partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPath.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/BinderTests/Given_Binder.inpc.cs
//!
//! A Rust view-model implements `BindableObject` directly and is wrapped in an
//! `ExternalObjectReference` dependency object so it fits in `Value::Object` and in the
//! inherited `DataContext` slot. The `DependencyObject` blanket implementation walks the
//! metadata tables; both sources expose the same get/set/subscribe seam.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::ptr;
use std::rc::Rc;

use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_DATACONTEXT, TYPE_DEPENDENCYOBJECT, TYPE_FRAMEWORKELEMENT,
};
use uno_props::{
    ClassVTable, CollectionChange, CollectionSource, DependencyObject, Value, VectorChangedFn,
};

use uno_binding::bindable_object::{BindableObject, IndexKey, PropertyChangeFn, SourceError};
use uno_binding::ExternalObjectReference;

static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

thread_local! {
    static CALLS: Cell<u32> = const { Cell::new(0) };
    static CALLBACK_VM: RefCell<Option<Rc<ViewModel>>> = const { RefCell::new(None) };
}

extern "C" fn count_callback(_ctx: *mut c_void) {
    CALLS.with(|calls| calls.set(calls.get() + 1));
}

extern "C" fn count_collection_callback(
    _ctx: *mut c_void,
    _change: CollectionChange,
    _index: u32,
) {
    CALLS.with(|calls| calls.set(calls.get() + 1));
}

/// Re-entrant callback: mutates the view-model while it is dispatching a notification.
extern "C" fn reentrant_callback(_ctx: *mut c_void) {
    CALLS.with(|calls| calls.set(calls.get() + 1));
    let vm = CALLBACK_VM.with(|slot| slot.borrow().clone());
    if let Some(vm) = vm {
        vm.set_field("Other", Value::I32(7));
    }
}

#[derive(Clone)]
struct Subscriber {
    token: u64,
    name: String,
    callback: PropertyChangeFn,
    ctx: *mut c_void,
}

/// A hand-written Rust view-model: named fields, child view-models and a manual INPC-style
/// subscriber list. It implements `BindableObject` directly (D-03).
#[derive(Default)]
struct ViewModel {
    values: RefCell<BTreeMap<String, Value>>,
    children: RefCell<BTreeMap<String, Rc<ViewModel>>>,
    subscribers: RefCell<Vec<Subscriber>>,
    next_token: Cell<u64>,
    value_get_count: Cell<u32>,
}

impl ViewModel {
    fn new() -> Rc<Self> {
        Rc::new(ViewModel {
            next_token: Cell::new(1),
            ..ViewModel::default()
        })
    }

    fn set_field(&self, name: &str, value: Value) {
        self.values.borrow_mut().insert(name.to_string(), value);
        self.notify(name);
    }

    fn set_child(&self, name: &str, child: Rc<ViewModel>) {
        self.children.borrow_mut().insert(name.to_string(), child);
        self.notify(name);
    }

    /// Raises `PropertyChanged(name)`: every subscriber of `name` fires in registration order,
    /// with no borrow held across the callbacks.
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

    /// Raises `PropertyChanged(string.Empty)`: every subscriber fires.
    fn notify_all(&self) {
        let snapshot: Vec<Subscriber> = self.subscribers.borrow().clone();
        for subscriber in snapshot {
            (subscriber.callback)(subscriber.ctx);
        }
    }
}

impl BindableObject for ViewModel {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        if let Some(value) = self.values.borrow().get(name) {
            self.value_get_count.set(self.value_get_count.get() + 1);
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

    fn get_index(&self, key: &IndexKey) -> Result<Option<Value>, SourceError> {
        match key {
            IndexKey::String(key) => self.get(key),
            IndexKey::Int(_) => Ok(None),
        }
    }
}

fn framework_element(name: &str) -> (uno_base::Strong<DependencyObject>, TypeIndex) {
    let ty = register_type(name, TypeIndex(TYPE_FRAMEWORKELEMENT)).expect("type registered once");
    (DependencyObject::with_type(ty, &DEPENDENCY_OBJECT_VTABLE), ty)
}

// --- Ported Given_Binder.inpc rows ----------------------------------------------------------

#[test]
fn when_inpc_update_same_reference() {
    let master = ViewModel::new();
    let class1 = ViewModel::new();
    master.set_child("Class1", class1.clone());
    let wrapper = ExternalObjectReference::wrap(master.clone());

    // The wrapper reads through to the same child instance on every read.
    let first = wrapper.get("Class1").unwrap().unwrap();
    let Value::Object(first_object) = first else {
        panic!("Class1 is an object");
    };
    assert!(ExternalObjectReference::is_external_object_reference(&first_object));

    // A subscriber on the child's property fires when the same instance updates.
    CALLS.with(|calls| calls.set(0));
    let token = class1.subscribe("Value", count_callback, ptr::null_mut());
    class1.set_field("Value", Value::Str(Rc::from("42")));
    assert_eq!(CALLS.with(Cell::get), 1);
    assert_eq!(class1.get("Value").unwrap(), Some(Value::Str(Rc::from("42"))));
    class1.unsubscribe("Value", token);
    class1.set_field("Value", Value::Str(Rc::from("43")));
    assert_eq!(CALLS.with(Cell::get), 1, "unsubscribed subscriber no longer fires");
}

#[test]
fn when_inpc_raise_all_updated() {
    let vm = ViewModel::new();
    CALLS.with(|calls| calls.set(0));
    let first = vm.subscribe("Value", count_callback, ptr::null_mut());
    let second = vm.subscribe("Other", count_callback, ptr::null_mut());

    vm.set_field("Value", Value::Str(Rc::from("1")));
    assert_eq!(CALLS.with(Cell::get), 1, "only the named property's subscriber fires");
    vm.set_field("Other", Value::Str(Rc::from("2")));
    assert_eq!(CALLS.with(Cell::get), 2);

    vm.notify_all();
    assert_eq!(CALLS.with(Cell::get), 4, "empty property name notifies every subscriber");

    vm.unsubscribe("Value", first);
    vm.unsubscribe("Other", second);
}

#[test]
fn when_inpc_update_same_reference_converter() {
    // The converter half of this row belongs to the binding-expression pipeline (plan 04-07);
    // the seam-level same-reference update is covered above.
    let vm = ViewModel::new();
    let wrapper = ExternalObjectReference::wrap(vm.clone());
    CALLS.with(|calls| calls.set(0));
    let token = wrapper.subscribe("Value", count_callback, ptr::null_mut());
    vm.set_field("Value", Value::Str(Rc::from("converted")));
    assert_eq!(CALLS.with(Cell::get), 1);
    assert_eq!(wrapper.get("Value").unwrap(), Some(Value::Str(Rc::from("converted"))));
    wrapper.unsubscribe("Value", token);
}

// --- Seam tests -----------------------------------------------------------------------------

#[test]
fn view_model_wrapper_round_trips_get_set_subscribe() {
    let vm = ViewModel::new();
    let wrapper = ExternalObjectReference::wrap(vm.clone());

    assert!(wrapper.get("Name").unwrap().is_none());
    wrapper.set("Name", Value::Str(Rc::from("Ada"))).unwrap();
    assert_eq!(wrapper.get("Name").unwrap(), Some(Value::Str(Rc::from("Ada"))));

    CALLS.with(|calls| calls.set(0));
    let token = wrapper.subscribe("Name", count_callback, ptr::null_mut());
    wrapper.set("Name", Value::Str(Rc::from("Grace"))).unwrap();
    assert_eq!(CALLS.with(Cell::get), 1);
    wrapper.unsubscribe("Name", token);
    wrapper.set("Name", Value::Str(Rc::from("Linus"))).unwrap();
    assert_eq!(CALLS.with(Cell::get), 1);
}

#[test]
fn view_model_in_data_context_is_inherited() {
    let vm = ViewModel::new();
    vm.set_field("Name", Value::Str(Rc::from("Ada")));
    let wrapper = ExternalObjectReference::wrap(vm.clone());

    let (parent, _) = framework_element("Uno.Binding.Tests.DataContextParent");
    let (child, _) = framework_element("Uno.Binding.Tests.DataContextChild");
    parent
        .set_value(
            uno_meta::metadata_api::PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
            Value::Object(wrapper.clone()),
        )
        .unwrap();
    child.set_parent(Some(&parent));

    let inherited = child.get_value(uno_meta::metadata_api::PropertyIndex(
        PROP_FRAMEWORKELEMENT_DATACONTEXT,
    ));
    let Value::Object(inherited_object) = inherited else {
        panic!("the inherited DataContext is the wrapper object");
    };
    assert!(inherited_object.ptr_eq(&wrapper));

    // The wrapper travels in Value::Object and carries the view-model.
    assert!(ExternalObjectReference::is_external_object_reference(&wrapper));
    let target = ExternalObjectReference::target(&wrapper).expect("wrapped view-model");
    assert_eq!(target.get("Name").unwrap(), Some(Value::Str(Rc::from("Ada"))));

    // The weak self link upgrades to the wrapper itself.
    let strong_self = ExternalObjectReference::weak_self(&wrapper).expect("weak self upgrades");
    assert!(strong_self.ptr_eq(&wrapper));
}

#[test]
fn view_model_child_reads_back_through_the_wrapper() {
    let master = ViewModel::new();
    let class1 = ViewModel::new();
    class1.set_field("Value", Value::Str(Rc::from("first")));
    master.set_child("Class1", class1.clone());

    let wrapper = ExternalObjectReference::wrap(master.clone());
    let child_value = wrapper.get("Class1").unwrap().unwrap();
    let Value::Object(child_object) = child_value else {
        panic!("Class1 is an object");
    };
    let child = ExternalObjectReference::target(&child_object).expect("wrapped child");
    assert_eq!(child.get("Value").unwrap(), Some(Value::Str(Rc::from("first"))));

    class1.set_field("Value", Value::Str(Rc::from("second")));
    let child_value = wrapper.get("Class1").unwrap().unwrap();
    let Value::Object(child_object) = child_value else {
        panic!("Class1 is still an object");
    };
    let child = ExternalObjectReference::target(&child_object).expect("wrapped child");
    assert_eq!(child.get("Value").unwrap(), Some(Value::Str(Rc::from("second"))));
}

#[test]
fn reentrant_set_during_callback_does_not_panic() {
    let vm = ViewModel::new();
    CALLBACK_VM.with(|slot| *slot.borrow_mut() = Some(vm.clone()));
    CALLS.with(|calls| calls.set(0));
    let token = vm.subscribe("Value", reentrant_callback, ptr::null_mut());
    vm.set_field("Value", Value::I32(1));
    assert_eq!(CALLS.with(Cell::get), 1);
    assert_eq!(vm.get("Other").unwrap(), Some(Value::I32(7)));
    vm.unsubscribe("Value", token);
    CALLBACK_VM.with(|slot| *slot.borrow_mut() = None);
}

#[test]
fn dependency_object_blanket_impl_reads_writes_and_subscribes() {
    let (object, _) = framework_element("Uno.Binding.Tests.DependencyObjectSource");
    assert!(matches!(object.get("Width").unwrap(), Some(Value::F64(value)) if value.is_nan()));

    CALLS.with(|calls| calls.set(0));
    let token = object.subscribe("Width", count_callback, ptr::null_mut());
    object.set("Width", Value::F64(12.5)).unwrap();
    assert_eq!(CALLS.with(Cell::get), 1);
    assert_eq!(object.get("Width").unwrap(), Some(Value::F64(12.5)));

    object.unsubscribe("Width", token);
    object.set("Width", Value::F64(20.0)).unwrap();
    assert_eq!(CALLS.with(Cell::get), 1);

    assert!(object.get("NotAProperty").unwrap().is_none());
    assert_eq!(object.subscribe("NotAProperty", count_callback, ptr::null_mut()), 0);
    assert_eq!(
        object.set("NotAProperty", Value::I32(1)),
        Err(SourceError::Property(uno_props::PropertyError::UnknownProperty))
    );
}

struct TestVector {
    items: RefCell<Vec<Value>>,
    observers: RefCell<Vec<(u64, VectorChangedFn, *mut c_void)>>,
    next_token: Cell<u64>,
}

impl TestVector {
    fn insert(&self, index: u32, value: Value) {
        self.items.borrow_mut().insert(index as usize, value);
        let snapshot = self.observers.borrow().clone();
        for (_, callback, ctx) in snapshot {
            callback(ctx, CollectionChange::ItemInserted, index);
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
        self.observers.borrow_mut().push((token, callback, ctx));
        token
    }

    fn remove_vector_changed(&self, token: u64) {
        self.observers.borrow_mut().retain(|(existing, _, _)| *existing != token);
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
fn dependency_object_collection_hook_reads_and_observes() {
    let ty = register_type(
        "Uno.Binding.Tests.CollectionObject",
        TypeIndex(TYPE_DEPENDENCYOBJECT),
    )
    .expect("type registered once");
    let object = DependencyObject::with_type(ty, &COLLECTION_VTABLE);
    let vector = Rc::new(TestVector {
        items: RefCell::new(vec![Value::I32(3), Value::I32(4)]),
        observers: RefCell::new(Vec::new()),
        next_token: Cell::new(1),
    });
    object.set_class_data(vector.clone());

    assert_eq!(object.get_index(&IndexKey::Int(1)).unwrap(), Some(Value::I32(4)));
    assert_eq!(object.get_index(&IndexKey::String(Rc::from("x"))).unwrap(), None);
    assert_eq!(
        object.get_index(&IndexKey::Int(9)).unwrap(),
        None,
        "out-of-range index is unset, not an error"
    );
    object.set_index(&IndexKey::Int(1), Value::I32(9)).unwrap();
    assert_eq!(object.get_index(&IndexKey::Int(1)).unwrap(), Some(Value::I32(9)));

    CALLS.with(|calls| calls.set(0));
    let token = object.subscribe_collection(count_collection_callback, ptr::null_mut());
    assert_ne!(token, 0);
    vector.insert(0, Value::I32(1));
    assert_eq!(CALLS.with(Cell::get), 1);
    object.unsubscribe_collection(token);
    vector.insert(0, Value::I32(2));
    assert_eq!(CALLS.with(Cell::get), 1);
}
