//! `Microsoft.UI.Xaml.VisualState`: one named state of a `VisualStateGroup` (TMPL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/vsm/VisualState.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/VisualState.cs
//! Implements: Microsoft.UI.Xaml.VisualState
//!
//! A state carries its `Setters` (a `SetterBaseCollection` whose setters use `Target`), its
//! `StateTriggers` and an optional `Storyboard`. `Name` is the state's `x:Name` and is read-only
//! in the API model, so it is written internally (F-6). The setters and triggers live in class
//! data (WinUI's `VisualState_Setters` / `VisualState_StateTriggers` collections are created on
//! first access and never replaced); the storyboard is the writable `Storyboard` property.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_VISUALSTATE_NAME, PROP_VISUALSTATE_STORYBOARD, TYPE_VISUALSTATE};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};
use uno_styling::{SetterBaseCollection, StyleError};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

struct VisualStateData {
    setters: Option<Strong<DependencyObject>>,
    state_triggers: Vec<Strong<DependencyObject>>,
}

pub(crate) static VISUAL_STATE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VISUALSTATE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_visual_state),
    drain_class_data: Some(drain_visual_state),
    ..ClassVTable::EMPTY
};

fn create_visual_state(type_index: TypeIndex) -> Strong<DependencyObject> {
    let state = DependencyObject::with_type(type_index, &VISUAL_STATE_VTABLE);
    state.set_class_data(VisualStateData {
        setters: Some(SetterBaseCollection::create()),
        state_triggers: Vec::new(),
    });
    state
}

fn drain_visual_state(state: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    state.class_data_mut::<VisualStateData, _>(|data| {
        out.extend(data.setters.take());
        out.append(&mut data.state_triggers);
    });
}

/// Entry points for `Microsoft.UI.Xaml.VisualState`; instances are `Strong<DependencyObject>`.
pub struct VisualState;

impl VisualState {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &VISUAL_STATE_VTABLE
    }

    /// `new VisualState()`: an unnamed state with empty setter and trigger collections.
    pub fn create() -> Strong<DependencyObject> {
        create_visual_state(TypeIndex(TYPE_VISUALSTATE))
    }

    /// A state named `name` (`<VisualState x:Name="name"/>`).
    pub fn create_named(name: &str) -> Strong<DependencyObject> {
        let state = Self::create();
        let _ = Self::set_name(&state, name);
        state
    }

    /// Whether `object` is a `VisualState`.
    pub fn is_visual_state(object: &DependencyObject) -> bool {
        object.class_data::<VisualStateData, _>(|_| ()).is_some()
    }

    /// `VisualState.Name` (the state's `x:Name`), or `None` for an unnamed state.
    pub fn name(state: &DependencyObject) -> Option<String> {
        match state.get_value(PropertyIndex(PROP_VISUALSTATE_NAME)) {
            Value::Str(name) if !name.is_empty() => Some(name.to_string()),
            _ => None,
        }
    }

    /// Sets the state's `x:Name` (read-only in the model, written internally).
    pub fn set_name(state: &DependencyObject, name: &str) -> Result<(), PropertyError> {
        state.set_value_internal(PropertyIndex(PROP_VISUALSTATE_NAME), Value::Str(name.into()))
    }

    /// `VisualState.Setters`.
    pub fn setters(state: &DependencyObject) -> Option<Strong<DependencyObject>> {
        state
            .class_data::<VisualStateData, _>(|data| data.setters.clone())
            .flatten()
    }

    /// `VisualState.Setters.Add(setter)`.
    pub fn add_setter(
        state: &DependencyObject,
        setter: &Strong<DependencyObject>,
    ) -> Result<(), StyleError> {
        match Self::setters(state) {
            Some(setters) => SetterBaseCollection::add(&setters, setter),
            None => Err(StyleError::NotASetter),
        }
    }

    /// `VisualState.StateTriggers`, in declaration order.
    pub fn state_triggers(state: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        state
            .class_data::<VisualStateData, _>(|data| data.state_triggers.clone())
            .unwrap_or_default()
    }

    /// `VisualState.StateTriggers.Add(trigger)`.
    pub fn add_state_trigger(state: &DependencyObject, trigger: &Strong<DependencyObject>) {
        state.class_data_mut::<VisualStateData, _>(|data| data.state_triggers.push(trigger.clone()));
    }

    /// `VisualState.Storyboard`.
    pub fn storyboard(state: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match state.get_value(PropertyIndex(PROP_VISUALSTATE_STORYBOARD)) {
            Value::Object(storyboard) => Some(storyboard),
            _ => None,
        }
    }

    /// Sets `VisualState.Storyboard`.
    pub fn set_storyboard(
        state: &DependencyObject,
        storyboard: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        state.set_value(
            PropertyIndex(PROP_VISUALSTATE_STORYBOARD),
            storyboard.map_or(Value::Null, |storyboard| Value::Object(storyboard.clone())),
        )
    }
}
