//! The context menu of TextBox, PasswordBox and TextBlock under the Fluent templates (CTRL-02;
//! quick plan 261227-vgp). Every step is an input event sent through the host and its hit test,
//! and pixels say whether the menu is drawn.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/CommandBarFlyout/TextCommandBarFlyout.cpp:148-812
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp:12527-12605

mod support;

use uno_base::Strong;
use uno_element::commands::AppBarButton;
use uno_element::text_editing::{PasswordBox, TextBox, text_selection};
use uno_element::{FlyoutBase, FocusManager, FrameworkElement, Popup, TextBlock, UIElement, VisualTreeHelper};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON,
};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_UIELEMENT_CONTEXTFLYOUT, TYPE_APPBARBUTTON, TYPE_TEXTBLOCK, TYPE_TEXTBOX,
};
use uno_props::{DependencyObject, StructValue, Value};
use uno_types::SizeF;

type Element = Strong<DependencyObject>;

const NAMESPACES: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;
const WINDOW: (f32, f32) = (800.0, 500.0);
/// Enough frames for every opening and closing transition.
const FRAMES: u32 = 60;

const TEXT_BOX: &str = r#"TextBox x:Name="Target" Text="Hello world""#;
const PASSWORD_BOX: &str = r#"PasswordBox x:Name="Target" Password="secret""#;
const TEXT_BLOCK: &str = r#"TextBlock x:Name="Target" Text="Hello world" IsTextSelectionEnabled="True""#;

// ---- helpers ----

