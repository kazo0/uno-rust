//! Easing functions and KeySpline against Uno's UWP-generated oracle (ANIM-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/animation/EasingFunctions.cpp
//!   winui@14364e6c src/dxaml/xcp/components/animation/KeySpline.cpp
//!   winui@14364e6c src/dxaml/xcp/core/animation/DoubleAnimation.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml_Media_Animation/Given_Ease.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Animations/Given_KeySpline.cs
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

// ---- Remaining Given_Ease rows -------------------------------------------------------------

#[test]
fn when_bounce_ease_final_value_greater_than_initial() {
    let sut = uno_anim::BounceEase::create();
    let (start, end) = (100.0, 200.0);
    assert_ease(&sut, 0.0, 100.0, start, end);
    assert_ease(&sut, 0.2, 130.24999499321, start, end);
    assert_ease(&sut, 0.4, 182.000029087067, start, end);
    assert_ease(&sut, 0.6, 154.50000166893, start, end);
    assert_ease(&sut, 0.8, 175.999999046326, start, end);
    assert_ease(&sut, 1.0, 200.0, start, end);
}

#[test]
fn when_bounce_ease_final_value_lower_than_initial() {
    let sut = uno_anim::BounceEase::create();
    let (start, end) = (200.0, 100.0);
    assert_ease(&sut, 0.0, 200.0, start, end);
    assert_ease(&sut, 0.2, 169.75000500679, start, end);
    assert_ease(&sut, 0.4, 117.999970912933, start, end);
    assert_ease(&sut, 0.6, 145.49999833107, start, end);
    assert_ease(&sut, 0.8, 124.000000953674, start, end);
    assert_ease(&sut, 1.0, 100.0, start, end);
}

#[test]
fn when_back_ease_amplitude_1() {
    let sut = uno_anim::BackEase::create();
    let (start, end) = (100.0, 200.0);
    assert_eq!(
        sut.get_value(PropertyIndex(uno_meta::tables::PROP_BACKEASE_AMPLITUDE)),
        Value::F64(1.0)
    );
    assert_ease(&sut, 0.0, 99.999988079071, start, end);
    assert_ease(&sut, 0.2, 195.822811126709, start, end);
    assert_ease(&sut, 0.4, 235.463392734528, start, end);
    assert_ease(&sut, 0.6, 231.642258167267, start, end);
    assert_ease(&sut, 0.8, 210.955703258514, start, end);
    assert_ease(&sut, 1.0, 200.0, start, end);
}

#[test]
fn when_back_ease_amplitude_4() {
    let sut = uno_anim::BackEase::create();
    sut.set_value(
        PropertyIndex(uno_meta::tables::PROP_BACKEASE_AMPLITUDE),
        Value::F64(4.0),
    )
    .expect("Amplitude");
    let (start, end) = (100.0, 200.0);
    assert_ease(&sut, 0.0, 99.9999642372131, start, end);
    assert_ease(&sut, 0.2, 336.891269683838, start, end);
    assert_ease(&sut, 0.4, 406.653571128845, start, end);
    assert_ease(&sut, 0.6, 345.769023895264, start, end);
    assert_ease(&sut, 0.8, 246.222817897797, start, end);
    assert_ease(&sut, 1.0, 200.0, start, end);
}

#[test]
fn when_circle_ease() {
    let sut = uno_anim::CircleEase::create();
    let (start, end) = (100.0, 200.0);
    assert_ease(&sut, 0.0, 100.0, start, end);
    assert_ease(&sut, 0.2, 159.999996423721, start, end);
    assert_ease(&sut, 0.4, 180.000001192093, start, end);
    assert_ease(&sut, 0.6, 191.651517152786, start, end);
    assert_ease(&sut, 0.8, 197.979587316513, start, end);
    assert_ease(&sut, 1.0, 200.0, start, end);
}

#[test]
fn when_elastic_ease() {
    let sut = uno_anim::ElasticEase::create();
    let (start, end) = (100.0, 200.0);
    assert_ease(&sut, 0.0, 100.0, start, end);
    assert_ease(&sut, 0.2, 230.86884021759, start, end);
    assert_ease(&sut, 0.4, 208.175933361053, start, end);
    assert_ease(&sut, 0.6, 188.438564538956, start, end);
    assert_ease(&sut, 0.8, 203.484880924225, start, end);
    assert_ease(&sut, 1.0, 200.0, start, end);
}

