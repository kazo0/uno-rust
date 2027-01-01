//! `Microsoft.UI.Xaml.Media.Animation.Timeline`: the clock state machine every timeline runs on
//! each tick (ANIM-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/animation/Timeline.cpp
//!   winui@14364e6c src/dxaml/xcp/components/animation/Timeline.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/Timeline.h
//! Implements: Microsoft.UI.Xaml.Media.Animation.Timeline
//!
//! WinUI keeps the timing state on `CTimeline` fields and dispatches the per-kind steps
//! (`GetNaturalDuration`, `UpdateAnimation`, `FireCompletedEvent`, `FinalizeIteration`) through
//! virtuals. Here the state is one [`TimelineState`] in the object's class data and the per-kind
//! steps dispatch on [`TimelineKind`]. Times are `f64` seconds (`XDOUBLE`); durations, progress
//! and speed ratios stay `f32` (`XFLOAT`) as upstream, so the arithmetic rounds the same way.
//!
//! Nothing here reads a clock: the parent time comes from `time_manager::tick(now_ns)`. The
//! DComp/WUC offload branches are dropped (ANIM-04: every animation ticks on the UI thread;
//! compositor offload is ANIM-05, v2), which is the `hadIndependentAnimationLastTick == false`
//! path of the upstream code.

use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::ManuallyDrop;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_TIMELINE_COMPLETED, PROP_TIMELINE_AUTOREVERSE, PROP_TIMELINE_BEGINTIME,
    PROP_TIMELINE_DURATION, PROP_TIMELINE_FILLBEHAVIOR, PROP_TIMELINE_REPEATBEHAVIOR,
    PROP_TIMELINE_SPEEDRATIO,
};
use uno_props::events::{self, EventIndex, HandlerToken, ReleaseFn, RoutedEventHandlerFn};
use uno_props::{DependencyObject, PropertyError, RoutedEventArgs, StructValue, Value};
use uno_types::{Duration, RepeatBehavior};

use crate::dynamic_timeline::{self, DynamicState};
use crate::{animation, parallel_timeline, storyboard, time_manager};

/// 100 ns ticks per second (WinRT `TimeSpan`).
pub(crate) const TICKS_PER_SECOND: f64 = 10_000_000.0;

/// `CTimeline::s_timeTolerance` (0.5 ms, an `XFLOAT` promoted to `XDOUBLE` at use).
pub(crate) fn time_tolerance() -> f64 {
    f64::from(0.0005f32)
}

/// `DirectUI::ClockState` plus the internal `NotStarted` state (`Timeline_GetClockState` maps
/// it to `Active` publicly).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockState {
    Active,
    Filling,
    Stopped,
    NotStarted,
}

impl ClockState {
    /// The public `Microsoft.UI.Xaml.Media.Animation.ClockState` value
    /// (`CoreImports::Timeline_GetClockState`): `NotStarted` reads as `Active`.
    pub fn public(self) -> ClockState {
        match self {
            ClockState::NotStarted => ClockState::Active,
            other => other,
        }
    }
}

/// `DirectUI::DurationType` as a resolved natural duration: never `Automatic`, which every
/// timeline kind resolves (animations to one second, groups to their children).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DurationType {
    TimeSpan,
    Forever,
}

/// `FillBehavior` enum values (`HoldEnd = 0`, `Stop = 1`).
pub(crate) const FILL_BEHAVIOR_HOLD_END: i64 = 0;

/// Which concrete timeline an object is (the virtual-dispatch key).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TimelineKind {
    Storyboard,
    /// A group that makes its own children (`CDynamicTimeline`).
    Dynamic,
    DoubleAnimation,
    DoubleAnimationUsingKeyFrames,
    ColorAnimation,
    ColorAnimationUsingKeyFrames,
    PointAnimation,
    PointAnimationUsingKeyFrames,
    ObjectAnimationUsingKeyFrames,
}

