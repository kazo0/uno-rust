//! The catalog accessibility pass (SC2, A11Y-02): every page is operable with the keyboard alone,
//! keyboard focus shows a visible focus visual, and the Light / Dark / HighContrast themes and the
//! 100% / 150% / 200% text scales, applied through the same settings path as the Settings page and
//! the golden runner (D-04), leave no invisible or clipped text.
//!
//! Tab / Shift+Tab walk the focus order, Enter / Space activate, arrows / Home / End drive range
//! controls. The caret checks tap once before End. Every walk is bounded (T-08-26), so a focus
//! trap fails the test instead of looping.

#[path = "../src/pages.rs"]
#[allow(dead_code)]
mod pages;
#[path = "../src/settings.rs"]
#[allow(dead_code)]
mod settings;
#[path = "../src/shell.rs"]
#[allow(dead_code)]
mod shell;

use std::cell::Cell;
use std::ffi::c_void;

use settings::CatalogSettings;
use uno_base::Strong;
use uno_element::buttons::{ToggleButton, ToggleSwitch};
use uno_element::focus_properties::{are_all_ancestors_visible, is_focusable, is_visible};
use uno_element::keyboard::VIRTUAL_KEY_MODIFIER_SHIFT;
use uno_element::navigation::NavigationView;
use uno_element::scrolling::RangeBase;
use uno_element::text_editing::{PasswordBox, TextBox};
use uno_element::{
    ContentControl, Control, EventIndex, FocusManager, FrameworkElement, ItemCollection, LinearGradientBrush,
    RoutedEventArgs, UIElement, VisualTreeHelper,
};
use uno_host::input_event::{InputEvent, InputKind};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, PROP_BORDER_BACKGROUND, PROP_CONTROL_FOREGROUND, PROP_FRAMEWORKELEMENT_NAME,
    PROP_SOLIDCOLORBRUSH_COLOR, PROP_TEXTBLOCK_TEXT, TYPE_BORDER, TYPE_GRID, TYPE_TEXTBLOCK,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Theme, Value};
use uno_styling::framework_theming::{effective_base_theme, high_contrast, system_resource};
use uno_types::Color;

const VK_TAB: u32 = 9;
const VK_ENTER: u32 = 13;
const VK_SPACE: u32 = 32;
const VK_END: u32 = 35;
const VK_HOME: u32 = 36;
const VK_RIGHT: u32 = 39;

/// Frames rendered after each key (0.2 s on the fake clock), past every Fluent state transition.
const KEY_FRAMES: u32 = 12;

/// Upper bound on Tab presses per walk (T-08-26): far above any page's tab-stop count.
const MAX_TAB_STOPS: usize = 300;

thread_local! {
    static TIMESTAMP: Cell<u64> = const { Cell::new(1_000_000) };
}

/// A headless host showing the catalog shell on page `name`, run until idle.
fn show(name: &str) -> HeadlessHost {
    settings::apply(&CatalogSettings::DEFAULT);
    let (width, height) = shell::WINDOW;
    let mut host = HeadlessHost::new(width, height, 1.0).expect("host");
    host.set_content(shell::startup().expect("shell")).expect("content");
    shell::navigate(name).unwrap_or_else(|e| panic!("navigate to {name}: {e}"));
    host.run_until_idle().unwrap_or_else(|e| panic!("{name} settles: {e}"));
    host
}

/// One key down + up with `modifiers`, then a settled frame.
fn key(host: &mut HeadlessHost, key: u32, modifiers: u32) {
    for kind in [InputKind::KeyDown, InputKind::KeyUp] {
        let timestamp = TIMESTAMP.with(|t| {
            t.set(t.get() + 16_000_000);
            t.get()
        });
        let event = InputEvent::new(kind, timestamp).with_key(key, 0, 1).with_modifiers(modifiers);
        host.input(&event).expect("key input");
    }
    // Fixed frames, not `run_until_idle`: a focused text box's caret blink timer never idles.
    host.pump_frames(KEY_FRAMES).expect("frames after a key");
}

fn focused(host: &HeadlessHost) -> Option<Strong<DependencyObject>> {
    FocusManager::get_focused_element(&host.content_root().xaml_root())
}

