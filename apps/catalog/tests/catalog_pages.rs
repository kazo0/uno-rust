//! The catalog pages (SC1, A11Y-02): the NavigationView/Frame shell loads each embedded XAML
//! family page through the Phase 6 loader under the Fluent theme and renders it headlessly.

#[path = "../src/pages.rs"]
#[allow(dead_code)]
mod pages;
#[path = "../src/settings.rs"]
#[allow(dead_code)]
mod settings;
#[path = "../src/shell.rs"]
#[allow(dead_code)]
mod shell;

use std::collections::{BTreeMap, BTreeSet};

use uno_base::Strong;
use uno_element::buttons::ToggleButton;
use uno_element::scrolling::{ScrollBar, ScrollViewer};
use uno_element::{Control, FrameworkElement, UIElement, VisualState, VisualStateGroup, VisualStateManager, VisualTreeHelper};
use uno_element::navigation::Frame;
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::{PropertyIndex, type_by_name, type_info};
use uno_meta::tables::{PROP_BUTTON_FLYOUT, PROP_FRAMEWORKELEMENT_ACTUALWIDTH};
use uno_props::{DependencyObject, Theme, Value};
use settings::CatalogSettings;

/// A headless host showing the catalog shell on page `name`, run until idle.
fn show(name: &str) -> HeadlessHost {
    show_at(name, shell::WINDOW)
}

/// [`show`] in a window of `width` x `height`.
fn show_at(name: &str, (width, height): (f32, f32)) -> HeadlessHost {
    let mut host = HeadlessHost::new(width, height, 1.0).expect("host");
    host.set_content(shell::startup().expect("shell")).expect("content");
    shell::navigate(name).unwrap_or_else(|e| panic!("navigate to {name}: {e}"));
    host.run_until_idle().unwrap_or_else(|e| panic!("{name} settles: {e}"));
    host
}

/// Distinct RGBA values in a rendered frame.
fn distinct_colors(pixels: &[u8]) -> usize {
    let mut colors: Vec<[u8; 4]> = pixels.as_chunks::<4>().0.to_vec();
    colors.sort_unstable();
    colors.dedup();
    colors.len()
}

/// Tracer: the shell navigates its Frame to the registered Buttons page type, the page's XAML
/// loads into it, and the headless host writes a non-blank PNG.
#[test]
fn buttons_page_renders_through_the_shell() {
    let host = show("Buttons");
    let frame = shell::frame().expect("frame");
    assert_eq!(Frame::source_page_type(&frame), pages::page_type("Buttons"), "SourcePageType is the registered type");
    assert!(shell::current_page().is_some(), "the frame shows a page");

    let out = std::env::temp_dir().join(format!("catalog-buttons-{}.png", std::process::id()));
    host.write_png(&out).expect("write PNG");
    let bytes = std::fs::read(&out).expect("read PNG");
    let _ = std::fs::remove_file(&out);
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "PNG header");
    assert!(distinct_colors(&host.pixels()) > 8, "the page is not blank");
}

/// The named element `name` on the current page.
fn named(name: &str) -> Strong<DependencyObject> {
    let page = shell::current_page().expect("page");
    FrameworkElement::find_name(&page, name).unwrap_or_else(|| panic!("no {name} on the page"))
}

fn actual_width(element: &DependencyObject) -> f64 {
    match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_ACTUALWIDTH)) {
        Value::F64(width) => width,
        other => panic!("ActualWidth is {other:?}"),
    }
}

/// Applies `settings` through the catalog settings path and renders the next idle frame.
fn apply(host: &mut HeadlessHost, settings: &CatalogSettings) -> Vec<u8> {
    settings::apply(settings);
    host.run_until_idle().expect("settles after the settings change");
    host.pixels()
}

/// D-04: Dark and HighContrast each change the rendered page through the settings path.
/// (A round trip back to Light is not compared pixel-exact: two pre-existing gaps leave
/// differences, see deferred-items.md: CheckBox checked-state visuals are lost on a theme walk,
/// and the AcrylicBrush pane background, deferred to v2, keeps its HighContrast value.)
#[test]
fn theme_settings_change_the_rendered_page() {
    let mut host = show("Buttons");
    let light = host.pixels();
    let base = CatalogSettings::DEFAULT;
    let dark = apply(&mut host, &base.with_theme("dark").expect("dark"));
    assert!(light != dark, "Dark changes the page");
    let high_contrast = apply(&mut host, &base.with_theme("highcontrast").expect("highcontrast"));
    assert!(high_contrast != light && high_contrast != dark, "HighContrast changes the page");
}

