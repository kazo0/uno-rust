//! The key-frame classes: Linear/Discrete/Easing/Spline Double, Color and Point key frames and
//! `ObjectKeyFrame`/`DiscreteObjectKeyFrame` (ANIM-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/animation/KeyFrame.cpp
//!   winui@14364e6c src/dxaml/xcp/components/animation/KeyFrame.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/DoubleKeyFrame.h
//!   winui@14364e6c src/dxaml/xcp/core/inc/ColorKeyFrame.h
//!   winui@14364e6c src/dxaml/xcp/core/inc/PointKeyFrame.h
//!   winui@14364e6c src/dxaml/xcp/core/inc/ObjectKeyFrame.h
//!   winui@14364e6c src/dxaml/xcp/core/animation/DoubleKeyFrame.cpp
//!   winui@14364e6c src/dxaml/xcp/core/animation/ColorKeyFrame.cpp
//!   winui@14364e6c src/dxaml/xcp/core/animation/PointKeyFrame.cpp
//!   winui@14364e6c src/dxaml/xcp/core/animation/ObjectKeyFrame.cpp
//! Implements: Microsoft.UI.Xaml.Media.Animation.DoubleKeyFrame
//! Implements: Microsoft.UI.Xaml.Media.Animation.LinearDoubleKeyFrame
//! Implements: Microsoft.UI.Xaml.Media.Animation.DiscreteDoubleKeyFrame
//! Implements: Microsoft.UI.Xaml.Media.Animation.SplineDoubleKeyFrame
//! Implements: Microsoft.UI.Xaml.Media.Animation.EasingDoubleKeyFrame
//! Implements: Microsoft.UI.Xaml.Media.Animation.ColorKeyFrame
//! Implements: Microsoft.UI.Xaml.Media.Animation.LinearColorKeyFrame
//! Implements: Microsoft.UI.Xaml.Media.Animation.DiscreteColorKeyFrame
//! Implements: Microsoft.UI.Xaml.Media.Animation.SplineColorKeyFrame
//! Implements: Microsoft.UI.Xaml.Media.Animation.EasingColorKeyFrame
//! Implements: Microsoft.UI.Xaml.Media.Animation.PointKeyFrame
//! Implements: Microsoft.UI.Xaml.Media.Animation.LinearPointKeyFrame
//! Implements: Microsoft.UI.Xaml.Media.Animation.DiscretePointKeyFrame
//! Implements: Microsoft.UI.Xaml.Media.Animation.SplinePointKeyFrame
//! Implements: Microsoft.UI.Xaml.Media.Animation.EasingPointKeyFrame
//! Implements: Microsoft.UI.Xaml.Media.Animation.ObjectKeyFrame
//! Implements: Microsoft.UI.Xaml.Media.Animation.DiscreteObjectKeyFrame
//!
//! Every key frame is a `DependencyObject` with a `KeyTime` and a `Value`; the class data holds
//! the normalized key time percent computed by `InitializeKeyFrames` at Begin (WinUI's
//! `m_keyTime->Value().GetPercent()`). `GetEffectiveProgress` (virtual) turns a segment's
//! linear progress into the value's progress: linear passes it through, discrete returns 0
//! (clamp to the segment's starting value), spline runs the `KeySpline`, easing runs the
//! key frame's `EasingFunction`.

use uno_base::Strong;
use uno_meta::metadata_api::{self, PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{ClassVTable, DependencyObject, StructValue, Value};

use crate::animation::AnimValue;
use crate::easing_functions;
use crate::key_spline::KeySpline;
use crate::timeline::TimelineKind;

/// `CKeyFrame::m_keyTime->Value().GetPercent()`, filled at Begin.
#[derive(Default)]
pub(crate) struct KeyFrameState {
    pub percent: f32,
}

/// `InitializeKeyFrames` writes the normalized key time percent onto the frame.
pub(crate) fn set_percent(frame: &DependencyObject, percent: f32) {
    frame.class_data_mut::<KeyFrameState, _>(|s| s.percent = percent);
}

/// The frame's normalized key time percent (0 before `InitializeKeyFrames`).
pub(crate) fn percent(frame: &DependencyObject) -> f32 {
    frame
        .class_data::<KeyFrameState, f32>(|s| s.percent)
        .unwrap_or(0.0)
}

/// The `KeyTime` DP a frame carries (the property lives on its abstract base class).
pub(crate) fn key_time_property(frame: &DependencyObject) -> Option<u32> {
    let ty = frame.type_index();
    [
        (TYPE_DOUBLEKEYFRAME, PROP_DOUBLEKEYFRAME_KEYTIME),
        (TYPE_COLORKEYFRAME, PROP_COLORKEYFRAME_KEYTIME),
        (TYPE_POINTKEYFRAME, PROP_POINTKEYFRAME_KEYTIME),
        (TYPE_OBJECTKEYFRAME, PROP_OBJECTKEYFRAME_KEYTIME),
    ]
    .into_iter()
    .find(|(base, _)| metadata_api::is_assignable_from(TypeIndex(*base), ty))
    .map(|(_, property)| property)
}

/// The frame's `KeyTime` in 100 ns ticks (`m_keyTime->Value().GetTimeSpanInSec()` in ticks).
pub fn key_time_ticks(frame: &DependencyObject) -> Option<i64> {
    let property = key_time_property(frame)?;
    match frame.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::KeyTime(time)) => Some(time.time_span_ticks),
        _ => None,
    }
}

