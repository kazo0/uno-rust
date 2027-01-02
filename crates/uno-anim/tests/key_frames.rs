//! Key-frame animations, key-frame ordering and the Color/Point/Object animation families
//! (ANIM-02), driven on the fake clock through `time_manager::tick`.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/animation/animation.cpp
//!   winui@14364e6c src/dxaml/xcp/core/animation/KeyFrameCollection.cpp
//!   winui@14364e6c src/dxaml/xcp/core/animation/ColorAnimation.cpp
//!   winui@14364e6c src/dxaml/xcp/core/animation/PointAnimation.cpp
//!   winui@14364e6c src/dxaml/xcp/core/animation/ObjectAnimationUsingKeyFrames.cpp
//!   winui@14364e6c src/dxaml/xcp/components/animation/DoubleAnimationUsingKeyFrames.cpp
//!   winui@14364e6c src/dxaml/xcp/components/animation/ColorAnimationUsingKeyFrames.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml_Media_Animation/Given_KeyFrameOrdering.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ObjectAnimationUsingKeyFrames.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_DoubleAnimation.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ColorAnimationUsingKeyFrames.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_DoubleAnimationUsingKeyFrames.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_Storyboard.cs
//!
//! Uno's managed key-frame scheduler computes an animation's natural duration as the largest
//! key time and loops key frames per RepeatBehavior.Duration, and applies a t=0 frame
//! synchronously in Begin. The port follows WinUI's C++ engine (plan 04-03): the natural
//! duration is the largest key time (`CAnimation::GetNaturalDurationFromKeyFrames`), RepeatBehavior
//! repeats whole iterations, and values are written on the first tick. Where a ported row
//! observes a difference, the test asserts WinUI's behaviour and says so.

use std::cell::{Cell, RefCell};

use uno_anim::key_frame_collection::{
    self, first_at_max_key_time, last_at_max_key_time, max_key_time, order_by_key_time,
};
use uno_anim::time_manager::{self, tick};
use uno_anim::{
    ClockState, ColorAnimation, ColorAnimationUsingKeyFrames, DiscreteColorKeyFrame,
    DiscreteDoubleKeyFrame, DiscreteObjectKeyFrame, DoubleAnimation,
    DoubleAnimationUsingKeyFrames, EasingDoubleKeyFrame, KeySpline, LinearDoubleKeyFrame,
    LinearPointKeyFrame, ObjectAnimationUsingKeyFrames, PointAnimation,
    PointAnimationUsingKeyFrames, SplinePointKeyFrame, Storyboard, register_completed_callback,
};
use uno_base::Strong;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{
    ClassVTable, DependencyObject, DependencyProperty, PropertyChange, PropertyMetadata,
    StructValue, Value,
};
use uno_types::{Color, Duration, KeyTime, Point, RepeatBehavior};

static TARGET_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

thread_local! {
    static TYPE_COUNTER: Cell<u32> = const { Cell::new(0) };
    static HISTORY: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
    static COMPLETED: Cell<u32> = const { Cell::new(0) };
}

const MS: u64 = 1_000_000;

fn fresh_type(prefix: &str) -> TypeIndex {
    let n = TYPE_COUNTER.with(|c| {
        c.set(c.get() + 1);
        c.get()
    });
    register_type(
        &format!("Uno.Anim.Tests.{prefix}{n}"),
        TypeIndex(TYPE_DEPENDENCYOBJECT),
    )
    .expect("unique type")
}

fn object_target() -> (Strong<DependencyObject>, PropertyIndex) {
    let ty = fresh_type("ObjectTarget");
    let property = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_OBJECT,
        PropertyMetadata {
            default: Value::Null,
            ..PropertyMetadata::default()
        },
        0,
    )
    .expect("register Value");
    (DependencyObject::with_type(ty, &TARGET_VTABLE), property)
}

