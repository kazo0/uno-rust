use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr;

use uno_base::{Strong, live_objects};
use uno_meta::dynamic_metadata::{DYNAMIC_BASE, register_type};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, property_info};
use uno_meta::tables::*;
use uno_props::{
    ClassVTable, DependencyObject, DependencyProperty, LocalValue, PropertyChange, PropertyError,
    PropertyMetadata, SolidColorBrush, StructValue, Value,
};
use uno_types::{Color, CornerRadius, GridLength, GridUnitType, Point, Rect, Size, Thickness};

thread_local! {
    static OBSERVED: RefCell<Vec<(Value, Value)>> = const { RefCell::new(Vec::new()) };
    static CHANGES: RefCell<Vec<(Value, Value)>> = const { RefCell::new(Vec::new()) };
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static COUNTER: Cell<i32> = const { Cell::new(0) };
    static RELEASES: Cell<u32> = const { Cell::new(0) };
    static CHANGED_CALLS: Cell<u32> = const { Cell::new(0) };
    static OBSERVER_CALLS: Cell<u32> = const { Cell::new(0) };
    static OUTER_CALLS: Cell<u32> = const { Cell::new(0) };
    static INNER_CALLS: Cell<u32> = const { Cell::new(0) };
    static SNAP_A: Cell<u32> = const { Cell::new(0) };
    static SNAP_B: Cell<u32> = const { Cell::new(0) };
    static SNAP_C: Cell<u32> = const { Cell::new(0) };
    static TYPE_COUNTER: Cell<u32> = const { Cell::new(0) };
    static SAVED: RefCell<[u32; 6]> = const { RefCell::new([0; 6]) };
    static SAVED_TOKENS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static OTHER: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

fn reset() {
    OBSERVED.with(|o| o.borrow_mut().clear());
    CHANGES.with(|c| c.borrow_mut().clear());
    LOG.with(|l| l.borrow_mut().clear());
    COUNTER.with(|c| c.set(0));
    RELEASES.with(|c| c.set(0));
    CHANGED_CALLS.with(|c| c.set(0));
    OBSERVER_CALLS.with(|c| c.set(0));
    OUTER_CALLS.with(|c| c.set(0));
    INNER_CALLS.with(|c| c.set(0));
    SNAP_A.with(|c| c.set(0));
    SNAP_B.with(|c| c.set(0));
    SNAP_C.with(|c| c.set(0));
    SAVED.with(|s| s.borrow_mut().fill(0));
    SAVED_TOKENS.with(|t| t.borrow_mut().clear());
    OTHER.with(|o| *o.borrow_mut() = None);
}

fn new_test_type(prefix: &str) -> TypeIndex {
    let n = TYPE_COUNTER.with(|c| {
        let v = c.get();
        c.set(v + 1);
        v
    });
    register_type(
        &format!("Uno.Props.Tests.{prefix}.{n}"),
        TypeIndex(TYPE_UIELEMENT),
    )
    .expect("dynamic type name is unique")
}

static EMPTY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    base: None,
    create: None,
    on_property_changed: None,
    default_value: None,
    drain_class_data: None,
};

fn new_object(ty: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(ty, &EMPTY_VTABLE)
}

fn log(entry: impl Into<String>) {
    LOG.with(|l| l.borrow_mut().push(entry.into()));
}

fn take_log() -> Vec<String> {
    LOG.with(|l| l.borrow_mut().drain(..).collect())
}

fn default_metadata(default: Value) -> PropertyMetadata {
    PropertyMetadata {
        default,
        ..PropertyMetadata::default()
    }
}

fn changed_metadata(default: Value, changed: fn(&DependencyObject, &PropertyChange)) -> PropertyMetadata {
    PropertyMetadata {
        default,
        create_default: None,
        changed: Some(changed),
    }
}

fn prop_name(prop: PropertyIndex) -> String {
    property_info(prop)
        .map(|info| info.name().to_string())
        .unwrap_or_default()
}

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

extern "C" fn count_observer(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    OBSERVER_CALLS.with(|c| c.set(c.get() + 1));
}

extern "C" fn fail_observer(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    OBSERVER_CALLS.with(|c| c.set(c.get() + 1));
}

extern "C" fn add_inner_observer(
    _ctx: *mut c_void,
    sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    let sender = unsafe { &*sender };
    let property = PropertyIndex(SAVED.with(|s| s.borrow()[0]));
    let token = sender.register_property_changed_callback(property, fail_observer, ptr::null_mut());
    SAVED_TOKENS.with(|t| t.borrow_mut().push(token));
}

extern "C" fn remove_inner_observer(
    _ctx: *mut c_void,
    sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    let sender = unsafe { &*sender };
    let property = PropertyIndex(SAVED.with(|s| s.borrow()[0]));
    let token = SAVED_TOKENS.with(|t| t.borrow()[0]);
    sender.unregister_property_changed_callback(property, token);
}

extern "C" fn recurse_outer(
    _ctx: *mut c_void,
    sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    OUTER_CALLS.with(|c| c.set(c.get() + 1));
    let sender = unsafe { &*sender };
    let property = PropertyIndex(SAVED.with(|s| s.borrow()[0]));
    let token = sender.register_property_changed_callback(property, recurse_inner, ptr::null_mut());
    SAVED_TOKENS.with(|t| t.borrow_mut().push(token));
}

extern "C" fn recurse_inner(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    INNER_CALLS.with(|c| c.set(c.get() + 1));
}

extern "C" fn snapshot_a(
    _ctx: *mut c_void,
    sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    SNAP_A.with(|c| c.set(c.get() + 1));
    let sender = unsafe { &*sender };
    let property = PropertyIndex(SAVED.with(|s| s.borrow()[0]));
    let own_token = SAVED_TOKENS.with(|t| t.borrow()[0]);
    sender.unregister_property_changed_callback(property, own_token);
    let new_token = sender.register_property_changed_callback(property, snapshot_c, ptr::null_mut());
    SAVED_TOKENS.with(|t| t.borrow_mut().push(new_token));
}