/// The `Value` DP of a key-frame animation of `kind`.
pub(crate) fn value_property(kind: TimelineKind) -> u32 {
    match kind {
        TimelineKind::ColorAnimation | TimelineKind::ColorAnimationUsingKeyFrames => {
            PROP_COLORKEYFRAME_VALUE
        }
        TimelineKind::PointAnimation | TimelineKind::PointAnimationUsingKeyFrames => {
            PROP_POINTKEYFRAME_VALUE
        }
        TimelineKind::ObjectAnimationUsingKeyFrames => PROP_OBJECTKEYFRAME_VALUE,
        _ => PROP_DOUBLEKEYFRAME_VALUE,
    }
}

/// The frame's `Value` as the animation's operand (`pKeyFrame->GetValue(m_pDPValue)`).
pub(crate) fn read_value(frame: &DependencyObject, kind: TimelineKind) -> AnimValue {
    let property = value_property(kind);
    let value = frame.get_value(PropertyIndex(property));
    AnimValue::from_property_value(kind, &value).unwrap_or_default()
}

fn is_a(frame: &DependencyObject, ty: u32) -> bool {
    metadata_api::is_assignable_from(TypeIndex(ty), frame.type_index())
}

/// `CKeyFrame::IsDiscrete`.
pub(crate) fn is_discrete(frame: &DependencyObject) -> bool {
    [
        TYPE_DISCRETEDOUBLEKEYFRAME,
        TYPE_DISCRETECOLORKEYFRAME,
        TYPE_DISCRETEPOINTKEYFRAME,
        TYPE_DISCRETEOBJECTKEYFRAME,
    ]
    .into_iter()
    .any(|ty| is_a(frame, ty))
}

fn object_property(frame: &DependencyObject, property: u32) -> Option<Strong<DependencyObject>> {
    match frame.get_value(PropertyIndex(property)) {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

/// `CKeyFrame::GetEffectiveProgress` (virtual).
pub(crate) fn effective_progress(frame: &DependencyObject, progress: f32) -> f32 {
    if is_discrete(frame) {
        // Discrete keyframes clamp to the starting value of the time segment
        return 0.0;
    }
    if is_a(frame, TYPE_SPLINEDOUBLEKEYFRAME) {
        return spline_progress(frame, PROP_SPLINEDOUBLEKEYFRAME_KEYSPLINE, progress);
    }
    if is_a(frame, TYPE_SPLINECOLORKEYFRAME) {
        return spline_progress(frame, PROP_SPLINECOLORKEYFRAME_KEYSPLINE, progress);
    }
    if is_a(frame, TYPE_SPLINEPOINTKEYFRAME) {
        return spline_progress(frame, PROP_SPLINEPOINTKEYFRAME_KEYSPLINE, progress);
    }
    if is_a(frame, TYPE_EASINGDOUBLEKEYFRAME) {
        return easing_progress(frame, PROP_EASINGDOUBLEKEYFRAME_EASINGFUNCTION, progress);
    }
    if is_a(frame, TYPE_EASINGCOLORKEYFRAME) {
        return easing_progress(frame, PROP_EASINGCOLORKEYFRAME_EASINGFUNCTION, progress);
    }
    if is_a(frame, TYPE_EASINGPOINTKEYFRAME) {
        return easing_progress(frame, PROP_EASINGPOINTKEYFRAME_EASINGFUNCTION, progress);
    }
    progress
}

fn spline_progress(frame: &DependencyObject, property: u32, progress: f32) -> f32 {
    match object_property(frame, property) {
        Some(spline) => KeySpline::get_spline_progress(&spline, progress),
        None => 0.0,
    }
}

fn easing_progress(frame: &DependencyObject, property: u32, progress: f32) -> f32 {
    let easing = object_property(frame, property);
    easing_functions::ease_value(easing.as_deref(), progress)
}

// ---- Abstract base vtables -----------------------------------------------------------------

pub(crate) static DOUBLE_KEY_FRAME_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DOUBLEKEYFRAME),
    ..ClassVTable::EMPTY
};

