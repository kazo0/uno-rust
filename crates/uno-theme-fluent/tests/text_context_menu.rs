//! The context menu of TextBox, PasswordBox and TextBlock under the Fluent templates (CTRL-02;
//! quick plan 261227-vgp). Every step is an input event sent through the host and its hit test,
//! and pixels say whether the menu is drawn.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/CommandBarFlyout/TextCommandBarFlyout.cpp:148-812
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp:12527-12605

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::Arc;

use uno_base::Strong;
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::commands::AppBarButton;
use uno_element::keyboard::{VIRTUAL_KEY_MODIFIER_CONTROL, VIRTUAL_KEY_MODIFIER_SHIFT};
use uno_element::text_editing::{CommandBarFlyout, PasswordBox, TextBox, text_selection};
use uno_element::{
    DependencyObjectCollection, EventIndex, FlyoutBase, FocusManager, FocusState, FrameworkElement, Popup,
    RoutedEventArgs, TextBlock, UIElement, VisualTreeHelper,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_BARREL, UNO_INPUT_FLAG_IN_CONTACT,
    UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON,
};
use uno_host_headless::{HeadlessHost, apply_system_settings};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_FLYOUTBASE_CLOSED, EVENT_FLYOUTBASE_OPENING, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_SOLIDCOLORBRUSH_COLOR, PROP_SYMBOLICON_SYMBOL, PROP_TEXTBLOCK_FONTFAMILY, PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_FOREGROUND,
    PROP_TEXTBOX_ISREADONLY, PROP_UIELEMENT_CONTEXTFLYOUT,
    TYPE_APPBARBUTTON, TYPE_SYMBOLICON, TYPE_TEXTBLOCK, TYPE_TEXTBOX,
};
use uno_props::events::{HandlerToken, RoutedEventHandlerFn, add_handler_record, remove_handler_record};
use uno_props::{DependencyObject, StructValue, Value};
use uno_styling::framework_theming::FixedSystemSettings;
use uno_types::{Color, SizeF};

type Element = Strong<DependencyObject>;

const NAMESPACES: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;
const WINDOW: (f32, f32) = (800.0, 500.0);
/// Enough frames for every opening and closing transition.
const FRAMES: u32 = 60;

const VK_RETURN: u32 = 13;
const VK_ESCAPE: u32 = 27;
const VK_SPACE: u32 = 32;
const VK_LEFT: u32 = 37;
const VK_UP: u32 = 38;
const VK_RIGHT: u32 = 39;
const VK_DOWN: u32 = 40;
const VK_Q: u32 = 81;
const VK_Z: u32 = 90;
const VK_F10: u32 = 121;

const TEXT_BOX: &str = r#"TextBox x:Name="Target" Text="Hello world""#;
const PASSWORD_BOX: &str = r#"PasswordBox x:Name="Target" Password="secret""#;
const TEXT_BLOCK: &str = r#"TextBlock x:Name="Target" Text="Hello world" IsTextSelectionEnabled="True""#;

// ---- helpers ----

