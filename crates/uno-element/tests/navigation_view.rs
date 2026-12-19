//! NavigationView core tests (CTRL-03): the control, `NavigationViewItem`, its presenter and
//! `TemplateSettings`, the left pane display modes, selection, `ItemInvoked`, `BackRequested`
//! and the ported Uno `Given_NavigationView` rows.
//!
//! The template here is a code-built copy of the Fluent template's parts (a `StackPanel`
//! root with `TogglePaneButton`, `NavigationViewBackButton`, `NavigationViewCloseButton`,
//! `MenuItemsHost`, `FooterMenuItemsHost`, `HeaderContent`, the pane content borders,
//! `ContentGrid`, `ContentPresenter`, `PaneContentGrid`, `PaneToggleButtonGrid` and
//! `PaneTitleTextBlock`, and the named `VisualStateGroup`s): uno-element cannot load the
//! Fluent corpus. The real Fluent style is exercised by
//! `crates/uno-theme-fluent/tests/template_contract.rs`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationView.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationViewItem.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager.cs

mod support;

use std::cell::Cell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::navigation::{
    BACK_BUTTON_VISIBLE_COLLAPSED, BACK_BUTTON_VISIBLE_VISIBLE, DISPLAY_MODE_COMPACT,
    DISPLAY_MODE_EXPANDED, DISPLAY_MODE_MINIMAL, NavigationView, NavigationViewBackRequestedEventArgs,
    NavigationViewDisplayModeChangedEventArgs, NavigationViewItem, NavigationViewItemBase,
    NavigationViewItemHeader, NavigationViewItemInvokedEventArgs, NavigationViewItemPresenter,
    NavigationViewItemPresenterTemplateSettings, NavigationViewItemSeparator,
    NavigationViewSelectionChangedEventArgs, NavigationViewTemplateSettings, PANE_DISPLAY_MODE_AUTO,
    PANE_DISPLAY_MODE_LEFT,
    PANE_DISPLAY_MODE_LEFT_COMPACT, PANE_DISPLAY_MODE_LEFT_MINIMAL, POSITION_TOP_PRIMARY,
    VISIBLE,
};
use uno_element::{
    Button, ButtonBase, ContentControl, ContentPresenter, Control, ControlTemplate, EventIndex, Grid,
    ItemCollection, RoutedEventArgs, StackPanel, TemplateContext, TemplateFactory,
    TextBlock, UIElement, VisualState, VisualStateGroup, VisualStateManager, activate, window_input,
};
use uno_element::repeater::ItemsRepeater;
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_NAVIGATIONVIEW_BACKREQUESTED, EVENT_NAVIGATIONVIEW_DISPLAYMODECHANGED,
    EVENT_NAVIGATIONVIEW_ITEMINVOKED, EVENT_NAVIGATIONVIEW_SELECTIONCHANGED,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_MINWIDTH,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_NAVIGATIONVIEW_COMPACTPANELENGTH,
    PROP_NAVIGATIONVIEW_COMPACTMODETHRESHOLDWIDTH, PROP_NAVIGATIONVIEW_EXPANDEDMODETHRESHOLDWIDTH,
    PROP_NAVIGATIONVIEW_OPENPANELENGTH,
    PROP_PANEL_BACKGROUND, TYPE_NAVIGATIONVIEW, TYPE_NAVIGATIONVIEWITEM,
    TYPE_NAVIGATIONVIEWITEMPRESENTER,
};
use uno_props::events::RoutedEventHandlerFn;
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_types::SizeF;

const TS: u64 = 1_000_000;

// ---- event recorders ----

thread_local! {
    static INVOKED: Cell<usize> = const { Cell::new(0) };
    static INVOKED_SETTINGS: Cell<usize> = const { Cell::new(0) };
    static INVOKED_CONTENT: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    static SELECTION_COUNT: Cell<usize> = const { Cell::new(0) };
    static SELECTION_ITEM: std::cell::RefCell<Option<usize>> = const { std::cell::RefCell::new(None) };
    static SELECTION_SETTINGS: Cell<usize> = const { Cell::new(0) };
    static DISPLAY_MODES: std::cell::RefCell<Vec<i64>> = const { std::cell::RefCell::new(Vec::new()) };
    static BACK_REQUESTED: Cell<usize> = const { Cell::new(0) };
    static INVOKED_BEFORE_SELECTION: Cell<bool> = const { Cell::new(false) };
}

fn reset_events() {
    INVOKED.with(|value| value.set(0));
    INVOKED_SETTINGS.with(|value| value.set(0));
    INVOKED_CONTENT.with(|value| *value.borrow_mut() = None);
    SELECTION_COUNT.with(|value| value.set(0));
    SELECTION_ITEM.with(|value| *value.borrow_mut() = None);
    SELECTION_SETTINGS.with(|value| value.set(0));
    DISPLAY_MODES.with(|value| value.borrow_mut().clear());
    BACK_REQUESTED.with(|value| value.set(0));
    INVOKED_BEFORE_SELECTION.with(|value| value.set(false));
}

extern "C" fn on_item_invoked(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    INVOKED.with(|value| value.set(value.get() + 1));
    if let Some(payload) = args.payload::<NavigationViewItemInvokedEventArgs>() {
        if payload.is_settings_invoked {
            INVOKED_SETTINGS.with(|value| value.set(value.get() + 1));
        }
        if let Value::Str(text) = &payload.invoked_item {
            INVOKED_CONTENT.with(|value| *value.borrow_mut() = Some(text.to_string()));
        }
    }
    if SELECTION_COUNT.with(Cell::get) == 0 {
        INVOKED_BEFORE_SELECTION.with(|value| value.set(true));
    }
}

