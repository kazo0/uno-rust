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
//! 261227-pyl (CTRL-03) adds the entries that `MenuItemsSource` and `FooterMenuItemsSource` make from
//! data: invoked, selected and templated in every pane.
//!
//! 261227-vgf (CTRL-03, XAML-01) adds the items in `<NavigationViewItem.MenuItems>`.
//!
//! 261228-g48 (CTRL-03) adds the expand arrow of an item with children.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ScrollViewer_Partial.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.cs

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_element::automation::{FrameworkElementAutomationPeer, uia_pattern_provider};
use uno_element::dropdowns::auto_suggest_box::AutoSuggestBox;
use uno_element::focus_properties::{are_all_ancestors_visible, is_visible};
use uno_element::navigation::{
    BACK_BUTTON_VISIBLE_COLLAPSED, BACK_BUTTON_VISIBLE_VISIBLE, NavigationView, NavigationViewItem,
    NavigationViewItemInvokedEventArgs, NavigationViewSelectionChangedEventArgs,
    PANE_DISPLAY_MODE_AUTO, PANE_DISPLAY_MODE_LEFT, PANE_DISPLAY_MODE_LEFT_COMPACT,
    PANE_DISPLAY_MODE_LEFT_MINIMAL, PANE_DISPLAY_MODE_TOP, NavigationViewItemBase, OVERFLOW_LABEL_MODE_MORE_LABEL,
    OVERFLOW_LABEL_MODE_NO_LABEL, POSITION_LEFT_FOOTER, POSITION_LEFT_NAV, POSITION_TOP_FOOTER, POSITION_TOP_PRIMARY,
};
use uno_element::repeater::{ItemsRepeater, ItemsSourceView};
use uno_element::scrolling::ScrollViewer;
use uno_element::{
    Border, Button, FrameworkElement, ColumnDefinition, ContentControl, Control, EventIndex, FlyoutBase, FocusManager, FocusState, Grid, ItemCollection,
    MenuFlyout, MenuFlyoutItem, Popup, RoutedEventArgs, RowDefinition, RowDefinitionCollection, ToolTip, UIElement, VisualTreeHelper,
    DataTemplateSelector, DataTemplateSelectorOverrides, VisualState, VisualStateGroup, VisualStateManager,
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
    EVENT_NAVIGATIONVIEW_SELECTIONCHANGED, PROP_BUTTON_FLYOUT, PROP_NAVIGATIONVIEW_AUTOSUGGESTBOX,
    PROP_NAVIGATIONVIEW_ISBACKBUTTONVISIBLE, PROP_NAVIGATIONVIEW_OVERFLOWLABELMODE, PROP_NAVIGATIONVIEW_PANECUSTOMCONTENT,
    PROP_NAVIGATIONVIEW_PANEDISPLAYMODE, PROP_NAVIGATIONVIEW_PANEFOOTER, PROP_NAVIGATIONVIEW_PANEHEADER,
    PROP_NAVIGATIONVIEW_ISPANETOGGLEBUTTONVISIBLE, PROP_NAVIGATIONVIEWITEM_MENUITEMSSOURCE, PROP_TEXTBLOCK_TEXT, TYPE_DATATEMPLATESELECTOR, TYPE_ITEMSREPEATER,
    TYPE_NAVIGATIONVIEWITEM, TYPE_NAVIGATIONVIEWITEMSEPARATOR, EVENT_FRAMEWORKELEMENT_LOADED,
};
use uno_props::{ClassVTable, DependencyObject, StructValue, Value};
use uno_styling::{ResourceDictionary, ResourceKey};
use uno_types::{CornerRadius, GridLength, GridUnitType, Thickness};
use uno_xaml::uno_binding::{BindableObject, ExternalObjectReference, PropertyChangeFn, SourceError};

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
        Value::Object(item) if ExternalObjectReference::is_external_object_reference(item) => {
            let title = ExternalObjectReference::target(item).and_then(|object| object.get("Title").ok()).flatten();
            text_of(&title.expect("a Title"))
        }
        Value::Object(item) => match ContentControl::content(item) {
            Value::Str(text) => text.to_string(),
            Value::Object(data) if ExternalObjectReference::is_external_object_reference(&data) => text_of(&Value::Object(data)),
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
        let mode = if more.contains("PaneDisplayMode") { "" } else { r#"PaneDisplayMode="Top""# };
        let page = format!(
            r#"<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
    <NavigationView {mode} IsBackButtonVisible="Collapsed" {more}>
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

    /// The item with `text` in `MenuItems`.
    fn item(&self, text: &str) -> Strong<DependencyObject> {
        let index = self.all().iter().position(|item| item == text).unwrap_or_else(|| panic!("no {text}"));
        match ItemCollection::get_at(&self.menu_items(), index as u32) {
            Ok(Value::Object(item)) => item,
            other => panic!("{text}: {other:?}"),
        }
    }

    fn set(&mut self, property: u32, value: Value) {
        self.nav.set_value(PropertyIndex(property), value).expect("a property of the NavigationView");
        self.settle();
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

    /// Every item is in the bar or in the menu, in order, and the bar fits. Only the selected item
    /// has a selection indicator. One more frame changes nothing.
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
        let selected = self.selected();
        for container in self.containers() {
            let shows = descendant_named(&container, "SelectionIndicator").iter().any(|indicator| opacity(indicator) == 1.0);
            let text = text_of(&Value::Object(container));
            assert_eq!(shows, selected.as_ref() == Some(&text), "{step}: the indicator of {text}, {selected:?} is selected");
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

fn text(text: &str) -> Value {
    Value::Str(text.into())
}

fn new_item(content: &str) -> Strong<DependencyObject> {
    let item = NavigationViewItem::create();
    ContentControl::set_content(&item, text(content)).expect("Content");
    item
}

fn contains(items: &[String], item: &str) -> bool {
    items.iter().any(|other| other == item)
}

#[test]
fn a_click_on_an_overflow_entry_moves_the_item_into_the_bar() {
    let mut pane = TopPane::load(800.0, &numbered(14), "", "");
    pane.check("load");
    // The item selected before goes back into the menu when the bar needs its place.
    for item in ["Item 13", "Item 12", "Item 9"] {
        assert_eq!(pane.click_entry(item), ["ItemInvoked", "SelectionChanged"], "{item}");
        assert_eq!(pane.selected().as_deref(), Some(item));
        let (bar, _) = pane.check(item);
        assert!(contains(&bar, item), "{item} is in the bar {bar:?}");
        assert!(pane.has_button(), "{item}: the other items are still in the menu");
    }
}

#[test]
fn is_selected_on_an_overflow_item_moves_it_into_the_bar() {
    let mut pane = TopPane::load(800.0, &numbered(14), "", "");
    pane.check("load");
    NavigationViewItemBase::set_is_selected(&pane.item("Item 13"), true);
    pane.settle();
    assert_eq!(EVENTS.take(), ["SelectionChanged"]);
    assert_eq!(pane.selected().as_deref(), Some("Item 13"));
    let (bar, _) = pane.check("IsSelected");
    assert!(contains(&bar, "Item 13"), "Item 13 is in the bar {bar:?}");
}

/// WinUI moves an item with children when the menu closes, so `IsSelected` alone does not move it.
#[test]
fn an_overflow_item_with_children_moves_on_a_click_only() {
    let mut pane = TopPane::load(800.0, &numbered(14), "", "");
    let children = NavigationViewItem::menu_items(&pane.item("Item 13")).expect("MenuItems");
    ItemCollection::append(&children, Value::Object(new_item("Child")));
    pane.settle();
    let split = pane.check("load");
    NavigationViewItemBase::set_is_selected(&pane.item("Item 13"), true);
    pane.settle();
    assert_eq!(pane.selected().as_deref(), Some("Item 13"));
    assert_eq!(pane.check("IsSelected"), split);
    NavigationView::set_selected_item(&pane.nav, Value::Null).expect("SelectedItem");
    pane.settle();
    pane.click_entry("Item 13");
    let (bar, _) = pane.check("click");
    assert!(contains(&bar, "Item 13"), "Item 13 is in the bar {bar:?}");
}

#[test]
fn an_overflow_item_that_does_not_select_on_invoked_stays_in_the_menu() {
    let mut pane = TopPane::load(800.0, &numbered(14), "", "");
    let split = pane.check("load");
    NavigationViewItem::set_selects_on_invoked(&pane.item("Item 13"), false).expect("SelectsOnInvoked");
    assert_eq!(pane.click_entry("Item 13"), ["ItemInvoked"]);
    assert_eq!(pane.selected(), None);
    assert_eq!(pane.check("click"), split);
}

#[test]
fn a_selected_item_set_by_the_app_stays_in_the_overflow_menu() {
    let mut pane = TopPane::load(800.0, &numbered(14), "", "");
    let split = pane.check("load");
    NavigationView::set_selected_item(&pane.nav, Value::Object(pane.item("Item 13"))).expect("SelectedItem");
    pane.settle();
    assert_eq!(pane.selected().as_deref(), Some("Item 13"));
    assert_eq!(pane.check("SelectedItem"), split);
    // It is selected already, so the click only invokes it.
    assert_eq!(pane.click_entry("Item 13"), ["ItemInvoked"]);
    assert_eq!(pane.check("click"), split);
}

#[test]
fn the_top_split_follows_added_and_removed_items() {
    let mut pane = TopPane::load(800.0, &numbered(5), "", "");
    let items = pane.menu_items();
    assert_eq!(pane.check("load").1, Vec::<String>::new());
    for index in 5..14 {
        ItemCollection::append(&items, Value::Object(new_item(&format!("Item {index}"))));
        pane.settle();
        pane.check(&format!("Item {index} added"));
    }
    assert!(pane.has_button(), "14 items do not fit in 800");
    // The place of the change: in the bar, at the end, in front.
    ItemCollection::insert_at(&items, 0, Value::Object(new_item("First"))).expect("insert");
    pane.settle();
    assert_eq!(pane.check("First added").0[0], "First");
    ItemCollection::set_at(&items, 1, Value::Object(new_item("Second"))).expect("set");
    pane.settle();
    assert_eq!(pane.check("Second set").0[1], "Second");
    while ItemCollection::size(&items) > 5 {
        ItemCollection::remove_at(&items, ItemCollection::size(&items) - 1).expect("remove");
        pane.settle();
        pane.check("the last item removed");
    }
    assert!(!pane.has_button(), "5 items fit in 800");
}

#[test]
fn a_cleared_top_navigation_view_has_no_overflow_button() {
    let mut pane = TopPane::load(800.0, &numbered(14), "", "");
    pane.click_entry("Item 13");
    let items = pane.menu_items();
    ItemCollection::clear(&items);
    pane.settle();
    assert_eq!(pane.check("clear"), (vec![], vec![]));
    for index in 0..14 {
        ItemCollection::append(&items, Value::Object(new_item(&format!("New {index}"))));
    }
    pane.settle();
    pane.check("filled again");
    assert!(pane.has_button(), "14 items do not fit in 800");
}

#[test]
fn the_top_split_follows_the_menu_items_source() {
    let mut pane = TopPane::load(800.0, &[], "", "");
    let source = ItemCollection::create();
    for item in numbered(14) {
        ItemCollection::append(&source, text(&item));
    }
    NavigationView::set_menu_items_source(&pane.nav, Value::Object(source.clone())).expect("MenuItemsSource");
    pane.settle();
    pane.check("MenuItemsSource");
    assert!(pane.has_button(), "14 items do not fit in 800");
    ItemCollection::insert_at(&source, 0, text("First")).expect("insert");
    pane.settle();
    assert_eq!(pane.check("First added").0[0], "First");
    while ItemCollection::size(&source) > 5 {
        ItemCollection::remove_at(&source, 1).expect("remove");
        pane.settle();
        pane.check("an item removed");
    }
    assert!(!pane.has_button(), "5 items fit in 800");
    ItemCollection::clear(&source);
    pane.settle();
    assert_eq!(pane.check("clear"), (vec![], vec![]));
}

#[test]
fn the_top_split_follows_the_content_of_the_items() {
    let mut pane = TopPane::load(800.0, &numbered(14), "", "");
    let split = pane.check("load");
    let first = pane.item("Item 0");
    ContentControl::set_content(&first, text("A much longer text than before")).expect("Content");
    pane.settle();
    let (bar, _) = pane.check("a longer text");
    assert!(bar.len() < split.0.len(), "{bar:?} has fewer items than {:?}", split.0);
    ContentControl::set_content(&first, text("Item 0")).expect("Content");
    pane.settle();
    assert_eq!(pane.check("the old text"), split);
    ContentControl::set_content(&pane.item("Item 13"), text("Other")).expect("Content");
    pane.settle();
    assert_eq!(pane.check("an item in the menu").1.last().map(String::as_str), Some("Other"));
}

#[test]
fn the_top_split_follows_the_pane_display_mode() {
    let split = TopPane::load(800.0, &numbered(14), "", "").check("load");
    let mut pane = TopPane::load(800.0, &numbered(14), r#"PaneDisplayMode="Left""#, "");
    for round in 0..3 {
        pane.set(PROP_NAVIGATIONVIEW_PANEDISPLAYMODE, Value::Enum(PANE_DISPLAY_MODE_LEFT));
        let first = ItemsRepeater::try_get_element(&pane.part("MenuItemsHost"), 0).expect("the first item in the left pane");
        assert_eq!(text_of(&Value::Object(first.clone())), "Item 0", "round {round}");
        assert!(is_visible(&first) && are_all_ancestors_visible(&first), "round {round}: the left pane shows the item");
        pane.set(PROP_NAVIGATIONVIEW_PANEDISPLAYMODE, Value::Enum(PANE_DISPLAY_MODE_TOP));
        assert_eq!(pane.check(&format!("top, round {round}")), split);
    }
}

#[test]
fn the_selected_item_stays_in_the_bar_at_every_width() {
    let mut pane = TopPane::load(1000.0, &numbered(14), "", "");
    pane.set(PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(1000.0));
    let start = pane.check("load");
    let selected = start.0[start.0.len() / 2].clone();
    NavigationView::set_selected_item(&pane.nav, Value::Object(pane.item(&selected))).expect("SelectedItem");
    pane.settle();
    let widths: Vec<u32> = (0..=20).map(|step| 1000 - 40 * step).collect();
    for width in widths.iter().chain(widths.iter().rev()) {
        pane.set(PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(f64::from(*width)));
        let (bar, _) = pane.check(&format!("width {width}"));
        assert!(contains(&bar, &selected), "width {width}: {selected} is in the bar {bar:?}");
    }
    assert_eq!(pane.check("1000 again"), start);
}

type Action = Box<dyn FnOnce(&Strong<DependencyObject>)>;

thread_local! {
    static ON_LOADING: RefCell<Option<(Strong<DependencyObject>, Action)>> = const { RefCell::new(None) };
}

extern "C" fn on_loading(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    if let Some((nav, action)) = ON_LOADING.take() {
        action(&nav);
    }
}

/// Adds an item whose `Loading` handler, which runs in the measure pass, calls `action`.
fn change_in_the_measure_pass(count: usize, action: impl FnOnce(&Strong<DependencyObject>) + 'static) -> TopPane {
    let mut pane = TopPane::load(800.0, &numbered(count), "", "");
    pane.check("load");
    let item = new_item("Loading");
    UIElement::add_handler(&item, FrameworkElement::LOADING, on_loading, std::ptr::null_mut(), None, false);
    ON_LOADING.set(Some((pane.nav.clone(), Box::new(action))));
    ItemCollection::insert_at(&pane.menu_items(), 0, Value::Object(item)).expect("insert");
    pane.host.run_until_idle().expect("no layout cycle");
    assert!(ON_LOADING.take().is_none(), "the handler ran");
    pane.settle();
    pane
}

#[test]
fn a_loading_handler_removes_an_item_of_the_top_pane() {
    for count in [5, 14] {
        let mut pane = change_in_the_measure_pass(count, |nav| {
            let items = NavigationView::menu_items(nav).expect("MenuItems");
            ItemCollection::remove_at(&items, 1).expect("remove");
        });
        pane.check(&format!("{count} items"));
        assert_eq!(pane.all()[..2], ["Loading", "Item 1"]);
        assert_eq!(pane.has_button(), count == 14);
    }
}

#[test]
fn a_loading_handler_adds_items_to_the_top_pane() {
    for count in [5, 14] {
        let mut pane = change_in_the_measure_pass(count, |nav| {
            let items = NavigationView::menu_items(nav).expect("MenuItems");
            for index in 0..9 {
                ItemCollection::append(&items, Value::Object(new_item(&format!("Added {index}"))));
            }
        });
        pane.check(&format!("{count} items"));
        assert_eq!(pane.all().len(), count + 10);
        assert!(pane.has_button(), "{count} items and 10 more do not fit in 800");
    }
}

#[test]
fn a_loading_handler_leaves_the_top_mode() {
    let mut pane = change_in_the_measure_pass(14, |nav| {
        NavigationView::set_pane_display_mode(nav, PANE_DISPLAY_MODE_LEFT).expect("PaneDisplayMode");
    });
    let left = ItemsRepeater::try_get_element(&pane.part("MenuItemsHost"), 0).expect("the first item in the left pane");
    assert_eq!(text_of(&Value::Object(left.clone())), "Loading");
    let [x, _, right, _] = bounds(&left);
    assert!(is_visible(&left) && right > x && x >= 0.0, "the left pane shows the item");
    pane.set(PROP_NAVIGATIONVIEW_PANEDISPLAYMODE, Value::Enum(PANE_DISPLAY_MODE_TOP));
    pane.check("top again");
    assert!(pane.has_button(), "15 items do not fit in 800");
}

/// The two styles of the theme have the same width, so the page has a wider one.
#[test]
fn the_top_split_follows_the_overflow_label_mode() {
    let wide = r#"<NavigationView.Resources>
        <Style x:Key="NavigationViewOverflowButtonNoLabelStyleWhenPaneOnTop" TargetType="Button" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
            <Setter Property="Width" Value="200" />
        </Style>
    </NavigationView.Resources>"#;
    let expected = TopPane::load(800.0, &numbered(14), r#"OverflowLabelMode="NoLabel""#, wide).check("NoLabel from the start");
    let mut pane = TopPane::load(800.0, &numbered(14), "", wide);
    let split = pane.check("load");
    assert!(expected.0.len() < split.0.len(), "the wide button takes the place of items: {expected:?}");
    pane.set(PROP_NAVIGATIONVIEW_OVERFLOWLABELMODE, Value::Enum(OVERFLOW_LABEL_MODE_NO_LABEL));
    assert_eq!(pane.check("NoLabel"), expected);
    pane.set(PROP_NAVIGATIONVIEW_OVERFLOWLABELMODE, Value::Enum(OVERFLOW_LABEL_MODE_MORE_LABEL));
    assert_eq!(pane.check("MoreLabel"), split);
}

/// The items just fit. A part that appears in the pane takes their place. The content of the page is
/// as wide as the window, so the layout alone does not tell the NavigationView about the part.
#[test]
fn the_top_split_follows_the_other_parts_of_the_pane() {
    let button = || {
        let button = Button::create();
        ContentControl::set_content(&button, text("Button")).expect("Content");
        Value::Object(button)
    };
    let rows: [(&str, u32, Value, Option<Value>); 7] = [
        ("IsBackButtonVisible", PROP_NAVIGATIONVIEW_ISBACKBUTTONVISIBLE, Value::Enum(BACK_BUTTON_VISIBLE_VISIBLE), Some(Value::Enum(BACK_BUTTON_VISIBLE_COLLAPSED))),
        ("AutoSuggestBox", PROP_NAVIGATIONVIEW_AUTOSUGGESTBOX, Value::Object(AutoSuggestBox::create()), Some(Value::Null)),
        ("IsSettingsVisible", PROP_NAVIGATIONVIEW_ISSETTINGSVISIBLE, Value::Bool(true), Some(Value::Bool(false))),
        // The title is in the pane only without the toggle button.
        ("PaneTitle", PROP_NAVIGATIONVIEW_ISPANETOGGLEBUTTONVISIBLE, Value::Bool(false), Some(Value::Bool(true))),
        ("PaneHeader", PROP_NAVIGATIONVIEW_PANEHEADER, button(), None),
        ("PaneCustomContent", PROP_NAVIGATIONVIEW_PANECUSTOMCONTENT, button(), None),
        ("PaneFooter", PROP_NAVIGATIONVIEW_PANEFOOTER, button(), None),
    ];
    for (name, property, on, off) in rows {
        let mut pane = TopPane::load(1000.0, &numbered(9), r#"IsSettingsVisible="False" PaneTitle="A long title""#, "");
        let content = Border::create();
        content.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(1000.0)).expect("Width");
        ContentControl::set_content(&pane.nav, Value::Object(content)).expect("Content");
        let grid = pane.part("TopNavGrid");
        let free = UIElement::render_size(&grid).width - UIElement::desired_size(&grid).width;
        // WinUI wants 5 px more before it takes the last items back.
        pane.set(PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(f64::from((1000.0 - free).ceil() + 10.0)));
        assert!(!pane.has_button(), "{name}: the items fit");
        pane.check(name);
        pane.set(property, on);
        pane.check(&format!("{name} on"));
        assert!(pane.has_button(), "{name} takes the place of an item");
        if let Some(off) = off {
            pane.set(property, off);
            pane.check(&format!("{name} off"));
            assert!(!pane.has_button(), "{name} gives the place back");
        }
    }
}

// ---- upstream tests of the top pane, with the real theme ----

/// uno@2644c82a6f Given_NavigationView.cs When_TopNav_Resize_SelectedItem_Moves_To_Overflow_Does_Not_Throw,
/// with the menu open while the width changes. 900 px in place of 800, so that the ten items fit
/// with this font.
#[test]
fn when_top_nav_resize_selected_item_with_the_menu_open() {
    let mut pane = TopPane::load(900.0, &numbered(10), r#"IsSettingsVisible="False""#, "");
    assert_eq!(pane.check("load").1, Vec::<String>::new(), "the last item is in the bar at first");
    NavigationView::set_selected_item(&pane.nav, Value::Object(pane.item("Item 9"))).expect("SelectedItem");
    pane.set(PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(250.0));
    pane.check("250");
    pane.click(&pane.part(MORE));
    for width in [500.0, 250.0] {
        assert!(FlyoutBase::is_open(&pane.flyout()), "the menu is open");
        pane.set(PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width));
        pane.check(&format!("{width} with the menu open"));
    }
    assert_eq!(pane.selected().as_deref(), Some("Item 9"));
    FlyoutBase::hide(&pane.flyout());
    pane.settle();
    pane.check("the menu is closed");
}

/// uno@2644c82a6f Given_NavigationView.cs When_TopNav_Select_Overflow_Item_Overflow_Button_Remains.
#[test]
fn when_top_nav_select_overflow_item_at_ten_widths() {
    let titles = [
        "First Tab with large text",
        "Second Tab with large text",
        "Third Tab with large text",
        "Fourth Tab with large text",
        "Fifth Tab with large text and the last is larger then the other",
    ]
    .map(text);
    let mut selected = 0;
    for target in [1240, 1180, 1120, 1060, 1000, 940, 880, 820, 760, 700] {
        let mut pane = DataPane::load_wide(1400.0, PANE_DISPLAY_MODE_TOP, false, &titles, |nav| {
            let template = data_template(r#"<NavigationViewItem Content="{Binding}" />"#);
            NavigationView::set_menu_item_template(nav, template).expect("MenuItemTemplate");
            NavigationView::set_is_settings_visible(nav, false).expect("IsSettingsVisible");
            nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_ISPANETOGGLEBUTTONVISIBLE), Value::Bool(false)).expect("the toggle button");
        });
        // Shrink gradually, like a user dragging the window edge.
        for width in (target..=1380).rev().step_by(20) {
            pane.nav.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(f64::from(width))).expect("Width");
            pane.host.pump_frames(1).expect("a frame");
        }
        pane.settle();
        pane.check(&format!("{target}"));
        if !pane.has_button() {
            continue; // All items fit at this width, nothing to test.
        }
        selected += 1;
        pane.click_entry(&text_of(&titles[4]));
        assert_eq!(NavigationView::selected_item(&pane.nav), titles[4], "{target}");
        assert!(pane.has_button(), "{target}: the five items cannot fit");
        pane.check(&format!("{target}, selected"));
    }
    assert!(selected >= 5, "the items did not fit in {selected} of the widths");
}

/// winui@14364e6c TopModeTests.cs VerifyOverflowButtonIsCollapsedWhenOverflowMenuIsEmpty.
#[test]
fn verify_overflow_button_is_collapsed_when_overflow_menu_is_empty() {
    let mut pane = TopPane::load(800.0, &numbered(4), "", "");
    let grid = pane.part("TopNavGrid");
    let free = UIElement::render_size(&grid).width - UIElement::desired_size(&grid).width;
    let items = pane.menu_items();
    pane.set(PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(f64::from(800.0 - free - 10.0)));
    assert_eq!(pane.check("one item does not fit").1, ["Item 3"]);

    ItemCollection::remove_at(&items, 3).expect("remove");
    pane.settle();
    assert_eq!(pane.check("the only item of the menu is removed").1, Vec::<String>::new());

    ItemCollection::append(&items, Value::Object(new_item("Item 4")));
    pane.settle();
    assert_eq!(pane.check("an item is added").1, ["Item 4"]);

    ItemCollection::remove_at(&items, 0).expect("remove");
    pane.settle();
    assert_eq!(pane.check("an item of the bar is removed").1, Vec::<String>::new());
}

/// winui@14364e6c TopModeTests.cs TopNavigationOverflowWidthLongNavItemTest.
#[test]
fn top_navigation_overflow_width_long_nav_item_test() {
    let mut pane = TopPane::load(800.0, &[numbered(12), vec!["7".to_string()]].concat(), "", "");
    let count = pane.check("load").0.len();
    let long = "Gates and more text, wider than two of the other items";
    ItemCollection::append(&pane.menu_items(), Value::Object(new_item(long)));
    pane.settle();
    assert_eq!(pane.check("long item").0.len(), count, "the appended item goes to the menu");

    pane.click_entry(long);
    let (bar, _) = pane.check("long item selected");
    assert!(contains(&bar, long) && bar.len() + 2 <= count, "{bar:?} has at least two items less than {count}");

    pane.click_entry("7");
    let (bar, _) = pane.check("short item selected");
    assert!(!contains(&bar, long), "the long item is in the menu again");
    assert!(bar.len() >= count, "{bar:?} has as many items as at first, {count}");
}

/// winui@14364e6c TopModeTests.cs TopNavigationOverflowButtonClickTest, without the transition info.
#[test]
fn top_navigation_overflow_button_click_test() {
    let mut pane = TopPane::load(800.0, &["Home", "Apps", "Games", "Music"].map(String::from), "", "");
    for index in 0..10 {
        ItemCollection::append(&pane.menu_items(), Value::Object(new_item(&format!("Added Item {index}"))));
    }
    pane.settle();
    // The first selection raises both events.
    assert_eq!(pane.click_entry("Added Item 5"), ["ItemInvoked", "SelectionChanged"]);
    assert_eq!(pane.selected().as_deref(), Some("Added Item 5"));
}

/// winui@14364e6c TopModeTests.cs VerifyNavigationViewContentChangeOnTopNavImpactsLayout. The port
/// needs no `InvalidateMeasure` by the app for an item in the menu.
#[test]
fn verify_navigation_view_content_change_on_top_nav_impacts_layout() {
    let names = ["Home", "Apps", "Games", "Music", "Movies", "Television", "Books", "Magazines", "News", "Weather", "Sports", "Travel"];
    let mut pane = TopPane::load(800.0, &names.map(String::from), "", "");
    let games = pane.item("Games");
    let items: Vec<_> = names.iter().map(|name| pane.item(name)).collect();
    let is_in_bar = |pane: &TopPane| pane.containers().iter().any(|item| item.ptr_eq(&games));
    assert!(pane.has_button() && is_in_bar(&pane), "Games is in the bar");
    for round in 0..2 {
        ContentControl::set_content(&games, text(&"A long string ".repeat(12))).expect("Content");
        pane.settle();
        assert!(pane.has_button() && !is_in_bar(&pane), "round {round}: Games is in the menu");
        for item in &items {
            ContentControl::set_content(item, Value::Null).expect("Content");
        }
        pane.settle();
        assert!(!pane.has_button() && is_in_bar(&pane), "round {round}: every item is in the bar");
    }
}

/// uno@2644c82a6f NavigationViewTests.mux.cs VerifyClearingItemsCollectionDoesNotCrashWhenItemSelectedOnTopNav.
#[test]
fn verify_clearing_items_collection_does_not_crash_when_item_selected_on_top_nav() {
    let mut pane = TopPane::load(800.0, &["MenuItem 1", "MenuItem 2"].map(String::from), "", "");
    let (first, second) = (pane.item("MenuItem 1"), pane.item("MenuItem 2"));
    let select = |pane: &TopPane| {
        NavigationView::set_selected_item(&pane.nav, Value::Object(first.clone())).expect("SelectedItem");
        assert_eq!(pane.selected().as_deref(), Some("MenuItem 1"));
    };
    select(&pane);
    ItemCollection::clear(&pane.menu_items());
    let source = ItemCollection::create();
    for item in [&first, &second] {
        ItemCollection::append(&source, Value::Object(item.clone()));
    }
    NavigationView::set_menu_items_source(&pane.nav, Value::Object(source.clone())).expect("MenuItemsSource");
    pane.settle();
    select(&pane);
    ItemCollection::clear(&source);
    pane.settle();
    assert_eq!(pane.check("clear"), (vec![], vec![]));
}

// ---- entries made from data (261227-pyl) ----

const VK_ENTER: u32 = 13;
const VK_SPACE: u32 = 32;
const VK_END: u32 = 35;
const VK_HOME: u32 = 36;

/// A plain object of the app with fields that a template can bind to.
struct DataObject(Vec<(&'static str, Value)>);

impl DataObject {
    fn wrap(fields: &[(&'static str, Value)]) -> Value {
        Value::Object(ExternalObjectReference::wrap(Rc::new(DataObject(fields.to_vec()))))
    }
}

impl BindableObject for DataObject {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        Ok(self.0.iter().find(|(field, _)| *field == name).map(|(_, value)| value.clone()))
    }
    fn set(&self, _: &str, _: Value) -> Result<(), SourceError> {
        Err(SourceError::Unsupported)
    }
    fn subscribe(&self, _: &str, _: PropertyChangeFn, _: *mut c_void) -> u64 {
        0
    }
    fn unsubscribe(&self, _: &str, _: u64) {}
}

/// "Data 0", "Data 1", ...
fn strings(count: usize) -> Vec<Value> {
    (0..count).map(|index| text(&format!("Data {index}"))).collect()
}

/// Objects with the titles "Title 0", "Title 1", ...
fn objects(count: usize) -> Vec<Value> {
    (0..count).map(|index| DataObject::wrap(&[("Title", text(&format!("Title {index}")))])).collect()
}

fn collection(items: &[Value]) -> Strong<DependencyObject> {
    let collection = ItemCollection::create();
    for item in items {
        ItemCollection::append(&collection, item.clone());
    }
    collection
}

type DataEvent = (&'static str, Value, Option<Strong<DependencyObject>>);

thread_local! {
    static DATA_EVENTS: RefCell<Vec<DataEvent>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_data_event(_: *mut c_void, _: &DependencyObject, args: &mut RoutedEventArgs) {
    let event = if let Some(invoked) = args.payload::<NavigationViewItemInvokedEventArgs>() {
        assert!(!invoked.is_settings_invoked);
        ("ItemInvoked", invoked.invoked_item.clone(), invoked.invoked_item_container.clone())
    } else {
        let changed = args.payload::<NavigationViewSelectionChangedEventArgs>().expect("SelectionChanged");
        assert!(!changed.is_settings_selected);
        ("SelectionChanged", changed.selected_item.clone(), changed.selected_item_container.clone())
    };
    DATA_EVENTS.with_borrow_mut(|events| events.push(event));
}

/// A window with one NavigationView whose menu or footer entries come from `source`.
struct DataPane {
    /// The window, and the overflow menu in the top mode.
    window: TopPane,
    source: Strong<DependencyObject>,
    footer: bool,
    /// The mode and the list, for the messages.
    name: String,
}

impl std::ops::Deref for DataPane {
    type Target = TopPane;
    fn deref(&self) -> &TopPane {
        &self.window
    }
}

impl std::ops::DerefMut for DataPane {
    fn deref_mut(&mut self) -> &mut TopPane {
        &mut self.window
    }
}

impl DataPane {
    fn load(mode: i64, footer: bool, items: &[Value], before: impl FnOnce(&Strong<DependencyObject>)) -> DataPane {
        DataPane::load_wide(800.0, mode, footer, items, before)
    }

    /// `before` runs before the load, with the source set.
    fn load_wide(
        width: f32,
        mode: i64,
        footer: bool,
        items: &[Value],
        before: impl FnOnce(&Strong<DependencyObject>),
    ) -> DataPane {
        support::install_fluent();
        let nav = NavigationView::create();
        NavigationView::set_pane_display_mode(&nav, mode).expect("PaneDisplayMode");
        NavigationView::set_is_back_button_visible(&nav, BACK_BUTTON_VISIBLE_COLLAPSED).expect("IsBackButtonVisible");
        let source = collection(items);
        for event in [EVENT_NAVIGATIONVIEW_ITEMINVOKED, EVENT_NAVIGATIONVIEW_SELECTIONCHANGED] {
            UIElement::add_handler(&nav, EventIndex(event), record_data_event, std::ptr::null_mut(), None, false);
        }
        DATA_EVENTS.take();
        let host = HeadlessHost::new(width, 500.0, 1.0).expect("host");
        let name = format!("mode {mode}, {}", if footer { "footer" } else { "menu" });
        let mut pane = DataPane { window: TopPane { host, nav }, source: source.clone(), footer, name };
        pane.set_source(&source);
        before(&pane.nav);
        let nav = pane.nav.clone();
        pane.host.set_content(nav).expect("content");
        pane.host.run_until_idle().expect("NavigationView settles");
        pane.settle();
        pane
    }

    fn set_source(&mut self, source: &Strong<DependencyObject>) {
        self.source = source.clone();
        let source = Value::Object(source.clone());
        if self.footer {
            NavigationView::set_footer_menu_items_source(&self.nav, source).expect("FooterMenuItemsSource");
        } else {
            NavigationView::set_menu_items_source(&self.nav, source).expect("MenuItemsSource");
        }
    }

    /// The repeater that shows the source in the present mode.
    fn repeater(&self) -> Strong<DependencyObject> {
        let top = NavigationView::pane_display_mode(&self.nav) == PANE_DISPLAY_MODE_TOP;
        self.part(match (top, self.footer) {
            (false, false) => "MenuItemsHost",
            (false, true) => "FooterMenuItemsHost",
            (true, false) => "TopNavMenuItemsHost",
            (true, true) => "TopFooterMenuItemsHost",
        })
    }

    fn data(&self, index: u32) -> Value {
        ItemCollection::get_at(&self.source, index).expect("a data item")
    }

    fn realized(&self, index: i32) -> Option<Strong<DependencyObject>> {
        ItemsRepeater::try_get_element(&self.repeater(), index)
    }

    fn container(&self, index: i32) -> Strong<DependencyObject> {
        self.realized(index).unwrap_or_else(|| panic!("{}: no container {index}", self.name))
    }

    /// Every realized container of the repeater, with its index.
    fn containers(&self) -> Vec<(i32, Strong<DependencyObject>)> {
        (0..100).filter_map(|index| Some((index, self.realized(index)?))).collect()
    }

    fn container_name(&self, element: &Strong<DependencyObject>) -> String {
        match self.containers().iter().find(|(_, container)| container.ptr_eq(element)) {
            Some((index, _)) => format!("container {index}"),
            None => "another container".into(),
        }
    }

    fn item_name(&self, item: &Value) -> String {
        match item {
            Value::Null => "null".into(),
            Value::Str(text) => text.to_string(),
            Value::Object(object) => match ItemCollection::index_of(&self.source, item) {
                -1 => self.container_name(object),
                index => format!("Object {index}"),
            },
            other => panic!("an item: {other:?}"),
        }
    }

    /// The events since the last call, as "name: item, container".
    fn events(&self) -> Vec<String> {
        let events = DATA_EVENTS.take();
        let container = |container: &Option<_>| container.as_ref().map_or("no container".into(), |c| self.container_name(c));
        events.iter().map(|(name, item, c)| format!("{name}: {}, {}", self.item_name(item), container(c))).collect()
    }

    /// ItemInvoked and SelectionChanged, with the item and the container at `index`.
    fn both_events(&self, index: u32) -> [String; 2] {
        let item = self.item_name(&self.data(index));
        ["ItemInvoked", "SelectionChanged"].map(|event| format!("{event}: {item}, container {index}"))
    }

    fn invoked(&self, index: u32) -> [String; 1] {
        [self.both_events(index)[0].clone()]
    }

    fn selection_changed(&self, index: u32) -> [String; 1] {
        [self.both_events(index)[1].clone()]
    }

    /// Only the container at `index` is selected and shows the indicator.
    fn check_containers(&self, step: &str, index: Option<i32>) {
        let mut shown = 0;
        for name in ["MenuItemsHost", "FooterMenuItemsHost", "TopNavMenuItemsHost", "TopFooterMenuItemsHost"] {
            let repeater = self.part(name);
            for (at, container) in (0..100).filter_map(|at| Some((at, ItemsRepeater::try_get_element(&repeater, at)?))) {
                let expected = repeater.ptr_eq(&self.repeater()) && index == Some(at);
                let step = format!("{}, {step}: {name} {at}", self.name);
                assert_eq!(NavigationViewItemBase::is_selected(&container), expected, "{step}: IsSelected");
                let shows = descendant_named(&container, "SelectionIndicator").iter().any(|part| opacity(part) == 1.0);
                assert_eq!(shows, expected, "{step}: the indicator");
                shown += usize::from(shows);
            }
        }
        assert_eq!(shown, usize::from(index.is_some()), "{}, {step}: one container is selected", self.name);
    }

    /// SelectedItem is the item at `index` of the source, and its container is selected.
    fn check_selected(&self, step: &str, index: Option<u32>) {
        let selected = self.item_name(&NavigationView::selected_item(&self.nav));
        let expected = index.map_or(Value::Null, |index| self.data(index));
        assert_eq!(selected, self.item_name(&expected), "{}, {step}: SelectedItem", self.name);
        self.check_containers(step, index.map(|index| index as i32));
    }

    fn click(&mut self, index: i32) {
        let container = self.container(index);
        self.window.click(&container);
    }

    fn press_key(&mut self, index: i32, key: u32) {
        assert!(UIElement::focus(&self.container(index), FocusState::Keyboard), "{}: the focus", self.name);
        self.settle();
        let host = &mut self.window.host;
        host.keyboard().press_key(host, key).expect("a key");
        self.settle();
    }

    fn peer(&self, index: i32) -> Strong<DependencyObject> {
        FrameworkElementAutomationPeer::create_peer_for_element(&self.container(index)).expect("a peer")
    }
}

/// Three strings in the menu and in the footer of the left, the compact and the top pane, and
/// three plain objects in each of the panes.
fn for_each_data_pane(check: impl Fn(DataPane)) {
    for mode in [PANE_DISPLAY_MODE_LEFT, PANE_DISPLAY_MODE_LEFT_COMPACT, PANE_DISPLAY_MODE_TOP] {
        for footer in [false, true] {
            check(DataPane::load(mode, footer, &strings(3), |_| {}));
        }
        check(DataPane::load(mode, false, &objects(3), |_| {}));
    }
}

/// `invoke` acts on the container 1.
fn check_invoke(invoke: impl Fn(&mut DataPane)) {
    for_each_data_pane(|mut pane| {
        invoke(&mut pane);
        pane.settle();
        assert_eq!(pane.events(), pane.both_events(1), "{}", pane.name);
        pane.check_selected("invoked", Some(1));
    });
}

#[test]
fn a_click_invokes_and_selects_a_data_item() {
    check_invoke(|pane| pane.click(1));
}

#[test]
fn enter_invokes_and_selects_a_data_item() {
    check_invoke(|pane| pane.press_key(1, VK_ENTER));
}

#[test]
fn space_invokes_and_selects_a_data_item() {
    check_invoke(|pane| pane.press_key(1, VK_SPACE));
}

#[test]
fn automation_invoke_invokes_and_selects_a_data_item() {
    check_invoke(|pane| uia_pattern_provider::invoke::invoke(&pane.peer(1)).expect("Invoke"));
}

#[test]
fn automation_select_invokes_and_selects_a_data_item() {
    check_invoke(|pane| uia_pattern_provider::selection_item::select(&pane.peer(1)).expect("Select"));
}

#[test]
fn is_selected_on_a_data_container_selects_its_data_item() {
    for_each_data_pane(|mut pane| {
        NavigationViewItemBase::set_is_selected(&pane.container(1), true);
        pane.settle();
        assert_eq!(pane.events(), pane.selection_changed(1), "{}", pane.name);
        pane.check_selected("IsSelected", Some(1));
        NavigationViewItemBase::set_is_selected(&pane.container(1), false);
        pane.settle();
        assert_eq!(pane.events(), ["SelectionChanged: null, no container"], "{}", pane.name);
        pane.check_selected("not IsSelected", None);
    });
}

#[test]
fn a_selected_item_set_to_a_data_item_selects_its_container() {
    for_each_data_pane(|mut pane| {
        NavigationView::set_selected_item(&pane.nav, pane.data(1)).expect("SelectedItem");
        pane.settle();
        assert_eq!(pane.events(), pane.selection_changed(1), "{}", pane.name);
        pane.check_selected("SelectedItem", Some(1));
    });
}

#[test]
fn a_second_click_on_a_data_item_only_invokes_it() {
    for_each_data_pane(|mut pane| {
        pane.click(1);
        pane.events();
        pane.click(1);
        assert_eq!(pane.events(), pane.invoked(1), "{}", pane.name);
        pane.check_selected("the second click", Some(1));
    });
}

#[test]
fn a_click_on_another_data_item_unselects_the_first_one() {
    for_each_data_pane(|mut pane| {
        for index in [1, 2, 0] {
            pane.click(index);
            assert_eq!(pane.events(), pane.both_events(index as u32), "{}", pane.name);
            pane.check_selected("a click", Some(index as u32));
        }
    });
}

#[test]
fn a_click_on_the_second_of_two_equal_strings_selects_that_container() {
    for mode in [PANE_DISPLAY_MODE_LEFT, PANE_DISPLAY_MODE_LEFT_COMPACT, PANE_DISPLAY_MODE_TOP] {
        for footer in [false, true] {
            let mut pane = DataPane::load(mode, footer, &["Other", "Same", "Same"].map(text), |_| {});
            pane.click(2);
            assert_eq!(pane.events(), pane.both_events(2), "{}", pane.name);
            pane.check_selected("a click", Some(2));
            // SelectedItem has the same value for the first one, so nothing but the event follows.
            pane.click(1);
            assert_eq!(pane.events(), pane.invoked(1), "{}", pane.name);
            pane.check_selected("a click on the first one", Some(2));
            pane.click(0);
            assert_eq!(pane.events(), pane.both_events(0), "{}", pane.name);
            pane.check_selected("a click on another one", Some(0));
        }
    }
}

#[test]
fn the_automation_selection_is_the_container_of_the_selected_data_item() {
    for_each_data_pane(|mut pane| {
        pane.click(1);
        let peer = FrameworkElementAutomationPeer::create_peer_for_element(&pane.nav).expect("a peer");
        let selection = uia_pattern_provider::selection::get_selection(&peer).expect("GetSelection");
        assert_eq!(selection.len(), 1, "{}", pane.name);
        assert!(selection[0].ptr_eq(&pane.peer(1)), "{}", pane.name);
    });
}

/// T-08-18: a container without an item cannot select anything.
#[test]
fn a_container_that_left_the_source_selects_nothing() {
    for_each_data_pane(|mut pane| {
        let container = pane.container(1);
        ItemCollection::remove_at(&pane.source, 1).expect("remove");
        pane.settle();
        NavigationViewItemBase::set_is_selected(&container, true);
        pane.settle();
        assert_eq!(pane.events(), Vec::<String>::new(), "{}", pane.name);
        pane.check_selected("a removed container", None);
    });
}

// ---- data containers that appear late ----

#[test]
fn a_data_item_selected_before_the_load_selects_its_container() {
    for mode in [PANE_DISPLAY_MODE_LEFT, PANE_DISPLAY_MODE_LEFT_COMPACT, PANE_DISPLAY_MODE_TOP] {
        for footer in [false, true] {
            let pane = DataPane::load(mode, footer, &strings(3), |nav| {
                NavigationView::set_selected_item(nav, text("Data 1")).expect("SelectedItem");
            });
            assert_eq!(pane.events(), pane.selection_changed(1), "{}", pane.name);
            pane.check_selected("load", Some(1));
        }
    }
}

#[test]
fn a_selected_item_that_is_in_no_list_has_no_container() {
    for_each_data_pane(|mut pane| {
        NavigationView::set_selected_item(&pane.nav, text("Unknown")).expect("SelectedItem");
        pane.settle();
        assert_eq!(pane.events(), ["SelectionChanged: Unknown, no container"], "{}", pane.name);
        pane.check_containers("an unknown item", None);
    });
}

fn data_template(root: &str) -> Value {
    let xmlns = "http://schemas.microsoft.com/winfx/2006/xaml/presentation";
    Value::Object(support::load(&format!(r#"<DataTemplate xmlns="{xmlns}">{root}</DataTemplate>"#)))
}

/// A NavigationViewItem as the root.
fn item_template() -> Value {
    data_template(r#"<NavigationViewItem Content="{Binding Title}" Icon="Home" />"#)
}

fn set_item_template(nav: &Strong<DependencyObject>) {
    NavigationView::set_menu_item_template(nav, item_template()).expect("MenuItemTemplate");
}

#[test]
fn a_selected_data_item_keeps_its_selection_when_it_is_scrolled_away_and_back() {
    for templated in [false, true] {
        let mut pane = DataPane::load(PANE_DISPLAY_MODE_LEFT, false, &objects(60), |nav| {
            if templated {
                set_item_template(nav);
            }
        });
        assert!(pane.realized(59).is_none(), "the last item is not realized at first");
        NavigationView::set_selected_item(&pane.nav, pane.data(59)).expect("SelectedItem");
        pane.settle();
        assert_eq!(pane.events(), ["SelectionChanged: Object 59, no container"]);
        pane.check_containers("not realized", None);
        let scroll_viewer = parent_scroll_viewer(&pane.container(0)).expect("the ScrollViewer of the pane");
        for round in 0..3 {
            let height = ScrollViewer::scrollable_height(&scroll_viewer);
            ScrollViewer::scroll_to_vertical_offset(&scroll_viewer, height).expect("scroll");
            pane.settle();
            assert!(pane.realized(0).is_none(), "the first item is not realized at the end");
            pane.check_containers(&format!("templated {templated}, the end, round {round}"), Some(59));
            ScrollViewer::scroll_to_vertical_offset(&scroll_viewer, 0.0).expect("scroll");
            pane.settle();
            assert!(pane.realized(59).is_none(), "the last item is not realized at the start");
            pane.check_containers(&format!("templated {templated}, the start, round {round}"), None);
        }
        assert_eq!(pane.events(), Vec::<String>::new(), "scrolling selects nothing");
    }
}

/// The state `group` of the presenter in `item`.
fn presenter_state(item: &DependencyObject, group: &str) -> Option<String> {
    let presenter = Control::get_template_child(item, "NavigationViewItemPresenter")?;
    let root = Control::template_root(&presenter)?;
    let group = VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|other| VisualStateGroup::name(other).as_deref() == Some(group))?;
    VisualStateGroup::current_state(&group).and_then(|state| VisualState::name(&state))
}

#[test]
fn every_data_container_has_the_position_and_the_state_of_its_pane() {
    for (mode, menu, footer) in [
        (PANE_DISPLAY_MODE_LEFT, POSITION_LEFT_NAV, POSITION_LEFT_FOOTER),
        (PANE_DISPLAY_MODE_LEFT_COMPACT, POSITION_LEFT_NAV, POSITION_LEFT_FOOTER),
        (PANE_DISPLAY_MODE_TOP, POSITION_TOP_PRIMARY, POSITION_TOP_FOOTER),
    ] {
        for (is_footer, position) in [(false, menu), (true, footer)] {
            let pane = DataPane::load(mode, is_footer, &strings(3), |_| {});
            let state = if mode == PANE_DISPLAY_MODE_LEFT_COMPACT { "ClosedCompactAndTopLevelItem" } else { "NotClosedCompactAndTopLevelItem" };
            for index in 0..3 {
                let container = pane.container(index);
                assert_eq!(NavigationViewItemBase::position(&container), position, "{}, {index}", pane.name);
                if mode != PANE_DISPLAY_MODE_TOP {
                    let present = presenter_state(&container, "PaneAndTopLevelItemStates");
                    assert_eq!(present.as_deref(), Some(state), "{}, {index}", pane.name);
                }
            }
        }
    }
}

// ---- MenuItemTemplate and MenuItemTemplateSelector ----

#[test]
fn a_template_with_a_navigation_view_item_makes_the_container() {
    for mode in [PANE_DISPLAY_MODE_LEFT, PANE_DISPLAY_MODE_TOP] {
        for footer in [false, true] {
            let mut pane = DataPane::load(mode, footer, &objects(3), set_item_template);
            for index in 0..3 {
                let container = pane.container(index);
                assert_eq!(ContentControl::content(&container), text(&format!("Title {index}")), "{}", pane.name);
                assert_ne!(NavigationViewItem::icon(&container), Value::Null, "{}", pane.name);
            }
            for index in [1, 2] {
                pane.click(index);
                let expected = [
                    format!("ItemInvoked: Title {index}, container {index}"),
                    format!("SelectionChanged: Object {index}, container {index}"),
                ];
                assert_eq!(pane.events(), expected, "{}", pane.name);
                pane.check_selected("a click", Some(index as u32));
            }
        }
    }
}

fn templated_texts(element: &Strong<DependencyObject>) -> Vec<String> {
    texts_of(element, "Templated")
}

/// The texts of the TextBlocks called `name` below `element`.
fn texts_of(element: &Strong<DependencyObject>, name: &str) -> Vec<String> {
    descendant_named(element, name)
        .iter()
        .map(|part| match part.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)) {
            Value::Str(text) => text.to_string(),
            other => panic!("Text: {other:?}"),
        })
        .collect()
}

const TEXT_BLOCK: &str = r#"<TextBlock Name="Templated" Text="{Binding Title}" />"#;

#[test]
fn a_template_with_another_root_is_the_content_of_the_container() {
    for mode in [PANE_DISPLAY_MODE_LEFT, PANE_DISPLAY_MODE_TOP] {
        for footer in [false, true] {
            let mut pane = DataPane::load(mode, footer, &objects(3), |nav| {
                NavigationView::set_menu_item_template(nav, data_template(TEXT_BLOCK)).expect("MenuItemTemplate");
            });
            for index in 0..3 {
                let container = pane.container(index);
                assert_eq!(container.type_index(), TypeIndex(TYPE_NAVIGATIONVIEWITEM), "{}", pane.name);
                assert_eq!(ContentControl::content(&container), pane.data(index as u32), "{}", pane.name);
                assert_eq!(templated_texts(&container), [format!("Title {index}")], "{}", pane.name);
            }
            pane.click(1);
            assert_eq!(pane.events(), pane.both_events(1), "{}", pane.name);
            pane.check_selected("a click", Some(1));
        }
    }
}

/// The first template is for strings, the second one for anything else.
fn select_by_kind(selector: &DependencyObject, item: &Value, _: Option<&DependencyObject>) -> Option<Strong<DependencyObject>> {
    let context = DataTemplateSelector::ctx(selector)?;
    let [strings, others] = context.downcast_ref::<[Strong<DependencyObject>; 2]>()?;
    Some(if matches!(item, Value::Str(_)) { strings.clone() } else { others.clone() })
}

static BY_KIND_OVERRIDES: DataTemplateSelectorOverrides =
    DataTemplateSelectorOverrides { select_template_core: Some(select_by_kind), select_template_for_item_core: None };

static BY_KIND_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DATATEMPLATESELECTOR),
    base: Some(DataTemplateSelector::class_vtable()),
    overrides: Some(&BY_KIND_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn by_kind_selector() -> Value {
    let templates = [r#"<NavigationViewItem Content="{Binding}" Icon="Home" />"#, TEXT_BLOCK].map(|root| match data_template(root) {
        Value::Object(template) => template,
        other => panic!("a template: {other:?}"),
    });
    Value::Object(DataTemplateSelector::create_derived(TypeIndex(TYPE_DATATEMPLATESELECTOR), &BY_KIND_VTABLE, Some(Rc::new(templates))))
}

/// A NavigationViewItem in the source is its own container, with its own content. The settings item
/// is no item of the app.
#[test]
fn a_template_selector_chooses_for_each_data_item() {
    for mode in [PANE_DISPLAY_MODE_LEFT, PANE_DISPLAY_MODE_TOP] {
        for footer in [false, true] {
            let element = new_item("Element");
            let items = [text("Text"), objects(1)[0].clone(), Value::Object(element.clone())];
            let mut pane = DataPane::load(mode, footer, &items, |nav| {
                NavigationView::set_menu_item_template_selector(nav, by_kind_selector()).expect("MenuItemTemplateSelector");
            });
            let container = pane.container(0);
            assert_eq!(ContentControl::content(&container), text("Text"), "{}", pane.name);
            assert_ne!(NavigationViewItem::icon(&container), Value::Null, "{}", pane.name);
            assert_eq!(templated_texts(&pane.container(1)), ["Title 0"], "{}", pane.name);
            assert!(pane.container(2).ptr_eq(&element), "{}", pane.name);
            assert_eq!(ContentControl::content(&element), text("Element"), "{}", pane.name);
            assert_eq!(NavigationViewItem::icon(&element), Value::Null, "{}", pane.name);
            let Value::Object(settings) = NavigationView::settings_item(&pane.nav) else { panic!("SettingsItem") };
            assert!(parent_root(&settings).is_some(), "{}: the settings item is in the footer", pane.name);
            for index in [0, 1] {
                pane.click(index);
                pane.events();
                pane.check_selected("a click", Some(index as u32));
            }
        }
    }
}

/// The ItemsRepeater that shows `container`.
fn parent_root(container: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    VisualTreeHelper::get_parent(container).filter(|parent| parent.type_index() == TypeIndex(TYPE_ITEMSREPEATER))
}

#[test]
fn an_element_that_is_selected_keeps_it_when_it_is_added() {
    for mode in [PANE_DISPLAY_MODE_LEFT, PANE_DISPLAY_MODE_TOP] {
        for footer in [false, true] {
            let mut pane = DataPane::load(mode, footer, &strings(3), |_| {});
            let element = new_item("Element");
            NavigationViewItemBase::set_is_selected(&element, true);
            ItemCollection::append(&pane.source, Value::Object(element.clone()));
            pane.settle();
            assert!(parent_root(&element).is_some(), "{}: the element is in the pane", pane.name);
            assert!(NavigationViewItemBase::is_selected(&element), "{}", pane.name);
        }
    }
}

#[test]
fn a_template_item_that_does_not_select_on_invoked_is_only_invoked() {
    for mode in [PANE_DISPLAY_MODE_LEFT, PANE_DISPLAY_MODE_TOP] {
        let template = r#"<NavigationViewItem Content="{Binding Title}" SelectsOnInvoked="{Binding Selects}" />"#;
        let items: Vec<Value> = [true, false, true]
            .iter()
            .enumerate()
            .map(|(index, selects)| {
                DataObject::wrap(&[("Title", text(&format!("Title {index}"))), ("Selects", Value::Bool(*selects))])
            })
            .collect();
        let mut pane = DataPane::load(mode, false, &items, |nav| {
            NavigationView::set_menu_item_template(nav, data_template(template)).expect("MenuItemTemplate");
        });
        for selected in [None, Some(2)] {
            if let Some(index) = selected {
                pane.click(index as i32);
                pane.events();
            }
            pane.click(1);
            assert_eq!(pane.events(), ["ItemInvoked: Title 1, container 1"], "{}", pane.name);
            pane.check_selected("a click", selected);
            NavigationView::set_selected_item(&pane.nav, pane.data(1)).expect("SelectedItem");
            pane.settle();
            pane.events();
            pane.check_selected("SelectedItem", selected);
        }
    }
}

// ---- data entries of the overflow menu ----

/// 14 data items in a top pane that is too narrow for them.
fn for_each_overflow_pane(check: impl Fn(DataPane)) {
    let load = |name: &str, items: &[Value], template: Option<Value>| {
        let mut pane = DataPane::load_wide(600.0, PANE_DISPLAY_MODE_TOP, false, items, |nav| {
            if let Some(template) = template {
                NavigationView::set_menu_item_template(nav, template).expect("MenuItemTemplate");
            }
        });
        pane.name = name.into();
        assert!(pane.has_button(), "{name}: 14 items do not fit in 600");
        check(pane);
    };
    let string_template = data_template(r#"<NavigationViewItem Content="{Binding}" />"#);
    load("strings", &strings(14), None);
    load("strings with a template", &strings(14), Some(string_template));
    load("objects with a template", &objects(14), Some(item_template()));
}

/// Clicks the entry, and returns the index that its data item has in the bar.
fn click_data_entry(pane: &mut DataPane, index: u32) -> i32 {
    let item = pane.data(index);
    pane.click_entry(&text_of(&item));
    let bar = ItemsRepeater::items_source_view(&pane.part(BAR)).expect("ItemsSourceView");
    ItemsSourceView::index_of(&bar, &item)
}

/// The events of a click on the entry of the item, which is now at `at` in the bar.
fn entry_events(pane: &DataPane, index: u32, at: i32) -> [String; 2] {
    let item = pane.data(index);
    [
        format!("ItemInvoked: {}, container {at}", text_of(&item)),
        format!("SelectionChanged: {}, container {at}", pane.item_name(&item)),
    ]
}

#[test]
fn overflow_entries_have_the_text_of_their_data_item() {
    for_each_overflow_pane(|mut pane| {
        let name = pane.name.clone();
        let (bar, menu) = pane.check(&name);
        assert_eq!([bar, menu].concat(), pane.all(), "{name}");
    });
}

#[test]
fn a_click_on_a_data_entry_selects_it_and_moves_it_into_the_bar() {
    for_each_overflow_pane(|mut pane| {
        let name = pane.name.clone();
        for index in [13, 12, 9] {
            let at = click_data_entry(&mut pane, index);
            assert!(at >= 0, "{name}: {index} is in the bar");
            assert_eq!(pane.events(), entry_events(&pane, index, at), "{name}");
            let selected = NavigationView::selected_item(&pane.nav);
            assert!(selected == pane.data(index), "{name}: SelectedItem is {selected:?}");
            pane.check_containers(&name, Some(at));
            assert!(pane.has_button(), "{name}: the other items are still in the menu");
            pane.check(&name);
        }
    });
}

#[test]
fn an_entry_whose_data_item_left_the_source_does_nothing() {
    for_each_overflow_pane(|mut pane| {
        let button = pane.part(MORE);
        pane.window.click(&button);
        let entry = pane.entries().pop().expect("the last entry");
        assert!(FlyoutBase::is_open(&pane.flyout()), "a click on the button opens the menu");
        ItemCollection::remove_at(&pane.source, 13).expect("remove");
        let peer = FrameworkElementAutomationPeer::create_peer_for_element(&entry).expect("a peer");
        uia_pattern_provider::invoke::invoke(&peer).expect("Invoke");
        pane.settle();
        assert_eq!(pane.events(), Vec::<String>::new(), "{}", pane.name);
        assert_eq!(pane.selected(), None, "{}", pane.name);
        let name = pane.name.clone();
        pane.check(&name);
    });
}

fn check_idle(mut pane: DataPane) {
    // The colours of the hover state are done before.
    pane.settle();
    let split = (pane.bar(), pane.menu());
    for _ in 0..60 {
        pane.host.pump_frames(1).expect("a frame");
        assert_eq!(next_frame(), None, "{}: no frame is asked for", pane.name);
    }
    assert_eq!((pane.bar(), pane.menu()), split, "{}", pane.name);
}

#[test]
fn a_selected_data_item_leaves_the_navigation_view_idle() {
    for_each_overflow_pane(|mut pane| {
        click_data_entry(&mut pane, 13);
        assert!(pane.selected().is_some(), "{}: an item is selected", pane.name);
        check_idle(pane);
    });
    let mut pane = DataPane::load(PANE_DISPLAY_MODE_LEFT, false, &strings(3), |_| {});
    pane.click(1);
    check_idle(pane);
}

// ---- changes of the source ----

type SourceChange = fn(&DependencyObject);

fn position_of(pane: &DataPane, item: &Value) -> Option<u32> {
    u32::try_from(ItemCollection::index_of(&pane.source, item)).ok()
}

#[test]
fn the_selection_follows_the_data_item_in_a_changing_source() {
    for_each_data_pane(|mut pane| {
        pane.click(1);
        pane.events();
        let selected = pane.data(1);
        let source = pane.source.clone();
        let changes: [(&str, SourceChange); 5] = [
            ("insert before it", |source| ItemCollection::insert_at(source, 0, text("First")).expect("insert")),
            ("append", |source| {
                ItemCollection::append(source, text("Last"));
            }),
            ("remove another one", |source| ItemCollection::remove_at(source, 1).expect("remove")),
            ("replace another one", |source| ItemCollection::set_at(source, 0, text("New")).expect("set")),
            ("remove the last one", |source| ItemCollection::remove_at_end(source).expect("remove")),
        ];
        for (step, change) in changes {
            change(&source);
            pane.settle();
            assert_eq!(pane.events(), Vec::<String>::new(), "{}, {step}", pane.name);
            let at = position_of(&pane, &selected);
            assert!(at.is_some(), "{}, {step}", pane.name);
            pane.check_selected(step, at);
            assert_eq!(pane.containers().len(), ItemCollection::size(&source) as usize + usize::from(pane.footer), "{}, {step}", pane.name);
        }
        ItemCollection::remove_at(&source, position_of(&pane, &selected).expect("the item")).expect("remove");
        pane.settle();
        assert_eq!(pane.events(), ["SelectionChanged: null, no container"], "{}", pane.name);
        pane.check_selected("remove it", None);
    });
}

#[test]
fn a_new_source_clears_a_selected_data_item_of_the_old_one() {
    for_each_data_pane(|mut pane| {
        pane.click(1);
        pane.events();
        pane.set_source(&collection(&["New 0", "New 1"].map(text)));
        pane.settle();
        assert_eq!(pane.events(), ["SelectionChanged: null, no container"], "{}", pane.name);
        pane.check_selected("a new source", None);
        // The new containers work.
        pane.click(1);
        assert_eq!(pane.events(), pane.both_events(1), "{}", pane.name);
        // The next source has the selected item too.
        pane.set_source(&collection(&["Other", "New 0", "New 1"].map(text)));
        pane.settle();
        assert_eq!(pane.events(), Vec::<String>::new(), "{}", pane.name);
        pane.check_selected("a source with the item", Some(2));
    });
}

/// SelectedItem is set first. Then come the two sources, in both orders, before the load.
#[test]
fn a_source_that_comes_after_the_selected_item_keeps_it() {
    for mode in [PANE_DISPLAY_MODE_LEFT, PANE_DISPLAY_MODE_TOP] {
        for footer in [false, true] {
            for other_first in [false, true] {
                let set_other = |nav: &Strong<DependencyObject>| {
                    let other = Value::Object(collection(&["Other"].map(text)));
                    if footer {
                        NavigationView::set_menu_items_source(nav, other).expect("MenuItemsSource");
                    } else {
                        NavigationView::set_footer_menu_items_source(nav, other).expect("FooterMenuItemsSource");
                    }
                };
                let source = collection(&strings(3));
                let mut pane = DataPane::load(mode, footer, &[], |nav| {
                    NavigationView::set_selected_item(nav, text("Data 1")).expect("SelectedItem");
                    if other_first {
                        set_other(nav);
                    }
                    let source = Value::Object(source.clone());
                    if footer {
                        NavigationView::set_footer_menu_items_source(nav, source).expect("FooterMenuItemsSource");
                    } else {
                        NavigationView::set_menu_items_source(nav, source).expect("MenuItemsSource");
                    }
                    if !other_first {
                        set_other(nav);
                    }
                });
                pane.source = source;
                assert_eq!(pane.events(), pane.selection_changed(1), "{}, {other_first}", pane.name);
                pane.check_selected("load", Some(1));
            }
        }
    }
}

#[test]
fn an_empty_source_that_is_filled_after_the_load_keeps_the_selected_item() {
    for mode in [PANE_DISPLAY_MODE_LEFT, PANE_DISPLAY_MODE_TOP] {
        for footer in [false, true] {
            let mut pane = DataPane::load(mode, footer, &[], |nav| {
                NavigationView::set_selected_item(nav, text("Data 1")).expect("SelectedItem");
            });
            assert_eq!(pane.events(), ["SelectionChanged: Data 1, no container"], "{}", pane.name);
            for item in strings(3) {
                ItemCollection::append(&pane.source, item);
                pane.settle();
            }
            assert_eq!(pane.events(), Vec::<String>::new(), "{}", pane.name);
            pane.check_selected("filled", Some(1));
        }
    }
}

thread_local! {
    static ON_INVOKED: RefCell<Option<(Strong<DependencyObject>, SourceChange)>> = const { RefCell::new(None) };
}

extern "C" fn change_the_source(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    if let Some((source, change)) = ON_INVOKED.take() {
        change(&source);
    }
}

/// T-pyl-01: app code runs between the two events.
#[test]
fn a_handler_of_item_invoked_changes_the_source() {
    for_each_data_pane(|mut pane| {
        UIElement::add_handler(&pane.nav, EventIndex(EVENT_NAVIGATIONVIEW_ITEMINVOKED), change_the_source, std::ptr::null_mut(), None, false);
        let changes: [(&str, SourceChange); 4] = [
            ("insert", |source| ItemCollection::insert_at(source, 0, text("First")).expect("insert")),
            ("add and remove", |source| {
                ItemCollection::append(source, text("Last"));
                ItemCollection::remove_at(source, 0).expect("remove");
            }),
            ("remove the others", |source| {
                while ItemCollection::size(source) > 2 {
                    ItemCollection::remove_at_end(source).expect("remove");
                }
            }),
            ("clear", |source| ItemCollection::clear(source)),
        ];
        for (step, change) in changes {
            // The item that is not selected, near the start.
            let index = i32::from(NavigationView::selected_item(&pane.nav) == pane.data(0));
            let item = pane.data(index as u32);
            ON_INVOKED.set(Some((pane.source.clone(), change)));
            pane.click(index);
            let step = format!("{}, {step}", pane.name);
            assert!(ON_INVOKED.take().is_none(), "{step}: the handler ran");
            if let Some(at) = position_of(&pane, &item) {
                let (events, expected) = (pane.events(), pane.both_events(at));
                // The footer makes its containers anew, so the one of the click is gone.
                let from = usize::from(pane.footer);
                assert_eq!((events.len(), &events[from..]), (2, &expected[from..]), "{step}");
                pane.check_selected(&step, Some(at));
            } else {
                // The handler removed the item itself.
                assert_eq!(pane.events()[1..], ["SelectionChanged: null, no container"], "{step}");
                assert_eq!(NavigationView::selected_item(&pane.nav), Value::Null, "{step}");
                pane.check_containers(&step, None);
            }
        }
    });
}

// ---- children ----

/// A visible child of an expanded item, an element and a data item.
#[test]
fn a_click_on_a_child_invokes_and_selects_it() {
    let parent = new_item("Parent");
    let element = new_item("Child");
    let children = NavigationViewItem::menu_items(&parent).expect("MenuItems");
    ItemCollection::append(&children, Value::Object(element.clone()));
    ItemCollection::append(&children, text("Child data"));
    let mut pane = DataPane::load(PANE_DISPLAY_MODE_LEFT, false, &[Value::Object(parent.clone()), text("Other")], |_| {});
    NavigationViewItem::set_is_expanded(&parent, true).expect("IsExpanded");
    pane.settle();
    let repeater = Control::get_template_child(&parent, "NavigationViewItemMenuItemsHost").expect("the child repeater");
    for (index, item, content) in [(0, Value::Object(element), "Child"), (1, text("Child data"), "Child data")] {
        let container = ItemsRepeater::try_get_element(&repeater, index).expect("a visible child");
        DATA_EVENTS.take();
        pane.window.click(&container);
        let events = DATA_EVENTS.take();
        assert_eq!(events.len(), 2, "{content}: ItemInvoked and SelectionChanged");
        assert_eq!((events[0].0, &events[0].1), ("ItemInvoked", &text(content)));
        assert_eq!((events[1].0, &events[1].1), ("SelectionChanged", &item));
        assert!(events.iter().all(|(_, _, c)| c.as_ref().is_some_and(|c| c.ptr_eq(&container))), "{content}: the container");
        assert_eq!(NavigationView::selected_item(&pane.nav), item);
        assert!(NavigationViewItemBase::is_selected(&container), "{content}: IsSelected");
        let indicators = descendant_named(&pane.nav.clone(), "SelectionIndicator");
        assert_eq!(indicators.iter().filter(|part| opacity(part) == 1.0).count(), 1, "{content}: one indicator");
        // Another top-level item changes, and the child stays selected.
        ItemCollection::append(&pane.source, text("More"));
        pane.settle();
        ItemCollection::remove_at_end(&pane.source).expect("remove");
        pane.settle();
        assert_eq!(NavigationView::selected_item(&pane.nav), item, "{content}: after a change of the source");
    }
}

// ---- children written in XAML (261227-vgf) ----

/// winui@14364e6c src/controls/dev/NavigationView/TestUI/Hierarchical/HierarchicalNavigationViewMarkup.xaml:14-93,
/// without the event handlers and the x:Bind.
const HIERARCHICAL_MARKUP: &str = r#"<muxcontrols:NavigationView x:Name="navview" PaneDisplayMode="Left" IsSettingsVisible="False">
    <muxcontrols:NavigationView.MenuItems>
        <muxcontrols:NavigationViewItem Content="Menu Item 1" x:Name="MI1" Icon="Home" IsSelected="True">
        <muxcontrols:NavigationViewItem.Resources>
            <SolidColorBrush x:Key="NavigationViewItemIconBackground" Color="Red" />
        </muxcontrols:NavigationViewItem.Resources>
            <muxcontrols:NavigationViewItem.MenuItems>
                <muxcontrols:NavigationViewItem Content="Menu Item 2" x:Name="MI2" SelectsOnInvoked="False" Icon="Save">
                    <muxcontrols:NavigationViewItem.MenuItems>
                        <muxcontrols:NavigationViewItem Content="Menu Item 4" x:Name="MI4" Icon="Cut" />
                        <muxcontrols:NavigationViewItemSeparator />
                        <muxcontrols:NavigationViewItem Content="Menu Item 5" x:Name="MI5" Icon="Paste" />
                    </muxcontrols:NavigationViewItem.MenuItems>
                </muxcontrols:NavigationViewItem>
                <muxcontrols:NavigationViewItem Content="Menu Item 3" x:Name="MI3" Icon="Save" />
                <muxcontrols:NavigationViewItemHeader Content="HEADER 2"/>
                <muxcontrols:NavigationViewItem Content="Menu Item A" x:Name="MIA" Icon="Cut" />
                <muxcontrols:NavigationViewItemSeparator />
                <muxcontrols:NavigationViewItem Content="Menu Item B" x:Name="MIB" Icon="Paste" />
            </muxcontrols:NavigationViewItem.MenuItems>
        </muxcontrols:NavigationViewItem>
        <muxcontrols:NavigationViewItemHeader Content="HEADER 1"/>
        <muxcontrols:NavigationViewItem Content="Menu Item 6 (Selectable)" x:Name="MI6" SelectsOnInvoked="True" Icon="Cut">
            <muxcontrols:NavigationViewItem.MenuItems>
                <muxcontrols:NavigationViewItem Content="Menu Item 7 (Selectable)" x:Name="MI7" SelectsOnInvoked="True">
                    <muxcontrols:NavigationViewItem.MenuItems>
                        <muxcontrols:NavigationViewItem Content="Menu Item 8" x:Name="MI8" />
                        <muxcontrols:NavigationViewItem Content="Menu Item 9" x:Name="MI9" />
                    </muxcontrols:NavigationViewItem.MenuItems>
                </muxcontrols:NavigationViewItem>
            </muxcontrols:NavigationViewItem.MenuItems>
        </muxcontrols:NavigationViewItem>
        <muxcontrols:NavigationViewItem Content="Menu Item 10" Icon="Save" x:Name="MI10"/>
        <muxcontrols:NavigationViewItem Content="Menu Item 11" x:Name="MI11" SelectsOnInvoked="False" Icon="Paste">
            <muxcontrols:NavigationViewItem.MenuItems>
                <muxcontrols:NavigationViewItem Content="Menu Item 12" Icon="Save" x:Name="MI12" SelectsOnInvoked="False">
                    <muxcontrols:NavigationViewItem.MenuItems>
                        <muxcontrols:NavigationViewItem Content="Menu Item 13" Icon="Cut" x:Name="MI13" />
                        <muxcontrols:NavigationViewItem Content="Menu Item 14" Icon="Paste" x:Name="MI14" />
                    </muxcontrols:NavigationViewItem.MenuItems>
                </muxcontrols:NavigationViewItem>
            </muxcontrols:NavigationViewItem.MenuItems>
        </muxcontrols:NavigationViewItem>
        <muxcontrols:NavigationViewItem Content="Menu Item 15" x:Name="MI15" SelectsOnInvoked="False" Icon="Shuffle">
            <muxcontrols:NavigationViewItem.MenuItems>
                <muxcontrols:NavigationViewItem Content="Menu Item 16" Icon="Save" x:Name="MI16" />
                <muxcontrols:NavigationViewItem Content="Menu Item 17" Icon="Cut" x:Name="MI17" />
                <muxcontrols:NavigationViewItem Content="Menu Item 18" Icon="Paste" x:Name="MI18" />
            </muxcontrols:NavigationViewItem.MenuItems>
        </muxcontrols:NavigationViewItem>
        <muxcontrols:NavigationViewItem Content="Menu Item 19" x:Name="MI19" SelectsOnInvoked="True"/>
        <muxcontrols:NavigationViewItem Content="Menu Item 20" x:Name="MI20" SelectsOnInvoked="True"/>
        <muxcontrols:NavigationViewItem Content="Menu Item 21" x:Name="MI21" SelectsOnInvoked="True"/>
        <muxcontrols:NavigationViewItem Content="Menu Item 22" x:Name="MI22" SelectsOnInvoked="True"/>
        <muxcontrols:NavigationViewItem Content="Menu Item 23" x:Name="MI23" SelectsOnInvoked="True"/>
        <muxcontrols:NavigationViewItem Content="Menu Item 24" x:Name="MI24" SelectsOnInvoked="True"/>
        <muxcontrols:NavigationViewItem Content="Menu Item 25" x:Name="MI25" SelectsOnInvoked="True"/>
        <muxcontrols:NavigationViewItem Content="Menu Item 26" x:Name="MI26" SelectsOnInvoked="True"/>
        <muxcontrols:NavigationViewItem Content="Menu Item 27" x:Name="MI27" SelectsOnInvoked="True"/>
        <muxcontrols:NavigationViewItem Content="Menu Item 28" x:Name="MI28" SelectsOnInvoked="True"/>
        <muxcontrols:NavigationViewItem Content="Menu Item 29 (Selectable)" x:Name="MI29" SelectsOnInvoked="True">
            <muxcontrols:NavigationViewItem.MenuItems>
                <muxcontrols:NavigationViewItem Content="Menu Item 30 (Selectable)" Icon="Save" x:Name="MI30">
                    <muxcontrols:NavigationViewItem.MenuItems>
                        <muxcontrols:NavigationViewItem Content="Menu Item 31" Icon="Cut" x:Name="MI31" />
                        <muxcontrols:NavigationViewItem Content="Menu Item 32" Icon="Paste" x:Name="MI32" />
                    </muxcontrols:NavigationViewItem.MenuItems>
                </muxcontrols:NavigationViewItem>
            </muxcontrols:NavigationViewItem.MenuItems>
        </muxcontrols:NavigationViewItem>
    </muxcontrols:NavigationView.MenuItems>"#;

/// The page above, with one more list that is not in it.
fn hierarchical_page() -> (TopPane, Strong<DependencyObject>) {
    let page = format!(
        r#"<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
    xmlns:muxcontrols="using:Microsoft.UI.Xaml.Controls">{HIERARCHICAL_MARKUP}
    <muxcontrols:NavigationView.FooterMenuItems>
        <muxcontrols:NavigationViewItem Content="Footer" x:Name="Footer" />
    </muxcontrols:NavigationView.FooterMenuItems>
</muxcontrols:NavigationView></Grid>"#
    );
    let (host, root) = support::load_page(&page, (800.0, 900.0));
    let nav = FrameworkElement::find_name(&root, "navview").expect("navview");
    for event in [EVENT_NAVIGATIONVIEW_ITEMINVOKED, EVENT_NAVIGATIONVIEW_SELECTIONCHANGED] {
        UIElement::add_handler(&nav, EventIndex(event), record_data_event, std::ptr::null_mut(), None, false);
    }
    let mut pane = TopPane { host, nav };
    pane.settle();
    DATA_EVENTS.take();
    (pane, root)
}

/// The names of the items, each with its own items. A header is its text, a separator a dash.
fn item_tree(items: &DependencyObject) -> String {
    let items = (0..ItemCollection::size(items)).map(|index| match ItemCollection::get_at(items, index) {
        Ok(Value::Object(item)) if item.type_index().0 == TYPE_NAVIGATIONVIEWITEM => {
            let Value::Str(name) = item.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)) else { panic!("no name") };
            match item_tree(&NavigationViewItem::menu_items(&item).expect("MenuItems")) {
                children if children.is_empty() => name.to_string(),
                children => format!("{name}({children})"),
            }
        }
        Ok(Value::Object(item)) if item.type_index().0 == TYPE_NAVIGATIONVIEWITEMSEPARATOR => "-".into(),
        Ok(item) => text_of(&item),
        Err(error) => panic!("item {index}: {error:?}"),
    });
    items.collect::<Vec<_>>().join(" ")
}

#[test]
fn hierarchical_navigation_view_markup_fills_the_menu_items() {
    let (pane, _) = hierarchical_page();
    assert_eq!(
        item_tree(&pane.menu_items()),
        "MI1(MI2(MI4 - MI5) MI3 HEADER 2 MIA - MIB) HEADER 1 MI6(MI7(MI8 MI9)) MI10 MI11(MI12(MI13 MI14)) \
         MI15(MI16 MI17 MI18) MI19 MI20 MI21 MI22 MI23 MI24 MI25 MI26 MI27 MI28 MI29(MI30(MI31 MI32))"
    );
    assert_eq!(item_tree(&NavigationView::footer_menu_items(&pane.nav).expect("FooterMenuItems")), "Footer");
}

/// The box of `element` in the window has more than one colour.
fn is_drawn(host: &HeadlessHost, element: &Strong<DependencyObject>) -> bool {
    let [left, top, right, bottom] = bounds(element).map(|at| at.round() as usize);
    let mut pixels = (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))).map(|(x, y)| pixel(host, 800, x, y));
    let first = pixels.next().expect("a size");
    pixels.any(|pixel| pixel != first)
}

/// Three levels: MI1 is expanded by a click, then MI2 in it.
#[test]
fn a_click_expands_an_item_from_markup_and_a_click_on_its_child_selects_that() {
    let (mut pane, root) = hierarchical_page();
    let named = |name: &str| FrameworkElement::find_name(&root, name).unwrap_or_else(|| panic!("no {name}"));
    for (parent, children) in [("MI1", ["MI2", "MI3", "MIA", "MIB"].as_slice()), ("MI2", &["MI4", "MI5"])] {
        let parent_item = named(parent);
        assert!(!NavigationViewItem::is_expanded(&parent_item), "{parent}: collapsed");
        pane.click(&Control::get_template_child(&parent_item, "NavigationViewItemPresenter").expect("the presenter"));
        assert!(NavigationViewItem::is_expanded(&parent_item), "{parent}: a click expands it");
        let events: Vec<_> = DATA_EVENTS.take().into_iter().map(|(name, ..)| name).collect();
        assert_eq!(events, ["ItemInvoked"], "{parent}: it is selected already, or does not select");
        let mut last = bounds(&parent_item)[1] + 30.0;
        for child in children {
            let at = bounds(&named(child));
            assert!(at[1] >= last && at[3] > at[1] && at[2] > at[0], "{child}: {at:?} below {last}");
            assert!(is_drawn(&pane.host, &named(child)), "{child} at {at:?} is drawn");
            last = at[3];
        }
    }
    for name in ["MI5", "MI3"] {
        let child = named(name);
        pane.click(&child);
        let events = DATA_EVENTS.take();
        let names: Vec<_> = events.iter().map(|(name, ..)| *name).collect();
        assert_eq!(names, ["ItemInvoked", "SelectionChanged"], "{name}");
        assert_eq!(events[1].1, Value::Object(child.clone()), "{name}: SelectedItem of the event");
        assert_eq!(NavigationView::selected_item(&pane.nav), Value::Object(child.clone()), "{name}: SelectedItem");
        assert!(NavigationViewItemBase::is_selected(&child), "{name}: IsSelected");
    }
}

// ---- Home and End ----

/// `KeyboardFocusFirstItemFromItem` and `KeyboardFocusLastItemFromItem` (NavigationView.cpp:2824-2850).
#[test]
fn home_and_end_focus_the_first_and_the_last_data_item() {
    let check = |mut pane: DataPane| {
        // The settings item is the last one of the footer.
        let view = ItemsRepeater::items_source_view(&pane.repeater()).expect("ItemsSourceView");
        let last = ItemsSourceView::count(&view) - 1;
        let mut from = 1;
        for (key, target) in [(VK_END, last), (VK_HOME, 0), (VK_END, last), (VK_HOME, 0)] {
            pane.press_key(from, key);
            let step = format!("{}, {} items, key {key} on {from}", pane.name, last + 1);
            let focused = FocusManager::get_focused_element(&pane.host.content_root().xaml_root()).expect("focus");
            assert_eq!(pane.container_name(&focused), format!("container {target}"), "{step}");
            if last > 10 {
                let scroll_viewer = parent_scroll_viewer(&focused).expect("the ScrollViewer of the pane");
                let top = top_in(&focused, &scroll_viewer);
                let bottom = top + UIElement::render_size(&focused).height as f64;
                let viewport = UIElement::render_size(&scroll_viewer).height as f64;
                assert!(top >= -0.5 && bottom <= viewport + 0.5, "{step}: in view, {top}..{bottom} in 0..{viewport}");
            }
            assert_eq!(pane.events(), Vec::<String>::new(), "{step}: nothing is invoked");
            from = target;
        }
    };
    for_each_data_pane(check);
    for templated in [false, true] {
        check(DataPane::load(PANE_DISPLAY_MODE_LEFT, false, &objects(60), |nav| {
            if templated {
                set_item_template(nav);
            }
        }));
    }
}

// ---- upstream tests of data items ----

/// The names of the containers in the repeater, as automation finds them upstream.
fn names(repeater: &Strong<DependencyObject>) -> Vec<String> {
    let containers = (0..100).filter_map(|index| ItemsRepeater::try_get_element(repeater, index));
    containers.map(|container| text_of(&Value::Object(container))).collect()
}

/// TestUI/Common/NavigationViewInitPage.xaml.cs: strings in both sources, and the first one selected.
fn init_page() -> (DataPane, Strong<DependencyObject>) {
    let items = ["Menu Item 1", "Menu Item 2", "Menu Item 3", "Music"].map(text);
    let footer = collection(&["Footer Item 1", "Footer Item 2", "Footer Item 3"].map(text));
    let pane = DataPane::load_wide(1200.0, PANE_DISPLAY_MODE_AUTO, false, &items, |nav| {
        NavigationView::set_is_settings_visible(nav, false).expect("IsSettingsVisible");
        NavigationView::set_footer_menu_items_source(nav, Value::Object(footer.clone())).expect("FooterMenuItemsSource");
        NavigationView::set_selected_item(nav, text("Menu Item 1")).expect("SelectedItem");
    });
    (pane, footer)
}

/// TestUI/CustomResources/NavigationViewItemTemplatePage.xaml: customers under a StackPanel.
fn item_template_page() -> DataPane {
    let customer = |first, last| DataObject::wrap(&[("FirstName", text(first)), ("LastName", text(last))]);
    let customers =
        [customer("Michael", "Anderberg"), customer("Chris", "Ashton"), customer("Seo-yun", "Jun"), customer("Guido", "Pica")];
    let template = data_template(
        r#"<StackPanel Orientation="Horizontal">
            <TextBlock Name="LastName" Text="{Binding LastName}" />
            <TextBlock Name="FirstName" Text="{Binding FirstName}" />
        </StackPanel>"#,
    );
    DataPane::load(PANE_DISPLAY_MODE_TOP, false, &customers, |nav| {
        NavigationView::set_menu_item_template(nav, template).expect("MenuItemTemplate");
    })
}

/// TestUI/Common/NavigationViewMenuItemsSourcePage.xaml: seven pages under a NavigationViewItem.
fn menu_items_source_page() -> DataPane {
    let pages = ["First", "Second", "Third", "Fourth", "Fifth", "Sixth", "Seventh"];
    let pages = pages.map(|name| DataObject::wrap(&[("Title", text(&format!("{name} Item")))]));
    DataPane::load_wide(1200.0, PANE_DISPLAY_MODE_AUTO, false, &pages, set_item_template)
}

fn page_data(name: &str) -> Value {
    DataObject::wrap(&[("Title", text(name))])
}

/// winui@14364e6c EventTests.cs:114 VerifyEventsReturnExpectedDataTypesMenuItemsSource.
#[test]
fn verify_events_return_expected_data_types_menu_items_source() {
    let (mut pane, _) = init_page();
    assert_eq!(pane.events(), ["SelectionChanged: Menu Item 1, container 0"]);
    pane.click(3);
    assert_eq!(pane.events(), ["ItemInvoked: Music, container 3", "SelectionChanged: Music, container 3"]);
    assert_eq!(pane.container(3).type_index(), TypeIndex(TYPE_NAVIGATIONVIEWITEM));
}

/// winui@14364e6c EventTests.cs:142 VerifyEventsReturnExpectedDataTypesItemTemplate.
#[test]
fn verify_events_return_expected_data_types_item_template() {
    let mut pane = item_template_page();
    let michael = descendant_named(&pane.container(0), "FirstName").pop().expect("the first name");
    pane.window.click(&michael);
    assert_eq!(pane.events(), ["ItemInvoked: Object 0, container 0", "SelectionChanged: Object 0, container 0"]);
    let container = pane.container(0);
    assert_eq!(container.type_index(), TypeIndex(TYPE_NAVIGATIONVIEWITEM));
    // The page reads the Content of the container as a Customer.
    assert_eq!(ContentControl::content(&container), pane.data(0));
}

/// winui@14364e6c SelectionTests.cs:519 ModifyCollectionOnItemInvokeTest.
#[test]
fn modify_collection_on_item_invoke_test() {
    let mut pane = menu_items_source_page();
    UIElement::add_handler(&pane.nav, EventIndex(EVENT_NAVIGATIONVIEW_ITEMINVOKED), change_the_source, std::ptr::null_mut(), None, false);
    ON_INVOKED.set(Some((pane.source.clone(), |source| {
        ItemCollection::append(source, page_data("Menu Item NEW"));
        ItemCollection::remove_at(source, 0).expect("remove");
    })));
    pane.click(4);
    let expected = ["Second Item", "Third Item", "Fourth Item", "Fifth Item", "Sixth Item", "Seventh Item", "Menu Item NEW"];
    assert_eq!(names(&pane.repeater()), expected);
    pane.check_selected("the invoked item", Some(3));
}

/// winui@14364e6c CommonTests.cs:312 ItemSourceTest.
#[test]
fn item_source_test() {
    let (mut pane, footer) = init_page();
    pane.check_selected("load", Some(0));
    let menu = pane.source.clone();
    for (list, host, name) in [(menu, "MenuItemsHost", "New Menu Item"), (footer, "FooterMenuItemsHost", "New Footer Item")] {
        let before = names(&pane.part(host));
        ItemCollection::append(&list, text(name));
        pane.settle();
        assert_eq!(names(&pane.part(host)), [before.clone(), vec![name.into()]].concat());
        ItemCollection::remove_at_end(&list).expect("remove");
        pane.settle();
        assert_eq!(names(&pane.part(host)), before);
        pane.check_selected(name, Some(0));
    }
}

/// winui@14364e6c CommonTests.cs:1908 VerifyAddingNewItemsFromIndexZero.
#[test]
fn verify_adding_new_items_from_index_zero() {
    let mut pane = menu_items_source_page();
    let before = names(&pane.repeater());
    for name in ["Item 1", "Item 0"] {
        assert!(!before.contains(&name.to_string()));
        ItemCollection::insert_at(&pane.source, 0, page_data(name)).expect("insert");
    }
    pane.settle();
    assert_eq!(names(&pane.repeater()), [vec!["Item 0".to_string(), "Item 1".into()], before].concat());
}

/// winui@14364e6c TopModeTests.cs:454 TopNavigationMenuItemTemplateBindingTest.
#[test]
fn top_navigation_menu_item_template_binding_test() {
    let pane = item_template_page();
    assert_eq!(texts_of(&pane.container(0), "LastName"), ["Anderberg"]);
    assert_eq!(texts_of(&pane.container(0), "FirstName"), ["Michael"]);
}

extern "C" fn set_the_source(_: *mut c_void, nav: &DependencyObject, _: &mut RoutedEventArgs) {
    NavigationView::set_menu_items_source(nav, Value::Object(collection(&objects(1)))).expect("MenuItemsSource");
}

/// winui@14364e6c NavigationViewTests.cs:770 VerifyClosedCompactVisualState: the source comes in a
/// Loaded handler. The window is in the compact mode: in a wider one the port opens the pane.
#[test]
fn verify_closed_compact_visual_state() {
    let pane = DataPane::load(PANE_DISPLAY_MODE_AUTO, false, &[], |nav| {
        NavigationView::set_menu_items_source(nav, Value::Null).expect("MenuItemsSource");
        NavigationView::set_menu_item_template(nav, data_template(r#"<NavigationViewItem Content="Item" Icon="Home" />"#))
            .expect("MenuItemTemplate");
        NavigationView::set_is_pane_open(nav, false).expect("IsPaneOpen");
        NavigationView::set_is_settings_visible(nav, false).expect("IsSettingsVisible");
        UIElement::add_handler(nav, EventIndex(EVENT_FRAMEWORKELEMENT_LOADED), set_the_source, std::ptr::null_mut(), None, false);
    });
    let state = presenter_state(&pane.container(0), "PaneAndTopLevelItemStates");
    assert_eq!(state.as_deref(), Some("ClosedCompactAndTopLevelItem"));
}

/// Ported from `VerifyExpandCollapseChevronVisibility`
/// (winui@14364e6c src/controls/dev/NavigationView/NavigationView_ApiTests/NavigationViewTests.cs:1089).
#[test]
fn verify_expand_collapse_chevron_visibility() {
    let children = collection(&[]);
    let parent = new_item("ParentItem");
    parent.set_value(PropertyIndex(PROP_NAVIGATIONVIEWITEM_MENUITEMSSOURCE), Value::Object(children.clone())).expect("MenuItemsSource");
    let mut pane = load_navigation_view(PANE_DISPLAY_MODE_LEFT, 1008.0, &[], |nav| {
        ItemCollection::append(&NavigationView::menu_items(nav).expect("MenuItems"), Value::Object(parent.clone()));
    });
    let presenter = Control::get_template_child(&parent, "NavigationViewItemPresenter").expect("NavigationViewItemPresenter");
    let chevron = Control::get_template_child(&presenter, "ExpandCollapseChevron").expect("ExpandCollapseChevron");
    let mut check = |visible: bool, step: &str| {
        pane.host.run_until_idle().expect("settle");
        assert_eq!(is_visible(&chevron), visible, "{step}");
    };
    check(false, "no children");
    ItemCollection::append(&children, text("Child 1"));
    check(true, "a child in the source");
    ItemCollection::clear(&children);
    check(false, "an empty source");
    ItemCollection::append(&children, text("Child 2"));
    check(true, "a child in the source again");
    parent.set_value(PropertyIndex(PROP_NAVIGATIONVIEWITEM_MENUITEMSSOURCE), Value::Null).expect("MenuItemsSource");
    check(false, "no source");
    let items = NavigationViewItem::menu_items(&parent).expect("MenuItems");
    ItemCollection::append(&items, Value::Object(new_item("Child 3")));
    check(true, "a child in MenuItems");
    ItemCollection::clear(&items);
    check(false, "MenuItems is empty");
}
