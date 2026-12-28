use std::collections::HashMap;

use uno_meta::dynamic_metadata::{
    DYNAMIC_BASE, MetaError, register_property, register_type, with_compiler_registry,
};
use uno_meta::metadata_api::{
    PropRef, PropertyIndex, TypeIndex, TypeRef, bases, declaring_type, is_assignable_from, property_by_name,
    property_info, type_by_name, type_info,
};
use uno_meta::tables::{
    PROP_UIELEMENT_OPACITY, TYPE_CONTROL, TYPE_DEPENDENCYOBJECT, TYPE_FRAMEWORKELEMENT, TYPE_GRID,
    TYPE_UIELEMENT, TYPES, TypeInfo, VALUE_KIND_F64, VALUE_KIND_I32,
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

#[test]
fn dynamic_type_registers_and_resolves_through_lookups() {
    let index = register_type("App.MyControl", TypeIndex(TYPE_CONTROL)).expect("unique name");
    assert!(index.0 >= DYNAMIC_BASE);
    assert_eq!(type_by_name("App.MyControl"), Some(index));

    let info = type_info(index).expect("dynamic type resolves by index");
    assert_eq!(info.name(), "App.MyControl");
    assert_eq!(info.base(), Some(TypeIndex(TYPE_CONTROL)));

    let chain: Vec<TypeIndex> = bases(index).collect();
    assert_eq!(
        chain,
        vec![
            TypeIndex(TYPE_CONTROL),
            TypeIndex(TYPE_FRAMEWORKELEMENT),
            TypeIndex(TYPE_UIELEMENT),
            TypeIndex(TYPE_DEPENDENCYOBJECT),
        ]
    );
    assert!(is_assignable_from(TypeIndex(TYPE_CONTROL), index));
    assert!(is_assignable_from(TypeIndex(TYPE_UIELEMENT), index));
    assert!(!is_assignable_from(index, TypeIndex(TYPE_CONTROL)));
}

#[test]
fn dynamic_property_resolves_on_owner_and_derived() {
    let owner = register_type("App.OwnerControl", TypeIndex(TYPE_CONTROL)).expect("unique name");
    let prop = register_property(owner, "MyValue", VALUE_KIND_I32, 0, 0).expect("new property");
    assert!(prop.0 >= DYNAMIC_BASE);
    assert_eq!(property_by_name(owner, "MyValue"), Some(prop));

    let derived = register_type("App.DerivedControl", owner).expect("unique name");
    assert_eq!(property_by_name(derived, "MyValue"), Some(prop));
    assert_eq!(
        property_by_name(derived, "Opacity"),
        Some(PropertyIndex(PROP_UIELEMENT_OPACITY)),
        "static inherited properties still resolve on a dynamic type"
    );

    let info = property_info(prop).expect("dynamic property resolves by index");
    assert_eq!(info.name(), "MyValue");
    assert_eq!(info.value_kind(), VALUE_KIND_I32);
    assert_eq!(info.id(), prop);
    assert_eq!(declaring_type(prop), Some(owner));
}

#[test]
fn dynamic_duplicate_names_are_refused() {
    // A dynamic type may not shadow a static type name.
    assert_eq!(
        register_type("Microsoft.UI.Xaml.Controls.Control", TypeIndex(TYPE_UIELEMENT)),
        Err(MetaError::DuplicateName)
    );
    // Or an existing dynamic type name.
    register_type("App.DupType", TypeIndex(TYPE_CONTROL)).expect("unique name");
    assert_eq!(
        register_type("App.DupType", TypeIndex(TYPE_UIELEMENT)),
        Err(MetaError::DuplicateName)
    );

    let owner = register_type("App.DupOwner", TypeIndex(TYPE_CONTROL)).expect("unique name");
    register_property(owner, "DupProp", VALUE_KIND_I32, 0, 0).expect("new property");
    // Duplicate on the same owner, on a static inherited property, and on a derived type.
    assert_eq!(
        register_property(owner, "DupProp", VALUE_KIND_I32, 0, 0),
        Err(MetaError::DuplicateName)
    );
    assert_eq!(
        register_property(owner, "Opacity", VALUE_KIND_F64, 0, 0),
        Err(MetaError::DuplicateName)
    );
    let derived = register_type("App.DupDerived", owner).expect("unique name");
    assert_eq!(
        register_property(derived, "DupProp", VALUE_KIND_I32, 0, 0),
        Err(MetaError::DuplicateName)
    );
}

#[test]
fn dynamic_unknown_base_or_owner_is_refused() {
    assert_eq!(
        register_type("App.Orphan", TypeIndex(999_999)),
        Err(MetaError::UnknownType)
    );
    assert_eq!(
        register_type("App.OrphanDynamic", TypeIndex(DYNAMIC_BASE + 777)),
        Err(MetaError::UnknownType)
    );
    assert_eq!(
        register_property(TypeIndex(999_999), "P", VALUE_KIND_I32, 0, 0),
        Err(MetaError::UnknownType)
    );
}

#[test]
fn dynamic_ids_are_consecutive() {
    let first = register_type("App.SeqA", TypeIndex(TYPE_UIELEMENT)).expect("unique name");
    let second = register_type("App.SeqB", TypeIndex(TYPE_UIELEMENT)).expect("unique name");
    assert_eq!(first.0 + 1, second.0);

    let owner = register_type("App.SeqOwner", TypeIndex(TYPE_CONTROL)).expect("unique name");
    let p1 = register_property(owner, "SeqP1", VALUE_KIND_I32, 0, 0).expect("new property");
    let p2 = register_property(owner, "SeqP2", VALUE_KIND_I32, 0, 0).expect("new property");
    assert_eq!(p1.0 + 1, p2.0);
}

#[test]
fn content_property_is_declared_per_type_and_collections_are_flagged() {
    use uno_meta::tables::{
        PROP_CONTENTCONTROL_CONTENT, PROP_FLAG_COLLECTION, PROP_FLAG_READ_ONLY, PROP_PANEL_CHILDREN, TYPE_BUTTON,
        TYPE_COMMANDBAR, TYPE_CONTENTCONTROL, TYPE_ICONSOURCEELEMENT, TYPE_MENUFLYOUTITEM, TYPE_PANEL,
        TYPE_RADIALGRADIENTBRUSH, TYPE_TOGGLEMENUFLYOUTITEM, content_property,
    };
    assert_eq!(content_property(TypeIndex(TYPE_PANEL)), Some("Children"));
    assert_eq!(content_property(TypeIndex(TYPE_CONTENTCONTROL)), Some("Content"));
    // Declared, not inherited: Button inherits ContentControl's.
    assert_eq!(content_property(TypeIndex(TYPE_BUTTON)), None);
    assert_eq!(content_property(TypeIndex(TYPE_COMMANDBAR)), Some("PrimaryCommands"));
    assert_eq!(content_property(TypeIndex(TYPE_ICONSOURCEELEMENT)), Some("IconSource"));
    assert_eq!(content_property(TypeIndex(TYPE_MENUFLYOUTITEM)), Some("Text"));
    assert_eq!(content_property(TypeIndex(TYPE_TOGGLEMENUFLYOUTITEM)), None);
    let flags = |p| property_info(PropertyIndex(p)).unwrap().flags();
    assert_ne!(flags(PROP_PANEL_CHILDREN) & PROP_FLAG_COLLECTION, 0);
    assert_eq!(flags(PROP_CONTENTCONTROL_CONTENT) & PROP_FLAG_COLLECTION, 0);
    // An IObservableVector, without a DependencyProperty.
    let brush = TypeIndex(TYPE_RADIALGRADIENTBRUSH);
    assert_eq!(content_property(brush), Some("GradientStops"));
    let stops = property_by_name(brush, "GradientStops").expect("GradientStops").0;
    assert_eq!(flags(stops), PROP_FLAG_COLLECTION | PROP_FLAG_READ_ONLY);
}

/// The generated types by ID, built from `TYPES` alone: the reference the lookups are compared
/// with must not use the tables the lookups use.
fn reference_types() -> HashMap<u32, &'static TypeInfo> {
    TYPES.iter().map(|t| (t.id, t)).collect()
}

