//! `Style`, `Setter`, `BasedOn`, sealing, explicit and implicit application at style precedence,
//! and the default-style registry (RES-03, RES-04). All trees are built from code (D-08,
//! D-12); Uno XAML-built rows are translated with citations.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/style/Style.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp
//!   winui@14364e6c src/dxaml/xcp/components/resources/ResourceResolver.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Style/Style.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Setter.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/SetterBaseCollection.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Style.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Explicit_Style.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Implicit_Style.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ThemeResource.cs

use std::cell::Cell;

use uno_base::Strong;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_CONTROL_FONTSIZE, PROP_CONTROL_FOREGROUND, PROP_CONTROL_ISENABLED, PROP_CONTROL_PADDING,
    PROP_FRAMEWORKELEMENT_RESOURCES, PROP_FRAMEWORKELEMENT_TAG, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_UIELEMENT_ISHITTESTVISIBLE, TYPE_BINDING, TYPE_CONTROL, TYPE_FRAMEWORKELEMENT,
    TYPE_TEMPLATEBINDING,
};
use uno_props::{
    BaseSource, ClassVTable, DependencyObject, LocalValue, SolidColorBrush, StructValue, Theme,
    Value,
};
use uno_styling::{
    ResourceDictionary, ResourceKey, Setter, SetterBaseCollection, Style, StyleError,
    theme_resource_value,
};
use uno_types::{Color, Thickness};

thread_local! {
    static COUNTER: Cell<u32> = const { Cell::new(0) };
}

static FRAMEWORK_ELEMENT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    ..ClassVTable::EMPTY
};

static CONTROL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CONTROL),
    ..ClassVTable::EMPTY
};

fn unique_name(prefix: &str) -> String {
    let n = COUNTER.with(|c| {
        let value = c.get();
        c.set(value + 1);
        value
    });
    format!("Uno.Styling.StyleTests.{prefix}.{n}")
}

fn new_fe(prefix: &str) -> (Strong<DependencyObject>, TypeIndex) {
    let type_index =
        register_type(&unique_name(prefix), TypeIndex(TYPE_FRAMEWORKELEMENT)).expect("type");
    (
        DependencyObject::with_type(type_index, &FRAMEWORK_ELEMENT_VTABLE),
        type_index,
    )
}

fn new_control(prefix: &str) -> (Strong<DependencyObject>, TypeIndex) {
    let type_index = register_type(&unique_name(prefix), TypeIndex(TYPE_CONTROL)).expect("type");
    (
        DependencyObject::with_type(type_index, &CONTROL_VTABLE),
        type_index,
    )
}

fn new_derived_type(prefix: &str, base: TypeIndex) -> TypeIndex {
    register_type(&unique_name(prefix), base).expect("derived type")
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

fn color_value(color: Color) -> Value {
    Value::Struct(StructValue::Color(color))
}

fn attach_resources(element: &Strong<DependencyObject>, dictionary: &Strong<DependencyObject>) {
    element
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES),
            Value::Object(dictionary.clone()),
        )
        .expect("FrameworkElement.Resources accepts a ResourceDictionary");
}

// --- sealing (Given_Style: 5 tests) --------------------------------------

#[test]
fn when_sealed_style_add_setter() {
    let style = Style::create_for_target(TypeIndex(TYPE_CONTROL));
    add_setter(&style, PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true));
    Style::seal(&style).expect("seal");

    assert!(Style::is_sealed(&style));
    let setters = Style::setters(&style);
    assert!(SetterBaseCollection::is_sealed(&setters));
    assert!(Setter::is_sealed(&SetterBaseCollection::get_at(&setters, 0).expect("setter 0")));

    let extra = Setter::create_with(PropertyIndex(PROP_UIELEMENT_ISHITTESTVISIBLE), Value::Bool(true));
    assert_eq!(
        SetterBaseCollection::add(&setters, &extra),
        Err(StyleError::Sealed),
        "adding a setter to a sealed style's collection is refused"
    );
}

