//! The dynamic timeline: a timeline that makes its children when it begins and throws them away
//! when it is over (ANIM-03). All theme animations are of this kind in WinUI.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/animation/DynamicTimeline.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/DynamicTimeline.h
//!
//! `CDynamicTimeline` is a parallel timeline without a public type. Its peer (a
//! `*ThemeAnimation`) fills the children; here that is one function pointer in the state of the
//! object, which gives a [`Storyboard`](crate::Storyboard) as the only child. Everything else
//! (clock, length, Completed) is that of `parallel_timeline`. It is never a root: `begin`, `pause`
//! and `seek` are for a `Storyboard` and refuse it.
//!
//! The generation mode has two values, as `DynamicTimelineGenerationMode`: play (`Transition`, the
//! default) and end state only (`SteadyState`), where every generated animation has length zero.

use uno_base::Strong;
use uno_props::DependencyObject;

use crate::timeline::{self, TimelineKind, TimelineState, with_state};
use crate::{StoryboardError, parallel_timeline, storyboard};

/// Makes the children of a dynamic timeline (`FxCallbacks::XcpImports_GetDynamicTimelines`): gets
/// the timeline and whether only the end state is wanted, and gives a storyboard.
pub type GenerateFn =
    fn(&Strong<DependencyObject>, bool) -> Result<Strong<DependencyObject>, StoryboardError>;

/// `CDynamicTimeline` fields (only used when the timeline is a dynamic timeline).
pub(crate) struct DynamicState {
    generate: GenerateFn,
    /// `m_generationMode == SteadyState`.
    end_state_only: bool,
}

/// Entry points for dynamic timelines; instances are `Strong<DependencyObject>`.
pub struct DynamicTimeline;

impl DynamicTimeline {
    /// Makes a timeline whose children `generate` makes out of an object of a class with its own
    /// vtable. It takes the one place for class data, so it comes before any use of `object`, and
    /// the vtable has to give [`crate::drain_timeline`] the object when it is freed.
    pub fn install(object: &DependencyObject, generate: GenerateFn) {
        let mut state = TimelineState::new(TimelineKind::Dynamic);
        state.dynamic = Some(DynamicState { generate, end_state_only: false });
        object.set_class_data(state);
    }

    /// Whether `object` is a dynamic timeline.
    pub fn is_dynamic_timeline(object: &DependencyObject) -> bool {
        timeline::is_timeline(object) && timeline::kind(object) == TimelineKind::Dynamic
    }

    /// `SetGenerationMode` and `TryGenerateDynamicChildrenStoryboardsForChildren`: sets the mode and
    /// makes the children for the next begin, in place of those that an earlier call made. While the
    /// timing tree runs only the mode changes.
    pub fn prepare(
        timeline: &Strong<DependencyObject>,
        end_state_only: bool,
    ) -> Result<(), StoryboardError> {
        if !Self::is_dynamic_timeline(timeline) {
            return Err(StoryboardError::InvalidArgument);
        }
        with_state(timeline, |s| {
            if let Some(dynamic) = &mut s.dynamic {
                dynamic.end_state_only = end_state_only;
            }
        });
        if timeline::can_be_modified(timeline) {
            finalize_iteration(timeline);
        }
        expand_children(timeline)
    }

    /// `CDynamicTimeline::GenerateChildren(mode, &collection)`: a set of children that the caller
    /// owns. The timeline itself does not change.
    pub fn generate(
        timeline: &Strong<DependencyObject>,
        end_state_only: bool,
    ) -> Result<Strong<DependencyObject>, StoryboardError> {
        if !timeline::is_timeline(timeline) {
            return Err(StoryboardError::InvalidArgument);
        }
        let generate = with_state(timeline, |s| s.dynamic.as_ref().map(|d| d.generate))
            .ok_or(StoryboardError::InvalidArgument)?;
        generate(timeline, end_state_only)
    }
}

/// `CDynamicTimeline::ExpandChildren`: makes the children when there are none and the timing tree
/// does not run.
fn expand_children(timeline: &Strong<DependencyObject>) -> Result<(), StoryboardError> {
    if !parallel_timeline::children(timeline).is_empty() || !timeline::can_be_modified(timeline) {
        return Ok(());
    }
    let end_state_only =
        with_state(timeline, |s| s.dynamic.as_ref().is_some_and(|d| d.end_state_only));
    let child = DynamicTimeline::generate(timeline, end_state_only)?;
    storyboard::require_storyboard(&child)?;
    parallel_timeline::add_child(timeline, &child)
}

/// `CDynamicTimeline::OnBegin`. A storyboard that is begun again without a stop plays the children
/// that are there: only the end of an iteration drops them.
pub(crate) fn on_begin(timeline: &Strong<DependencyObject>) -> Result<(), StoryboardError> {
    expand_children(timeline)?;
    for child in parallel_timeline::children(timeline) {
        storyboard::begin_private(&child, false)?;
    }
    with_state(timeline, |s| s.completed_fired = false);
    Ok(())
}

/// `CDynamicTimeline::FinalizeIteration`: ends the iteration and drops the children. They leave the
/// state first: clearing a value and dropping an object run code of the app.
pub(crate) fn finalize_iteration(timeline: &Strong<DependencyObject>) {
    let children = with_state(timeline, |s| std::mem::take(&mut s.children));
    for child in &children {
        timeline::finalize_iteration(child);
        with_state(child, |s| s.timing_parent = None);
        child.set_parent(None);
    }
    parallel_timeline::finalize_iteration(timeline);
}
