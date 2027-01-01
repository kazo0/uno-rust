//! The common animation core: target resolution, handoff, per-tick value writes at animation
//! precedence, and finalization (ANIM-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/animation/animation.cpp
//!   winui@14364e6c src/dxaml/xcp/components/animation/Animation.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/animation.h
//!
//! An animation writes only through `DependencyObject::set_animated_value` /
//! `clear_animated_value`, never a base source: the animated value sits over every base level
//! and the base value returns when the animation clears it. One animation controls an
//! (object, property) pair at a time; a newer one takes control and its base value from the
//! older one (handoff, `ReadBaseValuesFromTargetOrHandoff`).

use uno_base::{Strong, Weak};
use uno_meta::dynamic_metadata::DYNAMIC_BASE;
use uno_meta::metadata_api::{self, PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_COLORANIMATION_ENABLEDEPENDENTANIMATION, PROP_COLORANIMATION_FROM, PROP_COLORANIMATION_TO,
    PROP_COLORANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION,
    PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION, PROP_DOUBLEANIMATION_FROM, PROP_DOUBLEANIMATION_TO,
    PROP_DOUBLEANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION,
    PROP_OBJECTANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION,
    PROP_POINTANIMATION_ENABLEDEPENDENTANIMATION, PROP_POINTANIMATION_FROM, PROP_POINTANIMATION_TO,
    PROP_POINTANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION, PROP_STORYBOARD_TARGETNAME,
    PROP_STORYBOARD_TARGETPROPERTY, TYPE_COLOR, TYPE_DOUBLEANIMATION,
    TYPE_OBJECTANIMATIONUSINGKEYFRAMES, TYPE_POINT, TYPE_SOLIDCOLORBRUSH, TYPE_UIELEMENT,
    VALUE_KIND_F64, VALUE_KIND_STRUCT,
};
use uno_props::diagnostics::{self, DiagnosticKind};
use uno_props::{DependencyObject, LocalValue, StructValue, Value, namescope};
use uno_types::Duration;

use crate::color_animation;
use crate::double_animation;
use crate::key_frame_collection;
use crate::point_animation;
use crate::storyboard::StoryboardError;
use crate::time_manager;
use crate::timeline::{
    self, ClockState, ComputeStateParams, DurationType, TimelineKind, completed_event_fired,
    with_state,
};

/// `NULL_DURATION_DEFAULT`: an animation without a TimeSpan duration runs one second.
const NULL_DURATION_DEFAULT: f32 = 1.0;

/// One animation operand (`CAnimation`'s internal `m_vFrom`/`m_vTo`/... per derived kind):
/// a `double` (`f32` like `CDoubleAnimation`), an ARGB color (`CColorAnimation::m_v*`), a point
/// (`CPointAnimation::m_pt*`) or an arbitrary `Value` (`CObjectAnimationUsingKeyFrames`).
#[derive(Clone, Debug)]
pub(crate) enum AnimValue {
    Double(f32),
    Color(u32),
    Point(f32, f32),
    Object(Value),
}

impl Default for AnimValue {
    fn default() -> Self {
        AnimValue::Double(0.0)
    }
}

impl AnimValue {
    /// Converts a property value into the animation operand for `kind` (the derived
    /// `GetAnimationBaseValue` / `ValueAssign`).
    pub(crate) fn from_property_value(kind: TimelineKind, value: &Value) -> Option<AnimValue> {
        match kind {
            TimelineKind::DoubleAnimation | TimelineKind::DoubleAnimationUsingKeyFrames => {
                match value {
                    Value::F64(v) => Some(AnimValue::Double(*v as f32)),
                    _ => None,
                }
            }
            TimelineKind::ColorAnimation | TimelineKind::ColorAnimationUsingKeyFrames => match value
            {
                Value::Struct(StructValue::Color(c)) => {
                    Some(AnimValue::Color(color_animation::color_to_u32(*c)))
                }
                _ => None,
            },
            TimelineKind::PointAnimation | TimelineKind::PointAnimationUsingKeyFrames => match value
            {
                Value::Struct(StructValue::Point(p)) => {
                    Some(AnimValue::Point(p.x as f32, p.y as f32))
                }
                _ => None,
            },
            TimelineKind::ObjectAnimationUsingKeyFrames => Some(AnimValue::Object(value.clone())),
            TimelineKind::Storyboard | TimelineKind::Dynamic => None,
        }
    }
}