#[test]
fn when_sealed_style_remove() {
    let style = Style::create_for_target(TypeIndex(TYPE_CONTROL));
    add_setter(&style, PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true));
    Style::seal(&style).expect("seal");

    assert!(Style::is_sealed(&style));
    let setters = Style::setters(&style);
    assert!(SetterBaseCollection::is_sealed(&setters));
    assert!(Setter::is_sealed(&SetterBaseCollection::get_at(&setters, 0).expect("setter 0")));

    // Uno's `DependencyObjectCollection.Clear` does not validate the sealed state.
    SetterBaseCollection::clear(&setters);
    assert!(SetterBaseCollection::is_empty(&setters));
}

#[test]
fn when_sealed_style_setter_update() {
    let style = Style::create_for_target(TypeIndex(TYPE_CONTROL));
    let setter = add_setter(&style, PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true));
    Style::seal(&style).expect("seal");

    assert!(Style::is_sealed(&style));
    let setters = Style::setters(&style);
    assert!(SetterBaseCollection::is_sealed(&setters));
    assert!(Setter::is_sealed(&setters_at(&setters, 0)));

    assert_eq!(
        Setter::set_value(&setter, Value::Null),
        Err(StyleError::Sealed),
        "updating a sealed setter's Value is refused"
    );
    assert_eq!(Setter::value(&setter), Value::Bool(true));
}

fn setters_at(setters: &Strong<DependencyObject>, index: usize) -> Strong<DependencyObject> {
    SetterBaseCollection::get_at(setters, index).expect("setter")
}

#[test]
fn when_sealed_style_based_on_sealed() {
    let base = Style::create_for_target(TypeIndex(TYPE_CONTROL));
    add_setter(&base, PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true));

    let derived = Style::create_for_target(TypeIndex(TYPE_CONTROL));
    Style::set_based_on(&derived, Some(&base)).expect("BasedOn");
    add_setter(&derived, PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true));

    Style::seal(&derived).expect("seal");

    for style in [&base, &derived] {
        assert!(Style::is_sealed(style));
        let setters = Style::setters(style);
        assert!(SetterBaseCollection::is_sealed(&setters));
        assert!(Setter::is_sealed(&SetterBaseCollection::get_at(&setters, 0).expect("setter 0")));
    }
}

#[test]
fn when_sealed_style_on_apply() {
    let base = Style::create_for_target(TypeIndex(TYPE_CONTROL));
    add_setter(&base, PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true));

    let derived = Style::create_for_target(TypeIndex(TYPE_CONTROL));
    Style::set_based_on(&derived, Some(&base)).expect("BasedOn");
    add_setter(&derived, PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true));

    let (control, _) = new_control("PlainControl");
    Style::apply(&derived, &control).expect("apply seals the style and its chain");

    for style in [&base, &derived] {
        assert!(Style::is_sealed(style));
        let setters = Style::setters(style);
        assert!(SetterBaseCollection::is_sealed(&setters));
        assert!(Setter::is_sealed(&SetterBaseCollection::get_at(&setters, 0).expect("setter 0")));
    }
}

#[test]
fn when_based_on_sealed() {
    let base = Style::create_for_target(TypeIndex(TYPE_CONTROL));
    let derived = Style::create_for_target(TypeIndex(TYPE_CONTROL));
    Style::set_based_on(&derived, Some(&base)).expect("BasedOn");
    Style::seal(&derived).expect("seal");
    assert!(Style::is_sealed(&base) && Style::is_sealed(&derived));

    // Setting BasedOn on a sealed style is refused.
    let other = Style::create_for_target(TypeIndex(TYPE_CONTROL));
    assert_eq!(
        Style::set_based_on(&derived, Some(&other)),
        Err(StyleError::Sealed)
    );

    // A BasedOn cycle is refused before any setter write (Pitfall 4, T-04-22).
    let a = Style::create_for_target(TypeIndex(TYPE_CONTROL));
    let b = Style::create_for_target(TypeIndex(TYPE_CONTROL));
    Style::set_based_on(&a, Some(&b)).expect("a -> b");
    Style::set_based_on(&b, Some(&a)).expect("b -> a");
    let (control, _) = new_control("CycleControl");
    assert_eq!(Style::seal(&a), Err(StyleError::BasedOnCycle));
    assert_eq!(Style::apply(&a, &control).err(), Some(StyleError::BasedOnCycle));
    assert_eq!(
        control.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)),
        Value::Bool(true),
        "a cyclic style writes nothing"
    );
}