impl TimelineKind {
    /// Whether this timeline holds other timelines (`CTimelineGroup`).
    pub(crate) fn is_group(self) -> bool {
        matches!(self, TimelineKind::Storyboard | TimelineKind::Dynamic)
    }

    /// Whether this timeline is an animation (`m_fUsesKeyFrames` set on the key-frame kinds).
    pub(crate) fn uses_key_frames(self) -> bool {
        matches!(
            self,
            TimelineKind::DoubleAnimationUsingKeyFrames
                | TimelineKind::ColorAnimationUsingKeyFrames
                | TimelineKind::PointAnimationUsingKeyFrames
                | TimelineKind::ObjectAnimationUsingKeyFrames
        )
    }
}

/// `ComputeStateParams`: the parent's time frame handed down the timing tree.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ComputeStateParams {
    pub has_time: bool,
    pub time: f64,
    pub is_reversed: bool,
    pub speed_ratio: f32,
    pub is_paused: bool,
}

impl ComputeStateParams {
    /// The time manager's root parameters for one tick at `time` seconds.
    pub(crate) fn root(time: f64) -> Self {
        Self {
            has_time: true,
            time,
            is_reversed: false,
            speed_ratio: 1.0,
            is_paused: false,
        }
    }
}

/// `CStoryboard` fields (only used when the timeline is a storyboard).
pub(crate) struct StoryboardState {
    pub is_stopped: bool,
    pub is_paused: bool,
    pub is_resuming: bool,
    pub is_beginning: bool,
    pub is_seeking: bool,
    pub last_parent_time: f64,
    pub time_delta: f64,
    pub pending_seek_time: f64,
    /// `m_fIsEssential`.
    pub is_essential: bool,
}

impl Default for StoryboardState {
    fn default() -> Self {
        Self {
            is_stopped: true,
            is_paused: false,
            is_resuming: false,
            is_beginning: false,
            is_seeking: false,
            last_parent_time: f64::MAX,
            time_delta: f64::MAX,
            pending_seek_time: f64::MAX,
            is_essential: false,
        }
    }
}

/// `CAnimation` fields (only used when the timeline is an animation). Operands hold the
/// animation's value type (`CDoubleAnimation::m_v*` are `f32`, `CColorAnimation::m_v*` are
/// ARGB `u32`, `CPointAnimation::m_pt*` are `f32` pairs, object key frames hold a `Value`).
#[derive(Default)]
pub(crate) struct AnimationState {
    pub base_value: animation::AnimValue,
    pub non_animated_base_value: animation::AnimValue,
    pub from: animation::AnimValue,
    pub to: animation::AnimValue,
    pub current_value: animation::AnimValue,
    pub has_control_of_target: bool,
    pub is_to_animation: bool,
    pub is_zero_duration: bool,
    pub has_handoff: bool,
    /// The element and its property that hold the private brush copy this animation targets.
    pub brush_owner: Option<(Weak<DependencyObject>, PropertyIndex)>,
}

