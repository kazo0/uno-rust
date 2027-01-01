//! VisualStateManager (TMPL-04): GoToState over code-built template groups, setters at
//! animation precedence, state storyboards, the group events, VisualTransitions,
//! CustomVisualStateManager and state triggers.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/vsm/CVisualStateManager2.cpp
//!   winui@14364e6c src/dxaml/xcp/components/vsm/VisualStateManagerActuator.cpp
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.UnitTests.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use support::TestRoot;

use uno_base::Strong;
use uno_element::{
    Border, ContentControl, Control, ControlTemplate, TemplateContext, TemplateFactory,
    AdaptiveTrigger, Rectangle, StateTrigger, VisualState, VisualStateGroup, VisualStateManager,
    VisualTransition, activate, theme_layer,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, property_by_name};
use uno_anim::{
    ClockState, DiscreteObjectKeyFrame, DoubleAnimation, DynamicTimeline,
    ObjectAnimationUsingKeyFrames, Storyboard, StoryboardError,
};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION,
    PROP_DOUBLEANIMATION_FROM, PROP_DOUBLEANIMATION_TO, PROP_FRAMEWORKELEMENT_TAG,
    PROP_TIMELINE_DURATION, PROP_UIELEMENT_OPACITY, TYPE_CONTENTCONTROL, PROP_BORDER_CHILD,
    PROP_OBJECTKEYFRAME_KEYTIME, PROP_OBJECTKEYFRAME_VALUE, TYPE_VISUALSTATEMANAGER,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_SHAPE_FILL,
    PROP_TIMELINE_REPEATBEHAVIOR, PROP_COMPOSITETRANSFORM_SCALEX,
};
use uno_element::scrolling::ScrollBar;
use uno_props::diagnostics::{DiagnosticKind, set_strict, take_records};
use uno_props::namescope::TemplateNamescope;
use uno_props::{
    ClassVTable, DependencyObject, LocalValue, RoutedEventArgs, SolidColorBrush, StructValue, Value,
};
use uno_styling::{Setter, SetterBaseCollection};
use uno_types::{Duration, KeyTime, RepeatBehavior, SizeF};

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
fn go_to_state_resolves_prefixed_and_unprefixed_owners() {
    use uno_element::AnimatedIcon;

    let control = templated_control(|cx| {
        let icon = AnimatedIcon::create();
        cx.register_name("Glyph", &icon).expect("register Glyph");
        let group = group_of(&[
            ("NormalOn", Some(("Glyph.(AnimatedIcon.State)", "NormalOn"))),
            ("PointerOverOn", Some(("Glyph.(controls:AnimatedIcon.State)", "PointerOverOn"))),
        ]);
        VisualStateManager::set_visual_state_groups(&icon, &[group]).expect("groups");
        icon
    });
    for name in ["NormalOn", "PointerOverOn"] {
        assert!(VisualStateManager::go_to_state(&control, name, false));
        assert_eq!(AnimatedIcon::get_state(&root_of(&control)), name);
    }
}

#[test]
fn go_to_state_resolves_attached_column_on_button() {
    use uno_element::Button;
    use uno_meta::tables::PROP_GRID_COLUMN;

    let control = templated_control(|cx| {
        let button = Button::create();
        cx.register_name("SecondaryButton", &button).expect("register button");
        let group = VisualStateGroup::create();
        let state = VisualState::create_named("AllVisible");
        let setter = target_setter("SecondaryButton.(Grid.Column)", Value::I32(1));
        VisualState::add_setter(&state, &setter).expect("setter");
        VisualStateGroup::add_state(&group, &state).expect("state");
        VisualStateManager::set_visual_state_groups(&button, &[group]).expect("groups");
        button
    });
    assert!(VisualStateManager::go_to_state(&control, "AllVisible", false));
    let column = root_of(&control).get_value(PropertyIndex(PROP_GRID_COLUMN));
    assert_eq!(column, Value::I32(1));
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

// ---- VisualTransitions ----------------------------------------------------------------------

fn tick_ms(ms: u64) {
    uno_anim::time_manager::tick(ms * 1_000_000);
}

fn key_time_ms(ms: i64) -> Value {
    Value::Struct(StructValue::KeyTime(KeyTime {
        time_span_ticks: ms * 10_000,
    }))
}

/// Uno `AnimateTag`: an `ObjectAnimationUsingKeyFrames` on `target.Tag` with one discrete frame
/// per entry of `frames` (ms), valued `"{name}_frame_{ms}"`.
fn animate_tag(target: &Strong<DependencyObject>, name: &str, frames: &[i64]) -> Strong<DependencyObject> {
    let animation = ObjectAnimationUsingKeyFrames::create();
    let collection = ObjectAnimationUsingKeyFrames::key_frames(&animation).expect("KeyFrames");
    for &ms in frames {
        let frame = DiscreteObjectKeyFrame::create();
        frame
            .set_value(PropertyIndex(PROP_OBJECTKEYFRAME_KEYTIME), key_time_ms(ms))
            .expect("KeyTime");
        frame
            .set_value(
                PropertyIndex(PROP_OBJECTKEYFRAME_VALUE),
                Value::Str(format!("{name}_frame_{ms}").into()),
            )
            .expect("Value");
        uno_anim::key_frame_collection::add(&collection, &frame).expect("add frame");
    }
    Storyboard::set_target(&animation, target).expect("target");
    Storyboard::set_target_property(&animation, "Tag").expect("Tag");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("child");
    storyboard
}

/// `new Border { Name = "root" }` (Uno `TransitionsTestControl`'s template).
fn named_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("root", &root).expect("register root");
    root
}

/// Uno `CreateControlWithGroup`: a ContentControl whose template root carries `group`.
fn control_with_group(group: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let control = templated_control(named_root);
    VisualStateManager::set_visual_state_groups(&root_of(&control), std::slice::from_ref(group))
        .expect("groups");
    control
}

fn group_with_states(names: &[&str]) -> Strong<DependencyObject> {
    let group = VisualStateGroup::create();
    for name in names {
        VisualStateGroup::add_state(&group, &VisualState::create_named(name)).expect("state");
    }
    group
}

fn applied_is(group: &DependencyObject, expected: Option<&Strong<DependencyObject>>) -> bool {
    match (VisualStateGroup::applied_transition(group), expected) {
        (Some(applied), Some(expected)) => applied.ptr_eq(expected),
        (None, None) => true,
        _ => false,
    }
}

// Given_VisualStateGroup_FindTransition (uno@2644c82a6f
// src/Uno.UI.UnitTests/Windows_UI_Xaml/VisualStateManagerTests/Given_VisualStateGroup_FindTransition.cs).

#[test]
fn when_perfect_match_exists_it_takes_priority_over_partial_matches() {
    let group = group_with_states(&["A", "B"]);
    let from_only = VisualTransition::create_between(Some("A"), None);
    let to_only = VisualTransition::create_between(None, Some("B"));
    let perfect = VisualTransition::create_between(Some("A"), Some("B"));
    for transition in [&from_only, &to_only, &perfect] {
        VisualStateGroup::add_transition(&group, transition).expect("transition");
    }
    let control = control_with_group(&group);
    assert!(VisualStateManager::go_to_state(&control, "A", false));
    assert!(VisualStateManager::go_to_state(&control, "B", true));
    assert!(applied_is(&group, Some(&perfect)));
}

#[test]
fn when_no_perfect_match_a_from_only_transition_is_used() {
    let group = group_with_states(&["A", "B"]);
    let from_only = VisualTransition::create_between(Some("A"), None);
    VisualStateGroup::add_transition(&group, &from_only).expect("transition");
    let control = control_with_group(&group);
    assert!(VisualStateManager::go_to_state(&control, "A", false));
    assert!(VisualStateManager::go_to_state(&control, "B", true));
    assert!(applied_is(&group, Some(&from_only)));
}

#[test]
fn when_no_perfect_match_a_from_only_transition_takes_priority_over_a_to_only_transition() {
    let group = group_with_states(&["A", "B"]);
    let from_only = VisualTransition::create_between(Some("A"), None);
    let to_only = VisualTransition::create_between(None, Some("B"));
    VisualStateGroup::add_transition(&group, &to_only).expect("transition");
    VisualStateGroup::add_transition(&group, &from_only).expect("transition");
    let control = control_with_group(&group);
    assert!(VisualStateManager::go_to_state(&control, "A", false));
    assert!(VisualStateManager::go_to_state(&control, "B", true));
    // Adapted (WinUI wins, D-02): `CVisualStateManager::GetTransition` scores a From match 1
    // and a To match 2, so the To-only transition outranks the From-only one. Uno's
    // FindTransition prefers From-only, which is the opposite of WinUI.
    assert!(applied_is(&group, Some(&to_only)));
}

#[test]
fn when_no_perfect_or_from_only_match_a_to_only_transition_is_used() {
    let group = group_with_states(&["A", "B"]);
    let to_only = VisualTransition::create_between(None, Some("B"));
    VisualStateGroup::add_transition(&group, &to_only).expect("transition");
    let control = control_with_group(&group);
    assert!(VisualStateManager::go_to_state(&control, "A", false));
    assert!(VisualStateManager::go_to_state(&control, "B", true));
    assert!(applied_is(&group, Some(&to_only)));
}

#[test]
fn when_no_transition_matches_none_is_applied() {
    let group = group_with_states(&["A", "B"]);
    VisualStateGroup::add_transition(&group, &VisualTransition::create_between(Some("X"), Some("Y")))
        .expect("transition");
    let control = control_with_group(&group);
    assert!(VisualStateManager::go_to_state(&control, "A", false));
    assert!(VisualStateManager::go_to_state(&control, "B", true));
    assert!(applied_is(&group, None));
}

