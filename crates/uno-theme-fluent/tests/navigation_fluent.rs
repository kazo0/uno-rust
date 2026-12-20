//! NavigationView keyboard focus inside the real Fluent pane (A11Y-02, gap G7): the pane's
//! `MenuItemsScrollViewer` scrolls a keyboard-focused item into view (WinUI's focus-driven
//! `BringIntoView`, focusmgr.cpp:2110-2135, through `ScrollViewer::OnBringIntoViewRequested`).
//! The NavigationView template is the Fluent one, so these rows live here (uno-element's own
//! suite cannot load the theme).
//!
//! 08-41 also ports Given_NavigationView `When_SelectedItem_Set_Before_Load_And_Theme_Changed`
//! (A11Y-02, G4): the pane toggle button's AnimatedIcon foreground follows `RequestedTheme`.
//!
//! 08-41 (CTRL-03, G2) adds the left-compact rendering rows: the RootSplitView follows the
//! display mode (`UpdateVisualStateForDisplayModeGroup`), the selected item shows its selection
//! indicator (`AnimateSelectionChanged`), and the pane background is the acrylic
//! `NavigationViewDefaultPaneBackground` while it overlays and the transparent
//! `NavigationViewExpandedPaneBackground` (a Color resource on a Brush property) otherwise.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ScrollViewer_Partial.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.cs

mod support;

use uno_base::Strong;
use uno_element::navigation::{
    BACK_BUTTON_VISIBLE_COLLAPSED, NavigationView, NavigationViewItem, PANE_DISPLAY_MODE_LEFT,
    PANE_DISPLAY_MODE_LEFT_MINIMAL,
};
use uno_element::scrolling::ScrollViewer;
use uno_element::{ContentControl, FocusManager, FocusState, ItemCollection, UIElement, VisualTreeHelper};
use uno_host::input_event::{InputEvent, InputKind};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_NAME, PROP_FRAMEWORKELEMENT_WIDTH, PROP_SPLITVIEW_PANEBACKGROUND,
    PROP_FRAMEWORKELEMENT_MINHEIGHT, PROP_FRAMEWORKELEMENT_MINWIDTH, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME,
    PROP_ICONELEMENT_FOREGROUND, PROP_NAVIGATIONVIEW_SELECTEDITEM, PROP_UIELEMENT_OPACITY, TYPE_ACRYLICBRUSH,
    TYPE_ANIMATEDICON, TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, Value};

const VK_DOWN: u32 = 40;

/// The catalog's left-compact NavigationView (`apps/catalog/pages/NavigationView.xaml`).
const LEFT_COMPACT_XAML: &str = r#"<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
    <NavigationView PaneDisplayMode="LeftCompact" IsSettingsVisible="False" IsBackButtonVisible="Collapsed" Height="200" VerticalAlignment="Top">
        <NavigationView.MenuItems>
            <NavigationViewItem Content="Home" IsSelected="True" Icon="Home" />
            <NavigationViewItem Content="Mail" Icon="Mail" />
        </NavigationView.MenuItems>
        <TextBlock Text="Compact pane content" Margin="12" />
    </NavigationView>
</Grid>"#;

/// The first element named `name` in `root`'s visual subtree (template parts included).
fn descendant_named(root: &Strong<DependencyObject>, name: &str) -> Vec<Strong<DependencyObject>> {
    let mut found = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(node) = stack.pop() {
        if matches!(node.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)), Value::Str(n) if &*n == name) {
            found.push(node.clone());
        }
        for index in (0..VisualTreeHelper::get_children_count(&node)).rev() {
            if let Some(child) = VisualTreeHelper::get_child(&node, index as i32) {
                stack.push(child);
            }
        }
    }
    found
}

/// The rendered RGBA pixel at `(x, y)` of a 1x-scale `width`-wide frame.
fn pixel(host: &HeadlessHost, width: usize, x: usize, y: usize) -> [u8; 4] {
    let pixels = host.pixels();
    let at = (y * width + x) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
}

fn opacity(element: &DependencyObject) -> f64 {
    match element.get_value(PropertyIndex(PROP_UIELEMENT_OPACITY)) {
        Value::F64(value) => value,
        _ => 1.0,
    }
}

