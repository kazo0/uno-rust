//! `Microsoft.UI.Xaml.Controls.ItemCollectionTransitionCompletedEventArgs`: the payload of
//! `ItemCollectionTransitionProvider.TransitionCompleted` (LAYT-04, D-08a).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ItemCollectionTransitionCompletedEventArgs.cpp
//!   winui@14364e6c src/controls/dev/Repeater/ItemCollectionTransitionCompletedEventArgs.h
//! Implements: Microsoft.UI.Xaml.Controls.ItemCollectionTransitionCompletedEventArgs
//!
//! One args object is created per `TransitionCompleted` raise and travels as the
//! `RoutedEventArgs` payload; `Element` reads the transition's element.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_ITEMCOLLECTIONTRANSITIONCOMPLETEDEVENTARGS_ELEMENT,
    PROP_ITEMCOLLECTIONTRANSITIONCOMPLETEDEVENTARGS_TRANSITION,
    TYPE_ITEMCOLLECTIONTRANSITIONCOMPLETEDEVENTARGS,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::repeater::item_collection_transition::ItemCollectionTransition;

struct CompletedArgsData {
    transition: Option<Strong<DependencyObject>>,
}

static ITEM_COLLECTION_TRANSITION_COMPLETED_EVENT_ARGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMCOLLECTIONTRANSITIONCOMPLETEDEVENTARGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_args),
    default_value: Some(args_default_value),
    drain_class_data: Some(drain_args),
    ..ClassVTable::EMPTY
};

fn create_args(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(
        type_index,
        &ITEM_COLLECTION_TRANSITION_COMPLETED_EVENT_ARGS_VTABLE,
    );
    object.set_class_data(CompletedArgsData { transition: None });
    object
}

fn args_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_ITEMCOLLECTIONTRANSITIONCOMPLETEDEVENTARGS_ELEMENT => Some(
            ItemCollectionTransitionCompletedEventArgs::element(object)
                .map_or(Value::Null, Value::Object),
        ),
        PROP_ITEMCOLLECTIONTRANSITIONCOMPLETEDEVENTARGS_TRANSITION => Some(
            ItemCollectionTransitionCompletedEventArgs::transition(object)
                .map_or(Value::Null, Value::Object),
        ),
        _ => None,
    }
}

fn drain_args(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    if let Some(transition) = object
        .class_data_mut::<CompletedArgsData, _>(|data| data.transition.take())
        .flatten()
    {
        out.push(transition);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ItemCollectionTransitionCompletedEventArgs`.
pub struct ItemCollectionTransitionCompletedEventArgs;

impl ItemCollectionTransitionCompletedEventArgs {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEM_COLLECTION_TRANSITION_COMPLETED_EVENT_ARGS_VTABLE
    }

    /// `ItemCollectionTransitionCompletedEventArgs(transition)`.
    pub fn create(transition: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        let args = create_args(TypeIndex(TYPE_ITEMCOLLECTIONTRANSITIONCOMPLETEDEVENTARGS));
        args.class_data_mut::<CompletedArgsData, _>(|data| {
            data.transition = Some(transition.clone());
        });
        args
    }

    /// `Transition`: the transition that completed.
    pub fn transition(args: &DependencyObject) -> Option<Strong<DependencyObject>> {
        args.class_data::<CompletedArgsData, _>(|data| data.transition.clone())
            .flatten()
    }

    /// `Element`: the completed transition's element.
    pub fn element(args: &DependencyObject) -> Option<Strong<DependencyObject>> {
        let transition = Self::transition(args)?;
        ItemCollectionTransition::element(&transition)
    }
}
