//! `Microsoft.UI.Xaml.Media.Animation.Storyboard`: the root of a timing tree; Begin, Stop,
//! Pause, Resume, Seek, SeekAlignedToLastTick, SkipToFill, the current state and time, and the
//! Target/TargetName/TargetProperty attached properties (ANIM-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/animation/storyboard.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/storyboard.h
//! Implements: Microsoft.UI.Xaml.Media.Animation.Storyboard
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_Storyboard.cs
//!
//! A top-level storyboard keeps its own time offset (`m_rTimeDelta`) from the time manager's
//! clock, so Begin, Pause, Resume and Seek are expressed as changes to that offset applied on
//! the next tick. Every operation only flips state and requests a frame: the work happens in
//! `time_manager::tick(now_ns)`, which is the only source of time.

use std::fmt;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_STORYBOARD_TARGETNAME, PROP_STORYBOARD_TARGETPROPERTY, TYPE_STORYBOARD,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::timeline::{
    self, ClockState, ComputeStateParams, DurationType, TICKS_PER_SECOND, TimelineKind,
    TimelineState, time_tolerance, with_state,
};
use crate::{TIMELINE_VTABLE, dynamic_timeline, parallel_timeline, time_manager};

/// Why a storyboard operation was refused (WinUI's `E_NER_INVALID_OPERATION` with the
/// `AG_E_RUNTIME_SB_*` resource, or `E_INVALIDARG`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoryboardError {
    /// `AG_E_RUNTIME_SB_MUST_BE_ROOT`: the operation is only valid on a top-level storyboard.
    MustBeRoot,
    /// `AG_E_RUNTIME_SB_BEGIN_INVALID_TARGET`: `Storyboard.TargetName` did not resolve.
    InvalidTarget(String),
    /// `AG_E_RUNTIME_SB_BEGIN_INVALID_PROP`: `Storyboard.TargetProperty` did not resolve.
    InvalidProperty(String),
    /// `AG_E_RUNTIME_SB_BEGIN_NO_TARGET`: no target object or property.
    NoTarget,
    /// `AG_E_RUNTIME_SB_BEGIN_INCOMPATIBLE_TYPE`: the property's type does not match the
    /// animation's.
    IncompatibleType,
    /// `AG_E_RUNTIME_SB_BEGIN_ANIM_COMPOSITION`: two animations of one timing tree target the
    /// same property.
    AnimationComposition,
    /// `AG_E_RUNTIME_SB_MODIFY_ACTIVE_ANIMATION`: the timing tree is running.
    ModifyActiveAnimation,
    /// `E_INVALIDARG`.
    InvalidArgument,
}

impl fmt::Display for StoryboardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoryboardError::MustBeRoot => {
                f.write_str("operation is not valid on a child storyboard")
            }
            StoryboardError::InvalidTarget(name) => {
                write!(f, "cannot resolve TargetName {name}")
            }
            StoryboardError::InvalidProperty(path) => {
                write!(f, "cannot resolve TargetProperty {path}")
            }
            StoryboardError::NoTarget => f.write_str("the animation has no target"),
            StoryboardError::IncompatibleType => {
                f.write_str("the animation cannot target a property of this type")
            }
            StoryboardError::AnimationComposition => {
                f.write_str("multiple animations in one timeline target the same property")
            }
            StoryboardError::ModifyActiveAnimation => {
                f.write_str("cannot modify an active animation")
            }
            StoryboardError::InvalidArgument => f.write_str("invalid argument"),
        }
    }
}

impl std::error::Error for StoryboardError {}

pub(crate) static STORYBOARD_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_STORYBOARD),
    base: Some(&TIMELINE_VTABLE),
    create: Some(create_storyboard),
    validate_set: Some(timeline::validate_set),
    drain_class_data: Some(crate::drain_timeline),
    ..ClassVTable::EMPTY
};

fn create_storyboard(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &STORYBOARD_VTABLE);
    object.set_class_data(TimelineState::new(TimelineKind::Storyboard));
    uno_props::theming::register_theme_changed_listener(
        &object,
        on_storyboard_theme_changed,
        std::ptr::null_mut(),
    );
    object
}

