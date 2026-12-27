//! The mouse inside open flyouts and menus, with the Fluent templates (CTRL-01, CTRL-02; plan
//! 11-15). Every step is a pointer event at the centre of an element, sent through the host and
//! its hit test. An invisible part of the Fluent ScrollViewer template once lay over the content
//! of every flyout, so tests that called the controls directly passed and no click arrived.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Grid.cpp:1515-1556

mod support;

use std::cell::Cell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::scrolling::ScrollBar;
use uno_element::{
    Control, EventIndex, FlyoutBase, FrameworkElement, MenuFlyoutItem, MenuFlyoutSubItem, Popup,
    RoutedEventArgs, UIElement, VisualTreeHelper,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON,
};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, PROP_BUTTON_FLYOUT, PROP_SCROLLVIEWER_SCROLLABLEHEIGHT,
    PROP_SCROLLVIEWER_VERTICALOFFSET, PROP_UIELEMENT_CONTEXTFLYOUT, TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, Value};

type Element = Strong<DependencyObject>;

const NAMESPACES: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;
const WINDOW: (f32, f32) = (800.0, 400.0);
/// Enough frames for every opening transition.
const FRAMES: u32 = 60;

// ---- helpers ----

/// A page with the button "Owner", whose flyout is `flyout`.
fn page(flyout: &str) -> (HeadlessHost, Element) {
    support::load_page(
        &format!(
            r#"<Page {NAMESPACES}><Grid><Button x:Name="Owner" Content="Open"
    HorizontalAlignment="Center" VerticalAlignment="Top">
    <Button.Flyout>{flyout}</Button.Flyout></Button></Grid></Page>"#
        ),
        WINDOW,
    )
}

fn named(page: &Element, name: &str) -> Element {
    FrameworkElement::find_name(page, name).unwrap_or_else(|| panic!("no {name}"))
}

fn object(owner: &DependencyObject, property: u32) -> Element {
    match owner.get_value(PropertyIndex(property)) {
        Value::Object(object) => object,
        other => panic!("expected an object, got {other:?}"),
    }
}

fn number(element: &DependencyObject, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        other => panic!("expected a number, got {other:?}"),
    }
}

/// The centre of `element` in the window, now.
fn center(element: &Element) -> (f64, f64) {
    let matrix = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    assert!(size.width > 0.0 && size.height > 0.0, "the element has a size: {size:?}");
    (
        matrix.offset_x + f64::from(size.width) / 2.0,
        matrix.offset_y + f64::from(size.height) / 2.0,
    )
}

fn hover(host: &mut HeadlessHost, element: &Element) {
    let (x, y) = center(element);
    host.mouse().move_to(host, x, y).expect("move");
    host.pump_frames(FRAMES).expect("settle");
}

/// Moves the mouse to the element, then presses and releases the left button.
fn click(host: &mut HeadlessHost, element: &Element) {
    let (x, y) = center(element);
    let mut mouse = host.mouse();
    mouse.move_to(host, x, y).expect("move");
    host.pump_frames(1).expect("frame");
    mouse.tap(host, x, y).expect("click");
    host.pump_frames(FRAMES).expect("settle");
}

fn right_click(host: &mut HeadlessHost, element: &Element) {
    let (x, y) = center(element);
    let hover = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    let pressed = hover | UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_RIGHT_BUTTON;
    for (kind, flags) in [
        (InputKind::PointerMove, hover),
        (InputKind::PointerDown, pressed),
        (InputKind::PointerUp, hover),
    ] {
        let event = InputEvent::new(kind, 0)
            .with_pointer(1, PointerDeviceKind::Mouse, x, y)
            .with_flags(flags);
        host.input(&event).expect("input");
    }
    host.pump_frames(FRAMES).expect("settle");
}

fn open_popups(host: &HeadlessHost) -> Vec<Element> {
    VisualTreeHelper::get_open_popups(host.content_root())
}

