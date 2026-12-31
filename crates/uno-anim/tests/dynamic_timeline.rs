//! A timeline that makes its own children (ANIM-03): how a storyboard plays, holds, stops and
//! refuses it, on the fake clock.
//!
//! Upstream behaviour: winui@14364e6c `DynamicTimeline.cpp`. The generator is a stub; the real
//! ones are the theme animations of `uno-element`.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_anim::time_manager::{next_tick_ns, tick};
use uno_anim::{
    ClockState, DoubleAnimation, DynamicTimeline, Storyboard, StoryboardError,
    register_completed_callback, resolve_target_object,
};
use uno_base::{Strong, Weak};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION, PROP_DOUBLEANIMATION_FROM,
    PROP_DOUBLEANIMATION_TO, PROP_TIMELINE_DURATION, PROP_TIMELINE_REPEATBEHAVIOR,
    TYPE_DEPENDENCYOBJECT, TYPE_TIMELINE, TYPE_UIELEMENT, VALUE_KIND_F64,
};
use uno_props::theming::{Theme, notify_theme_changed_force_refresh};
use uno_props::{
    ClassVTable, DependencyObject, DependencyProperty, PropertyMetadata, RoutedEventArgs,
    StructValue, Value, namescope,
};
use uno_types::{Duration, RepeatBehavior};

static TARGET_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};
static DYNAMIC_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TIMELINE),
    drain_class_data: Some(uno_anim::drain_timeline),
    ..ClassVTable::EMPTY
};

const MS: u64 = 1_000_000;