/// Whether `element` is `ancestor` or inside it in the visual tree.
fn is_within(element: &Strong<DependencyObject>, ancestor: &DependencyObject) -> bool {
    let mut current = Some(element.clone());
    while let Some(node) = current {
        if std::ptr::eq(&*node, ancestor) {
            return true;
        }
        current = VisualTreeHelper::get_parent(&node);
    }
    false
}

/// `root` and every visual descendant.
fn descendants(root: &Strong<DependencyObject>) -> Vec<Strong<DependencyObject>> {
    let mut out = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(element) = stack.pop() {
        let count = VisualTreeHelper::get_children_count(&element);
        stack.extend((0..count as i32).filter_map(|index| VisualTreeHelper::get_child(&element, index)));
        out.push(element);
    }
    out
}

fn name_of(element: &DependencyObject) -> String {
    match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)) {
        Value::Str(name) => name.to_string(),
        _ => String::new(),
    }
}

/// The page-authored (`x:Name`d) controls that are interactive: the control or a part of its
/// template is a focusable, visible, enabled tab stop. (A ProgressBar or a disabled control is
/// not interactive and is not required to take focus.)
fn interactive_controls(page: &Strong<DependencyObject>) -> Vec<(String, Strong<DependencyObject>)> {
    descendants(page)
        .into_iter()
        .filter(|element| !name_of(element).is_empty())
        .filter(|element| descendants(element).iter().any(|part| is_focusable(part)))
        .map(|element| (name_of(&element), element))
        .collect()
}

/// Presses Tab (or Shift+Tab) until focus returns to where it started, returning each focused
/// element in order. Fails if focus never cycles within [`MAX_TAB_STOPS`].
fn tab_cycle(host: &mut HeadlessHost, modifiers: u32) -> Vec<Strong<DependencyObject>> {
    let mut stops: Vec<Strong<DependencyObject>> = Vec::new();
    for _ in 0..MAX_TAB_STOPS {
        key(host, VK_TAB, modifiers);
        let Some(now) = focused(host) else { continue };
        if stops.first().is_some_and(|first| first.ptr_eq(&now)) {
            return stops;
        }
        stops.push(now);
    }
    panic!("focus did not cycle within {MAX_TAB_STOPS} Tab presses (focus trap?)");
}

/// The interactive controls of `page` that no stop in `stops` lands in.
fn unreached(page: &Strong<DependencyObject>, stops: &[Strong<DependencyObject>]) -> Vec<String> {
    interactive_controls(page)
        .into_iter()
        .filter(|(_, control)| !stops.iter().any(|stop| is_within(stop, control)))
        .map(|(name, _)| name)
        .collect()
}

/// A11Y-02 keyboard walk: on every page, Tab alone reaches every interactive control, the focus
/// order cycles (no trap), and every stop is a focusable element.
#[test]
fn tab_reaches_every_interactive_control_on_every_page() {
    let mut failures = Vec::new();
    for name in pages::all_pages() {
        let mut host = show(name);
        let page = shell::current_page().expect("page");
        assert!(!interactive_controls(&page).is_empty(), "{name}: no interactive control on the page");
        let stops = tab_cycle(&mut host, 0);
        assert!(stops.iter().all(|stop| is_focusable(stop)), "{name}: Tab focused a non-focusable element");
        let missing = unreached(&page, &stops);
        if !missing.is_empty() {
            failures.push(format!("{name}: Tab never reaches {missing:?}"));
        }
    }
    assert!(failures.is_empty(), "keyboard walk failures:\n{}", failures.join("\n"));
}