#[test]
fn transition_choice_skips_transitions_naming_other_states_and_falls_back_to_default() {
    let group = group_with_states(&["A", "B", "C"]);
    let to_c = VisualTransition::create_between(None, Some("C"));
    let default = VisualTransition::create();
    VisualStateGroup::add_transition(&group, &to_c).expect("transition");
    VisualStateGroup::add_transition(&group, &default).expect("transition");
    let control = control_with_group(&group);
    assert!(VisualStateManager::go_to_state(&control, "A", false));
    assert!(VisualStateManager::go_to_state(&control, "B", true));
    assert!(applied_is(&group, Some(&default)), "To=C names another state; the default wins");
    // Transition names compare case-insensitively (xstrCompareCaseInsensitive).
    let to_a = VisualTransition::create_between(None, Some("a"));
    VisualStateGroup::add_transition(&group, &to_a).expect("transition");
    assert!(VisualStateManager::go_to_state(&control, "A", true));
    assert!(applied_is(&group, Some(&to_a)));
    // Without transitions none is chosen.
    assert!(VisualStateManager::go_to_state(&control, "B", false));
    assert!(applied_is(&group, None));
}

// Given_VisualStateManager.UnitTests (uno@2644c82a6f
// src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.UnitTests.cs). Adapted:
// the setters target the template root, registered as "control" in the template namescope
// (Uno resolves the templated control's own x:Name; WinUI resolves names through the template
// namescope only).

thread_local! {
    static TAGS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_tag(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    change: *const uno_props::PropertyChange,
) {
    // SAFETY: the property system passes a change that lives for the duration of the call.
    let change = unsafe { &*change };
    let tag = match &change.new_value {
        Value::Str(tag) => tag.to_string(),
        other => format!("{other:?}"),
    };
    TAGS.with(|tags| tags.borrow_mut().push(tag));
}

fn take_tags() -> Vec<String> {
    TAGS.with(|tags| std::mem::take(&mut *tags.borrow_mut()))
}

fn setter_state(id: u32) -> Strong<DependencyObject> {
    let state = VisualState::create_named(&format!("state{id}"));
    VisualState::add_setter(&state, &target_setter("control.Tag", Value::Str(format!("state{id}").into())))
        .expect("setter");
    state
}

/// `<Border x:Name="control" Tag="initial"/>` as the template root.
fn tag_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("control", &root).expect("register control");
    root.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), Value::Str("initial".into()))
        .expect("Tag");
    root
}

/// Uno `SetupVsmTest`: (control, template root, group with state1/state2 Tag setters).
fn setup_vsm_test() -> (Strong<DependencyObject>, Strong<DependencyObject>, Strong<DependencyObject>) {
    let control = templated_control(tag_root);
    let root = root_of(&control);
    let group = VisualStateGroup::create();
    VisualStateGroup::add_state(&group, &setter_state(1)).expect("state1");
    VisualStateGroup::add_state(&group, &setter_state(2)).expect("state2");
    VisualStateManager::set_visual_state_groups(&root, std::slice::from_ref(&group)).expect("groups");
    (control, root, group)
}

fn record_tags(root: &DependencyObject) {
    take_tags();
    TAGS.with(|tags| tags.borrow_mut().push("initial".into()));
    root.register_property_changed_callback(
        PropertyIndex(PROP_FRAMEWORKELEMENT_TAG),
        record_tag,
        std::ptr::null_mut(),
    );
}

/// Uno `MakeTransition`.
fn make_transition(
    target: &Strong<DependencyObject>,
    from: Option<u32>,
    to: Option<u32>,
    frames: &[i64],
) -> Strong<DependencyObject> {
    let mut name = String::from("transition");
    let from = from.map(|f| {
        name += &format!("_from_state{f}");
        format!("state{f}")
    });
    let to = to.map(|t| {
        name += &format!("_to_state{t}");
        format!("state{t}")
    });
    let transition = VisualTransition::create_between(from.as_deref(), to.as_deref());
    VisualTransition::set_storyboard(&transition, Some(&animate_tag(target, &name, frames)))
        .expect("Storyboard");
    transition
}

#[test]
fn when_setter_affects_same_property_then_original_value_not_restored() {
    let (control, root, _group) = setup_vsm_test();
    record_tags(&root);
    VisualStateManager::go_to_state(&control, "state1", true);
    VisualStateManager::go_to_state(&control, "state2", true);
    assert_eq!(take_tags(), vec!["initial", "state1", "state2"]);
}

#[test]
fn when_no_setter_then_original_value_restored() {
    let (control, root, group) = setup_vsm_test();
    let state2 = VisualStateGroup::states(&group)[1].clone();
    SetterBaseCollection::clear(&VisualState::setters(&state2).expect("setters"));
    record_tags(&root);
    VisualStateManager::go_to_state(&control, "state1", true);
    VisualStateManager::go_to_state(&control, "state2", true);
    assert_eq!(take_tags(), vec!["initial", "state1", "initial"]);
}

#[test]
fn when_go_to_state_while_transitionning_then_stop_transition() {
    let (control, root, group) = setup_vsm_test();
    let transition = make_transition(&root, None, Some(1), &[5]);
    VisualStateGroup::add_transition(&group, &transition).expect("transition");
    let storyboard = VisualTransition::storyboard(&transition).expect("storyboard");

    VisualStateManager::go_to_state(&control, "state1", true);
    assert_eq!(Storyboard::get_current_state(&storyboard), ClockState::Active);
    VisualStateManager::go_to_state(&control, "state2", true);
    assert_eq!(Storyboard::get_current_state(&storyboard), ClockState::Stopped);
}

#[test]
fn when_go_to_state_while_animating_then_stop_animation() {
    let (control, root, group) = setup_vsm_test();
    let state1 = VisualStateGroup::states(&group)[0].clone();
    let storyboard = animate_tag(&root, "state1", &[5]);
    VisualState::set_storyboard(&state1, Some(&storyboard)).expect("Storyboard");

    VisualStateManager::go_to_state(&control, "state1", true);
    assert_eq!(Storyboard::get_current_state(&storyboard), ClockState::Active);
    VisualStateManager::go_to_state(&control, "state2", true);
    assert_eq!(Storyboard::get_current_state(&storyboard), ClockState::Stopped);
}

#[test]
fn when_transition_and_setter_then_setter_applied_after() {
    let (control, root, group) = setup_vsm_test();
    VisualStateGroup::add_transition(&group, &make_transition(&root, Some(1), Some(2), &[0]))
        .expect("transition");
    record_tags(&root);
    VisualStateManager::go_to_state(&control, "state1", true);
    VisualStateManager::go_to_state(&control, "state2", true);
    assert_eq!(
        take_tags(),
        vec!["initial", "state1", "transition_from_state1_to_state2_frame_0", "state2"]
    );
}

// ---- CustomVisualStateManager and GoToElementStateCore -----------------------------------------

thread_local! {
    static CUSTOM_STATES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static TYPE_COUNTER: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn unique_type(prefix: &str, base: u32) -> TypeIndex {
    let n = TYPE_COUNTER.with(|c| {
        let value = c.get();
        c.set(value + 1);
        value
    });
    let thread = format!("{:?}", std::thread::current().id());
    register_type(&format!("Uno.Element.VsmTests.{prefix}.{thread}.{n}"), TypeIndex(base))
        .expect("register type")
}

/// Uno `CustomManager.GoToStateCore`: records the name, then the base behaviour.
fn custom_go_to_state_core(
    vsm: &Strong<DependencyObject>,
    control: &Strong<DependencyObject>,
    template_root: &Strong<DependencyObject>,
    state_name: &str,
    group: Option<&Strong<DependencyObject>>,
    state: Option<&Strong<DependencyObject>>,
    use_transitions: bool,
) -> bool {
    CUSTOM_STATES.with(|states| states.borrow_mut().push(state_name.into()));
    VisualStateManager::go_to_state_core_default(
        vsm,
        control,
        template_root,
        state_name,
        group,
        state,
        use_transitions,
    )
}

static CUSTOM_MANAGER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VISUALSTATEMANAGER),
    base: Some(VisualStateManager::class_vtable()),
    go_to_state_core: Some(custom_go_to_state_core),
    ..ClassVTable::EMPTY
};

#[test]
fn when_custom_manager_then_use_it() {
    let (control, root, _group) = setup_vsm_test();
    let vsm = DependencyObject::with_type(
        unique_type("CustomManager", TYPE_VISUALSTATEMANAGER),
        &CUSTOM_MANAGER_VTABLE,
    );
    VisualStateManager::set_custom_visual_state_manager(&root, Some(&vsm)).expect("custom VSM");
    VisualStateManager::go_to_state(&control, "state1", true);
    VisualStateManager::go_to_state(&control, "state2", true);
    // A custom VSM sees every call, found or not (VisualStateManager_Partial.cpp:399-425).
    VisualStateManager::go_to_state(&control, "missing", true);
    assert_eq!(
        CUSTOM_STATES.with(|states| states.borrow().clone()),
        vec!["state1", "state2", "missing"]
    );
    assert_eq!(
        root.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        Value::Str("state2".into()),
        "the base GoToStateCore applied the states"
    );
}

// Given_GoToStateCoreOverride (uno@2644c82a6f
// src/Uno.UI.UnitTests/Windows_UI_Xaml/VisualStateManagerTests/Given_GoToStateCoreOverride.cs):
// `MyPresenter.GoToElementStateCore` forwards "state2" to its own template.

fn my_presenter_go_to_element_state_core(
    template_root: &Strong<DependencyObject>,
    control: &Strong<DependencyObject>,
    state_name: &str,
    use_transitions: bool,
) -> bool {
    if state_name == "state2" {
        VisualStateManager::go_to_state(template_root, state_name, use_transitions)
    } else {
        VisualStateManager::go_to_element_state_core_default(
            template_root,
            control,
            state_name,
            use_transitions,
        )
    }
}

static MY_PRESENTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CONTENTCONTROL),
    base: Some(ContentControl::class_vtable()),
    go_to_element_state_core: Some(my_presenter_go_to_element_state_core),
    ..ClassVTable::EMPTY
};

fn group_of(states: &[(&str, Option<(&str, &str)>)]) -> Strong<DependencyObject> {
    let group = VisualStateGroup::create();
    for (name, setter) in states {
        let state = VisualState::create_named(name);
        if let Some((target, value)) = setter {
            VisualState::add_setter(&state, &target_setter(target, Value::Str((*value).into())))
                .expect("setter");
        }
        VisualStateGroup::add_state(&group, &state).expect("state");
    }
    group
}

