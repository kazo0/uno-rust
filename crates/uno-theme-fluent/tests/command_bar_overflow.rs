//! The overflow menu of CommandBar under the Fluent template (CTRL-02; quick plan 261227-f73).
//! Every step is a pointer event sent through the host and its hit test, and pixels say whether
//! the menu is drawn.
//!
//! The upstream-named tests of the last sections keep the steps of `CommandBarIntegrationTests.cs`
//! (uno@2644c82a6f src/Uno.UI.RuntimeTests/IntegrationTests/dxaml/controls/commandbar), which has
//! no inventory, and of the file below.
//!
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_CommandBar.cs
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/CommandBar_Partial.cpp:1247-1396,1536-1549,2181-2435,2554-2688
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AppBar_Partial.cpp:790-803,1354-1457

mod support;

use std::cell::Cell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::commands::{CommandBar, CommandBarTemplateSettings};
use uno_element::{
    ContentControl, Control, DependencyObjectCollection, EventIndex, FocusState, FrameworkElement, Popup, RoutedEventArgs, UIElement, VisualState,
    VisualStateGroup, VisualStateManager, VisualTreeHelper,
};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_MAXHEIGHT, PROP_FRAMEWORKELEMENT_MAXWIDTH,
    PROP_FRAMEWORKELEMENT_MINWIDTH, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_GRID_BORDERTHICKNESS,
    PROP_APPBARBUTTON_LABEL, PROP_APPBARTOGGLEBUTTON_LABEL, PROP_UIELEMENT_VISIBILITY, TYPE_APPBARBUTTON,
    TYPE_APPBARTOGGLEBUTTON,
};
use uno_props::{DependencyObject, StructValue, Value};
use uno_types::Thickness;

type Element = Strong<DependencyObject>;

const NAMESPACES: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;
const WINDOW: (f32, f32) = (800.0, 500.0);
/// Enough frames for every opening and closing transition.
const FRAMES: u32 = 60;
const VK_SPACE: u32 = 32;

// ---- helpers ----

