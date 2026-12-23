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
//!   winui@14364e6c src/controls/dev/ProgressRing/ProgressRing.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Slider_Partial.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ProgressBar.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ProgressBar.uno.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ProgressRing.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Slider.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleSlider.cs

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_anim::{DoubleAnimation, Storyboard};
use uno_base::Strong;
use uno_element::automation::automation_event_sink::{self as sink, AutomationEventSinkFns, AutomationPropertyId};
use uno_element::automation::automation_properties;
use uno_element::automation::uia_pattern_provider::{self as patterns, PATTERN_RANGE_VALUE};
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::range::progress_bar_template_settings as bar_settings;
use uno_element::range::{ProgressBar, ProgressBarTemplateSettings, ProgressRing, ProgressRingTemplateSettings, Slider};
use uno_element::scrolling::{RangeBase, Thumb};
use uno_element::{
    ColumnDefinition, ColumnDefinitionCollection, Control, ControlTemplate, FocusState, FrameworkElement, Grid,
    Panel, Popup, Rectangle, RoutedEventArgs, RowDefinition, RowDefinitionCollection, ScaleTransform, TemplateContext,
    TemplateFactory, UIElement, UIElementCollection, VisualState, VisualStateGroup, VisualStateManager, prepare_frame, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_CHILD, PROP_COLUMNDEFINITION_WIDTH, PROP_CONTROL_BACKGROUND, PROP_CONTROL_BORDERTHICKNESS, PROP_CONTROL_ISENABLED,
    PROP_DOUBLEANIMATION_FROM, PROP_DOUBLEANIMATION_TO, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT, PROP_FRAMEWORKELEMENT_ACTUALWIDTH,
    PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_GRID_COLUMN, PROP_GRID_ROW, PROP_PANEL_BACKGROUND, PROP_RANGEBASE_VALUE, PROP_ROWDEFINITION_HEIGHT,
    PROP_SLIDER_HEADER, PROP_SLIDER_ISDIRECTIONREVERSED, PROP_SLIDER_SNAPSTO, PROP_SLIDER_TICKFREQUENCY,
    PROP_TEXTBLOCK_TEXT, PROP_TIMELINE_DURATION, PROP_TIMELINE_REPEATBEHAVIOR, PROP_UIELEMENT_OPACITY, PROP_UIELEMENT_RENDERTRANSFORM,
    PROP_UIELEMENT_VISIBILITY, TYPE_PROGRESSBAR, TYPE_PROGRESSRING, TYPE_SLIDER,
};
use uno_props::{DependencyObject, PropertyError, SolidColorBrush, StructValue, Value};
use uno_types::{Duration, GridLength, GridUnitType, RepeatBehavior, SizeF, Thickness};

/// `Windows.System.VirtualKey` values the keyboard tests press.
const VK_PRIOR: u32 = 33;
const VK_END: u32 = 35;
const VK_HOME: u32 = 36;
const VK_LEFT: u32 = 37;
const VK_UP: u32 = 38;
const VK_RIGHT: u32 = 39;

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
    animation.set_value(PropertyIndex(PROP_DOUBLEANIMATION_FROM), Value::F64(0.0)).expect("From");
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

/// Runs three 60 Hz frames from frame `*next` and returns whether the last one asked for another.
fn three_frames(root: &support::TestRoot, next: &mut u64) -> bool {
    let mut needs_frame = false;
    for _ in 0..3 {
        let now_ns = *next * 16_666_667;
        root.pump_at(now_ns);
        needs_frame = prepare_frame(&root.content_root(), now_ns).expect("frame");
        *next += 1;
    }
    needs_frame
}

/// The indeterminate storyboard asks for frames only while the bar is on the live tree
/// (tracking/deviations/261223-iv2-off-tree-endless-storyboards.md).
#[test]
fn indeterminate_bar_that_leaves_the_tree_asks_for_no_frame_until_it_returns() {
    let bar = progress_bar();
    ProgressBar::set_is_indeterminate(&bar, true).expect("IsIndeterminate");
    let panel = Grid::create();
    support::append_child(&panel, &bar);
    let root = load(&panel);
    let opacity = || f64_of(&indicator(&bar, "IndeterminateProgressBarIndicator"), PROP_UIELEMENT_OPACITY);
    let mut next = 1;

    assert!(three_frames(&root, &mut next), "a bar on the tree keeps animating");
    let before = opacity();
    assert!(three_frames(&root, &mut next));
    assert_ne!(opacity(), before, "the opacity follows the frames");

    let children = Panel::children(&panel).expect("children");
    assert!(UIElementCollection::remove(&children, &Value::Object(bar.clone())));
    assert!(!three_frames(&root, &mut next), "a bar off the tree asks for no frame");
    assert_eq!(uno_anim::time_manager::next_tick_ns(), None);
    let parked = opacity();
    three_frames(&root, &mut next);
    assert_eq!(opacity(), parked, "nothing is written off the tree");

    support::append_child(&panel, &bar);
    assert!(three_frames(&root, &mut next), "the returned bar animates again");
    let returned = opacity();
    assert!(three_frames(&root, &mut next));
    assert_ne!(opacity(), returned);
}

