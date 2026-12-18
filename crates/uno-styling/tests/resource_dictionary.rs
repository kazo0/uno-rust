//! `ResourceDictionary` (RES-01): ported Uno `Given_ResourceDictionary`,
//! `Given_ResourceDictionary_MergeCycle` and `Given_SpecializedResourceDictionary` tests plus
//! the lookup-order tracer. All trees are built from code (D-08, D-12).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/resources/ResourceDictionary.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Resources.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/ResourceDictionary.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionary.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/ResourceDictionaryTests/Given_ResourceDictionary_MergeCycle.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_SpecializedResourceDictionary.cs

use std::cell::Cell;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use uno_base::Strong;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_RESOURCES, PROP_SOLIDCOLORBRUSH_COLOR, TYPE_FRAMEWORKELEMENT};
use uno_props::{ClassVTable, DependencyObject, SolidColorBrush, StructValue, Theme, Value};
use uno_styling::resource_dictionary::{XamlLoadError, install_xaml_loader};
use uno_styling::{
    LazyContext, ResourceDictionary, ResourceDictionaryError, ResourceKey, lookup,
};
use uno_types::{Color, color_from_string};

thread_local! {
    static COUNTER: Cell<u32> = const { Cell::new(0) };
}

static ELEMENT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    ..ClassVTable::EMPTY
};

fn unique_name(prefix: &str) -> String {
    let n = COUNTER.with(|c| {
        let value = c.get();
        c.set(value + 1);
        value
    });
    format!("Uno.Styling.ResourceDictionaryTests.{prefix}.{n}")
}

fn new_type(prefix: &str) -> TypeIndex {
    register_type(&unique_name(prefix), TypeIndex(TYPE_FRAMEWORKELEMENT)).expect("unique type name")
}

fn new_element(prefix: &str) -> Strong<DependencyObject> {
    let type_index = new_type(prefix);
    DependencyObject::with_type(type_index, &ELEMENT_VTABLE)
}

fn attach_resources(element: &Strong<DependencyObject>, dictionary: &Strong<DependencyObject>) {
    element
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES),
            Value::Object(dictionary.clone()),
        )
        .expect("FrameworkElement.Resources accepts a ResourceDictionary");
}

fn brush(name: &str) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    let color = color_from_string(name).expect("known color name");
    brush
        .set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(color)),
        )
        .expect("SolidColorBrush.Color accepts a Color");
    brush
}

fn brush_color(value: &Value) -> Color {
    let Value::Object(object) = value else {
        panic!("expected a brush object value");
    };
    SolidColorBrush::color(object).expect("brush holds a Color")
}

fn text(value: &str) -> Value {
    Value::Str(value.into())
}

fn hash_of<T: Hash>(value: &T) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

// --- Task 1 tracer -------------------------------------------------------

#[test]
fn tracer_lookup_order_parent_chain_and_merged() {
    let parent = new_element("Parent");
    let child = new_element("Child");

    let parent_dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(&parent_dictionary, "Shared".into(), text("parent"));
    ResourceDictionary::insert(&parent_dictionary, "Shadowed".into(), text("parent"));
    attach_resources(&parent, &parent_dictionary);

    let child_dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(&child_dictionary, "Shadowed".into(), text("child"));
    ResourceDictionary::insert(&child_dictionary, "Own".into(), text("child"));
    attach_resources(&child, &child_dictionary);

    child.set_parent(Some(&parent));

    // The element's own dictionary wins over its parent's.
    assert_eq!(lookup(&child, &"Own".into(), Theme::Light, false), Some(text("child")));
    assert_eq!(
        lookup(&child, &"Shadowed".into(), Theme::Light, false),
        Some(text("child"))
    );
    // A key absent from the child resolves from the parent chain.
    assert_eq!(
        lookup(&child, &"Shared".into(), Theme::Light, false),
        Some(text("parent"))
    );
    assert_eq!(lookup(&child, &"Missing".into(), Theme::Light, false), None);

    // Merged dictionaries resolve keys of the parent dictionary; last merged wins.
    let first = ResourceDictionary::create();
    ResourceDictionary::insert(&first, "Merged".into(), text("first"));
    ResourceDictionary::insert(&first, "Duplicate".into(), text("first"));
    let second = ResourceDictionary::create();
    ResourceDictionary::insert(&second, "Merged".into(), text("second"));
    ResourceDictionary::insert(&second, "Duplicate".into(), text("second"));
    let merged_parent = new_element("MergedParent");
    let merged_dictionary = ResourceDictionary::create();
    ResourceDictionary::merge(&merged_dictionary, &first).unwrap();
    ResourceDictionary::merge(&merged_dictionary, &second).unwrap();
    attach_resources(&merged_parent, &merged_dictionary);

    assert_eq!(
        lookup(&merged_parent, &"Merged".into(), Theme::Light, false),
        Some(text("second"))
    );
    assert_eq!(
        lookup(&merged_parent, &"Duplicate".into(), Theme::Light, false),
        Some(text("second")),
        "merged dictionaries are searched last-merged-first"
    );
}

