//! Criterion 4 in full (TMPL-04, ANIM-03, RES-02, D-06): a `GoToState` sequence over a fully
//! templated control — a ControlTemplate with a named Border part, visual states whose setters
//! target `Part.Background` via ThemeResource values, a `VisualTransition` carrying a
//! FadeIn-style theme animation (04-09) plus a generated storyboard, and an
//! `EntranceThemeTransition` on the control root (04-12). A missing part or state degrades
//! permissively at runtime and records exactly one diagnostic in strict mode.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/vsm/CVisualStateManager2.cpp
//!   winui@14364e6c src/dxaml/xcp/components/vsm/VisualStateManagerActuator.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml (PointerUp/PointerDown theme-animation usage)
//! Scenario ported from uno@2644c82a6f
//! src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ThemeResource.cs
//! `When_ThemeResource_In_Visual_States_Setter_Theme_Changed` and its page
//! `Controls/ThemeResource_In_Visual_States_Page.xaml.cs` (translated to a code-built template,
//! D-12; the inventory is cited from uno-styling and the page has no unit-test rows).

mod support;

use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::Arc;

use support::strict::{strict_clean, strict_records};
use support::TestRoot;

use uno_base::Strong;
use uno_element::theme_generator::{TAS_FADEIN, TA_FADEIN_SHOWN, ThemeGenerator};
use uno_element::{
    Border, ContentControl, Control, ControlTemplate, EntranceThemeTransition, Grid,
    TemplateContext, TemplateFactory, TransitionCollection, VisualState, VisualStateGroup,
    VisualStateManager, VisualTransition, is_transitioning, theme_layer,
};
use uno_anim::{ClockState, Storyboard};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_SOLIDCOLORBRUSH_COLOR, PROP_UIELEMENT_OPACITY,
    PROP_UIELEMENT_TRANSITIONS, TYPE_CONTENTCONTROL,
};
use uno_element::FrameworkElement;
use uno_props::diagnostics::{DiagnosticKind, take_records};
use uno_props::events::{RoutedEventHandlerFn, add_handler_record};
use uno_props::theming;
use uno_props::{
    DependencyObject, RoutedEventArgs, SolidColorBrush, StructValue, Theme, Value,
};
use uno_styling::framework_theming::{
    self, FixedSystemSettings, install_system_settings, notify_system_settings_changed,
};
use uno_styling::{ResourceDictionary, ResourceScope, Setter, theme_resource_value};
use uno_types::{Color, Duration, SizeF};

const STATE_LIGHT: Color = Color {
    a: 0xFF,
    r: 0x00,
    g: 0x80,
    b: 0x00,
};
const STATE_DARK: Color = Color {
    a: 0xFF,
    r: 0x00,
    g: 0x00,
    b: 0x80,
};
const BASE_BRUSH: Color = Color {
    a: 0xFF,
    r: 0x80,
    g: 0x80,
    b: 0x80,
};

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

fn provider(theme: Theme) -> Arc<dyn framework_theming::SystemSettingsProvider> {
    Arc::new(match theme {
        Theme::Dark => FixedSystemSettings::dark(),
        _ => FixedSystemSettings::light(),
    })
}

fn install_theme(theme: Theme) {
    install_system_settings(provider(theme));
}

fn color_value(color: Color) -> Value {
    Value::Struct(StructValue::Color(color))
}

fn solid_brush(color: Color) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    brush
        .set_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), color_value(color))
        .expect("brush Color");
    brush
}

fn themed_state_dictionary() -> Strong<DependencyObject> {
    let dictionary = ResourceDictionary::create();
    let light_dictionary = ResourceDictionary::create();
    let dark_dictionary = ResourceDictionary::create();
    for (theme_dictionary, color) in [(&light_dictionary, STATE_LIGHT), (&dark_dictionary, STATE_DARK)]
    {
        ResourceDictionary::insert(
            theme_dictionary,
            "StateBrush".into(),
            Value::Object(solid_brush(color)),
        );
    }
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", light_dictionary).unwrap();
    ResourceDictionary::add_theme_dictionary(&dictionary, "Dark", dark_dictionary).unwrap();
    dictionary
}

