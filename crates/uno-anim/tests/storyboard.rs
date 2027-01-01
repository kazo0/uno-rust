//! Storyboard timing on the fake clock (ANIM-01, success criterion 3): code-built storyboards
//! driven only by `time_manager::tick(now_ns)`, writing at animation precedence.
//!
//! Upstream behaviour: winui@14364e6c `Timeline.cpp`, `storyboard.cpp`, `timemgr.cpp`,
//! `animation.cpp`. Ported Uno tests (`when_*`) come from
//! uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_Storyboard.cs;
//! their trees are built in code and `WaitFor` becomes explicit fake-clock ticks.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_anim::StoryboardError;
use uno_anim::time_manager::{self, tick, tick_new_timelines};
use uno_anim::{ClockState, DoubleAnimation, Storyboard, register_completed_callback};
use uno_base::Strong;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_DOUBLEANIMATION_BY, PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION, PROP_DOUBLEANIMATION_FROM,
    PROP_DOUBLEANIMATION_TO, PROP_TIMELINE_AUTOREVERSE, PROP_TIMELINE_BEGINTIME,
    PROP_TIMELINE_DURATION, PROP_TIMELINE_FILLBEHAVIOR, PROP_TIMELINE_REPEATBEHAVIOR,
    PROP_TIMELINE_SPEEDRATIO, TYPE_DEPENDENCYOBJECT, VALUE_KIND_F64,
};
use uno_props::diagnostics::{self, DiagnosticKind};
use uno_props::{
    ClassVTable, DependencyObject, DependencyProperty, LocalValue, PropertyChange, PropertyMetadata,
    RoutedEventArgs, StructValue, Value, namescope,
};
use uno_types::{Duration, RepeatBehavior};

static TARGET_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

thread_local! {
    static TYPE_COUNTER: Cell<u32> = const { Cell::new(0) };
    static COMPLETED: Cell<u32> = const { Cell::new(0) };
}

const MS: u64 = 1_000_000;

/// A fresh dependency-object type with one `double` property `Value` (default 0).
fn target() -> (Strong<DependencyObject>, PropertyIndex) {
    let n = TYPE_COUNTER.with(|c| {
        c.set(c.get() + 1);
        c.get()
    });
    let ty = register_type(
        &format!("Uno.Anim.Tests.Target{n}"),
        TypeIndex(TYPE_DEPENDENCYOBJECT),
    )
    .expect("unique type");
    let property = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_F64,
        PropertyMetadata {
            default: Value::F64(0.0),
            ..PropertyMetadata::default()
        },
        0,
    )
    .expect("register Value");
    (DependencyObject::with_type(ty, &TARGET_VTABLE), property)
}

fn value(object: &DependencyObject, property: PropertyIndex) -> f64 {
    match object.get_value(property) {
        Value::F64(v) => v,
        other => panic!("expected a double, got {other:?}"),
    }
}

fn set(object: &DependencyObject, property: u32, value: Value) {
    object
        .set_value(PropertyIndex(property), value)
        .expect("set property");
}

fn duration_ms(ms: i64) -> Value {
    Value::Struct(StructValue::Duration(Duration::TimeSpan(ms * 10_000)))
}

/// A `DoubleAnimation` From/To over `ms` on `target.Value`. The custom property is dependent,
/// so the animation opts in (`EnableDependentAnimation`).
fn animation_for(
    object: &Strong<DependencyObject>,
    from: f64,
    to: f64,
    ms: i64,
) -> Strong<DependencyObject> {
    let animation = DoubleAnimation::create();
    set(&animation, PROP_DOUBLEANIMATION_FROM, Value::F64(from));
    set(&animation, PROP_DOUBLEANIMATION_TO, Value::F64(to));
    set(&animation, PROP_TIMELINE_DURATION, duration_ms(ms));
    set(
        &animation,
        PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION,
        Value::Bool(true),
    );
    Storyboard::set_target(&animation, object).expect("set target");
    Storyboard::set_target_property(&animation, "Value").expect("set target property");
    animation
}

/// [`animation_for`] in its own storyboard.
fn storyboard_for(
    object: &Strong<DependencyObject>,
    from: f64,
    to: f64,
    ms: i64,
) -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let animation = animation_for(object, from, to, ms);
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("add child");
    (storyboard, animation)
}

