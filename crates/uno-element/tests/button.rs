//! Minimal Button/ButtonBase (RES-06): pointer input through `window_input` drives `IsPointerOver`,
//! `IsPressed`, `Click` and the CommonStates the Fluent template defines (`Normal`,
//! `PointerOver`, `Pressed`, `Disabled`), over a code-built template with the same state names.
//! The real Fluent style is exercised by `crates/uno-theme-fluent/tests/template_contract.rs`.
//!
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Button.cs
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ButtonBase_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Button_Partial.cpp

mod support;

use std::cell::Cell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    Border, Button, ButtonBase, ContentControl, Control, ControlTemplate, EventIndex, FlyoutBase, FocusState, Grid,
    HoldingRoutedEventArgs, HoldingState, ItemCollection, MenuFlyout, MenuFlyoutItem, RoutedEventArgs,
    ScrollContentPresenter, TemplateContext, TemplateFactory, UIElement, VisualState, VisualStateGroup,
    VisualStateManager, activate, window_input,
};
use uno_element::buttons::ICommandFns;
use uno_element::scrolling::ScrollViewer;
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_UIELEMENT_HOLDING, PROP_BORDER_BACKGROUND, PROP_BUTTONBASE_CLICKMODE, PROP_BUTTONBASE_COMMAND,
    PROP_CONTENTCONTROL_CONTENT, PROP_CONTROL_ISENABLED, PROP_USERCONTROL_CONTENT, TYPE_XAMLUICOMMAND,
    PROP_FRAMEWORKELEMENT_FOCUSVISUALMARGIN, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_STYLE, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_UIELEMENT_CONTEXTFLYOUT, PROP_UIELEMENT_USESYSTEMFOCUSVISUALS, TYPE_BUTTON,
};
use uno_props::{ClassVTable, DependencyObject, SolidColorBrush, StructValue, Value};
use uno_styling::{Setter, SetterBaseCollection, Style};
use uno_types::{SizeF, Thickness};

const TS: u64 = 1_000_000;

thread_local! {
    static CLICKS: Cell<usize> = const { Cell::new(0) };
}

extern "C" fn count_click(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    CLICKS.with(|clicks| clicks.set(clicks.get() + 1));
}

fn clicks() -> usize {
    CLICKS.with(Cell::get)
}

/// `<Border x:Name="Root" Background="..."><VisualStateGroup x:Name="CommonStates">` with the
/// four states of the Fluent Button template.
fn button_template_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    root.set_value(PropertyIndex(PROP_BORDER_BACKGROUND), Value::Object(SolidColorBrush::from_string("#FF0000FF").expect("brush")))
        .expect("Background");
    cx.register_name("Root", &root).expect("register Root");
    let group = VisualStateGroup::create_named("CommonStates");
    for name in ["Normal", "PointerOver", "Pressed", "Disabled"] {
        VisualStateGroup::add_state(&group, &VisualState::create_named(name)).expect(name);
    }
    VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
    root
}

fn current_state(button: &DependencyObject) -> Option<String> {
    let root = Control::template_root(button)?;
    let group = VisualStateManager::visual_state_groups(&root).into_iter().next()?;
    VisualStateGroup::current_state(&group).and_then(|state| VisualState::name(&state))
}

