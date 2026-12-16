use uno_meta::metadata_api::{
    PropertyIndex, TypeIndex, bases, declaring_type, is_assignable_from, property_by_name,
    property_info, type_by_name, type_info,
};
use uno_meta::tables::{
    PROP_UIELEMENT_OPACITY, TYPE_CONTROL, TYPE_DEPENDENCYOBJECT, TYPE_FRAMEWORKELEMENT, TYPE_GRID,
    TYPE_UIELEMENT, VALUE_KIND_F64,
};

#[test]
fn type_by_name_resolves_uielement_and_framework_element() {
    assert_eq!(
        type_by_name("Microsoft.UI.Xaml.UIElement"),
        Some(TypeIndex(TYPE_UIELEMENT))
    );
    assert_eq!(
        type_by_name("Microsoft.UI.Xaml.FrameworkElement"),
        Some(TypeIndex(TYPE_FRAMEWORKELEMENT))
    );
    assert_eq!(
        type_by_name("Microsoft.UI.Xaml.Controls.Control"),
        Some(TypeIndex(TYPE_CONTROL))
    );
}

#[test]
fn base_chain_of_control_walks_to_dependency_object() {
    let chain: Vec<TypeIndex> = bases(TypeIndex(TYPE_CONTROL)).collect();
    assert_eq!(
        chain,
        vec![
            TypeIndex(TYPE_FRAMEWORKELEMENT),
            TypeIndex(TYPE_UIELEMENT),
            TypeIndex(TYPE_DEPENDENCYOBJECT),
        ]
    );
    assert_eq!(
        bases(TypeIndex(TYPE_DEPENDENCYOBJECT)).next(),
        None,
        "DependencyObject is the root type"
    );
}

#[test]
fn is_assignable_from_follows_the_base_chain() {
    assert!(is_assignable_from(
        TypeIndex(TYPE_UIELEMENT),
        TypeIndex(TYPE_CONTROL)
    ));
    assert!(is_assignable_from(
        TypeIndex(TYPE_UIELEMENT),
        TypeIndex(TYPE_UIELEMENT)
    ));
    assert!(is_assignable_from(
        TypeIndex(TYPE_DEPENDENCYOBJECT),
        TypeIndex(TYPE_GRID)
    ));
    assert!(!is_assignable_from(
        TypeIndex(TYPE_CONTROL),
        TypeIndex(TYPE_UIELEMENT)
    ));
}

#[test]
fn property_by_name_on_control_finds_inherited_opacity() {
    assert_eq!(
        property_by_name(TypeIndex(TYPE_CONTROL), "Opacity"),
        Some(PropertyIndex(PROP_UIELEMENT_OPACITY))
    );
    assert_eq!(
        property_by_name(TypeIndex(TYPE_UIELEMENT), "Opacity"),
        Some(PropertyIndex(PROP_UIELEMENT_OPACITY))
    );
    // Declared on Control itself, not inherited.
    assert_eq!(
        declaring_type(PropertyIndex(PROP_UIELEMENT_OPACITY)),
        Some(TypeIndex(TYPE_UIELEMENT))
    );
    assert_eq!(
        property_by_name(TypeIndex(TYPE_GRID), "Opacity"),
        Some(PropertyIndex(PROP_UIELEMENT_OPACITY))
    );
}

#[test]
fn property_info_resolves_by_index() {
    let prop = property_info(PropertyIndex(PROP_UIELEMENT_OPACITY)).expect("Opacity is in the model");
    assert_eq!(prop.name(), "Opacity");
    assert_eq!(prop.value_kind(), VALUE_KIND_F64);
    assert_eq!(prop.id(), PropertyIndex(PROP_UIELEMENT_OPACITY));
    assert!(property_info(PropertyIndex(0)).is_none());
    assert!(property_info(PropertyIndex(999_999)).is_none());
}

#[test]
fn type_info_resolves_by_index() {
    let ty = type_info(TypeIndex(TYPE_UIELEMENT)).expect("UIElement is in the model");
    assert_eq!(ty.name(), "Microsoft.UI.Xaml.UIElement");
    assert_eq!(ty.base(), Some(TypeIndex(TYPE_DEPENDENCYOBJECT)));
    assert!(ty.properties().iter().any(|p| p.name() == "Opacity"));
    assert!(type_info(TypeIndex(0)).is_none());
    assert!(type_info(TypeIndex(999_999)).is_none());
}

#[test]
fn empty_unknown_and_wrong_case_names_return_none() {
    assert_eq!(type_by_name(""), None);
    assert_eq!(type_by_name("Microsoft.UI.Xaml.Controls.NotAType"), None);
    assert_eq!(type_by_name("microsoft.ui.xaml.uielement"), None);
    assert_eq!(type_by_name("Microsoft.UI.Xaml.Uielement"), None);
    assert_eq!(property_by_name(TypeIndex(TYPE_CONTROL), ""), None);
    assert_eq!(property_by_name(TypeIndex(TYPE_CONTROL), "opacity"), None);
    assert_eq!(property_by_name(TypeIndex(TYPE_CONTROL), "NotAProperty"), None);
}