extern "C" fn count_completed(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    COMPLETED.with(|c| c.set(c.get() + 1));
}

fn completed_count() -> u32 {
    COMPLETED.with(Cell::get)
}

#[test]
fn tracer_double_animation_moves_value_at_animation_precedence() {
    let (object, property) = target();
    object.set_value(property, Value::F64(3.0)).unwrap();
    let (storyboard, _) = storyboard_for(&object, 0.0, 10.0, 1000);
    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    assert_eq!(value(&object, property), 0.0);
    tick(500 * MS);
    assert_eq!(value(&object, property), 5.0);
    assert!(object.is_animated(property));
    // The local (base) value is untouched underneath the animated value.
    assert_eq!(
        object.read_local_value(property),
        LocalValue::Value(Value::F64(3.0))
    );
    assert_eq!(object.get_animation_base_value(property), Value::F64(3.0));
}

#[test]
fn stop_restores_base_value() {
    let (object, property) = target();
    object.set_value(property, Value::F64(3.0)).unwrap();
    let (storyboard, _) = storyboard_for(&object, 0.0, 10.0, 1000);
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(400 * MS);
    assert_eq!(value(&object, property), 4.0);
    Storyboard::stop(&storyboard).unwrap();
    assert_eq!(value(&object, property), 3.0);
    assert!(!object.is_animated(property));
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Stopped
    );
    assert!(!time_manager::has_active_timelines());
}

#[test]
fn fill_behavior_stop_restores_base_value_at_end() {
    let (object, property) = target();
    object.set_value(property, Value::F64(3.0)).unwrap();
    let (storyboard, animation) = storyboard_for(&object, 0.0, 10.0, 1000);
    set(&animation, PROP_TIMELINE_FILLBEHAVIOR, Value::Enum(1));
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(900 * MS);
    assert_eq!(value(&object, property), 9.0);
    tick(1000 * MS);
    assert_eq!(value(&object, property), 3.0);
    assert!(!object.is_animated(property));
}

#[test]
fn fill_behavior_hold_end_keeps_end_value() {
    let (object, property) = target();
    let (storyboard, _) = storyboard_for(&object, 0.0, 10.0, 1000);
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(1500 * MS);
    assert_eq!(value(&object, property), 10.0);
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Filling
    );
    // A filling storyboard leaves the time manager but keeps its value until Stop.
    assert!(!time_manager::has_active_timelines());
    tick(2000 * MS);
    assert_eq!(value(&object, property), 10.0);
    Storyboard::stop(&storyboard).unwrap();
    assert_eq!(value(&object, property), 0.0);
}

#[test]
fn completed_fires_once_per_run_and_not_on_stop() {
    let (object, _) = target();
    let (storyboard, _) = storyboard_for(&object, 0.0, 10.0, 1000);
    register_completed_callback(&storyboard, count_completed, std::ptr::null_mut(), None);
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(500 * MS);
    assert_eq!(completed_count(), 0);
    tick(1000 * MS);
    assert_eq!(completed_count(), 1);
    tick(1100 * MS);
    assert_eq!(completed_count(), 1);
    Storyboard::begin(&storyboard).unwrap();
    tick(1200 * MS);
    Storyboard::stop(&storyboard).unwrap();
    tick(3000 * MS);
    assert_eq!(completed_count(), 1);
}

#[test]
fn begin_requests_a_frame_and_idle_tree_requests_none() {
    let (object, _) = target();
    let (storyboard, _) = storyboard_for(&object, 0.0, 10.0, 1000);
    Storyboard::begin(&storyboard).unwrap();
    assert_eq!(time_manager::next_tick_ns(), Some(0));
    tick(0);
    // A running From/To animation asks for the next frame.
    assert_eq!(time_manager::next_tick_ns(), Some(0));
    tick(1000 * MS);
    tick(1016 * MS);
    assert_eq!(time_manager::next_tick_ns(), None);
}

fn time_span_ms(ms: i64) -> Value {
    Value::Struct(StructValue::TimeSpan(ms * 10_000))
}

/// A "To" animation (null From) from the current value to `to` over one second.
fn to_storyboard(
    object: &Strong<DependencyObject>,
    to: f64,
) -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let (storyboard, animation) = storyboard_for(object, 0.0, to, 1000);
    set(&animation, PROP_DOUBLEANIMATION_FROM, Value::Null);
    (storyboard, animation)
}