extern "C" fn on_selection_changed(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    SELECTION_COUNT.with(|value| value.set(value.get() + 1));
    if let Some(payload) = args.payload::<NavigationViewSelectionChangedEventArgs>() {
        if payload.is_settings_selected {
            SELECTION_SETTINGS.with(|value| value.set(value.get() + 1));
        }
        let address = match &payload.selected_item {
            Value::Object(object) => std::ptr::from_ref(&**object) as usize,
            _ => 0,
        };
        SELECTION_ITEM.with(|value| *value.borrow_mut() = Some(address));
    }
}

extern "C" fn on_display_mode_changed(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if let Some(payload) = args.payload::<NavigationViewDisplayModeChangedEventArgs>() {
        DISPLAY_MODES.with(|value| value.borrow_mut().push(payload.display_mode));
    }
}

extern "C" fn on_back_requested(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    assert!(args.payload::<NavigationViewBackRequestedEventArgs>().is_some());
    BACK_REQUESTED.with(|value| value.set(value.get() + 1));
}

fn subscribe(nav: &Strong<DependencyObject>) {
    for (event, handler) in [
        (EVENT_NAVIGATIONVIEW_ITEMINVOKED, on_item_invoked as RoutedEventHandlerFn),
        (EVENT_NAVIGATIONVIEW_SELECTIONCHANGED, on_selection_changed),
        (EVENT_NAVIGATIONVIEW_DISPLAYMODECHANGED, on_display_mode_changed),
        (EVENT_NAVIGATIONVIEW_BACKREQUESTED, on_back_requested),
    ] {
        UIElement::add_handler(nav, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
}

// ---- code-built templates ----

fn add_states(group: &Strong<DependencyObject>, names: &[&str]) {
    for name in names {
        VisualStateGroup::add_state(group, &VisualState::create_named(name)).expect(name);
    }
}

fn nav_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = StackPanel::create();
    cx.register_name("RootGrid", &root).expect("RootGrid");
    let mut groups = Vec::new();
    for (group_name, states) in [
        (
            "DisplayModeGroup",
            &["Expanded", "Compact", "Minimal", "MinimalWithBackButton", "TopNavigationMinimal"][..],
        ),
        ("TogglePaneGroup", &["TogglePaneButtonCollapsed", "TogglePaneButtonVisible"][..]),
        ("HeaderGroup", &["HeaderVisible", "HeaderCollapsed"][..]),
        ("PaneVisibilityGroup", &["PaneVisible", "PaneCollapsed"][..]),
        ("BackButtonGroup", &["BackButtonVisible", "BackButtonCollapsed"][..]),
        ("PaneStateGroup", &["NotClosedCompact", "ClosedCompact"][..]),
        ("PaneStateListSizeGroup", &["ListSizeFull", "ListSizeCompact"][..]),
        ("PaneOverlayGroup", &["PaneOverlaying", "PaneNotOverlaying"][..]),
        ("AutoSuggestGroup", &["AutoSuggestBoxVisible", "AutoSuggestBoxCollapsed"][..]),
        ("OverflowLabelGroup", &["OverflowButtonWithLabel", "OverflowButtonNoLabel"][..]),
        ("PaneSeparatorStates", &["SeparatorCollapsed", "SeparatorVisible"][..]),
    ] {
        let group = VisualStateGroup::create_named(group_name);
        add_states(&group, states);
        groups.push(group);
    }
    VisualStateManager::set_visual_state_groups(&root, &groups).expect("groups");

    let mut add = |name: &str, element: &Strong<DependencyObject>| {
        cx.register_name(name, element).expect(name);
        support::append_child(&root, element);
    };

    let toggle = Button::create();
    support::set_f64(&toggle, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    support::set_f64(&toggle, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    add("TogglePaneButton", &toggle);
    let back = Button::create();
    support::set_f64(&back, PROP_FRAMEWORKELEMENT_HEIGHT, 0.0);
    add("NavigationViewBackButton", &back);
    let close = Button::create();
    support::set_f64(&close, PROP_FRAMEWORKELEMENT_HEIGHT, 0.0);
    add("NavigationViewCloseButton", &close);

    let menu_host = ItemsRepeater::create();
    support::set_f64(&menu_host, PROP_FRAMEWORKELEMENT_WIDTH, 400.0);
    support::set_f64(&menu_host, PROP_FRAMEWORKELEMENT_HEIGHT, 240.0);
    add("MenuItemsHost", &menu_host);
    let footer_host = ItemsRepeater::create();
    support::set_f64(&footer_host, PROP_FRAMEWORKELEMENT_WIDTH, 400.0);
    support::set_f64(&footer_host, PROP_FRAMEWORKELEMENT_HEIGHT, 120.0);
    add("FooterMenuItemsHost", &footer_host);

    for name in [
        "HeaderContent",
        "PaneHeaderContentBorder",
        "PaneCustomContentBorder",
        "FooterContentBorder",
    ] {
        let content = ContentControl::create();
        add(name, &content);
    }
    let content_grid = Grid::create();
    add("ContentGrid", &content_grid);
    let presenter = ContentPresenter::create();
    add("ContentPresenter", &presenter);
    let pane_content_grid = Grid::create();
    add("PaneContentGrid", &pane_content_grid);
    let pane_toggle_grid = Grid::create();
    add("PaneToggleButtonGrid", &pane_toggle_grid);
    let title = TextBlock::create();
    add("PaneTitleTextBlock", &title);
    root
}

fn presenter_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    root.set_value(
        PropertyIndex(PROP_PANEL_BACKGROUND),
        Value::Object(SolidColorBrush::from_string("#FFCCCCCC").expect("brush")),
    )
    .expect("background");
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    cx.register_name("PresenterContentRootGrid", &root).expect("root");
    let mut groups = Vec::new();
    for (group_name, states) in [
        (
            "PointerStates",
            &["Normal", "PointerOver", "Pressed", "Selected", "PointerOverSelected", "PressedSelected"][..],
        ),
        ("DisabledStates", &["Enabled", "Disabled"][..]),
        ("IconStates", &["IconVisible", "IconCollapsed"][..]),
        ("InfoBadgeStates", &["InfoBadgeVisible", "InfoBadgeCollapsed"][..]),
        ("ChevronStates", &["ChevronHidden", "ChevronVisibleOpen", "ChevronVisibleClosed"][..]),
        (
            "PointerChevronStates",
            &[
                "NormalChevronHidden",
                "NormalChevronVisibleOpen",
                "NormalChevronVisibleClosed",
                "PointerOverChevronHidden",
                "PointerOverChevronVisibleOpen",
                "PointerOverChevronVisibleClosed",
                "PressedChevronHidden",
                "PressedChevronVisibleOpen",
                "PressedChevronVisibleClosed",
            ][..],
        ),
        (
            "PaneAndTopLevelItemStates",
            &["NotClosedCompactAndTopLevelItem", "ClosedCompactAndTopLevelItem"][..],
        ),
    ] {
        let group = VisualStateGroup::create_named(group_name);
        add_states(&group, states);
        groups.push(group);
    }
    VisualStateManager::set_visual_state_groups(&root, &groups).expect("groups");
    root
}

fn item_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    root.set_value(
        PropertyIndex(PROP_PANEL_BACKGROUND),
        Value::Object(SolidColorBrush::from_string("#FFEEEEEE").expect("brush")),
    )
    .expect("background");
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    cx.register_name("NVIRootGrid", &root).expect("root");
    let position_group = VisualStateGroup::create_named("ItemOnNavigationViewListPositionStates");
    add_states(
        &position_group,
        &["OnLeftNavigation", "OnTopNavigationPrimary", "OnTopNavigationOverflow"],
    );
    VisualStateManager::set_visual_state_groups(&root, &[position_group]).expect("groups");
    let presenter = NavigationViewItemPresenter::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_NAVIGATIONVIEWITEMPRESENTER),
        TemplateFactory::new(presenter_template),
    );
    Control::set_template(&presenter, Some(&template)).expect("presenter template");
    cx.register_name("NavigationViewItemPresenter", &presenter).expect("presenter");
    support::append_child(&root, &presenter);
    root
}