/// The child of an open popup is on the live tree although the popup's own subtree is not walked.
#[test]
fn indeterminate_bar_in_a_popup_animates_only_while_the_popup_is_open() {
    let bar = progress_bar();
    ProgressBar::set_is_indeterminate(&bar, true).expect("IsIndeterminate");
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&bar)).expect("child");
    let panel = Grid::create();
    support::append_child(&panel, &popup);
    let root = load(&panel);
    let mut next = 1;

    Popup::set_is_open(&popup, true).expect("open");
    assert!(three_frames(&root, &mut next), "a bar in an open popup keeps animating");
    let indicator = indicator(&bar, "IndeterminateProgressBarIndicator");
    let before = f64_of(&indicator, PROP_UIELEMENT_OPACITY);
    assert!(three_frames(&root, &mut next));
    assert_ne!(f64_of(&indicator, PROP_UIELEMENT_OPACITY), before);

    Popup::set_is_open(&popup, false).expect("close");
    assert!(!three_frames(&root, &mut next), "a closed popup asks for no frame");

    Popup::set_is_open(&popup, true).expect("open again");
    assert!(three_frames(&root, &mut next));
    let reopened = f64_of(&indicator, PROP_UIELEMENT_OPACITY);
    assert!(three_frames(&root, &mut next));
    assert_ne!(f64_of(&indicator, PROP_UIELEMENT_OPACITY), reopened);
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

// ---------------------------------------------------------------------------------------------
// ProgressRing.

/// Uno `When_ProgressRing_Collapsed`: a collapsed ring takes no space.
#[test]
fn when_progress_ring_collapsed() {
    let ring = ProgressRing::create();
    support::set_visibility(&ring, false);
    let spacer = uno_element::Border::create();
    support::set_f64(&spacer, PROP_FRAMEWORKELEMENT_WIDTH, 10.0);
    support::set_f64(&spacer, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
    support::set_thickness(&spacer, PROP_FRAMEWORKELEMENT_MARGIN, Thickness { left: 5.0, top: 5.0, right: 5.0, bottom: 5.0 });
    let grid = Grid::create();
    support::append_child(&grid, &spacer);
    support::append_child(&grid, &ring);
    UIElement::measure(&grid, SizeF { width: 1000.0, height: 1000.0 });
    assert_eq!(UIElement::desired_size(&grid).height, 20.0);
}

/// Uno `When_Sized_TemplateSettings_Follow_Width`, both data rows (32 and 60).
#[test]
fn when_sized_template_settings_follow_width() {
    for size in [32.0_f64, 60.0] {
        let ring = ProgressRing::create();
        support::set_f64(&ring, PROP_FRAMEWORKELEMENT_WIDTH, size);
        support::set_f64(&ring, PROP_FRAMEWORKELEMENT_HEIGHT, size);
        let _root = load(&ring);
        let additive = if size as f32 <= 40.0 { 1.0f32 } else { 0.0 };
        let diameter = size as f32 * 0.1 + additive;
        let anchor = size as f32 * 0.5 - diameter;
        let settings = ProgressRing::template_settings(&ring).expect("TemplateSettings");
        assert_eq!(ProgressRingTemplateSettings::ellipse_diameter(&settings), f64::from(diameter));
        assert_eq!(
            ProgressRingTemplateSettings::ellipse_offset(&settings),
            Thickness { left: 0.0, top: f64::from(anchor), right: 0.0, bottom: 0.0 }
        );
        assert_eq!(ProgressRingTemplateSettings::max_side_length(&settings), size);
    }
}

/// Uno `When_Peer_ClassName_Is_Fully_Qualified`.
#[test]
fn when_peer_class_name_is_fully_qualified() {
    let peer = uno_element::range::progress_ring_automation_peer::create(&ProgressRing::create());
    assert_eq!(AutomationPeer::get_class_name(&peer).as_deref(), Ok("Microsoft.UI.Xaml.Controls.ProgressRing"));
}

/// `ProgressRing` defaults (ProgressRing.idl:21-61) and `CoerceMinimum`/`CoerceMaximum`/
/// `CoerceValue` (ProgressRing.cpp:402-442): out-of-range writes move to the nearest bound,
/// non-finite ones never panic.
#[test]
fn progress_ring_coerces_its_range() {
    let ring = ProgressRing::create();
    assert!(ProgressRing::is_active(&ring) && ProgressRing::is_indeterminate(&ring));
    assert_eq!(ProgressRing::maximum(&ring), 100.0);
    ProgressRing::set_value(&ring, 150.0).expect("Value");
    assert_eq!(ProgressRing::value(&ring), 100.0);
    ProgressRing::set_minimum(&ring, 120.0).expect("Minimum");
    assert_eq!((ProgressRing::minimum(&ring), ProgressRing::maximum(&ring)), (120.0, 120.0));
    assert_eq!(ProgressRing::value(&ring), 120.0);
    ProgressRing::set_maximum(&ring, 50.0).expect("Maximum");
    assert_eq!(ProgressRing::minimum(&ring), 50.0);
    ProgressRing::set_value(&ring, f64::INFINITY).expect("Value");
    assert_eq!(ProgressRing::value(&ring), 50.0);
    ProgressRing::set_value(&ring, f64::NAN).expect("NaN is stored as in WinUI");
    assert!(ProgressRing::value(&ring).is_nan());
}

/// `UpdateStates` (ProgressRing.cpp:327-364): the active states and the accessibility view.
#[test]
fn progress_ring_states_follow_is_active() {
    fn template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let root = Grid::create();
        cx.register_name("LayoutRoot", &root).expect("LayoutRoot");
        let group = VisualStateGroup::create_named("CommonStates");
        add_states(&group, &["Inactive", "DeterminateActive", "Active"]);
        VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
        root
    }
    let ring = ProgressRing::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_PROGRESSRING), TemplateFactory::new(template));
    Control::set_template(&ring, Some(&template)).expect("Template");
    let _root = load(&ring);
    assert_eq!(current_state(&ring, "CommonStates").as_deref(), Some("Active"));
    assert_eq!(automation_properties::get_accessibility_view(&ring), 2);
    ProgressRing::set_is_indeterminate(&ring, false).expect("IsIndeterminate");
    assert_eq!(current_state(&ring, "CommonStates").as_deref(), Some("DeterminateActive"));
    ProgressRing::set_is_active(&ring, false).expect("IsActive");
    assert_eq!(current_state(&ring, "CommonStates").as_deref(), Some("Inactive"));
    assert_eq!(automation_properties::get_accessibility_view(&ring), 0);
}

