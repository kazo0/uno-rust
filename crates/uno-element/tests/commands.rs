//! CommandBar and AppBarButton family tests (CTRL-02, CTRL-04): code-built trees with the
//! controls' Fluent template parts and visual states, driven through the public API,
//! `window_input` and automation peers. The real Fluent styles are exercised by
//! `crates/uno-theme-fluent/tests/template_contract.rs`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_AppBarButton.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_CommandBar.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use support::TestRoot;
use uno_base::Strong;
use uno_element::automation::uia_pattern_provider::{
    PATTERN_EXPAND_COLLAPSE, PATTERN_INVOKE, PATTERN_TOGGLE, PATTERN_WINDOW, expand_collapse, invoke, toggle,
};
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::commands::{
    AppBarButton, AppBarSeparator, AppBarToggleButton, CommandBar, CommandBarOverflowPresenter,
    CommandBarTemplateSettings, DynamicOverflowItemsChangingEventArgs,
};
use uno_element::{
    Button, ContentControl, ContentPresenter, Control, ControlTemplate, DependencyObjectCollection, EventIndex,
    FocusState, Grid, ItemsControl, ItemsPanelTemplate, Popup, RoutedEventArgs, StackPanel, TemplateContext,
    TemplateFactory, TextBlock, UIElement, VisualState, VisualStateGroup, VisualStateManager, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, PROP_APPBARBUTTON_ICON, PROP_APPBARBUTTON_LABEL, PROP_APPBARTOGGLEBUTTON_LABEL,
    PROP_CONTENTPRESENTER_CONTENT, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_STACKPANEL_ORIENTATION,
    PROP_TEXTBLOCK_TEXT, PROP_UIELEMENT_VISIBILITY, TYPE_APPBARBUTTON, TYPE_APPBARSEPARATOR, TYPE_APPBARTOGGLEBUTTON,
    TYPE_COMMANDBAR,
};
use uno_props::events::{RoutedEventHandlerFn, add_handler_record};
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

const TS: u64 = 1_000_000;

// ---- shared helpers ----

fn window() -> TestRoot {
    TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0)
}

fn set_size(element: &DependencyObject, width: f64, height: f64) {
    support::set_f64(element, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(element, PROP_FRAMEWORKELEMENT_HEIGHT, height);
}

fn set_top_left(element: &DependencyObject) {
    support::set_enum(element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
}

fn group(name: &str, states: &[&str]) -> Strong<DependencyObject> {
    let group = VisualStateGroup::create_named(name);
    for state in states {
        VisualStateGroup::add_state(&group, &VisualState::create_named(state)).expect(state);
    }
    group
}

fn current_state(element: &DependencyObject, group_name: &str) -> Option<String> {
    let root = Control::template_root(element)?;
    VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|group| VisualStateGroup::name(group).as_deref() == Some(group_name))
        .and_then(|group| VisualStateGroup::current_state(&group))
        .and_then(|state| VisualState::name(&state))
}

fn templated(type_index: TypeIndex, recipe: fn(&mut TemplateContext) -> Strong<DependencyObject>) -> Strong<DependencyObject> {
    ControlTemplate::create_for_target(type_index, TemplateFactory::new(recipe))
}

fn mouse(kind: InputKind, x: f64, y: f64, pressed: bool) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if pressed {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, TS).with_flags(flags)
}

fn send(root: &TestRoot, event: &InputEvent<'_>) {
    window_input(&root.content_root(), event).expect("valid input event");
}

fn tap(root: &TestRoot, x: f64, y: f64) {
    send(root, &mouse(InputKind::PointerMove, x, y, false));
    send(root, &mouse(InputKind::PointerDown, x, y, true));
    send(root, &mouse(InputKind::PointerUp, x, y, false));
}

fn center(element: &Strong<DependencyObject>) -> (f64, f64) {
    let rect = support::arranged_rect(element);
    let origin = UIElement::transform_to_visual(element, None);
    (
        origin.offset_x + f64::from(rect.width) / 2.0,
        origin.offset_y + f64::from(rect.height) / 2.0,
    )
}

thread_local! {
    static CLICKS: Cell<u32> = const { Cell::new(0) };
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static REOPEN_TARGET: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

fn log(entry: &str) {
    LOG.with(|log| log.borrow_mut().push(entry.to_owned()));
}

fn take_log() -> Vec<String> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

extern "C" fn log_opening(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    log("Opening");
}

extern "C" fn log_opened(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    log("Opened");
}

extern "C" fn log_closing(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    log("Closing");
}

extern "C" fn log_closed(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    log("Closed");
}

extern "C" fn log_dynamic_overflow(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let action = args.payload::<DynamicOverflowItemsChangingEventArgs>().map(DynamicOverflowItemsChangingEventArgs::action);
    log(&format!("DynamicOverflowItemsChanging:{}", action.unwrap_or(-1)));
}

extern "C" fn count_click(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    CLICKS.with(|clicks| clicks.set(clicks.get() + 1));
}

fn clicks() -> u32 {
    CLICKS.with(Cell::get)
}

fn watch(element: &Strong<DependencyObject>, event: u32, handler: RoutedEventHandlerFn) {
    add_handler_record(element, EventIndex(event), handler, std::ptr::null_mut(), None, false);
}

// ---- AppBarButton family templates ----

/// The Fluent AppBarButton template's parts and state groups (AppBarButton_themeresources.xaml:
/// 143-378): `Root` Grid with ApplicationViewStates, CommonStates, InputModeStates,
/// KeyboardAcceleratorTextVisibility and FlyoutStates; `Content` bound to `Icon`, `TextLabel`
/// and `OverflowTextLabel` bound to `Label`, and `KeyboardAcceleratorTextLabel`.
fn labeled_button_template(cx: &mut TemplateContext, label: u32, icon: u32, toggle: bool) -> Strong<DependencyObject> {
    let root = Grid::create();
    cx.register_name("Root", &root).expect("Root");
    let mut view_states = vec!["FullSize", "Compact", "LabelOnRight", "LabelCollapsed", "Overflow", "OverflowWithMenuIcons"];
    let mut common = vec!["Normal", "PointerOver", "Pressed", "Disabled", "OverflowNormal", "OverflowPointerOver", "OverflowPressed"];
    if toggle {
        common.extend(["Checked", "CheckedPointerOver", "CheckedPressed", "CheckedDisabled", "OverflowChecked",
            "OverflowCheckedPointerOver", "OverflowCheckedPressed"]);
    } else {
        view_states.extend(["OverflowWithToggleButtons", "OverflowWithToggleButtonsAndMenuIcons"]);
        common.push("OverflowSubMenuOpened");
    }
    let mut groups = vec![
        group("ApplicationViewStates", &view_states),
        group("CommonStates", &common),
        group("InputModeStates", &["InputModeDefault", "TouchInputMode", "GameControllerInputMode"]),
        group("KeyboardAcceleratorTextVisibility", &["KeyboardAcceleratorTextCollapsed", "KeyboardAcceleratorTextVisible"]),
    ];
    if !toggle {
        groups.push(group("FlyoutStates", &["NoFlyout", "HasFlyout"]));
    }
    VisualStateManager::set_visual_state_groups(&root, &groups).expect("groups");
    let content = ContentPresenter::create();
    cx.register_name("Content", &content).expect("Content");
    cx.template_bind(&content, PropertyIndex(PROP_CONTENTPRESENTER_CONTENT), PropertyIndex(icon));
    let text_label = TextBlock::create();
    cx.register_name("TextLabel", &text_label).expect("TextLabel");
    cx.template_bind(&text_label, PropertyIndex(PROP_TEXTBLOCK_TEXT), PropertyIndex(label));
    let accelerator_label = TextBlock::create();
    cx.register_name("KeyboardAcceleratorTextLabel", &accelerator_label).expect("KeyboardAcceleratorTextLabel");
    for child in [&content, &text_label, &accelerator_label] {
        support::append_child(&root, child);
    }
    set_size(&root, 68.0, 48.0);
    root
}

fn app_bar_button_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    labeled_button_template(cx, PROP_APPBARBUTTON_LABEL, PROP_APPBARBUTTON_ICON, false)
}