fn template_item(item: &Strong<DependencyObject>) {
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_NAVIGATIONVIEWITEM),
        TemplateFactory::new(item_template),
    );
    Control::set_template(item, Some(&template)).expect("item template");
}

fn make_item(content: &str) -> Strong<DependencyObject> {
    let item = NavigationViewItem::create();
    template_item(&item);
    ContentControl::set_content(&item, Value::Str(content.into())).expect("content");
    item
}

fn make_nav(pane_display_mode: i64) -> Strong<DependencyObject> {
    let nav = NavigationView::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_NAVIGATIONVIEW),
        TemplateFactory::new(nav_template),
    );
    Control::set_template(&nav, Some(&template)).expect("nav template");
    NavigationView::set_pane_display_mode(&nav, pane_display_mode).expect("PaneDisplayMode");
    nav
}

fn layout(nav: &Strong<DependencyObject>) -> support::TestRoot {
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 500.0 }, 1.0);
    support::set_f64(nav, PROP_FRAMEWORKELEMENT_WIDTH, 400.0);
    support::set_f64(nav, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
    root.set_content(nav);
    root.layout().expect("layout");
    root
}

fn relayout(root: &support::TestRoot) {
    root.layout().expect("layout");
}

fn part(nav: &DependencyObject, name: &str) -> Option<Strong<DependencyObject>> {
    Control::get_template_child(nav, name)
}

fn item_presenter(item: &DependencyObject) -> Option<Strong<DependencyObject>> {
    Control::get_template_child(item, "NavigationViewItemPresenter")
}

fn current_state(control: &DependencyObject, group_name: &str) -> Option<String> {
    let root = Control::template_root(control)?;
    let group = VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|group| VisualStateGroup::name(group).as_deref() == Some(group_name))?;
    VisualStateGroup::current_state(&group).and_then(|state| VisualState::name(&state))
}

fn item_state(item: &DependencyObject, group_name: &str) -> Option<String> {
    current_state(item, group_name)
}

fn presenter_state(item: &DependencyObject, group_name: &str) -> Option<String> {
    let presenter = item_presenter(item)?;
    current_state(&presenter, group_name)
}

fn item_center(item: &Strong<DependencyObject>) -> (f64, f64) {
    let size = UIElement::render_size(item);
    let matrix = UIElement::transform_to_visual(item, None);
    let x = f64::from(size.width) / 2.0;
    let y = f64::from(size.height) / 2.0;
    (
        matrix.m11 * x + matrix.m21 * y + matrix.offset_x,
        matrix.m12 * x + matrix.m22 * y + matrix.offset_y,
    )
}

fn send(root: &support::TestRoot, kind: InputKind, x: f64, y: f64, pressed: bool) {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if pressed {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    let event: InputEvent<'static> =
        support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, TS).with_flags(flags);
    window_input(&root.content_root(), &event).expect("valid input event");
}

fn click_item(root: &support::TestRoot, item: &Strong<DependencyObject>) {
    let (x, y) = item_center(item);
    send(root, InputKind::PointerMove, x, y, false);
    send(root, InputKind::PointerDown, x, y, true);
    send(root, InputKind::PointerUp, x, y, false);
}

fn menu_items(nav: &DependencyObject) -> Strong<DependencyObject> {
    NavigationView::menu_items(nav).expect("MenuItems")
}

