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
