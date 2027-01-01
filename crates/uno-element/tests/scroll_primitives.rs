//! Scroll primitives (CTRL-01, CTRL-04): `Thumb`, `RepeatButton`, `RangeBase` and their peers,
//! driven through `window_input` and the pump clock, with the ported Uno `RangeBaseTests`.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Thumb_Partial.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Primitives/RangeBase/RangeBaseTests.cs

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::scrolling::{
    DragCompletedEventArgs, DragDeltaEventArgs, DragStartedEventArgs, RangeBase, RangeBaseOverrides,
    RangeBaseValueChangedEventArgs, RepeatButton, Thumb,
};
use uno_element::{
    Border, ButtonBase, Control, ControlTemplate, EventIndex, Grid, RoutedEventArgs, TemplateContext,
    TemplateFactory, UIElement, VisualState, VisualStateGroup, VisualStateManager, activate, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_RANGEBASE_VALUECHANGED, PROP_BORDER_BACKGROUND, PROP_BUTTONBASE_CLICKMODE,
    PROP_RANGEBASE_LARGECHANGE, PROP_RANGEBASE_MAXIMUM, PROP_RANGEBASE_MINIMUM, PROP_RANGEBASE_SMALLCHANGE,
    PROP_RANGEBASE_VALUE, PROP_REPEATBUTTON_DELAY, PROP_REPEATBUTTON_INTERVAL, TYPE_RANGEBASE, TYPE_REPEATBUTTON,
    EVENT_THUMB_DRAGCOMPLETED, EVENT_THUMB_DRAGDELTA, EVENT_THUMB_DRAGSTARTED, PROP_CONTROL_BACKGROUND, PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_THUMB,
};
use uno_props::{ClassVTable, DependencyObject, LocalValue, PropertyError, SolidColorBrush, Value};
use uno_types::{SizeF, Thickness};

const TS: u64 = 1_000_000;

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

/// The current state of `group_name` on the control's template root.
fn current_state(control: &DependencyObject, group_name: &str) -> Option<String> {
    let root = Control::template_root(control)?;
    let group = VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|group| VisualStateGroup::name(group).as_deref() == Some(group_name))?;
    VisualStateGroup::current_state(&group).and_then(|state| VisualState::name(&state))
}