/// The theme walk through a storyboard's timing tree (`CTimelineGroup` children and the
/// key-frame collections are notified by `NotifyThemeChangedCoreImpl`'s property walk in WinUI;
/// here they live in class data, so the storyboard forwards the walk). Each child re-resolves
/// its `ThemeResource` references (a nested storyboard forwards again through its own listener),
/// each key frame of a key-frame animation re-resolves its `Value`, and an initialized
/// animation whose target is alive, or whose brush copy the walk has already replaced, asks its
/// timing parent for a tick (`CAnimation::NotifyThemeChangedCore`, animation.cpp:1030-1050), so a
/// filling state storyboard writes its new theme values again.
fn on_storyboard_theme_changed(
    _ctx: *mut std::ffi::c_void,
    sender: &DependencyObject,
    _old_theme: uno_props::Theme,
    new_theme: uno_props::Theme,
) {
    let children = with_state(sender, |s| s.children.clone());
    for child in children {
        uno_props::theming::notify_theme_changed_force_refresh(&child, new_theme);
        match timeline::kind(&child) {
            TimelineKind::Storyboard => continue,
            // It has no listener of its own: the storyboard that it made has one.
            TimelineKind::Dynamic => {
                for generated in parallel_timeline::children(&child) {
                    uno_props::theming::notify_theme_changed_force_refresh(&generated, new_theme);
                }
                continue;
            }
            _ => {}
        }
        if let Some(collection) = crate::key_frame_collection::key_frames_of(&child) {
            for frame in crate::key_frame_collection::frames(&collection) {
                uno_props::theming::notify_theme_changed_force_refresh(&frame, new_theme);
            }
        }
        let initialized = with_state(&child, |s| {
            s.pending_theme_change = true;
            s.initialized
        });
        if initialized
            && crate::animation::target(&child).or_else(|| crate::animation::brush_owner(&child)).is_some()
            && let Some(parent) = timeline::timing_parent(&child)
        {
            timeline::request_tick_for_pending_theme_change(&parent);
        }
    }
}

/// Entry points for `Storyboard`; instances are `Strong<DependencyObject>`.
pub struct Storyboard;

