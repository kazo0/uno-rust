//! Timeline groups: children, natural duration from the longest child, the group update step
//! and child ticking (ANIM-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/animation/ParallelTimeline.cpp
//!   winui@14364e6c src/dxaml/xcp/components/animation/ParallelTimeline.cpp
//!   winui@14364e6c src/dxaml/xcp/core/animation/TimelineGroup.cpp
//!
//! `Storyboard` is the only group type in the public model (`ParallelTimeline` and
//! `TimelineGroup` are internal WinUI bases), so these steps run for storyboards and for the
//! dynamic timelines of `dynamic_timeline`.

use uno_base::Strong;
use uno_props::DependencyObject;
use uno_types::Duration;

use crate::time_manager;
use crate::timeline::{
    self, ClockState, ComputeStateParams, DurationType, completed_event_fired, with_state,
};

/// `CTimelineGroup::AddChild`: appends `child` and makes this group its timing parent. A child
/// that already has a timing parent is refused (`IsAssociated`, `E_INVALIDARG`).
pub(crate) fn add_child(
    group: &Strong<DependencyObject>,
    child: &Strong<DependencyObject>,
) -> Result<(), crate::StoryboardError> {
    if !timeline::is_timeline(child)
        || timeline::timing_parent(child).is_some()
        || timeline::with_state(child, |s| s.in_time_manager)
    {
        return Err(crate::StoryboardError::InvalidArgument);
    }
    with_state(child, |s| s.timing_parent = Some(group.downgrade()));
    child.set_parent(Some(group));
    with_state(group, |s| s.children.push(child.clone()));
    Ok(())
}

/// `CTimelineGroup::RemoveChild`.
pub(crate) fn remove_child(
    group: &Strong<DependencyObject>,
    child: &Strong<DependencyObject>,
) -> Result<(), crate::StoryboardError> {
    let removed = with_state(group, |s| {
        let index = s.children.iter().position(|c| c.ptr_eq(child))?;
        Some(s.children.remove(index))
    })
    .ok_or(crate::StoryboardError::InvalidArgument)?;
    with_state(&removed, |s| s.timing_parent = None);
    removed.set_parent(None);
    Ok(())
}

/// The group's children, snapshotted so callers never hold the state borrow.
pub(crate) fn children(group: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    with_state(group, |s| s.children.clone())
}

/// `CParallelTimeline::GetNaturalDuration`: an explicit TimeSpan, else the longest child
/// (`GetDurationWithProperties`), else zero.
pub(crate) fn natural_duration(group: &Strong<DependencyObject>) -> (DurationType, f32) {
    if let Duration::TimeSpan(_) = timeline::duration(group) {
        return (
            DurationType::TimeSpan,
            timeline::duration_seconds(timeline::duration(group)) as f32,
        );
    }
    let mut duration = 0.0f32;
    let mut duration_type = DurationType::TimeSpan;
    for child in children(group) {
        let (child_type, child_duration) = timeline::duration_with_properties(&child);
        match child_type {
            DurationType::TimeSpan => {
                if child_duration > duration {
                    duration = child_duration;
                    duration_type = child_type;
                }
            }
            DurationType::Forever => {
                return (DurationType::Forever, child_duration);
            }
        }
    }
    (duration_type, duration)
}

/// `CTimelineGroup::ComputeStateImpl`: the group's own state, then its children in its time
/// frame.
pub(crate) fn compute_state_impl(
    group: &Strong<DependencyObject>,
    parent: &ComputeStateParams,
    mine: &mut ComputeStateParams,
) {
    let previous = timeline::clock_state(group);
    timeline::compute_state_impl(group, parent, mine);
    let kids = children(group);
    if kids.is_empty() {
        return;
    }
    let state = timeline::clock_state(group);
    let root = timeline::root_timing_parent(group);
    let should_compute_child_state = state == ClockState::NotStarted
        || state == ClockState::Active
        || (state == ClockState::Filling && previous != ClockState::Filling)
        || timeline::has_pending_theme_change(group)
        || !timeline::is_in_active_state(&root);
    mine.has_time =
        state != ClockState::NotStarted && timeline::clock_state(&root) != ClockState::Stopped;
    if mine.has_time {
        mine.time = with_state(group, |s| s.current_time);
    }
    if should_compute_child_state {
        for child in kids {
            timeline::compute_state(&child, mine);
        }
    }
}

/// `CParallelTimeline::UpdateAnimation`: Completed on stop/fill and frame scheduling.
pub(crate) fn update_animation(
    group: &Strong<DependencyObject>,
    parent: &ComputeStateParams,
    mine: &ComputeStateParams,
    begin: f64,
    duration_type: DurationType,
    duration_value: f32,
    expiration: Option<f64>,
) {
    let (state, initialized, current_time) =
        with_state(group, |s| (s.clock_state, s.initialized, s.current_time));
    match state {
        ClockState::NotStarted => {
            timeline::request_tick_to_active_period_begin(parent, mine, begin)
        }
        ClockState::Stopped => {
            if initialized {
                if !completed_event_fired(group) {
                    fire_completed_event(group);
                }
                timeline::finalize_iteration(group);
            }
            timeline::request_tick_to_active_period_end(parent, mine, expiration);
        }
        ClockState::Active => {
            if !mine.is_paused && duration_type == DurationType::TimeSpan {
                let elapsed = current_time % f64::from(duration_value);
                let remaining = if mine.is_reversed {
                    elapsed
                } else {
                    f64::from(duration_value) - elapsed
                };
                time_manager::request_additional_frame(
                    (remaining.max(0.0) * 1000.0 / f64::from(mine.speed_ratio)).ceil(),
                );
            }
        }
        ClockState::Filling => {
            if initialized && !completed_event_fired(group) {
                fire_completed_event(group);
            }
            timeline::request_tick_to_active_period_end(parent, mine, expiration);
        }
    }
}

/// `CParallelTimeline::FireCompletedEvent`: children that have not fired yet fire first.
pub(crate) fn fire_completed_event(group: &Strong<DependencyObject>) {
    for child in children(group) {
        if !completed_event_fired(&child) {
            timeline::fire_completed_event(&child);
        }
    }
    timeline::fire_completed_event_base(group);
}

/// `CTimelineGroup::FinalizeIteration`: stops the group and finalizes every child.
pub(crate) fn finalize_iteration(group: &Strong<DependencyObject>) {
    with_state(group, |s| s.clock_state = ClockState::Stopped);
    for child in children(group) {
        timeline::finalize_iteration(&child);
    }
    with_state(group, |s| {
        s.target = None;
        s.target_property = None;
    });
    timeline::finalize_iteration_base(group);
}
