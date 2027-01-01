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
    support::drain_posted_work();
    send(&root, key(InputKind::KeyDown, VK_SPACE));
    assert!(ButtonBase::is_pressed(&button));
    assert!(UIElement::focus(&other, FocusState::Keyboard));
    support::drain_posted_work();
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

// ---------------------------------------------------------------------------------------------
// CheckBox

use uno_element::StackPanel;
use uno_element::automation::uia_pattern_provider::PATTERN_SELECTION_ITEM;
use uno_element::buttons::{CheckBox, RadioButton, ToggleSwitch, ToggleSwitchTemplateSettings};
use uno_meta::tables::{
    EVENT_TOGGLESWITCH_TOGGLED, PROP_RADIOBUTTON_GROUPNAME, PROP_TOGGLESWITCH_HEADER, PROP_TOGGLESWITCH_ISON,
    PROP_TOGGLESWITCH_OFFCONTENT, PROP_TOGGLESWITCH_ONCONTENT, PROP_UIELEMENT_VISIBILITY, TYPE_CHECKBOX,
    TYPE_RADIOBUTTON, TYPE_TOGGLESWITCH,
};

const COMBINED_STATES: &[&str] = &[
    "UncheckedNormal", "UncheckedPointerOver", "UncheckedPressed", "UncheckedDisabled", "CheckedNormal",
    "CheckedPointerOver", "CheckedPressed", "CheckedDisabled", "IndeterminateNormal", "IndeterminatePointerOver",
    "IndeterminatePressed", "IndeterminateDisabled",
];
const VK_ADD: u32 = 107;
const VK_SUBTRACT: u32 = 109;

