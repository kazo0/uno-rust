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
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.uno.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs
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
    PANE_DISPLAY_MODE_LEFT_COMPACT, PANE_DISPLAY_MODE_LEFT_MINIMAL, PANE_DISPLAY_MODE_TOP,
    POSITION_TOP_OVERFLOW, POSITION_TOP_PRIMARY, VISIBLE,
};
use uno_element::{
    Button, ButtonBase, ContentControl, ContentPresenter, Control, ControlTemplate, EventIndex,
    FocusState, Grid, ItemCollection, MenuFlyout, MenuFlyoutItem, RoutedEventArgs, RowDefinition,
    RowDefinitionCollection, StackPanel,
    TemplateContext, TemplateFactory, TextBlock, UIElement, VisualState, VisualStateGroup,
    VisualStateManager, activate, window_input,
};
use uno_element::repeater::{ItemsRepeater, StackLayout};
use uno_element::layout_controls::{SplitView, SplitViewDisplayMode};
use uno_element::automation::uia_pattern_provider::{
    self, PATTERN_EXPAND_COLLAPSE, PATTERN_INVOKE, PATTERN_SELECTION, PATTERN_SELECTION_ITEM,
};
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::navigation::{NavigationViewAutomationPeer, NavigationViewItemAutomationPeer};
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
    PROP_NAVIGATIONVIEW_ISPANEVISIBLE, PROP_NAVIGATIONVIEW_OPENPANELENGTH, PROP_PANEL_BACKGROUND,
    TYPE_NAVIGATIONVIEW, TYPE_NAVIGATIONVIEWAUTOMATIONPEER, TYPE_NAVIGATIONVIEWITEM,
    TYPE_NAVIGATIONVIEWITEMAUTOMATIONPEER, TYPE_NAVIGATIONVIEWITEMPRESENTER,
};
use uno_meta::tables::{PROP_BUTTON_FLYOUT, PROP_STACKPANEL_ORIENTATION, PROP_UIELEMENT_ISTABSTOP};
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
    // `RootSplitView`: NavigationView drives its DisplayMode (`UpdateVisualStateForDisplayModeGroup`)
    // and reads it back for the pane overlay state (`UpdatePaneOverlayGroup`).
    let split_view = SplitView::create();
    support::set_f64(&split_view, PROP_FRAMEWORKELEMENT_HEIGHT, 0.0);
    split_view.set_value(PropertyIndex(PROP_UIELEMENT_ISTABSTOP), Value::Bool(false)).expect("IsTabStop");
    add("RootSplitView", &split_view);

    let menu_host = ItemsRepeater::create();
    support::set_f64(&menu_host, PROP_FRAMEWORKELEMENT_WIDTH, 400.0);
    support::set_f64(&menu_host, PROP_FRAMEWORKELEMENT_HEIGHT, 240.0);
    add("MenuItemsHost", &menu_host);
    let footer_host = ItemsRepeater::create();
    support::set_f64(&footer_host, PROP_FRAMEWORKELEMENT_WIDTH, 400.0);
    support::set_f64(&footer_host, PROP_FRAMEWORKELEMENT_HEIGHT, 120.0);
    add("FooterMenuItemsHost", &footer_host);

    // Top pane parts (the Fluent template's TopNavArea subtree): a horizontal menu repeater,
    // the overflow button and the top footer repeater.
    // They are side by side in `TopNavGrid`, whose width NavigationView measures.
    let top_grid = Grid::create();
    add("TopNavGrid", &top_grid);
    let top_row = StackPanel::create();
    top_row.set_value(PropertyIndex(PROP_STACKPANEL_ORIENTATION), Value::Enum(1)).expect("Horizontal");
    support::append_child(&top_grid, &top_row);
    let mut add = |name: &str, element: &Strong<DependencyObject>| {
        cx.register_name(name, element).expect(name);
        support::append_child(&top_row, element);
    };
    let top_menu_host = ItemsRepeater::create();
    let horizontal = StackLayout::create();
    StackLayout::set_orientation(&horizontal, 1).expect("horizontal StackLayout");
    ItemsRepeater::set_layout(&top_menu_host, Some(&horizontal)).expect("top layout");
    support::set_f64(&top_menu_host, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    add("TopNavMenuItemsHost", &top_menu_host);
    let overflow_button = Button::create();
    support::set_f64(&overflow_button, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    support::set_f64(&overflow_button, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    add("TopNavOverflowButton", &overflow_button);
    let top_footer_host = ItemsRepeater::create();
    let horizontal_footer = StackLayout::create();
    StackLayout::set_orientation(&horizontal_footer, 1).expect("horizontal StackLayout");
    ItemsRepeater::set_layout(&top_footer_host, Some(&horizontal_footer)).expect("top footer layout");
    add("TopFooterMenuItemsHost", &top_footer_host);

    let mut add = |name: &str, element: &Strong<DependencyObject>| {
        cx.register_name(name, element).expect(name);
        support::append_child(&root, element);
    };
    for name in [
        "HeaderContent",
        "PaneHeaderContentBorder",
        "PaneCustomContentBorder",
        "FooterContentBorder",
        "PaneHeaderOnTopPane",
        "PaneCustomContentOnTopPane",
        "PaneFooterOnTopPane",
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
    // `IsTabStop="false"`, as the Fluent NavigationViewItem template's presenter.
    presenter.set_value(PropertyIndex(PROP_UIELEMENT_ISTABSTOP), Value::Bool(false)).expect("IsTabStop");
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_NAVIGATIONVIEWITEMPRESENTER),
        TemplateFactory::new(presenter_template),
    );
    Control::set_template(&presenter, Some(&template)).expect("presenter template");
    cx.register_name("NavigationViewItemPresenter", &presenter).expect("presenter");
    support::append_child(&root, &presenter);
    let children_host = ItemsRepeater::create();
    support::set_visibility(&children_host, false);
    cx.register_name("NavigationViewItemMenuItemsHost", &children_host).expect("children host");
    support::append_child(&root, &children_host);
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
    send_at(root, kind, x, y, pressed, TS);
}

fn send_at(root: &support::TestRoot, kind: InputKind, x: f64, y: f64, pressed: bool, time: u64) {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if pressed {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    let event: InputEvent<'static> =
        support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, time).with_flags(flags);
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

fn split_view_mode(nav: &DependencyObject) -> SplitViewDisplayMode {
    SplitView::display_mode(&part(nav, "RootSplitView").expect("RootSplitView"))
}

/// A live 1200x500 root with `nav` as its content, pumped as the hosts do before a frame.
fn pumped_root(nav: &Strong<DependencyObject>) -> support::TestRoot {
    let root = support::TestRoot::new(SizeF { width: 1200.0, height: 500.0 }, 1.0);
    root.set_content(nav);
    root.pump();
    root
}

fn frame(root: &support::TestRoot) {
    uno_element::prepare_frame(&root.content_root(), 0).expect("frame");
}

/// Every update that comes from `OnApplyTemplate` is deferred to `OnLoaded`
/// (NavigationView.cpp:2672-2682, 4234-4239), which runs after the template is applied.
#[test]
fn split_view_display_mode_is_set_by_the_first_frame() {
    // Auto at 1200 is Expanded (:1433-1437), so CompactInline (:2649-2652).
    let nav = make_nav(PANE_DISPLAY_MODE_AUTO);
    let root = pumped_root(&nav);
    frame(&root);
    assert_eq!(split_view_mode(&nav), SplitViewDisplayMode::CompactInline);

    // A hidden pane is CompactOverlay (:2655-2659). `UpdateAdaptiveLayout` returns at once in top
    // mode (:1414-1418), so SizeChanged sets nothing and only `OnLoaded` does.
    let nav = make_nav(PANE_DISPLAY_MODE_TOP);
    nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_ISPANEVISIBLE), Value::Bool(false)).expect("IsPaneVisible");
    let root = pumped_root(&nav);
    frame(&root);
    assert_eq!(split_view_mode(&nav), SplitViewDisplayMode::CompactOverlay);
}