extern "C" fn snapshot_b(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    SNAP_B.with(|c| c.set(c.get() + 1));
}

extern "C" fn snapshot_c(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    SNAP_C.with(|c| c.set(c.get() + 1));
}

fn count_change(_obj: &DependencyObject, change: &PropertyChange) {
    CHANGED_CALLS.with(|c| c.set(c.get() + 1));
    CHANGES.with(|changes| {
        changes
            .borrow_mut()
            .push((change.old_value.clone(), change.new_value.clone()))
    });
}

fn nested_p1_changed(obj: &DependencyObject, _change: &PropertyChange) {
    let (p2, p3) = SAVED.with(|s| {
        let s = s.borrow();
        (PropertyIndex(s[1]), PropertyIndex(s[2]))
    });
    obj.set_value(p3, Value::I32(0)).unwrap();
    obj.set_value(p2, Value::I32(2)).unwrap();
}

fn nested_p2_changed(obj: &DependencyObject, _change: &PropertyChange) {
    let p3 = PropertyIndex(SAVED.with(|s| s.borrow()[2]));
    obj.set_value(p3, Value::I32(3)).unwrap();
}

fn noop_changed(_obj: &DependencyObject, _change: &PropertyChange) {}

fn log_metadata(_obj: &DependencyObject, change: &PropertyChange) {
    log(format!("metadata:{}", change.property.0));
}

fn log_vtable(_obj: &DependencyObject, change: &PropertyChange) {
    log(format!("vtable:{}", change.property.0));
}

fn log_base_vtable(_obj: &DependencyObject, _change: &PropertyChange) {
    log("base");
}

fn log_derived_vtable(obj: &DependencyObject, change: &PropertyChange) {
    log("derived");
    log_base_vtable(obj, change);
}

extern "C" fn log_observer(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    change: *const PropertyChange,
) {
    let change = unsafe { &*change };
    log(format!("observer:{}", change.property.0));
}

static ORDER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    base: None,
    create: None,
    on_property_changed: Some(log_vtable),
    default_value: None,
    drain_class_data: None,
};

static BASE_CHAIN_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    base: None,
    create: None,
    on_property_changed: Some(log_base_vtable),
    default_value: None,
    drain_class_data: None,
};

static DERIVED_CHAIN_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    base: Some(&BASE_CHAIN_VTABLE),
    create: None,
    on_property_changed: Some(log_derived_vtable),
    default_value: None,
    drain_class_data: None,
};

fn override_default_hook(_obj: &DependencyObject, prop: PropertyIndex) -> Option<Value> {
    if prop_name(prop) == "MyProperty" {
        Some(Value::I32(42))
    } else {
        None
    }
}

static OVERRIDE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    base: None,
    create: None,
    on_property_changed: None,
    default_value: Some(override_default_hook),
    drain_class_data: None,
};

fn provider_base_hook(_obj: &DependencyObject, prop: PropertyIndex) -> Option<Value> {
    if prop_name(prop) == "Test" {
        Some(Value::I32(3))
    } else {
        None
    }
}

fn provider_overwrite_test_hook(obj: &DependencyObject, prop: PropertyIndex) -> Option<Value> {
    if prop_name(prop) == "Test" {
        Some(Value::I32(17))
    } else {
        provider_base_hook(obj, prop)
    }
}

fn provider_overwrite_other_hook(obj: &DependencyObject, prop: PropertyIndex) -> Option<Value> {
    if prop_name(prop) == "Other" {
        Some(Value::I32(17))
    } else {
        provider_base_hook(obj, prop)
    }
}

static PROVIDER_BASE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    base: None,
    create: None,
    on_property_changed: None,
    default_value: Some(provider_base_hook),
    drain_class_data: None,
};

static PROVIDER_OVERWRITE_TEST_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    base: Some(&PROVIDER_BASE_VTABLE),
    create: None,
    on_property_changed: None,
    default_value: Some(provider_overwrite_test_hook),
    drain_class_data: None,
};

static PROVIDER_OVERWRITE_OTHER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    base: Some(&PROVIDER_BASE_VTABLE),
    create: None,
    on_property_changed: None,
    default_value: Some(provider_overwrite_other_hook),
    drain_class_data: None,
};

// --- Task 1 tracer ------------------------------------------------------

#[test]
fn tracer_solid_color_brush_local_default_observer_and_from_string() {
    reset();
    let baseline = live_objects();
    let brush = SolidColorBrush::create();

    // Brush.Opacity defaults to 1.0 from the generated WinUI-sourced defaults.
    assert_eq!(
        brush.get_value(PropertyIndex(PROP_BRUSH_OPACITY)),
        Value::F64(1.0)
    );

    let color = PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR);
    let _token = brush.register_property_changed_callback(color, record_observer, ptr::null_mut());

    let red = Color {
        a: 255,
        r: 255,
        g: 0,
        b: 0,
    };
    brush
        .set_value(color, Value::Struct(StructValue::Color(red)))
        .unwrap();

    OBSERVED.with(|observed| {
        let observed = observed.borrow();
        assert_eq!(observed.len(), 1);
        assert_eq!(
            observed[0].0,
            Value::Struct(StructValue::Color(Color {
                a: 0,
                r: 0,
                g: 0,
                b: 0
            }))
        );
        assert_eq!(observed[0].1, Value::Struct(StructValue::Color(red)));
    });
    assert_eq!(
        brush.get_value(color),
        Value::Struct(StructValue::Color(red))
    );

    let from_string = SolidColorBrush::from_string("Red").unwrap();
    assert_eq!(
        SolidColorBrush::color(&from_string),
        Some(Color {
            a: 255,
            r: 255,
            g: 0,
            b: 0
        })
    );

    drop(brush);
    drop(from_string);
    assert_eq!(live_objects(), baseline);
}