#[test]
fn begin_time_delays_start_and_schedules_its_deadline() {
    let (object, property) = target();
    let (storyboard, animation) = storyboard_for(&object, 0.0, 10.0, 1000);
    set(&animation, PROP_TIMELINE_BEGINTIME, time_span_ms(500));
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    // Not started: nothing is written, and the next frame is the begin time, not "now".
    assert!(!object.is_animated(property));
    assert_eq!(time_manager::next_tick_ns(), Some(500 * MS));
    tick(250 * MS);
    assert!(!object.is_animated(property));
    assert_eq!(value(&object, property), 0.0);
    tick(500 * MS);
    assert!(object.is_animated(property));
    tick(1000 * MS);
    assert_eq!(value(&object, property), 5.0);
    tick(1500 * MS);
    assert_eq!(value(&object, property), 10.0);
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Filling
    );
}

#[test]
fn begin_time_null_starts_immediately() {
    let (object, property) = target();
    let (storyboard, animation) = storyboard_for(&object, 0.0, 10.0, 1000);
    set(&animation, PROP_TIMELINE_BEGINTIME, Value::Null);
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(500 * MS);
    assert_eq!(value(&object, property), 5.0);
}

#[test]
fn auto_reverse_returns_to_start_then_holds() {
    let (object, property) = target();
    let (storyboard, animation) = storyboard_for(&object, 0.0, 10.0, 1000);
    set(&animation, PROP_TIMELINE_AUTOREVERSE, Value::Bool(true));
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(500 * MS);
    assert_eq!(value(&object, property), 5.0);
    tick(1000 * MS);
    assert_eq!(value(&object, property), 10.0);
    tick(1500 * MS);
    assert_eq!(value(&object, property), 5.0);
    tick(2000 * MS);
    assert_eq!(value(&object, property), 0.0);
    assert!(object.is_animated(property));
    tick(2500 * MS);
    assert_eq!(value(&object, property), 0.0);
}

#[test]
fn auto_reverse_with_fill_behavior_stop_clears_at_end() {
    let (object, property) = target();
    object.set_value(property, Value::F64(7.0)).unwrap();
    let (storyboard, animation) = storyboard_for(&object, 0.0, 10.0, 1000);
    set(&animation, PROP_TIMELINE_AUTOREVERSE, Value::Bool(true));
    set(&animation, PROP_TIMELINE_FILLBEHAVIOR, Value::Enum(1));
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(1500 * MS);
    assert_eq!(value(&object, property), 5.0);
    tick(2000 * MS);
    assert_eq!(value(&object, property), 7.0);
    assert!(!object.is_animated(property));
}

#[test]
fn repeat_behavior_count_runs_twice_then_completes() {
    let (object, property) = target();
    let (storyboard, animation) = storyboard_for(&object, 0.0, 10.0, 1000);
    set(
        &animation,
        PROP_TIMELINE_REPEATBEHAVIOR,
        Value::Struct(StructValue::RepeatBehavior(RepeatBehavior::Count(2.0))),
    );
    register_completed_callback(&storyboard, count_completed, std::ptr::null_mut(), None);
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(1000 * MS);
    assert_eq!(value(&object, property), 0.0);
    assert_eq!(completed_count(), 0);
    tick(1500 * MS);
    assert_eq!(value(&object, property), 5.0);
    tick(2000 * MS);
    assert_eq!(value(&object, property), 10.0);
    assert_eq!(completed_count(), 1);
}

#[test]
fn repeat_behavior_duration_clips_the_active_period() {
    let (object, property) = target();
    let (storyboard, animation) = storyboard_for(&object, 0.0, 10.0, 1000);
    set(
        &animation,
        PROP_TIMELINE_REPEATBEHAVIOR,
        Value::Struct(StructValue::RepeatBehavior(RepeatBehavior::Duration(
            2_500 * 10_000,
        ))),
    );
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(2250 * MS);
    assert_eq!(value(&object, property), 2.5);
    tick(3000 * MS);
    assert_eq!(value(&object, property), 5.0);
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Filling
    );
}

