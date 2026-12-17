//! VisualStateManager (TMPL-04): GoToState over code-built template groups, setters at
//! animation precedence, state storyboards, the group events, VisualTransitions,
//! CustomVisualStateManager and state triggers.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/vsm/CVisualStateManager2.cpp
//!   winui@14364e6c src/dxaml/xcp/components/vsm/VisualStateManagerActuator.cpp
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.UnitTests.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    Border, ContentControl, Control, ControlTemplate, TemplateContext, TemplateFactory,
    VisualState, VisualStateGroup, VisualStateManager,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_anim::{ClockState, DoubleAnimation, Storyboard};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION,
    PROP_DOUBLEANIMATION_FROM, PROP_DOUBLEANIMATION_TO, PROP_FRAMEWORKELEMENT_TAG,
    PROP_TIMELINE_DURATION, PROP_UIELEMENT_OPACITY, TYPE_CONTENTCONTROL,
};
use uno_props::diagnostics::{DiagnosticKind, set_strict, take_records};
use uno_props::{DependencyObject, LocalValue, RoutedEventArgs, SolidColorBrush, StructValue, Value};
use uno_styling::Setter;
use uno_types::Duration;

thread_local! {
    static EVENTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn take_events() -> Vec<String> {
    EVENTS.with(|events| std::mem::take(&mut *events.borrow_mut()))
}

fn state_name(state: Option<&Strong<DependencyObject>>) -> String {
    state
        .and_then(|state| VisualState::name(state))
        .unwrap_or_else(|| "<null>".into())
}

extern "C" fn on_changing(_ctx: *mut c_void, group: &DependencyObject, _args: &mut RoutedEventArgs) {
    let change = VisualStateGroup::last_change(group).expect("event args");
    EVENTS.with(|events| {
        events.borrow_mut().push(format!(
            "Changing {}->{}",
            state_name(change.old_state.as_ref()),
            state_name(change.new_state.as_ref())
        ));
    });
}

extern "C" fn on_changed(_ctx: *mut c_void, group: &DependencyObject, _args: &mut RoutedEventArgs) {
    let change = VisualStateGroup::last_change(group).expect("event args");
    EVENTS.with(|events| {
        events.borrow_mut().push(format!(
            "Changed {}->{}",
            state_name(change.old_state.as_ref()),
            state_name(change.new_state.as_ref())
        ));
    });
}

fn listen(group: &Strong<DependencyObject>) {
    VisualStateGroup::add_current_state_changing(group, on_changing, std::ptr::null_mut(), None);
    VisualStateGroup::add_current_state_changed(group, on_changed, std::ptr::null_mut(), None);
}

fn brush(color: &str) -> Value {
    Value::Object(SolidColorBrush::from_string(color).expect("brush"))
}

fn target_setter(target: &str, value: Value) -> Strong<DependencyObject> {
    let setter = Setter::create();
    Setter::set_target(&setter, Some(Value::Str(target.into()))).expect("Target");
    Setter::set_value(&setter, value).expect("Value");
    setter
}

/// `<ControlTemplate><Border x:Name="RootBorder"><VisualStateManager.VisualStateGroups>
/// <VisualStateGroup x:Name="CommonStates"><VisualState x:Name="Normal"/>
/// <VisualState x:Name="PointerOver"><Setter Target="RootBorder.Background" Value="Red"/>
/// </VisualState></VisualStateGroup></...></Border></ControlTemplate>`
fn common_states_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("RootBorder", &root).expect("register RootBorder");
    let group = VisualStateGroup::create_named("CommonStates");
    let normal = VisualState::create_named("Normal");
    let pointer_over = VisualState::create_named("PointerOver");
    VisualState::add_setter(&pointer_over, &target_setter("RootBorder.Background", brush("#FFFF0000")))
        .expect("setter");
    VisualStateGroup::add_state(&group, &normal).expect("Normal");
    VisualStateGroup::add_state(&group, &pointer_over).expect("PointerOver");
    VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
    root
}

