//! Resource resolution across the parent chain, template definition scopes and the implicit
//! type-keyed walk (RES-01). All trees are built from code (D-08, D-12).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/resources/ResourceResolver.cpp
//!   winui@14364e6c src/dxaml/xcp/components/resources/ScopedResources.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/ResourceDictionary.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionarySourceLocation.cs

use std::cell::Cell;

use uno_base::Strong;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_RESOURCES, TYPE_CONTROL, TYPE_FRAMEWORKELEMENT,
};
use uno_props::namescope::TemplateNamescope;
use uno_props::{ClassVTable, DependencyObject, Theme, Value};
use uno_styling::{
    ResourceDictionary, ResourceKey, ResourceScope, application_resources, find_by_type, lookup,
    lookup_with_scope,
};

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
    format!("Uno.Styling.ResourceResolverTests.{prefix}.{n}")
}

fn new_framework_element(prefix: &str) -> Strong<DependencyObject> {
    let type_index = register_type(&unique_name(prefix), TypeIndex(TYPE_FRAMEWORKELEMENT))
        .expect("unique type name");
    DependencyObject::with_type(type_index, &FRAMEWORK_ELEMENT_VTABLE)
}

fn new_control(prefix: &str) -> Strong<DependencyObject> {
    let type_index =
        register_type(&unique_name(prefix), TypeIndex(TYPE_CONTROL)).expect("unique type name");
    DependencyObject::with_type(type_index, &CONTROL_VTABLE)
}

fn attach_resources(element: &Strong<DependencyObject>, dictionary: &Strong<DependencyObject>) {
    element
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES),
            Value::Object(dictionary.clone()),
        )
        .expect("FrameworkElement.Resources accepts a ResourceDictionary");
}

fn text(value: &str) -> Value {
    Value::Str(value.into())
}

// --- definition scope ----------------------------------------------------

#[test]
fn definition_scope_resolves_template_member_and_not_unrelated_element() {
    // The template is defined on a page whose resources hold the key.
    let page = new_framework_element("Page");
    let page_dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(&page_dictionary, "TemplateBrush".into(), text("from-definition"));
    attach_resources(&page, &page_dictionary);
    let scope = ResourceScope::capture(&page);
    assert!(!scope.is_empty());

    // The template is instantiated on an owner that has no such resource.
    let owner = new_control("Owner");
    let template_scope = TemplateNamescope::new(&owner);
    let part = new_framework_element("Part");
    template_scope.register_name("PART_Root", &part).unwrap();
    part.set_parent(Some(&owner));

    // The captured definition scope resolves for the template member ...
    assert_eq!(
        lookup_with_scope(&part, Some(&scope), &"TemplateBrush".into(), Theme::Light, false),
        Some(text("from-definition"))
    );
    // ... but the plain tree walk does not see it.
    assert_eq!(lookup(&part, &"TemplateBrush".into(), Theme::Light, false), None);
    // An unrelated element cannot resolve the key either.
    let unrelated = new_framework_element("Unrelated");
    assert_eq!(lookup(&unrelated, &"TemplateBrush".into(), Theme::Light, false), None);
}

#[test]
fn lookup_with_scope_prefers_element_dictionary_over_scope() {
    let page = new_framework_element("DefiningPage");
    let page_dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(&page_dictionary, "Key".into(), text("scope"));
    attach_resources(&page, &page_dictionary);
    let scope = ResourceScope::capture(&page);

    let owner = new_control("Owner");
    let template_scope = TemplateNamescope::new(&owner);
    let part = new_framework_element("Part");
    template_scope.register_name("PART", &part).unwrap();
    part.set_parent(Some(&owner));
    let part_dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(&part_dictionary, "Key".into(), text("element"));
    attach_resources(&part, &part_dictionary);

    assert_eq!(
        lookup_with_scope(&part, Some(&scope), &"Key".into(), Theme::Light, false),
        Some(text("element")),
        "the element's own dictionary is searched before the captured definition scope"
    );
}