/// A 200x200 root with `control` (100x40) at (20, 20), laid out with its default style.
fn laid_out(control: &Strong<DependencyObject>) -> support::TestRoot {
    let root = support::TestRoot::new(SizeF { width: 200.0, height: 200.0 }, 1.0);
    let grid = Grid::create();
    support::set_f64(control, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(control, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    support::set_enum(control, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(control, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_thickness(
        control,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness { left: 20.0, top: 20.0, right: 0.0, bottom: 0.0 },
    );
    support::append_child(&grid, control);
    root.set_content(&grid);
    root.layout().expect("layout");
    root
}

// ---------------------------------------------------------------------------------------------
// Thumb

#[derive(Debug, PartialEq)]
enum Drag {
    Started(DragStartedEventArgs),
    Delta(DragDeltaEventArgs),
    Completed(DragCompletedEventArgs),
}

thread_local! {
    static DRAGS: RefCell<Vec<Drag>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_drag(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let drag = if let Some(started) = args.payload::<DragStartedEventArgs>() {
        Drag::Started(*started)
    } else if let Some(delta) = args.payload::<DragDeltaEventArgs>() {
        Drag::Delta(*delta)
    } else if let Some(completed) = args.payload::<DragCompletedEventArgs>() {
        Drag::Completed(*completed)
    } else {
        return;
    };
    DRAGS.with(|drags| drags.borrow_mut().push(drag));
}

fn take_drags() -> Vec<Drag> {
    DRAGS.with(|drags| std::mem::take(&mut *drags.borrow_mut()))
}

fn laid_out_thumb() -> (support::TestRoot, Strong<DependencyObject>) {
    let thumb = Thumb::create();
    // The generic.xaml `ThumbBackground` brush is not vendored; a local Background makes the
    // template's `Background` border hit-testable as the real brush would.
    thumb
        .set_value(
            PropertyIndex(PROP_CONTROL_BACKGROUND),
            Value::Object(SolidColorBrush::from_string("#FF808080").expect("brush")),
        )
        .expect("Background");
    let root = laid_out(&thumb);
    for event in [EVENT_THUMB_DRAGSTARTED, EVENT_THUMB_DRAGDELTA, EVENT_THUMB_DRAGCOMPLETED] {
        UIElement::add_handler(&thumb, EventIndex(event), record_drag, std::ptr::null_mut(), None, false);
    }
    take_drags();
    (root, thumb)
}

#[test]
fn tracer_dragging_a_templated_thumb_raises_drag_events_and_visits_pressed() {
    let (root, thumb) = laid_out_thumb();
    assert!(Control::template_root(&thumb).is_some(), "the generic.xaml default style applied a template");
    assert_eq!(current_state(&thumb, "CommonStates").as_deref(), Some("Normal"));

    let mut states = Vec::new();
    send(&root, mouse(InputKind::PointerMove, 30.0, 30.0, false));
    states.extend(current_state(&thumb, "CommonStates"));
    send(&root, mouse(InputKind::PointerDown, 30.0, 30.0, true));
    assert!(Thumb::is_dragging(&thumb));
    states.extend(current_state(&thumb, "CommonStates"));
    send(&root, mouse(InputKind::PointerMove, 60.0, 30.0, true));
    send(&root, mouse(InputKind::PointerUp, 60.0, 30.0, false));
    states.extend(current_state(&thumb, "CommonStates"));
    assert!(!Thumb::is_dragging(&thumb));

    assert_eq!(states, ["PointerOver", "Pressed", "PointerOver"]);
    assert_eq!(
        take_drags(),
        [
            // The press point in the parent (Grid at the origin) coordinates.
            Drag::Started(DragStartedEventArgs { horizontal_offset: 30.0, vertical_offset: 30.0 }),
            Drag::Delta(DragDeltaEventArgs { horizontal_change: 30.0, vertical_change: 0.0 }),
            Drag::Completed(DragCompletedEventArgs { horizontal_change: 30.0, vertical_change: 0.0, canceled: false }),
        ]
    );
}

#[test]
fn thumb_is_activatable_and_reports_no_delta_for_an_unmoved_pointer() {
    let thumb = activate("Microsoft.UI.Xaml.Controls.Primitives.Thumb").expect("Thumb activates");
    assert_eq!(thumb.type_index(), TypeIndex(TYPE_THUMB));
    let (root, thumb) = laid_out_thumb();
    send(&root, mouse(InputKind::PointerDown, 30.0, 30.0, true));
    send(&root, mouse(InputKind::PointerMove, 30.0, 30.0, true));
    send(&root, mouse(InputKind::PointerMove, 30.0, 35.0, true));
    send(&root, mouse(InputKind::PointerUp, 30.0, 35.0, false));
    assert_eq!(
        take_drags(),
        [
            Drag::Started(DragStartedEventArgs { horizontal_offset: 30.0, vertical_offset: 30.0 }),
            Drag::Delta(DragDeltaEventArgs { horizontal_change: 0.0, vertical_change: 5.0 }),
            Drag::Completed(DragCompletedEventArgs { horizontal_change: 0.0, vertical_change: 5.0, canceled: false }),
        ],
        "a move to the same position raises no DragDelta (Thumb_Partial.cpp:285)"
    );
    assert!(!Thumb::is_dragging(&thumb));
}

#[test]
fn cancel_drag_completes_with_canceled_and_later_moves_raise_nothing() {
    let (root, thumb) = laid_out_thumb();
    send(&root, mouse(InputKind::PointerDown, 30.0, 30.0, true));
    send(&root, mouse(InputKind::PointerMove, 40.0, 30.0, true));
    Thumb::cancel_drag(&thumb);
    assert!(!Thumb::is_dragging(&thumb));
    send(&root, mouse(InputKind::PointerMove, 50.0, 30.0, true));
    send(&root, mouse(InputKind::PointerUp, 50.0, 30.0, false));
    assert_eq!(
        take_drags(),
        [
            Drag::Started(DragStartedEventArgs { horizontal_offset: 30.0, vertical_offset: 30.0 }),
            Drag::Delta(DragDeltaEventArgs { horizontal_change: 10.0, vertical_change: 0.0 }),
            Drag::Completed(DragCompletedEventArgs { horizontal_change: 10.0, vertical_change: 0.0, canceled: true }),
        ]
    );
    Thumb::cancel_drag(&thumb);
    assert!(take_drags().is_empty(), "CancelDrag outside a drag raises nothing");
}

#[test]
fn disabling_a_dragging_thumb_completes_the_drag_and_goes_to_disabled() {
    let (root, thumb) = laid_out_thumb();
    send(&root, mouse(InputKind::PointerDown, 30.0, 30.0, true));
    thumb.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false)).expect("IsEnabled");
    assert!(!Thumb::is_dragging(&thumb));
    assert!(!Thumb::is_pointer_over(&thumb));
    assert_eq!(current_state(&thumb, "CommonStates").as_deref(), Some("Disabled"));
    assert_eq!(
        take_drags(),
        [
            Drag::Started(DragStartedEventArgs { horizontal_offset: 30.0, vertical_offset: 30.0 }),
            Drag::Completed(DragCompletedEventArgs { horizontal_change: 0.0, vertical_change: 0.0, canceled: false }),
        ]
    );
}

#[test]
fn ignore_touch_input_skips_touch_presses() {
    let (root, thumb) = laid_out_thumb();
    Thumb::set_ignore_touch_input(&thumb, true);
    let touch = support::pointer_event(InputKind::PointerDown, 7, PointerDeviceKind::Touch, 30.0, 30.0, TS)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY | UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON);
    send(&root, touch);
    assert!(!Thumb::is_dragging(&thumb));
    assert!(take_drags().is_empty());
}

// ---------------------------------------------------------------------------------------------
// RepeatButton

thread_local! {
    static CLICKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

extern "C" fn count_click(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    CLICKS.with(|clicks| clicks.set(clicks.get() + 1));
}

fn clicks() -> usize {
    CLICKS.with(std::cell::Cell::get)
}

/// A Border root with the RepeatButton template's CommonStates and focus states
/// (RepeatButton_Partial.cpp:54-85).
fn repeat_button_template_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    root.set_value(
        PropertyIndex(PROP_BORDER_BACKGROUND),
        Value::Object(SolidColorBrush::from_string("#FF0000FF").expect("brush")),
    )
    .expect("Background");
    cx.register_name("Root", &root).expect("register Root");
    let common = VisualStateGroup::create_named("CommonStates");
    for name in ["Normal", "PointerOver", "Pressed", "Disabled"] {
        VisualStateGroup::add_state(&common, &VisualState::create_named(name)).expect(name);
    }
    let focus = VisualStateGroup::create_named("FocusStates");
    for name in ["Focused", "Unfocused", "PointerFocused"] {
        VisualStateGroup::add_state(&focus, &VisualState::create_named(name)).expect(name);
    }
    VisualStateManager::set_visual_state_groups(&root, &[common, focus]).expect("groups");
    root
}

fn laid_out_repeat_button() -> (support::TestRoot, Strong<DependencyObject>) {
    let button = RepeatButton::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_REPEATBUTTON),
        TemplateFactory::new(repeat_button_template_root),
    );
    Control::set_template(&button, Some(&template)).expect("Template");
    let root = laid_out(&button);
    UIElement::add_handler(&button, EventIndex(EVENT_BUTTONBASE_CLICK), count_click, std::ptr::null_mut(), None, false);
    (root, button)
}