#[test]
fn pane_toggle_fallback_binds_to_the_button_font_size() {
    use uno_meta::tables::{PROP_CONTROL_FONTSIZE, PROP_FONTICON_FONTSIZE};
    let (mut host, root) = support::load_page(LEFT_COMPACT_XAML, (400.0, 240.0));
    let toggle = descendant_named(&root, "TogglePaneButton").pop().expect("toggle");
    let icon = descendant_named(&toggle, "Icon").pop().expect("AnimatedIcon");
    let fallback = VisualTreeHelper::get_child(&icon, 0).expect("FontIcon");
    let font = || fallback.get_value(PropertyIndex(PROP_FONTICON_FONTSIZE));
    assert_eq!(font(), Value::F64(16.0));
    toggle.set_value(PropertyIndex(PROP_CONTROL_FONTSIZE), Value::F64(14.0)).unwrap();
    host.pump_frames(1).expect("update the binding");
    assert_eq!(font(), Value::F64(14.0));
}

/// G2: the left-compact NavigationView lays its content out after the 48px compact pane
/// (`RootSplitView.DisplayMode = CompactOverlay`, `ClosedCompactLeft`), draws the Home and Mail
/// icons in that pane, and shows the selection indicator of the item that is `IsSelected` in
/// XAML (`UpdateSelectionForMenuItems` -> `AnimateSelectionChanged`).
#[test]
fn left_compact_navigation_view_draws_items_and_indicator() {
    let (mut host, root) = support::load_page(LEFT_COMPACT_XAML, (400.0, 240.0));
    // The initial pane close runs the SplitView's Open -> ClosedCompact transition.
    host.pump_frames(60).expect("pane state transitions settle");
    let content_root = descendant_named(&root, "ContentRoot").pop().expect("SplitView ContentRoot");
    let offset = UIElement::transform_to_visual(&content_root, None).offset_x;
    assert_eq!(offset, 48.0, "content starts after the compact pane");

    let indicators = descendant_named(&root, "SelectionIndicator");
    assert_eq!(indicators.len(), 2, "one indicator per item");
    let tops: Vec<f64> = indicators.iter().map(|i| UIElement::transform_to_visual(i, None).offset_y).collect();
    let (home, mail) = if tops[0] < tops[1] { (&indicators[0], &indicators[1]) } else { (&indicators[1], &indicators[0]) };
    assert_eq!(opacity(home), 1.0, "the selected Home item shows its indicator");
    assert_eq!(opacity(mail), 0.0, "Mail is not selected");

    // The indicator is drawn in the accent colour at the pane's left edge.
    let matrix = UIElement::transform_to_visual(home, None);
    let size = UIElement::render_size(home);
    let [r, g, b, a] = pixel(&host, 400, (matrix.offset_x + 1.0) as usize, (matrix.offset_y + f64::from(size.height) / 2.0) as usize);
    assert!(a > 200 && b > 120 && r < 60 && g < 140, "accent indicator pixel, got {r},{g},{b},{a}");

    // Both icons draw inside the compact pane.
    for indicator in [home, mail] {
        let y = UIElement::transform_to_visual(indicator, None).offset_y as usize + 8;
        let ink = (16..32).flat_map(|x| (y - 8..y + 8).map(move |y| (x, y))).filter(|&(x, y)| pixel(&host, 400, x, y)[3] > 80).count();
        assert!(ink > 10, "an icon is drawn in the pane at row {y} ({ink} px)");
    }

    // Closed compact: the pane background is the transparent expanded-pane brush.
    assert_eq!(pixel(&host, 400, 24, 190)[3], 0, "no pane background below the items");
}

/// G2: while the left-compact pane is open it overlays the content with the acrylic
/// `NavigationViewDefaultPaneBackground` (08-25 AcrylicBrush); closed, the pane is transparent.
#[test]
fn navigation_view_pane_draws_acrylic_background() {
    let (mut host, root) = support::load_page(LEFT_COMPACT_XAML, (400.0, 240.0));
    let nav = descendant_named(&root, "RootSplitView").pop().expect("RootSplitView");
    host.pump_frames(60).expect("pane state transitions settle");
    assert_eq!(pixel(&host, 400, 24, 190)[3], 0, "closed compact pane is transparent");

    let navigation_view = VisualTreeHelper::get_child(&root, 0).expect("NavigationView");
    NavigationView::set_is_pane_open(&navigation_view, true).expect("IsPaneOpen");
    host.pump_frames(60).expect("pane opens");

    let background = nav.get_value(PropertyIndex(PROP_SPLITVIEW_PANEBACKGROUND));
    let Value::Object(brush) = background else { panic!("PaneBackground is a brush") };
    assert_eq!(brush.type_index(), TypeIndex(TYPE_ACRYLICBRUSH), "the overlaying pane is acrylic");
    let [r, g, b, a] = pixel(&host, 400, 200, 190);
    assert!(a > 150 && r > 200 && g > 200 && b > 200, "acrylic tint drawn over the content, got {r},{g},{b},{a}");
}
/// Frames rendered after each key (0.2 s on the fake clock), past every Fluent transition.
const KEY_FRAMES: u32 = 12;

