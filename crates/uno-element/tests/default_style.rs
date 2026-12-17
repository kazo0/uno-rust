//! Default styles on real elements (RES-03, RES-04): `DefaultStyleKey` + generic-dictionary
//! built-in styles applied on live enter at `BaseSource::BuiltInStyle`, explicit and local
//! precedence over them, the `FrameworkElement.Style` change hook, and the style rows ported
//! from Uno's DependencyProperty / Transform / MergedAppResources / TextBlock suites.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Control.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DefaultStyles.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_Transform.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_MergedAppResources_ThemeResource.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::Arc;

use support::TestRoot;
use uno_base::{Strong, live_objects};
use uno_binding::{
    BindableObject, Binding, ExternalObjectReference, PropertyChangeFn, SourceError,
};
use uno_element::{Border, Control, FrameworkElement, Rectangle, ScaleTransform, TextBlock};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_BORDERBRUSH, PROP_BORDER_BORDERTHICKNESS, PROP_BORDER_CHILD,
    PROP_BORDER_PADDING, PROP_CONTROL_ISENABLED, PROP_CONTROL_PADDING, PROP_FRAMEWORKELEMENT_STYLE,
    PROP_FRAMEWORKELEMENT_TAG, PROP_SOLIDCOLORBRUSH_COLOR, PROP_TEXTBLOCK_TEXT,
    PROP_UIELEMENT_PROJECTION, PROP_UIELEMENT_RENDERTRANSFORM, TYPE_BORDER, TYPE_CONTROL,
    TYPE_FRAMEWORKELEMENT, TYPE_PROJECTION, TYPE_TEXTBLOCK, VALUE_KIND_STRING,
};
use uno_props::{
    BaseSource, ClassVTable, DependencyObject, DependencyProperty, LocalValue, PropertyChange,
    PropertyError, PropertyMetadata, SolidColorBrush, StructValue, Theme, Value,
};
use uno_styling::framework_theming::{self, FixedSystemSettings, install_system_settings};
use uno_styling::{
    Application, ResourceDictionary, ResourceKey, Setter, SetterBaseCollection, Style,
    set_theme_resource, theme_resource_value,
};
use uno_types::{Color, SizeF, Thickness};

thread_local! {
    static COUNTER: Cell<u32> = const { Cell::new(0) };
    static RECORDED: RefCell<Vec<(u32, BaseSource, Value)>> = const { RefCell::new(Vec::new()) };
}

fn unique_name(prefix: &str) -> String {
    let n = COUNTER.with(|c| {
        let value = c.get();
        c.set(value + 1);
        value
    });
    format!("Uno.Element.DefaultStyleTests.{prefix}.{n}")
}

fn text(value: &str) -> Value {
    Value::Str(value.into())
}

fn thickness(value: f64) -> Value {
    Value::Struct(StructValue::Thickness(Thickness {
        left: value,
        top: value,
        right: value,
        bottom: value,
    }))
}

fn new_control(prefix: &str) -> (Strong<DependencyObject>, TypeIndex) {
    let type_index = register_type(&unique_name(prefix), TypeIndex(TYPE_CONTROL)).expect("type");
    (
        DependencyObject::with_type(type_index, Control::class_vtable()),
        type_index,
    )
}

fn add_setter(
    style: &Strong<DependencyObject>,
    property: PropertyIndex,
    value: Value,
) -> Strong<DependencyObject> {
    let setter = Setter::create_with(property, value);
    let setters = Style::setters(style);
    SetterBaseCollection::add(&setters, &setter).expect("add setter");
    setter
}

fn register_default_style(type_index: TypeIndex, style: &Strong<DependencyObject>) {
    let framework = uno_styling::framework_generic();
    ResourceDictionary::insert(
        &framework,
        ResourceKey::type_key(type_index),
        Value::Object(style.clone()),
    );
}

fn enter(element: &Strong<DependencyObject>) -> TestRoot {
    let root = TestRoot::new(
        SizeF {
            width: 100.0,
            height: 100.0,
        },
        1.0,
    );
    root.set_content(element);
    root
}

fn border_thickness(border: &DependencyObject) -> Thickness {
    match border.get_value(PropertyIndex(PROP_BORDER_BORDERTHICKNESS)) {
        Value::Struct(StructValue::Thickness(value)) => value,
        other => panic!("BorderThickness is a Thickness: {other:?}"),
    }
}