/// Per-timeline state kept in the object's class data (the `CTimeline` member fields).
pub(crate) struct TimelineState {
    pub kind: TimelineKind,
    pub clock_state: ClockState,
    pub current_time: f64,
    pub current_progress: f32,
    pub iteration: i32,
    pub initialized: bool,
    pub completed_fired: bool,
    /// The group this timeline is a child of (`m_timingParent`); `None` for a top-level
    /// timeline, whose WinUI timing parent is the time manager's root timeline.
    pub timing_parent: Option<Weak<DependencyObject>>,
    /// Whether the time manager holds this timeline (`m_fIsInTimeManager`).
    pub in_time_manager: bool,
    /// Whether no tick has reached this timeline since it joined the time manager (it is in front
    /// of `CTimeManager::m_pTimelinePreviousHead`).
    pub is_new: bool,
    /// Whether the last tick skipped this top-level timeline because it never ends and has no
    /// target on the live tree. Written whenever a tick reaches it; read only while in the time
    /// manager.
    pub suspended: bool,
    /// `Storyboard.SetTarget` (`m_manualTargetObjectWeakRef`).
    pub manual_target: Option<Weak<DependencyObject>>,
    /// Internal manual target property (`m_pManualTargetDependencyProperty`).
    pub manual_target_property: Option<PropertyIndex>,
    /// The resolved target (`m_targetObjectWeakRef`, `m_pTargetDependencyProperty`).
    pub target: Option<Weak<DependencyObject>>,
    pub target_property: Option<PropertyIndex>,
    /// `CTimelineGroup::m_pChild`.
    pub children: Vec<Strong<DependencyObject>>,
    /// The key frames sorted by key time, filled by `InitializeKeyFrames` at Begin.
    pub key_frames: Vec<Strong<DependencyObject>>,
    pub storyboard: StoryboardState,
    pub animation: AnimationState,
    pub dynamic: Option<DynamicState>,
    /// `m_hasPendingThemeChange`: a theme walk changed an animation under this timeline, so the
    /// next tick computes its children even while filling (Timeline.cpp:654-700).
    pub pending_theme_change: bool,
}

impl TimelineState {
    pub(crate) fn new(kind: TimelineKind) -> Self {
        Self {
            kind,
            clock_state: ClockState::Stopped,
            current_time: 0.0,
            current_progress: 0.0,
            iteration: 0,
            initialized: false,
            completed_fired: false,
            timing_parent: None,
            in_time_manager: false,
            is_new: false,
            suspended: false,
            manual_target: None,
            manual_target_property: None,
            target: None,
            target_property: None,
            children: Vec::new(),
            key_frames: Vec::new(),
            storyboard: StoryboardState::default(),
            animation: AnimationState::default(),
            dynamic: None,
            pending_theme_change: false,
        }
    }
}

/// Runs `f` on `timeline`'s state, releasing the borrow before returning. Panics if the object
/// is not a timeline created by this crate (a framework invariant, never app input).
pub(crate) fn with_state<R>(
    timeline: &DependencyObject,
    f: impl FnOnce(&mut TimelineState) -> R,
) -> R {
    timeline
        .class_data_mut::<TimelineState, R>(f)
        .expect("object is a uno-anim timeline")
}

/// Whether `object` is a timeline created by this crate.
pub fn is_timeline(object: &DependencyObject) -> bool {
    object.class_data::<TimelineState, ()>(|_| ()).is_some()
}

pub(crate) fn kind(timeline: &DependencyObject) -> TimelineKind {
    with_state(timeline, |s| s.kind)
}

pub(crate) fn clock_state(timeline: &DependencyObject) -> ClockState {
    with_state(timeline, |s| s.clock_state)
}

pub(crate) fn timing_parent(timeline: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_state(timeline, |s| {
        s.timing_parent.as_ref().and_then(Weak::upgrade)
    })
}

/// `CTimeline::GetRootTimingParent`: the outermost timeline of the timing tree (may be itself).
pub(crate) fn root_timing_parent(timeline: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let mut current = timeline.clone();
    while let Some(parent) = timing_parent(&current) {
        current = parent;
    }
    current
}

/// `CTimeline::IsInActiveState` (overridden by `CStoryboard` to exclude a paused storyboard).
pub(crate) fn is_in_active_state(timeline: &DependencyObject) -> bool {
    with_state(timeline, |s| {
        let active = matches!(s.clock_state, ClockState::Active | ClockState::NotStarted);
        match s.kind {
            TimelineKind::Storyboard => !s.storyboard.is_paused && active,
            _ => active,
        }
    })
}

/// `CTimeline::IsInStoppedState` (overridden by `CStoryboard` to require `m_fIsStopped`).
pub(crate) fn is_in_stopped_state(timeline: &DependencyObject) -> bool {
    with_state(timeline, |s| {
        let stopped = matches!(s.clock_state, ClockState::Stopped | ClockState::NotStarted);
        match s.kind {
            TimelineKind::Storyboard => s.storyboard.is_stopped && stopped,
            _ => stopped,
        }
    })
}

