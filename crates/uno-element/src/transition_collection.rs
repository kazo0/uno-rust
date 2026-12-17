//! `Microsoft.UI.Xaml.Media.Animation.TransitionCollection`: an ordered collection of
//! `Transition` objects.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/inc/TransitionCollection.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/TransitionCollection.cs
//! Implements: Microsoft.UI.Xaml.Media.Animation.TransitionCollection
//!
//! The collection is a plain ordered list (Uno `TransitionCollection : List<Transition>`):
//! the non-layout transitions of plan 04-09 are stored here, and the layout transition
//! engine (plan 04-12) walks the same list from the layout pass.

use uno_anim::StoryboardError;
use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::{TYPE_TRANSITION, TYPE_TRANSITIONCOLLECTION};
use uno_props::{ClassVTable, DependencyObject};

struct TransitionCollectionState {
    items: Vec<Strong<DependencyObject>>,
}

fn drain_collection(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let items = object
        .class_data_mut::<TransitionCollectionState, _>(|state| std::mem::take(&mut state.items))
        .unwrap_or_default();
    out.extend(items);
}

pub(crate) static TRANSITION_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TRANSITIONCOLLECTION),
    create: Some(create_transition_collection),
    drain_class_data: Some(drain_collection),
    ..ClassVTable::EMPTY
};

fn create_transition_collection(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &TRANSITION_COLLECTION_VTABLE);
    object.set_class_data(TransitionCollectionState { items: Vec::new() });
    object
}

/// Entry points for `Microsoft.UI.Xaml.Media.Animation.TransitionCollection`.
pub struct TransitionCollection;

impl TransitionCollection {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TRANSITION_COLLECTION_VTABLE
    }

    /// `new TransitionCollection()`.
    pub fn create() -> Strong<DependencyObject> {
        create_transition_collection(TypeIndex(TYPE_TRANSITIONCOLLECTION))
    }

    /// `TransitionCollection.Add`: appends a `Transition` (other objects are refused).
    pub fn add(
        collection: &Strong<DependencyObject>,
        transition: &Strong<DependencyObject>,
    ) -> Result<(), StoryboardError> {
        if !is_assignable_from(TypeIndex(TYPE_TRANSITION), transition.type_index()) {
            return Err(StoryboardError::InvalidArgument);
        }
        collection
            .class_data_mut::<TransitionCollectionState, _>(|state| state.items.push(transition.clone()))
            .ok_or(StoryboardError::InvalidArgument)?;
        Ok(())
    }

    /// `TransitionCollection.Remove`: removes the first matching transition.
    pub fn remove(
        collection: &Strong<DependencyObject>,
        transition: &Strong<DependencyObject>,
    ) -> Result<(), StoryboardError> {
        collection
            .class_data_mut::<TransitionCollectionState, _>(|state| {
                let index = state.items.iter().position(|item| item.ptr_eq(transition))?;
                state.items.remove(index);
                Some(())
            })
            .flatten()
            .ok_or(StoryboardError::InvalidArgument)
    }

    /// `TransitionCollection.Clear`.
    pub fn clear(collection: &DependencyObject) {
        collection.class_data_mut::<TransitionCollectionState, _>(|state| state.items.clear());
    }

    /// `TransitionCollection.Count`.
    pub fn len(collection: &DependencyObject) -> usize {
        collection
            .class_data::<TransitionCollectionState, usize>(|state| state.items.len())
            .unwrap_or(0)
    }

    /// `TransitionCollection[index]`.
    pub fn get(collection: &DependencyObject, index: usize) -> Option<Strong<DependencyObject>> {
        collection.class_data::<TransitionCollectionState, Option<Strong<DependencyObject>>>(
            |state| state.items.get(index).cloned(),
        )?
    }

    /// The transitions, in order.
    pub fn items(collection: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        collection
            .class_data::<TransitionCollectionState, Vec<Strong<DependencyObject>>>(|state| {
                state.items.clone()
            })
            .unwrap_or_default()
    }
}