/// MyPresenter's template: `<Grid><Border x:Name="myBorder"/></Grid>` with state1/state2.
fn my_presenter_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    let border = Border::create();
    cx.register_name("myBorder", &border).expect("register myBorder");
    root.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(border))
        .expect("Child");
    let group = group_of(&[("state1", None), ("state2", Some(("myBorder.Tag", "42")))]);
    VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
    root
}

/// MyItem's template: `<MyPresenter x:Name="myPresenter"/>` with state3/state4.
fn my_item_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let presenter = Control::create_derived(
        unique_type("MyPresenter", TYPE_CONTENTCONTROL),
        &MY_PRESENTER_VTABLE,
    );
    cx.register_name("myPresenter", &presenter).expect("register myPresenter");
    let template = ControlTemplate::create(TemplateFactory::new(my_presenter_template));
    Control::set_template(&presenter, Some(&template)).expect("Template");
    let group = group_of(&[("state3", None), ("state4", Some(("myPresenter.Tag", "43")))]);
    VisualStateManager::set_visual_state_groups(&presenter, &[group]).expect("groups");
    presenter
}

#[test]
fn when_inner_go_to_state() {
    let sut = templated_control(my_item_template);
    let presenter = Control::get_template_child(&sut, "myPresenter").expect("myPresenter");
    Control::apply_template(&presenter).expect("inner apply");
    let border = Control::get_template_child(&presenter, "myBorder").expect("myBorder");
    let tag = PropertyIndex(PROP_FRAMEWORKELEMENT_TAG);
    assert_eq!(border.get_value(tag), Value::Null);

    // The outer presenter gets its own states when GoToElementStateCore defers to the base.
    VisualStateManager::go_to_state(&sut, "state4", false);
    assert_eq!(presenter.get_value(tag), Value::Str("43".into()));
    assert_eq!(border.get_value(tag), Value::Null);

    // The override routes state2 to the presenter's own template root.
    VisualStateManager::go_to_state(&sut, "state2", false);
    assert_eq!(border.get_value(tag), Value::Str("42".into()));
    assert_eq!(presenter.get_value(tag), Value::Str("43".into()));
}

#[test]
fn go_to_state_core_override_on_template_root_intercepts() {
    // A custom VSM on the template root wins over the root's GoToElementStateCore.
    let sut = templated_control(my_item_template);
    let presenter = Control::get_template_child(&sut, "myPresenter").expect("myPresenter");
    let vsm = DependencyObject::with_type(
        unique_type("CustomManager", TYPE_VISUALSTATEMANAGER),
        &CUSTOM_MANAGER_VTABLE,
    );
    VisualStateManager::set_custom_visual_state_manager(&presenter, Some(&vsm)).expect("custom");
    CUSTOM_STATES.with(|states| states.borrow_mut().clear());
    assert!(!VisualStateManager::go_to_state(&sut, "state2", false), "state2 is not in this root's groups");
    assert!(VisualStateManager::go_to_state(&sut, "state4", false));
    assert_eq!(
        CUSTOM_STATES.with(|states| states.borrow().clone()),
        vec!["state2", "state4"]
    );
}

// Given_VisualStateManager (uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/
// Given_VisualStateManager.cs), with When_GoToState_Current_State.xaml translated to a code-built
// template (D-08): a root holding `<Rectangle x:Name="Bar" Width="5"/>` and one group with a
// 10 s `To="AfterTransition"` transition. The Bound* states (bindings in setters/animations)
// are not translated. The fake clock stands in for `WaitFor`/`Task.Delay`.

fn double_animation_to(target_name: &str, property: &str, to: f64, ms: i64) -> Strong<DependencyObject> {
    let animation = DoubleAnimation::create();
    animation
        .set_value(PropertyIndex(PROP_DOUBLEANIMATION_TO), Value::F64(to))
        .expect("To");
    animation
        .set_value(
            PropertyIndex(PROP_TIMELINE_DURATION),
            Value::Struct(StructValue::Duration(Duration::TimeSpan(ms * 10_000))),
        )
        .expect("Duration");
    animation
        .set_value(PropertyIndex(PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION), Value::Bool(true))
        .expect("EnableDependentAnimation");
    Storyboard::set_target_name(&animation, target_name).expect("TargetName");
    Storyboard::set_target_property(&animation, property).expect("TargetProperty");
    animation
}

fn storyboard_of(children: &[Strong<DependencyObject>]) -> Strong<DependencyObject> {
    let storyboard = Storyboard::create();
    for child in children {
        Storyboard::add_child(&storyboard, child).expect("child");
    }
    storyboard
}

fn current_state_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    let bar = Rectangle::create();
    cx.register_name("Bar", &bar).expect("register Bar");
    bar.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(5.0)).expect("Width");
    bar.set_value(PropertyIndex(PROP_SHAPE_FILL), brush("#FFFFA500")).expect("Fill");
    root.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(bar)).expect("Child");

    let group = VisualStateGroup::create_named("States");
    // <VisualTransition To="AfterTransition"> with a 10 s Fill key frame.
    let fill = ObjectAnimationUsingKeyFrames::create();
    let frames = ObjectAnimationUsingKeyFrames::key_frames(&fill).expect("KeyFrames");
    let frame = DiscreteObjectKeyFrame::create();
    frame.set_value(PropertyIndex(PROP_OBJECTKEYFRAME_KEYTIME), key_time_ms(10_000)).expect("KeyTime");
    frame.set_value(PropertyIndex(PROP_OBJECTKEYFRAME_VALUE), brush("#FF0000FF")).expect("Value");
    uno_anim::key_frame_collection::add(&frames, &frame).expect("frame");
    Storyboard::set_target_name(&fill, "Bar").expect("TargetName");
    Storyboard::set_target_property(&fill, "Fill").expect("TargetProperty");
    let transition = VisualTransition::create_between(None, Some("AfterTransition"));
    VisualTransition::set_storyboard(&transition, Some(&storyboard_of(&[fill]))).expect("Storyboard");
    VisualStateGroup::add_transition(&group, &transition).expect("transition");

    VisualStateGroup::add_state(&group, &VisualState::create_named("Idle")).expect("Idle");

    // <DoubleAnimation To="{Binding Tag, RelativeSource={RelativeSource TemplatedParent}}">
    let bound = VisualState::create_named("BoundAnimation");
    let animation = double_animation_to("Bar", "Width", 0.0, 0);
    let binding = uno_binding::Binding::with_path("Tag");
    let parent = uno_binding::RelativeSource::create(uno_binding::RelativeSourceMode::TemplatedParent);
    uno_binding::Binding::set_relative_source(&binding, &parent).expect("RelativeSource");
    uno_binding::set_binding(&animation, PropertyIndex(PROP_DOUBLEANIMATION_TO), &binding);
    VisualState::set_storyboard(&bound, Some(&storyboard_of(&[animation]))).expect("Storyboard");
    VisualStateGroup::add_state(&group, &bound).expect("BoundAnimation");

    let forever = VisualState::create_named("Forever");
    let width = double_animation_to("Bar", "Width", 200.0, 1000);
    width.set_value(PropertyIndex(PROP_DOUBLEANIMATION_FROM), Value::F64(10.0)).expect("From");
    let storyboard = storyboard_of(&[width]);
    storyboard
        .set_value(
            PropertyIndex(PROP_TIMELINE_REPEATBEHAVIOR),
            Value::Struct(StructValue::RepeatBehavior(RepeatBehavior::Forever)),
        )
        .expect("RepeatBehavior");
    VisualState::set_storyboard(&forever, Some(&storyboard)).expect("Storyboard");
    VisualStateGroup::add_state(&group, &forever).expect("Forever");

    let after = VisualState::create_named("AfterTransition");
    VisualState::add_setter(&after, &target_setter("Bar.Height", Value::F64(12.0))).expect("setter");
    VisualState::set_storyboard(&after, Some(&storyboard_of(&[double_animation_to("Bar", "Width", 40.0, 0)])))
        .expect("Storyboard");
    VisualStateGroup::add_state(&group, &after).expect("AfterTransition");

    let both = VisualState::create_named("SetterAndAnimation");
    VisualState::add_setter(&both, &target_setter("Bar.Width", Value::F64(10.0))).expect("setter");
    VisualState::set_storyboard(&both, Some(&storyboard_of(&[double_animation_to("Bar", "Width", 40.0, 0)])))
        .expect("Storyboard");
    VisualStateGroup::add_state(&group, &both).expect("SetterAndAnimation");

    VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
    root
}

fn load_states_control() -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let control = templated_control(current_state_root);
    let bar = Control::get_template_child(&control, "Bar").expect("Bar");
    (control, bar)
}

fn f64_of(element: &DependencyObject, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        other => panic!("not a double: {other:?}"),
    }
}

#[test]
fn when_go_to_state_current_state_without_transitions_storyboard_completes_with_new_values() {
    let (control, bar) = load_states_control();
    let set_tag = |tag: f64| {
        control.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), Value::F64(tag)).expect("Tag");
    };
    set_tag(30.0);
    assert!(VisualStateManager::go_to_state(&control, "BoundAnimation", false));
    tick_ms(16);
    assert_eq!(f64_of(&bar, PROP_FRAMEWORKELEMENT_WIDTH), 30.0);

    set_tag(60.0);
    assert!(VisualStateManager::go_to_state(&control, "BoundAnimation", false));
    tick_ms(32);
    assert_eq!(
        f64_of(&bar, PROP_FRAMEWORKELEMENT_WIDTH),
        60.0,
        "The filling animation should be completed again with its new To value."
    );
}

#[test]
fn when_go_to_state_current_state_without_transitions_animation_keeps_precedence_over_setter() {
    let (control, bar) = load_states_control();
    assert!(VisualStateManager::go_to_state(&control, "SetterAndAnimation", false));
    tick_ms(16);
    assert_eq!(f64_of(&bar, PROP_FRAMEWORKELEMENT_WIDTH), 40.0);
    assert!(VisualStateManager::go_to_state(&control, "SetterAndAnimation", false));
    tick_ms(32);
    assert_eq!(f64_of(&bar, PROP_FRAMEWORKELEMENT_WIDTH), 40.0, "the animation keeps precedence");
}

