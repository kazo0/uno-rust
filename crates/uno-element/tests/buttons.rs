//! The Phase 8 buttons family (08-02, CTRL-02): Button, HyperlinkButton, ToggleButton, CheckBox,
//! RadioButton and ToggleSwitch driven through `window_input` over code-built templates whose
//! state names are the WinUI `GoToState` literals. The real Fluent templates are exercised by
//! `crates/uno-theme-fluent/tests/template_contract.rs`.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToggleButton_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/components/controls/KeyDownUp/inc/ButtonBaseKeyProcess.h
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Button.cs

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::automation::automation_event_sink::automation_property;
use uno_element::automation::uia_pattern_provider::{self as patterns, PATTERN_INVOKE, PATTERN_TOGGLE};
use uno_element::automation::{AutomationError, AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::buttons::ToggleButton;
use uno_element::{
    Border, ButtonBase, Control, ControlTemplate, EventIndex, FocusState, Grid, RoutedEventArgs, TemplateContext,
    TemplateFactory, UIElement, VisualState, VisualStateGroup, VisualStateManager, activate, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_TOGGLEBUTTON_CHECKED, PROP_BORDER_BACKGROUND, EVENT_TOGGLEBUTTON_INDETERMINATE,
    EVENT_TOGGLEBUTTON_UNCHECKED, PROP_CONTENTCONTROL_CONTENT, PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_TOGGLEBUTTON_ISTHREESTATE, TYPE_TOGGLEBUTTON,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_types::{SizeF, Thickness};

const TS: u64 = 1_000_000;
const VK_ENTER: u32 = 13;
const VK_SPACE: u32 = 32;

// ---------------------------------------------------------------------------------------------
// Harness

thread_local! {
    static LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static STATE_NAMES: RefCell<Vec<Vec<&'static str>>> = const { RefCell::new(Vec::new()) };
}

fn take_log() -> Vec<&'static str> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

extern "C" fn log_event(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let label: &'static str = match ctx as usize {
        0 => "click",
        1 => "checked",
        2 => "unchecked",
        3 => "indeterminate",
        _ => "other",
    };
    LOG.with(|log| log.borrow_mut().push(label));
}

fn watch(element: &Strong<DependencyObject>, event: u32, label: usize) {
    UIElement::add_handler(element, EventIndex(event), log_event, label as *mut c_void, None, false);
}

/// `<Border x:Name="Root">` with one `VisualStateGroup` per entry of `groups`.
fn template_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    // A background makes the template hit-testable.
    root.set_value(PropertyIndex(PROP_BORDER_BACKGROUND), Value::Object(SolidColorBrush::from_string("#FF0000FF").expect("brush")))
        .expect("Background");
    cx.register_name("Root", &root).expect("register Root");
    let groups: Vec<Strong<DependencyObject>> = STATE_NAMES.with(|names| {
        names
            .borrow()
            .iter()
            .enumerate()
            .map(|(index, states)| {
                let group = VisualStateGroup::create_named(if index == 0 { "CommonStates" } else { "FocusStates" });
                for name in states {
                    VisualStateGroup::add_state(&group, &VisualState::create_named(name)).expect(name);
                }
                group
            })
            .collect()
    });
    VisualStateManager::set_visual_state_groups(&root, &groups).expect("groups");
    root
}

fn current_state(control: &DependencyObject, group: usize) -> Option<String> {
    let root = Control::template_root(control)?;
    let group = VisualStateManager::visual_state_groups(&root).into_iter().nth(group)?;
    VisualStateGroup::current_state(&group).and_then(|state| VisualState::name(&state))
}

