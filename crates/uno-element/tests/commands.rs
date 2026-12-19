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

use std::cell::Cell;
use std::ffi::c_void;

use support::TestRoot;
use uno_base::Strong;
use uno_element::automation::uia_pattern_provider::{
    PATTERN_EXPAND_COLLAPSE, PATTERN_INVOKE, PATTERN_TOGGLE, invoke, toggle,
};
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::commands::{AppBarButton, AppBarSeparator, AppBarToggleButton};
use uno_element::{
    ContentPresenter, Control, ControlTemplate, EventIndex, Grid, RoutedEventArgs, TemplateContext,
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
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_TEXTBLOCK_TEXT, TYPE_APPBARBUTTON,
    TYPE_APPBARSEPARATOR, TYPE_APPBARTOGGLEBUTTON,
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