/// `CAnimation::GetNaturalDuration`: an explicit TimeSpan, else the largest key time for a
/// key-frame animation (`GetNaturalDurationFromKeyFrames`), else Forever, else one second.
pub(crate) fn natural_duration(animation: &DependencyObject) -> (DurationType, f32) {
    match timeline::duration(animation) {
        d @ Duration::TimeSpan(_) => (DurationType::TimeSpan, timeline::duration_seconds(d) as f32),
        _ if timeline::kind(animation).uses_key_frames() => {
            key_frame_collection::natural_duration(animation)
        }
        Duration::Forever => (DurationType::Forever, 0.0),
        Duration::Automatic => (DurationType::TimeSpan, NULL_DURATION_DEFAULT),
    }
}

/// The live target object and property, if resolved and alive.
pub(crate) fn target(
    animation: &DependencyObject,
) -> Option<(Strong<DependencyObject>, PropertyIndex)> {
    with_state(animation, |s| {
        let object = s.target.as_ref()?.upgrade()?;
        Some((object, s.target_property?))
    })
}

/// The element whose private brush copy the animation targets, while it is alive, and the property
/// that holds the copy.
pub(crate) fn brush_owner(
    animation: &DependencyObject,
) -> Option<(Strong<DependencyObject>, PropertyIndex)> {
    with_state(animation, |s| {
        let (owner, property) = s.animation.brush_owner.as_ref()?;
        Some((owner.upgrade()?, *property))
    })
}

/// The animation's target object and property for a lookup outside a Begin (the VSM transition
/// generator's `TimelineLookupList`): the resolved target of a running animation, else the
/// manual target or `TargetName`/`TargetProperty` resolved now. `None` when it does not resolve.
pub fn lookup_target(
    animation: &Strong<DependencyObject>,
) -> Option<(Strong<DependencyObject>, PropertyIndex)> {
    if let Some(found) = target(animation) {
        return Some(found);
    }
    resolve_local_target(animation).ok()?;
    target(animation)
}

/// `CTimeManager::ClearAnimationOnProperty` + `CAnimation::ReleaseControlOfTarget`: the
/// animation registered on `(object, property)` keeps ticking but stops writing, and the
/// registration is dropped (a VSM setter takes the property, VisualStateSetterHelper.cpp:134-143).
pub fn release_animation_on_property(object: &DependencyObject, property: PropertyIndex) {
    if let Some(animation) = time_manager::animation_on_property(object, property) {
        time_manager::clear_animation_on_property(object, property);
        with_state(&animation, |s| s.animation.has_control_of_target = false);
    }
}

/// Whether a live animation is registered on `(object, property)`
/// (`CTimeManager::GetAnimationOnProperty`).
pub fn has_animation_on_property(object: &DependencyObject, property: PropertyIndex) -> bool {
    time_manager::animation_on_property(object, property).is_some()
}

fn string_property(object: &DependencyObject, property: u32) -> Option<String> {
    match object.get_value(PropertyIndex(property)) {
        Value::Str(text) if !text.is_empty() => Some(text.to_string()),
        _ => None,
    }
}

/// The first half of `CTimeline::ResolveLocalTarget`: the manual target of `timeline` or of the
/// nearest group, else the target name of the same, found in the namescope from `timeline`.
/// `own_name` comes before the attached `Storyboard.TargetName`: a theme animation has a property
/// `TargetName` of its own. `None` when nothing names a target.
pub fn resolve_target_object(
    timeline: &Strong<DependencyObject>,
    own_name: Option<String>,
) -> Result<Option<Strong<DependencyObject>>, StoryboardError> {
    let mut name = own_name;
    let mut current = Some(timeline.clone());
    while let Some(member) = current {
        if let Some(target) = with_state(&member, |s| s.manual_target.as_ref().and_then(Weak::upgrade)) {
            return Ok(Some(target));
        }
        if name.is_none() {
            name = string_property(&member, PROP_STORYBOARD_TARGETNAME);
        }
        current = timeline::timing_parent(&member);
    }
    let Some(name) = name else {
        return Ok(None);
    };
    if let Some(found) = namescope::find_name(timeline, &name) {
        return Ok(Some(found));
    }
    diagnostics::record(
        DiagnosticKind::StoryboardTargetUnresolved,
        timeline,
        None,
        &name,
        "Storyboard.TargetName did not resolve in the namescope",
    );
    Err(StoryboardError::InvalidTarget(name))
}

