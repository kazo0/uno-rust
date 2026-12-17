//! `Microsoft.UI.Xaml.Media.TransformGroup` and `TransformCollection`: a group of 2D
//! transforms compounded in order (LAYT-06).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/transforms/TransformGroup.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/TransformGroup.cpp
//!   winui@14364e6c src/dxaml/xcp/components/transforms/TransformCollection.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/TransformGroup.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/TransformGroup.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/TransformCollection.cs
//! Implements: Microsoft.UI.Xaml.Media.TransformGroup, Microsoft.UI.Xaml.Media.TransformCollection
//!
//! `CTransformGroup::UpdateCachedTransform` (`TransformGroup.cpp:82-102`) multiplies each child
//! transform's matrix in order (`m_groupMatrix.Append(childMatrix)`), starting from identity.
//! The read-only `Value` property returns that matrix (`CTransformGroup::GetTransformValue`).
//! A child's property change notifies the group (the group registers itself as a weak owner of
//! each child) which notifies its own owners; a collection mutation re-registers the changed
//! children and notifies the group's owners. Cycles are refused at insertion
//! (`CTransformCollection::CycleCheck`, `TransformCollection.cpp:1024-1050`).

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_TRANSFORMGROUP_CHILDREN, PROP_TRANSFORMGROUP_VALUE, TYPE_TRANSFORM,
    TYPE_TRANSFORMCOLLECTION, TYPE_TRANSFORMGROUP,
};
use uno_props::{
    ClassVTable, DependencyObject, PropertyChange, PropertyError, StructValue, Value,
};
use uno_types::Matrix;

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::observable_vector::{CollectionError, ObservableVector, as_collection_source};
use crate::transform::{
    IDENTITY_3X2, TRANSFORM_VTABLE, Transform, install_transform_data, mat3x2_mul,
    notify_transform_changed, register_transform_owner, transform_validate_set,
    unregister_transform_owner,
};

fn address(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

// --- TransformCollection --------------------------------------------------------------------

struct TransformCollectionData {
    owner: Option<Weak<DependencyObject>>,
    vector: Rc<ObservableVector>,
}

pub(crate) static TRANSFORM_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TRANSFORMCOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_transform_collection),
    drain_class_data: Some(drain_transform_collection),
    collection: Some(collection_source),
    ..ClassVTable::EMPTY
};

fn collection_source(object: &DependencyObject) -> Option<Rc<dyn uno_props::CollectionSource>> {
    object.class_data::<TransformCollectionData, _>(|data| as_collection_source(&data.vector))
}

fn create_transform_collection(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &TRANSFORM_COLLECTION_VTABLE);
    object.set_class_data(TransformCollectionData {
        owner: None,
        vector: Rc::new(ObservableVector::new()),
    });
    object
}

fn drain_transform_collection(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let Some(vector) =
        object.class_data::<TransformCollectionData, _>(|data| Rc::clone(&data.vector))
    else {
        return;
    };
    for value in vector.drain_items() {
        if let Value::Object(inner) = value {
            out.push(inner);
        }
    }
}

fn collection_data(
    collection: &DependencyObject,
) -> Option<(Option<Strong<DependencyObject>>, Rc<ObservableVector>)> {
    collection.class_data::<TransformCollectionData, _>(|data| {
        (
            data.owner.as_ref().and_then(Weak::upgrade),
            Rc::clone(&data.vector),
        )
    })
}

fn owner_weak(collection: &DependencyObject) -> Option<Weak<DependencyObject>> {
    collection.class_data::<TransformCollectionData, _>(|data| data.owner.clone()).flatten()
}

fn check_transform(value: &Value) -> Result<Strong<DependencyObject>, CollectionError> {
    match value {
        Value::Object(object) if is_assignable_from(TypeIndex(TYPE_TRANSFORM), object.type_index()) => {
            Ok(object.clone())
        }
        _ => Err(CollectionError::TypeMismatch),
    }
}

/// `CTransformCollection::CycleCheck` (`TransformCollection.cpp:1024-1050`): a group cannot
/// contain itself or a group that (transitively) contains it.
fn would_cycle(owner: &Strong<DependencyObject>, candidate: &Strong<DependencyObject>) -> bool {
    let owner_ptr = address(owner);
    let mut stack = vec![candidate.clone()];
    let mut visited = Vec::new();
    while let Some(current) = stack.pop() {
        let ptr = address(&current);
        if ptr == owner_ptr {
            return true;
        }
        if visited.contains(&ptr) {
            continue;
        }
        visited.push(ptr);
        if TransformGroup::is_group(&current)
            && let Some(children) = TransformGroup::children(&current)
        {
            for value in TransformCollection::items(&children) {
                if let Value::Object(child) = value {
                    stack.push(child);
                }
            }
        }
    }
    false
}

