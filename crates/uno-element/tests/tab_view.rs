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
use uno_element::text_editing::{NumberBox, TextBox};
use uno_element::{
    Border, Button, ContentControl, ContentPresenter, Control, ControlTemplate, DataTemplate, EventIndex, FocusState, Grid,
    ItemsPresenter, RoutedEventArgs, StackPanel, TemplateContext, TemplateFactory, UIElement,
    VisualState, VisualStateGroup, VisualStateManager, activate, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_NUMBERBOX_VALUECHANGED, EVENT_TABVIEWITEM_CLOSEREQUESTED, EVENT_TABVIEW_ADDTABBUTTONCLICK,
    EVENT_TABVIEW_TABCLOSEREQUESTED, EVENT_TABVIEW_TABITEMSCHANGED,
    PROP_CONTENTCONTROL_CONTENTTEMPLATE, PROP_CONTENTPRESENTER_CONTENTTEMPLATE,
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
    static DRAG_STARTED: Cell<usize> = const { Cell::new(0) };
    static DRAG_COMPLETED: Cell<usize> = const { Cell::new(0) };
    static DROPPED_OUTSIDE: Cell<usize> = const { Cell::new(0) };
    static CANCEL_DRAG: Cell<bool> = const { Cell::new(false) };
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

extern "C" fn count_drag_started(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    DRAG_STARTED.with(|count| count.set(count.get() + 1));
    if CANCEL_DRAG.with(Cell::get)
        && let Some(payload) = args.payload_mut::<uno_element::tabs::TabViewTabDragStartingEventArgs>()
    {
        payload.cancel = true;
    }
}

extern "C" fn count_drag_completed(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    DRAG_COMPLETED.with(|count| count.set(count.get() + 1));
}

extern "C" fn count_dropped_outside(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    DROPPED_OUTSIDE.with(|count| count.set(count.get() + 1));
}

fn reset_counters() {
    ADD_CLICKS.with(|clicks| clicks.set(0));
    DRAG_STARTED.with(|count| count.set(0));
    DRAG_COMPLETED.with(|count| count.set(0));
    DROPPED_OUTSIDE.with(|count| count.set(0));
    CANCEL_DRAG.with(|cancel| cancel.set(false));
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
    let mut groups = Vec::new();
    for (group_name, states) in [
        (
            "CommonStates",
            &["Normal", "PointerOver", "Pressed", "Selected", "PointerOverSelected", "PressedSelected"][..],
        ),
        ("TabWidthModes", &["StandardWidth", "Compact"][..]),
        ("CloseIconStates", &["CloseButtonVisible", "CloseButtonCollapsed"][..]),
        ("DragStates", &["NotDragging", "Dragging"][..]),
    ] {
        let group = VisualStateGroup::create_named(group_name);
        for name in states {
            VisualStateGroup::add_state(&group, &VisualState::create_named(name)).expect("state");
        }
        groups.push(group);
    }
    VisualStateManager::set_visual_state_groups(&root, &groups).expect("visual states");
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

fn current_state(item: &DependencyObject, group_name: &str) -> Option<String> {
    let root = Control::template_root(item)?;
    VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|group| VisualStateGroup::name(group).as_deref() == Some(group_name))
        .and_then(|group| VisualStateGroup::current_state(&group))
        .and_then(|state| VisualState::name(&state))
}

fn key_event(key: u32, modifiers: u32) -> InputEvent<'static> {
    InputEvent::new(InputKind::KeyDown, TS)
        .with_key(key, 0x0F, 1)
        .with_modifiers(modifiers)
}

fn send_key(root: &support::TestRoot, key: u32, modifiers: u32) -> bool {
    window_input(&root.content_root(), &key_event(key, modifiers))
        .expect("valid input event")
        .handled
}

fn drag_move(root: &support::TestRoot, x: f64, y: f64) {
    let flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY | UNO_INPUT_FLAG_IN_CONTACT
        | UNO_INPUT_FLAG_LEFT_BUTTON;
    let event = support::pointer_event(InputKind::PointerMove, 1, PointerDeviceKind::Mouse, x, y, TS)
        .with_flags(flags);
    send(root, event);
}