// --- Given_ResourceDictionary_MergeCycle --------------------------------

#[test]
fn when_dictionary_merged_into_itself_then_throws() {
    let dictionary = ResourceDictionary::create();

    assert_eq!(
        ResourceDictionary::merge(&dictionary, &dictionary),
        Err(ResourceDictionaryError::MergeCycle)
    );
    assert_eq!(ResourceDictionary::merged_count(&dictionary), 0);
}

#[test]
fn when_dictionaries_merged_into_each_other_then_throws() {
    let a = ResourceDictionary::create();
    let b = ResourceDictionary::create();
    ResourceDictionary::merge(&a, &b).unwrap();

    assert_eq!(
        ResourceDictionary::merge(&b, &a),
        Err(ResourceDictionaryError::MergeCycle)
    );
    assert_eq!(ResourceDictionary::merged_count(&b), 0);
}

#[test]
fn when_ancestor_merged_into_descendant_then_throws() {
    let a = ResourceDictionary::create();
    let b = ResourceDictionary::create();
    let c = ResourceDictionary::create();
    ResourceDictionary::merge(&a, &b).unwrap();
    ResourceDictionary::merge(&b, &c).unwrap();

    assert_eq!(
        ResourceDictionary::merge(&c, &a),
        Err(ResourceDictionaryError::MergeCycle)
    );
    assert_eq!(ResourceDictionary::merged_count(&c), 0);
}

#[test]
fn when_dictionary_replaced_by_itself_then_throws() {
    let a = ResourceDictionary::create();
    let b = ResourceDictionary::create();
    ResourceDictionary::merge(&a, &b).unwrap();

    assert_eq!(
        ResourceDictionary::replace_merged(&a, 0, &a),
        Err(ResourceDictionaryError::MergeCycle)
    );
    let kept = ResourceDictionary::merged_at(&a, 0).expect("replacement was rejected");
    assert!(kept.ptr_eq(&b));
}

#[test]
fn when_same_dictionary_merged_into_two_parents_then_allowed() {
    // Uno itself shares merged dictionaries between parents (ResourceDictionary.Source copies
    // them).
    let shared = ResourceDictionary::create();
    let first = ResourceDictionary::create();
    let second = ResourceDictionary::create();

    ResourceDictionary::merge(&first, &shared).unwrap();
    ResourceDictionary::merge(&second, &shared).unwrap();

    let merged = ResourceDictionary::merged_at(&second, 0).expect("second has the shared dictionary");
    assert!(merged.ptr_eq(&shared));
}

// --- Given_ResourceDictionary --------------------------------------------

#[test]
fn when_simple_add_and_retrieve() {
    let dictionary = ResourceDictionary::create();
    let dark_olive_green = brush("DarkOliveGreen");
    ResourceDictionary::insert(&dictionary, "Grin".into(), Value::Object(dark_olive_green));

    let retrieved = ResourceDictionary::lookup(&dictionary, &"Grin".into(), Theme::Light, false)
        .expect("Grin is present");

    assert!(ResourceDictionary::contains_key(&dictionary, &"Grin".into(), Theme::Light, false));
    assert_eq!(brush_color(&retrieved), color_from_string("DarkOliveGreen").unwrap());
}