fn padding(control: &DependencyObject) -> Thickness {
    match control.get_value(PropertyIndex(PROP_CONTROL_PADDING)) {
        Value::Struct(StructValue::Thickness(value)) => value,
        other => panic!("Padding is a Thickness: {other:?}"),
    }
}

fn solid_brush(color: Color) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    brush
        .set_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), Value::Struct(StructValue::Color(color)))
        .expect("brush color");
    brush
}

// --- built-in style application (RES-04) ----------------------------------

#[test]
fn built_in_precedence_default_style_applies_on_enter() {
    let (control, type_index) = new_control("BuiltInPrecedence");
    let style = Style::create_for_target(type_index);
    add_setter(&style, PropertyIndex(PROP_CONTROL_PADDING), thickness(8.0));
    register_default_style(type_index, &style);

    assert_eq!(
        control.read_local_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE)),
        LocalValue::Unset,
        "the default style is not assigned to Style"
    );
    let _root = enter(&control);

    assert_eq!(padding(&control), Thickness {
        left: 8.0,
        top: 8.0,
        right: 8.0,
        bottom: 8.0
    });
    assert_eq!(
        control.base_value_source(PropertyIndex(PROP_CONTROL_PADDING)),
        BaseSource::BuiltInStyle
    );
    assert!(Style::built_in_applied(&control));
}

#[test]
fn explicit_overrides_built_in_style() {
    let (control, type_index) = new_control("ExplicitOverridesBuiltIn");
    let default_style = Style::create_for_target(type_index);
    add_setter(&default_style, PropertyIndex(PROP_CONTROL_PADDING), thickness(4.0));
    add_setter(&default_style, PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true));
    register_default_style(type_index, &default_style);

    let _root = enter(&control);
    assert_eq!(
        control.base_value_source(PropertyIndex(PROP_CONTROL_PADDING)),
        BaseSource::BuiltInStyle
    );

    let explicit = Style::create_for_target(type_index);
    add_setter(&explicit, PropertyIndex(PROP_CONTROL_PADDING), thickness(9.0));
    control
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE),
            Value::Object(explicit),
        )
        .expect("Style accepts the explicit style");

    assert_eq!(padding(&control), Thickness {
        left: 9.0,
        top: 9.0,
        right: 9.0,
        bottom: 9.0
    });
    assert_eq!(
        control.base_value_source(PropertyIndex(PROP_CONTROL_PADDING)),
        BaseSource::Style
    );
    assert_eq!(
        control.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)),
        Value::Bool(true),
        "a built-in setter not overridden by the explicit style stays effective"
    );
}

#[test]
fn local_value_overrides_explicit_and_built_in() {
    let (control, type_index) = new_control("LocalOverridesAll");
    let default_style = Style::create_for_target(type_index);
    add_setter(&default_style, PropertyIndex(PROP_CONTROL_PADDING), thickness(4.0));
    register_default_style(type_index, &default_style);
    let _root = enter(&control);

    let explicit = Style::create_for_target(type_index);
    add_setter(&explicit, PropertyIndex(PROP_CONTROL_PADDING), thickness(9.0));
    control
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE),
            Value::Object(explicit),
        )
        .expect("explicit style");

    control
        .set_value(PropertyIndex(PROP_CONTROL_PADDING), thickness(20.0))
        .expect("local value");
    assert_eq!(padding(&control).left, 20.0);
    assert_eq!(
        control.base_value_source(PropertyIndex(PROP_CONTROL_PADDING)),
        BaseSource::Local
    );

    control
        .clear_value(PropertyIndex(PROP_CONTROL_PADDING))
        .expect("clear local");
    assert_eq!(padding(&control).left, 9.0);
    assert_eq!(
        control.base_value_source(PropertyIndex(PROP_CONTROL_PADDING)),
        BaseSource::Style
    );

    control
        .clear_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE))
        .expect("clear explicit style");
    assert_eq!(padding(&control).left, 4.0);
    assert_eq!(
        control.base_value_source(PropertyIndex(PROP_CONTROL_PADDING)),
        BaseSource::BuiltInStyle
    );
}