/// A 200x200 root with `control` (100x100 at (20, 20)) templated with the `groups` states.
fn laid_out(control: Strong<DependencyObject>, type_index: u32, groups: &[&[&'static str]]) -> (support::TestRoot, Strong<DependencyObject>) {
    STATE_NAMES.with(|names| *names.borrow_mut() = groups.iter().map(|g| g.to_vec()).collect());
    let root = support::TestRoot::new(SizeF { width: 200.0, height: 200.0 }, 1.0);
    let grid = Grid::create();
    let template = ControlTemplate::create_for_target(TypeIndex(type_index), TemplateFactory::new(template_root));
    Control::set_template(&control, Some(&template)).expect("Template");
    support::set_f64(&control, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&control, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    support::set_enum(&control, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&control, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_thickness(&control, PROP_FRAMEWORKELEMENT_MARGIN, Thickness { left: 20.0, top: 20.0, right: 0.0, bottom: 0.0 });
    support::append_child(&grid, &control);
    root.set_content(&grid);
    root.layout().expect("layout");
    (root, control)
}

fn mouse(kind: InputKind, x: f64, y: f64, pressed: bool) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if pressed {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, TS).with_flags(flags)
}

fn key(kind: InputKind, key: u32) -> InputEvent<'static> {
    InputEvent::new(kind, TS).with_key(key, 0, 1)
}

fn send(root: &support::TestRoot, event: InputEvent<'_>) {
    window_input(&root.content_root(), &event).expect("valid input event");
}

fn click_at(root: &support::TestRoot, x: f64, y: f64) {
    send(root, mouse(InputKind::PointerMove, x, y, false));
    send(root, mouse(InputKind::PointerDown, x, y, true));
    send(root, mouse(InputKind::PointerUp, x, y, false));
}

fn press_key(root: &support::TestRoot, vk: u32) {
    send(root, key(InputKind::KeyDown, vk));
    send(root, key(InputKind::KeyUp, vk));
}

fn peer_of(element: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    FrameworkElementAutomationPeer::create_peer_for_element(element).expect("the control creates its peer")
}

fn set(element: &DependencyObject, property: u32, value: Value) {
    element.set_value(PropertyIndex(property), value).expect("set_value");
}

// ---------------------------------------------------------------------------------------------
// ToggleButton

const TOGGLE_STATES: &[&str] = &[
    "Normal", "PointerOver", "Pressed", "Disabled", "Checked", "CheckedPointerOver", "CheckedPressed",
    "CheckedDisabled", "Indeterminate", "IndeterminatePointerOver", "IndeterminatePressed", "IndeterminateDisabled",
];
const FOCUS_STATES: &[&str] = &["Focused", "Unfocused", "PointerFocused"];

fn toggle_button() -> (support::TestRoot, Strong<DependencyObject>) {
    let (root, button) = laid_out(ToggleButton::create(), TYPE_TOGGLEBUTTON, &[TOGGLE_STATES, FOCUS_STATES]);
    watch(&button, EVENT_BUTTONBASE_CLICK, 0);
    watch(&button, EVENT_TOGGLEBUTTON_CHECKED, 1);
    watch(&button, EVENT_TOGGLEBUTTON_UNCHECKED, 2);
    watch(&button, EVENT_TOGGLEBUTTON_INDETERMINATE, 3);
    take_log();
    (root, button)
}

#[test]
fn toggle_button_activates_by_name_unchecked_in_normal() {
    let button = activate("Microsoft.UI.Xaml.Controls.Primitives.ToggleButton").expect("ToggleButton activates");
    assert_eq!(button.type_index(), TypeIndex(TYPE_TOGGLEBUTTON));
    assert_eq!(ToggleButton::is_checked(&button), Some(false), "IsChecked defaults to false");
    let (_root, button) = toggle_button();
    assert_eq!(current_state(&button, 0).as_deref(), Some("Normal"));
    assert_eq!(current_state(&button, 1).as_deref(), Some("Unfocused"));
}

#[test]
fn toggle_button_click_checks_then_unchecks_raising_checked_before_click() {
    let (root, button) = toggle_button();
    click_at(&root, 50.0, 50.0);
    assert_eq!(ToggleButton::is_checked(&button), Some(true));
    assert_eq!(take_log(), vec!["checked", "click"], "OnToggle runs before ButtonBase::OnClick");
    assert_eq!(current_state(&button, 0).as_deref(), Some("CheckedPointerOver"));
    assert_eq!(current_state(&button, 1).as_deref(), Some("PointerFocused"), "the press focused it");

    click_at(&root, 50.0, 50.0);
    assert_eq!(ToggleButton::is_checked(&button), Some(false));
    assert_eq!(take_log(), vec!["unchecked", "click"]);
    send(&root, mouse(InputKind::PointerMove, 180.0, 180.0, false));
    assert_eq!(current_state(&button, 0).as_deref(), Some("Normal"));
}

#[test]
fn toggle_button_three_state_cycles_through_indeterminate() {
    let (root, button) = toggle_button();
    set(&button, PROP_TOGGLEBUTTON_ISTHREESTATE, Value::Bool(true));
    click_at(&root, 50.0, 50.0);
    click_at(&root, 50.0, 50.0);
    assert_eq!(ToggleButton::is_checked(&button), None, "checked -> indeterminate under IsThreeState");
    assert_eq!(current_state(&button, 0).as_deref(), Some("IndeterminatePointerOver"));
    click_at(&root, 50.0, 50.0);
    assert_eq!(ToggleButton::is_checked(&button), Some(false), "indeterminate -> unchecked");
    assert_eq!(take_log(), vec!["checked", "click", "indeterminate", "click", "unchecked", "click"]);

    // Without IsThreeState a programmatic null still shows the indeterminate state.
    set(&button, PROP_TOGGLEBUTTON_ISTHREESTATE, Value::Bool(false));
    ToggleButton::set_is_checked(&button, None).expect("IsChecked = null");
    send(&root, mouse(InputKind::PointerMove, 180.0, 180.0, false));
    assert_eq!(current_state(&button, 0).as_deref(), Some("Indeterminate"));
}

#[test]
fn toggle_button_space_and_enter_toggle_through_the_keyboard() {
    let (root, button) = toggle_button();
    assert!(UIElement::focus(&button, FocusState::Keyboard));
    send(&root, key(InputKind::KeyDown, VK_SPACE));
    assert!(ButtonBase::is_pressed(&button), "Space presses the button");
    assert_eq!(current_state(&button, 0).as_deref(), Some("Pressed"));
    assert_eq!(current_state(&button, 1).as_deref(), Some("Focused"));
    assert_eq!(ToggleButton::is_checked(&button), Some(false), "ClickMode.Release waits for the key up");
    send(&root, key(InputKind::KeyUp, VK_SPACE));
    assert_eq!(ToggleButton::is_checked(&button), Some(true));
    assert!(!ButtonBase::is_pressed(&button));
    press_key(&root, VK_ENTER);
    assert_eq!(ToggleButton::is_checked(&button), Some(false), "ToggleButton accepts Enter (Initialize)");
    assert_eq!(take_log(), vec!["checked", "click", "unchecked", "click"]);

    set(&button, PROP_CONTROL_ISENABLED, Value::Bool(false));
    press_key(&root, VK_SPACE);
    assert_eq!(ToggleButton::is_checked(&button), Some(false), "a disabled button ignores the keyboard");
}

#[test]
fn toggle_button_disabled_goes_to_the_checked_disabled_state() {
    let (_root, button) = toggle_button();
    ToggleButton::set_is_checked(&button, Some(true)).expect("IsChecked");
    set(&button, PROP_CONTROL_ISENABLED, Value::Bool(false));
    assert_eq!(current_state(&button, 0).as_deref(), Some("CheckedDisabled"));
    ToggleButton::set_is_checked(&button, None).expect("IsChecked");
    assert_eq!(current_state(&button, 0).as_deref(), Some("IndeterminateDisabled"));
}

#[test]
fn toggle_button_without_content_still_toggles() {
    let (root, button) = toggle_button();
    assert_eq!(button.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT)), Value::Null);
    assert!(Control::template_root(&button).is_some(), "the template root renders with no content");
    click_at(&root, 50.0, 50.0);
    assert_eq!(ToggleButton::is_checked(&button), Some(true));
}

