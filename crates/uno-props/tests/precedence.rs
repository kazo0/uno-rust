//! Value precedence (OBJM-02) and ReadLocalValue / ClearValue semantics (OBJM-03): the
//! precedence matrix with its exact callback sequence, the animation modifier, the
//! template-bound bit, and the ported Uno precedence tests of `Given_DependencyProperty.cs`.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr;

use uno_base::{Strong, live_objects};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{
    BaseSource, ClassVTable, DependencyObject, DependencyProperty, LocalValue, PropertyChange,
    PropertyError, PropertyMetadata, SolidColorBrush, Value,
};

thread_local! {
    static OBSERVED: RefCell<Vec<(Value, Value)>> = const { RefCell::new(Vec::new()) };
    static TYPE_COUNTER: Cell<u32> = const { Cell::new(0) };
    static REENTRANT_TARGET: Cell<u32> = const { Cell::new(0) };
}

static EMPTY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    base: None,
    create: None,
    validate_set: None,
    on_property_changed: None,
    default_value: None,
    drain_class_data: None,
    for_each_child: None,
};

extern "C" fn record_observer(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    change: *const PropertyChange,
) {
    let change = unsafe { &*change };
    OBSERVED.with(|observed| {
        observed
            .borrow_mut()
            .push((change.old_value.clone(), change.new_value.clone()))
    });
}

fn take_observed() -> Vec<(Value, Value)> {
    OBSERVED.with(|observed| observed.borrow_mut().drain(..).collect())
}

fn new_test_type(prefix: &str) -> TypeIndex {
    let n = TYPE_COUNTER.with(|c| {
        let v = c.get();
        c.set(v + 1);
        v
    });
    register_type(
        &format!("Uno.Props.PrecedenceTests.{prefix}.{n}"),
        TypeIndex(TYPE_UIELEMENT),
    )
    .expect("dynamic type name is unique")
}

/// A custom property of `kind` with `default` on a fresh dynamic type, and one object of it.
fn custom(prefix: &str, kind: i32, default: Value) -> (Strong<DependencyObject>, PropertyIndex) {
    let ty = new_test_type(prefix);
    let p = DependencyProperty::register(
        ty,
        "Value",
        kind,
        PropertyMetadata {
            default,
            ..PropertyMetadata::default()
        },
        0,
    )
    .unwrap();
    (DependencyObject::with_type(ty, &EMPTY_VTABLE), p)
}

fn s(text: &str) -> Value {
    Value::Str(text.into())
}

/// Uno's `GetCurrentHighestValuePrecedence` for the cases the ported tests exercise.
fn highest(obj: &DependencyObject, p: PropertyIndex) -> &'static str {
    if obj.is_animated(p) {
        return "Animations";
    }
    match obj.base_value_source(p) {
        BaseSource::Default => "DefaultValue",
        BaseSource::Inherited => "Inheritance",
        BaseSource::BuiltInStyle => "BuiltInStyle",
        BaseSource::Style => "Style",
        BaseSource::Local => "Local",
    }
}

// --- Task 1 tracer: the precedence matrix -------------------------------

/// (operation, effective, base source, animated, callbacks (old, new))
type Step = (Op, f64, BaseSource, bool, Vec<(f64, f64)>);

enum Op {
    Set(BaseSource, f64),
    Animate(f64),
    ClearAnimation,
    Clear(BaseSource),
}