/// A page with a CommandBar "Bar" that has one primary command and the secondary commands
/// "First", "Second" and "Third".
fn page_with(attributes: &str, window: (f32, f32)) -> (HeadlessHost, Element) {
    support::load_page(
        &format!(
            r#"<Page {NAMESPACES}><Grid x:Name="Root"><CommandBar x:Name="Bar" {attributes}>
    <AppBarButton x:Name="Primary" Label="Primary" /><CommandBar.SecondaryCommands>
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
    let frame = host.pixels();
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
        assert!(host.pixels() == closed, "{device:?}, {attempt} open: the closed page is back");
    }
}

fn assert_below(menu: Bounds, bar: Bounds) {
    assert_close(menu.top, bar.bottom, "the top of the menu is the bottom of the open bar");
    assert_close(menu.right, bar.right, "the right edges of menu and bar");
    assert!(menu.top >= bar.bottom, "the menu {menu:?} lies on the bar {bar:?}");
}

/// The menu is aligned with the end of the bar, which is its left edge here.
#[test]
fn the_menu_opens_below_a_right_to_left_bar() {
    for device in DEVICES {
        open_look_and_choose(
            page_with(r#"VerticalAlignment="Center" FlowDirection="RightToLeft""#, WINDOW),
            WINDOW,
            device,
            |menu, bar| {
                assert_close(menu.top, bar.bottom, "the top of the menu is the bottom of the open bar");
                assert_close(menu.left, bar.left, "the left edges of menu and bar");
            },
        );
    }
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
        let root = bounds(&part(&bar, "OverflowContentRoot")).top;
        // The menu itself comes out from under the bar.
        assert!(menu(&bar).top <= root, "{} in {root}", menu(&bar).top);
        tops.push(root);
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

// ---- direction, size and edges ----

fn number(element: &Element, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        other => panic!("no number: {other:?}"),
    }
}

/// The name of the current state of the group `group` in the template of `control`.
fn state(control: &Element, group: &str) -> Option<String> {
    let root = Control::template_root(control).expect("template root");
    VisualStateManager::visual_state_groups(&root)
        .iter()
        .find(|item| VisualStateGroup::name(item).as_deref() == Some(group))
        .and_then(|item| VisualStateGroup::current_state(item))
        .and_then(|state| VisualState::name(&state))
}

/// `OpenCommandBar(cmdBar, OpenMethod.Programmatic)` and the wait for idle.
fn set_open(host: &mut HeadlessHost, bar: &Element, open: bool) {
    CommandBar::set_is_open(bar, open).expect("IsOpen");
    host.pump_frames(FRAMES).expect("settle");
}

/// A page with the one CommandBar `bar`, whose secondary commands are `commands`.
fn page_of(grid: &str, bar: &str, commands: &str, window: (f32, f32)) -> (HeadlessHost, Element) {
    let (host, page) = support::load_page(
        &format!(
            r#"<Page {NAMESPACES}><Grid {grid}><CommandBar x:Name="Bar" {bar}>
    <CommandBar.SecondaryCommands>{commands}</CommandBar.SecondaryCommands></CommandBar></Grid></Page>"#
        ),
        window,
    );
    let bar = named(&page, "Bar");
    (host, bar)
}

fn assert_above(menu: Bounds, bar: Bounds) {
    assert_close(menu.bottom, bar.top, "the bottom of the menu is the top of the open bar");
    assert_close(menu.right, bar.right, "the right edges of menu and bar");
    assert!(menu.bottom <= bar.top, "the menu {menu:?} lies on the bar {bar:?}");
}

/// The size of the menu is known on the first open already.
#[test]
fn a_bar_at_the_bottom_edge_opens_up() {
    for device in DEVICES {
        open_look_and_choose(page_with(r#"VerticalAlignment="Bottom""#, WINDOW), WINDOW, device, assert_above);
    }
}

/// The bar has its open height (64) when it chooses the direction, not the closed height (48): the
/// menu with its padding part (109 + 64) fits below neither.
#[test]
fn the_direction_counts_the_open_height_of_the_bar() {
    for (top, is_up) in [(260.0, false), (280.0, true)] {
        let (mut host, page) =
            page_with(&format!(r#"VerticalAlignment="Top" Margin="0,{top},0,0""#), WINDOW);
        let bar = named(&page, "Bar");
        for attempt in ["first", "second"] {
            set_open(&mut host, &bar, true);
            let height = content(&bar).bottom - content(&bar).top
                + UIElement::render_size(&part(&bar, "OverflowContentRoot")).height as f64;
            assert_eq!(top + height > 500.0, is_up, "{attempt}: a height of {height}");
            assert!(top + height - 32.0 <= 500.0, "{attempt}: fits with the closed height");
            let place = if is_up { assert_above } else { assert_below };
            place(menu(&bar), content(&bar));
            set_open(&mut host, &bar, false);
        }
    }
}

/// The height of the open bar changes with its commands. The menu stays at its edge
/// (`UpdateTemplateSettings` skips the storyboard of the current state to its end again).
#[test]
fn the_open_menu_follows_the_height_of_the_bar() {
    let (mut host, page) = page();
    let bar = named(&page, "Bar");
    set_open(&mut host, &bar, true);
    let before = menu(&bar);
    let height = PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT);
    named(&page, "Primary").set_value(height, Value::F64(100.0)).expect("Height");
    host.pump_frames(FRAMES).expect("settle");
    assert!(content(&bar).bottom > before.top, "the bar is higher");
    assert_below(menu(&bar), content(&bar));
}

/// `IsOpen="True"` in markup.
#[test]
fn a_bar_that_is_loaded_open_has_its_menu_below() {
    let (mut host, page) = page_with(r#"VerticalAlignment="Center" IsOpen="True""#, WINDOW);
    host.pump_frames(FRAMES).expect("settle");
    let bar = named(&page, "Bar");
    assert_below(menu(&bar), content(&bar));
}

/// `CalculateOverflowContentHorizontalOffset`: right edge, else left edge, else the window.
#[test]
fn a_menu_wider_than_its_bar_stays_in_the_window() {
    // (margin of the bar, its width, the width of the command, the left edge of the menu), and the
    // menu has a border of 1 px.
    for (margin, width, command, left) in
        [(300.0, 100.0, 200.0, 198.0), (10.0, 100.0, 200.0, 10.0), (150.0, 200.0, 400.0, 0.0)]
    {
        let (mut host, bar) = page_of(
            "",
            &format!(r#"HorizontalAlignment="Left" VerticalAlignment="Top" Width="{width}" Margin="{margin},0,0,0""#),
            &format!(r#"<AppBarButton Label="menu item" Width="{command}" />"#),
            (500.0, 400.0),
        );
        set_open(&mut host, &bar, true);
        let place = menu(&bar);
        assert_close(place.left, left, "the left edge of the menu");
        assert!(place.width() >= command, "{place:?}");
        if left > 0.0 {
            assert!(place.right <= 500.0, "{place:?}");
        }
    }
}

/// The menu is wider, and its commands are higher, after a tap (`UpdateInputDeviceTypeUsedToOpen`).
#[test]
fn the_menu_has_the_size_for_the_device_that_opened_it() {
    let check = |host: &mut HeadlessHost, bar: &Element, page: &Element, touch: bool, what: &str| {
        host.pump_frames(FRAMES).expect("settle");
        assert!(CommandBar::is_open(bar), "{what}");
        let settings = CommandBar::command_bar_template_settings(bar).expect("settings");
        let width = CommandBarTemplateSettings::overflow_content_min_width(&settings);
        assert_eq!(width, if touch { 240.0 } else { 160.0 }, "{what}");
        assert_close(menu(bar).width(), width, what);
        let first = named(page, "First");
        let expected = if touch { "TouchInputMode" } else { "InputModeDefault" };
        assert_eq!(state(&first, "InputModeStates").as_deref(), Some(expected), "{what}");
        // A command takes no focus from a pointer (`AllowFocusOnInteraction="False"`).
        let expected = if what == "key" { FocusState::Keyboard } else { FocusState::Unfocused };
        assert_eq!(UIElement::focus_state(&first), expected, "{what}");
        set_open(host, bar, false);
    };
    let (mut host, page) = page();
    let bar = named(&page, "Bar");
    for _ in 0..2 {
        open(&mut host, Device::Finger, &bar);
        check(&mut host, &bar, &page, true, "tap");
        open(&mut host, Device::Mouse, &bar);
        check(&mut host, &bar, &page, false, "click");
        assert!(UIElement::focus(&part(&bar, "MoreButton"), FocusState::Keyboard));
        host.keyboard().press_key(&mut host, VK_SPACE).expect("Space");
        check(&mut host, &bar, &page, false, "key");
    }
}

// ---- ports of CommandBarIntegrationTests.cs ----

/// `ValidateOverflowPlacementWorker`.
fn validate_overflow_placement_worker(up: bool, left: bool, is_rtl: bool) {
    let what = format!("up {up}, left {left}, right-to-left {is_rtl}");
    let (mut host, bar) = page_of(
        if is_rtl { r#"FlowDirection="RightToLeft""# } else { "" },
        &format!(
            r#"Width="150" VerticalAlignment="{}" HorizontalAlignment="{}""#,
            if up { "Bottom" } else { "Top" },
            if left { "Left" } else { "Right" },
        ),
        r#"<AppBarButton Label="menu item" Width="200" />"#,
        WINDOW,
    );
    set_open(&mut host, &bar, true);
    let root = part(&bar, "OverflowContentRoot");
    let overflow = bounds_in(&root, Some(&bar));
    if up {
        assert!(overflow.top < 0.0, "{what}: {overflow:?}");
    } else {
        assert!(overflow.top > 0.0, "{what}: {overflow:?}");
    }
    if left {
        assert_close(overflow.left, 0.0, &what);
    } else {
        assert_close(overflow.right, f64::from(UIElement::render_size(&bar).width), &what);
    }
    // Not in the upstream test: the menu lies in the window.
    let place = menu(&bar);
    assert!(place.left >= 0.0 && place.right <= f64::from(WINDOW.0), "{what}: {place:?}");
}

#[test]
fn validate_overflow_placement() {
    for is_rtl in [false, true] {
        for (up, left) in [(true, false), (true, true), (false, false), (false, true)] {
            validate_overflow_placement_worker(up, left, is_rtl);
        }
    }
}

#[test]
fn validate_overflow_snaps_to_window_width() {
    let (mut host, bar) = page_of("", r#"IsOpen="True""#, r#"<AppBarButton Label="menu item" />"#, (400.0, 600.0));
    host.pump_frames(FRAMES).expect("settle");
    let root = part(&bar, "OverflowContentRoot");
    assert_eq!(number(&root, PROP_FRAMEWORKELEMENT_MINWIDTH), 400.0);
    assert_eq!(UIElement::render_size(&root).width, 400.0);
}

/// Upstream adds the height of the padding part as a number. It is the height of the open bar.
#[test]
fn validate_overflow_max_height() {
    let commands = r#"<AppBarButton Label="menu item" />"#.repeat(50);
    let (mut host, bar) = page_of("", r#"IsOpen="True" VerticalAlignment="Top""#, &commands, (500.0, 600.0));
    host.pump_frames(FRAMES).expect("settle");
    let root = part(&bar, "OverflowContentRoot");
    let padding = f64::from(UIElement::render_size(&part(&bar, "WindowedPopupPadding")).height);
    assert_eq!(padding, content(&bar).bottom - content(&bar).top);
    assert_eq!(number(&root, PROP_FRAMEWORKELEMENT_MAXHEIGHT), 300.0 + padding);
    assert_eq!(f64::from(UIElement::render_size(&root).height), 300.0 + padding);
    // The drawn menu has half the height of the window.
    assert_close(menu(&bar).bottom - menu(&bar).top, 300.0, "the menu");
}

#[test]
fn validate_visual_state_for_full_width_menu() {
    let (mut host, bar) = page_of(
        "",
        r#"VerticalAlignment="Bottom""#,
        r#"<AppBarButton Label="Item 1" /><AppBarToggleButton Label="Item 2" />"#,
        (300.0, 600.0),
    );
    for (alignment, name, border) in [
        (2, "FullWidthOpenUp", Thickness { left: 0.0, top: 1.0, right: 0.0, bottom: 0.0 }),
        (0, "FullWidthOpenDown", Thickness { left: 0.0, top: 0.0, right: 0.0, bottom: 1.0 }),
    ] {
        bar.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT), Value::Enum(alignment)).expect("alignment");
        host.pump_frames(1).expect("frame");
        set_open(&mut host, &bar, true);
        let root = part(&bar, "OverflowContentRoot");
        assert_eq!(UIElement::render_size(&root).width, 300.0, "{name}");
        assert_eq!(number(&root, PROP_FRAMEWORKELEMENT_MAXWIDTH), 300.0, "{name}");
        assert_eq!(number(&root, PROP_FRAMEWORKELEMENT_MINWIDTH), 300.0, "{name}");
        let presenter = part(&bar, "SecondaryItemsControl");
        assert_eq!(UIElement::render_size(&presenter).width, 300.0, "{name}");
        let presenter_root = Control::template_root(&presenter).expect("LayoutRoot");
        assert_eq!(
            presenter_root.get_value(PropertyIndex(PROP_GRID_BORDERTHICKNESS)),
            Value::Struct(StructValue::Thickness(border)),
            "{name}"
        );
        assert_eq!(state(&presenter, "DisplayModeStates").as_deref(), Some(name));
        set_open(&mut host, &bar, false);
    }
}

/// `ValidateInlineCommandBarOpenDirection` for Top, Center and Bottom. The simulated app page of
/// upstream is so low that the centred bar opens up. By `GetShouldOpenUp` it does when the height
/// of the open bar and of the menu with its padding part does not fit below the top of the bar:
/// both window heights are tested here.
#[test]
fn validate_command_bar_opens_inside_layout_bounds() {
    for (alignment, height, is_up) in
        [("Top", 500.0, false), ("Center", 300.0, true), ("Center", 700.0, false), ("Bottom", 500.0, true)]
    {
        let (mut host, page) = support::load_page(
            &format!(
                r#"<Page {NAMESPACES}><Grid><CommandBar x:Name="Bar" VerticalAlignment="{alignment}">
    <AppBarButton /><CommandBar.SecondaryCommands><AppBarButton /><AppBarButton />
    </CommandBar.SecondaryCommands></CommandBar></Grid></Page>"#
            ),
            (800.0, height),
        );
        let bar = named(&page, "Bar");
        set_open(&mut host, &bar, true);
        let root = bounds(&part(&bar, "OverflowContentRoot"));
        let needed = content(&bar).bottom - content(&bar).top + root.bottom - root.top;
        assert_eq!(bounds(&bar).top + needed > f64::from(height), is_up, "{alignment} in {height}");
        assert_eq!(menu(&bar).top < bounds(&bar).top, is_up, "{alignment} in {height}");
    }
}

#[test]
fn does_not_show_menu_if_secondary_elements_are_collapsed() {
    let (mut host, bar) = page_of(
        "",
        "",
        r#"<AppBarButton Visibility="Collapsed" /><AppBarSeparator Visibility="Collapsed" />
        <AppBarToggleButton Visibility="Collapsed" />"#,
        WINDOW,
    );
    set_open(&mut host, &bar, true);
    let root = part(&bar, "OverflowContentRoot");
    assert_eq!(root.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(1));
}

/// The type and the label of each command in `commands`.
fn labels(commands: &Element) -> Vec<(u32, String)> {
    let size = DependencyObjectCollection::size(commands);
    let commands = (0..size).map(|index| match DependencyObjectCollection::get_at(commands, index) {
        Ok(Value::Object(command)) => command,
        other => panic!("command {index}: {other:?}"),
    });
    commands
        .map(|command| {
            let label = match command.type_index().0 {
                TYPE_APPBARBUTTON => PROP_APPBARBUTTON_LABEL,
                TYPE_APPBARTOGGLEBUTTON => PROP_APPBARTOGGLEBUTTON_LABEL,
                other => panic!("a command of type {other}"),
            };
            let Value::Str(text) = command.get_value(PropertyIndex(label)) else { panic!("no label") };
            (command.type_index().0, text.to_string())
        })
        .collect()
}

/// The parser half of the upstream test (385-416). The other half needs no XAML.
#[test]
fn can_add_to_and_remove_from_command_collections() {
    let bar = support::load(&format!(
        r#"<CommandBar {NAMESPACES}>
            <AppBarToggleButton Label="btn1"/>
            <AppBarButton Label="btn2"/>
            <CommandBar.SecondaryCommands>
                <AppBarToggleButton Label="btn3"/>
                <AppBarButton Label="btn4"/>
            </CommandBar.SecondaryCommands>
        </CommandBar>"#
    ));
    let (toggle, button) = (TYPE_APPBARTOGGLEBUTTON, TYPE_APPBARBUTTON);
    let primary = labels(&CommandBar::primary_commands(&bar));
    assert_eq!(primary, [(toggle, "btn1".to_owned()), (button, "btn2".to_owned())]);
    let secondary = labels(&CommandBar::secondary_commands(&bar));
    assert_eq!(secondary, [(toggle, "btn3".to_owned()), (button, "btn4".to_owned())]);
}

/// Not in the upstream tests.
#[test]
fn one_direct_child_is_a_primary_command_and_not_the_content() {
    let (_host, page) = page();
    let bar = named(&page, "Bar");
    let primary = labels(&CommandBar::primary_commands(&bar));
    assert_eq!(primary, [(TYPE_APPBARBUTTON, "Primary".to_owned())]);
    assert_eq!(ContentControl::content(&bar), Value::Null);
}

// ---- ports of Given_CommandBar.cs ----

/// The SUT of both tests: a bar with one secondary command that is itself the window content. The
/// window is higher than it is wide, so that the point of `click_outside` lies in it.
fn bar_as_content() -> (HeadlessHost, Element) {
    support::load_page(
        &format!(
            r#"<CommandBar {NAMESPACES}><CommandBar.SecondaryCommands>
    <AppBarButton x:Name="SecondaryButton" Label="secondary" />
    </CommandBar.SecondaryCommands></CommandBar>"#
        ),
        (800.0, 1000.0),
    )
}

/// The number of open popups, and how many of them hold the menu. Upstream expects one popup. This
/// port opens a transparent popup for the light dismiss below the menu, and `GetOpenPopups` lists
/// it too (tracking/deviations/08-13-command-bar.md, item 4).
fn open_popups(bar: &Element) -> (usize, usize) {
    let root = part(bar, "OverflowContentRoot");
    let popups =
        VisualTreeHelper::get_open_popups_for_xaml_root(&UIElement::xaml_root(bar).expect("XamlRoot"));
    let menus = popups.iter().filter(|popup| Popup::child(popup).is_some_and(|child| child.ptr_eq(&root)));
    (popups.len(), menus.count())
}

/// The press of both tests outside the menu. Upstream passes `Bottom + 10` as x and the horizontal
/// centre as y, which is outside too.
fn click_outside(host: &mut HeadlessHost, bar: &Element) {
    let button = bounds(&named(bar, "SecondaryButton"));
    let point = (button.bottom + 10.0, button.center().0);
    let place = menu(bar);
    assert!(point.0 < place.left && point.1 > place.bottom && point.1 < 1000.0, "{point:?} {place:?}");
    press(host, Device::Finger, point);
    assert_eq!(open_popups(bar), (0, 0));
    assert!(!CommandBar::is_open(bar));
}

#[test]
fn when_popup_open_then_click_outside() {
    let (mut host, bar) = bar_as_content();
    open(&mut host, Device::Finger, &bar);
    assert_eq!(open_popups(&bar).1, 1);
    click_outside(&mut host, &bar);
}

#[test]
fn when_load_unload_command_bar_is_open_resets_on_reload() {
    let (mut host, bar) = bar_as_content();
    open(&mut host, Device::Finger, &bar);
    assert_eq!(open_popups(&bar).1, 1);
    let first = menu(&bar);
    click_outside(&mut host, &bar);

    host.set_content(support::load(&format!("<Grid {NAMESPACES} />"))).expect("unload");
    host.run_until_idle().expect("settle");
    host.set_content(bar.clone()).expect("reload");
    host.run_until_idle().expect("settle");
    assert!(!CommandBar::is_open(&bar));

    open(&mut host, Device::Finger, &bar);
    assert_eq!(open_popups(&bar).1, 1);
    // Not in the upstream test: the menu is in the same place as before, and it is drawn.
    assert_eq!(menu(&bar), first);
    assert_below(menu(&bar), content(&bar));
    assert!(is_drawn(&crop(&host, (800.0, 1000.0), bounds(&named(&bar, "SecondaryButton")))));
}
