//! Range family (CTRL-02, CTRL-04): ProgressBar, ProgressRing and Slider behaviour, their
//! TemplateSettings and RangeValue peers, driven through code-built trees, `window_input` and
//! the pump clock, with the ported Uno rows.
//!
//! The templates here are code-built copies of the Fluent ones (their part names, the parts'
//! layout and the state group names): uno-element cannot load the Fluent corpus. The real
//! Fluent styles are exercised by `crates/uno-theme-fluent/tests/template_contract.rs` and
//! `crates/uno-theme-fluent/tests/range_fluent.rs`.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/ProgressBar/ProgressBar.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ProgressBar.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ProgressBar.uno.cs

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_anim::{DoubleAnimation, Storyboard};
use uno_base::Strong;
use uno_element::automation::automation_event_sink::{self as sink, AutomationEventSinkFns, AutomationPropertyId};
use uno_element::automation::uia_pattern_provider::{self as patterns, PATTERN_RANGE_VALUE};
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::range::progress_bar_template_settings as bar_settings;
use uno_element::range::{ProgressBar, ProgressBarTemplateSettings};
use uno_element::scrolling::RangeBase;
use uno_element::{
    Control, ControlTemplate, FrameworkElement, Grid, Rectangle, RoutedEventArgs, TemplateContext,
    TemplateFactory, UIElement, VisualState, VisualStateGroup, VisualStateManager,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_CONTROL_BORDERTHICKNESS, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_TIMELINE_DURATION,
    PROP_TIMELINE_REPEATBEHAVIOR, PROP_DOUBLEANIMATION_TO, TYPE_PROGRESSBAR,
};
use uno_props::{DependencyObject, PropertyError, StructValue, Value};
use uno_types::{Duration, RepeatBehavior, SizeF, Thickness};

// ---------------------------------------------------------------------------------------------
// Shared helpers.

fn f64_of(element: &DependencyObject, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        other => panic!("not a double: {other:?}"),
    }
}

fn width_of(element: &DependencyObject) -> f64 {
    f64_of(element, PROP_FRAMEWORKELEMENT_WIDTH)
}

fn group_named(control: &DependencyObject, name: &str) -> Strong<DependencyObject> {
    let root = Control::template_root(control).expect("template applied");
    VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|group| VisualStateGroup::name(group).as_deref() == Some(name))
        .unwrap_or_else(|| panic!("no {name} group"))
}

fn current_state(control: &DependencyObject, group: &str) -> Option<String> {
    VisualStateGroup::current_state(&group_named(control, group)).and_then(|state| VisualState::name(&state))
}

fn add_states(group: &Strong<DependencyObject>, names: &[&str]) {
    for name in names {
        VisualStateGroup::add_state(group, &VisualState::create_named(name)).expect(name);
    }
}

/// Lays `element` out at the top-left of a 400x400 window.
fn load(element: &Strong<DependencyObject>) -> support::TestRoot {
    support::set_enum(element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 400.0 }, 1.0);
    let host = Grid::create();
    support::append_child(&host, element);
    root.set_content(&host);
    root.layout().expect("layout");
    root.pump();
    root.layout().expect("layout");
    root
}

fn range_value(peer: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    AutomationPeer::get_pattern(peer, PATTERN_RANGE_VALUE).expect("GetPattern")
}

// ---------------------------------------------------------------------------------------------
// ProgressBar.

/// The code-built ProgressBar template: `LayoutRoot` (ProgressBar.xaml:17) with the
/// `CommonStates` group (:19-152; `Indeterminate` runs a forever storyboard like the Fluent one)
/// and the three indicator Rectangles (:164-170), left-aligned.
fn progress_bar_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    cx.register_name("LayoutRoot", &root).expect("register LayoutRoot");
    let group = VisualStateGroup::create_named("CommonStates");
    add_states(&group, &["Normal", "Determinate", "Updating", "UpdatingError", "Error", "Paused"]);
    let indeterminate = VisualState::create_named("Indeterminate");
    let animation = DoubleAnimation::create();
    animation.set_value(PropertyIndex(PROP_DOUBLEANIMATION_TO), Value::F64(1.0)).expect("To");
    animation
        .set_value(PropertyIndex(PROP_TIMELINE_DURATION), Value::Struct(StructValue::Duration(Duration::TimeSpan(20_000_000))))
        .expect("Duration");
    Storyboard::set_target_name(&animation, "IndeterminateProgressBarIndicator").expect("TargetName");
    Storyboard::set_target_property(&animation, "Opacity").expect("TargetProperty");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("child");
    storyboard
        .set_value(PropertyIndex(PROP_TIMELINE_REPEATBEHAVIOR), Value::Struct(StructValue::RepeatBehavior(RepeatBehavior::Forever)))
        .expect("RepeatBehavior");
    VisualState::set_storyboard(&indeterminate, Some(&storyboard)).expect("Storyboard");
    VisualStateGroup::add_state(&group, &indeterminate).expect("Indeterminate");
    add_states(&group, &["IndeterminateError", "IndeterminatePaused"]);
    VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
    for name in ["DeterminateProgressBarIndicator", "IndeterminateProgressBarIndicator", "IndeterminateProgressBarIndicator2"] {
        let indicator = Rectangle::create();
        support::set_enum(&indicator, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
        cx.register_name(name, &indicator).expect("register indicator");
        support::append_child(&root, &indicator);
    }
    root
}