#[test]
fn repeat_button_defaults_follow_winui() {
    let button = activate("Microsoft.UI.Xaml.Controls.Primitives.RepeatButton").expect("RepeatButton activates");
    assert_eq!(button.type_index(), TypeIndex(TYPE_REPEATBUTTON));
    assert_eq!(RepeatButton::delay(&button), 500, "Delay metadata default");
    assert_eq!(RepeatButton::interval(&button), 33, "Interval metadata default");
    assert_eq!(ButtonBase::click_mode(&button), 1, "Initialize sets ClickMode.Press");
    assert!(
        matches!(button.read_local_value(PropertyIndex(PROP_BUTTONBASE_CLICKMODE)), LocalValue::Value(_)),
        "ClickMode.Press is a local value (put_ClickMode in Initialize)"
    );
    assert_eq!(
        button.set_value(PropertyIndex(PROP_REPEATBUTTON_DELAY), Value::I32(-1)),
        Err(PropertyError::InvalidValue)
    );
    assert_eq!(
        button.set_value(PropertyIndex(PROP_REPEATBUTTON_INTERVAL), Value::I32(0)),
        Err(PropertyError::InvalidValue)
    );
    assert_eq!(RepeatButton::delay(&button), 500, "a rejected Delay is not stored");
}

#[test]
fn holding_a_repeat_button_clicks_on_press_then_after_delay_and_every_interval_of_pump_time() {
    const MS: u64 = 1_000_000;
    let (root, button) = laid_out_repeat_button();
    button.set_value(PropertyIndex(PROP_REPEATBUTTON_DELAY), Value::I32(250)).expect("Delay");
    button.set_value(PropertyIndex(PROP_REPEATBUTTON_INTERVAL), Value::I32(50)).expect("Interval");
    root.pump_at(0);
    let before = clicks();
    send(&root, mouse(InputKind::PointerMove, 50.0, 30.0, false));
    send(&root, mouse(InputKind::PointerDown, 50.0, 30.0, true));
    assert_eq!(clicks(), before + 1, "ClickMode.Press clicks on the press");
    assert_eq!(current_state(&button, "CommonStates").as_deref(), Some("Pressed"));
    for ms in 1..=600 {
        root.pump_at(ms * MS);
        if ms == 249 {
            assert_eq!(clicks(), before + 1, "no repeat before Delay");
        }
    }
    // Ticks at 250 (Delay) and then every 50 ms (Interval) up to 600: 250, 300, ..., 600.
    let repeats = 1 + (600 - 250) / 50;
    assert_eq!(clicks(), before + 1 + repeats);
    send(&root, mouse(InputKind::PointerUp, 50.0, 30.0, false));
    for ms in 601..=1000 {
        root.pump_at(ms * MS);
    }
    assert_eq!(clicks(), before + 1 + repeats, "the release stops the repeats");
    assert_eq!(current_state(&button, "CommonStates").as_deref(), Some("PointerOver"));
}

#[test]
fn a_repeat_button_stops_repeating_when_the_pointer_is_no_longer_over_it() {
    const MS: u64 = 1_000_000;
    let (root, button) = laid_out_repeat_button();
    root.pump_at(0);
    let before = clicks();
    send(&root, mouse(InputKind::PointerMove, 50.0, 30.0, false));
    send(&root, mouse(InputKind::PointerDown, 50.0, 30.0, true));
    send(&root, mouse(InputKind::PointerMove, 190.0, 190.0, true));
    assert!(!ButtonBase::is_pointer_over(&button));
    for ms in 1..=1000 {
        root.pump_at(ms * MS);
    }
    assert_eq!(clicks(), before + 1, "TickCallback stops the timer: pressed but not under the pointer");
}

/// `RepeatButton::OnPointerMoved` (RepeatButton_Partial.cpp:339-353) leaves out ButtonBase's:
/// `IsPressed` stays true outside, so the repeats can go on when the pointer is back.
#[test]
fn a_held_repeat_button_repeats_again_when_the_pointer_comes_back() {
    const MS: u64 = 1_000_000;
    let (root, button) = laid_out_repeat_button();
    button.set_value(PropertyIndex(PROP_REPEATBUTTON_DELAY), Value::I32(250)).expect("Delay");
    button.set_value(PropertyIndex(PROP_REPEATBUTTON_INTERVAL), Value::I32(50)).expect("Interval");
    root.pump_at(0);
    let before = clicks();
    let run = |from: u64, to: u64| {
        for ms in from..=to {
            root.pump_at(ms * MS);
        }
        clicks() - before
    };
    send(&root, mouse(InputKind::PointerMove, 50.0, 30.0, false));
    send(&root, mouse(InputKind::PointerDown, 50.0, 30.0, true));
    // The press, then 250, 300, 350 and 400 ms.
    assert_eq!(run(1, 400), 5, "held over the button");
    send(&root, mouse(InputKind::PointerMove, 190.0, 190.0, true));
    assert!(ButtonBase::is_pressed(&button), "a RepeatButton stays pressed outside");
    assert_eq!(run(401, 1000), 5, "held outside");
    send(&root, mouse(InputKind::PointerMove, 50.0, 30.0, true));
    assert!(ButtonBase::is_pressed(&button));
    // The delay again, from 1000 on: 1250, 1300, 1350 and 1400 ms.
    assert_eq!(run(1001, 1400), 9, "back over the button");
    send(&root, mouse(InputKind::PointerMove, 190.0, 190.0, true));
    send(&root, mouse(InputKind::PointerUp, 190.0, 190.0, false));
    assert!(!ButtonBase::is_pressed(&button));
    assert_eq!(run(1401, 2400), 9, "a release outside raises no extra Click");
}

#[test]
fn repeat_button_focus_states_include_pointer_focused() {
    let (root, button) = laid_out_repeat_button();
    assert_eq!(current_state(&button, "FocusStates").as_deref(), Some("Unfocused"));
    send(&root, mouse(InputKind::PointerMove, 50.0, 30.0, false));
    send(&root, mouse(InputKind::PointerDown, 50.0, 30.0, true));
    send(&root, mouse(InputKind::PointerUp, 50.0, 30.0, false));
    assert_eq!(current_state(&button, "FocusStates").as_deref(), Some("PointerFocused"));
}

// ---------------------------------------------------------------------------------------------
// RangeBase