fn double_target() -> (Strong<DependencyObject>, PropertyIndex) {
    let ty = fresh_type("DoubleTarget");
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

fn color_target() -> (Strong<DependencyObject>, PropertyIndex) {
    let ty = fresh_type("ColorTarget");
    let property = DependencyProperty::register_with_type(
        ty,
        "Value",
        VALUE_KIND_STRUCT,
        TYPE_COLOR,
        PropertyMetadata {
            default: Value::Struct(StructValue::Color(Color::default())),
            ..PropertyMetadata::default()
        },
        0,
    )
    .expect("register Value");
    (DependencyObject::with_type(ty, &TARGET_VTABLE), property)
}

fn point_target() -> (Strong<DependencyObject>, PropertyIndex) {
    let ty = fresh_type("PointTarget");
    let property = DependencyProperty::register_with_type(
        ty,
        "Value",
        VALUE_KIND_STRUCT,
        TYPE_POINT,
        PropertyMetadata {
            default: Value::Struct(StructValue::Point(Point::default())),
            ..PropertyMetadata::default()
        },
        0,
    )
    .expect("register Value");
    (DependencyObject::with_type(ty, &TARGET_VTABLE), property)
}

fn text(value: &str) -> Value {
    Value::Str(value.into())
}

fn history() -> Vec<Value> {
    HISTORY.with(|h| h.borrow().clone())
}

fn clear_history() {
    HISTORY.with(|h| h.borrow_mut().clear());
}

extern "C" fn record_change(
    _ctx: *mut std::ffi::c_void,
    _sender: *const DependencyObject,
    change: *const PropertyChange,
) {
    let change = unsafe { &*change };
    HISTORY.with(|h| h.borrow_mut().push(change.new_value.clone()));
}

fn duration_ms(ms: i64) -> Value {
    Value::Struct(StructValue::Duration(Duration::TimeSpan(ms * 10_000)))
}

fn key_time_ms(ms: i64) -> Value {
    Value::Struct(StructValue::KeyTime(KeyTime {
        time_span_ticks: ms * 10_000,
    }))
}

fn set(object: &DependencyObject, property: u32, value: Value) {
    object
        .set_value(PropertyIndex(property), value)
        .expect("set property");
}

fn f64_of(object: &DependencyObject, property: PropertyIndex) -> f64 {
    match object.get_value(property) {
        Value::F64(v) => v,
        other => panic!("expected a double, got {other:?}"),
    }
}

fn color_of(object: &DependencyObject, property: PropertyIndex) -> Color {
    match object.get_value(property) {
        Value::Struct(StructValue::Color(c)) => c,
        other => panic!("expected a color, got {other:?}"),
    }
}

fn point_of(object: &DependencyObject, property: PropertyIndex) -> Point {
    match object.get_value(property) {
        Value::Struct(StructValue::Point(p)) => p,
        other => panic!("expected a point, got {other:?}"),
    }
}

// ---- Given_KeyFrameOrdering (4 rows) -------------------------------------------------------

struct NamedFrames(Vec<(&'static str, Strong<DependencyObject>)>);

impl NamedFrames {
    fn new(entries: &[(&'static str, i64)]) -> Self {
        NamedFrames(
            entries
                .iter()
                .map(|(name, ms)| {
                    let frame = LinearDoubleKeyFrameForOrdering::create(*ms);
                    (*name, frame)
                })
                .collect(),
        )
    }

    fn frames(&self) -> Vec<Strong<DependencyObject>> {
        self.0.iter().map(|(_, f)| f.clone()).collect()
    }

    fn name_of(&self, frame: &Strong<DependencyObject>) -> &'static str {
        self.0
            .iter()
            .find(|(_, f)| f.ptr_eq(frame))
            .map(|(name, _)| *name)
            .expect("frame belongs to this set")
    }

    fn names(&self, frames: &[Strong<DependencyObject>]) -> String {
        frames
            .iter()
            .map(|f| self.name_of(f))
            .collect::<Vec<_>>()
            .join(",")
    }
}

struct LinearDoubleKeyFrameForOrdering;

impl LinearDoubleKeyFrameForOrdering {
    fn create(ms: i64) -> Strong<DependencyObject> {
        let frame = LinearDoubleKeyFrame::create();
        set(&frame, PROP_DOUBLEKEYFRAME_KEYTIME, key_time_ms(ms));
        set(&frame, PROP_DOUBLEKEYFRAME_VALUE, Value::F64(0.0));
        frame
    }
}

#[test]
fn when_frames_are_unordered() {
    let frames = NamedFrames::new(&[("c", 300), ("a", 100), ("d", 400), ("b", 200)]);
    let ordered = order_by_key_time(&frames.frames());
    assert_eq!(frames.names(&ordered), "a,b,c,d");
    assert_eq!(max_key_time(&frames.frames()), Some(400 * 10_000));
}

#[test]
fn when_frames_share_a_key_time() {
    let frames = NamedFrames::new(&[
        ("b1", 200),
        ("a", 100),
        ("b2", 200),
        ("c1", 300),
        ("b3", 200),
        ("c2", 300),
    ]);
    // Stable like OrderBy: equal key times keep their collection order.
    let ordered = order_by_key_time(&frames.frames());
    assert_eq!(frames.names(&ordered), "a,b1,b2,b3,c1,c2");
    // OrderBy(...).LastOrDefault() and MaxBy(...) respectively.
    let last = last_at_max_key_time(&frames.frames()).expect("last frame");
    assert_eq!(frames.name_of(&last), "c2");
    let first = first_at_max_key_time(&frames.frames()).expect("first frame");
    assert_eq!(frames.name_of(&first), "c1");
}

#[test]
fn when_there_are_no_frames() {
    let frames: Vec<Strong<DependencyObject>> = Vec::new();
    assert!(order_by_key_time(&frames).is_empty());
    assert_eq!(max_key_time(&frames), None);
    assert!(last_at_max_key_time(&frames).is_none());
    assert!(first_at_max_key_time(&frames).is_none());
}

#[test]
fn when_there_is_one_frame_at_zero() {
    let frames = NamedFrames::new(&[("only", 0)]);
    let ordered = order_by_key_time(&frames.frames());
    assert_eq!(frames.names(&ordered), "only");
    assert_eq!(max_key_time(&frames.frames()), Some(0));
    let last = last_at_max_key_time(&frames.frames()).expect("last frame");
    assert_eq!(frames.name_of(&last), "only");
    let first = first_at_max_key_time(&frames.frames()).expect("first frame");
    assert_eq!(frames.name_of(&first), "only");
}

// ---- ObjectAnimationUsingKeyFrames helpers -------------------------------------------------

fn discrete_object_key_frame(value: &str, ms: i64) -> Strong<DependencyObject> {
    let frame = DiscreteObjectKeyFrame::create();
    set(&frame, PROP_OBJECTKEYFRAME_KEYTIME, key_time_ms(ms));
    set(&frame, PROP_OBJECTKEYFRAME_VALUE, text(value));
    frame
}

fn object_storyboard(
    object: &Strong<DependencyObject>,
    frames: &[(&str, i64)],
) -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let animation = ObjectAnimationUsingKeyFrames::create();
    let collection = ObjectAnimationUsingKeyFrames::key_frames(&animation).expect("KeyFrames");
    for (value, ms) in frames {
        key_frame_collection::add(&collection, &discrete_object_key_frame(value, *ms))
            .expect("add key frame");
    }
    Storyboard::set_target(&animation, object).expect("set target");
    Storyboard::set_target_property(&animation, "Value").expect("set target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("add child");
    (storyboard, animation)
}

// ---- Given_ObjectAnimationUsingKeyFrames (ported rows) -------------------------------------

#[test]
fn when_animate() {
    let (object, property) = object_target();
    object.register_property_changed_callback(property, record_change, std::ptr::null_mut());
    clear_history();
    let (storyboard, animation) =
        object_storyboard(&object, &[("v1", 0), ("v2", 50), ("v3", 100)]);
    // ObjectAnimationUsingKeyFrames is always an allowed dependent animation.
    assert!(uno_anim::animation::is_allowed_dependent_animation(&animation));

    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    tick(50 * MS);
    tick(100 * MS);

    // Upstream sees v3 twice because its non-DP binding target re-writes the last value; a DP
    // change callout fires only when the effective value changes.
    assert_eq!(history(), vec![text("v1"), text("v2"), text("v3")]);
    assert_eq!(object.get_value(property), text("v3"));
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Filling
    );
}

#[test]
fn when_stop() {
    let (object, property) = object_target();
    object.register_property_changed_callback(property, record_change, std::ptr::null_mut());
    clear_history();
    let (storyboard, _) =
        object_storyboard(&object, &[("v1", 0), ("v2", 50), ("v3", 100)]);

    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    tick(50 * MS);
    assert_eq!(history(), vec![text("v1"), text("v2")]);
    Storyboard::stop(&storyboard).expect("stop");
    tick(150 * MS);

    let history = history();
    assert_eq!(&history[..2], &[text("v1"), text("v2")]);
    assert!(!history.contains(&text("v3")), "v3 must never be written");
    // Clearing the animated slot restores the property's base (null) value.
    assert_eq!(object.get_value(property), Value::Null);
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Stopped
    );
}

#[test]
fn when_pause_resume() {
    let (object, property) = object_target();
    object.register_property_changed_callback(property, record_change, std::ptr::null_mut());
    clear_history();
    let (storyboard, _) =
        object_storyboard(&object, &[("v1", 0), ("v2", 50), ("v3", 100)]);

    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    tick(50 * MS);
    Storyboard::pause(&storyboard).expect("pause");
    tick(200 * MS);
    assert_eq!(history(), vec![text("v1"), text("v2")]);
    assert!(Storyboard::is_paused(&storyboard));

    Storyboard::resume(&storyboard).expect("resume");
    tick(201 * MS);
    tick(250 * MS);
    assert_eq!(history(), vec![text("v1"), text("v2")]);
    tick(251 * MS);
    assert_eq!(history(), vec![text("v1"), text("v2"), text("v3")]);
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Filling
    );
}

#[test]
fn when_repeat_count() {
    let (object, property) = object_target();
    object.register_property_changed_callback(property, record_change, std::ptr::null_mut());
    clear_history();
    let (storyboard, animation) =
        object_storyboard(&object, &[("v1", 0), ("v2", 500), ("v3", 1000)]);
    set(
        &animation,
        PROP_TIMELINE_REPEATBEHAVIOR,
        Value::Struct(StructValue::RepeatBehavior(RepeatBehavior::Count(3.0))),
    );

    // Natural duration = largest key time (1 s); three iterations end at 3 s.
    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    tick(500 * MS);
    tick(1000 * MS);
    tick(1500 * MS);
    tick(2000 * MS);
    tick(2500 * MS);
    tick(3000 * MS);

    // WinUI holds the previous discrete frame through each segment: v3 (the 1.0 key time) is
    // only reached at the animation's final fill. Uno's managed scheduler emits it per loop.
    assert_eq!(
        history(),
        vec![
            text("v1"),
            text("v2"),
            text("v1"),
            text("v2"),
            text("v1"),
            text("v2"),
            text("v3")
        ]
    );
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Filling
    );
}

