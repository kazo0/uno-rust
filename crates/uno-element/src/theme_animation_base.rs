//! `ThemeAnimationBase`: what the `*ThemeAnimation` classes have in common.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ThemeAnimationBase_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ThemeAnimations.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FxCallbacks.cpp
//!
//! In WinUI a theme animation is a `Timeline` whose peer is a dynamic timeline: when a parent
//! storyboard begins, the core asks it for the timelines it generates (`GetDynamicTimelines`
//! -> `CreateTimelines`). Here every `*ThemeAnimation` is a `uno_anim::DynamicTimeline` from its
//! creation on, with [`generate_timelines`] as its generator, so a `Storyboard` takes it as a
//! child, from the XAML loader as from compiled XAML.

use uno_base::Strong;
use uno_anim::dynamic_timeline::GenerateFn;
use uno_anim::{DynamicTimeline, StoryboardError, resolve_target_object};
use uno_meta::metadata_api::{self, PropertyIndex};
use uno_meta::tables::PROP_STORYBOARD_TARGETNAME;
use uno_props::{DependencyObject, Value};

/// Builds the storyboard a theme animation describes for `target`, or only its end state
/// (`bGenerateSteadyStateOnly`). The types that name their own parts get no target.
pub(crate) type ThemeTimelineFn = fn(
    &Strong<DependencyObject>,
    Option<&Strong<DependencyObject>>,
    bool,
) -> Result<Strong<DependencyObject>, StoryboardError>;

/// A theme animation of the class `vtable`, which is a timeline that generates its children.
pub(crate) fn create_theme_animation(
    type_index: uno_meta::metadata_api::TypeIndex,
    vtable: &'static uno_props::ClassVTable,
    generate: GenerateFn,
) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, vtable);
    DynamicTimeline::install(&object, generate);
    object
}

/// Whether the type of `animation` has one target, with a `TargetName`. The others (drill, split)
/// name each part and do not look at `Storyboard.TargetName`.
fn has_target_name(animation: &DependencyObject) -> bool {
    metadata_api::property_by_name(animation.type_index(), "TargetName").is_some()
}

/// Every name of a part that `animation` looks up when it begins.
pub(crate) fn target_names(animation: &DependencyObject) -> Vec<String> {
    let value = |name: String| {
        let property = metadata_api::property_by_name(animation.type_index(), &name)?;
        Some(animation.get_value(property))
    };
    let mut names = Vec::new();
    if has_target_name(animation) {
        names.extend(animation_target_name(animation));
    }
    for part in ["Opened", "Content", "Closed", "Entrance", "Exit"] {
        // An object comes before a name, as in `resolve_target_property`.
        if !matches!(value(format!("{part}Target")), Some(Value::Object(_)))
            && let Some(Value::Str(name)) = value(format!("{part}TargetName"))
            && !name.is_empty()
        {
            names.push(name.to_string());
        }
    }
    names
}

/// `CreateTimelines` for a dynamic timeline: finds the target as the timelines of WinUI do when
/// they begin, and generates.
pub(crate) fn generate_timelines(
    animation: &Strong<DependencyObject>,
    end_state_only: bool,
    create_timelines: ThemeTimelineFn,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    let target = if has_target_name(animation) {
        resolve_target_object(animation, animation_target_name(animation))?
    } else {
        None
    };
    create_timelines(animation, target.as_ref(), end_state_only)
}

/// The `TargetName` DP of the animation, else the attached `Storyboard.TargetName`.
fn animation_target_name(animation: &DependencyObject) -> Option<String> {
    if let Some(property) = metadata_api::property_by_name(animation.type_index(), "TargetName")
        && let Value::Str(name) = animation.get_value(property)
        && !name.is_empty()
    {
        return Some(name.to_string());
    }
    if let Value::Str(name) = animation.get_value(PropertyIndex(PROP_STORYBOARD_TARGETNAME))
        && !name.is_empty()
    {
        return Some(name.to_string());
    }
    None
}
