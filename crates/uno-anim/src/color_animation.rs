//! `Microsoft.UI.Xaml.Media.Animation.ColorAnimation` and
//! `ColorAnimationUsingKeyFrames`: From/To/By and key-frame animation of a `Color` property
//! (ANIM-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/animation/ColorAnimation.cpp
//!   winui@14364e6c src/dxaml/xcp/components/animation/ColorAnimation.cpp
//!   winui@14364e6c src/dxaml/xcp/components/animation/ColorAnimationUsingKeyFrames.cpp
//! Implements: Microsoft.UI.Xaml.Media.Animation.ColorAnimation
//! Implements: Microsoft.UI.Xaml.Media.Animation.ColorAnimationUsingKeyFrames
//!
//! Colors are ARGB `u32` operands (`CColorAnimation::m_v*`). The blend is the upstream fixed
//! point formula (`uBlend = XcpRound(percent * 256)`, `XcpRound(x) = floor(x + 0.5)`), and a
//! By animation adds the channels with saturation at 255 (`ComputeToUsingFromAndBy`). The
//! independent-animation allow-list is `SolidColorBrush.Color` on a `UIElement`.

use uno_base::Strong;
use uno_meta::metadata_api::{self, PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{ClassVTable, DependencyObject, StructValue, Value};
use uno_types::Color;

use crate::TIMELINE_VTABLE;
use crate::animation::AnimValue;
use crate::easing_functions;
use crate::key_frame_collection::ColorKeyFrameCollection;
use crate::timeline::{self, TimelineKind, TimelineState, with_state};

pub(crate) static COLOR_ANIMATION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_COLORANIMATION),
    base: Some(&TIMELINE_VTABLE),
    create: Some(create_color_animation),
    validate_set: Some(timeline::validate_set),
    default_value: Some(default_value),
    drain_class_data: Some(crate::drain_timeline),
    ..ClassVTable::EMPTY
};

fn create_color_animation(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &COLOR_ANIMATION_VTABLE);
    object.set_class_data(TimelineState::new(TimelineKind::ColorAnimation));
    object
}

/// From/To/By default to null (`Color?` in Uno; `CAnimation::GetValue` with `IsPropertyDefault`).
fn default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    matches!(
        property.0,
        PROP_COLORANIMATION_FROM | PROP_COLORANIMATION_TO | PROP_COLORANIMATION_BY
    )
    .then_some(Value::Null)
}

fn nullable_color(animation: &DependencyObject, property: u32) -> Option<Color> {
    match animation.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::Color(color)) => Some(color),
        _ => None,
    }
}

/// Entry points for `ColorAnimation`; instances are `Strong<DependencyObject>`.
pub struct ColorAnimation;

impl ColorAnimation {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &COLOR_ANIMATION_VTABLE
    }

    /// `new ColorAnimation()`.
    pub fn create() -> Strong<DependencyObject> {
        create_color_animation(TypeIndex(TYPE_COLORANIMATION))
    }

    /// `ColorAnimation.From` (`None` when null).
    pub fn from(animation: &DependencyObject) -> Option<Color> {
        nullable_color(animation, PROP_COLORANIMATION_FROM)
    }

    /// `ColorAnimation.To` (`None` when null).
    pub fn to(animation: &DependencyObject) -> Option<Color> {
        nullable_color(animation, PROP_COLORANIMATION_TO)
    }

    /// `ColorAnimation.By` (`None` when null).
    pub fn by(animation: &DependencyObject) -> Option<Color> {
        nullable_color(animation, PROP_COLORANIMATION_BY)
    }

    /// `ColorAnimation.EnableDependentAnimation`.
    pub fn enable_dependent_animation(animation: &DependencyObject) -> bool {
        matches!(
            animation.get_value(PropertyIndex(PROP_COLORANIMATION_ENABLEDEPENDENTANIMATION)),
            Value::Bool(true)
        )
    }

    /// `ColorAnimation.EasingFunction` (`None` when unset).
    pub fn easing_function(animation: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match animation.get_value(PropertyIndex(PROP_COLORANIMATION_EASINGFUNCTION)) {
            Value::Object(easing) => Some(easing),
            _ => None,
        }
    }
}

// ---- Color math ----------------------------------------------------------------------------

/// `Color` -> ARGB `u32`.
pub(crate) fn color_to_u32(color: Color) -> u32 {
    (u32::from(color.a) << 24)
        | (u32::from(color.r) << 16)
        | (u32::from(color.g) << 8)
        | u32::from(color.b)
}

/// ARGB `u32` -> `Color`.
pub(crate) fn color_from_u32(value: u32) -> Color {
    Color {
        a: (value >> 24) as u8,
        r: (value >> 16) as u8,
        g: (value >> 8) as u8,
        b: value as u8,
    }
}

/// `XcpRound(x)`: `floor(x + 0.5)` (`components/math/inlined.cpp:127`).
fn xcp_round(x: f32) -> u32 {
    (f64::from(x) + 0.5).floor() as u32
}