thread_local! {
    static VALUE_CHANGES: RefCell<Vec<(f64, f64)>> = const { RefCell::new(Vec::new()) };
    static INVARIANT_BROKEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Records each `ValueChanged` and checks `Minimum <= Maximum` and `Value` in range when it runs
/// (the IsRangeValueKeptBetweenMaxAndMin handler).
extern "C" fn record_value_changed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let (min, max, value) = (RangeBase::minimum(sender), RangeBase::maximum(sender), RangeBase::value(sender));
    if !(min <= max && value >= min && value <= max) {
        INVARIANT_BROKEN.with(|broken| broken.set(true));
    }
    if let Some(change) = args.payload::<RangeBaseValueChangedEventArgs>() {
        VALUE_CHANGES.with(|changes| changes.borrow_mut().push((change.old_value, change.new_value)));
    }
}

fn take_value_changes() -> Vec<(f64, f64)> {
    VALUE_CHANGES.with(|changes| std::mem::take(&mut *changes.borrow_mut()))
}

/// A RangeBase (abstract in WinUI; Slider/ProgressBar are Phase 8) with a recording handler.
fn range_base() -> Strong<DependencyObject> {
    let range = RangeBase::create_with_vtable(TypeIndex(TYPE_RANGEBASE), RangeBase::class_vtable());
    UIElement::add_handler(&range, EventIndex(EVENT_RANGEBASE_VALUECHANGED), record_value_changed, std::ptr::null_mut(), None, false);
    take_value_changes();
    INVARIANT_BROKEN.with(|broken| broken.set(false));
    range
}

fn set(range: &DependencyObject, property: u32, value: f64) {
    range.set_value(PropertyIndex(property), Value::F64(value)).expect("finite RangeBase value");
}

fn values(range: &DependencyObject) -> (f64, f64, f64) {
    (RangeBase::minimum(range), RangeBase::value(range), RangeBase::maximum(range))
}

#[test]
fn does_fire_range_value_changed_event() {
    let range = range_base();
    set(&range, PROP_RANGEBASE_VALUE, 0.0);
    set(&range, PROP_RANGEBASE_VALUE, 1.0);
    assert_eq!(take_value_changes(), [(0.0, 1.0)]);
}

#[test]
fn is_range_value_kept_between_max_and_min() {
    let range = range_base();
    set(&range, PROP_RANGEBASE_VALUE, 0.0);
    set(&range, PROP_RANGEBASE_MAXIMUM, 100.0);
    set(&range, PROP_RANGEBASE_MINIMUM, 0.0);
    take_value_changes();
    // (minimum, maximum, value) in the upstream order of the seven cases.
    for (case, (min, max, value)) in [
        (0.0, 100.0, 50.0),
        (0.0, 100.0, -50.0),
        (100.0, 0.0, 150.0),
        (50.0, 0.0, -50.0),
        (-100.0, 100.0, 50.0),
        (-100.0, -50.0, -100.0),
        (-0.5, 0.5, 0.5),
    ]
    .into_iter()
    .enumerate()
    {
        // Case 4 sets Maximum before Minimum.
        if case == 3 {
            set(&range, PROP_RANGEBASE_MAXIMUM, max);
            set(&range, PROP_RANGEBASE_MINIMUM, min);
        } else {
            set(&range, PROP_RANGEBASE_MINIMUM, min);
            set(&range, PROP_RANGEBASE_MAXIMUM, max);
        }
        set(&range, PROP_RANGEBASE_VALUE, value);
        assert!(!take_value_changes().is_empty(), "case {}: ValueChanged fired", case + 1);
        assert!(!INVARIANT_BROKEN.with(std::cell::Cell::get), "case {}: Minimum <= Value <= Maximum in every ValueChanged", case + 1);
        let (min, value, max) = values(&range);
        assert!(min <= max && (min..=max).contains(&value), "case {}: {min} <= {value} <= {max}", case + 1);
    }
    assert_eq!(values(&range), (-0.5, 0.5, 0.5));
}

#[test]
fn when_value_set_before_maximum_will_be_recoerced_progress_bar() {
    let range = range_base();
    set(&range, PROP_RANGEBASE_MINIMUM, 0.0);
    set(&range, PROP_RANGEBASE_MAXIMUM, 1.0);
    set(&range, PROP_RANGEBASE_VALUE, 0.0);
    set(&range, PROP_RANGEBASE_VALUE, 25.0);
    assert_eq!(RangeBase::value(&range), 1.0, "clamped to Maximum 1");
    set(&range, PROP_RANGEBASE_MAXIMUM, 100.0);
    assert_eq!(RangeBase::value(&range), 25.0, "re-coerced from the uncoerced value");
}

#[test]
fn when_value_set_before_maximum_will_be_recoerced_slider() {
    // Slider and ProgressBar run the same RangeBase coercion (RangeBase.cpp:77-184); a style
    // supplying Maximum after the local Value is the same write order.
    let range = range_base();
    set(&range, PROP_RANGEBASE_MINIMUM, 0.0);
    set(&range, PROP_RANGEBASE_MAXIMUM, 1.0);
    set(&range, PROP_RANGEBASE_VALUE, 0.0);
    set(&range, PROP_RANGEBASE_VALUE, 25.0);
    range
        .set_value_with_source(PropertyIndex(PROP_RANGEBASE_MAXIMUM), Value::F64(100.0), uno_props::BaseSource::Style)
        .expect("style Maximum");
    // The local Maximum (1) still wins over the style's; clearing it exposes the style value.
    range.clear_value(PropertyIndex(PROP_RANGEBASE_MAXIMUM)).expect("clear");
    assert_eq!(RangeBase::maximum(&range), 100.0);
    assert_eq!(RangeBase::value(&range), 25.0, "Value is re-coerced against the style's Maximum");
}