// ---------------------------------------------------------------------------------------------
// Slider.

/// The thumb size of the Fluent template (`SliderHorizontalThumbWidth`/`Height`, 18).
const THUMB: f64 = 18.0;

fn grid_length(unit: GridUnitType) -> Value {
    Value::Struct(StructValue::GridLength(GridLength { value: 1.0, unit }))
}

/// The code-built Slider template (Slider_themeresources.xaml:262-435 without brushes): the
/// `CommonStates` and `FocusEngagementStates` groups on the root, `SliderContainer`, and the
/// horizontal and vertical track Grids with their decrease rects and 18 px thumbs whose
/// `DataContext` is `{TemplateBinding Value}`.
fn slider_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    let common = VisualStateGroup::create_named("CommonStates");
    add_states(&common, &["Normal", "PointerOver", "Pressed", "Disabled"]);
    let focus = VisualStateGroup::create_named("FocusStates");
    add_states(&focus, &["Focused", "Unfocused"]);
    let engagement = VisualStateGroup::create_named("FocusEngagementStates");
    add_states(&engagement, &["FocusDisengaged", "FocusEngagedHorizontal", "FocusEngagedVertical"]);
    VisualStateManager::set_visual_state_groups(&root, &[common, focus, engagement]).expect("groups");
    let container = Grid::create();
    cx.register_name("SliderContainer", &container).expect("SliderContainer");
    container.set_value(PropertyIndex(PROP_PANEL_BACKGROUND), Value::Object(SolidColorBrush::from_string("#01000000").expect("brush"))).expect("Background");
    support::append_child(&root, &container);
    for horizontal in [true, false] {
        let prefix = if horizontal { "Horizontal" } else { "Vertical" };
        let track = Grid::create();
        cx.register_name(&format!("{prefix}Template"), &track).expect("template");
        let (along, across) = if horizontal {
            (Grid::column_definitions(&track), Grid::row_definitions(&track))
        } else {
            (Grid::row_definitions(&track), Grid::column_definitions(&track))
        };
        let units = if horizontal {
            [GridUnitType::Auto, GridUnitType::Auto, GridUnitType::Star]
        } else {
            [GridUnitType::Star, GridUnitType::Auto, GridUnitType::Auto]
        };
        for unit in units {
            if horizontal {
                let column = ColumnDefinition::create();
                column.set_value(PropertyIndex(PROP_COLUMNDEFINITION_WIDTH), grid_length(unit)).expect("Width");
                ColumnDefinitionCollection::append(&along, Value::Object(column)).expect("column");
            } else {
                let row = RowDefinition::create();
                row.set_value(PropertyIndex(PROP_ROWDEFINITION_HEIGHT), grid_length(unit)).expect("Height");
                RowDefinitionCollection::append(&along, Value::Object(row)).expect("row");
            }
        }
        let _ = across;
        let decrease = Rectangle::create();
        cx.register_name(&format!("{prefix}DecreaseRect"), &decrease).expect("decrease");
        decrease.set_value(PropertyIndex(if horizontal { PROP_GRID_COLUMN } else { PROP_GRID_ROW }), Value::I32(if horizontal { 0 } else { 2 })).expect("cell");
        support::append_child(&track, &decrease);
        let thumb = Thumb::create();
        cx.register_name(&format!("{prefix}Thumb"), &thumb).expect("thumb");
        // The Fluent thumb background is an accent brush; a local brush keeps it hit-testable.
        thumb.set_value(PropertyIndex(PROP_CONTROL_BACKGROUND), Value::Object(SolidColorBrush::from_string("#FF808080").expect("brush"))).expect("Background");
        support::set_f64(&thumb, PROP_FRAMEWORKELEMENT_WIDTH, THUMB);
        support::set_f64(&thumb, PROP_FRAMEWORKELEMENT_HEIGHT, THUMB);
        thumb.set_value(PropertyIndex(if horizontal { PROP_GRID_COLUMN } else { PROP_GRID_ROW }), Value::I32(1)).expect("cell");
        cx.template_bind(&thumb, PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT), PropertyIndex(PROP_RANGEBASE_VALUE));
        support::append_child(&track, &thumb);
        if !horizontal {
            support::set_visibility(&track, false);
        }
        support::append_child(&container, &track);
    }
    root
}

/// A Slider with the code-built template, `Minimum` 0 and `Maximum` 100.
fn slider() -> Strong<DependencyObject> {
    let slider = Slider::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_SLIDER), TemplateFactory::new(slider_template));
    Control::set_template(&slider, Some(&template)).expect("Template");
    slider
}

