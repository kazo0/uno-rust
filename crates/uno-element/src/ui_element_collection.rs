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
//! the vector mutation raises `VectorChanged`, and removing a child clears its parent link
//! only when that link names the collection's owner.
//!
//! When the owner is live, an added child's subtree enters the live tree after the mutation
//! and the Loaded raise is requested for the next tick (`CUIElementCollection::OnAddToCollection`,
//! UIElementCollection.cpp:80-95); a removed child's subtree leaves before its parent link is
//! cleared. A change to a live owner fails with `NoDispatcherQueue`, before any mutation, when
//! the thread has no queue to raise Loaded/Unloaded from.

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_UIELEMENTCOLLECTION;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::event_manager::{has_dispatcher, request_raise_loaded_on_next_tick};
use crate::live_tree::{self, is_live};
use crate::observable_vector::{
    CollectionError, ObservableVector, VectorChangedFn, as_collection_source,
};
use crate::ui_element::{UIElement, is_self_or_ancestor, is_ui_element};

/// A live owner's children can change only when Loaded/Unloaded can be raised.
fn check_live_owner(owner: Option<&Strong<DependencyObject>>) -> Result<(), CollectionError> {
    if owner.is_some_and(is_live) && !has_dispatcher() {
        return Err(CollectionError::NoDispatcherQueue);
    }
    Ok(())
}

/// A child was added under `owner`: enter it when the owner is live. App code that ran since then
/// may have removed it again, for example while the child that it replaces left.
fn child_added(owner: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    if is_live(owner) && child.parent().is_some_and(|parent| parent.ptr_eq(owner)) {
        live_tree::enter(child);
        // `check_live_owner` ran before the mutation, so a queue exists.
        let _ = request_raise_loaded_on_next_tick();
    }
}

/// A child of `owner` is being removed: leaves it when it is live and clears its parent link.
/// Returns false when app code that ran while it left has put it into a live tree again.
fn child_removing(owner: &DependencyObject, child: &Strong<DependencyObject>) -> bool {
    if is_live(child) {
        live_tree::leave(child);
        if is_live(child) {
            return false;
        }
    }
    if child.parent().is_some_and(|parent| std::ptr::eq(&*parent, owner)) {
        child.set_parent(None);
    }
    true
}

/// Detaches a removed child: leaves it when live and clears its parent link only when that
/// link names `owner` (a stolen child keeps its other parent). A child removed from a live
/// container that declares an `AddDeleteThemeTransition` is handed to a `TransitionTarget`
/// instead (the layout manager owns its leave sequence until the out-animation completes).
/// Returns false when the child is in a live tree again, see [`child_removing`].
fn detach_child(owner: Option<&Strong<DependencyObject>>, value: &Value) -> bool {
    let (Some(owner), Value::Object(child)) = (owner, value) else {
        return true;
    };
    if !child.parent().is_some_and(|parent| parent.ptr_eq(owner))
        || crate::layout_manager::begin_delete_transition(owner, child)
    {
        return true;
    }
    child_removing(owner, child)
}

/// Every item. App code that runs while one leaves may change the vector.
fn items_of(vector: &ObservableVector) -> Vec<Value> {
    (0..vector.size()).filter_map(|index| vector.get_at(index).ok()).collect()
}

/// Detaches every child, and returns those that the collection still has: the ones that app code
/// added or put back while the others left. A child that it added again before its first entry was
/// taken out is in the vector twice; the last entry counts.
fn detach_children(owner: Option<&Strong<DependencyObject>>, vector: &ObservableVector) -> Vec<Value> {
    for value in items_of(vector) {
        detach_child(owner, &value);
    }
    let items = items_of(vector);
    let stays = |index: usize, value: &Value| {
        let (Some(owner), Value::Object(child)) = (owner, value) else {
            return false;
        };
        child.parent().is_some_and(|parent| parent.ptr_eq(owner))
            && !crate::transition_target::TransitionTarget::is_leaving(child)
            && !items[index + 1..].contains(value)
    };
    items
        .iter()
        .enumerate()
        .filter(|(index, value)| stays(*index, value))
        .map(|(_, value)| value.clone())
        .collect()
}

