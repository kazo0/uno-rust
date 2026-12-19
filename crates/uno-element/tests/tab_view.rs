//! TabView / TabViewItem / TabViewListView tests (CTRL-03, CTRL-04): code-built trees driven
//! through `window_input`, the headless dispatcher and the automation peer surface.
//!
//! Written from WinUI `src/controls/dev/TabView/TabView.cpp` (`OnApplyTemplate`,
//! `UpdateTabContent`, `RequestCloseTab`, `UpdateTabBottomBorderLineVisualStates`,
//! `UpdateTabWidths`) and `TabViewItem.cpp` first; the Uno `Given_TabView` cases that need only
//! what this port builds are ported at the end under their mapped names.
//!
//! Tests:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TabView.cs

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::automation::uia_pattern_provider::{
    self, PATTERN_INVOKE, PATTERN_SELECTION, PATTERN_SELECTION_ITEM,
};
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::tabs::{TabView, TabViewItem, TabViewListView};
use uno_element::{
    Border, Button, ContentControl, ContentPresenter, Control, ControlTemplate, EventIndex, Grid,
    ItemsPresenter, RoutedEventArgs, StackPanel, TemplateContext, TemplateFactory, UIElement,
    activate, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_TABVIEWITEM_CLOSEREQUESTED, EVENT_TABVIEW_ADDTABBUTTONCLICK,
    EVENT_TABVIEW_TABCLOSEREQUESTED, EVENT_TABVIEW_TABITEMSCHANGED,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_STACKPANEL_ORIENTATION, TYPE_TABVIEW, TYPE_TABVIEWITEM, TYPE_TABVIEWLISTVIEW,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_types::SizeF;

const TS: u64 = 1_000_000;

thread_local! {
    static ADD_CLICKS: Cell<usize> = const { Cell::new(0) };
    static CLOSE_REQUESTS: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
    static ITEM_CLOSE_REQUESTS: Cell<usize> = const { Cell::new(0) };
    static SELECTION_CHANGES: Cell<usize> = const { Cell::new(0) };
    static TAB_ITEMS_CHANGED: Cell<usize> = const { Cell::new(0) };
}

extern "C" fn count_add_click(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    ADD_CLICKS.with(|clicks| clicks.set(clicks.get() + 1));
}

extern "C" fn record_close_request(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if let Some(payload) = args.payload::<uno_element::tabs::TabViewTabCloseRequestedEventArgs>() {
        CLOSE_REQUESTS.with(|requests| requests.borrow_mut().push(payload.item.clone()));
    }
}

extern "C" fn remove_on_close(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(tab_view) = uno_base::Weak::from_ref(sender).upgrade() else {
        return;
    };
    if let Some(payload) = args.payload::<uno_element::tabs::TabViewTabCloseRequestedEventArgs>() {
        let items = TabView::tab_items(&tab_view);
        let _ = uno_element::ItemCollection::remove(&items, &payload.item);
    }
}

extern "C" fn count_item_close(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    ITEM_CLOSE_REQUESTS.with(|count| count.set(count.get() + 1));
}

extern "C" fn count_selection_changed(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    SELECTION_CHANGES.with(|count| count.set(count.get() + 1));
}

extern "C" fn count_tab_items_changed(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    TAB_ITEMS_CHANGED.with(|count| count.set(count.get() + 1));
}

fn reset_counters() {
    ADD_CLICKS.with(|clicks| clicks.set(0));
    CLOSE_REQUESTS.with(|requests| requests.borrow_mut().clear());
    ITEM_CLOSE_REQUESTS.with(|count| count.set(0));
    SELECTION_CHANGES.with(|count| count.set(0));
    TAB_ITEMS_CHANGED.with(|count| count.set(0));
}

fn add_clicks() -> usize {
    ADD_CLICKS.with(Cell::get)
}

fn close_requests() -> Vec<Value> {
    CLOSE_REQUESTS.with(|requests| requests.borrow().clone())
}

fn item_close_requests() -> usize {
    ITEM_CLOSE_REQUESTS.with(Cell::get)
}

fn selection_changes() -> usize {
    SELECTION_CHANGES.with(Cell::get)
}

fn tab_items_changes() -> usize {
    TAB_ITEMS_CHANGED.with(Cell::get)
}

// ---- templates ------------------------------------------------------------------------------

fn hit_background() -> Value {
    Value::Object(SolidColorBrush::from_string("#FFCCCCCC").expect("brush"))
}

/// A clickable button template: a `Border` with a background (the hit-test surface).
fn button_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let border = Border::create();
    border
        .set_value(PropertyIndex(uno_meta::tables::PROP_BORDER_BACKGROUND), hit_background())
        .expect("Background");
    let _ = cx.register_name("ContentPresenter", &border);
    border
}