fn templated_control(recipe: fn(&mut TemplateContext) -> Strong<DependencyObject>) -> Strong<DependencyObject> {
    let control = ContentControl::create();
    let template =
        ControlTemplate::create_for_target(TypeIndex(TYPE_CONTENTCONTROL), TemplateFactory::new(recipe));
    Control::set_template(&control, Some(&template)).expect("Template");
    Control::apply_template(&control).expect("apply");
    control
}

fn root_of(control: &DependencyObject) -> Strong<DependencyObject> {
    Control::template_root(control).expect("template root")
}

fn first_group(control: &DependencyObject) -> Strong<DependencyObject> {
    VisualStateManager::visual_state_groups(&root_of(control))
        .into_iter()
        .next()
        .expect("group")
}

fn background_color(element: &DependencyObject) -> Option<String> {
    match element.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)) {
        Value::Object(brush) => Some(format!("{:?}", SolidColorBrush::color(&brush))),
        _ => None,
    }
}

// ---- Tracer -------------------------------------------------------------------------------

#[test]
fn go_to_state_raises_changing_then_changed() {
    let control = templated_control(common_states_root);
    let group = first_group(&control);
    listen(&group);
    take_events();

    assert!(VisualStateManager::go_to_state(&control, "Normal", false));
    assert!(VisualStateManager::go_to_state(&control, "PointerOver", true));
    assert_eq!(
        take_events(),
        vec![
            "Changing <null>->Normal",
            "Changed <null>->Normal",
            "Changing Normal->PointerOver",
            "Changed Normal->PointerOver",
        ]
    );
    assert_eq!(
        VisualStateGroup::current_state(&group).and_then(|s| VisualState::name(&s)),
        Some("PointerOver".into())
    );

    // Already in the state: nothing is raised.
    assert!(VisualStateManager::go_to_state(&control, "PointerOver", true));
    assert!(take_events().is_empty());
}

#[test]
fn go_to_state_setters_at_animation_precedence() {
    let control = templated_control(common_states_root);
    let root = root_of(&control);
    let background = PropertyIndex(PROP_BORDER_BACKGROUND);
    root.set_value(background, brush("#FF0000FF")).expect("local Background");
    let blue = background_color(&root);

    assert!(VisualStateManager::go_to_state(&control, "PointerOver", false));
    assert_ne!(background_color(&root), blue, "the setter value is effective");
    assert!(root.is_animated(background), "the setter writes the animated value");
    assert!(
        matches!(root.read_local_value(background), LocalValue::Value(Value::Object(_))),
        "the local value is untouched"
    );
    assert_eq!(
        format!("{:?}", root.read_local_value(background)),
        format!("{:?}", LocalValue::Value(root.get_animation_base_value(background)))
    );

    // Back to a state without the setter: the animated value is cleared, the local value
    // shows again.
    assert!(VisualStateManager::go_to_state(&control, "Normal", false));
    assert!(!root.is_animated(background));
    assert_eq!(background_color(&root), blue);
}

#[test]
fn go_to_state_missing_state_returns_false_and_raises_nothing() {
    let control = templated_control(common_states_root);
    let group = first_group(&control);
    assert!(VisualStateManager::go_to_state(&control, "Normal", false));
    listen(&group);
    take_events();
    take_records();

    // Permissive: no record.
    assert!(!VisualStateManager::go_to_state(&control, "NoSuchState", true));
    assert!(take_events().is_empty());
    assert!(take_records().is_empty());

    // Names are ordinal, case-sensitive; an empty name never matches.
    assert!(!VisualStateManager::go_to_state(&control, "pointerover", true));
    assert!(!VisualStateManager::go_to_state(&control, "", true));

    set_strict(true);
    assert!(!VisualStateManager::go_to_state(&control, "NoSuchState", true));
    assert!(VisualStateManager::go_to_state(&control, "PointerOver", true));
    set_strict(false);
    let records = take_records();
    assert_eq!(records.len(), 1, "one record for the miss, none for the hit");
    assert_eq!(records[0].kind, DiagnosticKind::VisualStateMissing);
    assert_eq!(records[0].key_or_path, "NoSuchState");
    assert_eq!(
        take_events(),
        vec!["Changing Normal->PointerOver", "Changed Normal->PointerOver"]
    );
    assert_eq!(
        VisualStateGroup::current_state(&group).and_then(|s| VisualState::name(&s)),
        Some("PointerOver".into())
    );
}