/// A 200x200 root with a 100x100 Button at (20, 20), laid out, its template applied.
fn laid_out_button() -> (support::TestRoot, Strong<DependencyObject>) {
    let root = support::TestRoot::new(SizeF { width: 200.0, height: 200.0 }, 1.0);
    let grid = Grid::create();
    let button = Button::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_BUTTON), TemplateFactory::new(button_template_root));
    Control::set_template(&button, Some(&template)).expect("Template");
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    support::set_enum(&button, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&button, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_thickness(&button, PROP_FRAMEWORKELEMENT_MARGIN, Thickness { left: 20.0, top: 20.0, right: 0.0, bottom: 0.0 });
    support::append_child(&grid, &button);
    root.set_content(&grid);
    root.layout().expect("layout");
    UIElement::add_handler(&button, EventIndex(EVENT_BUTTONBASE_CLICK), count_click, std::ptr::null_mut(), None, false);
    (root, button)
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

/// Given_Grid.When_Grid_Child_Canvas_ZIndex. The Button's template supplies the hit surface.
#[test]
fn when_grid_child_canvas_zindex() {
    let root = support::TestRoot::new(SizeF { width: 200.0, height: 200.0 }, 1.0);
    let grid = Grid::create();
    let button = Button::create();
    let template =
        ControlTemplate::create_for_target(TypeIndex(TYPE_BUTTON), TemplateFactory::new(button_template_root));
    Control::set_template(&button, Some(&template)).expect("Template");
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    border
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(SolidColorBrush::from_string("#FF0000FF").unwrap()),
        )
        .unwrap();
    support::append_child(&grid, &button);
    support::append_child(&grid, &border);
    button.set_value(PropertyIndex(uno_meta::tables::PROP_CANVAS_ZINDEX), Value::I32(1)).unwrap();
    UIElement::add_handler(&button, EventIndex(EVENT_BUTTONBASE_CLICK), count_click, std::ptr::null_mut(), None, false);
    let before = clicks();
    root.set_content(&grid);
    root.layout().expect("layout");

    let bounds = support::arranged_rect(&button);
    let x = f64::from(bounds.x + bounds.width / 2.0);
    let y = f64::from(bounds.y + bounds.height / 2.0);
    send(&root, mouse(InputKind::PointerMove, x, y, false));
    send(&root, mouse(InputKind::PointerDown, x, y, true));
    send(&root, mouse(InputKind::PointerUp, x, y, false));
    root.pump();
    assert_eq!(clicks() - before, 1);
}

#[test]
fn button_is_activatable_by_name_and_starts_in_normal() {
    let button = activate("Microsoft.UI.Xaml.Controls.Button").expect("Button activates");
    assert_eq!(button.type_index(), TypeIndex(TYPE_BUTTON));
    let (_root, button) = laid_out_button();
    assert_eq!(current_state(&button).as_deref(), Some("Normal"), "OnApplyTemplate syncs the state");
    assert!(!ButtonBase::is_pressed(&button) && !ButtonBase::is_pointer_over(&button));
}

#[test]
fn hover_sets_is_pointer_over_and_goes_to_pointer_over() {
    let (root, button) = laid_out_button();
    send(&root, mouse(InputKind::PointerMove, 50.0, 50.0, false));
    assert!(ButtonBase::is_pointer_over(&button));
    assert_eq!(current_state(&button).as_deref(), Some("PointerOver"));
    send(&root, mouse(InputKind::PointerMove, 180.0, 180.0, false));
    assert!(!ButtonBase::is_pointer_over(&button));
    assert_eq!(current_state(&button).as_deref(), Some("Normal"));
}

#[test]
fn press_goes_to_pressed_and_release_clicks_once() {
    let (root, button) = laid_out_button();
    let before = clicks();
    send(&root, mouse(InputKind::PointerMove, 50.0, 50.0, false));
    send(&root, mouse(InputKind::PointerDown, 50.0, 50.0, true));
    assert!(ButtonBase::is_pressed(&button));
    assert_eq!(current_state(&button).as_deref(), Some("Pressed"));
    assert_eq!(clicks(), before, "ClickMode.Release does not click on the press");
    send(&root, mouse(InputKind::PointerUp, 50.0, 50.0, false));
    assert!(!ButtonBase::is_pressed(&button));
    assert_eq!(clicks(), before + 1, "the release clicks");
    assert_eq!(current_state(&button).as_deref(), Some("PointerOver"), "the mouse is still over the button");
}