/// `CTimeline::ResolveLocalTarget`: the target object, then the property from the manual property
/// or the `TargetProperty` path.
fn resolve_local_target(animation: &Strong<DependencyObject>) -> Result<(), StoryboardError> {
    with_state(animation, |s| {
        s.target = None;
        s.target_property = None;
        s.animation.brush_owner = None;
    });
    let Some(mut target) = resolve_target_object(animation, None)? else {
        return Ok(());
    };
    let mut property = with_state(animation, |s| s.manual_target_property);
    let mut path = string_property(animation, PROP_STORYBOARD_TARGETPROPERTY);
    let mut parent = timeline::timing_parent(animation);
    while let Some(group) = parent {
        if path.is_none() {
            path = string_property(&group, PROP_STORYBOARD_TARGETPROPERTY);
        }
        parent = timeline::timing_parent(&group);
    }
    if property.is_none() {
        let Some(path) = path else {
            return Ok(());
        };
        match resolve_property_path(&target, &path) {
            Some((object, resolved)) => {
                target = object;
                property = Some(resolved);
            }
            None => {
                diagnostics::record(
                    DiagnosticKind::StoryboardTargetUnresolved,
                    animation,
                    None,
                    &path,
                    "Storyboard.TargetProperty did not resolve on the target",
                );
                return Err(StoryboardError::InvalidProperty(path));
            }
        }
    }
    let brush_owner = target
        .class_data(|copy: &BrushClone| copy.0)
        .and_then(|property| Some((target.parent()?.downgrade(), property)));
    with_state(animation, |s| {
        s.target = Some(target.downgrade());
        s.target_property = property;
        s.animation.brush_owner = brush_owner;
    });
    Ok(())
}

/// Namespaces tried for the owner of a `(Type.Property)` step that is not on the target's own
/// type chain (attached properties such as `(Canvas.Left)`).
const OWNER_NAMESPACES: [&str; 6] = [
    "Microsoft.UI.Xaml.",
    "Microsoft.UI.Xaml.Controls.",
    "Microsoft.UI.Xaml.Controls.Primitives.",
    "Microsoft.UI.Xaml.Media.",
    "Microsoft.UI.Xaml.Media.Animation.",
    "Microsoft.UI.Xaml.Shapes.",
];

/// The short name of a type (`Microsoft.UI.Xaml.UIElement` -> `UIElement`).
fn short_name(ty: TypeIndex) -> Option<String> {
    let info = metadata_api::type_info(ty)?;
    let name = info.name();
    Some(name.rsplit('.').next().unwrap_or(name).to_string())
}

/// Resolves one path step on `object`: `Name` on its type chain, or `(Owner.Name)` where the
/// owner is on the chain or a known framework type.
fn resolve_step(object: &DependencyObject, step: &str) -> Option<PropertyIndex> {
    let Some(inner) = step.strip_prefix('(').and_then(|s| s.strip_suffix(')')) else {
        return metadata_api::property_by_name(object.type_index(), step);
    };
    let (owner, name) = inner.rsplit_once('.')?;
    // Match the local type name for both CLR namespaces and XAML prefixes
    // such as (controls:AnimatedIcon.State) in Fluent setters.
    let owner = owner.rsplit(['.', ':']).next().unwrap_or(owner);
    let mut chain =
        std::iter::once(object.type_index()).chain(metadata_api::bases(object.type_index()));
    if let Some(ty) = chain.find(|t| short_name(*t).as_deref() == Some(owner)) {
        return metadata_api::property_by_name(ty, name);
    }
    OWNER_NAMESPACES
        .iter()
        .find_map(|ns| metadata_api::type_by_name(&format!("{ns}{owner}")))
        .and_then(|ty| metadata_api::property_by_name(ty, name))
}

/// Marks the private copy of a brush and names the property of its parent that holds it.
struct BrushClone(PropertyIndex);