fn add_menu_item(nav: &DependencyObject, item: &Strong<DependencyObject>) {
    let items = menu_items(nav);
    ItemCollection::append(&items, Value::Object(item.clone()));
}

// ---- tests ----

#[test]
fn activate_navigation_view_family_by_name() {
    assert_eq!(
        activate("Microsoft.UI.Xaml.Controls.NavigationView").expect("NavigationView").type_index(),
        TypeIndex(TYPE_NAVIGATIONVIEW)
    );
    assert_eq!(
        activate("Microsoft.UI.Xaml.Controls.NavigationViewItem").expect("NavigationViewItem").type_index(),
        TypeIndex(TYPE_NAVIGATIONVIEWITEM)
    );
    assert_eq!(
        activate("Microsoft.UI.Xaml.Controls.Primitives.NavigationViewItemPresenter")
            .expect("Presenter")
            .type_index(),
        TypeIndex(TYPE_NAVIGATIONVIEWITEMPRESENTER),
    );
    assert!(activate("Microsoft.UI.Xaml.Controls.NavigationViewItemHeader").is_ok());
    assert!(activate("Microsoft.UI.Xaml.Controls.NavigationViewItemSeparator").is_ok());
    assert!(activate("Microsoft.UI.Xaml.Controls.NavigationViewTemplateSettings").is_ok());
    assert!(
        activate("Microsoft.UI.Xaml.Controls.Primitives.NavigationViewItemPresenterTemplateSettings").is_ok()
    );
}

#[test]
fn navigation_view_defaults_follow_winui_metadata() {
    let nav = NavigationView::create();
    assert!(NavigationView::is_pane_open(&nav), "IsPaneOpen defaults true");
    assert!(NavigationView::is_pane_toggle_button_visible(&nav));
    assert!(NavigationView::is_settings_visible(&nav));
    assert!(NavigationView::always_show_header(&nav));
    assert!(NavigationView::is_pane_visible(&nav));
    assert_eq!(NavigationView::pane_display_mode(&nav), PANE_DISPLAY_MODE_AUTO);
    assert_eq!(NavigationView::display_mode(&nav), DISPLAY_MODE_MINIMAL);
    assert_eq!(NavigationView::compact_pane_length(&nav), 48.0);
    assert_eq!(NavigationView::open_pane_length(&nav), 320.0);
    assert_eq!(NavigationView::compact_mode_threshold_width(&nav), 641.0);
    assert_eq!(NavigationView::expanded_mode_threshold_width(&nav), 1008.0);
    assert_eq!(NavigationView::is_back_button_visible(&nav), 2, "Auto");
    assert_eq!(NavigationView::pane_title(&nav), "");
    assert!(NavigationView::menu_items(&nav).is_some());
    assert!(NavigationView::footer_menu_items(&nav).is_some());
    assert!(NavigationView::template_settings(&nav).is_some());
    let settings = NavigationView::template_settings(&nav).expect("TemplateSettings");
    assert_eq!(NavigationViewTemplateSettings::open_pane_length(&settings), 320.0);
    assert_eq!(NavigationViewTemplateSettings::pane_toggle_button_visibility(&settings), VISIBLE);
    assert_eq!(NavigationViewTemplateSettings::left_pane_visibility(&settings), VISIBLE);
}

#[test]
fn left_mode_is_expanded_and_raises_display_mode_changed() {
    reset_events();
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    subscribe(&nav);
    let root = layout(&nav);
    assert_eq!(NavigationView::display_mode(&nav), DISPLAY_MODE_EXPANDED);
    assert_eq_state(&nav, "DisplayModeGroup", "Expanded");
    assert!(NavigationView::is_pane_open(&nav), "Expanded opens the pane");
    assert_eq!(DISPLAY_MODES.with(|value| value.borrow().clone()), vec![DISPLAY_MODE_EXPANDED]);
    relayout(&root);
    assert_eq!(NavigationView::display_mode(&nav), DISPLAY_MODE_EXPANDED);
}

#[test]
fn left_compact_mode_is_compact() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT_COMPACT);
    let _root = layout(&nav);
    assert_eq!(NavigationView::display_mode(&nav), DISPLAY_MODE_COMPACT);
    assert_eq_state(&nav, "DisplayModeGroup", "Compact");
    assert!(!NavigationView::is_pane_open(&nav), "Compact closes the pane on first layout");
    assert_eq_state(&nav, "PaneStateGroup", "ClosedCompact");
}

#[test]
fn left_minimal_mode_is_minimal_and_closes_the_pane() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT_MINIMAL);
    NavigationView::set_is_back_button_visible(&nav, BACK_BUTTON_VISIBLE_COLLAPSED).expect("back");
    let root = layout(&nav);
    assert_eq!(NavigationView::display_mode(&nav), DISPLAY_MODE_MINIMAL);
    assert_eq_state(&nav, "DisplayModeGroup", "Minimal");
    assert!(!NavigationView::is_pane_open(&nav), "LeftMinimal starts with the pane closed");
    NavigationView::toggle_pane(&nav);
    assert!(NavigationView::is_pane_open(&nav));
    assert_eq_state(&nav, "PaneOverlayGroup", "PaneOverlaying");
    relayout(&root);
    assert_eq_state(&nav, "PaneOverlayGroup", "PaneOverlaying");
}

#[test]
fn pane_toggle_button_opens_and_closes_the_pane() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    let _root = layout(&nav);
    let toggle = part(&nav, "TogglePaneButton").expect("TogglePaneButton");
    assert!(NavigationView::is_pane_open(&nav));
    ButtonBase::on_click(&toggle);
    assert!(!NavigationView::is_pane_open(&nav), "toggle click closes the open pane");
    ButtonBase::on_click(&toggle);
    assert!(NavigationView::is_pane_open(&nav), "toggle click reopens the pane");
}

