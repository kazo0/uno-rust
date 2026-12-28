//! The top NavigationView of the catalog in a window that is too narrow for its items (CTRL-03): the
//! overflow menu is there after the load, and the mouse reaches the items in it. The loader reads
//! the page, or the compiler generated it (feature `compiled`). The same two builds of the theme draw
//! the expand arrow of an item with children.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp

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
use uno_element::activation::activate_type;
use uno_element::focus_properties::is_visible;
use uno_element::navigation::{NavigationView, NavigationViewItem, PANE_DISPLAY_MODE_LEFT};
use uno_element::repeater::ItemsRepeater;
use uno_element::{AnimatedIcon, ContentControl, Control, FlyoutBase, FrameworkElement, ItemCollection, MenuFlyout, MenuFlyoutItem, Page, UIElement};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_BUTTON_FLYOUT, PROP_UIELEMENT_OPACITY};
use uno_props::{DependencyObject, Value};

type Element = Strong<DependencyObject>;

/// Too narrow for "Overview", "Details" and "Disabled" beside the settings item.
const WINDOW: (f32, f32) = (260.0, 600.0);
/// Enough frames for every opening transition.
const FRAMES: u32 = 60;

struct TopPane {
    host: HeadlessHost,
    nav: Element,
}

fn load() -> TopPane {
    let mut host = HeadlessHost::new(WINDOW.0, WINDOW.1, 1.0).expect("host");
    shell::install_fluent().expect("Fluent theme");
    pages::install().expect("page registry");
    settings::apply(&CatalogSettings::DEFAULT);
    let page = activate_type(pages::page_type("NavigationView").expect("page")).expect("activate");
    pages::load_into(&page, "NavigationView").expect("load");
    assert_eq!(Page::component(&page).is_some(), cfg!(feature = "compiled"), "who built the page");
    host.set_content(page.clone()).expect("content");
    host.run_until_idle().expect("the page settles");
    let nav = FrameworkElement::find_name(&page, "NavTop").expect("NavTop");
    TopPane { host, nav }
}

impl TopPane {
    fn part(&self, name: &str) -> Element {
        Control::get_template_child(&self.nav, name).unwrap_or_else(|| panic!("no part {name}"))
    }

    fn bar(&self) -> Vec<Element> {
        let bar = self.part("TopNavMenuItemsHost");
        (0..).map_while(|index| ItemsRepeater::try_get_element(&bar, index)).collect()
    }

    fn flyout(&self) -> Element {
        match self.part("TopNavOverflowButton").get_value(PropertyIndex(PROP_BUTTON_FLYOUT)) {
            Value::Object(flyout) => flyout,
            other => panic!("Flyout: {other:?}"),
        }
    }

    fn entries(&self) -> Vec<Element> {
        let items = MenuFlyout::items(&self.flyout());
        (0..ItemCollection::size(&items))
            .map(|index| match ItemCollection::get_at(&items, index) {
                Ok(Value::Object(entry)) => entry,
                other => panic!("entry {index}: {other:?}"),
            })
            .collect()
    }

    /// The bar and the menu hold the three items in order, and the bar fits.
    fn check(&self) -> (Vec<String>, Vec<String>) {
        let bar: Vec<String> = self.bar().iter().map(text).collect();
        let menu: Vec<String> = self.entries().iter().map(|entry| MenuFlyoutItem::text(entry)).collect();
        assert!(is_visible(&self.part("TopNavOverflowButton")), "the overflow button is visible");
        let mut all = [bar.clone(), menu.clone()].concat();
        all.sort();
        assert_eq!(all, ["Details", "Disabled", "Overview"], "{bar:?} and {menu:?}");
        let pane = horizontal(&self.part("TopNavGrid"));
        let button = horizontal(&self.part("TopNavOverflowButton"));
        assert!(button.1 <= pane.1 + 0.5, "the button {button:?} is in the pane {pane:?}");
        for item in self.bar() {
            let at = horizontal(&item);
            assert!(at.0 >= pane.0 - 0.5 && at.1 <= button.0 + 0.5, "{} {at:?} is before the button {button:?}", text(&item));
        }
        (bar, menu)
    }

    fn click(&mut self, element: &Element) {
        let matrix = UIElement::transform_to_visual(element, None);
        let size = UIElement::render_size(element);
        assert!(size.width > 0.0 && size.height > 0.0, "the element has a size: {size:?}");
        let (x, y) = (matrix.offset_x + f64::from(size.width) / 2.0, matrix.offset_y + f64::from(size.height) / 2.0);
        let mut mouse = self.host.mouse();
        mouse.move_to(&mut self.host, x, y).expect("move");
        self.host.pump_frames(1).expect("a frame");
        mouse.tap(&mut self.host, x, y).expect("click");
        self.host.pump_frames(FRAMES).expect("settle");
    }
}

fn text(item: &Element) -> String {
    match ContentControl::content(item) {
        Value::Str(text) => text.to_string(),
        other => panic!("the content of an item: {other:?}"),
    }
}

