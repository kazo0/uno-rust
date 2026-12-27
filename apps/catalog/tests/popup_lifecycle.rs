//! The catalog's own popups over more than one open: the first open must be placed like every
//! later one. Comparing the compiled build with the loader (`compiled_popups.rs`) cannot see a
//! wrong place, because both builds share the core that computes it (11-CONTEXT D-04).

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
use uno_element::{
    FlyoutBase, FrameworkElement, ItemCollection, MenuFlyout, MenuFlyoutSubItem, Popup, UIElement,
    VisualTreeHelper,
};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_BUTTON_FLYOUT;
use uno_props::{DependencyObject, Value};
use uno_types::{PointF, RectF};

type Element = Strong<DependencyObject>;

/// Enough frames for every opening transition, as in `compiled_popups.rs`.
const FRAMES: u32 = 60;

fn flyouts_dialogs() -> (HeadlessHost, Element) {
    let mut host = HeadlessHost::new(shell::WINDOW.0, shell::WINDOW.1, 1.0).expect("host");
    shell::install_fluent().expect("Fluent theme");
    pages::install().expect("page registry");
    settings::apply(&CatalogSettings::DEFAULT);
    let page = activate_type(pages::page_type("FlyoutsDialogs").expect("page")).expect("activate");
    pages::load_into(&page, "FlyoutsDialogs").expect("load");
    host.set_content(page.clone()).expect("content");
    host.run_until_idle().expect("the page settles");
    (host, page)
}

fn named(page: &Element, name: &str) -> Element {
    FrameworkElement::find_name(page, name).unwrap_or_else(|| panic!("no {name}"))
}

fn flyout_of(button: &Element) -> Element {
    match button.get_value(PropertyIndex(PROP_BUTTON_FLYOUT)) {
        Value::Object(flyout) => flyout,
        other => panic!("no flyout: {other:?}"),
    }
}

/// The element's rectangle in the window.
fn bounds(element: &Element) -> RectF {
    let matrix = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    RectF {
        x: matrix.offset_x as f32,
        y: matrix.offset_y as f32,
        width: size.width,
        height: size.height,
    }
}

fn intersects(a: RectF, b: RectF) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

fn inside_window(rect: RectF) -> bool {
    rect.x >= 0.0
        && rect.y >= 0.0
        && rect.x + rect.width <= shell::WINDOW.0
        && rect.y + rect.height <= shell::WINDOW.1
}

/// The bounds of the topmost popup's child: in the first frame drawn, then settled.
fn topmost_bounds(host: &mut HeadlessHost) -> (RectF, RectF) {
    let read = |host: &HeadlessHost| {
        let popups = VisualTreeHelper::get_open_popups(host.content_root());
        bounds(&Popup::child(popups.first().expect("an open popup")).expect("a child"))
    };
    host.pump_frames(1).expect("first frame");
    let first = read(host);
    host.pump_frames(FRAMES).expect("settle");
    (first, read(host))
}

fn assert_open_popups(host: &HeadlessHost, expected: usize) {
    assert_eq!(
        VisualTreeHelper::get_open_popups(host.content_root()).len(),
        expected,
        "open popups"
    );
}

/// Opens the button's flyout, reads its bounds, and closes it.
fn open_once(host: &mut HeadlessHost, button: &Element) -> (RectF, RectF) {
    let flyout = flyout_of(button);
    FlyoutBase::show_at(&flyout, button).expect("ShowAt");
    assert_open_popups(host, 1);
    let result = topmost_bounds(host);
    FlyoutBase::hide(&flyout);
    host.pump_frames(FRAMES).expect("close");
    assert_open_popups(host, 0);
    result
}

#[test]
fn first_open_matches_the_second() {
    let (mut host, page) = flyouts_dialogs();
    for name in ["FlyoutButton", "MenuButton"] {
        let button = named(&page, name);
        let (first_frame, first) = open_once(&mut host, &button);
        let (_, second) = open_once(&mut host, &button);
        assert_eq!(first, second, "{name}: first and second open");
        assert_eq!(first_frame, first, "{name}: the first drawn frame has the final place");
    }
}

#[test]
fn an_open_flyout_does_not_cover_its_button() {
    let (mut host, page) = flyouts_dialogs();
    for name in ["FlyoutButton", "MenuButton"] {
        let button = named(&page, name);
        let target = bounds(&button);
        let (_, first) = open_once(&mut host, &button);
        assert!(first.width > 0.0 && first.height > 0.0, "{name}: {first:?}");
        assert!(
            !intersects(first, target),
            "{name}: the flyout {first:?} covers its button {target:?}"
        );
        assert!(inside_window(first), "{name}: {first:?} is outside the window");
    }
}

/// The "More" sub-menu, with the menu beside its button and in the window's bottom right corner,
/// where the sub-menu has room only on the left.
#[test]
fn first_sub_menu_open_matches_the_second() {
    for corner in [false, true] {
        let (mut host, page) = flyouts_dialogs();
        let button = named(&page, "MenuButton");
        let menu = flyout_of(&button);
        if corner {
            let point = PointF { x: shell::WINDOW.0, y: shell::WINDOW.1 };
            MenuFlyout::show_at_point(&menu, &button, point).expect("ShowAt");
        } else {
            FlyoutBase::show_at(&menu, &button).expect("ShowAt");
        }
        host.pump_frames(FRAMES).expect("the menu settles");
        let items = MenuFlyout::items(&menu);
        let Ok(Value::Object(more)) = ItemCollection::get_at(&items, ItemCollection::size(&items) - 1)
        else {
            panic!("no sub-item")
        };
        let item = bounds(&more);
        let mut opens = Vec::new();
        for _ in 0..2 {
            MenuFlyoutSubItem::open(&more);
            assert_open_popups(&host, 2);
            opens.push(topmost_bounds(&mut host));
            MenuFlyoutSubItem::close(&more);
            host.pump_frames(FRAMES).expect("close");
            assert_open_popups(&host, 1);
        }
        let ((first_frame, first), (_, second)) = (opens[0], opens[1]);
        assert_eq!(first, second, "corner {corner}: first and second open");
        assert_eq!(first_frame, first, "corner {corner}: the first drawn frame");
        assert!(inside_window(first), "corner {corner}: {first:?} is outside the window");
        assert!(!intersects(first, item), "corner {corner}: {first:?} covers {item:?}");
    }
}
