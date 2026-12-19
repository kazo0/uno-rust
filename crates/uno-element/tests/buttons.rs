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

// ---------------------------------------------------------------------------------------------
// Button: ClickMode, keyboard, Command, Flyout and ButtonAutomationPeer

use std::cell::Cell;

use uno_element::buttons::{HyperlinkButton, ICommand, ICommandFns};
use uno_element::{Button, ContentPresenter, Flyout, FlyoutBase, TextBlock};
use uno_meta::tables::{
    EVENT_UIELEMENT_DOUBLETAPPED, EVENT_UIELEMENT_POINTERPRESSED, PROP_BUTTON_FLYOUT, PROP_BUTTONBASE_CLICKMODE,
    PROP_BUTTONBASE_COMMAND, PROP_BUTTONBASE_COMMANDPARAMETER, PROP_TEXTBLOCK_TEXTDECORATIONS, TYPE_BUTTON,
    TYPE_HYPERLINKBUTTON, TYPE_XAMLUICOMMAND,
};
use uno_props::ClassVTable;

const BUTTON_STATES: &[&str] = &["Normal", "PointerOver", "Pressed", "Disabled"];

fn button() -> (support::TestRoot, Strong<DependencyObject>) {
    let (root, button) = laid_out(Button::create(), TYPE_BUTTON, &[BUTTON_STATES, FOCUS_STATES]);
    watch(&button, EVENT_BUTTONBASE_CLICK, 0);
    take_log();
    (root, button)
}

fn touch(kind: InputKind, x: f64, y: f64, ts_ns: u64) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if kind == InputKind::PointerDown || kind == InputKind::PointerMove {
        // A touch contact is the first button (POINTER_FLAG_FIRSTBUTTON), as the Win32 host maps it.
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    let event = InputEvent::new(kind, ts_ns).with_pointer(42, PointerDeviceKind::Touch, x, y).with_flags(flags);
    if kind == InputKind::PointerDown || kind == InputKind::PointerMove { event.with_pressure(1.0) } else { event }
}

#[test]
fn button_click_modes_press_and_hover() {
    let (root, button) = button();
    set(&button, PROP_BUTTONBASE_CLICKMODE, Value::Enum(1));
    send(&root, mouse(InputKind::PointerMove, 50.0, 50.0, false));
    send(&root, mouse(InputKind::PointerDown, 50.0, 50.0, true));
    assert_eq!(take_log(), vec!["click"], "ClickMode.Press clicks on the press");
    send(&root, mouse(InputKind::PointerUp, 50.0, 50.0, false));
    assert!(take_log().is_empty());
    send(&root, mouse(InputKind::PointerMove, 180.0, 180.0, false));

    set(&button, PROP_BUTTONBASE_CLICKMODE, Value::Enum(2));
    send(&root, mouse(InputKind::PointerMove, 50.0, 50.0, false));
    assert_eq!(take_log(), vec!["click"], "ClickMode.Hover clicks on enter");
    assert!(UIElement::focus(&button, FocusState::Keyboard));
    press_key(&root, VK_SPACE);
    assert!(take_log().is_empty(), "ClickMode.Hover ignores the keyboard");
}

#[test]
fn button_space_and_enter_click_on_key_up_and_another_key_cancels() {
    let (root, button) = button();
    assert!(UIElement::focus(&button, FocusState::Keyboard));
    send(&root, key(InputKind::KeyDown, VK_ENTER));
    assert!(ButtonBase::is_pressed(&button));
    send(&root, key(InputKind::KeyDown, VK_ENTER));
    assert!(take_log().is_empty(), "the repeated key down is ignored");
    send(&root, key(InputKind::KeyUp, VK_ENTER));
    assert_eq!(take_log(), vec!["click"]);

    send(&root, key(InputKind::KeyDown, VK_SPACE));
    send(&root, key(InputKind::KeyDown, 65));
    assert!(!ButtonBase::is_pressed(&button), "another key releases the keyboard press");
    send(&root, key(InputKind::KeyUp, VK_SPACE));
    assert!(take_log().is_empty(), "no click once the press was cancelled");

    set(&button, PROP_BUTTONBASE_CLICKMODE, Value::Enum(1));
    send(&root, key(InputKind::KeyDown, VK_SPACE));
    assert_eq!(take_log(), vec!["click"], "ClickMode.Press clicks on the key down");
    send(&root, key(InputKind::KeyUp, VK_SPACE));
    assert!(take_log().is_empty());
}