/// Left and right in the window.
fn horizontal(element: &Element) -> (f64, f64) {
    let left = UIElement::transform_to_visual(element, None).offset_x;
    (left, left + f64::from(UIElement::render_size(element).width))
}

#[test]
fn a_narrow_top_navigation_view_has_its_overflow_menu_after_the_load() {
    let pane = load();
    let (bar, menu) = pane.check();
    assert_eq!((bar, menu), (vec!["Overview".to_string()], vec!["Details".to_string(), "Disabled".to_string()]));
}

#[test]
fn a_click_in_the_overflow_menu_of_the_catalog_selects_the_item() {
    let mut pane = load();
    pane.check();
    pane.click(&pane.part("TopNavOverflowButton"));
    assert!(FlyoutBase::is_open(&pane.flyout()), "a click on the button opens the menu");
    pane.click(&pane.entries()[0]);
    assert!(!FlyoutBase::is_open(&pane.flyout()), "a click on the entry closes the menu");
    let Value::Object(selected) = NavigationView::selected_item(&pane.nav) else { panic!("SelectedItem") };
    assert_eq!(text(&selected), "Details");
    let (bar, _) = pane.check();
    assert!(bar.contains(&"Details".to_string()), "the item is in the bar {bar:?}");
    for item in pane.bar() {
        let indicator = Control::get_template_child(&item, "NavigationViewItemPresenter")
            .and_then(|presenter| Control::get_template_child(&presenter, "SelectionIndicator"))
            .expect("SelectionIndicator");
        assert_eq!(indicator.get_value(PropertyIndex(PROP_UIELEMENT_OPACITY)) == Value::F64(1.0), text(&item) == "Details", "the indicator of {}", text(&item));
    }
}

/// The pixels of `element` in the last frame of a window at scale 1.
fn pixels_of(host: &HeadlessHost, width: usize, element: &Element) -> Vec<[u8; 4]> {
    let at = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    assert!(size.width >= 12.0 && size.height >= 12.0, "the element has a size: {size:?}");
    let (left, top) = (at.offset_x.floor() as usize, at.offset_y.floor() as usize);
    let frame = host.pixels();
    (top..top + size.height as usize)
        .flat_map(|y| (left..left + size.width as usize).map(move |x| (y * width + x) * 4))
        .map(|at| frame[at..at + 4].try_into().expect("a pixel"))
        .collect()
}

#[test]
fn the_arrow_of_a_parent_item_is_drawn_and_follows_the_expansion() {
    let mut host = HeadlessHost::new(400.0, 300.0, 1.0).expect("host");
    shell::install_fluent().expect("Fluent theme");
    let [parent, child, leaf] = ["Parent", "Child", "Leaf"].map(|name| {
        let item = NavigationViewItem::create();
        ContentControl::set_content(&item, Value::Str(name.into())).expect("Content");
        item
    });
    let children = NavigationViewItem::menu_items(&parent).expect("MenuItems");
    ItemCollection::append(&children, Value::Object(child));
    let nav = NavigationView::create();
    NavigationView::set_pane_display_mode(&nav, PANE_DISPLAY_MODE_LEFT).expect("PaneDisplayMode");
    let items = NavigationView::menu_items(&nav).expect("MenuItems");
    for item in [&parent, &leaf] {
        ItemCollection::append(&items, Value::Object(item.clone()));
    }
    host.set_content(nav).expect("content");
    host.run_until_idle().expect("the NavigationView settles");

    let part = |item: &Element, name: &str| {
        let presenter = Control::get_template_child(item, "NavigationViewItemPresenter").expect("NavigationViewItemPresenter");
        Control::get_template_child(&presenter, name).unwrap_or_else(|| panic!("no part {name}"))
    };
    let arrow = part(&parent, "ExpandCollapseChevron");
    let icon = part(&parent, "ExpandCollapseChevronIcon");
    part(&parent, "InfoBadgePresenter");
    assert!(is_visible(&arrow), "the arrow of the parent");
    assert!(!is_visible(&part(&leaf, "ExpandCollapseChevron")), "the arrow of the leaf");

    let drawn = |host: &HeadlessHost| {
        let pixels = pixels_of(host, 400, &icon);
        pixels.iter().any(|pixel| *pixel != pixels[0])
    };
    assert!(drawn(&host), "the arrow is drawn");
    assert_eq!(AnimatedIcon::get_state(&icon), "NormalOff");
    for (expanded, state) in [(true, "NormalOn"), (false, "NormalOff")] {
        NavigationViewItem::set_is_expanded(&parent, expanded).expect("IsExpanded");
        host.pump_frames(FRAMES).expect("settle");
        assert_eq!(AnimatedIcon::get_state(&icon), state);
        assert!(drawn(&host), "{state}: the arrow is drawn");
    }

    ItemCollection::clear(&children);
    host.pump_frames(FRAMES).expect("settle");
    assert!(!is_visible(&arrow), "an item without children");
    assert!(!drawn(&host), "the pixels came from the arrow");
}
