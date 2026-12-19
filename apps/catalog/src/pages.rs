//! The page registry (D-01/D-02): the embedded `pages/*.xaml` table, the package provider that
//! serves it as `ms-appx:///catalog/pages/<Name>.xaml`, and one dynamic `Page` subclass per
//! family so `Frame.Navigate` holds real registered types.

use std::ffi::c_void;

use uno_base::Strong;
use uno_imaging::ms_appx::PackagePath;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{TypeIndex, type_by_name};
use uno_meta::tables::TYPE_PAGE;
use uno_props::DependencyObject;
use uno_styling::Application;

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
];

/// Every registered page name: the families, then `Settings`.
pub fn all_pages() -> impl Iterator<Item = &'static str> {
    FAMILIES.iter().copied().chain(std::iter::once("Settings"))
}

/// The package URI of page `name`.
pub fn page_uri(name: &str) -> String {
    format!("ms-appx:///catalog/pages/{name}.xaml")
}

fn provide(_ctx: *mut c_void, path: &PackagePath) -> Option<&'static str> {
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

/// `InitializeComponent`: loads page `name`'s XAML into the activated `page` through the Phase 6
/// loader (`Application.LoadComponent(page, uri)`). Load errors carry file, line and column.
pub fn load_into(page: &Strong<DependencyObject>, name: &str) -> Result<(), String> {
    if page_type(name).is_none() {
        return Err(format!("unknown catalog page '{name}'"));
    }
    Application::load_component_into(page, &page_uri(name))
        .map_err(|e| e.to_string())
}
