//! `Microsoft.UI.Xaml.Controls.ItemCollectionTransition`: one element's Add, Remove or Move
//! transition queued with an `ItemCollectionTransitionProvider` (LAYT-04, D-08a).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ItemCollectionTransition.cpp
//!   winui@14364e6c src/controls/dev/Repeater/ItemCollectionTransition.h
//! Implements: Microsoft.UI.Xaml.Controls.ItemCollectionTransition
//!
//! The transition holds a weak reference to its owning provider (`m_owningProvider`), a strong
//! reference to the element, the operation, the triggers that queued it and the old/new bounds
//! of a Move transition. `Start()` creates the `ItemCollectionTransitionProgress` once and
//! returns the same object on every later call; `HasStarted()` is whether that progress exists.
//! `Operation` and `Triggers` are the `ItemCollectionTransitionOperation` /
//! `ItemCollectionTransitionTriggers` enum values (the `TRANSITION_*` constants below).

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_ITEMCOLLECTIONTRANSITION_HASSTARTED, PROP_ITEMCOLLECTIONTRANSITION_NEWBOUNDS,
    PROP_ITEMCOLLECTIONTRANSITION_OLDBOUNDS, PROP_ITEMCOLLECTIONTRANSITION_OPERATION,
    PROP_ITEMCOLLECTIONTRANSITION_TRIGGERS, TYPE_ITEMCOLLECTIONTRANSITION,
};
use uno_props::{ClassVTable, DependencyObject, StructValue, Value};
use uno_types::{Rect, RectF};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::repeater::item_collection_transition_progress::ItemCollectionTransitionProgress;

/// `ItemCollectionTransitionOperation.Add`.
pub const TRANSITION_OPERATION_ADD: i64 = 0;
/// `ItemCollectionTransitionOperation.Remove`.
pub const TRANSITION_OPERATION_REMOVE: i64 = 1;
/// `ItemCollectionTransitionOperation.Move`.
pub const TRANSITION_OPERATION_MOVE: i64 = 2;

/// `ItemCollectionTransitionTriggers.CollectionChangeAdd`.
pub const TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD: i64 = 1;
/// `ItemCollectionTransitionTriggers.CollectionChangeRemove`.
pub const TRANSITION_TRIGGER_COLLECTION_CHANGE_REMOVE: i64 = 2;
/// `ItemCollectionTransitionTriggers.CollectionChangeReset`.
pub const TRANSITION_TRIGGER_COLLECTION_CHANGE_RESET: i64 = 4;
/// `ItemCollectionTransitionTriggers.LayoutTransition`.
pub const TRANSITION_TRIGGER_LAYOUT_TRANSITION: i64 = 8;

struct TransitionData {
    owning_provider: Option<Weak<DependencyObject>>,
    element: Option<Strong<DependencyObject>>,
    operation: i64,
    triggers: i64,
    old_bounds: RectF,
    new_bounds: RectF,
    /// `m_progress`: created on the first `Start()`.
    progress: Option<Strong<DependencyObject>>,
}

impl Default for TransitionData {
    fn default() -> Self {
        TransitionData {
            owning_provider: None,
            element: None,
            operation: TRANSITION_OPERATION_ADD,
            triggers: 0,
            old_bounds: RectF::default(),
            new_bounds: RectF::default(),
            progress: None,
        }
    }
}

static ITEM_COLLECTION_TRANSITION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMCOLLECTIONTRANSITION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_transition),
    default_value: Some(transition_default_value),
    drain_class_data: Some(drain_transition),
    ..ClassVTable::EMPTY
};

fn create_transition(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &ITEM_COLLECTION_TRANSITION_VTABLE);
    object.set_class_data(TransitionData::default());
    object
}

fn rect_value(bounds: RectF) -> Value {
    Value::Struct(StructValue::Rect(Rect {
        x: f64::from(bounds.x),
        y: f64::from(bounds.y),
        width: f64::from(bounds.width),
        height: f64::from(bounds.height),
    }))
}

fn transition_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_ITEMCOLLECTIONTRANSITION_HASSTARTED => {
            Some(Value::Bool(ItemCollectionTransition::has_started(object)))
        }
        PROP_ITEMCOLLECTIONTRANSITION_NEWBOUNDS => {
            Some(rect_value(ItemCollectionTransition::new_bounds(object)))
        }
        PROP_ITEMCOLLECTIONTRANSITION_OLDBOUNDS => {
            Some(rect_value(ItemCollectionTransition::old_bounds(object)))
        }
        PROP_ITEMCOLLECTIONTRANSITION_OPERATION => {
            Some(Value::Enum(ItemCollectionTransition::operation(object)))
        }
        PROP_ITEMCOLLECTIONTRANSITION_TRIGGERS => {
            Some(Value::Enum(ItemCollectionTransition::triggers(object)))
        }
        _ => None,
    }
}