impl Storyboard {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &STORYBOARD_VTABLE
    }

    /// `new Storyboard()`.
    pub fn create() -> Strong<DependencyObject> {
        create_storyboard(TypeIndex(TYPE_STORYBOARD))
    }

    /// `Storyboard.Children.Add` (`CTimelineGroup::AddChild`).
    pub fn add_child(
        storyboard: &Strong<DependencyObject>,
        child: &Strong<DependencyObject>,
    ) -> Result<(), StoryboardError> {
        require_storyboard(storyboard)?;
        parallel_timeline::add_child(storyboard, child)
    }

    /// `Storyboard.Children.Remove` (`CTimelineGroup::RemoveChild`).
    pub fn remove_child(
        storyboard: &Strong<DependencyObject>,
        child: &Strong<DependencyObject>,
    ) -> Result<(), StoryboardError> {
        require_storyboard(storyboard)?;
        parallel_timeline::remove_child(storyboard, child)
    }

    /// `Storyboard.Children`, in order.
    pub fn children(storyboard: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        if !timeline::is_timeline(storyboard) {
            return Vec::new();
        }
        parallel_timeline::children(storyboard)
    }

    /// `Storyboard.SetTarget(timeline, target)` (`CTimeline::SetTargetObject`): refused while
    /// the timing tree runs.
    pub fn set_target(
        timeline: &Strong<DependencyObject>,
        target: &DependencyObject,
    ) -> Result<(), StoryboardError> {
        require_timeline(timeline)?;
        if !timeline::can_be_modified(timeline) {
            return Err(StoryboardError::ModifyActiveAnimation);
        }
        with_state(timeline, |s| s.manual_target = Some(Weak::from_ref(target)));
        Ok(())
    }

    /// The target set by [`Storyboard::set_target`], while it is alive.
    pub fn target(timeline: &DependencyObject) -> Option<Strong<DependencyObject>> {
        if !timeline::is_timeline(timeline) {
            return None;
        }
        with_state(timeline, |s| {
            s.manual_target.as_ref().and_then(Weak::upgrade)
        })
    }

    /// The property set by [`Storyboard::set_target_property_index`] (the manual target
    /// property a theme generator or VSM setter uses).
    pub fn target_property_index(timeline: &DependencyObject) -> Option<PropertyIndex> {
        if !timeline::is_timeline(timeline) {
            return None;
        }
        with_state(timeline, |s| s.manual_target_property)
    }

    /// `Storyboard.SetTargetName` (the `Storyboard.TargetName` attached property).
    pub fn set_target_name(
        timeline: &Strong<DependencyObject>,
        name: &str,
    ) -> Result<(), StoryboardError> {
        require_timeline(timeline)?;
        set_attached_string(timeline, PROP_STORYBOARD_TARGETNAME, name)
    }

    /// `Storyboard.SetTargetProperty` (the `Storyboard.TargetProperty` attached property, a
    /// property path such as `Opacity` or `(UIElement.Opacity)`).
    pub fn set_target_property(
        timeline: &Strong<DependencyObject>,
        path: &str,
    ) -> Result<(), StoryboardError> {
        require_timeline(timeline)?;
        set_attached_string(timeline, PROP_STORYBOARD_TARGETPROPERTY, path)
    }

    /// Internal `CTimeline::SetTargetProperty(const CDependencyProperty*)`: targets a property
    /// directly, bypassing the path (used by VSM setters and theme animations).
    pub fn set_target_property_index(timeline: &DependencyObject, property: PropertyIndex) {
        if !timeline::is_timeline(timeline) {
            return;
        }
        with_state(timeline, |s| s.manual_target_property = Some(property));
    }

    /// `Storyboard.Begin` (`CStoryboard::Begin` -> `BeginPrivate(TRUE)`).
    pub fn begin(storyboard: &Strong<DependencyObject>) -> Result<(), StoryboardError> {
        require_storyboard(storyboard)?;
        if !is_top_level(storyboard) {
            return Err(StoryboardError::MustBeRoot);
        }
        begin_private(storyboard, true)
    }

    /// `Storyboard.Stop` (`CStoryboard::StopPrivate`): stops the tree and clears every animated
    /// value it set, so the base values return. Completed does not fire.
    pub fn stop(storyboard: &Strong<DependencyObject>) -> Result<(), StoryboardError> {
        require_storyboard(storyboard)?;
        if !is_top_level(storyboard) {
            return Err(StoryboardError::MustBeRoot);
        }
        stop_private(storyboard);
        Ok(())
    }

    /// `Storyboard.Pause` (`CStoryboard::PausePrivate`): freezes the storyboard's time at the
    /// last tick.
    pub fn pause(storyboard: &Strong<DependencyObject>) -> Result<(), StoryboardError> {
        require_storyboard(storyboard)?;
        if !is_top_level(storyboard) {
            return Err(StoryboardError::MustBeRoot);
        }
        let changed = with_state(storyboard, |s| {
            let sb = &mut s.storyboard;
            let changed = !sb.is_stopped && !sb.is_paused;
            if changed {
                sb.is_paused = true;
                sb.is_resuming = false;
            }
            changed
        });
        if changed {
            time_manager::request_additional_frame(0.0);
        }
        Ok(())
    }

    /// `Storyboard.Resume` (`CStoryboard::ResumePrivate`): the clock continues from where it was
    /// paused.
    pub fn resume(storyboard: &Strong<DependencyObject>) -> Result<(), StoryboardError> {
        require_storyboard(storyboard)?;
        if !is_top_level(storyboard) {
            return Err(StoryboardError::MustBeRoot);
        }
        let changed = with_state(storyboard, |s| {
            let sb = &mut s.storyboard;
            let changed = !sb.is_stopped && sb.is_paused;
            if changed {
                sb.is_paused = false;
                sb.is_resuming = true;
            }
            changed
        });
        if changed {
            time_manager::add_timeline(storyboard);
            time_manager::request_additional_frame(0.0);
        }
        Ok(())
    }

    /// `Storyboard.Seek(offset)` (`CStoryboard::SeekInternal`): moves the storyboard's time to
    /// `offset_ticks` (100 ns) on the next tick. Ignored while stopped.
    pub fn seek(
        storyboard: &Strong<DependencyObject>,
        offset_ticks: i64,
    ) -> Result<(), StoryboardError> {
        require_storyboard(storyboard)?;
        if !is_top_level(storyboard) {
            return Err(StoryboardError::MustBeRoot);
        }
        seek_internal(storyboard, offset_ticks as f64 / TICKS_PER_SECOND);
        Ok(())
    }

    /// `Storyboard.SeekAlignedToLastTick(offset)`: seeks and applies the new time immediately,
    /// against the last tick's time, so property values reflect it before the next frame.
    pub fn seek_aligned_to_last_tick(
        storyboard: &Strong<DependencyObject>,
        offset_ticks: i64,
    ) -> Result<(), StoryboardError> {
        require_storyboard(storyboard)?;
        if !is_top_level(storyboard) {
            return Err(StoryboardError::MustBeRoot);
        }
        seek_aligned_to_last_tick(storyboard, offset_ticks as f64 / TICKS_PER_SECOND);
        Ok(())
    }

    /// `Storyboard.SkipToFill` (`CStoryboard::CompleteInternal(FALSE, TRUE)`): jumps a finite
    /// storyboard to its end synchronously.
    pub fn skip_to_fill(storyboard: &Strong<DependencyObject>) -> Result<(), StoryboardError> {
        require_storyboard(storyboard)?;
        if !is_top_level(storyboard) {
            return Err(StoryboardError::MustBeRoot);
        }
        if !with_state(storyboard, |s| s.storyboard.is_stopped) {
            complete_internal(storyboard, false, true);
        }
        Ok(())
    }

    /// `StoryboardHelpers::ZeroSeekAlignedToLastTick` after `BeginPrivate`
    /// (`VisualStateManagerActuator::AttemptStartStoryboard`): begins the storyboard and applies
    /// its first-frame values synchronously, as the VSM does for every storyboard it starts.
    pub fn begin_with_first_frame(
        storyboard: &Strong<DependencyObject>,
    ) -> Result<(), StoryboardError> {
        require_storyboard(storyboard)?;
        Self::begin(storyboard)?;
        seek_aligned_to_last_tick(storyboard, 0.0);
        Ok(())
    }

    /// `CStoryboard::CompleteInternal(stopInfiniteTimelines, isSynchronous = true)`: a finite
    /// storyboard jumps to its fill synchronously; an infinite one stops when
    /// `stop_infinite_timelines` (the VSM's `SnapToEnd`).
    pub fn complete(
        storyboard: &Strong<DependencyObject>,
        stop_infinite_timelines: bool,
    ) -> Result<(), StoryboardError> {
        require_storyboard(storyboard)?;
        if !is_top_level(storyboard) {
            return Err(StoryboardError::MustBeRoot);
        }
        if !with_state(storyboard, |s| s.storyboard.is_stopped) {
            complete_internal(storyboard, stop_infinite_timelines, true);
        }
        Ok(())
    }

    /// `CTimeline::GetDuration` with BeginTime, AutoReverse, RepeatBehavior and SpeedRatio
    /// applied, in seconds; `None` for a storyboard that never ends.
    pub fn duration_seconds(storyboard: &Strong<DependencyObject>) -> Option<f64> {
        if !timeline::is_timeline(storyboard) {
            return None;
        }
        match timeline::duration_with_properties(storyboard) {
            (DurationType::Forever, _) => None,
            (_, seconds) => Some(f64::from(seconds)),
        }
    }

    /// `Storyboard.GetCurrentState` (`Timeline_GetClockState`).
    pub fn get_current_state(storyboard: &DependencyObject) -> ClockState {
        if !timeline::is_timeline(storyboard) {
            return ClockState::Stopped;
        }
        timeline::clock_state(storyboard).public()
    }

    /// `Storyboard.GetCurrentTime` in 100 ns ticks (`Timeline_GetCurrentTime`).
    pub fn get_current_time(storyboard: &DependencyObject) -> i64 {
        if !timeline::is_timeline(storyboard) {
            return 0;
        }
        (with_state(storyboard, |s| s.current_time) * TICKS_PER_SECOND).round() as i64
    }

    /// `Storyboard.IsEssential`, which is internal in WinUI: the VisualStateManager plays it also
    /// when animations are off, because a control uses its length as a timer.
    pub fn is_essential(storyboard: &DependencyObject) -> bool {
        timeline::is_timeline(storyboard) && with_state(storyboard, |s| s.storyboard.is_essential)
    }

    /// Sets [`Storyboard::is_essential`].
    pub fn set_essential(storyboard: &DependencyObject, essential: bool) {
        if timeline::is_timeline(storyboard) {
            with_state(storyboard, |s| s.storyboard.is_essential = essential);
        }
    }

    /// Whether the storyboard is paused (`CStoryboard::IsPaused`).
    pub fn is_paused(storyboard: &DependencyObject) -> bool {
        if !timeline::is_timeline(storyboard) {
            return false;
        }
        with_state(storyboard, |s| s.storyboard.is_paused)
    }
}

