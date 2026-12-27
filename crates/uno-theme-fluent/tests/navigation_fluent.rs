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
//! 11-16 (CTRL-01, CTRL-02) adds the back, close and toggle buttons, which share one cell of the
//! template: each one can be clicked and shows its own tooltip in every pane mode.
//!
//! 261227-f74 (CTRL-03) adds the top pane: its items split between the bar and the overflow menu in
//! the measure pass, from the first frame on.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ScrollViewer_Partial.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.cs

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::focus_properties::{are_all_ancestors_visible, is_visible};
use uno_element::navigation::{
    BACK_BUTTON_VISIBLE_COLLAPSED, BACK_BUTTON_VISIBLE_VISIBLE, NavigationView, NavigationViewItem,
    PANE_DISPLAY_MODE_AUTO, PANE_DISPLAY_MODE_LEFT, PANE_DISPLAY_MODE_LEFT_COMPACT,
    PANE_DISPLAY_MODE_LEFT_MINIMAL, PANE_DISPLAY_MODE_TOP,
};
use uno_element::repeater::ItemsRepeater;
use uno_element::scrolling::ScrollViewer;
use uno_element::{
    ColumnDefinition, ContentControl, Control, EventIndex, FlyoutBase, FocusManager, FocusState, Grid, ItemCollection,
    MenuFlyout, MenuFlyoutItem, Popup, RoutedEventArgs, RowDefinition, RowDefinitionCollection, ToolTip, UIElement, VisualTreeHelper,
};
use uno_host::input_event::{InputEvent, InputKind};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_NAME, PROP_FRAMEWORKELEMENT_WIDTH, PROP_SPLITVIEW_PANEBACKGROUND,
    PROP_FRAMEWORKELEMENT_MINHEIGHT, PROP_FRAMEWORKELEMENT_MINWIDTH, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME,
    PROP_ICONELEMENT_FOREGROUND, PROP_NAVIGATIONVIEW_SELECTEDITEM, PROP_UIELEMENT_OPACITY, TYPE_ACRYLICBRUSH,
    TYPE_ANIMATEDICON, TYPE_SCROLLVIEWER, EVENT_BUTTONBASE_CLICK, EVENT_NAVIGATIONVIEW_BACKREQUESTED,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_RESOURCES, PROP_GRID_CORNERRADIUS,
    PROP_NAVIGATIONVIEW_ISSETTINGSVISIBLE, PROP_NAVIGATIONVIEW_OPENPANELENGTH, PROP_ROWDEFINITION_MINHEIGHT,
    TYPE_COLUMNDEFINITION, TYPE_GRID, TYPE_ROWDEFINITION, EVENT_NAVIGATIONVIEW_ITEMINVOKED,
    EVENT_NAVIGATIONVIEW_SELECTIONCHANGED, PROP_BUTTON_FLYOUT,
};
use uno_props::{DependencyObject, StructValue, Value};
use uno_styling::{ResourceDictionary, ResourceKey};
use uno_types::{CornerRadius, GridLength, GridUnitType, Thickness};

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

// ---- the back, close and toggle buttons (11-16) ----

const BACK: &str = "NavigationViewBackButton";
const CLOSE: &str = "NavigationViewCloseButton";
const TOGGLE: &str = "TogglePaneButton";
const VK_TAB: u32 = 9;
/// 0.75 s on the fake clock, past the pane transitions.
const PANE_FRAMES: u32 = 45;

thread_local! {
    static BACK_REQUESTED: Cell<u32> = const { Cell::new(0) };
    /// The names of the buttons that raised `Click`.
    static CLICKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn on_back_requested(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    BACK_REQUESTED.set(BACK_REQUESTED.get() + 1);
}

extern "C" fn on_button_click(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Value::Str(name) = sender.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)) else { panic!("a named button") };
    CLICKED.with_borrow_mut(|clicked| clicked.push(name.to_string()));
}

/// A window with one NavigationView, driven only through the input of the host.
struct Pane {
    host: HeadlessHost,
    nav: Strong<DependencyObject>,
}

impl Pane {
    /// `mode` is the `PaneDisplayMode`; `more` are more attributes. The back button is enabled.
    fn new(mode: &str, more: &str) -> Pane {
        let page = format!(
            r#"<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
    <NavigationView PaneDisplayMode="{mode}" IsBackEnabled="True" Header="Header" {more}>
        <NavigationView.MenuItems>
            <NavigationViewItem Content="Home" Icon="Home" />
            <NavigationViewItem Content="Mail" Icon="Mail" />
        </NavigationView.MenuItems>
        <TextBlock Text="Content" Margin="12" />
    </NavigationView>
</Grid>"#
        );
        let (host, root) = support::load_page(&page, (900.0, 500.0));
        let nav = VisualTreeHelper::get_child(&root, 0).expect("NavigationView");
        Pane::attach(host, nav)
    }