#[test]
fn precedence_matrix_values_sources_and_callbacks() {
    take_observed();
    let baseline = live_objects();
    let brush = SolidColorBrush::create();
    let opacity = PropertyIndex(PROP_BRUSH_OPACITY);
    brush.register_property_changed_callback(opacity, record_observer, ptr::null_mut());

    assert_eq!(brush.get_value(opacity), Value::F64(1.0));
    assert_eq!(brush.base_value_source(opacity), BaseSource::Default);

    use BaseSource::*;
    let steps: Vec<Step> = vec![
        (
            Op::Set(BuiltInStyle, 0.2),
            0.2,
            BuiltInStyle,
            false,
            vec![(1.0, 0.2)],
        ),
        (Op::Set(Style, 0.4), 0.4, Style, false, vec![(0.2, 0.4)]),
        (Op::Set(Local, 0.6), 0.6, Local, false, vec![(0.4, 0.6)]),
        // A style write under a local value changes nothing visible.
        (Op::Set(Style, 0.45), 0.6, Local, false, vec![]),
        // Same-level writes replace; an equal value fires nothing.
        (Op::Set(Local, 0.6), 0.6, Local, false, vec![]),
        (Op::Animate(0.8), 0.8, Local, true, vec![(0.6, 0.8)]),
        (Op::Animate(0.8), 0.8, Local, true, vec![]),
        (Op::Animate(0.9), 0.9, Local, true, vec![(0.8, 0.9)]),
        (Op::ClearAnimation, 0.6, Local, false, vec![(0.9, 0.6)]),
        (Op::Clear(Local), 0.45, Style, false, vec![(0.6, 0.45)]),
        (
            Op::Clear(Style),
            0.2,
            BuiltInStyle,
            false,
            vec![(0.45, 0.2)],
        ),
        (
            Op::Clear(BuiltInStyle),
            1.0,
            Default,
            false,
            vec![(0.2, 1.0)],
        ),
        // Clearing an empty level is a no-op.
        (Op::Clear(Style), 1.0, Default, false, vec![]),
    ];
    assert!(steps.len() >= 9);

    for (index, (op, effective, source, animated, callbacks)) in steps.into_iter().enumerate() {
        match op {
            Op::Set(source, v) => brush
                .set_value_with_source(opacity, Value::F64(v), source)
                .unwrap(),
            Op::Animate(v) => brush.set_animated_value(opacity, Value::F64(v)).unwrap(),
            Op::ClearAnimation => brush.clear_animated_value(opacity).unwrap(),
            Op::Clear(source) => brush.clear_value_with_source(opacity, source).unwrap(),
        }
        assert_eq!(
            brush.get_value(opacity),
            Value::F64(effective),
            "step {index}"
        );
        assert_eq!(brush.base_value_source(opacity), source, "step {index}");
        assert_eq!(brush.is_animated(opacity), animated, "step {index}");
        let expected: Vec<(Value, Value)> = callbacks
            .into_iter()
            .map(|(old, new)| (Value::F64(old), Value::F64(new)))
            .collect();
        assert_eq!(take_observed(), expected, "step {index}");
    }

    drop(brush);
    assert_eq!(live_objects(), baseline);
}

// --- Task 2: ReadLocalValue, template-bound and animation edge cases -----

#[test]
fn template_bound_read_local_value_and_explicit_set_stops_binding() {
    take_observed();
    let (obj, p) = custom("template_bound", VALUE_KIND_STRING, s("default"));
    obj.set_template_bound(p, s("templated")).unwrap();
    assert_eq!(obj.get_value(p), s("templated"));
    assert_eq!(obj.read_local_value(p), LocalValue::TemplateBound);
    assert_eq!(obj.base_value_source(p), BaseSource::Local);

    // The templated parent pushing again keeps the binding.
    obj.set_template_bound(p, s("templated2")).unwrap();
    assert_eq!(obj.read_local_value(p), LocalValue::TemplateBound);

    // An explicit local value stops the template binding.
    obj.set_value(p, s("local")).unwrap();
    assert_eq!(obj.read_local_value(p), LocalValue::Value(s("local")));

    // ClearValue also stops it.
    obj.set_template_bound(p, s("templated")).unwrap();
    obj.clear_value(p).unwrap();
    assert_eq!(obj.read_local_value(p), LocalValue::Unset);
    assert_eq!(obj.get_value(p), s("default"));
}

#[test]
fn template_binding_stopped_during_animation_ends_with_the_animation() {
    let (obj, p) = custom("template_bound_anim", VALUE_KIND_STRING, s("default"));
    obj.set_template_bound(p, s("templated")).unwrap();
    obj.set_animated_value(p, s("animated")).unwrap();

    // ModifiedValue::StopTemplateBinding: the explicit set during the animation defers the stop.
    obj.set_value(p, s("local")).unwrap();
    assert_eq!(obj.read_local_value(p), LocalValue::TemplateBound);

    obj.clear_animated_value(p).unwrap();
    assert_eq!(obj.read_local_value(p), LocalValue::Value(s("local")));
    assert_eq!(obj.get_value(p), s("local"));
}

#[test]
fn animation_over_style_base_reads_unset_and_reports_style_base() {
    let (obj, p) = custom("anim_over_style", VALUE_KIND_STRING, s("default"));
    obj.set_value_with_source(p, s("style"), BaseSource::Style)
        .unwrap();
    obj.set_animated_value(p, s("animated")).unwrap();
    assert_eq!(obj.get_value(p), s("animated"));
    assert_eq!(obj.read_local_value(p), LocalValue::Unset);
    assert_eq!(obj.get_animation_base_value(p), s("style"));
    assert_eq!(obj.base_value_source(p), BaseSource::Style);

    // Over the default, the base value is the default.
    let (obj, p) = custom("anim_over_default", VALUE_KIND_STRING, s("default"));
    obj.set_animated_value(p, s("animated")).unwrap();
    assert_eq!(obj.get_animation_base_value(p), s("default"));
    assert_eq!(obj.read_local_value(p), LocalValue::Unset);

    // Without an animation it is the effective value.
    obj.clear_animated_value(p).unwrap();
    obj.set_value(p, s("local")).unwrap();
    assert_eq!(obj.get_animation_base_value(p), s("local"));
}