fn target_setter(target: &str, value: Value) -> Strong<DependencyObject> {
    let setter = Setter::create();
    Setter::set_target(&setter, Some(Value::Str(target.into()))).expect("Target");
    Setter::set_value(&setter, value).expect("Value");
    setter
}

/// The sample control's template:
/// ```xaml
/// <Grid x:Name="RootBorder">
///   <Grid.Transitions><EntranceThemeTransition/></Grid.Transitions>
///   <VisualStateManager.VisualStateGroups>
///     <VisualStateGroup x:Name="CommonStates">
///       <VisualState x:Name="Normal"/>
///       <VisualState x:Name="Active">
///         <VisualState.Setters>
///           <Setter Target="PART_Border.Background" Value="{ThemeResource StateBrush}"/>
///           <Setter Target="PART_Border.Opacity" Value="0.6"/>
///         </VisualState.Setters>
///       </VisualState>
///       <VisualStateGroup.Transitions>
///         <VisualTransition From="Normal" To="Active" GeneratedDuration="0:0:0.2">
///           <VisualTransition.Storyboard><!-- FadeIn theme animation (04-09) on PART_Fade --></...>
///         </VisualTransition>
///       </VisualStateGroup.Transitions>
///     </VisualStateGroup>
///   </VisualStateManager.VisualStateGroups>
///   <Border x:Name="PART_Border"/>
///   <Border x:Name="PART_Fade" Opacity="0"/>
/// </Grid>
/// ```
fn state_change_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    cx.register_name("RootBorder", &root).expect("RootBorder");
    let entrance = EntranceThemeTransition::create();
    let transitions = TransitionCollection::create();
    TransitionCollection::add(&transitions, &entrance).expect("EntranceThemeTransition");
    root.set_value(
        PropertyIndex(PROP_UIELEMENT_TRANSITIONS),
        Value::Object(transitions),
    )
    .expect("RootBorder.Transitions");

    let part = Border::create();
    cx.register_name("PART_Border", &part).expect("PART_Border");
    part.set_value(
        PropertyIndex(PROP_BORDER_BACKGROUND),
        Value::Object(solid_brush(BASE_BRUSH)),
    )
    .expect("PART_Border.Background base value");

    let fade = Border::create();
    cx.register_name("PART_Fade", &fade).expect("PART_Fade");
    fade.set_value(layer_opacity_property(&fade), Value::F64(0.0))
        .expect("base value of the hidden opacity of PART_Fade");

    support::append_child(&root, &part);
    support::append_child(&root, &fade);

    let group = VisualStateGroup::create_named("CommonStates");
    let normal = VisualState::create_named("Normal");
    let active = VisualState::create_named("Active");
    VisualState::add_setter(
        &active,
        &target_setter(
            "PART_Border.Background",
            theme_resource_value("StateBrush"),
        ),
    )
    .expect("Background setter");
    VisualState::add_setter(
        &active,
        &target_setter("PART_Border.Opacity", Value::F64(0.6)),
    )
    .expect("Opacity setter");
    VisualStateGroup::add_state(&group, &normal).expect("Normal");
    VisualStateGroup::add_state(&group, &active).expect("Active");

    // The transition carries a FadeIn-style theme-generated storyboard (04-09) plus a
    // GeneratedDuration so the dynamic generator builds a storyboard for the Opacity setter.
    let fade_storyboard = Storyboard::create();
    ThemeGenerator::add_timelines_for_theme_animation(
        TAS_FADEIN,
        TA_FADEIN_SHOWN,
        None,
        Some(&fade),
        false,
        (0.0, 0.0),
        (0.0, 0.0),
        &fade_storyboard,
    );
    let transition = VisualTransition::create_between(Some("Normal"), Some("Active"));
    VisualTransition::set_storyboard(&transition, Some(&fade_storyboard)).expect("Storyboard");
    VisualTransition::set_generated_duration(
        &transition,
        Duration::TimeSpan(200 * 10_000),
    )
    .expect("GeneratedDuration");
    VisualStateGroup::add_transition(&group, &transition).expect("transition");

    VisualStateManager::set_visual_state_groups(&root, &[group]).expect("VisualStateGroups");
    root
}