fn check_box(groups: &[&[&'static str]]) -> (support::TestRoot, Strong<DependencyObject>) {
    let (root, check_box) = laid_out(CheckBox::create(), TYPE_CHECKBOX, groups);
    watch(&check_box, EVENT_BUTTONBASE_CLICK, 0);
    watch(&check_box, EVENT_TOGGLEBUTTON_CHECKED, 1);
    watch(&check_box, EVENT_TOGGLEBUTTON_UNCHECKED, 2);
    take_log();
    (root, check_box)
}

#[test]
fn check_box_drives_the_combined_states() {
    let button = activate("Microsoft.UI.Xaml.Controls.CheckBox").expect("CheckBox activates");
    assert_eq!(button.type_index(), TypeIndex(TYPE_CHECKBOX));
    let (root, check_box) = check_box(&[COMBINED_STATES, FOCUS_STATES]);
    assert_eq!(current_state(&check_box, 0).as_deref(), Some("UncheckedNormal"));
    send(&root, mouse(InputKind::PointerMove, 50.0, 50.0, false));
    assert_eq!(current_state(&check_box, 0).as_deref(), Some("UncheckedPointerOver"));
    send(&root, mouse(InputKind::PointerDown, 50.0, 50.0, true));
    assert_eq!(current_state(&check_box, 0).as_deref(), Some("UncheckedPressed"));
    send(&root, mouse(InputKind::PointerUp, 50.0, 50.0, false));
    assert_eq!(ToggleButton::is_checked(&check_box), Some(true));
    assert_eq!(current_state(&check_box, 0).as_deref(), Some("CheckedPointerOver"));
    assert_eq!(take_log(), vec!["checked", "click"]);
    set(&check_box, PROP_CONTROL_ISENABLED, Value::Bool(false));
    assert_eq!(current_state(&check_box, 0).as_deref(), Some("CheckedDisabled"));
}

#[test]
fn check_box_falls_back_to_the_interaction_and_check_groups() {
    const INTERACTION: &[&str] = &["Normal", "PointerOver", "Pressed", "Disabled"];
    const CHECK: &[&str] = &["Checked", "Unchecked", "Indeterminate"];
    let (_root, check_box) = check_box(&[INTERACTION, CHECK]);
    assert_eq!(current_state(&check_box, 0).as_deref(), Some("Normal"));
    assert_eq!(current_state(&check_box, 1).as_deref(), Some("Unchecked"));
    ToggleButton::set_is_checked(&check_box, None).expect("IsChecked");
    assert_eq!(current_state(&check_box, 1).as_deref(), Some("Indeterminate"));
}

#[test]
fn check_box_ignores_enter_and_takes_add_and_subtract() {
    let (root, check_box) = check_box(&[COMBINED_STATES, FOCUS_STATES]);
    assert!(UIElement::focus(&check_box, FocusState::Keyboard));
    press_key(&root, VK_ENTER);
    assert_eq!(ToggleButton::is_checked(&check_box), Some(false), "CheckBox does not accept Enter");
    press_key(&root, VK_SPACE);
    assert_eq!(ToggleButton::is_checked(&check_box), Some(true));
    press_key(&root, VK_SUBTRACT);
    assert_eq!(ToggleButton::is_checked(&check_box), Some(false), "Subtract unchecks");
    press_key(&root, VK_ADD);
    assert_eq!(ToggleButton::is_checked(&check_box), Some(true), "Add checks");
    assert_eq!(take_log(), vec!["checked", "click", "unchecked", "checked"], "the +/- keys do not click");
    set(&check_box, PROP_TOGGLEBUTTON_ISTHREESTATE, Value::Bool(true));
    press_key(&root, VK_SUBTRACT);
    assert_eq!(ToggleButton::is_checked(&check_box), Some(true), "a three-state CheckBox ignores +/-");
}

// Ported Given_AccessibleCheckBox rows ----------------------------------------------------------

fn loaded_check_box(content: &str, checked: Option<bool>, three_state: bool) -> (support::TestRoot, Strong<DependencyObject>) {
    let (root, check_box) = check_box(&[COMBINED_STATES]);
    set(&check_box, PROP_CONTENTCONTROL_CONTENT, Value::Str(content.into()));
    set(&check_box, PROP_TOGGLEBUTTON_ISTHREESTATE, Value::Bool(three_state));
    ToggleButton::set_is_checked(&check_box, checked).expect("IsChecked");
    (root, check_box)
}

fn toggle_of(element: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    AutomationPeer::get_pattern(&peer_of(element), PATTERN_TOGGLE).expect("GetPattern").expect("IToggleProvider")
}

#[test]
fn when_checkbox_focused_then_checked_state_exposed() {
    let (_root, check_box) = loaded_check_box("Accept terms", Some(true), false);
    assert_eq!(patterns::toggle::toggle_state(&toggle_of(&check_box)), Ok(1), "ToggleState.On");
}

#[test]
fn when_space_pressed_then_checkbox_toggles() {
    let (_root, check_box) = loaded_check_box("Enable notifications", Some(false), false);
    let toggle = toggle_of(&check_box);
    assert_eq!(patterns::toggle::toggle_state(&toggle), Ok(0));
    patterns::toggle::toggle(&toggle).expect("Toggle");
    assert_eq!(patterns::toggle::toggle_state(&toggle), Ok(1));
    assert_eq!(ToggleButton::is_checked(&check_box), Some(true));
}

#[test]
fn when_tri_state_then_aria_checked_is_mixed() {
    let (_root, check_box) = loaded_check_box("Select all", None, true);
    assert_eq!(patterns::toggle::toggle_state(&toggle_of(&check_box)), Ok(2), "ToggleState.Indeterminate");
}

#[test]
fn when_check_box_created_then_has_check_box_control_type() {
    let (_root, check_box) = loaded_check_box("Test", Some(false), false);
    let peer = peer_of(&check_box);
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(2), "AutomationControlType.CheckBox");
    assert_eq!(AutomationPeer::get_class_name(&peer), Ok("CheckBox".to_owned()));
}

#[test]
fn when_check_box_is_unchecked_then_toggle_state_is_off() {
    let (_root, check_box) = loaded_check_box("Test", Some(false), false);
    assert_eq!(patterns::toggle::toggle_state(&toggle_of(&check_box)), Ok(0));
}

#[test]
fn when_check_box_has_automation_name_then_name_is_exposed() {
    let (_root, check_box) = loaded_check_box("Agree", Some(false), false);
    uno_element::automation::automation_properties::set_name(&check_box, "I agree to the terms").expect("Name");
    assert_eq!(AutomationPeer::get_name(&peer_of(&check_box)), Ok("I agree to the terms".to_owned()));
}

#[test]
fn when_tri_state_toggle_then_cycles_through_states() {
    let (_root, check_box) = loaded_check_box("Select", Some(false), true);
    let toggle = toggle_of(&check_box);
    let mut states = vec![patterns::toggle::toggle_state(&toggle)];
    for _ in 0..3 {
        patterns::toggle::toggle(&toggle).expect("Toggle");
        states.push(patterns::toggle::toggle_state(&toggle));
    }
    assert_eq!(states, vec![Ok(0), Ok(1), Ok(2), Ok(0)], "Off -> On -> Indeterminate -> Off");
}

#[test]
fn when_radio_button_selected_via_peer_then_is_checked_and_mapping_update() {
    let (_root, radio) = radio_buttons(&[None]);
    let item = AutomationPeer::get_pattern(&peer_of(&radio[0]), PATTERN_SELECTION_ITEM)
        .expect("GetPattern")
        .expect("ISelectionItemProvider");
    patterns::selection_item::select(&item).expect("Select");
    assert_eq!(ToggleButton::is_checked(&radio[0]), Some(true));
    assert_eq!(patterns::selection_item::is_selected(&item), Ok(true));
}

// ---------------------------------------------------------------------------------------------
// RadioButton

const RADIO_STATES: &[&str] = &["Normal", "PointerOver", "Pressed", "Disabled"];
const CHECK_STATES: &[&str] = &["Checked", "Unchecked", "Indeterminate"];

/// RadioButtons in a vertical StackPanel, 40 px apart; `None` leaves GroupName unset.
fn radio_buttons(groups: &[Option<&str>]) -> (support::TestRoot, Vec<Strong<DependencyObject>>) {
    radio_buttons_in(&[groups])
}

/// One StackPanel per entry of `containers`, all inside an outer StackPanel.
fn radio_buttons_in(containers: &[&[Option<&str>]]) -> (support::TestRoot, Vec<Strong<DependencyObject>>) {
    STATE_NAMES.with(|names| *names.borrow_mut() = vec![RADIO_STATES.to_vec(), CHECK_STATES.to_vec()]);
    let root = support::TestRoot::new(SizeF { width: 200.0, height: 400.0 }, 1.0);
    let outer = StackPanel::create();
    let mut radios = Vec::new();
    for groups in containers {
        let panel = StackPanel::create();
        for group in *groups {
            let radio = RadioButton::create();
            let template = ControlTemplate::create_for_target(TypeIndex(TYPE_RADIOBUTTON), TemplateFactory::new(template_root));
            Control::set_template(&radio, Some(&template)).expect("Template");
            support::set_f64(&radio, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
            if let Some(group) = group {
                set(&radio, PROP_RADIOBUTTON_GROUPNAME, Value::Str((*group).into()));
            }
            support::append_child(&panel, &radio);
            radios.push(radio);
        }
        support::append_child(&outer, &panel);
    }
    root.set_content(&outer);
    root.layout().expect("layout");
    (root, radios)
}

fn checked(radios: &[Strong<DependencyObject>]) -> Vec<bool> {
    radios.iter().map(|radio| ToggleButton::is_checked(radio) == Some(true)).collect()
}

fn check(radio: &DependencyObject) {
    ToggleButton::set_is_checked(radio, Some(true)).expect("IsChecked");
}

#[test]
fn radio_button_drives_common_and_check_states_and_only_checks() {
    let (root, radios) = radio_buttons(&[None, None]);
    assert_eq!(current_state(&radios[0], 0).as_deref(), Some("Normal"));
    assert_eq!(current_state(&radios[0], 1).as_deref(), Some("Unchecked"));
    click_at(&root, 50.0, 20.0);
    assert_eq!(current_state(&radios[0], 1).as_deref(), Some("Checked"));
    assert_eq!(current_state(&radios[0], 0).as_deref(), Some("PointerOver"));
    click_at(&root, 50.0, 20.0);
    assert_eq!(checked(&radios), vec![true, false], "a second click keeps it checked");
}

#[test]
fn radio_button_arrow_keys_move_focus_within_the_group() {
    let (root, radios) = radio_buttons(&[Some("A"), Some("B"), Some("A"), Some("A")]);
    assert!(UIElement::focus(&radios[0], FocusState::Keyboard));
    press_key(&root, 40); // Down
    assert_eq!(UIElement::focus_state(&radios[2]), FocusState::Keyboard, "Down skips the B button");
    press_key(&root, 39); // Right
    assert_eq!(UIElement::focus_state(&radios[3]), FocusState::Keyboard);
    press_key(&root, 40); // Down wraps to the first A
    assert_eq!(UIElement::focus_state(&radios[0]), FocusState::Keyboard);
    press_key(&root, 38); // Up wraps to the last A
    assert_eq!(UIElement::focus_state(&radios[3]), FocusState::Keyboard);
    assert_eq!(checked(&radios), vec![false; 4], "arrow keys move focus without checking");
    press_key(&root, VK_ENTER);
    assert!(!checked(&radios)[3], "RadioButton does not accept Enter");
    press_key(&root, VK_SPACE);
    assert!(checked(&radios)[3]);
}

#[test]
fn radio_button_peer_reports_selection_item_and_not_toggle() {
    let (_root, radios) = radio_buttons(&[None, None]);
    let peer = peer_of(&radios[0]);
    assert_eq!(AutomationPeer::get_class_name(&peer), Ok("RadioButton".to_owned()));
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(13), "AutomationControlType.RadioButton");
    assert!(AutomationPeer::get_pattern(&peer, PATTERN_TOGGLE).expect("GetPattern").is_none());
    let item = AutomationPeer::get_pattern(&peer, PATTERN_SELECTION_ITEM).expect("GetPattern").expect("SelectionItem");
    assert_eq!(patterns::selection_item::add_to_selection(&item), Err(AutomationError::InvalidOperation));
    assert_eq!(patterns::selection_item::remove_from_selection(&item), Ok(()));
    patterns::selection_item::select(&item).expect("Select");
    assert_eq!(checked(&radios), vec![true, false]);
    assert_eq!(patterns::selection_item::add_to_selection(&item), Ok(()));
    assert_eq!(patterns::selection_item::remove_from_selection(&item), Err(AutomationError::InvalidOperation));
    assert!(matches!(patterns::selection_item::selection_container(&item), Ok(None)));
    let other = AutomationPeer::get_pattern(&peer_of(&radios[1]), PATTERN_SELECTION_ITEM).expect("GetPattern").expect("item");
    patterns::selection_item::select(&other).expect("Select");
    assert_eq!(checked(&radios), vec![false, true], "selecting the second unchecks the first");
}

// Ported Given_RadioButton rows -----------------------------------------------------------------

#[test]
fn when_group_name_default_property_value() {
    assert_eq!(RadioButton::group_name(&RadioButton::create()), "");
}

#[test]
fn when_group_name_default_dependency_property_value() {
    assert_eq!(RadioButton::create().get_value(PropertyIndex(PROP_RADIOBUTTON_GROUPNAME)), Value::Null);
}

#[test]
fn when_group_name_custom() {
    let (_root, r) = radio_buttons(&[Some("A"), Some("A"), Some("B"), Some("")]);
    check(&r[0]);
    assert_eq!(checked(&r), vec![true, false, false, false]);
    check(&r[1]);
    assert!(!checked(&r)[0]);
    check(&r[2]);
    check(&r[3]);
    assert!(checked(&r)[1], "other groups leave A alone");
}

#[test]
fn when_group_name_custom_two_containers() {
    let (_root, r) = radio_buttons_in(&[&[Some("A")], &[Some("A")]]);
    check(&r[0]);
    assert!(!checked(&r)[1]);
    check(&r[1]);
    assert!(!checked(&r)[0], "a named group spans the visual root");
}

#[test]
fn when_group_name_empty() {
    let (_root, r) = radio_buttons(&[Some("A"), Some(""), Some(""), None]);
    check(&r[1]);
    assert_eq!(checked(&r), vec![false, true, false, false]);
    check(&r[2]);
    assert!(!checked(&r)[1]);
    check(&r[0]);
    assert!(checked(&r)[2]);
    check(&r[3]);
    assert!(!checked(&r)[2], "an empty GroupName is the default group");
}

#[test]
fn when_group_name_empty_two_containers() {
    let (_root, r) = radio_buttons_in(&[&[Some("")], &[Some("")]]);
    check(&r[0]);
    assert!(!checked(&r)[1]);
    check(&r[1]);
    assert!(checked(&r)[0], "the default group is scoped to the visual parent");
}

#[test]
fn when_group_name_default() {
    let (_root, r) = radio_buttons(&[Some("A"), None, None, Some("")]);
    check(&r[1]);
    assert_eq!(checked(&r), vec![false, true, false, false]);
    check(&r[2]);
    assert!(!checked(&r)[1]);
    check(&r[0]);
    assert!(checked(&r)[2]);
    check(&r[3]);
    assert!(!checked(&r)[2]);
}

#[test]
fn when_group_name_default_two_containers() {
    let (_root, r) = radio_buttons_in(&[&[None], &[None, Some("")]]);
    check(&r[0]);
    assert!(!checked(&r)[1]);
    check(&r[1]);
    assert!(checked(&r)[0]);
    check(&r[2]);
    assert!(!checked(&r)[1] && checked(&r)[0]);
}

#[test]
fn when_automation_peer_toggle() {
    let (_root, r) = radio_buttons(&[None]);
    watch(&r[0], EVENT_BUTTONBASE_CLICK, 0);
    take_log();
    // RadioButtonAutomationPeer inherits IToggleProvider from ToggleButtonAutomationPeer.
    patterns::toggle::toggle(&peer_of(&r[0])).expect("Toggle");
    assert_eq!(take_log(), vec!["click"]);
}

#[test]
fn when_automation_peer_toggle_with_command() {
    let (_root, r) = radio_buttons(&[None]);
    let command = command();
    set(&r[0], PROP_BUTTONBASE_COMMAND, Value::Object(command));
    patterns::toggle::toggle(&peer_of(&r[0])).expect("Toggle");
    assert_eq!(executed().len(), 1, "the command fired");
}

// Ported Given_RadioButton.Pointer rows ---------------------------------------------------------

#[test]
fn when_tapped_selects_and_respects_is_enabled() {
    let (root, r) = radio_buttons(&[None, None]);
    assert_eq!(checked(&r), vec![false, false]);
    click_at(&root, 50.0, 20.0);
    assert_eq!(checked(&r), vec![true, false]);
    for radio in &r {
        set(radio, PROP_CONTROL_ISENABLED, Value::Bool(false));
    }
    click_at(&root, 50.0, 60.0);
    assert_eq!(checked(&r), vec![true, false], "a disabled RadioButton ignores taps");
    for radio in &r {
        set(radio, PROP_CONTROL_ISENABLED, Value::Bool(true));
    }
    click_at(&root, 50.0, 60.0);
    assert_eq!(checked(&r), vec![false, true]);
}

#[test]
fn when_tapped_twice_does_not_uncheck() {
    let (root, r) = radio_buttons(&[None, None]);
    click_at(&root, 50.0, 20.0);
    click_at(&root, 50.0, 20.0);
    assert!(checked(&r)[0]);
    click_at(&root, 50.0, 60.0);
    assert_eq!(checked(&r), vec![false, true]);
    click_at(&root, 50.0, 60.0);
    assert!(checked(&r)[1]);
}

#[test]
fn when_is_enabled_toggled_state_is_preserved() {
    let (root, r) = radio_buttons(&[None, None]);
    click_at(&root, 50.0, 20.0);
    let set_enabled = |enabled: bool| {
        for radio in &r {
            set(radio, PROP_CONTROL_ISENABLED, Value::Bool(enabled));
        }
    };
    set_enabled(false);
    assert!(checked(&r)[0]);
    set_enabled(true);
    assert!(checked(&r)[0]);
    click_at(&root, 50.0, 60.0);
    assert!(checked(&r)[1]);
    set_enabled(false);
    assert!(checked(&r)[1]);
}

// ---------------------------------------------------------------------------------------------
// ToggleSwitch

const SWITCH_COMMON: &[&str] = &["Normal", "PointerOver", "Pressed", "Disabled"];
const SWITCH_TOGGLE: &[&str] = &["Dragging", "Off", "On"];
const SWITCH_CONTENT: &[&str] = &["OffContent", "OnContent"];

fn toggle_switch() -> (support::TestRoot, Strong<DependencyObject>) {
    let (root, switch) = laid_out(ToggleSwitch::create(), TYPE_TOGGLESWITCH, &[SWITCH_COMMON, SWITCH_TOGGLE, SWITCH_CONTENT]);
    watch(&switch, EVENT_TOGGLESWITCH_TOGGLED, 0);
    take_log();
    (root, switch)
}

#[test]
fn toggle_switch_defaults_states_and_toggled() {
    let switch = activate("Microsoft.UI.Xaml.Controls.ToggleSwitch").expect("ToggleSwitch activates");
    assert_eq!(switch.get_value(PropertyIndex(PROP_TOGGLESWITCH_ONCONTENT)), Value::Str("On".into()));
    assert_eq!(switch.get_value(PropertyIndex(PROP_TOGGLESWITCH_OFFCONTENT)), Value::Str("Off".into()));
    let settings = ToggleSwitch::template_settings(&switch).expect("TemplateSettings");
    assert_eq!(ToggleSwitchTemplateSettings::offset(&settings, uno_element::buttons::toggle_switch_template_settings::KNOB_OFF_TO_ON_OFFSET), 0.0);

    let (root, switch) = toggle_switch();
    assert_eq!(current_state(&switch, 1).as_deref(), Some("Off"));
    assert_eq!(current_state(&switch, 2).as_deref(), Some("OffContent"));
    set(&switch, PROP_TOGGLESWITCH_ISON, Value::Bool(true));
    assert_eq!(take_log(), vec!["click"], "Toggled is raised (logged with the label-0 handler)");
    assert_eq!(current_state(&switch, 1).as_deref(), Some("On"));
    assert_eq!(current_state(&switch, 2).as_deref(), Some("OnContent"));
    send(&root, mouse(InputKind::PointerMove, 50.0, 50.0, false));
    assert_eq!(current_state(&switch, 0).as_deref(), Some("PointerOver"));
    set(&switch, PROP_CONTROL_ISENABLED, Value::Bool(false));
    assert_eq!(current_state(&switch, 0).as_deref(), Some("Disabled"));
}

#[test]
fn toggle_switch_space_and_gamepad_a_toggle_on_key_up() {
    let (root, switch) = toggle_switch();
    assert!(UIElement::focus(&switch, FocusState::Keyboard));
    send(&root, key(InputKind::KeyDown, VK_SPACE));
    assert!(!ToggleSwitch::is_on(&switch), "the key down only marks the key handled");
    send(&root, key(InputKind::KeyUp, VK_SPACE));
    assert!(ToggleSwitch::is_on(&switch));
    press_key(&root, 39); // Right: HandlesKey is Space/GamepadA only, so arrows do nothing.
    press_key(&root, 37);
    assert!(ToggleSwitch::is_on(&switch));
    send(&root, key(InputKind::KeyUp, 195)); // GamepadA toggles on key up alone.
    assert!(!ToggleSwitch::is_on(&switch));
    press_key(&root, VK_ENTER);
    assert!(!ToggleSwitch::is_on(&switch), "Enter does not toggle");
}

#[test]
fn toggle_switch_peer_reports_toggle_and_its_name() {
    let (_root, switch) = toggle_switch();
    let peer = peer_of(&switch);
    assert_eq!(AutomationPeer::get_class_name(&peer), Ok("ToggleSwitch".to_owned()));
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(0));
    assert_eq!(AutomationPeer::get_localized_control_type(&peer), Ok("toggle switch".to_owned()));
    assert_eq!(AutomationPeer::get_name(&peer), Ok(String::new()), "default On/Off content adds nothing");
    set(&switch, PROP_TOGGLESWITCH_HEADER, Value::Str("Wi-Fi".into()));
    assert_eq!(AutomationPeer::get_name(&peer), Ok("Wi-Fi".to_owned()));
    set(&switch, PROP_TOGGLESWITCH_OFFCONTENT, Value::Str("Disconnected".into()));
    assert_eq!(AutomationPeer::get_name(&peer), Ok("Wi-Fi Disconnected".to_owned()));
    let toggle = AutomationPeer::get_pattern(&peer, PATTERN_TOGGLE).expect("GetPattern").expect("Toggle");
    assert_eq!(patterns::toggle::toggle_state(&toggle), Ok(0));
    patterns::toggle::toggle(&toggle).expect("Toggle");
    assert!(ToggleSwitch::is_on(&switch));
    assert_eq!(patterns::toggle::toggle_state(&toggle), Ok(1));
    assert_eq!(AutomationPeer::get_name(&peer), Ok("Wi-Fi".to_owned()), "OnContent is still the default");
}