#[test]
fn local_set_under_animation_is_newer_until_the_animation_writes_again() {
    take_observed();
    let (obj, p) = custom("local_under_anim", VALUE_KIND_STRING, s("default"));
    obj.register_property_changed_callback(p, record_observer, ptr::null_mut());
    obj.set_animated_value(p, s("a1")).unwrap();
    take_observed();

    // fvsLocalValueNewerThanAnimatedValue (ModifiedValue.cpp:255-282): the local value is
    // effective while the animation is in its filling period.
    obj.set_value(p, s("local")).unwrap();
    assert_eq!(obj.get_value(p), s("local"));
    assert_eq!(obj.get_animation_base_value(p), s("local"));
    assert_eq!(take_observed(), vec![(s("a1"), s("local"))]);

    // The next animated value takes precedence again.
    obj.set_animated_value(p, s("a2")).unwrap();
    assert_eq!(obj.get_value(p), s("a2"));
    assert_eq!(take_observed(), vec![(s("local"), s("a2"))]);

    // Ending the animation yields the local value with one callback.
    obj.clear_animated_value(p).unwrap();
    assert_eq!(obj.get_value(p), s("local"));
    assert_eq!(take_observed(), vec![(s("a2"), s("local"))]);
    assert!(!obj.is_animated(p));
}

#[test]
fn clear_local_under_animation_keeps_animated_value_and_fires_nothing() {
    take_observed();
    let (obj, p) = custom("clear_under_anim", VALUE_KIND_STRING, s("default"));
    obj.set_value_with_source(p, s("style"), BaseSource::Style)
        .unwrap();
    obj.set_value(p, s("local")).unwrap();
    obj.set_animated_value(p, s("animated")).unwrap();
    obj.register_property_changed_callback(p, record_observer, ptr::null_mut());

    obj.clear_value(p).unwrap();
    assert_eq!(obj.get_value(p), s("animated"));
    assert_eq!(obj.get_animation_base_value(p), s("style"));
    assert_eq!(obj.base_value_source(p), BaseSource::Style);
    assert_eq!(take_observed(), vec![]);

    obj.clear_animated_value(p).unwrap();
    assert_eq!(obj.get_value(p), s("style"));
    assert_eq!(take_observed(), vec![(s("animated"), s("style"))]);
}

#[test]
fn style_and_animation_apis_validate_kind_and_source() {
    take_observed();
    let (obj, p) = custom("validate", VALUE_KIND_STRING, s("default"));
    let brush = SolidColorBrush::create();
    let opacity = PropertyIndex(PROP_BRUSH_OPACITY);
    brush.register_property_changed_callback(opacity, record_observer, ptr::null_mut());

    assert_eq!(
        brush.set_value_with_source(opacity, s("x"), BaseSource::Style),
        Err(PropertyError::TypeMismatch)
    );
    assert_eq!(
        brush.set_value_with_source(opacity, s("x"), BaseSource::BuiltInStyle),
        Err(PropertyError::TypeMismatch)
    );
    assert_eq!(
        brush.set_animated_value(opacity, s("x")),
        Err(PropertyError::TypeMismatch)
    );
    assert_eq!(
        brush.set_value_with_source(opacity, Value::F64(0.5), BaseSource::Default),
        Err(PropertyError::InvalidSource)
    );
    assert_eq!(
        obj.clear_value_with_source(p, BaseSource::Inherited),
        Err(PropertyError::InvalidSource)
    );
    assert_eq!(brush.get_value(opacity), Value::F64(1.0));
    assert!(!brush.is_animated(opacity));
    assert_eq!(take_observed(), vec![]);
}

extern "C" fn reentrant_observer(
    _ctx: *mut c_void,
    sender: *const DependencyObject,
    change: *const PropertyChange,
) {
    let sender = unsafe { &*sender };
    let change = unsafe { &*change };
    OBSERVED.with(|observed| {
        observed
            .borrow_mut()
            .push((change.old_value.clone(), change.new_value.clone()))
    });
    // Mutate every level of the same property from inside the callout.
    if change.new_value == s("a1") {
        let p = PropertyIndex(REENTRANT_TARGET.with(Cell::get));
        sender
            .set_value_with_source(p, s("style"), BaseSource::Style)
            .unwrap();
        sender.set_value(p, s("local")).unwrap();
        sender.clear_animated_value(p).unwrap();
        assert_eq!(sender.get_animation_base_value(p), s("local"));
    }
}