// --- Ported Uno tests: Given_DependencyProperty.cs ----------------------

#[test]
fn when_set_value_and_no_metadata() {
    reset();
    let ty = new_test_type("no_metadata");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_STRING,
        PropertyMetadata::default(),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.set_value(p, Value::Str("test".into())).unwrap();
    assert_eq!(obj.get_value(p), Value::Str("test".into()));
}

#[test]
fn when_get_default_value() {
    reset();
    // Given_DependencyProperty.cs: a registered string default is returned by GetValue.
    let ty = new_test_type("get_default");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_STRING,
        default_metadata(Value::Str("42".into())),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    assert_eq!(obj.get_value(p), Value::Str("42".into()));

    // Given_DependencyProperty.DefaultValueProvider.cs: GetDefaultValue and GetValue agree
    // with the registered metadata default.
    let ty = new_test_type("get_default_metadata");
    let p = DependencyProperty::register(
        ty,
        "TestValue",
        VALUE_KIND_I32,
        default_metadata(Value::I32(42)),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    assert_eq!(obj.get_value(p), Value::I32(42));
    let metadata = DependencyProperty::get_metadata(p).unwrap();
    assert_eq!(metadata.default, Value::I32(42));
}

#[test]
fn when_get_default_value_and_property_type_is_value_type_and_no_default_value() {
    reset();
    let ty = new_test_type("value_type_no_default");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_I32,
        PropertyMetadata::default(),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    assert_eq!(obj.get_value(p), Value::I32(0));
}

#[test]
fn when_get_default_value_and_property_type_is_value_type_and_default_value_is_null() {
    reset();
    let ty = new_test_type("value_type_null_default");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_I32,
        default_metadata(Value::Null),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    assert_eq!(obj.get_value(p), Value::I32(0));
}

#[test]
fn when_get_default_value_and_property_type_is_value_type_and_default_value_is_different_type() {
    reset();
    let ty = new_test_type("value_type_other_default");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_I32,
        default_metadata(Value::Str("test".into())),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    assert_eq!(obj.get_value(p), Value::Str("test".into()));
}

#[test]
fn when_set_value_registration_not_raised() {
    reset();
    let ty = new_test_type("registration_not_raised");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_STRING,
        default_metadata(Value::Str("42".into())),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.register_property_changed_callback(p, record_observer, ptr::null_mut());
    assert_eq!(obj.get_value(p), Value::Str("42".into()));
    OBSERVED.with(|o| assert!(o.borrow().is_empty()));
}

#[test]
fn when_set_value_and_no_default_value_registration_raised() {
    reset();
    let ty = new_test_type("no_default_registration");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_STRING,
        PropertyMetadata::default(),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.register_property_changed_callback(p, record_observer, ptr::null_mut());
    assert_eq!(obj.get_value(p), Value::Null);
    obj.set_value(p, Value::Str("test".into())).unwrap();
    assert_eq!(obj.get_value(p), Value::Str("test".into()));
    OBSERVED.with(|o| {
        assert_eq!(
            *o.borrow(),
            vec![(Value::Null, Value::Str("test".into()))]
        );
    });
}

#[test]
fn when_set_value_and_default_value_registration_raised() {
    reset();
    let ty = new_test_type("default_registration");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_STRING,
        default_metadata(Value::Str("42".into())),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.register_property_changed_callback(p, record_observer, ptr::null_mut());
    assert_eq!(obj.get_value(p), Value::Str("42".into()));
    obj.set_value(p, Value::Str("test".into())).unwrap();
    assert_eq!(obj.get_value(p), Value::Str("test".into()));
    OBSERVED.with(|o| {
        assert_eq!(
            *o.borrow(),
            vec![(Value::Str("42".into()), Value::Str("test".into()))]
        );
    });
}

#[test]
fn when_set_value_and_default_value_registration_raised_twice() {
    reset();
    let ty = new_test_type("registration_twice");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_STRING,
        default_metadata(Value::Str("42".into())),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.register_property_changed_callback(p, record_observer, ptr::null_mut());
    assert_eq!(obj.get_value(p), Value::Str("42".into()));
    obj.set_value(p, Value::Str("test".into())).unwrap();
    obj.set_value(p, Value::Str("test2".into())).unwrap();
    assert_eq!(obj.get_value(p), Value::Str("test2".into()));
    OBSERVED.with(|o| {
        assert_eq!(
            *o.borrow(),
            vec![
                (Value::Str("42".into()), Value::Str("test".into())),
                (Value::Str("test".into()), Value::Str("test2".into())),
            ]
        );
    });
}

#[test]
fn when_set_value_and_default_value_then_static_registration_not_raised() {
    reset();
    let ty = new_test_type("static_not_raised");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_STRING,
        changed_metadata(Value::Str("42".into()), count_change),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    assert_eq!(obj.get_value(p), Value::Str("42".into()));
    assert_eq!(CHANGED_CALLS.get(), 0);
}

#[test]
fn when_set_value_and_no_default_value_then_static_registration_not_raised() {
    reset();
    let ty = new_test_type("static_no_default_not_raised");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_STRING,
        changed_metadata(Value::Null, count_change),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    assert_eq!(obj.get_value(p), Value::Null);
    assert_eq!(CHANGED_CALLS.get(), 0);
}

#[test]
fn when_set_value_and_default_value_then_static_registration_raised() {
    reset();
    let ty = new_test_type("static_raised");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_STRING,
        changed_metadata(Value::Str("42".into()), count_change),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.set_value(p, Value::Str("test".into())).unwrap();
    assert_eq!(obj.get_value(p), Value::Str("test".into()));
    assert_eq!(CHANGED_CALLS.get(), 1);
    CHANGES.with(|c| {
        assert_eq!(
            *c.borrow(),
            vec![(Value::Str("42".into()), Value::Str("test".into()))]
        );
    });
}

#[test]
fn when_set_value_and_default_value_then_static_registration_raised_multiple() {
    reset();
    let ty = new_test_type("static_raised_multiple");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_STRING,
        changed_metadata(Value::Str("42".into()), count_change),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.set_value(p, Value::Str("test".into())).unwrap();
    obj.set_value(p, Value::Str("test2".into())).unwrap();
    obj.set_value(p, Value::Null).unwrap();
    assert_eq!(obj.get_value(p), Value::Null);
    assert_eq!(CHANGED_CALLS.get(), 3);
    CHANGES.with(|c| {
        assert_eq!(
            *c.borrow(),
            vec![
                (Value::Str("42".into()), Value::Str("test".into())),
                (Value::Str("test".into()), Value::Str("test2".into())),
                (Value::Str("test2".into()), Value::Null),
            ]
        );
    });
}

#[test]
fn when_set_value_integer_and_same_value_then_raised_once() {
    reset();
    let ty = new_test_type("integer_same");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_I32,
        changed_metadata(Value::I32(0), count_change),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.set_value(p, Value::I32(42)).unwrap();
    assert_eq!(obj.get_value(p), Value::I32(42));
    obj.set_value(p, Value::I32(42)).unwrap();
    assert_eq!(obj.get_value(p), Value::I32(42));
    obj.set_value(p, Value::I32(43)).unwrap();
    assert_eq!(obj.get_value(p), Value::I32(43));
    assert_eq!(CHANGED_CALLS.get(), 2);
    CHANGES.with(|c| {
        assert_eq!(
            *c.borrow(),
            vec![(Value::I32(0), Value::I32(42)), (Value::I32(42), Value::I32(43))]
        );
    });
}

#[test]
fn when_set_value_thickness_and_same_value_then_raised_once() {
    reset();
    let ty = new_test_type("thickness_same");
    let thickness = |v: f64| {
        Value::Struct(StructValue::Thickness(Thickness {
            left: v,
            top: v,
            right: v,
            bottom: v,
        }))
    };
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_STRUCT,
        changed_metadata(
            Value::Struct(StructValue::Thickness(Thickness::default())),
            count_change,
        ),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.set_value(p, thickness(2.0)).unwrap();
    assert_eq!(obj.get_value(p), thickness(2.0));
    obj.set_value(p, thickness(2.0)).unwrap();
    assert_eq!(obj.get_value(p), thickness(2.0));
    obj.set_value(p, thickness(1.0)).unwrap();
    assert_eq!(obj.get_value(p), thickness(1.0));
    assert_eq!(CHANGED_CALLS.get(), 2);
    CHANGES.with(|c| {
        let changes = c.borrow();
        assert_eq!(changes[0].0, Value::Struct(StructValue::Thickness(Thickness::default())));
        assert_eq!(changes[0].1, thickness(2.0));
        assert_eq!(changes[1].0, thickness(2.0));
        assert_eq!(changes[1].1, thickness(1.0));
    });
}

#[test]
fn when_set_value_reference_and_same_value_then_raised_once() {
    reset();
    let ty = new_test_type("reference_same");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_OBJECT,
        changed_metadata(Value::Null, count_change),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    let o1 = new_object(ty);
    let o2 = new_object(ty);
    obj.set_value(p, Value::Object(o1.clone())).unwrap();
    assert_eq!(obj.get_value(p), Value::Object(o1.clone()));
    obj.set_value(p, Value::Object(o1.clone())).unwrap();
    assert_eq!(obj.get_value(p), Value::Object(o1.clone()));
    obj.set_value(p, Value::Object(o2.clone())).unwrap();
    assert_eq!(obj.get_value(p), Value::Object(o2.clone()));
    assert_eq!(CHANGED_CALLS.get(), 2);
    CHANGES.with(|c| {
        assert_eq!(
            *c.borrow(),
            vec![
                (Value::Null, Value::Object(o1.clone())),
                (Value::Object(o1.clone()), Value::Object(o2.clone())),
            ]
        );
    });
}

#[test]
fn when_property_register_twice_then_fail() {
    reset();
    let ty = new_test_type("register_twice");
    let first = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_STRING,
        default_metadata(Value::Str("42".into())),
        0,
    );
    let second = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_STRING,
        default_metadata(Value::Str("42".into())),
        0,
    );
    assert!(first.is_ok());
    assert_eq!(second, Err(PropertyError::Duplicate));
}