fn app_bar_toggle_button_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    labeled_button_template(
        cx,
        PROP_APPBARTOGGLEBUTTON_LABEL,
        uno_meta::tables::PROP_APPBARTOGGLEBUTTON_ICON,
        true,
    )
}

/// The Fluent AppBarSeparator template (AppBarSeparator_themeresources.xaml:27-52).
fn app_bar_separator_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    cx.register_name("RootGrid", &root).expect("RootGrid");
    VisualStateManager::set_visual_state_groups(&root, &[group("ApplicationViewStates", &["FullSize", "Compact", "Overflow"])])
        .expect("groups");
    set_size(&root, 1.0, 48.0);
    root
}

fn app_bar_button(label: &str) -> Strong<DependencyObject> {
    let button = AppBarButton::create();
    Control::set_template(&button, Some(&templated(TypeIndex(TYPE_APPBARBUTTON), app_bar_button_template))).expect("template");
    AppBarButton::set_label(&button, label).expect("Label");
    button
}

fn app_bar_toggle_button(label: &str) -> Strong<DependencyObject> {
    let button = AppBarToggleButton::create();
    Control::set_template(&button, Some(&templated(TypeIndex(TYPE_APPBARTOGGLEBUTTON), app_bar_toggle_button_template)))
        .expect("template");
    AppBarToggleButton::set_label(&button, label).expect("Label");
    button
}

fn app_bar_separator() -> Strong<DependencyObject> {
    let separator = AppBarSeparator::create();
    Control::set_template(&separator, Some(&templated(TypeIndex(TYPE_APPBARSEPARATOR), app_bar_separator_template)))
        .expect("template");
    separator
}

fn live_in_grid(children: &[&Strong<DependencyObject>]) -> TestRoot {
    let root = window();
    let panel = uno_element::StackPanel::create();
    for child in children {
        set_top_left(child);
        support::append_child(&panel, child);
    }
    root.set_content(&panel);
    root.layout().expect("layout");
    root
}

// ---- Task 1: the AppBarButton family ----

/// Tracer: a live AppBarButton applies its template, shows its label, goes to `FullSize`,
/// `NoFlyout`, `Normal` and `KeyboardAcceleratorTextCollapsed`, follows `IsCompact` and
/// `LabelPosition`, clicks through pointer input and invokes through its peer.
#[test]
fn tracer_app_bar_button_end_to_end() {
    CLICKS.with(|clicks| clicks.set(0));
    let button = app_bar_button("Save");
    watch(&button, EVENT_BUTTONBASE_CLICK, count_click);
    let root = live_in_grid(&[&button]);

    let label = Control::get_template_child(&button, "TextLabel").expect("TextLabel");
    assert_eq!(label.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)), Value::Str("Save".into()));
    assert_eq!(current_state(&button, "ApplicationViewStates").as_deref(), Some("FullSize"));
    assert_eq!(current_state(&button, "FlyoutStates").as_deref(), Some("NoFlyout"));
    assert_eq!(current_state(&button, "CommonStates").as_deref(), Some("Normal"));
    assert_eq!(current_state(&button, "InputModeStates").as_deref(), Some("InputModeDefault"));
    assert_eq!(
        current_state(&button, "KeyboardAcceleratorTextVisibility").as_deref(),
        Some("KeyboardAcceleratorTextCollapsed")
    );

    AppBarButton::set_is_compact(&button, true);
    assert!(AppBarButton::is_compact(&button));
    assert_eq!(current_state(&button, "ApplicationViewStates").as_deref(), Some("Compact"));
    AppBarButton::set_label_position(&button, 1).expect("LabelPosition Collapsed");
    assert_eq!(current_state(&button, "ApplicationViewStates").as_deref(), Some("LabelCollapsed"));
    AppBarButton::set_label_position(&button, 0).expect("LabelPosition Default");
    assert_eq!(current_state(&button, "ApplicationViewStates").as_deref(), Some("Compact"));

    let (x, y) = center(&button);
    tap(&root, x, y);
    assert_eq!(clicks(), 1, "a pointer click raises Click");
    assert!(!AppBarButton::is_in_overflow(&button), "outside a CommandBar the button is not in an overflow");

    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&button).expect("peer");
    assert_eq!(AutomationPeer::get_class_name(&peer).expect("class"), "AppBarButton");
    assert_eq!(AutomationPeer::get_name(&peer).expect("name"), "Save", "the Label names the peer");
    assert_eq!(AutomationPeer::get_localized_control_type(&peer).expect("type"), "app bar button");
    let provider = AutomationPeer::get_pattern(&peer, PATTERN_INVOKE).expect("pattern").expect("Invoke");
    invoke::invoke(&provider).expect("Invoke");
    assert_eq!(clicks(), 2, "Invoke clicks the button");
    assert!(
        AutomationPeer::get_pattern(&peer, PATTERN_EXPAND_COLLAPSE).expect("pattern").is_none(),
        "no sub-menu helper, no ExpandCollapse"
    );
}