/// A ProgressBar with the code-built template, `Width` 200 and `Height` 10.
fn progress_bar() -> Strong<DependencyObject> {
    let bar = ProgressBar::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_PROGRESSBAR), TemplateFactory::new(progress_bar_template));
    Control::set_template(&bar, Some(&template)).expect("Template");
    support::set_f64(&bar, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&bar, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
    bar
}

fn indicator(bar: &DependencyObject, name: &str) -> Strong<DependencyObject> {
    Control::get_template_child(bar, name).unwrap_or_else(|| panic!("{name}"))
}

thread_local! {
    static RECORDED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static COUNT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

extern "C" fn record_state(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let name = VisualStateGroup::current_state(sender).and_then(|state| VisualState::name(&state)).unwrap_or_default();
    RECORDED.with(|recorded| recorded.borrow_mut().push(name));
}

extern "C" fn count(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    COUNT.with(|count| count.set(count.get() + 1));
}

/// Uno `ProgressBarLayoutUpdate`: turning a laid-out bar indeterminate settles within a few
/// layout passes (no layout cycle).
#[test]
fn progress_bar_layout_update() {
    let bar = progress_bar();
    let root = load(&bar);
    COUNT.with(|count| count.set(0));
    UIElement::add_handler(&bar, FrameworkElement::LAYOUT_UPDATED, count, std::ptr::null_mut(), None, false);
    ProgressBar::set_is_indeterminate(&bar, true).expect("IsIndeterminate");
    for frame in 1..=60u64 {
        root.layout().expect("layout");
        root.pump_at(frame * 16_666_667);
    }
    let layouts = COUNT.with(std::cell::Cell::get);
    assert!(layouts <= 4, "{layouts} layout passes after IsIndeterminate");
}

/// Uno `When_CustomTemplate`: a template without the ProgressBar parts still lays out and
/// raises SizeChanged (every part lookup tolerates a miss).
#[test]
fn when_custom_template() {
    fn empty(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
        Grid::create()
    }
    let bar = ProgressBar::create();
    COUNT.with(|count| count.set(0));
    UIElement::add_handler(&bar, FrameworkElement::SIZE_CHANGED, count, std::ptr::null_mut(), None, false);
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_PROGRESSBAR), TemplateFactory::new(empty));
    Control::set_template(&bar, Some(&template)).expect("Template");
    support::set_f64(&bar, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&bar, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    let _root = load(&bar);
    assert!(COUNT.with(std::cell::Cell::get) > 0, "SizeChanged raised");
    RangeBase::set_value(&bar, 0.5).expect("Value with no parts");
}

/// Uno `When_BorderThickness_Then_Determinate_Indicator_Fits_Inside_Border`.
#[test]
fn when_border_thickness_then_determinate_indicator_fits_inside_border() {
    let bar = progress_bar();
    RangeBase::set_maximum(&bar, 100.0).expect("Maximum");
    RangeBase::set_value(&bar, 100.0).expect("Value");
    support::set_thickness(&bar, PROP_CONTROL_BORDERTHICKNESS, Thickness { left: 4.0, top: 0.0, right: 4.0, bottom: 0.0 });
    let _root = load(&bar);
    assert!((width_of(&indicator(&bar, "DeterminateProgressBarIndicator")) - 192.0).abs() < 0.01);
}

