//! `Microsoft.UI.Xaml.Documents.InlineCollection`: an inline collection owned by a `TextBlock` or
//! `Span` that parents its items to the owner and invalidates the owning `TextBlock` (REND-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/text/TextBlock/InlineCollection.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/InlineCollection.cs
//! Implements: Microsoft.UI.Xaml.Documents.InlineCollection
//!
//! Like Uno's `DependencyObjectCollection<Inline>`, every item's parent is set to the collection's
//! owner (`InlineCollection.cs` + `DependencyObjectCollection.cs:131`), so text formatting
//! inherits from the owning `TextBlock`/`Span` through the Phase 2 family. Any mutation
//! invalidates the owning `TextBlock`'s layout and repaints it.

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::{
    TYPE_INLINE, TYPE_INLINECOLLECTION, TYPE_INLINEUICONTAINER, TYPE_TEXTBLOCK,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::inline::notify_inline_tree_changed;
use crate::observable_vector::{CollectionError, ObservableVector, as_collection_source};
use crate::span::Span;

struct InlineCollectionData {
    owner: Option<Weak<DependencyObject>>,
    vector: Rc<ObservableVector>,
}

pub(crate) static INLINE_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_INLINECOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_inline_collection),
    drain_class_data: Some(drain_inline_collection),
    collection: Some(collection_source),
    ..ClassVTable::EMPTY
};

fn collection_source(object: &DependencyObject) -> Option<Rc<dyn uno_props::CollectionSource>> {
    object.class_data::<InlineCollectionData, _>(|data| as_collection_source(&data.vector))
}

fn create_inline_collection(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_inline_collection_with_owner(type_index, None)
}

/// Creates an `InlineCollection` owned by `owner` (a `TextBlock` or `Span`).
pub(crate) fn create_inline_collection_with_owner(
    type_index: TypeIndex,
    owner: Option<&Strong<DependencyObject>>,
) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &INLINE_COLLECTION_VTABLE);
    object.set_class_data(InlineCollectionData {
        owner: owner.map(Strong::downgrade),
        vector: Rc::new(ObservableVector::new()),
    });
    if let Some(owner) = owner {
        object.set_parent(Some(owner));
    }
    object
}

fn drain_inline_collection(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let Some(vector) =
        object.class_data::<InlineCollectionData, _>(|data| Rc::clone(&data.vector))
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
    collection.class_data::<InlineCollectionData, _>(|data| {
        (
            data.owner.as_ref().and_then(Weak::upgrade),
            Rc::clone(&data.vector),
        )
    })
}

fn collection_vector(collection: &DependencyObject) -> Rc<ObservableVector> {
    collection_data(collection)
        .map(|(_, vector)| vector)
        .expect("InlineCollection carries an ObservableVector")
}

/// Accepts only `Inline`-derived objects (T-03-36: typed collection refuses anything else before
/// mutating).
fn check_inline(value: &Value) -> Result<Strong<DependencyObject>, CollectionError> {
    match value {
        Value::Object(object) if is_assignable_from(TypeIndex(TYPE_INLINE), object.type_index()) => {
            Ok(object.clone())
        }
        _ => Err(CollectionError::TypeMismatch),
    }
}

/// Whether `owner` (a `TextBlock`, or a `Span` inside one) is owned by a `TextBlock`.
fn is_owned_by_text_block(owner: &Strong<DependencyObject>) -> bool {
    let mut current = Some(owner.clone());
    while let Some(node) = current {
        if is_assignable_from(TypeIndex(TYPE_TEXTBLOCK), node.type_index()) {
            return true;
        }
        current = node.parent();
    }
    false
}

/// `TextSchema.TextBlockSupportsElement` (`TextSchema.cpp:30-52`): an `InlineUIContainer`
/// directly or inside a `Span` is not supported in a `TextBlock`. Iterative so a 10,000-deep
/// `Span` nesting cannot overflow the stack (T-03-36).
fn contains_inline_ui_container(inline: &Strong<DependencyObject>) -> bool {
    let mut stack = vec![inline.clone()];
    while let Some(item) = stack.pop() {
        if is_assignable_from(TypeIndex(TYPE_INLINEUICONTAINER), item.type_index()) {
            return true;
        }
        if Span::is_span(&item) {
            let inlines = Span::inlines(&item);
            for index in 0..InlineCollection::size(&inlines) {
                if let Ok(Value::Object(child)) = InlineCollection::get_at(&inlines, index) {
                    stack.push(child);
                }
            }
        }
    }
    false
}

/// `InlineCollection.ValidateInline` (`InlineCollection.cs:331-366`): adding an
/// `InlineUIContainer` (or a `Span` holding one) to a `TextBlock`-owned collection throws
/// before any mutation (`Given_TextBlock.When_InlineUIContainer_Added_To_TextBlock_Throws`).
fn validate_inline(
    owner: Option<&Strong<DependencyObject>>,
    inline: &Strong<DependencyObject>,
) -> Result<(), CollectionError> {
    if let Some(owner) = owner
        && is_owned_by_text_block(owner)
        && contains_inline_ui_container(inline)
    {
        return Err(CollectionError::ArgumentException);
    }
    Ok(())
}

fn attach_inline(
    owner: Option<&Strong<DependencyObject>>,
    inline: &Strong<DependencyObject>,
) -> Result<(), CollectionError> {
    let Some(owner) = owner else {
        return Ok(());
    };
    if crate::ui_element::is_self_or_ancestor(owner, inline) {
        return Err(CollectionError::Cycle);
    }
    inline.set_parent(Some(owner));
    Ok(())
}