#[test]
fn button_lost_focus_clears_a_keyboard_press() {
    let (root, button) = button();
    let other = Button::create();
    let grid = uno_element::VisualTreeHelper::get_parent(&button).expect("grid");
    support::append_child(&grid, &other);
    root.layout().expect("layout");
    assert!(UIElement::focus(&button, FocusState::Keyboard));
    send(&root, key(InputKind::KeyDown, VK_SPACE));
    assert!(ButtonBase::is_pressed(&button));
    assert!(UIElement::focus(&other, FocusState::Keyboard));
    assert!(!ButtonBase::is_pressed(&button), "OnLostFocus clears IsPressed");
    assert_eq!(current_state(&button, 1).as_deref(), Some("Unfocused"));
    send(&root, key(InputKind::KeyUp, VK_SPACE));
    assert!(take_log().is_empty());
}

thread_local! {
    static CAN_EXECUTE: Cell<bool> = const { Cell::new(true) };
    static EXECUTED: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
}

fn can_execute(_command: &Strong<DependencyObject>, _parameter: &Value) -> bool {
    CAN_EXECUTE.with(Cell::get)
}

fn execute(_command: &Strong<DependencyObject>, parameter: &Value) {
    EXECUTED.with(|executed| executed.borrow_mut().push(parameter.clone()));
}

static COMMAND_FNS: ICommandFns = ICommandFns { can_execute, execute };
static COMMAND_VTABLE: ClassVTable =
    ClassVTable { type_index: TypeIndex(TYPE_XAMLUICOMMAND), overrides: Some(&COMMAND_FNS), ..ClassVTable::EMPTY };

fn command() -> Strong<DependencyObject> {
    CAN_EXECUTE.with(|can| can.set(true));
    EXECUTED.with(|executed| executed.borrow_mut().clear());
    DependencyObject::new(&COMMAND_VTABLE)
}

fn executed() -> Vec<Value> {
    EXECUTED.with(|executed| std::mem::take(&mut *executed.borrow_mut()))
}

#[test]
fn button_command_executes_with_its_parameter_after_click() {
    let (root, button) = button();
    let command = command();
    set(&button, PROP_BUTTONBASE_COMMAND, Value::Object(command.clone()));
    set(&button, PROP_BUTTONBASE_COMMANDPARAMETER, Value::Str("42".into()));
    assert!(ButtonBase::command(&button).is_some_and(|c| c.ptr_eq(&command)));
    click_at(&root, 50.0, 50.0);
    assert_eq!(take_log(), vec!["click"]);
    assert_eq!(executed(), vec![Value::Str("42".into())]);
}

#[test]
fn button_command_that_cannot_execute_disables_the_button_until_can_execute_changed() {
    let (root, button) = button();
    let command = command();
    CAN_EXECUTE.with(|can| can.set(false));
    set(&button, PROP_BUTTONBASE_COMMAND, Value::Object(command.clone()));
    assert_eq!(current_state(&button, 0).as_deref(), Some("Disabled"), "UpdateCanExecute suppresses IsEnabled");
    click_at(&root, 50.0, 50.0);
    assert!(take_log().is_empty() && executed().is_empty(), "a suppressed button ignores input");

    CAN_EXECUTE.with(|can| can.set(true));
    ICommand::raise_can_execute_changed(&command);
    assert_ne!(current_state(&button, 0).as_deref(), Some("Disabled"));
    click_at(&root, 50.0, 50.0);
    assert_eq!(take_log(), vec!["click"]);
    assert_eq!(executed().len(), 1);

    // Clearing the command lifts the suppression and detaches the CanExecuteChanged handler.
    set(&button, PROP_BUTTONBASE_COMMAND, Value::Null);
    CAN_EXECUTE.with(|can| can.set(false));
    ICommand::raise_can_execute_changed(&command);
    assert_ne!(current_state(&button, 0).as_deref(), Some("Disabled"));
}