// --- explicit style application (Given_Explicit_Style: 9 tests) ----------

#[test]
fn when_custom_type() {
    // Explicit styles are not additive with the implicit style (Uno
    // `When_Custom_Type`: explicit value wins; the implicit-only property reverts).
    let (element, type_index) = new_fe("CustomType");
    let dictionary = ResourceDictionary::create();
    let implicit = Style::create_for_target(type_index);
    add_setter(&implicit, PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), text("TopImplicitStyleValue"));
    add_setter(&implicit, PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(42.0));
    ResourceDictionary::insert(
        &dictionary,
        ResourceKey::type_key(type_index),
        Value::Object(implicit.clone()),
    );
    attach_resources(&element, &dictionary);
    Style::apply_implicit(&implicit, &element).expect("implicit apply");
    assert_eq!(
        element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        text("TopImplicitStyleValue")
    );

    let explicit = Style::create_for_target(type_index);
    add_setter(&explicit, PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), text("FromDefault"));
    let bindings = Style::on_style_property_changed(&element, &Value::Object(explicit), true);
    assert!(bindings.is_empty());

    assert_eq!(
        element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        text("FromDefault"),
        "the explicit style's setter is effective"
    );
    assert_eq!(
        element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)),
        Value::F64(f64::NAN),
        "an implicit-only setter is not additive with the explicit style"
    );
}

#[test]
fn when_framework_type() {
    // Explicit styles are additive with the built-in style: each property keeps its own base
    // source (Uno `When_Framework_Type`: explicit sets a property, the built-in sets another).
    let (control, type_index) = new_control("FrameworkType");
    let built_in = Style::create_for_target(type_index);
    add_setter(&built_in, PropertyIndex(PROP_CONTROL_PADDING), thickness(4.0));
    Style::apply_built_in(&built_in, &control).expect("built-in apply");

    let explicit = Style::create_for_target(type_index);
    add_setter(&explicit, PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false));
    Style::on_style_property_changed(&control, &Value::Object(explicit), true);

    assert_eq!(
        control.get_value(PropertyIndex(PROP_CONTROL_PADDING)),
        thickness(4.0)
    );
    assert_eq!(
        control.base_value_source(PropertyIndex(PROP_CONTROL_PADDING)),
        BaseSource::BuiltInStyle
    );
    assert_eq!(
        control.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)),
        Value::Bool(false)
    );
    assert_eq!(
        control.base_value_source(PropertyIndex(PROP_CONTROL_ISENABLED)),
        BaseSource::Style
    );
}

#[test]
fn when_custom_from_framework_type() {
    // A style targeting a base type applies to a derived element; a style targeting an
    // unrelated type is refused with a TargetTypeMismatch (T-04-23).
    let base_type = register_type(
        &unique_name("BaseControl"),
        TypeIndex(TYPE_CONTROL),
    )
    .expect("base type");
    let derived_type = new_derived_type("DerivedControl", base_type);
    let element = DependencyObject::with_type(derived_type, &CONTROL_VTABLE);

    let style = Style::create_for_target(base_type);
    add_setter(&style, PropertyIndex(PROP_CONTROL_PADDING), thickness(8.0));
    Style::apply(&style, &element).expect("base-targeted style applies to derived element");
    assert_eq!(
        element.get_value(PropertyIndex(PROP_CONTROL_PADDING)),
        thickness(8.0)
    );

    let unrelated = new_fe("UnrelatedType").1;
    let wrong = Style::create_for_target(unrelated);
    assert_eq!(
        Style::apply(&wrong, &element).err(),
        Some(StyleError::TargetTypeMismatch {
            target: unrelated,
            element: derived_type,
        })
    );
}