/// A11Y-02 (deferred-items 08-20, 08-36): under HighContrast the page background brush is the
/// window colour. Fluent's HighContrast `ApplicationPageBackgroundThemeBrush` is
/// `{ThemeResource SystemColorWindowColor}` (Common_themeresources.xaml:42), which resolves to
/// the provider's high-contrast window colour (Windows' COLOR_WINDOW, `FrameworkTheming`
/// `GetHwndBackground`, FrameworkTheming.cpp:315-331), and it re-resolves on a live switch. The
/// bare catalog `Page` sets no `Background`, so, as in the Uno HighContrast references (whose
/// empty page area stays transparent; their opaque `SystemColorWindowColor` pixels are the
/// TextBlock backplates behind each text run), the page itself paints nothing.
#[test]
fn high_contrast_page_background_is_window_color() {
    let mut host = show("Settings");
    let base = CatalogSettings::DEFAULT;
    let page_background = |page: &DependencyObject| -> Option<uno_types::Color> {
        let theme = match uno_props::effective_theme(page) {
            Theme::None => uno_styling::framework_theming::effective_base_theme(),
            theme => theme,
        };
        match uno_styling::lookup(
            page,
            &uno_styling::ResourceKey::string("ApplicationPageBackgroundThemeBrush"),
            theme,
            uno_styling::framework_theming::high_contrast(),
        )? {
            Value::Object(brush) => uno_props::SolidColorBrush::color(&brush),
            _ => None,
        }
    };
    let window_color = || match uno_styling::framework_theming::system_resource("SystemColorWindowColor") {
        Some(Value::Struct(uno_props::StructValue::Color(color))) => color,
        other => panic!("SystemColorWindowColor is {other:?}"),
    };

    apply(&mut host, &base.with_theme("highcontrast").expect("highcontrast"));
    let page = shell::current_page().expect("page");
    let black = uno_types::Color { a: 0xFF, r: 0, g: 0, b: 0 };
    assert_eq!(window_color(), black, "the HighContrast Black window colour");
    assert_eq!(page_background(&page), Some(black), "HighContrast page background = SystemColorWindowColor");
    assert_eq!(
        page.get_value(PropertyIndex(uno_meta::tables::PROP_CONTROL_BACKGROUND)),
        Value::Null,
        "the bare page sets no Background, like the Uno reference"
    );

    // Light -> HighContrast -> Light: the brush follows the live switch both ways.
    apply(&mut host, &base);
    assert_ne!(page_background(&page), Some(black), "Light page background is not the window colour");
    apply(&mut host, &base.with_theme("highcontrast").expect("highcontrast"));
    assert_eq!(page_background(&page), Some(black), "HighContrast again");
}

/// D-04: text scale 150% and 200% re-lay out text (the button grows with its label) and change
/// the rendered page.
#[test]
fn text_scale_settings_relayout_text() {
    let mut host = show("Buttons");
    let button = named("DefaultButton");
    let mut width = actual_width(&button);
    let mut pixels = host.pixels();
    for text in ["150", "200"] {
        let next = apply(&mut host, &CatalogSettings::DEFAULT.with_text_scale(text).expect("scale"));
        let next_width = actual_width(&button);
        assert!(next_width > width, "{text}%: the button re-measures wider ({next_width} > {width})");
        assert!(pixels != next, "{text}%: the page changes");
        width = next_width;
        pixels = next;
    }
}

/// The Settings page drives the same path: checking its radio buttons (as a click or keyboard
/// selection does) changes the applied settings and the rendered frame.
#[test]
fn settings_page_radio_buttons_apply_the_settings() {
    let mut host = show("Settings");
    assert_eq!(ToggleButton::is_checked(&named("ThemeLight")), Some(true), "Light is checked");
    assert_eq!(ToggleButton::is_checked(&named("TextScale100")), Some(true), "100% is checked");
    let light = host.pixels();

    ToggleButton::set_is_checked(&named("ThemeDark"), Some(true)).expect("check Dark");
    host.run_until_idle().expect("settles");
    assert_eq!(settings::current().base_theme, Theme::Dark);
    assert!(light != host.pixels(), "Dark changes the frame");

    ToggleButton::set_is_checked(&named("ThemeHighContrast"), Some(true)).expect("check HighContrast");
    host.run_until_idle().expect("settles");
    assert!(settings::current().high_contrast);

    let before = host.pixels();
    ToggleButton::set_is_checked(&named("TextScale200"), Some(true)).expect("check 200%");
    host.run_until_idle().expect("settles");
    assert_eq!(settings::current().text_scale, 2.0);
    assert!(before != host.pixels(), "200% changes the frame");
}

/// Opening the Settings page checks the buttons of the current settings and applies nothing: the
/// text scale set behind the catalog's back would go back to 150% if it did.
#[test]
fn opening_the_settings_page_applies_nothing() {
    let start = CatalogSettings::DEFAULT.with_theme("dark").and_then(|s| s.with_text_scale("150")).expect("settings");
    let mut host = show("Buttons");
    apply(&mut host, &start);
    uno_text::set_text_scale_factor(1.25);
    shell::navigate("Settings").expect("navigate");
    host.run_until_idle().expect("settles");
    assert_eq!(ToggleButton::is_checked(&named("ThemeDark")), Some(true), "Dark is checked");
    assert_eq!(ToggleButton::is_checked(&named("TextScale150")), Some(true), "150% is checked");
    assert_eq!(settings::current(), start);
    assert_eq!(uno_text::text_scale_factor(), 1.25, "no setting was applied");
}