#[test]
fn button_click_opens_its_flyout() {
    let (root, button) = button();
    let flyout = Flyout::create();
    set(&button, PROP_BUTTON_FLYOUT, Value::Object(flyout.clone()));
    click_at(&root, 50.0, 50.0);
    assert_eq!(take_log(), vec!["click"]);
    assert!(FlyoutBase::is_open(&flyout), "OpenAssociatedFlyout shows the flyout at the button");
    FlyoutBase::hide(&flyout);
}

#[test]
fn button_peer_invokes_click_command_and_flyout() {
    let (_root, button) = button();
    let command = command();
    set(&button, PROP_BUTTONBASE_COMMAND, Value::Object(command));
    let peer = peer_of(&button);
    assert_eq!(AutomationPeer::get_class_name(&peer), Ok("Button".to_owned()));
    let invoke = AutomationPeer::get_pattern(&peer, PATTERN_INVOKE).expect("GetPattern").expect("Invoke");
    patterns::invoke::invoke(&invoke).expect("Invoke");
    assert_eq!(take_log(), vec!["click"]);
    assert_eq!(executed().len(), 1);
    CAN_EXECUTE.with(|can| can.set(false));
    set(&button, PROP_BUTTONBASE_COMMANDPARAMETER, Value::I32(1));
    assert_eq!(patterns::invoke::invoke(&invoke), Err(AutomationError::ElementNotEnabled), "the command disables it");
}

#[test]
fn button_peer_raises_invoke_pattern_on_invoked_before_click() {
    use uno_element::automation::automation_event_sink::{
        AutomationEventSinkFns, EVENT_INVOKE_PATTERN_ON_INVOKED, register_automation_event_sink,
        unregister_automation_event_sink,
    };
    fn listens(_ctx: usize, event: i64) -> bool {
        event == EVENT_INVOKE_PATTERN_ON_INVOKED
    }
    fn on_event(_ctx: usize, _peer: &Strong<DependencyObject>, _event: i64) {
        LOG.with(|log| log.borrow_mut().push("invoked"));
    }
    fn on_property_changed(_ctx: usize, _peer: &Strong<DependencyObject>, _property: u8, _old: &Value, _new: &Value) {}
    fn on_structure_changed(_ctx: usize, _peer: &Strong<DependencyObject>, _change: i64, _child: Option<&Strong<DependencyObject>>) {}
    fn on_invalidate_peer(_ctx: usize, _peer: &Strong<DependencyObject>) {}
    static SINK: AutomationEventSinkFns =
        AutomationEventSinkFns { listener_exists: listens, on_event, on_property_changed, on_structure_changed, on_invalidate_peer };
    let (root, _button) = button();
    let sink = register_automation_event_sink(&SINK, 0);
    click_at(&root, 50.0, 50.0);
    unregister_automation_event_sink(sink);
    assert_eq!(take_log(), vec!["invoked", "click"], "Button::OnClick raises InvokePatternOnInvoked first");
}

// Ported Given_Button rows ----------------------------------------------------------------------

#[test]
fn when_tapped_pointer_pressed_is_not_raised() {
    extern "C" fn pressed(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
        LOG.with(|log| log.borrow_mut().push("pressed"));
    }
    let (root, button) = button();
    UIElement::add_handler(&button, EventIndex(EVENT_UIELEMENT_POINTERPRESSED), pressed, std::ptr::null_mut(), None, false);
    for ts in [TS, 3 * TS] {
        send(&root, touch(InputKind::PointerDown, 50.0, 50.0, ts));
        send(&root, touch(InputKind::PointerUp, 50.0, 50.0, ts + TS));
    }
    let log = take_log();
    assert!(!log.contains(&"pressed"), "ButtonBase handles PointerPressed before app handlers: {log:?}");
    assert_eq!(log, vec!["click", "click"]);
}