/// `CCoreServices::ParsePropertyPath` (winui@14364e6c xcpcore.cpp:2299-2354)
/// substitutes a private copy on the first step. Resolving the path again must
/// find that same copy so subsequent animations can take over the property.
fn isolate_solid_brush(
    owner: &Strong<DependencyObject>,
    property: PropertyIndex,
    brush: Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    use uno_meta::tables::{
        PROP_BRUSH_OPACITY, PROP_BRUSH_RELATIVETRANSFORM, PROP_BRUSH_TRANSFORM,
        PROP_SOLIDCOLORBRUSH_COLOR,
    };
    use uno_props::{BaseSource, SolidColorBrush};

    if brush.type_index().0 != TYPE_SOLIDCOLORBRUSH
        || brush.class_data::<BrushClone, _>(|_| ()).is_some()
    {
        return Some(brush);
    }
    let copy = SolidColorBrush::create();
    copy.set_class_data(BrushClone(property));
    // The private brush has one consumer. ColorAnimation walks this weak link
    // to determine whether the animation can run independently.
    copy.set_parent(Some(owner));
    for index in [
        PROP_SOLIDCOLORBRUSH_COLOR,
        PROP_BRUSH_OPACITY,
        PROP_BRUSH_TRANSFORM,
        PROP_BRUSH_RELATIVETRANSFORM,
    ] {
        let key = PropertyIndex(index);
        let value = brush.get_value(key);
        if !matches!(value, Value::Null) {
            copy.set_value(key, value).ok()?;
        }
    }
    // Substitute at the supplying level, retaining template and theme expressions.
    let value = Value::Object(copy.clone());
    match owner.base_value_source(property) {
        level @ (BaseSource::Style | BaseSource::BuiltInStyle) => {
            owner.set_value_with_source(property, value, level)
        }
        _ if matches!(owner.read_local_value(property), LocalValue::TemplateBound) => {
            owner.set_template_bound(property, value)
        }
        _ => owner.set_value_internal(property, value),
    }
    .ok()?;
    Some(copy)
}