extern "C" fn mark_after_transition(_ctx: *mut c_void, group: &DependencyObject, _args: &mut RoutedEventArgs) {
    let change = VisualStateGroup::last_change(group).expect("args");
    if state_name(change.new_state.as_ref()) == "AfterTransition" {
        EVENTS.with(|events| events.borrow_mut().push("AfterTransition".into()));
    }
}

#[test]
fn when_go_to_state_current_state_without_transitions_during_transition() {
    let (control, bar) = load_states_control();
    let group = first_group(&control);
    assert!(VisualStateManager::go_to_state(&control, "Idle", false));
    VisualStateGroup::add_current_state_changed(&group, mark_after_transition, std::ptr::null_mut(), None);
    take_events();

    assert!(VisualStateManager::go_to_state(&control, "AfterTransition", true));
    tick_ms(0);
    tick_ms(100);
    assert!(take_events().is_empty(), "the 10 s transition is still running");

    assert!(VisualStateManager::go_to_state(&control, "AfterTransition", false));
    tick_ms(116);
    assert_eq!(take_events(), vec!["AfterTransition"], "the transition completed");
    assert_eq!(f64_of(&bar, PROP_FRAMEWORKELEMENT_WIDTH), 40.0);
    assert_eq!(f64_of(&bar, PROP_FRAMEWORKELEMENT_HEIGHT), 12.0);
}

thread_local! {
    static CONTROL: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

extern "C" fn go_idle_after_transition(
    _ctx: *mut c_void,
    group: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let change = VisualStateGroup::last_change(group).expect("args");
    if state_name(change.new_state.as_ref()) == "AfterTransition"
        && let Some(control) = CONTROL.with(|c| c.borrow().clone())
    {
        VisualStateManager::go_to_state(&control, "Idle", false);
    }
}

#[test]
fn when_go_to_state_current_state_without_transitions_completes_transition_into_another_state() {
    let (control, bar) = load_states_control();
    let group = first_group(&control);
    assert!(VisualStateManager::go_to_state(&control, "Idle", false));
    CONTROL.with(|c| *c.borrow_mut() = Some(control.clone()));
    VisualStateGroup::add_current_state_changed(&group, go_idle_after_transition, std::ptr::null_mut(), None);

    assert!(VisualStateManager::go_to_state(&control, "AfterTransition", true));
    tick_ms(0);
    assert!(VisualStateManager::go_to_state(&control, "AfterTransition", false));
    tick_ms(16);
    tick_ms(32);
    CONTROL.with(|c| *c.borrow_mut() = None);
    assert_eq!(
        VisualStateGroup::current_state(&group).and_then(|s| VisualState::name(&s)),
        Some("Idle".into()),
        "the handler moved on to the next state"
    );
    assert!(
        f64_of(&bar, PROP_FRAMEWORKELEMENT_HEIGHT).is_nan(),
        "the setter of the state left from the handler stays removed"
    );
}

/// Returns the bar width after the second GoToState settled.
fn forever_storyboard(use_transitions: bool) -> f64 {
    let (control, bar) = load_states_control();
    // Uno's `LoadStatesControl` loads the control. An endless storyboard needs a target on the
    // live tree (tracking/deviations/261223-iv2-off-tree-endless-storyboards.md).
    let test_root = TestRoot::new(window(100.0, 100.0), 1.0);
    test_root.set_content(&control);
    assert!(VisualStateManager::go_to_state(&control, "Forever", false));
    tick_ms(0);
    tick_ms(200);
    assert!(f64_of(&bar, PROP_FRAMEWORKELEMENT_WIDTH) > 10.0);

    assert!(VisualStateManager::go_to_state(&control, "Forever", use_transitions));
    tick_ms(216);
    let width = f64_of(&bar, PROP_FRAMEWORKELEMENT_WIDTH);
    tick_ms(400);
    if use_transitions {
        assert_ne!(f64_of(&bar, PROP_FRAMEWORKELEMENT_WIDTH), width, "the animation keeps running");
    } else {
        // Like WinUI, completing a storyboard that never ends stops it.
        assert_eq!(f64_of(&bar, PROP_FRAMEWORKELEMENT_WIDTH), 5.0);
        tick_ms(600);
    }
    f64_of(&bar, PROP_FRAMEWORKELEMENT_WIDTH)
}

#[test]
fn when_go_to_state_current_state_forever_storyboard() {
    // DataRow(false): the never-ending storyboard is stopped and stays stopped.
    assert_eq!(forever_storyboard(false), 5.0);
    // DataRow(true): the animation keeps running (checked inside), so the width is animated.
    assert!(forever_storyboard(true) > 5.0);
}

// ---- Dynamic transition storyboards -------------------------------------------------------

/// "Faded" sets Opacity 0.2 by setter; "Wide" sets Width 50; the default transition lasts 1 s.
fn generated_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("RootBorder", &root).expect("register");
    // A Width animation from Auto (NaN) interpolates to NaN, as in WinUI: start from a value.
    root.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(10.0)).expect("Width");
    let group = VisualStateGroup::create();
    let normal = VisualState::create_named("Normal");
    let faded = VisualState::create_named("Faded");
    VisualState::add_setter(&faded, &target_setter("RootBorder.Opacity", Value::F64(0.2))).expect("setter");
    VisualState::add_setter(&faded, &target_setter("RootBorder.Width", Value::F64(50.0))).expect("setter");
    VisualStateGroup::add_state(&group, &normal).expect("Normal");
    VisualStateGroup::add_state(&group, &faded).expect("Faded");
    let transition = VisualTransition::create();
    VisualTransition::set_generated_duration(&transition, Duration::TimeSpan(1000 * 10_000)).expect("duration");
    VisualStateGroup::add_transition(&group, &transition).expect("transition");
    VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
    root
}

#[test]
fn transition_without_storyboard_generates_one_from_the_setters() {
    let control = templated_control(generated_root);
    let root = root_of(&control);
    let group = first_group(&control);
    listen(&group);
    assert!(VisualStateManager::go_to_state(&control, "Normal", false));
    take_events();

    assert!(VisualStateManager::go_to_state(&control, "Faded", true));
    assert_eq!(take_events(), vec!["Changing Normal->Faded"], "Changed waits for the transition");
    tick_ms(0);
    tick_ms(500);
    let opacity = f64_of(&root, PROP_UIELEMENT_OPACITY);
    assert!(
        opacity < 1.0 && opacity > 0.2,
        "Opacity animates towards the setter value over GeneratedDuration: {opacity}"
    );
    assert_eq!(
        f64_of(&root, PROP_FRAMEWORKELEMENT_WIDTH),
        50.0,
        "a dependent property snaps (zero-duration generated animation)"
    );
    tick_ms(1000);
    tick_ms(1016);
    assert_eq!(take_events(), vec!["Changed Normal->Faded"]);
    assert_eq!(f64_of(&root, PROP_UIELEMENT_OPACITY), 0.2);
    assert!(root.is_animated(PropertyIndex(PROP_UIELEMENT_OPACITY)), "the setter holds the value");

    // And back: the generated storyboard animates Opacity back to its base value.
    assert!(VisualStateManager::go_to_state(&control, "Normal", true));
    tick_ms(1500); // the generated storyboard's first tick
    tick_ms(2000);
    let opacity = f64_of(&root, PROP_UIELEMENT_OPACITY);
    assert!(opacity > 0.2 && opacity < 1.0, "animating back: {opacity}");
    tick_ms(2516);
    tick_ms(2532);
    assert_eq!(f64_of(&root, PROP_UIELEMENT_OPACITY), 1.0);
    assert!(!root.is_animated(PropertyIndex(PROP_UIELEMENT_OPACITY)));
}

/// "Authored" sets Opacity 0.2. Its transition fades to 0.2 in 200 ms with a storyboard of its own
/// and sets no GeneratedDuration, as in the Fluent SplitView. "Animated" fades with
/// its own storyboard, and its transition has only a GeneratedDuration of 1 s.
fn named_storyboards_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("RootBorder", &root).expect("register");
    let fade = |ms| storyboard_of(&[double_animation_to("RootBorder", "Opacity", 0.2, ms)]);
    let group = VisualStateGroup::create();
    let authored = VisualState::create_named("Authored");
    VisualState::add_setter(&authored, &target_setter("RootBorder.Opacity", Value::F64(0.2))).expect("setter");
    let animated = VisualState::create_named("Animated");
    VisualState::set_storyboard(&animated, Some(&fade(0))).expect("Storyboard");
    for state in [&VisualState::create_named("Normal"), &authored, &animated] {
        VisualStateGroup::add_state(&group, state).expect("state");
    }
    let to_authored = VisualTransition::create_between(Some("Normal"), Some("Authored"));
    VisualTransition::set_storyboard(&to_authored, Some(&fade(200))).expect("Storyboard");
    let to_animated = VisualTransition::create_between(Some("Normal"), Some("Animated"));
    VisualTransition::set_generated_duration(&to_animated, Duration::TimeSpan(1000 * 10_000)).expect("duration");
    for transition in [&to_authored, &to_animated] {
        VisualStateGroup::add_transition(&group, transition).expect("transition");
    }
    VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
    root
}

/// The generator knows the properties of the storyboards from the first state change on. WinUI adds
/// both storyboards to the tree before it generates (VisualStateManagerActuator.cpp:88-122).
#[test]
fn the_first_transition_does_not_generate_over_its_own_storyboard() {
    let control = templated_control(named_storyboards_root);
    let root = root_of(&control);
    for round in 0..2u64 {
        let start = round * 5000;
        assert!(VisualStateManager::go_to_state(&control, "Normal", false));
        assert!(VisualStateManager::go_to_state(&control, "Authored", true));
        tick_ms(start);
        tick_ms(start + 100);
        let opacity = f64_of(&root, PROP_UIELEMENT_OPACITY);
        assert!((opacity - 0.6).abs() < 0.01, "round {round}: half of 200 ms, not a tenth of 1 s: {opacity}");
        tick_ms(start + 216);
        assert_eq!(f64_of(&root, PROP_UIELEMENT_OPACITY), 0.2, "round {round}: the end of the storyboard");
        tick_ms(start + 1000);
        tick_ms(start + 1016);
    }
}