/// `E_INVALIDARG`: the entry point exists only on `Storyboard` in WinUI, so any other
/// timeline (a bare animation, a parallel timeline) is refused.
pub(crate) fn require_storyboard(object: &DependencyObject) -> Result<(), StoryboardError> {
    if timeline::is_timeline(object) && timeline::kind(object) == TimelineKind::Storyboard {
        Ok(())
    } else {
        Err(StoryboardError::InvalidArgument)
    }
}

/// `E_INVALIDARG`: the object is not a timeline created by this crate.
fn require_timeline(object: &DependencyObject) -> Result<(), StoryboardError> {
    if timeline::is_timeline(object) {
        Ok(())
    } else {
        Err(StoryboardError::InvalidArgument)
    }
}

fn set_attached_string(
    timeline: &Strong<DependencyObject>,
    property: u32,
    text: &str,
) -> Result<(), StoryboardError> {
    // `CTimeline::SetValue`: TargetName/TargetProperty change only while the tree is stopped.
    if !timeline::can_be_modified(timeline) {
        return Err(StoryboardError::ModifyActiveAnimation);
    }
    timeline
        .set_value(PropertyIndex(property), Value::Str(text.into()))
        .map_err(|_| StoryboardError::InvalidArgument)
}

/// `CTimeline::IsTopLevelTimeline`: no group parent.
fn is_top_level(storyboard: &DependencyObject) -> bool {
    timeline::timing_parent(storyboard).is_none()
}