#[test]
fn when_custom_type_and_custom_key() {
    // DefaultStyleKey modified so the base framework type defaults are not applied.
    let (control, type_index) = new_control("CustomKeyControl");
    let framework = uno_styling::framework_generic();
    let own_style = Style::create_for_target(type_index);
    add_setter(&own_style, PropertyIndex(PROP_CONTROL_PADDING), thickness(5.0));
    ResourceDictionary::insert(
        &framework,
        ResourceKey::type_key(type_index),
        Value::Object(own_style),
    );

    // Default key resolves to the element's own type and finds the registered style.
    assert_eq!(
        uno_styling::default_style_key(&control),
        ResourceKey::type_key(type_index)
    );
    assert!(uno_styling::get_built_in_style_for_key(
        &uno_styling::default_style_key(&control),
        Theme::Light,
        false
    )
    .is_some());

    // A custom key resolves elsewhere, so the own-type default style is not found.
    let custom_key = new_fe("CustomKeyTarget").1;
    control
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_CONTROL_DEFAULTSTYLEKEY),
            Value::Str(unique_type_name(custom_key).into()),
        )
        .expect("DefaultStyleKey accepts a type-name string");
    assert_eq!(
        uno_styling::default_style_key(&control),
        ResourceKey::type_key(custom_key)
    );
    assert!(
        uno_styling::get_built_in_style_for_key(
            &uno_styling::default_style_key(&control),
            Theme::Light,
            false
        )
        .is_none(),
        "the custom key does not fall back to the element's own type"
    );
}

fn unique_type_name(type_index: TypeIndex) -> String {
    uno_meta::metadata_api::type_info(type_index)
        .map(|info| info.name().to_string())
        .unwrap_or_default()
}

#[test]
fn when_explicit_style_unset() {
    // Clearing the explicit Style falls back to the implicit style.
    let (element, type_index) = new_fe("ExplicitUnset");
    let dictionary = ResourceDictionary::create();
    let implicit = Style::create_for_target(type_index);
    add_setter(&implicit, PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), text("InnerTreeImplicit"));
    ResourceDictionary::insert(
        &dictionary,
        ResourceKey::type_key(type_index),
        Value::Object(implicit),
    );
    attach_resources(&element, &dictionary);

    let explicit = Style::create_for_target(type_index);
    add_setter(&explicit, PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), text("Explicit"));
    Style::on_style_property_changed(&element, &Value::Object(explicit), true);
    assert_eq!(
        element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        text("Explicit")
    );

    // `FrameworkElement.Style = null` / UnsetValue: active style becomes the implicit style.
    Style::on_style_property_changed(&element, &Value::Null, true);
    assert_eq!(
        element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        text("InnerTreeImplicit"),
        "clearing the explicit style re-applies the implicit style"
    );
}