fn mouse(kind: InputKind, x: f64, y: f64, pressed: bool) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if pressed {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, 1_000_000).with_flags(flags)
}

fn key(root: &support::TestRoot, kind: InputKind, vk: u32) {
    window_input(&root.content_root(), &InputEvent::new(kind, 1_000_000).with_key(vk, 0, 1)).expect("key event");
}

fn press_key(root: &support::TestRoot, vk: u32) {
    key(root, InputKind::KeyDown, vk);
    key(root, InputKind::KeyUp, vk);
}

fn send(root: &support::TestRoot, event: InputEvent<'_>) {
    window_input(&root.content_root(), &event).expect("valid input event");
}

fn arranged_x(element: &Strong<DependencyObject>, relative_to: &Strong<DependencyObject>) -> f64 {
    UIElement::transform_to_visual(element, Some(relative_to)).offset_x
}

/// `GetDefaultValue2` (Slider_Partial.cpp:72-96) and the generated Slider defaults.
#[test]
fn slider_defaults() {
    let slider = Slider::create();
    assert_eq!(RangeBase::maximum(&slider), 100.0);
    assert_eq!(RangeBase::small_change(&slider), 1.0);
    assert_eq!(RangeBase::large_change(&slider), 10.0);
    assert_eq!(Slider::step_frequency(&slider), 1.0);
    assert_eq!(Slider::orientation(&slider), 1, "Horizontal");
    assert!(Slider::is_thumb_tool_tip_enabled(&slider));
    assert_eq!(RangeBase::set_value(&slider, f64::NAN), Err(PropertyError::InvalidValue));
    RangeBase::set_value(&slider, 500.0).expect("Value");
    assert_eq!(RangeBase::value(&slider), 100.0, "clamped to Maximum");
}

/// Uno `When_Slider_Dragged`: a press at the centre of a stretched horizontal Slider moves the
/// value there; dragging a quarter of the clickable length adds a quarter of the range.
#[test]
fn when_slider_dragged() {
    let slider = slider();
    let container = Grid::create();
    support::set_f64(&container, PROP_FRAMEWORKELEMENT_WIDTH, 80.0);
    support::set_f64(&container, PROP_FRAMEWORKELEMENT_HEIGHT, 80.0);
    support::append_child(&container, &slider);
    let root = load(&container);

    send(&root, mouse(InputKind::PointerMove, 40.0, 40.0, false));
    send(&root, mouse(InputKind::PointerDown, 40.0, 40.0, true));
    let value = RangeBase::value(&slider);
    assert!((49.0..=52.0).contains(&value), "pressed at the centre: {value}");
    assert!(Slider::is_pressed(&slider));
    let clickable = f64_of(&slider, PROP_FRAMEWORKELEMENT_ACTUALWIDTH) - THUMB;
    send(&root, mouse(InputKind::PointerMove, 40.0 + clickable / 4.0, 40.0, true));
    let value = RangeBase::value(&slider);
    assert!((74.0..=76.0).contains(&value), "dragged a quarter to the right: {value}");
    send(&root, mouse(InputKind::PointerUp, 40.0 + clickable / 4.0, 40.0, false));
    assert!(!Slider::is_pressed(&slider));
    assert_eq!(Slider::intermediate_value(&slider), RangeBase::value(&slider));
}

/// Uno `When_Slider_Pressed_With_RenderTransform`: the press point is mapped back through the
/// Slider's render transform.
#[test]
fn when_slider_pressed_with_render_transform() {
    let slider = slider();
    support::set_f64(&slider, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    let scale = ScaleTransform::create();
    ScaleTransform::set_scale_x(&scale, 2.0).expect("ScaleX");
    ScaleTransform::set_scale_y(&scale, 2.0).expect("ScaleY");
    slider.set_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM), Value::Object(scale)).expect("RenderTransform");
    support::set_enum(&slider, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&slider, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    let container = Grid::create();
    support::set_f64(&container, PROP_FRAMEWORKELEMENT_WIDTH, 500.0);
    support::set_f64(&container, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    support::append_child(&container, &slider);
    let root = load(&container);
    let height = f64_of(&slider, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT);
    // The scaled bounds are 400 x 2*height at the origin.
    send(&root, mouse(InputKind::PointerMove, 200.0, height, false));
    send(&root, mouse(InputKind::PointerDown, 200.0, height, true));
    send(&root, mouse(InputKind::PointerUp, 200.0, height, false));
    let value = RangeBase::value(&slider);
    assert!((48.0..=52.0).contains(&value), "pressed at the centre of the scaled slider: {value}");
}

/// Uno `When_Reloaded_With_Value_Binding`: a bound `Value` keeps the thumb where it was across
/// an unload and reload.
#[test]
fn when_reloaded_with_value_binding() {
    let slider = slider();
    RangeBase::set_maximum(&slider, 20.0).expect("Maximum");
    let container = uno_element::Border::create();
    support::set_f64(&container, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&container, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    uno_binding::set_binding(&slider, PropertyIndex(PROP_RANGEBASE_VALUE), &uno_binding::Binding::with_path(""));
    container.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT), Value::I32(10)).expect("DataContext");
    container.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(slider.clone())).expect("Child");
    let root = load(&container);
    assert_eq!(RangeBase::value(&slider), 10.0, "the binding converts the Int32 DataContext");
    let thumb = Control::get_template_child(&slider, "HorizontalThumb").expect("HorizontalThumb");
    let dx0 = arranged_x(&thumb, &slider);

    container.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Null).expect("unload");
    root.layout().expect("layout");
    root.pump();
    container.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(slider.clone())).expect("reload");
    for _ in 0..3 {
        root.layout().expect("layout");
        root.pump();
    }
    let dx1 = arranged_x(&thumb, &slider);
    assert!(dx0 > 0.0 && (dx0 - dx1).abs() <= 1.0, "thumb at {dx0} then {dx1}");
}

