//! `Microsoft.UI.Xaml.Controls.UIElementCollection`: a panel's child list with parent
//! management (TREE-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/Collection/UIElementCollection.cpp
//!   winui@14364e6c src/dxaml/xcp/components/Collection/DOCollection.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/UIElementCollection.cs
//! Implements: Microsoft.UI.Xaml.Controls.UIElementCollection
//!
//! The collection is a `DependencyObject` whose `class_data` holds its owner (weak) and one
//! non-generic [`ObservableVector`]. Every mutation validates the element before changing
//! anything: it must be a `UIElement`, must not already have a parent (WinUI
//! `AG_E_MANAGED_ELEMENT_ASSOCIATED`), and must not be the owner or an ancestor of the owner
//! (WinUI `CDOCollection::CycleCheck`). On success the child's weak parent link is set before
//! the vector mutation raises `VectorChanged`, and removing a child clears its parent link.

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_UIELEMENTCOLLECTION;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::observable_vector::{CollectionError, ObservableVector, VectorChangedFn};
use crate::ui_element::is_ui_element;

struct UIElementCollectionData {
    owner: Weak<DependencyObject>,
    vector: Rc<ObservableVector>,
}

static UI_ELEMENT_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_UIELEMENTCOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: None,
    on_property_changed: None,
    default_value: None,
    drain_class_data: Some(drain_collection_class_data),
};

