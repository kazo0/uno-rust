//! `Microsoft.UI.Xaml.VisualTransition`: the animation played between two states of a group
//! (TMPL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/VisualTransition.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/VisualStateManager.cpp (GetTransition)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/VisualTransition.cs
//! Implements: Microsoft.UI.Xaml.VisualTransition
//!
//! `From`/`To` name states (empty is a wildcard; both empty is the group's default transition),
//! `Storyboard` is the authored transition animation and `GeneratedDuration` /
//! `GeneratedEasingFunction` drive the storyboard the VSM generates for every property the
//! authored storyboard does not animate (`DynamicTransitionStoryboardGenerator`).
//!
//! The transition a state change uses is `CVisualStateManager::GetTransition`'s score: one point
//! for matching `From`, two for matching `To` (case-insensitive), the highest score wins and a
//! transition naming a different state of the group is skipped; the default transition is the
//! fallback. A `To`-only match therefore outranks a `From`-only match (WinUI); Uno's
//! `FindTransition` prefers `From`-only, see `tests/visual_state_manager.rs`.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_VISUALTRANSITION_FROM, PROP_VISUALTRANSITION_GENERATEDDURATION,
    PROP_VISUALTRANSITION_GENERATEDEASINGFUNCTION, PROP_VISUALTRANSITION_STORYBOARD,
    PROP_VISUALTRANSITION_TO, TYPE_VISUALTRANSITION,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, StructValue, Value};
use uno_types::Duration;

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::visual_state::VisualState;
use crate::visual_state_group::VisualStateGroup;

pub(crate) static VISUAL_TRANSITION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VISUALTRANSITION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

fn string(object: &DependencyObject, property: u32) -> Option<String> {
    match object.get_value(PropertyIndex(property)) {
        Value::Str(text) if !text.is_empty() => Some(text.to_string()),
        _ => None,
    }
}

fn object(object: &DependencyObject, property: u32) -> Option<Strong<DependencyObject>> {
    match object.get_value(PropertyIndex(property)) {
        Value::Object(value) => Some(value),
        _ => None,
    }
}

fn set_string(
    transition: &DependencyObject,
    property: u32,
    text: Option<&str>,
) -> Result<(), PropertyError> {
    transition.set_value(
        PropertyIndex(property),
        text.map_or(Value::Null, |text| Value::Str(text.into())),
    )
}

/// Entry points for `Microsoft.UI.Xaml.VisualTransition`.
pub struct VisualTransition;