/// Uno `When_Value_Decimal`: the default thumb ToolTip formats `Value` with the decimals of
/// `StepFrequency` (DefaultDisambiguationUIConverter, Slider_Partial.cpp:1859-1936).
#[test]
fn when_value_decimal() {
    let slider = slider();
    RangeBase::set_maximum(&slider, 1.0).expect("Maximum");
    RangeBase::set_value(&slider, 0.5).expect("Value");
    Slider::set_step_frequency(&slider, 0.01).expect("StepFrequency");
    support::set_f64(&slider, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    let _root = load(&slider);
    let thumb = Control::get_template_child(&slider, "HorizontalThumb").expect("HorizontalThumb");
    let tooltip = uno_element::tool_tip_service::get_actual_tool_tip(&thumb).expect("default thumb ToolTip");
    let Value::Object(text_block) = uno_element::ContentControl::content(&tooltip) else { panic!("TextBlock content") };
    assert_eq!(text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)), Value::Str("0.50".into()));
    assert_eq!(uno_element::range::slider::format_disambiguation_value(0.57, Some(0.1)), "0.6");
    assert_eq!(uno_element::range::slider::format_disambiguation_value(42.4, Some(1.0)), "42");
}

/// `KeyPress::Slider::KeyDown` (SliderKeyProcess.h:11-74) through `OnKeyDown`
/// (Slider_Partial.cpp:271-315): arrows step by `SmallChange` (inverted right-to-left or
/// reversed), Home/End jump to the ends, and the key moves focus to the keyboard.
#[test]
fn slider_keyboard_steps_through_the_focus_manager() {
    let slider = slider();
    support::set_f64(&slider, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    RangeBase::set_value(&slider, 50.0).expect("Value");
    let root = load(&slider);
    assert!(UIElement::focus(&slider, FocusState::Programmatic), "a Slider is a tab stop");
    press_key(&root, VK_RIGHT);
    assert_eq!(RangeBase::value(&slider), 51.0);
    assert_eq!(UIElement::focus_state(&slider), FocusState::Keyboard);
    assert_eq!(current_state(&slider, "FocusStates").as_deref(), Some("Focused"));
    press_key(&root, VK_LEFT);
    press_key(&root, VK_LEFT);
    assert_eq!(RangeBase::value(&slider), 49.0);
    press_key(&root, VK_UP);
    assert_eq!(RangeBase::value(&slider), 50.0);
    press_key(&root, VK_END);
    assert_eq!(RangeBase::value(&slider), 100.0);
    press_key(&root, VK_HOME);
    assert_eq!(RangeBase::value(&slider), 0.0);
    slider.set_value(PropertyIndex(PROP_SLIDER_ISDIRECTIONREVERSED), Value::Bool(true)).expect("IsDirectionReversed");
    press_key(&root, VK_LEFT);
    assert_eq!(RangeBase::value(&slider), 1.0, "Left increases a reversed slider");
    // WinUI's Slider handles no PageUp/PageDown.
    press_key(&root, VK_PRIOR);
    assert_eq!(RangeBase::value(&slider), 1.0);
}

/// `Step` (Slider_Partial.cpp:1716-1783) with `SnapsTo=Ticks`: arrows move by `TickFrequency`;
/// stepping back from a `Maximum` that is not a multiple lands on the last tick.
#[test]
fn slider_snaps_to_ticks() {
    let slider = slider();
    support::set_f64(&slider, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    RangeBase::set_maximum(&slider, 25.0).expect("Maximum");
    slider.set_value(PropertyIndex(PROP_SLIDER_TICKFREQUENCY), Value::F64(10.0)).expect("TickFrequency");
    slider.set_value(PropertyIndex(PROP_SLIDER_SNAPSTO), Value::Enum(1)).expect("SnapsTo");
    let root = load(&slider);
    UIElement::focus(&slider, FocusState::Keyboard);
    press_key(&root, VK_RIGHT);
    assert_eq!(RangeBase::value(&slider), 10.0);
    press_key(&root, VK_END);
    assert_eq!(RangeBase::value(&slider), 25.0);
    press_key(&root, VK_LEFT);
    assert_eq!(RangeBase::value(&slider), 20.0, "the last tick before Maximum");
}

/// `ChangeVisualState` (Slider_Partial.cpp:749-830) and the thumb drag
/// (`OnThumbDragDelta`, :1147-1237): pointer-over, pressed and disabled states, and a thumb drag
/// moves `Value` by the dragged share of the track.
#[test]
fn slider_visual_states_and_thumb_drag() {
    let slider = slider();
    support::set_f64(&slider, PROP_FRAMEWORKELEMENT_WIDTH, 218.0);
    let root = load(&slider);
    assert_eq!(current_state(&slider, "CommonStates").as_deref(), Some("Normal"));
    assert_eq!(current_state(&slider, "FocusEngagementStates").as_deref(), Some("FocusDisengaged"));
    let height = f64_of(&slider, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT);
    // The thumb sits at x 0..18 at Value 0.
    send(&root, mouse(InputKind::PointerMove, 9.0, height / 2.0, false));
    assert_eq!(current_state(&slider, "CommonStates").as_deref(), Some("PointerOver"));
    send(&root, mouse(InputKind::PointerDown, 9.0, height / 2.0, true));
    let thumb = Slider::thumb(&slider).expect("thumb");
    assert!(Thumb::is_dragging(&thumb), "the press starts a thumb drag");
    assert_eq!(current_state(&slider, "CommonStates").as_deref(), Some("Pressed"));
    send(&root, mouse(InputKind::PointerMove, 59.0, height / 2.0, true));
    // 50 px of a 200 px clickable track is a quarter of 0..100.
    assert_eq!(RangeBase::value(&slider), 25.0);
    send(&root, mouse(InputKind::PointerUp, 59.0, height / 2.0, false));
    assert_eq!(Slider::intermediate_value(&slider), 25.0);
    root.layout().expect("layout");
    let decrease = Control::get_template_child(&slider, "HorizontalDecreaseRect").expect("decrease");
    assert_eq!(width_of(&decrease), 50.0, "UpdateTrackLayout sizes the decrease rect");
    slider.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false)).expect("IsEnabled");
    assert_eq!(current_state(&slider, "CommonStates").as_deref(), Some("Disabled"));
}