/// `UpdateToolTip` (AppBarButtonHelpers.h:265-321) and `GetAcceleratorKeyCore`: a primary
/// button with accelerator text owns a "<label> (<accelerator>)" tool tip; the peer reports the
/// trimmed accelerator text; an app tool tip is left alone.
#[test]
fn app_bar_button_accelerator_text_tool_tip_and_peer_accelerator_key() {
    let button = app_bar_button("Save");
    AppBarButton::set_keyboard_accelerator_text_override(&button, "Ctrl+S  ").expect("override");
    let _root = live_in_grid(&[&button]);
    assert_eq!(uno_element::tool_tip_service::get_tool_tip(&button), Value::Str("Save (Ctrl+S  )".into()));

    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&button).expect("peer");
    assert_eq!(AutomationPeer::get_accelerator_key(&peer).expect("key"), "Ctrl+S");

    AppBarButton::set_keyboard_accelerator_text_override(&button, "   ").expect("override");
    assert_eq!(AutomationPeer::get_accelerator_key(&peer).expect("key"), "", "only spaces trims to empty");

    let app_tip = Value::Str("App tip".into());
    uno_element::tool_tip_service::set_tool_tip(&button, app_tip.clone()).expect("ToolTip");
    AppBarButton::set_keyboard_accelerator_text_override(&button, "Ctrl+Q").expect("override");
    assert_eq!(uno_element::tool_tip_service::get_tool_tip(&button), app_tip, "the app's tool tip is kept");
}

/// AppBarToggleButton: a click toggles and raises Click; the Toggle peer flips `IsChecked`;
/// with `UseOverflowStyle` it goes to the `Overflow` view state and the `OverflowChecked`
/// common state.
#[test]
fn app_bar_toggle_button_toggles_and_reports_overflow_checked_states() {
    CLICKS.with(|clicks| clicks.set(0));
    let button = app_bar_toggle_button("Bold");
    watch(&button, EVENT_BUTTONBASE_CLICK, count_click);
    let root = live_in_grid(&[&button]);
    let (x, y) = center(&button);
    tap(&root, x, y);
    assert_eq!(clicks(), 1);
    assert_eq!(uno_element::buttons::ToggleButton::is_checked(&button), Some(true));
    assert_eq!(current_state(&button, "CommonStates").as_deref(), Some("CheckedPointerOver"));

    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&button).expect("peer");
    assert_eq!(AutomationPeer::get_class_name(&peer).expect("class"), "AppBarToggleButton");
    assert_eq!(AutomationPeer::get_name(&peer).expect("name"), "Bold");
    assert_eq!(AutomationPeer::get_localized_control_type(&peer).expect("type"), "app bar toggle button");
    let provider = AutomationPeer::get_pattern(&peer, PATTERN_TOGGLE).expect("pattern").expect("Toggle");
    assert_eq!(toggle::toggle_state(&provider).expect("state"), 1, "On");
    toggle::toggle(&provider).expect("Toggle");
    assert_eq!(uno_element::buttons::ToggleButton::is_checked(&button), Some(false));
    toggle::toggle(&provider).expect("Toggle");
    assert_eq!(uno_element::buttons::ToggleButton::is_checked(&button), Some(true));

    send(&root, &mouse(InputKind::PointerMove, 390.0, 290.0, false));
    uno_element::commands::set_use_overflow_style(&button, true);
    assert_eq!(current_state(&button, "ApplicationViewStates").as_deref(), Some("Overflow"));
    assert_eq!(current_state(&button, "CommonStates").as_deref(), Some("OverflowChecked"));
}

/// AppBarSeparator: `FullSize`, `Compact` and `Overflow` follow `IsCompact` and the overflow
/// style.
#[test]
fn app_bar_separator_follows_compact_and_overflow() {
    let separator = app_bar_separator();
    let _root = live_in_grid(&[&separator]);
    assert_eq!(current_state(&separator, "ApplicationViewStates").as_deref(), Some("FullSize"));
    AppBarSeparator::set_is_compact(&separator, true);
    assert_eq!(current_state(&separator, "ApplicationViewStates").as_deref(), Some("Compact"));
    uno_element::commands::set_use_overflow_style(&separator, true);
    assert!(AppBarSeparator::use_overflow_style(&separator));
    assert_eq!(current_state(&separator, "ApplicationViewStates").as_deref(), Some("Overflow"));
    assert!(!AppBarSeparator::is_in_overflow(&separator));
}

/// A button with a `Flyout` goes to `HasFlyout`, does not close a parent CommandBar on click
/// and opens the flyout.
#[test]
fn app_bar_button_with_flyout_reports_has_flyout_and_opens_it() {
    let button = app_bar_button("More");
    let flyout = uno_element::Flyout::create();
    button.set_value(PropertyIndex(uno_meta::tables::PROP_BUTTON_FLYOUT), Value::Object(flyout.clone())).expect("Flyout");
    let root = live_in_grid(&[&button]);
    assert_eq!(current_state(&button, "FlyoutStates").as_deref(), Some("HasFlyout"));
    let (x, y) = center(&button);
    tap(&root, x, y);
    root.layout().expect("layout");
    assert!(uno_element::flyout_base::is_open(&flyout), "the click opened Button.Flyout");
}

// ---- Task 2: CommandBar ----

const COMPACT_DISPLAY_STATES: [&str; 9] = [
    "CompactClosed",
    "CompactOpenUp",
    "CompactOpenDown",
    "MinimalClosed",
    "MinimalOpenUp",
    "MinimalOpenDown",
    "HiddenClosed",
    "HiddenOpenUp",
    "HiddenOpenDown",
];

fn horizontal_stack(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let panel = StackPanel::create();
    support::set_enum(&panel, PROP_STACKPANEL_ORIENTATION, 1);
    panel
}

/// The Fluent CommandBar template's parts and state groups (CommandBar_themeresources.xaml:
/// 118-995): `LayoutRoot` with CommonStates, DisplayModeStates, AvailableCommandsStates and
/// DynamicOverflowStates; `ContentRoot` holding `ContentControl`, `PrimaryItemsControl` (a
/// horizontal items panel) and `MoreButton`; `OverflowPopup` holding `OverflowContentRoot` and
/// the `SecondaryItemsControl` CommandBarOverflowPresenter.
fn command_bar_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let layout_root = Grid::create();
    cx.register_name("LayoutRoot", &layout_root).expect("LayoutRoot");
    VisualStateManager::set_visual_state_groups(
        &layout_root,
        &[
            group("CommonStates", &["Normal", "Disabled"]),
            group("DisplayModeStates", &COMPACT_DISPLAY_STATES),
            group("AvailableCommandsStates", &["BothCommands", "PrimaryCommandsOnly", "SecondaryCommandsOnly"]),
            group("DynamicOverflowStates", &["DynamicOverflowDisabled", "DynamicOverflowEnabled"]),
        ],
    )
    .expect("groups");
    let content_root = StackPanel::create();
    support::set_enum(&content_root, PROP_STACKPANEL_ORIENTATION, 1);
    cx.register_name("ContentRoot", &content_root).expect("ContentRoot");
    let content_control = ContentControl::create();
    cx.register_name("ContentControl", &content_control).expect("ContentControl");
    let primary = ItemsControl::create();
    ItemsControl::set_items_panel(&primary, Some(&ItemsPanelTemplate::create(TemplateFactory::new(horizontal_stack))))
        .expect("ItemsPanel");
    cx.register_name("PrimaryItemsControl", &primary).expect("PrimaryItemsControl");
    let more = Button::create();
    set_size(&more, 48.0, 48.0);
    cx.register_name("MoreButton", &more).expect("MoreButton");
    for child in [&content_control, &primary, &more] {
        support::append_child(&content_root, child);
    }
    support::append_child(&layout_root, &content_root);

    let overflow_root = Grid::create();
    cx.register_name("OverflowContentRoot", &overflow_root).expect("OverflowContentRoot");
    let secondary = CommandBarOverflowPresenter::create();
    cx.register_name("SecondaryItemsControl", &secondary).expect("SecondaryItemsControl");
    support::append_child(&overflow_root, &secondary);
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&overflow_root)).expect("Popup child");
    cx.register_name("OverflowPopup", &popup).expect("OverflowPopup");
    support::append_child(&layout_root, &popup);
    layout_root
}

