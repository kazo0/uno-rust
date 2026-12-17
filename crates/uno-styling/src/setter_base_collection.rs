//! `Microsoft.UI.Xaml.SetterBaseCollection` (RES-03): the typed collection behind
//! `Style.Setters`.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/Collection/SetterBaseCollection.cpp
//!   winui@14364e6c src/dxaml/xcp/components/Collection/Inc/setterbasecollection.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/SetterBaseCollection.cs
//! Implements: Microsoft.UI.Xaml.SetterBaseCollection
//!
//! `Add`/`Insert`/`SetItem` validate the collection's sealed state (`ValidateItem`): once the
//! owning style is sealed, adding a setter throws ([`StyleError::Sealed`]). `RemoveAt`, `Remove`
//! and `Clear` stay allowed, matching Uno's `DependencyObjectCollection` (Uno
//! `Given_Style.When_Sealed_Style_Remove`). `OnAdded` seals a `Setter` whose `Target` is `None`
//! (Uno `SetterBaseCollection.OnAdded`).

use std::cell::RefCell;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_SETTERBASECOLLECTION_ISSEALED, TYPE_DEPENDENCYOBJECT, TYPE_SETTERBASECOLLECTION,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::setter::Setter;
use crate::style::StyleError;

static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

pub(crate) static SETTER_BASE_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SETTERBASECOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_collection),
    drain_class_data: Some(drain_collection),
    ..ClassVTable::EMPTY
};

#[derive(Default)]
struct CollectionData {
    items: Vec<Strong<DependencyObject>>,
    sealed: bool,
}

fn create_collection(type_index: TypeIndex) -> Strong<DependencyObject> {
    let collection = DependencyObject::with_type(type_index, &SETTER_BASE_COLLECTION_VTABLE);
    collection.set_class_data(RefCell::new(CollectionData::default()));
    collection
}

fn drain_collection(collection: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let items = collection
        .class_data_mut::<RefCell<CollectionData>, _>(|data| std::mem::take(&mut data.borrow_mut().items))
        .unwrap_or_default();
    out.extend(items);
}

fn with_data<R>(collection: &DependencyObject, f: impl FnOnce(&CollectionData) -> R) -> Option<R> {
    collection.class_data::<RefCell<CollectionData>, R>(|data| f(&data.borrow()))
}

fn with_data_mut<R>(
    collection: &DependencyObject,
    f: impl FnOnce(&mut CollectionData) -> R,
) -> Option<R> {
    collection.class_data::<RefCell<CollectionData>, R>(|data| f(&mut data.borrow_mut()))
}

/// Entry points for `Microsoft.UI.Xaml.SetterBaseCollection`; instances are
/// `Strong<DependencyObject>`.
pub struct SetterBaseCollection;