/// `OnOrientationChanged` (Slider_Partial.cpp:1284-1311) and `UpdateTrackLayout`'s vertical
/// branch: a vertical slider shows `VerticalTemplate` and grows its decrease rect upward.
#[test]
fn vertical_slider_uses_the_vertical_template() {
    let slider = slider();
    Slider::set_orientation(&slider, 0).expect("Orientation");
    support::set_f64(&slider, PROP_FRAMEWORKELEMENT_HEIGHT, 218.0);
    RangeBase::set_value(&slider, 50.0).expect("Value");
    let _root = load(&slider);
    let horizontal = Slider::element_horizontal_template(&slider).expect("HorizontalTemplate");
    let vertical = Slider::element_vertical_template(&slider).expect("VerticalTemplate");
    assert_eq!(horizontal.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(1));
    assert_eq!(vertical.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(0));
    let decrease = Control::get_template_child(&slider, "VerticalDecreaseRect").expect("decrease");
    assert_eq!(f64_of(&decrease, PROP_FRAMEWORKELEMENT_HEIGHT), 100.0);
}

// ---- Given_AccessibleSlider ------------------------------------------------------------------

fn loaded_slider(configure: impl FnOnce(&Strong<DependencyObject>)) -> (support::TestRoot, Strong<DependencyObject>) {
    let slider = slider();
    support::set_f64(&slider, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    configure(&slider);
    let root = load(&slider);
    (root, slider)
}

fn slider_range_value(slider: &Strong<DependencyObject>) -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(slider).expect("Slider peer");
    let provider = range_value(&peer).expect("Slider supports IRangeValueProvider");
    (peer, provider)
}

/// Uno `When_Slider_Focused_Then_Value_MinMax_Exposed`.
#[test]
fn when_slider_focused_then_value_min_max_exposed() {
    let (_root, slider) = loaded_slider(|slider| RangeBase::set_value(slider, 50.0).expect("Value"));
    let (_peer, provider) = slider_range_value(&slider);
    assert_eq!(patterns::range_value::value(&provider), Ok(50.0));
    assert_eq!(patterns::range_value::minimum(&provider), Ok(0.0));
    assert_eq!(patterns::range_value::maximum(&provider), Ok(100.0));
}

/// Uno `When_ArrowKey_Pressed_Then_Value_Changes`: the provider's `SetValue` path.
#[test]
fn when_arrow_key_pressed_then_value_changes() {
    let (_root, slider) = loaded_slider(|slider| RangeBase::set_value(slider, 50.0).expect("Value"));
    let (_peer, provider) = slider_range_value(&slider);
    patterns::range_value::set_value(&provider, 55.0).expect("SetValue");
    assert_eq!(RangeBase::value(&slider), 55.0);
    assert_eq!(patterns::range_value::value(&provider), Ok(55.0));
}

/// Uno `When_Value_Changes_Then_AriaValueNow_Updates` (the provider half; the AriaMapper half is
/// the WASM semantic DOM).
#[test]
fn when_value_changes_then_aria_value_now_updates() {
    let (root, slider) = loaded_slider(|slider| RangeBase::set_value(slider, 25.0).expect("Value"));
    let (_peer, provider) = slider_range_value(&slider);
    assert_eq!(patterns::range_value::value(&provider), Ok(25.0));
    RangeBase::set_value(&slider, 75.0).expect("Value");
    root.layout().expect("layout");
    assert_eq!(patterns::range_value::value(&provider), Ok(75.0));
}