#[test]
fn when_touch_hold_without_context_flyout_then_click() {
    let (root, _button) = button();
    send(&root, touch(InputKind::PointerDown, 50.0, 50.0, TS));
    root.pump_at(1_000 * TS);
    send(&root, touch(InputKind::PointerUp, 50.0, 50.0, 1_000 * TS));
    assert_eq!(take_log(), vec!["click"], "a hold that opens no menu still clicks once");
}

#[test]
fn when_button_does_not_stay_pressed_during_async_click_handler() {
    thread_local! {
        static STATE_IN_CLICK: RefCell<Option<String>> = const { RefCell::new(None) };
        static BUTTON: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    }
    extern "C" fn on_click(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
        let button = BUTTON.with(|button| button.borrow().clone()).expect("button");
        STATE_IN_CLICK.with(|state| *state.borrow_mut() = current_state(&button, 0));
    }
    let (root, button) = button();
    BUTTON.with(|slot| *slot.borrow_mut() = Some(button.clone()));
    UIElement::add_handler(&button, EventIndex(EVENT_BUTTONBASE_CLICK), on_click, std::ptr::null_mut(), None, false);
    send(&root, mouse(InputKind::PointerMove, 50.0, 50.0, false));
    send(&root, mouse(InputKind::PointerDown, 50.0, 50.0, true));
    assert_eq!(current_state(&button, 0).as_deref(), Some("Pressed"));
    send(&root, mouse(InputKind::PointerUp, 50.0, 50.0, false));
    let in_click = STATE_IN_CLICK.with(|state| state.borrow_mut().take());
    assert_eq!(in_click.as_deref(), Some("PointerOver"), "IsPressed clears before Click is raised");
    BUTTON.with(|slot| slot.borrow_mut().take());
}

#[test]
fn when_double_tap_timing() {
    extern "C" fn double_tapped(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
        LOG.with(|log| log.borrow_mut().push("double"));
    }
    let (root, button) = button();
    UIElement::add_handler(&button, EventIndex(EVENT_UIELEMENT_DOUBLETAPPED), double_tapped, std::ptr::null_mut(), None, false);
    let ms = 1_000_000u64;
    let mut now = 10_000 * ms;
    let mut taps = |gap_ms: u64| {
        // First tap long after the previous pair, then a second tap `gap_ms` after it.
        now += 10_000 * ms;
        send(&root, touch(InputKind::PointerDown, 50.0, 50.0, now));
        send(&root, touch(InputKind::PointerUp, 50.0, 50.0, now + ms));
        now += ms + gap_ms * ms;
        send(&root, touch(InputKind::PointerDown, 50.0, 50.0, now));
        send(&root, touch(InputKind::PointerUp, 50.0, 50.0, now + ms));
        now += ms;
        take_log().iter().filter(|entry| **entry == "double").count()
    };
    assert_eq!(taps(1), 1);
    assert_eq!(taps(200), 1);
    assert_eq!(taps(400), 1);
    assert_eq!(taps(501), 0, "past the double-tap delay the second tap is a new tap");
}

// Ported Given_AccessibleButton rows ------------------------------------------------------------

fn loaded_button_with_content(content: &str) -> (support::TestRoot, Strong<DependencyObject>) {
    let (root, button) = button();
    set(&button, PROP_CONTENTCONTROL_CONTENT, Value::Str(content.into()));
    (root, button)
}

#[test]
fn when_button_is_focusable_then_has_tabindex() {
    let (_root, button) = loaded_button_with_content("Click Me");
    let peer = peer_of(&button);
    assert_eq!(AutomationPeer::is_keyboard_focusable(&peer), Ok(true));
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(0));
}