#[test]
fn toggle_switch_header_presenter_follows_the_header() {
    fn header_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let root = template_root(cx);
        let header = ContentPresenter::create();
        cx.register_name("HeaderContentPresenter", &header).expect("register");
        Border::set_child(&root, Some(&header)).expect("Child");
        root
    }
    STATE_NAMES.with(|names| *names.borrow_mut() = vec![SWITCH_COMMON.to_vec()]);
    let root = support::TestRoot::new(SizeF { width: 200.0, height: 200.0 }, 1.0);
    let switch = ToggleSwitch::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_TOGGLESWITCH), TemplateFactory::new(header_root));
    Control::set_template(&switch, Some(&template)).expect("Template");
    root.set_content(&switch);
    root.layout().expect("layout");
    let header = Control::get_template_child(&switch, "HeaderContentPresenter").expect("header part");
    assert_eq!(header.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(1), "no header: collapsed");
    set(&switch, PROP_TOGGLESWITCH_HEADER, Value::Str("Header".into()));
    assert_eq!(header.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(0));
}

// ---------------------------------------------------------------------------------------------
// Ported Given_AutomationPeer / Given_AutomationPropertiesDefaults rows (Button and ToggleSwitch peers)

use uno_element::scrolling::thumb::Thumb;
use uno_element::{PathIcon, RectangleGeometry};