/// The point that the idle window of the browser measurement clicks (`idleWindow` in
/// tools/wasm/scenarios/measure.mjs).
fn idle_click_point() -> (f64, f64) {
    let script = include_str!("../../../tools/wasm/scenarios/measure.mjs");
    let point = script.split_once("const at = { x: ").and_then(|(_, rest)| rest.split_once(" }"));
    let (x, y) = point.and_then(|(point, _)| point.split_once(", y: ")).expect("`const at = { x: .., y: .. }` in measure.mjs");
    (x.parse().expect("x is a number"), y.parse().expect("y is a number"))
}

/// The measurement opens TextInput in the browser's 1100x800 viewport and then watches the page at
/// rest: no scroll bar of the navigation pane may wait to hide.
#[test]
fn the_idle_measurement_opens_text_input_and_leaves_the_pane_at_rest() {
    let mut host = show_at("Buttons", (1100.0, 800.0));
    let (x, y) = idle_click_point();
    host.mouse().tap(&mut host, x, y).expect("click");
    host.pump_frames(60).expect("frames");
    let frame = shell::frame().expect("frame");
    let shown = Frame::source_page_type(&frame).and_then(type_info).map(|info| info.name().to_string());
    let expected = pages::page_type("TextInput").and_then(type_info).map(|info| info.name().to_string());
    assert_eq!(shown, expected, "the page after the click at ({x}, {y})");

    let mut root = frame;
    while let Some(parent) = VisualTreeHelper::get_parent(&root) {
        root = parent;
    }
    let mut viewers = 0;
    for viewer in elements_of(&root).iter().filter(|element| short_name(element) == "ScrollViewer") {
        let origin = UIElement::transform_to_visual(viewer, None);
        let size = UIElement::render_size(viewer);
        let (left, top) = (origin.offset_x, origin.offset_y);
        if x < left || y < top || x >= left + f64::from(size.width) || y >= top + f64::from(size.height) {
            continue;
        }
        viewers += 1;
        assert_eq!(ScrollViewer::scrollable_height(viewer), 0.0, "the pane has nothing to scroll");
        let bar = Control::get_template_child(viewer, "VerticalScrollBar").expect("its bar");
        assert_eq!(ScrollBar::indicator_mode(&bar), 0, "its bar is hidden");
    }
    assert!(viewers > 0, "the click is on a ScrollViewer of the pane");
}

// ---- family pages (SC1, A11Y-02) ---------------------------------------------------------------

/// The page `root` and every visual descendant, plus each button's `Flyout` (flyouts are not in
/// the visual tree until shown).
fn elements_of(root: &Strong<DependencyObject>) -> Vec<Strong<DependencyObject>> {
    let mut out = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(element) = stack.pop() {
        if let Value::Object(flyout) = element.get_value(PropertyIndex(PROP_BUTTON_FLYOUT)) {
            out.push(flyout);
        }
        let count = VisualTreeHelper::get_children_count(&element);
        stack.extend((0..count as i32).filter_map(|index| VisualTreeHelper::get_child(&element, index)));
        out.push(element);
    }
    out
}

/// `Microsoft.UI.Xaml.Controls.Button` -> `Button`.
fn short_name(element: &DependencyObject) -> String {
    type_info(element.type_index()).map_or_else(String::new, |info| info.name().rsplit('.').next().unwrap_or("").to_string())
}

/// The template contracts (`crates/uno-theme-fluent/tests/contract/*.json`, CTRL-04) by control
/// type name.
fn contracts() -> BTreeMap<String, serde_json::Value> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/uno-theme-fluent/tests/contract");
    std::fs::read_dir(dir)
        .expect("contract directory")
        .map(|entry| {
            let text = std::fs::read_to_string(entry.expect("entry").path()).expect("contract file");
            let json: serde_json::Value = serde_json::from_str(&text).expect("contract JSON");
            (json["type"].as_str().expect("contract type").to_string(), json)
        })
        .collect()
}

/// The contract's parts (by name and type) and states (by group) checked on a live, templated
/// control: the page renders the control with its real Fluent template.
fn contract_failures(control: &DependencyObject, contract: &serde_json::Value) -> Vec<String> {
    let mut failures = Vec::new();
    for part in contract["parts"].as_array().into_iter().flatten() {
        let (name, type_name) = (part["name"].as_str().unwrap_or(""), part["type"].as_str().unwrap_or(""));
        let found = if name == "(template root)" {
            Control::template_root(control)
        } else {
            Control::get_template_child(control, name)
        };
        match found {
            Some(found) if type_by_name(type_name) == Some(found.type_index()) => {}
            Some(found) => failures.push(format!("part {name} is a {}, expected {type_name}", short_name(&found))),
            None => failures.push(format!("part {name} is missing")),
        }
    }
    let groups = Control::template_root(control).map(|root| VisualStateManager::visual_state_groups(&root)).unwrap_or_default();
    for state in contract["states"].as_array().into_iter().flatten() {
        let (group_name, state_name) = (state["group"].as_str().unwrap_or(""), state["name"].as_str().unwrap_or(""));
        let in_group = groups.iter().any(|group| {
            VisualStateGroup::name(group).as_deref() == Some(group_name)
                && VisualStateGroup::states(group).iter().any(|s| VisualState::name(s).as_deref() == Some(state_name))
        });
        if !in_group {
            failures.push(format!("state {group_name}.{state_name} is missing"));
        }
    }
    failures
}