// --- implicit type-keyed walk --------------------------------------------

#[test]
fn type_key_resolves_from_parent_dictionary() {
    let parent = new_framework_element("Parent");
    let child = new_framework_element("Child");
    child.set_parent(Some(&parent));

    let style_type = register_type(
        &unique_name("ImplicitStyleType"),
        TypeIndex(TYPE_FRAMEWORKELEMENT),
    )
    .expect("unique type name");
    let parent_dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(
        &parent_dictionary,
        ResourceKey::type_key(style_type),
        text("parent-implicit"),
    );
    attach_resources(&parent, &parent_dictionary);

    assert_eq!(
        find_by_type(&child, style_type, Theme::Light, false),
        Some(text("parent-implicit"))
    );

    // The element's own dictionary wins over the parent's.
    let child_dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(
        &child_dictionary,
        ResourceKey::type_key(style_type),
        text("child-implicit"),
    );
    attach_resources(&child, &child_dictionary);
    assert_eq!(
        find_by_type(&child, style_type, Theme::Light, false),
        Some(text("child-implicit"))
    );

    // A string key with the type's name does not match the type key.
    let unrelated_type = register_type(
        &unique_name("OtherStyleType"),
        TypeIndex(TYPE_FRAMEWORKELEMENT),
    )
    .expect("unique type name");
    assert_eq!(find_by_type(&child, unrelated_type, Theme::Light, false), None);
}

#[test]
fn type_key_walk_stops_at_template_root_for_non_control_part() {
    let style_type = register_type(
        &unique_name("TemplateStyleType"),
        TypeIndex(TYPE_FRAMEWORKELEMENT),
    )
    .expect("unique type name");

    // The templated parent holds an implicit style for the type.
    let owner = new_control("Owner");
    let owner_dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(
        &owner_dictionary,
        ResourceKey::type_key(style_type),
        text("from-templated-parent"),
    );
    attach_resources(&owner, &owner_dictionary);

    // The template root is parented to the templated parent; the part is parented to the root.
    let root = new_framework_element("TemplateRoot");
    root.set_parent(Some(&owner));
    let part = new_framework_element("NonControlPart");
    part.set_parent(Some(&root));
    let template_scope = TemplateNamescope::new(&owner);
    template_scope.register_name("PART_Root", &root).unwrap();
    template_scope.register_name("PART_NonControl", &part).unwrap();

    assert_eq!(
        find_by_type(&part, style_type, Theme::Light, false),
        None,
        "a non-Control template part does not look the implicit style up on the templated parent"
    );

    // The template root itself (not a Control) also stops before the templated parent.
    assert_eq!(find_by_type(&root, style_type, Theme::Light, false), None);
}

#[test]
fn control_part_type_key_walk_reaches_templated_parent() {
    let style_type = register_type(
        &unique_name("ControlTemplateStyleType"),
        TypeIndex(TYPE_CONTROL),
    )
    .expect("unique type name");

    let owner = new_control("Owner");
    let owner_dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(
        &owner_dictionary,
        ResourceKey::type_key(style_type),
        text("from-templated-parent"),
    );
    attach_resources(&owner, &owner_dictionary);

    let root = new_framework_element("TemplateRoot");
    root.set_parent(Some(&owner));
    let control_part = new_control("ControlPart");
    control_part.set_parent(Some(&root));
    let template_scope = TemplateNamescope::new(&owner);
    template_scope.register_name("PART_Control", &control_part).unwrap();

    assert_eq!(
        find_by_type(&control_part, style_type, Theme::Light, false),
        Some(text("from-templated-parent")),
        "Controls do not stop at the template root"
    );
}

#[test]
fn application_resources_seam_follows_application_resources() {
    // Before an Application exists the seam is empty; once Application.Resources exists the
    // resolver falls back to it (plan 04-05 fills the seam).
    assert!(application_resources().is_none());
    let resources = uno_styling::Application::resources();
    assert!(application_resources().is_some_and(|seam| seam.ptr_eq(&resources)));
}
