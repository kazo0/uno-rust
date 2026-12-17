//! Easing functions and KeySpline against Uno's UWP-generated oracle (ANIM-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/animation/EasingFunctions.cpp
//!   winui@14364e6c src/dxaml/xcp/components/animation/KeySpline.cpp
//!   winui@14364e6c src/dxaml/xcp/core/animation/DoubleAnimation.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml_Media_Animation/Given_Ease.cs
//!
//! Uno's `IEasingFunction.Ease(currentTime, startValue, finalValue, duration)` is
//! `startValue + Ease(currentTime / duration) * (finalValue - startValue)`; the rows below use
//! the same 100..200 range and 0.1 tolerance the UWP-generated oracle asserts.

use std::cell::Cell;

use uno_anim::easing_functions::{self, ease, SineEase};
use uno_anim::time_manager::tick;
use uno_anim::{CubicEase, DoubleAnimation, EasingFunctionBase, EasingMode, Storyboard};
use uno_base::Strong;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_DOUBLEANIMATION_EASINGFUNCTION, PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION,
    PROP_DOUBLEANIMATION_TO, PROP_TIMELINE_DURATION,
    TYPE_DEPENDENCYOBJECT, VALUE_KIND_F64,
};
use uno_props::{ClassVTable, DependencyObject, DependencyProperty, PropertyMetadata, StructValue, Value};
use uno_types::Duration;

static TARGET_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

thread_local! {
    static TYPE_COUNTER: Cell<u32> = const { Cell::new(0) };
}

const MS: u64 = 1_000_000;

/// Uno's `AssertEase`: `easingFunction.Ease(normalizedTime, start, end, 1.0)`.
fn assert_ease(
    easing: &DependencyObject,
    normalized_time: f64,
    expected: f64,
    start: f64,
    end: f64,
) {
    let actual = start + f64::from(ease(easing, normalized_time as f32)) * (end - start);
    assert!(
        (actual - expected).abs() < 0.1,
        "Ease({normalized_time}) = {actual}, expected {expected}"
    );
}

fn target() -> (Strong<DependencyObject>, PropertyIndex) {
    let n = TYPE_COUNTER.with(|c| {
        c.set(c.get() + 1);
        c.get()
    });
    let ty = register_type(
        &format!("Uno.Anim.Tests.EasingTarget{n}"),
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

fn duration_ms(ms: i64) -> Value {
    Value::Struct(StructValue::Duration(Duration::TimeSpan(ms * 10_000)))
}

// ---- Given_Ease rows ported in this commit (the rest land with KeySpline) ------------------

#[test]
fn when_cubic_ease() {
    let sut = CubicEase::create();
    let (start, end) = (100.0, 200.0);
    assert_ease(&sut, 0.0, 100.0, start, end);
    assert_ease(&sut, 0.2, 148.79999756813, start, end);
    assert_ease(&sut, 0.4, 178.3999979496, start, end);
    assert_ease(&sut, 0.6, 193.599998950958, start, end);
    assert_ease(&sut, 0.8, 199.199998378754, start, end);
    assert_ease(&sut, 1.0, 200.0, start, end);
}

#[test]
fn when_quadratic_ease() {
    let sut = uno_anim::QuadraticEase::create();
    let (start, end) = (100.0, 200.0);
    assert_ease(&sut, 0.0, 100.0, start, end);
    assert_ease(&sut, 0.2, 135.999995470047, start, end);
    assert_ease(&sut, 0.4, 163.999998569489, start, end);
    assert_ease(&sut, 0.6, 184.00000333786, start, end);
    assert_ease(&sut, 0.8, 195.999997854233, start, end);
    assert_ease(&sut, 1.0, 200.0, start, end);
}

#[test]
fn when_sine_ease() {
    let sut = SineEase::create();
    let (start, end) = (100.0, 200.0);
    assert_ease(&sut, 0.0, 100.0, start, end);
    assert_ease(&sut, 0.2, 130.901694297791, start, end);
    assert_ease(&sut, 0.4, 158.778524398804, start, end);
    assert_ease(&sut, 0.6, 180.901706218719, start, end);
    assert_ease(&sut, 0.8, 195.105654001236, start, end);
    assert_ease(&sut, 1.0, 200.0, start, end);
}

// ---- Tracer: a full DoubleAnimation with CubicEase EaseIn on the fake clock ----------------

#[test]
fn tracer_double_animation_with_cubic_ease_in_runs_on_the_fake_clock() {
    let (object, property) = target();
    let animation = DoubleAnimation::create();
    let set = |property: u32, value: Value| {
        animation
            .set_value(PropertyIndex(property), value)
            .expect("set property");
    };
    set(PROP_DOUBLEANIMATION_TO, Value::F64(10.0));
    set(PROP_TIMELINE_DURATION, duration_ms(1000));
    set(
        PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION,
        Value::Bool(true),
    );
    let ease = CubicEase::create();
    EasingFunctionBase::set_easing_mode(&ease, EasingMode::EaseIn).expect("set EasingMode");
    set(PROP_DOUBLEANIMATION_EASINGFUNCTION, Value::Object(ease));
    Storyboard::set_target(&animation, &object).expect("set target");
    Storyboard::set_target_property(&animation, "Value").expect("set target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("add child");

    Storyboard::begin(&storyboard).expect("begin");
    tick(0);
    assert_eq!(value(&object, property), 0.0);
    // CubicEase EaseIn: progress^3. At 0.25 -> 0.015625 -> 0.15625; 0.5 -> 0.125 -> 1.25;
    // 0.75 -> 0.421875 -> 4.21875 (all exact in f32).
    tick(250 * MS);
    assert_eq!(value(&object, property), f64::from(0.15625f32));
    tick(500 * MS);
    assert_eq!(value(&object, property), f64::from(1.25f32));
    tick(750 * MS);
    assert_eq!(value(&object, property), f64::from(4.21875f32));
    tick(1000 * MS);
    assert_eq!(value(&object, property), 10.0);
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        uno_anim::ClockState::Filling
    );
}

#[test]
fn easing_functions_are_registered_in_the_crate_vtable_slice() {
    // Every concrete easing type resolves to its vtable and activates through the crate list.
    let vtables = uno_anim::vtables();
    assert!(vtables.windows(2).all(|w| w[0].type_index.0 < w[1].type_index.0));
    let sine = SineEase::class_vtable();
    assert_eq!(sine.type_index, TypeIndex(uno_meta::tables::TYPE_SINEEASE));
    assert!(sine.create.is_some());
    // `easing_functions::ease` on the abstract default falls back to linear.
    assert_eq!(easing_functions::ease_value(None, 0.42), 0.42);
}