/// Loads family page `name` in the shell, checks that every control family in `required` is on
/// it, that every templated control with a template contract passes it, and that the page
/// renders.
fn check_page(name: &str, required: &[&str]) {
    let host = show(name);
    let page = shell::current_page().expect("page");
    let elements = elements_of(&page);
    let present: BTreeSet<String> = elements.iter().map(|element| short_name(element)).collect();
    for family in required {
        assert!(present.contains(*family), "{name}: no {family} on the page");
    }
    let contracts = contracts();
    let mut failures = Vec::new();
    let mut checked = 0;
    for element in &elements {
        let Some(info) = type_info(element.type_index()) else { continue };
        // Page-authored controls only: a template part (ToggleSwitch's thumb, AutoSuggestBox's
        // TextBox) wears its owner's style, not the default style the contract describes.
        if let Some(contract) = contracts.get(info.name())
            && Control::template_root(element).is_some()
            && uno_props::namescope::templated_parent(element).is_none()
        {
            checked += 1;
            failures.extend(contract_failures(element, contract).into_iter().map(|f| format!("{}: {f}", short_name(element))));
        }
    }
    assert!(checked > 0, "{name}: no templated control with a contract");
    assert!(failures.is_empty(), "{name}: template contracts fail:\n{}", failures.join("\n"));
    assert!(distinct_colors(&host.pixels()) > 8, "{name}: the page is blank");
}

#[test]
fn buttons_page() {
    check_page("Buttons", &["Button", "RepeatButton", "HyperlinkButton"]);
}

#[test]
fn toggles_page() {
    check_page("Toggles", &["ToggleButton", "CheckBox", "RadioButton", "ToggleSwitch"]);
}

#[test]
fn range_progress_page() {
    check_page("RangeProgress", &["Slider", "ProgressBar", "ProgressRing"]);
}

#[test]
fn text_input_page() {
    check_page("TextInput", &["TextBox", "PasswordBox", "NumberBox", "AutoSuggestBox"]);
}

#[test]
fn lists_page() {
    check_page("Lists", &["ListBox", "ListView", "GridView", "FlipView"]);
}

/// Scrolls the Lists page from its start to its end and back, calling `check` with the settled
/// page offset at every step.
fn scroll_lists_page(host: &mut HeadlessHost, mut check: impl FnMut(f64)) {
    use uno_element::scrolling::ScrollViewer;
    let mut scroller = named("SampleListBox");
    while short_name(&scroller) != "ScrollViewer" {
        scroller = VisualTreeHelper::get_parent(&scroller).expect("the page's ScrollViewer");
    }
    let end = ScrollViewer::scrollable_height(&scroller);
    assert!(end > 0.0, "the page scrolls");
    for step in [0.0, 0.25, 0.5, 0.75, 1.0, 0.75, 0.5, 0.25, 0.0] {
        let offset = end * step;
        ScrollViewer::change_view_with_animation(&scroller, None, Some(offset), None, true).expect("ChangeView");
        host.run_until_idle().expect("settles after a scroll");
        assert_eq!(ScrollViewer::vertical_offset(&scroller), offset);
        check(offset);
    }
}

/// A short window hides the page's lists behind the page's own ScrollViewer. Every list keeps
/// all its items at their normal places, wherever the page is scrolled.
fn check_hidden_lists_keep_their_items(window: (f32, f32)) {
    use uno_element::{ContentControl, ItemsControl, UIElement};
    let mut host = show_at("Lists", window);
    let lists: [(&str, bool, &[&str]); 2] = [
        ("SampleGridView", true, &["One", "Two", "Three", "Four"]),
        ("SampleListView", false, &["Inbox", "Drafts", "Sent"]),
    ];
    scroll_lists_page(&mut host, |offset| {
        for (list, in_a_row, items) in lists {
            let list_view = named(list);
            for (index, item) in items.iter().enumerate() {
                let context = format!("{window:?}, page at {offset}: {list} item {index}");
                let container = ItemsControl::container_from_index(&list_view, index as u32)
                    .unwrap_or_else(|| panic!("{context} has no container"));
                assert_eq!(ContentControl::content(&container), Value::Str((*item).into()), "{context}");
                let slot = UIElement::layout_slot(&container).unwrap_or_else(|| panic!("{context} is not arranged"));
                assert!(slot.width > 0.0 && slot.height > 0.0, "{context}: {slot:?}");
                let expected = if in_a_row {
                    (index as f32 * slot.width, 0.0)
                } else {
                    (0.0, index as f32 * slot.height)
                };
                assert_eq!((slot.x, slot.y), expected, "{context}");
            }
        }
    });
}

