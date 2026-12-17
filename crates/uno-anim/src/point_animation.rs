//! `Microsoft.UI.Xaml.Media.Animation.PointAnimation` and `PointAnimationUsingKeyFrames`:
//! From/To/By and key-frame animation of a `Point` property (ANIM-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/animation/PointAnimation.cpp
//!   winui@14364e6c src/dxaml/xcp/core/animation/PointKeyFrame.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/PointAnimation.h
//! Implements: Microsoft.UI.Xaml.Media.Animation.PointAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.PointAnimationUsingKeyFrames
//!
//! Points are `XPOINTF` (`f32` x/y) operands (`CPointAnimation::m_pt*`); x and y interpolate
//! independently. `PointAnimation` keeps `CAnimation`'s default independent-animation answer
//! (dependent), so a continuous Point animation needs `EnableDependentAnimation` unless it is
//! zero-duration.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{ClassVTable, DependencyObject, StructValue, Value};
use uno_types::Point;

use crate::TIMELINE_VTABLE;
use crate::animation::AnimValue;
use crate::easing_functions;
use crate::key_frame_collection::PointKeyFrameCollection;
use crate::timeline::{self, TimelineKind, TimelineState, with_state};

pub(crate) static POINT_ANIMATION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_POINTANIMATION),
    base: Some(&TIMELINE_VTABLE),
    create: Some(create_point_animation),
    validate_set: Some(timeline::validate_set),
    default_value: Some(default_value),
    drain_class_data: Some(crate::drain_timeline),
    ..ClassVTable::EMPTY
};

fn create_point_animation(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &POINT_ANIMATION_VTABLE);
    object.set_class_data(TimelineState::new(TimelineKind::PointAnimation));
    object
}

/// From/To/By default to null (`Point?` in Uno; `CAnimation::GetValue` with `IsPropertyDefault`).
fn default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    matches!(
        property.0,
        PROP_POINTANIMATION_FROM | PROP_POINTANIMATION_TO | PROP_POINTANIMATION_BY
    )
    .then_some(Value::Null)
}

fn nullable_point(animation: &DependencyObject, property: u32) -> Option<Point> {
    match animation.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::Point(point)) => Some(point),
        _ => None,
    }
}

/// Entry points for `PointAnimation`; instances are `Strong<DependencyObject>`.
pub struct PointAnimation;

impl PointAnimation {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &POINT_ANIMATION_VTABLE
    }

    /// `new PointAnimation()`.
    pub fn create() -> Strong<DependencyObject> {
        create_point_animation(TypeIndex(TYPE_POINTANIMATION))
    }

    /// `PointAnimation.From` (`None` when null).
    pub fn from(animation: &DependencyObject) -> Option<Point> {
        nullable_point(animation, PROP_POINTANIMATION_FROM)
    }

    /// `PointAnimation.To` (`None` when null).
    pub fn to(animation: &DependencyObject) -> Option<Point> {
        nullable_point(animation, PROP_POINTANIMATION_TO)
    }

    /// `PointAnimation.By` (`None` when null).
    pub fn by(animation: &DependencyObject) -> Option<Point> {
        nullable_point(animation, PROP_POINTANIMATION_BY)
    }

    /// `PointAnimation.EnableDependentAnimation`.
    pub fn enable_dependent_animation(animation: &DependencyObject) -> bool {
        matches!(
            animation.get_value(PropertyIndex(PROP_POINTANIMATION_ENABLEDEPENDENTANIMATION)),
            Value::Bool(true)
        )
    }

    /// `PointAnimation.EasingFunction` (`None` when unset).
    pub fn easing_function(animation: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match animation.get_value(PropertyIndex(PROP_POINTANIMATION_EASINGFUNCTION)) {
            Value::Object(easing) => Some(easing),
            _ => None,
        }
    }
}