/// `CTimeline::CanBeModified`: true unless the root storyboard is running.
pub(crate) fn can_be_modified(timeline: &Strong<DependencyObject>) -> bool {
    is_in_stopped_state(&root_timing_parent(timeline))
}

// ---- Timeline properties -------------------------------------------------------------------

/// `Timeline.BeginTime` in seconds; a null `BeginTime` begins immediately (`m_pBeginTime` null).
pub(crate) fn begin_time(timeline: &DependencyObject) -> f64 {
    match timeline.get_value(PropertyIndex(PROP_TIMELINE_BEGINTIME)) {
        Value::Struct(StructValue::TimeSpan(ticks)) => ticks as f64 / TICKS_PER_SECOND,
        _ => 0.0,
    }
}

/// `Timeline.Duration` (default `Automatic`).
pub(crate) fn duration(timeline: &DependencyObject) -> Duration {
    match timeline.get_value(PropertyIndex(PROP_TIMELINE_DURATION)) {
        Value::Struct(StructValue::Duration(d)) => d,
        _ => Duration::Automatic,
    }
}

/// A `Duration`'s TimeSpan in seconds (`DurationVO::GetTimeSpanInSec`).
pub(crate) fn duration_seconds(duration: Duration) -> f64 {
    match duration {
        Duration::TimeSpan(ticks) => ticks as f64 / TICKS_PER_SECOND,
        _ => 0.0,
    }
}

/// `DurationVOHelper::IsZeroLength`.
pub(crate) fn duration_is_zero_length(duration: Duration) -> bool {
    matches!(duration, Duration::TimeSpan(0))
}

/// `Timeline.RepeatBehavior` (default `Count` 1).
pub(crate) fn repeat_behavior(timeline: &DependencyObject) -> RepeatBehavior {
    match timeline.get_value(PropertyIndex(PROP_TIMELINE_REPEATBEHAVIOR)) {
        Value::Struct(StructValue::RepeatBehavior(r)) => r,
        _ => RepeatBehavior::Count(1.0),
    }
}

/// `RepeatBehaviorVOHelper::IsZeroLength`.
pub(crate) fn repeat_is_zero_length(repeat: RepeatBehavior) -> bool {
    match repeat {
        RepeatBehavior::Count(c) => c as f32 == 0.0,
        RepeatBehavior::Duration(ticks) => ticks == 0,
        RepeatBehavior::Forever => false,
    }
}

/// `Timeline.SpeedRatio` (`m_rSpeedRatio`, an `XFLOAT`).
pub(crate) fn speed_ratio(timeline: &DependencyObject) -> f32 {
    match timeline.get_value(PropertyIndex(PROP_TIMELINE_SPEEDRATIO)) {
        Value::F64(v) => v as f32,
        _ => 1.0,
    }
}

/// `Timeline.AutoReverse`.
pub(crate) fn auto_reverse(timeline: &DependencyObject) -> bool {
    matches!(
        timeline.get_value(PropertyIndex(PROP_TIMELINE_AUTOREVERSE)),
        Value::Bool(true)
    )
}

/// Whether `Timeline.FillBehavior` is `HoldEnd`.
pub(crate) fn fill_behavior_holds_end(timeline: &DependencyObject) -> bool {
    match timeline.get_value(PropertyIndex(PROP_TIMELINE_FILLBEHAVIOR)) {
        Value::Enum(v) => v == FILL_BEHAVIOR_HOLD_END,
        _ => true,
    }
}

/// `CTimeline::SetValue` validation: `SpeedRatio <= 0` is `E_INVALIDARG` (the class
/// `validate_set` hook shared by every timeline vtable).
pub(crate) fn validate_set(
    _timeline: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    if property.0 == PROP_TIMELINE_SPEEDRATIO
        && let Value::F64(v) = value
        && (*v as f32) <= 0.0
    {
        return Err(PropertyError::InvalidValue);
    }
    Ok(())
}