/// A 48x48 Button whose template presents its content through a `ContentPresenter`.
fn presenting_button(content: Value) -> (support::TestRoot, Strong<DependencyObject>) {
    STATE_NAMES.with(|names| *names.borrow_mut() = vec![BUTTON_STATES.to_vec()]);
    let root = support::TestRoot::new(SizeF { width: 200.0, height: 200.0 }, 1.0);
    let grid = Grid::create();
    let button = Button::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_BUTTON), TemplateFactory::new(hyperlink_template_root));
    Control::set_template(&button, Some(&template)).expect("Template");
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_WIDTH, 48.0);
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_HEIGHT, 48.0);
    set(&button, PROP_CONTENTCONTROL_CONTENT, content);
    support::append_child(&grid, &button);
    root.set_content(&grid);
    root.layout().expect("layout");
    (root, button)
}

fn path_icon() -> Strong<DependencyObject> {
    let geometry = RectangleGeometry::create();
    RectangleGeometry::set_rect(&geometry, uno_types::Rect { x: 0.0, y: 0.0, width: 12.0, height: 12.0 }).expect("Rect");
    let icon = PathIcon::create();
    PathIcon::set_data(&icon, Some(&geometry)).expect("Data");
    icon
}

#[test]
fn when_button_with_path_icon_content_and_automation_name() {
    let (_root, button) = presenting_button(Value::Object(path_icon()));
    uno_element::automation::automation_properties::set_name(&button, "Refresh").expect("Name");
    assert_eq!(AutomationPeer::get_name(&peer_of(&button)), Ok("Refresh".to_owned()));
}