#[test]
fn min_max_value_set_through_markup_work() {
    // The XAML loader writes attributes in document order; each of the six upstream orders.
    for order in [
        [PROP_RANGEBASE_MINIMUM, PROP_RANGEBASE_VALUE, PROP_RANGEBASE_MAXIMUM],
        [PROP_RANGEBASE_MINIMUM, PROP_RANGEBASE_MAXIMUM, PROP_RANGEBASE_VALUE],
        [PROP_RANGEBASE_VALUE, PROP_RANGEBASE_MINIMUM, PROP_RANGEBASE_MAXIMUM],
        [PROP_RANGEBASE_VALUE, PROP_RANGEBASE_MAXIMUM, PROP_RANGEBASE_MINIMUM],
        [PROP_RANGEBASE_MAXIMUM, PROP_RANGEBASE_VALUE, PROP_RANGEBASE_MINIMUM],
        [PROP_RANGEBASE_MAXIMUM, PROP_RANGEBASE_MINIMUM, PROP_RANGEBASE_VALUE],
    ] {
        let range = range_base();
        for property in order {
            let value = match property {
                PROP_RANGEBASE_MINIMUM => 10.0,
                PROP_RANGEBASE_VALUE => 15.0,
                _ => 20.0,
            };
            set(&range, property, value);
        }
        assert_eq!(values(&range), (10.0, 15.0, 20.0), "order {order:?}");
    }
}

#[test]
fn range_base_rejects_nan_and_infinity_and_has_winui_defaults() {
    let range = range_base();
    assert_eq!(values(&range), (0.0, 0.0, 1.0), "Maximum defaults to 1 (GetDefaultValue2)");
    assert_eq!(RangeBase::small_change(&range), 0.1);
    assert_eq!(RangeBase::large_change(&range), 1.0);
    for property in [
        PROP_RANGEBASE_MINIMUM,
        PROP_RANGEBASE_MAXIMUM,
        PROP_RANGEBASE_VALUE,
        PROP_RANGEBASE_SMALLCHANGE,
        PROP_RANGEBASE_LARGECHANGE,
    ] {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                range.set_value(PropertyIndex(property), Value::F64(bad)),
                Err(PropertyError::InvalidValue),
                "EnsureValidDoubleValue rejects {bad} for property {property}"
            );
        }
    }
    assert_eq!(values(&range), (0.0, 0.0, 1.0), "nothing was stored");
}

