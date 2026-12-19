//! `Microsoft.UI.Xaml.Controls.ItemCollectionTransitionProgress`: the handle an
//! `ItemCollectionTransitionProvider` completes a transition through (LAYT-04, D-08a).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ItemCollectionTransitionProgress.cpp
//!   winui@14364e6c src/controls/dev/Repeater/ItemCollectionTransitionProgress.h
//! Implements: Microsoft.UI.Xaml.Controls.ItemCollectionTransitionProgress
//!
//! The progress holds a weak reference to its transition. `Element` and `Transition` read the
//! transition while it is alive; `Complete()` tells the owning provider that the transition
//! finished (`ItemCollectionTransitionProvider::NotifyTransitionCompleted`), which raises the
//! provider's `TransitionCompleted` event.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_ITEMCOLLECTIONTRANSITIONPROGRESS_ELEMENT,
    PROP_ITEMCOLLECTIONTRANSITIONPROGRESS_TRANSITION, TYPE_ITEMCOLLECTIONTRANSITIONPROGRESS,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::repeater::item_collection_transition::ItemCollectionTransition;
use crate::repeater::item_collection_transition_provider::ItemCollectionTransitionProvider;

struct ProgressData {
    transition: Option<Weak<DependencyObject>>,
}

static ITEM_COLLECTION_TRANSITION_PROGRESS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMCOLLECTIONTRANSITIONPROGRESS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_progress),
    default_value: Some(progress_default_value),
    ..ClassVTable::EMPTY
};

fn create_progress(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &ITEM_COLLECTION_TRANSITION_PROGRESS_VTABLE);
    object.set_class_data(ProgressData { transition: None });
    object
}

fn progress_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_ITEMCOLLECTIONTRANSITIONPROGRESS_ELEMENT => Some(
            ItemCollectionTransitionProgress::element(object).map_or(Value::Null, Value::Object),
        ),
        PROP_ITEMCOLLECTIONTRANSITIONPROGRESS_TRANSITION => Some(
            ItemCollectionTransitionProgress::transition(object)
                .map_or(Value::Null, Value::Object),
        ),
        _ => None,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ItemCollectionTransitionProgress`.
pub struct ItemCollectionTransitionProgress;

impl ItemCollectionTransitionProgress {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEM_COLLECTION_TRANSITION_PROGRESS_VTABLE
    }

    /// `ItemCollectionTransitionProgress(transition)`.
    pub fn create(transition: &DependencyObject) -> Strong<DependencyObject> {
        let progress = create_progress(TypeIndex(TYPE_ITEMCOLLECTIONTRANSITIONPROGRESS));
        progress.class_data_mut::<ProgressData, _>(|data| {
            data.transition = Some(Weak::from_ref(transition));
        });
        progress
    }

    /// `Transition`: the transition this progress belongs to, while it is alive.
    pub fn transition(progress: &DependencyObject) -> Option<Strong<DependencyObject>> {
        let weak = progress
            .class_data::<ProgressData, _>(|data| data.transition.clone())
            .flatten()?;
        weak.upgrade()
    }

    /// `Element`: the transition's element, or `None` when the transition is gone.
    pub fn element(progress: &DependencyObject) -> Option<Strong<DependencyObject>> {
        let transition = Self::transition(progress)?;
        ItemCollectionTransition::element(&transition)
    }

    /// `Complete()`: tells the owning provider the transition finished, raising the provider's
    /// `TransitionCompleted` event. A progress whose transition or provider is gone does nothing.
    pub fn complete(progress: &DependencyObject) {
        let Some(transition) = Self::transition(progress) else {
            return;
        };
        let Some(provider) = ItemCollectionTransition::owning_provider(&transition) else {
            return;
        };
        ItemCollectionTransitionProvider::notify_transition_completed(&provider, &transition);
    }
}