#[test]
fn click_mode_press_clicks_on_the_press() {
    let (root, button) = laid_out_button();
    button.set_value(PropertyIndex(PROP_BUTTONBASE_CLICKMODE), Value::Enum(1)).expect("ClickMode.Press");
    let before = clicks();
    send(&root, mouse(InputKind::PointerDown, 50.0, 50.0, true));
    assert_eq!(clicks(), before + 1);
    send(&root, mouse(InputKind::PointerUp, 50.0, 50.0, false));
    assert_eq!(clicks(), before + 1, "no second click on the release");
}

#[test]
fn disabled_goes_to_disabled_and_ignores_presses() {
    let (root, button) = laid_out_button();
    send(&root, mouse(InputKind::PointerMove, 50.0, 50.0, false));
    button.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false)).expect("IsEnabled");
    assert_eq!(current_state(&button).as_deref(), Some("Disabled"));
    assert!(!ButtonBase::is_pointer_over(&button), "disabling clears the state flags");
    let before = clicks();
    send(&root, mouse(InputKind::PointerDown, 50.0, 50.0, true));
    send(&root, mouse(InputKind::PointerUp, 50.0, 50.0, false));
    assert_eq!(clicks(), before);
    assert_eq!(current_state(&button).as_deref(), Some("Disabled"));
    button.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true)).expect("IsEnabled");
    assert_ne!(current_state(&button).as_deref(), Some("Disabled"));
}

#[test]
fn press_takes_pointer_focus_and_focus_visual_setters_apply() {
    let (root, button) = laid_out_button();
    // The Fluent Button style's focus contract: UseSystemFocusVisuals and FocusVisualMargin
    // setters (there is no Focused visual state).
    let style = Style::create_for_target(TypeIndex(TYPE_BUTTON));
    let setters = Style::setters(&style);
    let margin = Value::Struct(StructValue::Thickness(Thickness { left: -3.0, top: -3.0, right: -3.0, bottom: -3.0 }));
    for (property, value) in [
        (PROP_UIELEMENT_USESYSTEMFOCUSVISUALS, Value::Bool(true)),
        (PROP_FRAMEWORKELEMENT_FOCUSVISUALMARGIN, margin.clone()),
    ] {
        SetterBaseCollection::add(&setters, &Setter::create_with(PropertyIndex(property), value)).expect("setter");
    }
    button.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), Value::Object(style)).expect("Style");
    assert_eq!(button.get_value(PropertyIndex(PROP_UIELEMENT_USESYSTEMFOCUSVISUALS)), Value::Bool(true));
    assert_eq!(button.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FOCUSVISUALMARGIN)), margin);

    send(&root, mouse(InputKind::PointerDown, 50.0, 50.0, true));
    assert_eq!(UIElement::focus_state(&button), FocusState::Pointer, "ButtonBase::OnPointerPressed focuses");
    send(&root, mouse(InputKind::PointerUp, 50.0, 50.0, false));
    assert_eq!(current_state(&button).as_deref(), Some("PointerOver"), "focus adds no CommonStates state");
}

// ---------------------------------------------------------------------------------------------
// IsEnabled coercion (`CUIElement::CoerceIsEnabled`, plan 08-26)

fn is_enabled(control: &DependencyObject) -> bool {
    matches!(control.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(true))
}

fn set_enabled(control: &DependencyObject, enabled: bool) {
    control.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(enabled)).expect("IsEnabled");
}