#[test]
fn built_in_style_applies_once_across_reenter() {
    let (control, type_index) = new_control("BuiltInAppliesOnce");
    let style = Style::create_for_target(type_index);
    add_setter(&style, PropertyIndex(PROP_CONTROL_PADDING), thickness(4.0));
    register_default_style(type_index, &style);

    let root = TestRoot::new(
        SizeF {
            width: 100.0,
            height: 100.0,
        },
        1.0,
    );
    let content_root = root.content_root();
    content_root.set_root_visual(Some(control.clone())).expect("enter");
    assert_eq!(
        control.base_value_source(PropertyIndex(PROP_CONTROL_PADDING)),
        BaseSource::BuiltInStyle
    );

    content_root.set_root_visual(None).expect("leave");
    root.pump();
    assert_eq!(
        control.get_value(PropertyIndex(PROP_CONTROL_PADDING)),
        thickness(4.0),
        "the built-in style stays applied after leave"
    );

    content_root
        .set_root_visual(Some(control.clone()))
        .expect("re-enter");
    assert!(Style::built_in_applied(&control));
    assert_eq!(
        control.get_value(PropertyIndex(PROP_CONTROL_PADDING)),
        thickness(4.0),
        "re-entering does not double-apply the built-in style"
    );
}

// --- FrameworkElement.Style change hook (RES-03) -------------------------

#[test]
fn explicit_style_change_unapplies_old_and_applies_new() {
    let (control, type_index) = new_control("StyleChangeHook");
    let first = Style::create_for_target(type_index);
    add_setter(&first, PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), text("First"));
    add_setter(&first, PropertyIndex(PROP_CONTROL_PADDING), thickness(3.0));
    control
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE),
            Value::Object(first),
        )
        .expect("first style");
    assert_eq!(
        control.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        text("First")
    );

    let second = Style::create_for_target(type_index);
    add_setter(&second, PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), text("Second"));
    control
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE),
            Value::Object(second),
        )
        .expect("second style");

    assert_eq!(
        control.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        text("Second")
    );
    assert_eq!(
        control.get_value(PropertyIndex(PROP_CONTROL_PADDING)),
        Value::Struct(StructValue::Thickness(Thickness::default())),
        "the old style's setter was unapplied"
    );
}

#[test]
fn target_type_mismatch_refused_by_validate_set() {
    let (control, _) = new_control("TargetTypeMismatch");
    let (_, other_type) = new_control("TargetTypeOther");
    let wrong = Style::create_for_target(other_type);
    add_setter(&wrong, PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false));

    assert_eq!(
        control.set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE),
            Value::Object(wrong),
        ),
        Err(PropertyError::TypeMismatch),
        "a mismatched TargetType is refused before the store mutates (T-04-23)"
    );
    assert_eq!(
        control.read_local_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE)),
        LocalValue::Unset
    );
    assert_eq!(
        control.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)),
        Value::Bool(true)
    );

    // Border chains its validate_set to FrameworkElement's, so it refuses too.
    let border = Border::create();
    let wrong_border = Style::create_for_target(TypeIndex(TYPE_CONTROL));
    assert_eq!(
        border.set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE),
            Value::Object(wrong_border),
        ),
        Err(PropertyError::TypeMismatch)
    );
}

#[test]
fn binding_valued_setter_attaches_binding_expression() {
    struct ViewModel {
        value: RefCell<Value>,
    }

    impl BindableObject for ViewModel {
        fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
            Ok((name == "Value").then(|| self.value.borrow().clone()))
        }

        fn set(&self, _name: &str, _value: Value) -> Result<(), SourceError> {
            Err(SourceError::Unsupported)
        }

        fn subscribe(&self, _name: &str, _callback: PropertyChangeFn, _ctx: *mut c_void) -> u64 {
            0
        }

        fn unsubscribe(&self, _name: &str, _token: u64) {}
    }

    let (control, type_index) = new_control("BindingValuedSetter");
    let binding = Binding::with_path("Value");
    let vm = Rc::new(ViewModel {
        value: RefCell::new(text("Bound")),
    });
    Binding::set_source(&binding, Value::Object(ExternalObjectReference::wrap(vm)))
        .expect("binding source");
    let style = Style::create_for_target(type_index);
    add_setter(
        &style,
        PropertyIndex(PROP_FRAMEWORKELEMENT_TAG),
        Value::Object(binding),
    );
    register_default_style(type_index, &style);

    let _root = enter(&control);
    assert!(
        control.has_expression(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        "the Binding-valued setter attached a binding expression"
    );
    assert_eq!(
        control.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        text("Bound")
    );
}