#[test]
fn back_button_raises_back_requested() {
    reset_events();
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    subscribe(&nav);
    let _root = layout(&nav);
    let back = part(&nav, "NavigationViewBackButton").expect("NavigationViewBackButton");
    ButtonBase::on_click(&back);
    assert_eq!(BACK_REQUESTED.with(Cell::get), 1);
    NavigationView::request_back(&nav);
    assert_eq!(BACK_REQUESTED.with(Cell::get), 2);
}

#[test]
fn selection_follows_selected_item_and_raises_selection_changed() {
    reset_events();
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    subscribe(&nav);
    let first = make_item("First");
    let second = make_item("Second");
    add_menu_item(&nav, &first);
    add_menu_item(&nav, &second);
    let _root = layout(&nav);

    NavigationView::set_selected_item(&nav, Value::Object(first.clone())).expect("SelectedItem");
    assert!(NavigationViewItemBase::is_selected(&first));
    assert!(!NavigationViewItemBase::is_selected(&second));
    assert_eq!(SELECTION_COUNT.with(Cell::get), 1);
    assert_eq!(
        SELECTION_ITEM.with(|value| *value.borrow()),
        Some(std::ptr::from_ref(&*first) as usize)
    );
    assert_eq!(item_state(&first, "ItemOnNavigationViewListPositionStates"), Some("OnLeftNavigation".into()));

    NavigationView::set_selected_item(&nav, Value::Object(second.clone())).expect("SelectedItem");
    assert!(!NavigationViewItemBase::is_selected(&first));
    assert!(NavigationViewItemBase::is_selected(&second));
    assert_eq!(SELECTION_COUNT.with(Cell::get), 2);
    assert_eq!(
        SELECTION_ITEM.with(|value| *value.borrow()),
        Some(std::ptr::from_ref(&*second) as usize)
    );
}

#[test]
fn invoking_item_raises_item_invoked_before_selection_and_selects() {
    reset_events();
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    subscribe(&nav);
    let first = make_item("First");
    let second = make_item("Second");
    add_menu_item(&nav, &first);
    add_menu_item(&nav, &second);
    let root = layout(&nav);

    click_item(&root, &second);
    assert_eq!(INVOKED.with(Cell::get), 1, "the pointer click invokes the item");
    assert_eq!(SELECTION_COUNT.with(Cell::get), 1);
    assert!(
        INVOKED_BEFORE_SELECTION.with(Cell::get),
        "ItemInvoked is raised before SelectionChanged"
    );
    assert_eq!(
        INVOKED_CONTENT.with(|value| value.borrow().clone()),
        Some("Second".to_string())
    );
    assert!(NavigationViewItemBase::is_selected(&second));
    assert!(matches!(
        NavigationView::selected_item(&nav),
        Value::Object(object) if object.ptr_eq(&second)
    ));
}

#[test]
fn selects_on_invoked_false_raises_item_invoked_without_changing_selection() {
    reset_events();
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    subscribe(&nav);
    let first = make_item("First");
    let toggle = make_item("Toggle");
    NavigationViewItem::set_selects_on_invoked(&toggle, false).expect("SelectsOnInvoked");
    add_menu_item(&nav, &first);
    add_menu_item(&nav, &toggle);
    let root = layout(&nav);
    NavigationView::set_selected_item(&nav, Value::Object(first.clone())).expect("SelectedItem");

    click_item(&root, &toggle);
    assert_eq!(INVOKED.with(Cell::get), 1);
    assert_eq!(SELECTION_COUNT.with(Cell::get), 1, "selection did not change");
    assert!(!NavigationViewItemBase::is_selected(&toggle));
    assert!(NavigationViewItemBase::is_selected(&first));
}

#[test]
fn settings_item_is_a_typed_sentinel_and_invocation_reports_it() {
    reset_events();
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    subscribe(&nav);
    add_menu_item(&nav, &make_item("Home"));
    let root = layout(&nav);
    let Value::Object(settings) = NavigationView::settings_item(&nav) else {
        panic!("the settings item is created on template application");
    };
    assert_eq_str(
        ContentControl::content(&settings),
        "Settings",
        "the settings item content",
    );
    let footer_host = part(&nav, "FooterMenuItemsHost").expect("FooterMenuItemsHost");
    let realized = ItemsRepeater::try_get_element(&footer_host, 0).expect("settings item realized");
    assert!(realized.ptr_eq(&settings));

    // The Fluent implicit style would template the settings item; give it the code-built one.
    template_item(&settings);
    relayout(&root);

    click_item(&root, &settings);
    assert_eq!(INVOKED.with(Cell::get), 1);
    assert_eq!(INVOKED_SETTINGS.with(Cell::get), 1, "IsSettingsInvoked");
    assert_eq!(SELECTION_COUNT.with(Cell::get), 1);
    assert_eq!(SELECTION_SETTINGS.with(Cell::get), 1, "IsSettingsSelected");
    assert!(matches!(
        NavigationView::selected_item(&nav),
        Value::Object(object) if object.ptr_eq(&settings)
    ));
}

#[test]
fn header_pane_header_and_footer_content_are_hosted() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    let header = TextBlock::create();
    let pane_header = TextBlock::create();
    let pane_footer = TextBlock::create();
    NavigationView::set_header(&nav, Value::Object(header.clone())).expect("Header");
    NavigationView::set_pane_header(&nav, Value::Object(pane_header.clone())).expect("PaneHeader");
    NavigationView::set_pane_footer(&nav, Value::Object(pane_footer.clone())).expect("PaneFooter");
    let _root = layout(&nav);
    let header_host = part(&nav, "HeaderContent").expect("HeaderContent");
    let pane_header_host = part(&nav, "PaneHeaderContentBorder").expect("PaneHeaderContentBorder");
    let footer_host = part(&nav, "FooterContentBorder").expect("FooterContentBorder");
    assert!(matches!(ContentControl::content(&header_host), Value::Object(value) if value.ptr_eq(&header)));
    assert!(matches!(ContentControl::content(&pane_header_host), Value::Object(value) if value.ptr_eq(&pane_header)));
    assert!(matches!(ContentControl::content(&footer_host), Value::Object(value) if value.ptr_eq(&pane_footer)));
    assert_eq_state(&nav, "HeaderGroup", "HeaderVisible");
}