/// Shift+Tab reverses the whole Tab cycle, including the selected shell item
/// (WinUI `NavigationView::OnRepeaterGettingFocus`).
#[test]
fn shift_tab_walks_the_focus_order_backwards() {
    for name in ["Buttons", "Toggles", "TextInput", "RangeProgress", "Settings"] {
        let mut host = show(name);
        let page = shell::current_page().expect("page");
        let nav = host.content_root().xaml_root().content().expect("shell NavigationView");
        let Value::Object(selected) = NavigationView::selected_item(&nav) else {
            panic!("{name}: no selected shell item");
        };
        let mut expected = tab_cycle(&mut host, 0);
        let backward = tab_cycle(&mut host, VIRTUAL_KEY_MODIFIER_SHIFT);
        assert_eq!(expected.len(), backward.len(), "{name}: Shift+Tab visits as many stops as Tab");
        assert!(expected.iter().any(|stop| is_within(stop, &page)), "{name}: Tab reaches the page");
        assert!(backward.iter().any(|stop| stop.ptr_eq(&selected)), "{name}: Shift+Tab reaches the selected shell item");

        // NavigationView.cpp:2854-2955 redirects only in the repeater containing the
        // selection. With Settings in the footer, Tab enters the unselected main menu
        // at its first item and Shift+Tab at its last.
        if name == "Settings" {
            let Value::Object(footer) = NavigationView::settings_item(&nav) else { panic!("Settings item") };
            assert!(selected.ptr_eq(&footer), "Settings is selected in the footer");
            let menu = NavigationView::menu_items(&nav).expect("shell menu");
            let item = |index| match ItemCollection::get_at(&menu, index).expect("menu item") {
                Value::Object(item) => item,
                _ => panic!("expected a shell menu container"),
            };
            let first = item(0);
            let entry = expected.iter_mut().find(|stop| stop.ptr_eq(&first)).expect("Tab enters the first menu item");
            *entry = item(ItemCollection::size(&menu) - 1);
        }
        for (index, (expected, stop)) in expected.iter().rev().zip(&backward).enumerate() {
            assert!(stop.ptr_eq(expected), "{name}: stop {index} under Shift+Tab is not the reverse of Tab");
        }
    }
}

/// Tabs until the named page control holds focus.
fn tab_to(host: &mut HeadlessHost, name: &str) -> Strong<DependencyObject> {
    let page = shell::current_page().expect("page");
    let target = uno_element::FrameworkElement::find_name(&page, name).unwrap_or_else(|| panic!("no {name}"));
    for _ in 0..MAX_TAB_STOPS {
        key(host, VK_TAB, 0);
        if focused(host).is_some_and(|now| is_within(&now, &target)) {
            return target;
        }
    }
    panic!("Tab never reaches {name}");
}

extern "C" fn count_click(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    // SAFETY: `ctx` is the address of a `Cell<u32>` that outlives the handler (the test frame).
    unsafe { &*(ctx as *const Cell<u32>) }.set(unsafe { &*(ctx as *const Cell<u32>) }.get() + 1);
}

/// Enter and Space click a focused Button, RepeatButton and HyperlinkButton.
#[test]
fn enter_and_space_click_focused_buttons() {
    let mut host = show("Buttons");
    for name in ["DefaultButton", "Repeat", "Hyperlink"] {
        let button = tab_to(&mut host, name);
        let clicks = Cell::new(0u32);
        let token = UIElement::add_handler(
            &button,
            EventIndex(EVENT_BUTTONBASE_CLICK),
            count_click,
            &clicks as *const Cell<u32> as *mut c_void,
            None,
            false,
        );
        key(&mut host, VK_ENTER, 0);
        assert!(clicks.get() >= 1, "{name}: Enter clicks");
        let after_enter = clicks.get();
        key(&mut host, VK_SPACE, 0);
        assert!(clicks.get() > after_enter, "{name}: Space clicks");
        UIElement::remove_handler(&button, token);
    }
}

/// Space toggles a focused ToggleButton, CheckBox and ToggleSwitch, and checks a RadioButton.
#[test]
fn space_toggles_focused_toggle_controls() {
    let mut host = show("Toggles");
    for name in ["ToggleOff", "CheckUnchecked"] {
        let control = tab_to(&mut host, name);
        assert_eq!(ToggleButton::is_checked(&control), Some(false), "{name} starts unchecked");
        key(&mut host, VK_SPACE, 0);
        assert_eq!(ToggleButton::is_checked(&control), Some(true), "{name}: Space checks");
    }
    let radio = tab_to(&mut host, "RadioSecond");
    key(&mut host, VK_SPACE, 0);
    assert_eq!(ToggleButton::is_checked(&radio), Some(true), "RadioSecond: Space checks");
    let switch = tab_to(&mut host, "SwitchOff");
    assert!(!ToggleSwitch::is_on(&switch), "SwitchOff starts off");
    key(&mut host, VK_SPACE, 0);
    assert!(ToggleSwitch::is_on(&switch), "SwitchOff: Space turns it on");
}