fn command_bar() -> Strong<DependencyObject> {
    let bar = CommandBar::create();
    Control::set_template(&bar, Some(&templated(TypeIndex(TYPE_COMMANDBAR), command_bar_template))).expect("template");
    bar
}

fn add_primary(bar: &DependencyObject, element: &Strong<DependencyObject>) {
    DependencyObjectCollection::append(&CommandBar::primary_commands(bar), Value::Object(element.clone())).expect("primary");
}

fn add_secondary(bar: &DependencyObject, element: &Strong<DependencyObject>) {
    DependencyObjectCollection::append(&CommandBar::secondary_commands(bar), Value::Object(element.clone()))
        .expect("secondary");
}

/// A live CommandBar of `width` in a vertical StackPanel.
fn live_bar(bar: &Strong<DependencyObject>, width: f64) -> TestRoot {
    let root = window();
    let panel = StackPanel::create();
    set_top_left(bar);
    support::set_f64(bar, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::append_child(&panel, bar);
    root.set_content(&panel);
    root.layout().expect("layout");
    root.pump();
    root.layout().expect("layout");
    root
}

fn overflow_popup(bar: &DependencyObject) -> Strong<DependencyObject> {
    Control::get_template_child(bar, "OverflowPopup").expect("OverflowPopup")
}

fn more_button(bar: &DependencyObject) -> Strong<DependencyObject> {
    Control::get_template_child(bar, "MoreButton").expect("MoreButton")
}

fn same(a: &DependencyObject, b: &DependencyObject) -> bool {
    std::ptr::eq(a, b)
}

/// The primary commands show in `PrimaryItemsControl` compact while the bar is closed; the
/// secondary commands show in the overflow presenter in their overflow style; the More button
/// is visible (`EffectiveOverflowButtonVisibility`) and the bar is in `CompactClosed` and
/// `BothCommands`.
#[test]
fn command_bar_places_primary_and_secondary_commands() {
    let bar = command_bar();
    let primary = app_bar_button("Primary");
    let secondary = app_bar_button("Secondary");
    add_primary(&bar, &primary);
    add_secondary(&bar, &secondary);
    let _root = live_bar(&bar, 380.0);

    let primary_control = Control::get_template_child(&bar, "PrimaryItemsControl").expect("PrimaryItemsControl");
    let panel = ItemsControl::items_panel_root(&primary_control).expect("primary items panel");
    assert!(primary.parent().is_some_and(|parent| same(&parent, &panel)), "the primary command is in the primary panel");
    assert!(AppBarButton::is_compact(&primary), "closed bar: compact primary commands");
    assert!(!AppBarButton::use_overflow_style(&primary));
    assert_eq!(current_state(&primary, "ApplicationViewStates").as_deref(), Some("Compact"));
    assert!(AppBarButton::use_overflow_style(&secondary), "secondary commands use the overflow style");
    assert!(AppBarButton::is_in_overflow(&secondary));
    assert!(!AppBarButton::is_in_overflow(&primary));

    let settings = CommandBar::command_bar_template_settings(&bar).expect("CommandBarTemplateSettings");
    assert_eq!(CommandBarTemplateSettings::effective_overflow_button_visibility(&settings), 0, "Visible");
    assert_eq!(current_state(&bar, "DisplayModeStates").as_deref(), Some("CompactClosed"));
    assert_eq!(current_state(&bar, "AvailableCommandsStates").as_deref(), Some("BothCommands"));
    assert_eq!(current_state(&bar, "DynamicOverflowStates").as_deref(), Some("DynamicOverflowEnabled"));
    assert_eq!(current_state(&bar, "CommonStates").as_deref(), Some("Normal"));
}

/// Flagged edge (plan CTRL-02 / empty): a CommandBar with no commands is `PrimaryCommandsOnly`
/// and, in Compact mode with no label delta, hides the More button.
#[test]
fn empty_command_bar_hides_the_more_button() {
    let bar = command_bar();
    // The Fluent `AppBarThemeCompactHeight` (48) matches the 48px content: no compact delta.
    let resources = uno_styling::ResourceDictionary::create();
    uno_styling::ResourceDictionary::insert(&resources, uno_styling::ResourceKey::string("AppBarThemeCompactHeight"), Value::F64(48.0));
    bar.set_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_RESOURCES), Value::Object(resources))
        .expect("Resources");
    let _root = live_bar(&bar, 300.0);
    let settings = CommandBar::command_bar_template_settings(&bar).expect("settings");
    assert_eq!(CommandBarTemplateSettings::effective_overflow_button_visibility(&settings), 1, "Collapsed");
    assert_eq!(current_state(&bar, "AvailableCommandsStates").as_deref(), Some("PrimaryCommandsOnly"));
    CommandBar::set_overflow_button_visibility(&bar, 1).expect("Visible");
    assert_eq!(CommandBarTemplateSettings::effective_overflow_button_visibility(&settings), 0);
}

/// Ported from Given_CommandBar.When_IsOpen_True_LayoutCycle: opening a bar with a secondary
/// command completes layout; it also opens `OverflowPopup`, expands the primary commands and
/// raises Opening then Opened (through the DisplayModeStates change).
#[test]
fn when_is_open_true_layout_cycle() {
    let bar = command_bar();
    let primary = app_bar_button("Primary");
    add_primary(&bar, &primary);
    add_secondary(&bar, &app_bar_button("SecondaryCommand"));
    let root = live_bar(&bar, 380.0);
    take_log();
    CommandBar::add_opening_handler(&bar, log_opening, std::ptr::null_mut());
    CommandBar::add_opened_handler(&bar, log_opened, std::ptr::null_mut());
    CommandBar::set_is_open(&bar, true).expect("IsOpen");
    root.layout().expect("layout completes with the bar open");
    assert!(Popup::is_open(&overflow_popup(&bar)));
    assert!(!AppBarButton::is_compact(&primary), "an open bar expands its primary commands");
    assert_eq!(current_state(&bar, "DisplayModeStates").as_deref(), Some("CompactOpenDown"));
    assert_eq!(take_log(), ["Opening", "Opened"]);
}

