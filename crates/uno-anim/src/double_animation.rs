//! `Microsoft.UI.Xaml.Media.Animation.DoubleAnimation`: From/To/By interpolation of a `double`
//! property with an optional easing curve (ANIM-01, ANIM-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/animation/DoubleAnimation.cpp
//!   winui@14364e6c src/dxaml/xcp/components/animation/DoubleAnimation.cpp
//! Implements: Microsoft.UI.Xaml.Media.Animation.DoubleAnimation
//!
//! `From`, `To` and `By` are nullable (`IReference<double>`): WinUI's `CAnimation::GetValue`
//! reports null for a property still at its default, and `SetValue(null)` resets it to the
//! default. Here the class default hook makes the default null, and the property system
//! accepts a null write for these three properties. Values interpolate in `f32` like
//! `CDoubleAnimation::m_v*` (`XFLOAT`). The `EasingFunction` is evaluated at each tick
//! (`CEasingFunctionBase::EaseValue`), and the eased progress feeds the interpolation.

use uno_base::Strong;
use uno_meta::metadata_api;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::TIMELINE_VTABLE;
use crate::animation::AnimValue;
use crate::easing_functions;
use crate::key_frame_collection::DoubleKeyFrameCollection;
use crate::timeline::{self, TimelineKind, TimelineState, with_state};

pub(crate) static DOUBLE_ANIMATION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DOUBLEANIMATION),
    base: Some(&TIMELINE_VTABLE),
    create: Some(create_double_animation),
    validate_set: Some(timeline::validate_set),
    default_value: Some(default_value),
    drain_class_data: Some(crate::drain_timeline),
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

    /// `DoubleAnimation.EasingFunction` (`None` when unset).
    pub fn easing_function(animation: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match animation.get_value(PropertyIndex(PROP_DOUBLEANIMATION_EASINGFUNCTION)) {
            Value::Object(easing) => Some(easing),
            _ => None,
        }
    }
}

fn nullable(animation: &DependencyObject, property: u32) -> Option<f64> {
    match animation.get_value(PropertyIndex(property)) {
        Value::F64(v) => Some(v),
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
        let base_value = match a.base_value {
            AnimValue::Double(v) => v,
            _ => 0.0,
        };
        let non_animated_base_value = match a.non_animated_base_value {
            AnimValue::Double(v) => v,
            _ => 0.0,
        };
        let from_value = match from {
            None => base_value,
            Some(from) => {
                a.has_handoff = false;
                from
            }
        };
        a.from = AnimValue::Double(from_value);
        match (to, by) {
            (Some(to), _) => {
                a.to = AnimValue::Double(to);
                a.is_to_animation = true;
            }
            (None, None) => {
                a.to = AnimValue::Double(non_animated_base_value);
                a.is_to_animation = true;
            }
            (None, Some(by)) => {
                a.to = AnimValue::Double(from_value + by); // ComputeToUsingFromAndBy
                a.is_to_animation = false;
            }
        }
    });
}

/// `CDoubleAnimation::InterpolateCurrentValue` at the eased current progress:
/// `rEasedProgress = EaseValue(m_pEasingFunction, m_rCurrentProgress)`, then linear blend.
pub(crate) fn interpolate_current_value(animation: &DependencyObject) -> Value {
    let easing = DoubleAnimation::easing_function(animation);
    with_state(animation, |s| {
        let percent_end = easing_functions::ease_value(easing.as_deref(), s.current_progress);
        let percent_start = 1.0 - percent_end;
        let (from, to) = match (&s.animation.from, &s.animation.to) {
            (AnimValue::Double(from), AnimValue::Double(to)) => (*from, *to),
            _ => (0.0, 0.0),
        };
        let current = from * percent_start + percent_end * to;
        s.animation.current_value = AnimValue::Double(current);
        Value::F64(f64::from(current))
    })
}

fn is_a(object: &DependencyObject, ty: u32) -> bool {
    metadata_api::is_assignable_from(TypeIndex(ty), object.type_index())
}