/// Uno `When_Slider_Created_Then_Has_Slider_ControlType`, with the other SliderAutomationPeer
/// overrides (SliderAutomationPeer_Partial.cpp:59-104).
#[test]
fn when_slider_created_then_has_slider_control_type() {
    let (_root, slider) = loaded_slider(|slider| RangeBase::set_value(slider, 50.0).expect("Value"));
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&slider).expect("peer");
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(15), "AutomationControlType.Slider");
    assert_eq!(AutomationPeer::get_class_name(&peer).as_deref(), Ok("Slider"));
    assert_eq!(AutomationPeer::get_orientation(&peer), Ok(1), "AutomationOrientation.Horizontal");
    assert!(AutomationPeer::get_clickable_point(&peer).is_ok_and(|point| point.x.is_nan() && point.y.is_nan()));
}

/// Uno `When_Slider_Has_Custom_Range_Then_Values_Are_Correct`.
#[test]
fn when_slider_has_custom_range_then_values_are_correct() {
    let (_root, slider) = loaded_slider(|slider| {
        RangeBase::set_minimum(slider, -10.0).expect("Minimum");
        RangeBase::set_maximum(slider, 10.0).expect("Maximum");
        RangeBase::set_value(slider, 0.0).expect("Value");
        Slider::set_step_frequency(slider, 0.5).expect("StepFrequency");
    });
    let (_peer, provider) = slider_range_value(&slider);
    assert_eq!(patterns::range_value::value(&provider), Ok(0.0));
    assert_eq!(patterns::range_value::minimum(&provider), Ok(-10.0));
    assert_eq!(patterns::range_value::maximum(&provider), Ok(10.0));
}

/// Uno `When_Slider_Is_Disabled_Then_IsReadOnly`.
#[test]
fn when_slider_is_disabled_then_is_read_only() {
    let (_root, slider) = loaded_slider(|slider| {
        RangeBase::set_value(slider, 50.0).expect("Value");
        slider.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false)).expect("IsEnabled");
    });
    let (peer, provider) = slider_range_value(&slider);
    assert_eq!(AutomationPeer::is_enabled(&peer), Ok(false));
    assert_eq!(patterns::range_value::is_read_only(&provider), Ok(true));
}

/// Uno `When_Slider_Has_AutomationName_Then_Name_Is_Exposed`, and the `Header` fallback
/// (`Slider::GetPlainText`, Slider_Partial.cpp:733-746).
#[test]
fn when_slider_has_automation_name_then_name_is_exposed() {
    let (_root, slider) = loaded_slider(|slider| {
        automation_properties::set_name(slider, "Volume control").expect("Name");
    });
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&slider).expect("peer");
    assert_eq!(AutomationPeer::get_name(&peer).as_deref(), Ok("Volume control"));
    let headed = Slider::create();
    headed.set_value(PropertyIndex(PROP_SLIDER_HEADER), Value::Str("Brightness".into())).expect("Header");
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&headed).expect("peer");
    assert_eq!(AutomationPeer::get_name(&peer).as_deref(), Ok("Brightness"));
}

/// Uno `When_AutomationProperties_Set_Then_RoundTrip`.
#[test]
fn when_automation_properties_set_then_round_trip() {
    let (_root, slider) = loaded_slider(|slider| {
        automation_properties::set_level(slider, 3).expect("Level");
        automation_properties::set_item_status(slider, "Busy").expect("ItemStatus");
        automation_properties::set_culture(slider, 1033).expect("Culture");
    });
    assert_eq!(automation_properties::get_level(&slider), 3);
    assert_eq!(automation_properties::get_item_status(&slider), "Busy");
    assert_eq!(automation_properties::get_culture(&slider), 1033);
}

#[test]
fn value_changed_can_raise_minimum_during_maximum_contraction() {
    use uno_element::EventIndex;
    use uno_meta::tables::EVENT_RANGEBASE_VALUECHANGED;

    thread_local! {
        static OBSERVED: RefCell<Vec<(f64, f64, f64)>> = const { RefCell::new(Vec::new()) };
    }
    fn observe(sender: &DependencyObject) {
        let state = (RangeBase::minimum(sender), RangeBase::value(sender), RangeBase::maximum(sender));
        OBSERVED.with(|events| events.borrow_mut().push(state));
    }
    extern "C" fn raise_minimum(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
        observe(sender);
        if RangeBase::value(sender) == 10.0 {
            let _ = RangeBase::set_minimum(sender, 200.0);
            observe(sender);
        }
    }

    for range in [Slider::create(), ProgressBar::create()] {
        RangeBase::set_maximum(&range, 100.0).expect("Maximum");
        RangeBase::set_value(&range, 50.0).expect("Value");
        UIElement::add_handler(&range, EventIndex(EVENT_RANGEBASE_VALUECHANGED), raise_minimum, std::ptr::null_mut(), None, false);
        RangeBase::set_maximum(&range, 10.0).expect("contract Maximum");
        observe(&range);
        let states = OBSERVED.take();
        assert_eq!(states.last(), Some(&(200.0, 200.0, 200.0)), "{states:?}");
        assert!(states.iter().all(|&(min, value, max)| min <= value && value <= max), "{states:?}");
        if range.type_index() == TypeIndex(TYPE_SLIDER) {
            assert_eq!(Slider::intermediate_value(&range), 200.0);
        }
        RangeBase::set_minimum(&range, 0.0).expect("expand Minimum");
        assert_eq!(RangeBase::value(&range), 50.0);
        OBSERVED.take();
    }
}

