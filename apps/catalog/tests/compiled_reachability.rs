//! Walk the displayed shell, including controls created inside templates.
#![cfg(feature = "compiled")]

#[path = "../src/pages.rs"]
#[allow(dead_code)]
mod pages;
#[path = "../src/settings.rs"]
#[allow(dead_code)]
mod settings;
#[path = "../src/shell.rs"]
#[allow(dead_code)]
mod shell;

use settings::CatalogSettings;
use uno_element::{Page, VisualTreeHelper};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from, type_info};
use uno_meta::tables::TYPE_CONTROL;
use uno_props::Value;
use uno_styling::{Style, default_style_key, get_built_in_style_for_key};

fn check_page(name: &'static str, theme: &str) {
    let (width, height) = shell::WINDOW;
    let mut host = HeadlessHost::new(width, height, 1.0).unwrap();
    let settings = CatalogSettings::DEFAULT.with_theme(theme).unwrap();
    settings::apply(&settings);
    let root = shell::startup().unwrap();
    host.set_content(root.clone()).unwrap();
    shell::navigate(name).unwrap();
    host.run_until_idle().unwrap();
    let page = shell::current_page().unwrap();
    assert_eq!(pages::page_type(name), Some(page.type_index()));
    assert!(
        Page::component(&page).is_some(),
        "{name}: generated component"
    );

    let mut stack = vec![root];
    let mut missing = std::collections::BTreeSet::new();
    let mut checked = 0;
    while let Some(node) = stack.pop() {
        let n = VisualTreeHelper::get_children_count(&node);
        stack.extend((0..n as i32).filter_map(|i| VisualTreeHelper::get_child(&node, i)));
        if !is_assignable_from(TypeIndex(TYPE_CONTROL), node.type_index()) {
            continue;
        }
        // The app-defined Page hosts its own visual content (UserControl).
        // Its registered catalog type has no implicit Fluent style.
        if node.ptr_eq(&page) {
            assert!(n > 0, "{name}: empty page");
            assert!(matches!(
                uno_element::UserControl::content(&node),
                Value::Object(_)
            ));
            continue;
        }
        let key = default_style_key(&node);
        let style = get_built_in_style_for_key(&key, settings.base_theme, settings.high_contrast);
        if matches!(style, Some(Value::Object(ref style)) if Style::is_style(style)) {
            checked += 1;
        } else {
            missing.insert(type_info(node.type_index()).unwrap().name().to_owned());
        }
    }
    assert!(checked > 0);
    assert!(missing.is_empty(), "{name} {theme}: {missing:?}");
}

#[test]
fn tracer_compiled_buttons_page_finds_styles() {
    check_page("Buttons", "light");
}
