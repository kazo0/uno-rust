//! The typed key-frame collections and the key-frame animation step: percent initialization,
//! ordering, active-segment resolution and the per-key-frame tick (ANIM-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/animation/KeyFrameCollection.cpp
//!   winui@14364e6c src/dxaml/xcp/components/animation/KeyFrameCollection.cpp
//!   winui@14364e6c src/dxaml/xcp/components/animation/DoubleAnimationUsingKeyFrames.cpp
//!   winui@14364e6c src/dxaml/xcp/components/animation/ColorAnimationUsingKeyFrames.cpp
//!   winui@14364e6c src/dxaml/xcp/core/animation/ObjectAnimationUsingKeyFrames.cpp
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/ValueBuffer.cpp (RepackageValue_String)
//!   winui@14364e6c src/dxaml/xcp/core/animation/animation.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/KeyFrameOrdering.cs
//! Implements: Microsoft.UI.Xaml.Media.Animation.DoubleKeyFrameCollection
//! Implements: Microsoft.UI.Xaml.Media.Animation.ColorKeyFrameCollection
//! Implements: Microsoft.UI.Xaml.Media.Animation.PointKeyFrameCollection
//! Implements: Microsoft.UI.Xaml.Media.Animation.ObjectKeyFrameCollection
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml_Media_Animation/Given_KeyFrameOrdering.cs
//!
//! Ordering follows Uno's `KeyFrameOrdering` (a stable insertion sort: equal key times keep
//! their collection order), which is what `Given_KeyFrameOrdering` asserts. WinUI's selection
//! sort can invert equal key times; the stable order is the ported reference.
//!
//! `InitializeKeyFrames` runs at Begin: it turns each frame's `KeyTime` into a percent of the
//! iteration duration and stores the sorted frames on the animation's state. Each tick then
//! resolves the active segment exactly as `CAnimation::UpdateAnimationUsingKeyFrames` does and
//! writes through `set_animated_value` (never a base source).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::animation::AnimValue;
use crate::key_frame;
use crate::storyboard::StoryboardError;
use crate::time_manager;
use crate::timeline::{
    self, ComputeStateParams, DurationType, TICKS_PER_SECOND, TimelineKind, with_state,
};

/// The collection's items (`CDOCollection` storage).
#[derive(Default)]
pub(crate) struct KeyFrameCollectionState {
    pub frames: Vec<Strong<DependencyObject>>,
}

/// Moves the collection's frames into the release worklist when it is freed.
fn drain_collection(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    object.class_data_mut::<KeyFrameCollectionState, _>(|s| out.append(&mut s.frames));
}

fn new_collection(type_index: TypeIndex, vtable: &'static ClassVTable) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, vtable);
    object.set_class_data(KeyFrameCollectionState::default());
    object
}

