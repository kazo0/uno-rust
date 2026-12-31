//! `ThemeAnimationBase`: the common state of the `*ThemeAnimation` classes.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ThemeAnimationBase_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ThemeAnimations.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FxCallbacks.cpp
//!
//! In WinUI a theme animation is a `Timeline` whose peer is a dynamic timeline: when a parent
//! storyboard begins, the core asks it for the timelines it generates (`GetDynamicTimelines`
//! -> `CreateTimelines`). `uno_anim::DynamicTimeline` is that timeline here and takes
//! [`generate_timelines`], but the types do not use it yet, so a storyboard refuses them and
//! the same generation is exposed as [`ThemeAnimationBase::begin`] (generate a storyboard and
//! begin it on a target) and [`ThemeAnimationBase::begin_by_name`] (resolve `TargetName` or
//! the attached `Storyboard.TargetName` through the namescope first). The generated storyboard
//! is cached on the animation so [`ThemeAnimationBase::stop`] can stop the active run; a new
//! begin hands off from the old one before stopping it, matching Uno's theme-generated
//! timeline handoff.

use uno_base::Strong;
use uno_anim::dynamic_timeline::GenerateFn;
use uno_anim::{DynamicTimeline, Storyboard, StoryboardError, resolve_target_object};
use uno_meta::metadata_api::{self, PropertyIndex};
use uno_meta::tables::PROP_STORYBOARD_TARGETNAME;
use uno_props::diagnostics::{self, DiagnosticKind};
use uno_props::{DependencyObject, Value, namescope};

/// Builds the storyboard a theme animation describes for `target`, or only its end state
/// (`bGenerateSteadyStateOnly`). The types that name their own parts work without a target.
pub(crate) type ThemeTimelineFn = fn(
    &Strong<DependencyObject>,
    Option<&Strong<DependencyObject>>,
    bool,
) -> Result<Strong<DependencyObject>, StoryboardError>;

/// Per-theme-animation state: the generated storyboard cache and its generator.
pub(crate) struct ThemeAnimationState {
    pub(crate) create_timelines: ThemeTimelineFn,
    /// The same for a dynamic timeline, which finds its target itself.
    pub(crate) generate: GenerateFn,
    pub(crate) storyboard: Option<Strong<DependencyObject>>,
}

/// Installs the theme-animation class data on a freshly created theme animation.
pub(crate) fn create_theme_animation(
    type_index: uno_meta::metadata_api::TypeIndex,
    vtable: &'static uno_props::ClassVTable,
    create_timelines: ThemeTimelineFn,
    generate: GenerateFn,
) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, vtable);
    object.set_class_data(ThemeAnimationState {
        create_timelines,
        generate,
        storyboard: None,
    });
    object
}

/// Moves the cached storyboard, or the children of the dynamic timeline, into the release worklist
/// when the animation is freed.
pub(crate) fn drain_theme_animation(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    let storyboard = object
        .class_data_mut::<ThemeAnimationState, _>(|state| state.storyboard.take())
        .flatten();
    out.extend(storyboard);
    uno_anim::drain_timeline(object, out);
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

fn state<R>(
    animation: &DependencyObject,
    f: impl FnOnce(&mut ThemeAnimationState) -> R,
) -> Option<R> {
    animation.class_data_mut::<ThemeAnimationState, R>(f)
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

/// Resolves a theme animation's target: its `TargetName` (or attached `Storyboard.TargetName`)
/// through the namescope, else `fallback`. An unresolved name records
/// `StoryboardTargetUnresolved` (strict mode, D-06) and fails with `InvalidTarget` (T-04-25).
pub(crate) fn resolve_target_or(
    animation: &Strong<DependencyObject>,
    fallback: Option<&Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    if let Some(name) = animation_target_name(animation) {
        if let Some(found) = namescope::find_name(animation, &name) {
            return Ok(found);
        }
        diagnostics::record(
            DiagnosticKind::StoryboardTargetUnresolved,
            animation,
            None,
            &name,
            "ThemeAnimation.TargetName did not resolve in the namescope",
        );
        return Err(StoryboardError::InvalidTarget(name));
    }
    fallback.cloned().ok_or(StoryboardError::NoTarget)
}

/// Entry points shared by the `*ThemeAnimation` classes.
pub struct ThemeAnimationBase;

impl ThemeAnimationBase {
    /// Makes a dynamic timeline out of a theme animation that has not begun, so that a storyboard
    /// takes it as a child. For tests: the types themselves become such timelines with ANIM-03.
    #[doc(hidden)]
    pub fn make_timeline(animation: &Strong<DependencyObject>) {
        if let Some(generate) = state(animation, |s| s.generate) {
            DynamicTimeline::install(animation, generate);
        }
    }

    /// Generates the storyboard for `animation` targeting `target` without beginning it.
    pub fn create_storyboard(
        animation: &Strong<DependencyObject>,
        target: &Strong<DependencyObject>,
    ) -> Result<Strong<DependencyObject>, StoryboardError> {
        let create = state(animation, |s| s.create_timelines)
            .ok_or(StoryboardError::InvalidArgument)?;
        create(animation, Some(target), false)
    }

    /// `CreateTimelines` + begin: generates the storyboard and begins it on `target` (or the
    /// namescope-resolved `TargetName` when set). A previous run is stopped after the new
    /// storyboard takes control of the animated properties (handoff).
    pub fn begin(
        animation: &Strong<DependencyObject>,
        target: &Strong<DependencyObject>,
    ) -> Result<(), StoryboardError> {
        let target = resolve_target_or(animation, Some(target))?;
        Self::begin_on(animation, &target)
    }

    /// Resolves `TargetName` (or the attached `Storyboard.TargetName`) through the namescope
    /// and begins the generated storyboard on it.
    pub fn begin_by_name(animation: &Strong<DependencyObject>) -> Result<(), StoryboardError> {
        let target = resolve_target_or(animation, None)?;
        Self::begin_on(animation, &target)
    }

    fn begin_on(
        animation: &Strong<DependencyObject>,
        target: &Strong<DependencyObject>,
    ) -> Result<(), StoryboardError> {
        let storyboard = Self::create_storyboard(animation, target)?;
        let previous = state(animation, |s| s.storyboard.clone())
            .ok_or(StoryboardError::InvalidArgument)?;
        Storyboard::begin(&storyboard)?;
        state(animation, |s| s.storyboard = Some(storyboard.clone()));
        if let Some(previous) = previous
            && !previous.ptr_eq(&storyboard)
        {
            let _ = Storyboard::stop(&previous);
        }
        Ok(())
    }

    /// Stops the storyboard generated by the last begin, restoring the base values.
    pub fn stop(animation: &Strong<DependencyObject>) -> Result<(), StoryboardError> {
        let storyboard =
            state(animation, |s| s.storyboard.take()).ok_or(StoryboardError::InvalidArgument)?;
        if let Some(storyboard) = storyboard {
            Storyboard::stop(&storyboard)?;
        }
        Ok(())
    }

    /// The storyboard generated by the last begin (if any).
    pub fn storyboard(animation: &DependencyObject) -> Option<Strong<DependencyObject>> {
        state(animation, |s| s.storyboard.clone()).flatten()
    }
}