/// Attaches/detaches a child transform's owner link and notifies the owning group.
fn after_change(collection: &DependencyObject, added: &[Value], removed: &[Value]) {
    let Some((owner, _)) = collection_data(collection) else {
        return;
    };
    let Some(owner) = owner else {
        return;
    };
    for value in removed {
        if let Value::Object(transform) = value
            && Transform::is_transform(transform)
        {
            unregister_transform_owner(transform, &owner);
        }
    }
    for value in added {
        if let Value::Object(transform) = value
            && Transform::is_transform(transform)
        {
            register_transform_owner(transform, owner.downgrade());
        }
    }
    notify_transform_changed(&owner);
}

/// Entry points for `Microsoft.UI.Xaml.Media.TransformCollection`.
pub struct TransformCollection;

impl TransformCollection {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TRANSFORM_COLLECTION_VTABLE
    }

    /// Creates an empty, unowned `TransformCollection`.
    pub fn create() -> Strong<DependencyObject> {
        create_transform_collection(TypeIndex(TYPE_TRANSFORMCOLLECTION))
    }

    /// Creates an empty `TransformCollection` owned by `owner` (a `TransformGroup`).
    pub(crate) fn create_with_owner(owner: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        let collection = create_transform_collection(TypeIndex(TYPE_TRANSFORMCOLLECTION));
        collection.set_class_data(TransformCollectionData {
            owner: Some(owner.downgrade()),
            vector: Rc::new(ObservableVector::new()),
        });
        collection
    }

    fn vector(collection: &DependencyObject) -> Rc<ObservableVector> {
        collection
            .class_data::<TransformCollectionData, _>(|data| Rc::clone(&data.vector))
            .expect("TransformCollection carries an ObservableVector")
    }

    /// Number of transforms in the collection.
    pub fn size(collection: &DependencyObject) -> u32 {
        Self::vector(collection).size()
    }

    /// The item at `index`.
    pub fn get_at(collection: &DependencyObject, index: u32) -> Result<Value, CollectionError> {
        Self::vector(collection).get_at(index)
    }

    /// A snapshot of every item, in order.
    pub fn items(collection: &DependencyObject) -> Vec<Value> {
        let vector = Self::vector(collection);
        (0..vector.size())
            .filter_map(|index| vector.get_at(index).ok())
            .collect()
    }

    /// Appends a `Transform` and returns its index.
    pub fn append(
        collection: &DependencyObject,
        value: Value,
    ) -> Result<u32, CollectionError> {
        let transform = check_transform(&value)?;
        if let Some((Some(owner), _)) = collection_data(collection)
            && would_cycle(&owner, &transform)
        {
            return Err(CollectionError::Cycle);
        }
        let index = Self::vector(collection).append(value.clone());
        after_change(collection, &[value], &[]);
        Ok(index)
    }

    /// Inserts a `Transform` at `index`; `index == size()` appends.
    pub fn insert_at(
        collection: &DependencyObject,
        index: u32,
        value: Value,
    ) -> Result<(), CollectionError> {
        let transform = check_transform(&value)?;
        if let Some((Some(owner), _)) = collection_data(collection)
            && would_cycle(&owner, &transform)
        {
            return Err(CollectionError::Cycle);
        }
        Self::vector(collection).insert_at(index, value.clone())?;
        after_change(collection, &[value], &[]);
        Ok(())
    }

    /// Replaces the `Transform` at `index`.
    pub fn set_at(
        collection: &DependencyObject,
        index: u32,
        value: Value,
    ) -> Result<(), CollectionError> {
        let transform = check_transform(&value)?;
        if let Some((Some(owner), _)) = collection_data(collection)
            && would_cycle(&owner, &transform)
        {
            return Err(CollectionError::Cycle);
        }
        let old = Self::vector(collection).get_at(index)?;
        Self::vector(collection).set_at(index, value.clone())?;
        after_change(collection, &[value], &[old]);
        Ok(())
    }

    /// Removes the item at `index`.
    pub fn remove_at(collection: &DependencyObject, index: u32) -> Result<(), CollectionError> {
        let old = Self::vector(collection).get_at(index)?;
        Self::vector(collection).remove_at(index)?;
        after_change(collection, &[], &[old]);
        Ok(())
    }

    /// Removes the last item.
    pub fn remove_at_end(collection: &DependencyObject) -> Result<(), CollectionError> {
        let vector = Self::vector(collection);
        let size = vector.size();
        let old = if size == 0 {
            return Err(CollectionError::OutOfRange);
        } else {
            vector.get_at(size - 1)?
        };
        vector.remove_at_end()?;
        after_change(collection, &[], &[old]);
        Ok(())
    }

    /// Removes every item (`Clear()`); Uno reports a `Reset` without the removed items, so the
    /// snapshot is taken first to release the child owner links.
    pub fn clear(collection: &DependencyObject) -> Result<(), CollectionError> {
        let removed = Self::items(collection);
        Self::vector(collection).clear();
        after_change(collection, &[], &removed);
        Ok(())
    }
}