#[test]
fn when_local_value_cleared_then_default_returned() {
    reset();
    let ty = new_test_type("local_cleared");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_STRING,
        default_metadata(Value::Str("42".into())),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.set_value(p, Value::Str("Not42".into())).unwrap();
    assert_eq!(obj.get_value(p), Value::Str("Not42".into()));
    obj.clear_value(p).unwrap();
    assert_eq!(obj.get_value(p), Value::Str("42".into()));
}

#[test]
fn when_clear_value_and_value_was_set_then_callback_raised() {
    reset();
    let ty = new_test_type("clear_callback");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_STRING,
        PropertyMetadata::default(),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.set_value(p, Value::Str("test".into())).unwrap();
    obj.register_property_changed_callback(p, record_observer, ptr::null_mut());
    assert_eq!(obj.get_value(p), Value::Str("test".into()));
    obj.clear_value(p).unwrap();
    assert_eq!(obj.get_value(p), Value::Null);
    OBSERVED.with(|o| {
        assert_eq!(
            *o.borrow(),
            vec![(Value::Str("test".into()), Value::Null)]
        );
    });
}

#[test]
fn when_set_value_null_and_property_type_is_value_type_then_get_value_explicit_default_value() {
    reset();
    let ty = new_test_type("null_explicit_default");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_I32,
        default_metadata(Value::I32(42)),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    // WinUI stores null for a custom DP (SetEffectiveValue skips validation for
    // CCustomDependencyProperty); Uno converts null to the metadata default. WinUI wins;
    // see tracking/deviations/02-09-store-winui-differs.md.
    obj.set_value(p, Value::Null).unwrap();
    assert_eq!(obj.get_value(p), Value::Null);
}

