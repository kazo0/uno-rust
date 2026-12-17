//! Storyboard timing on the fake clock (ANIM-01, success criterion 3): code-built storyboards
//! driven only by `time_manager::tick(now_ns)`, writing at animation precedence.
//!
//! Upstream behaviour: winui@14364e6c `Timeline.cpp`, `storyboard.cpp`, `timemgr.cpp`,
//! `animation.cpp`.

use std::cell::Cell;
use std::ffi::c_void;

use uno_anim::time_manager::{self, tick};
use uno_anim::{ClockState, DoubleAnimation, Storyboard, register_completed_callback};
use uno_base::Strong;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION, PROP_DOUBLEANIMATION_FROM,
    PROP_DOUBLEANIMATION_TO, PROP_TIMELINE_DURATION, PROP_TIMELINE_FILLBEHAVIOR,
    TYPE_DEPENDENCYOBJECT, VALUE_KIND_F64,
};
use uno_props::{
    ClassVTable, DependencyObject, DependencyProperty, LocalValue, PropertyMetadata,
    RoutedEventArgs, StructValue, Value,
};
use uno_types::Duration;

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

/// A `DoubleAnimation` From/To over `ms` on `target.Value`, in its own storyboard. The custom
/// property is dependent, so the animation opts in (`EnableDependentAnimation`).
fn storyboard_for(
    object: &Strong<DependencyObject>,
    from: f64,
    to: f64,
    ms: i64,
) -> (Strong<DependencyObject>, Strong<DependencyObject>) {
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
