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
use uno_base::Strong;
use uno_element::buttons::ToggleButton;
use uno_element::dialogs::content_dialog::ContentDialog;
use uno_element::{
    FlyoutBase, FrameworkElement, ItemCollection, MenuFlyout, MenuFlyoutSubItem, Page, Popup,
    VisualTreeHelper,
};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from, type_info};
use uno_meta::tables::{PROP_BUTTON_FLYOUT, TYPE_CONTROL};
use uno_props::{DependencyObject, Value};
use uno_styling::{Style, default_style_key, get_built_in_style_for_key};

/// Opens the flyout, the menu with its sub-menu and the dialog, and returns their contents.
fn open_popups(
    host: &mut HeadlessHost,
    page: &Strong<DependencyObject>,
) -> Vec<Strong<DependencyObject>> {
    let named = |name| FrameworkElement::find_name(page, name).unwrap();
    let mut contents = Vec::new();
    // The menu has a sub-menu, and the dialog has a smoke layer in a popup of its own.
    for (name, popups) in [("FlyoutButton", 1), ("MenuButton", 2), ("SampleDialog", 2)] {
        let target = named(name);
        if name == "SampleDialog" {
            ContentDialog::show_async(&target).unwrap();
        } else {
            let Value::Object(flyout) = target.get_value(PropertyIndex(PROP_BUTTON_FLYOUT)) else {
                panic!("{name} has no flyout")
            };
            FlyoutBase::show_at(&flyout, &target).unwrap();
            if name == "MenuButton" {
                host.pump_frames(60).unwrap();
                let items = MenuFlyout::items(&flyout);
                let last = ItemCollection::size(&items) - 1;
                let Ok(Value::Object(item)) = ItemCollection::get_at(&items, last) else {
                    panic!("no sub-item")
                };
                MenuFlyoutSubItem::open(&item);
            }
        }
        host.pump_frames(60).unwrap();
        let open = VisualTreeHelper::get_open_popups(host.content_root());
        assert_eq!(open.len(), popups, "{name}");
        contents.extend(open.iter().map(|popup| Popup::child(popup).expect("popup child")));
        // The walk below reads styles by type, so it can look at closed popups too.
        if let Value::Object(flyout) = target.get_value(PropertyIndex(PROP_BUTTON_FLYOUT)) {
            FlyoutBase::hide(&flyout);
            host.pump_frames(60).unwrap();
        }
    }
    contents
}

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
    if name == "FlyoutsDialogs" {
        stack.extend(open_popups(&mut host, &page));
    }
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
        } else if node.type_index().0 == uno_meta::tables::TYPE_ITEMSCONTROL {
            // ItemsControl has no default style even in the complete corpus.
            // CommandBar supplies its own panel through the Fluent template.
            let parent = uno_props::namescope::templated_parent(&node).expect("template part");
            assert_eq!(parent.type_index().0, uno_meta::tables::TYPE_COMMANDBAR);
            assert!(matches!(
                node.get_value(uno_meta::metadata_api::PropertyIndex(
                    uno_meta::tables::PROP_ITEMSCONTROL_ITEMSPANEL
                )),
                Value::Object(_)
            ));
        } else {
            missing.insert(type_info(node.type_index()).unwrap().name().to_owned());
        }
    }
    assert!(checked > 0);
    assert!(missing.is_empty(), "{name} {theme}: {missing:?}");
    // A compiled lookup reports a missing key and goes on, so a gap in the unit selection shows
    // up here. Only entries that the whole theme lacks as well may be missing.
    let unresolved: Vec<_> = uno_xaml::take_deferred_errors()
        .iter()
        .map(ToString::to_string)
        .filter(|error| {
            let dropped = uno_theme_fluent::compiled::DROPPED;
            !dropped.iter().any(|(_, key)| error.contains(&format!("'{key}'")))
        })
        .collect();
    assert!(unresolved.is_empty(), "{name} {theme}: {unresolved:?}");
}

#[test]
fn tracer_compiled_buttons_page_finds_styles() {
    check_page("Buttons", "light");
}

#[test]
fn every_compiled_page_finds_styles_in_each_theme() {
    for name in pages::all_pages() {
        for theme in ["light", "dark", "highcontrast"] {
            // Registries, application resources and dispatchers are thread-local.
            std::thread::spawn(move || check_page(name, theme))
                .join()
                .unwrap();
        }
    }
}

#[test]
#[cfg(feature = "whole-theme")]
fn whole_theme_build_uses_all_units() {
    let selected = pages::generated::theme::install();
    let whole = uno_theme_fluent::install_compiled(uno_theme_fluent::compiled::ALL);
    assert!(
        selected.ptr_eq(&whole),
        "ordered builder list must be identical"
    );
    assert!(
        pages::generated::theme::BY_USE_UNITS.len() < uno_theme_fluent::compiled::UNIT_PATHS.len()
    );
}

#[test]
fn hyperlink_button_retains_the_runtime_underline_directive() {
    let dictionary = pages::generated::theme::install();
    let key = uno_styling::ResourceKey::string("HyperlinkUnderlineVisible");
    assert_eq!(
        uno_styling::ResourceDictionary::lookup(&dictionary, &key, uno_props::Theme::Light, false),
        Some(Value::Bool(false))
    );
}

/// The steps of the two Settings tests in catalog_pages.rs: only the generated wiring of
/// `Checked="OnChoiceChecked"` can apply a choice (D-21).
#[test]
fn the_compiled_settings_page_applies_its_choices_and_nothing_when_it_opens() {
    let (width, height) = shell::WINDOW;
    let mut host = HeadlessHost::new(width, height, 1.0).unwrap();
    let start = CatalogSettings::DEFAULT
        .with_theme("dark")
        .and_then(|settings| settings.with_text_scale("150"))
        .unwrap();
    settings::apply(&start);
    host.set_content(shell::startup().unwrap()).unwrap();
    // Opening the page would put this back to 150% if it applied a setting.
    uno_text::set_text_scale_factor(1.25);
    shell::navigate("Settings").unwrap();
    host.run_until_idle().unwrap();
    let page = shell::current_page().unwrap();
    assert!(Page::component(&page).is_some(), "generated component");
    let choice = |name| FrameworkElement::find_name(&page, name).unwrap();
    assert_eq!(ToggleButton::is_checked(&choice("ThemeDark")), Some(true));
    assert_eq!(ToggleButton::is_checked(&choice("TextScale150")), Some(true));
    assert_eq!(settings::current(), start);
    assert_eq!(uno_text::text_scale_factor(), 1.25, "no setting was applied");

    for (name, expected) in [
        ("ThemeLight", start.with_theme("light")),
        ("ThemeDark", start.with_theme("dark")),
        ("ThemeHighContrast", start.with_theme("highcontrast")),
        ("TextScale100", start.with_theme("highcontrast").and_then(|s| s.with_text_scale("100"))),
        ("TextScale200", start.with_theme("highcontrast").and_then(|s| s.with_text_scale("200"))),
        ("TextScale150", start.with_theme("highcontrast").and_then(|s| s.with_text_scale("150"))),
    ] {
        let before = host.pixels();
        ToggleButton::set_is_checked(&choice(name), Some(true)).unwrap();
        host.run_until_idle().unwrap();
        assert_eq!(Some(settings::current()), expected, "{name}");
        assert_eq!(uno_text::text_scale_factor(), settings::current().text_scale, "{name}");
        assert!(before != host.pixels(), "{name} changes the frame");
    }
}
