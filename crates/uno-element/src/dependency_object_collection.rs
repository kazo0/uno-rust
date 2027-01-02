//! `Microsoft.UI.Xaml.DependencyObjectCollection`: an activatable collection of
//! `DependencyObject`s that raises `VectorChanged` (OBJM-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/DependencyObjectCollection.cpp
//!   winui@14364e6c src/dxaml/xcp/components/Collection/DOCollection.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObjectCollection.cs
//! Implements: Microsoft.UI.Xaml.DependencyObjectCollection
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObjectCollection.cs
//!
//! WinUI's `CDOCollection` derives from `CDependencyObject` and holds `CDependencyObject*`
//! items, raising `DependencyObject_OnCollectionChanged` on every mutation. Uno's
//! `DependencyObjectCollection` is the same shape over `DependencyObject` items. Here the
//! object is a `DependencyObject` whose `class_data` holds one non-generic [`ObservableVector`];
//! the typed accessors check that every inserted value is a [`Value::Object`], and
//! `drain_class_data` moves the items into the iterative release worklist.

use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{TYPE_DEPENDENCYOBJECT, TYPE_DEPENDENCYOBJECTCOLLECTION};
use uno_props::{ClassVTable, CollectionSource, DependencyObject, Value};

use crate::observable_vector::{
    CollectionError, ObservableVector, VectorChangedFn, class_data_collection, class_data_vector,
    drain_vector_class_data,
};

pub(crate) static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

static DEPENDENCY_OBJECT_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECTCOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_dependency_object_collection),
    drain_class_data: Some(drain_vector_class_data),
    collection: Some(class_data_collection),
    ..ClassVTable::EMPTY
};

fn create_dependency_object_collection(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &DEPENDENCY_OBJECT_COLLECTION_VTABLE);
    object.set_class_data(Rc::new(ObservableVector::new()));
    object
}

/// Entry points for `Microsoft.UI.Xaml.DependencyObjectCollection`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct DependencyObjectCollection;

impl DependencyObjectCollection {
    /// The class vtable, for activation by name (plan 02-12).
    pub const fn class_vtable() -> &'static ClassVTable {
        &DEPENDENCY_OBJECT_COLLECTION_VTABLE
    }

    /// Creates an empty collection.
    pub fn create() -> Strong<DependencyObject> {
        create_dependency_object_collection(TypeIndex(TYPE_DEPENDENCYOBJECTCOLLECTION))
    }

    fn vector(collection: &DependencyObject) -> Rc<ObservableVector> {
        class_data_vector(collection).expect("DependencyObjectCollection carries an ObservableVector")
    }

    fn check(value: &Value) -> Result<(), CollectionError> {
        if matches!(value, Value::Object(_)) {
            Ok(())
        } else {
            Err(CollectionError::TypeMismatch)
        }
    }

    pub fn size(collection: &DependencyObject) -> u32 {
        Self::vector(collection).size()
    }

    pub fn get_at(collection: &DependencyObject, index: u32) -> Result<Value, CollectionError> {
        Self::vector(collection).get_at(index)
    }

    /// Replaces the item at `index`; a non-`DependencyObject` value is rejected.
    pub fn set_at(
        collection: &DependencyObject,
        index: u32,
        value: Value,
    ) -> Result<(), CollectionError> {
        Self::check(&value)?;
        Self::vector(collection).set_at(index, value)
    }

    /// Inserts `value` at `index`; a non-`DependencyObject` value is rejected.
    pub fn insert_at(
        collection: &DependencyObject,
        index: u32,
        value: Value,
    ) -> Result<(), CollectionError> {
        Self::check(&value)?;
        Self::vector(collection).insert_at(index, value)
    }

    /// Appends `value` and returns its index; a non-`DependencyObject` value is rejected.
    pub fn append(collection: &DependencyObject, value: Value) -> Result<u32, CollectionError> {
        Self::check(&value)?;
        Ok(Self::vector(collection).append(value))
    }

    pub fn remove_at(collection: &DependencyObject, index: u32) -> Result<(), CollectionError> {
        Self::vector(collection).remove_at(index)
    }

    pub fn remove_at_end(collection: &DependencyObject) -> Result<(), CollectionError> {
        Self::vector(collection).remove_at_end()
    }

    /// Removes the first item equal to `value`, returning whether one was found.
    pub fn remove(collection: &DependencyObject, value: &Value) -> bool {
        Self::vector(collection).remove(value)
    }

    pub fn clear(collection: &DependencyObject) {
        Self::vector(collection).clear();
    }

    pub fn index_of(collection: &DependencyObject, value: &Value) -> i32 {
        Self::vector(collection).index_of(value)
    }

    /// Replaces every item; every value must be a `DependencyObject`.
    pub fn replace_all(
        collection: &DependencyObject,
        items: Vec<Value>,
    ) -> Result<(), CollectionError> {
        for value in &items {
            Self::check(value)?;
        }
        Self::vector(collection).replace_all(items);
        Ok(())
    }

    pub fn add_vector_changed(
        collection: &DependencyObject,
        callback: VectorChangedFn,
        ctx: *mut c_void,
    ) -> u64 {
        Self::vector(collection).add_vector_changed(callback, ctx)
    }

    pub(crate) fn add_framework_vector_changed(
        collection: &DependencyObject,
        callback: VectorChangedFn,
        ctx: *mut c_void,
    ) -> u64 {
        Self::vector(collection).add_framework_vector_changed(callback, ctx)
    }

    pub fn remove_vector_changed(collection: &DependencyObject, token: u64) {
        Self::vector(collection).remove_vector_changed(token);
    }
}