struct StateFixture {
    root: TestRoot,
    control: Strong<DependencyObject>,
    root_border: Strong<DependencyObject>,
    part: Strong<DependencyObject>,
    fade: Strong<DependencyObject>,
    group: Strong<DependencyObject>,
}

fn fixture() -> StateFixture {
    let control = ContentControl::create();
    let template = ControlTemplate::create_with_scope(
        Some(TypeIndex(TYPE_CONTENTCONTROL)),
        TemplateFactory::new(state_change_template),
        ResourceScope::from_dictionary(themed_state_dictionary()),
    );
    Control::set_template(&control, Some(&template)).expect("Template");
    let root = TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    root.set_content(&control);
    root.layout().expect("layout");
    let root_border = Control::template_root(&control).expect("template root");
    let part = Control::get_template_child(&control, "PART_Border").expect("PART_Border");
    let fade = Control::get_template_child(&control, "PART_Fade").expect("PART_Fade");
    let group = VisualStateManager::visual_state_groups(&root_border)
        .into_iter()
        .next()
        .expect("CommonStates");
    StateFixture {
        root,
        control,
        root_border,
        part,
        fade,
        group,
    }
}

fn tick_ms(ms: u64) {
    uno_anim::time_manager::tick(ms * 1_000_000);
}

fn brush_color(brush: &DependencyObject) -> Color {
    match brush.get_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR)) {
        Value::Struct(StructValue::Color(color)) => color,
        other => panic!("brush Color is not a Color: {other:?}"),
    }
}

fn background_color(element: &DependencyObject) -> Color {
    match element.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)) {
        Value::Object(brush) => brush_color(&brush),
        other => panic!("Background is not a brush: {other:?}"),
    }
}

fn opacity(element: &DependencyObject) -> f64 {
    match element.get_value(PropertyIndex(PROP_UIELEMENT_OPACITY)) {
        Value::F64(value) => value,
        other => panic!("Opacity is not a double: {other:?}"),
    }
}

/// The hidden opacity that the theme generators animate.
fn layer_opacity_property(element: &DependencyObject) -> PropertyIndex {
    theme_layer::opacity_property(element).expect("a number for the hidden opacity")
}

fn layer_opacity(element: &DependencyObject) -> f64 {
    match element.get_value(layer_opacity_property(element)) {
        Value::F64(value) => value,
        other => panic!("the hidden opacity is not a double: {other:?}"),
    }
}

fn current_state_name(group: &DependencyObject) -> Option<String> {
    VisualStateGroup::current_state(group).and_then(|state| VisualState::name(&state))
}