#[test]
fn repeat_behavior_forever_never_completes_and_keeps_requesting_frames() {
    let (object, property) = target();
    let (storyboard, animation) = storyboard_for(&object, 0.0, 10.0, 1000);
    set(
        &animation,
        PROP_TIMELINE_REPEATBEHAVIOR,
        Value::Struct(StructValue::RepeatBehavior(RepeatBehavior::Forever)),
    );
    register_completed_callback(&storyboard, count_completed, std::ptr::null_mut(), None);
    Storyboard::begin(&storyboard).unwrap();
    for frame in 0..=200u64 {
        tick(frame * 50 * MS);
        // One tick per host frame: the core never loops; it only asks for the next frame.
        assert_eq!(time_manager::next_tick_ns(), Some(0));
    }
    assert_eq!(value(&object, property), 0.0);
    tick(10_250 * MS);
    assert_eq!(value(&object, property), 2.5);
    assert_eq!(completed_count(), 0);
    assert!(time_manager::has_active_timelines());
    Storyboard::stop(&storyboard).unwrap();
    assert!(!time_manager::has_active_timelines());
}

#[test]
fn speed_ratio_two_completes_in_half_the_time() {
    let (object, property) = target();
    let (storyboard, animation) = storyboard_for(&object, 0.0, 10.0, 1000);
    set(&animation, PROP_TIMELINE_SPEEDRATIO, Value::F64(2.0));
    register_completed_callback(&storyboard, count_completed, std::ptr::null_mut(), None);
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(250 * MS);
    assert_eq!(value(&object, property), 5.0);
    tick(500 * MS);
    assert_eq!(value(&object, property), 10.0);
    assert_eq!(completed_count(), 1);
}

#[test]
fn speed_ratio_zero_is_refused() {
    let animation = DoubleAnimation::create();
    assert!(
        animation
            .set_value(PropertyIndex(PROP_TIMELINE_SPEEDRATIO), Value::F64(0.0))
            .is_err()
    );
}

#[test]
fn pause_freezes_and_resume_continues_from_the_paused_time() {
    let (object, property) = target();
    let (storyboard, _) = storyboard_for(&object, 0.0, 10.0, 1000);
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(300 * MS);
    assert_eq!(value(&object, property), 3.0);
    Storyboard::pause(&storyboard).unwrap();
    assert!(Storyboard::is_paused(&storyboard));
    tick(800 * MS);
    assert_eq!(value(&object, property), 3.0);
    // A paused storyboard stays in the time manager but asks for no frames.
    assert!(time_manager::has_active_timelines());
    assert_eq!(time_manager::next_tick_ns(), None);
    Storyboard::resume(&storyboard).unwrap();
    // The resume takes effect on the next tick: the clock continues from 300 ms.
    tick(900 * MS);
    assert_eq!(value(&object, property), 3.0);
    tick(1000 * MS);
    assert_eq!(value(&object, property), 4.0);
}

#[test]
fn seek_jumps_progress_on_the_next_tick() {
    let (object, property) = target();
    let (storyboard, _) = storyboard_for(&object, 0.0, 10.0, 1000);
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    Storyboard::seek(&storyboard, 700 * 10_000).unwrap();
    tick(100 * MS);
    assert_eq!(value(&object, property), 7.0);
    tick(200 * MS);
    assert_eq!(value(&object, property), 8.0);
    assert_eq!(Storyboard::get_current_time(&storyboard), 800 * 10_000);
}

#[test]
fn seek_on_a_stopped_storyboard_is_ignored() {
    let (object, property) = target();
    let (storyboard, _) = storyboard_for(&object, 0.0, 10.0, 1000);
    Storyboard::seek(&storyboard, 700 * 10_000).unwrap();
    tick(100 * MS);
    assert!(!object.is_animated(property));
    assert!(!time_manager::has_active_timelines());
}

#[test]
fn seek_aligned_to_last_tick_applies_immediately() {
    let (object, property) = target();
    let (storyboard, _) = storyboard_for(&object, 0.0, 10.0, 1000);
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(100 * MS);
    assert_eq!(value(&object, property), 1.0);
    Storyboard::seek_aligned_to_last_tick(&storyboard, 700 * 10_000).unwrap();
    // Snapped to the last tick: the value changes before any new frame.
    assert_eq!(value(&object, property), 7.0);
    // The seek is re-armed, so the next tick resumes from 700 ms rather than jumping ahead.
    tick(200 * MS);
    assert_eq!(value(&object, property), 7.0);
    tick(300 * MS);
    assert_eq!(value(&object, property), 8.0);
}