fn reference_chain(types: &HashMap<u32, &'static TypeInfo>, id: u32) -> Vec<TypeIndex> {
    let mut chain = Vec::new();
    let mut current = types.get(&id).map_or(0, |t| t.base);
    while let Some(t) = types.get(&current) {
        chain.push(TypeIndex(current));
        current = t.base;
    }
    chain
}

fn type_ids_with_misses() -> Vec<u32> {
    let last = TYPES.iter().map(|t| t.id).max().unwrap();
    let mut ids: Vec<u32> = TYPES.iter().map(|t| t.id).collect();
    ids.extend([0, last + 1, DYNAMIC_BASE - 1, DYNAMIC_BASE, u32::MAX]);
    ids
}

#[test]
fn every_static_type_and_base_chain_equals_the_reference() {
    let types = reference_types();
    for id in type_ids_with_misses() {
        match (type_info(TypeIndex(id)), types.get(&id)) {
            (Some(TypeRef::Static(found)), Some(expected)) => {
                assert!(std::ptr::eq(found, *expected), "type {id}");
            }
            (None, None) => {}
            (found, _) => panic!("type {id} resolved to {found:?}"),
        }
        assert_eq!(
            bases(TypeIndex(id)).collect::<Vec<_>>(),
            reference_chain(&types, id),
            "bases of {id}"
        );
    }
}

#[test]
fn is_assignable_from_equals_the_reference_for_every_type_pair() {
    let types = reference_types();
    let ids = type_ids_with_misses();
    for &derived in &ids {
        let chain = reference_chain(&types, derived);
        for &base in &ids {
            let expected = types.contains_key(&base)
                && types.contains_key(&derived)
                && (base == derived || chain.contains(&TypeIndex(base)));
            assert_eq!(
                is_assignable_from(TypeIndex(base), TypeIndex(derived)),
                expected,
                "{derived} -> {base}"
            );
        }
    }
}