#[test]
fn when_custom_key_local_and_explicit() {
    // Local value wins over the built-in default style; an explicit style wins over it too.
    let (control, type_index) = new_control("CustomKeyLocalExplicit");
    let framework = uno_styling::framework_generic();
    let default_style = Style::create_for_target(type_index);
    add_setter(&default_style, PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false));
    ResourceDictionary::insert(
        &framework,
        ResourceKey::type_key(type_index),
        Value::Object(default_style.clone()),
    );

    Style::apply_built_in(&default_style, &control).expect("built-in apply");
    control
        .set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true))
        .expect("local value");
    assert_eq!(
        control.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)),
        Value::Bool(true),
        "a local value overrides the built-in style"
    );
    assert_eq!(
        control.base_value_source(PropertyIndex(PROP_CONTROL_ISENABLED)),
        BaseSource::Local
    );

    let (other, other_type) = new_control("CustomKeyExplicit");
    let other_default = Style::create_for_target(other_type);
    add_setter(&other_default, PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false));
    Style::apply_built_in(&other_default, &other).expect("built-in apply");
    let explicit = Style::create_for_target(other_type);
    add_setter(&explicit, PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true));
    Style::on_style_property_changed(&other, &Value::Object(explicit), true);
    assert_eq!(
        other.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)),
        Value::Bool(true),
        "an explicit style overrides the built-in style"
    );
    assert_eq!(
        other.base_value_source(PropertyIndex(PROP_CONTROL_ISENABLED)),
        BaseSource::Style
    );
}

#[test]
fn when_multiple_styles_with_nested_templates() {
    // Uno's row applies three explicit styles (with templates) to three elements and checks
    // each element's styled value. Templates land in plan 04-10; the style-application half is
    // three independent explicit styles applied to three elements.
    for (index, expected) in ["RadioButtonText1", "RadioButtonText2", "RadioButtonText3"]
        .into_iter()
        .enumerate()
    {
        let (element, type_index) = new_fe(&format!("MultipleStyles{index}"));
        let style = Style::create_for_target(type_index);
        add_setter(&style, PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), text(expected));
        Style::on_style_property_changed(&element, &Value::Object(style), true);
        assert_eq!(
            element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
            text(expected)
        );
    }
}

#[test]
fn when_inline_style() {
    let (control, type_index) = new_control("InlineStyle");
    let style = Style::create_for_target(type_index);
    add_setter(&style, PropertyIndex(PROP_CONTROL_FONTSIZE), Value::F64(38.0));
    Style::on_style_property_changed(&control, &Value::Object(style), true);
    assert_eq!(
        control.get_value(PropertyIndex(PROP_CONTROL_FONTSIZE)),
        Value::F64(38.0)
    );
}

#[test]
fn when_style_based_on_is_null() {
    let (element, type_index) = new_fe("NullBasedOn");
    let style = Style::create_for_target(type_index);
    add_setter(&style, PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), text("NullBasedOn"));
    Style::set_based_on(&style, None).expect("null BasedOn");
    assert!(Style::based_on(&style).is_none());
    Style::apply(&style, &element).expect("apply");
    assert_eq_tag(&element, "NullBasedOn");

    let base = Style::create();
    add_setter(&base, PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(10.0));
    let derived = Style::create();
    Style::set_based_on(&derived, Some(&base)).expect("BasedOn");
    assert!(Style::based_on(&derived).is_some());

    let (element2, _) = new_fe("BasedOnNotNull");
    Style::apply(&derived, &element2).expect("apply based-on style");
    assert_eq!(
        element2.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)),
        Value::F64(10.0)
    );
}

fn assert_eq_tag(element: &DependencyObject, expected: &str) {
    assert_eq!(
        element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        text(expected)
    );
}

// --- application semantics ------------------------------------------------

#[test]
fn based_on_flattening_derived_overrides_base() {
    let (element, type_index) = new_fe("BasedOnFlatten");
    let base = Style::create_for_target(type_index);
    add_setter(&base, PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), text("Base"));
    add_setter(&base, PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(10.0));
    let derived = Style::create_for_target(type_index);
    Style::set_based_on(&derived, Some(&base)).expect("BasedOn");
    add_setter(&derived, PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), text("Derived"));

    Style::apply(&derived, &element).expect("apply");
    assert_eq!(
        element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        text("Derived"),
        "the derived setter overrides the base setter"
    );
    assert_eq!(
        element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)),
        Value::F64(10.0),
        "the base setter still applies"
    );
    assert_eq!(
        element.base_value_source(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        BaseSource::Style
    );
}