#[test]
fn skip_to_fill_jumps_to_the_end_and_completes() {
    let (object, property) = target();
    let (storyboard, _) = storyboard_for(&object, 0.0, 10.0, 1000);
    register_completed_callback(&storyboard, count_completed, std::ptr::null_mut(), None);
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    Storyboard::skip_to_fill(&storyboard).unwrap();
    assert_eq!(value(&object, property), 10.0);
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Filling
    );
    // Completed is raised after the next tick, like WinUI's queued event.
    assert_eq!(time_manager::next_tick_ns(), Some(0));
    tick(16 * MS);
    assert_eq!(completed_count(), 1);
    assert_eq!(value(&object, property), 10.0);
}

#[test]
fn handoff_takes_base_value_from_the_running_animation() {
    let (object, property) = target();
    let (first, _) = to_storyboard(&object, 10.0);
    Storyboard::begin(&first).unwrap();
    tick(0);
    tick(400 * MS);
    assert_eq!(value(&object, property), 4.0);
    let (second, _) = to_storyboard(&object, 20.0);
    Storyboard::begin(&second).unwrap();
    tick(400 * MS);
    // The new animation starts from the old one's current value.
    assert_eq!(value(&object, property), 4.0);
    tick(900 * MS);
    assert_eq!(value(&object, property), 12.0);
    // The old animation no longer writes, even when it ends.
    tick(1000 * MS);
    assert_eq!(value(&object, property), f64::from(13.6f32));
    Storyboard::stop(&first).unwrap();
    assert_eq!(value(&object, property), f64::from(13.6f32));
    tick(1400 * MS);
    assert_eq!(value(&object, property), 20.0);
    // Stopping the new animation restores the base value from before either ran.
    Storyboard::stop(&second).unwrap();
    assert_eq!(value(&object, property), 0.0);
}

#[test]
fn handoff_within_one_storyboard_is_refused() {
    let (object, _) = target();
    let (storyboard, _) = storyboard_for(&object, 0.0, 10.0, 1000);
    Storyboard::add_child(&storyboard, &animation_for(&object, 0.0, 20.0, 1000)).unwrap();
    assert_eq!(
        Storyboard::begin(&storyboard),
        Err(StoryboardError::AnimationComposition)
    );
}

#[test]
fn target_name_resolves_through_the_namescope() {
    let (object, property) = target();
    let owner = DependencyObject::with_type(TypeIndex(TYPE_DEPENDENCYOBJECT), &TARGET_VTABLE);
    namescope::ensure_name_scope(&owner);
    namescope::register_name(&owner, "Target", &object).unwrap();
    let named = DoubleAnimation::create();
    set(&named, PROP_DOUBLEANIMATION_FROM, Value::F64(0.0));
    set(&named, PROP_DOUBLEANIMATION_TO, Value::F64(10.0));
    set(&named, PROP_TIMELINE_DURATION, duration_ms(1000));
    set(
        &named,
        PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION,
        Value::Bool(true),
    );
    Storyboard::set_target_name(&named, "Target").unwrap();
    Storyboard::set_target_property(&named, "Value").unwrap();
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &named).unwrap();
    // The storyboard lives in the owner's namescope (as if in its resources).
    storyboard.set_parent(Some(&owner));
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(500 * MS);
    assert_eq!(value(&object, property), 5.0);
}

#[test]
fn unresolved_target_name_fails_begin_and_records_a_strict_diagnostic() {
    diagnostics::set_strict(true);
    let animation = DoubleAnimation::create();
    Storyboard::set_target_name(&animation, "Missing").unwrap();
    Storyboard::set_target_property(&animation, "Value").unwrap();
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).unwrap();
    assert_eq!(
        Storyboard::begin(&storyboard),
        Err(StoryboardError::InvalidTarget("Missing".into()))
    );
    let records = diagnostics::take_records();
    assert!(records.iter().any(
        |r| r.kind == DiagnosticKind::StoryboardTargetUnresolved && r.key_or_path == "Missing"
    ));
    diagnostics::set_strict(false);
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Stopped
    );
}

