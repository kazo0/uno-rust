//! The binding source seam (BIND-01/02, D-03): one trait for `DependencyObject` sources and
//! Rust app view-models.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPath.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPath_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Binder.cs
//!
//! D-03 locks this trait as the binding engine's source seam and the milestone-two projection
//! seam. `BindableObject` reads and writes properties by name, subscribes to change notification
//! with plain function pointers plus a `*mut c_void` context (never stored closures: PROJECT.md
//! binary-size rule) and observes collections through index access and `VectorChanged`.
//!
//! The blanket implementation for `DependencyObject` walks the `uno-meta` metadata tables
//! (`property_by_name`, `get_value`/`set_value`, `register_property_changed_callback`), and
//! exposes a collection class's `ObservableVector` through the `ClassVTable::collection` hook.
//! A Rust view-model implements the trait directly and is wrapped in an
//! [`crate::external_object_reference::ExternalObjectReference`] to travel in `Value::Object`.
//!
//! Child observation is `get` returning an object-valued property: the path listener follows
//! the returned child and re-subscribes when the parent's property changes. No borrow is held
//! across any call into a source implementation (ADR 0003).

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::fmt;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, property_by_name};
use uno_props::{DependencyObject, PropertyChange, PropertyError, Value, VectorChangedFn};

use crate::external_object_reference::target_of;

/// A property-changed callback registered through [`BindableObject::subscribe`].
///
/// `ctx` is the context the subscriber passed; the callback receives no borrow into the
/// source and may call back into it (a re-entrant set is allowed).
pub type PropertyChangeFn = extern "C" fn(ctx: *mut c_void);

/// The key of an indexer path step (`Items[3]` or `Map[key]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IndexKey {
    Int(u32),
    String(Rc<str>),
}

/// Why a binding source operation did not succeed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceError {
    /// The source does not support this operation (e.g. an indexer on a plain object).
    Unsupported,
    /// The underlying dependency property refused the write.
    Property(PropertyError),
    /// The value was not valid for the requested slot.
    InvalidValue,
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SourceError::Unsupported => f.write_str("binding source does not support this operation"),
            SourceError::Property(error) => write!(f, "{error}"),
            SourceError::InvalidValue => f.write_str("value is not valid for this slot"),
        }
    }
}

impl std::error::Error for SourceError {}

/// A binding source: an object whose properties a path can read, write and observe (D-03).
pub trait BindableObject {
    /// Reads property `name`. `Ok(None)` means the source has no such property (a broken path
    /// resolves to unset, never an error panic).
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError>;

    /// Writes property `name`.
    fn set(&self, name: &str, value: Value) -> Result<(), SourceError>;

    /// Subscribes to changes of property `name`; returns a token for [`unsubscribe`], or `0`
    /// when the source cannot observe that property.
    fn subscribe(&self, name: &str, callback: PropertyChangeFn, ctx: *mut c_void) -> u64;

    /// Removes the subscription registered for `name` under `token`.
    fn unsubscribe(&self, name: &str, token: u64);

    /// Reads the item at `key` for an indexer step; `Ok(None)` when the index is missing.
    fn get_index(&self, _key: &IndexKey) -> Result<Option<Value>, SourceError> {
        Ok(None)
    }

    /// Writes the item at `key` for a two-way indexer binding.
    fn set_index(&self, _key: &IndexKey, _value: Value) -> Result<(), SourceError> {
        Err(SourceError::Unsupported)
    }

    /// Subscribes to the collection's `VectorChanged`; returns a token, or `0` when the source
    /// is not a collection.
    fn subscribe_collection(&self, _callback: VectorChangedFn, _ctx: *mut c_void) -> u64 {
        0
    }

    /// Removes the `VectorChanged` subscription registered under `token`.
    fn unsubscribe_collection(&self, _token: u64) {}
}

/// A live property observer registered on a `DependencyObject`: the subscriber callback plus
/// the observer token `register_property_changed_callback` returned.
struct ObserverBridge {
    callback: PropertyChangeFn,
    ctx: *mut c_void,
    observer_token: u64,
    property: PropertyIndex,
    object: Weak<DependencyObject>,
}

thread_local! {
    static BRIDGES: RefCell<BTreeMap<u64, ObserverBridge>> = const { RefCell::new(BTreeMap::new()) };
    static NEXT_BRIDGE: Cell<u64> = const { Cell::new(1) };
}