#[test]
fn style_change_unapplies_old_and_applies_new() {
    let (element, type_index) = new_fe("StyleSwap");
    let first = Style::create_for_target(type_index);
    add_setter(&first, PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), text("First"));
    add_setter(&first, PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(5.0));
    Style::on_style_property_changed(&element, &Value::Object(first), true);
    assert_eq_tag(&element, "First");

    let second = Style::create_for_target(type_index);
    add_setter(&second, PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), text("Second"));
    Style::on_style_property_changed(&element, &Value::Object(second), true);

    assert_eq_tag(&element, "Second");
    assert_eq!(
        element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)),
        Value::F64(f64::NAN),
        "the old style's setter was unapplied"
    );
    assert_eq!(
        element.base_value_source(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)),
        BaseSource::Default
    );
}

#[test]
fn local_value_wins_over_style_and_read_local_value_unchanged() {
    let (element, type_index) = new_fe("LocalWins");
    element
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), text("Local"))
        .expect("local");
    let style = Style::create_for_target(type_index);
    add_setter(&style, PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), text("Style"));
    Style::apply(&style, &element).expect("apply");

    assert_eq_tag(&element, "Local");
    assert_eq!(
        element.read_local_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        LocalValue::Value(text("Local")),
        "ReadLocalValue is unchanged by the style"
    );
    assert_eq!(
        element.base_value_source(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        BaseSource::Local
    );

    element
        .clear_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG))
        .expect("clear local");
    assert_eq_tag(&element, "Style");
    assert_eq!(
        element.base_value_source(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        BaseSource::Style
    );
}

#[test]
fn style_setter_theme_resource_applies_and_tracks_theme_at_style_source() {
    const LIGHT: Color = Color {
        a: 0xFF,
        r: 0xAD,
        g: 0xD8,
        b: 0xE6,
    };
    const DARK: Color = Color {
        a: 0xFF,
        r: 0x00,
        g: 0x00,
        b: 0x8B,
    };
    let (control, type_index) = new_control("ThemeResourceSetter");
    let dictionary = ResourceDictionary::create();
    let light_dictionary = ResourceDictionary::create();
    let dark_dictionary = ResourceDictionary::create();
    let light_brush = SolidColorBrush::create();
    light_brush
        .set_value(PropertyIndex(uno_meta::tables::PROP_SOLIDCOLORBRUSH_COLOR), color_value(LIGHT))
        .expect("brush color");
    let dark_brush = SolidColorBrush::create();
    dark_brush
        .set_value(PropertyIndex(uno_meta::tables::PROP_SOLIDCOLORBRUSH_COLOR), color_value(DARK))
        .expect("brush color");
    ResourceDictionary::insert(
        &light_dictionary,
        "ThemedBrush".into(),
        Value::Object(light_brush.clone()),
    );
    ResourceDictionary::insert(
        &dark_dictionary,
        "ThemedBrush".into(),
        Value::Object(dark_brush.clone()),
    );
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", light_dictionary).unwrap();
    ResourceDictionary::add_theme_dictionary(&dictionary, "Dark", dark_dictionary).unwrap();
    attach_resources(&control, &dictionary);

    let style = Style::create_for_target(type_index);
    add_setter(
        &style,
        PropertyIndex(PROP_CONTROL_FOREGROUND),
        theme_resource_value("ThemedBrush"),
    );
    Style::apply(&style, &control).expect("apply");

    let foreground = PropertyIndex(PROP_CONTROL_FOREGROUND);
    let current = control.get_value(foreground);
    let Value::Object(brush) = current else {
        panic!("Foreground is a brush object: {current:?}");
    };
    assert!(brush.ptr_eq(&light_brush));
    assert_eq!(control.base_value_source(foreground), BaseSource::Style);

    uno_props::theming::notify_theme_changed(&control, Theme::Dark);
    let Value::Object(brush) = control.get_value(foreground) else {
        panic!("Foreground is a brush object");
    };
    assert!(
        brush.ptr_eq(&dark_brush),
        "the ThemeResource setter re-resolved under the Dark theme at BaseSource::Style"
    );
    assert_eq!(control.base_value_source(foreground), BaseSource::Style);
}