#[test]
fn when_simple_add_and_retrieve_type_key() {
    let dictionary = ResourceDictionary::create();
    let key_type = new_type("Given_ResourceDictionary");

    ResourceDictionary::insert(
        &dictionary,
        ResourceKey::type_key(key_type),
        text("When_Simple_Add_And_Retrieve_Type_Key"),
    );

    assert!(ResourceDictionary::contains_key(
        &dictionary,
        &ResourceKey::type_key(key_type),
        Theme::Light,
        false
    ));
    let type_name = uno_meta::metadata_api::type_info(key_type)
        .map(|info| info.name().to_string())
        .unwrap_or_default();
    assert!(!ResourceDictionary::contains_key(
        &dictionary,
        &ResourceKey::string(&type_name),
        Theme::Light,
        false
    ));

    let retrieved =
        ResourceDictionary::lookup(&dictionary, &ResourceKey::type_key(key_type), Theme::Light, false)
            .expect("type key present");
    assert_eq!(retrieved, text("When_Simple_Add_And_Retrieve_Type_Key"));
}

#[test]
fn when_key_not_present() {
    let dictionary = ResourceDictionary::create();
    assert_eq_none(ResourceDictionary::lookup(
        &dictionary,
        &"Nope".into(),
        Theme::Light,
        false,
    ));
}

fn assert_eq_none(value: Option<Value>) {
    assert!(value.is_none());
}

#[test]
fn when_merged() {
    let inner = ResourceDictionary::create();
    ResourceDictionary::insert(&inner, "Grin".into(), Value::Object(brush("DarkOliveGreen")));

    let dictionary = ResourceDictionary::create();
    ResourceDictionary::merge(&dictionary, &inner).unwrap();

    assert!(ResourceDictionary::contains_key(&dictionary, &"Grin".into(), Theme::Light, false));
    let retrieved = ResourceDictionary::lookup(&dictionary, &"Grin".into(), Theme::Light, false)
        .expect("Grin comes from the merged dictionary");
    assert_eq!(brush_color(&retrieved), color_from_string("DarkOliveGreen").unwrap());
}

#[test]
fn when_deep_merged() {
    let rd1 = ResourceDictionary::create();
    ResourceDictionary::insert(&rd1, "Grin".into(), Value::Object(brush("DarkOliveGreen")));
    let rd2 = ResourceDictionary::create();
    ResourceDictionary::merge(&rd2, &rd1).unwrap();
    let rd3 = ResourceDictionary::create();
    ResourceDictionary::merge(&rd3, &rd2).unwrap();
    let dictionary = ResourceDictionary::create();
    ResourceDictionary::merge(&dictionary, &rd3).unwrap();

    assert!(ResourceDictionary::contains_key(&dictionary, &"Grin".into(), Theme::Light, false));
    assert!(!ResourceDictionary::contains_key(&dictionary, &"Blu".into(), Theme::Light, false));
    let retrieved = ResourceDictionary::lookup(&dictionary, &"Grin".into(), Theme::Light, false)
        .expect("deep merged key present");
    assert_eq!(brush_color(&retrieved), color_from_string("DarkOliveGreen").unwrap());
}

#[test]
fn when_duplicates_merged() {
    let rd1 = ResourceDictionary::create();
    ResourceDictionary::insert(&rd1, "Grin".into(), Value::Object(brush("DarkOliveGreen")));
    let rd2 = ResourceDictionary::create();
    ResourceDictionary::insert(&rd2, "Grin".into(), Value::Object(brush("ForestGreen")));

    let dictionary = ResourceDictionary::create();
    ResourceDictionary::merge(&dictionary, &rd1).unwrap();
    ResourceDictionary::merge(&dictionary, &rd2).unwrap();

    let retrieved = ResourceDictionary::lookup(&dictionary, &"Grin".into(), Theme::Light, false)
        .expect("duplicate key present");
    assert_eq!(brush_color(&retrieved), color_from_string("ForestGreen").unwrap());
}

// --- Given_SpecializedResourceDictionary ---------------------------------

#[test]
fn when_resource_key_hash_code_equal() {
    let key1 = ResourceKey::string("StringKey");
    let key2 = ResourceKey::string("StringKey");
    let type1 = new_type("HashEqual");
    let type2 = type1;

    assert_eq!(hash_of(&key1), hash_of(&key2));
    assert_eq!(hash_of(&ResourceKey::type_key(type1)), hash_of(&ResourceKey::type_key(type2)));
}

#[test]
fn when_resource_key_hash_code_not_equal() {
    let key1 = ResourceKey::string("StringKey");
    let key2 = ResourceKey::string("ByteKey");
    let type1 = new_type("HashNotEqualA");
    let type2 = new_type("HashNotEqualB");

    assert_ne!(hash_of(&key1), hash_of(&key2));
    assert_ne!(hash_of(&ResourceKey::type_key(type1)), hash_of(&ResourceKey::type_key(type2)));
}

