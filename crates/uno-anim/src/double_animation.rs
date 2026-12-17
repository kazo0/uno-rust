//! `Microsoft.UI.Xaml.Media.Animation.DoubleAnimation`: From/To/By linear interpolation of a
//! `double` property (ANIM-01). Easing is plan 04-06.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/animation/DoubleAnimation.cpp
//! Implements: Microsoft.UI.Xaml.Media.Animation.DoubleAnimation
//!
//! `From`, `To` and `By` are nullable (`IReference<double>`): WinUI's `CAnimation::GetValue`
//! reports null for a property still at its default, and `SetValue(null)` resets it to the
//! default. Here the class default hook makes the default null, and the property system
//! accepts a null write for these three properties. Values interpolate in `f32` like
//! `CDoubleAnimation::m_v*` (`XFLOAT`).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_DOUBLEANIMATION_BY, PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION,
    PROP_DOUBLEANIMATION_FROM, PROP_DOUBLEANIMATION_TO, TYPE_DOUBLEANIMATION,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::TIMELINE_VTABLE;
use crate::timeline::{self, TimelineKind, TimelineState, with_state};

pub(crate) static DOUBLE_ANIMATION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DOUBLEANIMATION),
    base: Some(&TIMELINE_VTABLE),
    create: Some(create_double_animation),
    validate_set: Some(timeline::validate_set),
    default_value: Some(default_value),
    ..ClassVTable::EMPTY
};

fn create_double_animation(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &DOUBLE_ANIMATION_VTABLE);
    object.set_class_data(TimelineState::new(TimelineKind::DoubleAnimation));
    object
}

/// From/To/By default to null (`CAnimation::GetValue` with `IsPropertyDefault`).
fn default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    matches!(
        property.0,
        PROP_DOUBLEANIMATION_FROM | PROP_DOUBLEANIMATION_TO | PROP_DOUBLEANIMATION_BY
    )
    .then_some(Value::Null)
}

/// Entry points for `DoubleAnimation`; instances are `Strong<DependencyObject>`.
pub struct DoubleAnimation;

impl DoubleAnimation {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &DOUBLE_ANIMATION_VTABLE
    }

    /// `new DoubleAnimation()`.
    pub fn create() -> Strong<DependencyObject> {
        create_double_animation(TypeIndex(TYPE_DOUBLEANIMATION))
    }

    /// `DoubleAnimation.From` (`None` when null).
    pub fn from(animation: &DependencyObject) -> Option<f64> {
        nullable(animation, PROP_DOUBLEANIMATION_FROM)
    }

    /// `DoubleAnimation.To` (`None` when null).
    pub fn to(animation: &DependencyObject) -> Option<f64> {
        nullable(animation, PROP_DOUBLEANIMATION_TO)
    }

    /// `DoubleAnimation.By` (`None` when null).
    pub fn by(animation: &DependencyObject) -> Option<f64> {
        nullable(animation, PROP_DOUBLEANIMATION_BY)
    }

    /// `DoubleAnimation.EnableDependentAnimation`.
    pub fn enable_dependent_animation(animation: &DependencyObject) -> bool {
        matches!(
            animation.get_value(PropertyIndex(PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION)),
            Value::Bool(true)
        )
    }
}

fn nullable(animation: &DependencyObject, property: u32) -> Option<f64> {
    match animation.get_value(PropertyIndex(property)) {
        Value::F64(v) => Some(v),
        _ => None,
    }
}

/// A property value as the animation's `XFLOAT` (`CDoubleAnimation::GetAnimationBaseValue`).
pub(crate) fn value_as_f32(value: &Value) -> Option<f32> {
    match value {
        Value::F64(v) => Some(*v as f32),
        _ => None,
    }
}

/// The From/To setup of `ReadBaseValuesFromTargetOrHandoff`: a null From starts at the base
/// value; a null To goes to `From + By`, or back to the non-animated base without a By.
pub(crate) fn initialize_from_to(animation: &Strong<DependencyObject>) {
    let from = DoubleAnimation::from(animation).map(|v| v as f32);
    let to = DoubleAnimation::to(animation).map(|v| v as f32);
    let by = DoubleAnimation::by(animation).map(|v| v as f32);
    with_state(animation, |s| {
        let a = &mut s.animation;
        match from {
            None => a.from = a.base_value,
            Some(from) => {
                a.from = from;
                a.has_handoff = false;
            }
        }
        match (to, by) {
            (Some(to), _) => {
                a.to = to;
                a.is_to_animation = true;
            }
            (None, None) => {
                a.to = a.non_animated_base_value;
                a.is_to_animation = true;
            }
            (None, Some(by)) => {
                a.to = a.from + by; // ComputeToUsingFromAndBy
                a.is_to_animation = false;
            }
        }
    });
}

/// `CDoubleAnimation::InterpolateCurrentValue` at the current progress (linear until easing
/// lands in 04-06).
pub(crate) fn interpolate_current_value(animation: &DependencyObject) -> Value {
    with_state(animation, |s| {
        let percent_end = s.current_progress;
        let percent_start = 1.0 - percent_end;
        let a = &mut s.animation;
        a.current_value = a.from * percent_start + percent_end * a.to;
        Value::F64(f64::from(a.current_value))
    })
}