/// Clicks "Owner" and expects its flyout. Returns the presenter.
fn open(host: &mut HeadlessHost, page: &Element) -> Element {
    let owner = named(page, "Owner");
    click(host, &owner);
    assert!(FlyoutBase::is_open(&object(&owner, PROP_BUTTON_FLYOUT)), "a click opens the flyout");
    let popups = open_popups(host);
    assert_eq!(popups.len(), 1);
    Popup::child(&popups[0]).expect("the presenter")
}

thread_local! {
    static CLICKS: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn count_click(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    CLICKS.set(CLICKS.get() + 1);
}

fn count_button_clicks(button: &Element) {
    let event = EventIndex(EVENT_BUTTONBASE_CLICK);
    UIElement::add_handler(button, event, count_click, std::ptr::null_mut(), None, false);
}

fn count_item_clicks(item: &Element) {
    MenuFlyoutItem::add_click_handler(item, count_click, std::ptr::null_mut(), None);
}

fn descendant(root: &Element, type_index: u32) -> Option<Element> {
    (0..VisualTreeHelper::get_children_count(root)).find_map(|index| {
        let child = VisualTreeHelper::get_child(root, index as i32)?;
        if child.type_index() == TypeIndex(type_index) {
            return Some(child);
        }
        descendant(&child, type_index)
    })
}

fn is_inside(element: &Element, ancestor: &Element) -> bool {
    std::iter::successors(Some(element.clone()), |element| VisualTreeHelper::get_parent(element))
        .any(|element| element.ptr_eq(ancestor))
}

// ---- Flyout ----

const FLYOUT: &str = r#"<Flyout><Button x:Name="In" Content="Inside">
    <Button.ContextFlyout><MenuFlyout><MenuFlyoutItem x:Name="Context" Text="Context" />
    </MenuFlyout></Button.ContextFlyout></Button></Flyout>"#;

#[test]
fn a_button_in_a_flyout_can_be_clicked_on_every_open() {
    let (mut host, page) = page(FLYOUT);
    let inside = named(&page, "In");
    count_button_clicks(&inside);
    for attempt in ["first", "second"] {
        open(&mut host, &page);
        click(&mut host, &inside);
        assert_eq!(CLICKS.take(), 1, "{attempt} open: Click");
        FlyoutBase::hide(&object(&named(&page, "Owner"), PROP_BUTTON_FLYOUT));
        host.pump_frames(FRAMES).expect("close");
        assert!(open_popups(&host).is_empty(), "{attempt} open: closed");
    }
}

#[test]
fn a_right_click_in_a_flyout_opens_the_context_flyout() {
    let (mut host, page) = page(FLYOUT);
    let inside = named(&page, "In");
    let context = object(&inside, PROP_UIELEMENT_CONTEXTFLYOUT);
    let item = named(&page, "Context");
    count_item_clicks(&item);
    open(&mut host, &page);
    right_click(&mut host, &inside);
    assert!(FlyoutBase::is_open(&context), "the right-click opens the menu");
    click(&mut host, &item);
    assert_eq!(CLICKS.take(), 1, "Click of the context menu item");
    assert!(!FlyoutBase::is_open(&context), "the item closes the menu");
}

/// The corner separator of the ScrollViewer covers nothing, visible or not.
#[test]
fn the_content_is_the_topmost_element_of_a_flyout() {
    let (mut host, page) = page(FLYOUT);
    let inside = named(&page, "In");
    let presenter = open(&mut host, &page);
    let scroll_viewer = descendant(&presenter, TYPE_SCROLLVIEWER).expect("a ScrollViewer");
    let separator =
        Control::get_template_child(&scroll_viewer, "ScrollBarSeparator").expect("the separator");
    let size = UIElement::render_size(&separator);
    assert_eq!((size.width, size.height), (0.0, 0.0), "the separator's cell is empty");

    let (x, y) = center(&inside);
    let point = uno_types::Point { x, y };
    let hits = VisualTreeHelper::find_elements_in_host_coordinates_point(point, &presenter, false);
    let top = hits.first().expect("an element at the centre of the content");
    assert!(is_inside(top, &inside), "the topmost element has type {:?}", top.type_index());
}

// ---- MenuFlyout ----

const MENU: &str = r#"<MenuFlyout><MenuFlyoutItem x:Name="Item" Text="Item" />
    <MenuFlyoutSubItem x:Name="More" Text="More"><MenuFlyoutItem x:Name="Nested" Text="Nested" />
    </MenuFlyoutSubItem></MenuFlyout>"#;

#[test]
fn a_menu_item_can_be_clicked() {
    let (mut host, page) = page(MENU);
    let item = named(&page, "Item");
    count_item_clicks(&item);
    for attempt in ["first", "second"] {
        open(&mut host, &page);
        click(&mut host, &item);
        assert_eq!(CLICKS.take(), 1, "{attempt} open: Click");
        assert!(open_popups(&host).is_empty(), "{attempt} open: the click closes the menu");
    }
}

/// Opens the sub-menu with `open_sub_menu`, clicks the item inside it and expects both to close.
fn choose_from_the_sub_menu(open_sub_menu: fn(&mut HeadlessHost, &Element)) {
    let (mut host, page) = page(MENU);
    let nested = named(&page, "Nested");
    count_item_clicks(&nested);
    open(&mut host, &page);
    let more = named(&page, "More");
    open_sub_menu(&mut host, &more);
    assert!(MenuFlyoutSubItem::is_open(&more), "the sub-menu is open");
    assert_eq!(open_popups(&host).len(), 2);
    click(&mut host, &nested);
    assert_eq!(CLICKS.take(), 1, "Click of the item in the sub-menu");
    assert!(open_popups(&host).is_empty(), "the click closes both menus");
}

#[test]
fn a_sub_menu_opens_when_the_pointer_rests_on_its_item() {
    choose_from_the_sub_menu(hover);
}

/// The pointer also enters the item here, and that opens the sub-menu at once (deviation 08-11,
/// 5), so with a mouse the click finds it open and must leave it open.
#[test]
fn a_sub_menu_is_open_after_a_click_on_its_item() {
    choose_from_the_sub_menu(click);
}

/// A finger does not hover, so here the tap itself opens the sub-menu.
#[test]
fn a_sub_menu_opens_by_a_tap_on_its_item() {
    choose_from_the_sub_menu(|host, item| {
        let (x, y) = center(item);
        host.finger().tap(host, x, y).expect("tap");
        host.pump_frames(FRAMES).expect("settle");
    });
}

/// A menu with more items than the window has room for. Scrolls it to the end with `scroll`,
/// which gets the ScrollViewer and its scroll bar. Then the last item can be clicked.
fn scroll_a_long_menu(scroll: fn(&mut HeadlessHost, &Element, &Element)) {
    let items: String = (0..29).map(|i| format!(r#"<MenuFlyoutItem Text="{i}" />"#)).collect();
    let (mut host, page) = page(&format!(
        r#"<MenuFlyout><MenuFlyoutItem Text="First" />{items}
    <MenuFlyoutItem x:Name="Last" Text="Last" /></MenuFlyout>"#
    ));
    let last = named(&page, "Last");
    count_item_clicks(&last);
    let presenter = open(&mut host, &page);
    let scroll_viewer = descendant(&presenter, TYPE_SCROLLVIEWER).expect("a ScrollViewer");
    let end = number(&scroll_viewer, PROP_SCROLLVIEWER_SCROLLABLEHEIGHT);
    assert!(end > 0.0, "the menu is longer than the window");
    assert!(center(&last).1 > WINDOW.1.into(), "the last item is out of view");

    let scroll_bar =
        Control::get_template_child(&scroll_viewer, "VerticalScrollBar").expect("the scroll bar");
    scroll(&mut host, &scroll_viewer, &scroll_bar);
    host.pump_frames(FRAMES).expect("settle");
    let offset = number(&scroll_viewer, PROP_SCROLLVIEWER_VERTICALOFFSET);
    assert!((offset - end).abs() < 1.0, "scrolled to {offset} of {end}");

    click(&mut host, &last);
    assert_eq!(CLICKS.take(), 1, "Click of the last item");
    assert!(open_popups(&host).is_empty(), "the click closes the menu");
}

#[test]
fn a_long_menu_scrolls_with_the_wheel() {
    scroll_a_long_menu(|host, scroll_viewer, _| {
        let (x, y) = center(scroll_viewer);
        let mut mouse = host.mouse();
        mouse.move_to(host, x, y).expect("move");
        for _ in 0..30 {
            mouse.wheel(host, -120).expect("wheel");
            host.pump_frames(FRAMES).expect("settle");
        }
    });
}

/// Moves the mouse onto `part` of a bar that hides itself, as a person does: to the place where the
/// part rests, then a little further once the bar is there. The bar expands under the pointer, so
/// the centre is taken again.
fn move_onto_the_bar(host: &mut HeadlessHost, scroll_bar: &Element, part: &str) -> (f64, f64) {
    let part = Control::get_template_child(scroll_bar, part).expect("the part");
    let (x, y) = center(&part);
    for y in [y, y + 1.0] {
        host.mouse().move_to(host, x, y).expect("move");
        host.pump_frames(FRAMES).expect("settle");
    }
    center(&part)
}

#[test]
fn a_long_menu_scrolls_by_dragging_its_scroll_bar_that_hides_itself() {
    scroll_a_long_menu(|host, _, scroll_bar| {
        let (x, y) = move_onto_the_bar(host, scroll_bar, "VerticalThumb");
        host.mouse().drag(host, (x, y), (x, y + f64::from(WINDOW.1))).expect("drag");
    });
}

#[test]
fn a_long_menu_scrolls_by_holding_the_arrow_of_its_scroll_bar_that_hides_itself() {
    scroll_a_long_menu(|host, _, scroll_bar| {
        let (x, y) = move_onto_the_bar(host, scroll_bar, "VerticalSmallIncrease");
        let mut mouse = host.mouse();
        mouse.press(host, x, y).expect("press");
        // The arrow repeats while it is held.
        host.pump_frames(600).expect("hold");
        mouse.release(host).expect("release");
    });
}

// The two tests below use the system setting "Always show scrollbars", where the bar does not
// wait for the ScrollViewer to show it.

#[test]
fn a_long_menu_scrolls_by_dragging_its_scroll_bar() {
    ScrollBar::set_auto_hide_scroll_bars(false);
    scroll_a_long_menu(|host, _, scroll_bar| {
        let thumb = Control::get_template_child(scroll_bar, "VerticalThumb").expect("the thumb");
        let (x, y) = center(&thumb);
        let mut mouse = host.mouse();
        mouse.move_to(host, x, y).expect("move");
        host.pump_frames(FRAMES).expect("settle");
        mouse.drag(host, (x, y), (x, y + f64::from(WINDOW.1))).expect("drag");
    });
}

#[test]
fn a_long_menu_scrolls_by_holding_the_arrow_of_its_scroll_bar() {
    ScrollBar::set_auto_hide_scroll_bars(false);
    scroll_a_long_menu(|host, _, scroll_bar| {
        let arrow = Control::get_template_child(scroll_bar, "VerticalSmallIncrease").expect("arrow");
        let (x, y) = center(&arrow);
        let mut mouse = host.mouse();
        mouse.move_to(host, x, y).expect("move");
        host.pump_frames(FRAMES).expect("settle");
        mouse.press(host, x, y).expect("press");
        // The arrow repeats while it is held.
        host.pump_frames(600).expect("hold");
        mouse.release(host).expect("release");
    });
}