thread_local! {
    static REENTRANT: std::cell::RefCell<Option<Strong<DependencyObject>>> = const { std::cell::RefCell::new(None) };
}

extern "C" fn begin_again_on_completed(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    COMPLETED.with(|c| c.set(c.get() + 1));
    if let Some(storyboard) = REENTRANT.with(|r| r.borrow().clone()) {
        Storyboard::stop(&storyboard).unwrap();
        Storyboard::begin(&storyboard).unwrap();
    }
}

#[test]
fn completed_handler_may_restart_its_storyboard() {
    let (object, property) = target();
    let (storyboard, _) = storyboard_for(&object, 0.0, 10.0, 1000);
    REENTRANT.with(|r| *r.borrow_mut() = Some(storyboard.clone()));
    register_completed_callback(
        &storyboard,
        begin_again_on_completed,
        std::ptr::null_mut(),
        None,
    );
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(1000 * MS);
    assert_eq!(completed_count(), 1);
    // Restarted from the handler: the next tick begins a fresh run.
    tick(1100 * MS);
    assert_eq!(value(&object, property), 0.0);
    tick(1600 * MS);
    assert_eq!(value(&object, property), 5.0);
    REENTRANT.with(|r| *r.borrow_mut() = None);
}

// ---- Given_Storyboard (uno@2644c82a6f) -----------------------------------------------------

#[test]
fn when_empty_storyboard_completes() {
    let storyboard = Storyboard::create();
    register_completed_callback(&storyboard, count_completed, std::ptr::null_mut(), None);
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    assert_eq!(completed_count(), 1);
}

/// Upstream asserts Uno's `ClockState.Stopped` and is excluded on native WinUI; an empty
/// storyboard's default `HoldEnd` leaves WinUI's clock `Filling`, which is what this asserts.
#[test]
fn when_using_completed_callback() {
    let storyboard = Storyboard::create();
    register_completed_callback(&storyboard, count_completed, std::ptr::null_mut(), None);
    assert_eq!(completed_count(), 0);
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    assert_eq!(completed_count(), 1);
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Filling
    );
}

#[test]
fn when_empty_storyboard_completed_attached_after() {
    let storyboard = Storyboard::create();
    Storyboard::begin(&storyboard).unwrap();
    register_completed_callback(&storyboard, count_completed, std::ptr::null_mut(), None);
    tick(0);
    assert_eq!(completed_count(), 1);
}

#[test]
fn when_empty_storyboard_stopped() {
    let storyboard = Storyboard::create();
    register_completed_callback(&storyboard, count_completed, std::ptr::null_mut(), None);
    Storyboard::begin(&storyboard).unwrap();
    Storyboard::stop(&storyboard).unwrap();
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Stopped
    );
    tick(0);
    tick(16 * MS);
    assert_eq!(completed_count(), 0);
}

#[test]
fn when_empty_storyboard_paused() {
    let storyboard = Storyboard::create();
    register_completed_callback(&storyboard, count_completed, std::ptr::null_mut(), None);
    Storyboard::begin(&storyboard).unwrap();
    Storyboard::pause(&storyboard).unwrap();
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Active
    );
    tick(0);
    assert_eq!(completed_count(), 1);
}

#[test]
fn animation_is_refused_by_storyboard_only_entry_points() {
    let animation = DoubleAnimation::create();
    let other = DoubleAnimation::create();

    assert_eq!(
        Storyboard::add_child(&animation, &other),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::remove_child(&animation, &other),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::begin(&animation),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::stop(&animation),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::pause(&animation),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::resume(&animation),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::seek(&animation, 0),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::seek_aligned_to_last_tick(&animation, 0),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::skip_to_fill(&animation),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::begin_with_first_frame(&animation),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::complete(&animation, true),
        Err(StoryboardError::InvalidArgument)
    );

    // The refused add_child left `other` without a timing parent.
    let storyboard = Storyboard::create();
    assert_eq!(Storyboard::add_child(&storyboard, &other), Ok(()));

    // Attached-property setters stay valid on any timeline.
    assert_eq!(Storyboard::set_target_name(&animation, "x"), Ok(()));
    assert_eq!(
        Storyboard::set_target_property(&animation, "Opacity"),
        Ok(())
    );
}