/// Uno `When_BorderThickness_Then_Indeterminate_Indicators_Use_Inner_Width`.
#[test]
fn when_border_thickness_then_indeterminate_indicators_use_inner_width() {
    let bar = progress_bar();
    ProgressBar::set_is_indeterminate(&bar, true).expect("IsIndeterminate");
    support::set_thickness(&bar, PROP_CONTROL_BORDERTHICKNESS, Thickness { left: 4.0, top: 0.0, right: 4.0, bottom: 0.0 });
    let _root = load(&bar);
    assert!((width_of(&indicator(&bar, "IndeterminateProgressBarIndicator")) - 192.0 * 0.4).abs() < 0.01);
    assert!((width_of(&indicator(&bar, "IndeterminateProgressBarIndicator2")) - 192.0 * 0.6).abs() < 0.01);
}

/// Uno `When_Indeterminate_And_Paused_Or_Error_Then_Second_Indicator_Spans_Full_Width`, both
/// data rows (`ShowError` false and true).
#[test]
fn when_indeterminate_and_paused_or_error_then_second_indicator_spans_full_width() {
    for use_show_error in [false, true] {
        let bar = progress_bar();
        ProgressBar::set_is_indeterminate(&bar, true).expect("IsIndeterminate");
        let _root = load(&bar);
        let indicator2 = indicator(&bar, "IndeterminateProgressBarIndicator2");
        assert!((width_of(&indicator2) - 200.0 * 0.6).abs() < 0.01);
        if use_show_error {
            ProgressBar::set_show_error(&bar, true).expect("ShowError");
        } else {
            ProgressBar::set_show_paused(&bar, true).expect("ShowPaused");
        }
        assert!((width_of(&indicator2) - 200.0).abs() < 0.01, "ShowError={use_show_error}");
    }
}

/// Uno `When_Indeterminate_Collapsed_Then_Determinate_State`: collapsing an indeterminate bar
/// goes to `Determinate` and stops the forever storyboard.
#[test]
fn when_indeterminate_collapsed_then_determinate_state() {
    let bar = progress_bar();
    ProgressBar::set_is_indeterminate(&bar, true).expect("IsIndeterminate");
    let root = load(&bar);
    root.pump_at(16_666_667);
    assert_eq!(current_state(&bar, "CommonStates").as_deref(), Some("Indeterminate"));
    let group = group_named(&bar, "CommonStates");
    let indeterminate = VisualStateGroup::states(&group)
        .into_iter()
        .find(|state| VisualState::name(state).as_deref() == Some("Indeterminate"))
        .expect("Indeterminate");
    let storyboard = VisualState::storyboard(&indeterminate).expect("storyboard");
    assert_eq!(Storyboard::get_current_state(&storyboard), uno_anim::ClockState::Active);

    support::set_visibility(&bar, false);
    assert_eq!(current_state(&bar, "CommonStates").as_deref(), Some("Determinate"));
    assert_eq!(Storyboard::get_current_state(&storyboard), uno_anim::ClockState::Stopped);
}

/// Uno `When_AutomationPeer_SetValue_Then_Value_Updated`.
#[test]
fn when_automation_peer_set_value_then_value_updated() {
    let bar = progress_bar();
    RangeBase::set_maximum(&bar, 100.0).expect("Maximum");
    let _root = load(&bar);
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&bar).expect("peer");
    let provider = range_value(&peer).expect("RangeValue");
    patterns::range_value::set_value(&provider, 42.0).expect("SetValue");
    assert_eq!(RangeBase::value(&bar), 42.0);
    assert_eq!(patterns::range_value::is_read_only(&provider), Ok(true));
}

mod listener {
    use super::*;