/// Port of uno@2644c82a6f Given_Button.When_Enabled_Inside_Disabled_Control.
#[test]
fn when_enabled_inside_disabled_control() {
    let root = support::TestRoot::new(SizeF { width: 200.0, height: 200.0 }, 1.0);
    let sut = Button::create();
    set_enabled(&sut, true);
    let cc = activate("Microsoft.UI.Xaml.Controls.ContentControl").expect("ContentControl");
    set_enabled(&cc, false);
    cc.set_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT), Value::Object(sut.clone())).expect("Content");
    root.set_content(&cc);
    root.layout().expect("layout");

    // The button should be disabled because the outer control is disabled.
    assert!(!is_enabled(&cc));
    assert!(!is_enabled(&sut));

    // Once the outer control is enabled, the button can control its own IsEnabled.
    set_enabled(&cc, true);
    assert!(is_enabled(&cc));
    assert!(is_enabled(&sut));

    // The value set while running instead of during initialization.
    set_enabled(&cc, false);
    assert!(!is_enabled(&cc));
    assert!(!is_enabled(&sut));

    // Button.IsEnabled does not affect the outer ContentControl.IsEnabled.
    set_enabled(&sut, true);
    assert!(!is_enabled(&cc));
    assert!(!is_enabled(&sut));

    set_enabled(&sut, false);
    assert!(!is_enabled(&cc));
    assert!(!is_enabled(&sut));
}

/// T-08-32: a button disabled only by its parent ignores input and shows `Disabled`; the
/// parent re-enabling it restores both.
#[test]
fn button_inside_disabled_parent_ignores_click_until_parent_is_enabled() {
    let (root, button) = laid_out_button();
    let grid = button.parent().expect("grid");
    let host = activate("Microsoft.UI.Xaml.Controls.UserControl").expect("UserControl");
    root.set_content(&host);
    host.set_value(PropertyIndex(PROP_USERCONTROL_CONTENT), Value::Object(grid)).expect("Content");
    root.layout().expect("layout");
    let before = clicks();

    set_enabled(&host, false);
    assert!(!is_enabled(&button), "coerced by the disabled parent");
    assert_eq!(current_state(&button).as_deref(), Some("Disabled"));
    send(&root, mouse(InputKind::PointerDown, 50.0, 50.0, true));
    send(&root, mouse(InputKind::PointerUp, 50.0, 50.0, false));
    assert_eq!(clicks(), before, "a parent-disabled button ignores the click");

    set_enabled(&host, true);
    assert!(is_enabled(&button));
    assert_ne!(current_state(&button).as_deref(), Some("Disabled"));
    send(&root, mouse(InputKind::PointerDown, 50.0, 50.0, true));
    send(&root, mouse(InputKind::PointerUp, 50.0, 50.0, false));
    assert_eq!(clicks(), before + 1);
}

fn cannot_execute(_command: &Strong<DependencyObject>, _parameter: &Value) -> bool {
    false
}

fn execute_nothing(_command: &Strong<DependencyObject>, _parameter: &Value) {}

static NEVER_FNS: ICommandFns = ICommandFns { can_execute: cannot_execute, execute: execute_nothing };
static NEVER_VTABLE: ClassVTable =
    ClassVTable { type_index: TypeIndex(TYPE_XAMLUICOMMAND), overrides: Some(&NEVER_FNS), ..ClassVTable::EMPTY };

/// Port of uno@2644c82a6f Given_Button.When_Moved_Then_CanExecute_False_Button_Stays_Disabled
/// (both data rows).
#[test]
fn when_moved_then_can_execute_false_button_stays_disabled() {
    for move_parent_panel in [true, false] {
        let root = support::TestRoot::new(SizeF { width: 200.0, height: 200.0 }, 1.0);
        let host_a = activate("Microsoft.UI.Xaml.Controls.UserControl").expect("UserControl");
        set_enabled(&host_a, true);
        let host_b = activate("Microsoft.UI.Xaml.Controls.UserControl").expect("UserControl");
        let button = Button::create();
        button.set_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT), Value::Str("cmd".into())).expect("Content");
        button
            .set_value(PropertyIndex(PROP_BUTTONBASE_COMMAND), Value::Object(DependencyObject::new(&NEVER_VTABLE)))
            .expect("Command");
        let panel = Grid::create();
        let moved = if move_parent_panel {
            support::append_child(&panel, &button);
            panel.clone()
        } else {
            button.clone()
        };

        host_a.set_value(PropertyIndex(PROP_USERCONTROL_CONTENT), Value::Object(moved.clone())).expect("Content");
        let stack = Grid::create();
        support::append_child(&stack, &host_a);
        support::append_child(&stack, &host_b);
        root.set_content(&stack);
        root.layout().expect("layout");
        assert!(!is_enabled(&button), "Button whose command can't execute, before the move ({move_parent_panel})");

        host_a.clear_value(PropertyIndex(PROP_USERCONTROL_CONTENT)).expect("clear");
        host_b.set_value(PropertyIndex(PROP_USERCONTROL_CONTENT), Value::Object(moved)).expect("Content");
        root.layout().expect("layout");
        assert!(!is_enabled(&button), "Button whose command can't execute, after the move ({move_parent_panel})");
    }
}