fn extract_channel(color: u32, shift: u32) -> i32 {
    ((color >> shift) & 0xFF) as i32
}

fn compute_color_multiply(from: i32, to: i32, factor: i32) -> i32 {
    (from + (((to - from) * factor) / 256)).clamp(0, 255)
}

fn compute_channel_color(from: u32, to: u32, shift: u32, factor: i32) -> u32 {
    (compute_color_multiply(
        extract_channel(from, shift),
        extract_channel(to, shift),
        factor,
    ) as u32)
        << shift
}

/// `CColorAnimation::InterpolateCurrentValue`: the upstream fixed-point channel blend, with
/// the out-of-range (easing overshoot) branch swapping From/To for a negative percent.
pub(crate) fn interpolate_color(from: u32, to: u32, percent_end: f32) -> Color {
    let mut percent = percent_end;
    let result = if !(0.0..=1.0).contains(&percent) {
        // Get the to and from values; if the percentage is negative swap them.
        let (from_color, to_color) = if percent >= 0.0 { (from, to) } else { (to, from) };
        if percent < 0.0 {
            // The to and from have already been flipped so change the percentage to match.
            percent = 1.0 - percent;
        }
        let blend = xcp_round(percent * 256.0) as i32;
        compute_channel_color(from_color, to_color, 24, blend)
            | compute_channel_color(from_color, to_color, 16, blend)
            | compute_channel_color(from_color, to_color, 8, blend)
            | compute_channel_color(from_color, to_color, 0, blend)
    } else {
        let blend = xcp_round(percent * 256.0);
        let inv_blend = 256 - blend;
        // Convert to the fast blending format (alpha/green and red/blue pairs).
        let from_aa_gg = (from >> 8) & 0x00ff00ff;
        let from_rr_bb = from & 0x00ff00ff;
        let to_aa_gg = (to >> 8) & 0x00ff00ff;
        let to_rr_bb = to & 0x00ff00ff;
        // Both parts are added before the low bits go. WinUI cuts each part first, so a step can be
        // one level too dark and not opaque (tracking/deviations/14-08-color-steps.md).
        ((from_aa_gg * inv_blend + to_aa_gg * blend) & 0xff00ff00)
            | (((from_rr_bb * inv_blend + to_rr_bb * blend) >> 8) & 0x00ff00ff)
    };
    color_from_u32(result)
}

/// `CColorAnimation::ComputeToUsingFromAndBy`: clamped component-wise add.
fn compute_to_using_from_and_by(from: u32, by: u32) -> u32 {
    let a = (extract_channel(from, 24) + extract_channel(by, 24)).min(0xff) as u32;
    let r = (extract_channel(from, 16) + extract_channel(by, 16)).min(0xff) as u32;
    let g = (extract_channel(from, 8) + extract_channel(by, 8)).min(0xff) as u32;
    let b = (extract_channel(from, 0) + extract_channel(by, 0)).min(0xff) as u32;
    (a << 24) | (r << 16) | (g << 8) | b
}

/// The From/To setup of `ReadBaseValuesFromTargetOrHandoff` for a Color animation.
pub(crate) fn initialize_from_to(animation: &Strong<DependencyObject>) {
    let from = ColorAnimation::from(animation).map(color_to_u32);
    let to = ColorAnimation::to(animation).map(color_to_u32);
    let by = ColorAnimation::by(animation).map(color_to_u32);
    with_state(animation, |s| {
        let a = &mut s.animation;
        let base_value = match a.base_value {
            AnimValue::Color(v) => v,
            _ => 0,
        };
        let non_animated_base_value = match a.non_animated_base_value {
            AnimValue::Color(v) => v,
            _ => 0,
        };
        let from_value = match from {
            None => base_value,
            Some(from) => {
                a.has_handoff = false;
                from
            }
        };
        a.from = AnimValue::Color(from_value);
        match (to, by) {
            (Some(to), _) => {
                a.to = AnimValue::Color(to);
                a.is_to_animation = true;
            }
            (None, None) => {
                a.to = AnimValue::Color(non_animated_base_value);
                a.is_to_animation = true;
            }
            (None, Some(by)) => {
                a.to = AnimValue::Color(compute_to_using_from_and_by(from_value, by));
                a.is_to_animation = false;
            }
        }
    });
}

/// `CColorAnimation::InterpolateCurrentValue` at the eased current progress.
pub(crate) fn interpolate_current_value(animation: &DependencyObject) -> Value {
    let easing = ColorAnimation::easing_function(animation);
    with_state(animation, |s| {
        let percent_end = easing_functions::ease_value(easing.as_deref(), s.current_progress);
        let (from, to) = match (&s.animation.from, &s.animation.to) {
            (AnimValue::Color(from), AnimValue::Color(to)) => (*from, *to),
            _ => (0, 0),
        };
        let current = color_to_u32(interpolate_color(from, to, percent_end));
        s.animation.current_value = AnimValue::Color(current);
        Value::Struct(StructValue::Color(color_from_u32(current)))
    })
}