#[test]
fn item_is_selected_follows_selected_item_property() {
    reset_events();
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    subscribe(&nav);
    let first = make_item("First");
    let second = make_item("Second");
    add_menu_item(&nav, &first);
    add_menu_item(&nav, &second);
    let _root = layout(&nav);

    NavigationViewItemBase::set_is_selected(&second, true);
    assert!(matches!(
        NavigationView::selected_item(&nav),
        Value::Object(object) if object.ptr_eq(&second)
    ));
    assert_eq!(SELECTION_COUNT.with(Cell::get), 1);
    NavigationViewItemBase::set_is_selected(&second, false);
    assert!(matches!(NavigationView::selected_item(&nav), Value::Null));
}

#[test]
fn when_compact_pane_length_changed_pane_toggle_button_updates() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    NavigationView::set_compact_pane_length(&nav, 200.0).expect("CompactPaneLength");
    NavigationView::set_open_pane_length(&nav, 100.0).expect("OpenPaneLength");
    let _root = layout(&nav);
    let settings = NavigationView::template_settings(&nav).expect("TemplateSettings");
    let toggle = part(&nav, "TogglePaneButton").expect("TogglePaneButton");
    assert_eq!(NavigationViewTemplateSettings::pane_toggle_button_width(&settings), 200.0);
    assert_eq!(NavigationViewTemplateSettings::smaller_pane_toggle_button_width(&settings), 192.0);
    assert_eq!(
        toggle.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MINWIDTH)),
        Value::F64(192.0)
    );

    NavigationView::set_compact_pane_length(&nav, 300.0).expect("CompactPaneLength");
    assert_eq!(NavigationViewTemplateSettings::pane_toggle_button_width(&settings), 300.0);
    assert_eq!(NavigationViewTemplateSettings::smaller_pane_toggle_button_width(&settings), 292.0);
    assert_eq!(
        toggle.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MINWIDTH)),
        Value::F64(292.0)
    );
}

#[test]
fn when_negative_pane_length_set_via_set_value_coerced_to_zero() {
    let nav = NavigationView::create();
    for property in [
        PROP_NAVIGATIONVIEW_COMPACTPANELENGTH,
        PROP_NAVIGATIONVIEW_OPENPANELENGTH,
        PROP_NAVIGATIONVIEW_COMPACTMODETHRESHOLDWIDTH,
        PROP_NAVIGATIONVIEW_EXPANDEDMODETHRESHOLDWIDTH,
    ] {
        nav.set_value(PropertyIndex(property), Value::F64(-0.05)).expect("set negative");
        assert_eq!(nav.get_value(PropertyIndex(property)), Value::F64(0.0));
    }
    assert_eq!(NavigationView::compact_pane_length(&nav), 0.0);
    assert_eq!(NavigationView::open_pane_length(&nav), 0.0);
    assert_eq!(NavigationView::compact_mode_threshold_width(&nav), 0.0);
    assert_eq!(NavigationView::expanded_mode_threshold_width(&nav), 0.0);
}

#[test]
fn when_menu_items_removed_while_selected_does_not_throw() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    NavigationView::set_is_back_button_visible(&nav, BACK_BUTTON_VISIBLE_COLLAPSED).expect("back");
    NavigationView::set_is_settings_visible(&nav, false).expect("settings");
    let sale = make_item("Sale");
    let separator = NavigationViewItemSeparator::create();
    let header = NavigationViewItemHeader::create();
    ContentControl::set_content(&header, Value::Str("Sales".into())).expect("header content");
    add_menu_item(&nav, &sale);
    add_menu_item(&nav, &separator);
    add_menu_item(&nav, &header);
    let _root = layout(&nav);
    let items = menu_items(&nav);
    assert_eq!(ItemCollection::size(&items), 3);

    for _ in 0..2 {
        let item = make_item("Page");
        NavigationViewItemBase::set_is_selected(&item, true);
        add_menu_item(&nav, &item);
        NavigationView::set_selected_item(&nav, Value::Object(item)).expect("SelectedItem");
    }
    assert_eq!(ItemCollection::size(&items), 5);

    let last_index = ItemCollection::size(&items) - 1;
    ItemCollection::remove_at(&items, last_index).expect("remove last");
    let remaining_index = ItemCollection::size(&items) - 1;
    let remaining = match ItemCollection::get_at(&items, remaining_index).expect("remaining") {
        Value::Object(object) => object,
        _ => panic!("a NavigationViewItem"),
    };
    NavigationView::set_selected_item(&nav, Value::Object(remaining.clone())).expect("SelectedItem");
    ItemCollection::remove_at(&items, remaining_index).expect("remove remaining");
    NavigationView::set_selected_item(&nav, Value::Object(sale.clone())).expect("SelectedItem");

    assert_eq!(ItemCollection::size(&items), 3);
    assert!(matches!(
        NavigationView::selected_item(&nav),
        Value::Object(object) if object.ptr_eq(&sale)
    ));
    assert!(NavigationViewItemBase::is_selected(&sale));
}