#[test]
fn toggle_button_peer_reports_the_toggle_pattern_and_toggles() {
    let (_root, button) = toggle_button();
    let peer = peer_of(&button);
    assert_eq!(AutomationPeer::get_class_name(&peer), Ok("ToggleButton".to_owned()));
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(0), "AutomationControlType.Button");
    assert!(AutomationPeer::get_pattern(&peer, PATTERN_INVOKE).expect("GetPattern").is_none());
    let toggle = AutomationPeer::get_pattern(&peer, PATTERN_TOGGLE).expect("GetPattern").expect("Toggle");
    assert_eq!(patterns::toggle::toggle_state(&toggle), Ok(0), "ToggleState.Off");
    patterns::toggle::toggle(&toggle).expect("Toggle");
    assert_eq!(ToggleButton::is_checked(&button), Some(true));
    assert_eq!(patterns::toggle::toggle_state(&toggle), Ok(1), "ToggleState.On");
    assert_eq!(take_log(), vec!["checked", "click"], "Toggle runs the virtual OnClick");
    ToggleButton::set_is_checked(&button, None).expect("IsChecked");
    assert_eq!(patterns::toggle::toggle_state(&toggle), Ok(2), "ToggleState.Indeterminate");

    set(&button, PROP_CONTROL_ISENABLED, Value::Bool(false));
    assert_eq!(patterns::toggle::toggle(&toggle), Err(AutomationError::ElementNotEnabled));
}