/// Criterion 4: `GoToState(..., true)` over the fully templated control starts the transition
/// storyboard (the 04-09 FadeIn theme timeline) and the generated storyboard, raises Changing
/// immediately and Changed only once the transition completes, then applies the destination
/// setters at animation precedence. `use_transitions = false` snaps immediately; returning to
/// the first state clears the second state's setters. The EntranceThemeTransition on the
/// control root ran from the layout pass when the template entered the live tree.
#[test]
fn transition_storyboard_runs_and_setters_apply_at_animation_precedence() {
    strict_clean(|| {
        install_theme(Theme::Light);
        let fx = fixture();

        // The template root entered the live tree on layout and the EntranceThemeTransition
        // started from the layout pass.
        assert!(is_transitioning(&fx.root_border), "entrance transition started on layout");
        assert_eq!(layer_opacity(&fx.root_border), 0.0, "entrance starts transparent");
        tick_ms(0);
        tick_ms(300);
        assert!(!is_transitioning(&fx.root_border), "entrance transition completed");
        assert!((layer_opacity(&fx.root_border) - 1.0).abs() < 0.001);

        // Establish the Normal state first.
        assert!(VisualStateManager::go_to_state(&fx.control, "Normal", false));
        assert_eq!(current_state_name(&fx.group).as_deref(), Some("Normal"));
        listen(&fx.group);
        take_events();

        // use_transitions = true: the transition storyboards run first; Changing is immediate,
        // Changed waits for them to complete.
        assert!(VisualStateManager::go_to_state(&fx.control, "Active", true));
        assert_eq!(
            take_events(),
            vec!["Changing Normal->Active"],
            "Changing fires before the transition completes"
        );
        assert_eq!(
            layer_opacity(&fx.fade),
            0.0,
            "the FadeIn transition storyboard's first frame is applied synchronously"
        );
        assert!(!fx.part.is_animated(PropertyIndex(PROP_BORDER_BACKGROUND)),
            "the destination setter waits for the transition");
        tick_ms(316); // anchors the storyboards
        tick_ms(416); // 100 ms in
        let mid_fade = layer_opacity(&fx.fade);
        assert!(
            mid_fade > 0.2 && mid_fade < 0.9,
            "the FadeIn theme timeline fades PART_Fade in, got {mid_fade}"
        );
        let mid_part = opacity(&fx.part);
        assert!(
            mid_part > 0.6 && mid_part < 1.0,
            "the generated storyboard animates Opacity towards the setter, got {mid_part}"
        );
        tick_ms(516); // 200 ms: both storyboards complete
        tick_ms(532);
        assert_eq!(
            take_events(),
            vec!["Changed Normal->Active"],
            "Changed fires once the transition storyboards complete"
        );
        assert_eq!(current_state_name(&fx.group).as_deref(), Some("Active"));
        assert!(
            fx.part.is_animated(PropertyIndex(PROP_BORDER_BACKGROUND)),
            "the ThemeResource setter applies at animation precedence"
        );
        assert_eq!(
            background_color(&fx.part),
            STATE_LIGHT,
            "the ThemeResource-valued setter resolved the Light StateBrush"
        );
        assert!((opacity(&fx.part) - 0.6).abs() < 0.001);
        assert!(
            fx.part.is_animated(PropertyIndex(PROP_UIELEMENT_OPACITY)),
            "the numeric setter applies at animation precedence"
        );
        assert_eq!(
            layer_opacity(&fx.fade),
            0.0,
            "the transition storyboard stopped and its animated value cleared"
        );

        // Returning to the first state clears the second state's setters.
        assert!(VisualStateManager::go_to_state(&fx.control, "Normal", false));
        assert_eq!(current_state_name(&fx.group).as_deref(), Some("Normal"));
        assert!(
            !fx.part.is_animated(PropertyIndex(PROP_BORDER_BACKGROUND)),
            "the Background setter is cleared"
        );
        assert_eq!(
            background_color(&fx.part),
            BASE_BRUSH,
            "the local base Background shows again"
        );
        assert!(!fx.part.is_animated(PropertyIndex(PROP_UIELEMENT_OPACITY)));
        assert_eq!(opacity(&fx.part), 1.0, "Opacity returns to its default");

        // use_transitions = false snaps: both events and the setters apply immediately.
        take_events();
        assert!(VisualStateManager::go_to_state(&fx.control, "Active", false));
        assert_eq!(
            take_events(),
            vec!["Changing Normal->Active", "Changed Normal->Active"]
        );
        assert!(fx.part.is_animated(PropertyIndex(PROP_BORDER_BACKGROUND)));
        assert_eq!(background_color(&fx.part), STATE_LIGHT);
        assert!((opacity(&fx.part) - 0.6).abs() < 0.001);
    });
}

