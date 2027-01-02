//! `Microsoft.UI.Xaml.Controls.ItemCollection`: the untyped collection of `ItemsControl`
//! items (OBJM-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/Collection/ItemCollection.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ItemCollection.cs
//! Implements: Microsoft.UI.Xaml.Controls.ItemCollection
//!
//! WinUI's `CItemCollection` derives from `CDOCollection` and holds any `CDependencyObject`;
//! Uno's `ItemCollection` is the managed list behind `ItemsControl.Items`, holding any
//! `object` and raising `VectorChanged`. This is the same non-generic [`ObservableVector`] as
//! `DependencyObjectCollection`, without the `DependencyObject`-only check. The `ItemsSource`
//! projection (`SetItemsSource`, the `ItemsSource`-is-set guard) belongs to `ItemsControl`
//! (plan 02-12/phase 7) and is not part of this collection.

use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_ITEMCOLLECTION;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::observable_vector::{
    CollectionError, ObservableVector, VectorChangedFn, class_data_collection, class_data_vector,
    drain_vector_class_data,
};

static ITEM_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMCOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_item_collection),
    drain_class_data: Some(drain_vector_class_data),
    collection: Some(class_data_collection),
    ..ClassVTable::EMPTY
};

fn create_item_collection(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &ITEM_COLLECTION_VTABLE);
    object.set_class_data(Rc::new(ObservableVector::new()));
    object
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ItemCollection`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct ItemCollection;

impl ItemCollection {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEM_COLLECTION_VTABLE
    }

    /// Creates an empty collection.
    pub fn create() -> Strong<DependencyObject> {
        create_item_collection(TypeIndex(TYPE_ITEMCOLLECTION))
    }

    fn vector(collection: &DependencyObject) -> Rc<ObservableVector> {
        class_data_vector(collection).expect("ItemCollection carries an ObservableVector")
    }

    pub fn size(collection: &DependencyObject) -> u32 {
        Self::vector(collection).size()
    }

    pub fn get_at(collection: &DependencyObject, index: u32) -> Result<Value, CollectionError> {
        Self::vector(collection).get_at(index)
    }

    pub fn set_at(
        collection: &DependencyObject,
        index: u32,
        value: Value,
    ) -> Result<(), CollectionError> {
        Self::vector(collection).set_at(index, value)
    }

    pub fn insert_at(
        collection: &DependencyObject,
        index: u32,
        value: Value,
    ) -> Result<(), CollectionError> {
        Self::vector(collection).insert_at(index, value)
    }

    pub fn append(collection: &DependencyObject, value: Value) -> u32 {
        Self::vector(collection).append(value)
    }

    pub fn remove_at(collection: &DependencyObject, index: u32) -> Result<(), CollectionError> {
        Self::vector(collection).remove_at(index)
    }

    pub fn remove_at_end(collection: &DependencyObject) -> Result<(), CollectionError> {
        Self::vector(collection).remove_at_end()
    }

    pub fn remove(collection: &DependencyObject, value: &Value) -> bool {
        Self::vector(collection).remove(value)
    }

    pub fn clear(collection: &DependencyObject) {
        Self::vector(collection).clear();
    }

    pub fn index_of(collection: &DependencyObject, value: &Value) -> i32 {
        Self::vector(collection).index_of(value)
    }

    pub fn replace_all(collection: &DependencyObject, items: Vec<Value>) {
        Self::vector(collection).replace_all(items);
    }

    pub fn add_vector_changed(
        collection: &DependencyObject,
        callback: VectorChangedFn,
        ctx: *mut c_void,
    ) -> u64 {
        Self::vector(collection).add_observer(callback, ctx, uno_props::handler_nesting::Listener::App)
    }

    /// Control state and realized containers must follow Items even during loop recovery.
    pub(crate) fn add_framework_vector_changed(
        collection: &DependencyObject,
        callback: VectorChangedFn,
        ctx: *mut c_void,
    ) -> u64 {
        Self::vector(collection).add_vector_changed(callback, ctx)
    }

    pub fn remove_vector_changed(collection: &DependencyObject, token: u64) {
        Self::vector(collection).remove_vector_changed(token);
    }
}