// ---- Durations -----------------------------------------------------------------------------

/// `GetNaturalDuration` (virtual): the duration when `Duration` is not a TimeSpan.
pub(crate) fn natural_duration(timeline: &Strong<DependencyObject>) -> (DurationType, f32) {
    match kind(timeline) {
        kind if kind.is_group() => parallel_timeline::natural_duration(timeline),
        _ => animation::natural_duration(timeline),
    }
}

/// `CTimeline::GetDurationWithProperties`: the natural duration extended by AutoReverse and
/// RepeatBehavior and adjusted by SpeedRatio and BeginTime (used by a parent's natural duration).
pub(crate) fn duration_with_properties(timeline: &Strong<DependencyObject>) -> (DurationType, f32) {
    let (mut duration_type, mut duration) = natural_duration(timeline);
    if duration_type == DurationType::TimeSpan {
        if auto_reverse(timeline) {
            duration *= 2.0;
        }
        let loops_infinitely = match repeat_behavior(timeline) {
            RepeatBehavior::Forever => true,
            RepeatBehavior::Duration(ticks) => {
                duration = (ticks as f64 / TICKS_PER_SECOND) as f32;
                false
            }
            RepeatBehavior::Count(count) => {
                duration *= count as f32;
                false
            }
        };
        if loops_infinitely {
            duration_type = DurationType::Forever;
        } else {
            let speed = speed_ratio(timeline);
            if speed != 1.0 {
                duration /= speed;
            }
            duration += begin_time(timeline) as f32;
        }
    }
    (duration_type, duration)
}

/// `CTimeline::ComputeEffectiveDuration`: the length of the active period (`None` = forever).
pub(crate) fn compute_effective_duration(
    timeline: &DependencyObject,
    duration_type: DurationType,
    duration_value: f32,
    applied_speed_ratio: f32,
) -> Option<f64> {
    let repeat = repeat_behavior(timeline);
    let mut repeat_count: f32 = 1.0;
    let mut limiting_time = f64::MAX;
    match repeat {
        RepeatBehavior::Duration(ticks) => limiting_time = ticks as f64 / TICKS_PER_SECOND,
        // Forever and Count read the count field; Forever's count is the default 1.0.
        RepeatBehavior::Count(count) => repeat_count *= count as f32,
        RepeatBehavior::Forever => {}
    }
    if (duration_type == DurationType::TimeSpan && duration_value <= 0.0) || repeat_count <= 0.0 {
        return Some(0.0);
    }
    if repeat == RepeatBehavior::Forever
        || (duration_type == DurationType::Forever && matches!(repeat, RepeatBehavior::Count(_)))
    {
        return None;
    }
    if duration_type == DurationType::Forever {
        return Some(match repeat {
            RepeatBehavior::Duration(_) => limiting_time,
            _ => f64::from(repeat_count / applied_speed_ratio),
        });
    }
    let mut scaling = match repeat {
        RepeatBehavior::Duration(_) => limiting_time / f64::from(applied_speed_ratio),
        _ => f64::from(repeat_count / applied_speed_ratio),
    };
    if auto_reverse(timeline) {
        scaling *= 2.0;
    }
    Some((scaling * f64::from(duration_value)).min(limiting_time))
}

/// `CTimeline::ComputeExpirationTime`: begin time plus the effective duration.
pub(crate) fn compute_expiration_time(
    timeline: &DependencyObject,
    begin_time: f64,
    duration_type: DurationType,
    duration_value: f32,
    applied_speed_ratio: f32,
) -> Option<f64> {
    compute_effective_duration(timeline, duration_type, duration_value, applied_speed_ratio)
        .map(|effective| begin_time + effective)
}