#[test]
fn when_button_with_path_icon_content_without_automation_name() {
    let (_root, button) = presenting_button(Value::Object(path_icon()));
    assert_eq!(AutomationPeer::get_name(&peer_of(&button)), Ok(String::new()), "icon content contributes no text");
}

#[test]
fn when_button_with_string_content_then_get_name_returns_content() {
    let (_root, button) = presenting_button(Value::Str("Help Center".into()));
    assert_eq!(AutomationPeer::get_name(&peer_of(&button)), Ok("Help Center".to_owned()));
}

#[test]
fn when_path_icon_has_no_automation_peer() {
    let icon = path_icon();
    let (_root, button) = presenting_button(Value::Object(icon.clone()));
    uno_element::automation::automation_properties::set_name(&button, "Refresh").expect("Name");
    assert!(FrameworkElementAutomationPeer::create_peer_for_element(&icon).is_none());
    let children = AutomationPeer::get_children(&peer_of(&button)).expect("children");
    assert!(children.is_empty(), "an icon-only Button is a leaf in the automation tree");
}

#[test]
fn when_string_properties_are_unset_then_peer_returns_empty_string() {
    let button = Button::create();
    let peer = peer_of(&button);
    for (what, value) in [
        ("AcceleratorKey", AutomationPeer::get_accelerator_key(&peer)),
        ("AccessKey", AutomationPeer::get_access_key(&peer)),
        ("FullDescription", AutomationPeer::get_full_description(&peer)),
        ("HelpText", AutomationPeer::get_help_text(&peer)),
        ("ItemStatus", AutomationPeer::get_item_status(&peer)),
        ("ItemType", AutomationPeer::get_item_type(&peer)),
        ("LocalizedLandmarkType", AutomationPeer::get_localized_landmark_type(&peer)),
    ] {
        assert_eq!(value, Ok(String::new()), "{what}");
    }
}