// ---------------------------------------------------------------------------------------------
// ContextFlyout: the menu of a Button opens instead of a click

thread_local! {
    static FLYOUT_OPENED: Cell<usize> = const { Cell::new(0) };
    static HOLDS: Cell<usize> = const { Cell::new(0) };
}

extern "C" fn count_opened(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    FLYOUT_OPENED.set(FLYOUT_OPENED.get() + 1);
}

extern "C" fn count_hold(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let holding = args.payload::<HoldingRoutedEventArgs>().expect("Holding args");
    if holding.holding_state() == HoldingState::Started {
        HOLDS.set(HOLDS.get() + 1);
    }
}

/// `new ScrollViewer { Content = content, Width = 300, Height = 200 }` with a minimal template.
fn scroll_viewer(content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    fn recipe(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let root = Border::create();
        let presenter = ScrollContentPresenter::create();
        cx.register_name("ScrollContentPresenter", &presenter).expect("name");
        Border::set_child(&root, Some(&presenter)).expect("presenter");
        root
    }
    let viewer = ScrollViewer::create();
    let template = ControlTemplate::create_for_target(viewer.type_index(), TemplateFactory::new(recipe));
    Control::set_template(&viewer, Some(&template)).expect("Template");
    ContentControl::set_content(&viewer, Value::Object(content.clone())).expect("Content");
    support::set_f64(&viewer, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    support::set_f64(&viewer, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    viewer
}

/// A 200x50 Button with a MenuFlyout as `ContextFlyout`, and the centre of the Button.
fn context_flyout_button(in_scroll_viewer: bool) -> (support::TestRoot, (f64, f64)) {
    let item = MenuFlyoutItem::create();
    MenuFlyoutItem::set_text(&item, "Item").expect("Text");
    let flyout = MenuFlyout::create();
    ItemCollection::append(&MenuFlyout::items(&flyout), Value::Object(item));
    FlyoutBase::add_opened_handler(&flyout, count_opened, std::ptr::null_mut(), None);

    let button = Button::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_BUTTON), TemplateFactory::new(button_template_root));
    Control::set_template(&button, Some(&template)).expect("Template");
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    button.set_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT), Value::Object(flyout)).expect("ContextFlyout");
    UIElement::add_handler(&button, EventIndex(EVENT_BUTTONBASE_CLICK), count_click, std::ptr::null_mut(), None, false);
    UIElement::add_handler(&button, EventIndex(EVENT_UIELEMENT_HOLDING), count_hold, std::ptr::null_mut(), None, false);

    let root = support::TestRoot::new(SizeF { width: 400.0, height: 400.0 }, 1.0);
    root.set_content(&if in_scroll_viewer { scroll_viewer(&button) } else { button.clone() });
    root.layout().expect("layout");
    let matrix = UIElement::transform_to_visual(&button, None);
    (root, (matrix.offset_x + 100.0, matrix.offset_y + 25.0))
}

