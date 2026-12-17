//! Easing functions: `EasingFunctionBase` and the eleven concrete curves (ANIM-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/animation/EasingFunctions.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/EasingFunctions.h
//! Implements: Microsoft.UI.Xaml.Media.Animation.EasingFunctionBase
//! Implements: Microsoft.UI.Xaml.Media.Animation.EasingMode
//! Implements: Microsoft.UI.Xaml.Media.Animation.BackEase
//! Implements: Microsoft.UI.Xaml.Media.Animation.BounceEase
//! Implements: Microsoft.UI.Xaml.Media.Animation.CircleEase
//! Implements: Microsoft.UI.Xaml.Media.Animation.CubicEase
//! Implements: Microsoft.UI.Xaml.Media.Animation.ElasticEase
//! Implements: Microsoft.UI.Xaml.Media.Animation.ExponentialEase
//! Implements: Microsoft.UI.Xaml.Media.Animation.PowerEase
//! Implements: Microsoft.UI.Xaml.Media.Animation.QuadraticEase
//! Implements: Microsoft.UI.Xaml.Media.Animation.QuarticEase
//! Implements: Microsoft.UI.Xaml.Media.Animation.QuinticEase
//! Implements: Microsoft.UI.Xaml.Media.Animation.SineEase
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml_Media_Animation/Given_Ease.cs
//!
//! The curves are ported line-for-line from `EasingFunctions.cpp` in `f32` (`XFLOAT`), so
//! `Given_Ease`'s UWP-generated values match. `Ease` applies the `EasingMode` wrapper
//! (`EaseIn` / `EaseOut` / `EaseInOut`) around each class's `EaseInCore`. The WUC/composition
//! conversion (`GetWUCEasingFunction`) is dropped with the rest of the compositor offload
//! (ANIM-04).

use uno_base::Strong;
use uno_meta::metadata_api::{self, PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};

/// `FLOAT_EPSILON` (`EasingFunctions.cpp:17`): a `double` literal compared against promoted
/// `float` fields.
const FLOAT_EPSILON: f64 = 0.0001;

/// `Microsoft.UI.Xaml.Media.Animation.EasingMode` (`EaseOut = 0` is the default).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EasingMode {
    #[default]
    EaseOut,
    EaseIn,
    EaseInOut,
}

impl EasingMode {
    fn from_value(value: &Value) -> Self {
        match value {
            Value::Enum(v) if *v == i64::from(ENUM_EASINGMODE_EASEIN) => EasingMode::EaseIn,
            Value::Enum(v) if *v == i64::from(ENUM_EASINGMODE_EASEINOUT) => EasingMode::EaseInOut,
            _ => EasingMode::EaseOut,
        }
    }
}

/// The abstract `EasingFunctionBase` vtable every concrete easing class chains to.
pub(crate) static EASING_FUNCTION_BASE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_EASINGFUNCTIONBASE),
    ..ClassVTable::EMPTY
};

/// Entry points for `EasingFunctionBase`; instances are `Strong<DependencyObject>`.
pub struct EasingFunctionBase;

impl EasingFunctionBase {
    /// The abstract base vtable.
    pub const fn class_vtable() -> &'static ClassVTable {
        &EASING_FUNCTION_BASE_VTABLE
    }

    /// `EasingFunctionBase.EasingMode`.
    pub fn easing_mode(easing: &DependencyObject) -> EasingMode {
        EasingMode::from_value(&easing.get_value(PropertyIndex(PROP_EASINGFUNCTIONBASE_EASINGMODE)))
    }

    /// Sets `EasingFunctionBase.EasingMode`.
    pub fn set_easing_mode(
        easing: &DependencyObject,
        mode: EasingMode,
    ) -> Result<(), PropertyError> {
        let value = match mode {
            EasingMode::EaseIn => ENUM_EASINGMODE_EASEIN,
            EasingMode::EaseInOut => ENUM_EASINGMODE_EASEINOUT,
            EasingMode::EaseOut => ENUM_EASINGMODE_EASEOUT,
        };
        easing.set_value(
            PropertyIndex(PROP_EASINGFUNCTIONBASE_EASINGMODE),
            Value::Enum(i64::from(value)),
        )
    }
}

/// `CEasingFunctionBase::EaseValue`: a null easing function leaves the value untouched.
pub fn ease_value(easing: Option<&DependencyObject>, value: f32) -> f32 {
    match easing {
        Some(easing) => ease(easing, value),
        None => value,
    }
}