    fn attach(host: HeadlessHost, nav: Strong<DependencyObject>) -> Pane {
        BACK_REQUESTED.set(0);
        CLICKED.with_borrow_mut(Vec::clear);
        let null = std::ptr::null_mut();
        UIElement::add_handler(&nav, EventIndex(EVENT_NAVIGATIONVIEW_BACKREQUESTED), on_back_requested, null, None, false);
        let mut pane = Pane { host, nav };
        for name in [BACK, CLOSE, TOGGLE] {
            UIElement::add_handler(&pane.part(name), EventIndex(EVENT_BUTTONBASE_CLICK), on_button_click, null, None, false);
        }
        pane.settle();
        pane
    }

    fn settle(&mut self) {
        self.host.pump_frames(PANE_FRAMES).expect("frames");
    }

    fn part(&self, name: &str) -> Strong<DependencyObject> {
        Control::get_template_child(&self.nav, name).unwrap_or_else(|| panic!("no part {name}"))
    }

    fn is_open(&self) -> bool {
        NavigationView::is_pane_open(&self.nav)
    }

    /// The part of the button that is drawn and hit, or `None` while the button is hidden. The
    /// template root has a margin inside the toggle button, whose own slot reaches 4 px into the
    /// back button's (`NavigationViewItemButtonMargin`, 4,2).
    fn drawn(&self, name: &str) -> Option<[f64; 4]> {
        let button = self.part(name);
        let shown = is_visible(&button) && are_all_ancestors_visible(&button);
        shown.then(|| bounds(&Control::template_root(&button).expect("the button's template")))
    }

    fn center(&self, name: &str) -> (f64, f64) {
        let [left, top, right, bottom] = self.drawn(name).unwrap_or_else(|| panic!("{name} is hidden"));
        assert!(right > left && bottom > top, "{name} has a size");
        ((left + right) / 2.0, (top + bottom) / 2.0)
    }

    /// Clicks with the mouse at the centre of the button, and returns the names of the buttons
    /// that raised `Click` and the number of `BackRequested`.
    fn click(&mut self, name: &str) -> (Vec<String>, u32) {
        let (x, y) = self.center(name);
        BACK_REQUESTED.set(0);
        CLICKED.with_borrow_mut(Vec::clear);
        let mut mouse = self.host.mouse();
        mouse.move_to(&mut self.host, x, y).expect("move");
        mouse.tap(&mut self.host, x, y).expect("click");
        self.settle();
        (CLICKED.with_borrow_mut(std::mem::take), BACK_REQUESTED.get())
    }

    fn set_mode(&mut self, mode: i64) {
        NavigationView::set_pane_display_mode(&self.nav, mode).expect("PaneDisplayMode");
        self.settle();
    }

    /// The buttons and the pane leave room for each other.
    fn check_layout(&self, step: &str) {
        let shown: Vec<_> = [BACK, CLOSE, TOGGLE]
            .into_iter()
            .filter_map(|name| self.drawn(name).map(|rect| (name, rect)))
            .collect();
        for (i, (a, ra)) in shown.iter().enumerate() {
            for (b, rb) in &shown[i + 1..] {
                let apart = ra[2] <= rb[0] || rb[2] <= ra[0] || ra[3] <= rb[1] || rb[3] <= ra[1];
                assert!(apart, "{step}: {a} {ra:?} overlaps {b} {rb:?}");
            }
        }
        let menu = NavigationView::menu_items(&self.nav).expect("MenuItems");
        let Ok(Value::Object(first)) = ItemCollection::get_at(&menu, 0) else { panic!("first item") };
        if is_visible(&first) && are_all_ancestors_visible(&first) {
            let lowest = shown.iter().map(|(_, rect)| rect[3]).fold(0.0, f64::max);
            let top = bounds(&first)[1];
            assert!(top >= lowest, "{step}: the first item starts at {top}, the buttons end at {lowest}");
        }
    }

    /// Rests the mouse in the corner without a button, then on the button, until its tooltip had
    /// time to open.
    fn hover(&mut self, name: &str) -> Option<Strong<DependencyObject>> {
        let (x, y) = self.center(name);
        let mut mouse = self.host.mouse();
        mouse.move_to(&mut self.host, 899.0, 499.0).expect("move away");
        self.settle();
        mouse.move_to(&mut self.host, x, y).expect("move");
        self.host.pump_frames(90).expect("1.5 s");
        open_tool_tip(&self.host)
    }

