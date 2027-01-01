//! The page registry (D-01/D-02): the embedded `pages/*.xaml` table, the package provider that
//! serves it as `ms-appx:///catalog/pages/<Name>.xaml`, and one dynamic `Page` subclass per
//! family so `Frame.Navigate` holds real registered types.

#[cfg(not(feature = "compiled"))]
use std::ffi::c_void;

#[cfg(feature = "compiled")]
#[path = "generated/mod.rs"]
pub(crate) mod generated;
#[cfg(feature = "compiled")]
#[path = "../pages/Settings.xaml.rs"]
mod settings_code_behind;
#[cfg(all(feature = "touch-page", not(feature = "compiled")))]
#[path = "touch_page.rs"]
mod touch_page;

use uno_base::Strong;
#[cfg(not(feature = "compiled"))]
use uno_imaging::ms_appx::PackagePath;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{TypeIndex, type_by_name};
#[cfg(not(feature = "compiled"))]
use uno_meta::tables::TYPE_PAGE;
use uno_props::DependencyObject;

#[cfg(not(feature = "compiled"))]
include!(concat!(env!("OUT_DIR"), "/pages_table.rs"));

/// The family pages in shell order. `Settings` is the NavigationView settings item, not a menu
/// item.
pub const FAMILIES: &[&str] = &[
    "Buttons",
    "Toggles",
    "RangeProgress",
    "TextInput",
    "Lists",
    "Dropdowns",
    "FlyoutsDialogs",
    "CommandsLayout",
    "NavigationView",
    "TabView",
    #[cfg(all(feature = "touch-page", not(feature = "compiled")))]
    "Touch",
];

/// Every registered page name: the families, then `Settings`.
pub fn all_pages() -> impl Iterator<Item = &'static str> {
    FAMILIES.iter().copied().chain(std::iter::once("Settings"))
}

#[cfg(not(feature = "compiled"))]
/// The package URI of page `name`.
pub fn page_uri(name: &str) -> String {
    format!("ms-appx:///catalog/pages/{name}.xaml")
}

#[cfg(not(feature = "compiled"))]
fn provide(_ctx: *mut c_void, path: &PackagePath) -> Option<&'static str> {
    #[cfg(feature = "touch-page")]
    if path.as_str() == touch_page::PATH {
        return Some(touch_page::XAML);
    }
    PAGES
        .binary_search_by(|(entry, _)| (*entry).cmp(path.as_str()))
        .ok()
        .map(|index| PAGES[index].1)
}