/// Adapts `register_property_changed_callback`'s richer signature to [`PropertyChangeFn`]
/// without raw-pointer dereferences: the context is a small integer bridge id looked up in the
/// thread-local table.
extern "C" fn observer_bridge(
    ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    let id = ctx as usize as u64;
    let entry = BRIDGES.with(|bridges| bridges.borrow().get(&id).map(|b| (b.callback, b.ctx)));
    if let Some((callback, inner_ctx)) = entry {
        callback(inner_ctx);
    }
}

/// Registers `callback` on a dependency object's `property` and returns the subscription token.
pub(crate) fn subscribe_property_observer(
    object: &DependencyObject,
    property: PropertyIndex,
    callback: PropertyChangeFn,
    ctx: *mut c_void,
) -> u64 {
    let id = NEXT_BRIDGE.with(|next| {
        let id = next.get();
        next.set(id.wrapping_add(1));
        id
    });
    let observer_token = object.register_framework_callback(
        property,
        observer_bridge,
        id as usize as *mut c_void,
    );
    BRIDGES.with(|bridges| {
        bridges.borrow_mut().insert(
            id,
            ObserverBridge {
                callback,
                ctx,
                observer_token,
                property,
                object: Weak::from_ref(object),
            },
        );
    });
    id
}

/// Removes the observer registered under `token` (a token returned by
/// [`subscribe_property_observer`]).
pub(crate) fn unsubscribe_property_observer(token: u64) {
    // At thread exit the bridge table may already be destroyed; the observer dies with its
    // owner then, so there is nothing left to unregister.
    let Ok(entry) = BRIDGES.try_with(|bridges| bridges.borrow_mut().remove(&token)) else {
        return;
    };
    if let Some(entry) = entry
        && let Some(object) = entry.object.upgrade()
    {
        object.unregister_property_changed_callback(entry.property, entry.observer_token);
    }
}

impl BindableObject for DependencyObject {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        if let Some(target) = target_of(self) {
            return target.get(name);
        }
        let Some(property) = property_by_name(self.type_index(), name) else {
            return Ok(None);
        };
        Ok(Some(self.get_value(property)))
    }

    fn set(&self, name: &str, value: Value) -> Result<(), SourceError> {
        if let Some(target) = target_of(self) {
            return target.set(name, value);
        }
        let property = property_by_name(self.type_index(), name)
            .ok_or(SourceError::Property(PropertyError::UnknownProperty))?;
        self.set_value(property, value).map_err(SourceError::Property)
    }

    fn subscribe(&self, name: &str, callback: PropertyChangeFn, ctx: *mut c_void) -> u64 {
        if let Some(target) = target_of(self) {
            return target.subscribe(name, callback, ctx);
        }
        let Some(property) = property_by_name(self.type_index(), name) else {
            return 0;
        };
        subscribe_property_observer(self, property, callback, ctx)
    }

    fn unsubscribe(&self, name: &str, token: u64) {
        if let Some(target) = target_of(self) {
            target.unsubscribe(name, token);
            return;
        }
        unsubscribe_property_observer(token);
    }

    fn get_index(&self, key: &IndexKey) -> Result<Option<Value>, SourceError> {
        if let Some(target) = target_of(self) {
            return target.get_index(key);
        }
        let Some(source) = self.class().find_collection().and_then(|hook| hook(self)) else {
            return Ok(None);
        };
        Ok(match key {
            IndexKey::Int(index) => source.get_at(*index),
            IndexKey::String(_) => None,
        })
    }

    fn set_index(&self, key: &IndexKey, value: Value) -> Result<(), SourceError> {
        if let Some(target) = target_of(self) {
            return target.set_index(key, value);
        }
        let Some(source) = self.class().find_collection().and_then(|hook| hook(self)) else {
            return Err(SourceError::Unsupported);
        };
        match key {
            IndexKey::Int(index) if source.set_at(*index, value) => Ok(()),
            IndexKey::Int(_) => Err(SourceError::InvalidValue),
            IndexKey::String(_) => Err(SourceError::Unsupported),
        }
    }

    fn subscribe_collection(&self, callback: VectorChangedFn, ctx: *mut c_void) -> u64 {
        if let Some(target) = target_of(self) {
            return target.subscribe_collection(callback, ctx);
        }
        self.class()
            .find_collection()
            .and_then(|hook| hook(self))
            .map_or(0, |source| source.add_vector_changed(callback, ctx))
    }

    fn unsubscribe_collection(&self, token: u64) {
        if let Some(target) = target_of(self) {
            target.unsubscribe_collection(token);
            return;
        }
        if let Some(source) = self.class().find_collection().and_then(|hook| hook(self)) {
            source.remove_vector_changed(token);
        }
    }
}

