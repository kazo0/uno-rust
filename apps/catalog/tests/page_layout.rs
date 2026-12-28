//! A list without a height limit (LAYT-03) and the background of a Page (CTRL-01), on a page of the
//! catalog. The loader reads the page, or the compiler generated it (feature `compiled`).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/OrientedVirtualizingPanel_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Page_Partial.cpp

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
use uno_element::activation::activate_type;
use uno_element::{FrameworkElement, ItemsControl, Page, UIElement};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_CONTROL_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT};
use uno_props::{SolidColorBrush, Value};

#[test]
fn the_lists_page_with_a_free_list_and_a_background() {
    let mut host = HeadlessHost::new(900.0, 700.0, 1.0).expect("host");
    shell::install_fluent().expect("Fluent theme");
    pages::install().expect("page registry");
    settings::apply(&CatalogSettings::DEFAULT);
    let page = activate_type(pages::page_type("Lists").expect("page")).expect("activate");
    pages::load_into(&page, "Lists").expect("load");
    assert_eq!(Page::component(&page).is_some(), cfg!(feature = "compiled"), "who built the page");
    let list = FrameworkElement::find_name(&page, "SampleListBox").expect("SampleListBox");
    list.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(f64::NAN)).expect("Height");
    let red = SolidColorBrush::from_string("#FFFF0000").expect("red");
    page.set_value(PropertyIndex(PROP_CONTROL_BACKGROUND), Value::Object(red)).expect("Background");
    host.set_content(page).expect("content");
    host.run_until_idle().expect("the page settles");

    let items: f32 = (0..3)
        .map(|index| UIElement::render_size(&ItemsControl::container_from_index(&list, index).expect("item")).height)
        .sum();
    // Not one assertion after the other: each defect shows without the other one.
    let corner: [u8; 4] = host.pixels()[..4].try_into().expect("pixel");
    assert_eq!(
        (UIElement::render_size(&list).height, items, corner),
        (123.0, 123.0, [255, 0, 0, 255]),
        "the height of the list and of its items, and the corner of the page"
    );
}