#[test]
fn when_pane_reopened_after_close_expanded_state_restored() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT_MINIMAL);
    NavigationView::set_is_back_button_visible(&nav, BACK_BUTTON_VISIBLE_COLLAPSED).expect("back");
    let child = make_item("Child");
    let parent = make_item("Parent");
    NavigationViewItem::menu_items(&parent)
        .map(|items| ItemCollection::append(&items, Value::Object(child.clone())))
        .expect("parent MenuItems");
    let leaf = make_item("Leaf");
    add_menu_item(&nav, &parent);
    add_menu_item(&nav, &leaf);
    let _root = layout(&nav);

    NavigationView::set_is_pane_open(&nav, true).expect("open");
    assert!(NavigationView::is_pane_open(&nav));
    NavigationViewItem::set_is_expanded(&parent, true).expect("IsExpanded");
    assert!(NavigationViewItem::is_expanded(&parent));
    NavigationView::set_is_pane_open(&nav, false).expect("close");
    NavigationView::set_is_pane_open(&nav, true).expect("reopen");
    assert!(NavigationViewItem::is_expanded(&parent), "expanded state survives a pane close/reopen");
}

#[test]
fn when_selection_changes_between_items_indicator_animation_does_not_throw() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    let item_a = make_item("Item A");
    let item_b = make_item("Item B");
    add_menu_item(&nav, &item_a);
    add_menu_item(&nav, &item_b);
    let _root = layout(&nav);

    NavigationView::set_selected_item(&nav, Value::Object(item_a)).expect("SelectedItem");
    NavigationView::set_selected_item(&nav, Value::Object(item_b.clone())).expect("SelectedItem");
    assert!(matches!(
        NavigationView::selected_item(&nav),
        Value::Object(object) if object.ptr_eq(&item_b)
    ));
    assert!(NavigationViewItemBase::is_selected(&item_b));
    assert_eq!(presenter_state(&item_b, "PointerStates"), Some("Selected".into()));
}

#[test]
fn when_is_back_button_visible_toggled() {
    reset_events();
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    NavigationView::set_is_back_button_visible(&nav, BACK_BUTTON_VISIBLE_COLLAPSED).expect("back");
    NavigationView::set_is_pane_toggle_button_visible(&nav, false).expect("toggle");
    subscribe(&nav);
    let item = make_item("Leaf");
    add_menu_item(&nav, &item);
    let root = layout(&nav);
    let settings = NavigationView::template_settings(&nav).expect("TemplateSettings");
    assert_eq!(NavigationViewTemplateSettings::back_button_visibility(&settings), 1);
    assert_eq_state(&nav, "BackButtonGroup", "BackButtonCollapsed");

    // The upstream handler shows the back button when a leaf item is invoked.
    click_item(&root, &item);
    NavigationView::set_is_back_button_visible(&nav, BACK_BUTTON_VISIBLE_VISIBLE).expect("back");
    assert_eq!(NavigationViewTemplateSettings::back_button_visibility(&settings), VISIBLE);
    assert_eq_state(&nav, "BackButtonGroup", "BackButtonVisible");
}

#[test]
fn when_split_view_compact_pane_length_changes_then_menu_item_follows() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    NavigationView::set_is_settings_visible(&nav, false).expect("settings");
    let item = make_item("Item");
    add_menu_item(&nav, &item);
    let _root = layout(&nav);
    NavigationView::set_compact_pane_length(&nav, 72.0).expect("CompactPaneLength");
    assert_eq!(NavigationViewItem::compact_pane_length(&item), 72.0);
}

#[test]
fn when_menu_item_removed_then_not_rooted_by_split_view() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    NavigationView::set_is_settings_visible(&nav, false).expect("settings");
    add_menu_item(&nav, &make_item("Kept"));
    let _root = layout(&nav);
    let items = menu_items(&nav);

    for kind in ["item", "header", "separator"] {
        let removed: Strong<DependencyObject> = match kind {
            "item" => make_item("Removed"),
            "header" => NavigationViewItemHeader::create(),
            _ => NavigationViewItemSeparator::create(),
        };
        let weak = removed.downgrade();
        ItemCollection::append(&items, Value::Object(removed.clone()));
        let filler = make_item("Filler");
        ItemCollection::append(&items, Value::Object(filler));
        assert!(weak.upgrade().is_some());
        ItemCollection::remove_at(&items, 1).expect("remove removed");
        ItemCollection::remove_at(&items, 1).expect("remove filler");
        drop(removed);
        assert!(
            weak.upgrade().is_none(),
            "a removed {kind} is not rooted by the NavigationView"
        );
    }
}

#[test]
fn navigation_view_item_presenter_settings_follow_compact_pane_length() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    NavigationView::set_compact_pane_length(&nav, 64.0).expect("CompactPaneLength");
    let item = make_item("Item");
    add_menu_item(&nav, &item);
    let _root = layout(&nav);
    let presenter = item_presenter(&item).expect("presenter");
    let settings = NavigationViewItemPresenter::template_settings(&presenter).expect("TemplateSettings");
    assert_eq!(NavigationViewItemPresenterTemplateSettings::icon_width(&settings), 64.0);
    assert_eq!(
        NavigationViewItemPresenterTemplateSettings::smaller_icon_width(&settings),
        56.0
    );
}

#[test]
fn navigation_view_item_pointer_states() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    let item = make_item("Item");
    add_menu_item(&nav, &item);
    let root = layout(&nav);
    assert_eq!(presenter_state(&item, "PointerStates"), Some("Normal".into()));
    let (x, y) = item_center(&item);
    send(&root, InputKind::PointerMove, x, y, false);
    assert_eq!(presenter_state(&item, "PointerStates"), Some("PointerOver".into()));
    send(&root, InputKind::PointerDown, x, y, true);
    assert_eq!(presenter_state(&item, "PointerStates"), Some("Pressed".into()));
    send(&root, InputKind::PointerUp, x, y, false);
    assert_eq!(
        presenter_state(&item, "PointerStates"),
        Some("PointerOverSelected".into()),
        "the mouse is still over the selected item"
    );
}