#[test]
fn when_repeat_duration() {
    let (object, property) = object_target();
    object.register_property_changed_callback(property, record_change, std::ptr::null_mut());
    clear_history();
    let (storyboard, animation) =
        object_storyboard(&object, &[("v1", 0), ("v2", 50), ("v3", 100)]);
    set(
        &animation,
        PROP_TIMELINE_REPEATBEHAVIOR,
        Value::Struct(StructValue::RepeatBehavior(RepeatBehavior::Duration(
            300 * 10_000,
        ))),
    );

    // WinUI's ComputeEffectiveDuration multiplies the repeat duration by the natural duration
    // (min(0.3 s * 0.1 s, 0.3 s) = 30 ms), so the animation fills at progress 0.3 holding v1
    // before the 50 ms key frame. Uno's managed scheduler repeats the key frames per loop.
    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    tick(50 * MS);
    tick(100 * MS);
    tick(150 * MS);
    tick(200 * MS);
    tick(250 * MS);
    tick(300 * MS);

    assert_eq!(history(), vec![text("v1")]);
    assert_eq!(object.get_value(property), text("v1"));
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Filling
    );
}

#[test]
fn when_repeat_forever() {
    let (object, property) = object_target();
    object.register_property_changed_callback(property, record_change, std::ptr::null_mut());
    clear_history();
    let (storyboard, animation) =
        object_storyboard(&object, &[("v1", 0), ("v2", 50), ("v3", 100)]);
    set(
        &animation,
        PROP_TIMELINE_REPEATBEHAVIOR,
        Value::Struct(StructValue::RepeatBehavior(RepeatBehavior::Forever)),
    );

    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    for step in 1..=10u64 {
        tick(step * 50 * MS);
    }
    let history = history();
    // WinUI holds the previous discrete frame mid-loop, so the sequence alternates v1/v2 and
    // only reaches v3 at a fill (Uno's managed scheduler emits v3 every loop).
    assert!(history.len() > 9, "history: {history:?}");
    assert_eq!(
        &history[..9],
        &[
            text("v1"),
            text("v2"),
            text("v1"),
            text("v2"),
            text("v1"),
            text("v2"),
            text("v1"),
            text("v2"),
            text("v1")
        ]
    );
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Active
    );
    Storyboard::stop(&storyboard).expect("stop");
}