fn detach_inline(owner: Option<&Strong<DependencyObject>>, value: &Value) {
    let Some(owner) = owner else {
        return;
    };
    if let Value::Object(inline) = value
        && inline.parent().is_some_and(|parent| parent.ptr_eq(owner))
    {
        inline.set_parent(None);
        crate::focus_manager::on_inline_detached(owner);
    }
}

fn notify_owner(owner: Option<&Strong<DependencyObject>>) {
    if let Some(owner) = owner {
        notify_inline_tree_changed(owner, true);
    }
}

fn inline_append(
    collection: &DependencyObject,
    value: Value,
) -> Result<u32, CollectionError> {
    let inline = check_inline(&value)?;
    let (owner, vector) = collection_data(collection).ok_or(CollectionError::Detached)?;
    validate_inline(owner.as_ref(), &inline)?;
    attach_inline(owner.as_ref(), &inline)?;
    let index = vector.append(value);
    notify_owner(owner.as_ref());
    Ok(index)
}

fn inline_insert_at(
    collection: &DependencyObject,
    index: u32,
    value: Value,
) -> Result<(), CollectionError> {
    let inline = check_inline(&value)?;
    let (owner, vector) = collection_data(collection).ok_or(CollectionError::Detached)?;
    if index > vector.size() {
        return Err(CollectionError::OutOfRange);
    }
    validate_inline(owner.as_ref(), &inline)?;
    attach_inline(owner.as_ref(), &inline)?;
    vector.insert_at(index, value)?;
    notify_owner(owner.as_ref());
    Ok(())
}

fn inline_set_at(
    collection: &DependencyObject,
    index: u32,
    value: Value,
) -> Result<(), CollectionError> {
    let inline = check_inline(&value)?;
    let (owner, vector) = collection_data(collection).ok_or(CollectionError::Detached)?;
    let old = vector.get_at(index)?;
    validate_inline(owner.as_ref(), &inline)?;
    attach_inline(owner.as_ref(), &inline)?;
    vector.set_at(index, value)?;
    detach_inline(owner.as_ref(), &old);
    notify_owner(owner.as_ref());
    Ok(())
}

fn inline_remove_at(collection: &DependencyObject, index: u32) -> Result<(), CollectionError> {
    let (owner, vector) = collection_data(collection).ok_or(CollectionError::Detached)?;
    let value = vector.get_at(index)?;
    vector.remove_at(index)?;
    detach_inline(owner.as_ref(), &value);
    notify_owner(owner.as_ref());
    Ok(())
}

fn inline_remove_at_end(collection: &DependencyObject) -> Result<(), CollectionError> {
    let (owner, vector) = collection_data(collection).ok_or(CollectionError::Detached)?;
    let size = vector.size();
    let Some(index) = size.checked_sub(1) else {
        return Err(CollectionError::OutOfRange);
    };
    let value = vector.get_at(index)?;
    vector.remove_at_end()?;
    detach_inline(owner.as_ref(), &value);
    notify_owner(owner.as_ref());
    Ok(())
}

fn inline_clear(collection: &DependencyObject) {
    let Some((owner, vector)) = collection_data(collection) else {
        return;
    };
    for index in 0..vector.size() {
        if let Ok(value) = vector.get_at(index) {
            detach_inline(owner.as_ref(), &value);
        }
    }
    vector.clear();
    notify_owner(owner.as_ref());
}

/// Entry points for `Microsoft.UI.Xaml.Documents.InlineCollection`.
pub struct InlineCollection;

impl InlineCollection {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &INLINE_COLLECTION_VTABLE
    }

    /// Creates an empty, ownerless collection.
    pub fn create() -> Strong<DependencyObject> {
        create_inline_collection(TypeIndex(TYPE_INLINECOLLECTION))
    }

    /// The number of inlines.
    pub fn size(collection: &DependencyObject) -> u32 {
        collection_vector(collection).size()
    }

    /// The inline at `index`.
    pub fn get_at(collection: &DependencyObject, index: u32) -> Result<Value, CollectionError> {
        collection_vector(collection).get_at(index)
    }

    /// Appends `value` (an `Inline`) and returns its index.
    pub fn append(collection: &DependencyObject, value: Value) -> Result<u32, CollectionError> {
        inline_append(collection, value)
    }

    /// Inserts `value` (an `Inline`) at `index`.
    pub fn insert_at(
        collection: &DependencyObject,
        index: u32,
        value: Value,
    ) -> Result<(), CollectionError> {
        inline_insert_at(collection, index, value)
    }

    /// Replaces the inline at `index`.
    pub fn set_at(
        collection: &DependencyObject,
        index: u32,
        value: Value,
    ) -> Result<(), CollectionError> {
        inline_set_at(collection, index, value)
    }

    /// Removes the inline at `index`.
    pub fn remove_at(collection: &DependencyObject, index: u32) -> Result<(), CollectionError> {
        inline_remove_at(collection, index)
    }

    /// Removes the last inline.
    pub fn remove_at_end(collection: &DependencyObject) -> Result<(), CollectionError> {
        inline_remove_at_end(collection)
    }

    /// Removes the first inline equal to `value`, returning whether one was found.
    pub fn remove(collection: &DependencyObject, value: &Value) -> bool {
        let Some((owner, vector)) = collection_data(collection) else {
            return false;
        };
        let removed = vector.remove(value);
        if removed {
            detach_inline(owner.as_ref(), value);
            notify_owner(owner.as_ref());
        }
        removed
    }

    /// Removes every inline.
    pub fn clear(collection: &DependencyObject) {
        inline_clear(collection);
    }

    /// The index of the first inline equal to `value`, or -1.
    pub fn index_of(collection: &DependencyObject, value: &Value) -> i32 {
        collection_vector(collection).index_of(value)
    }
}