/// Arrow keys step a focused Slider; Home and End jump to its Minimum and Maximum.
#[test]
fn arrows_home_and_end_drive_a_focused_slider() {
    let mut host = show("RangeProgress");
    let slider = tab_to(&mut host, "SliderDefault");
    let start = RangeBase::value(&slider);
    key(&mut host, VK_RIGHT, 0);
    assert!(RangeBase::value(&slider) > start, "Right increases the value");
    key(&mut host, VK_HOME, 0);
    assert_eq!(RangeBase::value(&slider), RangeBase::minimum(&slider), "Home -> Minimum");
    key(&mut host, VK_END, 0);
    assert_eq!(RangeBase::value(&slider), RangeBase::maximum(&slider), "End -> Maximum");
}

/// `element`'s bounds in window pixels (scale 1), as `(x, y, width, height)`.
fn window_rect(element: &Strong<DependencyObject>) -> (f64, f64, f64, f64) {
    let m = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    (m.offset_x, m.offset_y, size.width as f64 * m.m11, size.height as f64 * m.m22)
}

/// The RGBA pixels of `frame` inside `rect` grown by `pad`, clamped to the window.
fn crop(frame: &[u8], rect: (f64, f64, f64, f64), pad: f64) -> Vec<[u8; 4]> {
    let (width, height) = (shell::WINDOW.0 as i64, shell::WINDOW.1 as i64);
    let x0 = ((rect.0 - pad).floor() as i64).clamp(0, width);
    let y0 = ((rect.1 - pad).floor() as i64).clamp(0, height);
    let x1 = ((rect.0 + rect.2 + pad).ceil() as i64).clamp(0, width);
    let y1 = ((rect.1 + rect.3 + pad).ceil() as i64).clamp(0, height);
    let mut out = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * width + x) * 4) as usize;
            out.push([frame[i], frame[i + 1], frame[i + 2], frame[i + 3]]);
        }
    }
    out
}

/// The editor Grid, distinct from the template's chrome, hosts the display and caret.
fn editor_caret(field: &DependencyObject) -> Strong<DependencyObject> {
    let content = Control::get_template_child(field, "ContentElement").expect("ContentElement");
    let Value::Object(grid) = ContentControl::content(&content) else { panic!("editor content") };
    assert_eq!(grid.type_index(), TypeIndex(TYPE_GRID));
    assert_eq!(VisualTreeHelper::get_children_count(&grid), 2);
    let display = VisualTreeHelper::get_child(&grid, 0).expect("display");
    assert_eq!(display.type_index(), TypeIndex(TYPE_TEXTBLOCK));
    let caret = VisualTreeHelper::get_child(&grid, 1).expect("caret");
    assert_eq!(caret.type_index(), TypeIndex(TYPE_BORDER));
    caret
}

/// Match the Win32 host's root_visual_background behind the unpremultiplied headless pixels.
fn window_background() -> Color {
    if high_contrast() {
        let Some(Value::Struct(StructValue::Color(color))) = system_resource("SystemColorWindowColor") else {
            panic!("missing HighContrast window color");
        };
        color
    } else {
        let level = if effective_base_theme() == Theme::Light { 255 } else { 0 };
        Color::from_argb(255, level, level, level)
    }
}