fn tab_headers(tab_view: &DependencyObject) -> Vec<String> {
    let items = TabView::tab_items(tab_view);
    (0..uno_element::ItemCollection::size(&items))
        .filter_map(|index| match uno_element::ItemCollection::get_at(&items, index) {
            Ok(Value::Object(item)) => match TabViewItem::header(&item) {
                Value::Str(text) => Some(text.to_string()),
                _ => None,
            },
            _ => None,
        })
        .collect()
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

/// G2 (08-41): the selected tab's UIElement `Content` (a `TextBlock` in XAML, so the
/// TabViewItem is its logical parent) is presented by `TabContentPresenter` on load and after a
/// selection change (`UpdateTabContent`): it becomes the presenter's visual child and is laid out.
#[test]
fn selected_tab_content_is_presented() {
    let (root, tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2"]);
    let first = uno_element::TextBlock::create();
    let second = uno_element::TextBlock::create();
    ContentControl::set_content(&tabs[0], Value::Object(first.clone())).expect("content 1");
    ContentControl::set_content(&tabs[1], Value::Object(second.clone())).expect("content 2");
    let presenter = Control::get_template_child(&tab_view, "TabContentPresenter").expect("TabContentPresenter");
    let presented = |element: &Strong<DependencyObject>| {
        uno_element::VisualTreeHelper::get_parent(element).is_some_and(|parent| parent.ptr_eq(&presenter))
    };

    TabView::set_selected_index(&tab_view, 1).expect("SelectedIndex");
    root.layout().expect("layout");
    assert!(presented(&second), "the selected tab's content is in the presenter");
    assert!(UIElement::layout_slot(&second).is_some(), "the presented content is laid out");

    TabView::set_selected_index(&tab_view, 0).expect("SelectedIndex");
    root.layout().expect("layout");
    assert!(presented(&first), "the newly selected tab's content replaces it");
    assert!(!presented(&second), "the previous tab's content left the presenter");

    TabView::set_selected_index(&tab_view, 1).expect("SelectedIndex");
    root.layout().expect("layout");
    assert!(presented(&second), "reselecting presents the content again");
}

/// G2 (08-41): the selected-tab background path (`TabViewTemplateSettings.TabGeometry`) is built
/// once the item has a size (`OnSizeChanged` -> `UpdateTabGeometry`); built only in
/// `OnApplyTemplate`, before layout, it stayed empty and the selected tab drew no background.
#[test]
fn tab_geometry_follows_the_item_size() {
    let (_root, _tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2"]);
    let settings = TabViewItem::tab_view_template_settings(&tabs[0]).expect("TabViewTemplateSettings");
    let Value::Object(geometry) = uno_element::tabs::TabViewItemTemplateSettings::tab_geometry(&settings) else {
        panic!("TabGeometry is set after layout");
    };
    let bounds = uno_element::Geometry::bounds(&geometry);
    let size = UIElement::render_size(&tabs[0]);
    // The path spans the item plus the two 4px curving-out corners, and its full height.
    assert_eq!((bounds.width, bounds.height), (size.width + 8.0, size.height), "geometry matches the item size");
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


// ---- Task 2: drag reorder, tear-out args, keyboard, close button, sizing --------------------

fn watch_drag_events(tab_view: &Strong<DependencyObject>) {
    for (event, handler) in [
        (uno_meta::tables::EVENT_TABVIEW_TABDRAGSTARTING, count_drag_started as uno_element::RoutedEventHandlerFn),
        (uno_meta::tables::EVENT_TABVIEW_TABDRAGCOMPLETED, count_drag_completed as uno_element::RoutedEventHandlerFn),
        (uno_meta::tables::EVENT_TABVIEW_TABDROPPEDOUTSIDE, count_dropped_outside as uno_element::RoutedEventHandlerFn),
    ] {
        UIElement::add_handler(
            tab_view,
            EventIndex(event),
            handler,
            std::ptr::null_mut(),
            None,
            false,
        );
    }
}

#[test]
fn when_tab_dragged_then_item_tracks_drag() {
    // Ported from Given_TabView.When_Tab_Dragged_Then_Item_Tracks_Drag.
    let (root, tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2", "Tab 3"]);
    TabView::set_can_drag_tabs(&tab_view, true).expect("CanDragTabs");
    watch_drag_events(&tab_view);
    let (start_x, start_y) = center(&tabs[0]);
    let (end_x, end_y) = center(&tabs[2]);
    send(&root, mouse(InputKind::PointerMove, start_x, start_y, false));
    send(&root, mouse(InputKind::PointerDown, start_x, start_y, true));
    const STEPS: usize = 8;
    for step in 1..=STEPS {
        let t = step as f64 / STEPS as f64;
        drag_move(&root, start_x + (end_x - start_x) * t, start_y + (end_y - start_y) * t);
    }

    assert_eq!(DRAG_STARTED.with(Cell::get), 1, "TabDragStarting was raised");
    assert!(TabViewItem::is_being_dragged(&tabs[0]), "the dragged item is tracked");
    assert_eq!(current_state(&tabs[0], "DragStates").as_deref(), Some("Dragging"));
    send(&root, mouse(InputKind::PointerUp, end_x, end_y, false));
    assert_eq!(DRAG_COMPLETED.with(Cell::get), 1, "TabDragCompleted was raised");
    assert!(!TabViewItem::is_being_dragged(&tabs[0]), "the dragged item stopped tracking");
    assert_eq!(current_state(&tabs[0], "DragStates").as_deref(), Some("NotDragging"));
    assert_eq!(DROPPED_OUTSIDE.with(Cell::get), 0, "dropped inside the strip");
    assert_eq!(tab_headers(&tab_view), vec!["Tab 2", "Tab 3", "Tab 1"], "the tab moved to the drop index");
    assert_eq!(TabView::selected_index(&tab_view), 2, "selection follows the moved tab");
}

#[test]
fn cancelled_tab_drag_does_not_reorder_or_track() {
    let (root, tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2", "Tab 3"]);
    TabView::set_can_drag_tabs(&tab_view, true).expect("CanDragTabs");
    watch_drag_events(&tab_view);
    CANCEL_DRAG.with(|cancel| cancel.set(true));
    let (start_x, start_y) = center(&tabs[0]);
    let (end_x, end_y) = center(&tabs[2]);
    send(&root, mouse(InputKind::PointerMove, start_x, start_y, false));
    send(&root, mouse(InputKind::PointerDown, start_x, start_y, true));
    for step in 1..=4 {
        let t = step as f64 / 4.0;
        drag_move(&root, start_x + (end_x - start_x) * t, start_y + (end_y - start_y) * t);
    }
    send(&root, mouse(InputKind::PointerUp, end_x, end_y, false));
    assert_eq!(DRAG_STARTED.with(Cell::get), 1);
    assert!(!TabViewItem::is_being_dragged(&tabs[0]), "a cancelled drag never starts tracking");
    assert_eq!(DRAG_COMPLETED.with(Cell::get), 0, "no completed event for a cancelled drag");
    assert_eq!(tab_headers(&tab_view), vec!["Tab 1", "Tab 2", "Tab 3"]);
}

#[test]
fn drag_released_outside_raises_tab_dropped_outside() {
    let (root, tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2", "Tab 3"]);
    TabView::set_can_drag_tabs(&tab_view, true).expect("CanDragTabs");
    watch_drag_events(&tab_view);
    let (start_x, start_y) = center(&tabs[0]);
    send(&root, mouse(InputKind::PointerMove, start_x, start_y, false));
    send(&root, mouse(InputKind::PointerDown, start_x, start_y, true));
    drag_move(&root, start_x, start_y + 10.0);
    assert_eq!(DRAG_STARTED.with(Cell::get), 1);
    // (350, 250) is inside the TabView but below the 96px tab strip.
    send(&root, mouse(InputKind::PointerUp, 350.0, 250.0, false));
    assert_eq!(DRAG_COMPLETED.with(Cell::get), 1);
    assert_eq!(DROPPED_OUTSIDE.with(Cell::get), 1, "TabDroppedOutside was raised");
    assert_eq!(tab_headers(&tab_view), vec!["Tab 1", "Tab 2", "Tab 3"], "no reorder outside the strip");
}

#[test]
fn keyboard_left_right_home_end_select_tabs() {
    let (root, tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2", "Tab 3"]);
    assert!(UIElement::focus(&tabs[0], FocusState::Keyboard));
    assert!(send_key(&root, 39, 0), "Right is handled");
    assert_eq!(TabView::selected_index(&tab_view), 1);
    assert!(send_key(&root, 39, 0));
    assert_eq!(TabView::selected_index(&tab_view), 2);
    assert!(send_key(&root, 39, 0), "Right wraps");
    assert_eq!(TabView::selected_index(&tab_view), 0);
    assert!(send_key(&root, 37, 0), "Left wraps backwards");
    assert_eq!(TabView::selected_index(&tab_view), 2);
    assert!(send_key(&root, 36, 0), "Home");
    assert_eq!(TabView::selected_index(&tab_view), 0);
    assert!(send_key(&root, 35, 0), "End");
    assert_eq!(TabView::selected_index(&tab_view), 2);
    assert!(is_selected(&tabs[2]));
}

#[test]
fn ctrl_tab_cycles_and_delete_closes_selected_tab() {
    let (root, tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2", "Tab 3"]);
    UIElement::add_handler(
        &tab_view,
        EventIndex(EVENT_TABVIEW_TABCLOSEREQUESTED),
        record_close_request,
        std::ptr::null_mut(),
        None,
        false,
    );
    assert!(UIElement::focus(&tabs[0], FocusState::Keyboard));
    assert!(send_key(&root, 9, 1), "Ctrl+Tab is handled");
    assert_eq!(TabView::selected_index(&tab_view), 1);
    assert!(send_key(&root, 9, 1 | 4), "Ctrl+Shift+Tab is handled");
    assert_eq!(TabView::selected_index(&tab_view), 0);
    assert!(send_key(&root, 46, 0), "Delete closes the selected tab");
    assert_eq!(close_requests(), vec![Value::Object(tabs[0].clone())]);
    TabViewItem::set_is_closable(&tabs[0], false).expect("IsClosable");
    assert!(!send_key(&root, 46, 0), "a non-closable tab ignores Delete");
    assert_eq!(close_requests().len(), 1);
    TabViewItem::set_is_closable(&tabs[0], true).expect("IsClosable");
    assert!(send_key(&root, 115, 1), "Ctrl+F4 closes the selected tab");
    assert_eq!(close_requests().len(), 2);
}

#[test]
fn tab_width_mode_equal_sizes_tabs_and_other_modes_clear_the_width() {
    let (_root, tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2"]);
    assert_eq!(TabView::tab_width_mode(&tab_view), uno_element::tabs::tab_view_item::WIDTH_MODE_EQUAL);
    let width = |item: &DependencyObject| match item.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)) {
        Value::F64(value) => value,
        _ => f64::NAN,
    };
    assert_eq!(width(&tabs[0]), 200.0, "400px / 2 tabs");
    assert_eq!(width(&tabs[1]), 200.0);
    TabView::set_tab_width_mode(&tab_view, uno_element::tabs::tab_view_item::WIDTH_MODE_SIZE_TO_CONTENT)
        .expect("TabWidthMode");
    assert_eq!(tabs[0].read_local_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)), uno_props::LocalValue::Unset);
    assert_eq!(current_state(&tabs[0], "TabWidthModes").as_deref(), Some("StandardWidth"));
    TabView::set_tab_width_mode(&tab_view, uno_element::tabs::tab_view_item::WIDTH_MODE_COMPACT)
        .expect("TabWidthMode");
    assert_eq!(current_state(&tabs[0], "TabWidthModes").as_deref(), Some("StandardWidth"), "the selected tab stays standard");
    assert_eq!(current_state(&tabs[1], "TabWidthModes").as_deref(), Some("Compact"), "an unselected tab compacts");
}

#[test]
fn close_button_overlay_mode_controls_the_close_button_state() {
    let (root, tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2"]);
    TabView::set_close_button_overlay_mode(&tab_view, uno_element::tabs::tab_view::CLOSE_OVERLAY_ON_POINTER_OVER)
        .expect("CloseButtonOverlayMode");
    assert_eq!(current_state(&tabs[0], "CloseIconStates").as_deref(), Some("CloseButtonVisible"), "selected tab shows close");
    assert_eq!(current_state(&tabs[1], "CloseIconStates").as_deref(), Some("CloseButtonCollapsed"), "unselected tab hides close");
    let (x, y) = center(&tabs[1]);
    send(&root, mouse(InputKind::PointerMove, x, y, false));
    assert_eq!(current_state(&tabs[1], "CloseIconStates").as_deref(), Some("CloseButtonVisible"), "hover shows close");
    assert_eq!(current_state(&tabs[1], "CommonStates").as_deref(), Some("PointerOver"));
    TabViewItem::set_is_closable(&tabs[0], false).expect("IsClosable");
    assert_eq!(current_state(&tabs[0], "CloseIconStates").as_deref(), Some("CloseButtonCollapsed"), "non-closable hides close");
    send(&root, mouse(InputKind::PointerMove, 399.0, 299.0, false));
    assert_eq!(current_state(&tabs[1], "CloseIconStates").as_deref(), Some("CloseButtonCollapsed"));
}

#[test]
fn tear_out_events_raise_typed_args_without_opening_a_window() {
    use std::cell::RefCell;
    thread_local! {
        static TEAR_OUT: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }
    extern "C" fn record_window_requested(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
        if let Some(payload) = args.payload::<uno_element::tabs::TabViewTabTearOutWindowRequestedEventArgs>() {
            TEAR_OUT.with(|log| log.borrow_mut().push(format!("window:{}", payload.items.len())));
        }
    }
    extern "C" fn record_tear_out(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
        if let Some(payload) = args.payload::<uno_element::tabs::TabViewTabTearOutRequestedEventArgs>() {
            TEAR_OUT.with(|log| log.borrow_mut().push(format!("tearout:{}:{}", payload.items.len(), payload.new_window_id)));
        }
    }
    extern "C" fn record_dropping(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
        if let Some(payload) = args.payload_mut::<uno_element::tabs::TabViewExternalTornOutTabsDroppingEventArgs>() {
            payload.allow_drop = payload.drop_index >= 0;
            TEAR_OUT.with(|log| log.borrow_mut().push(format!("dropping:{}", payload.drop_index)));
        }
    }
    extern "C" fn record_dropped(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
        if let Some(payload) = args.payload::<uno_element::tabs::TabViewExternalTornOutTabsDroppedEventArgs>() {
            TEAR_OUT.with(|log| log.borrow_mut().push(format!("dropped:{}", payload.drop_index)));
        }
    }
    let (_root, tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2"]);
    for (event, handler) in [
        (uno_meta::tables::EVENT_TABVIEW_TABTEAROUTWINDOWREQUESTED, record_window_requested as uno_element::RoutedEventHandlerFn),
        (uno_meta::tables::EVENT_TABVIEW_TABTEAROUTREQUESTED, record_tear_out as uno_element::RoutedEventHandlerFn),
        (uno_meta::tables::EVENT_TABVIEW_EXTERNALTORNOUTTABSDROPPING, record_dropping as uno_element::RoutedEventHandlerFn),
        (uno_meta::tables::EVENT_TABVIEW_EXTERNALTORNOUTTABSDROPPED, record_dropped as uno_element::RoutedEventHandlerFn),
    ] {
        UIElement::add_handler(&tab_view, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
    uno_element::tabs::tab_view::raise_tab_tear_out_window_requested(
        &tab_view,
        vec![Value::Object(tabs[0].clone())],
        vec![tabs[0].clone()],
    );
    uno_element::tabs::tab_view::raise_tab_tear_out_requested(
        &tab_view,
        vec![Value::Object(tabs[0].clone())],
        vec![tabs[0].clone()],
        7,
    );
    assert!(uno_element::tabs::tab_view::raise_external_torn_out_tabs_dropping(
        &tab_view,
        vec![Value::Object(tabs[1].clone())],
        vec![tabs[1].clone()],
        1,
    ));
    assert!(!uno_element::tabs::tab_view::raise_external_torn_out_tabs_dropping(
        &tab_view,
        vec![Value::Object(tabs[1].clone())],
        vec![tabs[1].clone()],
        -1,
    ));
    uno_element::tabs::tab_view::raise_external_torn_out_tabs_dropped(
        &tab_view,
        vec![Value::Object(tabs[1].clone())],
        vec![tabs[1].clone()],
        1,
    );
    let log = TEAR_OUT.with(|log| log.borrow().clone());
    assert_eq!(log, vec!["window:1", "tearout:1:7", "dropping:1", "dropping:-1", "dropped:1"]);
    assert_eq!(uno_element::ItemCollection::size(&TabView::tab_items(&tab_view)), 2, "tear-out args do not remove tabs or open windows");
}

#[test]
fn when_leading_item_removed() {
    // Ported from Given_TabView.When_Leading_Item_Removed: removing a source item before the
    // selected one keeps the selected item and the content presenter in sync.
    let (root, tab_view, _tabs) = laid_out_tab_view(&[]);
    let source = uno_element::ItemCollection::create();
    for index in 0..100 {
        uno_element::ItemCollection::append(&source, Value::I32(index));
    }
    TabView::set_tab_items_source(&tab_view, Value::Object(source.clone())).expect("TabItemsSource");
    root.layout().expect("layout");
    let presenter = Control::get_template_child(&tab_view, "TabContentPresenter").expect("TabContentPresenter");
    TabView::set_selected_item(&tab_view, Value::I32(5)).expect("SelectedItem");
    root.layout().expect("layout");
    assert_eq!(ContentPresenter::content(&presenter), Value::I32(5));
    uno_element::ItemCollection::remove_at(&source, 4).expect("remove source item 4");
    root.layout().expect("layout");
    assert_eq!(TabView::selected_item(&tab_view), Value::I32(5), "the selected item is unchanged");
    assert_eq!(
        ContentPresenter::content(&presenter),
        Value::I32(5),
        "TabView content was changed"
    );
}

#[test]
fn tab_view_peer_selection_and_item_peer_invoke_and_selection_item() {
    let (_root, tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2"]);
    let tab_peer = FrameworkElementAutomationPeer::from_element(&tab_view).expect("TabView peer");
    let selection = uia_pattern_provider::selection::get_selection(&tab_peer).expect("GetSelection");
    assert_eq!(selection.len(), 1);
    assert!(
        FrameworkElementAutomationPeer::owner(&selection[0])
            .expect("selected peer owner")
            .ptr_eq(&tabs[0])
    );

    let first_peer = FrameworkElementAutomationPeer::from_element(&tabs[0]).expect("Tab 1 peer");
    let second_peer = FrameworkElementAutomationPeer::from_element(&tabs[1]).expect("Tab 2 peer");
    let container = uia_pattern_provider::selection_item::selection_container(&first_peer)
        .expect("SelectionContainer")
        .expect("parent peer");
    assert!(container.ptr_eq(&tab_peer), "SelectionContainer is the parent TabView's peer");

    // Invoke selects the tab (the plan's CTRL-04 truth lists Invoke on TabViewItem).
    uia_pattern_provider::invoke::invoke(&second_peer).expect("Invoke");
    assert_eq!(TabView::selected_index(&tab_view), 1);
    assert!(uia_pattern_provider::selection_item::is_selected(&second_peer).expect("IsSelected"));
    assert!(!uia_pattern_provider::selection_item::is_selected(&first_peer).expect("IsSelected"));

    uia_pattern_provider::selection_item::add_to_selection(&first_peer).expect("AddToSelection");
    assert_eq!(TabView::selected_index(&tab_view), 0);
    assert!(uia_pattern_provider::selection_item::is_selected(&first_peer).expect("IsSelected"));
    uia_pattern_provider::selection_item::remove_from_selection(&first_peer).expect("RemoveFromSelection");
    assert_eq!(TabView::selected_index(&tab_view), 0, "RemoveFromSelection is a no-op");

    // AutomationProperties.Name overrides the Header fallback.
    assert_eq!(AutomationPeer::get_name(&first_peer).expect("name"), "Tab 1");
    uno_element::automation::automation_properties::set_name(&tabs[0], "Custom").expect("Name");
    assert_eq!(AutomationPeer::get_name(&first_peer).expect("name"), "Custom");

    // A peer whose owner is gone reports ElementNotAvailable.
    let item = tab_item("Gone");
    let peer = FrameworkElementAutomationPeer::from_element(&item).expect("peer");
    drop(item);
    assert_eq!(
        AutomationPeer::get_name(&peer),
        Err(uno_element::automation::AutomationError::ElementNotAvailable)
    );
}

// ---- a handler that selects a tab while the content of the old one leaves ---------------------

thread_local! {
    /// The TabView and the index that the next `ValueChanged` selects.
    static SELECT: RefCell<Option<(Strong<DependencyObject>, i32)>> = const { RefCell::new(None) };
}

extern "C" fn select_tab(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some((tab_view, index)) = SELECT.take() {
        let _ = TabView::set_selected_index(&tab_view, index);
    }
}

fn number_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let input = TextBox::create();
    cx.register_name("InputBox", &input).expect("InputBox");
    input
}

fn border_content(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    Border::create()
}

/// The number typed into the first tab is committed while that tab leaves, and its handler selects
/// the last tab or the first one again. The presenter shows the content and template of that tab.
#[test]
fn a_tab_that_a_commit_selects_is_presented() {
    for last in [2_usize, 0] {
        let (root, tab_view, tabs) = laid_out_tab_view(&["Tab 1", "Tab 2", "Tab 3"]);
        let number = NumberBox::create();
        let template = ControlTemplate::create_for_target(number.type_index(), TemplateFactory::new(number_template));
        Control::set_template(&number, Some(&template)).expect("Template");
        let handler = EventIndex(EVENT_NUMBERBOX_VALUECHANGED);
        UIElement::add_handler(&number, handler, select_tab, std::ptr::null_mut(), None, false);
        let contents = [number.clone(), Button::create(), Button::create()];
        for (tab, content) in tabs.iter().zip(&contents) {
            ContentControl::set_content(tab, Value::Object(content.clone())).expect("Content");
        }
        // The tab that the app selects has a template of its own.
        let content_template = DataTemplate::create(TemplateFactory::new(border_content));
        let property = PropertyIndex(PROP_CONTENTCONTROL_CONTENTTEMPLATE);
        tabs[1].set_value(property, Value::Object(content_template)).expect("ContentTemplate");
        TabView::set_selected_index(&tab_view, 1).expect("SelectedIndex");
        TabView::set_selected_index(&tab_view, 0).expect("SelectedIndex");
        root.layout().expect("layout");
        let input = NumberBox::text_box(&number).expect("InputBox");
        assert!(UIElement::focus(&input, FocusState::Programmatic));
        support::drain_posted_work();
        send(&root, InputEvent::new(InputKind::Character, TS).with_text("7"));
        support::drain_posted_work();
        root.layout().expect("layout");

        SELECT.set(Some((tab_view.clone(), last as i32)));
        TabView::set_selected_index(&tab_view, 1).expect("SelectedIndex");
        assert!(SELECT.take().is_none(), "{last}: the handler ran");
        support::drain_posted_work();
        root.layout().expect("layout");
        assert_eq!(TabView::selected_index(&tab_view), last as i32);
        let presenter = Control::get_template_child(&tab_view, "TabContentPresenter").expect("TabContentPresenter");
        assert!(ContentPresenter::content(&presenter) == Value::Object(contents[last].clone()), "{last}: Content");
        let template = presenter.get_value(PropertyIndex(PROP_CONTENTPRESENTER_CONTENTTEMPLATE));
        assert!(template == Value::Null, "{last}: ContentTemplate");
        assert!(uno_element::is_live(&contents[last]), "{last}");
        // Tabs that the presenter has shown before; a tab holds its content itself until then.
        for (index, content) in contents[..2].iter().enumerate() {
            assert_eq!(uno_element::is_live(content), index == last, "{last}: content {index}");
        }
    }
}
