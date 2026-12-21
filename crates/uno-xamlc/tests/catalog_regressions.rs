//! Page-owned controls and data templates must survive generated activation.
#[path = "generated/catalog_regressions/mod.rs"]
mod generated;

use uno_element::{FrameworkElement, VisualTreeHelper};
use uno_meta::{metadata_api::PropertyIndex, tables::*};
use uno_props::Value;
use uno_styling::{ResourceDictionary, ResourceKey};

#[test]
fn dialog_header_is_owned_by_each_activated_page() {
    generated::register_all();
    let header = || {
        let page = uno_element::activate_type(generated::welcome::register()).unwrap();
        assert!(FrameworkElement::find_name(&page, "Launcher").is_some());
        let Value::Object(resources) =
            page.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES))
        else {
            panic!("missing page resources")
        };
        let Some(Value::Object(panel)) =
            ResourceDictionary::lookup_own(&resources, &ResourceKey::string("DialogHeader"))
        else {
            panic!("missing header")
        };
        let child = VisualTreeHelper::get_child(&panel, 1).unwrap();
        assert_eq!(child.type_index().0, TYPE_BUTTON);
        assert_eq!(
            child.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)),
            Value::Str("ShowDialogButton".into())
        );
        panel
    };
    assert!(!header().ptr_eq(&header()));
}

#[test]
fn application_bindings_use_the_xaml_runtime() {
    let lists = include_str!("../../../apps/catalog/src/generated/lists.rs");
    assert!(lists.contains("use uno_xaml::uno_binding;"));
    assert!(lists.contains("uno_binding::BindingOperations::set_binding"));
}