#[test]
fn value_changed_can_clear_maximum_during_minimum_contraction() {
    use uno_element::EventIndex;
    use uno_meta::tables::{EVENT_RANGEBASE_VALUECHANGED, PROP_RANGEBASE_MAXIMUM};
    use uno_props::{BaseSource, LocalValue};

    thread_local! {
        static CLEAR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        static RESULT: std::cell::Cell<Option<Result<(), PropertyError>>> = const { std::cell::Cell::new(None) };
        static OBSERVED: RefCell<Vec<(f64, f64, f64)>> = const { RefCell::new(Vec::new()) };
    }
    fn observe(sender: &DependencyObject) {
        let state = (RangeBase::minimum(sender), RangeBase::value(sender), RangeBase::maximum(sender));
        OBSERVED.with(|events| events.borrow_mut().push(state));
    }
    extern "C" fn clear_maximum(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
        observe(sender);
        if CLEAR.replace(false) {
            RESULT.set(Some(sender.clear_value(PropertyIndex(PROP_RANGEBASE_MAXIMUM))));
            observe(sender);
        }
    }

    for range in [Slider::create(), ProgressBar::create()] {
        RangeBase::set_maximum(&range, 100.0).expect("Maximum");
        RangeBase::set_value(&range, 50.0).expect("Value");
        UIElement::add_handler(&range, EventIndex(EVENT_RANGEBASE_VALUECHANGED), clear_maximum, std::ptr::null_mut(), None, false);
        CLEAR.set(true);
        RangeBase::set_minimum(&range, 200.0).expect("contract Minimum");
        assert_eq!(RESULT.take(), Some(Ok(())));
        observe(&range);
        assert_eq!(OBSERVED.take(), [(0.0, 200.0, 200.0), (0.0, 200.0, 200.0), (200.0, 200.0, 200.0)]);
        let maximum = PropertyIndex(PROP_RANGEBASE_MAXIMUM);
        assert_eq!(range.read_local_value(maximum), LocalValue::Unset);
        assert_eq!(range.base_value_source(maximum), BaseSource::Default);
        RangeBase::set_minimum(&range, 0.0).expect("expand Minimum");
        assert_eq!(RangeBase::value(&range), 50.0);
        OBSERVED.take();
    }
}

// ---- RangeValue peers across the family (CTRL-04) ---------------------------------------------

/// Each range control's `OnCreateAutomationPeer` peer reports the RangeValue pattern
/// (`SliderAutomationPeer` through `RangeBaseAutomationPeer`; `ProgressBarAutomationPeer` and
/// `ProgressRingAutomationPeer` while determinate, ProgressBarAutomationPeer.cpp:19-35,
/// ProgressRingAutomationPeer.cpp:18-33), with the progress peers read-only and their changes NaN.
#[test]
fn range_family_peers_report_range_value() {
    let slider = Slider::create();
    RangeBase::set_value(&slider, 30.0).expect("Value");
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&slider).expect("SliderAutomationPeer");
    let provider = range_value(&peer).expect("Slider RangeValue");
    assert_eq!(patterns::range_value::value(&provider), Ok(30.0));
    assert_eq!(patterns::range_value::small_change(&provider), Ok(1.0));
    assert_eq!(patterns::range_value::large_change(&provider), Ok(10.0));
    assert_eq!(patterns::range_value::is_read_only(&provider), Ok(false));
    assert_eq!(patterns::range_value::set_value(&provider, 101.0), Err(uno_element::automation::AutomationError::InvalidArgument));

    let bar = ProgressBar::create();
    RangeBase::set_maximum(&bar, 100.0).expect("Maximum");
    RangeBase::set_value(&bar, 40.0).expect("Value");
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&bar).expect("ProgressBarAutomationPeer");
    let provider = range_value(&peer).expect("ProgressBar RangeValue");
    assert_eq!(patterns::range_value::value(&provider), Ok(40.0));
    assert_eq!(patterns::range_value::is_read_only(&provider), Ok(true));
    assert!(patterns::range_value::small_change(&provider).is_ok_and(f64::is_nan));
    assert!(patterns::range_value::large_change(&provider).is_ok_and(f64::is_nan));
    assert_eq!(AutomationPeer::get_class_name(&peer).as_deref(), Ok("Microsoft.UI.Xaml.Controls.ProgressBar"));
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(12), "AutomationControlType.ProgressBar");
    ProgressBar::set_show_paused(&bar, true).expect("ShowPaused");
    assert_eq!(AutomationPeer::get_name(&peer).as_deref(), Ok("Paused"));
    ProgressBar::set_is_indeterminate(&bar, true).expect("IsIndeterminate");
    assert!(range_value(&peer).is_none(), "an indeterminate bar has no RangeValue");

    let ring = ProgressRing::create();
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&ring).expect("ProgressRingAutomationPeer");
    assert!(range_value(&peer).is_none(), "the default ring is indeterminate");
    assert_eq!(AutomationPeer::get_name(&peer).as_deref(), Ok("Busy "));
    assert_eq!(AutomationPeer::get_localized_control_type(&peer).as_deref(), Ok("ProgressRing"));
    ProgressRing::set_is_indeterminate(&ring, false).expect("IsIndeterminate");
    let provider = range_value(&peer).expect("ProgressRing RangeValue");
    patterns::range_value::set_value(&provider, 64.0).expect("SetValue");
    assert_eq!(ProgressRing::value(&ring), 64.0);
    assert_eq!(patterns::range_value::maximum(&provider), Ok(100.0));
    assert_eq!(patterns::range_value::is_read_only(&provider), Ok(true));
}