#[test]
fn when_elastic_ease_oscillations_apringiness() {
    // Upstream method name keeps the `Apringiness` typo.
    let sut = uno_anim::ElasticEase::create();
    sut.set_value(
        PropertyIndex(uno_meta::tables::PROP_ELASTICEASE_OSCILLATIONS),
        Value::I32(7),
    )
    .expect("Oscillations");
    sut.set_value(
        PropertyIndex(uno_meta::tables::PROP_ELASTICEASE_SPRINGINESS),
        Value::F64(10.0),
    )
    .expect("Springiness");
    let (start, end) = (100.0, 200.0);
    assert_ease(&sut, 0.0, 100.0, start, end);
    assert_ease(&sut, 0.2, 212.867403030396, start, end);
    assert_ease(&sut, 0.4, 198.521840572357, start, end);
    assert_ease(&sut, 0.6, 200.143039226532, start, end);
    assert_ease(&sut, 0.8, 199.991035461426, start, end);
    assert_ease(&sut, 1.0, 200.0, start, end);
}

#[test]
fn when_exponential_ease() {
    let sut = uno_anim::ExponentialEase::create();
    let (start, end) = (100.0, 200.0);
    assert_ease(&sut, 0.0, 100.0, start, end);
    assert_ease(&sut, 0.2, 138.128066062927, start, end);
    assert_ease(&sut, 0.4, 163.686072826385, start, end);
    assert_ease(&sut, 0.6, 180.818122625351, start, end);
    assert_ease(&sut, 0.8, 192.302078008652, start, end);
    assert_ease(&sut, 1.0, 200.0, start, end);
}

#[test]
fn when_exponential_ease_zero_exponent() {
    let sut = uno_anim::ExponentialEase::create();
    sut.set_value(
        PropertyIndex(uno_meta::tables::PROP_EXPONENTIALEASE_EXPONENT),
        Value::F64(0.0),
    )
    .expect("Exponent");
    let (start, end) = (100.0, 200.0);
    assert_ease(&sut, 0.0, 100.0, start, end);
    assert_ease(&sut, 0.2, 119.999998807907, start, end);
    assert_ease(&sut, 0.4, 139.999997615814, start, end);
    assert_ease(&sut, 0.6, 160.000002384186, start, end);
    assert_ease(&sut, 0.8, 180.000001192093, start, end);
    assert_ease(&sut, 1.0, 200.0, start, end);
}

#[test]
fn when_power_ease() {
    let sut = uno_anim::PowerEase::create();
    let (start, end) = (100.0, 200.0);
    assert_ease(&sut, 0.0, 100.0, start, end);
    assert_ease(&sut, 0.2, 135.999995470047, start, end);
    assert_ease(&sut, 0.4, 163.999998569489, start, end);
    assert_ease(&sut, 0.6, 184.00000333786, start, end);
    assert_ease(&sut, 0.8, 195.999997854233, start, end);
    assert_ease(&sut, 1.0, 200.0, start, end);
}

#[test]
fn when_power_ease_zero_power() {
    let sut = uno_anim::PowerEase::create();
    sut.set_value(
        PropertyIndex(uno_meta::tables::PROP_POWEREASE_POWER),
        Value::F64(0.0),
    )
    .expect("Power");
    let (start, end) = (100.0, 200.0);
    assert_ease(&sut, 0.0, 100.0, start, end);
    assert_ease(&sut, 0.2, 100.0, start, end);
    assert_ease(&sut, 0.4, 100.0, start, end);
    assert_ease(&sut, 0.6, 100.0, start, end);
    assert_ease(&sut, 0.8, 100.0, start, end);
    assert_ease(&sut, 1.0, 100.0, start, end);
}