/// The More button toggles `IsOpen` (`OnExpandButtonClick`); a command clicked in the overflow
/// closes the bar (`OnCommandExecutionStatic`) and raises Closing then Closed.
#[test]
fn more_button_opens_and_an_overflow_command_closes_the_bar() {
    CLICKS.with(|clicks| clicks.set(0));
    let bar = command_bar();
    let secondary = app_bar_button("Secondary");
    watch(&secondary, EVENT_BUTTONBASE_CLICK, count_click);
    add_secondary(&bar, &secondary);
    let root = live_bar(&bar, 380.0);
    uno_element::ButtonBase::programmatic_click(&more_button(&bar));
    root.layout().expect("layout");
    assert!(CommandBar::is_open(&bar), "the More button opened the bar");
    assert!(Popup::is_open(&overflow_popup(&bar)));
    take_log();
    CommandBar::add_closing_handler(&bar, log_closing, std::ptr::null_mut());
    CommandBar::add_closed_handler(&bar, log_closed, std::ptr::null_mut());
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&secondary).expect("peer");
    let provider = AutomationPeer::get_pattern(&peer, PATTERN_INVOKE).expect("pattern").expect("Invoke");
    invoke::invoke(&provider).expect("Invoke");
    assert_eq!(clicks(), 1);
    assert!(!CommandBar::is_open(&bar), "the command closed the bar");
    assert!(!Popup::is_open(&overflow_popup(&bar)));
    assert_eq!(take_log(), ["Closing", "Closed"]);
}

fn open_bar_with_sibling() -> (TestRoot, Strong<DependencyObject>, Strong<DependencyObject>, Strong<DependencyObject>) {
    CLICKS.with(|clicks| clicks.set(0));
    let button_template = templated(TypeIndex(uno_meta::tables::TYPE_BUTTON), |_| TextBlock::create());
    let sibling = Button::create();
    Control::set_template(&sibling, Some(&button_template)).expect("sibling template");
    set_size(&sibling, 80.0, 32.0);
    watch(&sibling, EVENT_BUTTONBASE_CLICK, count_click);
    let bar = command_bar();
    support::set_f64(&bar, PROP_FRAMEWORKELEMENT_WIDTH, 380.0);
    let secondary = app_bar_button("Secondary");
    add_secondary(&bar, &secondary);
    let root = live_in_grid(&[&sibling, &bar]);
    root.pump();
    let more = more_button(&bar);
    Control::set_template(&more, Some(&button_template)).expect("More template");
    Popup::set_vertical_offset(&overflow_popup(&bar), 48.0).expect("place overflow below More");
    root.layout().expect("layout");
    let (x, y) = center(&more);
    tap(&root, x, y);
    root.layout().expect("open layout");
    assert!(CommandBar::is_open(&bar) && Popup::is_open(&overflow_popup(&bar)));
    assert!(UIElement::focus(&secondary, FocusState::Keyboard));
    (root, bar, sibling, secondary)
}

/// AppBar_Partial.cpp:1885-1892 consumes the outside press before the sibling can act on it.
#[test]
fn outside_press_dismisses_overflow_without_click_through() {
    let (root, bar, sibling, secondary) = open_bar_with_sibling();
    take_log();
    CommandBar::add_closing_handler(&bar, log_closing, std::ptr::null_mut());
    CommandBar::add_closed_handler(&bar, log_closed, std::ptr::null_mut());
    let (x, y) = center(&sibling);
    send(&root, &mouse(InputKind::PointerMove, x, y, false));
    let down = window_input(&root.content_root(), &mouse(InputKind::PointerDown, x, y, true)).expect("press");
    assert!(down.handled);
    assert!(!CommandBar::is_open(&bar));
    assert!(!Popup::is_open(&overflow_popup(&bar)));
    assert!(uno_element::VisualTreeHelper::get_open_popups(&root.content_root()).is_empty());
    assert_eq!(take_log(), ["Closing", "Closed"]);
    send(&root, &mouse(InputKind::PointerUp, x, y, false));
    assert_eq!(clicks(), 0);
    assert_eq!(UIElement::focus_state(&sibling), FocusState::Unfocused);
    assert_eq!(UIElement::focus_state(&secondary), FocusState::Unfocused);
    assert_eq!(UIElement::focus_state(&more_button(&bar)), FocusState::Keyboard);
    tap(&root, x, y);
    assert_eq!(clicks(), 1);
    assert_eq!(UIElement::focus_state(&sibling), FocusState::Pointer);
}

#[test]
fn outside_press_respects_sticky_changes_while_open() {
    let (root, bar, sibling, _) = open_bar_with_sibling();
    uno_element::commands::AppBar::set_is_sticky(&bar, true).expect("sticky");
    let (x, y) = center(&sibling);
    tap(&root, x, y);
    assert_eq!(clicks(), 1);
    assert!(CommandBar::is_open(&bar) && Popup::is_open(&overflow_popup(&bar)));
    uno_element::commands::AppBar::set_is_sticky(&bar, false).expect("non-sticky");
    tap(&root, x, y);
    assert_eq!(clicks(), 1);
    assert!(!CommandBar::is_open(&bar) && !Popup::is_open(&overflow_popup(&bar)));
}

#[test]
fn open_bar_still_routes_presses_to_more() {
    let (root, bar, _, _) = open_bar_with_sibling();
    let more = more_button(&bar);
    watch(&more, EVENT_BUTTONBASE_CLICK, count_click);
    let (x, y) = center(&more);
    tap(&root, x, y);
    assert_eq!(clicks(), 1);
    assert!(!CommandBar::is_open(&bar) && !Popup::is_open(&overflow_popup(&bar)));
}

#[test]
fn internal_focus_moves_and_overflow_tap_reach_the_command() {
    let (root, bar, _, secondary) = open_bar_with_sibling();
    assert!(UIElement::focus(&more_button(&bar), FocusState::Keyboard));
    assert!(UIElement::focus(&secondary, FocusState::Keyboard));
    assert!(CommandBar::is_open(&bar) && Popup::is_open(&overflow_popup(&bar)));
    watch(&secondary, EVENT_BUTTONBASE_CLICK, count_click);
    let (x, y) = center(&secondary);
    tap(&root, x, y);
    assert_eq!(clicks(), 1);
    assert!(!CommandBar::is_open(&bar) && !Popup::is_open(&overflow_popup(&bar)));
}

/// Ported from Given_CommandBar.When_Escape_Pressed_In_Overflow_Then_Closes.
#[test]
fn when_escape_pressed_in_overflow_then_closes() {
    let bar = command_bar();
    add_primary(&bar, &app_bar_button("PrimaryCommand"));
    let secondary = app_bar_button("SecondaryCommand");
    add_secondary(&bar, &secondary);
    let root = live_bar(&bar, 380.0);
    CommandBar::set_is_open(&bar, true).expect("IsOpen");
    root.layout().expect("layout");
    assert!(UIElement::focus(&secondary, FocusState::Keyboard), "the overflow command takes focus");
    let escape = InputEvent::new(InputKind::KeyDown, TS).with_key(27, 0x01, 1).with_modifiers(0).with_flags(0);
    send(&root, &escape);
    root.layout().expect("layout");
    assert!(!CommandBar::is_open(&bar));
    assert!(!Popup::is_open(&overflow_popup(&bar)));
    let focused = uno_element::FocusManager::get_focused_element(&root.content_root().xaml_root());
    assert!(focused.is_some_and(|focused| same(&focused, &more_button(&bar))), "focus returns to the More button");
}