// --- lazy entries --------------------------------------------------------

thread_local! {
    static SHARED_BUILDS: Cell<u32> = const { Cell::new(0) };
}

fn shared_brush(_context: &LazyContext) -> Value {
    SHARED_BUILDS.with(|count| count.set(count.get() + 1));
    Value::Object(brush("Red"))
}

#[test]
fn when_lazy() {
    SHARED_BUILDS.with(|count| count.set(0));
    let dictionary = ResourceDictionary::create();
    // A miss before the entry exists must not cache "not found" against the later insert.
    assert!(ResourceDictionary::lookup(&dictionary, &"TestKey".into(), Theme::Light, false).is_none());

    ResourceDictionary::insert_lazy(&dictionary, "TestKey".into(), shared_brush);

    let first = ResourceDictionary::lookup(&dictionary, &"TestKey".into(), Theme::Light, false)
        .expect("lazy entry materializes");
    assert_eq!(brush_color(&first), color_from_string("Red").unwrap());
    assert_eq!(SHARED_BUILDS.with(Cell::get), 1);
}

// --- ThemeDictionaries (Task 2) ------------------------------------------

fn theme_dictionary_with(key: &str, value: Value) -> Strong<DependencyObject> {
    let dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(&dictionary, key.into(), value);
    dictionary
}

#[test]
fn when_has_themes() {
    let dictionary = ResourceDictionary::create();
    let default_dictionary =
        theme_dictionary_with("Blu", Value::Object(brush("DodgerBlue")));
    ResourceDictionary::add_theme_dictionary(&dictionary, "Default", default_dictionary).unwrap();

    let explicit = ResourceDictionary::theme_dictionary(&dictionary, "Default")
        .and_then(|theme| ResourceDictionary::lookup(&theme, &"Blu".into(), Theme::Light, false))
        .expect("theme dictionary holds Blu");
    assert_eq!(brush_color(&explicit), color_from_string("DodgerBlue").unwrap());

    let retrieved = ResourceDictionary::lookup(&dictionary, &"Blu".into(), Theme::Light, false)
        .expect("theme dictionary resolves Blu");
    assert_eq!(brush_color(&retrieved), color_from_string("DodgerBlue").unwrap());
    assert!(ResourceDictionary::contains_key(&dictionary, &"Blu".into(), Theme::Light, false));
}

#[test]
fn when_has_themes_and_direct() {
    let dictionary = ResourceDictionary::create();
    let default_dictionary =
        theme_dictionary_with("Blu", Value::Object(brush("DodgerBlue")));
    ResourceDictionary::add_theme_dictionary(&dictionary, "Default", default_dictionary).unwrap();
    ResourceDictionary::insert(&dictionary, "Blu".into(), Value::Object(brush("CornflowerBlue")));

    let explicit = ResourceDictionary::theme_dictionary(&dictionary, "Default")
        .and_then(|theme| ResourceDictionary::lookup(&theme, &"Blu".into(), Theme::Light, false))
        .expect("theme dictionary still holds DodgerBlue");
    assert_eq!(brush_color(&explicit), color_from_string("DodgerBlue").unwrap());

    let retrieved = ResourceDictionary::lookup(&dictionary, &"Blu".into(), Theme::Light, false)
        .expect("plain entry wins over the theme dictionary");
    assert_eq!(brush_color(&retrieved), color_from_string("CornflowerBlue").unwrap());
}

#[test]
fn when_has_themes_and_inherited_direct() {
    let dictionary = ResourceDictionary::create();
    let default_dictionary =
        theme_dictionary_with("Blu", Value::Object(brush("DodgerBlue")));
    ResourceDictionary::add_theme_dictionary(&dictionary, "Default", default_dictionary).unwrap();

    let direct = ResourceDictionary::create();
    ResourceDictionary::insert(&direct, "Blu".into(), Value::Object(brush("CornflowerBlue")));
    ResourceDictionary::merge(&dictionary, &direct).unwrap();

    let explicit = ResourceDictionary::theme_dictionary(&dictionary, "Default")
        .and_then(|theme| ResourceDictionary::lookup(&theme, &"Blu".into(), Theme::Light, false))
        .expect("theme dictionary still holds DodgerBlue");
    assert_eq!(brush_color(&explicit), color_from_string("DodgerBlue").unwrap());

    let retrieved = ResourceDictionary::lookup(&dictionary, &"Blu".into(), Theme::Light, false)
        .expect("merged entry wins over the owning dictionary's theme dictionary");
    assert_eq!(brush_color(&retrieved), color_from_string("CornflowerBlue").unwrap());
}