/// Whether `timeline` has no expiration time. `duration_with_properties` is not the same: it
/// says Forever for an empty repeating group and for a RepeatBehavior duration around an endless
/// child, and both of those end.
pub(crate) fn never_ends(timeline: &Strong<DependencyObject>) -> bool {
    let (duration_type, duration_value) = natural_duration(timeline);
    compute_effective_duration(timeline, duration_type, duration_value, speed_ratio(timeline)).is_none()
}

/// `CTimeline::IsExpired`, with the seek tolerance.
pub(crate) fn is_expired(expiration: Option<f64>, parent_time: f64) -> bool {
    expiration.is_some_and(|e| e <= parent_time + time_tolerance())
}

// ---- The state machine ---------------------------------------------------------------------

/// `CTimeline::ComputeState`: compounds the speed ratio and runs the per-kind state step.
pub(crate) fn compute_state(timeline: &Strong<DependencyObject>, parent: &ComputeStateParams) {
    let mut mine = *parent;
    mine.speed_ratio *= speed_ratio(timeline);
    match kind(timeline) {
        TimelineKind::Storyboard => storyboard::compute_state_impl(timeline, parent, &mut mine),
        TimelineKind::Dynamic => parallel_timeline::compute_state_impl(timeline, parent, &mut mine),
        _ => compute_state_impl(timeline, parent, &mut mine),
    }
    // `CTimeline::ComputeState` ends with `m_hasPendingThemeChange = FALSE` (Timeline.cpp:178).
    with_state(timeline, |s| s.pending_theme_change = false);
}

/// Whether a theme change is waiting for this timeline's next tick (`HasPendingThemeChange`).
pub(crate) fn has_pending_theme_change(timeline: &DependencyObject) -> bool {
    with_state(timeline, |s| s.pending_theme_change)
}

/// `CTimeline::RequestTickForPendingThemeChange` (Timeline.cpp:654-700): marks the timing path
/// up to the top-level timeline, enrolls the top-level timeline in the time manager (a filling
/// storyboard has left it) and requests an immediate frame, so the next tick re-writes the
/// animations' values with their re-resolved theme values.
pub(crate) fn request_tick_for_pending_theme_change(timeline: &Strong<DependencyObject>) {
    with_state(timeline, |s| s.pending_theme_change = true);
    match timing_parent(timeline) {
        Some(parent) => request_tick_for_pending_theme_change(&parent),
        None => {
            crate::time_manager::add_timeline(timeline);
            crate::time_manager::request_additional_frame(0.0);
        }
    }
}

/// `CTimeline::ComputeStateImpl`: clock state, local progress, then the per-kind update.
pub(crate) fn compute_state_impl(
    timeline: &Strong<DependencyObject>,
    parent: &ComputeStateParams,
    mine: &mut ComputeStateParams,
) {
    let begin = begin_time(timeline);
    with_state(timeline, |s| {
        s.clock_state = ClockState::NotStarted;
        s.iteration = 0;
    });
    let (duration_type, duration_value) = natural_duration(timeline);
    let expiration = compute_expiration_time(
        timeline,
        begin,
        duration_type,
        duration_value,
        speed_ratio(timeline),
    );
    let mut clamped = *parent;
    let should_compute_progress =
        compute_current_clock_state(timeline, &mut clamped, begin, expiration);
    let mut is_locally_reversed = false;
    if should_compute_progress {
        is_locally_reversed = compute_local_progress_and_time(
            timeline,
            begin,
            clamped.time,
            duration_type,
            duration_value,
            expiration,
        );
        with_state(timeline, |s| s.initialized = true); // InitializeIteration
    }
    mine.is_reversed = parent.is_reversed ^ is_locally_reversed;
    update_animation(
        timeline,
        parent,
        mine,
        begin,
        duration_type,
        duration_value,
        expiration,
    );
}