/// How a listener holds a source. WinUI wraps a Self or TemplatedParent source in a
/// `ValueWeakReference` ("We do not want to have a ref-cycle", BindingExpression_Partial.cpp:
/// 667-740) and the path steps unwrap it (PropertyAccessPathStep.cpp:205).
#[derive(Clone)]
pub(crate) enum HeldSource {
    Strong(BindingSource),
    /// A dependency object that is not an `ExternalObjectReference`.
    Weak(Weak<DependencyObject>),
}

impl HeldSource {
    /// Holds `object` weakly; a view-model behind an `ExternalObjectReference` stays strong.
    pub(crate) fn weak(object: &Strong<DependencyObject>) -> Self {
        match BindingSource::from_object(object) {
            BindingSource::Object(object) => HeldSource::Weak(object.downgrade()),
            bindable @ BindingSource::Bindable(_) => HeldSource::Strong(bindable),
        }
    }

    /// The source, or `None` once a weakly held object is gone.
    pub(crate) fn get(&self) -> Option<BindingSource> {
        match self {
            HeldSource::Strong(source) => Some(source.clone()),
            HeldSource::Weak(object) => object.upgrade().map(BindingSource::Object),
        }
    }
}

/// A held reference to a path's current source: either a dependency object (which uses the
/// blanket impl) or a view-model behind an `ExternalObjectReference`.
#[derive(Clone)]
pub enum BindingSource {
    Object(Strong<DependencyObject>),
    Bindable(Rc<dyn BindableObject>),
}

impl BindingSource {
    /// Wraps an object, unwrapping an `ExternalObjectReference` to the view-model it carries.
    pub fn from_object(object: &Strong<DependencyObject>) -> Self {
        match target_of(object) {
            Some(target) => BindingSource::Bindable(target),
            None => BindingSource::Object(object.clone()),
        }
    }

    /// Wraps a step value when it is an object; `None` for scalars, structs and null.
    pub fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Object(object) => Some(Self::from_object(object)),
            _ => None,
        }
    }

    fn bindable(&self) -> &dyn BindableObject {
        match self {
            BindingSource::Object(object) => &**object,
            BindingSource::Bindable(target) => &**target,
        }
    }

    /// Reads property `name` from the current source.
    pub fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        self.bindable().get(name)
    }

    /// Writes property `name` on the current source (TwoWay source update).
    pub fn set(&self, name: &str, value: Value) -> Result<(), SourceError> {
        self.bindable().set(name, value)
    }

    /// Writes the item at `key` (TwoWay indexer source update).
    pub fn set_index(&self, key: &IndexKey, value: Value) -> Result<(), SourceError> {
        self.bindable().set_index(key, value)
    }

    /// Subscribes to changes of property `name` on the current source.
    pub fn subscribe(&self, name: &str, callback: PropertyChangeFn, ctx: *mut c_void) -> u64 {
        self.bindable().subscribe(name, callback, ctx)
    }

    /// Removes the subscription registered for `name` under `token`.
    pub fn unsubscribe(&self, name: &str, token: u64) {
        self.bindable().unsubscribe(name, token);
    }

    /// Reads the item at `key` when the current source is a collection.
    pub fn get_index(&self, key: &IndexKey) -> Result<Option<Value>, SourceError> {
        self.bindable().get_index(key)
    }

    /// Subscribes to the current source's `VectorChanged` notification.
    pub fn subscribe_collection(&self, callback: VectorChangedFn, ctx: *mut c_void) -> u64 {
        self.bindable().subscribe_collection(callback, ctx)
    }

    /// An indexer must refresh even when app observers are quiet during a final Reset.
    pub(crate) fn subscribe_framework_collection(&self, callback: VectorChangedFn, ctx: *mut c_void) -> u64 {
        if let Self::Object(object) = self
            && let Some(source) = object.class().find_collection().and_then(|hook| hook(object))
        {
            return source.add_framework_vector_changed(callback, ctx);
        }
        self.subscribe_collection(callback, ctx)
    }

    /// Removes the `VectorChanged` subscription registered under `token`.
    pub fn unsubscribe_collection(&self, token: u64) {
        self.bindable().unsubscribe_collection(token);
    }

    /// Whether two sources are the same object/view-model instance.
    pub fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (BindingSource::Object(a), BindingSource::Object(b)) => a.ptr_eq(b),
            (BindingSource::Bindable(a), BindingSource::Bindable(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}