#[test]
fn when_has_inherited_themes() {
    let dictionary = ResourceDictionary::create();
    let themed = ResourceDictionary::create();
    let default_dictionary =
        theme_dictionary_with("Blu", Value::Object(brush("DodgerBlue")));
    ResourceDictionary::add_theme_dictionary(&themed, "Default", default_dictionary).unwrap();
    ResourceDictionary::merge(&dictionary, &themed).unwrap();

    let retrieved = ResourceDictionary::lookup(&dictionary, &"Blu".into(), Theme::Light, false)
        .expect("merged dictionary's theme dictionary resolves Blu");
    assert_eq_brush(&retrieved, "DodgerBlue");
    assert!(ResourceDictionary::contains_key(&dictionary, &"Blu".into(), Theme::Light, false));
}

fn assert_eq_brush(value: &Value, name: &str) {
    assert_eq!(brush_color(value), color_from_string(name).unwrap());
}

#[test]
fn when_has_multiple_themes() {
    let dictionary = ResourceDictionary::create();
    let light = theme_dictionary_with("Blu", Value::Object(brush("LightBlue")));
    let dark = theme_dictionary_with("Blu", Value::Object(brush("DarkBlue")));
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", light).unwrap();
    ResourceDictionary::add_theme_dictionary(&dictionary, "Dark", dark).unwrap();

    assert!(ResourceDictionary::contains_key(&dictionary, &"Blu".into(), Theme::Light, false));
    let light_value = ResourceDictionary::lookup(&dictionary, &"Blu".into(), Theme::Light, false)
        .expect("Light theme resolves");
    assert_eq_brush(&light_value, "LightBlue");
    let dark_value = ResourceDictionary::lookup(&dictionary, &"Blu".into(), Theme::Dark, false)
        .expect("Dark theme resolves");
    assert_eq_brush(&dark_value, "DarkBlue");
}

#[test]
fn when_has_inactive_theme() {
    let dictionary = ResourceDictionary::create();
    let dark = theme_dictionary_with("Blu", Value::Object(brush("DarkBlue")));
    ResourceDictionary::add_theme_dictionary(&dictionary, "Dark", dark).unwrap();

    assert!(!ResourceDictionary::contains_key(&dictionary, &"Blu".into(), Theme::Light, false));
}

#[test]
fn when_has_default_and_light() {
    let dictionary = ResourceDictionary::create();
    let default_dictionary =
        theme_dictionary_with("Blu", Value::Object(brush("Aqua")));
    let light = ResourceDictionary::create();
    ResourceDictionary::add_theme_dictionary(&dictionary, "Default", default_dictionary).unwrap();
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", light).unwrap();

    // The Light entry exists, so it is the active theme dictionary; the Default entry is not
    // consulted even though the Light dictionary is empty.
    assert!(!ResourceDictionary::contains_key(&dictionary, &"Blu".into(), Theme::Light, false));

    let inner = ResourceDictionary::create();
    let light_inner = theme_dictionary_with("Blu", Value::Object(brush("DarkSlateBlue")));
    ResourceDictionary::add_theme_dictionary(&inner, "Light", light_inner).unwrap();
    ResourceDictionary::merge(&dictionary, &inner).unwrap();

    assert!(ResourceDictionary::contains_key(&dictionary, &"Blu".into(), Theme::Light, false));
    let retrieved = ResourceDictionary::lookup(&dictionary, &"Blu".into(), Theme::Light, false)
        .expect("merged inner Light theme dictionary resolves Blu");
    assert_eq_brush(&retrieved, "DarkSlateBlue");
}

#[test]
fn when_custom_theme_name_is_ditched() {
    // A non-Light/Dark custom name does not select a ThemeDictionaries entry (D-02: the
    // custom-theme axis is ditched); the active theme stays the standard Light/Dark.
    let dictionary = ResourceDictionary::create();
    let pink = theme_dictionary_with("Color1", Value::Object(brush("HotPink")));
    ResourceDictionary::add_theme_dictionary(&dictionary, "Pink", pink).unwrap();

    assert!(!ResourceDictionary::contains_key(&dictionary, &"Color1".into(), Theme::Light, false));
}