#[test]
fn navigation_view_item_header_and_separator_states() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    let header = NavigationViewItemHeader::create();
    let separator = NavigationViewItemSeparator::create();
    // Give them the Fluent templates' root grids.
    for (element, name) in [(&header, "NavigationViewItemHeaderRootGrid"), (&separator, "NavigationViewItemSeparatorRootGrid")] {
        let template = ControlTemplate::create_for_target(
            element.type_index(),
            TemplateFactory::new(header_or_separator_template),
        );
        let _ = name;
        Control::set_template(element, Some(&template)).expect("template");
    }
    add_menu_item(&nav, &header);
    add_menu_item(&nav, &separator);
    let _root = layout(&nav);
    assert_eq!(
        item_state(&header, "PaneStates"),
        Some("HeaderTextVisible".into()),
        "an expanded left pane shows the header text"
    );
    assert_eq!(item_state(&header, "DisplayModeStates"), Some("LeftMode".into()));
    assert_eq!(
        item_state(&separator, "NavigationSeparatorLineStates"),
        Some("HorizontalLine".into())
    );
    NavigationViewItemBase::set_position(&separator, POSITION_TOP_PRIMARY);
    assert_eq!(
        item_state(&separator, "NavigationSeparatorLineStates"),
        Some("VerticalLine".into())
    );
}

fn header_or_separator_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    let pane = VisualStateGroup::create_named("PaneStates");
    add_states(&pane, &["HeaderTextVisible", "HeaderTextCollapsed"]);
    let display = VisualStateGroup::create_named("DisplayModeStates");
    add_states(&display, &["LeftMode", "TopMode"]);
    let line = VisualStateGroup::create_named("NavigationSeparatorLineStates");
    add_states(&line, &["HorizontalLine", "HorizontalLineCompact", "VerticalLine"]);
    VisualStateManager::set_visual_state_groups(&root, &[pane, display, line]).expect("groups");
    cx.register_name("NavigationViewItemHeaderRootGrid", &root).expect("header root");
    cx.register_name("NavigationViewItemSeparatorRootGrid", &root).expect("separator root");
    root
}

#[test]
fn auto_pane_display_mode_follows_width_thresholds() {
    let nav = make_nav(PANE_DISPLAY_MODE_AUTO);
    NavigationView::set_is_back_button_visible(&nav, BACK_BUTTON_VISIBLE_COLLAPSED).expect("back");
    let root = support::TestRoot::new(SizeF { width: 1200.0, height: 500.0 }, 1.0);
    root.set_content(&nav);
    support::set_f64(&nav, PROP_FRAMEWORKELEMENT_WIDTH, 1200.0);
    support::set_f64(&nav, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
    relayout(&root);
    assert_eq!(NavigationView::display_mode(&nav), DISPLAY_MODE_EXPANDED);

    support::set_f64(&nav, PROP_FRAMEWORKELEMENT_WIDTH, 800.0);
    relayout(&root);
    assert_eq!(NavigationView::display_mode(&nav), DISPLAY_MODE_COMPACT);

    support::set_f64(&nav, PROP_FRAMEWORKELEMENT_WIDTH, 500.0);
    relayout(&root);
    assert_eq!(NavigationView::display_mode(&nav), DISPLAY_MODE_MINIMAL);
    assert!(!NavigationView::is_pane_open(&nav), "Minimal closes the pane");
}

#[test]
fn presenter_updates_content_left_indentation_from_depth() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    let item = make_item("Nested");
    add_menu_item(&nav, &item);
    let _root = layout(&nav);
    let presenter = item_presenter(&item).expect("presenter");
    let content_grid = Control::get_template_child(&presenter, "PresenterContentRootGrid")
        .expect("PresenterContentRootGrid");
    NavigationViewItemBase::set_depth(&item, 2);
    match content_grid.get_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_MARGIN)) {
        Value::Struct(uno_props::StructValue::Thickness(thickness)) => {
            assert_eq!(thickness.left, 32.0, "Depth 2 indents the content grid by 2 * 16");
        }
        other => panic!("expected a Thickness margin, got {other:?}"),
    }
}

#[test]
fn back_button_visibility_follows_display_mode_and_pane_state() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT_MINIMAL);
    NavigationView::set_is_back_button_visible(&nav, BACK_BUTTON_VISIBLE_VISIBLE).expect("back");
    let _root = layout(&nav);
    let settings = NavigationView::template_settings(&nav).expect("TemplateSettings");
    assert!(!NavigationView::is_pane_open(&nav));
    assert_eq!(
        NavigationViewTemplateSettings::back_button_visibility(&settings),
        VISIBLE,
        "a closed minimal pane shows the back button"
    );
    NavigationView::set_is_pane_open(&nav, true).expect("open");
    assert_eq!(
        NavigationViewTemplateSettings::back_button_visibility(&settings),
        1,
        "an open minimal pane shows the close button instead of the back button"
    );
    NavigationView::set_is_pane_open(&nav, false).expect("close");
    assert_eq!(NavigationViewTemplateSettings::back_button_visibility(&settings), VISIBLE);
}

fn assert_eq_state(control: &DependencyObject, group: &str, expected: &str) {
    assert_eq!(current_state(control, group).as_deref(), Some(expected), "{group} state");
}

fn assert_eq_str(actual: Value, expected: &str, message: &str) {
    match actual {
        Value::Str(text) => assert_eq!(text.as_ref(), expected, "{message}"),
        other => panic!("{message}: expected string, got {other:?}"),
    }
}
