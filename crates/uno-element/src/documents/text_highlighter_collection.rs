//! `Microsoft.UI.Xaml.Documents.TextHighlighterCollection`: the `TextBlock.TextHighlighters`
//! collection, invalidating the owning control's render on every change (CTRL-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/text/TextHighlighterCollection.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TextHighlighterCollection_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/TextHighlighterCollection.cs
//! Implements: Microsoft.UI.Xaml.Documents.TextHighlighterCollection
//!
//! `CTextHighlighterCollection::OnCollectionChanged` (`TextHighlighterCollection.cpp:10-27`):
//! adding, removing or clearing a highlighter invalidates the owning `TextBlock`'s render
//! (`CTextBlock::InvalidateRender`). The collection keeps its owner weakly, like the
//! `InlineCollection` owner link.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::{
    TYPE_TEXTHIGHLIGHTER, TYPE_TEXTHIGHLIGHTERCOLLECTION, TYPE_TEXTBLOCK,
};
use uno_props::{ClassVTable, DependencyObject};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::observable_vector::CollectionError;
use crate::ui_element::UIElement;

struct TextHighlighterCollectionData {
    owner: Option<Weak<DependencyObject>>,
    items: Vec<Strong<DependencyObject>>,
}

pub(crate) static TEXT_HIGHLIGHTER_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TEXTHIGHLIGHTERCOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_text_highlighter_collection),
    drain_class_data: Some(drain_text_highlighter_collection),
    ..ClassVTable::EMPTY
};

fn create_text_highlighter_collection(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_with_owner(type_index, None)
}

fn create_with_owner(
    type_index: TypeIndex,
    owner: Option<&Strong<DependencyObject>>,
) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &TEXT_HIGHLIGHTER_COLLECTION_VTABLE);
    object.set_class_data(TextHighlighterCollectionData {
        owner: owner.map(Strong::downgrade),
        items: Vec::new(),
    });
    if let Some(owner) = owner {
        object.set_parent(Some(owner));
    }
    object
}

fn drain_text_highlighter_collection(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    object.class_data_mut::<TextHighlighterCollectionData, _>(|data| {
        out.append(&mut data.items);
    });
}

/// `CTextHighlighterCollection::OnCollectionChanged`: the owner (a `TextBlock`) repaints.
fn notify_owner(collection: &DependencyObject) {
    let owner = collection.class_data::<TextHighlighterCollectionData, _>(|data| {
        data.owner.as_ref().and_then(Weak::upgrade)
    });
    if let Some(owner) = owner.flatten()
        && is_assignable_from(TypeIndex(TYPE_TEXTBLOCK), owner.type_index())
    {
        UIElement::invalidate_render(&owner);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Documents.TextHighlighterCollection`.
pub struct TextHighlighterCollection;

impl TextHighlighterCollection {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TEXT_HIGHLIGHTER_COLLECTION_VTABLE
    }

    /// Creates an empty, ownerless collection.
    pub fn create() -> Strong<DependencyObject> {
        create_text_highlighter_collection(TypeIndex(TYPE_TEXTHIGHLIGHTERCOLLECTION))
    }

    /// Creates a collection owned by `owner` (a `TextBlock`), which repaints on changes.
    pub(crate) fn create_with_owner(owner: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        create_with_owner(TypeIndex(TYPE_TEXTHIGHLIGHTERCOLLECTION), Some(owner))
    }

    /// The number of highlighters in the collection (`GetCount`).
    pub fn size(collection: &DependencyObject) -> u32 {
        collection
            .class_data::<TextHighlighterCollectionData, _>(|data| data.items.len() as u32)
            .unwrap_or(0)
    }

    /// The highlighter at `index`.
    pub fn get_at(collection: &DependencyObject, index: u32) -> Option<Strong<DependencyObject>> {
        collection
            .class_data::<TextHighlighterCollectionData, _>(|data| data.items.get(index as usize).cloned())
            .flatten()
    }

    /// Appends a `TextHighlighter` (`OnAddToCollection` + `OnCollectionChanged`).
    pub fn append(
        collection: &DependencyObject,
        highlighter: &Strong<DependencyObject>,
    ) -> Result<u32, CollectionError> {
        if !is_assignable_from(TypeIndex(TYPE_TEXTHIGHLIGHTER), highlighter.type_index()) {
            return Err(CollectionError::TypeMismatch);
        }
        let collection_strong = Weak::from_ref(collection)
            .upgrade()
            .ok_or(CollectionError::Detached)?;
        let index = collection
            .class_data_mut::<TextHighlighterCollectionData, _>(|data| {
                highlighter.set_parent(Some(&collection_strong));
                data.items.push(highlighter.clone());
                data.items.len() as u32 - 1
            })
            .ok_or(CollectionError::Detached)?;
        notify_owner(collection);
        Ok(index)
    }

    /// Removes every highlighter (`OnClear` + `OnCollectionChanged`).
    pub fn clear(collection: &DependencyObject) {
        let removed = collection.class_data_mut::<TextHighlighterCollectionData, _>(|data| {
            std::mem::take(&mut data.items)
        });
        if let Some(removed) = removed {
            let collection_strong = Weak::from_ref(collection).upgrade();
            for highlighter in removed {
                if let Some(collection_strong) = &collection_strong
                    && highlighter
                        .parent()
                        .is_some_and(|parent| parent.ptr_eq(collection_strong))
                {
                    highlighter.set_parent(None);
                }
            }
            notify_owner(collection);
        }
    }
}