/// `OnLoaded` runs while the control has no template. When it is shown, its first arrange raises
/// SizeChanged, and `OnSizeChanged` -> `UpdateAdaptiveLayout` -> `SetDisplayMode` updates the
/// group even when the mode is unchanged (NavigationView.cpp:1385-1389, 2564-2569).
#[test]
fn split_view_display_mode_is_set_when_a_collapsed_navigation_view_is_shown() {
    let nav = make_nav(PANE_DISPLAY_MODE_AUTO);
    support::set_visibility(&nav, false);
    let root = pumped_root(&nav);
    frame(&root);
    assert!(part(&nav, "RootSplitView").is_none(), "no template while collapsed");

    support::set_visibility(&nav, true);
    frame(&root);
    assert_eq!(split_view_mode(&nav), SplitViewDisplayMode::CompactInline);

    // In top mode `UpdateAdaptiveLayout` returns at once (:1414-1418), so the update deferred by
    // `OnApplyTemplate` waits for the next Loaded and the SplitView keeps its default mode.
    let nav = make_nav(PANE_DISPLAY_MODE_TOP);
    nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_ISPANEVISIBLE), Value::Bool(false)).expect("IsPaneVisible");
    support::set_visibility(&nav, false);
    let root = pumped_root(&nav);
    frame(&root);
    support::set_visibility(&nav, true);
    frame(&root);
    assert_eq!(split_view_mode(&nav), SplitViewDisplayMode::Overlay);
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

/// An old template: no back button, no TopNavGrid, a pane grid of two rows, and parts of the wrong
/// type under the names of the definitions.
fn old_nav_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = StackPanel::create();
    let mut add = |name: &str, element: Strong<DependencyObject>| {
        cx.register_name(name, &element).expect(name);
        support::append_child(&root, &element);
    };
    add("TogglePaneButton", Button::create());
    let pane = Grid::create();
    for _ in 0..2 {
        RowDefinitionCollection::append(&Grid::row_definitions(&pane), Value::Object(RowDefinition::create())).expect("row");
    }
    add("PaneContentGrid", pane);
    add("PaneHeaderToggleButtonColumn", Button::create());
    add("PaneHeaderContentBorderRow", Button::create());
    root
}

/// `UpdateBackAndCloseButtonsVisibility` (NavigationView.cpp:4622-4650): without a back button the
/// row holds the toggle button. A grid with one row, a part of another type and a button without
/// a `Width` are left alone.
#[test]
fn pane_button_layout_accepts_templates_without_the_parts() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_NAVIGATIONVIEW), TemplateFactory::new(old_nav_template));
    Control::set_template(&nav, Some(&template)).expect("template");
    let _root = layout(&nav);
    let rows = Grid::row_definitions(&part(&nav, "PaneContentGrid").expect("PaneContentGrid"));
    let row = RowDefinitionCollection::get(&rows, 1).expect("row 1");
    assert_eq!(RowDefinition::height(&row).value, 56.0);

    RowDefinitionCollection::remove_at(&rows, 1).expect("one row");
    let first = RowDefinitionCollection::get(&rows, 0).expect("row 0");
    let height = RowDefinition::height(&first);
    for open in [false, true] {
        NavigationView::set_is_pane_open(&nav, open).expect("IsPaneOpen");
    }
    assert_eq!(RowDefinition::height(&first), height);

    // The buttons of this template have no `Width`.
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT_MINIMAL);
    let _root = layout(&nav);
    NavigationView::set_is_pane_open(&nav, true).expect("IsPaneOpen");
    assert!(NavigationView::is_pane_open(&nav));
}

// ---- top pane mode and overflow ----