#[test]
fn reentrant_level_changes_inside_animated_callouts() {
    take_observed();
    let (obj, p) = custom("reentrant", VALUE_KIND_STRING, s("default"));
    REENTRANT_TARGET.with(|t| t.set(p.0));
    obj.register_property_changed_callback(p, reentrant_observer, ptr::null_mut());
    obj.set_animated_value(p, s("a1")).unwrap();
    assert_eq!(obj.get_value(p), s("local"));
    assert!(!obj.is_animated(p));
    assert_eq!(
        take_observed(),
        vec![
            (s("default"), s("a1")),
            // The style write under the animation fires nothing; the local set is newer
            // than the animated value; ending the animation leaves the local value.
            (s("a1"), s("local")),
        ]
    );
}

#[test]
fn objects_at_every_level_are_released_with_the_owner() {
    let baseline = live_objects();
    let (obj, p) = custom("release", VALUE_KIND_OBJECT, Value::Null);
    for source in [
        BaseSource::BuiltInStyle,
        BaseSource::Style,
        BaseSource::Local,
    ] {
        obj.set_value_with_source(p, Value::Object(SolidColorBrush::create()), source)
            .unwrap();
    }
    obj.set_animated_value(p, Value::Object(SolidColorBrush::create()))
        .unwrap();
    assert_eq!(live_objects(), baseline + 5);
    drop(obj);
    assert_eq!(live_objects(), baseline);
}

// --- Ported Uno tests: Given_DependencyProperty.cs ----------------------

#[test]
fn when_two_precedences_set_then_only_highest_returned() {
    let (obj, p) = custom("two_precedences", VALUE_KIND_STRING, s("42"));
    obj.set_value(p, s("Not42")).unwrap();
    obj.set_value_with_source(p, s("ALowPriorityValue"), BaseSource::BuiltInStyle)
        .unwrap();
    assert_eq!(obj.get_value(p), s("Not42"));
}

#[test]
fn when_each_precedence_set_then_highest_wins() {
    let (obj, p) = custom("each_precedence", VALUE_KIND_STRING, s("default"));

    assert_eq!(highest(&obj, p), "DefaultValue");
    assert_eq!(obj.get_value(p), s("default"));

    obj.set_value_with_source(p, s("builtInStyle"), BaseSource::BuiltInStyle)
        .unwrap();
    assert_eq!(highest(&obj, p), "BuiltInStyle");
    assert_eq!(obj.get_value(p), s("builtInStyle"));

    obj.set_value_with_source(p, s("style"), BaseSource::Style)
        .unwrap();
    assert_eq!(highest(&obj, p), "Style");
    assert_eq!(obj.get_value(p), s("style"));

    obj.set_value_with_source(p, s("local"), BaseSource::Local)
        .unwrap();
    assert_eq!(highest(&obj, p), "Local");
    assert_eq!(obj.get_value(p), s("local"));

    obj.set_animated_value(p, s("animation")).unwrap();
    assert_eq!(highest(&obj, p), "Animations");
    assert_eq!(obj.get_value(p), s("animation"));

    // Clearing the animation modifier falls back to the local value.
    obj.clear_animated_value(p).unwrap();
    assert_eq!(highest(&obj, p), "Local");
    assert_eq!(obj.get_value(p), s("local"));
}

#[test]
fn when_animating_and_animation_is_done_then_returns_local() {
    let (obj, p) = custom("animation_done", VALUE_KIND_STRING, s("42"));
    obj.set_value(p, s("Not42")).unwrap();
    assert_eq!(obj.get_value(p), s("Not42"));
    obj.set_animated_value(p, s("TheAnimatedValue")).unwrap();
    assert_eq!(obj.get_value(p), s("TheAnimatedValue"));
    obj.clear_animated_value(p).unwrap();
    assert_eq!(obj.get_value(p), s("Not42"));
}

#[test]
fn when_setting_value_then_current_highest_is_local() {
    let (obj, p) = custom("highest_local", VALUE_KIND_STRING, s("42"));
    obj.set_value(p, s("Not42")).unwrap();
    assert_eq!(obj.get_value(p), s("Not42"));
    assert_eq!(highest(&obj, p), "Local");
}

#[test]
fn when_fast_local_promoted() {
    let (obj, p) = custom("fast_local", VALUE_KIND_OBJECT, Value::Null);
    let weak = {
        let instance = SolidColorBrush::create();
        let weak = instance.downgrade();
        obj.set_value(p, Value::Object(instance)).unwrap();
        // Promote to the animation modifier, clear it to restore the local value, then reset.
        obj.set_animated_value(p, Value::Object(SolidColorBrush::create()))
            .unwrap();
        obj.clear_animated_value(p).unwrap();
        obj.set_value(p, Value::Null).unwrap();
        weak
    };
    assert!(weak.upgrade().is_none());
}