/// One key down + up, then fixed frames.
fn key(host: &mut HeadlessHost, key: u32, timestamp: &mut u64) {
    for kind in [InputKind::KeyDown, InputKind::KeyUp] {
        *timestamp += 16_000_000;
        host.input(&InputEvent::new(kind, *timestamp).with_key(key, 0, 1)).expect("key input");
    }
    host.pump_frames(KEY_FRAMES).expect("frames after a key");
}

/// `new NavigationView { Width = 200, Height = 400, IsPaneOpen = true, PaneDisplayMode = Left }`
/// with "First Item", "Second Item" and `extra` more items, on the Fluent template, as the window
/// content (upstream `WindowContent` + `WaitForLoaded`).
fn fluent_navigation_view(extra: usize) -> (HeadlessHost, Strong<DependencyObject>, Vec<Strong<DependencyObject>>) {
    support::install_fluent();
    let nav = NavigationView::create();
    nav.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(200.0)).expect("Width");
    nav.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(400.0)).expect("Height");
    NavigationView::set_is_pane_open(&nav, true).expect("IsPaneOpen");
    NavigationView::set_pane_display_mode(&nav, PANE_DISPLAY_MODE_LEFT).expect("PaneDisplayMode");
    let menu = NavigationView::menu_items(&nav).expect("MenuItems");
    let names = ["First Item".to_string(), "Second Item".to_string()]
        .into_iter()
        .chain((0..extra).map(|i| format!("Item {}", i + 3)));
    let mut items = Vec::new();
    for name in names {
        let item = NavigationViewItem::create();
        ContentControl::set_content(&item, Value::Str(name.as_str().into())).expect("Content");
        ItemCollection::append(&menu, Value::Object(item.clone()));
        items.push(item);
    }
    let mut host = HeadlessHost::new(1024.0, 720.0, 1.0).expect("host");
    host.set_content(nav.clone()).expect("content");
    host.run_until_idle().expect("NavigationView settles");
    (host, nav, items)
}

/// `VisualTreeUtils.FindVisualParentByType<ScrollViewer>(element)`.
fn parent_scroll_viewer(element: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    let mut current = VisualTreeHelper::get_parent(element);
    while let Some(node) = current {
        if node.type_index() == TypeIndex(TYPE_SCROLLVIEWER) {
            return Some(node);
        }
        current = VisualTreeHelper::get_parent(&node);
    }
    None
}

fn vertical_offset(scroll_viewer: &DependencyObject) -> f64 {
    ScrollViewer::vertical_offset(scroll_viewer)
}

/// Ported from Given_ScrollViewer `When_Key_Press_Can_Scroll`: Down from the first item focuses
/// the second, which is already in view, so the pane does not scroll.
#[test]
fn when_key_press_can_scroll() {
    let (mut host, _nav, items) = fluent_navigation_view(100);
    let scroll_viewer = parent_scroll_viewer(&items[1]).expect("ScrollViewer should be present in the NavigationView");
    assert_eq!(vertical_offset(&scroll_viewer), 0.0);

    assert!(UIElement::focus(&items[0], FocusState::Programmatic));
    host.run_until_idle().expect("idle");
    let mut timestamp = 1_000_000;
    key(&mut host, VK_DOWN, &mut timestamp);

    let focused = FocusManager::get_focused_element(&host.content_root().xaml_root()).expect("focus");
    assert!(focused.ptr_eq(&items[1]), "Down focuses the second item");
    assert!(vertical_offset(&scroll_viewer) <= 0.0, "ScrollViewer should not have scrolled down when focusing the second item");
}