    /// Presses Tab until the button has the focus, then waits for its tooltip.
    fn tab_to(&mut self, name: &str) -> Option<Strong<DependencyObject>> {
        self.host.mouse().move_to(&mut self.host, 899.0, 499.0).expect("move away");
        self.settle();
        let target = self.part(name);
        for _ in 0..20 {
            self.host.keyboard().press_key(&mut self.host, VK_TAB).expect("Tab");
            self.host.pump_frames(1).expect("a frame");
            let focused = FocusManager::get_focused_element(&self.host.content_root().xaml_root());
            if focused.is_some_and(|focused| focused.ptr_eq(&target)) {
                self.host.pump_frames(90).expect("1.5 s");
                return open_tool_tip(&self.host);
            }
        }
        panic!("Tab does not reach {name}");
    }
}

/// Left, top, right and bottom in the window.
fn bounds(element: &Strong<DependencyObject>) -> [f64; 4] {
    let at = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    [at.offset_x, at.offset_y, at.offset_x + f64::from(size.width), at.offset_y + f64::from(size.height)]
}

fn margin(element: &DependencyObject) -> [f64; 4] {
    match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)) {
        Value::Struct(StructValue::Thickness(m)) => [m.left, m.top, m.right, m.bottom],
        other => panic!("Margin: {other:?}"),
    }
}

fn number(element: &DependencyObject, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        other => panic!("{other:?}"),
    }
}

fn open_tool_tip(host: &HeadlessHost) -> Option<Strong<DependencyObject>> {
    VisualTreeHelper::get_open_popups(host.content_root())
        .iter()
        .filter_map(|popup| Popup::child(popup))
        .find(|child| ToolTip::is_tool_tip(child))
}

fn tool_tip_text(tool_tip: Option<Strong<DependencyObject>>) -> Option<String> {
    tool_tip.map(|tool_tip| match ContentControl::content(&tool_tip) {
        Value::Str(text) => text.to_string(),
        other => panic!("the content of the tooltip: {other:?}"),
    })
}

/// The definitions of the pane grid are found by name, like elements.
#[test]
fn the_parts_that_make_room_for_the_buttons_are_found() {
    let pane = Pane::new("Left", "");
    for (name, ty) in [
        ("PaneHeaderToggleButtonColumn", TYPE_COLUMNDEFINITION),
        ("PaneHeaderCloseButtonColumn", TYPE_COLUMNDEFINITION),
        ("PaneHeaderContentBorderRow", TYPE_ROWDEFINITION),
        ("ContentLeftPadding", TYPE_GRID),
        ("PaneContentGrid", TYPE_GRID),
    ] {
        assert_eq!(pane.part(name).type_index(), TypeIndex(ty), "{name}");
    }
}

fn click_back_and_toggle(mode: &str, more: &str, open: bool) {
    let mut pane = Pane::new(mode, more);
    assert_eq!(pane.is_open(), open, "{mode}: IsPaneOpen after loading");
    assert_eq!(pane.click(BACK), (vec![BACK.to_string()], 1), "{mode}: click on the back button");
    assert_eq!(pane.is_open(), open, "{mode}: the back button does not move the pane");
    assert_eq!(pane.click(TOGGLE), (vec![TOGGLE.to_string()], 0), "{mode}: click on the toggle button");
    assert_eq!(pane.is_open(), !open, "{mode}: the toggle button moves the pane");
}