#[test]
fn lists_page_keeps_hidden_items_at_800x500() {
    check_hidden_lists_keep_their_items((800.0, 500.0));
}

#[test]
fn lists_page_keeps_hidden_items_at_800x300() {
    check_hidden_lists_keep_their_items((800.0, 300.0));
}

/// Sticky headers follow the list's own scroller: scrolling the page moves the whole list, its
/// first header included.
#[test]
fn page_scroll_leaves_the_first_group_header_in_place() {
    use uno_element::{ItemsControl, ModernCollectionBasePanel, UIElement};
    let mut host = show_at("Lists", (800.0, 500.0));
    let mut first = None;
    scroll_lists_page(&mut host, |offset| {
        let list = named("GroupedListView");
        let panel = ItemsControl::items_panel_root(&list).expect("the grouped list's panel");
        let header = ModernCollectionBasePanel::header_from_index(&panel, 0)
            .unwrap_or_else(|| panic!("page at {offset}: no first header"));
        let matrix = UIElement::transform_to_visual(&header, Some(&list));
        let position = (matrix.offset_x, matrix.offset_y);
        assert_eq!(position, *first.get_or_insert(position), "page at {offset}");
    });
}

#[test]
fn dropdowns_page() {
    check_page("Dropdowns", &["ComboBox", "AutoSuggestBox"]);
}

#[test]
fn flyouts_dialogs_page() {
    check_page("FlyoutsDialogs", &["Flyout", "MenuFlyout", "ContentDialog"]);
}