#[test]
fn when_theme_dictionary_is_cached_then_add_and_clear_theme() {
    let dictionary = ResourceDictionary::create();
    assert!(ResourceDictionary::lookup(&dictionary, &"TestKey".into(), Theme::Light, false).is_none());

    let light = ResourceDictionary::create();
    ResourceDictionary::insert(&light, "TestKey".into(), text("TestValue"));
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", light).unwrap();

    assert_eq!(
        ResourceDictionary::lookup(&dictionary, &"TestKey".into(), Theme::Light, false),
        Some(text("TestValue"))
    );

    ResourceDictionary::clear_theme_dictionaries(&dictionary);
    assert!(!ResourceDictionary::contains_key(&dictionary, &"TestKey".into(), Theme::Light, false));
}

#[test]
fn when_theme_dictionary_is_cached_then_add_and_remove_theme() {
    let dictionary = ResourceDictionary::create();
    assert!(ResourceDictionary::lookup(&dictionary, &"TestKey".into(), Theme::Light, false).is_none());

    let light = ResourceDictionary::create();
    ResourceDictionary::insert(&light, "TestKey".into(), text("TestValue"));
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", light).unwrap();

    assert_eq!(
        ResourceDictionary::lookup(&dictionary, &"TestKey".into(), Theme::Light, false),
        Some(text("TestValue"))
    );

    assert!(ResourceDictionary::remove_theme_dictionary(&dictionary, "Light"));
    assert!(!ResourceDictionary::contains_key(&dictionary, &"TestKey".into(), Theme::Light, false));
}

#[test]
fn when_default_theme_dictionary_is_cached() {
    let default_dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(
        &default_dictionary,
        "TestKey".into(),
        text("TestValueFromDefaultDictionary"),
    );

    let dictionary = ResourceDictionary::create();
    ResourceDictionary::add_theme_dictionary(&dictionary, "Default", default_dictionary).unwrap();
    assert_eq!(
        ResourceDictionary::lookup(&dictionary, &"TestKey".into(), Theme::Light, false),
        Some(text("TestValueFromDefaultDictionary"))
    );

    let light_dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(
        &light_dictionary,
        "TestKey".into(),
        text("TestValueFromLightDictionary"),
    );
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", light_dictionary).unwrap();
    assert_eq!(
        ResourceDictionary::lookup(&dictionary, &"TestKey".into(), Theme::Light, false),
        Some(text("TestValueFromLightDictionary"))
    );
}

#[test]
fn when_default_theme_dictionary_should_be_used_after_removing_active_theme() {
    let light_dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(
        &light_dictionary,
        "TestKey".into(),
        text("TestValueFromLightDictionary"),
    );
    let dictionary = ResourceDictionary::create();
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", light_dictionary).unwrap();
    assert_eq!(
        ResourceDictionary::lookup(&dictionary, &"TestKey".into(), Theme::Light, false),
        Some(text("TestValueFromLightDictionary"))
    );

    let default_dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(
        &default_dictionary,
        "TestKey".into(),
        text("TestValueFromDefaultDictionary"),
    );
    ResourceDictionary::add_theme_dictionary(&dictionary, "Default", default_dictionary).unwrap();
    ResourceDictionary::remove_theme_dictionary(&dictionary, "Light");
    assert_eq!(
        ResourceDictionary::lookup(&dictionary, &"TestKey".into(), Theme::Light, false),
        Some(text("TestValueFromDefaultDictionary"))
    );

    ResourceDictionary::remove_theme_dictionary(&dictionary, "Default");
    assert!(!ResourceDictionary::contains_key(&dictionary, &"TestKey".into(), Theme::Light, false));
}