#[test]
fn when_begin_time() {
    let (object, property) = object_target();
    object.register_property_changed_callback(property, record_change, std::ptr::null_mut());
    clear_history();
    let (storyboard, animation) =
        object_storyboard(&object, &[("v1", 0), ("v2", 50), ("v3", 100)]);
    set(
        &animation,
        PROP_TIMELINE_BEGINTIME,
        Value::Struct(StructValue::TimeSpan(100 * 10_000)),
    );

    Storyboard::begin(&storyboard).expect("begin");
    tick(5 * MS);
    Storyboard::stop(&storyboard).expect("stop");

    assert!(history().is_empty());
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Stopped
    );
}

#[test]
fn when_first_frame_time_is_zero_then_its_applied_sync_on_start() {
    let (object, property) = object_target();
    let (storyboard, _) = object_storyboard(&object, &[("v1", 0), ("v2", 50), ("v3", 100)]);

    // WinUI writes animated values only on the tick after Begin; Uno's managed scheduler
    // applies a t=0 frame synchronously in Begin. The port follows WinUI's tick-driven engine.
    Storyboard::begin(&storyboard).expect("begin");
    assert_eq!(object.get_value(property), Value::Null);
    tick(0);
    assert_eq!(object.get_value(property), text("v1"));
    Storyboard::stop(&storyboard).expect("stop");
}

// ---- Given_Storyboard object-key-frame rows (moved off awaiting:04-06) --------------------

#[test]
fn when_begin_again_after_local_value_animated_value_wins() {
    let (object, property) = object_target();
    let (storyboard, _) = object_storyboard(&object, &[("red", 0)]);

    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    assert_eq!(object.get_value(property), text("red"));

    // A local value set after the animation wins while it is filling.
    object.set_value(property, text("blue")).expect("local set");
    assert_eq!(object.get_value(property), text("blue"));

    // Restarting re-applies the value the animated slot already holds, which must retake
    // precedence over the older local value.
    Storyboard::begin(&storyboard).expect("begin again");
    tick(0);
    assert_eq!(object.get_value(property), text("red"));
    Storyboard::stop(&storyboard).expect("stop");
}

#[test]
fn when_skip_to_fill_running_object_animation_completes() {
    for fill_behavior in [0i64, 1] {
        let (object, property) = object_target();
        COMPLETED.with(|c| c.set(0));
        let animation = ObjectAnimationUsingKeyFrames::create();
        let collection = ObjectAnimationUsingKeyFrames::key_frames(&animation).expect("KeyFrames");
        key_frame_collection::add(&collection, &discrete_object_key_frame("red", 10_000))
            .expect("add key frame");
        set(&animation, PROP_TIMELINE_FILLBEHAVIOR, Value::Enum(fill_behavior));
        Storyboard::set_target(&animation, &object).expect("set target");
        Storyboard::set_target_property(&animation, "Value").expect("set target property");
        let storyboard = Storyboard::create();
        Storyboard::add_child(&storyboard, &animation).expect("add child");
        register_completed_callback(
            &storyboard,
            count_completed,
            std::ptr::null_mut(),
            None,
        );

        Storyboard::begin(&storyboard).expect("begin");
        tick(0);
        assert_eq!(completed_count(), 0);
        assert_eq!(object.get_value(property), Value::Null);

        Storyboard::skip_to_fill(&storyboard).expect("skip to fill");
        tick(16 * MS);
        assert_eq!(completed_count(), 1);
        if fill_behavior == 0 {
            // HoldEnd: the key frame at 10 s is reached and held.
            assert_eq!(object.get_value(property), text("red"));
            assert_eq!(
                Storyboard::get_current_state(&storyboard),
                ClockState::Filling
            );
        } else {
            // Stop: the animation releases its value at its end.
            assert_eq!(object.get_value(property), Value::Null);
        }
        Storyboard::stop(&storyboard).expect("stop");
    }
}

extern "C" fn count_completed(
    _ctx: *mut std::ffi::c_void,
    _sender: &DependencyObject,
    _args: &mut uno_props::RoutedEventArgs,
) {
    COMPLETED.with(|c| c.set(c.get() + 1));
}

fn completed_count() -> u32 {
    COMPLETED.with(Cell::get)
}

// ---- Given_DoubleAnimation (ported row) ----------------------------------------------------

#[test]
fn when_overriding_filling_value_with_local_value() {
    for skip_to_fill in [false, true] {
        let (object, property) = double_target();
        let animation = DoubleAnimation::create();
        set(&animation, PROP_DOUBLEANIMATION_TO, Value::F64(100.0));
        set(&animation, PROP_TIMELINE_DURATION, duration_ms(1000));
        set(
            &animation,
            PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION,
            Value::Bool(true),
        );
        Storyboard::set_target(&animation, &object).expect("set target");
        Storyboard::set_target_property(&animation, "Value").expect("set target property");
        let storyboard = Storyboard::create();
        Storyboard::add_child(&storyboard, &animation).expect("add child");

        Storyboard::begin(&storyboard).expect("begin");
        tick(0);
        if skip_to_fill {
            Storyboard::skip_to_fill(&storyboard).expect("skip to fill");
            tick(16 * MS);
        } else {
            tick(1000 * MS);
        }
        assert_eq!(f64_of(&object, property), 100.0, "before: animated to 100");

        // Set a new local value.
        object.set_value(property, Value::F64(312.0)).expect("local set");
        assert_eq!(f64_of(&object, property), 312.0, "after: local value wins");
        Storyboard::stop(&storyboard).expect("stop");
    }
}