/// Ported from Given_ScrollViewer `When_Key_Press_Must_Scroll`: twenty Downs reach the 21st item,
/// below the pane's viewport, and the pane scrolls it into view.
#[test]
fn when_key_press_must_scroll() {
    let (mut host, _nav, items) = fluent_navigation_view(100);
    let scroll_viewer = parent_scroll_viewer(&items[1]).expect("ScrollViewer should be present in the NavigationView");
    assert_eq!(vertical_offset(&scroll_viewer), 0.0);

    assert!(UIElement::focus(&items[0], FocusState::Programmatic));
    host.run_until_idle().expect("idle");
    let mut timestamp = 1_000_000;
    for _ in 0..20 {
        key(&mut host, VK_DOWN, &mut timestamp);
    }

    let focused = FocusManager::get_focused_element(&host.content_root().xaml_root()).expect("focus");
    assert!(focused.ptr_eq(&items[20]), "twenty Downs focus the 21st item");
    assert!(vertical_offset(&scroll_viewer) > 0.0, "ScrollViewer should have scrolled down when focusing the 21st item.");
}

/// A11Y-02 / G7: a keyboard-focused NavigationView item below the Fluent pane's viewport is
/// scrolled fully into view (WinUI's focus-driven BringIntoView through the pane ScrollViewer).
#[test]
fn focused_pane_item_scrolls_into_view() {
    let (mut host, _nav, items) = fluent_navigation_view(30);
    let scroll_viewer = parent_scroll_viewer(&items[0]).expect("pane ScrollViewer");
    let viewport = UIElement::render_size(&scroll_viewer).height as f64;
    // The last realised item that starts below the viewport.
    let below = items
        .iter()
        .filter(|item| VisualTreeHelper::get_parent(item).is_some())
        .find(|item| top_in(item, &scroll_viewer) >= viewport)
        .cloned()
        .expect("a realised item below the pane viewport");

    assert!(UIElement::focus(&below, FocusState::Keyboard));
    host.pump_frames(KEY_FRAMES).expect("frames after focus");

    let top = top_in(&below, &scroll_viewer);
    let bottom = top + UIElement::render_size(&below).height as f64;
    assert!(vertical_offset(&scroll_viewer) > 0.0, "the pane scrolled");
    assert!(top >= -0.5 && bottom <= viewport + 0.5, "the focused item is fully in view: {top}..{bottom} in 0..{viewport}");
}

/// `element`'s top edge in `ancestor`'s coordinates.
fn top_in(element: &Strong<DependencyObject>, ancestor: &Strong<DependencyObject>) -> f64 {
    let to_root = UIElement::transform_to_visual(element, None);
    let ancestor_to_root = UIElement::transform_to_visual(ancestor, None);
    to_root.offset_y - ancestor_to_root.offset_y
}

/// The `SolidColorBrush` colour of `element.property`, if it holds one.
fn brush_color(element: &DependencyObject, property: u32) -> Option<uno_types::Color> {
    match element.get_value(PropertyIndex(property)) {
        Value::Object(brush) => uno_props::SolidColorBrush::color(&brush),
        _ => None,
    }
}

/// Ported from Given_NavigationView `When_SelectedItem_Set_Before_Load_And_Theme_Changed`: a
/// LeftMinimal NavigationView whose `SelectedItem` is set before it loads, then opened, re-themes
/// its pane toggle button's AnimatedIcon when `RequestedTheme` goes Light -> Dark.
#[test]
fn when_selected_item_set_before_load_and_theme_changed() {
    support::install_fluent();
    let nav = NavigationView::create();
    let menu = NavigationView::menu_items(&nav).expect("MenuItems");
    let mut items = Vec::new();
    for name in ["Item 1", "Item 2", "Item 3"] {
        let item = NavigationViewItem::create();
        ContentControl::set_content(&item, Value::Str(name.into())).expect("Content");
        ItemCollection::append(&menu, Value::Object(item.clone()));
        items.push(item);
    }
    NavigationView::set_pane_display_mode(&nav, PANE_DISPLAY_MODE_LEFT_MINIMAL).expect("PaneDisplayMode");
    NavigationView::set_is_back_button_visible(&nav, BACK_BUTTON_VISIBLE_COLLAPSED).expect("IsBackButtonVisible");
    nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_SELECTEDITEM), Value::Object(items[1].clone())).expect("SelectedItem");

    let host_grid = uno_element::Grid::create();
    host_grid.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MINWIDTH), Value::F64(20.0)).expect("MinWidth");
    host_grid.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MINHEIGHT), Value::F64(20.0)).expect("MinHeight");
    let mut host = HeadlessHost::new(1024.0, 720.0, 1.0).expect("host");
    host.set_content(host_grid.clone()).expect("content");
    host.run_until_idle().expect("host grid loads");
    let children = uno_element::Panel::children(&host_grid).expect("Children");
    uno_element::UIElementCollection::append(&children, Value::Object(nav.clone())).expect("append");
    host.run_until_idle().expect("NavigationView loads");

    NavigationView::set_is_pane_open(&nav, true).expect("IsPaneOpen");
    host.run_until_idle().expect("idle");

    let toggle = descendant_named(&nav, "TogglePaneButton").pop().expect("TogglePaneButton");
    let icon = descendant_named(&toggle, "Icon")
        .into_iter()
        .find(|element| element.type_index() == TypeIndex(TYPE_ANIMATEDICON))
        .expect("the toggle's AnimatedIcon");

    nav.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME), Value::Enum(ELEMENT_THEME_LIGHT)).expect("Light");
    host.run_until_idle().expect("idle");
    let light = brush_color(&icon, PROP_ICONELEMENT_FOREGROUND).expect("Foreground is a SolidColorBrush");
    assert!(luminance(light) < 0.5, "Light theme icon is dark, got {light:?}");

    nav.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME), Value::Enum(ELEMENT_THEME_DARK)).expect("Dark");
    host.run_until_idle().expect("idle");
    let dark = brush_color(&icon, PROP_ICONELEMENT_FOREGROUND).expect("Foreground is a SolidColorBrush");
    assert_eq!((dark.r, dark.g, dark.b, dark.a), (255, 255, 255, 255), "Colors.White");
    assert!(luminance(dark) > 0.5, "Dark theme icon is light");
}