fn make_top_item(content: &str, width: f64) -> Strong<DependencyObject> {
    let item = make_item(content);
    support::set_f64(&item, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    item
}

fn layout_width(nav: &Strong<DependencyObject>, width: f64) -> support::TestRoot {
    let root = support::TestRoot::new(SizeF { width: 1200.0, height: 500.0 }, 1.0);
    support::set_f64(nav, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(nav, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
    root.set_content(nav);
    root.layout().expect("layout");
    root
}

fn resize(nav: &Strong<DependencyObject>, root: &support::TestRoot, width: f64) {
    support::set_f64(nav, PROP_FRAMEWORKELEMENT_WIDTH, width);
    root.layout().expect("layout");
}

fn overflow_flyout(nav: &DependencyObject) -> Strong<DependencyObject> {
    let button = part(nav, "TopNavOverflowButton").expect("TopNavOverflowButton");
    match button.get_value(PropertyIndex(PROP_BUTTON_FLYOUT)) {
        Value::Object(flyout) => flyout,
        other => panic!("TopNavOverflowButton.Flyout: expected a flyout, got {other:?}"),
    }
}

fn flyout_item_texts(flyout: &DependencyObject) -> Vec<String> {
    let items = MenuFlyout::items(flyout);
    (0..ItemCollection::size(&items))
        .filter_map(|index| match ItemCollection::get_at(&items, index) {
            Ok(Value::Object(item)) => Some(MenuFlyoutItem::text(&item)),
            _ => None,
        })
        .collect()
}

#[test]
fn top_mode_uses_top_pane_and_hides_the_toggle_button() {
    let nav = make_nav(PANE_DISPLAY_MODE_TOP);
    let first = make_top_item("First", 100.0);
    add_menu_item(&nav, &first);
    let _root = layout_width(&nav, 400.0);
    assert_eq!(NavigationView::display_mode(&nav), DISPLAY_MODE_MINIMAL);
    assert!(!NavigationView::is_pane_open(&nav), "top mode has no open left pane");
    assert_eq_state(&nav, "DisplayModeGroup", "TopNavigationMinimal");
    let settings = NavigationView::template_settings(&nav).expect("TemplateSettings");
    assert_eq!(NavigationViewTemplateSettings::top_pane_visibility(&settings), VISIBLE);
    assert_eq!(NavigationViewTemplateSettings::left_pane_visibility(&settings), 1);
    assert_eq!(
        NavigationViewTemplateSettings::pane_toggle_button_visibility(&settings),
        1,
        "the pane toggle button is hidden in top mode"
    );
    let top_host = part(&nav, "TopNavMenuItemsHost").expect("TopNavMenuItemsHost");
    let realized = ItemsRepeater::try_get_element(&top_host, 0).expect("top item realized");
    assert!(realized.ptr_eq(&first));
    assert_eq!(NavigationViewItemBase::position(&first), POSITION_TOP_PRIMARY);
    assert_eq!(
        item_state(&first, "ItemOnNavigationViewListPositionStates"),
        Some("OnTopNavigationPrimary".into())
    );
    let left_host = part(&nav, "MenuItemsHost").expect("MenuItemsHost");
    assert!(
        ItemsRepeater::try_get_element(&left_host, 0).is_none(),
        "the left pane repeater is empty in top mode"
    );
}

#[test]
fn top_mode_lays_out_menu_items_horizontally() {
    let nav = make_nav(PANE_DISPLAY_MODE_TOP);
    NavigationView::set_is_settings_visible(&nav, false).expect("settings");
    let a = make_top_item("A", 100.0);
    let b = make_top_item("B", 100.0);
    let c = make_top_item("C", 100.0);
    add_menu_item(&nav, &a);
    add_menu_item(&nav, &b);
    add_menu_item(&nav, &c);
    let _root = layout_width(&nav, 800.0);
    let oa = UIElement::layout_offset(&a);
    let ob = UIElement::layout_offset(&b);
    let oc = UIElement::layout_offset(&c);
    assert!(oa.x < ob.x && ob.x < oc.x, "items advance along X: {oa:?} {ob:?} {oc:?}");
    assert_eq!(oa.y, ob.y, "items share the top bar row");
    assert_eq!(ob.y, oc.y, "items share the top bar row");
}

#[test]
fn top_mode_selects_and_invokes_items() {
    reset_events();
    let nav = make_nav(PANE_DISPLAY_MODE_TOP);
    subscribe(&nav);
    let first = make_top_item("First", 100.0);
    let second = make_top_item("Second", 100.0);
    add_menu_item(&nav, &first);
    add_menu_item(&nav, &second);
    let root = layout_width(&nav, 800.0);
    click_item(&root, &second);
    assert_eq!(INVOKED.with(Cell::get), 1);
    assert_eq!(SELECTION_COUNT.with(Cell::get), 1);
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
fn top_mode_overflow_moves_items_into_a_menu_flyout_and_recomputes_on_resize() {
    let nav = make_nav(PANE_DISPLAY_MODE_TOP);
    NavigationView::set_is_settings_visible(&nav, false).expect("settings");
    let mut items = Vec::new();
    for index in 0..10 {
        let item = make_top_item(&format!("Item {index}"), 50.0);
        add_menu_item(&nav, &item);
        items.push(item);
    }
    let root = layout_width(&nav, 800.0);
    let settings = NavigationView::template_settings(&nav).expect("TemplateSettings");
    assert_eq!(NavigationViewTemplateSettings::overflow_button_visibility(&settings), 1);
    let flyout = overflow_flyout(&nav);
    assert!(MenuFlyout::is_menu_flyout(&flyout));
    assert_eq!(flyout_item_texts(&flyout).len(), 0, "no overflow items while all fit");
    assert!(items.iter().all(|item| NavigationViewItemBase::position(item) == POSITION_TOP_PRIMARY));

    resize(&nav, &root, 350.0);
    assert_eq!(NavigationViewTemplateSettings::overflow_button_visibility(&settings), VISIBLE);
    let texts = flyout_item_texts(&flyout);
    assert!(!texts.is_empty(), "narrowing moves trailing items to overflow");
    assert_eq!(
        texts,
        vec!["Item 6".to_string(), "Item 7".to_string(), "Item 8".to_string(), "Item 9".to_string()],
        "the trailing items that do not fit in 350 - 40 overflow"
    );
    assert!(items.iter().any(|item| NavigationViewItemBase::position(item) == POSITION_TOP_OVERFLOW));
    assert!(items.iter().any(|item| NavigationViewItemBase::position(item) == POSITION_TOP_PRIMARY));
    let flyout_items = MenuFlyout::items(&flyout);
    for index in 0..ItemCollection::size(&flyout_items) {
        let Ok(Value::Object(entry)) = ItemCollection::get_at(&flyout_items, index) else {
            panic!("flyout entry {index}");
        };
        assert!(MenuFlyoutItem::is_menu_flyout_item(&entry), "overflow entries are MenuFlyoutItems");
    }

    resize(&nav, &root, 800.0);
    assert_eq!(NavigationViewTemplateSettings::overflow_button_visibility(&settings), 1);
    assert_eq!(flyout_item_texts(&flyout).len(), 0, "overflow clears when the items fit again");
    assert!(items.iter().all(|item| NavigationViewItemBase::position(item) == POSITION_TOP_PRIMARY));
}

#[test]
fn top_mode_overflow_menu_item_invokes_the_original_item() {
    reset_events();
    let nav = make_nav(PANE_DISPLAY_MODE_TOP);
    subscribe(&nav);
    NavigationView::set_is_settings_visible(&nav, false).expect("settings");
    let mut items = Vec::new();
    for index in 0..10 {
        let item = make_top_item(&format!("Item {index}"), 50.0);
        add_menu_item(&nav, &item);
        items.push(item);
    }
    let root = layout_width(&nav, 800.0);
    resize(&nav, &root, 350.0);
    let flyout = overflow_flyout(&nav);
    let flyout_items = MenuFlyout::items(&flyout);
    let last = ItemCollection::size(&flyout_items) - 1;
    let menu_item = match ItemCollection::get_at(&flyout_items, last).expect("last overflow entry") {
        Value::Object(item) => item,
        other => panic!("expected a MenuFlyoutItem, got {other:?}"),
    };
    assert_eq!(MenuFlyoutItem::text(&menu_item), "Item 9");
    MenuFlyoutItem::invoke(&menu_item);
    assert_eq!(INVOKED.with(Cell::get), 1);
    assert_eq!(
        INVOKED_CONTENT.with(|value| value.borrow().clone()),
        Some("Item 9".to_string())
    );
    assert!(NavigationViewItemBase::is_selected(&items[9]));
}

// ---- automation peers, keyboard and focus ----

const VK_ENTER: u32 = 13;
const VK_SPACE: u32 = 32;
const VK_END: u32 = 35;
const VK_HOME: u32 = 36;
const VK_LEFT: u32 = 37;
const VK_UP: u32 = 38;
const VK_RIGHT: u32 = 39;
const VK_DOWN: u32 = 40;

fn press_key(root: &support::TestRoot, vk: u32) {
    for kind in [InputKind::KeyDown, InputKind::KeyUp] {
        let event = InputEvent::new(kind, TS).with_key(vk, 0, 1);
        window_input(&root.content_root(), &event).expect("valid key event");
    }
}

fn peer_of(element: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    FrameworkElementAutomationPeer::create_peer_for_element(element)
        .expect("the element creates an automation peer")
}

fn is_focused(element: &DependencyObject) -> bool {
    UIElement::focus_state(element) != FocusState::Unfocused
}

#[test]
fn navigation_view_peer_reports_selection_and_selected_container() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    let first = make_item("First");
    let second = make_item("Second");
    add_menu_item(&nav, &first);
    add_menu_item(&nav, &second);
    let _root = layout(&nav);

    let peer = peer_of(&nav);
    assert_eq!(peer.type_index(), TypeIndex(TYPE_NAVIGATIONVIEWAUTOMATIONPEER));
    assert_eq!(
        NavigationViewAutomationPeer::create(&nav).type_index(),
        TypeIndex(TYPE_NAVIGATIONVIEWAUTOMATIONPEER)
    );
    assert!(AutomationPeer::get_pattern(&peer, PATTERN_SELECTION).expect("pattern").is_some());
    assert!(AutomationPeer::get_pattern(&peer, PATTERN_INVOKE).expect("pattern").is_none());
    assert!(!uia_pattern_provider::selection::can_select_multiple(&peer).expect("CanSelectMultiple"));
    assert!(!uia_pattern_provider::selection::is_selection_required(&peer).expect("IsSelectionRequired"));
    assert!(uia_pattern_provider::selection::get_selection(&peer).expect("GetSelection").is_empty());

    NavigationView::set_selected_item(&nav, Value::Object(second.clone())).expect("SelectedItem");
    let selection = uia_pattern_provider::selection::get_selection(&peer).expect("GetSelection");
    assert_eq!(selection.len(), 1);
    assert_eq!(
        AutomationPeer::get_class_name(&selection[0]).expect("class name"),
        "NavigationViewItem"
    );
    assert!(
        selection[0].ptr_eq(&peer_of(&second)),
        "GetSelection returns the selected item's peer"
    );
}

#[test]
fn navigation_view_item_peer_reports_selection_item_expand_collapse_and_invoke() {
    reset_events();
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    subscribe(&nav);
    let first = make_item("First");
    let parent = make_item("Parent");
    let child = make_item("Child");
    NavigationViewItem::menu_items(&parent)
        .map(|items| ItemCollection::append(&items, Value::Object(child.clone())))
        .expect("parent MenuItems");
    add_menu_item(&nav, &first);
    add_menu_item(&nav, &parent);
    let _root = layout(&nav);

    let peer = peer_of(&first);
    assert_eq!(peer.type_index(), TypeIndex(TYPE_NAVIGATIONVIEWITEMAUTOMATIONPEER));
    assert_eq!(
        NavigationViewItemAutomationPeer::create(&first).type_index(),
        TypeIndex(TYPE_NAVIGATIONVIEWITEMAUTOMATIONPEER)
    );
    assert_eq!(AutomationPeer::get_class_name(&peer).expect("class name"), "NavigationViewItem");
    assert_eq!(AutomationPeer::get_name(&peer).expect("name"), "First");
    assert_eq!(
        AutomationPeer::get_automation_control_type(&peer).expect("control type"),
        7,
        "ListItem in the left pane"
    );
    assert_eq!(AutomationPeer::get_level(&peer).expect("level"), 1);
    assert_eq!(AutomationPeer::get_position_in_set(&peer).expect("position"), 1);
    assert_eq!(AutomationPeer::get_size_of_set(&peer).expect("size"), 2);

    assert!(
        AutomationPeer::get_pattern(&peer, PATTERN_SELECTION_ITEM).expect("pattern").is_some()
    );
    assert!(AutomationPeer::get_pattern(&peer, PATTERN_INVOKE).expect("pattern").is_some());
    assert!(
        AutomationPeer::get_pattern(&peer, PATTERN_EXPAND_COLLAPSE).expect("pattern").is_none(),
        "a leaf item has no ExpandCollapse pattern"
    );

    let parent_peer = peer_of(&parent);
    assert!(
        AutomationPeer::get_pattern(&parent_peer, PATTERN_EXPAND_COLLAPSE)
            .expect("pattern")
            .is_some(),
        "an item with children reports ExpandCollapse"
    );
    NavigationViewItemBase::set_depth(&child, 1);
    assert_eq!(AutomationPeer::get_level(&peer_of(&child)).expect("child level"), 2);
    assert_eq!(
        uia_pattern_provider::expand_collapse::expand_collapse_state(&parent_peer).expect("state"),
        0
    );
    uia_pattern_provider::expand_collapse::expand(&parent_peer).expect("Expand");
    assert!(NavigationViewItem::is_expanded(&parent));
    assert_eq!(
        uia_pattern_provider::expand_collapse::expand_collapse_state(&parent_peer).expect("state"),
        1
    );
    uia_pattern_provider::expand_collapse::collapse(&parent_peer).expect("Collapse");
    assert!(!NavigationViewItem::is_expanded(&parent));

    // SelectionItem: Select invokes and selects; IsSelected and SelectionContainer follow.
    assert!(!uia_pattern_provider::selection_item::is_selected(&peer).expect("IsSelected"));
    let container = uia_pattern_provider::selection_item::selection_container(&peer)
        .expect("SelectionContainer")
        .expect("the NavigationView peer");
    assert!(container.ptr_eq(&peer_of(&nav)));
    uia_pattern_provider::selection_item::select(&peer).expect("Select");
    assert!(NavigationViewItemBase::is_selected(&first));
    assert!(uia_pattern_provider::selection_item::is_selected(&peer).expect("IsSelected"));
    assert_eq!(INVOKED.with(Cell::get), 1);
    uia_pattern_provider::selection_item::remove_from_selection(&peer).expect("RemoveFromSelection");
    assert!(!NavigationViewItemBase::is_selected(&first));

    // Invoke pattern invokes the item.
    uia_pattern_provider::invoke::invoke(&peer).expect("Invoke");
    assert_eq!(INVOKED.with(Cell::get), 2);
    assert!(NavigationViewItemBase::is_selected(&first));
}

#[test]
fn navigation_view_item_peer_control_type_is_tab_item_in_top_mode() {
    let nav = make_nav(PANE_DISPLAY_MODE_TOP);
    let item = make_top_item("Tab", 100.0);
    add_menu_item(&nav, &item);
    let _root = layout_width(&nav, 800.0);
    assert_eq!(NavigationViewItemBase::position(&item), POSITION_TOP_PRIMARY);
    let peer = peer_of(&item);
    assert_eq!(
        AutomationPeer::get_automation_control_type(&peer).expect("control type"),
        19,
        "TabItem in top mode"
    );
}

#[test]
fn navigation_view_item_keyboard_traverses_and_invokes_in_left_mode() {
    reset_events();
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    subscribe(&nav);
    let first = make_item("First");
    let second = make_item("Second");
    let third = make_item("Third");
    add_menu_item(&nav, &first);
    add_menu_item(&nav, &second);
    add_menu_item(&nav, &third);
    let root = layout(&nav);

    assert!(UIElement::focus(&first, FocusState::Programmatic));
    press_key(&root, VK_DOWN);
    assert!(is_focused(&second), "Down moves focus to the next item");
    press_key(&root, VK_DOWN);
    assert!(is_focused(&third));
    press_key(&root, VK_UP);
    assert!(is_focused(&second), "Up moves focus to the previous item");
    press_key(&root, VK_HOME);
    assert!(is_focused(&first), "Home moves focus to the first item");
    press_key(&root, VK_END);
    assert!(is_focused(&third), "End moves focus to the last item");

    press_key(&root, VK_ENTER);
    assert_eq!(INVOKED.with(Cell::get), 1, "Enter invokes the focused item");
    assert_eq!(
        INVOKED_CONTENT.with(|value| value.borrow().clone()),
        Some("Third".to_string())
    );
    assert!(NavigationViewItemBase::is_selected(&third));

    assert!(UIElement::focus(&first, FocusState::Programmatic));
    press_key(&root, VK_SPACE);
    assert_eq!(INVOKED.with(Cell::get), 2, "Space invokes the focused item");
    assert!(NavigationViewItemBase::is_selected(&first));
}

#[test]
fn navigation_view_item_keyboard_traverses_left_right_in_top_mode() {
    let nav = make_nav_top_with_three_items();
    let root = layout_width(&nav.0, 800.0);
    let items = &nav.1;
    assert!(UIElement::focus(&items[0], FocusState::Programmatic));
    press_key(&root, VK_RIGHT);
    assert!(is_focused(&items[1]), "Right moves to the next top item");
    press_key(&root, VK_RIGHT);
    assert!(is_focused(&items[2]));
    press_key(&root, VK_LEFT);
    assert!(is_focused(&items[1]), "Left moves to the previous top item");
    press_key(&root, VK_HOME);
    assert!(is_focused(&items[0]));
    press_key(&root, VK_END);
    assert!(is_focused(&items[2]));
}

fn make_nav_top_with_three_items() -> (Strong<DependencyObject>, Vec<Strong<DependencyObject>>) {
    let nav = make_nav(PANE_DISPLAY_MODE_TOP);
    NavigationView::set_is_settings_visible(&nav, false).expect("settings");
    let items = ["A", "B", "C"]
        .iter()
        .map(|content| {
            let item = make_top_item(content, 100.0);
            add_menu_item(&nav, &item);
            item
        })
        .collect();
    (nav, items)
}

#[test]
fn selection_follows_focus_selects_the_focused_item() {
    reset_events();
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    subscribe(&nav);
    NavigationView::set_selection_follows_focus(&nav, 1).expect("SelectionFollowsFocus");
    let first = make_item("First");
    let second = make_item("Second");
    let toggle = make_item("Toggle");
    NavigationViewItem::set_selects_on_invoked(&toggle, false).expect("SelectsOnInvoked");
    add_menu_item(&nav, &first);
    add_menu_item(&nav, &second);
    add_menu_item(&nav, &toggle);
    let _root = layout(&nav);

    assert!(UIElement::focus(&second, FocusState::Programmatic));
    support::drain_posted_work();
    assert_eq!(INVOKED.with(Cell::get), 1, "focusing invokes the item");
    assert!(NavigationViewItemBase::is_selected(&second));
    assert!(matches!(
        NavigationView::selected_item(&nav),
        Value::Object(object) if object.ptr_eq(&second)
    ));
    assert!(NavigationViewTemplateSettings::single_selection_follows_focus(
        &NavigationView::template_settings(&nav).expect("TemplateSettings")
    ));

    // A SelectsOnInvoked=false item takes focus without changing selection.
    assert!(UIElement::focus(&toggle, FocusState::Programmatic));
    support::drain_posted_work();
    assert!(!NavigationViewItemBase::is_selected(&toggle));
    assert!(NavigationViewItemBase::is_selected(&second));
}

#[test]
fn selection_follows_focus_disabled_does_not_select_on_focus() {
    reset_events();
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    subscribe(&nav);
    let first = make_item("First");
    let second = make_item("Second");
    add_menu_item(&nav, &first);
    add_menu_item(&nav, &second);
    let _root = layout(&nav);
    assert!(UIElement::focus(&second, FocusState::Programmatic));
    assert_eq!(INVOKED.with(Cell::get), 0);
    assert!(!NavigationViewItemBase::is_selected(&second));
}

#[test]
fn closing_the_pane_restores_focus_to_the_pane_toggle_button() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT_MINIMAL);
    NavigationView::set_is_back_button_visible(&nav, BACK_BUTTON_VISIBLE_COLLAPSED).expect("back");
    let item = make_item("Item");
    add_menu_item(&nav, &item);
    let _root = layout(&nav);
    NavigationView::set_is_pane_open(&nav, true).expect("open pane");
    assert!(UIElement::focus(&item, FocusState::Programmatic));
    support::drain_posted_work();
    assert!(is_focused(&item));
    NavigationView::set_is_pane_open(&nav, false).expect("close pane");
    let toggle = part(&nav, "TogglePaneButton").expect("TogglePaneButton");
    assert!(
        is_focused(&toggle),
        "focus moves to the pane toggle button when the pane closes"
    );
}

// ---- remaining ported Given_NavigationView.uno rows ----

thread_local! {
    static TAPPED_TAGS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

const TAP_TAGS: [&str; 3] = ["settings", "profile", "manageAccount"];

extern "C" fn on_item_tapped(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let index = ctx.addr();
    let tag = TAP_TAGS.get(index).copied().unwrap_or("").to_owned();
    TAPPED_TAGS.with(|tags| tags.borrow_mut().push(tag));
}

fn tap_item(root: &support::TestRoot, item: &Strong<DependencyObject>, time: u64) {
    let (x, y) = item_center(item);
    send_at(root, InputKind::PointerMove, x, y, false, time);
    send_at(root, InputKind::PointerDown, x, y, true, time);
    send_at(root, InputKind::PointerUp, x, y, false, time);
}

#[test]
fn when_navigation_view_item_menu_source_vector_changed() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    let nvi1 = make_item("Level 1");
    let source = ItemCollection::create();
    ItemCollection::append(&source, Value::Object(nvi1.clone()));
    NavigationView::set_menu_items_source(&nav, Value::Object(source.clone())).expect("MenuItemsSource");
    let _root = layout(&nav);

    let nvi2 = make_item("Level 1 item 1");
    nvi2.set_value(
        PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_NAME),
        Value::Str("RuntimeTestNVI".into()),
    )
    .expect("Name");
    let child_items = NavigationViewItem::menu_items(&nvi1).expect("nvi1 MenuItems");
    ItemCollection::append(&child_items, Value::Object(nvi2.clone()));
    relayout(&_root);

    NavigationViewItem::set_is_expanded(&nvi1, true).expect("IsExpanded");
    relayout(&_root);
    let host = Control::get_template_child(&nvi1, "NavigationViewItemMenuItemsHost")
        .expect("NavigationViewItemMenuItemsHost");
    let realized = ItemsRepeater::try_get_element(&host, 0)
        .expect("the nested MenuItems child is realized in the expanded item's repeater");
    assert!(realized.ptr_eq(&nvi2));
    assert_eq!(
        realized.get_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_NAME)),
        Value::Str("RuntimeTestNVI".into())
    );
}