pub(crate) static COLOR_KEY_FRAME_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_COLORKEYFRAME),
    ..ClassVTable::EMPTY
};

pub(crate) static POINT_KEY_FRAME_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_POINTKEYFRAME),
    ..ClassVTable::EMPTY
};

pub(crate) static OBJECT_KEY_FRAME_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_OBJECTKEYFRAME),
    ..ClassVTable::EMPTY
};

fn new_key_frame(type_index: TypeIndex, vtable: &'static ClassVTable) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, vtable);
    object.set_class_data(KeyFrameState::default());
    object
}

macro_rules! key_frame_type {
    ($name:ident, $type_index:ident, $vtable:ident, $base:expr, $create:ident) => {
        pub(crate) static $vtable: ClassVTable = ClassVTable {
            type_index: TypeIndex($type_index),
            base: Some($base),
            create: Some($create),
            ..ClassVTable::EMPTY
        };

        fn $create(type_index: TypeIndex) -> Strong<DependencyObject> {
            new_key_frame(type_index, &$vtable)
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

macro_rules! spline_key_frame_type {
    ($name:ident, $type_index:ident, $vtable:ident, $base:expr, $create:ident, $spline_prop:ident) => {
        pub(crate) static $vtable: ClassVTable = ClassVTable {
            type_index: TypeIndex($type_index),
            base: Some($base),
            create: Some($create),
            ..ClassVTable::EMPTY
        };

        fn $create(type_index: TypeIndex) -> Strong<DependencyObject> {
            let object = new_key_frame(type_index, &$vtable);
            // `CSpline*KeyFrame::Create` creates a default KeySpline (0,0)-(1,1).
            let spline = KeySpline::create();
            let _ = object.set_value(PropertyIndex($spline_prop), Value::Object(spline));
            object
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

            /// The frame's `KeySpline` (never null after creation).
            pub fn key_spline(frame: &DependencyObject) -> Option<Strong<DependencyObject>> {
                object_property(frame, $spline_prop)
            }
        }
    };
}

// ---- Double key frames ---------------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.LinearDoubleKeyFrame`.
pub struct LinearDoubleKeyFrame;
key_frame_type!(
    LinearDoubleKeyFrame,
    TYPE_LINEARDOUBLEKEYFRAME,
    LINEAR_DOUBLE_KEY_FRAME_VTABLE,
    &DOUBLE_KEY_FRAME_VTABLE,
    create_linear_double_key_frame
);

/// `Microsoft.UI.Xaml.Media.Animation.DiscreteDoubleKeyFrame`.
pub struct DiscreteDoubleKeyFrame;
key_frame_type!(
    DiscreteDoubleKeyFrame,
    TYPE_DISCRETEDOUBLEKEYFRAME,
    DISCRETE_DOUBLE_KEY_FRAME_VTABLE,
    &DOUBLE_KEY_FRAME_VTABLE,
    create_discrete_double_key_frame
);

/// `Microsoft.UI.Xaml.Media.Animation.SplineDoubleKeyFrame`.
pub struct SplineDoubleKeyFrame;
spline_key_frame_type!(
    SplineDoubleKeyFrame,
    TYPE_SPLINEDOUBLEKEYFRAME,
    SPLINE_DOUBLE_KEY_FRAME_VTABLE,
    &DOUBLE_KEY_FRAME_VTABLE,
    create_spline_double_key_frame,
    PROP_SPLINEDOUBLEKEYFRAME_KEYSPLINE
);

/// `Microsoft.UI.Xaml.Media.Animation.EasingDoubleKeyFrame`.
pub struct EasingDoubleKeyFrame;
key_frame_type!(
    EasingDoubleKeyFrame,
    TYPE_EASINGDOUBLEKEYFRAME,
    EASING_DOUBLE_KEY_FRAME_VTABLE,
    &DOUBLE_KEY_FRAME_VTABLE,
    create_easing_double_key_frame
);

// ---- Color key frames ----------------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.LinearColorKeyFrame`.
pub struct LinearColorKeyFrame;
key_frame_type!(
    LinearColorKeyFrame,
    TYPE_LINEARCOLORKEYFRAME,
    LINEAR_COLOR_KEY_FRAME_VTABLE,
    &COLOR_KEY_FRAME_VTABLE,
    create_linear_color_key_frame
);

/// `Microsoft.UI.Xaml.Media.Animation.DiscreteColorKeyFrame`.
pub struct DiscreteColorKeyFrame;
key_frame_type!(
    DiscreteColorKeyFrame,
    TYPE_DISCRETECOLORKEYFRAME,
    DISCRETE_COLOR_KEY_FRAME_VTABLE,
    &COLOR_KEY_FRAME_VTABLE,
    create_discrete_color_key_frame
);

/// `Microsoft.UI.Xaml.Media.Animation.SplineColorKeyFrame`.
pub struct SplineColorKeyFrame;
spline_key_frame_type!(
    SplineColorKeyFrame,
    TYPE_SPLINECOLORKEYFRAME,
    SPLINE_COLOR_KEY_FRAME_VTABLE,
    &COLOR_KEY_FRAME_VTABLE,
    create_spline_color_key_frame,
    PROP_SPLINECOLORKEYFRAME_KEYSPLINE
);

/// `Microsoft.UI.Xaml.Media.Animation.EasingColorKeyFrame`.
pub struct EasingColorKeyFrame;
key_frame_type!(
    EasingColorKeyFrame,
    TYPE_EASINGCOLORKEYFRAME,
    EASING_COLOR_KEY_FRAME_VTABLE,
    &COLOR_KEY_FRAME_VTABLE,
    create_easing_color_key_frame
);

// ---- Point key frames ----------------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.LinearPointKeyFrame`.
pub struct LinearPointKeyFrame;
key_frame_type!(
    LinearPointKeyFrame,
    TYPE_LINEARPOINTKEYFRAME,
    LINEAR_POINT_KEY_FRAME_VTABLE,
    &POINT_KEY_FRAME_VTABLE,
    create_linear_point_key_frame
);

/// `Microsoft.UI.Xaml.Media.Animation.DiscretePointKeyFrame`.
pub struct DiscretePointKeyFrame;
key_frame_type!(
    DiscretePointKeyFrame,
    TYPE_DISCRETEPOINTKEYFRAME,
    DISCRETE_POINT_KEY_FRAME_VTABLE,
    &POINT_KEY_FRAME_VTABLE,
    create_discrete_point_key_frame
);

/// `Microsoft.UI.Xaml.Media.Animation.SplinePointKeyFrame`.
pub struct SplinePointKeyFrame;
spline_key_frame_type!(
    SplinePointKeyFrame,
    TYPE_SPLINEPOINTKEYFRAME,
    SPLINE_POINT_KEY_FRAME_VTABLE,
    &POINT_KEY_FRAME_VTABLE,
    create_spline_point_key_frame,
    PROP_SPLINEPOINTKEYFRAME_KEYSPLINE
);

/// `Microsoft.UI.Xaml.Media.Animation.EasingPointKeyFrame`.
pub struct EasingPointKeyFrame;
key_frame_type!(
    EasingPointKeyFrame,
    TYPE_EASINGPOINTKEYFRAME,
    EASING_POINT_KEY_FRAME_VTABLE,
    &POINT_KEY_FRAME_VTABLE,
    create_easing_point_key_frame
);

// ---- Object key frames ---------------------------------------------------------------------

/// `Microsoft.UI.Xaml.Media.Animation.ObjectKeyFrame` (abstract base).
pub struct ObjectKeyFrame;

impl ObjectKeyFrame {
    /// The abstract base vtable.
    pub const fn class_vtable() -> &'static ClassVTable {
        &OBJECT_KEY_FRAME_VTABLE
    }
}

/// `Microsoft.UI.Xaml.Media.Animation.DiscreteObjectKeyFrame`.
pub struct DiscreteObjectKeyFrame;
key_frame_type!(
    DiscreteObjectKeyFrame,
    TYPE_DISCRETEOBJECTKEYFRAME,
    DISCRETE_OBJECT_KEY_FRAME_VTABLE,
    &OBJECT_KEY_FRAME_VTABLE,
    create_discrete_object_key_frame
);