extern "C" fn reopen_on_closed(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    log("Closed");
    if let Some(bar) = REOPEN_TARGET.with(|target| target.borrow().clone()) {
        CommandBar::set_is_open(&bar, true).expect("reopen");
    }
}

/// Ported from Given_CommandBar.When_Reopened_From_Closed_Handler_Then_Settles_Open.
#[test]
fn when_reopened_from_closed_handler_then_settles_open() {
    let bar = command_bar();
    let primary = app_bar_button("PrimaryCommand");
    add_primary(&bar, &primary);
    let root = live_bar(&bar, 380.0);
    CommandBar::set_is_open(&bar, true).expect("IsOpen");
    root.layout().expect("layout");
    take_log();
    REOPEN_TARGET.with(|target| *target.borrow_mut() = Some(bar.clone()));
    let token = CommandBar::add_closed_handler(&bar, reopen_on_closed, std::ptr::null_mut());
    CommandBar::set_is_open(&bar, false).expect("close");
    for _ in 0..5 {
        root.pump();
        root.layout().expect("layout");
    }
    CommandBar::remove_handler(&bar, token);
    REOPEN_TARGET.with(|target| *target.borrow_mut() = None);
    assert_eq!(take_log(), ["Closed"], "one Closed");
    assert!(CommandBar::is_open(&bar));
    assert!(Popup::is_open(&overflow_popup(&bar)));
    assert!(!AppBarButton::is_compact(&primary));
}

/// Ported from Given_CommandBar.When_Unloaded_While_Open_Then_Reopens_On_Reload.
#[test]
fn when_unloaded_while_open_then_reopens_on_reload() {
    let bar = command_bar();
    add_primary(&bar, &app_bar_button("PrimaryCommand"));
    let root = live_bar(&bar, 380.0);
    CommandBar::set_is_open(&bar, true).expect("IsOpen");
    root.layout().expect("layout");
    take_log();
    CommandBar::add_closed_handler(&bar, log_closed, std::ptr::null_mut());
    let panel = uno_element::VisualTreeHelper::get_parent(&bar).expect("panel");
    let children = uno_element::Panel::children(&panel).expect("children");
    uno_element::UIElementCollection::clear(&children).expect("clear");
    root.pump();
    root.layout().expect("layout");
    assert!(CommandBar::is_open(&bar), "IsOpen survives the unload");
    assert!(!Popup::is_open(&overflow_popup(&bar)), "the overflow popup closed with the unload");
    assert!(uno_element::VisualTreeHelper::get_open_popups(&root.content_root()).is_empty(), "no stale dismiss layer");
    support::append_child(&panel, &bar);
    root.layout().expect("layout");
    root.pump();
    root.layout().expect("layout");
    assert!(CommandBar::is_open(&bar));
    assert!(Popup::is_open(&overflow_popup(&bar)), "the reloaded open bar reopens its overflow");
    assert!(take_log().is_empty(), "no Closed was raised");
}

/// Dynamic overflow (`MeasureOverrideForDynamicOverflow`): a bar too narrow for its primary
/// commands moves the last ones to the top of the overflow, with a separator before the
/// secondary commands, raising `DynamicOverflowItemsChanging` (AddingToOverflow); widening it
/// restores them (RemovingFromOverflow). Flagged edge: thresholds follow the C++ width math.
#[test]
fn dynamic_overflow_moves_primary_commands_on_resize_and_restores_them() {
    let bar = command_bar();
    let commands: Vec<_> = (0..4).map(|i| app_bar_button(&format!("P{i}"))).collect();
    for command in &commands {
        add_primary(&bar, command);
    }
    let secondary = app_bar_button("S");
    add_secondary(&bar, &secondary);
    take_log();
    CommandBar::add_dynamic_overflow_items_changing_handler(&bar, log_dynamic_overflow, std::ptr::null_mut());
    // 4 x 68 + 48 = 320 fits in 380.
    let root = live_bar(&bar, 380.0);
    assert_eq!(CommandBar::dynamic_primary_commands(&bar).len(), 4);
    assert!(take_log().is_empty());

    support::set_f64(&bar, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    for _ in 0..4 {
        root.layout().expect("layout");
    }
    let inline = CommandBar::dynamic_primary_commands(&bar);
    let overflow = CommandBar::dynamic_secondary_commands(&bar);
    assert!(inline.len() < 4, "commands moved out of the bar");
    let moved = 4 - inline.len();
    assert!(inline.iter().zip(&commands).all(|(a, b)| same(a, b)), "the first commands stay inline, in order");
    for (i, command) in commands[inline.len()..].iter().enumerate() {
        assert!(same(&overflow[i], command), "moved commands lead the overflow in PrimaryCommands order");
        assert!(AppBarButton::is_in_overflow(command));
        assert!(AppBarButton::use_overflow_style(command));
    }
    assert!(AppBarSeparator::is_app_bar_separator(&overflow[moved]), "a separator before the secondary commands");
    assert!(same(&overflow[moved + 1], &secondary));
    assert!(take_log().iter().all(|entry| entry == "DynamicOverflowItemsChanging:0"));

    support::set_f64(&bar, PROP_FRAMEWORKELEMENT_WIDTH, 390.0);
    for _ in 0..4 {
        root.layout().expect("layout");
    }
    assert_eq!(CommandBar::dynamic_primary_commands(&bar).len(), 4, "widening restores the commands");
    assert_eq!(CommandBar::dynamic_secondary_commands(&bar).len(), 1);
    assert!(!AppBarButton::use_overflow_style(&commands[3]));
    assert_eq!(take_log(), ["DynamicOverflowItemsChanging:1"]);
}

/// `DynamicOverflowOrder` sets move first (`FindMovablePrimaryCommandsFromOrderSet`), and
/// `IsDynamicOverflowEnabled = false` keeps every command inline.
#[test]
fn dynamic_overflow_order_and_disabled_dynamic_overflow() {
    let bar = command_bar();
    let commands: Vec<_> = (0..4).map(|i| app_bar_button(&format!("P{i}"))).collect();
    for command in &commands {
        add_primary(&bar, command);
    }
    AppBarButton::set_dynamic_overflow_order(&commands[0], 1);
    let root = live_bar(&bar, 380.0);
    support::set_f64(&bar, PROP_FRAMEWORKELEMENT_WIDTH, 280.0);
    for _ in 0..4 {
        root.layout().expect("layout");
    }
    let overflow = CommandBar::dynamic_secondary_commands(&bar);
    assert!(overflow.first().is_some_and(|first| same(first, &commands[0])), "the ordered command moves first");
    assert!(AppBarButton::is_in_overflow(&commands[0]));

    CommandBar::set_is_dynamic_overflow_enabled(&bar, false).expect("disable");
    root.layout().expect("layout");
    assert_eq!(CommandBar::dynamic_primary_commands(&bar).len(), 4, "disabling resets the moved commands");
    assert_eq!(current_state(&bar, "DynamicOverflowStates").as_deref(), Some("DynamicOverflowDisabled"));
}

/// `ClosedDisplayMode` picks the closed state and the closed height (`MeasureOverride`).
#[test]
fn closed_display_mode_states() {
    let bar = command_bar();
    add_primary(&bar, &app_bar_button("P"));
    let root = live_bar(&bar, 300.0);
    CommandBar::set_closed_display_mode(&bar, 1).expect("Minimal");
    root.layout().expect("layout");
    assert_eq!(current_state(&bar, "DisplayModeStates").as_deref(), Some("MinimalClosed"));
    CommandBar::set_closed_display_mode(&bar, 2).expect("Hidden");
    root.layout().expect("layout");
    assert_eq!(current_state(&bar, "DisplayModeStates").as_deref(), Some("HiddenClosed"));
    assert_eq!(support::arranged_rect(&bar).height, 0.0, "a closed Hidden bar takes no height");
    CommandBar::set_is_open(&bar, true).expect("open");
    assert_eq!(current_state(&bar, "DisplayModeStates").as_deref(), Some("HiddenOpenDown"));
}

/// The CommandBar reports `AppBarAutomationPeer` (WinUI has no CommandBar peer): ExpandCollapse
/// and Toggle drive `IsOpen`, and Window is reported only while open.
#[test]
fn command_bar_reports_the_app_bar_peer() {
    let bar = command_bar();
    add_secondary(&bar, &app_bar_button("S"));
    let _root = live_bar(&bar, 300.0);
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&bar).expect("peer");
    assert_eq!(AutomationPeer::get_class_name(&peer).expect("class"), "ApplicationBar");
    assert_eq!(AutomationPeer::get_localized_control_type(&peer).expect("type"), "app bar");
    assert!(AutomationPeer::get_pattern(&peer, PATTERN_WINDOW).expect("pattern").is_none(), "no Window while closed");
    let provider = AutomationPeer::get_pattern(&peer, PATTERN_EXPAND_COLLAPSE).expect("pattern").expect("ExpandCollapse");
    assert_eq!(expand_collapse::expand_collapse_state(&provider).expect("state"), 0, "Collapsed");
    expand_collapse::expand(&provider).expect("Expand");
    assert!(CommandBar::is_open(&bar));
    assert!(AutomationPeer::get_pattern(&peer, PATTERN_WINDOW).expect("pattern").is_some(), "Window while open");
    let toggle_provider = AutomationPeer::get_pattern(&peer, PATTERN_TOGGLE).expect("pattern").expect("Toggle");
    assert_eq!(toggle::toggle_state(&toggle_provider).expect("state"), 1, "On");
    toggle::toggle(&toggle_provider).expect("Toggle");
    assert!(!CommandBar::is_open(&bar));
}