// --- ported Given_DependencyProperty style rows ---------------------------

#[test]
fn when_set_style_property() {
    let style = Style::create_for_target(TypeIndex(TYPE_BORDER));
    add_setter(&style, PropertyIndex(PROP_BORDER_BORDERTHICKNESS), thickness(10.0));

    let sut = Border::create();
    sut.set_value(PropertyIndex(PROP_BORDER_BORDERTHICKNESS), thickness(100.0))
        .expect("local");

    assert_eq!(border_thickness(&sut), Thickness {
        left: 100.0,
        top: 100.0,
        right: 100.0,
        bottom: 100.0
    });

    sut.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), Value::Object(style))
        .expect("style");
    assert_eq!(
        border_thickness(&sut),
        Thickness {
            left: 100.0,
            top: 100.0,
            right: 100.0,
            bottom: 100.0
        },
        "the local value stays 100 after the style is applied"
    );

    sut.clear_value(PropertyIndex(PROP_BORDER_BORDERTHICKNESS))
        .expect("clear local");
    assert_eq!(
        border_thickness(&sut),
        Thickness {
            left: 10.0,
            top: 10.0,
            right: 10.0,
            bottom: 10.0
        },
        "clearing the local value falls back to the style value"
    );
}

#[test]
fn when_set_style_multiple_property() {
    let style = Style::create_for_target(TypeIndex(TYPE_BORDER));
    add_setter(&style, PropertyIndex(PROP_BORDER_BORDERTHICKNESS), thickness(10.0));
    add_setter(&style, PropertyIndex(PROP_BORDER_PADDING), thickness(4.0));

    let sut = Border::create();
    sut.set_value(PropertyIndex(PROP_BORDER_BORDERTHICKNESS), thickness(100.0))
        .expect("local");
    sut.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), Value::Object(style))
        .expect("style");

    assert_eq!(border_thickness(&sut).left, 100.0);
    assert_eq!(
        match sut.get_value(PropertyIndex(PROP_BORDER_PADDING)) {
            Value::Struct(StructValue::Thickness(value)) => value.left,
            other => panic!("Padding is a Thickness: {other:?}"),
        },
        4.0,
        "the style's second setter applies while the local value wins"
    );

    sut.clear_value(PropertyIndex(PROP_BORDER_BORDERTHICKNESS))
        .expect("clear local");
    assert_eq!(border_thickness(&sut).left, 10.0);
}

extern "C" fn record_change(
    _ctx: *mut c_void,
    sender: *const DependencyObject,
    change: *const PropertyChange,
) {
    let sender = unsafe { &*sender };
    let change = unsafe { &*change };
    let source = sender.base_value_source(change.property);
    RECORDED.with(|log| {
        log.borrow_mut()
            .push((change.property.0, source, change.new_value.clone()))
    });
}

fn take_recorded() -> Vec<(u32, BaseSource, Value)> {
    RECORDED.with(|log| log.borrow_mut().drain(..).collect())
}

#[test]
fn when_set_style_property_precedence_in_context() {
    let _ = take_recorded();
    let style = Style::create_for_target(TypeIndex(TYPE_BORDER));
    add_setter(&style, PropertyIndex(PROP_BORDER_BORDERTHICKNESS), thickness(10.0));

    let sut = Border::create();
    sut.set_value(PropertyIndex(PROP_BORDER_BORDERTHICKNESS), thickness(100.0))
        .expect("local");
    sut.register_property_changed_callback(
        PropertyIndex(PROP_BORDER_BORDERTHICKNESS),
        record_change,
        std::ptr::null_mut(),
    );
    let _ = take_recorded();

    sut.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), Value::Object(style))
        .expect("style");
    assert!(
        take_recorded().is_empty(),
        "no change fires while the local value shadows the style"
    );

    sut.clear_value(PropertyIndex(PROP_BORDER_BORDERTHICKNESS))
        .expect("clear local");
    let recorded = take_recorded();
    assert_eq!(recorded.len(), 1);
    assert_eq!(
        recorded[0].1,
        BaseSource::Style,
        "the change callback observes Style precedence when the local value is cleared"
    );
}