#[test]
fn the_first_transition_generates_towards_the_storyboard_of_the_state() {
    let control = templated_control(named_storyboards_root);
    let root = root_of(&control);
    assert!(VisualStateManager::go_to_state(&control, "Normal", false));
    assert!(VisualStateManager::go_to_state(&control, "Animated", true));
    tick_ms(0);
    tick_ms(500);
    let opacity = f64_of(&root, PROP_UIELEMENT_OPACITY);
    assert!((opacity - 0.6).abs() < 0.01, "half of GeneratedDuration: {opacity}");
}

// ---- Theme animations in states -------------------------------------------------------------

/// A theme animation with its target names.
fn theme_animation(name: &str, target_names: &[(&str, &str)]) -> Strong<DependencyObject> {
    let animation = activate(&format!("Microsoft.UI.Xaml.Media.Animation.{name}ThemeAnimation"))
        .expect("activate");
    for (property, target) in target_names {
        let property = property_by_name(animation.type_index(), property).expect("a target name");
        animation.set_value(property, Value::Str((*target).into())).expect("set the target name");
    }
    animation
}

/// 1 to 0 on the hidden opacity in 167 ms.
fn fade_out(target: &str) -> Strong<DependencyObject> {
    theme_animation("FadeOut", &[("TargetName", target)])
}

fn layer_opacity(element: &DependencyObject) -> f64 {
    let property = theme_layer::opacity_property(element).expect("a number");
    match element.get_value(property) {
        Value::F64(value) => value,
        other => panic!("the hidden opacity is a number, not {other:?}"),
    }
}

/// "Normal" is empty and "Faded" has a storyboard of `children`.
fn group_with_storyboard(children: &[Strong<DependencyObject>]) -> Strong<DependencyObject> {
    let group = group_with_states(&["Normal", "Faded"]);
    let faded = VisualStateGroup::states(&group)[1].clone();
    VisualState::set_storyboard(&faded, Some(&storyboard_of(children))).expect("Storyboard");
    group
}

/// The default transition of `group`, which generates for `ms`.
fn add_transition(group: &Strong<DependencyObject>, ms: i64) -> Strong<DependencyObject> {
    let transition = VisualTransition::create();
    VisualTransition::set_generated_duration(&transition, Duration::TimeSpan(ms * 10_000)).expect("duration");
    VisualStateGroup::add_transition(group, &transition).expect("transition");
    transition
}

fn is_between(value: f64) -> bool {
    value > 0.01 && value < 0.99
}

/// Who plays and who only takes the end (VisualStateManagerActuator.cpp:117-126 and 389-416). The
/// begin of an app is in `theme_animations.rs`.
#[test]
fn a_state_plays_its_theme_animations_or_is_at_their_end() {
    for (what, use_transitions, has_transition, animations, plays) in [
        ("with transitions", true, false, true, true),
        ("without transitions", false, false, true, false),
        ("a transition that takes no time", true, true, true, false),
        ("a transition that is not asked for", false, true, true, false),
        ("animations off", true, false, false, false),
    ] {
        let group = group_with_storyboard(&[fade_out("root")]);
        if has_transition {
            add_transition(&group, 0);
        }
        let control = control_with_group(&group);
        let root = root_of(&control);
        ScrollBar::set_animations_enabled(animations);
        assert!(VisualStateManager::go_to_state(&control, "Faded", use_transitions));
        ScrollBar::set_animations_enabled(true);
        assert_eq!(layer_opacity(&root), if plays { 1.0 } else { 0.0 }, "{what}: at once");
        tick_ms(0);
        assert_eq!(layer_opacity(&root), if plays { 1.0 } else { 0.0 }, "{what}: first frame");
        tick_ms(100);
        let value = layer_opacity(&root);
        assert!(if plays { is_between(value) } else { value == 0.0 }, "{what}: {value} at 100 ms");
        tick_ms(400);
        assert_eq!(layer_opacity(&root), 0.0, "{what}: it holds");
        assert!(VisualStateManager::go_to_state(&control, "Normal", false));
        assert_eq!(layer_opacity(&root), 1.0, "{what}: at rest");
        assert!(!uno_anim::time_manager::has_active_timelines(), "{what}");
    }
}

/// The length of such a transition is known only when its children are there.
#[test]
fn the_storyboard_of_a_transition_plays_its_theme_animations() {
    let group = group_with_states(&["Normal", "Faded"]);
    let transition = VisualTransition::create_between(None, Some("Faded"));
    VisualTransition::set_storyboard(&transition, Some(&storyboard_of(&[fade_out("root")]))).expect("Storyboard");
    VisualStateGroup::add_transition(&group, &transition).expect("transition");
    let control = control_with_group(&group);
    let root = root_of(&control);
    listen(&group);
    for start in [0, 1000] {
        assert!(VisualStateManager::go_to_state(&control, "Normal", false));
        take_events();
        assert!(VisualStateManager::go_to_state(&control, "Faded", true));
        tick_ms(start);
        assert_eq!(layer_opacity(&root), 1.0);
        tick_ms(start + 100);
        assert!(is_between(layer_opacity(&root)));
        assert_eq!(take_events(), ["Changing Normal->Faded"]);
        tick_ms(start + 170);
        tick_ms(start + 186);
        assert_eq!(take_events(), ["Changed Normal->Faded"]);
        assert_eq!(layer_opacity(&root), 1.0, "the state itself says nothing about the layer");
    }
}

/// As the tab of a TabView: a theme animation and a plain animation, and 0.2 s between the states.
#[test]
fn a_timed_transition_takes_the_theme_animations_along() {
    let fade = double_animation_to("root", "Opacity", 0.25, 0);
    let group = group_with_storyboard(&[fade_out("root"), fade]);
    add_transition(&group, 200);
    let control = control_with_group(&group);
    let root = root_of(&control);
    let opacity = || f64_of(&root, PROP_UIELEMENT_OPACITY);
    listen(&group);
    assert!(VisualStateManager::go_to_state(&control, "Normal", false));
    take_events();
    take_records();
    set_strict(true);
    for start in [0, 2000] {
        assert!(VisualStateManager::go_to_state(&control, "Faded", true));
        let mut last = 1.0;
        for time in (0..=400).step_by(10) {
            tick_ms(start + time);
            let layer = layer_opacity(&root);
            assert!(layer <= last, "it plays once: {layer} after {last} at {time} ms");
            last = layer;
            match time {
                0 => assert_eq!((layer, opacity()), (1.0, 1.0)),
                100 => {
                    assert!(is_between(layer), "{layer}");
                    assert!((opacity() - 0.625).abs() < 0.01, "{}", opacity());
                    assert_eq!(take_events(), ["Changing Normal->Faded"]);
                }
                170.. => assert_eq!(layer, 0.0, "at {time} ms"),
                _ => {}
            }
        }
        assert_eq!(opacity(), 0.25);
        assert_eq!(take_events(), ["Changed Normal->Faded"]);

        // Back: only the plain value takes its time.
        assert!(VisualStateManager::go_to_state(&control, "Normal", true));
        assert_eq!(layer_opacity(&root), 1.0);
        tick_ms(start + 1000);
        assert_eq!((layer_opacity(&root), opacity()), (1.0, 0.25));
        tick_ms(start + 1100);
        assert_eq!(layer_opacity(&root), 1.0);
        assert!((opacity() - 0.625).abs() < 0.01, "{}", opacity());
        tick_ms(start + 1200);
        tick_ms(start + 1216);
        assert_eq!((layer_opacity(&root), opacity()), (1.0, 1.0));
        assert_eq!(take_events(), ["Changing Faded->Normal", "Changed Faded->Normal"]);
    }
    set_strict(false);
    assert!(take_records().is_empty());
}

extern "C" fn go_on_to_normal(_ctx: *mut c_void, _group: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(control) = CONTROL.with(|c| c.borrow_mut().take()) {
        assert!(VisualStateManager::go_to_state(&control, "Normal", true));
    }
}

/// T-14-14: a storyboard that cannot begin never completes, and the state waited for it.
#[test]
fn a_transition_whose_storyboard_cannot_begin_still_ends() {
    // Only the second one has a target, and a length, so the transition takes time.
    let failing = || {
        storyboard_of(&[theme_animation("FadeOut", &[]), double_animation_to("root", "Opacity", 0.5, 200)])
    };
    assert_eq!(Storyboard::begin(&failing()), Err(StoryboardError::NoTarget));
    for animations in [true, false] {
        // With `GeneratedDuration` a generated storyboard runs beside it.
        for generated in [0, 200] {
            let what = format!("{generated} ms generated, animations: {animations}");
            ScrollBar::set_animations_enabled(animations);
            let group = group_with_storyboard(&[double_animation_to("root", "Opacity", 0.25, 0)]);
            let faded = VisualStateGroup::states(&group)[1].clone();
            VisualState::add_setter(&faded, &target_setter("root.Tag", Value::Str("faded".into()))).expect("setter");
            let transition = VisualTransition::create_between(None, Some("Faded"));
            VisualTransition::set_storyboard(&transition, Some(&failing())).expect("Storyboard");
            VisualTransition::set_generated_duration(&transition, Duration::TimeSpan(generated * 10_000))
                .expect("duration");
            VisualStateGroup::add_transition(&group, &transition).expect("transition");
            let control = control_with_group(&group);
            let root = root_of(&control);
            let tag = || root.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG));
            listen(&group);
            for start in [0, 2000] {
                assert!(VisualStateManager::go_to_state(&control, "Normal", false));
                take_events();
                assert!(VisualStateManager::go_to_state(&control, "Faded", true));
                tick_ms(start);
                if generated != 0 && animations {
                    tick_ms(start + 100);
                    assert_eq!(take_events(), ["Changing Normal->Faded"], "{what}: the generated one runs");
                    assert_eq!(tag(), Value::Null, "{what}");
                }
                tick_ms(start + 200);
                tick_ms(start + 216);
                let mut events = take_events();
                if generated == 0 || !animations {
                    assert_eq!(events.remove(0), "Changing Normal->Faded", "{what}");
                }
                assert_eq!(events, ["Changed Normal->Faded"], "{what}: once");
                assert_eq!(tag(), Value::Str("faded".into()), "{what}: the setter");
                assert_eq!(f64_of(&root, PROP_UIELEMENT_OPACITY), 0.25, "{what}: the storyboard");
                tick_ms(start + 1000);
                assert_eq!(take_events(), [""; 0], "{what}");
            }

            // A handler of the change goes on to another state.
            assert!(VisualStateManager::go_to_state(&control, "Normal", false));
            CONTROL.with(|c| *c.borrow_mut() = Some(control.clone()));
            VisualStateGroup::add_current_state_changing(&group, go_on_to_normal, std::ptr::null_mut(), None);
            assert!(VisualStateManager::go_to_state(&control, "Faded", true));
            for time in [5000, 5200, 5216, 6000] {
                tick_ms(time);
            }
            let current = VisualStateGroup::current_state(&group).and_then(|state| VisualState::name(&state));
            assert_eq!(current.as_deref(), Some("Normal"), "{what}");
            assert_eq!(tag(), Value::Null, "{what}");
            take_events();
        }
    }
    ScrollBar::set_animations_enabled(true);
}