/// `When_ThemeResource_In_Visual_States_Setter_Theme_Changed` (uno@2644c82a6f
/// Given_ThemeResource.cs, translated to a code-built template): a ThemeResource-valued state
/// setter re-resolves when the theme flips while its state is active, and stops tracking once
/// the state is left.
#[test]
fn theme_resource_setter_reflips_while_state_is_active() {
    strict_clean(|| {
        install_theme(Theme::Light);
        let fx = fixture();
        tick_ms(0);
        tick_ms(300); // entrance done

        assert!(VisualStateManager::go_to_state(&fx.control, "Active", false));
        assert_eq!(background_color(&fx.part), STATE_LIGHT);

        // App-level flip while Active is still the current state.
        install_theme(Theme::Dark);
        notify_system_settings_changed();
        assert_eq!(
            background_color(&fx.part),
            STATE_DARK,
            "the active setter re-resolves to the Dark StateBrush"
        );
        assert!(fx.part.is_animated(PropertyIndex(PROP_BORDER_BACKGROUND)));

        // Element-level flip back to Light while still active.
        fx.control
            .set_value(
                PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_REQUESTEDTHEME),
                Value::Enum(1),
            )
            .expect("RequestedTheme Light");
        assert_eq!(background_color(&fx.part), STATE_LIGHT);

        // Leaving the state removes the binding: a later flip leaves the base value alone.
        assert!(VisualStateManager::go_to_state(&fx.control, "Normal", false));
        assert_eq!(background_color(&fx.part), BASE_BRUSH);
        fx.control
            .set_value(
                PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_REQUESTEDTHEME),
                Value::Enum(0),
            )
            .expect("RequestedTheme Default");
        assert_eq!(
            background_color(&fx.part),
            BASE_BRUSH,
            "the cleared setter no longer re-resolves"
        );
    });
}

