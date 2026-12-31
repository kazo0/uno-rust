//! Animation (ANIM-01..04): timelines, storyboards, key frames, easing and the pump-driven time
//! manager.
//!
//! Plan 04-03 lands the timing engine (`Timeline`, `Storyboard`, the time manager and the
//! animation core) with a minimal `DoubleAnimation`; plan 04-06 adds the remaining animation
//! types, key frames and easing. The engine reads no clock and spawns no thread: the host pump
//! passes `now_ns` to [`time_manager::tick`] through `composition_target::frame`.

#![forbid(unsafe_code)]

pub mod animation;
pub mod color_animation;
pub mod double_animation;
pub mod dynamic_timeline;
pub mod easing_functions;
pub mod key_frame;
pub mod key_frame_collection;
pub mod key_spline;
pub mod object_animation_using_key_frames;
pub mod parallel_timeline;
pub mod point_animation;
pub mod storyboard;
pub mod time_manager;
pub mod timeline;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_TIMELINE;
use uno_props::{ClassVTable, DependencyObject};

pub use color_animation::{ColorAnimation, ColorAnimationUsingKeyFrames};
pub use double_animation::{DoubleAnimation, DoubleAnimationUsingKeyFrames};
pub use dynamic_timeline::DynamicTimeline;
pub use easing_functions::{
    BackEase, BounceEase, CircleEase, CubicEase, EasingFunctionBase, EasingMode, ElasticEase,
    ExponentialEase, PowerEase, QuadraticEase, QuarticEase, QuinticEase, SineEase,
};
pub use key_frame::{
    DiscreteColorKeyFrame, DiscreteDoubleKeyFrame, DiscreteObjectKeyFrame, DiscretePointKeyFrame,
    EasingColorKeyFrame, EasingDoubleKeyFrame, EasingPointKeyFrame, LinearColorKeyFrame,
    LinearDoubleKeyFrame, LinearPointKeyFrame, ObjectKeyFrame, SplineColorKeyFrame,
    SplineDoubleKeyFrame, SplinePointKeyFrame,
};
pub use key_frame_collection::{
    ColorKeyFrameCollection, DoubleKeyFrameCollection, ObjectKeyFrameCollection,
    PointKeyFrameCollection,
};
pub use key_spline::KeySpline;
pub use object_animation_using_key_frames::ObjectAnimationUsingKeyFrames;
pub use point_animation::{PointAnimation, PointAnimationUsingKeyFrames};
pub use storyboard::{Storyboard, StoryboardError};
pub use animation::{has_animation_on_property, lookup_target, release_animation_on_property, resolve_property_path, resolve_target_object};
pub use timeline::{ClockState, register_completed_callback, unregister_completed_callback};

/// The abstract `Timeline` base every timeline class chains to.
pub(crate) static TIMELINE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TIMELINE),
    validate_set: Some(timeline::validate_set),
    ..ClassVTable::EMPTY
};

/// The `Timeline` class vtable, for timeline classes owned by other crates (the theme
/// animations in `uno-element` chain to it).
pub const fn timeline_vtable() -> &'static ClassVTable {
    &TIMELINE_VTABLE
}

/// `CTimeline::SetValue` validation for classes outside this crate: `SpeedRatio <= 0` is
/// `E_INVALIDARG` (`Timeline.SpeedRatio`).
pub fn timeline_validate_set(
    timeline: &DependencyObject,
    property: uno_meta::metadata_api::PropertyIndex,
    value: &uno_props::Value,
) -> Result<(), uno_props::PropertyError> {
    timeline::validate_set(timeline, property, value)
}

/// Moves a group's children and a key-frame animation's sorted frames into the release worklist
/// when it is freed (the `drain_class_data` of every timeline class).
pub fn drain_timeline(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    object.class_data_mut::<timeline::TimelineState, _>(|s| {
        out.append(&mut s.children);
        out.append(&mut s.key_frames);
    });
}

/// Every class vtable owned by this crate, sorted by `TypeIndex` for binary search (no per-type
/// registration at startup, PROJECT.md binary-size rule). `uno-element` activation falls through
/// to this slice after its own `VTABLES`.
pub fn vtables() -> &'static [&'static ClassVTable] {
    static VTABLES: [&ClassVTable; 37] = [
        &easing_functions::BACK_EASE_VTABLE,
        &easing_functions::BOUNCE_EASE_VTABLE,
        &easing_functions::CIRCLE_EASE_VTABLE,
        &color_animation::COLOR_ANIMATION_VTABLE,
        &color_animation::COLOR_ANIMATION_USING_KEY_FRAMES_VTABLE,
        &key_frame_collection::COLOR_KEY_FRAME_COLLECTION_VTABLE,
        &easing_functions::CUBIC_EASE_VTABLE,
        &key_frame::DISCRETE_COLOR_KEY_FRAME_VTABLE,
        &key_frame::DISCRETE_DOUBLE_KEY_FRAME_VTABLE,
        &key_frame::DISCRETE_OBJECT_KEY_FRAME_VTABLE,
        &key_frame::DISCRETE_POINT_KEY_FRAME_VTABLE,
        &double_animation::DOUBLE_ANIMATION_VTABLE,
        &double_animation::DOUBLE_ANIMATION_USING_KEY_FRAMES_VTABLE,
        &key_frame_collection::DOUBLE_KEY_FRAME_COLLECTION_VTABLE,
        &key_frame::EASING_COLOR_KEY_FRAME_VTABLE,
        &key_frame::EASING_DOUBLE_KEY_FRAME_VTABLE,
        &key_frame::EASING_POINT_KEY_FRAME_VTABLE,
        &easing_functions::ELASTIC_EASE_VTABLE,
        &easing_functions::EXPONENTIAL_EASE_VTABLE,
        &key_spline::KEY_SPLINE_VTABLE,
        &key_frame::LINEAR_COLOR_KEY_FRAME_VTABLE,
        &key_frame::LINEAR_DOUBLE_KEY_FRAME_VTABLE,
        &key_frame::LINEAR_POINT_KEY_FRAME_VTABLE,
        &object_animation_using_key_frames::OBJECT_ANIMATION_USING_KEY_FRAMES_VTABLE,
        &key_frame_collection::OBJECT_KEY_FRAME_COLLECTION_VTABLE,
        &point_animation::POINT_ANIMATION_VTABLE,
        &point_animation::POINT_ANIMATION_USING_KEY_FRAMES_VTABLE,
        &key_frame_collection::POINT_KEY_FRAME_COLLECTION_VTABLE,
        &easing_functions::POWER_EASE_VTABLE,
        &easing_functions::QUADRATIC_EASE_VTABLE,
        &easing_functions::QUARTIC_EASE_VTABLE,
        &easing_functions::QUINTIC_EASE_VTABLE,
        &easing_functions::SINE_EASE_VTABLE,
        &key_frame::SPLINE_COLOR_KEY_FRAME_VTABLE,
        &key_frame::SPLINE_DOUBLE_KEY_FRAME_VTABLE,
        &key_frame::SPLINE_POINT_KEY_FRAME_VTABLE,
        &storyboard::STORYBOARD_VTABLE,
    ];
    &VTABLES
}