#[test]
fn when_set_value_null_and_property_type_is_value_type_then_get_value_implicit_default_value() {
    reset();
    let ty = new_test_type("null_implicit_default");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_I32,
        PropertyMetadata::default(),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.set_value(p, Value::Null).unwrap();
    assert_eq!(obj.get_value(p), Value::Null);
}

#[test]
fn when_property_metadata_is_null() {
    reset();
    let ty = new_test_type("metadata_null");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_STRING,
        PropertyMetadata::default(),
        0,
    )
    .unwrap();
    let metadata = DependencyProperty::get_metadata(p).expect("registered property has metadata");
    assert_eq!(metadata.default, Value::Null);
    assert!(metadata.create_default.is_none());
    assert!(metadata.changed.is_none());
}

#[test]
fn when_set_value_null_and_property_type_is_reference_type_then_get_value_null() {
    reset();
    let ty = new_test_type("null_reference");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_STRING,
        default_metadata(Value::Str("42".into())),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.set_value(p, Value::Null).unwrap();
    assert_eq!(obj.get_value(p), Value::Null);
}

#[test]
fn when_set_value_null_and_property_type_is_value_type_then_get_value_default_value() {
    reset();
    let ty = new_test_type("null_default_value");
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_I32,
        default_metadata(Value::I32(42)),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.set_value(p, Value::Null).unwrap();
    assert_eq!(obj.get_value(p), Value::Null);
}

#[test]
fn when_set_value_and_register_property_changed_callback() {
    reset();
    let ty = new_test_type("register_callback");
    let p = DependencyProperty::register(
        ty,
        "MyProperty",
        VALUE_KIND_STRING,
        changed_metadata(Value::Str("default1".into()), count_change),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    let token = obj.register_property_changed_callback(p, count_observer, ptr::null_mut());
    obj.set_value(p, Value::Str("42".into())).unwrap();
    assert_eq!(obj.get_value(p), Value::Str("42".into()));
    assert_eq!(OBSERVER_CALLS.get(), 1);
    assert_eq!(CHANGED_CALLS.get(), 1);
    obj.unregister_property_changed_callback(p, token);
    obj.set_value(p, Value::Str("43".into())).unwrap();
    assert_eq!(OBSERVER_CALLS.get(), 1);
    assert_eq!(CHANGED_CALLS.get(), 2);
}

#[test]
fn when_set_value_and_register_property_changed_callback_recurse() {
    reset();
    let ty = new_test_type("recurse_callback");
    let p = DependencyProperty::register(
        ty,
        "MyProperty",
        VALUE_KIND_STRING,
        changed_metadata(Value::Str("default1".into()), count_change),
        0,
    )
    .unwrap();
    SAVED.with(|s| s.borrow_mut()[0] = p.0);
    let obj = new_object(ty);
    let token = obj.register_property_changed_callback(p, recurse_outer, ptr::null_mut());
    obj.set_value(p, Value::Str("42".into())).unwrap();
    assert_eq!(obj.get_value(p), Value::Str("42".into()));
    assert_eq!(OUTER_CALLS.get(), 1);
    assert_eq!(INNER_CALLS.get(), 0);
    assert_eq!(CHANGED_CALLS.get(), 1);
    obj.unregister_property_changed_callback(p, token);
    obj.set_value(p, Value::Str("43".into())).unwrap();
    assert_eq!(OUTER_CALLS.get(), 1);
    assert_eq!(INNER_CALLS.get(), 1);
    assert_eq!(CHANGED_CALLS.get(), 2);
}

#[test]
fn when_set_value_with_nested_callbacks() {
    reset();
    let ty = new_test_type("nested_callbacks");
    let p1 = DependencyProperty::register(
        ty,
        "Property1",
        VALUE_KIND_I32,
        changed_metadata(Value::I32(0), nested_p1_changed),
        0,
    )
    .unwrap();
    let p2 = DependencyProperty::register(
        ty,
        "Property2",
        VALUE_KIND_I32,
        changed_metadata(Value::I32(0), nested_p2_changed),
        0,
    )
    .unwrap();
    let p3 = DependencyProperty::register(
        ty,
        "Property3",
        VALUE_KIND_I32,
        changed_metadata(Value::I32(0), noop_changed),
        0,
    )
    .unwrap();
    SAVED.with(|s| {
        let mut s = s.borrow_mut();
        s[0] = p1.0;
        s[1] = p2.0;
        s[2] = p3.0;
    });
    let obj = new_object(ty);
    obj.set_value(p1, Value::I32(1)).unwrap();
    assert_eq!(obj.get_value(p1), Value::I32(1));
    assert_eq!(obj.get_value(p2), Value::I32(2));
    assert_eq!(obj.get_value(p3), Value::I32(3));
}

#[test]
fn when_add_callback_on_property_changed() {
    reset();
    let brush = SolidColorBrush::create();
    let color = PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR);
    SAVED.with(|s| s.borrow_mut()[0] = color.0);
    brush.register_property_changed_callback(color, add_inner_observer, ptr::null_mut());
    brush
        .set_value(
            color,
            Value::Struct(StructValue::Color(Color {
                a: 255,
                r: 255,
                g: 0,
                b: 0,
            })),
        )
        .unwrap();
    assert_eq!(
        OBSERVER_CALLS.get(),
        0,
        "observer added during dispatch fires from the next change"
    );
    brush
        .set_value(
            color,
            Value::Struct(StructValue::Color(Color {
                a: 255,
                r: 0,
                g: 0,
                b: 255,
            })),
        )
        .unwrap();
    assert_eq!(OBSERVER_CALLS.get(), 1);
}