/// Ported from Given_AppBarButton.Check_DataContext_Propagation: the page's DataContext reaches
/// the TextBlock content of a primary AppBarButton inside the CommandBar, which lays out with a
/// non-zero size. The Uno page (Frame navigation, XAML, a BitmapIcon) is code-built here.
#[test]
fn check_data_context_propagation() {
    let (root, page_grid, text_block, button) = data_context_page();
    page_grid
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_DATACONTEXT),
            my_context(),
        )
        .expect("DataContext");
    root.layout().expect("layout");
    assert_eq!(text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)), Value::Str("Archaeopteryx".into()));
    assert!(matches!(button.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(0)));
    assert_eq!(ContentControl::content(&button), Value::Object(text_block.clone()), "the TextBlock is the button's content");
    // Uno's `ActualWidth > 0` half relies on Uno's `Content` presenter falling back from `Icon`
    // to `Content` (AppBarButton.cs:15-30, "TODO Uno #19649"); the pinned WinUI template presents
    // only `Icon`, and Uno excludes this test on WinUI, so it is not asserted here.
}

/// Ported from Given_AppBarButton.Check_Binding_No_DataContext: with a null DataContext the
/// `Visibility` binding's `FallbackValue=Collapsed` applies.
#[test]
fn check_binding_no_data_context() {
    let (root, page_grid, _text_block, button) = data_context_page();
    page_grid
        .set_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_DATACONTEXT), Value::Null)
        .expect("DataContext");
    root.layout().expect("layout");
    assert!(matches!(button.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(1)), "Collapsed");
}

/// `MyContext` of Given_AppBarButton (a read-only object with `ButtonVisibility` and
/// `ButtonText`).
struct MyContext;

impl uno_binding::BindableObject for MyContext {
    fn get(&self, name: &str) -> Result<Option<Value>, uno_binding::SourceError> {
        Ok(match name {
            "ButtonVisibility" => Some(Value::Enum(0)),
            "ButtonText" => Some(Value::Str("Archaeopteryx".into())),
            _ => None,
        })
    }

    fn set(&self, _name: &str, _value: Value) -> Result<(), uno_binding::SourceError> {
        Err(uno_binding::SourceError::Unsupported)
    }

    fn subscribe(&self, _name: &str, _callback: uno_binding::PropertyChangeFn, _ctx: *mut c_void) -> u64 {
        0
    }

    fn unsubscribe(&self, _name: &str, _token: u64) {}
}

fn my_context() -> Value {
    Value::Object(uno_binding::ExternalObjectReference::wrap(std::rc::Rc::new(MyContext)))
}

/// `Page_With_AppBarButton_Visibility_Bound.xaml`: a Grid holding a CommandBar whose first
/// primary AppBarButton binds `Visibility` (FallbackValue Collapsed) and holds a TextBlock
/// bound to `ButtonText`.
fn data_context_page() -> (TestRoot, Strong<DependencyObject>, Strong<DependencyObject>, Strong<DependencyObject>) {
    let bar = command_bar();
    let button = app_bar_button("");
    let visibility = uno_binding::Binding::with_path("ButtonVisibility");
    uno_binding::Binding::set_fallback_value(&visibility, Value::Enum(1)).expect("FallbackValue");
    uno_binding::set_binding(&button, PropertyIndex(PROP_UIELEMENT_VISIBILITY), &visibility);
    let text_block = TextBlock::create();
    uno_binding::set_binding(&text_block, PropertyIndex(PROP_TEXTBLOCK_TEXT), &uno_binding::Binding::with_path("ButtonText"));
    ContentControl::set_content(&button, Value::Object(text_block.clone())).expect("Content");
    add_primary(&bar, &button);
    let order = app_bar_button("Order");
    add_primary(&bar, &order);
    let page_grid = Grid::create();
    support::append_child(&page_grid, &bar);
    let root = window();
    root.set_content(&page_grid);
    root.layout().expect("layout");
    root.pump();
    (root, page_grid, text_block, button)
}