// ---- Color / Point / key-frame behaviour ---------------------------------------------------

#[test]
fn color_animation_interpolates_rgba_channels_linearly() {
    let (object, property) = color_target();
    let animation = ColorAnimation::create();
    set(
        &animation,
        PROP_COLORANIMATION_FROM,
        Value::Struct(StructValue::Color(Color {
            a: 0,
            r: 0,
            g: 0,
            b: 0,
        })),
    );
    set(
        &animation,
        PROP_COLORANIMATION_TO,
        Value::Struct(StructValue::Color(Color {
            a: 255,
            r: 255,
            g: 255,
            b: 255,
        })),
    );
    set(&animation, PROP_TIMELINE_DURATION, duration_ms(1000));
    set(
        &animation,
        PROP_COLORANIMATION_ENABLEDEPENDENTANIMATION,
        Value::Bool(true),
    );
    Storyboard::set_target(&animation, &object).expect("set target");
    Storyboard::set_target_property(&animation, "Value").expect("set target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("add child");

    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    assert_eq!(
        color_of(&object, property),
        Color {
            a: 0,
            r: 0,
            g: 0,
            b: 0
        }
    );
    tick(500 * MS);
    // Fixed-point blend: floor(0.5 * 256 + 0.5) = 128 of 256 -> (255 * 128) >> 8 = 127.
    assert_eq!(
        color_of(&object, property),
        Color {
            a: 127,
            r: 127,
            g: 127,
            b: 127
        }
    );
    tick(1000 * MS);
    assert_eq!(
        color_of(&object, property),
        Color {
            a: 255,
            r: 255,
            g: 255,
            b: 255
        }
    );
}

#[test]
fn color_animation_by_adds_channels_with_clamping() {
    let (object, property) = color_target();
    let animation = ColorAnimation::create();
    set(
        &animation,
        PROP_COLORANIMATION_FROM,
        Value::Struct(StructValue::Color(Color {
            a: 200,
            r: 100,
            g: 0,
            b: 250,
        })),
    );
    set(
        &animation,
        PROP_COLORANIMATION_BY,
        Value::Struct(StructValue::Color(Color {
            a: 100,
            r: 50,
            g: 10,
            b: 50,
        })),
    );
    set(&animation, PROP_TIMELINE_DURATION, duration_ms(1000));
    set(
        &animation,
        PROP_COLORANIMATION_ENABLEDEPENDENTANIMATION,
        Value::Bool(true),
    );
    Storyboard::set_target(&animation, &object).expect("set target");
    Storyboard::set_target_property(&animation, "Value").expect("set target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("add child");

    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    tick(1000 * MS);
    assert_eq!(
        color_of(&object, property),
        Color {
            a: 255,
            r: 150,
            g: 10,
            b: 255
        }
    );
}

#[test]
fn color_key_frame_animation_hits_each_key_time() {
    let (object, property) = color_target();
    let animation = ColorAnimationUsingKeyFrames::create();
    let collection = ColorAnimationUsingKeyFrames::key_frames(&animation).expect("KeyFrames");
    let frame = |color: Color, ms: i64| {
        let f = DiscreteColorKeyFrame::create();
        set(&f, PROP_COLORKEYFRAME_KEYTIME, key_time_ms(ms));
        set(
            &f,
            PROP_COLORKEYFRAME_VALUE,
            Value::Struct(StructValue::Color(color)),
        );
        key_frame_collection::add(&collection, &f).expect("add");
    };
    let red = Color {
        a: 255,
        r: 255,
        g: 0,
        b: 0,
    };
    let green = Color {
        a: 255,
        r: 0,
        g: 255,
        b: 0,
    };
    let blue = Color {
        a: 255,
        r: 0,
        g: 0,
        b: 255,
    };
    frame(red, 0);
    frame(green, 500);
    frame(blue, 1000);
    set(
        &animation,
        PROP_COLORANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION,
        Value::Bool(true),
    );
    Storyboard::set_target(&animation, &object).expect("set target");
    Storyboard::set_target_property(&animation, "Value").expect("set target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("add child");

    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    assert_eq!(color_of(&object, property), red);
    tick(499 * MS);
    assert_eq!(color_of(&object, property), red);
    tick(500 * MS);
    assert_eq!(color_of(&object, property), green);
    tick(999 * MS);
    assert_eq!(color_of(&object, property), green);
    tick(1000 * MS);
    assert_eq!(color_of(&object, property), blue);
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Filling
    );
}

#[test]
fn point_animation_interpolates_x_and_y_independently() {
    let (object, property) = point_target();
    let animation = PointAnimation::create();
    set(
        &animation,
        PROP_POINTANIMATION_FROM,
        Value::Struct(StructValue::Point(Point { x: 0.0, y: 10.0 })),
    );
    set(
        &animation,
        PROP_POINTANIMATION_TO,
        Value::Struct(StructValue::Point(Point { x: 100.0, y: 50.0 })),
    );
    set(&animation, PROP_TIMELINE_DURATION, duration_ms(1000));
    set(
        &animation,
        PROP_POINTANIMATION_ENABLEDEPENDENTANIMATION,
        Value::Bool(true),
    );
    Storyboard::set_target(&animation, &object).expect("set target");
    Storyboard::set_target_property(&animation, "Value").expect("set target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("add child");

    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    assert_eq!(point_of(&object, property), Point { x: 0.0, y: 10.0 });
    tick(250 * MS);
    assert_eq!(point_of(&object, property), Point { x: 25.0, y: 20.0 });
    tick(500 * MS);
    assert_eq!(point_of(&object, property), Point { x: 50.0, y: 30.0 });
    tick(1000 * MS);
    assert_eq!(point_of(&object, property), Point { x: 100.0, y: 50.0 });
}

#[test]
fn spline_point_key_frame_follows_its_key_spline() {
    let (object, property) = point_target();
    let animation = PointAnimationUsingKeyFrames::create();
    let collection = PointAnimationUsingKeyFrames::key_frames(&animation).expect("KeyFrames");
    let start = LinearPointKeyFrame::create();
    set(&start, PROP_POINTKEYFRAME_KEYTIME, key_time_ms(0));
    set(
        &start,
        PROP_POINTKEYFRAME_VALUE,
        Value::Struct(StructValue::Point(Point { x: 0.0, y: 0.0 })),
    );
    key_frame_collection::add(&collection, &start).expect("add");
    let end = SplinePointKeyFrame::create();
    set(&end, PROP_POINTKEYFRAME_KEYTIME, key_time_ms(1000));
    set(
        &end,
        PROP_POINTKEYFRAME_VALUE,
        Value::Struct(StructValue::Point(Point { x: 100.0, y: 0.0 })),
    );
    let spline = SplinePointKeyFrame::key_spline(&end).expect("default KeySpline");
    KeySpline::set_control_point1(&spline, Point { x: 0.25, y: 0.1 }).expect("cp1");
    KeySpline::set_control_point2(&spline, Point { x: 0.25, y: 1.0 }).expect("cp2");
    key_frame_collection::add(&collection, &end).expect("add");
    set(
        &animation,
        PROP_POINTANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION,
        Value::Bool(true),
    );
    Storyboard::set_target(&animation, &object).expect("set target");
    Storyboard::set_target_property(&animation, "Value").expect("set target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("add child");

    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    assert_eq!(point_of(&object, property).x, 0.0);
    tick(500 * MS);
    // Cubic Bezier (0.25, 0.1) (0.25, 1.0) at x = 0.5: y ~= 0.802403 (high-precision bisection).
    let x = point_of(&object, property).x;
    assert!(
        (x - 80.2403).abs() < 0.5,
        "spline point x at 0.5 = {x}, expected ~80.24"
    );
    tick(1000 * MS);
    assert!((point_of(&object, property).x - 100.0).abs() < 0.01);
}

#[test]
fn discrete_double_key_frame_holds_its_value_until_the_next_key_time() {
    let (object, property) = double_target();
    let animation = DoubleAnimationUsingKeyFrames::create();
    let collection = DoubleAnimationUsingKeyFrames::key_frames(&animation).expect("KeyFrames");
    let discrete = |value: f64, ms: i64| {
        let f = DiscreteDoubleKeyFrame::create();
        set(&f, PROP_DOUBLEKEYFRAME_KEYTIME, key_time_ms(ms));
        set(&f, PROP_DOUBLEKEYFRAME_VALUE, Value::F64(value));
        key_frame_collection::add(&collection, &f).expect("add");
    };
    discrete(10.0, 0);
    discrete(20.0, 1000);
    let linear = LinearDoubleKeyFrame::create();
    set(&linear, PROP_DOUBLEKEYFRAME_KEYTIME, key_time_ms(2000));
    set(&linear, PROP_DOUBLEKEYFRAME_VALUE, Value::F64(30.0));
    key_frame_collection::add(&collection, &linear).expect("add");
    set(
        &animation,
        PROP_DOUBLEANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION,
        Value::Bool(true),
    );
    Storyboard::set_target(&animation, &object).expect("set target");
    Storyboard::set_target_property(&animation, "Value").expect("set target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("add child");

    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    assert_eq!(f64_of(&object, property), 10.0);
    tick(500 * MS);
    assert_eq!(f64_of(&object, property), 10.0);
    tick(1000 * MS);
    assert_eq!(f64_of(&object, property), 20.0);
    tick(1500 * MS);
    assert_eq!(f64_of(&object, property), 25.0);
    tick(2000 * MS);
    assert_eq!(f64_of(&object, property), 30.0);
}

#[test]
fn easing_key_frame_applies_its_easing_function() {
    let (object, property) = double_target();
    let animation = DoubleAnimationUsingKeyFrames::create();
    let collection = DoubleAnimationUsingKeyFrames::key_frames(&animation).expect("KeyFrames");
    let first = LinearDoubleKeyFrame::create();
    set(&first, PROP_DOUBLEKEYFRAME_KEYTIME, key_time_ms(0));
    set(&first, PROP_DOUBLEKEYFRAME_VALUE, Value::F64(0.0));
    key_frame_collection::add(&collection, &first).expect("add");
    let eased = EasingDoubleKeyFrame::create();
    set(&eased, PROP_DOUBLEKEYFRAME_KEYTIME, key_time_ms(1000));
    set(&eased, PROP_DOUBLEKEYFRAME_VALUE, Value::F64(100.0));
    let cubic = uno_anim::CubicEase::create();
    uno_anim::EasingFunctionBase::set_easing_mode(&cubic, uno_anim::EasingMode::EaseIn)
        .expect("mode");
    set(
        &eased,
        PROP_EASINGDOUBLEKEYFRAME_EASINGFUNCTION,
        Value::Object(cubic),
    );
    key_frame_collection::add(&collection, &eased).expect("add");
    set(
        &animation,
        PROP_DOUBLEANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION,
        Value::Bool(true),
    );
    Storyboard::set_target(&animation, &object).expect("set target");
    Storyboard::set_target_property(&animation, "Value").expect("set target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("add child");

    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    assert_eq!(f64_of(&object, property), 0.0);
    tick(500 * MS);
    // EaseInCore(0.5) = 0.125 -> 12.5.
    assert_eq!(f64_of(&object, property), 12.5);
    tick(1000 * MS);
    assert_eq!(f64_of(&object, property), 100.0);
}

#[test]
fn key_frame_animation_refuses_from_to_by_writes() {
    // The public model's *UsingKeyFrames types derive from Timeline, not from the linear
    // animation class (WinUI's C++ CDoubleAnimationUsingKeyFrames derives from CDoubleAnimation
    // and refuses From/To/By in SetValue with E_INVALIDARG); the ported metadata answers the
    // same way: the properties are not on the type.
    let animation = DoubleAnimationUsingKeyFrames::create();
    for property in [
        PROP_DOUBLEANIMATION_FROM,
        PROP_DOUBLEANIMATION_TO,
        PROP_DOUBLEANIMATION_BY,
    ] {
        assert_eq!(
            animation.set_value(PropertyIndex(property), Value::F64(1.0)),
            Err(uno_props::PropertyError::NotOnType)
        );
    }
    // The linear class still accepts them.
    let linear = DoubleAnimation::create();
    linear
        .set_value(PropertyIndex(PROP_DOUBLEANIMATION_TO), Value::F64(1.0))
        .expect("linear To");
}

#[test]
fn key_frame_animations_are_registered_in_the_crate_vtable_slice() {
    let vtables = uno_anim::vtables();
    assert!(vtables.windows(2).all(|w| w[0].type_index.0 < w[1].type_index.0));
    for ty in [
        TYPE_DOUBLEANIMATIONUSINGKEYFRAMES,
        TYPE_COLORANIMATIONUSINGKEYFRAMES,
        TYPE_POINTANIMATIONUSINGKEYFRAMES,
        TYPE_OBJECTANIMATIONUSINGKEYFRAMES,
        TYPE_LINEARDOUBLEKEYFRAME,
        TYPE_DISCRETEOBJECTKEYFRAME,
        TYPE_DOUBLEKEYFRAMECOLLECTION,
    ] {
        assert!(
            vtables.iter().any(|v| v.type_index == TypeIndex(ty)),
            "type {ty} has no registered vtable"
        );
    }
    // A discrete key frame's key time is read through its base-class property.
    let frame = discrete_object_key_frame("v", 42);
    assert_eq!(
        uno_anim::key_frame::key_time_ticks(&frame),
        Some(42 * 10_000)
    );
    // next_tick_ns stays idle after the animation stops.
    assert_eq!(time_manager::next_tick_ns(), None);
}

// ---- Key-frame ordering: additional ordering guarantees ------------------------------------

#[test]
fn key_frame_ordering_sorts_reversed_frames() {
    let frames = NamedFrames::new(&[("e", 500), ("d", 400), ("c", 300), ("b", 200), ("a", 100)]);
    let ordered = order_by_key_time(&frames.frames());
    assert_eq!(frames.names(&ordered), "a,b,c,d,e");
    assert_eq!(max_key_time(&frames.frames()), Some(500 * 10_000));
}

#[test]
fn key_frame_ordering_keeps_equal_key_times_in_collection_order() {
    let frames = NamedFrames::new(&[("x1", 100), ("y1", 100), ("x2", 100), ("y2", 100)]);
    let ordered = order_by_key_time(&frames.frames());
    assert_eq!(frames.names(&ordered), "x1,y1,x2,y2");
    let last = last_at_max_key_time(&frames.frames()).expect("last");
    let first = first_at_max_key_time(&frames.frames()).expect("first");
    assert_eq!(frames.name_of(&last), "y2");
    assert_eq!(frames.name_of(&first), "x1");
}

#[test]
fn key_frame_ordering_handles_empty_and_single_frame_sets() {
    let empty: Vec<Strong<DependencyObject>> = Vec::new();
    assert_eq!(max_key_time(&empty), None);
    assert!(order_by_key_time(&empty).is_empty());

    let frames = NamedFrames::new(&[("solo", 250)]);
    let ordered = order_by_key_time(&frames.frames());
    assert_eq!(frames.names(&ordered), "solo");
    assert_eq!(max_key_time(&frames.frames()), Some(250 * 10_000));
}

#[test]
fn key_frame_ordering_works_across_key_frame_kinds() {
    let color = DiscreteColorKeyFrame::create();
    set(&color, PROP_COLORKEYFRAME_KEYTIME, key_time_ms(300));
    let double = LinearDoubleKeyFrame::create();
    set(&double, PROP_DOUBLEKEYFRAME_KEYTIME, key_time_ms(100));
    let point = LinearPointKeyFrame::create();
    set(&point, PROP_POINTKEYFRAME_KEYTIME, key_time_ms(200));
    let frames = vec![color, double, point];
    let ordered = order_by_key_time(&frames);
    assert_eq!(
        uno_anim::key_frame::key_time_ticks(&ordered[0]),
        Some(100 * 10_000)
    );
    assert_eq!(
        uno_anim::key_frame::key_time_ticks(&ordered[2]),
        Some(300 * 10_000)
    );
}

// ---- Object animation: always allowed as a dependent animation -----------------------------

#[test]
fn object_animation_ticks_as_an_allowed_dependent_animation_without_opt_in() {
    let (object, property) = object_target();
    let (storyboard, animation) = object_storyboard(&object, &[("on", 0), ("off", 500)]);
    // No EnableDependentAnimation is set: the object key-frame animation still ticks.
    assert!(!ObjectAnimationUsingKeyFrames::enable_dependent_animation(&animation));
    assert!(uno_anim::animation::is_allowed_dependent_animation(&animation));

    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    assert_eq!(object.get_value(property), text("on"));
    tick(500 * MS);
    assert_eq!(object.get_value(property), text("off"));
    Storyboard::stop(&storyboard).expect("stop");
}

// ---- Numbers that the target refuses (D-03, plan 28-06) ------------------------------------

/// An animation of `property` of a Rectangle from `from` to `to` in a second.
fn animation_of(
    target: &Strong<DependencyObject>,
    property: &str,
    from: Option<f64>,
    to: f64,
) -> Strong<DependencyObject> {
    let animation = DoubleAnimation::create();
    if let Some(from) = from {
        set(&animation, PROP_DOUBLEANIMATION_FROM, Value::F64(from));
    }
    set(&animation, PROP_DOUBLEANIMATION_TO, Value::F64(to));
    set(&animation, PROP_TIMELINE_DURATION, duration_ms(1000));
    set(&animation, PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION, Value::Bool(true));
    Storyboard::set_target(&animation, target).expect("set target");
    Storyboard::set_target_property(&animation, property).expect("set target property");
    animation
}

fn rectangle() -> Strong<DependencyObject> {
    DependencyObject::with_type(TypeIndex(TYPE_RECTANGLE), &TARGET_VTABLE)
}

fn storyboard_of(animations: &[Strong<DependencyObject>]) -> Strong<DependencyObject> {
    let storyboard = Storyboard::create();
    for animation in animations {
        Storyboard::add_child(&storyboard, animation).expect("add child");
    }
    storyboard
}

#[test]
fn an_animation_to_a_number_that_is_refused_keeps_the_last_value() {
    for number in [f64::NAN, f64::INFINITY, 1e300] {
        let object = rectangle();
        let thickness = PropertyIndex(PROP_SHAPE_STROKETHICKNESS);
        let radius = PropertyIndex(PROP_RECTANGLE_RADIUSX);
        object.set_value(thickness, Value::F64(3.0)).expect("its own value");

        // 3, then 7 from 200 ms on. From 400 ms on the way to the number gives no number either.
        let bad = DoubleAnimationUsingKeyFrames::create();
        let frames = DoubleAnimationUsingKeyFrames::key_frames(&bad).expect("KeyFrames");
        for (ms, value) in [(200, 7.0), (400, 9.0), (1000, number)] {
            let frame = DiscreteDoubleKeyFrame::create();
            set(&frame, PROP_DOUBLEKEYFRAME_KEYTIME, key_time_ms(ms));
            set(&frame, PROP_DOUBLEKEYFRAME_VALUE, Value::F64(value));
            key_frame_collection::add(&frames, &frame).expect("add");
        }
        set(&bad, PROP_DOUBLEANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION, Value::Bool(true));
        Storyboard::set_target(&bad, &object).expect("set target");
        Storyboard::set_target_property(&bad, "StrokeThickness").expect("set target property");

        // The bad one comes first, so the ordinary one runs after it in each tick.
        let storyboard = storyboard_of(&[bad, animation_of(&object, "RadiusX", Some(0.0), 100.0)]);
        COMPLETED.set(0);
        register_completed_callback(&storyboard, count_completed, std::ptr::null_mut(), None);
        Storyboard::begin(&storyboard).expect("begin");
        for (ms, expected) in [(0, 3.0), (250, 7.0), (500, 7.0), (900, 7.0), (1000, 7.0)] {
            tick(ms * MS);
            assert_eq!(f64_of(&object, thickness), expected, "{number} at {ms} ms");
            assert_eq!(f64_of(&object, radius), ms as f64 / 10.0, "the other one at {ms} ms");
        }
        assert_eq!(completed_count(), 1, "the storyboard completes");
        Storyboard::stop(&storyboard).expect("stop");
        assert_eq!(f64_of(&object, thickness), 3.0, "its own value again");
    }
}

/// An animation from the first tick on to NaN never writes: the property has its own value.
#[test]
fn an_animation_that_has_only_refused_numbers_writes_nothing() {
    let object = rectangle();
    let thickness = PropertyIndex(PROP_SHAPE_STROKETHICKNESS);
    object.set_value(thickness, Value::F64(3.0)).expect("its own value");
    let storyboard = storyboard_of(&[animation_of(&object, "StrokeThickness", None, f64::NAN)]);
    Storyboard::begin(&storyboard).expect("begin");
    for ms in [0, 500, 1000] {
        tick(ms * MS);
        assert_eq!(f64_of(&object, thickness), 3.0);
        assert!(!object.is_animated(thickness));
    }
    Storyboard::stop(&storyboard).expect("stop");
    assert_eq!(f64_of(&object, thickness), 3.0);
}

#[test]
fn an_ease_that_swings_below_zero_leaves_the_last_width() {
    let object = rectangle();
    let width = PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH);
    let animation = animation_of(&object, "Width", Some(10.0), 100.0);
    let ease = uno_anim::BackEase::create();
    uno_anim::EasingFunctionBase::set_easing_mode(&ease, uno_anim::EasingMode::EaseIn).expect("mode");
    set(&ease, PROP_BACKEASE_AMPLITUDE, Value::F64(3.0));
    set(&animation, PROP_DOUBLEANIMATION_EASINGFUNCTION, Value::Object(ease));
    let storyboard = storyboard_of(&[animation]);
    Storyboard::begin(&storyboard).expect("begin");
    let mut last = f64::NAN;
    let mut kept = 0;
    for ms in (0..=1000).step_by(50) {
        tick(ms * MS);
        // BackEase.EaseInCore: t^3 - t * amplitude * sin(pi * t).
        let t = ms as f64 / 1000.0;
        let value = 10.0 + 90.0 * (t.powi(3) - t * 3.0 * (std::f64::consts::PI * t).sin());
        let now = f64_of(&object, width);
        if value < 0.0 {
            assert_eq!(now, last, "{value} at {ms} ms is refused");
            kept += 1;
        } else {
            assert!((now - value).abs() < 1e-3, "{now} at {ms} ms, not {value}");
        }
        last = now;
    }
    assert!(kept > 3, "the ease swings below 0");
    assert!((last - 100.0).abs() < 1e-3, "{last} at the end");
}