/// The app begins it itself later: that run is not the one of the transition.
#[test]
fn a_storyboard_that_could_not_begin_counts_once() {
    let fade = theme_animation("FadeOut", &[]);
    let own = storyboard_of(std::slice::from_ref(&fade));
    let group = group_with_states(&["Normal", "Faded"]);
    let transition = add_transition(&group, 400);
    VisualTransition::set_storyboard(&transition, Some(&own)).expect("Storyboard");
    let control = control_with_group(&group);
    listen(&group);
    assert!(VisualStateManager::go_to_state(&control, "Normal", false));
    take_events();
    assert!(VisualStateManager::go_to_state(&control, "Faded", true));
    Storyboard::set_target(&fade, &root_of(&control)).expect("Target");
    Storyboard::begin(&own).expect("it has a target now");
    for time in (0..=390).step_by(10) {
        tick_ms(time);
    }
    assert_ne!(Storyboard::get_current_state(&own), ClockState::Active, "its own 167 ms are over");
    assert_eq!(take_events(), ["Changing Normal->Faded"]);
    tick_ms(400);
    tick_ms(416);
    assert_eq!(take_events(), ["Changed Normal->Faded"]);
}

/// The storyboards of a transition go to their end at once (VisualStateManagerActuator.cpp:606-613).
#[test]
fn a_timed_transition_takes_no_time_when_animations_are_off() {
    let fade = || double_animation_to("root", "Opacity", 0.25, 200);
    let group = group_with_storyboard(&[fade_out("root"), fade()]);
    add_transition(&group, 200);
    let control = control_with_group(&group);
    let root = root_of(&control);
    listen(&group);
    assert!(VisualStateManager::go_to_state(&control, "Normal", false));
    take_events();
    ScrollBar::set_animations_enabled(false);
    assert!(VisualStateManager::go_to_state(&control, "Faded", true));
    let values = || (layer_opacity(&root), f64_of(&root, PROP_UIELEMENT_OPACITY));
    tick_ms(0);
    assert_eq!(values(), (0.0, 0.25));
    tick_ms(16);
    assert_eq!(take_events(), ["Changing Normal->Faded", "Changed Normal->Faded"]);
    assert_eq!(layer_opacity(&root), 0.0);
    tick_ms(300);
    assert_eq!(values(), (0.0, 0.25));
    assert!(VisualStateManager::go_to_state(&control, "Normal", true));
    tick_ms(316);
    assert_eq!(values(), (1.0, 1.0));
    tick_ms(332);
    assert_eq!(take_events(), ["Changing Faded->Normal", "Changed Faded->Normal"]);
    ScrollBar::set_animations_enabled(true);
}

/// A control uses such a storyboard as a timer, as ScrollViewer does for its bars.
#[test]
fn an_essential_storyboard_plays_when_animations_are_off() {
    let group = group_with_storyboard(&[fade_out("root")]);
    let faded = VisualStateGroup::states(&group)[1].clone();
    let storyboard = VisualState::storyboard(&faded).expect("Storyboard");
    let hold = VisualTransition::create_between(Some("Faded"), Some("Normal"));
    let opacity = storyboard_of(&[double_animation_to("root", "Opacity", 0.0, 200)]);
    VisualTransition::set_storyboard(&hold, Some(&opacity)).expect("Storyboard");
    VisualStateGroup::add_transition(&group, &hold).expect("transition");
    for storyboard in [&storyboard, &opacity] {
        assert!(!Storyboard::is_essential(storyboard));
        Storyboard::set_essential(storyboard, true);
    }
    let control = control_with_group(&group);
    let root = root_of(&control);
    listen(&group);
    ScrollBar::set_animations_enabled(false);
    assert!(VisualStateManager::go_to_state(&control, "Faded", true));
    tick_ms(0);
    tick_ms(100);
    assert!(is_between(layer_opacity(&root)));
    take_events();
    assert!(VisualStateManager::go_to_state(&control, "Normal", true));
    tick_ms(1000);
    tick_ms(1100);
    assert!((f64_of(&root, PROP_UIELEMENT_OPACITY) - 0.5).abs() < 0.01);
    assert_eq!(take_events(), ["Changing Faded->Normal"]);
    tick_ms(1200);
    tick_ms(1216);
    assert_eq!(take_events(), ["Changed Faded->Normal"]);
    ScrollBar::set_animations_enabled(true);
}

thread_local! {
    /// How often [`counted`] was asked: to play, for the end state only.
    static ASKED: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
}

/// Fades the hidden opacity of `root` to 0.5 and counts.
fn counted(
    timeline: &Strong<DependencyObject>,
    end_state_only: bool,
) -> Result<Strong<DependencyObject>, StoryboardError> {
    let (play, end) = ASKED.get();
    ASKED.set(if end_state_only { (play, end + 1) } else { (play + 1, end) });
    let target = uno_anim::resolve_target_object(timeline, None)?.ok_or(StoryboardError::NoTarget)?;
    let animation = double_animation_to("root", "Opacity", 0.5, if end_state_only { 0 } else { 100 });
    Storyboard::set_target(&animation, &target)?;
    let property = theme_layer::opacity_property(&target).expect("a number");
    Storyboard::set_target_property_index(&animation, property);
    Ok(storyboard_of(&[animation]))
}

/// A theme animation of the type `name` that asks [`counted`].
fn stub(name: &str) -> Strong<DependencyObject> {
    let animation = theme_animation(name, &[]);
    DynamicTimeline::install(&animation, counted);
    Storyboard::set_target_name(&animation, "root").expect("TargetName");
    animation
}

#[test]
fn a_transition_with_the_same_theme_animation_keeps_that_of_the_state_out() {
    for (of_transition, copies) in [("FadeOut", 0), ("PopOut", 1)] {
        let group = group_with_storyboard(&[stub("FadeOut")]);
        let transition = add_transition(&group, 200);
        VisualTransition::set_storyboard(&transition, Some(&storyboard_of(&[stub(of_transition)])))
            .expect("Storyboard");
        let control = control_with_group(&group);
        ASKED.set((0, 0));
        assert!(VisualStateManager::go_to_state(&control, "Faded", true));
        for time in (0..=300).step_by(20) {
            tick_ms(time);
        }
        assert_eq!(ASKED.get(), (1 + copies, 1), "{of_transition} in the transition");
        assert_eq!(layer_opacity(&root_of(&control)), 0.5);
    }
}

#[test]
fn a_theme_animation_of_an_unknown_part_costs_only_itself() {
    let split = |target: &str| {
        let names = [("OpenedTargetName", "root"), ("ContentTargetName", target)];
        theme_animation("SplitOpen", &names)
    };
    let attached = theme_animation("FadeOut", &[]);
    Storyboard::set_target_name(&attached, "Nowhere").expect("TargetName");
    for unknown in [fade_out("Nowhere"), split("Nowhere"), attached] {
        for duration in [0, 200] {
            let plain = double_animation_to("root", "Opacity", 0.25, 0);
            let children = [unknown.clone(), fade_out("root"), plain];
            let group = group_with_storyboard(&children);
            if duration != 0 {
                add_transition(&group, duration);
            }
            let control = control_with_group(&group);
            let root = root_of(&control);
            take_records();
            set_strict(true);
            assert!(VisualStateManager::go_to_state(&control, "Faded", true));
            for time in (0..=400).step_by(20) {
                tick_ms(time);
            }
            set_strict(false);
            let records = take_records();
            assert_eq!(records.len(), 1, "{records:?}");
            assert_eq!(records[0].kind, DiagnosticKind::StoryboardTargetUnresolved);
            assert_eq!(records[0].key_or_path, "Nowhere");
            assert_eq!((layer_opacity(&root), f64_of(&root, PROP_UIELEMENT_OPACITY)), (0.0, 0.25));
            // Free for the next group.
            assert!(unknown.parent().is_none());
            assert!(VisualStateManager::go_to_state(&control, "Normal", false));
        }
    }
}

/// `<Border x:Name="root"><Border x:Name="Deferred" x:Load="False"/></Border>`
fn deferred_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = named_root(cx);
    let stub = uno_element::element_stub::ElementStub::create_with_builder(TemplateFactory::new(|cx| {
        let owner = cx.templated_parent().expect("a control");
        TemplateNamescope::new(owner).unregister_name("Deferred");
        let part = Border::create();
        cx.register_name("Deferred", &part).expect("register Deferred");
        part
    }));
    cx.register_name("Deferred", &stub).expect("register the stub");
    root.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(stub)).expect("Child");
    root
}

#[test]
fn a_theme_animation_makes_its_deferred_target() {
    for duration in [0, 200] {
        let group = group_with_storyboard(&[fade_out("Deferred")]);
        if duration != 0 {
            add_transition(&group, duration);
        }
        let control = templated_control(deferred_root);
        let root = root_of(&control);
        VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
        assert!(VisualStateManager::go_to_state(&control, "Faded", true));
        let Value::Object(part) = root.get_value(PropertyIndex(PROP_BORDER_CHILD)) else {
            panic!("the root has a child");
        };
        assert!(!uno_element::element_stub::ElementStub::is_element_stub(&part));
        for time in (0..=400).step_by(20) {
            tick_ms(time);
        }
        assert_eq!(layer_opacity(&part), 0.0, "{duration} ms");
    }
}