#[test]
fn non_timeline_object_is_refused_without_panic() {
    let (object, property) = target();

    assert_eq!(
        Storyboard::begin(&object),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::stop(&object),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::pause(&object),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::resume(&object),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::seek(&object, 0),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::seek_aligned_to_last_tick(&object, 0),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::skip_to_fill(&object),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::begin_with_first_frame(&object),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::complete(&object, true),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::set_target(&object, &object),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::set_target_name(&object, "x"),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::set_target_property(&object, "Opacity"),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::add_child(&object, &DoubleAnimation::create()),
        Err(StoryboardError::InvalidArgument)
    );
    assert_eq!(
        Storyboard::remove_child(&object, &DoubleAnimation::create()),
        Err(StoryboardError::InvalidArgument)
    );

    assert!(Storyboard::children(&object).is_empty());
    assert!(Storyboard::target(&object).is_none());
    assert!(Storyboard::target_property_index(&object).is_none());
    Storyboard::set_target_property_index(&object, property);
    assert!(Storyboard::target_property_index(&object).is_none());
    assert_eq!(Storyboard::get_current_state(&object), ClockState::Stopped);
    assert_eq!(Storyboard::get_current_time(&object), 0);
    assert!(!Storyboard::is_paused(&object));
    assert!(Storyboard::duration_seconds(&object).is_none());
}

#[test]
fn failed_begin_leaves_time_manager_empty() {
    let animation = DoubleAnimation::create();
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).unwrap();
    assert_eq!(
        Storyboard::begin(&storyboard),
        Err(StoryboardError::NoTarget)
    );
    assert!(!time_manager::has_active_timelines());
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Stopped
    );
}

#[test]
fn double_animation_from_to_by_precedence_to_wins() {
    // Edge-probe flag for ANIM-02: when From, To and By are all set, WinUI's
    // `ReadBaseValuesFromTargetOrHandoff` checks To first, so To wins and By is ignored.
    let (object, property) = target();
    let animation = animation_for(&object, 0.0, 10.0, 1000);
    set(&animation, PROP_DOUBLEANIMATION_BY, Value::F64(5.0));
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).unwrap();
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    assert_eq!(value(&object, property), 0.0);
    tick(500 * MS);
    assert_eq!(value(&object, property), 5.0);
    tick(1000 * MS);
    assert_eq!(value(&object, property), 10.0);
}

// ---- The second tick of a frame (xcpcore.cpp:6247-6270, timemgr.cpp:256-287) ----------------

#[test]
fn a_new_storyboard_starts_at_the_time_of_the_last_tick() {
    let (object, property) = target();
    tick(100 * MS);
    let (storyboard, _) = storyboard_for(&object, 2.0, 12.0, 1000);
    Storyboard::begin(&storyboard).unwrap();
    tick_new_timelines();
    assert_eq!(value(&object, property), 2.0);
    tick(200 * MS);
    assert_eq!(value(&object, property), 3.0);
}

/// `CStoryboard::BeginPrivate` adds a storyboard only if it has left the time manager
/// (storyboard.cpp:389-406), so Seek and Begin on a running one wait for the next frame.
#[test]
fn the_second_tick_leaves_a_running_storyboard_alone_until_it_is_stopped() {
    let (object, property) = target();
    let (storyboard, _) = storyboard_for(&object, 2.0, 12.0, 1000);
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(100 * MS);
    assert_eq!(value(&object, property), 3.0);

    Storyboard::seek(&storyboard, 700 * 10_000).unwrap();
    tick_new_timelines();
    assert_eq!(value(&object, property), 3.0);
    tick(200 * MS);
    assert_eq!(value(&object, property), 9.0);

    Storyboard::begin(&storyboard).unwrap();
    tick_new_timelines();
    assert_eq!(value(&object, property), 9.0);
    tick(300 * MS);
    assert_eq!(value(&object, property), 2.0);
    tick(400 * MS);
    assert_eq!(value(&object, property), 3.0);

    Storyboard::stop(&storyboard).unwrap();
    Storyboard::begin(&storyboard).unwrap();
    tick_new_timelines();
    assert_eq!(value(&object, property), 2.0);
}