#[test]
fn high_contrast_selects_high_contrast_theme_dictionary() {
    let dictionary = ResourceDictionary::create();
    for (key, value) in [
        ("Default", "Gray"),
        ("Light", "LightBlue"),
        ("Dark", "DarkBlue"),
        ("HighContrast", "Red"),
    ] {
        let theme = theme_dictionary_with("Blu", Value::Object(brush(value)));
        ResourceDictionary::add_theme_dictionary(&dictionary, key, theme).unwrap();
    }

    let high_contrast = ResourceDictionary::lookup(&dictionary, &"Blu".into(), Theme::Light, true)
        .expect("high contrast selects the HighContrast entry");
    assert_eq_brush(&high_contrast, "Red");
    let high_contrast_dark = ResourceDictionary::lookup(&dictionary, &"Blu".into(), Theme::Dark, true)
        .expect("high contrast wins over Dark");
    assert_eq_brush(&high_contrast_dark, "Red");

    let light = ResourceDictionary::lookup(&dictionary, &"Blu".into(), Theme::Light, false)
        .expect("Light theme selects the Light entry");
    assert_eq_brush(&light, "LightBlue");
    let dark = ResourceDictionary::lookup(&dictionary, &"Blu".into(), Theme::Dark, false)
        .expect("Dark theme selects the Dark entry");
    assert_eq_brush(&dark, "DarkBlue");

    // Without a HighContrast entry the high-contrast lookup falls back to the theme entry.
    let without_high_contrast = ResourceDictionary::create();
    let light_only = theme_dictionary_with("Blu", Value::Object(brush("LightBlue")));
    ResourceDictionary::add_theme_dictionary(&without_high_contrast, "Light", light_only).unwrap();
    let fallback = ResourceDictionary::lookup(
        &without_high_contrast,
        &"Blu".into(),
        Theme::Light,
        true,
    )
    .expect("falls back to Light when HighContrast is absent");
    assert_eq_brush(&fallback, "LightBlue");
}

#[test]
fn theme_dictionary_miss_falls_back_to_default_then_plain_entries() {
    let dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(&dictionary, "Plain".into(), text("plain"));
    let default_dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(&default_dictionary, "Blu".into(), text("default"));
    ResourceDictionary::add_theme_dictionary(&dictionary, "Default", default_dictionary).unwrap();

    // No Light/Dark entry: the Default theme dictionary answers.
    assert_eq!(
        ResourceDictionary::lookup(&dictionary, &"Blu".into(), Theme::Light, false),
        Some(text("default"))
    );
    // A plain entry resolves even when the key is absent from the theme dictionary.
    assert_eq!(
        ResourceDictionary::lookup(&dictionary, &"Plain".into(), Theme::Light, false),
        Some(text("plain"))
    );
}

// --- x:Shared and laziness ------------------------------------------------

thread_local! {
    static NOT_SHARED_BUILDS: Cell<u32> = const { Cell::new(0) };
    static UNLOOKED_BUILDS: Cell<u32> = const { Cell::new(0) };
}

fn not_shared_brush(_context: &LazyContext) -> Value {
    NOT_SHARED_BUILDS.with(|count| count.set(count.get() + 1));
    Value::Object(brush("Red"))
}

fn unlooked_brush(_context: &LazyContext) -> Value {
    UNLOOKED_BUILDS.with(|count| count.set(count.get() + 1));
    Value::Object(brush("Blue"))
}

#[test]
fn shared_lazy_entry_runs_once_and_returns_same_object() {
    SHARED_BUILDS.with(|count| count.set(0));
    let dictionary = ResourceDictionary::create();
    ResourceDictionary::insert_lazy(&dictionary, "Shared".into(), shared_brush);

    let first = ResourceDictionary::lookup(&dictionary, &"Shared".into(), Theme::Light, false)
        .expect("shared lazy entry");
    let second = ResourceDictionary::lookup(&dictionary, &"Shared".into(), Theme::Light, false)
        .expect("shared lazy entry cached");
    let (Value::Object(first_object), Value::Object(second_object)) = (first, second) else {
        panic!("expected object values");
    };
    assert!(first_object.ptr_eq(&second_object), "default x:Shared shares one value");
    assert_eq!(SHARED_BUILDS.with(Cell::get), 1, "factory runs at most once");
}

#[test]
fn not_shared_lazy_entry_returns_distinct_values() {
    NOT_SHARED_BUILDS.with(|count| count.set(0));
    let dictionary = ResourceDictionary::create();
    ResourceDictionary::insert_not_shared(&dictionary, "Fresh".into(), not_shared_brush);

    let first = ResourceDictionary::lookup(&dictionary, &"Fresh".into(), Theme::Light, false)
        .expect("not-shared lazy entry");
    let second = ResourceDictionary::lookup(&dictionary, &"Fresh".into(), Theme::Light, false)
        .expect("not-shared lazy entry again");
    let (Value::Object(first_object), Value::Object(second_object)) = (first, second) else {
        panic!("expected object values");
    };
    assert!(!first_object.ptr_eq(&second_object), "x:Shared=false builds a fresh value");
    assert_eq!(NOT_SHARED_BUILDS.with(Cell::get), 2, "factory runs once per lookup");
}