/// `CTimeline::ComputeCurrentClockState`: NotStarted / Active / Filling / Stopped. Clamps the
/// parent time to the expiration time when filling. Returns whether progress should be
/// computed.
fn compute_current_clock_state(
    timeline: &DependencyObject,
    clamped: &mut ComputeStateParams,
    begin: f64,
    expiration: Option<f64>,
) -> bool {
    if !clamped.has_time || clamped.time < begin {
        with_state(timeline, |s| {
            s.clock_state = ClockState::NotStarted;
            s.current_progress = 0.0;
        });
        return false;
    }
    if is_expired(expiration, clamped.time) {
        let holds = fill_behavior_holds_end(timeline);
        with_state(timeline, |s| {
            if holds {
                s.clock_state = ClockState::Filling;
                s.current_time = expiration.unwrap_or(0.0);
                clamped.time = s.current_time;
            } else {
                s.clock_state = ClockState::Stopped;
            }
        });
    } else {
        with_state(timeline, |s| s.clock_state = ClockState::Active);
    }
    true
}

/// `CTimeline::ComputeLocalProgressAndTime`: iteration, progress (with the end-of-cycle hold and
/// AutoReverse inversion) and the time reported to children. Returns whether the timeline is
/// in a reversed segment.
fn compute_local_progress_and_time(
    timeline: &DependencyObject,
    begin: f64,
    parent_time: f64,
    duration_type: DurationType,
    duration_value: f32,
    expiration: Option<f64>,
) -> bool {
    let speed = speed_ratio(timeline);
    let reverses = auto_reverse(timeline);
    let expired = is_expired(expiration, parent_time);
    with_state(timeline, |s| {
        let mut in_reverse = false;
        s.current_time = (parent_time - begin) * f64::from(speed);
        if duration_type == DurationType::TimeSpan {
            if duration_value <= 0.0 {
                // Zero-duration animations hold the end value.
                s.current_time = 0.0;
                s.current_progress = 1.0;
            } else {
                let iterations = (s.current_time / f64::from(duration_value)) as f32;
                s.iteration = iterations.floor() as i32;
                s.current_progress = iterations - s.iteration as f32;
                // Near a cycle boundary at expiry, hold the end (or, mid AutoReverse, the start).
                if ((iterations >= 1.0 && s.current_progress <= 0.001)
                    || s.current_progress >= 0.999)
                    && expired
                {
                    s.current_progress = if reverses && s.iteration % 2 == 0 {
                        0.0
                    } else {
                        1.0
                    };
                }
                if reverses && s.iteration % 2 == 1 {
                    s.current_progress = 1.0 - s.current_progress;
                    in_reverse = true;
                }
                s.current_time = f64::from(s.current_progress * duration_value);
            }
        } else {
            s.current_progress = 0.0;
        }
        in_reverse
    })
}

/// `UpdateAnimation` (virtual): writes values, fires Completed and schedules the next frame.
fn update_animation(
    timeline: &Strong<DependencyObject>,
    parent: &ComputeStateParams,
    mine: &ComputeStateParams,
    begin: f64,
    duration_type: DurationType,
    duration_value: f32,
    expiration: Option<f64>,
) {
    match kind(timeline) {
        kind if kind.is_group() => parallel_timeline::update_animation(
            timeline,
            parent,
            mine,
            begin,
            duration_type,
            duration_value,
            expiration,
        ),
        _ => animation::update_animation(
            timeline,
            parent,
            mine,
            begin,
            duration_type,
            duration_value,
            expiration,
        ),
    }
}

/// `CTimeline::RequestTickToActivePeriodBegin`: schedule a frame for the begin time when the
/// parent runs forwards.
pub(crate) fn request_tick_to_active_period_begin(
    parent: &ComputeStateParams,
    mine: &ComputeStateParams,
    begin: f64,
) {
    if parent.has_time && !parent.is_reversed {
        time_manager::request_additional_frame(
            ((begin - parent.time) * 1000.0 / f64::from(mine.speed_ratio)).ceil(),
        );
    }
}