// ---- Task 3: keyboard accelerators ----

const VK_Q: u32 = 81;

thread_local! {
    /// (accelerator, element) of each `KeyboardAccelerator.Invoked`.
    static INVOKED: RefCell<Vec<(usize, usize)>> = const { RefCell::new(Vec::new()) };
}

fn addr(element: &DependencyObject) -> usize {
    std::ptr::from_ref(element).addr()
}

extern "C" fn on_accelerator_invoked(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let invoked = args
        .payload::<uno_element::KeyboardAcceleratorInvokedEventArgs>()
        .expect("KeyboardAcceleratorInvokedEventArgs payload");
    let record = (
        invoked.keyboard_accelerator().map_or(0, |accelerator| addr(accelerator)),
        invoked.element().map_or(0, |element| addr(element)),
    );
    assert!(!invoked.handled(), "the accelerator arrives unhandled");
    INVOKED.with(|log| log.borrow_mut().push(record));
}

fn take_invoked() -> Vec<(usize, usize)> {
    INVOKED.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

/// `KeyboardAccelerator Modifiers='Control' Key='Q'` on `owner`, watched.
fn ctrl_q_accelerator(owner: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let accelerator = uno_element::KeyboardAccelerator::create();
    uno_element::KeyboardAccelerator::set_key(&accelerator, VK_Q).expect("Key");
    uno_element::KeyboardAccelerator::set_modifiers(&accelerator, uno_element::keyboard::VIRTUAL_KEY_MODIFIER_CONTROL)
        .expect("Modifiers");
    uno_element::KeyboardAcceleratorCollection::add(&UIElement::keyboard_accelerators(owner), &accelerator)
        .expect("KeyboardAccelerators");
    uno_element::KeyboardAccelerator::add_invoked_handler(&accelerator, on_accelerator_invoked, std::ptr::null_mut(), None);
    accelerator
}

/// The upstream page: a StackPanel with `FocusButton` and a CommandBar
/// (`OverflowButtonVisibility='Visible'`) holding `overflowButton` with the Ctrl+Q accelerator,
/// as a primary or a secondary command; keyboard focus starts on `FocusButton`.
fn accelerator_page(secondary: bool, collapsed: bool) -> (TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
    let root = window();
    let panel = StackPanel::create();
    let focus_button = Button::create();
    set_size(&focus_button, 80.0, 32.0);
    support::append_child(&panel, &focus_button);
    let bar = command_bar();
    CommandBar::set_overflow_button_visibility(&bar, 1).expect("OverflowButtonVisibility Visible");
    if collapsed {
        support::set_visibility(&bar, false);
    }
    let overflow_button = app_bar_button("overflowButton");
    if secondary {
        add_secondary(&bar, &overflow_button);
    } else {
        add_primary(&bar, &overflow_button);
    }
    let accelerator = ctrl_q_accelerator(&overflow_button);
    set_top_left(&bar);
    support::append_child(&panel, &bar);
    root.set_content(&panel);
    root.layout().expect("layout");
    root.pump();
    root.layout().expect("layout");
    assert!(UIElement::focus(&focus_button, FocusState::Keyboard), "FocusButton takes keyboard focus");
    take_invoked();
    (root, overflow_button, accelerator)
}

fn press_ctrl_q(root: &TestRoot) {
    let modifiers = uno_element::keyboard::VIRTUAL_KEY_MODIFIER_CONTROL;
    let down = InputEvent::new(InputKind::KeyDown, TS).with_key(VK_Q, 0x10, 1).with_modifiers(modifiers).with_flags(0);
    send(root, &down);
    let up = InputEvent::new(InputKind::KeyUp, TS).with_key(VK_Q, 0x10, 1).with_modifiers(modifiers).with_flags(0);
    send(root, &up);
}

/// Ported from KeyboardAcceleratorTests.ValidateKeyboardAcceleratorsWorkInCommandBarPrimaryCommands:
/// Ctrl+Q pressed with focus elsewhere invokes the primary AppBarButton's accelerator once, with
/// the button as the element and the args unhandled.
#[test]
fn validate_keyboard_accelerators_work_in_command_bar_primary_commands() {
    let (root, overflow_button, accelerator) = accelerator_page(false, false);
    press_ctrl_q(&root);
    assert_eq!(take_invoked(), vec![(addr(&accelerator), addr(&overflow_button))]);
}

/// Ported from KeyboardAcceleratorTests.ValidateKeyboardAcceleratorsNotInvokedSecondaryCommandsOfACollapsedCommandBar:
/// a secondary command's accelerator in a collapsed CommandBar is never invoked.
#[test]
fn validate_keyboard_accelerators_not_invoked_secondary_commands_of_acollapsed_command_bar() {
    let (root, _overflow_button, _accelerator) = accelerator_page(true, true);
    press_ctrl_q(&root);
    assert!(take_invoked().is_empty(), "no accelerator of a collapsed CommandBar is invoked");
}

/// `TrimPrimaryCommandSeparatorInOverflow` (CommandBar_Partial.cpp:3707-3739): a separator caught
/// in the moving set leaves the bar but does not enter the overflow; widening restores it.
#[test]
fn dynamic_overflow_trims_moving_separators() {
    let bar = command_bar();
    let p0 = app_bar_button("P0");
    let p1 = app_bar_button("P1");
    let separator = app_bar_separator();
    let p2 = app_bar_button("P2");
    for element in [&p0, &p1, &separator, &p2] {
        add_primary(&bar, element);
    }
    let root = live_bar(&bar, 380.0);
    assert_eq!(CommandBar::dynamic_primary_commands(&bar).len(), 4);
    support::set_f64(&bar, PROP_FRAMEWORKELEMENT_WIDTH, 150.0);
    for _ in 0..4 {
        root.layout().expect("layout");
    }
    let inline = CommandBar::dynamic_primary_commands(&bar);
    let overflow = CommandBar::dynamic_secondary_commands(&bar);
    assert!(overflow.iter().any(|element| same(element, &p2)), "the last command moved");
    assert!(!inline.iter().any(|element| same(element, &separator)), "the moving separator left the bar");
    assert!(!overflow.iter().any(|element| same(element, &separator)), "and did not enter the overflow");
    support::set_f64(&bar, PROP_FRAMEWORKELEMENT_WIDTH, 390.0);
    for _ in 0..4 {
        root.layout().expect("layout");
    }
    let inline = CommandBar::dynamic_primary_commands(&bar);
    assert_eq!(inline.len(), 4, "widening restores every command and the separator");
    assert!(same(&inline[2], &separator));
}