thread_local! {
    static THEME_EVENTS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_actual_theme(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    THEME_EVENTS.with(|events| events.borrow_mut().push(std::ptr::from_ref(sender) as usize));
}

fn on_actual_theme_changed(element: &Strong<DependencyObject>) {
    add_handler_record(
        element,
        FrameworkElement::ACTUAL_THEME_CHANGED,
        record_actual_theme as RoutedEventHandlerFn,
        std::ptr::null_mut(),
        None,
        false,
    );
}

fn theme_event_count(element: &DependencyObject) -> usize {
    let address = std::ptr::from_ref(element) as usize;
    THEME_EVENTS.with(|events| events.borrow().iter().filter(|&&a| a == address).count())
}

fn noop_theme_listener(_ctx: *mut c_void, _sender: &DependencyObject, _old: Theme, _new: Theme) {}

/// CR-01 regression: applying and clearing a `{ThemeResource}` state setter any number of times
/// must unregister only its own theme listener. The loop runs the animated-token counter past
/// every listener token the part holds, so a clear that unregisters by the wrong token removes
/// the part's `ActualTheme` writer or `ActualThemeChanged` raiser whatever the fixture's tokens.
#[test]
fn theme_resource_setter_cycles_keep_actual_theme_listeners() {
    strict_clean(|| {
        install_theme(Theme::Light);
        let fx = fixture();
        tick_ms(0);
        tick_ms(300);
        on_actual_theme_changed(&fx.part);
        on_actual_theme_changed(&fx.control);

        // Every listener token the part holds is below `horizon`.
        let horizon = theming::register_theme_changed_listener(
            &fx.part,
            noop_theme_listener,
            std::ptr::null_mut(),
        );
        theming::unregister_theme_changed_listener(&fx.part, horizon);

        for _ in 0..=horizon {
            assert!(VisualStateManager::go_to_state(&fx.control, "Active", false));
            assert!(VisualStateManager::go_to_state(&fx.control, "Normal", false));
        }

        let part_before = theme_event_count(&fx.part);
        let control_before = theme_event_count(&fx.control);
        install_theme(Theme::Dark);
        notify_system_settings_changed();
        assert_eq!(FrameworkElement::actual_theme(&fx.part), 2, "part ActualTheme is Dark");
        assert_eq!(FrameworkElement::actual_theme(&fx.control), 2, "control ActualTheme is Dark");
        assert_eq!(
            theme_event_count(&fx.part) - part_before,
            1,
            "part ActualThemeChanged raised once"
        );
        assert_eq!(
            theme_event_count(&fx.control) - control_before,
            1,
            "control ActualThemeChanged raised once"
        );

        // The animated binding itself still re-resolves.
        assert!(VisualStateManager::go_to_state(&fx.control, "Active", false));
        assert_eq!(background_color(&fx.part), STATE_DARK);
        install_theme(Theme::Light);
        notify_system_settings_changed();
        assert_eq!(background_color(&fx.part), STATE_LIGHT);
    });
}

/// `GetTemplateChild` with a missing part returns None and records nothing permissively; with
/// strict diagnostics on it records exactly one `TemplatePartMissing` and nothing else.
#[test]
fn missing_part_strict_only_records_template_part_missing() {
    let fx = strict_clean(fixture);
    take_records();

    // Permissive: None, no record, no panic.
    assert!(Control::get_template_child(&fx.control, "PART_Missing").is_none());
    assert!(take_records().is_empty());

    // Strict: exactly one record for the miss, none for the valid part lookup.
    let (result, records) = strict_records(|| {
        let hit = Control::get_template_child(&fx.control, "PART_Border").is_some();
        let miss = Control::get_template_child(&fx.control, "PART_Missing").is_some();
        (hit, miss)
    });
    assert_eq!(result, (true, false));
    assert_eq!(records.len(), 1, "exactly one diagnostic: {records:?}");
    assert_eq!(records[0].kind, DiagnosticKind::TemplatePartMissing);
    assert_eq!(records[0].key_or_path, "PART_Missing");
}

/// `GoToState` with a missing state returns false without panicking or erroring permissively;
/// with strict diagnostics on it records exactly one `VisualStateMissing` and nothing else.
#[test]
fn missing_state_strict_records_visual_state_missing() {
    let fx = strict_clean(fixture);
    tick_ms(0);
    tick_ms(300);
    assert!(VisualStateManager::go_to_state(&fx.control, "Normal", false));
    listen(&fx.group);
    take_events();
    take_records();

    // Permissive (WinUI-faithful default): returns false, raises nothing, records nothing.
    assert!(!VisualStateManager::go_to_state(&fx.control, "NoSuchState", true));
    assert!(take_events().is_empty());
    assert!(take_records().is_empty());
    assert_eq!(current_state_name(&fx.group).as_deref(), Some("Normal"));

    // Strict: exactly one VisualStateMissing; a valid state in the same scenario adds nothing.
    let (result, records) = strict_records(|| {
        let miss = VisualStateManager::go_to_state(&fx.control, "NoSuchState", true);
        let hit = VisualStateManager::go_to_state(&fx.control, "Active", false);
        (miss, hit)
    });
    assert_eq!(result, (false, true));
    assert_eq!(records.len(), 1, "exactly one diagnostic: {records:?}");
    assert_eq!(records[0].kind, DiagnosticKind::VisualStateMissing);
    assert_eq!(records[0].key_or_path, "NoSuchState");
    assert_eq!(
        take_events(),
        vec!["Changing Normal->Active", "Changed Normal->Active"],
        "only the valid state change raised events"
    );
}

/// The FadeIn theme animation used as the transition storyboard is a real theme-generated
/// timeline: its storyboard is active during the transition and completes (clock state).
#[test]
fn transition_storyboard_is_the_fade_in_theme_timeline() {
    let fx = strict_clean(fixture);
    tick_ms(0);
    tick_ms(300);
    assert!(VisualStateManager::go_to_state(&fx.control, "Normal", false));

    // The transition's authored storyboard is the FadeIn-generated one targeting PART_Fade.
    let transitions = VisualStateGroup::transitions(&fx.group);
    let transition = transitions
        .iter()
        .find(|t| VisualTransition::from(t).as_deref() == Some("Normal"))
        .expect("Normal->Active transition");
    let storyboard = VisualTransition::storyboard(transition).expect("transition storyboard");
    let timeline = Storyboard::children(&storyboard)
        .into_iter()
        .next()
        .expect("FadeIn opacity timeline");
    assert_eq!(
        Storyboard::target_property_index(&timeline),
        Some(layer_opacity_property(&fx.fade))
    );
    let target = Storyboard::target(&timeline).expect("target");
    assert!(target.ptr_eq(&fx.fade), "the FadeIn timeline targets PART_Fade");

    assert!(VisualStateManager::go_to_state(&fx.control, "Active", true));
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Active,
        "the transition storyboard is running"
    );
    tick_ms(316);
    tick_ms(516);
    tick_ms(532);
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        ClockState::Stopped,
        "the transition storyboard is stopped when the destination applies"
    );
    let _ = (&fx.root, &fx.root_border, &fx.part, &fx.control);
}