#[test]
fn when_set_style_property_precedence_in_context_no_local() {
    let _ = take_recorded();
    let style = Style::create_for_target(TypeIndex(TYPE_BORDER));
    add_setter(&style, PropertyIndex(PROP_BORDER_BORDERTHICKNESS), thickness(10.0));

    let sut = Border::create();
    sut.register_property_changed_callback(
        PropertyIndex(PROP_BORDER_BORDERTHICKNESS),
        record_change,
        std::ptr::null_mut(),
    );
    let _ = take_recorded();

    sut.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), Value::Object(style))
        .expect("style");
    let recorded = take_recorded();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].1, BaseSource::Style);
    assert_eq!(recorded[0].2, thickness(10.0));
}

thread_local! {
    static CALLBACK_SUT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

extern "C" fn tag_callback_sets_style(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    change: *const PropertyChange,
) {
    let change = unsafe { &*change };
    let style = change.new_value.clone();
    CALLBACK_SUT.with(|slot| {
        if let Some(sut) = slot.borrow().as_ref() {
            let _ = sut.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), style);
        }
    });
}

extern "C" fn thickness_callback_sets_child(
    _ctx: *mut c_void,
    sender: *const DependencyObject,
    change: *const PropertyChange,
) {
    let sender = unsafe { &*sender };
    let change = unsafe { &*change };
    let source = sender.base_value_source(change.property);
    RECORDED.with(|log| {
        log.borrow_mut()
            .push((change.property.0, source, change.new_value.clone()))
    });
    CALLBACK_SUT.with(|slot| {
        if let Some(sut) = slot.borrow().as_ref() {
            let _ = sut.set_value(
                PropertyIndex(PROP_BORDER_CHILD),
                Value::Object(Rectangle::create()),
            );
        }
    });
}

#[test]
fn when_set_style_property_from_callback_precedence_in_context_no_local() {
    let _ = take_recorded();
    let style = Style::create_for_target(TypeIndex(TYPE_BORDER));
    add_setter(&style, PropertyIndex(PROP_BORDER_BORDERTHICKNESS), thickness(10.0));

    let sut = Border::create();
    CALLBACK_SUT.with(|slot| *slot.borrow_mut() = Some(sut.clone()));
    sut.register_property_changed_callback(
        PropertyIndex(PROP_FRAMEWORKELEMENT_TAG),
        tag_callback_sets_style,
        std::ptr::null_mut(),
    );
    sut.register_property_changed_callback(
        PropertyIndex(PROP_BORDER_BORDERTHICKNESS),
        thickness_callback_sets_child,
        std::ptr::null_mut(),
    );
    sut.register_property_changed_callback(
        PropertyIndex(PROP_BORDER_CHILD),
        record_change,
        std::ptr::null_mut(),
    );
    let _ = take_recorded();

    sut.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), Value::Object(style))
        .expect("Tag set from outside");

    let recorded = take_recorded();
    let thickness_change = recorded
        .iter()
        .find(|(property, _, _)| *property == PROP_BORDER_BORDERTHICKNESS)
        .expect("BorderThickness changed from the style setter");
    assert_eq!(thickness_change.1, BaseSource::Style);
    let child_change = recorded
        .iter()
        .find(|(property, _, _)| *property == PROP_BORDER_CHILD)
        .expect("Child changed from the callback");
    assert_eq!(child_change.1, BaseSource::Local);
    assert!(matches!(child_change.2, Value::Object(_)));
    CALLBACK_SUT.with(|slot| *slot.borrow_mut() = None);
}