#[test]
fn when_navigation_view_menu_items_clear() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT_COMPACT);
    NavigationView::set_is_settings_visible(&nav, false).expect("settings");
    let _root = layout(&nav);
    let items = menu_items(&nav);
    for _ in 0..5 {
        for index in 0..10 {
            let item = make_item(&format!("Item {index}"));
            ItemCollection::append(&items, Value::Object(item));
        }
        assert_eq!(ItemCollection::size(&items), 10);
        let first = match ItemCollection::get_at(&items, 0).expect("first") {
            Value::Object(object) => object,
            other => panic!("expected an item, got {other:?}"),
        };
        NavigationView::set_selected_item(&nav, Value::Object(first)).expect("SelectedItem");
        ItemCollection::clear(&items);
        assert_eq!(ItemCollection::size(&items), 0, "MenuItems is empty after Clear");
    }
}

#[test]
fn when_top_nav_resize_selected_item_moves_to_overflow_does_not_throw() {
    let nav = make_nav(PANE_DISPLAY_MODE_TOP);
    NavigationView::set_is_back_button_visible(&nav, BACK_BUTTON_VISIBLE_COLLAPSED).expect("back");
    NavigationView::set_is_settings_visible(&nav, false).expect("settings");
    let mut items = Vec::new();
    for index in 0..10 {
        let item = make_top_item(&format!("Item {index}"), 50.0);
        add_menu_item(&nav, &item);
        items.push(item);
    }
    let root = layout_width(&nav, 800.0);
    let last = items[9].clone();
    assert!(
        NavigationViewItemBase::position(&last) == POSITION_TOP_PRIMARY,
        "sanity: the last item is visible (not overflowed) at 800px"
    );
    NavigationView::set_selected_item(&nav, Value::Object(last.clone())).expect("SelectedItem");

    resize(&nav, &root, 250.0);
    let settings = NavigationView::template_settings(&nav).expect("TemplateSettings");
    assert_eq!(
        NavigationViewTemplateSettings::overflow_button_visibility(&settings),
        VISIBLE,
        "TopNavOverflowButton is visible once items overflow"
    );
    let flyout = overflow_flyout(&nav);
    assert!(!flyout_item_texts(&flyout).is_empty());
    assert!(
        !flyout_item_texts(&flyout).contains(&"Item 9".to_string()),
        "the selected item stays in the primary list"
    );

    resize(&nav, &root, 500.0);
    resize(&nav, &root, 250.0);
    assert!(
        matches!(NavigationView::selected_item(&nav), Value::Object(object) if object.ptr_eq(&last)),
        "SelectedItem remains the last item after resizing"
    );
}