macro_rules! collection_type {
    ($name:ident, $type_index:ident, $vtable:ident, $create:ident) => {
        pub(crate) static $vtable: ClassVTable = ClassVTable {
            type_index: TypeIndex($type_index),
            create: Some($create),
            drain_class_data: Some(drain_collection),
            ..ClassVTable::EMPTY
        };

        fn $create(type_index: TypeIndex) -> Strong<DependencyObject> {
            new_collection(type_index, &$vtable)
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

/// `Microsoft.UI.Xaml.Media.Animation.DoubleKeyFrameCollection`.
pub struct DoubleKeyFrameCollection;
collection_type!(
    DoubleKeyFrameCollection,
    TYPE_DOUBLEKEYFRAMECOLLECTION,
    DOUBLE_KEY_FRAME_COLLECTION_VTABLE,
    create_double_key_frame_collection
);

/// `Microsoft.UI.Xaml.Media.Animation.ColorKeyFrameCollection`.
pub struct ColorKeyFrameCollection;
collection_type!(
    ColorKeyFrameCollection,
    TYPE_COLORKEYFRAMECOLLECTION,
    COLOR_KEY_FRAME_COLLECTION_VTABLE,
    create_color_key_frame_collection
);

/// `Microsoft.UI.Xaml.Media.Animation.PointKeyFrameCollection`.
pub struct PointKeyFrameCollection;
collection_type!(
    PointKeyFrameCollection,
    TYPE_POINTKEYFRAMECOLLECTION,
    POINT_KEY_FRAME_COLLECTION_VTABLE,
    create_point_key_frame_collection
);

/// `Microsoft.UI.Xaml.Media.Animation.ObjectKeyFrameCollection`.
pub struct ObjectKeyFrameCollection;
collection_type!(
    ObjectKeyFrameCollection,
    TYPE_OBJECTKEYFRAMECOLLECTION,
    OBJECT_KEY_FRAME_COLLECTION_VTABLE,
    create_object_key_frame_collection
);

/// `KeyFrameCollection.Add`: appends a key frame.
pub fn add(
    collection: &Strong<DependencyObject>,
    frame: &Strong<DependencyObject>,
) -> Result<(), StoryboardError> {
    if key_frame::key_time_property(frame).is_none() {
        return Err(StoryboardError::InvalidArgument);
    }
    collection
        .class_data_mut::<KeyFrameCollectionState, _>(|s| s.frames.push(frame.clone()))
        .ok_or(StoryboardError::InvalidArgument)?;
    Ok(())
}

/// `KeyFrameCollection.Remove`.
pub fn remove(
    collection: &Strong<DependencyObject>,
    frame: &Strong<DependencyObject>,
) -> Result<(), StoryboardError> {
    collection
        .class_data_mut::<KeyFrameCollectionState, _>(|s| {
            let index = s.frames.iter().position(|f| f.ptr_eq(frame))?;
            s.frames.remove(index);
            Some(())
        })
        .flatten()
        .ok_or(StoryboardError::InvalidArgument)
}

/// `KeyFrameCollection.Clear`.
pub fn clear(collection: &DependencyObject) {
    collection.class_data_mut::<KeyFrameCollectionState, _>(|s| s.frames.clear());
}

/// `KeyFrameCollection.Count`.
pub fn len(collection: &DependencyObject) -> usize {
    collection
        .class_data::<KeyFrameCollectionState, usize>(|s| s.frames.len())
        .unwrap_or(0)
}

/// `KeyFrameCollection[index]`.
pub fn get(collection: &DependencyObject, index: usize) -> Option<Strong<DependencyObject>> {
    collection.class_data::<KeyFrameCollectionState, Option<Strong<DependencyObject>>>(|s| {
        s.frames.get(index).cloned()
    })?
}

/// The collection's frames, in insertion order.
pub fn frames(collection: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    collection
        .class_data::<KeyFrameCollectionState, Vec<Strong<DependencyObject>>>(|s| s.frames.clone())
        .unwrap_or_default()
}

// ---- KeyFrameOrdering (Uno KeyFrameOrdering.cs) --------------------------------------------

/// `KeyFrameOrdering.ByKeyTime`: the frames sorted by key time; equal key times keep their
/// collection order.
pub fn order_by_key_time(frames: &[Strong<DependencyObject>]) -> Vec<Strong<DependencyObject>> {
    let mut sorted: Vec<Strong<DependencyObject>> = Vec::with_capacity(frames.len());
    for frame in frames {
        let time = key_frame::key_time_ticks(frame).unwrap_or(0);
        let mut index = sorted.len();
        while index > 0
            && key_frame::key_time_ticks(&sorted[index - 1]).unwrap_or(0) > time
        {
            index -= 1;
        }
        sorted.insert(index, frame.clone());
    }
    sorted
}

/// `KeyFrameOrdering.MaxKeyTime`: the largest key time in ticks, or `None` when there is no
/// frame.
pub fn max_key_time(frames: &[Strong<DependencyObject>]) -> Option<i64> {
    let mut max: Option<i64> = None;
    for frame in frames {
        let time = key_frame::key_time_ticks(frame).unwrap_or(0);
        if max.is_none_or(|m| time > m) {
            max = Some(time);
        }
    }
    max
}

/// `KeyFrameOrdering.LastAtMaxKeyTime`: the last frame, in collection order, among those with
/// the largest key time.
pub fn last_at_max_key_time(
    frames: &[Strong<DependencyObject>],
) -> Option<Strong<DependencyObject>> {
    let mut last: Option<Strong<DependencyObject>> = None;
    let mut max = i64::MIN;
    for frame in frames {
        let time = key_frame::key_time_ticks(frame).unwrap_or(0);
        if last.is_none() || time >= max {
            last = Some(frame.clone());
            max = time;
        }
    }
    last
}

/// `KeyFrameOrdering.FirstAtMaxKeyTime`: the first frame, in collection order, among those with
/// the largest key time.
pub fn first_at_max_key_time(
    frames: &[Strong<DependencyObject>],
) -> Option<Strong<DependencyObject>> {
    let mut first: Option<Strong<DependencyObject>> = None;
    let mut max = i64::MIN;
    for frame in frames {
        let time = key_frame::key_time_ticks(frame).unwrap_or(0);
        if first.is_none() || time > max {
            first = Some(frame.clone());
            max = time;
        }
    }
    first
}

// ---- Key-frame animation step --------------------------------------------------------------

/// The `KeyFrames` collection DP of a key-frame animation.
fn key_frames_property(kind: TimelineKind) -> u32 {
    match kind {
        TimelineKind::DoubleAnimationUsingKeyFrames => {
            PROP_DOUBLEANIMATIONUSINGKEYFRAMES_KEYFRAMES
        }
        TimelineKind::ColorAnimationUsingKeyFrames => PROP_COLORANIMATIONUSINGKEYFRAMES_KEYFRAMES,
        TimelineKind::PointAnimationUsingKeyFrames => PROP_POINTANIMATIONUSINGKEYFRAMES_KEYFRAMES,
        TimelineKind::ObjectAnimationUsingKeyFrames => PROP_OBJECTANIMATIONUSINGKEYFRAMES_KEYFRAMES,
        _ => 0,
    }
}

/// The animation's `KeyFrames` collection, if it is a key-frame animation.
pub(crate) fn key_frames_of(animation: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let property = key_frames_property(timeline::kind(animation));
    if property == 0 {
        return None;
    }
    match animation.get_value(PropertyIndex(property)) {
        Value::Object(collection) => Some(collection),
        _ => None,
    }
}

/// `CAnimation::GetNaturalDurationFromKeyFrames`: the largest key time, or one second when the
/// collection is empty.
pub(crate) fn natural_duration(animation: &DependencyObject) -> (DurationType, f32) {
    let frames = key_frames_of(animation)
        .map(|collection| frames(&collection))
        .unwrap_or_default();
    if frames.is_empty() {
        return (DurationType::TimeSpan, 1.0);
    }
    let max = max_key_time(&frames).unwrap_or(0);
    (DurationType::TimeSpan, (max as f64 / TICKS_PER_SECOND) as f32)
}

/// `CKeyFrameCollection::InitializeKeyFrames`: compute each frame's percent of the iteration
/// duration (a non-positive duration is coerced to 1.0) and store the sorted frames.
pub(crate) fn initialize_key_frames(
    animation: &DependencyObject,
    duration: f32,
) -> Result<(), StoryboardError> {
    let collection = key_frames_of(animation).ok_or(StoryboardError::InvalidArgument)?;
    let frames = frames(&collection);
    let duration = if duration <= 0.0 { 1.0 } else { duration };
    for frame in &frames {
        let ticks = key_frame::key_time_ticks(frame).ok_or(StoryboardError::InvalidArgument)?;
        let seconds = ticks as f64 / TICKS_PER_SECOND;
        let percent = seconds as f32 / duration;
        key_frame::set_percent(frame, percent);
    }
    let ordered = order_by_key_time(&frames);
    with_state(animation, |s| s.key_frames = ordered);
    Ok(())
}

/// `CAnimation::UpdateAnimationUsingKeyFrames`: resolves the active segment at the current
/// progress and writes the interpolated value at animation precedence.
pub(crate) fn update_animation_using_key_frames(
    animation: &DependencyObject,
    object: &DependencyObject,
    property: PropertyIndex,
) {
    let kind = timeline::kind(animation);
    let (frames, progress, base_value) = with_state(animation, |s| {
        (
            s.key_frames.clone(),
            s.current_progress,
            s.animation.base_value.clone(),
        )
    });
    if frames.is_empty() {
        return;
    }

    // Set the end points of the interpolation to the base value
    let mut from = base_value;
    let mut segment = 0usize;
    let mut cumulative_percent_span = 0.0f32;
    let mut segment_percent_span = 0.0f32;

    // Set the From Value to either the first keyframe or the base value
    let first = &frames[0];
    if key_frame::percent(first) > 0.0 {
        // If the first time is non-zero, we interpolate from the base value
        segment_percent_span = key_frame::percent(first);
    } else {
        // If the first keyframe is at time=0, we interpolate from the first keyframe
        from = key_frame::read_value(first, kind);
    }
    // Set the To Value to be the first keyframe
    let mut to = key_frame::read_value(first, kind);

    // Per-KeyFrame Segment value computation: check that we are interpolating between the
    // correct keyframe values.
    while segment < frames.len() && key_frame::percent(&frames[segment]) <= progress {
        // Move to the next segment
        segment += 1;
        from = to.clone();
        cumulative_percent_span += segment_percent_span;
        if segment < frames.len() {
            let frame = &frames[segment];
            to = key_frame::read_value(frame, kind);
            segment_percent_span = key_frame::percent(frame) - cumulative_percent_span;
        } else {
            // We need to hold the last value for the time after the last segment
            let frame = &frames[frames.len() - 1];
            to = key_frame::read_value(frame, kind);
            if cumulative_percent_span < 1.0 {
                segment_percent_span = 1.0 - cumulative_percent_span;
            } else {
                // The last segment at the end time has a zero-length interval; override to
                // prevent a divide by zero later.
                segment_percent_span = 1.0;
            }
        }
    }

    // Progress computation: scale the overall progress to this keyframe segment and apply any
    // time-compression due to keysplines on a per keyframe basis.
    let mut segment_progress = (progress - cumulative_percent_span) / segment_percent_span;
    if segment < frames.len() {
        segment_progress = key_frame::effective_progress(&frames[segment], segment_progress);
    } else {
        // We are dealing with the last segment or single segment, hold that last value
        segment_progress =
            key_frame::effective_progress(&frames[frames.len() - 1], segment_progress);
    }

    let value = coerce_object_value(interpolate_segment(kind, &from, &to, segment_progress), property);
    let value = color_to_brush(object, value, property);
    with_state(animation, |s| {
        s.animation.from = from;
        s.animation.to = to;
        s.animation.current_value = AnimValue::from_property_value(kind, &value)
            .unwrap_or_else(|| AnimValue::Object(value.clone()));
    });
    let _ = object.set_animated_value(property, value);
}

/// A `Color` written to a `Brush` property becomes a `SolidColorBrush` in the property system
/// (`ValueBuffer::RepackageValue` -> `RepackageValue_DynamicToObject`, `uno_props::value_buffer`).
/// Fluent keys such as `TextControlForegroundDisabled` are `Color` resources referenced from object
/// key frames that target `Foreground`. The brush already in effect is reused while its colour
/// matches, so a filling key frame does not write a new brush on every tick.
fn color_to_brush(object: &DependencyObject, value: Value, property: PropertyIndex) -> Value {
    let Value::Struct(uno_props::StructValue::Color(color)) = value else {
        return value;
    };
    if let Value::Object(current) = object.get_value(property)
        && uno_props::SolidColorBrush::color(&current) == Some(color)
        && object.is_animated(property)
    {
        return Value::Object(current);
    }
    value
}

/// `DiscreteObjectKeyFrame.Value` is an `object` property, so a runtime-loaded `Value="Visible"`
/// arrives as a string (WinUI's XAML compiler emits the typed enum for the target property).
/// Coerce a string to the target property's brush, enum or scalar (`(Grid.Row)` `Value="0"` in the
/// Fluent AppBarButton `LabelOnRight` state) at write time; any other value is unchanged.
fn coerce_object_value(value: Value, property: PropertyIndex) -> Value {
    use uno_meta::tables::{VALUE_KIND_BOOL, VALUE_KIND_ENUM, VALUE_KIND_F32, VALUE_KIND_F64, VALUE_KIND_I32, VALUE_KIND_I64};
    let Value::Str(text) = &value else {
        return value;
    };
    let Some(info) = uno_meta::metadata_api::property_info(property) else {
        return value;
    };
    let text = text.trim();
    let scalar = match info.value_kind() {
        // ValueBuffer::RepackageValue_String calls the target type's constructor. Pass the
        // parsed color through color_to_brush so a held frame reuses its animated brush.
        VALUE_KIND_OBJECT if matches!(info.value_type(), TYPE_BRUSH | TYPE_SOLIDCOLORBRUSH) => {
            return uno_types::color_from_string(text)
                .map(|color| Value::Struct(uno_props::StructValue::Color(color)))
                .unwrap_or(value);
        }
        VALUE_KIND_I32 => text.parse().ok().map(Value::I32),
        VALUE_KIND_I64 => text.parse().ok().map(Value::I64),
        VALUE_KIND_F64 | VALUE_KIND_F32 => text.parse().ok().map(Value::F64),
        VALUE_KIND_BOOL => text.to_ascii_lowercase().parse().ok().map(Value::Bool),
        VALUE_KIND_ENUM => None,
        _ => return value,
    };
    if let Some(scalar) = scalar {
        return scalar;
    }
    if info.value_kind() != VALUE_KIND_ENUM {
        return value;
    }
    if let Ok(number) = text.parse::<i64>() {
        return Value::Enum(number);
    }
    match uno_meta::metadata_api::type_info(uno_meta::metadata_api::TypeIndex(info.value_type())) {
        Some(uno_meta::metadata_api::TypeRef::Static(info)) => info
            .enum_values
            .iter()
            .find(|member| member.name.eq_ignore_ascii_case(text))
            .map_or(value, |member| Value::Enum(member.value)),
        _ => value,
    }
}

/// `InterpolateCurrentValue` (virtual) over a resolved key-frame segment.
fn interpolate_segment(
    kind: TimelineKind,
    from: &AnimValue,
    to: &AnimValue,
    percent_end: f32,
) -> Value {
    match (kind, from, to) {
        (_, AnimValue::Double(from), AnimValue::Double(to)) => {
            let percent_start = 1.0 - percent_end;
            Value::F64(f64::from(from * percent_start + percent_end * to))
        }
        (_, AnimValue::Color(from), AnimValue::Color(to)) => {
            Value::Struct(uno_props::StructValue::Color(
                crate::color_animation::interpolate_color(*from, *to, percent_end),
            ))
        }
        (_, AnimValue::Point(fx, fy), AnimValue::Point(tx, ty)) => {
            let percent_start = 1.0 - percent_end;
            Value::Struct(uno_props::StructValue::Point(uno_types::Point {
                x: f64::from(fx * percent_start + percent_end * tx),
                y: f64::from(fy * percent_start + percent_end * ty),
            }))
        }
        (_, AnimValue::Object(from), AnimValue::Object(to)) => {
            // CObjectAnimationUsingKeyFrames::InterpolateCurrentValue: discrete keyframes only,
            // so the percent is 0 (clone From) or 1 (clone To).
            if percent_end == 1.0 {
                to.clone()
            } else {
                from.clone()
            }
        }
        _ => Value::Null,
    }
}

/// `CAnimation::RequestNextTickForKeyFrames`: request the next frame only when the next key
/// time is reached, unless the active segment interpolates continuously.
pub(crate) fn request_next_tick_for_key_frames(
    animation: &DependencyObject,
    mine: &ComputeStateParams,
    duration_type: DurationType,
    duration_value: f32,
) {
    let (frames, progress, current_time) = with_state(animation, |s| {
        (s.key_frames.clone(), s.current_progress, s.current_time)
    });
    if frames.is_empty() {
        return;
    }
    // Key frame animations always resolve their duration to a timespan.
    debug_assert_eq!(duration_type, DurationType::TimeSpan);
    let mut segment = 0usize;
    while segment < frames.len() && key_frame::percent(&frames[segment]) <= progress {
        segment += 1;
    }
    if segment < frames.len() && !key_frame::is_discrete(&frames[segment]) {
        // Continuously-interpolated key-frame segment: tick again as soon as possible.
        time_manager::request_additional_frame(0.0);
        return;
    }
    // The next key-time is either the one we're interpolating to or from, depending on the
    // direction time is progressing.
    let current_segment = segment as i32;
    let target_segment = if mine.is_reversed {
        current_segment - 1
    } else {
        current_segment
    };
    let target_time: f64 = if target_segment < 0 {
        // First segment running backwards: target the beginning of the animation.
        0.0
    } else if target_segment as usize >= frames.len() {
        // Final segment running forwards, beyond the final key-time: hold until Duration.
        f64::from(duration_value)
    } else {
        let key_time_progress = key_frame::percent(&frames[target_segment as usize]);
        f64::from(key_time_progress) * f64::from(duration_value)
    };
    let tick_interval_in_seconds = if mine.is_reversed {
        current_time - target_time
    } else {
        target_time - current_time
    };
    time_manager::request_additional_frame(
        (tick_interval_in_seconds * 1000.0 / f64::from(mine.speed_ratio)).ceil(),
    );
}