fn luminance([r, g, b, a]: [u8; 4], background: Color) -> f64 {
    let alpha = f64::from(a) / 255.0;
    let linear = |channel: u8, base: u8| {
        let c = (alpha * f64::from(channel) + (1.0 - alpha) * f64::from(base)) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * linear(r, background.r) + 0.7152 * linear(g, background.g) + 0.0722 * linear(b, background.b)
}

/// Sample only the single caret column after the last glyph. The hidden frame supplies
/// the actual field color at exactly those pixels, independent of the whole-sheet tolerance.
fn blink_contrast(host: &mut HeadlessHost, field: &Strong<DependencyObject>, theme: &str, step: usize) -> bool {
    let caret = editor_caret(field);
    let visible_bounds = || is_visible(&caret).then(|| window_rect(&caret));
    let capture = |host: &HeadlessHost| {
        assert!(focused(host).is_some_and(|now| now.ptr_eq(field)));
        let page = shell::current_page().expect("page");
        let password = FrameworkElement::find_name(&page, "PasswordFilled").expect("PasswordFilled");
        assert_masked(&password);
        let state = if is_visible(&caret) { "on" } else { "off" };
        let file = format!("{}-{step}-{theme}-{state}.png", name_of(field));
        host.write_png(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(file)).expect("masked capture");
        host.pixels()
    };
    let first = capture(host);
    let before = visible_bounds();
    host.pump_frames(32).expect("530 ms blink half-period");
    let second = capture(host);
    let (on, off, rect) = match (before, visible_bounds()) {
        (Some(rect), None) => (first, second, rect),
        (None, Some(rect)) => (second, first, rect),
        _ => panic!("{theme}: missing blink"),
    };
    let (x, y, w, h) = rect;
    let (left, top, width, height) = window_rect(field);
    assert!(w == 1.0 && h > 1.0 && are_all_ancestors_visible(&caret), "{theme}: {rect:?}");
    assert!(x > left && y > top && x + w < left + width && y + h < top + height);
    assert!(x >= 0.0 && y >= 0.0 && x + w <= shell::WINDOW.0 as f64 && y + h <= shell::WINDOW.1 as f64);
    let background = window_background();
    let mut changed = 0;
    let mut run = 0;
    let mut longest = 0;
    let mut peak = 1.0_f64;
    let column = (x.round(), y.round(), 1.0, h.round());
    let right = (column.0 + 1.0, column.1, column.2, column.3);
    let hidden = crop(&off, column, 0.0);
    assert_eq!(hidden.len(), column.3 as usize, "clipped caret column");
    assert_eq!(hidden, crop(&off, right, 0.0), "caret must end over blank field pixels");
    for (ink, base) in crop(&on, column, 0.0).into_iter().zip(hidden) {
        changed += usize::from(ink != base);
        let a = luminance(ink, background);
        let b = luminance(base, background);
        let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
        peak = peak.max(ratio);
        run = if ratio >= 3.0 { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    eprintln!("{} {theme} {rect:?}: {changed} changed, {longest} consecutive >= 3:1, peak {peak:.2}:1", name_of(field));
    f64::from(longest * 2) >= h
}

fn assert_masked(field: &DependencyObject) {
    assert!(!PasswordBox::is_password_revealed(field));
    assert!(PasswordBox::display_text(field).as_deref() == Some("●●●●●●"), "expected six masks");
}

fn solid_brush(element: &DependencyObject, property: u32) -> Strong<DependencyObject> {
    let Value::Object(brush) = element.get_value(PropertyIndex(property)) else { panic!("missing brush") };
    assert!(SolidColorBrush::color(&brush).is_some());
    brush
}

fn local_foreground(host: &mut HeadlessHost, field: &Strong<DependencyObject>) {
    let caret = editor_caret(field);
    let background = || solid_brush(&caret, PROP_BORDER_BACKGROUND);
    let foreground = PropertyIndex(PROP_CONTROL_FOREGROUND);
    let theme = SolidColorBrush::color(&solid_brush(field, PROP_CONTROL_FOREGROUND)).expect("theme color");
    field.set_value(foreground, Value::Object(LinearGradientBrush::create())).expect("gradient foreground");
    assert_eq!(SolidColorBrush::color(&background()), Some(Color { a: 255, ..theme }));
    let source = SolidColorBrush::from_string("#42123456").expect("translucent brush");
    field.set_value(foreground, Value::Object(source.clone())).expect("local foreground");
    assert_eq!(SolidColorBrush::color(&background()), Some(Color::from_argb(255, 18, 52, 86)));
    assert_eq!(SolidColorBrush::color(&source), Some(Color::from_argb(66, 18, 52, 86)));

    // A brush resource can change color in place without replacing the owner's Foreground.
    let updated = Color::from_argb(70, 80, 24, 16);
    source.set_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), Value::Struct(StructValue::Color(updated))).unwrap();
    host.pump_frames(64).expect("full blink");
    let copy = background();
    assert_eq!(SolidColorBrush::color(&copy), Some(Color { a: 255, ..updated }));
    assert_eq!(SolidColorBrush::color(&source), Some(updated));
    host.pump_frames(64).expect("unchanged blink");
    assert!(copy.ptr_eq(&background()), "unchanged blinks reuse the brush");

    field.clear_value(foreground).expect("clear foreground");
    assert_eq!(SolidColorBrush::color(&solid_brush(field, PROP_CONTROL_FOREGROUND)), Some(theme));
    assert_eq!(SolidColorBrush::color(&background()), Some(Color { a: 255, ..theme }));
}

fn live_caret_contrast(name: &str, check_model: fn(&DependencyObject)) {
    let mut host = show("TextInput");
    let page = shell::current_page().expect("page");
    let field = FrameworkElement::find_name(&page, name).expect("editor");
    let (x, y, w, h) = window_rect(&field);
    host.mouse().tap(&mut host, x + w / 2.0, y + h / 2.0).expect("focus editor");
    key(&mut host, VK_END, 0);
    let mut failures = Vec::new();
    for (step, theme) in ["light", "dark", "highcontrast", "light"].into_iter().enumerate() {
        settings::apply(&CatalogSettings::DEFAULT.with_theme(theme).expect("theme"));
        host.pump_frames(6).expect("settle theme");
        check_model(&field);
        if !blink_contrast(&mut host, &field, theme, step) {
            failures.push(theme);
        }
        check_model(&field);
    }
    assert!(failures.is_empty(), "insufficient caret contrast in {failures:?}");
    local_foreground(&mut host, &field);
    assert!(focused(&host).is_some_and(|now| now.ptr_eq(&field)));
    check_model(&field);
    key(&mut host, VK_TAB, 0);
    assert!(focused(&host).is_some_and(|now| !is_within(&now, &field)));
    for _ in 0..2 {
        assert!(!is_visible(&editor_caret(&field)), "caret visible after blur");
        host.pump_frames(32).expect("after blur");
    }
    check_model(&field);
}

#[test]
fn text_box_live_caret_contrast() {
    live_caret_contrast("TextFilled", |field| {
        assert_eq!(TextBox::text(field), "Hello, Uno");
        assert_eq!((TextBox::selection_start(field), TextBox::selection_length(field)), (10, 0));
    });
}

#[test]
fn password_box_live_caret_contrast() {
    live_caret_contrast("PasswordFilled", |field| {
        assert_masked(field);
        assert!(PasswordBox::password(field) == "secret", "dummy password changed");
        assert_eq!(PasswordBox::selection(field), (6, 0));
    });
}

/// Keyboard focus shows the system focus visual (outer and inner rectangles in the focus
/// overlay) and the pixels around the focused control change, on every page.
#[test]
fn keyboard_focus_shows_a_visible_focus_visual_on_every_page() {
    for name in pages::all_pages() {
        let mut host = show(name);
        let before = host.pixels();
        key(&mut host, VK_TAB, 0);
        let target = focused(&host).unwrap_or_else(|| panic!("{name}: Tab focuses something"));
        assert_eq!(
            host.content_root().focus_overlay().children().count(),
            2,
            "{name}: keyboard focus shows the outer and inner focus rectangles"
        );
        let rect = window_rect(&target);
        assert!(crop(&before, rect, 3.0) != crop(&host.pixels(), rect, 3.0), "{name}: the focus visual is drawn");
    }
}

/// The visible, non-empty TextBlocks of the current page that lie fully inside the window.
fn visible_text_blocks() -> Vec<(String, Strong<DependencyObject>)> {
    let page = shell::current_page().expect("page");
    let (width, height) = (shell::WINDOW.0 as f64, shell::WINDOW.1 as f64);
    descendants(&page)
        .into_iter()
        .filter(|element| is_assignable_from(TypeIndex(TYPE_TEXTBLOCK), element.type_index()))
        .filter_map(|element| match element.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)) {
            Value::Str(text) if !text.trim().is_empty() => Some((text.to_string(), element)),
            _ => None,
        })
        .filter(|(_, element)| is_visible(element) && are_all_ancestors_visible(element))
        .filter(|(_, element)| {
            let (x, y, w, h) = window_rect(element);
            w >= 1.0 && h >= 1.0 && x >= 0.0 && y >= 0.0 && x + w <= width && y + h <= height
        })
        .collect()
}