#[test]
fn left_buttons_take_their_own_clicks() {
    click_back_and_toggle("Left", r#"IsBackButtonVisible="Visible""#, true);
}

#[test]
fn left_compact_buttons_take_their_own_clicks() {
    click_back_and_toggle("LeftCompact", r#"IsBackButtonVisible="Visible""#, false);
}

#[test]
fn left_minimal_buttons_take_their_own_clicks() {
    click_back_and_toggle("LeftMinimal", r#"IsBackButtonVisible="Visible""#, false);
}

/// `IsBackButtonVisible` has the default `Auto`.
#[test]
fn buttons_of_a_default_navigation_view_take_their_own_clicks() {
    for (mode, open) in [("Left", true), ("LeftCompact", false), ("LeftMinimal", false)] {
        click_back_and_toggle(mode, "", open);
    }
}

/// An open minimal pane shows the close button in the place of the back button
/// (`ShouldShowBackButton`, `ShouldShowCloseButton`, NavigationView.cpp:1837-1875).
#[test]
fn left_minimal_close_button_closes_the_pane() {
    let mut pane = Pane::new("LeftMinimal", r#"IsBackButtonVisible="Visible""#);
    assert!(pane.drawn(BACK).is_some() && pane.drawn(CLOSE).is_none(), "closed pane: the back button");
    pane.click(TOGGLE);
    assert!(pane.is_open(), "the toggle button opens the pane");
    assert!(pane.drawn(BACK).is_none() && pane.drawn(CLOSE).is_some(), "open pane: the close button");
    assert_eq!(pane.click(CLOSE), (vec![CLOSE.to_string()], 0));
    assert!(!pane.is_open(), "the close button closes the pane");
    assert!(pane.drawn(BACK).is_some() && pane.drawn(CLOSE).is_none(), "closed again");
}

#[test]
fn top_back_button_takes_its_click() {
    let mut pane = Pane::new("Top", r#"IsBackButtonVisible="Visible""#);
    assert!(pane.drawn(TOGGLE).is_none(), "no toggle button in top mode");
    assert_eq!(pane.click(BACK), (vec![BACK.to_string()], 1));
    assert!(!pane.is_open());
}

#[test]
fn pane_buttons_do_not_overlap_and_the_items_start_below_them() {
    for mode in ["Left", "LeftCompact", "LeftMinimal"] {
        let mut pane = Pane::new(mode, r#"IsBackButtonVisible="Visible""#);
        for _ in 0..3 {
            pane.check_layout(&format!("{mode}, open: {}", pane.is_open()));
            NavigationView::set_is_pane_open(&pane.nav, !pane.is_open()).expect("IsPaneOpen");
            pane.settle();
        }
    }
}

/// `UpdateTitleBarPadding` (NavigationView.cpp:4822-4856), and the sizes that
/// `UpdateBackAndCloseButtonsVisibility` (4540-4655) gives the pane and the content.
#[test]
fn pane_buttons_have_the_margins_and_sizes_of_winui() {
    for (mode, expected) in [
        ("Left", [0.0, 40.0, 0.0, 0.0]),
        ("LeftCompact", [0.0, 40.0, 0.0, 0.0]),
        ("LeftMinimal", [40.0, 0.0, 0.0, 0.0]),
    ] {
        let mut pane = Pane::new(mode, r#"IsBackButtonVisible="Visible""#);
        let overlay = mode == "LeftMinimal";
        let back_row = |pane: &Pane| {
            let rows = Grid::row_definitions(&pane.part("PaneContentGrid"));
            RowDefinition::height(&RowDefinitionCollection::get(&rows, 1).expect("row 1"))
        };
        let width = |pane: &Pane, name: &str| ColumnDefinition::width(&pane.part(name));
        let pixels = |value: f64| GridLength { value, unit: GridUnitType::Pixel };

        assert_eq!(margin(&pane.part(TOGGLE)), expected, "{mode}: toggle button");
        assert_eq!(back_row(&pane), pixels(if overlay { 0.0 } else { 40.0 }), "{mode}: back button row");
        assert_eq!(width(&pane, "PaneHeaderToggleButtonColumn"), pixels(40.0), "{mode}");
        assert_eq!(width(&pane, "PaneHeaderCloseButtonColumn"), pixels(0.0), "{mode}");
        // `PaneToggleButtonHeight` of the theme; the fallback would be 40.
        let row = pane.part("PaneHeaderContentBorderRow");
        assert_eq!(number(&row, PROP_ROWDEFINITION_MINHEIGHT), 36.0, "{mode}: header row");
        let padding = pane.part("ContentLeftPadding");
        // The toggle and the back button, side by side.
        let left = if overlay { 80.0 } else { 0.0 };
        assert_eq!(number(&padding, PROP_FRAMEWORKELEMENT_WIDTH), left, "{mode}: content padding");

        if overlay {
            NavigationView::set_is_pane_open(&pane.nav, true).expect("IsPaneOpen");
            pane.settle();
            assert_eq!(margin(&pane.part(TOGGLE)), expected, "beside the close button");
            assert_eq!(width(&pane, "PaneHeaderCloseButtonColumn"), pixels(40.0), "close button column");
            assert_eq!(number(&padding, PROP_FRAMEWORKELEMENT_WIDTH), 80.0, "toggle and close button");
        }

        NavigationView::set_is_back_button_visible(&pane.nav, BACK_BUTTON_VISIBLE_COLLAPSED).expect("IsBackButtonVisible");
        pane.settle();
        assert!(pane.drawn(BACK).is_none() && pane.drawn(CLOSE).is_none(), "{mode}: collapsed");
        assert_eq!(margin(&pane.part(TOGGLE)), [0.0; 4], "{mode}: no back button");
        assert_eq!(back_row(&pane), pixels(0.0), "{mode}: no back button row");
    }
}

/// The content of a minimal pane starts beside the buttons.
#[test]
fn left_minimal_header_starts_beside_the_buttons() {
    let pane = Pane::new("LeftMinimal", r#"IsBackButtonVisible="Visible""#);
    let header = pane.part("HeaderContent");
    let slot = bounds(&header)[0] - margin(&header)[0];
    assert_eq!(slot, 80.0, "the column of the header starts after 40 + 40 px");
}

#[test]
fn pane_buttons_follow_a_change_of_the_pane_display_mode() {
    let mut pane = Pane::new("Left", r#"IsBackButtonVisible="Visible""#);
    for (step, mode, open, expected) in [
        ("LeftMinimal", PANE_DISPLAY_MODE_LEFT_MINIMAL, false, [40.0, 0.0, 0.0, 0.0]),
        ("Left again", PANE_DISPLAY_MODE_LEFT, true, [0.0, 40.0, 0.0, 0.0]),
        ("LeftCompact", PANE_DISPLAY_MODE_LEFT_COMPACT, false, [0.0, 40.0, 0.0, 0.0]),
    ] {
        pane.set_mode(mode);
        assert_eq!(pane.is_open(), open, "{step}");
        assert_eq!(margin(&pane.part(TOGGLE)), expected, "{step}");
        pane.check_layout(step);
        assert_eq!(pane.click(BACK), (vec![BACK.to_string()], 1), "{step}");
    }
    pane.set_mode(PANE_DISPLAY_MODE_TOP);
    assert_eq!(pane.click(BACK), (vec![BACK.to_string()], 1), "Top");
    pane.set_mode(PANE_DISPLAY_MODE_LEFT);
    assert_eq!(margin(&pane.part(TOGGLE)), [0.0, 40.0, 0.0, 0.0], "Left after Top");
    pane.check_layout("Left after Top");
    assert_eq!(pane.click(BACK), (vec![BACK.to_string()], 1), "Left after Top");
}

/// Without a toggle button the pane title stands in its place, and gets the margin.
#[test]
fn pane_title_without_a_toggle_button_has_the_margin() {
    let mut pane = Pane::new("Left", r#"IsBackButtonVisible="Visible" IsPaneToggleButtonVisible="False" PaneTitle="Title""#);
    let check = |pane: &Pane, step: &str, expected: [f64; 4]| {
        let holder = pane.part("PaneTitleHolder");
        assert!(is_visible(&holder), "{step}");
        assert_eq!(margin(&holder), expected, "{step}");
        assert_eq!(margin(&pane.part(TOGGLE)), [0.0; 4], "{step}: the hidden toggle button");
        let button = pane.drawn(BACK).or_else(|| pane.drawn(CLOSE)).expect("back or close button");
        let title = bounds(&pane.part("PaneTitleTextBlock"));
        assert!(button[2] <= title[0] || button[3] <= title[1], "{step}: {button:?} covers the title {title:?}");
    };
    check(&pane, "Left", [0.0, 40.0, 0.0, 0.0]);
    assert_eq!(pane.click(BACK), (vec![BACK.to_string()], 1), "Left");
    pane.set_mode(PANE_DISPLAY_MODE_LEFT_MINIMAL);
    NavigationView::set_is_pane_open(&pane.nav, true).expect("IsPaneOpen");
    pane.settle();
    check(&pane, "LeftMinimal, open", [40.0, 0.0, 0.0, 0.0]);
    pane.set_mode(PANE_DISPLAY_MODE_TOP);
    pane.set_mode(PANE_DISPLAY_MODE_LEFT);
    check(&pane, "Left after Top", [0.0, 40.0, 0.0, 0.0]);
}

/// Hover and keyboard focus open the button's own tooltip.
fn check_tool_tips(pane: &mut Pane, step: &str, rows: &[(&str, &str)]) {
    for &(name, text) in rows {
        let hover = pane.hover(name);
        assert_eq!(tool_tip_text(hover.clone()).as_deref(), Some(text), "{step}: hover over {name}");
        let focus = pane.tab_to(name);
        assert_eq!(tool_tip_text(focus.clone()).as_deref(), Some(text), "{step}: focus on {name}");
        if name == CLOSE {
            // The toggle button has the same text, so compare the objects.
            let own = pane.part("NavigationViewCloseButtonToolTip");
            assert!([hover, focus].iter().flatten().all(|tool_tip| tool_tip.ptr_eq(&own)), "{step}: {name}");
        }
    }
}

#[test]
fn pane_buttons_show_their_own_tool_tips() {
    for (mode, rows) in [
        ("Left", &[(BACK, "Back"), (TOGGLE, "Close Navigation")][..]),
        ("LeftCompact", &[(BACK, "Back"), (TOGGLE, "Open Navigation")]),
        ("LeftMinimal", &[(BACK, "Back"), (TOGGLE, "Open Navigation")]),
        ("Top", &[(BACK, "Back")]),
    ] {
        let mut pane = Pane::new(mode, r#"IsBackButtonVisible="Visible""#);
        check_tool_tips(&mut pane, mode, rows);
    }
    let mut pane = Pane::new("LeftMinimal", r#"IsBackButtonVisible="Visible""#);
    pane.click(TOGGLE);
    assert!(pane.is_open());
    check_tool_tips(&mut pane, "LeftMinimal, open", &[(CLOSE, "Close Navigation"), (TOGGLE, "Close Navigation")]);
}

/// Loads a NavigationView made in code, as `UITestHelper.Load`.
fn load_navigation_view(mode: i64, width: f64, items: &[&str], more: impl FnOnce(&Strong<DependencyObject>)) -> Pane {
    support::install_fluent();
    let nav = NavigationView::create();
    NavigationView::set_is_back_button_visible(&nav, BACK_BUTTON_VISIBLE_VISIBLE).expect("IsBackButtonVisible");
    NavigationView::set_pane_display_mode(&nav, mode).expect("PaneDisplayMode");
    nav.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(width)).expect("Width");
    nav.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(400.0)).expect("Height");
    let menu = NavigationView::menu_items(&nav).expect("MenuItems");
    for name in items {
        let item = NavigationViewItem::create();
        ContentControl::set_content(&item, Value::Str((*name).into())).expect("Content");
        ItemCollection::append(&menu, Value::Object(item));
    }
    more(&nav);
    let mut host = HeadlessHost::new(1024.0, 720.0, 1.0).expect("host");
    host.set_content(nav.clone()).expect("content");
    host.run_until_idle().expect("NavigationView settles");
    Pane::attach(host, nav)
}

/// The left edge of `element` in the NavigationView.
fn left_in(nav: &Strong<DependencyObject>, element: &Strong<DependencyObject>) -> f64 {
    bounds(element)[0] - bounds(nav)[0]
}

/// Ported from Given_NavigationView `When_BackButtonVisible_Matches_WinUI_Metrics`.
#[test]
fn when_back_button_visible_matches_win_ui_metrics() {
    let pane = load_navigation_view(PANE_DISPLAY_MODE_LEFT, 400.0, &["Home", "Profile"], |nav| {
        nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_ISSETTINGSVISIBLE), Value::Bool(false)).expect("IsSettingsVisible");
    });
    let back = pane.part(BACK);
    assert_eq!(margin(&back), [4.0, 2.0, 4.0, 2.0], "Back button margin");
    let size = UIElement::render_size(&back);
    assert!((size.height - 36.0).abs() <= 0.5, "Back button height should be 36, was {}", size.height);
    assert!((size.width - 40.0).abs() <= 0.5, "Back button width should be 40, was {}", size.width);

    let root_grid = descendant_named(&back, "RootGrid").pop().expect("Back button template RootGrid should be present");
    let Value::Struct(StructValue::CornerRadius(corners)) = root_grid.get_value(PropertyIndex(PROP_GRID_CORNERRADIUS)) else {
        panic!("CornerRadius");
    };
    assert_ne!(corners, CornerRadius::default(), "Back button corners should be rounded, not square");

    let left = left_in(&pane.nav, &back);
    assert!((left - 4.0).abs() <= 0.5, "Back button left edge should be at x=4, was {left}");
    // Not in the upstream test, which passes also while the toggle button covers the back button.
    pane.check_layout("Left");
}

/// Ported from Given_NavigationView `When_BackButtonVisible_PaneToggleButton_Not_Clipped`.
#[test]
fn when_back_button_visible_pane_toggle_button_not_clipped() {
    let pane = load_navigation_view(PANE_DISPLAY_MODE_AUTO, 600.0, &["Home"], |nav| {
        nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_OPENPANELENGTH), Value::F64(200.0)).expect("OpenPaneLength");
        let resources = ResourceDictionary::create();
        for key in ["NavigationViewContentMargin", "NavigationViewMinimalContentMargin"] {
            let margin = Thickness { left: 0.0, top: 48.0, right: 0.0, bottom: 0.0 };
            ResourceDictionary::insert(&resources, ResourceKey::string(key), Value::Struct(StructValue::Thickness(margin)));
        }
        nav.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES), Value::Object(resources)).expect("Resources");
    });
    let toggle = pane.part(TOGGLE);
    let height = f64::from(UIElement::render_size(&toggle).height);
    assert!((height - 40.0).abs() <= 1.0, "Toggle button should not be collapsed, height was {height}");

    let layout_root = descendant_named(&toggle, "LayoutRoot").pop().expect("Toggle button template LayoutRoot should be present");
    let bottom = bounds(&layout_root)[3] - bounds(&toggle)[1];
    assert!(bottom <= height - 1.5, "Toggle inner content should keep its bottom margin (no clip): {bottom} in {height}");

    let back = left_in(&pane.nav, &pane.part(BACK));
    let toggle = left_in(&pane.nav, &toggle);
    assert!((back - 4.0).abs() <= 0.5, "Back button should sit at x=4: {back}");
    assert!((toggle - 40.0).abs() <= 0.5, "Toggle button should be offset by the back button width: back={back}, toggle={toggle}");
}

// ---- the split of the top pane (261227-f74) ----

const BAR: &str = "TopNavMenuItemsHost";
const MORE: &str = "TopNavOverflowButton";

thread_local! {
    /// The events of the NavigationView, in order.
    static EVENTS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn on_item_invoked(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    EVENTS.with_borrow_mut(|events| events.push("ItemInvoked"));
}

extern "C" fn on_selection_changed(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    EVENTS.with_borrow_mut(|events| events.push("SelectionChanged"));
}

/// The text of an item, a container or a data item.
fn text_of(value: &Value) -> String {
    match value {
        Value::Str(text) => text.to_string(),
        Value::Object(item) => match ContentControl::content(item) {
            Value::Str(text) => text.to_string(),
            other => panic!("the content of an item: {other:?}"),
        },
        other => panic!("an item: {other:?}"),
    }
}

/// "Item 0", "Item 1", ...
fn numbered(count: usize) -> Vec<String> {
    (0..count).map(|index| format!("Item {index}")).collect()
}

/// A window with one top NavigationView, driven only through the input of the host.
struct TopPane {
    host: HeadlessHost,
    nav: Strong<DependencyObject>,
}

impl TopPane {
    /// `more` are more attributes; `parts` are more property elements.
    fn load(width: f32, items: &[String], more: &str, parts: &str) -> TopPane {
        let items: String = items.iter().map(|item| format!(r#"<NavigationViewItem Content="{item}" />"#)).collect();
        let page = format!(
            r#"<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
    <NavigationView PaneDisplayMode="Top" IsBackButtonVisible="Collapsed" {more}>
        <NavigationView.MenuItems>{items}</NavigationView.MenuItems>
        {parts}
        <TextBlock Text="Content" Margin="12" />
    </NavigationView>
</Grid>"#
        );
        let (host, root) = support::load_page(&page, (width, 500.0));
        let nav = VisualTreeHelper::get_child(&root, 0).expect("NavigationView");
        let null = std::ptr::null_mut();
        for (event, handler) in [
            (EVENT_NAVIGATIONVIEW_ITEMINVOKED, on_item_invoked as uno_props::events::RoutedEventHandlerFn),
            (EVENT_NAVIGATIONVIEW_SELECTIONCHANGED, on_selection_changed),
        ] {
            UIElement::add_handler(&nav, EventIndex(event), handler, null, None, false);
        }
        EVENTS.take();
        TopPane { host, nav }
    }

    fn part(&self, name: &str) -> Strong<DependencyObject> {
        Control::get_template_child(&self.nav, name).unwrap_or_else(|| panic!("no part {name}"))
    }

    fn settle(&mut self) {
        self.host.pump_frames(60).expect("frames");
    }

    fn menu_items(&self) -> Strong<DependencyObject> {
        NavigationView::menu_items(&self.nav).expect("MenuItems")
    }

    fn all(&self) -> Vec<String> {
        let items = self.menu_items();
        (0..ItemCollection::size(&items)).map(|index| text_of(&ItemCollection::get_at(&items, index).expect("item"))).collect()
    }

    /// The elements in the bar.
    fn containers(&self) -> Vec<Strong<DependencyObject>> {
        let bar = self.part(BAR);
        (0..).map_while(|index| ItemsRepeater::try_get_element(&bar, index)).collect()
    }

    fn bar(&self) -> Vec<String> {
        self.containers().into_iter().map(|item| text_of(&Value::Object(item))).collect()
    }

    fn flyout(&self) -> Strong<DependencyObject> {
        match self.part(MORE).get_value(PropertyIndex(PROP_BUTTON_FLYOUT)) {
            Value::Object(flyout) => flyout,
            other => panic!("Flyout: {other:?}"),
        }
    }

    fn entries(&self) -> Vec<Strong<DependencyObject>> {
        let items = MenuFlyout::items(&self.flyout());
        (0..ItemCollection::size(&items))
            .map(|index| match ItemCollection::get_at(&items, index) {
                Ok(Value::Object(entry)) => entry,
                other => panic!("entry {index}: {other:?}"),
            })
            .collect()
    }

    fn menu(&self) -> Vec<String> {
        self.entries().iter().map(|entry| MenuFlyoutItem::text(entry)).collect()
    }

    fn has_button(&self) -> bool {
        is_visible(&self.part(MORE))
    }

    fn selected(&self) -> Option<String> {
        match NavigationView::selected_item(&self.nav) {
            Value::Null => None,
            item => Some(text_of(&item)),
        }
    }

    /// Every item is in the bar or in the menu, in order, and the bar fits. One more frame changes
    /// nothing.
    fn check(&mut self, step: &str) -> (Vec<String>, Vec<String>) {
        let split = (self.bar(), self.menu());
        let (bar, menu) = &split;
        assert_eq!(self.has_button(), !menu.is_empty(), "{step}: the button leads to the menu {menu:?}");
        let all = self.all();
        let in_order = |part: &[String]| all.iter().filter(|item| part.contains(item)).eq(part.iter());
        assert!(in_order(bar) && in_order(menu), "{step}: the order of {bar:?} and {menu:?} in {all:?}");
        assert!(!bar.iter().any(|item| menu.contains(item)), "{step}: in the bar and in the menu: {split:?}");
        assert_eq!(bar.len() + menu.len(), all.len(), "{step}: {split:?} hold all of {all:?}");

        // From left to right: the items, the button, the footer.
        let pane = bounds(&self.part("TopNavGrid"));
        let mut at = pane[0];
        let mut parts = self.containers();
        parts.extend(self.has_button().then(|| self.part(MORE)));
        parts.push(self.part("PaneFooterOnTopPane"));
        parts.push(self.part("TopFooterMenuItemsHost"));
        for part in &parts {
            let [left, _, right, _] = bounds(part);
            if right > left {
                assert!(left >= at - 0.5 && right <= pane[2] + 0.5, "{step}: {left}..{right} after {at} in the pane {pane:?}");
                at = right;
            }
        }
        self.host.pump_frames(1).expect("a frame");
        assert_eq!((self.bar(), self.menu()), split, "{step}: one more frame");
        split
    }

    fn click(&mut self, element: &Strong<DependencyObject>) {
        let [left, top, right, bottom] = bounds(element);
        assert!(right > left && bottom > top, "the element has a size");
        let (x, y) = ((left + right) / 2.0, (top + bottom) / 2.0);
        let mut mouse = self.host.mouse();
        mouse.move_to(&mut self.host, x, y).expect("move");
        self.host.pump_frames(1).expect("a frame");
        mouse.tap(&mut self.host, x, y).expect("click");
        self.settle();
    }

    /// Clicks the button, then the entry. Returns the events of the NavigationView.
    fn click_entry(&mut self, text: &str) -> Vec<&'static str> {
        assert!(self.has_button(), "the overflow button is visible");
        self.click(&self.part(MORE));
        assert!(FlyoutBase::is_open(&self.flyout()), "a click on the button opens the menu");
        let entry = self.entries().into_iter().find(|entry| MenuFlyoutItem::text(entry) == text);
        EVENTS.take();
        self.click(&entry.unwrap_or_else(|| panic!("no entry {text}")));
        assert!(!FlyoutBase::is_open(&self.flyout()), "a click on the entry closes the menu");
        EVENTS.take()
    }
}

/// The time until the core wants its next frame, `None` for never.
fn next_frame() -> Option<u64> {
    uno_anim::time_manager::next_tick_ns()
}

#[test]
fn top_items_that_do_not_fit_are_in_the_overflow_menu_after_the_load() {
    let mut pane = TopPane::load(800.0, &numbered(14), "", "");
    assert!(pane.has_button(), "14 items do not fit in 800: the overflow button is visible after the load");
    let (bar, menu) = pane.check("load");
    assert_eq!([bar, menu.clone()].concat(), numbered(14), "the last items are in the menu");
    // The bar is full.
    let free = bounds(&pane.part("TopFooterMenuItemsHost"))[0] - bounds(&pane.part(MORE))[2];
    let [left, _, right, _] = bounds(&pane.containers()[1]);
    assert!(free < 2.0 * (right - left), "{free} px are free");
}

#[test]
fn a_click_in_the_overflow_menu_selects_the_item_after_the_load() {
    let mut pane = TopPane::load(800.0, &numbered(14), "", "");
    assert_eq!(pane.click_entry("Item 13"), ["ItemInvoked", "SelectionChanged"]);
    assert_eq!(pane.selected().as_deref(), Some("Item 13"));
}

#[test]
fn top_items_that_fit_have_no_overflow_button() {
    let mut pane = TopPane::load(800.0, &numbered(3), "", "");
    let (bar, menu) = pane.check("load");
    assert_eq!((bar, menu), (numbered(3), vec![]));
}

/// WinUI measures the whole `TopNavGrid` (NavigationView.cpp:3558).
#[test]
fn the_other_parts_of_the_top_pane_count_in_the_width() {
    let items = numbered(9);
    let mut pane = TopPane::load(800.0, &items, r#"IsSettingsVisible="False""#, "");
    assert_eq!(pane.check("only items").1, Vec::<String>::new(), "the items alone fit");
    let footer = r#"<NavigationView.PaneFooter><Button Content="Footer" /></NavigationView.PaneFooter>"#;
    // `UpdatePaneTitleFrameworkElementParents` puts the title there without a toggle button.
    let mut pane = TopPane::load(800.0, &items, r#"PaneTitle="A long title" IsPaneToggleButtonVisible="False""#, footer);
    assert!(pane.has_button(), "title, footer and settings item take the place of items");
    pane.check("with the other parts");
}

#[test]
fn the_top_split_is_idle_after_the_load() {
    let mut pane = TopPane::load(800.0, &numbered(14), "", "");
    assert!(pane.has_button(), "the overflow button is visible after the load");
    let split = pane.check("load");
    for _ in 0..60 {
        pane.host.pump_frames(1).expect("a frame");
        assert_eq!(next_frame(), None, "no frame is asked for");
    }
    assert_eq!((pane.bar(), pane.menu()), split);
}