mod dialog {
    use super::*;
    use std::cell::RefCell;
    use std::ffi::c_void;
    use uno_element::automation::uia_pattern_provider::{PATTERN_INVOKE, PATTERN_WINDOW, window};
    use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};
    use uno_element::dialogs::content_dialog::{ContentDialog, ContentDialogClosedEventArgs, ContentDialogResult};
    use uno_element::keyboard::VIRTUAL_KEY_MODIFIER_SHIFT;
    use uno_element::{FocusManager, Popup, RoutedEventArgs, UIElement};
    use uno_host::input_event::{InputEvent, InputKind};
    use uno_meta::tables::{PROP_FRAMEWORKELEMENT_NAME, PROP_TEXTBLOCK_TEXT, TYPE_TEXTBLOCK};

    const VK_TAB: u32 = 9;
    const VK_ENTER: u32 = 13;
    const VK_ESCAPE: u32 = 27;
    const VK_SPACE: u32 = 32;

    fn launcher(host: &HeadlessHost) -> Option<Strong<DependencyObject>> {
        let nav = host.content_root().xaml_root().content().expect("NavigationView");
        elements_of(&nav).into_iter().find(|element| {
            element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)) == Value::Str("ShowDialogButton".into())
        })
    }

    fn part(dialog: &DependencyObject, name: &str) -> Strong<DependencyObject> {
        Control::get_template_child(dialog, name).unwrap_or_else(|| panic!("missing {name}"))
    }

    fn focused(host: &HeadlessHost, target: &Strong<DependencyObject>) -> bool {
        FocusManager::get_focused_element(&host.content_root().xaml_root()).is_some_and(|f| f.ptr_eq(target))
    }

    fn key(host: &mut HeadlessHost, vk: u32) {
        key_with(host, vk, 0);
    }

    fn key_with(host: &mut HeadlessHost, vk: u32, modifiers: u32) {
        thread_local! {
            static TIME: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
        }
        for kind in [InputKind::KeyDown, InputKind::KeyUp] {
            let time = TIME.with(|t| t.replace(t.get() + 16_000_000));
            host.input(&InputEvent::new(kind, time).with_key(vk, 0, 1).with_modifiers(modifiers)).expect("key");
        }
        host.pump_frames(20).expect("settle transitions");
    }

    fn tap(host: &mut HeadlessHost, target: &Strong<DependencyObject>) {
        let (x, y, w, h) = rect(target);
        host.mouse().tap(host, x + w / 2.0, y + h / 2.0).expect("mouse tap");
        host.pump_frames(20).expect("settle after tap");
    }

    fn tab_to_launcher(host: &mut HeadlessHost) -> Strong<DependencyObject> {
        let button = launcher(host).expect("ShowDialogButton in the live catalog header");
        for _ in 0..60 {
            key(host, VK_TAB);
            if focused(host, &button) {
                return button;
            }
        }
        panic!("Tab never reached ShowDialogButton");
    }

    fn rect(element: &Strong<DependencyObject>) -> (f64, f64, f64, f64) {
        let m = UIElement::transform_to_visual(element, None);
        let size = UIElement::render_size(element);
        let (x, y) = (m.offset_x, m.offset_y);
        let (w, h) = (size.width as f64 * m.m11, size.height as f64 * m.m22);
        assert!(w > 0.0 && h > 0.0 && x >= 0.0 && y >= 0.0
            && x + w <= shell::WINDOW.0 as f64 && y + h <= shell::WINDOW.1 as f64,
            "{} outside window or empty at {x},{y} {w}x{h}", short_name(element));
        (x, y, w, h)
    }

    fn crop(frame: &[u8], element: &Strong<DependencyObject>, pad: f64) -> Vec<u8> {
        let (x, y, w, h) = rect(element);
        let stride = shell::WINDOW.0 as usize * 4;
        let left = (x - pad).floor() as usize * 4;
        let right = ((x + w + pad).ceil() as usize * 4).min(stride);
        let bottom = ((y + h + pad).ceil() as usize).min(shell::WINDOW.1 as usize);
        let mut pixels = Vec::new();
        for row in (y - pad).floor() as usize..bottom {
            pixels.extend_from_slice(&frame[row * stride + left..row * stride + right]);
        }
        pixels
    }

    fn label(root: &Strong<DependencyObject>, text: &str) -> Strong<DependencyObject> {
        elements_of(root).into_iter().find(|e| {
            e.type_index().0 == TYPE_TEXTBLOCK && e.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)) == Value::Str(text.into())
        }).unwrap_or_else(|| panic!("missing text {text:?}"))
    }

    #[test]
    fn flyouts_dialog_keyboard() {
        let mut host = show("FlyoutsDialogs");
        let dialog = named("SampleDialog");
        watch(&dialog);
        assert!(!ContentDialog::is_showing(&dialog));
        let button = tab_to_launcher(&mut host);
        rect(&button);
        let closed = host.pixels();
        key(&mut host, VK_ENTER);
        assert!(ContentDialog::is_showing(&dialog));
        let popup = ContentDialog::popup(&dialog).expect("dialog popup");
        assert!(Popup::is_open(&popup));
        let layout = part(&dialog, "LayoutRoot");
        assert!(Popup::child(&popup).is_some_and(|child| child.ptr_eq(&layout)));
        rect(&layout);
        assert!(focused(&host, &part(&dialog, "PrimaryButton")));
        let open = host.pixels();
        for text in ["Save changes?", "Your edits will be lost otherwise."] {
            let region = label(&layout, text);
            let pixels = crop(&open, &region, 0.0);
            assert!(pixels != crop(&closed, &region, 0.0) && distinct_colors(&pixels) > 2, "{text} visible");
        }

        key(&mut host, VK_ESCAPE);
        assert!(!Popup::is_open(&popup));
        check_close(&host, &button, ContentDialogResult::None);
    }

    #[derive(Debug, PartialEq)]
    enum DialogEvent {
        Opened,
        Closed(Option<ContentDialogResult>),
    }

    thread_local! {
        static EVENTS: RefCell<Vec<DialogEvent>> = const { RefCell::new(Vec::new()) };
    }

    extern "C" fn opened(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        EVENTS.with_borrow_mut(|events| events.push(DialogEvent::Opened));
    }

    extern "C" fn closed(_: *mut c_void, _: &DependencyObject, args: &mut RoutedEventArgs) {
        let result = args.payload::<ContentDialogClosedEventArgs>().map(|a| a.result());
        EVENTS.with_borrow_mut(|events| events.push(DialogEvent::Closed(result)));
    }

    fn watch(dialog: &Strong<DependencyObject>) {
        ContentDialog::add_opened_handler(dialog, opened, std::ptr::null_mut(), None);
        ContentDialog::add_closed_handler(dialog, closed, std::ptr::null_mut(), None);
    }

    fn check_close(host: &HeadlessHost, button: &Strong<DependencyObject>, result: ContentDialogResult) {
        assert_eq!(EVENTS.take(), [DialogEvent::Opened, DialogEvent::Closed(Some(result))]);
        assert!(!ContentDialog::is_showing(&named("SampleDialog")));
        assert!(focused(host, button), "focus returned to Show dialog");
    }

    #[test]
    fn flyouts_dialog_modal_and_pointer() {
        let mut host = show("FlyoutsDialogs");
        let dialog = named("SampleDialog");
        watch(&dialog);
        let button = tab_to_launcher(&mut host);
        key(&mut host, VK_SPACE);
        let popup = ContentDialog::popup(&dialog).expect("Space opens the dialog");
        let peer = FrameworkElementAutomationPeer::create_peer_for_element(&popup).expect("popup peer");
        assert_eq!(AutomationPeer::get_name(&peer).unwrap(), "Save changes?");
        let pattern = AutomationPeer::get_pattern(&peer, PATTERN_WINDOW).unwrap().expect("Window");
        assert!(window::is_modal(&pattern).unwrap());
        let save = part(&dialog, "PrimaryButton");
        let discard = part(&dialog, "SecondaryButton");
        let cancel = part(&dialog, "CloseButton");
        for (left, right) in [(&save, &discard), (&discard, &cancel)] {
            let (x, _, width, _) = rect(left);
            let (next_x, _, _, _) = rect(right);
            assert!(x + width <= next_x, "dialog actions overlap: {x} + {width} > {next_x}");
        }
        for (choice, text) in [(&save, "Save"), (&discard, "Don't save"), (&cancel, "Cancel")] {
            assert!(distinct_colors(&crop(&host.pixels(), &label(choice, text), 0.0)) > 2, "{text} visible");
        }
        assert!(focused(&host, &save));
        for (modifiers, order) in [(0, [&discard, &cancel, &save]), (VIRTUAL_KEY_MODIFIER_SHIFT, [&cancel, &discard, &save])] {
            for expected in order {
                let before = crop(&host.pixels(), expected, 3.0);
                key_with(&mut host, VK_TAB, modifiers);
                assert!(focused(&host, expected), "Tab with modifiers {modifiers} stays in dialog order");
                assert!(before != crop(&host.pixels(), expected, 3.0), "visible focus on the next action");
            }
        }
        key(&mut host, VK_ENTER);
        check_close(&host, &button, ContentDialogResult::Primary);
        tap(&mut host, &button);
        assert!(ContentDialog::is_showing(&dialog));
        tap(&mut host, &cancel);
        check_close(&host, &button, ContentDialogResult::None);
        tap(&mut host, &button);
        tap(&mut host, &save);
        check_close(&host, &button, ContentDialogResult::Primary);

        shell::navigate("Settings").expect("leave page");
        host.run_until_idle().unwrap();
        assert!(launcher(&host).is_none());
        shell::navigate("FlyoutsDialogs").expect("return to page");
        host.run_until_idle().unwrap();
        let fresh = named("SampleDialog");
        let next = launcher(&host).expect("new header");
        assert!(!fresh.ptr_eq(&dialog) && !next.ptr_eq(&button));
        watch(&fresh);
        tap(&mut host, &next);
        assert!(ContentDialog::is_showing(&fresh) && !ContentDialog::is_showing(&dialog));
        tap(&mut host, &part(&fresh, "SecondaryButton"));
        check_close(&host, &next, ContentDialogResult::Secondary);
    }

    /// G14 (A11Y-02, 08-18): the dialog's own text follows a live text-scale change while open,
    /// returns when the scale does, and a retained dialog re-measures when reopened after a
    /// change while closed. Title, body and action labels match a fresh open at the target scale.
    #[test]
    fn flyouts_dialog_text_follows_live_scale_change_and_reopen() {
        const TEXTS: [&str; 3] = ["Save changes?", "Your edits will be lost otherwise.", "Don't save"];
        let sizes = |host: &HeadlessHost, dialog: &Strong<DependencyObject>| -> Vec<(f64, f64)> {
            let layout = part(dialog, "LayoutRoot");
            TEXTS
                .iter()
                .map(|text| {
                    let label = label(&layout, text);
                    assert!(distinct_colors(&crop(&host.pixels(), &label, 0.0)) > 2, "{text:?} visible");
                    let (_, _, w, h) = rect(&label);
                    (w, h)
                })
                .collect()
        };
        let assert_sizes = |actual: &[(f64, f64)], expected: &[(f64, f64)], context: &str| {
            for ((aw, ah), (ew, eh)) in actual.iter().zip(expected) {
                assert!(
                    (aw - ew).abs() < 0.01 && (ah - eh).abs() < 0.01,
                    "{context}: expected {expected:?}, got {actual:?}"
                );
            }
        };

        let mut host = show("FlyoutsDialogs");
        apply(&mut host, &CatalogSettings::DEFAULT);
        let button = tab_to_launcher(&mut host);
        key(&mut host, VK_ENTER);
        let dialog = named("SampleDialog");
        assert!(ContentDialog::is_showing(&dialog));
        let at_100 = sizes(&host, &dialog);

        // Live change while open.
        apply(&mut host, &CatalogSettings::DEFAULT.with_text_scale("200").expect("200%"));
        let at_200_open = sizes(&host, &dialog);
        for (before, after) in at_100.iter().zip(&at_200_open) {
            assert!(after.0 > before.0 && after.1 > before.1, "open dialog text grows at 200%: {before:?} -> {after:?}");
        }
        apply(&mut host, &CatalogSettings::DEFAULT);
        assert_sizes(&sizes(&host, &dialog), &at_100, "open dialog returns to 100%");

        // Scale change while closed, then reopen the same dialog.
        key(&mut host, VK_ESCAPE);
        assert!(focused(&host, &button));
        apply(&mut host, &CatalogSettings::DEFAULT.with_text_scale("200").expect("200%"));
        key(&mut host, VK_ENTER);
        assert!(ContentDialog::is_showing(&dialog));
        assert_sizes(&sizes(&host, &dialog), &at_200_open, "reopened dialog at 200%");

        // Reverse: back to 100% while closed, reopen.
        key(&mut host, VK_ESCAPE);
        assert!(focused(&host, &button));
        apply(&mut host, &CatalogSettings::DEFAULT);
        key(&mut host, VK_ENTER);
        assert_sizes(&sizes(&host, &dialog), &at_100, "reopened dialog back at 100%");
        drop(host);

        // A fresh first open at 200% matches the live-scaled and reopened dialog.
        let mut fresh = show("FlyoutsDialogs");
        apply(&mut fresh, &CatalogSettings::DEFAULT.with_text_scale("200").expect("200%"));
        tab_to_launcher(&mut fresh);
        key(&mut fresh, VK_ENTER);
        let fresh_dialog = named("SampleDialog");
        assert!(ContentDialog::is_showing(&fresh_dialog));
        assert_sizes(&sizes(&fresh, &fresh_dialog), &at_200_open, "fresh open at 200%");
    }

    #[test]
    fn flyouts_dialog_header_settings() {
        let mut host = show("FlyoutsDialogs");
        for theme in ["light", "dark", "highcontrast"] {
            for scale in ["100", "150", "200"] {
                let settings = CatalogSettings::DEFAULT.with_theme(theme).unwrap().with_text_scale(scale).unwrap();
                let before = apply(&mut host, &settings);
                let button = tab_to_launcher(&mut host);
                let peer = FrameworkElementAutomationPeer::create_peer_for_element(&button).expect("launcher peer");
                assert_eq!(AutomationPeer::get_name(&peer).unwrap(), "Show dialog");
                assert!(AutomationPeer::get_pattern(&peer, PATTERN_INVOKE).unwrap().is_some());
                let text = label(&button, "Show dialog");
                let (x, y, w, h) = rect(&button);
                let (tx, ty, tw, th) = rect(&text);
                assert!(!UIElement::needs_clip(&text) && tx >= x && ty >= y && tx + tw <= x + w && ty + th <= y + h,
                    "{theme} {scale}% clipped label");
                assert!(distinct_colors(&crop(&before, &text, 0.0)) > 2, "{theme} {scale}% visible text");
                assert_eq!(host.content_root().focus_overlay().children().count(), 2);
                assert!(crop(&before, &button, 3.0) != crop(&host.pixels(), &button, 3.0), "{theme} {scale}% focus");
                tap(&mut host, &button);
                let dialog = named("SampleDialog");
                assert!(ContentDialog::is_showing(&dialog), "{theme} {scale}% actionable button");
                let title = label(&part(&dialog, "LayoutRoot"), "Save changes?");
                assert!(distinct_colors(&crop(&host.pixels(), &title, 0.0)) > 2, "{theme} {scale}% visible title");
                key(&mut host, VK_ESCAPE);
                assert!(focused(&host, &button));
                key(&mut host, VK_TAB);
                assert!(!focused(&host, &button));
            }
        }
    }
}