#[test]
fn when_top_nav_select_overflow_item_overflow_button_remains() {
    reset_events();
    let nav = make_nav(PANE_DISPLAY_MODE_TOP);
    subscribe(&nav);
    NavigationView::set_is_back_button_visible(&nav, BACK_BUTTON_VISIBLE_COLLAPSED).expect("back");
    NavigationView::set_is_settings_visible(&nav, false).expect("settings");
    NavigationView::set_is_pane_toggle_button_visible(&nav, false).expect("toggle");
    let widths = [180.0, 180.0, 180.0, 180.0, 240.0];
    let titles = [
        "First Tab with large text",
        "Second Tab with large text",
        "Third Tab with large text",
        "Fourth Tab with large text",
        "Fifth Tab with large text and the last is larger then the other",
    ];
    let mut items = Vec::new();
    for (title, width) in titles.iter().zip(widths) {
        let item = make_top_item(title, width);
        add_menu_item(&nav, &item);
        items.push(item);
    }
    let _root = layout_width(&nav, 500.0);
    let settings = NavigationView::template_settings(&nav).expect("TemplateSettings");
    assert_eq!(NavigationViewTemplateSettings::overflow_button_visibility(&settings), VISIBLE);
    let flyout = overflow_flyout(&nav);
    let texts = flyout_item_texts(&flyout);
    assert!(
        texts.contains(&titles[4].to_string()),
        "the widest item is in the overflow menu: {texts:?}"
    );

    let flyout_items = MenuFlyout::items(&flyout);
    let widest_index = texts.iter().position(|text| text == titles[4]).expect("widest overflow entry");
    let menu_item = match ItemCollection::get_at(&flyout_items, widest_index as u32).expect("entry") {
        Value::Object(item) => item,
        other => panic!("expected a MenuFlyoutItem, got {other:?}"),
    };
    MenuFlyoutItem::invoke(&menu_item);

    assert!(
        matches!(NavigationView::selected_item(&nav), Value::Object(object) if object.ptr_eq(&items[4])),
        "the overflow item is selected"
    );
    assert_eq!(
        NavigationViewTemplateSettings::overflow_button_visibility(&settings),
        VISIBLE,
        "the overflow button remains visible while other items still overflow"
    );
    assert!(!flyout_item_texts(&flyout).is_empty());
}