/// One recorded rendering gap the theme / text-scale checks report (A11Y-02 ratchet): a failure
/// that matches a gap is expected, any other failure fails the test, and a gap that no longer
/// reproduces fails it too so the entry is removed when the gap is fixed. Every entry is listed,
/// with its owner, in tracking/deviations/08-21-a11y-scope.md (08-31: tracking/deviations/08-31-catalog-oracle.md).
struct KnownGap {
    page: Option<&'static str>,
    mode: Option<&'static str>,
    text: fn(&str) -> bool,
    reason: &'static str,
}

const INVISIBLE_GAPS: &[KnownGap] = &[
    KnownGap {
        page: Some("NavigationView"),
        mode: Some("highcontrast"),
        text: |t| matches!(t, "Home" | "Mail"),
        reason: "not a defect: the closed LeftCompact pane clips its item labels to CompactPaneLength, as WinUI does (SplitView PaneClipRectangle, 08-41 deviation)",
    },
];

const CLIPPED_GAPS: &[KnownGap] = &[
    KnownGap {
        page: Some("NavigationView"),
        mode: None,
        text: |t| matches!(t, "Home" | "Mail"),
        reason: "not a defect: the closed LeftCompact pane clips its item labels to CompactPaneLength, as WinUI does (SplitView PaneClipRectangle, 08-41 deviation)",
    },
];