thread_local! {
    static OTHER_RANGE: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

/// A ValueChanged handler that writes an out-of-range Value on a different RangeBase.
extern "C" fn write_other_range(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(other) = OTHER_RANGE.with(|other| other.borrow().clone()) {
        set(&other, PROP_RANGEBASE_VALUE, 200.0);
    }
}

/// WR-02 regression: the SetDoubleValueHelper bypass is scoped to the object being written, so
/// a handler that runs during one RangeBase's raw write still has its write to another clamped.
#[test]
fn raw_write_bypass_does_not_leak_to_another_range_base() {
    let other = range_base();
    set(&other, PROP_RANGEBASE_MAXIMUM, 100.0);
    OTHER_RANGE.with(|slot| *slot.borrow_mut() = Some(other.clone()));

    let range = RangeBase::create_with_vtable(TypeIndex(TYPE_RANGEBASE), RangeBase::class_vtable());
    set(&range, PROP_RANGEBASE_MAXIMUM, 10.0);
    set(&range, PROP_RANGEBASE_VALUE, 5.0);
    UIElement::add_handler(&range, EventIndex(EVENT_RANGEBASE_VALUECHANGED), write_other_range, std::ptr::null_mut(), None, false);
    // A contracting Minimum raw-writes Maximum and Value; ValueChanged runs inside that write.
    set(&range, PROP_RANGEBASE_MINIMUM, 20.0);
    OTHER_RANGE.with(|slot| *slot.borrow_mut() = None);

    assert_eq!(values(&range), (20.0, 20.0, 20.0));
    assert_eq!(RangeBase::value(&other), 100.0, "the other RangeBase's Value is clamped to its Maximum");
    // Its uncoerced value was recorded too: expanding Maximum re-coerces to the requested 200.
    set(&other, PROP_RANGEBASE_MAXIMUM, 300.0);
    assert_eq!(RangeBase::value(&other), 200.0);
}

#[test]
fn clear_range_bounds_contracts_before_publishing_the_revealed_source() {
    use uno_props::BaseSource;

    let range = RangeBase::create_with_vtable(TypeIndex(TYPE_RANGEBASE), &RECORDING_RANGE_VTABLE);
    let minimum = PropertyIndex(PROP_RANGEBASE_MINIMUM);
    let maximum = PropertyIndex(PROP_RANGEBASE_MAXIMUM);
    set(&range, PROP_RANGEBASE_MAXIMUM, 100.0);
    set(&range, PROP_RANGEBASE_MINIMUM, -100.0);
    set(&range, PROP_RANGEBASE_VALUE, -50.0);
    range.set_value_with_source(minimum, Value::F64(20.0), BaseSource::Style).unwrap();
    range.set_value_with_source(maximum, Value::F64(5.0), BaseSource::BuiltInStyle).unwrap();
    assert_eq!(values(&range), (-100.0, -50.0, 100.0));
    OVERRIDE_CALLS.take();
    range.clear_value(minimum).unwrap();
    assert_eq!(OVERRIDE_CALLS.take(), [("value", -50.0, 20.0), ("min", -100.0, 20.0)]);
    range.clear_value(maximum).unwrap();
    assert_eq!(values(&range), (20.0, 20.0, 20.0));
    assert_eq!(OVERRIDE_CALLS.take(), [("max", 100.0, 20.0)]);
    assert_eq!(range.base_value_source(maximum), BaseSource::BuiltInStyle);
    range.clear_value_with_source(maximum, BaseSource::BuiltInStyle).unwrap();
    assert_eq!(values(&range), (20.0, 20.0, 20.0));
    assert_eq!(range.base_value_source(maximum), BaseSource::Default);
    range.clear_value_with_source(minimum, BaseSource::Style).unwrap();
    assert_eq!(RangeBase::value(&range), 0.0);
    set(&range, PROP_RANGEBASE_MINIMUM, -100.0);
    assert_eq!(RangeBase::value(&range), -50.0);
}

#[test]
fn clear_value_restores_the_winning_request_even_when_the_clamp_does_not_change() {
    use uno_props::BaseSource;

    let range = range_base();
    let value = PropertyIndex(PROP_RANGEBASE_VALUE);
    set(&range, PROP_RANGEBASE_VALUE, 30.0);
    range.set_value_with_source(value, Value::F64(20.0), BaseSource::Style).unwrap();
    range.set_value_with_source(value, Value::F64(10.0), BaseSource::BuiltInStyle).unwrap();
    set(&range, PROP_RANGEBASE_MAXIMUM, 40.0);
    assert_eq!(RangeBase::value(&range), 30.0);
    set(&range, PROP_RANGEBASE_MAXIMUM, 1.0);
    take_value_changes();
    range.clear_value(value).unwrap();
    assert!(take_value_changes().is_empty());
    set(&range, PROP_RANGEBASE_MAXIMUM, 40.0);
    assert_eq!(RangeBase::value(&range), 20.0);
    range.clear_value_with_source(value, BaseSource::Style).unwrap();
    assert_eq!(RangeBase::value(&range), 10.0);
    set(&range, PROP_RANGEBASE_MINIMUM, 5.0);
    range.clear_value_with_source(value, BaseSource::BuiltInStyle).unwrap();
    assert_eq!(RangeBase::value(&range), 5.0);
    range.clear_value(value).unwrap();
    set(&range, PROP_RANGEBASE_MINIMUM, -1.0);
    assert_eq!(RangeBase::value(&range), 0.0);
    assert_eq!(range.read_local_value(value), LocalValue::Unset);
    assert!(!INVARIANT_BROKEN.with(std::cell::Cell::get));
}

#[test]
fn clear_minimum_or_value_during_maximum_contraction_uses_the_revealed_request() {
    use uno_props::BaseSource;

    thread_local! {
        static CLEAR: std::cell::Cell<Option<PropertyIndex>> = const { std::cell::Cell::new(None) };
    }
    extern "C" fn clear_once(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
        if let Some(property) = CLEAR.take()
            && sender.clear_value(property).is_err()
        {
            INVARIANT_BROKEN.with(|broken| broken.set(true));
        }
    }

    for property in [PROP_RANGEBASE_MINIMUM, PROP_RANGEBASE_VALUE] {
        let range = range_base();
        set(&range, PROP_RANGEBASE_MAXIMUM, 100.0);
        set(&range, PROP_RANGEBASE_MINIMUM, 0.0);
        set(&range, PROP_RANGEBASE_VALUE, 50.0);
        let target = PropertyIndex(property);
        range.set_value_with_source(target, Value::F64(80.0), BaseSource::Style).unwrap();
        take_value_changes();
        CLEAR.set(Some(target));
        UIElement::add_handler(&range, EventIndex(EVENT_RANGEBASE_VALUECHANGED), clear_once, std::ptr::null_mut(), None, false);
        set(&range, PROP_RANGEBASE_MAXIMUM, 10.0);
        if property == PROP_RANGEBASE_MINIMUM {
            assert_eq!(values(&range), (80.0, 80.0, 80.0));
            assert_eq!(take_value_changes(), [(50.0, 10.0), (10.0, 80.0)]);
            set(&range, PROP_RANGEBASE_MINIMUM, 0.0);
            assert_eq!(RangeBase::value(&range), 50.0);
        } else {
            assert_eq!(values(&range), (0.0, 10.0, 10.0));
            assert_eq!(take_value_changes(), [(50.0, 10.0)]);
            set(&range, PROP_RANGEBASE_MAXIMUM, 100.0);
            assert_eq!(RangeBase::value(&range), 80.0);
        }
        assert!(!INVARIANT_BROKEN.with(std::cell::Cell::get));
    }
}

#[test]
fn clear_pending_bound_restores_value_when_the_bound_needs_no_notification() {
    thread_local! {
        static CLEAR: std::cell::Cell<Option<PropertyIndex>> = const { std::cell::Cell::new(None) };
    }
    extern "C" fn clear_once(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
        if let Some(property) = CLEAR.take() {
            let _ = sender.clear_value(property);
        }
    }

    for (property, bound) in [(PROP_RANGEBASE_MINIMUM, 0.8), (PROP_RANGEBASE_MAXIMUM, 0.2)] {
        let range = range_base();
        set(&range, PROP_RANGEBASE_VALUE, 0.5);
        take_value_changes();
        CLEAR.set(Some(PropertyIndex(property)));
        UIElement::add_handler(&range, EventIndex(EVENT_RANGEBASE_VALUECHANGED), clear_once, std::ptr::null_mut(), None, false);
        set(&range, property, bound);
        assert_eq!(range.read_local_value(PropertyIndex(property)), LocalValue::Unset);
        assert_eq!(values(&range), (0.0, 0.5, 1.0));
        assert_eq!(take_value_changes(), [(0.5, bound), (bound, 0.5)]);
        assert!(!INVARIANT_BROKEN.with(std::cell::Cell::get));
    }
}

#[test]
fn maximum_cannot_drop_below_a_pending_minimum() {
    extern "C" fn lower_maximum(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
        if RangeBase::value(sender) == 80.0 {
            let _ = RangeBase::set_maximum(sender, 10.0);
        }
    }

    let range = range_base();
    set(&range, PROP_RANGEBASE_MAXIMUM, 100.0);
    set(&range, PROP_RANGEBASE_VALUE, 50.0);
    take_value_changes();
    UIElement::add_handler(&range, EventIndex(EVENT_RANGEBASE_VALUECHANGED), lower_maximum, std::ptr::null_mut(), None, false);
    set(&range, PROP_RANGEBASE_MINIMUM, 80.0);
    assert_eq!(values(&range), (80.0, 80.0, 80.0));
    assert_eq!(take_value_changes(), [(50.0, 80.0)]);
    assert!(!INVARIANT_BROKEN.with(std::cell::Cell::get));
}

#[test]
fn nested_value_write_respects_the_contracting_bound_and_retains_the_request() {
    extern "C" fn request_more(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
        if RangeBase::value(sender) == 10.0 {
            let _ = sender.set_value(PropertyIndex(PROP_RANGEBASE_VALUE), Value::F64(300.0));
        }
    }

    let range = range_base();
    set(&range, PROP_RANGEBASE_MAXIMUM, 100.0);
    set(&range, PROP_RANGEBASE_VALUE, 50.0);
    take_value_changes();
    UIElement::add_handler(&range, EventIndex(EVENT_RANGEBASE_VALUECHANGED), request_more, std::ptr::null_mut(), None, false);
    set(&range, PROP_RANGEBASE_MAXIMUM, 10.0);
    assert_eq!(values(&range), (0.0, 10.0, 10.0));
    assert_eq!(take_value_changes(), [(50.0, 10.0)]);
    set(&range, PROP_RANGEBASE_MAXIMUM, 500.0);
    assert_eq!(values(&range), (0.0, 300.0, 500.0));
    assert_eq!(take_value_changes(), [(10.0, 300.0)]);
    assert!(!INVARIANT_BROKEN.with(std::cell::Cell::get));
}

thread_local! {
    static OVERRIDE_CALLS: RefCell<Vec<(&'static str, f64, f64)>> = const { RefCell::new(Vec::new()) };
}

fn on_minimum(_range: &Strong<DependencyObject>, old: f64, new: f64) {
    OVERRIDE_CALLS.with(|calls| calls.borrow_mut().push(("min", old, new)));
}

fn on_maximum(_range: &Strong<DependencyObject>, old: f64, new: f64) {
    OVERRIDE_CALLS.with(|calls| calls.borrow_mut().push(("max", old, new)));
}

fn on_value(range: &Strong<DependencyObject>, old: f64, new: f64) {
    OVERRIDE_CALLS.with(|calls| calls.borrow_mut().push(("value", old, new)));
    RangeBase::on_value_changed_base(range, old, new);
}

static RECORDING_OVERRIDES: RangeBaseOverrides = RangeBaseOverrides {
    on_minimum_changed: Some(on_minimum),
    on_maximum_changed: Some(on_maximum),
    on_value_changed: Some(on_value),
};

static RECORDING_RANGE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_RANGEBASE),
    base: Some(RangeBase::class_vtable()),
    for_each_child: RangeBase::class_vtable().for_each_child,
    drain_class_data: RangeBase::class_vtable().drain_class_data,
    overrides: Some(&RECORDING_OVERRIDES),
    ..ClassVTable::EMPTY
};

