//! Shared fixtures for the binding expression and diagnostics suites: a Rust view-model
//! implementing `BindableObject` (Uno's INotifyPropertyChanged test classes), code-built
//! `FrameworkElement` test types and custom dependency properties (Uno's `MyDP`).

#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    TYPE_DEPENDENCYOBJECT, TYPE_FRAMEWORKELEMENT, VALUE_KIND_F64, VALUE_KIND_I32,
    VALUE_KIND_OBJECT, VALUE_KIND_STRING,
};
use uno_props::{ClassVTable, DependencyObject, DependencyProperty, PropertyMetadata, Value};

use uno_binding::{BindableObject, ExternalObjectReference, IndexKey, PropertyChangeFn, SourceError};

pub static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

/// A test element class whose children (class data) are visited by inheritance propagation.
pub static PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    for_each_child: Some(panel_children),
    ..ClassVTable::EMPTY
};

type Children = RefCell<Vec<Strong<DependencyObject>>>;

fn panel_children(object: &DependencyObject, visit: &mut dyn FnMut(&Strong<DependencyObject>)) {
    let children = object.class_data::<Children, _>(|c| c.borrow().clone()).unwrap_or_default();
    for child in &children {
        visit(child);
    }
}

/// A runtime-registered `FrameworkElement` subtype that holds children (a minimal panel).
pub fn panel(name: &str) -> Strong<DependencyObject> {
    let ty = register_type(name, TypeIndex(TYPE_FRAMEWORKELEMENT)).expect("type registered once");
    let panel = DependencyObject::with_type(ty, &PANEL_VTABLE);
    panel.set_class_data::<Children>(RefCell::new(Vec::new()));
    panel
}

/// Appends `child` to `panel` and parents it.
pub fn add_child(panel: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    panel.class_data::<Children, _>(|c| c.borrow_mut().push(child.clone()));
    child.set_parent(Some(panel));
}

/// Removes `child` from `panel` and unparents it.
pub fn remove_child(panel: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    panel.class_data::<Children, _>(|c| c.borrow_mut().retain(|x| !x.ptr_eq(child)));
    child.set_parent(None);
}

pub fn text(value: &str) -> Value {
    Value::Str(Rc::from(value))
}

/// A runtime-registered `FrameworkElement` subtype instance (inherits `DataContext`).
pub fn framework_element(name: &str) -> (Strong<DependencyObject>, TypeIndex) {
    let ty = register_type(name, TypeIndex(TYPE_FRAMEWORKELEMENT)).expect("type registered once");
    (DependencyObject::with_type(ty, &DEPENDENCY_OBJECT_VTABLE), ty)
}

/// A runtime-registered plain `DependencyObject` subtype (Uno's `MyDP`).
pub fn dependency_object_type(name: &str) -> TypeIndex {
    register_type(name, TypeIndex(TYPE_DEPENDENCYOBJECT)).expect("type registered once")
}

pub fn instance(ty: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(ty, &DEPENDENCY_OBJECT_VTABLE)
}

fn register(owner: TypeIndex, name: &str, kind: i32, default: Value) -> PropertyIndex {
    DependencyProperty::register(
        owner,
        name,
        kind,
        PropertyMetadata { default, ..PropertyMetadata::default() },
        0,
    )
    .expect("property registered once")
}

/// A custom `string` property with default `""`.
pub fn string_property(owner: TypeIndex, name: &str) -> PropertyIndex {
    register(owner, name, VALUE_KIND_STRING, text(""))
}

/// A custom `int` property with default `0`.
pub fn int_property(owner: TypeIndex, name: &str) -> PropertyIndex {
    register(owner, name, VALUE_KIND_I32, Value::I32(0))
}

/// A custom `double` property with default `0.0`.
pub fn double_property(owner: TypeIndex, name: &str) -> PropertyIndex {
    register(owner, name, VALUE_KIND_F64, Value::F64(0.0))
}

/// A custom `object` property with default null.
pub fn object_property(owner: TypeIndex, name: &str) -> PropertyIndex {
    register(owner, name, VALUE_KIND_OBJECT, Value::Null)
}

#[derive(Clone)]
struct Subscriber {
    token: u64,
    name: String,
    callback: PropertyChangeFn,
    ctx: *mut c_void,
}

/// A hand-written view-model with named fields, child view-models, an optional indexer and a
/// manual INotifyPropertyChanged subscriber list (D-03).
#[derive(Default)]
pub struct ViewModel {
    values: RefCell<BTreeMap<String, Value>>,
    children: RefCell<BTreeMap<String, Rc<ViewModel>>>,
    items: RefCell<BTreeMap<String, Value>>,
    subscribers: RefCell<Vec<Subscriber>>,
    next_token: Cell<u64>,
    pub set_count: Cell<u32>,
    /// Field names whose `set` is refused (a read-only CLR property).
    read_only: RefCell<Vec<String>>,
}

impl ViewModel {
    pub fn new() -> Rc<Self> {
        Rc::new(ViewModel { next_token: Cell::new(1), ..ViewModel::default() })
    }

    pub fn wrap(self: &Rc<Self>) -> Value {
        Value::Object(ExternalObjectReference::wrap(self.clone()))
    }

    pub fn field(&self, name: &str) -> Option<Value> {
        self.values.borrow().get(name).cloned()
    }

    pub fn set_field(&self, name: &str, value: Value) {
        self.values.borrow_mut().insert(name.to_string(), value);
        self.notify(name);
    }

    pub fn set_child(&self, name: &str, child: Rc<ViewModel>) {
        self.children.borrow_mut().insert(name.to_string(), child);
        self.notify(name);
    }

    pub fn set_item(&self, key: &str, value: Value) {
        self.items.borrow_mut().insert(key.to_string(), value);
    }

    pub fn item(&self, key: &str) -> Option<Value> {
        self.items.borrow().get(key).cloned()
    }

    pub fn make_read_only(&self, name: &str) {
        self.read_only.borrow_mut().push(name.to_string());
    }

    pub fn subscriber_count(&self) -> usize {
        self.subscribers.borrow().len()
    }

    pub fn notify(&self, name: &str) {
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

impl BindableObject for ViewModel {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        if let Some(value) = self.values.borrow().get(name) {
            return Ok(Some(value.clone()));
        }
        if let Some(child) = self.children.borrow().get(name) {
            return Ok(Some(Value::Object(ExternalObjectReference::wrap(child.clone()))));
        }
        Ok(None)
    }

    fn set(&self, name: &str, value: Value) -> Result<(), SourceError> {
        if self.read_only.borrow().iter().any(|field| field == name) {
            return Err(SourceError::Unsupported);
        }
        self.set_count.set(self.set_count.get() + 1);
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
        let key = match key {
            IndexKey::Int(index) => index.to_string(),
            IndexKey::String(key) => key.to_string(),
        };
        Ok(self.items.borrow().get(&key).cloned())
    }

    fn set_index(&self, key: &IndexKey, value: Value) -> Result<(), SourceError> {
        let key = match key {
            IndexKey::Int(index) => index.to_string(),
            IndexKey::String(key) => key.to_string(),
        };
        self.items.borrow_mut().insert(key, value);
        Ok(())
    }
}