#[test]
fn when_toggle_switch_automation_peer_get_clickable_point() {
    fn thumb_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let root = Grid::create();
        let thumb = Thumb::create();
        support::set_f64(&thumb, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
        support::set_f64(&thumb, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
        support::set_enum(&thumb, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
        support::set_thickness(&thumb, PROP_FRAMEWORKELEMENT_MARGIN, Thickness { left: 0.0, top: 20.0, right: 0.0, bottom: 0.0 });
        cx.register_name("SwitchThumb", &thumb).expect("register");
        support::append_child(&root, &thumb);
        root
    }
    let root = support::TestRoot::new(SizeF { width: 300.0, height: 200.0 }, 1.0);
    let grid = Grid::create();
    let switch = ToggleSwitch::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_TOGGLESWITCH), TemplateFactory::new(thumb_root));
    Control::set_template(&switch, Some(&template)).expect("Template");
    set(&switch, PROP_TOGGLESWITCH_HEADER, Value::Str("Subject".into()));
    support::set_f64(&switch, PROP_FRAMEWORKELEMENT_WIDTH, 160.0);
    support::set_enum(&switch, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&switch, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_thickness(&switch, PROP_FRAMEWORKELEMENT_MARGIN, Thickness { left: 40.0, top: 30.0, right: 0.0, bottom: 0.0 });
    support::append_child(&grid, &switch);
    root.set_content(&grid);
    root.layout().expect("layout");
    let thumb = Control::get_template_child(&switch, "SwitchThumb").expect("thumb");
    let bounds = AutomationPeer::get_bounding_rectangle(&peer_of(&thumb)).expect("bounds");
    let point = AutomationPeer::get_clickable_point(&peer_of(&switch)).expect("clickable point");
    assert!((point.x - (bounds.x + bounds.width / 2.0)).abs() <= 0.5, "{point:?} {bounds:?}");
    assert!((point.y - (bounds.y + bounds.height / 2.0)).abs() <= 0.5, "{point:?} {bounds:?}");
    assert!((point.x - 60.0).abs() <= 0.5 && (point.y - 60.0).abs() <= 0.5, "the thumb's center, not the switch's: {point:?}");
}

// ---------------------------------------------------------------------------------------------
// Synthetic hover (08-24, G3)

/// `<ContentPresenter x:Name="ContentPresenter" Background="Blue">` whose `PointerOver` state sets
/// `ContentPresenter.Background` to red: the shape of the Fluent Button template, whose root is
/// a ContentPresenter carrying the chrome.
fn presenter_template_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let presenter = uno_element::ContentPresenter::create();
    presenter
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_CONTENTPRESENTER_BACKGROUND),
            Value::Object(SolidColorBrush::from_string("#FF0000FF").expect("brush")),
        )
        .expect("Background");
    cx.register_name("ContentPresenter", &presenter).expect("register ContentPresenter");
    let group = VisualStateGroup::create_named("CommonStates");
    for name in BUTTON_STATES {
        let state = VisualState::create_named(name);
        if *name == "PointerOver" {
            let setter = uno_styling::Setter::create();
            uno_styling::Setter::set_target(&setter, Some(Value::Str("ContentPresenter.Background".into()))).expect("Target");
            uno_styling::Setter::set_value(&setter, Value::Object(SolidColorBrush::from_string("#FFFF0000").expect("brush")))
                .expect("Value");
            VisualState::add_setter(&state, &setter).expect("setter");
        }
        VisualStateGroup::add_state(&group, &state).expect(name);
    }
    VisualStateManager::set_visual_state_groups(&presenter, &[group]).expect("groups");
    presenter
}