#[test]
fn when_set_with_both_style_and_local_value() {
    let type_index =
        register_type(&unique_name("BothStyleAndLocal"), TypeIndex(TYPE_FRAMEWORKELEMENT))
            .expect("type");
    let prop_a = DependencyProperty::register(
        type_index,
        "PropA",
        VALUE_KIND_STRING,
        PropertyMetadata::default(),
        0,
    )
    .expect("PropA");
    let prop_b = DependencyProperty::register(
        type_index,
        "PropB",
        VALUE_KIND_STRING,
        PropertyMetadata::default(),
        0,
    )
    .expect("PropB");

    let style = Style::create_for_target(type_index);
    add_setter(&style, prop_a, text("StyleValue"));
    add_setter(&style, prop_b, text("StyleValueForB"));

    let sut = DependencyObject::with_type(type_index, FrameworkElement::class_vtable());
    sut.set_value(prop_a, text("LocalValue")).expect("local PropA");

    assert_eq!(sut.get_value(prop_a), text("LocalValue"));
    assert_eq!(sut.get_value(prop_b), Value::Null);

    sut.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), Value::Object(style))
        .expect("style");
    assert_eq!(sut.get_value(prop_a), text("LocalValue"));
    assert_eq!(sut.get_value(prop_b), text("StyleValueForB"));

    sut.clear_value(prop_a).expect("clear local PropA");
    assert_eq!(sut.get_value(prop_a), text("StyleValue"));
    assert_eq!(sut.get_value(prop_b), text("StyleValueForB"));

    sut.clear_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE))
        .expect("clear style");
    assert_eq!(sut.get_value(prop_a), Value::Null);
    assert_eq!(sut.get_value(prop_b), Value::Null);
}

#[test]
fn when_set_within_style_application() {
    let _ = take_recorded();
    let (control, type_index) = new_control("WithinStyleApplication");
    let default_style = Style::create_for_target(type_index);
    add_setter(&default_style, PropertyIndex(PROP_CONTROL_PADDING), thickness(8.0));
    register_default_style(type_index, &default_style);

    control.register_property_changed_callback(
        PropertyIndex(PROP_CONTROL_PADDING),
        record_change,
        std::ptr::null_mut(),
    );
    let _root = enter(&control);

    let recorded = take_recorded();
    let padding_change = recorded
        .iter()
        .find(|(property, _, _)| *property == PROP_CONTROL_PADDING)
        .expect("the default style changed Padding");
    assert_eq!(
        padding_change.1,
        BaseSource::BuiltInStyle,
        "the change callback observes BuiltInStyle precedence"
    );

    // A value set from the callback stays a local value.
    control
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), text("Frogurt"))
        .expect("set from callback");
    assert_eq!(
        control.read_local_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        LocalValue::Value(text("Frogurt"))
    );
}

// --- ported Given_Transform style-sharing rows ----------------------------

#[test]
fn when_render_transform_shared_by_style_then_discarded_elements_collected() {
    let baseline = live_objects();
    {
        let transform = ScaleTransform::create();
        ScaleTransform::set_scale_x(&transform, 2.0).expect("scale x");
        ScaleTransform::set_scale_y(&transform, 2.0).expect("scale y");

        let style = Style::create_for_target(TypeIndex(TYPE_BORDER));
        add_setter(
            &style,
            PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM),
            Value::Object(transform.clone()),
        );

        let elements: Vec<Strong<DependencyObject>> = (0..5)
            .map(|_| {
                let element = Border::create();
                element
                    .set_value(
                        PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE),
                        Value::Object(style.clone()),
                    )
                    .expect("style");
                element
            })
            .collect();
        for element in &elements {
            let Value::Object(applied) =
                element.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM))
            else {
                panic!("RenderTransform is the shared transform");
            };
            assert!(applied.ptr_eq(&transform));
        }
        drop(elements);
        // Only the style, its collection, the setter and the shared transform remain.
        assert_eq!(live_objects(), baseline + 4);

        let survivor = Border::create();
        survivor
            .set_value(
                PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE),
                Value::Object(style.clone()),
            )
            .expect("style");
        let Value::Object(applied) =
            survivor.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM))
        else {
            panic!("the shared transform drives the survivor");
        };
        assert!(applied.ptr_eq(&transform));
        assert_eq!(
            survivor.base_value_source(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM)),
            BaseSource::Style
        );
    }
    assert_eq!(live_objects(), baseline);
}