/// A page with one text control, 200 wide and in the middle of the window.
fn page(control: &str) -> (HeadlessHost, Element) {
    page_with(control, r#"HorizontalAlignment="Center" VerticalAlignment="Center""#, "")
}

fn page_with(control: &str, place: &str, root: &str) -> (HeadlessHost, Element) {
    let (host, page) = support::load_page(
        &format!(
            r#"<Page {NAMESPACES}><Grid {root} Background="{{ThemeResource SolidBackgroundFillColorBaseBrush}}">
    <{control} Width="200" {place} /></Grid></Page>"#
        ),
        WINDOW,
    );
    let target = FrameworkElement::find_name(&page, "Target").expect("Target");
    (host, target)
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

    /// Whether `other` lies in this rectangle, but for the rounding of the layout.
    fn contains(&self, other: Bounds) -> bool {
        self.left <= other.left + 0.5
            && self.top <= other.top + 0.5
            && self.right >= other.right - 0.5
            && self.bottom >= other.bottom - 0.5
    }
}

fn bounds(element: &Element) -> Bounds {
    let matrix = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    let (x, y) = (matrix.offset_x, matrix.offset_y);
    let (far_x, far_y) = (x + matrix.m11 * f64::from(size.width), y + matrix.m22 * f64::from(size.height));
    Bounds { left: x.min(far_x), top: y.min(far_y), right: x.max(far_x), bottom: y.max(far_y) }
}

fn window() -> Bounds {
    Bounds { left: 0.0, top: 0.0, right: f64::from(WINDOW.0), bottom: f64::from(WINDOW.1) }
}

fn is_a(element: &DependencyObject, ty: u32) -> bool {
    is_assignable_from(TypeIndex(ty), element.type_index())
}

/// The elements of type `ty` below `element` that have a size, in tree order.
fn drawn(element: &Element, ty: u32) -> Vec<Element> {
    let mut found = Vec::new();
    for index in 0..VisualTreeHelper::get_children_count(element) {
        let Some(child) = VisualTreeHelper::get_child(element, index as i32) else { continue };
        let size = UIElement::render_size(&child);
        if size.width <= 0.0 || size.height <= 0.0 {
            continue;
        }
        if is_a(&child, ty) {
            found.push(child.clone());
        }
        found.extend(drawn(&child, ty));
    }
    found
}

fn popups(host: &HeadlessHost) -> Vec<Element> {
    VisualTreeHelper::get_open_popups(host.content_root())
}

/// The presenter of the one open menu.
fn menu(host: &HeadlessHost) -> Element {
    let popups = popups(host);
    assert_eq!(popups.len(), 1, "one menu is open");
    Popup::child(&popups[0]).expect("the presenter")
}

fn buttons(host: &HeadlessHost) -> Vec<Element> {
    drawn(&menu(host), TYPE_APPBARBUTTON)
}

fn labels(host: &HeadlessHost) -> Vec<String> {
    buttons(host).iter().map(|button| AppBarButton::label(button)).collect()
}

fn button(host: &HeadlessHost, label: &str) -> Element {
    buttons(host)
        .into_iter()
        .find(|button| AppBarButton::label(button) == label)
        .unwrap_or_else(|| panic!("no {label} in {:?}", labels(host)))
}

fn pointer(host: &mut HeadlessHost, kind: InputKind, at: (f64, f64), flags: u32) {
    let event = InputEvent::new(kind, 0).with_pointer(1, PointerDeviceKind::Mouse, at.0, at.1).with_flags(flags);
    host.input(&event).expect("input");
}

fn right_click_at(host: &mut HeadlessHost, at: (f64, f64)) {
    let hover = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    pointer(host, InputKind::PointerMove, at, hover);
    pointer(host, InputKind::PointerDown, at, hover | UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_RIGHT_BUTTON);
    pointer(host, InputKind::PointerUp, at, hover);
    host.pump_frames(FRAMES).expect("settle");
}

/// Right-clicks the middle of `target` and returns the point.
fn right_click(host: &mut HeadlessHost, target: &Element) -> (f64, f64) {
    let at = bounds(target).center();
    right_click_at(host, at);
    at
}

fn click(host: &mut HeadlessHost, element: &Element) {
    let (x, y) = bounds(element).center();
    let mut mouse = host.mouse();
    mouse.move_to(host, x, y).expect("move");
    host.pump_frames(1).expect("frame");
    mouse.tap(host, x, y).expect("click");
    host.pump_frames(FRAMES).expect("settle");
}

fn click_command(host: &mut HeadlessHost, label: &str) {
    let button = button(host, label);
    click(host, &button);
}

fn text_of(block: &Element) -> String {
    match TextBlock::text(block) {
        Value::Str(text) => text.to_string(),
        other => panic!("expected a text, got {other:?}"),
    }
}

fn select_all(target: &Element) {
    if is_a(target, TYPE_TEXTBOX) {
        TextBox::select_all(target);
    } else if is_a(target, TYPE_TEXTBLOCK) {
        text_selection::select_all(target);
    } else {
        PasswordBox::select_all(target);
    }
}

fn set_clipboard(text: &str) {
    let source = TextBox::create();
    TextBox::set_text(&source, text).expect("Text");
    TextBox::select_all(&source);
    assert_eq!(TextBox::copy_selection_to_clipboard(&source).as_deref(), Some(text));
}

fn clipboard() -> String {
    let sink = TextBox::create();
    TextBox::paste_from_clipboard(&sink);
    TextBox::text(&sink)
}

fn is_focused(element: &Element) -> bool {
    let root = UIElement::xaml_root(element).expect("XamlRoot");
    FocusManager::get_focused_element(&root).is_some_and(|focused| focused.ptr_eq(element))
}

// ---- the commands ----

#[test]
fn each_control_offers_its_commands_in_order() {
    let read_only = r#"TextBox x:Name="Target" Text="Hello world" IsReadOnly="True""#;
    for (control, selected, expected) in [
        (TEXT_BOX, true, &["Cut", "Copy", "Paste", "Select All"][..]),
        (TEXT_BOX, false, &["Paste", "Select All"]),
        (read_only, true, &["Copy", "Select All"]),
        (read_only, false, &["Select All"]),
        (PASSWORD_BOX, true, &["Paste", "Select All"]),
        (PASSWORD_BOX, false, &["Paste", "Select All"]),
        (TEXT_BLOCK, true, &["Copy", "Select All"]),
        (TEXT_BLOCK, false, &["Select All"]),
    ] {
        let (mut host, target) = page(control);
        set_clipboard("clip");
        if selected {
            select_all(&target);
        }
        right_click(&mut host, &target);
        assert_eq!(labels(&host), expected, "{control}, selected: {selected}");
    }
}

#[test]
fn a_text_block_without_selection_has_no_menu() {
    let (mut host, target) = page(r#"TextBlock x:Name="Target" Text="Hello world""#);
    right_click(&mut host, &target);
    assert!(popups(&host).is_empty());
}

// ---- drawn in full ----

#[test]
fn every_command_is_drawn_in_full() {
    for (control, rows) in [(TEXT_BOX, 4), (PASSWORD_BOX, 2), (TEXT_BLOCK, 2)] {
        let (mut host, target) = page(control);
        set_clipboard("clip");
        select_all(&target);
        right_click(&mut host, &target);
        let presenter = bounds(&menu(&host));
        assert!(window().contains(presenter), "{control}: {presenter:?}");
        let buttons = buttons(&host);
        assert_eq!(buttons.len(), rows, "{control}");
        let pixels = host.pixels();
        let pixel = |x: usize, y: usize| {
            let start = (y * WINDOW.0 as usize + x) * 4;
            <[u8; 4]>::try_from(&pixels[start..start + 4]).expect("a pixel")
        };
        for button in &buttons {
            let label = AppBarButton::label(button);
            let row = bounds(button);
            assert!(presenter.contains(row), "{control}, {label}: {row:?} in {presenter:?}");
            let texts = drawn(button, TYPE_TEXTBLOCK);
            let shortcut = match label.as_str() {
                "Cut" => "Ctrl+X",
                "Copy" => "Ctrl+C",
                "Paste" => "Ctrl+V",
                _ => "Ctrl+A",
            };
            let shown: Vec<String> = texts.iter().map(text_of).collect();
            assert!(shown.contains(&label) && shown.iter().any(|text| text == shortcut), "{control}: {shown:?}");
            for text in &texts {
                let place = bounds(text);
                let width = UIElement::render_size(text).width;
                UIElement::measure(text, SizeF { width: f32::INFINITY, height: f32::INFINITY });
                let Value::Struct(StructValue::Thickness(margin)) =
                    text.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN))
                else {
                    panic!("a Margin");
                };
                let wanted = f64::from(UIElement::desired_size(text).width) - margin.left - margin.right;
                let text = text_of(text);
                assert!(f64::from(width) + 0.5 >= wanted, "{label}, {text}: {width} of {wanted}");
                assert!(row.contains(place), "{label}, {text}: {place:?} in {row:?}");
                // The first pixel inside the button is the plain background of the row.
                let plain = pixel(row.right as usize - 8, row.top as usize + 6);
                let inked = (place.top as usize..place.bottom as usize)
                    .flat_map(|y| (place.left as usize..place.right as usize).map(move |x| (x, y)))
                    .filter(|&(x, y)| pixel(x, y) != plain)
                    .count();
                assert!(inked > 10, "{label}: {text} is drawn, {inked} pixels");
            }
        }
    }
}