/// The root's current frame as RGBA pixels (a software Skia target, as the headless host draws).
fn render_pixels(root: &support::TestRoot, factory: &uno_gfx_skia::SkiaDrawingFactory, now_ns: u64) -> Vec<u8> {
    use uno_gfx::DrawingFactory;
    let snapshot = uno_element::composition_target::frame(&root.content_root(), factory, now_ns).expect("frame");
    let mut target = factory.create_software_target(200, 200).expect("software target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    target.read_pixels()
}

/// A mouse move over a Button whose template root is a ContentPresenter (the Fluent Button) enters
/// `PointerOver` (`ButtonBase::OnPointerEntered` sets `IsPointerOver`, `UpdateVisualState` picks
/// `PointerOver`) and the presenter's chrome repaints with the state's background, so a hover is
/// visible in the rendered pixels (the catalog `pointerover` golden sheets, D-03).
#[test]
fn synthetic_hover_puts_button_in_pointer_over() {
    let root = support::TestRoot::new(SizeF { width: 200.0, height: 200.0 }, 1.0);
    let button = Button::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_BUTTON), TemplateFactory::new(presenter_template_root));
    Control::set_template(&button, Some(&template)).expect("Template");
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    support::set_enum(&button, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&button, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_thickness(&button, PROP_FRAMEWORKELEMENT_MARGIN, Thickness { left: 20.0, top: 20.0, right: 0.0, bottom: 0.0 });
    let grid = Grid::create();
    support::append_child(&grid, &button);
    root.set_content(&grid);
    root.layout().expect("layout");
    let factory = uno_gfx_skia::SkiaDrawingFactory::load_default().expect("load skia");

    let normal = render_pixels(&root, &factory, 0);
    let at = |pixels: &[u8]| -> [u8; 4] {
        let i = (70 * 200 + 70) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    };
    assert_eq!(current_state(&button, 0).as_deref(), Some("Normal"));
    assert_eq!(at(&normal), [0, 0, 255, 255], "the presenter paints its Background");

    send(&root, mouse(InputKind::PointerMove, 70.0, 70.0, false));
    assert!(ButtonBase::is_pointer_over(&button), "the move raised PointerEntered on the button");
    assert_eq!(current_state(&button, 0).as_deref(), Some("PointerOver"));
    let hovered = render_pixels(&root, &factory, 16_000_000);
    assert_eq!(at(&hovered), [255, 0, 0, 255], "the PointerOver background is drawn");
    assert_ne!(normal, hovered);
}

// ---------------------------------------------------------------------------------------------
// Let go outside: the controls of the base, then the items, which have their own rule

use uno_element::commands::{AppBarButton, AppBarToggleButton};
use uno_element::dropdowns::combo_box::ComboBox;
use uno_element::selectors::list_box::ListBox;
use uno_element::selectors::list_view::ListView;
use uno_element::selectors::selector::Selector;
use uno_element::{
    ItemCollection, ItemsControl, ItemsPanelTemplate, ItemsPresenter, MenuFlyout, MenuFlyoutItem, Popup,
};
use uno_meta::tables::{
    PROP_CONTROL_TEMPLATE, TYPE_APPBARBUTTON, TYPE_APPBARTOGGLEBUTTON, TYPE_COMBOBOX, TYPE_COMBOBOXITEM,
    TYPE_LISTBOXITEM, TYPE_LISTVIEWITEM, TYPE_MENUFLYOUTITEM,
};
use uno_styling::{Setter, SetterBaseCollection, Style};

const DEVICES: [PointerDeviceKind; 3] = [PointerDeviceKind::Mouse, PointerDeviceKind::Touch, PointerDeviceKind::Pen];