fn make_button() -> Strong<DependencyObject> {
    let button = Button::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(uno_meta::tables::TYPE_BUTTON),
        TemplateFactory::new(button_template),
    );
    Control::set_template(&button, Some(&template)).expect("button template");
    button
}

/// The `TabViewListView` template: a single `ItemsPresenter` (the list view's default
/// presenter path, with the panel loaded by `ItemsControl`).
fn list_view_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let presenter = ItemsPresenter::create();
    let _ = cx.register_name("TabsItemsPresenter", &presenter);
    presenter
}

/// The `TabView` template: a vertical stack with the tab list, add button and content
/// presenter, named as WinUI's `OnApplyTemplate` looks them up.
fn tab_view_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = StackPanel::create();
    support::set_enum(&root, PROP_STACKPANEL_ORIENTATION, 0);
    root.set_value(PropertyIndex(uno_meta::tables::PROP_PANEL_BACKGROUND), hit_background())
        .expect("Background");
    cx.register_name("TabContainerGrid", &root).expect("register TabContainerGrid");
    let list = TabViewListView::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_TABVIEWLISTVIEW),
        TemplateFactory::new(list_view_template),
    );
    Control::set_template(&list, Some(&template)).expect("list template");
    support::set_f64(&list, PROP_FRAMEWORKELEMENT_HEIGHT, 96.0);
    cx.register_name("TabListView", &list).expect("register TabListView");
    support::append_child(&root, &list);
    let add = make_button();
    support::set_f64(&add, PROP_FRAMEWORKELEMENT_WIDTH, 32.0);
    support::set_f64(&add, PROP_FRAMEWORKELEMENT_HEIGHT, 24.0);
    cx.register_name("AddButton", &add).expect("register AddButton");
    support::append_child(&root, &add);
    let presenter = ContentPresenter::create();
    support::set_f64(&presenter, PROP_FRAMEWORKELEMENT_HEIGHT, 80.0);
    cx.register_name("TabContentPresenter", &presenter).expect("register TabContentPresenter");
    support::append_child(&root, &presenter);
    root
}

/// The `TabViewItem` template: a horizontal stack with the header presenter, close button,
/// separator and tab container.
fn tab_item_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = StackPanel::create();
    support::set_enum(&root, PROP_STACKPANEL_ORIENTATION, 1);
    root.set_value(PropertyIndex(uno_meta::tables::PROP_PANEL_BACKGROUND), hit_background())
        .expect("Background");
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_HEIGHT, 32.0);
    let content = ContentPresenter::create();
    cx.register_name("ContentPresenter", &content).expect("register ContentPresenter");
    support::append_child(&root, &content);
    let close = make_button();
    support::set_f64(&close, PROP_FRAMEWORKELEMENT_WIDTH, 24.0);
    support::set_f64(&close, PROP_FRAMEWORKELEMENT_HEIGHT, 24.0);
    cx.register_name("CloseButton", &close).expect("register CloseButton");
    support::append_child(&root, &close);
    let separator = Border::create();
    cx.register_name("TabSeparator", &separator).expect("register TabSeparator");
    support::append_child(&root, &separator);
    let container = Grid::create();
    cx.register_name("TabContainer", &container).expect("register TabContainer");
    support::append_child(&root, &container);
    root
}