/// `PointerUpThemeAnimation` looks at the scale that the last state gave the layer, so its timelines
/// are made while that state still holds.
#[test]
fn a_released_part_comes_back_from_its_scale() {
    for duration in [0, 400] {
        let group = group_with_storyboard(&[theme_animation("PointerDown", &[("TargetName", "root")])]);
        let normal = VisualStateGroup::states(&group)[0].clone();
        let up = theme_animation("PointerUp", &[("TargetName", "root")]);
        VisualState::set_storyboard(&normal, Some(&storyboard_of(&[up]))).expect("Storyboard");
        if duration != 0 {
            add_transition(&group, duration);
        }
        let control = control_with_group(&group);
        let root = root_of(&control);
        let scale = || f64_of(&theme_layer::transform(&root), PROP_COMPOSITETRANSFORM_SCALEX);
        assert!(VisualStateManager::go_to_state(&control, "Faded", false));
        tick_ms(0);
        assert_eq!(scale() as f32, 0.97);
        assert!(VisualStateManager::go_to_state(&control, "Normal", true));
        // 150 ms of waiting, then 200 ms on the way back.
        tick_ms(1000);
        assert_eq!(scale() as f32, 0.97, "{duration} ms");
        tick_ms(1250);
        assert!(scale() > 0.971 && scale() < 0.999, "{duration} ms: {}", scale());
        tick_ms(1350);
        assert_eq!(scale(), 1.0, "{duration} ms");
        tick_ms(1450);
        assert_eq!(scale(), 1.0, "{duration} ms");
    }
}

// ---- State triggers -------------------------------------------------------------------------

fn window(width: f32, height: f32) -> SizeF {
    SizeF { width, height }
}

fn state_with_trigger(name: Option<&str>, trigger: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let state = name.map_or_else(VisualState::create, VisualState::create_named);
    VisualState::add_state_trigger(&state, trigger);
    state
}

fn adaptive(width: Option<f64>, height: Option<f64>) -> Strong<DependencyObject> {
    let trigger = AdaptiveTrigger::create();
    if let Some(width) = width {
        AdaptiveTrigger::set_min_window_width(&trigger, width).expect("MinWindowWidth");
    }
    if let Some(height) = height {
        AdaptiveTrigger::set_min_window_height(&trigger, height).expect("MinWindowHeight");
    }
    trigger
}

/// A templated control whose template root carries `groups`, entered into a live tree of size
/// `size` (Uno's `border.ForceLoaded()` + `Window.SetWindowSize`). Adapted: WinUI initialises
/// state triggers for a control's template-root groups (`InitializeStateTriggers` takes a
/// Control), so Uno's bare-Border hosts become a control's template root.
fn live_host(size: SizeF, groups: &[Strong<DependencyObject>]) -> (TestRoot, Strong<DependencyObject>) {
    let control = templated_control(named_root);
    VisualStateManager::set_visual_state_groups(&root_of(&control), groups).expect("groups");
    let test_root = TestRoot::new(size, 1.0);
    test_root.set_content(&control);
    (test_root, control)
}

fn current_is(group: &DependencyObject, expected: Option<&Strong<DependencyObject>>) -> bool {
    match (VisualStateGroup::current_state(group), expected) {
        (Some(current), Some(expected)) => current.ptr_eq(expected),
        (None, None) => true,
        _ => false,
    }
}

// Given_AdaptiveTrigger (uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_AdaptiveTrigger.cs).

#[test]
fn when_single_active_state() {
    let state = state_with_trigger(Some("activeState"), &adaptive(Some(10.0), Some(10.0)));
    let group = VisualStateGroup::create();
    VisualStateGroup::add_state(&group, &state).expect("state");
    let (test_root, _control) = live_host(window(100.0, 100.0), std::slice::from_ref(&group));
    assert!(current_is(&group, Some(&state)));

    test_root.content_root().set_size(window(1.0, 1.0));
    assert!(current_is(&group, None));
}

#[test]
fn when_single_active_state_exact_value() {
    let state = state_with_trigger(Some("activeState"), &adaptive(Some(100.0), Some(100.0)));
    let group = VisualStateGroup::create();
    VisualStateGroup::add_state(&group, &state).expect("state");
    let (_root, _control) = live_host(window(100.0, 100.0), std::slice::from_ref(&group));
    assert!(current_is(&group, Some(&state)));
}

#[test]
fn when_single_inactive_state() {
    let state = state_with_trigger(Some("activeState"), &adaptive(Some(10.0), Some(10.0)));
    let group = VisualStateGroup::create();
    VisualStateGroup::add_state(&group, &state).expect("state");
    let (test_root, _control) = live_host(window(5.0, 5.0), std::slice::from_ref(&group));
    assert!(current_is(&group, None));

    test_root.content_root().set_size(window(15.0, 15.0));
    assert!(current_is(&group, Some(&state)));
}

#[test]
fn when_single_active_state_default_value() {
    let state = state_with_trigger(Some("activeState"), &adaptive(Some(0.0), None));
    let group = VisualStateGroup::create();
    VisualStateGroup::add_state(&group, &state).expect("state");
    let (_root, _control) = live_host(window(100.0, 100.0), std::slice::from_ref(&group));
    assert!(current_is(&group, Some(&state)));
}

#[test]
fn when_single_with_two_constraints_failing_width() {
    let state = state_with_trigger(Some("activeState"), &adaptive(Some(101.0), Some(42.0)));
    let group = VisualStateGroup::create();
    VisualStateGroup::add_state(&group, &state).expect("state");
    let (_root, _control) = live_host(window(100.0, 100.0), std::slice::from_ref(&group));
    assert!(current_is(&group, None));
}

#[test]
fn when_single_with_two_constraints_failing_height() {
    let state = state_with_trigger(Some("activeState"), &adaptive(Some(42.0), Some(101.0)));
    let group = VisualStateGroup::create();
    VisualStateGroup::add_state(&group, &state).expect("state");
    let (_root, _control) = live_host(window(100.0, 100.0), std::slice::from_ref(&group));
    assert!(current_is(&group, None));
}

#[test]
fn when_single_no_constraints() {
    let state = state_with_trigger(Some("activeState"), &adaptive(Some(0.0), Some(0.0)));
    let group = VisualStateGroup::create();
    VisualStateGroup::add_state(&group, &state).expect("state");
    let (_root, _control) = live_host(window(100.0, 100.0), std::slice::from_ref(&group));
    assert!(current_is(&group, Some(&state)));
}

#[test]
fn when_multiple_adaptive_triggers() {
    // (expected index, window, "{w,h}|{w,h}") DataRows.
    let rows: [(usize, &str); 7] = [
        // When the widths differ, the widest wins.
        (1, "{10,10}|{20,0}"),
        (1, "{10,10}|{20,20}"),
        // When the widths are the same and the heights differ, the tallest wins.
        (0, "{10,10}|{10,0}"),
        (1, "{10,10}|{10,20}"),
        // When widths and heights are all the same, the first in declaration order wins.
        (0, "{10,}|{10,}"),
        (0, "{,10}|{,10}"),
        (0, "{10,10}|{10,10}"),
    ];
    for (expected, context) in rows {
        let group = VisualStateGroup::create();
        let mut states = Vec::new();
        for item in context.split('|') {
            let mut args = item.trim_matches(['{', '}']).split(',');
            let parse = |arg: Option<&str>| arg.filter(|a| !a.is_empty()).map(|a| a.parse::<f64>().unwrap());
            let width = parse(args.next());
            let height = parse(args.next());
            let state = state_with_trigger(None, &adaptive(width, height));
            VisualStateGroup::add_state(&group, &state).expect("state");
            states.push(state);
        }
        let (_root, _control) = live_host(window(100.0, 100.0), std::slice::from_ref(&group));
        assert!(current_is(&group, Some(&states[expected])), "row {context}");
    }
}

#[test]
fn adaptive_trigger_minimums_start_unset_and_never_qualify_unset() {
    let trigger = AdaptiveTrigger::create();
    assert_eq!(AdaptiveTrigger::min_window_width(&trigger), -1.0);
    assert_eq!(AdaptiveTrigger::min_window_height(&trigger), -1.0);
    // An AdaptiveTrigger with no attribute is an empty MultiQualifier: never qualified.
    let state = state_with_trigger(Some("Never"), &trigger);
    let group = VisualStateGroup::create();
    VisualStateGroup::add_state(&group, &state).expect("state");
    let (_root, _control) = live_host(window(100.0, 100.0), std::slice::from_ref(&group));
    assert!(current_is(&group, None));
}

#[test]
fn adaptive_trigger_reevaluates_on_minimum_change_without_ping_pong() {
    let narrow = state_with_trigger(Some("Narrow"), &adaptive(Some(0.0), None));
    let wide_trigger = adaptive(Some(500.0), None);
    let wide = state_with_trigger(Some("Wide"), &wide_trigger);
    let group = VisualStateGroup::create();
    VisualStateGroup::add_state(&group, &narrow).expect("state");
    VisualStateGroup::add_state(&group, &wide).expect("state");
    listen(&group);
    let (test_root, _control) = live_host(window(300.0, 100.0), std::slice::from_ref(&group));
    assert!(current_is(&group, Some(&narrow)));
    take_events();

    AdaptiveTrigger::set_min_window_width(&wide_trigger, 200.0).expect("MinWindowWidth");
    assert!(current_is(&group, Some(&wide)));
    assert_eq!(take_events(), vec!["Changing Narrow->Wide", "Changed Narrow->Wide"]);

    // Same-size and same-selection re-evaluations are no-ops (T-04-31).
    test_root.content_root().set_size(window(301.0, 100.0));
    test_root.content_root().set_size(window(302.0, 100.0));
    assert!(take_events().is_empty());
}