/// `CTimeline::RequestTickToActivePeriodEnd`: schedule a frame for the expiration time when the
/// parent runs in reverse.
pub(crate) fn request_tick_to_active_period_end(
    parent: &ComputeStateParams,
    mine: &ComputeStateParams,
    expiration: Option<f64>,
) {
    if parent.is_reversed
        && let Some(expiration) = expiration
    {
        time_manager::request_additional_frame(
            ((parent.time - expiration) * 1000.0 / f64::from(mine.speed_ratio)).ceil(),
        );
    }
}

/// `FinalizeIteration` (virtual): ends the iteration, clearing animated values.
pub(crate) fn finalize_iteration(timeline: &Strong<DependencyObject>) {
    match kind(timeline) {
        TimelineKind::Storyboard => parallel_timeline::finalize_iteration(timeline),
        TimelineKind::Dynamic => dynamic_timeline::finalize_iteration(timeline),
        _ => animation::finalize_iteration(timeline),
    }
}

/// `CTimeline::FinalizeIteration`.
pub(crate) fn finalize_iteration_base(timeline: &DependencyObject) {
    with_state(timeline, |s| {
        s.initialized = false;
        s.current_time = 0.0;
    });
}

// ---- Completed -----------------------------------------------------------------------------

thread_local! {
    /// Timelines whose Completed event is due. WinUI's `CEventManager::Raise` queues the event
    /// and raises it after the tick, so handlers observe every value written this frame and
    /// never re-enter the timing walk (T-04-10).
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static PENDING_COMPLETED: ManuallyDrop<RefCell<Vec<Strong<DependencyObject>>>> = const { ManuallyDrop::new(RefCell::new(Vec::new())) };
}

/// `FireCompletedEvent` (virtual).
pub(crate) fn fire_completed_event(timeline: &Strong<DependencyObject>) {
    match kind(timeline) {
        kind if kind.is_group() => parallel_timeline::fire_completed_event(timeline),
        _ => animation::fire_completed_event(timeline),
    }
}

/// `CTimeline::FireCompletedEvent`: marks the event fired and queues it.
pub(crate) fn fire_completed_event_base(timeline: &Strong<DependencyObject>) {
    with_state(timeline, |s| s.completed_fired = true);
    PENDING_COMPLETED.with(|p| p.borrow_mut().push(timeline.clone()));
}

pub(crate) fn completed_event_fired(timeline: &DependencyObject) -> bool {
    with_state(timeline, |s| s.completed_fired)
}

/// Whether a Completed event is queued.
pub(crate) fn has_pending_completed() -> bool {
    PENDING_COMPLETED.with(|p| !p.borrow().is_empty())
}

/// Takes the timelines whose Completed event is queued.
pub(crate) fn take_pending_completed() -> Vec<Strong<DependencyObject>> {
    PENDING_COMPLETED.with(|it| it.take())
}

/// Raises every queued Completed event. The queue is taken first, so a handler that begins or
/// stops a storyboard never re-enters a borrow.
pub(crate) fn raise_pending_completed() {
    for timeline in take_pending_completed() {
        let mut args = RoutedEventArgs::new();
        events::raise_direct_event(&timeline, EventIndex(EVENT_TIMELINE_COMPLETED), &mut args);
    }
}

/// Registers a `Timeline.Completed` handler (`CTimeline::AddEventListener`). The handler runs
/// once per completed run, after the tick that completed it; it does not run on `Stop`.
pub fn register_completed_callback(
    timeline: &Strong<DependencyObject>,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    events::add_handler_record(
        timeline,
        EventIndex(EVENT_TIMELINE_COMPLETED),
        handler,
        ctx,
        release,
        false,
    )
}

/// Removes a handler registered by [`register_completed_callback`].
pub fn unregister_completed_callback(timeline: &DependencyObject, token: HandlerToken) {
    events::remove_handler_record(timeline, token);
}