fn drain_collection_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    let Some(vector) = object.class_data::<UIElementCollectionData, _>(|d| Rc::clone(&d.vector))
    else {
        return;
    };
    for value in vector.drain_items() {
        if let Value::Object(inner) = value {
            out.push(inner);
        }
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.UIElementCollection`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct UIElementCollection;

impl UIElementCollection {
    /// Creates an empty child collection owned by `owner` (WinUI `UIElementCollection(owner)`).
    pub(crate) fn create_with_owner(owner: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        let collection =
            DependencyObject::with_type(TypeIndex(TYPE_UIELEMENTCOLLECTION), &UI_ELEMENT_COLLECTION_VTABLE);
        collection.set_class_data(UIElementCollectionData {
            owner: owner.downgrade(),
            vector: Rc::new(ObservableVector::new()),
        });
        collection
    }

    fn vector(collection: &DependencyObject) -> Rc<ObservableVector> {
        collection
            .class_data::<UIElementCollectionData, _>(|d| Rc::clone(&d.vector))
            .expect("UIElementCollection carries an ObservableVector")
    }

    fn owner(collection: &DependencyObject) -> Option<Strong<DependencyObject>> {
        collection.class_data::<UIElementCollectionData, _>(|d| d.owner.upgrade()).flatten()
    }

    /// Validates `value` as a new child of `collection` before any mutation:
    /// it must be a `UIElement`, must have no parent, and must not create a cycle.
    fn check_child(
        collection: &DependencyObject,
        value: &Value,
    ) -> Result<(Strong<DependencyObject>, Strong<DependencyObject>), CollectionError> {
        let owner = Self::owner(collection).ok_or(CollectionError::Detached)?;
        let Value::Object(child) = value else {
            return Err(CollectionError::TypeMismatch);
        };
        if !is_ui_element(child) {
            return Err(CollectionError::TypeMismatch);
        }
        if child.parent().is_some() {
            return Err(CollectionError::AlreadyParented);
        }
        // CDOCollection::CycleCheck: walk the owner and its ancestors; the new child must not
        // appear among them.
        let mut ancestor = Some(owner.clone());
        while let Some(node) = ancestor {
            if node.ptr_eq(child) {
                return Err(CollectionError::Cycle);
            }
            ancestor = node.parent();
        }
        Ok((owner, child.clone()))
    }

    pub fn size(collection: &DependencyObject) -> u32 {
        Self::vector(collection).size()
    }

    pub fn get_at(collection: &DependencyObject, index: u32) -> Result<Value, CollectionError> {
        Self::vector(collection).get_at(index)
    }

    /// Appends `value` as the last child and returns its index.
    pub fn append(
        collection: &DependencyObject,
        value: Value,
    ) -> Result<u32, CollectionError> {
        let (owner, child) = Self::check_child(collection, &value)?;
        child.set_parent(Some(&owner));
        Ok(Self::vector(collection).append(value))
    }

    /// Inserts `value` at `index`; `index == size()` appends.
    pub fn insert_at(
        collection: &DependencyObject,
        index: u32,
        value: Value,
    ) -> Result<(), CollectionError> {
        let vector = Self::vector(collection);
        if index > vector.size() {
            return Err(CollectionError::OutOfRange);
        }
        let (owner, child) = Self::check_child(collection, &value)?;
        child.set_parent(Some(&owner));
        if let Err(error) = vector.insert_at(index, value) {
            child.set_parent(None);
            return Err(error);
        }
        Ok(())
    }

    /// Replaces the child at `index`; the old child's parent link is cleared.
    pub fn set_at(
        collection: &DependencyObject,
        index: u32,
        value: Value,
    ) -> Result<(), CollectionError> {
        let vector = Self::vector(collection);
        let old = vector.get_at(index)?;
        let (owner, child) = Self::check_child(collection, &value)?;
        child.set_parent(Some(&owner));
        vector.set_at(index, value)?;
        if let Value::Object(old_child) = old
            && old_child.parent().is_some_and(|parent| parent.ptr_eq(&owner))
        {
            old_child.set_parent(None);
        }
        Ok(())
    }

    /// Removes the child at `index` and clears its parent link.
    pub fn remove_at(collection: &DependencyObject, index: u32) -> Result<(), CollectionError> {
        let vector = Self::vector(collection);
        let value = vector.get_at(index)?;
        if let Value::Object(child) = &value {
            child.set_parent(None);
        }
        vector.remove_at(index)
    }

    /// Removes the last child and clears its parent link.
    pub fn remove_at_end(collection: &DependencyObject) -> Result<(), CollectionError> {
        let vector = Self::vector(collection);
        let size = vector.size();
        let Some(index) = size.checked_sub(1) else {
            return Err(CollectionError::OutOfRange);
        };
        let value = vector.get_at(index)?;
        if let Value::Object(child) = &value {
            child.set_parent(None);
        }
        vector.remove_at_end()
    }

    /// Removes the first child equal to `value`, returning whether one was found.
    pub fn remove(collection: &DependencyObject, value: &Value) -> bool {
        let index = Self::vector(collection).index_of(value);
        if index < 0 {
            return false;
        }
        Self::remove_at(collection, index as u32).is_ok()
    }

    /// Removes every child and clears their parent links, raising `Reset(0)`.
    pub fn clear(collection: &DependencyObject) {
        let vector = Self::vector(collection);
        let size = vector.size();
        for index in 0..size {
            if let Ok(Value::Object(child)) = vector.get_at(index) {
                child.set_parent(None);
            }
        }
        vector.clear();
    }

    pub fn index_of(collection: &DependencyObject, value: &Value) -> i32 {
        Self::vector(collection).index_of(value)
    }

    /// Replaces every child; every value is validated before any existing parent is cleared.
    pub fn replace_all(
        collection: &DependencyObject,
        items: Vec<Value>,
    ) -> Result<(), CollectionError> {
        let owner = Self::owner(collection).ok_or(CollectionError::Detached)?;
        let mut checked: Vec<Strong<DependencyObject>> = Vec::with_capacity(items.len());
        for value in &items {
            let (_, child) = Self::check_child(collection, value)?;
            if checked.iter().any(|seen| seen.ptr_eq(&child)) {
                return Err(CollectionError::AlreadyParented);
            }
            checked.push(child);
        }
        let vector = Self::vector(collection);
        let size = vector.size();
        for index in 0..size {
            if let Ok(Value::Object(old)) = vector.get_at(index) {
                old.set_parent(None);
            }
        }
        for child in &checked {
            child.set_parent(Some(&owner));
        }
        vector.replace_all(items);
        Ok(())
    }

    pub fn add_vector_changed(
        collection: &DependencyObject,
        callback: VectorChangedFn,
        ctx: *mut std::ffi::c_void,
    ) -> u64 {
        Self::vector(collection).add_vector_changed(callback, ctx)
    }

    pub fn remove_vector_changed(collection: &DependencyObject, token: u64) {
        Self::vector(collection).remove_vector_changed(token);
    }
}