thread_local! {
    static INSTALLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Registers the page package provider, the loader seam and every page type on this (UI)
/// thread. Later calls do nothing.
pub fn install() -> Result<(), String> {
    if INSTALLED.with(|installed| installed.replace(true)) {
        return Ok(());
    }
    #[cfg(feature = "compiled")]
    {
        debug_assert!(!generated::theme::BY_USE_UNITS.is_empty());
        generated::register_all();
    }
    #[cfg(not(feature = "compiled"))]
    register_loader_pages()?;
    Ok(())
}

#[cfg(not(feature = "compiled"))]
fn register_loader_pages() -> Result<(), String> {
    uno_imaging::package_provider::install_package_provider(std::ptr::null_mut(), provide);
    uno_xaml::install_styling_loader();
    for name in all_pages() {
        register_type(&type_name(name), TypeIndex(TYPE_PAGE)).map_err(|e| format!("register page {name}: {e}"))?;
    }
    Ok(())
}

fn type_name(page: &str) -> String {
    format!("catalog.{page}Page")
}

/// The registered `Page` subclass of page `name` (`None` for a name outside the registry).
pub fn page_type(name: &str) -> Option<TypeIndex> {
    all_pages().any(|page| page == name).then(|| type_by_name(&type_name(name))).flatten()
}

/// Generated pages initialize during activation. Both paths finish with the same app data.
pub fn load_into(page: &Strong<DependencyObject>, name: &str) -> Result<(), String> {
    if page_type(name).is_none() {
        return Err(format!("unknown catalog page '{name}'"));
    }
    #[cfg(not(feature = "compiled"))]
    uno_xaml::load_component_with_events(page, &page_uri(name), crate::settings::connect_event)
        .map_err(|e| e.to_string())?;
    if name == "Lists" {
        populate_grouped_list(page)?;
    }
    #[cfg(all(feature = "touch-page", not(feature = "compiled")))]
    if name == "Touch" {
        touch_page::populate(page)?;
    }
    Ok(())
}

/// The same named groups as CatalogScene.Build. Both hosts use the page's source
/// and header template, including when the page is loaded through Frame.Navigate.
fn populate_grouped_list(page: &Strong<DependencyObject>) -> Result<(), String> {
    use uno_element::selectors::collection_view_source::CollectionViewSource;
    use uno_element::{DependencyObjectCollection, FrameworkElement, ItemCollection, ItemsControl};
    use uno_meta::dynamic_metadata::register_property;
    use uno_meta::metadata_api::{PropertyIndex, property_by_name};
    use uno_meta::tables::{PROP_FRAMEWORKELEMENT_RESOURCES, TYPE_DEPENDENCYOBJECT, VALUE_KIND_OBJECT, VALUE_KIND_STRING};
    use uno_props::Value;
    use uno_styling::{ResourceDictionary, ResourceKey};

    let Value::Object(resources) = page.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES)) else {
        return Err("Lists has no resources".into());
    };
    let resource = |key: &str| match ResourceDictionary::lookup_own(&resources, &ResourceKey::string(key)) {
        Some(Value::Object(value)) => Ok(value),
        _ => Err(format!("Lists resource {key} missing")),
    };
    let source = resource("GroupedSource")?;
    let list = FrameworkElement::find_name(page, "GroupedListView").ok_or("missing GroupedListView")?;
    let ty = match type_by_name("catalog.FoodGroup") {
        Some(ty) => ty,
        None => {
            let ty = register_type("catalog.FoodGroup", TypeIndex(TYPE_DEPENDENCYOBJECT))
                .map_err(|e| format!("register FoodGroup: {e}"))?;
            register_property(ty, "Name", VALUE_KIND_STRING, 0, 0).map_err(|e| format!("Name: {e}"))?;
            register_property(ty, "Items", VALUE_KIND_OBJECT, 0, 0).map_err(|e| format!("Items: {e}"))?;
            ty
        }
    };
    let name = property_by_name(ty, "Name").ok_or("missing FoodGroup.Name")?;
    let items = property_by_name(ty, "Items").ok_or("missing FoodGroup.Items")?;
    let groups = ItemCollection::create();
    for (label, values) in [
        ("Fruits", ["Apple", "Pear"]),
        ("Vegetables", ["Carrot", "Pea"]),
        ("Grains", ["Rice", "Oats"]),
    ] {
        let group = uno_element::activation::activate_type(ty).map_err(|e| format!("FoodGroup: {e:?}"))?;
        let entries = ItemCollection::create();
        for value in values {
            ItemCollection::append(&entries, Value::Str(value.into()));
        }
        group.set_value(name, Value::Str(label.into())).map_err(|e| format!("Name: {e:?}"))?;
        group.set_value(items, Value::Object(entries)).map_err(|e| format!("Items: {e:?}"))?;
        ItemCollection::append(&groups, Value::Object(group));
    }
    CollectionViewSource::set_items_path(&source, "Items");
    CollectionViewSource::set_source(&source, Value::Object(groups)).map_err(|e| format!("Source: {e:?}"))?;
    DependencyObjectCollection::append(&ItemsControl::group_style(&list), Value::Object(resource("FoodGroupStyle")?))
        .map_err(|e| format!("GroupStyle: {e:?}"))?;
    ItemsControl::set_items_source(&list, Value::Object(CollectionViewSource::view(&source)))
        .map_err(|e| format!("ItemsSource: {e:?}"))
}