/// A page with one text control, 200 wide and in the middle of the window, and the button "Other".
fn page(control: &str) -> (HeadlessHost, Element) {
    page_with(control, r#"HorizontalAlignment="Center" VerticalAlignment="Center""#, "")
}

fn page_with(control: &str, place: &str, root: &str) -> (HeadlessHost, Element) {
    let (host, page) = support::load_page(
        &format!(
            r#"<Page {NAMESPACES}><Grid {root} Background="{{ThemeResource SolidBackgroundFillColorBaseBrush}}">
    <Button x:Name="Other" Content="Other" VerticalAlignment="Top" />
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
                    host.keyboard().press_key(&mut host, VK_ESCAPE).expect("Escape");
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
    for (command, password, selection) in [("Paste", "secretclip", (10, 0)), ("Select All", "secret", (0, 6))] {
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
    let flyout = context_flyout(&target);
    for command in [TextControlButton::Cut, TextControlButton::Copy] {
        TextCommandBarFlyout::execute(&flyout, command);
        assert_eq!(clipboard(), "clip");
        assert_eq!(PasswordBox::password(&target), "secret");
        assert!(FlyoutBase::is_open(&flyout), "a command that is not offered does nothing");
    }
}

// ---- the keyboard ----

/// Shift+F10, as the host sends it.
fn shift_f10(host: &mut HeadlessHost) {
    for kind in [InputKind::KeyDown, InputKind::KeyUp] {
        let event = InputEvent::new(kind, 0).with_key(VK_F10, 0, 0).with_modifiers(VIRTUAL_KEY_MODIFIER_SHIFT);
        host.input(&event).expect("input");
    }
    host.pump_frames(FRAMES).expect("settle");
}

/// One key; returns whether the page or the menu handled it.
fn key(host: &mut HeadlessHost, key: u32) -> bool {
    let handled = host.keyboard().press_key(host, key).expect("key").handled;
    host.pump_frames(FRAMES).expect("settle");
    handled
}

fn focused(host: &HeadlessHost) -> Element {
    FocusManager::get_focused_element(&host.content_root().xaml_root()).expect("a focused element")
}

fn focused_label(host: &HeadlessHost) -> String {
    let focused = focused(host);
    assert!(is_a(&focused, TYPE_APPBARBUTTON), "a command has the focus, not a {:?}", focused.type_index());
    AppBarButton::label(&focused)
}

fn select(target: &Element, start: i32, length: i32) {
    if is_a(target, TYPE_TEXTBOX) {
        TextBox::select(target, start, length).expect("Select");
    } else if is_a(target, TYPE_TEXTBLOCK) {
        text_selection::select(target, start as u32, (start + length) as u32);
    } else {
        PasswordBox::select(target, start, length).expect("Select");
    }
}

/// The TextBlock in the control that shows `text`, and the width of `part` in its font.
fn display(control: &Element, text: &str, part: &str) -> (Bounds, f64) {
    let block = drawn(control, TYPE_TEXTBLOCK)
        .into_iter()
        .find(|block| text_of(block) == text)
        .unwrap_or_else(|| panic!("no block with {text}"));
    let copy = TextBlock::create();
    TextBlock::set_text(&copy, Value::Str(part.into())).expect("Text");
    for property in [PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_FONTFAMILY] {
        copy.set_value(PropertyIndex(property), block.get_value(PropertyIndex(property))).expect("the font");
    }
    UIElement::measure(&copy, SizeF { width: f32::INFINITY, height: f32::INFINITY });
    (bounds(&block), f64::from(UIElement::desired_size(&copy).width))
}

#[test]
fn shift_f10_opens_the_menu_at_the_end_of_the_selection() {
    for (control, text, part) in [
        (TEXT_BOX, "Hello world", "Hello"),
        (PASSWORD_BOX, "\u{25CF}\u{25CF}\u{25CF}\u{25CF}\u{25CF}\u{25CF}", "\u{25CF}\u{25CF}\u{25CF}\u{25CF}"),
    ] {
        let (mut host, target) = page(control);
        set_clipboard("clip");
        UIElement::focus(&target, FocusState::Keyboard);
        select(&target, 1, part.chars().count() as i32 - 1);
        host.pump_frames(FRAMES).expect("settle");
        let (block, width) = display(&target, text, part);
        shift_f10(&mut host);
        let menu = bounds(&menu(&host));
        assert!((menu.left - block.left - width).abs() <= 1.5, "{control}: {menu:?}, {block:?} + {width}");
        assert!((menu.top - block.bottom).abs() <= 1.5, "{control}: {menu:?} under {block:?}");
    }
}

/// An empty box has a caret too: its menu opens where the one of a caret in front of a text does.
#[test]
fn shift_f10_opens_the_menu_of_an_empty_box_at_its_caret() {
    for (control, property) in [("TextBox", "Text"), ("PasswordBox", "Password")] {
        let corner = |text: &str| {
            let (mut host, target) = page(&format!(r#"{control} x:Name="Target" {property}="{text}""#));
            set_clipboard("clip");
            UIElement::focus(&target, FocusState::Keyboard);
            host.pump_frames(FRAMES).expect("settle");
            shift_f10(&mut host);
            let (menu, target) = (bounds(&menu(&host)), bounds(&target));
            (menu.left - target.left, menu.top - target.top)
        };
        let (empty, filled) = (corner(""), corner("x"));
        assert!((empty.0 - filled.0).abs() < 0.01 && (empty.1 - filled.1).abs() < 0.01, "{control}: {empty:?}, {filled:?}");
        assert!(empty.0 > 0.0 && empty.1 > 0.0, "{control}: {empty:?}");
    }
}

/// `GetContextMenuShowPosition` takes the start of the selection there.
#[test]
fn shift_f10_opens_the_menu_of_a_right_to_left_control_at_the_start_of_the_selection() {
    let place = r#"HorizontalAlignment="Center" VerticalAlignment="Center""#;
    let (mut host, target) = page_with(TEXT_BOX, place, r#"FlowDirection="RightToLeft""#);
    set_clipboard("clip");
    UIElement::focus(&target, FocusState::Keyboard);
    select(&target, 6, 5);
    host.pump_frames(FRAMES).expect("settle");
    // The Latin text runs to the right also here. The editors draw it from the left edge of the
    // block, a TextBlock from the right edge. If that is corrected, this is measured from there.
    let (block, whole) = display(&target, "Hello world", "Hello world");
    let width = whole - display(&target, "Hello world", "world").1;
    shift_f10(&mut host);
    let menu = bounds(&menu(&host));
    assert!((menu.right - block.left - width).abs() <= 2.0, "{menu:?}, {block:?} + {width}");
    assert!((menu.top - block.bottom).abs() <= 1.5, "{menu:?} under {block:?}");
}

/// The keyboard request of a TextBlock has no caret: the menu lies against the control.
#[test]
fn shift_f10_on_a_text_block_opens_the_menu_under_it() {
    let (mut host, target) = page(TEXT_BLOCK);
    UIElement::focus(&target, FocusState::Keyboard);
    shift_f10(&mut host);
    let (menu, target) = (bounds(&menu(&host)), bounds(&target));
    assert!((menu.left - target.left).abs() <= 1.0 && menu.top >= target.bottom - 1.0, "{menu:?}, {target:?}");
}

#[test]
fn the_arrow_keys_go_through_the_list_and_wrap() {
    let (mut host, target) = page(TEXT_BOX);
    set_clipboard("clip");
    UIElement::focus(&target, FocusState::Keyboard);
    TextBox::select_all(&target);
    shift_f10(&mut host);
    assert_eq!(focused_label(&host), "Cut", "the first command has the focus");
    for expected in ["Copy", "Paste", "Select All", "Cut"] {
        assert!(key(&mut host, VK_DOWN), "Down is handled");
        assert_eq!(focused_label(&host), expected);
        assert_eq!(UIElement::focus_state(&focused(&host)), FocusState::Keyboard);
    }
    for expected in ["Select All", "Paste"] {
        assert!(key(&mut host, VK_UP), "Up is handled");
        assert_eq!(focused_label(&host), expected);
    }
    for arrow in [VK_LEFT, VK_RIGHT] {
        assert!(key(&mut host, arrow), "handled, although the row is empty");
        assert_eq!(focused_label(&host), "Paste");
    }
    assert_eq!(TextBox::selected_text(&target), "Hello world", "no arrow reached the text");
}

#[test]
fn left_and_right_go_through_the_row_without_wrapping() {
    for (direction, forward, back) in [("LeftToRight", VK_RIGHT, VK_LEFT), ("RightToLeft", VK_LEFT, VK_RIGHT)] {
        let place = r#"HorizontalAlignment="Center" VerticalAlignment="Center""#;
        let (mut host, target) = page_with(TEXT_BOX, place, &format!(r#"FlowDirection="{direction}""#));
        set_clipboard("clip");
        select_all(&target);
        hold(&mut host, &target);
        assert_eq!(focused_label(&host), "Cut", "{direction}");
        for (arrow, expected) in [
            (back, "Cut"),
            (forward, "Copy"),
            (forward, "Paste"),
            (forward, "Paste"),
            (VK_DOWN, "Select All"),
            (forward, "Select All"),
            (VK_DOWN, "Cut"),
            (VK_UP, "Select All"),
            (VK_UP, "Paste"),
            (back, "Copy"),
        ] {
            assert!(key(&mut host, arrow), "{direction}: the key {arrow} is handled");
            assert_eq!(focused_label(&host), expected, "{direction}, key {arrow}");
        }
    }
}

#[test]
fn enter_and_space_run_the_command_once() {
    for activate in [VK_RETURN, VK_SPACE] {
        let (mut host, target) = page(TEXT_BOX);
        set_clipboard("clip");
        UIElement::focus(&target, FocusState::Keyboard);
        TextBox::select(&target, 5, 0).expect("Select");
        shift_f10(&mut host);
        assert_eq!(focused_label(&host), "Paste");
        key(&mut host, activate);
        assert!(popups(&host).is_empty(), "the menu is closed");
        assert_eq!(TextBox::text(&target), "Helloclip world", "once, and the key itself writes nothing");
        assert!(is_focused(&target));
    }
}

#[test]
fn escape_closes_the_menu_and_runs_nothing() {
    for control in [TEXT_BOX, PASSWORD_BOX, TEXT_BLOCK] {
        let (mut host, target) = page(control);
        set_clipboard("clip");
        UIElement::focus(&target, FocusState::Keyboard);
        select_all(&target);
        shift_f10(&mut host);
        assert!(key(&mut host, VK_ESCAPE));
        assert!(popups(&host).is_empty(), "{control}");
        assert!(is_focused(&target), "{control}");
        assert_eq!(clipboard(), "clip", "{control}");
    }
}

#[test]
fn a_key_without_a_meaning_leaves_the_menu_open() {
    let (mut host, target) = page(TEXT_BOX);
    set_clipboard("clip");
    UIElement::focus(&target, FocusState::Keyboard);
    shift_f10(&mut host);
    key(&mut host, VK_Q);
    host.keyboard().type_text(&mut host, "q").expect("text");
    host.pump_frames(FRAMES).expect("settle");
    assert_eq!(focused_label(&host), "Paste");
    assert_eq!(TextBox::text(&target), "Hello world");
}

// ---- touch and pen ----

/// Enough frames for the hold (800 ms) and the wait for a drag that follows it (500 ms).
const HOLD_FRAMES: u32 = 100;

/// Holds a finger on the middle of `target` until its menu opens, and lifts it.
fn hold(host: &mut HeadlessHost, target: &Element) {
    let (x, y) = bounds(target).center();
    let mut finger = host.finger();
    finger.press(host, x, y).expect("press");
    host.pump_frames(HOLD_FRAMES).expect("the hold");
    finger.release(host).expect("release");
    host.pump_frames(FRAMES).expect("settle");
}

/// Presses the barrel button of a pen on the middle of `target`.
fn barrel_press(host: &mut HeadlessHost, target: &Element) {
    let (x, y) = bounds(target).center();
    let hover = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    for (kind, flags) in [
        (InputKind::PointerMove, hover),
        (InputKind::PointerDown, hover | UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_BARREL),
        (InputKind::PointerUp, hover),
    ] {
        let event = InputEvent::new(kind, 0)
            .with_pointer(9, PointerDeviceKind::Pen, x, y)
            .with_flags(flags)
            .with_pressure(0.5);
        host.input(&event).expect("input");
    }
    host.pump_frames(FRAMES).expect("settle");
}

fn tap(host: &mut HeadlessHost, element: &Element) {
    let (x, y) = bounds(element).center();
    host.finger().tap(host, x, y).expect("tap");
    host.pump_frames(FRAMES).expect("settle");
}

fn tap_command(host: &mut HeadlessHost, label: &str) {
    let button = button(host, label);
    tap(host, &button);
}

#[test]
fn touch_and_pen_show_the_editing_commands_in_a_row() {
    for (control, row) in
        [(TEXT_BOX, &["Cut", "Copy", "Paste"][..]), (PASSWORD_BOX, &["Paste"]), (TEXT_BLOCK, &["Copy"])]
    {
        for open in [hold, barrel_press] {
            let (mut host, target) = page(control);
            set_clipboard("clip");
            select_all(&target);
            open(&mut host, &target);
            let buttons = buttons(&host);
            assert_eq!(labels(&host), [row, &["Select All"]].concat(), "{control}");
            let (last, row) = buttons.split_last().expect("Select All");
            let first = bounds(&row[0]);
            for (index, button) in row.iter().enumerate() {
                let place = bounds(button);
                assert_eq!(place.right - place.left, 40.0, "{control}: {place:?}");
                assert_eq!((place.left, place.top), (first.left + 40.0 * index as f64, first.top), "{control}");
                assert!(!drawn(button, TYPE_SYMBOLICON).is_empty(), "{control}: an icon");
                assert!(drawn(button, TYPE_TEXTBLOCK).iter().all(|text| text_of(text) != AppBarButton::label(button)));
            }
            assert!(bounds(last).top >= first.bottom, "{control}: the list is under the row");
            assert!(bounds(&menu(&host)).contains(bounds(last)));
        }
    }
}

#[test]
fn a_hold_and_a_barrel_press_keep_the_selection_and_the_caret() {
    for control in [TEXT_BOX, PASSWORD_BOX, TEXT_BLOCK] {
        for open in [hold, barrel_press] {
            for (start, length) in [(1, 3), (2, 0)] {
                let (mut host, target) = page(control);
                set_clipboard("clip");
                select(&target, start, length);
                open(&mut host, &target);
                menu(&host);
                assert_eq!(selection(&target), (start, length), "{control}");
            }
        }
    }
}

fn selection(target: &Element) -> (i32, i32) {
    if is_a(target, TYPE_TEXTBOX) {
        (TextBox::selection_start(target), TextBox::selection_length(target))
    } else if is_a(target, TYPE_TEXTBLOCK) {
        let (start, end) = text_selection::selection(target);
        (start as i32, end as i32 - start as i32)
    } else {
        let (start, length) = PasswordBox::selection(target);
        (start as i32, length as i32)
    }
}

/// `TextBoxCore.pointers.cs`: a touch acts on its release, and a drag of the finger is for the
/// ScrollViewer.
#[test]
fn a_tap_places_the_caret_and_a_touch_drag_does_not_select() {
    for control in [TEXT_BOX, PASSWORD_BOX] {
        let (mut host, target) = page(control);
        select(&target, 1, 3);
        let (x, y) = bounds(&target).center();
        let left = bounds(&target).left + 3.0;
        let mut finger = host.finger();
        finger.drag(&mut host, (left + 20.0, y), (x, y)).expect("drag");
        host.pump_frames(FRAMES).expect("settle");
        assert_eq!(selection(&target), (1, 3), "{control}: a drag");

        host.finger().tap(&mut host, x + 60.0, y).expect("tap");
        host.pump_frames(FRAMES).expect("settle");
        assert!(is_focused(&target), "{control}: a tap gives the focus");
        let end = if control == TEXT_BOX { 11 } else { 6 };
        assert_eq!(selection(&target), (end, 0), "{control}: after the text");
        host.finger().tap(&mut host, left, y).expect("tap");
        host.pump_frames(FRAMES).expect("settle");
        assert_eq!(selection(&target), (0, 0), "{control}: before the text");
    }
}

#[test]
fn a_command_of_the_row_leaves_the_menu_open() {
    let (mut host, target) = page(TEXT_BOX);
    TextBox::select(&target, 0, 5).expect("Select");
    hold(&mut host, &target);
    assert_eq!(labels(&host), ["Cut", "Copy", "Select All"], "nothing to paste yet");
    tap_command(&mut host, "Copy");
    assert_eq!(clipboard(), "Hello");
    assert_eq!(labels(&host), ["Cut", "Copy", "Paste", "Select All"], "open, with the new command");
    tap_command(&mut host, "Cut");
    assert_eq!(TextBox::text(&target), " world");
    assert_eq!(labels(&host), ["Paste", "Undo", "Select All"]);
    assert_eq!(focused_label(&host), "Paste", "the first command that is left");
    tap_command(&mut host, "Paste");
    assert_eq!(TextBox::text(&target), "Hello world");
    menu(&host);
    tap_command(&mut host, "Select All");
    assert!(popups(&host).is_empty(), "a command of the list closes the menu");
    assert_eq!(TextBox::selected_text(&target), "Hello world");
    assert!(is_focused(&target));
}

/// The same with the keyboard, where the focus is on the command that goes away.
#[test]
fn the_focus_stays_in_the_menu_when_its_command_goes_away() {
    let (mut host, target) = page(TEXT_BOX);
    TextBox::select_all(&target);
    hold(&mut host, &target);
    assert_eq!(focused_label(&host), "Cut");
    key(&mut host, VK_RETURN);
    assert_eq!(TextBox::text(&target), "");
    assert_eq!(labels(&host), ["Paste", "Undo"], "the box is empty");
    assert_eq!(focused_label(&host), "Paste");
    key(&mut host, VK_ESCAPE);
    assert!(popups(&host).is_empty());
    assert!(is_focused(&target));
}

/// T-vgp-03: the command is checked again when it runs.
#[test]
fn a_command_of_an_old_menu_does_not_edit_a_box_that_became_read_only() {
    for open in [right_click_only as fn(&mut HeadlessHost, &Element), hold] {
        let (mut host, target) = page(TEXT_BOX);
        set_clipboard("clip");
        TextBox::select_all(&target);
        open(&mut host, &target);
        target.set_value(PropertyIndex(PROP_TEXTBOX_ISREADONLY), Value::Bool(true)).expect("IsReadOnly");
        click_command(&mut host, "Cut");
        assert_eq!(TextBox::text(&target), "Hello world");
        assert_eq!(clipboard(), "clip");
    }
}

/// T-vgp-01 with touch.
#[test]
fn a_password_is_never_offered_for_copying_by_touch() {
    for open in [hold, barrel_press] {
        let (mut host, target) = page(PASSWORD_BOX);
        set_clipboard("clip");
        PasswordBox::select_all(&target);
        open(&mut host, &target);
        assert_eq!(labels(&host), ["Paste", "Select All"]);
    }
}

// ---- an empty menu, and commands of the app ----

fn context_flyout(target: &Element) -> Element {
    match target.get_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT)) {
        Value::Object(flyout) => flyout,
        other => panic!("a ContextFlyout, got {other:?}"),
    }
}

thread_local! {
    static CLOSED: Cell<u32> = const { Cell::new(0) };
    static CLICKS: Cell<u32> = const { Cell::new(0) };
    static CUSTOM: RefCell<Option<Element>> = const { RefCell::new(None) };
}

extern "C" fn count_closed(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    CLOSED.set(CLOSED.get() + 1);
}

extern "C" fn count_click(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    CLICKS.set(CLICKS.get() + 1);
}

fn handle(object: &Element, event: u32, handler: RoutedEventHandlerFn, ctx: usize) -> HandlerToken {
    let ctx = std::ptr::without_provenance_mut::<c_void>(ctx);
    add_handler_record(object, EventIndex(event), handler, ctx, None, false)
}

const EMPTY_TEXT_BOX: &str = r#"TextBox x:Name="Target""#;

/// TextCommandBarFlyoutTests.cs:525.
#[test]
fn validate_right_click_on_empty_text_box_does_not_show_flyout() {
    let (mut host, target) = page(EMPTY_TEXT_BOX);
    CLOSED.set(0);
    handle(&context_flyout(&target), EVENT_FLYOUTBASE_CLOSED, count_closed, 0);
    right_click(&mut host, &target);
    assert!(popups(&host).is_empty());
    assert_eq!(CLOSED.get(), 1, "Closed is raised once");
    let other = FrameworkElement::find_name(&target, "Other").expect("Other");
    CLICKS.set(0);
    handle(&other, EVENT_BUTTONBASE_CLICK, count_click, 0);
    click(&mut host, &other);
    assert_eq!(CLICKS.get(), 1, "the next click reaches the page");
}

/// Adds the button of the app to the primary (1) or secondary (0) commands at each opening.
extern "C" fn add_custom(ctx: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    let list = if ctx.addr() == 1 {
        CommandBarFlyout::primary_commands(sender)
    } else {
        CommandBarFlyout::secondary_commands(sender)
    };
    let button = CUSTOM.with(|custom| custom.borrow().clone()).expect("the button");
    DependencyObjectCollection::append(&list, Value::Object(button)).expect("append");
}

fn custom_button() -> Element {
    let button = AppBarButton::create();
    AppBarButton::set_label(&button, "Custom").expect("Label");
    CUSTOM.with(|custom| *custom.borrow_mut() = Some(button.clone()));
    CLICKS.set(0);
    handle(&button, EVENT_BUTTONBASE_CLICK, count_click, 0);
    button
}

/// TextCommandBarFlyoutTests.cs:597.
#[test]
fn verify_text_command_bar_remains_open_with_items() {
    for primary in [0, 1] {
        let (mut host, target) = page(EMPTY_TEXT_BOX);
        let custom = custom_button();
        let flyout = context_flyout(&target);
        let handler = handle(&flyout, EVENT_FLYOUTBASE_OPENING, add_custom, primary);
        for opening in 1..=3 {
            right_click(&mut host, &target);
            assert_eq!(labels(&host), ["Custom"], "opening {opening}");
            assert!(bounds(&menu(&host)).contains(bounds(&custom)));
            click(&mut host, &custom);
            assert_eq!(CLICKS.get(), opening);
            assert_eq!(popups(&host).is_empty(), primary == 0, "only a secondary command closes the menu");
            key(&mut host, VK_ESCAPE);
            assert!(popups(&host).is_empty());
        }
        CUSTOM.with(|custom| custom.borrow_mut().take());
        // The style of TextBox gives every box the same flyout.
        remove_handler_record(&flyout, handler);
    }
}

#[test]
fn a_second_opening_shows_the_commands_of_the_new_state() {
    let (host, root) = support::load_page(
        &format!(
            r#"<Page {NAMESPACES}><StackPanel><TextBox x:Name="First" Width="200" Text="first" />
    <TextBox x:Name="Second" Width="200" IsReadOnly="True" Text="second" /></StackPanel></Page>"#
        ),
        WINDOW,
    );
    let mut host = host;
    let named = |name| FrameworkElement::find_name(&root, name).expect("a TextBox");
    let (first, second) = (named("First"), named("Second"));
    set_clipboard("clip");
    let mut commands = |target: &Element| {
        right_click(&mut host, target);
        let shown = labels(&host);
        key(&mut host, VK_ESCAPE);
        assert!(popups(&host).is_empty());
        shown
    };
    assert_eq!(commands(&first), ["Paste", "Select All"]);
    TextBox::select_all(&second);
    assert_eq!(commands(&second), ["Copy", "Select All"]);
    TextBox::select_all(&first);
    assert_eq!(commands(&first), ["Cut", "Copy", "Paste", "Select All"]);
    TextBox::set_text(&first, "").expect("Text");
    assert_eq!(commands(&first), ["Paste"]);
}

/// The same menu, with the mouse after a touch: the buttons change their look with their place.
#[test]
fn the_look_follows_the_device_that_opened_the_menu() {
    let (mut host, target) = page(TEXT_BOX);
    set_clipboard("clip");
    TextBox::select_all(&target);
    let widths = |host: &HeadlessHost| buttons(host).iter().map(|b| bounds(b).right - bounds(b).left).collect::<Vec<_>>();
    right_click(&mut host, &target);
    let with_mouse = widths(&host);
    assert!(with_mouse.iter().all(|width| *width == with_mouse[0] && *width > 100.0), "{with_mouse:?}");
    key(&mut host, VK_ESCAPE);
    hold(&mut host, &target);
    assert_eq!(widths(&host)[..3], [40.0; 3]);
    key(&mut host, VK_ESCAPE);
    right_click(&mut host, &target);
    assert_eq!(widths(&host), with_mouse);
}

// ---- the screen reader ----

/// The children in the control view. The ScrollViewer of the list has the view Raw.
fn menu_items(peer: &Element) -> Vec<Element> {
    let children = AutomationPeer::get_children(peer).expect("children");
    children
        .into_iter()
        .flat_map(|child| {
            if AutomationPeer::is_control_element(&child).expect("the view") { vec![child] } else { menu_items(&child) }
        })
        .collect()
}

#[test]
fn the_menu_is_a_menu_of_menu_items() {
    use uno_element::automation::uia_pattern_provider::{PATTERN_INVOKE, invoke};
    const MENU: i64 = 9;
    const MENU_ITEM: i64 = 11;
    for (open, positions) in [
        (right_click_only as fn(&mut HeadlessHost, &Element), [(-1, -1); 4]),
        (hold, [(1, 3), (2, 3), (3, 3), (-1, -1)]),
    ] {
        let (mut host, target) = page(TEXT_BOX);
        set_clipboard("clip");
        TextBox::select_all(&target);
        open(&mut host, &target);
        let peer = FrameworkElementAutomationPeer::create(&menu(&host));
        assert_eq!(AutomationPeer::get_automation_control_type(&peer).expect("type"), MENU);
        assert_eq!(AutomationPeer::get_localized_control_type(&peer).expect("type"), "menu");
        let items = menu_items(&peer);
        let read: Vec<_> = items
            .iter()
            .map(|item| {
                assert_eq!(AutomationPeer::get_automation_control_type(item).expect("type"), MENU_ITEM);
                assert_eq!(AutomationPeer::get_localized_control_type(item).expect("type"), "menu item");
                assert!(menu_items(item).is_empty(), "nothing more to read inside");
                (
                    AutomationPeer::get_name(item).expect("name"),
                    AutomationPeer::get_help_text(item).expect("help"),
                    (
                        AutomationPeer::get_position_in_set(item).expect("position"),
                        AutomationPeer::get_size_of_set(item).expect("size"),
                    ),
                )
            })
            .collect();
        let expected = [
            ("Cut", "Remove the selected content and put it on the clipboard"),
            ("Copy", "Copy the selected content to the clipboard"),
            ("Paste", "Insert the contents of the clipboard at the current location"),
            ("Select All", "Select all content"),
        ];
        let expected: Vec<_> = expected
            .iter()
            .zip(positions)
            .map(|((name, help), set)| (name.to_string(), help.to_string(), set))
            .collect();
        assert_eq!(read, expected);
        TextBox::select(&target, 0, 0).expect("Select");
        let provider = AutomationPeer::get_pattern(&items[3], PATTERN_INVOKE).expect("GetPattern").expect("Invoke");
        invoke::invoke(&provider).expect("Invoke");
        host.pump_frames(FRAMES).expect("settle");
        assert_eq!(TextBox::selected_text(&target), "Hello world");
        assert!(popups(&host).is_empty(), "Invoke closes the menu");
    }
}

fn right_click_only(host: &mut HeadlessHost, target: &Element) {
    right_click(host, target);
}

// ---- themes ----

/// The colours of the high contrast theme of the catalog (`settings.rs`).
const HIGH_CONTRAST_PALETTE: [(&str, u32); 12] = [
    ("SystemColorActiveCaptionColor", 0x000000),
    ("SystemColorCaptionTextColor", 0xFFFFFF),
    ("SystemColorWindowColor", 0x000000),
    ("SystemColorWindowTextColor", 0xFFFFFF),
    ("SystemColorButtonFaceColor", 0x000000),
    ("SystemColorButtonTextColor", 0xFFFFFF),
    ("SystemColorGrayTextColor", 0x3FF23F),
    ("SystemColorHighlightColor", 0x1AEBFF),
    ("SystemColorHighlightTextColor", 0x000000),
    ("SystemColorInactiveCaptionColor", 0x000000),
    ("SystemColorInactiveCaptionTextColor", 0xFFFFFF),
    ("SystemColorHotlightColor", 0xFFFF00),
];

fn high_contrast() -> FixedSystemSettings {
    let mut settings = FixedSystemSettings { high_contrast: true, ..FixedSystemSettings::dark() };
    settings.palette.extend(HIGH_CONTRAST_PALETTE.map(|(key, rgb)| {
        let [_, r, g, b] = rgb.to_be_bytes();
        (key, Color::from_argb(255, r, g, b))
    }));
    settings
}

/// The menu in each theme and direction. With `UNO_MENU_IMAGES` set to a directory, the test
/// also writes what it draws.
#[test]
fn the_menu_can_be_read_in_every_theme_and_direction() {
    let images = std::env::var_os("UNO_MENU_IMAGES").map(std::path::PathBuf::from);
    for (theme, settings) in [
        ("light", FixedSystemSettings::light()),
        ("dark", FixedSystemSettings::dark()),
        ("contrast", high_contrast()),
    ] {
        for direction in ["LeftToRight", "RightToLeft"] {
            for (name, control) in [("TextBox", TEXT_BOX), ("PasswordBox", PASSWORD_BOX), ("TextBlock", TEXT_BLOCK)] {
                let case = format!("{name}-{theme}-{direction}");
                let place = r#"HorizontalAlignment="Center" VerticalAlignment="Top" Margin="0,40""#;
                let (mut host, target) = page_with(control, place, &format!(r#"FlowDirection="{direction}""#));
                apply_system_settings(Arc::new(settings.clone()), 1.0);
                host.pump_frames(FRAMES).expect("settle");
                set_clipboard("clip");
                select_all(&target);
                right_click(&mut host, &target);
                if let Some(directory) = &images {
                    host.write_png(directory.join(format!("{case}.png"))).expect("png");
                }
                let pixels = host.pixels();
                let mirrored = direction == "RightToLeft";
                for button in buttons(&host) {
                    let row = bounds(&button);
                    let label = AppBarButton::label(&button);
                    let texts = drawn(&button, TYPE_TEXTBLOCK);
                    let find = |wanted: &dyn Fn(&str) -> bool| {
                        let text = texts.iter().find(|text| wanted(&text_of(text)));
                        text.unwrap_or_else(|| panic!("{case}: {label}"))
                    };
                    let blocks = [find(&|text| text == label), find(&|text| text.starts_with("Ctrl+"))];
                    let [name, shortcut] = blocks.map(bounds);
                    assert!(row.contains(name) && row.contains(shortcut), "{case}: {label}");
                    assert_eq!(shortcut.right < name.left, mirrored, "{case}: {name:?} {shortcut:?}");
                    for block in blocks {
                        let (contrast, strength) = contrast(&pixels, block);
                        let what = format!("{case}: {}, contrast {contrast}, strength {strength}", text_of(block));
                        assert!(contrast >= 4.5, "{what}");
                        assert!(strength >= 0.5, "{what}");
                    }
                }
            }
        }
    }
    uno_styling::framework_theming::clear_system_settings();
}

/// The contrast (WCAG) of the colour of `block` with the background beside it, and how close its
/// strongest pixel comes to that colour, from 0 (nothing drawn) to 1. The pixels alone do not give
/// the contrast: FreeType, on Linux, draws thin strokes lighter than DirectWrite, so small text may
/// not reach its full colour in any pixel.
fn contrast(pixels: &[u8], block: &Element) -> (f64, f64) {
    let place = bounds(block);
    let pixel = |x: usize, y: usize| {
        let start = (y * WINDOW.0 as usize + x) * 4;
        [0, 1, 2].map(|part| f64::from(pixels[start + part]))
    };
    let luminance = |color: [f64; 3]| {
        let [r, g, b] = color.map(|part| {
            let value = part / 255.0;
            if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let behind = pixel(place.left as usize - 2, ((place.top + place.bottom) / 2.0) as usize);
    let Value::Object(brush) = block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)) else { panic!("a brush") };
    let Value::Struct(StructValue::Color(color)) = brush.get_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR)) else {
        panic!("a colour")
    };
    let alpha = f64::from(color.a) / 255.0;
    let text = [(color.r, behind[0]), (color.g, behind[1]), (color.b, behind[2])]
        .map(|(part, behind)| f64::from(part) * alpha + behind * (1.0 - alpha));
    let (text, behind) = (luminance(text), luminance(behind));
    let strongest = (place.top as usize..place.bottom as usize)
        .flat_map(|y| (place.left as usize..place.right as usize).map(move |x| (x, y)))
        .map(|(x, y)| (luminance(pixel(x, y)) - behind) / (text - behind))
        .fold(0.0, f64::max);
    ((text.max(behind) + 0.05) / (text.min(behind) + 0.05), strongest)
}

// ---- TextCommandBarFlyoutTests.cs, without RichEditBox and RichTextBlock ----

/// `ShowAt(control)` in standard mode (`OpenFlyoutOn`), then a click on `command`.
fn open_and_click(host: &mut HeadlessHost, target: &Element, command: &str) {
    FlyoutBase::show_at(&context_flyout(target), target).expect("ShowAt");
    host.pump_frames(FRAMES).expect("settle");
    click_command(host, command);
}

const LOREM: &str = "Lorem ipsum ergo sum";

fn lorem(control: &str) -> (HeadlessHost, Element) {
    let text = if control == "PasswordBox" { "Password" } else { "Text" };
    page(&format!(r#"{control} x:Name="Target" {text}="{LOREM}""#))
}

/// TextCommandBarFlyoutTests.cs:51.
#[test]
fn can_cut_text_from_text_box() {
    let (mut host, target) = lorem("TextBox");
    TextBox::select_all(&target);
    open_and_click(&mut host, &target, "Cut");
    assert_eq!(TextBox::text(&target), "");
    assert_eq!(clipboard(), LOREM);
}

/// TextCommandBarFlyoutTests.cs:65.
#[test]
fn can_copy_text_from_text_box() {
    let (mut host, target) = lorem("TextBox");
    TextBox::select_all(&target);
    open_and_click(&mut host, &target, "Copy");
    assert_eq!(TextBox::text(&target), LOREM);
    assert_eq!(clipboard(), LOREM);
}

/// TextCommandBarFlyoutTests.cs:72.
#[test]
fn can_copy_text_from_text_block() {
    let (mut host, target) = page(&format!(
        r#"TextBlock x:Name="Target" Text="{LOREM}" IsTextSelectionEnabled="True""#
    ));
    text_selection::select_all(&target);
    open_and_click(&mut host, &target, "Copy");
    assert_eq!(text_of(&target), LOREM);
    assert_eq!(clipboard(), LOREM);
}

/// TextCommandBarFlyoutTests.cs:123.
#[test]
fn can_paste_text_to_text_box() {
    let (mut host, target) = lorem("TextBox");
    set_clipboard("Clipboard");
    TextBox::select(&target, 0, 5).expect("Select");
    open_and_click(&mut host, &target, "Paste");
    assert_eq!(TextBox::text(&target), "Clipboard ipsum ergo sum");
}

/// TextCommandBarFlyoutTests.cs:137.
#[test]
fn can_paste_text_to_password_box() {
    let (mut host, target) = page(r#"PasswordBox x:Name="Target""#);
    set_clipboard("Clipboard");
    open_and_click(&mut host, &target, "Paste");
    assert_eq!(PasswordBox::password(&target), "Clipboard");
}

/// TextCommandBarFlyoutTests.cs:366.
#[test]
fn can_select_all_in_text_box() {
    let (mut host, target) = lorem("TextBox");
    open_and_click(&mut host, &target, "Select All");
    assert_eq!(TextBox::selected_text(&target), LOREM);
}

/// TextCommandBarFlyoutTests.cs:373.
#[test]
fn can_select_all_in_text_block() {
    let (mut host, target) = page(&format!(
        r#"TextBlock x:Name="Target" Text="{LOREM}" IsTextSelectionEnabled="True""#
    ));
    open_and_click(&mut host, &target, "Select All");
    assert_eq!(text_selection::selected_text(&target), LOREM);
}

/// TextCommandBarFlyoutTests.cs:394.
#[test]
fn can_select_all_in_password_box() {
    let (mut host, target) = lorem("PasswordBox");
    open_and_click(&mut host, &target, "Select All");
    assert_eq!(PasswordBox::selection(&target), (0, LOREM.len() as u32));
}

/// TextCommandBarFlyoutTests.cs:433.
#[test]
fn validate_keyboarding() {
    let (mut host, target) = lorem("TextBox");
    UIElement::focus(&target, FocusState::Keyboard);
    shift_f10(&mut host);
    assert_eq!(focused_label(&host), "Select All");
    key(&mut host, VK_ESCAPE);
    assert!(is_focused(&target));
}

/// TextCommandBarFlyoutTests.cs:564, on a TextBox.
#[test]
fn validate_unhandled_keys_on_non_transient_flyout_do_not_close_flyout() {
    let (mut host, target) = lorem("TextBox");
    UIElement::focus(&target, FocusState::Keyboard);
    shift_f10(&mut host);
    for arrow in [VK_DOWN, VK_UP] {
        key(&mut host, arrow);
        assert_eq!(focused_label(&host), "Select All");
    }
    key(&mut host, VK_ESCAPE);
    assert!(is_focused(&target));
}

/// TextCommandBarFlyoutTests.cs:303, with a click of the mouse and typed keys.
#[test]
fn can_undo_and_redo_in_text_box() {
    let (mut host, target) = lorem("TextBox");
    TextBox::select_all(&target);
    UIElement::focus(&target, FocusState::Keyboard);
    type_text(&mut host, "hello");
    assert_eq!(TextBox::text(&target), "hello");
    open_and_click(&mut host, &target, "Undo");
    assert_eq!(TextBox::text(&target), LOREM);
    open_and_click(&mut host, &target, "Redo");
    assert_eq!(TextBox::text(&target), "hello");
}

// ---- Undo and Redo (261228-g44) ----

fn type_text(host: &mut HeadlessHost, text: &str) {
    host.keyboard().type_text(host, text).expect("type");
    host.pump_frames(1).expect("frame");
}

fn ctrl_z(host: &mut HeadlessHost) {
    for kind in [InputKind::KeyDown, InputKind::KeyUp] {
        let event = InputEvent::new(kind, 0).with_key(VK_Z, 0, 0).with_modifiers(VIRTUAL_KEY_MODIFIER_CONTROL);
        host.input(&event).expect("input");
    }
    host.pump_frames(FRAMES).expect("settle");
}

/// Types `text` over the whole text of `target`.
fn type_over(host: &mut HeadlessHost, target: &Element, text: &str) {
    UIElement::focus(target, FocusState::Keyboard);
    host.pump_frames(1).expect("frame");
    select_all(target);
    type_text(host, text);
}

/// The row of `label` is drawn in full: its icon, its name and `shortcut`.
fn assert_drawn_in_full(host: &HeadlessHost, label: &str, shortcut: &str, symbol: i64) {
    let button = button(host, label);
    let (presenter, row) = (bounds(&menu(host)), bounds(&button));
    assert!(window().contains(presenter) && presenter.contains(row), "{label}: {row:?} in {presenter:?}");
    let icons = drawn(&button, TYPE_SYMBOLICON);
    assert_eq!(icons.len(), 1, "{label}: one icon");
    assert_eq!(icons[0].get_value(PropertyIndex(PROP_SYMBOLICON_SYMBOL)), Value::Enum(symbol), "{label}");
    let texts = drawn(&button, TYPE_TEXTBLOCK);
    let shown: Vec<String> = texts.iter().map(text_of).collect();
    assert!(shown.iter().any(|text| text == label) && shown.iter().any(|text| text == shortcut), "{shown:?}");
    let pixels = host.pixels();
    for text in &texts {
        assert!(row.contains(bounds(text)), "{label}, {}: {:?} in {row:?}", text_of(text), bounds(text));
        let (contrast, strength) = contrast(&pixels, text);
        assert!(contrast >= 4.5 && strength >= 0.5, "{label}, {}: {contrast}, {strength}", text_of(text));
    }
}

/// With `UNO_MENU_IMAGES` set to a directory, the test also writes what it draws.
#[test]
fn the_menu_shows_undo_and_then_redo() {
    let images = std::env::var_os("UNO_MENU_IMAGES").map(std::path::PathBuf::from);
    let save = |host: &HeadlessHost, name: &str| {
        if let Some(directory) = &images {
            host.write_png(directory.join(format!("{name}.png"))).expect("png");
        }
    };
    let (mut host, target) = page(TEXT_BOX);
    set_clipboard("clip");
    type_over(&mut host, &target, "one");
    right_click(&mut host, &target);
    assert_eq!(labels(&host), ["Paste", "Undo", "Select All"]);
    assert_drawn_in_full(&host, "Undo", "Ctrl+Z", 57614);
    save(&host, "undo");
    click_command(&mut host, "Undo");
    assert!(popups(&host).is_empty(), "Undo closes the menu");
    assert_eq!(TextBox::text(&target), "Hello world");
    assert_eq!(TextBox::selected_text(&target), "Hello world");
    assert!(is_focused(&target), "the focus is back");

    right_click(&mut host, &target);
    assert_eq!(labels(&host), ["Cut", "Copy", "Paste", "Redo", "Select All"]);
    assert_drawn_in_full(&host, "Redo", "Ctrl+Y", 57613);
    save(&host, "redo");
    click_command(&mut host, "Redo");
    assert!(popups(&host).is_empty(), "Redo closes the menu");
    assert_eq!(TextBox::text(&target), "one");
    assert_eq!(selection(&target), (3, 0));
    assert!(is_focused(&target), "the focus is back");
}

/// TextCommandBarFlyout.cpp:317-318: both are secondary commands with every device.
#[test]
fn a_cut_in_the_row_brings_undo_into_the_list() {
    let (mut host, target) = page(TEXT_BOX);
    select(&target, 0, 5);
    hold(&mut host, &target);
    tap_command(&mut host, "Cut");
    assert_eq!(labels(&host), ["Paste", "Undo", "Select All"]);
    let [paste, undo, all] = ["Paste", "Undo", "Select All"].map(|label| bounds(&button(&host, label)));
    assert!(undo.top >= paste.bottom && all.top >= undo.bottom, "{paste:?}, {undo:?}, {all:?}");
    tap_command(&mut host, "Undo");
    assert!(popups(&host).is_empty(), "a command of the list closes the menu");
    assert_eq!(TextBox::text(&target), "Hello world");
    assert_eq!(selection(&target), (0, 5));
}

/// The button Undo has a Ctrl+Z of its own, which must not run beside the one of the box.
#[test]
fn ctrl_z_undoes_one_step_after_the_menu_was_open() {
    let (mut host, target) = page(TEXT_BOX);
    type_over(&mut host, &target, "one");
    type_over(&mut host, &target, "two");
    right_click(&mut host, &target);
    assert!(labels(&host).contains(&"Undo".to_owned()));
    key(&mut host, VK_ESCAPE);
    assert!(popups(&host).is_empty() && is_focused(&target));
    ctrl_z(&mut host);
    assert_eq!(TextBox::text(&target), "one");
}

/// T-g44-05.
#[test]
fn undo_of_an_old_menu_does_nothing_when_the_box_no_longer_offers_it() {
    let read_only = |target: &Element| {
        target.set_value(PropertyIndex(PROP_TEXTBOX_ISREADONLY), Value::Bool(true)).expect("IsReadOnly");
    };
    for change in [read_only as fn(&Element), |target| TextBox::clear_undo_redo_history(target)] {
        let (mut host, target) = page(TEXT_BOX);
        type_over(&mut host, &target, "one");
        right_click(&mut host, &target);
        change(&target);
        click_command(&mut host, "Undo");
        assert_eq!(TextBox::text(&target), "one");
    }
}

/// T-g44-01.
#[test]
fn a_password_box_never_offers_undo_or_redo() {
    let (mut host, target) = page(PASSWORD_BOX);
    set_clipboard("clip");
    type_over(&mut host, &target, "one");
    right_click(&mut host, &target);
    assert_eq!(labels(&host), ["Paste", "Select All"]);
    key(&mut host, VK_ESCAPE);
    ctrl_z(&mut host);
    assert_eq!(PasswordBox::password(&target), "one");
    right_click(&mut host, &target);
    assert_eq!(labels(&host), ["Paste", "Select All"]);
}