#[test]
fn when_navigation_view_item_tapped_multiple_times_event_fires_each_time() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    NavigationView::set_is_back_button_visible(&nav, BACK_BUTTON_VISIBLE_COLLAPSED).expect("back");
    NavigationView::set_is_pane_toggle_button_visible(&nav, false).expect("toggle");
    let mut items = Vec::new();
    for (index, tag) in TAP_TAGS.iter().enumerate() {
        let item = make_item(tag);
        UIElement::add_handler(
            &item,
            EventIndex(uno_meta::tables::EVENT_UIELEMENT_TAPPED),
            on_item_tapped,
            index as *mut c_void,
            None,
            false,
        );
        add_menu_item(&nav, &item);
        items.push(item);
    }
    let root = layout(&nav);
    TAPPED_TAGS.with(|t| t.borrow_mut().clear());

    tap_item(&root, &items[0], TS);
    tap_item(&root, &items[1], TS + 500_000_000);
    tap_item(&root, &items[0], TS + 1_000_000_000);

    assert_eq!(
        TAPPED_TAGS.with(|t| t.borrow().clone()),
        vec!["settings".to_string(), "profile".to_string(), "settings".to_string()],
        "each tap fires Tapped"
    );
}

/// Ported from uno@2644c82a6f Given_ScrollViewer.cs `When_Key_Press_Cannot_Scroll`: Down in
/// a NavigationView moves focus to the next item.
#[test]
fn when_key_press_cannot_scroll() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    NavigationView::set_is_back_button_visible(&nav, BACK_BUTTON_VISIBLE_COLLAPSED).expect("back");
    NavigationView::set_is_pane_open(&nav, true).expect("IsPaneOpen");
    let first = make_item("First Item");
    let second = make_item("Second Item");
    add_menu_item(&nav, &first);
    add_menu_item(&nav, &second);
    let root = layout_width(&nav, 200.0);
    assert!(UIElement::focus(&first, FocusState::Programmatic));
    press_key(&root, VK_DOWN);
    assert!(is_focused(&second), "Down focuses the second item");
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