/// Presses or releases a finger, `at` milliseconds after the start of the test.
fn finger(root: &support::TestRoot, kind: InputKind, (x, y): (f64, f64), at: u64) {
    pump_to(root, at);
    let mut event = support::pointer_event(kind, 7, PointerDeviceKind::Touch, x, y, at * TS);
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if kind == InputKind::PointerDown {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
        event = event.with_pressure(1.0);
    }
    send(root, event.with_flags(flags));
    support::drain_posted_work();
}

/// Runs the timers and the work that are due at `at` milliseconds.
fn pump_to(root: &support::TestRoot, at: u64) {
    root.pump_at(at * TS);
    support::drain_posted_work();
}

/// Port of uno@2644c82a6f Given_Button.When_ContextFlyout_Touch_LongPress_Opens_Flyout_Without_Click.
#[test]
fn when_context_flyout_touch_long_press_opens_flyout_without_click() {
    let (root, center) = context_flyout_button(false);
    finger(&root, InputKind::PointerDown, center, 1000);
    pump_to(&root, 1800);
    assert_eq!(FLYOUT_OPENED.get(), 1, "the flyout opens from the hold, before the release");
    assert_eq!(HOLDS.get(), 1, "the hold is recognised before the release");

    finger(&root, InputKind::PointerUp, center, 1900);
    pump_to(&root, 2050);
    assert_eq!(FLYOUT_OPENED.get(), 1);
    assert_eq!(clicks(), 0, "releasing a hold that opened the flyout must not click");
}

/// Port of uno@2644c82a6f Given_Button.When_ContextFlyout_In_ScrollViewer_Touch_Released_Before_Delayed_Flyout:
/// the menu waits 500 ms more in a ScrollViewer, and a release in that time is a plain click.
#[test]
fn when_context_flyout_in_scroll_viewer_touch_released_before_delayed_flyout() {
    let (root, center) = context_flyout_button(true);
    finger(&root, InputKind::PointerDown, center, 1000);
    pump_to(&root, 1800);
    assert_eq!(HOLDS.get(), 1, "the hold is recognised before the release");
    assert_eq!(FLYOUT_OPENED.get(), 0, "delayed on a pannable element");

    finger(&root, InputKind::PointerUp, center, 1850);
    pump_to(&root, 2300);
    pump_to(&root, 2650);
    assert_eq!(FLYOUT_OPENED.get(), 0, "it must not open after the release");
    assert_eq!(clicks(), 1, "a hold released before the flyout opened is a click");
}

/// Port of uno@2644c82a6f Given_Button.When_ContextFlyout_In_ScrollViewer_Touch_Held_Until_Delayed_Flyout_Opens.
#[test]
fn when_context_flyout_in_scroll_viewer_touch_held_until_delayed_flyout_opens() {
    let (root, center) = context_flyout_button(true);
    finger(&root, InputKind::PointerDown, center, 1000);
    pump_to(&root, 1800);
    pump_to(&root, 2300);
    assert_eq!(FLYOUT_OPENED.get(), 1, "opens while still holding");

    finger(&root, InputKind::PointerUp, center, 2400);
    pump_to(&root, 2550);
    assert_eq!(FLYOUT_OPENED.get(), 1);
    assert_eq!(clicks(), 0, "releasing a hold that opened the flyout must not click");
}

/// Port of uno@2644c82a6f Given_Button.When_ContextFlyout_RightClick_Opens_Flyout_Without_Click.
#[test]
fn when_context_flyout_right_click_opens_flyout_without_click() {
    let (root, (x, y)) = context_flyout_button(false);
    let pressed = UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_RIGHT_BUTTON;
    for (kind, flags) in [(InputKind::PointerDown, pressed), (InputKind::PointerUp, 0)] {
        let flags = flags | UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
        send(&root, support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, TS).with_flags(flags));
    }
    support::drain_posted_work();
    assert_eq!(FLYOUT_OPENED.get(), 1, "the flyout opens from the right click");
    assert_eq!(clicks(), 0, "a right click must not click the button");
}