#[test]
fn when_button_is_invoked_then_click_handler_fires() {
    let (_root, button) = loaded_button_with_content("Submit");
    let invoke = AutomationPeer::get_pattern(&peer_of(&button), PATTERN_INVOKE).expect("GetPattern").expect("Invoke");
    patterns::invoke::invoke(&invoke).expect("Invoke");
    assert_eq!(take_log(), vec!["click"]);
}

#[test]
fn when_button_is_disabled_then_aria_disabled_is_true() {
    let (_root, button) = loaded_button_with_content("Disabled Button");
    set(&button, PROP_CONTROL_ISENABLED, Value::Bool(false));
    assert_eq!(AutomationPeer::is_enabled(&peer_of(&button)), Ok(false));
}

#[test]
fn when_button_created_then_has_button_control_type() {
    let (_root, button) = loaded_button_with_content("Test");
    assert_eq!(AutomationPeer::get_automation_control_type(&peer_of(&button)), Ok(0), "AutomationControlType.Button");
}

#[test]
fn when_button_has_automation_name_then_name_is_exposed() {
    let (_root, button) = loaded_button_with_content("Click");
    uno_element::automation::automation_properties::set_name(&button, "Submit Form").expect("Name");
    assert_eq!(AutomationPeer::get_name(&peer_of(&button)), Ok("Submit Form".to_owned()));
    let (_root, plain) = loaded_button_with_content("Click");
    assert_eq!(AutomationPeer::get_name(&peer_of(&plain)), Ok("Click".to_owned()), "the content is the fallback name");
}

#[test]
fn when_button_created_then_supports_invoke_pattern() {
    let (_root, button) = loaded_button_with_content("Test");
    let pattern = AutomationPeer::get_pattern(&peer_of(&button), PATTERN_INVOKE).expect("GetPattern");
    assert!(pattern.is_some_and(|provider| patterns::provides(&provider, PATTERN_INVOKE)));
}

// ---------------------------------------------------------------------------------------------
// HyperlinkButton

/// `<Border><ContentPresenter x:Name="ContentPresenter" Content="{TemplateBinding Content}"/></Border>`
/// with the HyperlinkButton CommonStates.
fn hyperlink_template_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = template_root(cx);
    let presenter = ContentPresenter::create();
    cx.register_name("ContentPresenter", &presenter).expect("register ContentPresenter");
    Border::set_child(&root, Some(&presenter)).expect("Child");
    root
}

fn hyperlink_button(content: Value) -> (support::TestRoot, Strong<DependencyObject>) {
    STATE_NAMES.with(|names| *names.borrow_mut() = vec![BUTTON_STATES.to_vec(), FOCUS_STATES.to_vec()]);
    let root = support::TestRoot::new(SizeF { width: 200.0, height: 200.0 }, 1.0);
    let grid = Grid::create();
    let button = HyperlinkButton::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_HYPERLINKBUTTON), TemplateFactory::new(hyperlink_template_root));
    Control::set_template(&button, Some(&template)).expect("Template");
    set(&button, PROP_CONTENTCONTROL_CONTENT, content);
    support::append_child(&grid, &button);
    root.set_content(&grid);
    root.layout().expect("layout");
    watch(&button, EVENT_BUTTONBASE_CLICK, 0);
    take_log();
    (root, button)
}

fn presented_text_block(button: &DependencyObject) -> Strong<DependencyObject> {
    let presenter = Control::get_template_child(button, "ContentPresenter").expect("ContentPresenter part");
    ContentPresenter::child(&presenter).expect("presented TextBlock")
}