fn press_key_with(root: &support::TestRoot, vk: u32, modifiers: u32) {
    for kind in [InputKind::KeyDown, InputKind::KeyUp] {
        let event = InputEvent::new(kind, TS).with_key(vk, 0, 1).with_modifiers(modifiers);
        window_input(&root.content_root(), &event).expect("valid key event");
    }
}

/// `NavigationView::OnRepeaterGettingFocus` (NavigationView.cpp:2854-2955): Tab or Shift+Tab
/// entering the menu repeater from outside lands on the selected item, not the repeater's first
/// or last item; arrow keys are not redirected; Tab from inside the repeater leaves it.
#[test]
fn getting_focus_from_outside_redirects_to_selected_item() {
    const VK_TAB: u32 = 9;
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    let items: Vec<_> = ["A", "B", "C"].into_iter().map(make_item).collect();
    for item in &items {
        add_menu_item(&nav, item);
    }
    let root = layout(&nav);
    NavigationView::set_selected_item(&nav, Value::Object(items[1].clone())).expect("SelectedItem");
    relayout(&root);
    // The last tab stop before the menu repeater in the test template.
    let before_menu = part(&nav, "NavigationViewBackButton").expect("NavigationViewBackButton");
    let Value::Object(settings) = NavigationView::settings_item(&nav) else { panic!("settings item") };

    // Tab from the button before the menu enters on the selected item, not on A.
    assert!(UIElement::focus(&before_menu, FocusState::Keyboard));
    press_key_with(&root, VK_TAB, 0);
    assert!(is_focused(&items[1]), "Tab into the menu lands on the selected item");

    // Tab from inside the menu repeater skips C and leaves for the footer (settings item).
    press_key_with(&root, VK_TAB, 0);
    assert!(!is_focused(&items[2]), "Tab inside the menu does not walk to the next item");
    assert!(is_focused(&settings), "Tab from the menu leaves the root repeater");

    // Shift+Tab from the footer enters the menu on the selected item, not on C.
    press_key_with(&root, VK_TAB, uno_element::keyboard::VIRTUAL_KEY_MODIFIER_SHIFT);
    assert!(is_focused(&items[1]), "Shift+Tab into the menu lands on the selected item");

    // Arrow keys move inside the menu without redirection.
    press_key(&root, VK_DOWN);
    assert!(is_focused(&items[2]), "Down moves to the next item");
    press_key(&root, VK_UP);
    press_key(&root, VK_UP);
    assert!(is_focused(&items[0]), "Up moves to the first item, not back to the selected one");

    // With the selection in the footer repeater, Tab into the menu is not redirected.
    NavigationView::set_selected_item(&nav, Value::Object(settings.clone())).expect("select settings");
    assert!(UIElement::focus(&before_menu, FocusState::Keyboard));
    press_key_with(&root, VK_TAB, 0);
    assert!(is_focused(&items[0]), "with the selection in the footer, Tab enters the menu at its first item");
}