/// `CCoreServices::ParsePropertyPath` for the step forms storyboards use: `Name`,
/// `(Owner.Name)` and dotted chains of them through object-valued properties
/// (`(UIElement.RenderTransform).(CompositeTransform.TranslateX)`).
// ponytail: no indexer steps (`Children[0]`); add them when a ported test needs one.
pub fn resolve_property_path(
    target: &Strong<DependencyObject>,
    path: &str,
) -> Option<(Strong<DependencyObject>, PropertyIndex)> {
    let mut steps = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (i, c) in path.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            '.' if depth == 0 => {
                steps.push(path[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    steps.push(path[start..].trim());
    let mut object = target.clone();
    let last = steps.len() - 1;
    for (i, step) in steps.iter().enumerate() {
        let property = resolve_step(&object, step)?;
        if i == last {
            return Some((object, property));
        }
        match object.get_value(property) {
            Value::Object(next) if i == 0 => object = isolate_solid_brush(&object, property, next)?,
            Value::Object(next) => object = next,
            _ => return None,
        }
    }
    None
}

/// `CAnimation::ResolveLocalTarget`: target resolution plus the target/animation type check
/// (custom properties are validated at set time instead).
fn resolve_local_target_checked(
    animation: &Strong<DependencyObject>,
) -> Result<(), StoryboardError> {
    let result = resolve_local_target(animation).and_then(|()| {
        let Some((_, property)) = target(animation) else {
            return Err(StoryboardError::NoTarget);
        };
        if property.0 < DYNAMIC_BASE {
            let info = metadata_api::property_info(property);
            let kind = info.as_ref().map(|p| p.value_kind());
            let value_type = info.as_ref().map(|p| p.value_type());
            let compatible = match timeline::kind(animation) {
                TimelineKind::DoubleAnimation | TimelineKind::DoubleAnimationUsingKeyFrames => {
                    kind == Some(VALUE_KIND_F64)
                }
                TimelineKind::ColorAnimation | TimelineKind::ColorAnimationUsingKeyFrames => {
                    kind == Some(VALUE_KIND_STRUCT) && value_type == Some(TYPE_COLOR)
                }
                TimelineKind::PointAnimation | TimelineKind::PointAnimationUsingKeyFrames => {
                    kind == Some(VALUE_KIND_STRUCT) && value_type == Some(TYPE_POINT)
                }
                TimelineKind::ObjectAnimationUsingKeyFrames => true,
                TimelineKind::Storyboard | TimelineKind::Dynamic => false,
            };
            if !compatible {
                return Err(StoryboardError::IncompatibleType);
            }
        }
        Ok(())
    });
    if result.is_err() {
        with_state(animation, |s| {
            s.target = None;
            s.target_property = None;
        });
    }
    result
}

/// `CAnimation::OnBegin`: re-resolves the target, refuses composition within one timing tree,
/// reads base values (from the target or a handoff), registers as the property's animation
/// and takes control of the target.
pub(crate) fn on_begin(animation: &Strong<DependencyObject>) -> Result<(), StoryboardError> {
    let mut previously_animated = None;
    if let Some((object, property)) = target(animation)
        && time_manager::animation_on_property(&object, property)
            .is_some_and(|a| a.ptr_eq(animation))
    {
        time_manager::clear_animation_on_property(&object, property);
        previously_animated = Some((object, property));
    }
    resolve_local_target_checked(animation)?;
    let (object, property) = target(animation).ok_or(StoryboardError::NoTarget)?;
    let other = time_manager::animation_on_property(&object, property);
    if let Some(other) = &other
        && timeline::root_timing_parent(other).ptr_eq(&timeline::root_timing_parent(animation))
    {
        time_manager::clear_animation_on_property(&object, property);
        with_state(animation, |s| {
            s.target = None;
            s.target_property = None;
        });
        return Err(StoryboardError::AnimationComposition);
    }
    read_base_values_from_target_or_handoff(
        animation,
        &object,
        property,
        other.as_ref(),
        previously_animated.as_ref(),
    );
    let (_, duration) = natural_duration(animation);
    if timeline::kind(animation).uses_key_frames() {
        key_frame_collection::initialize_key_frames(animation, duration)?;
    }
    let mut is_zero =
        duration == 0.0 || timeline::repeat_is_zero_length(timeline::repeat_behavior(animation));
    let mut parent = timeline::timing_parent(animation);
    while let Some(group) = parent {
        if timeline::duration_is_zero_length(timeline::duration(&group))
            || timeline::repeat_is_zero_length(timeline::repeat_behavior(&group))
        {
            is_zero = true;
            break;
        }
        parent = timeline::timing_parent(&group);
    }
    with_state(animation, |s| s.animation.is_zero_duration = is_zero);
    time_manager::set_animation_on_property(&object, property, animation);
    // TakeControlOfTarget: the preceding animation keeps ticking but stops writing.
    if let Some(other) = &other {
        with_state(other, |s| s.animation.has_control_of_target = false);
    }
    with_state(animation, |s| {
        s.animation.has_control_of_target = true;
        s.completed_fired = false;
    });
    Ok(())
}

/// `CAnimation::ReadBaseValuesFromTargetOrHandoff`.
fn read_base_values_from_target_or_handoff(
    animation: &Strong<DependencyObject>,
    object: &Strong<DependencyObject>,
    property: PropertyIndex,
    preceding: Option<&Strong<DependencyObject>>,
    previously_animated: Option<&(Strong<DependencyObject>, PropertyIndex)>,
) {
    // GetAnimationBaseValue: the current (possibly animated) value.
    let kind = timeline::kind(animation);
    let base = AnimValue::from_property_value(kind, &object.get_value(property));
    with_state(animation, |s| {
        if let Some(base) = base {
            s.animation.base_value = base;
        }
    });
    if let Some(preceding) = preceding {
        let (non_animated, preceding_filling, preceding_zero) = with_state(preceding, |s| {
            (
                s.animation.non_animated_base_value.clone(),
                s.clock_state == ClockState::Filling,
                s.animation.is_zero_duration,
            )
        });
        with_state(animation, |s| {
            s.animation.non_animated_base_value = non_animated;
            s.animation.has_handoff = !preceding_filling && !preceding_zero;
        });
    } else if previously_animated.is_none_or(|(o, p)| !o.ptr_eq(object) || *p != property) {
        // A setter (VSM) can animate the property without an animation: use its base value.
        let non_animated = if object.is_animated(property) {
            AnimValue::from_property_value(kind, &object.get_animation_base_value(property))
        } else {
            None
        };
        with_state(animation, |s| {
            s.animation.non_animated_base_value = non_animated.unwrap_or_else(|| s.animation.base_value.clone());
            s.animation.has_handoff = false;
        });
    }
    // Self-handoff keeps the non-animated base value from before this animation ever ran.
    // Key-frames don't expose From/To/By, so this is unnecessary for them.
    if !kind.uses_key_frames() {
        initialize_from_to(animation);
    }
}

/// `ReadBaseValuesFromTargetOrHandoff` From/To/By setup, per animation kind.
fn initialize_from_to(animation: &Strong<DependencyObject>) {
    match timeline::kind(animation) {
        TimelineKind::DoubleAnimation => double_animation::initialize_from_to(animation),
        TimelineKind::ColorAnimation => color_animation::initialize_from_to(animation),
        TimelineKind::PointAnimation => point_animation::initialize_from_to(animation),
        _ => {}
    }
}

/// After a theme change the theme or template expression of a property writes a new brush over the
/// private copy that this animation targets. The animation then goes on with a copy of the new
/// brush, so it keeps its color (Timeline.cpp:654-700, animation.cpp:1030-1050). WinUI never gets
/// here: its copy cleared the theme reference (tracking/deviations/08-36-theme-walk.md).
///
/// This runs in the tick and not in the theme walk, whose order decides whether the property or
/// the storyboard hears of the new theme first. A brush set by the app is a plain local value and
/// stays.
fn follow_replaced_brush(animation: &Strong<DependencyObject>) {
    let (pending, has_control, target_property) = with_state(animation, |s| {
        (s.pending_theme_change, s.animation.has_control_of_target, s.target_property)
    });
    let (true, true, Some(target_property)) = (pending, has_control, target_property) else {
        return;
    };
    let Some((owner, property)) = brush_owner(animation) else {
        return;
    };
    let Value::Object(brush) = owner.get_value(property) else {
        return;
    };
    let old = target(animation).map(|(old, _)| old);
    let set_by_the_app = matches!(owner.read_local_value(property), LocalValue::Value(_))
        && !owner.has_expression(property);
    if brush.type_index().0 != TYPE_SOLIDCOLORBRUSH
        || old.as_ref().is_some_and(|old| old.ptr_eq(&brush))
        || set_by_the_app
    {
        return;
    }
    let Some(copy) = isolate_solid_brush(&owner, property, brush) else {
        return;
    };
    time_manager::clear_animation_for_dead_target(target_property, animation);
    if let Some(old) = old {
        let _ = old.clear_animated_value(target_property);
    }
    let start = with_state(animation, |s| {
        s.target = Some(copy.downgrade());
        s.animation.base_value.clone()
    });
    read_base_values_from_target_or_handoff(animation, &copy, target_property, None, None);
    // The color where it started stays; only the one to go back to is that of the new theme.
    with_state(animation, |s| s.animation.base_value = start);
    if !timeline::kind(animation).uses_key_frames() {
        initialize_from_to(animation);
    }
    time_manager::set_animation_on_property(&copy, target_property, animation);
}

/// `CAnimation::UpdateAnimation`: writes the interpolated value while active or filling,
/// fires Completed and finalizes on stop, and schedules the next frame.
pub(crate) fn update_animation(
    animation: &Strong<DependencyObject>,
    parent: &ComputeStateParams,
    mine: &ComputeStateParams,
    begin: f64,
    duration_type: DurationType,
    duration_value: f32,
    expiration: Option<f64>,
) {
    follow_replaced_brush(animation);
    let has_target = with_state(animation, |s| s.target.is_some());
    if !has_target {
        return;
    }
    let Some((object, property)) = target(animation) else {
        // The target died: drop our entry and the target.
        let stale = with_state(animation, |s| {
            s.animation.brush_owner = None;
            (s.target.take(), s.target_property.take())
        });
        if let (Some(_), Some(property)) = stale {
            time_manager::clear_animation_for_dead_target(property, animation);
        }
        return;
    };
    let (has_control, state, initialized) = with_state(animation, |s| {
        (
            s.animation.has_control_of_target,
            s.clock_state,
            s.initialized,
        )
    });
    if !has_control || !should_tick_on_ui_thread(animation, &object, property) {
        return;
    }
    match state {
        ClockState::NotStarted => {
            timeline::request_tick_to_active_period_begin(parent, mine, begin)
        }
        ClockState::Stopped => {
            if initialized && !completed_event_fired(animation) {
                fire_completed_event(animation);
            }
            finalize_iteration(animation);
            timeline::request_tick_to_active_period_end(parent, mine, expiration);
        }
        ClockState::Active => {
            if !mine.is_paused {
                if timeline::kind(animation).uses_key_frames() {
                    key_frame_collection::request_next_tick_for_key_frames(
                        animation,
                        mine,
                        duration_type,
                        duration_value,
                    );
                } else {
                    time_manager::request_additional_frame(0.0);
                }
            }
            write_current_value(animation, &object, property);
        }
        ClockState::Filling => {
            if initialized {
                if !completed_event_fired(animation) {
                    fire_completed_event(animation);
                }
                write_current_value(animation, &object, property);
            }
            timeline::request_tick_to_active_period_end(parent, mine, expiration);
        }
    }
}

/// Interpolates at the current progress and writes it at animation precedence
/// (`InterpolateCurrentValue` + `DoAnimationValueOperation(AnimationValueSet)`). Key-frame
/// animations resolve their active segment and write through `UpdateAnimationUsingKeyFrames`.
fn write_current_value(
    animation: &Strong<DependencyObject>,
    object: &DependencyObject,
    property: PropertyIndex,
) {
    if timeline::kind(animation).uses_key_frames() {
        key_frame_collection::update_animation_using_key_frames(animation, object, property);
        return;
    }
    read_explicit_from_to(animation);
    let value = interpolate_current_value(animation);
    // A write the target refuses (validation) is dropped like WinUI's
    // `AG_E_PARSER_INVALID_ATTR_VALUE` origination: the tick continues.
    let _ = object.set_animated_value(property, value);
}

/// A `From` and a `To` that are set are the fields that WinUI interpolates (`m_vFrom` and `m_vTo`,
/// DoubleAnimation.cpp:36-46), so a new value counts from the next tick on, also while the
/// animation fills. Without one the value of the begin stays, and so does the sum with `By`.
fn read_explicit_from_to(animation: &DependencyObject) {
    let kind = timeline::kind(animation);
    let (from, to) = match kind {
        TimelineKind::DoubleAnimation => (PROP_DOUBLEANIMATION_FROM, PROP_DOUBLEANIMATION_TO),
        TimelineKind::ColorAnimation => (PROP_COLORANIMATION_FROM, PROP_COLORANIMATION_TO),
        TimelineKind::PointAnimation => (PROP_POINTANIMATION_FROM, PROP_POINTANIMATION_TO),
        _ => return,
    };
    let [from, to] = [from, to].map(|property| {
        AnimValue::from_property_value(kind, &animation.get_value(PropertyIndex(property)))
    });
    with_state(animation, |s| {
        if let Some(from) = from {
            s.animation.from = from;
        }
        if let Some(to) = to {
            s.animation.to = to;
        }
    });
}

/// `InterpolateCurrentValue` (virtual) for the linear From/To/By animation kinds.
fn interpolate_current_value(animation: &DependencyObject) -> Value {
    match timeline::kind(animation) {
        TimelineKind::DoubleAnimation => double_animation::interpolate_current_value(animation),
        TimelineKind::ColorAnimation => color_animation::interpolate_current_value(animation),
        TimelineKind::PointAnimation => point_animation::interpolate_current_value(animation),
        _ => Value::Null,
    }
}

/// `CAnimation::FinalizeIteration`: leaves the (object, property) registry and, if this
/// animation wrote a value and still controls the target, clears it so the base value returns.
pub(crate) fn finalize_iteration(animation: &Strong<DependencyObject>) {
    with_state(animation, |s| {
        if s.clock_state != ClockState::Stopped {
            s.clock_state = ClockState::Stopped;
        }
    });
    if let Some((object, property)) = target(animation) {
        if time_manager::animation_on_property(&object, property)
            .is_some_and(|a| a.ptr_eq(animation))
        {
            time_manager::clear_animation_on_property(&object, property);
        }
        let (initialized, has_control) = with_state(animation, |s| {
            (s.initialized, s.animation.has_control_of_target)
        });
        if initialized && has_control {
            let _ = object.clear_animated_value(property);
        }
    }
    with_state(animation, |s| s.animation.has_control_of_target = false);
    timeline::finalize_iteration_base(animation);
}

/// `CAnimation::FireCompletedEvent`: only an animation with a target that ticks fires.
pub(crate) fn fire_completed_event(animation: &Strong<DependencyObject>) {
    if let Some((object, property)) = target(animation)
        && should_tick_on_ui_thread(animation, &object, property)
    {
        timeline::fire_completed_event_base(animation);
    }
}

/// `CTimeline::s_allowDependentAnimations` (the static `Timeline.AllowDependentAnimations`,
/// default true): when false, `EnableDependentAnimation` is ignored.
const ALLOW_DEPENDENT_ANIMATIONS: bool = true;

/// `CAnimation::IsAllowedDependentAnimation`: animations that could never run independently but
/// tick on the UI thread by default anyway: an explicit zero `Duration` (a XAML "setter") and
/// `ObjectAnimationUsingKeyFrames` (discrete UI-logic changes).
pub fn is_allowed_dependent_animation(animation: &DependencyObject) -> bool {
    timeline::duration_is_zero_length(timeline::duration(animation))
        || metadata_api::is_assignable_from(
            TypeIndex(TYPE_OBJECTANIMATIONUSINGKEYFRAMES),
            animation.type_index(),
        )
}

/// `CAnimation::FindIndependentAnimationTargets`: whether animating `property` on `object`
/// qualifies as independent. A shareable resource (ResourceDictionary) counts only when some
/// element consumes it, so an independent walk that found no target is dependent.
pub fn find_independent_animation_targets(
    animation: &DependencyObject,
    object: &Strong<DependencyObject>,
    property: PropertyIndex,
) -> bool {
    let mut targets = 0usize;
    let independent = find_independent_animation_targets_recursive(
        animation,
        object,
        None,
        property,
        &mut targets,
    );
    // A non-UIElement direct target that qualified is itself a target.
    if independent
        && !metadata_api::is_assignable_from(TypeIndex(TYPE_UIELEMENT), object.type_index())
    {
        targets += 1;
    }
    independent && targets > 0
}

/// `FindIndependentAnimationTargetsRecursive` (virtual): `CAnimation`'s default is dependent;
/// `DoubleAnimation` ports the allow-list.
pub(crate) fn find_independent_animation_targets_recursive(
    animation: &DependencyObject,
    object: &Strong<DependencyObject>,
    sender: Option<&Strong<DependencyObject>>,
    property: PropertyIndex,
    targets: &mut usize,
) -> bool {
    match timeline::kind(animation) {
        TimelineKind::DoubleAnimation | TimelineKind::DoubleAnimationUsingKeyFrames => {
            double_animation::find_independent_animation_targets_recursive(
                animation, object, sender, property, targets,
            )
        }
        TimelineKind::ColorAnimation | TimelineKind::ColorAnimationUsingKeyFrames => {
            color_animation::find_independent_animation_targets_recursive(
                animation, object, sender, property, targets,
            )
        }
        _ => false,
    }
}

/// `CAnimation::CheckElementUsingAnimatedTarget`: a transform/projection/geometry target is
/// independent only when every element using it is (each parent is walked with the target as
/// the sender).
pub(crate) fn check_element_using_animated_target(
    animation: &DependencyObject,
    object: &Strong<DependencyObject>,
    property: PropertyIndex,
    targets: &mut usize,
) -> bool {
    // One parent per object here (ARCHITECTURE section 2); WinUI walks every parent.
    match object.parent() {
        Some(parent) => find_independent_animation_targets_recursive(
            animation,
            &parent,
            Some(object),
            property,
            targets,
        ),
        None => false,
    }
}

/// `CAnimation::ShouldTickOnUIThread`: a continuous animation ticks only when it qualifies as
/// independent or opts in with `EnableDependentAnimation`; zero-duration and object key-frame
/// animations always tick. Everything that ticks runs here, on the UI thread: there is no
/// compositor offload (ANIM-04; ANIM-05 is v2).
fn should_tick_on_ui_thread(
    animation: &DependencyObject,
    object: &Strong<DependencyObject>,
    property: PropertyIndex,
) -> bool {
    if is_allowed_dependent_animation(animation)
        || find_independent_animation_targets(animation, object, property)
    {
        return true;
    }
    ALLOW_DEPENDENT_ANIMATIONS && enable_dependent_animation(animation)
}

/// `EnableDependentAnimation` on the concrete animation kind (each class declares its own DP).
fn enable_dependent_animation(animation: &DependencyObject) -> bool {
    let property = match timeline::kind(animation) {
        TimelineKind::DoubleAnimation => PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION,
        TimelineKind::DoubleAnimationUsingKeyFrames => {
            PROP_DOUBLEANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION
        }
        TimelineKind::ColorAnimation => PROP_COLORANIMATION_ENABLEDEPENDENTANIMATION,
        TimelineKind::ColorAnimationUsingKeyFrames => {
            PROP_COLORANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION
        }
        TimelineKind::PointAnimation => PROP_POINTANIMATION_ENABLEDEPENDENTANIMATION,
        TimelineKind::PointAnimationUsingKeyFrames => {
            PROP_POINTANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION
        }
        TimelineKind::ObjectAnimationUsingKeyFrames => {
            PROP_OBJECTANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION
        }
        TimelineKind::Storyboard | TimelineKind::Dynamic => return false,
    };
    matches!(
        animation.get_value(PropertyIndex(property)),
        Value::Bool(true)
    )
}

/// Whether `object` is a `DoubleAnimation` created by this crate.
pub fn is_double_animation(object: &DependencyObject) -> bool {
    metadata_api::is_assignable_from(TypeIndex(TYPE_DOUBLEANIMATION), object.type_index())
        && timeline::is_timeline(object)
}
