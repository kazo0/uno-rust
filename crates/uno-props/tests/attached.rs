//! Attached properties (OBJM-04) and the Uno inheritance/attached tests that live on
//! `DependencyObject`: storage and target-type validation through the model's `target_type`,
//! the attached precedence path, and the ported `Given_DependencyProperty` attached and
//! inheritance cases.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr;

use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{
    BaseSource, ClassVTable, DependencyObject, DependencyProperty, PropertyChange, PropertyError,
    PropertyMetadata, SolidColorBrush, Value,
};

thread_local! {
    static OBSERVED: RefCell<Vec<(Value, Value)>> = const { RefCell::new(Vec::new()) };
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

/// An object of a model type with no class hooks, so type checks see the real type chain.
fn object_of(ty: u32) -> uno_base::Strong<DependencyObject> {
    DependencyObject::with_type(TypeIndex(ty), &EMPTY_VTABLE)
}

fn s(text: &str) -> Value {
    Value::Str(text.into())
}

// --- Attached properties ----------------------------------------------------------------

#[test]
fn grid_row_on_canvas_stores_reads_clears_and_notifies() {
    let _ = take_observed();
    let canvas = object_of(TYPE_CANVAS);
    let row = PropertyIndex(PROP_GRID_ROW);
    assert_eq!(canvas.get_value(row), Value::I32(0));
    canvas.register_property_changed_callback(row, record_observer, ptr::null_mut());

    canvas.set_value(row, Value::I32(2)).unwrap();
    assert_eq!(canvas.get_value(row), Value::I32(2));

    canvas.clear_value(row).unwrap();
    assert_eq!(canvas.get_value(row), Value::I32(0));
    assert_eq!(
        take_observed(),
        vec![(Value::I32(0), Value::I32(2)), (Value::I32(2), Value::I32(0))]
    );
}

#[test]
fn attached_target_type_violation_is_refused() {
    let brush = SolidColorBrush::create();
    let row = PropertyIndex(PROP_GRID_ROW);
    assert_eq!(
        brush.set_value(row, Value::I32(2)),
        Err(PropertyError::NotOnType),
        "Grid.Row targets FrameworkElement"
    );
    assert_eq!(
        brush.get_value(row),
        Value::Null,
        "an off-target read is a zero value"
    );
    assert_eq!(
        brush.set_value(PropertyIndex(PROP_CANVAS_LEFT), Value::F64(1.0)),
        Err(PropertyError::NotOnType),
        "Canvas.Left targets UIElement"
    );

    // The target type is a base type, not the owner: a Canvas is not a Grid.
    let canvas = object_of(TYPE_CANVAS);
    canvas.set_value(row, Value::I32(2)).unwrap();
    assert_eq!(canvas.get_value(row), Value::I32(2));
}

#[test]
fn attached_style_and_local_precedence() {
    let canvas = object_of(TYPE_CANVAS);
    let left = PropertyIndex(PROP_CANVAS_LEFT);
    assert_eq!(canvas.get_value(left), Value::F64(0.0));

    canvas
        .set_value_with_source(left, Value::F64(10.0), BaseSource::Style)
        .unwrap();
    assert_eq!(canvas.get_value(left), Value::F64(10.0));
    assert_eq!(canvas.base_value_source(left), BaseSource::Style);

    canvas.set_value(left, Value::F64(20.0)).unwrap();
    assert_eq!(canvas.get_value(left), Value::F64(20.0));
    assert_eq!(canvas.base_value_source(left), BaseSource::Local);

    canvas.clear_value(left).unwrap();
    assert_eq!(canvas.get_value(left), Value::F64(10.0));
    assert_eq!(canvas.base_value_source(left), BaseSource::Style);

    canvas
        .clear_value_with_source(left, BaseSource::Style)
        .unwrap();
    assert_eq!(canvas.get_value(left), Value::F64(0.0));
    assert_eq!(canvas.base_value_source(left), BaseSource::Default);
}

#[test]
fn attached_custom_property_without_target_type_is_allowed_on_any_type() {
    let ty = register_type("Uno.Props.AttachedTests.AnyTarget", TypeIndex(TYPE_DEPENDENCYOBJECT))
        .unwrap();
    let property = DependencyProperty::register(
        ty,
        "AnyTargetValue",
        VALUE_KIND_STRING,
        PropertyMetadata {
            default: s("default"),
            ..PropertyMetadata::default()
        },
        PROP_FLAG_ATTACHED,
    )
    .unwrap();

    let canvas = object_of(TYPE_CANVAS);
    assert_eq!(canvas.get_value(property), s("default"));
    canvas.set_value(property, s("value")).unwrap();
    assert_eq!(canvas.get_value(property), s("value"));
}

// --- Ported Given_DependencyProperty.TypeDefaultValue.cs --------------------------------

#[test]
fn when_register_attached_without_metadata_then_value_type_default() {
    let ty =
        register_type("Uno.Props.AttachedTests.TypeDefaults", TypeIndex(TYPE_DEPENDENCYOBJECT))
            .unwrap();
    let sut = object_of(TYPE_CANVAS);
    let int_property = DependencyProperty::register(
        ty,
        "IntProp",
        VALUE_KIND_I32,
        PropertyMetadata::default(),
        PROP_FLAG_ATTACHED,
    )
    .unwrap();
    let visibility_property = DependencyProperty::register_with_type(
        ty,
        "VisibilityProp",
        VALUE_KIND_ENUM,
        TYPE_VISIBILITY,
        PropertyMetadata::default(),
        PROP_FLAG_ATTACHED,
    )
    .unwrap();
    let struct_property = DependencyProperty::register(
        ty,
        "StructProp",
        VALUE_KIND_STRUCT,
        PropertyMetadata::default(),
        PROP_FLAG_ATTACHED,
    )
    .unwrap();
    let enum_property = DependencyProperty::register(
        ty,
        "EnumProp",
        VALUE_KIND_ENUM,
        PropertyMetadata::default(),
        PROP_FLAG_ATTACHED,
    )
    .unwrap();

    assert_eq!(sut.get_value(int_property), Value::I32(0));
    assert_eq!(sut.get_value(visibility_property), Value::Enum(0), "Visibility.Visible");
    assert_eq!(sut.get_value(struct_property), Value::Null);
    assert_eq!(sut.get_value(enum_property), Value::Null);

    let point = uno_types::Point { x: 1.0, y: 2.0 };
    sut.set_value(struct_property, Value::Struct(uno_props::StructValue::Point(point)))
        .unwrap();
    sut.set_value(enum_property, Value::Enum(1)).unwrap();
    assert_eq!(
        sut.get_value(struct_property),
        Value::Struct(uno_props::StructValue::Point(point))
    );
    assert_eq!(sut.get_value(enum_property), Value::Enum(1));
}

// --- Ported Given_DependencyProperty.cs inheritance cases -------------------------------

#[test]
fn when_built_in_style_set_then_takes_precedence_over_inherited_value() {
    let ty =
        register_type("Uno.Props.AttachedTests.BuiltInPrecedence", TypeIndex(TYPE_DEPENDENCYOBJECT))
            .unwrap();
    let test_property = DependencyProperty::register(
        ty,
        "BuiltInPrecedenceValue",
        VALUE_KIND_STRING,
        PropertyMetadata {
            default: s("default"),
            ..PropertyMetadata::default()
        },
        PROP_FLAG_INHERITS,
    )
    .unwrap();
    let parent = DependencyObject::with_type(ty, &EMPTY_VTABLE);
    let sut = DependencyObject::with_type(ty, &EMPTY_VTABLE);
    sut.set_parent(Some(&parent));
    parent.set_value(test_property, s("inherited")).unwrap();
    assert_eq!(sut.get_value(test_property), s("inherited"));
    assert_eq!(sut.base_value_source(test_property), BaseSource::Inherited);

    // BuiltInStyle (the default style from Generic.xaml) wins over an inherited value.
    sut.set_value_with_source(test_property, s("builtInStyle"), BaseSource::BuiltInStyle)
        .unwrap();
    assert_eq!(sut.base_value_source(test_property), BaseSource::BuiltInStyle);
    assert_eq!(sut.get_value(test_property), s("builtInStyle"));

    // Clearing the built-in style falls back to the inherited value.
    sut.clear_value_with_source(test_property, BaseSource::BuiltInStyle)
        .unwrap();
    assert_eq!(sut.base_value_source(test_property), BaseSource::Inherited);
    assert_eq!(sut.get_value(test_property), s("inherited"));
}

#[test]
fn when_panel_forwarding_foreground_is_moved_then_descendants_follow_new_host() {
    let host_brush = SolidColorBrush::create();
    let styled_host = object_of(TYPE_USERCONTROL);
    styled_host
        .set_value(PropertyIndex(PROP_CONTROL_FOREGROUND), Value::Object(host_brush.clone()))
        .unwrap();
    let panel = object_of(TYPE_PANEL);
    let text_block = object_of(TYPE_TEXTBLOCK);
    text_block.set_parent(Some(&panel));

    panel.set_parent(Some(&styled_host));
    let foreground = PropertyIndex(PROP_TEXTBLOCK_FOREGROUND);
    assert_eq!(
        text_block.get_value(foreground),
        Value::Object(host_brush.clone()),
        "TextBlock under the styled host"
    );

    panel.set_parent(None);
    assert_ne!(
        text_block.get_value(foreground),
        Value::Object(host_brush.clone()),
        "TextBlock detached from the host without Foreground"
    );

    let plain_host = object_of(TYPE_USERCONTROL);
    panel.set_parent(Some(&plain_host));
    assert_ne!(
        text_block.get_value(foreground),
        Value::Object(host_brush),
        "TextBlock under a host without Foreground"
    );
}

#[test]
fn when_panel_with_own_inherited_attached_value_is_detached_then_descendants_keep_it() {
    let ty = register_type(
        "Uno.Props.AttachedTests.PanelOwnAttached",
        TypeIndex(TYPE_DEPENDENCYOBJECT),
    )
    .unwrap();
    let property = DependencyProperty::register(
        ty,
        "PanelOwnAttachedValue",
        VALUE_KIND_STRING,
        PropertyMetadata {
            default: s("default"),
            ..PropertyMetadata::default()
        },
        PROP_FLAG_ATTACHED | PROP_FLAG_INHERITS,
    )
    .unwrap();
    let host = object_of(TYPE_USERCONTROL);
    let panel = object_of(TYPE_PANEL);
    let child = object_of(TYPE_CANVAS);
    child.set_parent(Some(&panel));
    panel.set_value(property, s("panel")).unwrap();
    panel.set_parent(Some(&host));
    assert_eq!(child.get_value(property), s("panel"));

    panel.set_parent(None);
    assert_eq!(
        child.get_value(property),
        s("panel"),
        "a value set on the detached panel itself is not stale"
    );
}