fn is_a(object: &DependencyObject, ty: u32) -> bool {
    metadata_api::is_assignable_from(TypeIndex(ty), object.type_index())
}

/// `CColorAnimation::FindIndependentAnimationTargetsRecursive`: a `SolidColorBrush.Color`
/// animation is independent when the brush is used by a `UIElement`; a brush walks up to its
/// elements; a resource dictionary does not disqualify.
// ponytail: the inherited-Foreground child walk (`FindInheritedIndependentAnimationTargets`)
// is omitted — uno-anim has no element-children access; add it when a ported test needs it.
pub(crate) fn find_independent_animation_targets_recursive(
    animation: &DependencyObject,
    object: &Strong<DependencyObject>,
    sender: Option<&Strong<DependencyObject>>,
    property: PropertyIndex,
    targets: &mut usize,
) -> bool {
    if is_a(object, TYPE_UIELEMENT) {
        let independent = property.0 == PROP_SOLIDCOLORBRUSH_COLOR
            && sender.is_some_and(|sender| is_a(sender, TYPE_SOLIDCOLORBRUSH));
        if independent {
            *targets += 1;
        }
        independent
    } else if is_a(object, TYPE_SOLIDCOLORBRUSH) {
        crate::animation::check_element_using_animated_target(animation, object, property, targets)
    } else {
        // A shareable resource defined in a dictionary does not disable the animation.
        is_a(object, TYPE_RESOURCEDICTIONARY)
    }
}

// ---- ColorAnimationUsingKeyFrames ----------------------------------------------------------

pub(crate) static COLOR_ANIMATION_USING_KEY_FRAMES_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_COLORANIMATIONUSINGKEYFRAMES),
    base: Some(&COLOR_ANIMATION_VTABLE),
    create: Some(create_color_animation_using_key_frames),
    validate_set: Some(timeline::validate_set),
    default_value: Some(default_value),
    drain_class_data: Some(crate::drain_timeline),
    ..ClassVTable::EMPTY
};

fn create_color_animation_using_key_frames(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object =
        DependencyObject::with_type(type_index, &COLOR_ANIMATION_USING_KEY_FRAMES_VTABLE);
    object.set_class_data(TimelineState::new(TimelineKind::ColorAnimationUsingKeyFrames));
    let collection = ColorKeyFrameCollection::create();
    let _ = object.set_value_internal(
        PropertyIndex(PROP_COLORANIMATIONUSINGKEYFRAMES_KEYFRAMES),
        Value::Object(collection),
    );
    object
}


/// Entry points for `ColorAnimationUsingKeyFrames`.
pub struct ColorAnimationUsingKeyFrames;

impl ColorAnimationUsingKeyFrames {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &COLOR_ANIMATION_USING_KEY_FRAMES_VTABLE
    }

    /// `new ColorAnimationUsingKeyFrames()`.
    pub fn create() -> Strong<DependencyObject> {
        create_color_animation_using_key_frames(TypeIndex(TYPE_COLORANIMATIONUSINGKEYFRAMES))
    }

    /// `ColorAnimationUsingKeyFrames.KeyFrames` (the read-only collection).
    pub fn key_frames(animation: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match animation.get_value(PropertyIndex(PROP_COLORANIMATIONUSINGKEYFRAMES_KEYFRAMES)) {
            Value::Object(collection) => Some(collection),
            _ => None,
        }
    }

    /// `ColorAnimationUsingKeyFrames.EnableDependentAnimation`.
    pub fn enable_dependent_animation(animation: &DependencyObject) -> bool {
        matches!(
            animation.get_value(PropertyIndex(
                PROP_COLORANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION
            )),
            Value::Bool(true)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An animation between two equal colors shows that color in each of its steps, and a channel
    /// never leaves the range of its two ends.
    #[test]
    fn a_step_between_two_colors_stays_between_them() {
        for step in 0..=256 {
            let percent = step as f32 / 256.0;
            let same = color_to_u32(interpolate_color(0xffff_99a4, 0xffff_99a4, percent));
            assert_eq!(same, 0xffff_99a4, "step {step}: {same:08x}");
            let gray = color_to_u32(interpolate_color(0xff00_80ff, 0xffff_80fe, percent));
            assert_eq!(gray >> 24, 0xff, "step {step}: {gray:08x}");
            assert_eq!((gray >> 8) & 0xff, 0x80, "step {step}: {gray:08x}");
            assert!((gray & 0xff) >= 0xfe, "step {step}: {gray:08x}");
        }
        assert_eq!(color_to_u32(interpolate_color(0xff00_0000, 0xffff_ffff, 0.5)), 0xff7f_7f7f);
    }
}