#[test]
fn when_remove_callback_on_property_changed() {
    reset();
    let brush = SolidColorBrush::create();
    let color = PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR);
    SAVED.with(|s| s.borrow_mut()[0] = color.0);
    brush.register_property_changed_callback(color, remove_inner_observer, ptr::null_mut());
    let inner_token = brush.register_property_changed_callback(color, fail_observer, ptr::null_mut());
    SAVED_TOKENS.with(|t| t.borrow_mut().push(inner_token));
    brush
        .set_value(
            color,
            Value::Struct(StructValue::Color(Color {
                a: 255,
                r: 255,
                g: 0,
                b: 0,
            })),
        )
        .unwrap();
    assert_eq!(
        OBSERVER_CALLS.get(),
        0,
        "observer removed during dispatch is skipped"
    );
}

#[test]
fn when_default_value_override() {
    reset();
    let ty = new_test_type("default_override");
    let p = DependencyProperty::register(
        ty,
        "MyProperty",
        VALUE_KIND_I32,
        default_metadata(Value::I32(0)),
        0,
    )
    .unwrap();
    let obj = DependencyObject::with_type(ty, &OVERRIDE_VTABLE);
    assert_eq!(obj.get_value(p), Value::I32(42));
}

// --- Ported Uno tests: Given_DependencyObject.cs ------------------------

#[test]
fn when_are_different() {
    reset();
    let ty = new_test_type("are_different");
    let o1 = new_object(ty);
    let o2 = new_object(ty);
    assert_eq!(Value::Null, Value::Null);
    assert_eq!(Value::I32(0), Value::I32(0));
    assert_eq!(Value::F64(0.0), Value::F64(0.0));
    assert_eq!(Value::Object(o1.clone()), Value::Object(o1.clone()));
    assert_eq!(Value::Str("hello".into()), Value::Str("hello".into()));
    assert_eq!(Value::Str("1".into()), Value::Str("1".into()));
    assert_ne!(Value::I32(0), Value::Null);
    assert_ne!(Value::Null, Value::I32(0));
    assert_ne!(Value::I32(1), Value::I32(0));
    assert_ne!(Value::I32(0), Value::F64(0.0));
    assert_ne!(Value::Enum(1), Value::Null);
    assert_ne!(Value::Null, Value::Enum(1));
    assert_ne!(Value::Enum(1), Value::Enum(0));
    assert_ne!(Value::Object(o1.clone()), Value::Null);
    assert_ne!(Value::Null, Value::Object(o1.clone()));
    assert_ne!(Value::Object(o1.clone()), Value::Object(o2.clone()));
    assert_ne!(Value::Str("".into()), Value::Null);
    assert_ne!(Value::Str("".into()), Value::Str("1".into()));
    assert_ne!(Value::Null, Value::Str("1".into()));
    assert_ne!(Value::Str("1".into()), Value::Str("2".into()));
}

// --- Ported Uno tests: Given_DependencyProperty.TypeDefaultValue.cs -----

#[test]
fn when_register_without_default_value_then_known_value_type_has_win_ui_default() {
    reset();
    let ty = new_test_type("known_type_defaults");
    let cases: [(i32, u32, Value); 12] = [
        (VALUE_KIND_BOOL, 0, Value::Bool(false)),
        (VALUE_KIND_I32, 0, Value::I32(0)),
        (VALUE_KIND_I64, 0, Value::I64(0)),
        (VALUE_KIND_F64, 0, Value::F64(0.0)),
        (
            VALUE_KIND_STRUCT,
            TYPE_POINT,
            Value::Struct(StructValue::Point(Point::default())),
        ),
        (
            VALUE_KIND_STRUCT,
            TYPE_SIZE,
            Value::Struct(StructValue::Size(Size::default())),
        ),
        (
            VALUE_KIND_STRUCT,
            TYPE_RECT,
            Value::Struct(StructValue::Rect(Rect::default())),
        ),
        (
            VALUE_KIND_STRUCT,
            TYPE_COLOR,
            Value::Struct(StructValue::Color(Color::default())),
        ),
        (
            VALUE_KIND_STRUCT,
            TYPE_THICKNESS,
            Value::Struct(StructValue::Thickness(Thickness::default())),
        ),
        (
            VALUE_KIND_STRUCT,
            TYPE_CORNERRADIUS,
            Value::Struct(StructValue::CornerRadius(CornerRadius::default())),
        ),
        (
            VALUE_KIND_STRUCT,
            TYPE_GRIDLENGTH,
            Value::Struct(StructValue::GridLength(GridLength {
                value: 1.0,
                unit: GridUnitType::Star,
            })),
        ),
        (VALUE_KIND_ENUM, TYPE_VISIBILITY, Value::Enum(0)),
    ];
    for (i, (kind, value_type, expected)) in cases.iter().enumerate() {
        let p = DependencyProperty::register_with_type(
            ty,
            &format!("P{i}"),
            *kind,
            *value_type,
            PropertyMetadata::default(),
            0,
        )
        .unwrap();
        let obj = new_object(ty);
        assert_eq!(obj.get_value(p), *expected, "case {i}");
    }
}

#[test]
fn when_register_without_default_value_then_other_value_type_is_null() {
    reset();
    let ty = new_test_type("other_type_defaults");
    let cases = [
        ("Struct", VALUE_KIND_STRUCT, 0),
        ("Enum", VALUE_KIND_ENUM, 0),
        ("String", VALUE_KIND_STRING, 0),
        ("Object", VALUE_KIND_OBJECT, 0),
    ];
    for (i, (label, kind, value_type)) in cases.iter().enumerate() {
        let p = DependencyProperty::register_with_type(
            ty,
            &format!("P{i}"),
            *kind,
            *value_type,
            default_metadata(Value::Null),
            0,
        )
        .unwrap();
        let obj = new_object(ty);
        assert_eq!(obj.get_value(p), Value::Null, "{label}");
    }
}