/// `CStoryboard::BeginPrivate`: enrolls the storyboard, begins every child (resolving targets
/// and setting up handoff) and arms the first-tick time offset.
pub(crate) fn begin_private(
    storyboard: &Strong<DependencyObject>,
    is_top_level: bool,
) -> Result<(), StoryboardError> {
    if is_top_level {
        time_manager::add_timeline(storyboard);
    }
    with_state(storyboard, |s| {
        s.clock_state = ClockState::NotStarted;
        s.completed_fired = false;
    });
    for child in parallel_timeline::children(storyboard) {
        let result = match timeline::kind(&child) {
            TimelineKind::Storyboard => begin_private(&child, false),
            TimelineKind::Dynamic => dynamic_timeline::on_begin(&child),
            _ => crate::animation::on_begin(&child),
        };
        if let Err(error) = result {
            timeline::finalize_iteration(storyboard);
            // The scope-exit guard: a failed Begin leaves the storyboard stopped.
            with_state(storyboard, |s| {
                s.storyboard.is_stopped = true;
                s.completed_fired = true;
            });
            if is_top_level {
                time_manager::remove_timeline(storyboard);
            }
            return Err(error);
        }
    }
    with_state(storyboard, |s| {
        let sb = &mut s.storyboard;
        sb.time_delta = 0.0;
        sb.is_beginning = is_top_level;
        sb.last_parent_time = f64::MAX;
        sb.is_stopped = false;
        sb.is_paused = false;
        sb.is_resuming = false;
        sb.is_seeking = false;
        s.initialized = true; // InitializeIteration
    });
    time_manager::request_additional_frame(0.0);
    Ok(())
}

/// `CStoryboard::StopPrivate`: resets the storyboard and, unless already stopped, finalizes the
/// tree (clearing animated values) and leaves the time manager.
pub(crate) fn stop_private(storyboard: &Strong<DependencyObject>) {
    let was_stopped = with_state(storyboard, |s| {
        let sb = &mut s.storyboard;
        sb.is_stopped = true;
        sb.is_paused = false;
        sb.is_resuming = false;
        sb.is_beginning = false;
        sb.is_seeking = false;
        sb.last_parent_time = f64::MAX;
        sb.pending_seek_time = f64::MAX;
        sb.time_delta = f64::MAX;
        let was = s.clock_state == ClockState::Stopped;
        s.clock_state = ClockState::Stopped;
        was
    });
    if !was_stopped {
        timeline::finalize_iteration(storyboard);
        time_manager::remove_timeline(storyboard);
        time_manager::request_additional_frame(0.0);
    }
}