    thread_local! {
        pub static NOTIFIED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    fn listener_exists(_ctx: usize, _event: i64) -> bool {
        true
    }
    fn on_event(_ctx: usize, _peer: &Strong<DependencyObject>, _event: i64) {
        NOTIFIED.with(|flag| flag.set(true));
    }
    fn on_property_changed(_ctx: usize, _peer: &Strong<DependencyObject>, _property: AutomationPropertyId, _old: &Value, _new: &Value) {
        NOTIFIED.with(|flag| flag.set(true));
    }
    fn on_structure_changed(_ctx: usize, _peer: &Strong<DependencyObject>, _change: i64, _child: Option<&Strong<DependencyObject>>) {
        NOTIFIED.with(|flag| flag.set(true));
    }
    fn on_invalidate_peer(_ctx: usize, _peer: &Strong<DependencyObject>) {
        NOTIFIED.with(|flag| flag.set(true));
    }

    /// The Uno `StubListener`: listens for every event and records any notification.
    pub static STUB: AutomationEventSinkFns =
        AutomationEventSinkFns { listener_exists, on_event, on_property_changed, on_structure_changed, on_invalidate_peer };
}

/// Uno `When_ProgressBar_Automation_Listener_Attached`: with a listener attached, a `Maximum`
/// change reaches it through the ProgressBar's RangeValue peer.
#[test]
fn when_progress_bar_automation_listener_attached() {
    let grid = Grid::create();
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    let bar = ProgressBar::create();
    support::append_child(&grid, &bar);
    let _root = load(&grid);
    listener::NOTIFIED.with(|flag| flag.set(false));
    let id = sink::register_automation_event_sink(&listener::STUB, 0);
    RangeBase::set_maximum(&bar, 10.0).expect("Maximum");
    sink::unregister_automation_event_sink(id);
    assert!(listener::NOTIFIED.with(std::cell::Cell::get));
}

/// `SetProgressBarIndicatorWidth` (ProgressBar.cpp:128-202): each value change brackets the
/// state with `Updating` (or `UpdatingError`) before returning to the steady state.
#[test]
fn value_change_passes_through_the_updating_state() {
    let bar = progress_bar();
    let _root = load(&bar);
    let group = group_named(&bar, "CommonStates");
    VisualStateGroup::add_current_state_changed(&group, record_state, std::ptr::null_mut(), None);
    RECORDED.with(|recorded| recorded.borrow_mut().clear());
    RangeBase::set_value(&bar, 0.5).expect("Value");
    assert_eq!(RECORDED.with(|recorded| recorded.take()), ["Updating", "Determinate"]);
    ProgressBar::set_show_error(&bar, true).expect("ShowError");
    assert_eq!(RECORDED.with(|recorded| recorded.take()), ["UpdatingError", "Error"]);
}

/// Flagged edge: `Minimum == Maximum` renders a zero-width determinate indicator instead of
/// dividing by zero (ProgressBar.cpp:186-197).
#[test]
fn equal_minimum_and_maximum_give_an_empty_indicator() {
    let bar = progress_bar();
    RangeBase::set_maximum(&bar, 5.0).expect("Maximum");
    RangeBase::set_minimum(&bar, 5.0).expect("Minimum");
    RangeBase::set_value(&bar, 5.0).expect("Value");
    let _root = load(&bar);
    assert_eq!(width_of(&indicator(&bar, "DeterminateProgressBarIndicator")), 0.0);
    // Non-finite range values never reach layout (RangeBase validation).
    assert_eq!(RangeBase::set_value(&bar, f64::NAN), Err(PropertyError::InvalidValue));
    assert_eq!(RangeBase::set_maximum(&bar, f64::INFINITY), Err(PropertyError::InvalidValue));
}

/// `UpdateWidthBasedTemplateSettings` (ProgressBar.cpp:204-266) and the read-only
/// `TemplateSettings` (ProgressBar.idl:7-22).
#[test]
fn template_settings_follow_the_layout_root_width() {
    let bar = progress_bar();
    let _root = load(&bar);
    let settings = ProgressBar::template_settings(&bar).expect("TemplateSettings");
    let get = |property| ProgressBarTemplateSettings::get(&settings, property);
    assert_eq!(get(bar_settings::CONTAINER_ANIMATION_START_POSITION), -80.0);
    assert_eq!(get(bar_settings::CONTAINER_ANIMATION_END_POSITION), 240.0);
    assert!((get(bar_settings::CONTAINER2_ANIMATION_START_POSITION) + 180.0).abs() < 1e-9);
    assert!((get(bar_settings::CONTAINER2_ANIMATION_END_POSITION) - 199.2).abs() < 1e-9);
    assert!((get(bar_settings::ELLIPSE_ANIMATION_END_POSITION) - 200.0 / 3.0).abs() < 1e-9);
    assert_eq!(get(bar_settings::ELLIPSE_DIAMETER), 5.0);
    assert_eq!(get(bar_settings::ELLIPSE_OFFSET), 7.0);
    assert!(ProgressBarTemplateSettings::clip_rect(&settings).is_some(), "ClipRect");
    assert_eq!(
        settings.set_value(PropertyIndex(bar_settings::ELLIPSE_DIAMETER), Value::F64(1.0)),
        Err(PropertyError::ReadOnly)
    );
}