/// The From/To setup of `ReadBaseValuesFromTargetOrHandoff` for a Point animation.
pub(crate) fn initialize_from_to(animation: &Strong<DependencyObject>) {
    let from = PointAnimation::from(animation).map(|p| (p.x as f32, p.y as f32));
    let to = PointAnimation::to(animation).map(|p| (p.x as f32, p.y as f32));
    let by = PointAnimation::by(animation).map(|p| (p.x as f32, p.y as f32));
    with_state(animation, |s| {
        let a = &mut s.animation;
        let base_value = match a.base_value {
            AnimValue::Point(x, y) => (x, y),
            _ => (0.0, 0.0),
        };
        let non_animated_base_value = match a.non_animated_base_value {
            AnimValue::Point(x, y) => (x, y),
            _ => (0.0, 0.0),
        };
        let from_value = match from {
            None => base_value,
            Some(from) => {
                a.has_handoff = false;
                from
            }
        };
        a.from = AnimValue::Point(from_value.0, from_value.1);
        match (to, by) {
            (Some(to), _) => {
                a.to = AnimValue::Point(to.0, to.1);
                a.is_to_animation = true;
            }
            (None, None) => {
                a.to = AnimValue::Point(non_animated_base_value.0, non_animated_base_value.1);
                a.is_to_animation = true;
            }
            (None, Some(by)) => {
                // ComputeToUsingFromAndBy
                a.to = AnimValue::Point(from_value.0 + by.0, from_value.1 + by.1);
                a.is_to_animation = false;
            }
        }
    });
}

/// `CPointAnimation::InterpolateCurrentValue` at the eased current progress.
pub(crate) fn interpolate_current_value(animation: &DependencyObject) -> Value {
    let easing = PointAnimation::easing_function(animation);
    with_state(animation, |s| {
        let percent_end = easing_functions::ease_value(easing.as_deref(), s.current_progress);
        let percent_start = 1.0 - percent_end;
        let (from_x, from_y, to_x, to_y) = match (&s.animation.from, &s.animation.to) {
            (AnimValue::Point(fx, fy), AnimValue::Point(tx, ty)) => (*fx, *fy, *tx, *ty),
            _ => (0.0, 0.0, 0.0, 0.0),
        };
        let x = from_x * percent_start + percent_end * to_x;
        let y = from_y * percent_start + percent_end * to_y;
        s.animation.current_value = AnimValue::Point(x, y);
        Value::Struct(StructValue::Point(Point {
            x: f64::from(x),
            y: f64::from(y),
        }))
    })
}

// ---- PointAnimationUsingKeyFrames ----------------------------------------------------------

pub(crate) static POINT_ANIMATION_USING_KEY_FRAMES_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_POINTANIMATIONUSINGKEYFRAMES),
    base: Some(&POINT_ANIMATION_VTABLE),
    create: Some(create_point_animation_using_key_frames),
    validate_set: Some(timeline::validate_set),
    default_value: Some(default_value),
    drain_class_data: Some(crate::drain_timeline),
    ..ClassVTable::EMPTY
};

fn create_point_animation_using_key_frames(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object =
        DependencyObject::with_type(type_index, &POINT_ANIMATION_USING_KEY_FRAMES_VTABLE);
    object.set_class_data(TimelineState::new(TimelineKind::PointAnimationUsingKeyFrames));
    let collection = PointKeyFrameCollection::create();
    let _ = object.set_value_internal(
        PropertyIndex(PROP_POINTANIMATIONUSINGKEYFRAMES_KEYFRAMES),
        Value::Object(collection),
    );
    object
}


/// Entry points for `PointAnimationUsingKeyFrames`.
pub struct PointAnimationUsingKeyFrames;

impl PointAnimationUsingKeyFrames {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &POINT_ANIMATION_USING_KEY_FRAMES_VTABLE
    }

    /// `new PointAnimationUsingKeyFrames()`.
    pub fn create() -> Strong<DependencyObject> {
        create_point_animation_using_key_frames(TypeIndex(TYPE_POINTANIMATIONUSINGKEYFRAMES))
    }

    /// `PointAnimationUsingKeyFrames.KeyFrames` (the read-only collection).
    pub fn key_frames(animation: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match animation.get_value(PropertyIndex(PROP_POINTANIMATIONUSINGKEYFRAMES_KEYFRAMES)) {
            Value::Object(collection) => Some(collection),
            _ => None,
        }
    }

    /// `PointAnimationUsingKeyFrames.EnableDependentAnimation`.
    pub fn enable_dependent_animation(animation: &DependencyObject) -> bool {
        matches!(
            animation.get_value(PropertyIndex(
                PROP_POINTANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION
            )),
            Value::Bool(true)
        )
    }
}