#[test]
fn lazy_factory_not_run_for_unlooked_key() {
    SHARED_BUILDS.with(|count| count.set(0));
    UNLOOKED_BUILDS.with(|count| count.set(0));
    let dictionary = ResourceDictionary::create();
    ResourceDictionary::insert_lazy(&dictionary, "Looked".into(), shared_brush);
    ResourceDictionary::insert_lazy(&dictionary, "Unlooked".into(), unlooked_brush);

    let value = ResourceDictionary::lookup(&dictionary, &"Looked".into(), Theme::Light, false)
        .expect("looked-up lazy entry materializes");
    assert_eq_brush(&value, "Red");
    assert_eq!(SHARED_BUILDS.with(Cell::get), 1);
    assert_eq!(UNLOOKED_BUILDS.with(Cell::get), 0, "unlooked lazy entry never materializes");
}

// --- Source (loaded through the XAML loader seam) --------------------------

/// A code-built stand-in for `uno-xaml`'s loader: `ms-appx:///Themes/Generic.xaml` holds one
/// `Loaded` brush entry, written into the dictionary that declares the `Source`.
fn test_xaml_loader(
    uri: &str,
    into: Option<&Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, XamlLoadError> {
    if uri != "ms-appx:///Themes/Generic.xaml" {
        return Err(XamlLoadError {
            file: uri.to_owned(),
            line: 1,
            column: 1,
            message: "not in the test package".to_owned(),
        });
    }
    let dictionary = into.cloned().unwrap_or_else(ResourceDictionary::create);
    ResourceDictionary::insert(&dictionary, "Loaded".into(), Value::Object(brush("Red")));
    Ok(dictionary)
}

#[test]
fn source_ms_appx_uri_is_validated_and_loads_through_the_xaml_loader() {
    let dictionary = ResourceDictionary::create();
    assert!(matches!(
        ResourceDictionary::load_source(&dictionary),
        Err(ResourceDictionaryError::InvalidSource(_))
    ), "an unset Source is invalid");

    let parsed = ResourceDictionary::set_source(&dictionary, "ms-appx:///Themes/Generic.xaml")
        .expect("ms-appx:/// URI is valid");
    assert_eq!(parsed.scheme(), "ms-appx");
    assert_eq!(parsed.path(), "/Themes/Generic.xaml");
    let stored = ResourceDictionary::source(&dictionary).expect("Source stored");
    assert_eq!(stored.path(), "/Themes/Generic.xaml");

    assert!(matches!(
        ResourceDictionary::load_source(&dictionary),
        Err(ResourceDictionaryError::InvalidSource(_))
    ), "no XAML loader installed yet");
    install_xaml_loader(test_xaml_loader);
    let loaded = ResourceDictionary::load_source(&dictionary).expect("Source loads");
    assert!(matches!(&loaded, Value::Object(object) if object.ptr_eq(&dictionary)));
    let value = ResourceDictionary::lookup(&dictionary, &"Loaded".into(), Theme::Light, false)
        .expect("the loaded entry is in the dictionary");
    assert_eq_brush(&value, "Red");

    let other = ResourceDictionary::create();
    ResourceDictionary::set_source(&other, "ms-appx:///Themes/Missing.xaml").expect("valid URI");
    assert!(matches!(
        ResourceDictionary::load_source(&other),
        Err(ResourceDictionaryError::InvalidSource(message)) if message.contains("Missing.xaml")
    ));

    assert!(matches!(
        ResourceDictionary::set_source(&dictionary, "http://example.com/Themes.xaml"),
        Err(ResourceDictionaryError::InvalidSource(_))
    ));
    assert!(matches!(
        ResourceDictionary::set_source(&dictionary, "ms-appx://host/Themes.xaml"),
        Err(ResourceDictionaryError::InvalidSource(_))
    ));
    assert!(matches!(
        ResourceDictionary::set_source(&dictionary, "not a uri"),
        Err(ResourceDictionaryError::InvalidSource(_))
    ));
}