struct UIElementCollectionData {
    owner: Weak<DependencyObject>,
    vector: Rc<ObservableVector>,
}

static UI_ELEMENT_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_UIELEMENTCOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    drain_class_data: Some(drain_collection_class_data),
    collection: Some(collection_source),
    ..ClassVTable::EMPTY
};

fn collection_source(object: &DependencyObject) -> Option<Rc<dyn uno_props::CollectionSource>> {
    object
        .class_data::<UIElementCollectionData, _>(|d| as_collection_source(&d.vector))
}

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

    /// Validates `value` as a new child of `collection` without side effects:
    /// it must be a `UIElement`, must have no parent (a child held by a transition target
    /// counts as unparented), and must not create a cycle.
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
        if child.parent().is_some() && !crate::transition_target::TransitionTarget::is_leaving(child)
        {
            return Err(CollectionError::AlreadyParented);
        }
        // CDOCollection::CycleCheck: the new child must not be the owner or one of its
        // ancestors.
        if is_self_or_ancestor(&owner, child) {
            return Err(CollectionError::Cycle);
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
        check_live_owner(Some(&owner))?;
        // WinUI drops a re-added element from the unloading storage (UIElementCollection.cpp
        // RemoveUnloadedElement): cancel its delete transition before parenting it again.
        crate::transition_target::TransitionTarget::cancel_leave(&child);
        child.set_parent(Some(&owner));
        let index = Self::vector(collection).append(value);
        // `CUIElementCollection::Append` (UIElementCollection.cpp:451): the owner re-measures.
        UIElement::invalidate_measure(&owner);
        child_added(&owner, &child);
        Ok(index)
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
        check_live_owner(Some(&owner))?;
        crate::transition_target::TransitionTarget::cancel_leave(&child);
        child.set_parent(Some(&owner));
        if let Err(error) = vector.insert_at(index, value) {
            child.set_parent(None);
            return Err(error);
        }
        // `CUIElementCollection::Insert` (UIElementCollection.cpp:485): the owner re-measures.
        UIElement::invalidate_measure(&owner);
        child_added(&owner, &child);
        Ok(())
    }

    /// Replaces the child at `index`; the old child's parent link is cleared.
    pub fn set_at(
        collection: &DependencyObject,
        index: u32,
        value: Value,
    ) -> Result<(), CollectionError> {
        let vector = Self::vector(collection);
        vector.get_at(index)?;
        let (owner, child) = Self::check_child(collection, &value)?;
        check_live_owner(Some(&owner))?;
        crate::transition_target::TransitionTarget::cancel_leave(&child);
        // App code may have changed the collection if `child` was still leaving.
        let old = vector.get_at(index)?;
        child.set_parent(Some(&owner));
        vector.set_at(index, value)?;
        if let Value::Object(old_child) = old
            && old_child.parent().is_some_and(|parent| parent.ptr_eq(&owner))
        {
            child_removing(&owner, &old_child);
        }
        UIElement::invalidate_measure(&owner);
        child_added(&owner, &child);
        Ok(())
    }

    /// `CUIElementCollection::MoveInternal`: reorders a child within the collection without
    /// leaving or re-entering the tree and without `VectorChanged` (`CDOCollection::MoveInternal`,
    /// DOCollection.cpp:1255-1290). The child ends up at `destination`; the owner re-arranges.
    pub(crate) fn move_internal(collection: &DependencyObject, index: u32, destination: u32) {
        Self::vector(collection).move_internal(index, destination);
        if index != destination
            && let Some(owner) = Self::owner(collection)
        {
            UIElement::invalidate_arrange(&owner);
        }
    }

    /// Removes the child at `index` and clears its parent link when the collection owns it.
    pub fn remove_at(collection: &DependencyObject, index: u32) -> Result<(), CollectionError> {
        let vector = Self::vector(collection);
        let value = vector.get_at(index)?;
        let owner = Self::owner(collection);
        check_live_owner(owner.as_ref())?;
        if !detach_child(owner.as_ref(), &value) {
            return Ok(());
        }
        // App code that ran while the child left may have moved or removed it.
        let index = if vector.get_at(index).as_ref() == Ok(&value) {
            index
        } else {
            match vector.index_of(&value) {
                index if index >= 0 => index as u32,
                _ => return Ok(()),
            }
        };
        let result = vector.remove_at(index);
        if result.is_ok()
            && let Some(owner) = owner.as_ref()
        {
            // `CUIElementCollection::Remove` (UIElementCollection.cpp:1212).
            UIElement::invalidate_measure(owner);
        }
        result
    }

    /// Removes the last child and clears its parent link when the collection owns it.
    pub fn remove_at_end(collection: &DependencyObject) -> Result<(), CollectionError> {
        let vector = Self::vector(collection);
        let Some(index) = vector.size().checked_sub(1) else {
            return Err(CollectionError::OutOfRange);
        };
        Self::remove_at(collection, index)
    }

    /// Removes the first child equal to `value`, returning whether one was found.
    pub fn remove(collection: &DependencyObject, value: &Value) -> bool {
        let index = Self::vector(collection).index_of(value);
        if index < 0 {
            return false;
        }
        Self::remove_at(collection, index as u32).is_ok()
    }

    /// Removes every child and clears the parent links it owns, raising `Reset(0)`. A child that
    /// app code adds while the others leave stays.
    pub fn clear(collection: &DependencyObject) -> Result<(), CollectionError> {
        let vector = Self::vector(collection);
        let owner = Self::owner(collection);
        check_live_owner(owner.as_ref())?;
        let added = detach_children(owner.as_ref(), &vector);
        vector.replace_all(added);
        if let Some(owner) = owner.as_ref() {
            UIElement::invalidate_measure(owner);
        }
        Ok(())
    }

    pub fn index_of(collection: &DependencyObject, value: &Value) -> i32 {
        Self::vector(collection).index_of(value)
    }

    /// Replaces every child; every value is validated before any existing parent is cleared. A
    /// child that app code adds while the old ones leave comes after the new ones.
    pub fn replace_all(
        collection: &DependencyObject,
        items: Vec<Value>,
    ) -> Result<(), CollectionError> {
        let owner = Self::owner(collection).ok_or(CollectionError::Detached)?;
        check_live_owner(Some(&owner))?;
        let mut checked: Vec<Strong<DependencyObject>> = Vec::with_capacity(items.len());
        for value in &items {
            let (_, child) = Self::check_child(collection, value)?;
            if checked.iter().any(|seen| seen.ptr_eq(&child)) {
                return Err(CollectionError::AlreadyParented);
            }
            checked.push(child);
        }
        // Cancel leaves before detaching existing children, so a leave started by detaching
        // is never confused with a re-added child.
        for child in &checked {
            crate::transition_target::TransitionTarget::cancel_leave(child);
        }
        let vector = Self::vector(collection);
        let added = detach_children(Some(&owner), &vector);
        // App code may have given a new child to another element, or added it here itself.
        checked.retain(|child| child.parent().is_none_or(|parent| parent.ptr_eq(&owner)));
        for child in &checked {
            child.set_parent(Some(&owner));
        }
        let mut items: Vec<Value> = checked.iter().cloned().map(Value::Object).collect();
        for value in added {
            if !items.contains(&value) {
                items.push(value);
            }
        }
        vector.replace_all(items);
        UIElement::invalidate_measure(&owner);
        for child in &checked {
            child_added(&owner, child);
        }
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