#[test]
fn go_to_state_without_template_returns_false() {
    let control = ContentControl::create();
    assert!(!VisualStateManager::go_to_state(&control, "Normal", false));
}

fn unresolved_target_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("RootBorder", &root).expect("register");
    let group = VisualStateGroup::create();
    let state = VisualState::create_named("Broken");
    VisualState::add_setter(&state, &target_setter("Elsewhere.Tag", Value::Str("x".into())))
        .expect("setter");
    VisualState::add_setter(&state, &target_setter("RootBorder.Tag", Value::Str("ok".into())))
        .expect("setter");
    VisualStateGroup::add_state(&group, &state).expect("state");
    VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
    root
}

#[test]
fn go_to_state_setter_target_outside_template_is_skipped() {
    let control = templated_control(unresolved_target_root);
    take_records();
    set_strict(true);
    assert!(VisualStateManager::go_to_state(&control, "Broken", false));
    set_strict(false);
    let records = take_records();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].kind, DiagnosticKind::VisualStateMissing);
    assert_eq!(records[0].key_or_path, "Elsewhere.Tag");
    assert_eq!(
        root_of(&control).get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        Value::Str("ok".into()),
        "the resolvable setter still applies"
    );
}

fn opacity_animation(target_name: &str, from: f64, to: f64, ms: i64) -> Strong<DependencyObject> {
    let animation = DoubleAnimation::create();
    let set = |property: u32, value: Value| {
        animation.set_value(PropertyIndex(property), value).expect("animation property");
    };
    set(PROP_DOUBLEANIMATION_FROM, Value::F64(from));
    set(PROP_DOUBLEANIMATION_TO, Value::F64(to));
    set(
        PROP_TIMELINE_DURATION,
        Value::Struct(StructValue::Duration(Duration::TimeSpan(ms * 10_000))),
    );
    set(PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION, Value::Bool(true));
    Storyboard::set_target_name(&animation, target_name).expect("TargetName");
    Storyboard::set_target_property(&animation, "Opacity").expect("TargetProperty");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("child");
    storyboard
}

/// A "Faded" state whose storyboard animates `RootBorder.Opacity` (by `TargetName`).
fn storyboard_states_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("RootBorder", &root).expect("register");
    let group = VisualStateGroup::create();
    let normal = VisualState::create_named("Normal");
    let faded = VisualState::create_named("Faded");
    VisualState::set_storyboard(&faded, Some(&opacity_animation("RootBorder", 0.25, 0.75, 1000)))
        .expect("Storyboard");
    VisualStateGroup::add_state(&group, &normal).expect("Normal");
    VisualStateGroup::add_state(&group, &faded).expect("Faded");
    VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
    root
}

#[test]
fn go_to_state_starts_state_storyboard_with_first_frame_and_stops_it_on_leave() {
    let control = templated_control(storyboard_states_root);
    let root = root_of(&control);
    let opacity = PropertyIndex(PROP_UIELEMENT_OPACITY);
    let group = first_group(&control);
    let faded = VisualStateGroup::states(&group)[1].clone();
    let storyboard = VisualState::storyboard(&faded).expect("storyboard");

    assert!(VisualStateManager::go_to_state(&control, "Faded", true));
    // `AttemptStartStoryboard` applies the first frame synchronously; the TargetName resolved
    // through the template namescope.
    assert_eq!(root.get_value(opacity), Value::F64(0.25));
    assert_eq!(Storyboard::get_current_state(&storyboard), ClockState::Active);

    assert!(VisualStateManager::go_to_state(&control, "Normal", true));
    assert_eq!(Storyboard::get_current_state(&storyboard), ClockState::Stopped);
    assert_eq!(root.get_value(opacity), Value::F64(1.0), "the animated value is cleared");
}