fn drain_transition(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let held = object.class_data_mut::<TransitionData, _>(|data| {
        let mut held = Vec::new();
        if let Some(element) = data.element.take() {
            held.push(element);
        }
        if let Some(progress) = data.progress.take() {
            held.push(progress);
        }
        held
    });
    if let Some(held) = held {
        out.extend(held);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ItemCollectionTransition`.
pub struct ItemCollectionTransition;

impl ItemCollectionTransition {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEM_COLLECTION_TRANSITION_VTABLE
    }

    /// `ItemCollectionTransition(owningProvider, element, operation, triggers)` for an Add or
    /// Remove transition (bounds are zero; WinUI asserts `operation != Move`).
    pub fn create(
        owning_provider: &DependencyObject,
        element: &Strong<DependencyObject>,
        operation: i64,
        triggers: i64,
    ) -> Strong<DependencyObject> {
        debug_assert_ne!(
            operation, TRANSITION_OPERATION_MOVE,
            "the Add/Remove constructor is not for Move transitions"
        );
        create_transition_with(
            owning_provider,
            element,
            operation,
            triggers,
            RectF::default(),
            RectF::default(),
        )
    }

    /// `ItemCollectionTransition(owningProvider, element, triggers, oldBounds, newBounds)`:
    /// a Move transition.
    pub fn create_move(
        owning_provider: &DependencyObject,
        element: &Strong<DependencyObject>,
        triggers: i64,
        old_bounds: RectF,
        new_bounds: RectF,
    ) -> Strong<DependencyObject> {
        create_transition_with(
            owning_provider,
            element,
            TRANSITION_OPERATION_MOVE,
            triggers,
            old_bounds,
            new_bounds,
        )
    }

    /// `OwningProvider`: the provider that queued this transition, while it is alive.
    pub fn owning_provider(transition: &DependencyObject) -> Option<Strong<DependencyObject>> {
        let weak = transition
            .class_data::<TransitionData, _>(|data| data.owning_provider.clone())
            .flatten()?;
        weak.upgrade()
    }

    /// `Element`: the element being added, removed or moved.
    pub fn element(transition: &DependencyObject) -> Option<Strong<DependencyObject>> {
        transition
            .class_data::<TransitionData, _>(|data| data.element.clone())
            .flatten()
    }

    /// `Operation`: one of the `TRANSITION_OPERATION_*` values.
    pub fn operation(transition: &DependencyObject) -> i64 {
        transition
            .class_data::<TransitionData, _>(|data| data.operation)
            .unwrap_or(TRANSITION_OPERATION_ADD)
    }

    /// `Triggers`: a bit set of the `TRANSITION_TRIGGER_*` values.
    pub fn triggers(transition: &DependencyObject) -> i64 {
        transition
            .class_data::<TransitionData, _>(|data| data.triggers)
            .unwrap_or(0)
    }

    /// `OldBounds`: the element's bounds before a Move transition (zero for Add/Remove).
    pub fn old_bounds(transition: &DependencyObject) -> RectF {
        transition
            .class_data::<TransitionData, _>(|data| data.old_bounds)
            .unwrap_or_default()
    }

    /// `NewBounds`: the element's bounds after a Move transition (zero for Add/Remove).
    pub fn new_bounds(transition: &DependencyObject) -> RectF {
        transition
            .class_data::<TransitionData, _>(|data| data.new_bounds)
            .unwrap_or_default()
    }

    /// `HasStarted`: whether `Start()` has created the transition's progress.
    pub fn has_started(transition: &DependencyObject) -> bool {
        transition
            .class_data::<TransitionData, _>(|data| data.progress.is_some())
            .unwrap_or(false)
    }

    /// `Start()`: creates the `ItemCollectionTransitionProgress` on first call and returns the
    /// same progress object on every later call.
    pub fn start(transition: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        if let Some(progress) = transition
            .class_data::<TransitionData, _>(|data| data.progress.clone())
            .flatten()
        {
            return progress;
        }
        let progress = ItemCollectionTransitionProgress::create(transition);
        transition.class_data_mut::<TransitionData, _>(|data| {
            data.progress = Some(progress.clone());
        });
        progress
    }
}

fn create_transition_with(
    owning_provider: &DependencyObject,
    element: &Strong<DependencyObject>,
    operation: i64,
    triggers: i64,
    old_bounds: RectF,
    new_bounds: RectF,
) -> Strong<DependencyObject> {
    let transition = create_transition(TypeIndex(TYPE_ITEMCOLLECTIONTRANSITION));
    transition.class_data_mut::<TransitionData, _>(|data| {
        data.owning_provider = Some(Weak::from_ref(owning_provider));
        data.element = Some(element.clone());
        data.operation = operation;
        data.triggers = triggers;
        data.old_bounds = old_bounds;
        data.new_bounds = new_bounds;
    });
    transition
}