#[test]
fn when_projection_shared_by_style_then_discarded_elements_collected() {
    let baseline = live_objects();
    {
        let projection_type =
            register_type(&unique_name("Projection"), TypeIndex(TYPE_PROJECTION)).unwrap();
        static EMPTY: ClassVTable = ClassVTable {
            type_index: TypeIndex(TYPE_PROJECTION),
            ..ClassVTable::EMPTY
        };
        let projection = DependencyObject::with_type(projection_type, &EMPTY);

        let style = Style::create_for_target(TypeIndex(TYPE_BORDER));
        add_setter(
            &style,
            PropertyIndex(PROP_UIELEMENT_PROJECTION),
            Value::Object(projection.clone()),
        );

        let elements: Vec<Strong<DependencyObject>> = (0..5)
            .map(|_| {
                let element = Border::create();
                element
                    .set_value(
                        PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE),
                        Value::Object(style.clone()),
                    )
                    .expect("style");
                element
            })
            .collect();
        drop(elements);
        assert_eq!(live_objects(), baseline + 4);

        let survivor = Border::create();
        survivor
            .set_value(
                PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE),
                Value::Object(style.clone()),
            )
            .expect("style");
        let Value::Object(applied) =
            survivor.get_value(PropertyIndex(PROP_UIELEMENT_PROJECTION))
        else {
            panic!("the shared projection drives the survivor");
        };
        assert!(applied.ptr_eq(&projection));
    }
    assert_eq!(live_objects(), baseline);
}

// --- ported Given_MergedAppResources_ThemeResource row --------------------

#[test]
fn when_merged_app_resource_theme_resource_on_direct_property_and_setter() {
    const LIGHT: Color = Color {
        a: 0xFF,
        r: 0xFF,
        g: 0xFF,
        b: 0xFF,
    };
    install_system_settings(Arc::new(FixedSystemSettings::light()));

    let direct_brush = solid_brush(LIGHT);
    let setter_brush = solid_brush(LIGHT);
    let brushes = ResourceDictionary::create();
    let light_dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(
        &light_dictionary,
        "DirectBrush".into(),
        Value::Object(direct_brush.clone()),
    );
    ResourceDictionary::insert(
        &light_dictionary,
        "SetterBrush".into(),
        Value::Object(setter_brush.clone()),
    );
    ResourceDictionary::add_theme_dictionary(&brushes, "Light", light_dictionary).unwrap();

    let border_style = Style::create_for_target(TypeIndex(TYPE_BORDER));
    add_setter(
        &border_style,
        PropertyIndex(PROP_BORDER_BORDERBRUSH),
        theme_resource_value("SetterBrush"),
    );
    let styles = ResourceDictionary::create();
    ResourceDictionary::insert(
        &styles,
        "StyledBorderStyle".into(),
        Value::Object(border_style),
    );

    let app_resources = Application::resources();
    ResourceDictionary::merge(&app_resources, &brushes).expect("merge brushes");
    ResourceDictionary::merge(&app_resources, &styles).expect("merge styles");

    let border = Border::create();
    assert!(set_theme_resource(
        &border,
        PropertyIndex(PROP_BORDER_BACKGROUND),
        "DirectBrush",
        BaseSource::Local,
    ));
    let Value::Object(style) = ResourceDictionary::lookup(
        &app_resources,
        &"StyledBorderStyle".into(),
        Theme::Light,
        false,
    )
    .expect("style resolves from merged app resources") else {
        panic!("the merged app resource is a Style");
    };
    border
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), Value::Object(style))
        .expect("style");

    let Value::Object(background) = border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)) else {
        panic!("Background is a brush");
    };
    assert!(background.ptr_eq(&direct_brush));
    let Value::Object(border_brush) = border.get_value(PropertyIndex(PROP_BORDER_BORDERBRUSH))
    else {
        panic!("BorderBrush is a brush");
    };
    assert!(
        border_brush.ptr_eq(&setter_brush),
        "the Style setter's ThemeResource resolved through the merged app resources"
    );
    framework_theming::clear_system_settings();
}

// --- ported Given_TextBlock row -------------------------------------------

#[test]
fn when_text_set_by_style_setter() {
    let style = Style::create_for_target(TypeIndex(TYPE_TEXTBLOCK));
    add_setter(&style, PropertyIndex(PROP_TEXTBLOCK_TEXT), text("Hello from style"));

    let sut = TextBlock::create();
    sut.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), Value::Object(style))
        .expect("style");

    assert_eq!(
        sut.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)),
        text("Hello from style"),
        "TextBlock.Text is set by the style setter (pixel rendering is covered by the text suite)"
    );
}