/// `CDoubleAnimation::FindIndependentAnimationTargetsRecursive`: the approved list of
/// independently animatable `double` properties. Reaching a `UIElement` decides by property
/// (and, for transform/projection properties, by what kind of object led there); a transform,
/// projection or clip geometry walks up to the elements using it; a resource dictionary does
/// not disqualify. `TransitionTarget` (internal, not in the public model) is omitted.
pub(crate) fn find_independent_animation_targets_recursive(
    animation: &DependencyObject,
    object: &Strong<DependencyObject>,
    sender: Option<&Strong<DependencyObject>>,
    property: PropertyIndex,
    targets: &mut usize,
) -> bool {
    if is_a(object, TYPE_UIELEMENT) {
        let independent = match property.0 {
            // Canvas.Left/Top only when the element's parent is a Canvas.
            PROP_CANVAS_LEFT | PROP_CANVAS_TOP => object
                .parent()
                .is_some_and(|parent| is_a(&parent, TYPE_CANVAS)),
            PROP_UIELEMENT_OPACITY => true,
            PROP_ROTATETRANSFORM_CENTERX
            | PROP_ROTATETRANSFORM_CENTERY
            | PROP_ROTATETRANSFORM_ANGLE
            | PROP_SCALETRANSFORM_CENTERY
            | PROP_SCALETRANSFORM_SCALEX
            | PROP_SCALETRANSFORM_SCALEY
            | PROP_SCALETRANSFORM_CENTERX
            | PROP_SKEWTRANSFORM_CENTERX
            | PROP_SKEWTRANSFORM_CENTERY
            | PROP_SKEWTRANSFORM_ANGLEX
            | PROP_SKEWTRANSFORM_ANGLEY
            | PROP_TRANSLATETRANSFORM_X
            | PROP_TRANSLATETRANSFORM_Y
            | PROP_COMPOSITETRANSFORM_CENTERX
            | PROP_COMPOSITETRANSFORM_CENTERY
            | PROP_COMPOSITETRANSFORM_SCALEX
            | PROP_COMPOSITETRANSFORM_SCALEY
            | PROP_COMPOSITETRANSFORM_SKEWX
            | PROP_COMPOSITETRANSFORM_SKEWY
            | PROP_COMPOSITETRANSFORM_ROTATION
            | PROP_COMPOSITETRANSFORM_TRANSLATEX
            | PROP_COMPOSITETRANSFORM_TRANSLATEY => {
                // Render transforms and clip transforms are independent.
                sender.is_some_and(|s| is_a(s, TYPE_TRANSFORM) || is_a(s, TYPE_RECTANGLEGEOMETRY))
            }
            PROP_PLANEPROJECTION_ROTATIONY
            | PROP_PLANEPROJECTION_ROTATIONZ
            | PROP_PLANEPROJECTION_ROTATIONX
            | PROP_PLANEPROJECTION_CENTEROFROTATIONX
            | PROP_PLANEPROJECTION_CENTEROFROTATIONY
            | PROP_PLANEPROJECTION_CENTEROFROTATIONZ
            | PROP_PLANEPROJECTION_LOCALOFFSETX
            | PROP_PLANEPROJECTION_LOCALOFFSETY
            | PROP_PLANEPROJECTION_LOCALOFFSETZ
            | PROP_PLANEPROJECTION_GLOBALOFFSETX
            | PROP_PLANEPROJECTION_GLOBALOFFSETY
            | PROP_PLANEPROJECTION_GLOBALOFFSETZ
            | PROP_COMPOSITETRANSFORM3D_CENTERX
            | PROP_COMPOSITETRANSFORM3D_CENTERY
            | PROP_COMPOSITETRANSFORM3D_CENTERZ
            | PROP_COMPOSITETRANSFORM3D_ROTATIONX
            | PROP_COMPOSITETRANSFORM3D_ROTATIONY
            | PROP_COMPOSITETRANSFORM3D_ROTATIONZ
            | PROP_COMPOSITETRANSFORM3D_SCALEX
            | PROP_COMPOSITETRANSFORM3D_SCALEY
            | PROP_COMPOSITETRANSFORM3D_SCALEZ
            | PROP_COMPOSITETRANSFORM3D_TRANSLATEX
            | PROP_COMPOSITETRANSFORM3D_TRANSLATEY
            | PROP_COMPOSITETRANSFORM3D_TRANSLATEZ => true,
            _ => false,
        };
        if independent {
            *targets += 1;
        }
        independent
    } else if is_a(object, TYPE_TRANSFORM)
        || is_a(object, TYPE_TRANSFORMCOLLECTION)
        || is_a(object, TYPE_PROJECTION)
        || is_a(object, TYPE_TRANSFORM3D)
        || is_a(object, TYPE_RECTANGLEGEOMETRY)
    {
        crate::animation::check_element_using_animated_target(animation, object, property, targets)
    } else {
        // A shareable resource defined in a dictionary does not disable the animation.
        is_a(object, TYPE_RESOURCEDICTIONARY)
    }
}

// ---- DoubleAnimationUsingKeyFrames ---------------------------------------------------------

pub(crate) static DOUBLE_ANIMATION_USING_KEY_FRAMES_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DOUBLEANIMATIONUSINGKEYFRAMES),
    base: Some(&DOUBLE_ANIMATION_VTABLE),
    create: Some(create_double_animation_using_key_frames),
    validate_set: Some(timeline::validate_set),
    default_value: Some(default_value),
    drain_class_data: Some(crate::drain_timeline),
    ..ClassVTable::EMPTY
};

fn create_double_animation_using_key_frames(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &DOUBLE_ANIMATION_USING_KEY_FRAMES_VTABLE);
    object.set_class_data(TimelineState::new(TimelineKind::DoubleAnimationUsingKeyFrames));
    let collection = DoubleKeyFrameCollection::create();
    let _ = object.set_value_internal(
        PropertyIndex(PROP_DOUBLEANIMATIONUSINGKEYFRAMES_KEYFRAMES),
        Value::Object(collection),
    );
    object
}


/// Entry points for `DoubleAnimationUsingKeyFrames`.
pub struct DoubleAnimationUsingKeyFrames;

impl DoubleAnimationUsingKeyFrames {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &DOUBLE_ANIMATION_USING_KEY_FRAMES_VTABLE
    }

    /// `new DoubleAnimationUsingKeyFrames()`.
    pub fn create() -> Strong<DependencyObject> {
        create_double_animation_using_key_frames(TypeIndex(TYPE_DOUBLEANIMATIONUSINGKEYFRAMES))
    }

    /// `DoubleAnimationUsingKeyFrames.KeyFrames` (the read-only collection).
    pub fn key_frames(animation: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match animation.get_value(PropertyIndex(PROP_DOUBLEANIMATIONUSINGKEYFRAMES_KEYFRAMES)) {
            Value::Object(collection) => Some(collection),
            _ => None,
        }
    }

    /// `DoubleAnimationUsingKeyFrames.EnableDependentAnimation`.
    pub fn enable_dependent_animation(animation: &DependencyObject) -> bool {
        matches!(
            animation.get_value(PropertyIndex(
                PROP_DOUBLEANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION
            )),
            Value::Bool(true)
        )
    }
}