impl VisualTransition {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &VISUAL_TRANSITION_VTABLE
    }

    /// `new VisualTransition()`.
    pub fn create() -> Strong<DependencyObject> {
        DependencyObject::with_type(TypeIndex(TYPE_VISUALTRANSITION), &VISUAL_TRANSITION_VTABLE)
    }

    /// A transition `from` -> `to` (either may be a wildcard).
    pub fn create_between(from: Option<&str>, to: Option<&str>) -> Strong<DependencyObject> {
        let transition = Self::create();
        let _ = Self::set_from(&transition, from);
        let _ = Self::set_to(&transition, to);
        transition
    }

    /// `VisualTransition.From`.
    pub fn from(transition: &DependencyObject) -> Option<String> {
        string(transition, PROP_VISUALTRANSITION_FROM)
    }

    /// Sets `VisualTransition.From`.
    pub fn set_from(transition: &DependencyObject, from: Option<&str>) -> Result<(), PropertyError> {
        set_string(transition, PROP_VISUALTRANSITION_FROM, from)
    }

    /// `VisualTransition.To`.
    pub fn to(transition: &DependencyObject) -> Option<String> {
        string(transition, PROP_VISUALTRANSITION_TO)
    }

    /// Sets `VisualTransition.To`.
    pub fn set_to(transition: &DependencyObject, to: Option<&str>) -> Result<(), PropertyError> {
        set_string(transition, PROP_VISUALTRANSITION_TO, to)
    }

    /// `VisualTransition.Storyboard`.
    pub fn storyboard(transition: &DependencyObject) -> Option<Strong<DependencyObject>> {
        object(transition, PROP_VISUALTRANSITION_STORYBOARD)
    }

    /// Sets `VisualTransition.Storyboard`.
    pub fn set_storyboard(
        transition: &DependencyObject,
        storyboard: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        transition.set_value(
            PropertyIndex(PROP_VISUALTRANSITION_STORYBOARD),
            storyboard.map_or(Value::Null, |storyboard| Value::Object(storyboard.clone())),
        )
    }

    /// `VisualTransition.GeneratedDuration` (`Duration::Automatic` when unset).
    pub fn generated_duration(transition: &DependencyObject) -> Duration {
        match transition.get_value(PropertyIndex(PROP_VISUALTRANSITION_GENERATEDDURATION)) {
            Value::Struct(StructValue::Duration(duration)) => duration,
            _ => Duration::Automatic,
        }
    }

    /// Sets `VisualTransition.GeneratedDuration`.
    pub fn set_generated_duration(
        transition: &DependencyObject,
        duration: Duration,
    ) -> Result<(), PropertyError> {
        transition.set_value(
            PropertyIndex(PROP_VISUALTRANSITION_GENERATEDDURATION),
            Value::Struct(StructValue::Duration(duration)),
        )
    }

    /// `VisualTransition.GeneratedEasingFunction`.
    pub fn generated_easing_function(transition: &DependencyObject) -> Option<Strong<DependencyObject>> {
        object(transition, PROP_VISUALTRANSITION_GENERATEDEASINGFUNCTION)
    }

    /// Sets `VisualTransition.GeneratedEasingFunction`.
    pub fn set_generated_easing_function(
        transition: &DependencyObject,
        easing: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        transition.set_value(
            PropertyIndex(PROP_VISUALTRANSITION_GENERATEDEASINGFUNCTION),
            easing.map_or(Value::Null, |easing| Value::Object(easing.clone())),
        )
    }

    /// `CVisualTransition::GetIsDefault`: neither `From` nor `To` is set.
    pub fn is_default(transition: &DependencyObject) -> bool {
        Self::from(transition).is_none() && Self::to(transition).is_none()
    }

    /// `CVisualTransition::IsZeroDuration`: no (or a zero) `GeneratedDuration` and no storyboard
    /// or a zero-length one (BeginTime offsets included).
    pub fn is_zero_duration(transition: &DependencyObject) -> bool {
        let generated_zero = match Self::generated_duration(transition) {
            Duration::TimeSpan(ticks) => ticks == 0,
            _ => true,
        };
        let storyboard_zero = Self::storyboard(transition)
            .is_none_or(|storyboard| uno_anim::Storyboard::duration_seconds(&storyboard) == Some(0.0));
        generated_zero && storyboard_zero
    }
}

/// `CVisualStateManager::GetTransition`: the best transition of `group` from `from` to `to`.
pub(crate) fn find_transition(
    group: &DependencyObject,
    from: Option<&DependencyObject>,
    to: &DependencyObject,
) -> Option<Strong<DependencyObject>> {
    let from_name = from.and_then(VisualState::name);
    let to_name = VisualState::name(to);
    let names_a_state = |name: &str| {
        VisualStateGroup::states(group)
            .iter()
            .any(|state| VisualState::name(state).as_deref() == Some(name))
    };
    let equals = |state: &Option<String>, named: &Option<String>| match (state, named) {
        (Some(state), Some(named)) => state.eq_ignore_ascii_case(named),
        (None, None) => true,
        _ => false,
    };

    let mut best: Option<Strong<DependencyObject>> = None;
    let mut default = None;
    let mut best_score = -1;
    for transition in VisualStateGroup::transitions(group) {
        if VisualTransition::is_default(&transition) {
            default = Some(transition);
            continue;
        }
        let mut score = -1;
        let mut skip = false;
        let transition_from = VisualTransition::from(&transition);
        if equals(&from_name, &transition_from) {
            score += 1;
        } else if let Some(name) = &transition_from {
            // A From naming another state of this group disqualifies the transition.
            skip = names_a_state(name);
        }
        let transition_to = VisualTransition::to(&transition);
        if equals(&to_name, &transition_to) {
            score += 2;
        } else if let Some(name) = &transition_to {
            skip = names_a_state(name);
        }
        if !skip && score > best_score {
            best_score = score;
            best = Some(transition);
        }
    }
    best.or(default)
}