#[test]
fn every_static_property_equals_the_reference() {
    let reference: HashMap<u32, _> = TYPES
        .iter()
        .flat_map(|t| t.properties.iter().map(move |p| (p.id, (t.id, p))))
        .collect();
    let highest = *reference.keys().max().unwrap();
    // The range covers the event and method IDs between the property IDs.
    for id in (0..=highest + 2).chain([DYNAMIC_BASE - 1, DYNAMIC_BASE, u32::MAX]) {
        let expected = reference.get(&id);
        assert_eq!(
            declaring_type(PropertyIndex(id)),
            expected.map(|(owner, _)| TypeIndex(*owner)),
            "owner of {id}"
        );
        match (property_info(PropertyIndex(id)), expected) {
            (Some(PropRef::Static(found)), Some((_, expected))) => {
                assert!(std::ptr::eq(found, *expected), "property {id}");
            }
            (None, None) => {}
            (found, _) => panic!("property {id} resolved to {found:?}"),
        }
    }
    let members = TYPES.iter().flat_map(|t| {
        let events = t.events.iter().map(|e| e.id);
        events.chain(t.methods.iter().map(|m| m.id))
    });
    for id in members.filter(|id| !reference.contains_key(id)) {
        assert!(property_info(PropertyIndex(id)).is_none(), "event or method {id}");
    }
}

#[test]
fn dynamic_types_are_assignable_along_static_and_dynamic_bases() {
    let on_static = register_type("App.AssignStatic", TypeIndex(TYPE_CONTROL)).unwrap();
    let on_dynamic = register_type("App.AssignDynamic", on_static).unwrap();
    let root = register_type("App.AssignRoot", TypeIndex(0)).unwrap();
    let control = TypeIndex(TYPE_CONTROL);
    let dependency_object = TypeIndex(TYPE_DEPENDENCYOBJECT);

    for ty in [on_static, on_dynamic, root] {
        assert!(is_assignable_from(ty, ty));
        assert!(!is_assignable_from(ty, control), "static is never a dynamic type");
        assert!(!is_assignable_from(TypeIndex(DYNAMIC_BASE + 999), ty));
        assert!(!is_assignable_from(ty, TypeIndex(DYNAMIC_BASE + 999)));
        assert!(!is_assignable_from(TypeIndex(0), ty));
    }
    assert!(is_assignable_from(control, on_dynamic));
    assert!(is_assignable_from(dependency_object, on_dynamic));
    assert!(is_assignable_from(on_static, on_dynamic));
    assert!(!is_assignable_from(on_dynamic, on_static));
    assert!(!is_assignable_from(dependency_object, root));
    assert!(!is_assignable_from(root, on_static));
    assert_eq!(bases(root).next(), None);
    assert_eq!(bases(on_dynamic).take(2).collect::<Vec<_>>(), [on_static, control]);
}

#[test]
fn a_dynamic_property_on_a_static_type_resolves_everywhere() {
    let owner = TypeIndex(TYPE_CONTROL);
    let prop = register_property(owner, "StaticOwnerValue", VALUE_KIND_I32, 0, 0).unwrap();
    let derived = type_by_name("Microsoft.UI.Xaml.Controls.Button").unwrap();
    assert_eq!(property_by_name(owner, "StaticOwnerValue"), Some(prop));
    assert_eq!(property_by_name(derived, "StaticOwnerValue"), Some(prop));
    assert_eq!(
        property_by_name(TypeIndex(TYPE_UIELEMENT), "StaticOwnerValue"),
        None
    );
    assert_eq!(declaring_type(prop), Some(owner));
    assert_eq!(property_info(prop).unwrap().name(), "StaticOwnerValue");
    let listed = type_info(owner).unwrap().properties();
    assert_eq!(listed.last().unwrap().id(), prop, "after the generated properties");
}

#[test]
fn a_compiler_registry_hides_and_restores_outer_dynamic_ids() {
    let ty = register_type("App.OuterType", TypeIndex(TYPE_CONTROL)).unwrap();
    let prop = register_property(ty, "Outer", VALUE_KIND_I32, 0, 0).unwrap();
    with_compiler_registry(|| {
        assert!(type_info(ty).is_none());
        assert!(property_info(prop).is_none());
        assert_eq!(declaring_type(prop), None);
        assert_eq!(bases(ty).next(), None);
        assert!(!is_assignable_from(TypeIndex(TYPE_CONTROL), ty));
        assert_eq!(property_by_name(ty, "Outer"), None);
    });
    assert_eq!(type_info(ty).unwrap().name(), "App.OuterType");
    assert_eq!(property_info(prop).unwrap().id(), prop);
    assert!(is_assignable_from(TypeIndex(TYPE_CONTROL), ty));
}