/// Splits `failures` (page, mode, text) into unexpected ones and checks every gap still occurs.
fn ratchet(what: &str, failures: &[(String, &str, String)], gaps: &[KnownGap]) {
    let matches = |gap: &KnownGap, (page, mode, text): &(String, &str, String)| {
        gap.page.is_none_or(|p| p == page) && gap.mode.is_none_or(|m| m == *mode) && (gap.text)(text)
    };
    let unexpected: Vec<String> = failures
        .iter()
        .filter(|failure| !gaps.iter().any(|gap| matches(gap, failure)))
        .map(|(page, mode, text)| format!("{page} [{mode}]: text {text:?} is {what}"))
        .collect();
    assert!(unexpected.is_empty(), "{what} text:\n{}", unexpected.join("\n"));
    let stale: Vec<&str> = gaps
        .iter()
        .filter(|gap| !failures.iter().any(|failure| matches(gap, failure)))
        .map(|gap| gap.reason)
        .collect();
    assert!(stale.is_empty(), "recorded {what}-text gaps no longer reproduce (remove them): {stale:?}");
}

/// A11Y-02 themes: under Light, Dark and HighContrast every visible text run on every page draws
/// (its pixels are not one flat colour, so the foreground differs from what is behind it), except
/// the recorded gaps.
#[test]
fn themes_leave_no_invisible_text_on_any_page() {
    let mut failures = Vec::new();
    for name in pages::all_pages() {
        let mut host = show(name);
        for theme in ["light", "dark", "highcontrast"] {
            settings::apply(&CatalogSettings::DEFAULT.with_theme(theme).expect("theme"));
            host.run_until_idle().expect("settles");
            let frame = host.pixels();
            for (text, element) in visible_text_blocks() {
                let mut colors = crop(&frame, window_rect(&element), 0.0);
                colors.sort_unstable();
                colors.dedup();
                if colors.len() < 2 {
                    failures.push((name.to_string(), theme, text));
                }
            }
        }
    }
    ratchet("invisible", &failures, INVISIBLE_GAPS);
}

/// A11Y-02 text scale: at 100%, 150% and 200% no visible text run on any page is arranged
/// smaller than it measured (`needs_clip`, WinUI `SetRequiresClip`), so no text is cut off,
/// except the recorded gaps.
#[test]
fn text_scales_leave_no_clipped_text_on_any_page() {
    let mut failures = Vec::new();
    for name in pages::all_pages() {
        let mut host = show(name);
        for scale in ["100", "150", "200"] {
            settings::apply(&CatalogSettings::DEFAULT.with_text_scale(scale).expect("scale"));
            host.run_until_idle().expect("settles");
            for (text, element) in visible_text_blocks() {
                if UIElement::needs_clip(&element) {
                    failures.push((name.to_string(), scale, text));
                }
            }
        }
    }
    ratchet("clipped", &failures, CLIPPED_GAPS);
}