impl SetterBaseCollection {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SETTER_BASE_COLLECTION_VTABLE
    }

    /// Creates an empty collection.
    pub fn create() -> Strong<DependencyObject> {
        create_collection(TypeIndex(TYPE_SETTERBASECOLLECTION))
    }

    /// `IsSealed`: whether the owning style has been sealed.
    pub fn is_sealed(collection: &DependencyObject) -> bool {
        with_data(collection, |data| data.sealed).unwrap_or(false)
    }

    /// Number of setters in the collection.
    pub fn len(collection: &DependencyObject) -> usize {
        with_data(collection, |data| data.items.len()).unwrap_or(0)
    }

    /// Whether the collection is empty.
    pub fn is_empty(collection: &DependencyObject) -> bool {
        Self::len(collection) == 0
    }

    /// The setter at `index`.
    pub fn get_at(collection: &DependencyObject, index: usize) -> Option<Strong<DependencyObject>> {
        with_data(collection, |data| data.items.get(index).cloned()).flatten()
    }

    /// Every setter, in insertion order.
    pub fn items(collection: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        with_data(collection, |data| data.items.clone()).unwrap_or_default()
    }

    fn validate_item(collection: &DependencyObject, item: &DependencyObject) -> Result<(), StyleError> {
        if !Setter::is_setter(item) {
            return Err(StyleError::NotASetter);
        }
        if Self::is_sealed(collection) {
            return Err(StyleError::Sealed);
        }
        Ok(())
    }

    /// `OnAdded`: a `Setter` with no `Target` is sealed when added to a collection (Uno
    /// `SetterBaseCollection.OnAdded`).
    fn on_added(item: &DependencyObject) {
        if Setter::is_setter(item) && Setter::target(item).is_none() {
            let _ = Setter::seal(item);
        }
    }

    /// `SetterBaseCollection.Add`: appends `setter`; refused once the collection is sealed.
    pub fn add(
        collection: &DependencyObject,
        setter: &Strong<DependencyObject>,
    ) -> Result<(), StyleError> {
        Self::validate_item(collection, setter)?;
        with_data_mut(collection, |data| data.items.push(setter.clone()));
        Self::on_added(setter);
        Ok(())
    }

    /// `SetterBaseCollection.Insert`: inserts `setter` at `index`; refused once sealed.
    pub fn insert(
        collection: &DependencyObject,
        index: usize,
        setter: &Strong<DependencyObject>,
    ) -> Result<(), StyleError> {
        Self::validate_item(collection, setter)?;
        with_data_mut(collection, |data| {
            let index = index.min(data.items.len());
            data.items.insert(index, setter.clone());
        });
        Self::on_added(setter);
        Ok(())
    }

    /// `SetterBaseCollection.SetItem`: replaces the setter at `index`; refused once sealed.
    pub fn set_item(
        collection: &DependencyObject,
        index: usize,
        setter: &Strong<DependencyObject>,
    ) -> Result<(), StyleError> {
        Self::validate_item(collection, setter)?;
        let replaced = with_data_mut(collection, |data| {
            if index < data.items.len() {
                data.items[index] = setter.clone();
                true
            } else {
                false
            }
        })
        .unwrap_or(false);
        if replaced {
            Self::on_added(setter);
            Ok(())
        } else {
            Err(StyleError::IndexOutOfRange)
        }
    }

    /// `SetterBaseCollection.RemoveAt`: removes the setter at `index`.
    pub fn remove_at(collection: &DependencyObject, index: usize) -> Option<Strong<DependencyObject>> {
        with_data_mut(collection, |data| {
            (index < data.items.len()).then(|| data.items.remove(index))
        })
        .flatten()
    }

    /// `SetterBaseCollection.Remove`: removes `setter` by identity.
    pub fn remove(collection: &DependencyObject, setter: &DependencyObject) -> bool {
        with_data_mut(collection, |data| {
            let Some(index) = data
                .items
                .iter()
                .position(|candidate| std::ptr::eq(&**candidate, setter))
            else {
                return false;
            };
            data.items.remove(index);
            true
        })
        .unwrap_or(false)
    }

    /// `SetterBaseCollection.Clear`: empties the collection (allowed while sealed, matching
    /// Uno's `DependencyObjectCollection.Clear`).
    pub fn clear(collection: &DependencyObject) {
        with_data_mut(collection, |data| data.items.clear());
    }

    /// `SetterBaseCollection.Seal`: marks the collection sealed, mirrors the read-only
    /// `IsSealed` DP, and seals every setter it holds (idempotent).
    pub(crate) fn seal(collection: &DependencyObject) {
        let items = with_data_mut(collection, |data| {
            if data.sealed {
                return Vec::new();
            }
            data.sealed = true;
            data.items.clone()
        })
        .unwrap_or_default();
        let _ = collection
            .set_value_internal(PropertyIndex(PROP_SETTERBASECOLLECTION_ISSEALED), Value::Bool(true));
        for item in items {
            let _ = Setter::seal(&item);
        }
    }
}