// --- TransformGroup -------------------------------------------------------------------------

pub(crate) static TRANSFORM_GROUP_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TRANSFORMGROUP),
    base: Some(&TRANSFORM_VTABLE),
    create: Some(create_transform_group),
    validate_set: Some(transform_validate_set),
    on_property_changed: Some(transform_group_property_changed),
    default_value: Some(transform_group_default_value),
    ..ClassVTable::EMPTY
};

fn create_transform_group(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &TRANSFORM_GROUP_VTABLE);
    install_transform_data(&object);
    let collection = TransformCollection::create_with_owner(&object);
    object
        .set_value(
            PropertyIndex(PROP_TRANSFORMGROUP_CHILDREN),
            Value::Object(collection),
        )
        .expect("TransformGroup.Children");
    object
}

/// Re-wires child owner links when `Children` is replaced, then notifies the group's owners.
fn sync_child_owners(object: &DependencyObject, old: &Value, new: &Value) {
    if let Value::Object(old_collection) = old {
        for value in TransformCollection::items(old_collection) {
            if let Value::Object(transform) = value
                && Transform::is_transform(&transform)
            {
                unregister_transform_owner(&transform, object);
            }
        }
    }
    if let Value::Object(new_collection) = new
        && let Some(owner) = owner_weak(new_collection)
    {
        for value in TransformCollection::items(new_collection) {
            if let Value::Object(transform) = value
                && Transform::is_transform(&transform)
            {
                register_transform_owner(&transform, owner.clone());
            }
        }
    }
}

fn transform_group_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = TRANSFORM_GROUP_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    if change.property == PropertyIndex(PROP_TRANSFORMGROUP_CHILDREN) {
        sync_child_owners(object, &change.old_value, &change.new_value);
        notify_transform_changed(object);
    }
}

/// `TransformGroup.Value`: the current compounded matrix (read-only, computed on read).
fn transform_group_default_value(
    object: &DependencyObject,
    property: PropertyIndex,
) -> Option<Value> {
    if property == PropertyIndex(PROP_TRANSFORMGROUP_VALUE) {
        let m = matrix(object);
        return Some(Value::Struct(StructValue::Matrix(Matrix {
            m11: m[0] as f64,
            m12: m[1] as f64,
            m21: m[2] as f64,
            m22: m[3] as f64,
            offset_x: m[4] as f64,
            offset_y: m[5] as f64,
        })));
    }
    TRANSFORM_GROUP_VTABLE
        .base
        .and_then(|base| base.default_value)
        .and_then(|hook| hook(object, property))
}

/// `CTransformGroup::UpdateCachedTransform` (`TransformGroup.cpp:82-102`): the children's
/// matrices multiplied in order.
pub(crate) fn matrix(group: &DependencyObject) -> [f32; 6] {
    let mut result = IDENTITY_3X2;
    let Some(children) = TransformGroup::children(group) else {
        return result;
    };
    for value in TransformCollection::items(&children) {
        if let Value::Object(child) = value
            && Transform::is_transform(&child)
        {
            result = mat3x2_mul(&result, &Transform::matrix(&child));
        }
    }
    result
}

/// Entry points for `Microsoft.UI.Xaml.Media.TransformGroup`.
pub struct TransformGroup;

impl TransformGroup {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TRANSFORM_GROUP_VTABLE
    }

    /// Creates a `TransformGroup` with an empty `Children` collection.
    pub fn create() -> Strong<DependencyObject> {
        create_transform_group(TypeIndex(TYPE_TRANSFORMGROUP))
    }

    /// Whether `object` is a `TransformGroup`.
    pub fn is_group(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_TRANSFORMGROUP), object.type_index())
    }

    /// The group's `Children` collection.
    pub fn children(group: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match group.get_value(PropertyIndex(PROP_TRANSFORMGROUP_CHILDREN)) {
            Value::Object(collection) => Some(collection),
            _ => None,
        }
    }

    /// Replaces the group's `Children` collection.
    pub fn set_children(
        group: &DependencyObject,
        children: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        let value = match children {
            Some(children) => Value::Object(children.clone()),
            None => Value::Null,
        };
        group.set_value(PropertyIndex(PROP_TRANSFORMGROUP_CHILDREN), value)
    }
}