#[test]
fn when_set_value_null_and_value_type_has_no_default_then_get_value_null() {
    reset();
    let ty = new_test_type("no_default_null");
    let struct_property = DependencyProperty::register(
        ty,
        "Struct",
        VALUE_KIND_STRUCT,
        default_metadata(Value::Null),
        0,
    )
    .unwrap();
    let enum_property = DependencyProperty::register(
        ty,
        "Enum",
        VALUE_KIND_ENUM,
        PropertyMetadata::default(),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.set_value(
        struct_property,
        Value::Struct(StructValue::Thickness(Thickness {
            left: 1.0,
            top: 1.0,
            right: 1.0,
            bottom: 1.0,
        })),
    )
    .unwrap();
    obj.set_value(enum_property, Value::Enum(1)).unwrap();
    obj.set_value(struct_property, Value::Null).unwrap();
    obj.set_value(enum_property, Value::Null).unwrap();
    assert_eq!(obj.get_value(struct_property), Value::Null);
    assert_eq!(obj.get_value(enum_property), Value::Null);
    obj.set_value(enum_property, Value::Enum(1)).unwrap();
    obj.clear_value(enum_property).unwrap();
    assert_eq!(obj.get_value(enum_property), Value::Null);
}

// --- Ported Uno tests: Given_DependencyProperty.DefaultValueProvider.cs -

#[test]
fn when_default_value_provider_registered_provides_value() {
    reset();
    let ty = new_test_type("provider_provides");
    let test = DependencyProperty::register(
        ty,
        "Test",
        VALUE_KIND_I32,
        default_metadata(Value::I32(0)),
        0,
    )
    .unwrap();
    DependencyProperty::register(
        ty,
        "Other",
        VALUE_KIND_I32,
        default_metadata(Value::I32(0)),
        0,
    )
    .unwrap();
    let obj = DependencyObject::with_type(ty, &PROVIDER_BASE_VTABLE);
    assert_eq!(obj.get_value(test), Value::I32(3));
}

#[test]
fn when_default_value_provider_registered_other_property_not_affected() {
    reset();
    let ty = new_test_type("provider_other");
    DependencyProperty::register(
        ty,
        "Test",
        VALUE_KIND_I32,
        default_metadata(Value::I32(0)),
        0,
    )
    .unwrap();
    let other = DependencyProperty::register(
        ty,
        "Other",
        VALUE_KIND_I32,
        default_metadata(Value::I32(0)),
        0,
    )
    .unwrap();
    let obj = DependencyObject::with_type(ty, &PROVIDER_BASE_VTABLE);
    assert_eq!(obj.get_value(other), Value::I32(0));
}

#[test]
fn when_default_value_provider_multiple_registered_overwrite() {
    reset();
    let ty = new_test_type("provider_overwrite");
    let test = DependencyProperty::register(
        ty,
        "Test",
        VALUE_KIND_I32,
        default_metadata(Value::I32(0)),
        0,
    )
    .unwrap();
    let obj = DependencyObject::with_type(ty, &PROVIDER_OVERWRITE_TEST_VTABLE);
    assert_eq!(obj.get_value(test), Value::I32(17));
}

#[test]
fn when_default_value_provider_multiple_registered_unaffected() {
    reset();
    let ty = new_test_type("provider_unaffected");
    let test = DependencyProperty::register(
        ty,
        "Test",
        VALUE_KIND_I32,
        default_metadata(Value::I32(0)),
        0,
    )
    .unwrap();
    let other = DependencyProperty::register(
        ty,
        "Other",
        VALUE_KIND_I32,
        default_metadata(Value::I32(0)),
        0,
    )
    .unwrap();
    let obj = DependencyObject::with_type(ty, &PROVIDER_OVERWRITE_OTHER_VTABLE);
    assert_eq!(obj.get_value(test), Value::I32(3));
    assert_eq!(obj.get_value(other), Value::I32(17));
}

// --- Task 2 behavior tests ----------------------------------------------

#[test]
fn type_mismatch_changes_nothing_and_fires_nothing() {
    reset();
    let ty = new_test_type("type_mismatch");
    let p = DependencyProperty::register(
        ty,
        "P",
        VALUE_KIND_I32,
        default_metadata(Value::I32(5)),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.register_property_changed_callback(p, count_observer, ptr::null_mut());
    assert_eq!(
        obj.set_value(p, Value::Str("x".into())),
        Err(PropertyError::TypeMismatch)
    );
    assert_eq!(obj.get_value(p), Value::I32(5));
    assert_eq!(obj.read_local_value(p), LocalValue::Unset);
    assert_eq!(OBSERVER_CALLS.get(), 0);

    // Generated property: UIElement.Opacity is F64.
    let element = DependencyObject::with_type(TypeIndex(TYPE_UIELEMENT), &EMPTY_VTABLE);
    assert_eq!(
        element.set_value(PropertyIndex(PROP_UIELEMENT_OPACITY), Value::I32(1)),
        Err(PropertyError::TypeMismatch)
    );
    assert_eq!(
        element.set_value(PropertyIndex(PROP_UIELEMENT_OPACITY), Value::Null),
        Err(PropertyError::TypeMismatch),
        "null is rejected for a generated value-type property (WinUI RepackageValue_Null)"
    );
    assert_eq!(
        element.get_value(PropertyIndex(PROP_UIELEMENT_OPACITY)),
        Value::F64(1.0)
    );

    // Generated struct property: SolidColorBrush.Color is Windows.UI.Color.
    let brush = SolidColorBrush::create();
    assert_eq!(
        brush.set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Thickness(Thickness::default()))
        ),
        Err(PropertyError::TypeMismatch)
    );
    assert_eq!(
        brush.get_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR)),
        Value::Struct(StructValue::Color(Color::default()))
    );
}

