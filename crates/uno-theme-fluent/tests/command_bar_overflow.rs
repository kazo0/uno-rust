//! The overflow menu of CommandBar under the Fluent template (CTRL-02; quick plan 261227-f73).
//! Every step is a pointer event sent through the host and its hit test, and pixels say whether
//! the menu is drawn.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/CommandBar_Partial.cpp:2181-2435,2606-2688
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AppBar_Partial.cpp:790-803,1354-1377

mod support;

use std::cell::Cell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::commands::CommandBar;
use uno_element::{Control, EventIndex, FrameworkElement, RoutedEventArgs, UIElement};
use uno_host_headless::HeadlessHost;
use uno_meta::tables::EVENT_BUTTONBASE_CLICK;
use uno_props::DependencyObject;

type Element = Strong<DependencyObject>;

const NAMESPACES: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;
const WINDOW: (f32, f32) = (800.0, 500.0);
/// Enough frames for every opening and closing transition.
const FRAMES: u32 = 60;

// ---- helpers ----

/// A page with a CommandBar "Bar" that has one primary command and the secondary commands
/// "First", "Second" and "Third".
fn page_with(attributes: &str, window: (f32, f32)) -> (HeadlessHost, Element) {
    support::load_page(
        &format!(
            r#"<Page {NAMESPACES}><Grid x:Name="Root"><CommandBar x:Name="Bar" {attributes}>
    <AppBarButton Label="Primary" /><CommandBar.SecondaryCommands>
    <AppBarButton x:Name="First" Label="First" /><AppBarButton x:Name="Second" Label="Second" />
    <AppBarButton x:Name="Third" Label="Third" /></CommandBar.SecondaryCommands>
    </CommandBar></Grid></Page>"#
        ),
        window,
    )
}

fn page() -> (HeadlessHost, Element) {
    page_with(r#"VerticalAlignment="Center""#, WINDOW)
}

fn named(page: &Element, name: &str) -> Element {
    FrameworkElement::find_name(page, name).unwrap_or_else(|| panic!("no {name}"))
}

fn part(control: &Element, name: &str) -> Element {
    Control::get_template_child(control, name).unwrap_or_else(|| panic!("no part {name}"))
}

/// A rectangle in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bounds {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Bounds {
    fn center(&self) -> (f64, f64) {
        ((self.left + self.right) / 2.0, (self.top + self.bottom) / 2.0)
    }

    fn width(&self) -> f64 {
        self.right - self.left
    }
}

/// The bounds of `element` relative to `other`, or in the window.
fn bounds_in(element: &Element, other: Option<&Element>) -> Bounds {
    let matrix = UIElement::transform_to_visual(element, other);
    let size = UIElement::render_size(element);
    let (x, y) = (matrix.offset_x, matrix.offset_y);
    let (far_x, far_y) =
        (x + matrix.m11 * f64::from(size.width), y + matrix.m22 * f64::from(size.height));
    Bounds { left: x.min(far_x), top: y.min(far_y), right: x.max(far_x), bottom: y.max(far_y) }
}

fn bounds(element: &Element) -> Bounds {
    bounds_in(element, None)
}

/// The drawn part of the menu. `OverflowContentRoot` also holds the transparent padding part.
fn menu(bar: &Element) -> Bounds {
    bounds(&part(bar, "SecondaryItemsControl"))
}

fn content(bar: &Element) -> Bounds {
    bounds(&part(bar, "ContentRoot"))
}

fn assert_close(actual: f64, expected: f64, what: &str) {
    assert!((actual - expected).abs() <= 1.0, "{what}: {actual}, expected {expected}");
}

#[derive(Clone, Copy, Debug)]
enum Device {
    Mouse,
    Finger,
}

const DEVICES: [Device; 2] = [Device::Mouse, Device::Finger];

/// Clicks or taps at the point, and waits until every transition has ended.
fn press(host: &mut HeadlessHost, device: Device, (x, y): (f64, f64)) {
    match device {
        Device::Mouse => {
            let mut mouse = host.mouse();
            mouse.move_to(host, x, y).expect("move");
            host.pump_frames(1).expect("frame");
            mouse.tap(host, x, y).expect("click");
        }
        Device::Finger => {
            host.finger().tap(host, x, y).expect("tap");
        }
    }
    host.pump_frames(FRAMES).expect("settle");
}

/// Moves the mouse where it changes no pixel that a test compares.
fn park_the_mouse(host: &mut HeadlessHost) {
    host.mouse().move_to(host, 1.0, 1.0).expect("move");
    host.pump_frames(FRAMES).expect("settle");
}

/// Presses "..." and expects an open bar.
fn open(host: &mut HeadlessHost, device: Device, bar: &Element) {
    let more = bounds(&part(bar, "MoreButton")).center();
    press(host, device, more);
    assert!(CommandBar::is_open(bar), "{device:?}: the More button opens the bar");
}

/// The window pixels inside `area`.
fn crop(host: &HeadlessHost, window: (f32, f32), area: Bounds) -> Vec<[u8; 4]> {
    crop_of(&host.pixels(), window, area)
}

fn crop_of(frame: &[u8], window: (f32, f32), area: Bounds) -> Vec<[u8; 4]> {
    let width = window.0 as usize;
    let clamp = |value: f64, max: f32| value.round().clamp(0.0, f64::from(max)) as usize;
    let columns = clamp(area.left, window.0)..clamp(area.right, window.0);
    (clamp(area.top, window.1)..clamp(area.bottom, window.1))
        .flat_map(|y| columns.clone().map(move |x| (y * width + x) * 4))
        .map(|i| frame[i..i + 4].try_into().expect("pixel"))
        .collect()
}