thread_local! {
    static TYPE_COUNTER: Cell<u32> = const { Cell::new(0) };
    static COMPLETED: Cell<u32> = const { Cell::new(0) };
    /// Every object that the stub made, in order: storyboard, animation, storyboard, ...
    static MADE: RefCell<Vec<Weak<DependencyObject>>> = const { RefCell::new(Vec::new()) };
    /// What the stub animates to.
    static TO: Cell<f64> = const { Cell::new(1.0) };
    static AGAIN: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

/// A fresh object of a type under `base` with one `double` property `Value` (default 0).
fn target_of(base: u32) -> (Strong<DependencyObject>, PropertyIndex) {
    let n = TYPE_COUNTER.with(|c| {
        c.set(c.get() + 1);
        c.get()
    });
    let ty = register_type(&format!("Uno.Anim.Tests.DynamicTarget{n}"), TypeIndex(base))
        .expect("unique type");
    let metadata = PropertyMetadata { default: Value::F64(0.0), ..PropertyMetadata::default() };
    let property = DependencyProperty::register(ty, "Value", VALUE_KIND_F64, metadata, 0)
        .expect("register Value");
    (DependencyObject::with_type(ty, &TARGET_VTABLE), property)
}

fn target() -> (Strong<DependencyObject>, PropertyIndex) {
    target_of(TYPE_DEPENDENCYOBJECT)
}

fn value(object: &DependencyObject, property: PropertyIndex) -> f64 {
    match object.get_value(property) {
        Value::F64(v) => v,
        other => panic!("expected a double, got {other:?}"),
    }
}

fn set(object: &DependencyObject, property: u32, value: Value) {
    object.set_value(PropertyIndex(property), value).expect("set property");
}

/// 0 to [`TO`] on `target.Value`.
fn animation(target: &DependencyObject, ms: i64) -> Strong<DependencyObject> {
    let animation = DoubleAnimation::create();
    set(&animation, PROP_DOUBLEANIMATION_FROM, Value::F64(0.0));
    set(&animation, PROP_DOUBLEANIMATION_TO, Value::F64(TO.get()));
    let duration = Duration::TimeSpan(ms * 10_000);
    set(&animation, PROP_TIMELINE_DURATION, Value::Struct(StructValue::Duration(duration)));
    set(&animation, PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION, Value::Bool(true));
    Storyboard::set_target(&animation, target).expect("target");
    Storyboard::set_target_property(&animation, "Value").expect("property");
    animation
}

fn generate_for(
    timeline: &Strong<DependencyObject>,
    ms: i64,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    let target = resolve_target_object(timeline, None)?.ok_or(StoryboardError::NoTarget)?;
    let storyboard = Storyboard::create();
    let animation = animation(&target, ms);
    Storyboard::add_child(&storyboard, &animation)?;
    MADE.with_borrow_mut(|made| made.extend([storyboard.downgrade(), animation.downgrade()]));
    Ok(storyboard)
}

fn generate(
    timeline: &Strong<DependencyObject>,
    end_state_only: bool,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    generate_for(timeline, if end_state_only { 0 } else { 200 })
}

fn generate_long(
    timeline: &Strong<DependencyObject>,
    _: bool,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    generate_for(timeline, 400)
}

fn generate_endless(
    timeline: &Strong<DependencyObject>,
    _: bool,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    let storyboard = generate_for(timeline, 200)?;
    let forever = Value::Struct(StructValue::RepeatBehavior(RepeatBehavior::Forever));
    set(&Storyboard::children(&storyboard)[0], PROP_TIMELINE_REPEATBEHAVIOR, forever);
    Ok(storyboard)
}

fn dynamic(target: &DependencyObject, generate: uno_anim::dynamic_timeline::GenerateFn) -> Strong<DependencyObject> {
    let timeline = DependencyObject::with_type(TypeIndex(TYPE_TIMELINE), &DYNAMIC_VTABLE);
    DynamicTimeline::install(&timeline, generate);
    Storyboard::set_target(&timeline, target).expect("target");
    timeline
}

/// A storyboard that counts its `Completed`, with `children`.
fn storyboard(children: &[&Strong<DependencyObject>]) -> Strong<DependencyObject> {
    let storyboard = Storyboard::create();
    for child in children {
        Storyboard::add_child(&storyboard, child).expect("add child");
    }
    register_completed_callback(&storyboard, count_completed, std::ptr::null_mut(), None);
    storyboard
}

extern "C" fn count_completed(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    COMPLETED.set(COMPLETED.get() + 1);
    if let Some(storyboard) = AGAIN.take() {
        Storyboard::stop(&storyboard).unwrap();
        Storyboard::begin(&storyboard).unwrap();
    }
}

fn made() -> usize {
    MADE.with_borrow(Vec::len) / 2
}

fn alive() -> usize {
    MADE.with_borrow(|made| made.iter().filter(|object| object.upgrade().is_some()).count())
}

#[test]
fn a_storyboard_plays_generated_children() {
    let (object, property) = target();
    let timeline = dynamic(&object, generate);
    let storyboard = storyboard(&[&timeline]);
    assert!(DynamicTimeline::is_dynamic_timeline(&timeline));
    assert!(!DynamicTimeline::is_dynamic_timeline(&storyboard));
    assert!(!DynamicTimeline::is_dynamic_timeline(&object));
    assert_eq!(made(), 0);

    Storyboard::begin(&storyboard).unwrap();
    assert_eq!(made(), 1);
    tick(0);
    assert_eq!(value(&object, property), 0.0);
    tick(100 * MS);
    assert_eq!(value(&object, property), 0.5);
    assert_eq!(COMPLETED.get(), 0);
    tick(200 * MS);
    assert_eq!(value(&object, property), 1.0);
    for ms in [300, 400] {
        tick(ms * MS);
    }
    assert_eq!(COMPLETED.get(), 1);
    assert_eq!(value(&object, property), 1.0);
    assert_eq!(Storyboard::get_current_state(&storyboard), ClockState::Filling);
    assert_eq!(made(), 1);
}

#[test]
fn the_end_state_alone_is_there_after_the_first_frame() {
    let (object, property) = target();
    let timeline = dynamic(&object, generate);
    let storyboard = storyboard(&[&timeline]);
    DynamicTimeline::prepare(&timeline, true).unwrap();
    Storyboard::begin(&storyboard).unwrap();
    for ms in [0, 16, 32] {
        tick(ms * MS);
        assert_eq!(value(&object, property), 1.0);
    }
    assert_eq!(COMPLETED.get(), 1);
}

#[test]
fn preparing_replaces_children_that_never_began() {
    let (object, property) = target();
    let timeline = dynamic(&object, generate);
    let storyboard = storyboard(&[&timeline]);
    // The length is known before the begin.
    assert_eq!(Storyboard::duration_seconds(&storyboard), Some(0.0));
    DynamicTimeline::prepare(&timeline, false).unwrap();
    assert!((Storyboard::duration_seconds(&storyboard).unwrap() - 0.2).abs() < 1e-6);
    DynamicTimeline::prepare(&timeline, true).unwrap();
    assert_eq!((made(), alive()), (2, 2));
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    assert_eq!(value(&object, property), 1.0);

    // Not while the timing tree runs.
    DynamicTimeline::prepare(&timeline, false).unwrap();
    assert_eq!((made(), alive()), (2, 2));
    assert!(DynamicTimeline::prepare(&storyboard, false).is_err());
    assert!(DynamicTimeline::prepare(&object, false).is_err());
}

#[test]
fn each_begin_after_a_stop_generates_again_and_a_stop_frees_everything() {
    let (object, property) = target();
    object.set_value(property, Value::F64(3.0)).unwrap();
    let storyboard = storyboard(&[&dynamic(&object, generate)]);
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(100 * MS);
    assert_eq!(value(&object, property), 0.5);
    assert_eq!(alive(), 2);
    Storyboard::stop(&storyboard).unwrap();
    assert_eq!(value(&object, property), 3.0);
    assert_eq!(alive(), 0);

    TO.set(4.0);
    Storyboard::begin(&storyboard).unwrap();
    assert_eq!(made(), 2);
    tick(200 * MS);
    tick(300 * MS);
    assert_eq!(value(&object, property), 2.0);
    tick(400 * MS);
    assert_eq!(value(&object, property), 4.0);
    // Also from the filling state.
    Storyboard::stop(&storyboard).unwrap();
    assert_eq!(value(&object, property), 3.0);
    assert_eq!(alive(), 0);
}

#[test]
fn freeing_a_running_storyboard_frees_the_generated_children() {
    let (object, _) = target();
    let storyboard = storyboard(&[&dynamic(&object, generate)]);
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(200 * MS);
    tick(201 * MS);
    let weak = storyboard.downgrade();
    drop(storyboard);
    drop(object);
    tick(202 * MS);
    assert!(weak.upgrade().is_none());
    assert_eq!(alive(), 0);
}

#[test]
fn a_generator_that_fails_fails_the_begin() {
    let (object, property) = target();
    let owner = DependencyObject::with_type(TypeIndex(TYPE_DEPENDENCYOBJECT), &TARGET_VTABLE);
    namescope::ensure_name_scope(&owner);
    let timeline = DependencyObject::with_type(TypeIndex(TYPE_TIMELINE), &DYNAMIC_VTABLE);
    DynamicTimeline::install(&timeline, generate);
    let storyboard = storyboard(&[&animation(&object, 200), &timeline]);
    storyboard.set_parent(Some(&owner));
    assert_eq!(Storyboard::begin(&storyboard), Err(StoryboardError::NoTarget));
    Storyboard::set_target_name(&timeline, "Later").unwrap();
    assert_eq!(
        Storyboard::begin(&storyboard),
        Err(StoryboardError::InvalidTarget("Later".into()))
    );
    assert_eq!(Storyboard::get_current_state(&storyboard), ClockState::Stopped);
    assert!(!uno_anim::time_manager::has_active_timelines());

    // The same storyboard works once the name is there.
    let (later, later_property) = target();
    namescope::register_name(&owner, "Later", &later).unwrap();
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(100 * MS);
    assert_eq!(value(&object, property), 0.5);
    assert_eq!(value(&later, later_property), 0.5);
}

#[test]
fn dynamic_timelines_run_beside_others_and_the_longest_counts() {
    let (first, first_property) = target();
    let (second, second_property) = target();
    let (third, third_property) = target();
    let storyboard = storyboard(&[
        &dynamic(&first, generate),
        &dynamic(&second, generate_long),
        &animation(&third, 100),
    ]);
    Storyboard::begin(&storyboard).unwrap();
    assert!((Storyboard::duration_seconds(&storyboard).unwrap() - 0.4).abs() < 1e-6);
    tick(0);
    tick(100 * MS);
    assert_eq!(value(&first, first_property), 0.5);
    assert_eq!(value(&second, second_property), 0.25);
    assert_eq!(value(&third, third_property), 1.0);
    tick(300 * MS);
    assert_eq!((value(&first, first_property), COMPLETED.get()), (1.0, 0));
    tick(400 * MS);
    tick(401 * MS);
    assert_eq!((value(&second, second_property), COMPLETED.get()), (1.0, 1));
}

#[test]
fn only_its_storyboard_can_be_controlled() {
    let (object, property) = target();
    let timeline = dynamic(&object, generate);
    let refused = Err(StoryboardError::InvalidArgument);
    assert_eq!(Storyboard::begin(&timeline), refused);
    assert_eq!(Storyboard::pause(&timeline), refused);
    assert_eq!(Storyboard::resume(&timeline), refused);
    assert_eq!(Storyboard::seek(&timeline, 0), refused);
    assert_eq!(Storyboard::stop(&timeline), refused);
    assert_eq!(Storyboard::add_child(&timeline, &animation(&object, 1)), refused);
    assert!(DynamicTimeline::generate(&animation(&object, 1), false).is_err());
    assert!(DynamicTimeline::generate(&object, false).is_err());

    let storyboard = storyboard(&[&timeline]);
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    Storyboard::seek(&storyboard, 100 * 10_000).unwrap();
    tick(10 * MS);
    assert_eq!(value(&object, property), 0.5);
    Storyboard::skip_to_fill(&storyboard).unwrap();
    assert_eq!(value(&object, property), 1.0);
    tick(20 * MS);
    assert_eq!((value(&object, property), COMPLETED.get()), (1.0, 1));
}

#[test]
fn a_theme_change_reaches_the_generated_children() {
    let (object, property) = target();
    let storyboard = storyboard(&[&dynamic(&object, generate)]);
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(100 * MS);
    notify_theme_changed_force_refresh(&storyboard, Theme::Dark);
    tick(100 * MS);
    assert_eq!(value(&object, property), 0.5);
    tick(200 * MS);
    tick(300 * MS);
    // It fills and asks for nothing, until the walk finds the animation.
    assert_eq!(next_tick_ns(), None);
    notify_theme_changed_force_refresh(&storyboard, Theme::Light);
    assert_eq!(next_tick_ns(), Some(0));
    tick(400 * MS);
    assert_eq!((value(&object, property), COMPLETED.get()), (1.0, 1));
}

#[test]
fn an_endless_one_is_suspended_only_while_its_target_is_off_the_tree() {
    let (object, property) = target();
    let (element, element_property) = target_of(TYPE_UIELEMENT);
    let on = storyboard(&[&dynamic(&object, generate_endless)]);
    let off = storyboard(&[&dynamic(&element, generate_endless)]);
    Storyboard::begin(&on).unwrap();
    Storyboard::begin(&off).unwrap();
    tick(0);
    tick(500 * MS);
    assert_eq!(value(&object, property), 0.5);
    assert_eq!(value(&element, element_property), 0.0);
    Storyboard::stop(&on).unwrap();
    // It waits for its element instead of being thrown out.
    assert!(uno_anim::time_manager::has_active_timelines());
    Storyboard::stop(&off).unwrap();
}

#[test]
fn a_completed_handler_may_begin_the_storyboard_again() {
    let (object, property) = target();
    let storyboard = storyboard(&[&dynamic(&object, generate)]);
    AGAIN.set(Some(storyboard.clone()));
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    tick(200 * MS);
    assert_eq!((COMPLETED.get(), made(), alive()), (1, 2, 2));
    tick(300 * MS);
    tick(400 * MS);
    assert_eq!(value(&object, property), 0.5);
    tick(500 * MS);
    tick(501 * MS);
    assert_eq!((value(&object, property), COMPLETED.get()), (1.0, 2));
}

#[test]
fn a_begin_without_a_stop_plays_the_children_that_are_there() {
    let (object, property) = target();
    let timeline = dynamic(&object, generate);
    let storyboard = storyboard(&[&timeline]);
    // Its own event counts too.
    register_completed_callback(&timeline, count_completed, std::ptr::null_mut(), None);
    for end_state_only in [false, true] {
        DynamicTimeline::prepare(&timeline, end_state_only).unwrap();
        COMPLETED.set(0);
        Storyboard::begin(&storyboard).unwrap();
        let before = made();
        for ms in [0, 200, 201] {
            tick(ms * MS);
        }
        assert_eq!((value(&object, property), COMPLETED.get()), (1.0, 2));
        Storyboard::begin(&storyboard).unwrap();
        for ms in [300, 500, 501] {
            tick(ms * MS);
        }
        assert_eq!((value(&object, property), COMPLETED.get(), made()), (1.0, 4, before));
        Storyboard::stop(&storyboard).unwrap();
        assert_eq!((value(&object, property), alive()), (0.0, 0));
    }
}