// ---- a handler that loses the payload of its event (28-04) ----

/// Takes the payload, or puts one of another type there.
extern "C" fn lose_payload(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if ctx.is_null() {
        drop(args.take_payload());
    } else {
        args.set_payload("another type");
    }
}

/// The NavigationView cannot move the focus to its selected item then. The focus goes where Tab asked.
#[test]
fn getting_focus_without_a_payload_is_not_redirected() {
    for ctx in [0, 1] {
        let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
        let items: Vec<_> = ["A", "B"].into_iter().map(make_item).collect();
        for item in &items {
            add_menu_item(&nav, item);
        }
        let root = layout(&nav);
        NavigationView::set_selected_item(&nav, Value::Object(items[1].clone())).expect("SelectedItem");
        relayout(&root);
        let event = EventIndex(uno_meta::tables::EVENT_UIELEMENT_GETTINGFOCUS);
        UIElement::add_handler(&items[0], event, lose_payload, std::ptr::without_provenance_mut(ctx), None, false);
        let before_menu = part(&nav, "NavigationViewBackButton").expect("NavigationViewBackButton");
        assert!(UIElement::focus(&before_menu, FocusState::Keyboard));
        press_key_with(&root, 9, 0);
        assert!(is_focused(&items[0]), "{ctx}");
        assert!(NavigationView::selected_item(&nav) == Value::Object(items[1].clone()), "{ctx}");
    }
}

#[test]
fn pane_closing_without_a_payload_closes_the_pane() {
    for ctx in [0, 1] {
        let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
        let _root = layout(&nav);
        NavigationView::set_is_pane_open(&nav, true).expect("IsPaneOpen");
        let event = EventIndex(uno_meta::tables::EVENT_NAVIGATIONVIEW_PANECLOSING);
        UIElement::add_handler(&nav, event, lose_payload, std::ptr::without_provenance_mut(ctx), None, false);
        NavigationView::set_is_pane_open(&nav, false).expect("IsPaneOpen");
        assert!(!NavigationView::is_pane_open(&nav), "{ctx}");
        let split_view = part(&nav, "RootSplitView").expect("RootSplitView");
        assert!(!SplitView::is_pane_open(&split_view), "{ctx}");
    }
}

// ---- the mapping between a container and its item (261227-pyl) ----

/// winui@14364e6c NavigationViewTests.cs:970 VerifyMenuItemAndContainerMappingMenuItemsSource.
#[test]
fn verify_menu_item_and_container_mapping_menu_items_source() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    let source = ItemCollection::create();
    for item in ["Item 1", "Item 2"] {
        ItemCollection::append(&source, Value::Str(item.into()));
    }
    NavigationView::set_menu_items_source(&nav, Value::Object(source)).expect("MenuItemsSource");
    let _root = layout(&nav);

    let menu_item = Value::Str("Item 2".into());
    let container = NavigationView::container_from_menu_item(&nav, &menu_item)
        .expect("Correct container should be returned for passed in menu item.");
    assert_eq!(ContentControl::content(&container), menu_item);
    assert_eq!(
        NavigationView::menu_item_from_container(&nav, &container),
        menu_item,
        "Correct item should be returned for passed in container."
    );
}

/// winui@14364e6c NavigationViewTests.cs:998 VerifyMenuItemAndContainerMappingMenuItems.
#[test]
fn verify_menu_item_and_container_mapping_menu_items() {
    let nav = make_nav(PANE_DISPLAY_MODE_LEFT);
    let items = ["Item 1", "Item 2"].map(make_item);
    for item in &items {
        add_menu_item(&nav, item);
    }
    let _root = layout(&nav);

    let menu_item = Value::Object(items[1].clone());
    let container = NavigationView::container_from_menu_item(&nav, &menu_item)
        .expect("Correct container should be returned for passed in menu item.");
    assert!(container.ptr_eq(&items[1]));
    assert_eq!(
        NavigationView::menu_item_from_container(&nav, &items[1]),
        menu_item,
        "Correct item should be returned for passed in container."
    );
    // An item that is not in the NavigationView.
    assert_eq!(NavigationView::menu_item_from_container(&nav, &make_item("Item 3")), Value::Null, "Returned item should be null.");
}