#[test]
fn state_trigger_is_active_selects_state_on_enter_and_outranks_adaptive_triggers() {
    let state_trigger = StateTrigger::create(false);
    assert!(!StateTrigger::is_active(&state_trigger));
    let adaptive_state = state_with_trigger(Some("Adaptive"), &adaptive(Some(0.0), None));
    let triggered = state_with_trigger(Some("Triggered"), &state_trigger);
    let group = VisualStateGroup::create();
    VisualStateGroup::add_state(&group, &adaptive_state).expect("state");
    VisualStateGroup::add_state(&group, &triggered).expect("state");
    let (_root, _control) = live_host(window(100.0, 100.0), std::slice::from_ref(&group));
    assert!(current_is(&group, Some(&adaptive_state)), "initial evaluation on enter");

    StateTrigger::set_is_active(&state_trigger, true).expect("IsActive");
    assert!(StateTrigger::is_active(&state_trigger));
    assert!(current_is(&group, Some(&triggered)), "the extensible qualifier wins");
    StateTrigger::set_is_active(&state_trigger, false).expect("IsActive");
    assert!(current_is(&group, Some(&adaptive_state)));
}

// Given_VisualStateManager.UnitTests trigger rows (adapted: the groups live on the template
// root, the setters target it as "control", and Uno's CustomStateTrigger subclass of the sealed
// StateTrigger is a plain StateTrigger).

#[test]
fn when_using_state_trigger() {
    let trigger1 = StateTrigger::create(true);
    let trigger2 = StateTrigger::create(false);
    let control = templated_control(tag_root);
    let root = root_of(&control);
    let tag = PropertyIndex(PROP_FRAMEWORKELEMENT_TAG);
    root.clear_value(tag).expect("no initial tag");
    let state1 = state_with_trigger(Some("state1"), &trigger1);
    VisualState::add_setter(&state1, &target_setter("control.Tag", Value::I32(1))).expect("setter");
    let state2 = state_with_trigger(Some("state2"), &trigger2);
    VisualState::add_setter(&state2, &target_setter("control.Tag", Value::I32(2))).expect("setter");
    let group = VisualStateGroup::create();
    VisualStateGroup::add_state(&group, &state1).expect("state1");
    VisualStateGroup::add_state(&group, &state2).expect("state2");
    VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
    let test_root = TestRoot::new(window(100.0, 100.0), 1.0);
    test_root.set_content(&control);

    StateTrigger::set_is_active(&trigger1, true).expect("Set");
    assert_eq!(root.get_value(tag), Value::I32(1));
    StateTrigger::set_is_active(&trigger2, true).expect("Set");
    assert_eq!(root.get_value(tag), Value::I32(1), "the first declared active state wins");
    StateTrigger::set_is_active(&trigger1, false).expect("Unset");
    assert_eq!(root.get_value(tag), Value::I32(2));
    StateTrigger::set_is_active(&trigger2, false).expect("Unset");
    assert_eq!(root.get_value(tag), Value::Null, "no active trigger: back to no state");
}

thread_local! {
    static COMPLETED: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn count_completed(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let id = ctx as usize as u32;
    COMPLETED.with(|completed| completed.borrow_mut().push(id));
}

fn completed_count(id: u32) -> usize {
    COMPLETED.with(|completed| completed.borrow().iter().filter(|&&c| c == id).count())
}

#[test]
fn when_using_state_trigger_and_storyboard() {
    let trigger1 = StateTrigger::create(true);
    let trigger2 = StateTrigger::create(false);
    let storyboard1 = Storyboard::create();
    let storyboard2 = Storyboard::create();
    uno_anim::register_completed_callback(&storyboard1, count_completed, std::ptr::without_provenance_mut(1), None);
    uno_anim::register_completed_callback(&storyboard2, count_completed, std::ptr::without_provenance_mut(2), None);
    let state1 = state_with_trigger(Some("state1"), &trigger1);
    VisualState::set_storyboard(&state1, Some(&storyboard1)).expect("Storyboard");
    let state2 = state_with_trigger(Some("state2"), &trigger2);
    VisualState::set_storyboard(&state2, Some(&storyboard2)).expect("Storyboard");
    let group = VisualStateGroup::create();
    VisualStateGroup::add_state(&group, &state1).expect("state1");
    VisualStateGroup::add_state(&group, &state2).expect("state2");
    let control = templated_control(named_root);
    VisualStateManager::set_visual_state_groups(&root_of(&control), &[group]).expect("groups");
    assert_eq!((completed_count(1), completed_count(2)), (0, 0));

    let test_root = TestRoot::new(window(100.0, 100.0), 1.0);
    test_root.set_content(&control);
    tick_ms(0);
    tick_ms(16);
    StateTrigger::set_is_active(&trigger1, true).expect("Set");
    tick_ms(32);
    assert_eq!((completed_count(1), completed_count(2)), (1, 0));

    StateTrigger::set_is_active(&trigger2, true).expect("Set");
    tick_ms(48);
    // Documented precedence: state2 is set only after trigger1 is unset.
    assert_eq!((completed_count(1), completed_count(2)), (1, 0));

    StateTrigger::set_is_active(&trigger1, false).expect("Unset");
    tick_ms(64);
    assert_eq!((completed_count(1), completed_count(2)), (1, 1));

    StateTrigger::set_is_active(&trigger2, false).expect("Unset");
    tick_ms(80);
    assert_eq!((completed_count(1), completed_count(2)), (1, 1));
}

// ---- Release (261223-l6c) -----------------------------------------------------------------

/// The event arguments hold the control, and live for one raise only (`CVisualStateGroup::
/// OnBeginTransitionToState`/`OnCompleteTransitionToState`, VisualStateGroup.cpp:129-175): a
/// control that changed state is freed like one that did not.
#[test]
fn a_control_is_released_after_a_state_change() {
    for states in [&[][..], &["Normal"], &["Normal", "PointerOver", "Normal"]] {
        let control = templated_control(common_states_root);
        for state in states {
            assert!(VisualStateManager::go_to_state(&control, state, false));
        }
        let weak = control.downgrade();
        drop(control);
        assert!(weak.upgrade().is_none(), "kept after {states:?}");
    }
}

extern "C" fn go_to_pressed_from_pointer_over(_ctx: *mut c_void, group: &DependencyObject, _args: &mut RoutedEventArgs) {
    let change = VisualStateGroup::last_change(group).expect("args");
    if state_name(change.new_state.as_ref()) == "PointerOver"
        && let Some(control) = CONTROL.with(|c| c.borrow().clone())
    {
        assert!(VisualStateManager::go_to_state(&control, "Pressed", false));
    }
}

/// A handler that changes the state raises a nested event; the handlers after it still read the
/// arguments of their own event. After the raise there are none.
#[test]
fn nested_state_changes_keep_each_events_own_arguments() {
    let control = templated_control(|cx| {
        let root = common_states_root(cx);
        let group = VisualStateManager::visual_state_groups(&root).remove(0);
        VisualStateGroup::add_state(&group, &VisualState::create_named("Pressed")).expect("Pressed");
        root
    });
    let group = first_group(&control);
    assert!(VisualStateManager::go_to_state(&control, "Normal", false));
    CONTROL.with(|c| *c.borrow_mut() = Some(control.clone()));
    VisualStateGroup::add_current_state_changed(&group, go_to_pressed_from_pointer_over, std::ptr::null_mut(), None);
    VisualStateGroup::add_current_state_changed(&group, on_changed, std::ptr::null_mut(), None);
    take_events();

    assert!(VisualStateManager::go_to_state(&control, "PointerOver", false));
    CONTROL.with(|c| *c.borrow_mut() = None);
    assert_eq!(take_events(), vec!["Changed PointerOver->Pressed", "Changed Normal->PointerOver"]);
    assert!(VisualStateGroup::last_change(&group).is_none(), "no event is being raised");
}

/// `<VisualState x:Name="Spinning"/>` with an opacity animation on the root that never ends.
fn spinning_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("RootBorder", &root).expect("register RootBorder");
    let storyboard = opacity_animation("RootBorder", 0.0, 1.0, 1000);
    storyboard
        .set_value(
            PropertyIndex(PROP_TIMELINE_REPEATBEHAVIOR),
            Value::Struct(StructValue::RepeatBehavior(RepeatBehavior::Forever)),
        )
        .expect("RepeatBehavior");
    let state = VisualState::create_named("Spinning");
    VisualState::set_storyboard(&state, Some(&storyboard)).expect("Storyboard");
    let group = VisualStateGroup::create();
    VisualStateGroup::add_state(&group, &state).expect("state");
    VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
    root
}

/// An endless state storyboard is suspended while its control is off the tree
/// (tracking/deviations/261223-iv2-off-tree-endless-storyboards.md), and leaves the time manager
/// once the control is released (timemgr.cpp:350-357 drops a timeline nothing else references).
#[test]
fn an_endless_state_storyboard_leaves_with_its_control() {
    use uno_element::{Grid, Panel, UIElementCollection};

    let control = templated_control(spinning_root);
    let panel = Grid::create();
    support::append_child(&panel, &control);
    let test_root = TestRoot::new(window(100.0, 100.0), 1.0);
    test_root.set_content(&panel);
    test_root.layout().expect("layout");
    assert!(VisualStateManager::go_to_state(&control, "Spinning", false));
    let opacity = |control: &DependencyObject| f64_of(&root_of(control), PROP_UIELEMENT_OPACITY);
    tick_ms(0);
    tick_ms(250);
    assert!((opacity(&control) - 0.25).abs() < 1e-3, "it animates on the tree");

    // Removed but held: it stays in the time manager and follows the host time on its return.
    let children = Panel::children(&panel).expect("Children");
    let remove = || assert!(UIElementCollection::remove(&children, &Value::Object(control.clone())));
    remove();
    tick_ms(500);
    tick_ms(600);
    assert!(uno_anim::time_manager::has_active_timelines(), "the app still holds the control");
    support::append_child(&panel, &control);
    test_root.layout().expect("layout");
    tick_ms(750);
    assert!((opacity(&control) - 0.75).abs() < 1e-3, "it animates again");

    remove();
    let weak = control.downgrade();
    drop(control);
    test_root.layout().expect("layout");
    test_root.pump();
    assert!(weak.upgrade().is_none(), "released");
    tick_ms(800);
    assert!(!uno_anim::time_manager::has_active_timelines(), "its storyboard is gone");
}