/// `ColorAssert.IsDark`/`IsLight`'s relative luminance.
fn luminance(color: uno_types::Color) -> f64 {
    (0.299 * f64::from(color.r) + 0.587 * f64::from(color.g) + 0.114 * f64::from(color.b)) / 255.0
}

/// `ElementTheme.Light` / `ElementTheme.Dark`.
const ELEMENT_THEME_LIGHT: i64 = 1;
const ELEMENT_THEME_DARK: i64 = 2;

/// The catalog's top NavigationView (`apps/catalog/pages/NavigationView.xaml`).
const TOP_XAML: &str = r#"<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
    <NavigationView PaneDisplayMode="Top" IsSettingsVisible="True" IsBackButtonVisible="Collapsed" Height="160" VerticalAlignment="Top">
        <NavigationView.MenuItems>
            <NavigationViewItem Content="Overview" IsSelected="True" />
            <NavigationViewItem Content="Details" />
        </NavigationView.MenuItems>
    </NavigationView>
</Grid>"#;

/// G2: with no `PaneTitle`, the top pane's `PaneTitleOnTopPane` is collapsed
/// (`UpdatePaneTitleFrameworkElementParents`), so its margin takes no column width and the first
/// item starts at the pane's left edge.
#[test]
fn top_navigation_empty_pane_title_takes_no_width() {
    let (_host, root) = support::load_page(TOP_XAML, (800.0, 240.0));
    let title = descendant_named(&root, "PaneTitleOnTopPane").pop().expect("PaneTitleOnTopPane");
    assert_eq!(title.get_value(PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY)), Value::Enum(1), "collapsed");
    let host = descendant_named(&root, "TopNavMenuItemsHost").pop().expect("TopNavMenuItemsHost");
    let grid = descendant_named(&root, "TopNavGrid").pop().expect("TopNavGrid");
    let x = UIElement::transform_to_visual(&host, None).offset_x - UIElement::transform_to_visual(&grid, None).offset_x;
    assert_eq!(x, 0.0, "the menu starts at the top pane's left edge");
}

/// G2: in top mode the settings item shows the `Setting` symbol only
/// (`CreateAndHookEventsToSettings`: "Add the name only in case of horizontal nav").
#[test]
fn top_navigation_settings_item_is_icon_only() {
    let (_host, root) = support::load_page(TOP_XAML, (800.0, 240.0));
    let nav = VisualTreeHelper::get_child(&root, 0).expect("NavigationView");
    let Value::Object(settings) = nav.get_value(PropertyIndex(uno_meta::tables::PROP_NAVIGATIONVIEW_SETTINGSITEM)) else {
        panic!("SettingsItem");
    };
    assert_eq!(ContentControl::content(&settings), Value::Null, "no label in top mode");
    let Value::Object(icon) = NavigationViewItem::icon(&settings) else { panic!("settings icon") };
    assert_eq!(icon.type_index(), TypeIndex(TYPE_ANIMATEDICON), "an AnimatedIcon with the Setting fallback");
}