#[test]
fn read_only_property_returns_read_only() {
    reset();
    let ty = new_test_type("read_only");
    let p = DependencyProperty::register(
        ty,
        "P",
        VALUE_KIND_I32,
        default_metadata(Value::I32(1)),
        PROP_FLAG_READ_ONLY,
    )
    .unwrap();
    let obj = new_object(ty);
    assert_eq!(obj.set_value(p, Value::I32(2)), Err(PropertyError::ReadOnly));
    assert_eq!(obj.get_value(p), Value::I32(1));

    // Generated read-only property: DependencyObject.Dispatcher.
    let dobj = DependencyObject::with_type(TypeIndex(TYPE_DEPENDENCYOBJECT), &EMPTY_VTABLE);
    assert_eq!(
        dobj.set_value(PropertyIndex(PROP_DEPENDENCYOBJECT_DISPATCHER), Value::Null),
        Err(PropertyError::ReadOnly)
    );
}

#[test]
fn not_on_type_property_returns_not_on_type() {
    reset();
    let dobj = DependencyObject::with_type(TypeIndex(TYPE_DEPENDENCYOBJECT), &EMPTY_VTABLE);
    assert_eq!(
        dobj.set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(Color::default()))
        ),
        Err(PropertyError::NotOnType)
    );
    assert_eq!(
        dobj.set_value(PropertyIndex(999_999), Value::Null),
        Err(PropertyError::UnknownProperty)
    );
    assert_eq!(dobj.get_value(PropertyIndex(999_999)), Value::Null);
    assert_eq!(
        dobj.read_local_value(PropertyIndex(999_999)),
        LocalValue::Unset
    );
}

#[test]
fn callback_order_is_metadata_vtable_then_observers() {
    reset();
    let ty = new_test_type("callback_order");
    let p = DependencyProperty::register(
        ty,
        "P",
        VALUE_KIND_I32,
        changed_metadata(Value::I32(0), log_metadata),
        0,
    )
    .unwrap();
    let obj = DependencyObject::with_type(ty, &ORDER_VTABLE);
    obj.register_property_changed_callback(p, log_observer, ptr::null_mut());
    obj.set_value(p, Value::I32(1)).unwrap();
    assert_eq!(
        take_log(),
        vec![
            format!("metadata:{}", p.0),
            format!("vtable:{}", p.0),
            format!("observer:{}", p.0),
        ]
    );
}

#[test]
fn vtable_on_property_changed_chains_explicitly() {
    reset();
    let ty = new_test_type("vtable_chain");
    let p = DependencyProperty::register(
        ty,
        "P",
        VALUE_KIND_I32,
        default_metadata(Value::I32(0)),
        0,
    )
    .unwrap();
    let obj = DependencyObject::with_type(ty, &DERIVED_CHAIN_VTABLE);
    obj.set_value(p, Value::I32(1)).unwrap();
    assert_eq!(take_log(), vec!["derived".to_string(), "base".to_string()]);
}

#[test]
fn observer_snapshot_semantics() {
    reset();
    let ty = new_test_type("observer_snapshot");
    let p = DependencyProperty::register(
        ty,
        "P",
        VALUE_KIND_I32,
        default_metadata(Value::I32(0)),
        0,
    )
    .unwrap();
    SAVED.with(|s| s.borrow_mut()[0] = p.0);
    let obj = new_object(ty);
    let a_token = obj.register_property_changed_callback(p, snapshot_a, ptr::null_mut());
    obj.register_property_changed_callback(p, snapshot_b, ptr::null_mut());
    SAVED_TOKENS.with(|t| t.borrow_mut().push(a_token));

    obj.set_value(p, Value::I32(1)).unwrap();
    assert_eq!(
        (SNAP_A.get(), SNAP_B.get(), SNAP_C.get()),
        (1, 1, 0),
        "new observer does not run in the current dispatch"
    );
    obj.set_value(p, Value::I32(2)).unwrap();
    assert_eq!(
        (SNAP_A.get(), SNAP_B.get(), SNAP_C.get()),
        (1, 2, 1),
        "removed observer is not called again; new one runs from the next change"
    );
}

#[test]
fn read_local_value_unset_and_value_after_clear() {
    reset();
    let ty = new_test_type("read_local");
    let p = DependencyProperty::register(
        ty,
        "P",
        VALUE_KIND_STRING,
        default_metadata(Value::Str("42".into())),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    assert_eq!(obj.read_local_value(p), LocalValue::Unset);
    obj.set_value(p, Value::Str("Not42".into())).unwrap();
    assert_eq!(
        obj.read_local_value(p),
        LocalValue::Value(Value::Str("Not42".into()))
    );
    obj.clear_value(p).unwrap();
    assert_eq!(obj.read_local_value(p), LocalValue::Unset);
    assert_eq!(obj.get_value(p), Value::Str("42".into()));
}

#[test]
fn nan_value_does_not_refire() {
    reset();
    let ty = new_test_type("nan_equality");
    let p = DependencyProperty::register(
        ty,
        "P",
        VALUE_KIND_F64,
        changed_metadata(Value::F64(0.0), count_change),
        0,
    )
    .unwrap();
    let obj = new_object(ty);
    obj.set_value(p, Value::F64(f64::NAN)).unwrap();
    assert_eq!(CHANGED_CALLS.get(), 1);
    obj.set_value(p, Value::F64(f64::NAN)).unwrap();
    assert_eq!(CHANGED_CALLS.get(), 1, "NaN == NaN suppresses a repeat change");
    obj.clear_value(p).unwrap();
    assert_eq!(CHANGED_CALLS.get(), 2, "clearing to 0.0 differs from NaN");
}

#[test]
fn computed_default_without_hook_returns_zero_of_type() {
    reset();
    let element = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &EMPTY_VTABLE);
    assert_eq!(
        element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_LANGUAGE)),
        Value::Null
    );
    assert_eq!(
        element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYBRUSH)),
        Value::Null
    );
}

#[test]
fn custom_property_registers_above_dynamic_base() {
    reset();
    let ty = new_test_type("dynamic_base");
    let p = DependencyProperty::register(
        ty,
        "P",
        VALUE_KIND_I32,
        default_metadata(Value::I32(0)),
        0,
    )
    .unwrap();
    assert!(p.0 >= DYNAMIC_BASE);
}