/// A pointer of any device; its button or contact is down except for the release.
fn held(root: &support::TestRoot, device: PointerDeviceKind, kind: InputKind, (x, y): (f64, f64)) {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if kind != InputKind::PointerUp {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    send(root, support::pointer_event(kind, 5, device, x, y, TS).with_flags(flags));
    support::drain_posted_work();
}

/// Presses at `from`, moves to `to` and lets go there.
fn press_and_let_go(root: &support::TestRoot, device: PointerDeviceKind, from: (f64, f64), to: (f64, f64)) {
    held(root, device, InputKind::PointerDown, from);
    held(root, device, InputKind::PointerMove, to);
    held(root, device, InputKind::PointerUp, to);
}

#[test]
fn no_control_of_the_base_clicks_or_toggles_when_let_go_outside() {
    type Create = fn() -> Strong<DependencyObject>;
    let controls: [(&str, u32, Create, bool); 6] = [
        ("ToggleButton", TYPE_TOGGLEBUTTON, ToggleButton::create, true),
        ("CheckBox", TYPE_CHECKBOX, CheckBox::create, true),
        ("RadioButton", TYPE_RADIOBUTTON, RadioButton::create, true),
        ("HyperlinkButton", TYPE_HYPERLINKBUTTON, HyperlinkButton::create, false),
        ("AppBarButton", TYPE_APPBARBUTTON, AppBarButton::create, false),
        ("AppBarToggleButton", TYPE_APPBARTOGGLEBUTTON, AppBarToggleButton::create, true),
    ];
    let mut wrong = Vec::new();
    for (name, type_index, create, toggles) in controls {
        for device in DEVICES {
            let (root, control) = laid_out(create(), type_index, &[TOGGLE_STATES, FOCUS_STATES]);
            watch(&control, EVENT_BUTTONBASE_CLICK, 0);
            if toggles {
                watch(&control, EVENT_TOGGLEBUTTON_CHECKED, 1);
                watch(&control, EVENT_TOGGLEBUTTON_UNCHECKED, 2);
            }
            take_log();
            held(&root, device, InputKind::PointerDown, (50.0, 50.0));
            assert!(ButtonBase::is_pressed(&control), "{name} by {device:?}: pressed");
            held(&root, device, InputKind::PointerMove, (140.0, 50.0));
            let pressed = ButtonBase::is_pressed(&control);
            held(&root, device, InputKind::PointerUp, (140.0, 50.0));
            let log = take_log();
            if pressed || !log.is_empty() || (toggles && ToggleButton::is_checked(&control) != Some(false)) {
                wrong.push(format!("{name} by {device:?}: pressed outside {pressed}, then {log:?}"));
                continue;
            }
            press_and_let_go(&root, device, (50.0, 50.0), (60.0, 60.0));
            let expected: &[&str] = if toggles { &["checked", "click"] } else { &["click"] };
            assert_eq!(take_log(), expected, "{name} by {device:?}: the next press inside");
            assert!(!toggles || ToggleButton::is_checked(&control) == Some(true), "{name} by {device:?}");
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// An item of the port takes no capture: the exit ends its press.

const NOTHING: (f64, f64) = (380.0, 280.0);

fn item_window() -> support::TestRoot {
    support::TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0)
}

fn item_template(item_type: u32) -> Strong<DependencyObject> {
    STATE_NAMES.with(|names| *names.borrow_mut() = vec![BUTTON_STATES.to_vec()]);
    ControlTemplate::create_for_target(TypeIndex(item_type), TemplateFactory::new(template_root))
}

fn at_top_left(element: &DependencyObject, width: f64, height: f64) {
    support::set_f64(element, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(element, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    support::set_enum(element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
}

fn middle(element: &Strong<DependencyObject>) -> (f64, f64) {
    let (size, at) = (UIElement::render_size(element), UIElement::transform_to_visual(element, None));
    assert!(size.width > 0.0 && size.height > 0.0, "the item is laid out");
    (at.offset_x + f64::from(size.width) / 2.0, at.offset_y + f64::from(size.height) / 2.0)
}

/// Three items of 30 px in `selector`, shown at the top left; the first two containers.
fn selector_items(selector: &Strong<DependencyObject>, item_type: u32, height: f64) -> (support::TestRoot, [Strong<DependencyObject>; 2]) {
    let style = Style::create_for_target(TypeIndex(item_type));
    for (property, value) in
        [(PROP_CONTROL_TEMPLATE, Value::Object(item_template(item_type))), (PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(30.0))]
    {
        SetterBaseCollection::add(&Style::setters(&style), &Setter::create_with(PropertyIndex(property), value)).expect("setter");
    }
    ItemsControl::set_item_container_style(selector, Some(&style)).expect("ItemContainerStyle");
    for text in ["One", "Two", "Three"] {
        ItemCollection::append(&ItemsControl::items(selector), Value::Str(text.into()));
    }
    at_top_left(selector, 200.0, height);
    let root = item_window();
    root.set_content(selector);
    root.layout().expect("layout");
    if selector.type_index() == TypeIndex(TYPE_COMBOBOX) {
        ComboBox::set_is_drop_down_open(selector, true).expect("IsDropDownOpen");
        root.layout().expect("layout");
    }
    let containers = [0, 1].map(|index| ItemsControl::container_from_index(selector, index).expect("container"));
    (root, containers)
}

/// For each device: press an item and let go over nothing, and over the item beside it. Then a
/// press and a release on the same item, which must choose it.
fn check_items(name: &str, fixture: impl Fn() -> (support::TestRoot, [Strong<DependencyObject>; 2], Box<dyn Fn() -> bool>)) {
    for device in DEVICES {
        for over_sibling in [false, true] {
            let case = format!("{name} by {device:?}, over the sibling: {over_sibling}");
            let (root, items, chosen) = fixture();
            let item = middle(&items[0]);
            assert!(!chosen(), "{case}: at the start");
            press_and_let_go(&root, device, item, if over_sibling { middle(&items[1]) } else { NOTHING });
            assert!(!chosen(), "{case}: let go outside");
            press_and_let_go(&root, device, item, item);
            assert!(chosen(), "{case}: let go inside");
        }
    }
}

fn check_selector(name: &str, item_type: u32, height: f64, create: fn() -> Strong<DependencyObject>) {
    check_items(name, || {
        let selector = create();
        let (root, containers) = selector_items(&selector, item_type, height);
        (root, containers, Box::new(move || Selector::selected_index(&selector) != -1))
    });
}

#[test]
fn a_list_box_item_let_go_outside_is_not_chosen() {
    check_selector("ListBoxItem", TYPE_LISTBOXITEM, 200.0, ListBox::create);
}

#[test]
fn a_list_view_item_let_go_outside_is_not_chosen() {
    check_selector("ListViewItem", TYPE_LISTVIEWITEM, 200.0, || {
        let list = ListView::create();
        let panel = ItemsPanelTemplate::create(TemplateFactory::new(|_| StackPanel::create()));
        ItemsControl::set_items_panel(&list, Some(&panel)).expect("ItemsPanel");
        list
    });
}

#[test]
fn a_combo_box_item_let_go_outside_is_not_chosen() {
    fn recipe(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let (root, popup, border) = (Grid::create(), Popup::create(), Border::create());
        Border::set_child(&border, Some(&ItemsPresenter::create())).expect("PopupBorder child");
        Popup::set_child(&popup, Some(&border)).expect("Popup child");
        support::append_child(&root, &popup);
        for (name, part) in [("LayoutRoot", &root), ("Popup", &popup), ("PopupBorder", &border)] {
            cx.register_name(name, part).expect(name);
        }
        root
    }
    check_selector("ComboBoxItem", TYPE_COMBOBOXITEM, 40.0, || {
        let combo = ComboBox::create();
        let template = ControlTemplate::create_for_target(TypeIndex(TYPE_COMBOBOX), TemplateFactory::new(recipe));
        Control::set_template(&combo, Some(&template)).expect("Template");
        combo
    });
}

#[test]
fn a_menu_flyout_item_let_go_outside_does_not_run() {
    check_items("MenuFlyoutItem", || {
        let items = ["One", "Two"].map(|text| {
            let item = MenuFlyoutItem::create();
            MenuFlyoutItem::set_text(&item, text).expect("Text");
            Control::set_template(&item, Some(&item_template(TYPE_MENUFLYOUTITEM))).expect("Template");
            support::set_f64(&item, PROP_FRAMEWORKELEMENT_WIDTH, 90.0);
            support::set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
            MenuFlyoutItem::add_click_handler(&item, log_event, std::ptr::null_mut(), None);
            item
        });
        let (root, target, menu) = (item_window(), Border::create(), MenuFlyout::create());
        at_top_left(&target, 100.0, 30.0);
        root.set_content(&target);
        root.layout().expect("layout");
        for item in &items {
            ItemCollection::append(&MenuFlyout::items(&menu), Value::Object(item.clone()));
        }
        FlyoutBase::show_at(&menu, &target).expect("ShowAt");
        root.layout().expect("layout");
        take_log();
        // The menu lives as long as the case does.
        (root, items, Box::new(move || !FlyoutBase::is_open(&menu) || !take_log().is_empty()))
    });
}