#[test]
fn range_base_overridables_run_in_winui_order_for_a_contracting_minimum() {
    let range = RangeBase::create_with_vtable(TypeIndex(TYPE_RANGEBASE), &RECORDING_RANGE_VTABLE);
    set(&range, PROP_RANGEBASE_MAXIMUM, 10.0);
    set(&range, PROP_RANGEBASE_VALUE, 5.0);
    OVERRIDE_CALLS.with(|calls| calls.borrow_mut().clear());
    // Contracting past Maximum: Maximum, then Value, then Minimum (RangeBase.cpp:118-134).
    set(&range, PROP_RANGEBASE_MINIMUM, 20.0);
    assert_eq!(
        OVERRIDE_CALLS.with(|calls| calls.borrow().clone()),
        [("max", 10.0, 20.0), ("value", 5.0, 20.0), ("min", 0.0, 20.0)]
    );
    // Expanding: Maximum first, then the re-coerced Value (RangeBase.cpp:146-155).
    OVERRIDE_CALLS.with(|calls| calls.borrow_mut().clear());
    set(&range, PROP_RANGEBASE_MAXIMUM, 30.0);
    assert_eq!(OVERRIDE_CALLS.with(|calls| calls.borrow().clone()), [("max", 20.0, 30.0)], "the uncoerced Value 5 stays clamped to Minimum 20");
}

// ---------------------------------------------------------------------------------------------
// Automation peers (ThumbAutomationPeer, RepeatButtonAutomationPeer, RangeBaseAutomationPeer)

mod recording_sink {
    use std::cell::RefCell;

    use uno_base::Strong;
    use uno_element::automation::automation_event_sink::{AutomationEventSinkFns, AutomationPropertyId};
    use uno_props::{DependencyObject, Value};

    #[derive(Debug, PartialEq)]
    pub enum Record {
        Event(i64),
        Property(AutomationPropertyId, Value, Value),
    }

    thread_local! {
        static RECORDS: RefCell<Vec<(Strong<DependencyObject>, Record)>> = const { RefCell::new(Vec::new()) };
    }

    /// The records raised on `peer`, in order; clears everything recorded.
    pub fn take_for(peer: &Strong<DependencyObject>) -> Vec<Record> {
        RECORDS.with(|records| {
            std::mem::take(&mut *records.borrow_mut())
                .into_iter()
                .filter(|(source, _)| source.ptr_eq(peer))
                .map(|(_, record)| record)
                .collect()
        })
    }

    fn push(peer: &Strong<DependencyObject>, record: Record) {
        RECORDS.with(|records| records.borrow_mut().push((peer.clone(), record)));
    }

    fn listener_exists(_: usize, _: i64) -> bool {
        true
    }

    fn on_event(_: usize, peer: &Strong<DependencyObject>, event: i64) {
        push(peer, Record::Event(event));
    }

    fn on_property_changed(_: usize, peer: &Strong<DependencyObject>, property: AutomationPropertyId, old: &Value, new: &Value) {
        push(peer, Record::Property(property, old.clone(), new.clone()));
    }

    fn on_structure_changed(_: usize, _: &Strong<DependencyObject>, _: i64, _: Option<&Strong<DependencyObject>>) {}

    fn on_invalidate_peer(_: usize, _: &Strong<DependencyObject>) {}

    pub static SINK: AutomationEventSinkFns =
        AutomationEventSinkFns { listener_exists, on_event, on_property_changed, on_structure_changed, on_invalidate_peer };
}

use uno_element::automation::automation_event_sink::{
    self as sink, EVENT_INVOKE_PATTERN_ON_INVOKED, automation_property,
};
use uno_element::automation::uia_pattern_provider::{self as patterns, PATTERN_INVOKE, PATTERN_RANGE_VALUE};
use uno_element::automation::{AutomationError, AutomationPeer, FrameworkElementAutomationPeer};