/// `CStoryboard::SeekInternal`.
fn seek_internal(storyboard: &Strong<DependencyObject>, seek_time: f64) {
    let seeking = with_state(storyboard, |s| {
        if s.storyboard.is_stopped {
            return false;
        }
        s.storyboard.pending_seek_time = seek_time;
        s.storyboard.is_seeking = true;
        true
    });
    if seeking {
        time_manager::add_timeline(storyboard);
        time_manager::request_additional_frame(0.0);
    }
}

/// `CStoryboard::SeekAlignedToLastTick`: seek, compute the tree now against the last parent
/// time, then seek again so the next tick keeps the position.
fn seek_aligned_to_last_tick(storyboard: &Strong<DependencyObject>, seek_time: f64) {
    seek_internal(storyboard, seek_time);
    let (last_parent_time, is_paused) = with_state(storyboard, |s| {
        (s.storyboard.last_parent_time, s.storyboard.is_paused)
    });
    let parent = ComputeStateParams {
        has_time: true,
        time: last_parent_time,
        is_reversed: false,
        speed_ratio: 1.0,
        is_paused,
    };
    timeline::compute_state(storyboard, &parent);
    seek_internal(storyboard, seek_time);
}

/// `CStoryboard::CompleteInternal`: seek a finite storyboard to infinity (its fill), or stop an
/// infinite one when asked.
pub(crate) fn complete_internal(
    storyboard: &Strong<DependencyObject>,
    stop_infinite_timelines: bool,
    is_synchronous: bool,
) {
    let (duration_type, duration) = timeline::natural_duration(storyboard);
    let mut is_finite = false;
    if duration_type == DurationType::TimeSpan {
        let expiration = timeline::compute_expiration_time(
            storyboard,
            timeline::begin_time(storyboard),
            duration_type,
            duration,
            timeline::speed_ratio(storyboard),
        );
        if expiration.is_some() {
            is_finite = true;
            let infinity = f64::from(f32::INFINITY);
            if is_synchronous {
                seek_aligned_to_last_tick(storyboard, infinity);
            } else {
                seek_internal(storyboard, infinity);
            }
        }
    }
    if !is_finite && stop_infinite_timelines {
        stop_private(storyboard);
    }
}

/// `CStoryboard::ComputeStateImpl`: applies Begin/Pause/Resume/Seek to the storyboard's time
/// offset, then runs the group step in the adjusted time frame.
pub(crate) fn compute_state_impl(
    storyboard: &Strong<DependencyObject>,
    parent: &ComputeStateParams,
    mine: &mut ComputeStateParams,
) {
    if with_state(storyboard, |s| s.storyboard.is_stopped) {
        return;
    }
    if with_state(storyboard, |s| s.storyboard.is_paused) {
        mine.is_paused = true;
    }
    if !parent.has_time {
        let mut no_time = *parent;
        no_time.has_time = false;
        parallel_timeline::compute_state_impl(storyboard, &no_time, mine);
        return;
    }
    let is_root = timeline::timing_parent(storyboard).is_none();
    let begin = timeline::begin_time(storyboard);
    let effective = with_state(storyboard, |s| {
        let sb = &mut s.storyboard;
        let was_seeking = sb.is_seeking;
        let mut effective = *parent;
        if sb.last_parent_time == f64::MAX {
            sb.last_parent_time = parent.time;
        }
        if sb.is_beginning {
            sb.time_delta = -parent.time;
            sb.is_beginning = false;
        }
        let pause_start_time = sb.last_parent_time;
        if sb.is_paused {
            effective.time = pause_start_time;
        } else {
            sb.last_parent_time = parent.time;
        }
        if sb.is_resuming {
            sb.time_delta += pause_start_time - parent.time;
            sb.is_resuming = false;
        }
        if sb.is_seeking && sb.last_parent_time != f64::MAX {
            sb.time_delta = sb.pending_seek_time - effective.time;
            sb.is_seeking = false;
        }
        if sb.is_seeking {
            effective.time = sb.pending_seek_time;
        } else {
            effective.time += sb.time_delta;
        }
        // Snap to the begin time when the offset lands a hair before it (seek rounding).
        if is_root {
            let seconds_to_begin = begin - effective.time;
            if 0.0 < seconds_to_begin
                && seconds_to_begin < time_tolerance()
                && (!was_seeking || sb.pending_seek_time >= begin)
            {
                effective.time = begin;
            }
        }
        effective
    });
    parallel_timeline::compute_state_impl(storyboard, &effective, mine);
}