/// More than one colour, as a text on its background has.
fn is_drawn(pixels: &[[u8; 4]]) -> bool {
    pixels.iter().any(|pixel| *pixel != pixels[0])
}

thread_local! {
    static CLICKS: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn count_click(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    CLICKS.set(CLICKS.get() + 1);
}

fn count_clicks(button: &Element) {
    let event = EventIndex(EVENT_BUTTONBASE_CLICK);
    UIElement::add_handler(button, event, count_click, std::ptr::null_mut(), None, false);
}

// ---- open, look, choose ----

/// Opens the bar twice with `device`. `check_place` gets the bounds of the menu and of the open
/// bar. The menu must be drawn there, and its first command must work.
fn open_look_and_choose(
    (mut host, page): (HeadlessHost, Element),
    window: (f32, f32),
    device: Device,
    check_place: fn(Bounds, Bounds),
) {
    let bar = named(&page, "Bar");
    let first = named(&page, "First");
    count_clicks(&first);
    park_the_mouse(&mut host);
    let closed = host.pixels();
    let mut last = None;
    for attempt in ["first", "second"] {
        open(&mut host, device, &bar);
        let place = menu(&bar);
        check_place(place, content(&bar));
        if let Some(last) = last.replace(place) {
            assert_eq!(place, last, "the second open gives the same place");
        }

        let is = crop(&host, window, place);
        assert!(is_drawn(&is), "{device:?}, {attempt} open: the menu is one flat colour");
        let label = bounds(&part(&first, "OverflowTextLabel"));
        assert!(is_drawn(&crop(&host, window, label)), "{device:?}, {attempt} open: no label");
        // The rest of the menu differs from the page as well (its corners are round).
        let width = window.0 as usize;
        let changed = is.iter().enumerate().filter(|(i, pixel)| {
            let columns = place.width().round() as usize;
            let (x, y) = (place.left.round() as usize + i % columns, place.top.round() as usize + i / columns);
            let at = (y * width + x) * 4;
            closed[at..at + 4] != pixel[..]
        });
        let changed = changed.count();
        assert!(changed * 10 > is.len() * 9, "{device:?}: {changed} of {} pixels changed", is.len());

        let target = bounds(&first).center();
        press(&mut host, device, target);
        assert_eq!(CLICKS.take(), 1, "{device:?}, {attempt} open: Click of the command");
        assert!(!CommandBar::is_open(&bar), "{device:?}, {attempt} open: the command closes the bar");
        park_the_mouse(&mut host);
        let after = crop(&host, window, place);
        assert!(after == crop_of(&closed, window, place), "{device:?}, {attempt} open: the menu is gone");
    }
}

fn assert_below(menu: Bounds, bar: Bounds) {
    assert_close(menu.top, bar.bottom, "the top of the menu is the bottom of the open bar");
    assert_close(menu.right, bar.right, "the right edges of menu and bar");
    assert!(menu.top >= bar.bottom, "the menu {menu:?} lies on the bar {bar:?}");
}

/// Defect 1 of 11-VERIFICATION.md with its own steps.
#[test]
fn the_menu_opens_below_the_bar_and_its_command_works_by_mouse() {
    open_look_and_choose(page(), WINDOW, Device::Mouse, assert_below);
}

#[test]
fn the_menu_opens_below_the_bar_and_its_command_works_by_touch() {
    open_look_and_choose(page(), WINDOW, Device::Finger, assert_below);
}

/// The opening transition moves the menu from the edge of the closed bar to the edge of the open
/// bar (`OverflowContentRootTransform.Y` from 48 to `ContentHeight`).
#[test]
fn the_menu_slides_down_while_it_opens() {
    let (mut host, page) = page();
    let bar = named(&page, "Bar");
    CommandBar::set_is_open(&bar, true).expect("IsOpen");
    let mut tops = Vec::new();
    for _ in 0..FRAMES {
        host.pump_frames(1).expect("frame");
        tops.push(bounds(&part(&bar, "OverflowContentRoot")).top);
    }
    assert!(tops.is_sorted(), "the menu only moves down: {tops:?}");
    let distance = tops[tops.len() - 1] - tops[0];
    assert!(distance > 8.0 && distance <= 16.0, "from 48 to 64: {tops:?}");
    assert_below(menu(&bar), content(&bar));
}

/// The template makes the popup higher than the menu for windowed popups. That part is clipped
/// away, so a press there is a press outside.
#[test]
fn a_press_below_the_last_command_hits_no_command_and_closes_the_bar() {
    for device in DEVICES {
        let (mut host, page) = page();
        let bar = named(&page, "Bar");
        for name in ["First", "Second", "Third"] {
            count_clicks(&named(&page, name));
        }
        open(&mut host, device, &bar);
        let padding = bounds(&part(&bar, "WindowedPopupPadding"));
        let place = menu(&bar);
        assert!(padding.bottom - padding.top >= 48.0, "the padding part has a height: {padding:?}");
        assert_close(padding.top, place.bottom, "the padding part lies below the menu");
        press(&mut host, device, padding.center());
        assert_eq!(CLICKS.take(), 0, "{device:?}: no command is hit");
        assert!(!CommandBar::is_open(&bar), "{device:?}: the press closes the bar");
    }
}