#[test]
fn style_setter_binding_value_is_returned_for_attachment() {
    let (element, type_index) = new_fe("BindingSetter");
    let binding_type = register_type(&unique_name("FakeBinding"), TypeIndex(TYPE_BINDING)).unwrap();
    let binding = DependencyObject::with_type(binding_type, &FRAMEWORK_ELEMENT_VTABLE);
    let style = Style::create_for_target(type_index);
    add_setter(
        &style,
        PropertyIndex(PROP_FRAMEWORKELEMENT_TAG),
        Value::Object(binding.clone()),
    );

    let application = Style::apply(&style, &element).expect("apply");
    assert_eq!(application.bindings.len(), 1);
    assert_eq!(
        application.bindings[0].0,
        PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)
    );
    assert!(application.bindings[0].1.ptr_eq(&binding));
    assert_eq!(
        element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        Value::Null,
        "the binding value is not written directly; the binding expression writes it"
    );
}

#[test]
fn style_setter_template_binding_value_is_deferred_to_templates_plan() {
    let (element, type_index) = new_fe("TemplateBindingSetter");
    let tb_type =
        register_type(&unique_name("FakeTemplateBinding"), TypeIndex(TYPE_TEMPLATEBINDING))
            .unwrap();
    let template_binding = DependencyObject::with_type(tb_type, &FRAMEWORK_ELEMENT_VTABLE);
    let style = Style::create_for_target(type_index);
    add_setter(
        &style,
        PropertyIndex(PROP_FRAMEWORKELEMENT_TAG),
        Value::Object(template_binding),
    );

    let application = Style::apply(&style, &element).expect("apply");
    assert!(application.bindings.is_empty());
    assert_eq!(
        element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        Value::Null,
        "TemplateBinding setters are consumed by plan 04-10's template binding expression"
    );
}

#[test]
fn setter_without_property_is_refused() {
    let (element, type_index) = new_fe("SetterWithoutProperty");
    let style = Style::create_for_target(type_index);
    let setter = Setter::create();
    let setters = Style::setters(&style);
    SetterBaseCollection::add(&setters, &setter).expect("add");
    assert_eq!(
        Style::apply(&style, &element).err(),
        Some(StyleError::SetterWithoutProperty)
    );
}

#[test]
fn explicit_style_replace_keeps_theme_resource_expression_in_sync() {
    // A ThemeResource-valued setter is detached when its style is unapplied, so a later theme
    // flip no longer writes the old style's value.
    let (control, type_index) = new_control("ThemeResourceUnapply");
    let dictionary = ResourceDictionary::create();
    let light = ResourceDictionary::create();
    let dark = ResourceDictionary::create();
    ResourceDictionary::insert(&light, "ThemedColor".into(), color_value(Color::default()));
    ResourceDictionary::insert(
        &dark,
        "ThemedColor".into(),
        color_value(Color {
            a: 0xFF,
            r: 0x01,
            g: 0x02,
            b: 0x03,
        }),
    );
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", light).unwrap();
    ResourceDictionary::add_theme_dictionary(&dictionary, "Dark", dark).unwrap();
    attach_resources(&control, &dictionary);

    let style = Style::create_for_target(type_index);
    add_setter(
        &style,
        PropertyIndex(PROP_FRAMEWORKELEMENT_TAG),
        theme_resource_value("ThemedColor"),
    );
    Style::apply(&style, &control).expect("apply");
    assert!(control.has_expression(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)));

    Style::unapply(&control);
    assert!(!control.has_expression(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)));
    assert_eq!(
        control.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        Value::Null
    );
}