/// `CEasingFunctionImpl::Ease`: wraps the class's `EaseInCore` in its `EasingMode`.
pub fn ease(easing: &DependencyObject, normalized_time: f32) -> f32 {
    match EasingFunctionBase::easing_mode(easing) {
        EasingMode::EaseIn => ease_in_core(easing, normalized_time),
        EasingMode::EaseOut => 1.0 - ease_in_core(easing, 1.0 - normalized_time),
        EasingMode::EaseInOut => {
            if normalized_time < 0.5 {
                ease_in_core(easing, normalized_time * 2.0) / 2.0
            } else {
                (1.0 - ease_in_core(easing, 2.0 - normalized_time * 2.0)) / 2.0 + 0.5
            }
        }
    }
}

fn f32_param(easing: &DependencyObject, property: u32, default: f32) -> f32 {
    match easing.get_value(PropertyIndex(property)) {
        Value::F64(v) => v as f32,
        _ => default,
    }
}

fn i32_param(easing: &DependencyObject, property: u32, default: i32) -> i32 {
    match easing.get_value(PropertyIndex(property)) {
        Value::I32(v) => v,
        _ => default,
    }
}

fn is_a(easing: &DependencyObject, ty: u32) -> bool {
    metadata_api::is_assignable_from(TypeIndex(ty), easing.type_index())
}

/// `EaseInCore` (virtual): dispatches to the concrete curve.
fn ease_in_core(easing: &DependencyObject, normalized_time: f32) -> f32 {
    if is_a(easing, TYPE_CIRCLEEASE) {
        // CCircInterpolator::EaseInCore
        let t = normalized_time.clamp(-1.0, 1.0);
        -((1.0 - (t * t)).sqrt() - 1.0)
    } else if is_a(easing, TYPE_BACKEASE) {
        // CBackInterpolator::EaseInCore
        let mut t = normalized_time;
        if t < 0.0 {
            t = 0.0;
        }
        let amplitude = f32_param(easing, PROP_BACKEASE_AMPLITUDE, 1.0);
        (t * t * t) - t * amplitude * (t * std::f32::consts::PI).sin()
    } else if is_a(easing, TYPE_EXPONENTIALEASE) {
        // CExponentialInterpolator::EaseInCore
        let exponent = f32_param(easing, PROP_EXPONENTIALEASE_EXPONENT, 2.0);
        if f64::from(exponent) >= -FLOAT_EPSILON && f64::from(exponent) <= FLOAT_EPSILON {
            return normalized_time;
        }
        let e = std::f32::consts::E;
        (e.powf(exponent * normalized_time) - 1.0) / (e.powf(exponent) - 1.0)
    } else if is_a(easing, TYPE_POWEREASE) {
        // CPowerInterpolator::EaseInCore
        let power = f32_param(easing, PROP_POWEREASE_POWER, 2.0);
        let effective_power = if power > 0.0 { power } else { 0.0 };
        normalized_time.powf(effective_power)
    } else if is_a(easing, TYPE_QUADRATICEASE) {
        normalized_time * normalized_time
    } else if is_a(easing, TYPE_CUBICEASE) {
        normalized_time * normalized_time * normalized_time
    } else if is_a(easing, TYPE_QUARTICEASE) {
        let t2 = normalized_time * normalized_time;
        t2 * t2
    } else if is_a(easing, TYPE_QUINTICEASE) {
        let t2 = normalized_time * normalized_time;
        t2 * t2 * normalized_time
    } else if is_a(easing, TYPE_ELASTICEASE) {
        // CElasticInterpolator::EaseInCore
        let oscillations = i32_param(easing, PROP_ELASTICEASE_OSCILLATIONS, 3);
        let oscillations = if oscillations >= 0 {
            oscillations as f32
        } else {
            0.0
        };
        let springiness = f32_param(easing, PROP_ELASTICEASE_SPRINGINESS, 3.0);
        let exponential_modifier = if f64::from(springiness) >= -FLOAT_EPSILON
            && f64::from(springiness) <= FLOAT_EPSILON
        {
            normalized_time
        } else {
            let e = std::f32::consts::E;
            (e.powf(springiness * normalized_time) - 1.0) / (e.powf(springiness) - 1.0)
        };
        let pi = std::f32::consts::PI;
        exponential_modifier
            * (normalized_time * ((2.0 * pi * oscillations) + (pi / 2.0))).sin()
    } else if is_a(easing, TYPE_BOUNCEEASE) {
        // CBounceInterpolator::EaseInCore
        let bounces_raw = i32_param(easing, PROP_BOUNCEEASE_BOUNCES, 3);
        let bounces = if bounces_raw >= 0 {
            bounces_raw as f32
        } else {
            0.0
        };
        let bounciness_raw = f32_param(easing, PROP_BOUNCEEASE_BOUNCINESS, 2.0);
        let bounciness = if f64::from(bounciness_raw) <= 1.0 + FLOAT_EPSILON {
            1.01f32
        } else {
            bounciness_raw
        };
        let pow = bounciness.powf(bounces);
        let one_minus_bounciness = 1.0 - bounciness;
        let sum_of_units = (1.0 - pow) / one_minus_bounciness + pow / 2.0;
        let unit_at_t = normalized_time * sum_of_units;
        let bounce_at_t = (((-unit_at_t * (1.0 - bounciness) + 1.0) as f64).ln()
            / f64::from(bounciness).ln()) as f32;
        let start = bounce_at_t.floor();
        let end = start + 1.0;
        let start_time = (1.0 - bounciness.powf(start)) / (one_minus_bounciness * sum_of_units);
        let end_time = (1.0 - bounciness.powf(end)) / (one_minus_bounciness * sum_of_units);
        let mid_time = (start_time + end_time) / 2.0;
        let time_relative_to_peak = normalized_time - mid_time;
        let radius = mid_time - start_time;
        let amplitude = (1.0 / bounciness).powf(bounces - start);
        (-amplitude / (radius * radius))
            * (time_relative_to_peak - radius)
            * (time_relative_to_peak + radius)
    } else if is_a(easing, TYPE_SINEEASE) {
        // CSineInterpolator::EaseInCore
        1.0 - ((1.0 - normalized_time) * (std::f32::consts::PI / 2.0)).sin()
    } else {
        // CEasingFunctionBase::EaseInCore default.
        normalized_time
    }
}