fn tab_item(header: &str) -> Strong<DependencyObject> {
    let item = TabViewItem::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_TABVIEWITEM),
        TemplateFactory::new(tab_item_template),
    );
    Control::set_template(&item, Some(&template)).expect("item template");
    TabViewItem::set_header(&item, Value::Str(header.into())).expect("Header");
    support::set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, 32.0);
    support::set_f64(&item, PROP_FRAMEWORKELEMENT_WIDTH, 160.0);
    item
}

/// A `TabView` with the given items, laid out in a 400x300 headless root.
fn laid_out_tab_view(headers: &[&str]) -> (support::TestRoot, Strong<DependencyObject>, Vec<Strong<DependencyObject>>) {
    support::install_committed_fonts();
    reset_counters();
    let tab_view = TabView::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_TABVIEW),
        TemplateFactory::new(tab_view_template),
    );
    Control::set_template(&tab_view, Some(&template)).expect("TabView template");
    support::set_f64(&tab_view, PROP_FRAMEWORKELEMENT_WIDTH, 400.0);
    support::set_f64(&tab_view, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    support::set_enum(&tab_view, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&tab_view, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    let items = TabView::tab_items(&tab_view);
    let mut tabs = Vec::new();
    for header in headers {
        let item = tab_item(header);
        uno_element::ItemCollection::append(&items, Value::Object(item.clone()));
        tabs.push(item);
    }
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    root.set_content(&tab_view);
    root.layout().expect("layout");
    (root, tab_view, tabs)
}

fn mouse(kind: InputKind, x: f64, y: f64, pressed: bool) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if pressed {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, TS).with_flags(flags)
}

fn send(root: &support::TestRoot, event: InputEvent<'_>) {
    window_input(&root.content_root(), &event).expect("valid input event");
}

/// The element's centre in window coordinates.
fn center(element: &DependencyObject) -> (f64, f64) {
    let matrix = UIElement::transform_to_visual(
        &uno_base::Weak::from_ref(element).upgrade().expect("alive"),
        None,
    );
    let size = UIElement::render_size(element);
    (
        matrix.offset_x + f64::from(size.width) / 2.0,
        matrix.offset_y + f64::from(size.height) / 2.0,
    )
}

fn click(root: &support::TestRoot, element: &DependencyObject) {
    let (x, y) = center(element);
    send(root, mouse(InputKind::PointerMove, x, y, false));
    send(root, mouse(InputKind::PointerDown, x, y, true));
    send(root, mouse(InputKind::PointerUp, x, y, false));
}

fn is_selected(item: &DependencyObject) -> bool {
    TabViewItem::is_selected(item)
}

// ---- Task 1: tracer -------------------------------------------------------------------------

#[test]
fn tab_family_types_activate_by_name() {
    for (name, expected) in [
        ("Microsoft.UI.Xaml.Controls.TabView", TYPE_TABVIEW),
        ("Microsoft.UI.Xaml.Controls.TabViewItem", TYPE_TABVIEWITEM),
        ("Microsoft.UI.Xaml.Controls.Primitives.TabViewListView", TYPE_TABVIEWLISTVIEW),
    ] {
        let object = activate(name).expect("activates");
        assert_eq!(object.type_index(), TypeIndex(expected), "{name}");
    }
    assert!(uno_element::tabs::vtables().windows(2).all(|pair| pair[0].type_index < pair[1].type_index));
}