fn peer_of(element: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    FrameworkElementAutomationPeer::create_peer_for_element(element).expect("the control creates its peer")
}

#[test]
fn thumb_automation_peer_is_a_thumb_with_no_pattern() {
    let thumb = Thumb::create();
    let peer = peer_of(&thumb);
    assert_eq!(peer.type_index(), TypeIndex(uno_meta::tables::TYPE_THUMBAUTOMATIONPEER));
    assert_eq!(AutomationPeer::get_class_name_core(&peer), Ok("Thumb".to_owned()));
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(27), "AutomationControlType.Thumb");
    assert_eq!(AutomationPeer::get_localized_control_type(&peer).as_deref(), Ok("thumb"));
    assert!(matches!(AutomationPeer::get_pattern(&peer, PATTERN_INVOKE), Ok(None)));
}

#[test]
fn repeat_button_peer_invoke_pattern_clicks_and_raises_invoked() {
    let button = RepeatButton::create();
    UIElement::add_handler(&button, EventIndex(EVENT_BUTTONBASE_CLICK), count_click, std::ptr::null_mut(), None, false);
    let peer = peer_of(&button);
    assert_eq!(AutomationPeer::get_class_name_core(&peer), Ok("RepeatButton".to_owned()));
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(0), "AutomationControlType.Button");
    let provider = AutomationPeer::get_pattern(&peer, PATTERN_INVOKE)
        .expect("GetPattern")
        .expect("RepeatButtonAutomationPeer provides Invoke");
    assert!(provider.ptr_eq(&peer));
    assert!(matches!(AutomationPeer::get_pattern(&peer, PATTERN_RANGE_VALUE), Ok(None)));

    let id = sink::register_automation_event_sink(&recording_sink::SINK, 0);
    let before = clicks();
    patterns::invoke::invoke(&provider).expect("Invoke");
    assert_eq!(clicks(), before + 1, "Invoke runs ProgrammaticClick -> Click");
    assert_eq!(
        recording_sink::take_for(&peer),
        [recording_sink::Record::Event(EVENT_INVOKE_PATTERN_ON_INVOKED)],
        "RepeatButton::OnClick raises InvokePatternOnInvoked before Click"
    );

    button.set_value(PropertyIndex(uno_meta::tables::PROP_CONTROL_ISENABLED), Value::Bool(false)).expect("IsEnabled");
    assert_eq!(patterns::invoke::invoke(&provider), Err(AutomationError::ElementNotEnabled));
    assert_eq!(clicks(), before + 1, "a disabled RepeatButton is not invoked");
    sink::unregister_automation_event_sink(id);
}

#[test]
fn range_base_peer_range_value_reads_and_validates_set_value() {
    let range = range_base();
    set(&range, PROP_RANGEBASE_MAXIMUM, 10.0);
    set(&range, PROP_RANGEBASE_VALUE, 4.0);
    set(&range, PROP_RANGEBASE_SMALLCHANGE, 0.5);
    set(&range, PROP_RANGEBASE_LARGECHANGE, 2.0);
    let peer = peer_of(&range);
    let provider = AutomationPeer::get_pattern(&peer, PATTERN_RANGE_VALUE)
        .expect("GetPattern")
        .expect("RangeBaseAutomationPeer provides RangeValue");
    assert_eq!(patterns::range_value::value(&provider), Ok(4.0));
    assert_eq!(patterns::range_value::minimum(&provider), Ok(0.0));
    assert_eq!(patterns::range_value::maximum(&provider), Ok(10.0));
    assert_eq!(patterns::range_value::small_change(&provider), Ok(0.5));
    assert_eq!(patterns::range_value::large_change(&provider), Ok(2.0));
    assert_eq!(patterns::range_value::is_read_only(&provider), Ok(false));

    assert_eq!(patterns::range_value::set_value(&provider, f64::NAN), Err(AutomationError::InvalidArgument));
    assert_eq!(patterns::range_value::set_value(&provider, 11.0), Err(AutomationError::InvalidArgument));
    assert_eq!(patterns::range_value::set_value(&provider, -1.0), Err(AutomationError::InvalidArgument));
    assert_eq!(RangeBase::value(&range), 4.0, "rejected SetValue calls store nothing");
    patterns::range_value::set_value(&provider, 7.5).expect("SetValue in range");
    assert_eq!(RangeBase::value(&range), 7.5);

    range.set_value(PropertyIndex(uno_meta::tables::PROP_CONTROL_ISENABLED), Value::Bool(false)).expect("IsEnabled");
    assert_eq!(patterns::range_value::is_read_only(&provider), Ok(true));
    assert_eq!(patterns::range_value::set_value(&provider, 5.0), Err(AutomationError::ElementNotEnabled));
}

#[test]
fn range_base_value_changes_raise_range_value_property_changed_events() {
    let range = range_base();
    set(&range, PROP_RANGEBASE_MAXIMUM, 10.0);
    let peer = peer_of(&range);
    // No listener: nothing is raised.
    set(&range, PROP_RANGEBASE_VALUE, 1.0);
    let id = sink::register_automation_event_sink(&recording_sink::SINK, 0);
    recording_sink::take_for(&peer);
    set(&range, PROP_RANGEBASE_VALUE, 3.0);
    set(&range, PROP_RANGEBASE_MINIMUM, 5.0);
    set(&range, PROP_RANGEBASE_MAXIMUM, 8.0);
    use recording_sink::Record::Property;
    assert_eq!(
        recording_sink::take_for(&peer),
        [
            Property(automation_property::RANGE_VALUE_VALUE, Value::F64(1.0), Value::F64(3.0)),
            // A contracting Minimum coerces Value first (RangeBase.cpp:118-134).
            Property(automation_property::RANGE_VALUE_VALUE, Value::F64(3.0), Value::F64(5.0)),
            Property(41, Value::F64(0.0), Value::F64(5.0)),
            Property(40, Value::F64(10.0), Value::F64(8.0)),
        ]
    );
    sink::unregister_automation_event_sink(id);
}