macro_rules! easing_type {
    ($name:ident, $type_index:ident, $vtable:ident, $create:ident) => {
        pub(crate) static $vtable: ClassVTable = ClassVTable {
            type_index: TypeIndex($type_index),
            base: Some(&EASING_FUNCTION_BASE_VTABLE),
            create: Some($create),
            ..ClassVTable::EMPTY
        };

        fn $create(type_index: TypeIndex) -> Strong<DependencyObject> {
            DependencyObject::with_type(type_index, &$vtable)
        }

        impl $name {
            /// The class vtable, for activation by name.
            pub const fn class_vtable() -> &'static ClassVTable {
                &$vtable
            }

            /// `new <Name>()`.
            pub fn create() -> Strong<DependencyObject> {
                $create(TypeIndex($type_index))
            }
        }
    };
}

/// `Microsoft.UI.Xaml.Media.Animation.BackEase`.
pub struct BackEase;
easing_type!(BackEase, TYPE_BACKEASE, BACK_EASE_VTABLE, create_back_ease);

/// `Microsoft.UI.Xaml.Media.Animation.BounceEase`.
pub struct BounceEase;
easing_type!(BounceEase, TYPE_BOUNCEEASE, BOUNCE_EASE_VTABLE, create_bounce_ease);

/// `Microsoft.UI.Xaml.Media.Animation.CircleEase`.
pub struct CircleEase;
easing_type!(CircleEase, TYPE_CIRCLEEASE, CIRCLE_EASE_VTABLE, create_circle_ease);

/// `Microsoft.UI.Xaml.Media.Animation.CubicEase`.
pub struct CubicEase;
easing_type!(CubicEase, TYPE_CUBICEASE, CUBIC_EASE_VTABLE, create_cubic_ease);

/// `Microsoft.UI.Xaml.Media.Animation.ElasticEase`.
pub struct ElasticEase;
easing_type!(ElasticEase, TYPE_ELASTICEASE, ELASTIC_EASE_VTABLE, create_elastic_ease);

/// `Microsoft.UI.Xaml.Media.Animation.ExponentialEase`.
pub struct ExponentialEase;
easing_type!(
    ExponentialEase,
    TYPE_EXPONENTIALEASE,
    EXPONENTIAL_EASE_VTABLE,
    create_exponential_ease
);

/// `Microsoft.UI.Xaml.Media.Animation.PowerEase`.
pub struct PowerEase;
easing_type!(PowerEase, TYPE_POWEREASE, POWER_EASE_VTABLE, create_power_ease);

/// `Microsoft.UI.Xaml.Media.Animation.QuadraticEase`.
pub struct QuadraticEase;
easing_type!(
    QuadraticEase,
    TYPE_QUADRATICEASE,
    QUADRATIC_EASE_VTABLE,
    create_quadratic_ease
);

/// `Microsoft.UI.Xaml.Media.Animation.QuarticEase`.
pub struct QuarticEase;
easing_type!(QuarticEase, TYPE_QUARTICEASE, QUARTIC_EASE_VTABLE, create_quartic_ease);

/// `Microsoft.UI.Xaml.Media.Animation.QuinticEase`.
pub struct QuinticEase;
easing_type!(QuinticEase, TYPE_QUINTICEASE, QUINTIC_EASE_VTABLE, create_quintic_ease);

/// `Microsoft.UI.Xaml.Media.Animation.SineEase`.
pub struct SineEase;
easing_type!(SineEase, TYPE_SINEEASE, SINE_EASE_VTABLE, create_sine_ease);