#[test]
fn toggle_button_peer_raises_toggle_state_changes_to_listeners() {
    use uno_element::automation::automation_event_sink::{
        AutomationEventSinkFns, register_automation_event_sink, unregister_automation_event_sink,
    };
    thread_local! {
        static CHANGES: RefCell<Vec<(u8, i64, i64)>> = const { RefCell::new(Vec::new()) };
    }
    fn on_property_changed(_ctx: usize, _peer: &Strong<DependencyObject>, property: u8, old: &Value, new: &Value) {
        let state = |value: &Value| if let Value::Enum(state) = value { *state } else { -1 };
        CHANGES.with(|changes| changes.borrow_mut().push((property, state(old), state(new))));
    }
    fn listens(_ctx: usize, event: i64) -> bool {
        event == uno_element::automation::automation_event_sink::EVENT_PROPERTY_CHANGED
    }
    fn on_event(_ctx: usize, _peer: &Strong<DependencyObject>, _event: i64) {}
    fn on_structure_changed(_ctx: usize, _peer: &Strong<DependencyObject>, _change: i64, _child: Option<&Strong<DependencyObject>>) {}
    fn on_invalidate_peer(_ctx: usize, _peer: &Strong<DependencyObject>) {}
    static SINK: AutomationEventSinkFns = AutomationEventSinkFns {
        listener_exists: listens,
        on_event,
        on_property_changed,
        on_structure_changed,
        on_invalidate_peer,
    };
    let (_root, button) = toggle_button();
    let sink = register_automation_event_sink(&SINK, 0);
    ToggleButton::set_is_checked(&button, Some(true)).expect("IsChecked");
    ToggleButton::set_is_checked(&button, None).expect("IsChecked");
    unregister_automation_event_sink(sink);
    let changes = CHANGES.with(|changes| changes.borrow().clone());
    assert_eq!(
        changes,
        vec![(automation_property::TOGGLE_STATE, 0, 1), (automation_property::TOGGLE_STATE, 1, 2)]
    );
}

#[test]
fn toggle_button_peer_does_not_keep_the_control_alive() {
    let peer = {
        let button = ToggleButton::create();
        peer_of(&button)
    };
    let toggle = AutomationPeer::get_pattern_core(&peer, PATTERN_TOGGLE).expect("GetPatternCore").expect("Toggle");
    assert_eq!(patterns::toggle::toggle_state(&toggle), Err(AutomationError::ElementNotAvailable));
}