#[test]
fn commands_layout_page() {
    check_page("CommandsLayout", &["CommandBar", "AppBarButton", "AppBarToggleButton", "SplitView", "Expander", "InfoBar"]);
}

#[test]
fn navigation_view_page() {
    check_page("NavigationView", &["NavigationView", "NavigationViewItem"]);
}

#[test]
fn tab_view_page() {
    check_page("TabView", &["TabView", "TabViewItem"]);
}

#[test]
fn settings_page() {
    check_page("Settings", &["RadioButton"]);
}

/// G8 (D-01): the pages are plain WinUI XAML, so the same files feed the Uno references. None
/// carries a property element the WinUI parser makes unnecessary (string -> IconElement,
/// `[ContentProperty]` on MenuFlyout/MenuFlyoutSubItem/SplitView), and the HyperlinkButton's
/// `NavigateUri` string loads as a URI.
#[test]
fn pages_use_plain_winui_syntax() {
    const WORKAROUNDS: &[&str] = &[
        "<AppBarButton.Icon>",
        "<AppBarToggleButton.Icon>",
        "<NavigationViewItem.Icon>",
        "<AutoSuggestBox.QueryIcon>",
        "<MenuFlyout.Items>",
        "<MenuFlyoutSubItem.Items>",
        "<SplitView.Content>",
    ];
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("pages");
    let mut found = Vec::new();
    for name in pages::all_pages() {
        let text = std::fs::read_to_string(dir.join(format!("{name}.xaml"))).expect("page source");
        found.extend(WORKAROUNDS.iter().filter(|w| text.contains(*w)).map(|w| format!("{name}.xaml: {w}")));
    }
    assert!(found.is_empty(), "property-element workarounds left:\n{}", found.join("\n"));

    let _host = show("Buttons");
    let uri = uno_element::buttons::HyperlinkButton::navigate_uri(&named("Hyperlink")).expect("NavigateUri loads");
    assert_eq!(uri.to_string(), "https://platform.uno/");
}
