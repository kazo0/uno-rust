//! NavigationView keyboard focus inside the real Fluent pane (A11Y-02, gap G7): the pane's
//! `MenuItemsScrollViewer` scrolls a keyboard-focused item into view (WinUI's focus-driven
//! `BringIntoView`, focusmgr.cpp:2110-2135, through `ScrollViewer::OnBringIntoViewRequested`).
//! The NavigationView template is the Fluent one, so these rows live here (uno-element's own
//! suite cannot load the theme).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ScrollViewer_Partial.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs

mod support;

use uno_base::Strong;
use uno_element::navigation::{NavigationView, NavigationViewItem, PANE_DISPLAY_MODE_LEFT};
use uno_element::scrolling::ScrollViewer;
use uno_element::{ContentControl, FocusManager, FocusState, ItemCollection, UIElement, VisualTreeHelper};
use uno_host::input_event::{InputEvent, InputKind};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_SCROLLVIEWER};
use uno_props::{DependencyObject, Value};

const VK_DOWN: u32 = 40;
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