#[test]
fn the_second_tick_keeps_the_frame_requests_of_the_first() {
    let (object, _) = target();
    let (waiting, _) = storyboard_for(&object, 0.0, 10.0, 1000);
    set(&waiting, PROP_TIMELINE_BEGINTIME, time_span_ms(500));
    Storyboard::begin(&waiting).unwrap();
    tick(0);
    tick_new_timelines();
    assert_eq!(time_manager::next_tick_ns(), Some(500 * MS));

    let (object, _) = target();
    let (running, _) = storyboard_for(&object, 0.0, 10.0, 1000);
    Storyboard::begin(&running).unwrap();
    tick(100 * MS);
    tick_new_timelines();
    assert_eq!(time_manager::next_tick_ns(), Some(0));

    Storyboard::stop(&waiting).unwrap();
    Storyboard::stop(&running).unwrap();
    tick(200 * MS);
    tick_new_timelines();
    assert_eq!(time_manager::next_tick_ns(), None);
}

/// Completed goes to WinUI's event queue, which the next tick empties (Timeline.cpp:1134-1156).
#[test]
fn completed_waits_for_the_next_tick_when_the_second_one_ends_a_storyboard() {
    let (object, property) = target();
    let (storyboard, _) = storyboard_for(&object, 2.0, 12.0, 0);
    register_completed_callback(&storyboard, count_completed, std::ptr::null_mut(), None);
    tick(0);
    Storyboard::begin(&storyboard).unwrap();
    tick_new_timelines();
    assert_eq!(value(&object, property), 12.0);
    assert_eq!(completed_count(), 0);
    assert_eq!(time_manager::next_tick_ns(), Some(0));
    for now in [16, 32] {
        tick(now * MS);
        assert_eq!(completed_count(), 1);
        assert_eq!(time_manager::next_tick_ns(), None);
    }
}

thread_local! {
    static BEGIN_ON_CHANGE: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

extern "C" fn begin_on_change(_: *mut c_void, _: *const DependencyObject, _: *const PropertyChange) {
    if let Some(storyboard) = BEGIN_ON_CHANGE.take() {
        Storyboard::begin(&storyboard).unwrap();
    }
}

/// "This new timeline has already missed out on being ticked" (timemgr.cpp:504-505).
#[test]
fn a_storyboard_begun_during_the_second_tick_waits_for_the_next_frame() {
    let (first, first_property) = target();
    let (second, second_property) = target();
    BEGIN_ON_CHANGE.set(Some(storyboard_for(&second, 2.0, 12.0, 1000).0));
    first.register_property_changed_callback(first_property, begin_on_change, std::ptr::null_mut());
    tick(0);
    let (storyboard, _) = storyboard_for(&first, 2.0, 12.0, 1000);
    Storyboard::begin(&storyboard).unwrap();
    tick_new_timelines();
    assert!(BEGIN_ON_CHANGE.with_borrow(Option::is_none), "begun by the second tick");
    assert_eq!(value(&second, second_property), 0.0);
    assert_eq!(time_manager::next_tick_ns(), Some(0));
    tick(100 * MS);
    assert_eq!(value(&second, second_property), 2.0);
}

/// `m_vFrom` and `m_vTo` are the properties themselves in WinUI (DoubleAnimation.cpp:36-46), and
/// the sum with `By` is made at the begin only.
#[test]
fn a_new_from_or_to_counts_from_the_next_tick_on() {
    let (object, property) = target();
    let (storyboard, animation) = storyboard_for(&object, 0.0, 100.0, 1000);
    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    set(&animation, PROP_DOUBLEANIMATION_TO, Value::F64(200.0));
    tick(500 * MS);
    assert_eq!(value(&object, property), 100.0, "a new To");
    set(&animation, PROP_DOUBLEANIMATION_FROM, Value::F64(100.0));
    tick(500 * MS);
    assert_eq!(value(&object, property), 150.0, "a new From");
    Storyboard::stop(&storyboard).expect("stop");

    set(&animation, PROP_DOUBLEANIMATION_TO, Value::Null);
    set(&animation, PROP_DOUBLEANIMATION_BY, Value::F64(10.0));
    Storyboard::begin(&storyboard).expect("begin");
    tick(1000 * MS);
    set(&animation, PROP_DOUBLEANIMATION_BY, Value::F64(1000.0));
    tick(1500 * MS);
    assert_eq!(value(&object, property), 105.0, "By is read at the begin");
}