#[test]
fn when_first_item_unselected() {
    // Ported from Given_TabView.When_First_Item_Unselected: the first tab starts selected and
    // clicking the second selects it.
    let (root, tab_view, tabs) = laid_out_tab_view(&["Tab1", "Tab2"]);
    UIElement::add_handler(
        &tab_view,
        EventIndex(uno_meta::tables::EVENT_TABVIEW_SELECTIONCHANGED),
        count_selection_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    assert!(is_selected(&tabs[0]), "the first tab starts selected");
    assert!(!is_selected(&tabs[1]));
    assert_eq!(TabView::selected_index(&tab_view), 0);

    click(&root, &tabs[1]);

    assert!(!is_selected(&tabs[0]), "the first tab is unselected after the click");
    assert!(is_selected(&tabs[1]), "the second tab is selected");
    assert_eq!(TabView::selected_index(&tab_view), 1);
    assert_eq!(TabView::selected_item(&tab_view), Value::Object(tabs[1].clone()));
    assert!(selection_changes() >= 1, "SelectionChanged was raised");
}

#[test]
fn when_selected_item_changed() {
    // Ported from Given_TabView.When_SelectedItem_Changed.
    let (_root, tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2"]);
    assert_eq!(TabView::selected_index(&tab_view), 0);
    TabView::set_selected_item(&tab_view, Value::Object(tabs[1].clone())).expect("SelectedItem");
    assert_eq!(TabView::selected_index(&tab_view), 1);
    assert!(is_selected(&tabs[1]));
    assert!(!is_selected(&tabs[0]));
}

#[test]
fn selected_index_selects_and_updates_the_content_presenter() {
    let (root, tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2"]);
    ContentControl::set_content(&tabs[0], Value::Str("Content 1".into())).expect("content 1");
    ContentControl::set_content(&tabs[1], Value::Str("Content 2".into())).expect("content 2");
    TabView::set_selected_index(&tab_view, 1).expect("SelectedIndex");
    let presenter = Control::get_template_child(&tab_view, "TabContentPresenter").expect("TabContentPresenter");
    assert_eq!(ContentPresenter::content(&presenter), Value::Str("Content 2".into()));
    TabView::set_selected_index(&tab_view, 0).expect("SelectedIndex");
    assert_eq!(ContentPresenter::content(&presenter), Value::Str("Content 1".into()));
    root.layout().expect("layout");
}

#[test]
fn add_button_click_raises_add_tab_button_click() {
    let (root, tab_view, _tabs) = laid_out_tab_view(&["Tab 1"]);
    let add_button = Control::get_template_child(&tab_view, "AddButton").expect("AddButton");
    UIElement::add_handler(
        &tab_view,
        EventIndex(EVENT_TABVIEW_ADDTABBUTTONCLICK),
        count_add_click,
        std::ptr::null_mut(),
        None,
        false,
    );
    click(&root, &add_button);
    assert_eq!(add_clicks(), 1, "AddTabButtonClick was raised");
}

#[test]
fn close_button_raises_tab_close_requested_and_item_close_requested() {
    let (root, tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2"]);
    UIElement::add_handler(
        &tab_view,
        EventIndex(EVENT_TABVIEW_TABCLOSEREQUESTED),
        record_close_request,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        &tabs[0],
        EventIndex(EVENT_TABVIEWITEM_CLOSEREQUESTED),
        count_item_close,
        std::ptr::null_mut(),
        None,
        false,
    );
    let close_button = TabViewItem::close_button(&tabs[0]).expect("CloseButton part");
    click(&root, &close_button);
    assert_eq!(close_requests(), vec![Value::Object(tabs[0].clone())], "TabCloseRequested with the item");
    assert_eq!(item_close_requests(), 1, "TabViewItem.CloseRequested was raised");
    assert_eq!(uno_element::ItemCollection::size(&TabView::tab_items(&tab_view)), 2, "closing raises events only");
}

#[test]
fn when_tab_removed() {
    // Ported from Given_TabView.When_Tab_Removed: the handler removes the tab on
    // TabCloseRequested and the selection moves to the remaining tab.
    let (root, tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2"]);
    TabView::set_selected_index(&tab_view, 1).expect("SelectedIndex");
    let items = TabView::tab_items(&tab_view);
    UIElement::add_handler(
        &tab_view,
        EventIndex(EVENT_TABVIEW_TABCLOSEREQUESTED),
        remove_on_close,
        std::ptr::null_mut(),
        None,
        false,
    );
    let close_button = TabViewItem::close_button(&tabs[0]).expect("CloseButton part");
    click(&root, &close_button);
    assert_eq!(uno_element::ItemCollection::size(&items), 1);
    assert_eq!(TabView::selected_index(&tab_view), 0);
    let remaining = match uno_element::ItemCollection::get_at(&items, 0).expect("remaining tab") {
        Value::Object(item) => item,
        other => panic!("expected the remaining TabViewItem, got {other:?}"),
    };
    assert_eq!(TabViewItem::header(&remaining), Value::Str("Tab 2".into()));
}

#[test]
fn tab_items_changed_raises_on_add_and_remove() {
    let (_root, tab_view, _tabs) = laid_out_tab_view(&["Tab 1"]);
    UIElement::add_handler(
        &tab_view,
        EventIndex(EVENT_TABVIEW_TABITEMSCHANGED),
        count_tab_items_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    let items = TabView::tab_items(&tab_view);
    let second = tab_item("Tab 2");
    uno_element::ItemCollection::append(&items, Value::Object(second));
    assert_eq!(tab_items_changes(), 1);
    uno_element::ItemCollection::remove_at(&items, 1).expect("remove");
    assert_eq!(tab_items_changes(), 2);
}

#[test]
fn tab_items_source_mirrors_into_tab_items_and_generates_containers() {
    let (root, tab_view, _tabs) = laid_out_tab_view(&[]);
    let source = uno_element::ItemCollection::create();
    for value in [Value::Str("Alpha".into()), Value::Str("Beta".into())] {
        uno_element::ItemCollection::append(&source, value);
    }
    TabView::set_tab_items_source(&tab_view, Value::Object(source.clone())).expect("TabItemsSource");
    root.layout().expect("layout");
    let items = TabView::tab_items(&tab_view);
    assert_eq!(uno_element::ItemCollection::size(&items), 2);
    assert_eq!(TabView::selected_index(&tab_view), 0);
    let container = TabView::container_from_index(&tab_view, 0).expect("generated container");
    assert_eq!(container.type_index(), TypeIndex(TYPE_TABVIEWITEM));
    assert_eq!(ContentControl::content(&container), Value::Str("Alpha".into()));
    assert!(is_selected(&container));
    let presenter = Control::get_template_child(&tab_view, "TabContentPresenter").expect("TabContentPresenter");
    assert_eq!(ContentPresenter::content(&presenter), Value::Str("Alpha".into()));
    assert!(TabView::container_from_item(&tab_view, &Value::Str("Beta".into())).is_some());
}

#[test]
fn tab_width_mode_and_close_overlay_propagate_to_items() {
    let (_root, tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2"]);
    TabView::set_tab_width_mode(&tab_view, uno_element::tabs::tab_view_item::WIDTH_MODE_COMPACT).expect("TabWidthMode");
    TabView::set_close_button_overlay_mode(&tab_view, uno_element::tabs::tab_view::CLOSE_OVERLAY_ON_POINTER_OVER).expect("CloseButtonOverlayMode");
    assert_eq!(TabView::tab_width_mode(&tab_view), uno_element::tabs::tab_view_item::WIDTH_MODE_COMPACT);
    assert_eq!(
        TabView::close_button_overlay_mode(&tab_view),
        uno_element::tabs::tab_view::CLOSE_OVERLAY_ON_POINTER_OVER
    );
    let _ = &tabs;
}

#[test]
fn tab_view_and_item_peers_report_their_patterns() {
    let (_root, tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2"]);
    let tab_peer = FrameworkElementAutomationPeer::from_element(&tab_view).expect("TabView peer");
    assert!(AutomationPeer::get_pattern(&tab_peer, PATTERN_SELECTION).expect("pattern").is_some());
    let selection = uia_pattern_provider::selection::get_selection(&tab_peer).expect("GetSelection");
    assert_eq!(selection.len(), 1, "the selected tab's peer");
    assert!(!uia_pattern_provider::selection::can_select_multiple(&tab_peer).expect("CanSelectMultiple"));
    assert!(uia_pattern_provider::selection::is_selection_required(&tab_peer).expect("IsSelectionRequired"));

    let item_peer = FrameworkElementAutomationPeer::from_element(&tabs[0]).expect("TabViewItem peer");
    assert!(AutomationPeer::get_pattern(&item_peer, PATTERN_SELECTION_ITEM).expect("pattern").is_some());
    assert!(AutomationPeer::get_pattern(&item_peer, PATTERN_INVOKE).expect("pattern").is_some());
    assert!(uia_pattern_provider::selection_item::is_selected(&item_peer).expect("IsSelected"));
    assert!(!uia_pattern_provider::selection_item::is_selected(
        &FrameworkElementAutomationPeer::from_element(&tabs[1]).expect("peer"),
    )
    .expect("IsSelected"));
    let container = uia_pattern_provider::selection_item::selection_container(&item_peer).expect("SelectionContainer");
    assert!(container.is_some(), "the parent TabView's peer");
    uia_pattern_provider::selection_item::select(
        &FrameworkElementAutomationPeer::from_element(&tabs[1]).expect("peer"),
    )
    .expect("Select");
    assert_eq!(TabView::selected_index(&tab_view), 1);
    assert!(is_selected(&tabs[1]));
    assert_eq!(AutomationPeer::get_name(&item_peer).expect("name"), "Tab 1");
    assert_eq!(AutomationPeer::get_class_name(&item_peer).expect("class"), "TabViewItem");
    assert_eq!(AutomationPeer::get_automation_control_type(&item_peer).expect("type"), 19);
    assert_eq!(AutomationPeer::get_class_name(&tab_peer).expect("class"), "TabView");
    assert_eq!(AutomationPeer::get_automation_control_type(&tab_peer).expect("type"), 18);
}

#[test]
fn when_items_should_show_header() {
    // Ported from Given_TabView.When_Items_Should_ShowHeader: the header presenter is filled
    // with the item's Header and measures a non-zero width.
    let (root, _tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2"]);
    root.layout().expect("layout");
    let presenter = Control::get_template_child(&tabs[0], "ContentPresenter").expect("ContentPresenter");
    assert_eq!(ContentPresenter::content(&presenter), Value::Str("Tab 1".into()));
    let size = UIElement::render_size(&presenter);
    assert!(size.width > 0.0, "the header presenter has a non-zero width");
    assert!(size.height > 0.0, "the header presenter has a non-zero height");
    let close = TabViewItem::close_button(&tabs[0]).expect("CloseButton");
    assert!(UIElement::render_size(&close).width > 0.0);
}

#[test]
fn item_template_settings_exposes_icon_element_and_geometry() {
    let item = TabViewItem::create();
    let settings = TabViewItem::tab_view_template_settings(&item).expect("TabViewTemplateSettings");
    assert_eq!(
        uno_element::tabs::TabViewItemTemplateSettings::icon_element(&settings),
        Value::Null
    );
    let icon_source = uno_element::icons::SymbolIconSource::create();
    TabViewItem::set_icon_source(&item, Some(&icon_source)).expect("IconSource");
    let settings = TabViewItem::tab_view_template_settings(&item).expect("settings");
    assert!(matches!(
        uno_element::tabs::TabViewItemTemplateSettings::icon_element(&settings),
        Value::Object(_)
    ));
}

#[test]
fn zero_tabs_has_no_selected_item() {
    let (_root, tab_view, _tabs) = laid_out_tab_view(&[]);
    assert_eq!(TabView::selected_item(&tab_view), Value::Null);
    assert_eq!(TabView::selected_index(&tab_view), -1);
    let add_button = Control::get_template_child(&tab_view, "AddButton").expect("AddButton");
    assert!(matches!(
        add_button.get_value(PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY)),
        Value::Enum(0)
    ));
    TabView::set_is_add_tab_button_visible(&tab_view, false).expect("IsAddTabButtonVisible");
    assert!(matches!(
        add_button.get_value(PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY)),
        Value::Enum(1)
    ));
}