// ---- where it opens ----

#[test]
fn the_menu_opens_with_its_corner_at_the_pointer() {
    for control in [TEXT_BOX, PASSWORD_BOX, TEXT_BLOCK] {
        let (mut host, target) = page(control);
        set_clipboard("clip");
        select_all(&target);
        let (x, y) = right_click(&mut host, &target);
        let menu = bounds(&menu(&host));
        assert!((menu.left - x).abs() <= 1.0 && (menu.top - y).abs() <= 1.0, "{control}: {menu:?}, ({x}, {y})");
    }
}

#[test]
fn the_menu_of_a_right_to_left_control_opens_to_the_left_of_the_pointer() {
    for control in [TEXT_BOX, PASSWORD_BOX, TEXT_BLOCK] {
        let place = r#"HorizontalAlignment="Center" VerticalAlignment="Center""#;
        let (mut host, target) = page_with(control, place, r#"FlowDirection="RightToLeft""#);
        set_clipboard("clip");
        select_all(&target);
        let (x, y) = right_click(&mut host, &target);
        let menu = bounds(&menu(&host));
        assert!((menu.right - x).abs() <= 1.0 && (menu.top - y).abs() <= 1.0, "{control}: {menu:?}, ({x}, {y})");
    }
}

#[test]
fn the_menu_stays_inside_the_window() {
    for control in [TEXT_BOX, PASSWORD_BOX, TEXT_BLOCK] {
        for direction in ["LeftToRight", "RightToLeft"] {
            for side in ["Left", "Right"] {
                let place = format!(r#"HorizontalAlignment="{side}" VerticalAlignment="Bottom""#);
                let (mut host, target) =
                    page_with(control, &place, &format!(r#"FlowDirection="{direction}""#));
                set_clipboard("clip");
                select_all(&target);
                let place = bounds(&target);
                for x in [place.left + 4.0, place.right - 4.0] {
                    right_click_at(&mut host, (x, place.center().1));
                    let menu = bounds(&menu(&host));
                    assert!(window().contains(menu), "{control} {direction} {side} {x}: {menu:?}");
                    host.keyboard().press_key(&mut host, 27).expect("Escape");
                    host.pump_frames(FRAMES).expect("settle");
                    assert!(popups(&host).is_empty(), "Escape closes the menu");
                }
            }
        }
    }
}

// ---- a click ----

#[test]
fn a_click_runs_the_command_once_and_closes_the_menu() {
    // The control, the command, and then the text, the selected text and the clipboard.
    for (control, command, text, selected, clip) in [
        (TEXT_BOX, "Cut", " world", "", "Hello"),
        (TEXT_BOX, "Copy", "Hello world", "Hello", "Hello"),
        (TEXT_BOX, "Paste", "clip world", "", "clip"),
        (TEXT_BOX, "Select All", "Hello world", "Hello world", "clip"),
    ] {
        let (mut host, target) = page(control);
        set_clipboard("clip");
        TextBox::select(&target, 0, 5).expect("Select");
        right_click(&mut host, &target);
        click_command(&mut host, command);
        assert!(popups(&host).is_empty(), "{command} closes the menu");
        assert_eq!(TextBox::text(&target), text, "{command}");
        assert_eq!(TextBox::selected_text(&target), selected, "{command}");
        assert_eq!(clipboard(), clip, "{command}");
        assert!(is_focused(&target), "{command}: the focus is back");
    }
    for (command, password, selection) in [("Paste", "secretclip", (10, 10)), ("Select All", "secret", (0, 6))] {
        let (mut host, target) = page(PASSWORD_BOX);
        set_clipboard("clip");
        PasswordBox::select(&target, 6, 0).expect("Select");
        right_click(&mut host, &target);
        click_command(&mut host, command);
        assert!(popups(&host).is_empty(), "{command} closes the menu");
        assert_eq!(PasswordBox::password(&target), password, "{command}");
        assert_eq!(PasswordBox::selection(&target), selection, "{command}");
        assert_eq!(clipboard(), "clip", "{command}");
        assert!(is_focused(&target), "{command}: the focus is back");
    }
    for (command, selected, clip) in [("Copy", "Hello", "Hello"), ("Select All", "Hello world", "clip")] {
        let (mut host, target) = page(TEXT_BLOCK);
        set_clipboard("clip");
        text_selection::select(&target, 0, 5);
        right_click(&mut host, &target);
        click_command(&mut host, command);
        assert!(popups(&host).is_empty(), "{command} closes the menu");
        assert_eq!(text_selection::selected_text(&target), selected, "{command}");
        assert_eq!(clipboard(), clip, "{command}");
        assert!(is_focused(&target), "{command}: the focus is back");
    }
}

/// T-vgp-01: no way to a command copies a password.
#[test]
fn a_password_is_never_offered_for_copying() {
    use uno_element::text_editing::TextCommandBarFlyout;
    use uno_element::text_editing::text_command_bar_flyout::TextControlButton;
    let (mut host, target) = page(PASSWORD_BOX);
    set_clipboard("clip");
    PasswordBox::select_all(&target);
    right_click(&mut host, &target);
    assert_eq!(labels(&host), ["Paste", "Select All"]);
    let Value::Object(flyout) = target.get_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT)) else {
        panic!("a ContextFlyout");
    };
    for command in [TextControlButton::Cut, TextControlButton::Copy] {
        TextCommandBarFlyout::execute(&flyout, command);
        assert_eq!(clipboard(), "clip");
        assert_eq!(PasswordBox::password(&target), "secret");
        assert!(FlyoutBase::is_open(&flyout), "a command that is not offered does nothing");
    }
}
