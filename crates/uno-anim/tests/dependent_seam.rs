//! The dependent/independent animation seam (ANIM-04): a continuous animation of a property
//! that cannot animate independently is a no-op unless it opts in with
//! `EnableDependentAnimation`; zero-duration animations always run; everything that runs ticks
//! on the UI thread inside `time_manager::tick` (no compositor offload, ANIM-05 is v2).
//!
//! Upstream behaviour: winui@14364e6c `animation.cpp` (`ShouldTickOnUIThread`,
//! `IsAllowedDependentAnimation`, `FindIndependentAnimationTargets`) and `DoubleAnimation.cpp`
//! (`FindIndependentAnimationTargetsRecursive`, the approved property list).

use uno_anim::animation::{find_independent_animation_targets, is_allowed_dependent_animation};
use uno_anim::time_manager::tick;
use uno_anim::{DoubleAnimation, Storyboard};
use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_CANVAS_LEFT, PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION, PROP_DOUBLEANIMATION_FROM,
    PROP_DOUBLEANIMATION_TO, PROP_FRAMEWORKELEMENT_WIDTH, PROP_TIMELINE_DURATION,
    PROP_TRANSLATETRANSFORM_X, PROP_UIELEMENT_OPACITY, TYPE_CANVAS, TYPE_FRAMEWORKELEMENT,
    TYPE_TRANSLATETRANSFORM,
};
use uno_props::{ClassVTable, DependencyObject, StructValue, Value};
use uno_types::Duration;

static VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    ..ClassVTable::EMPTY
};

const MS: u64 = 1_000_000;

fn object_of(ty: u32) -> Strong<DependencyObject> {
    DependencyObject::with_type(TypeIndex(ty), &VTABLE)
}

fn f64_of(object: &DependencyObject, property: u32) -> f64 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(v) => v,
        other => panic!("expected a double, got {other:?}"),
    }
}

/// A one-second From/To animation of `path` on `target`, begun at host time 0.
fn run(
    target: &Strong<DependencyObject>,
    path: &str,
    from: f64,
    to: f64,
    duration_ms: i64,
    enable_dependent: bool,
) -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let animation = DoubleAnimation::create();
    let set = |property: u32, value: Value| {
        animation
            .set_value(PropertyIndex(property), value)
            .expect("set");
    };
    set(PROP_DOUBLEANIMATION_FROM, Value::F64(from));
    set(PROP_DOUBLEANIMATION_TO, Value::F64(to));
    set(
        PROP_TIMELINE_DURATION,
        Value::Struct(StructValue::Duration(Duration::TimeSpan(
            duration_ms * 10_000,
        ))),
    );
    set(
        PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION,
        Value::Bool(enable_dependent),
    );
    Storyboard::set_target(&animation, target).unwrap();
    Storyboard::set_target_property(&animation, path).unwrap();
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).unwrap();
    Storyboard::begin(&storyboard).unwrap();
    tick(0);
    (storyboard, animation)
}

#[test]
fn dependent_layout_property_no_opt_in_is_a_no_op() {
    let element = object_of(TYPE_FRAMEWORKELEMENT);
    element
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(40.0))
        .unwrap();
    let (storyboard, animation) = run(&element, "Width", 0.0, 100.0, 1000, false);
    for t in [100, 500, 1000, 1500] {
        tick(t * MS);
        assert_eq!(f64_of(&element, PROP_FRAMEWORKELEMENT_WIDTH), 40.0);
        assert!(!element.is_animated(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)));
    }
    assert!(!is_allowed_dependent_animation(&animation));
    assert!(!find_independent_animation_targets(
        &animation,
        &element,
        PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)
    ));
    // The storyboard's own clock still runs to its end.
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        uno_anim::ClockState::Filling
    );
}

#[test]
fn enable_dependent_animation_animates_layout_property() {
    let element = object_of(TYPE_FRAMEWORKELEMENT);
    run(&element, "Width", 0.0, 100.0, 1000, true);
    tick(500 * MS);
    assert_eq!(f64_of(&element, PROP_FRAMEWORKELEMENT_WIDTH), 50.0);
}

#[test]
fn independent_property_opacity_animates_without_opt_in() {
    let element = object_of(TYPE_FRAMEWORKELEMENT);
    let (_, animation) = run(&element, "(UIElement.Opacity)", 1.0, 0.0, 1000, false);
    tick(250 * MS);
    assert_eq!(f64_of(&element, PROP_UIELEMENT_OPACITY), 0.75);
    assert!(find_independent_animation_targets(
        &animation,
        &element,
        PropertyIndex(PROP_UIELEMENT_OPACITY)
    ));
}

#[test]
fn zero_duration_dependent_animation_is_allowed() {
    let element = object_of(TYPE_FRAMEWORKELEMENT);
    let (_, animation) = run(&element, "Width", 0.0, 80.0, 0, false);
    assert!(is_allowed_dependent_animation(&animation));
    assert_eq!(f64_of(&element, PROP_FRAMEWORKELEMENT_WIDTH), 80.0);
}

#[test]
fn independent_property_canvas_left_requires_a_canvas_parent() {
    let canvas = object_of(TYPE_CANVAS);
    let child = object_of(TYPE_FRAMEWORKELEMENT);
    child.set_parent(Some(&canvas));
    run(&child, "(Canvas.Left)", 0.0, 100.0, 1000, false);
    tick(500 * MS);
    assert_eq!(f64_of(&child, PROP_CANVAS_LEFT), 50.0);

    let orphan = object_of(TYPE_FRAMEWORKELEMENT);
    run(&orphan, "(Canvas.Left)", 0.0, 100.0, 1000, false);
    tick(500 * MS);
    assert!(!orphan.is_animated(PropertyIndex(PROP_CANVAS_LEFT)));
}

#[test]
fn independent_property_transform_walks_up_to_its_element() {
    let element = object_of(TYPE_FRAMEWORKELEMENT);
    let transform = object_of(TYPE_TRANSLATETRANSFORM);
    transform.set_parent(Some(&element));
    run(&transform, "X", 0.0, 100.0, 1000, false);
    tick(500 * MS);
    assert_eq!(f64_of(&transform, PROP_TRANSLATETRANSFORM_X), 50.0);

    // A transform no element uses cannot animate independently.
    let detached = object_of(TYPE_TRANSLATETRANSFORM);
    run(&detached, "X", 0.0, 100.0, 1000, false);
    tick(500 * MS);
    assert!(!detached.is_animated(PropertyIndex(PROP_TRANSLATETRANSFORM_X)));
}