fn with_underline_resource<R>(visible: Option<bool>, f: impl FnOnce() -> R) -> R {
    let resources = uno_styling::Application::resources();
    let key = uno_styling::ResourceKey::string("HyperlinkUnderlineVisible");
    uno_styling::ResourceDictionary::remove(&resources, &key);
    if let Some(visible) = visible {
        uno_styling::ResourceDictionary::insert(&resources, key.clone(), Value::Bool(visible));
    }
    let result = f();
    uno_styling::ResourceDictionary::remove(&resources, &key);
    result
}

#[test]
fn hyperlink_button_activates_clicks_and_reports_hyperlink_peer() {
    let button = activate("Microsoft.UI.Xaml.Controls.HyperlinkButton").expect("HyperlinkButton activates");
    assert_eq!(button.type_index(), TypeIndex(TYPE_HYPERLINKBUTTON));
    let (root, button) = hyperlink_button(Value::Str("Uno".into()));
    let uri = uno_types::Uri::parse("https://platform.uno/").expect("uri");
    HyperlinkButton::set_navigate_uri(&button, Some(uri.clone()));
    assert_eq!(HyperlinkButton::navigate_uri(&button), Some(uri));
    assert_eq!(current_state(&button, 0).as_deref(), Some("Normal"));
    click_at(&root, 10.0, 10.0);
    assert_eq!(take_log(), vec!["click"]);
    assert_eq!(current_state(&button, 0).as_deref(), Some("PointerOver"));

    let peer = peer_of(&button);
    assert_eq!(AutomationPeer::get_class_name(&peer), Ok("Hyperlink".to_owned()));
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(5), "AutomationControlType.Hyperlink");
    assert_eq!(AutomationPeer::get_name(&peer), Ok("Uno".to_owned()));
    let invoke = AutomationPeer::get_pattern(&peer, PATTERN_INVOKE).expect("GetPattern").expect("Invoke");
    patterns::invoke::invoke(&invoke).expect("Invoke");
    assert_eq!(take_log(), vec!["click"]);
    assert!(UIElement::focus(&button, FocusState::Keyboard));
    press_key(&root, VK_ENTER);
    assert_eq!(take_log(), vec!["click"], "HyperlinkButton accepts Enter");
}

#[test]
fn when_hyperlink_underline_visible_is_false_implicit_content_should_not_be_underlined() {
    with_underline_resource(Some(false), || {
        let (_root, implicit) = hyperlink_button(Value::Str("Implicit".into()));
        let text = presented_text_block(&implicit);
        assert!(ContentPresenter::has_generated_text_block(&Control::get_template_child(&implicit, "ContentPresenter").expect("part")));
        assert_eq!(text.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXTDECORATIONS)), Value::Enum(0), "TextDecorations.None");

        let explicit_text = TextBlock::create();
        let (_root, explicit) = hyperlink_button(Value::Object(explicit_text.clone()));
        assert!(presented_text_block(&explicit).ptr_eq(&explicit_text));
        assert_eq!(explicit_text.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXTDECORATIONS)), Value::Enum(0));
    });
}

#[test]
fn when_hyperlink_underline_visible_is_true_implicit_content_should_be_underlined() {
    with_underline_resource(Some(true), || {
        let (_root, implicit) = hyperlink_button(Value::Str("Implicit".into()));
        assert_eq!(
            presented_text_block(&implicit).get_value(PropertyIndex(PROP_TEXTBLOCK_TEXTDECORATIONS)),
            Value::Enum(1),
            "TextDecorations.Underline"
        );
        let explicit_text = TextBlock::create();
        let (_root, _explicit) = hyperlink_button(Value::Object(explicit_text.clone()));
        assert_eq!(explicit_text.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXTDECORATIONS)), Value::Enum(0), "explicit content is untouched");
    });
    // A missing resource falls back to the underline (UnderlineVisibleResourceDirective).
    with_underline_resource(None, || {
        let (_root, implicit) = hyperlink_button(Value::Str("Implicit".into()));
        assert_eq!(presented_text_block(&implicit).get_value(PropertyIndex(PROP_TEXTBLOCK_TEXTDECORATIONS)), Value::Enum(1));
    });
}