#[test]
fn when_power_ease_negative_power() {
    let sut = uno_anim::PowerEase::create();
    sut.set_value(
        PropertyIndex(uno_meta::tables::PROP_POWEREASE_POWER),
        Value::F64(-10.0),
    )
    .expect("Power");
    let (start, end) = (100.0, 200.0);
    assert_ease(&sut, 0.0, 100.0, start, end);
    assert_ease(&sut, 0.2, 100.0, start, end);
    assert_ease(&sut, 0.4, 100.0, start, end);
    assert_ease(&sut, 0.6, 100.0, start, end);
    assert_ease(&sut, 0.8, 100.0, start, end);
    assert_ease(&sut, 1.0, 100.0, start, end);
}

#[test]
fn when_quartic_ease() {
    let sut = uno_anim::QuarticEase::create();
    let (start, end) = (100.0, 200.0);
    assert_ease(&sut, 0.0, 100.0, start, end);
    assert_ease(&sut, 0.2, 159.039998054504, start, end);
    assert_ease(&sut, 0.4, 187.039995193481, start, end);
    assert_ease(&sut, 0.6, 197.43999838829, start, end);
    assert_ease(&sut, 0.8, 199.839997291565, start, end);
    assert_ease(&sut, 1.0, 200.0, start, end);
}

#[test]
fn when_quintic_ease() {
    let sut = uno_anim::QuinticEase::create();
    let (start, end) = (100.0, 200.0);
    assert_ease(&sut, 0.0, 100.0, start, end);
    assert_ease(&sut, 0.2, 167.232000827789, start, end);
    assert_ease(&sut, 0.4, 192.223995923996, start, end);
    assert_ease(&sut, 0.6, 198.975998163223, start, end);
    assert_ease(&sut, 0.8, 199.96799826622, start, end);
    assert_ease(&sut, 1.0, 200.0, start, end);
}

// ---- Given_KeySpline -----------------------------------------------------------------------

/// High-precision cubic-Bezier reference samples at x = k * 0.05 (bisection on X(t), evaluated
/// in `f64`), one row per upstream `[DataRow(x1, y1, x2, y2)]`. Uno's `Given_KeySpline` is
/// `#if false // requires WPF to run`, so the reference values stand in for WPF.
type KeySplineRow = ((f64, f64, f64, f64), [f64; 21]);
const KEY_SPLINE_ROWS: [KeySplineRow; 11] = [
    ((0.0, 0.0, 1.0, 1.0), [0.000000, 0.050000, 0.100000, 0.150000, 0.200000, 0.250000, 0.300000, 0.350000, 0.400000, 0.450000, 0.500000, 0.550000, 0.600000, 0.650000, 0.700000, 0.750000, 0.800000, 0.850000, 0.900000, 0.950000, 1.000000]),
    ((0.0, 1.0, 1.0, 0.0), [0.000000, 0.306051, 0.387400, 0.433207, 0.461422, 0.479055, 0.489772, 0.495831, 0.498793, 0.499851, 0.500000, 0.500149, 0.501207, 0.504169, 0.510228, 0.520945, 0.538578, 0.566793, 0.612600, 0.693949, 1.000000]),
    ((1.0, 1.0, 1.0, 1.0), [0.000000, 0.050000, 0.100000, 0.150000, 0.200000, 0.250000, 0.300000, 0.350000, 0.400000, 0.450000, 0.500000, 0.550000, 0.600000, 0.650000, 0.700000, 0.750000, 0.800000, 0.850000, 0.900000, 0.950000, 1.000000]),
    ((0.25, 0.5, 0.5, 0.75), [0.000000, 0.096603, 0.186239, 0.268841, 0.344572, 0.413786, 0.476967, 0.534668, 0.587466, 0.635927, 0.680578, 0.721902, 0.760329, 0.796239, 0.829962, 0.861785, 0.891957, 0.920691, 0.948174, 0.974564, 1.000000]),
    ((1.0, 0.0, 0.95, 0.0), [0.000000, 0.000005, 0.000041, 0.000148, 0.000373, 0.000776, 0.001436, 0.002450, 0.003948, 0.006100, 0.009136, 0.013374, 0.019264, 0.027470, 0.039013, 0.055566, 0.080108, 0.118644, 0.186048, 0.338089, 1.000000]),
    ((1.0, 0.0, 1.0, 1.0), [0.000000, 0.000852, 0.003491, 0.008049, 0.014678, 0.023555, 0.034879, 0.048889, 0.065864, 0.086138, 0.110118, 0.138310, 0.171349, 0.210067, 0.255579, 0.309449, 0.374014, 0.453068, 0.553670, 0.692837, 1.000000]),
    ((0.1, 0.9, 0.2, 1.0), [0.000000, 0.368536, 0.585273, 0.713087, 0.794394, 0.849470, 0.888456, 0.916901, 0.938083, 0.954072, 0.966236, 0.975521, 0.982598, 0.987961, 0.991978, 0.994933, 0.997042, 0.998479, 0.999381, 0.999858, 1.000000]),
    ((0.6, 0.0, 0.9, 0.0), [0.000000, 0.000022, 0.000187, 0.000661, 0.001642, 0.003371, 0.006137, 0.010294, 0.016277, 0.024632, 0.036047, 0.051407, 0.071874, 0.099008, 0.134966, 0.182849, 0.247340, 0.336021, 0.462461, 0.655361, 1.000000]),
    ((0.2, 0.6, 0.3, 0.9), [0.000000, 0.148714, 0.289137, 0.413464, 0.517914, 0.603208, 0.672344, 0.728640, 0.774924, 0.813392, 0.845694, 0.873069, 0.896450, 0.916550, 0.933923, 0.949001, 0.962129, 0.973586, 0.983597, 0.992351, 1.000000]),
    ((0.1, 0.9, 0.2, 1.0), [0.000000, 0.368536, 0.585273, 0.713087, 0.794394, 0.849470, 0.888456, 0.916901, 0.938083, 0.954072, 0.966236, 0.975521, 0.982598, 0.987961, 0.991978, 0.994933, 0.997042, 0.998479, 0.999381, 0.999858, 1.000000]),
    ((0.5, 0.1, 0.5, 0.9), [0.000000, 0.012790, 0.031698, 0.057624, 0.091596, 0.134714, 0.188021, 0.252209, 0.327092, 0.410932, 0.500000, 0.589068, 0.672908, 0.747791, 0.811979, 0.865286, 0.908404, 0.942376, 0.968302, 0.987210, 1.000000]),
];

#[test]
fn when_matching() {
    for ((x1, y1, x2, y2), expected) in KEY_SPLINE_ROWS {
        let spline = uno_anim::KeySpline::create();
        uno_anim::KeySpline::set_control_point1(&spline, uno_types::Point { x: x1, y: y1 })
            .expect("control point 1");
        uno_anim::KeySpline::set_control_point2(&spline, uno_types::Point { x: x2, y: y2 })
            .expect("control point 2");
        let mut last = 0.0;
        for (k, &want) in expected.iter().enumerate() {
            let x = k as f32 * 0.05;
            let got = f64::from(uno_anim::KeySpline::get_spline_progress(&spline, x));
            assert!(
                (got - want).abs() < 0.005,
                "[{x1};{y1}]/[{x2};{y2}] at x={x}: got {got}, expected {want}"
            );
            last = got;
        }
        assert!((last - 1.0).abs() < 0.00005, "end value {last}");
    }
}

#[test]
fn key_spline_rejects_control_points_outside_unit_square() {
    let spline = uno_anim::KeySpline::create();
    // Defaults: (0,0) and (1,1).
    assert_eq!(
        uno_anim::KeySpline::control_point1(&spline),
        uno_types::Point { x: 0.0, y: 0.0 }
    );
    assert_eq!(
        uno_anim::KeySpline::control_point2(&spline),
        uno_types::Point { x: 1.0, y: 1.0 }
    );
    for bad in [
        uno_types::Point { x: -0.1, y: 0.5 },
        uno_types::Point { x: 0.5, y: 1.1 },
        uno_types::Point { x: f64::NAN, y: 0.5 },
    ] {
        assert_eq!(
            uno_anim::KeySpline::set_control_point1(&spline, bad),
            Err(uno_props::PropertyError::InvalidValue)
        );
        assert_eq!(
            uno_anim::KeySpline::set_control_point2(&spline, bad),
            Err(uno_props::PropertyError::InvalidValue)
        );
    }
    // A valid write is accepted.
    uno_anim::KeySpline::set_control_point1(&spline, uno_types::Point { x: 0.25, y: 0.1 })
        .expect("valid point");
}
