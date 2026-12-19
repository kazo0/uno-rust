//! Template-contract suite (RES-06): each Fluent control style is loaded from the registered
//! generic dictionary, applied to its control in a live headless tree, and checked against the
//! contract the control's code relies on: template parts, every state `GoToState` requests,
//! setter targets, and the focus-visual setters. Pointer input then drives the visual states.
//!
//! The contracts are data (`CONTRACTS`); Phase 7-8 controls add rows as they land.

use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{
    Button, ButtonBase, ContentRoot, Control, UIElement, VisualState, VisualStateGroup, VisualStateManager,
    update_layout, window_input,
};
use uno_host::HostCallbacks;
use uno_host::input_event::{
    InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_LEFT_BUTTON,
    UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_CONTENTPRESENTER_BACKGROUND, PROP_CONTROL_ISENABLED, PROP_CONTROL_TEMPLATE,
    PROP_FRAMEWORKELEMENT_FOCUSVISUALMARGIN, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_UIELEMENT_USESYSTEMFOCUSVISUALS,
    TYPE_BUTTON, TYPE_CONTENTPRESENTER,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Theme, Value};
use uno_styling::{Application, ResourceDictionary, ResourceKey, Setter, SetterBaseCollection, Style};
use uno_types::{SizeF, Thickness};

/// A property and the value a setter must leave on the control.
type ExpectedSetter = (u32, fn() -> Value);

/// What a control's code requires of its Fluent style.
struct Contract {
    /// The keyed style in the merged dictionary (the implicit style is `BasedOn` it).
    style_key: &'static str,
    target: u32,
    create: fn() -> Strong<DependencyObject>,
    /// `x:Name` parts the control looks up, with their type.
    parts: &'static [(&'static str, u32)],
    /// Each group the control drives, with exactly the states the template defines.
    groups: &'static [(&'static str, &'static [&'static str])],
    /// Every state name the control's `ChangeVisualState` passes to `GoToState`.
    requested_states: &'static [&'static str],
    /// Properties the style must set for the focus-visual contract, with the expected value.
    focus_setters: &'static [ExpectedSetter],
    /// `{ThemeResource}` keys the style uses that WinUI defines in its framework resources, not in
    /// Uno's `Uno.UI.FluentTheme` corpus (Uno supplies them from `Uno.UI`'s own resources). They
    /// stay unresolved until those framework resources are ported.
    framework_keys: &'static [&'static str],
}

const COMMON_STATES: &[&str] = &["Normal", "PointerOver", "Pressed", "Disabled"];

const CONTRACTS: &[Contract] = &[Contract {
    style_key: "DefaultButtonStyle",
    target: TYPE_BUTTON,
    create: Button::create,
    parts: &[("ContentPresenter", TYPE_CONTENTPRESENTER)],
    groups: &[("CommonStates", COMMON_STATES)],
    // `Button::ChangeVisualState` CommonStates (Button_Partial.cpp:29-44); the Fluent template
    // has no FocusStates group, so focus is the style's UseSystemFocusVisuals/FocusVisualMargin.
    requested_states: COMMON_STATES,
    focus_setters: &[
        (PROP_UIELEMENT_USESYSTEMFOCUSVISUALS, || Value::Bool(true)),
        (PROP_FRAMEWORKELEMENT_FOCUSVISUALMARGIN, || {
            Value::Struct(StructValue::Thickness(Thickness { left: -3.0, top: -3.0, right: -3.0, bottom: -3.0 }))
        }),
    ],
    framework_keys: &["ContentControlThemeFontFamily"],
}];

extern "C" fn noop(_: *mut c_void) {}

/// A live headless tree holding `control` at 120x40 in the top-left corner.
struct Live {
    _queue: DispatcherQueue,
    root: Rc<ContentRoot>,
    control: Strong<DependencyObject>,
}

fn live(contract: &Contract) -> Live {
    let dictionary = uno_theme_fluent::install().expect("the Fluent theme installs");
    // `<Application.Resources><XamlControlsResources/></Application.Resources>`, as in every
    // WinUI 3 app's App.xaml: theme resources in the styles resolve through the application.
    let resources = Application::resources();
    if !ResourceDictionary::merged_dictionaries(&resources).iter().any(|merged| merged.ptr_eq(&dictionary)) {
        ResourceDictionary::merge(&resources, &dictionary).expect("merge XamlControlsResources");
    }
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    let root = Rc::new(ContentRoot::new());
    root.set_size(SizeF { width: 200.0, height: 200.0 });
    root.set_rasterization_scale(1.0);
    let control = (contract.create)();
    for (property, value) in [
        (PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(120.0)),
        (PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(40.0)),
        (PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0)),
        (PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0)),
    ] {
        control.set_value(PropertyIndex(property), value).expect("layout property");
    }
    root.set_root_visual(Some(control.clone())).expect("root visual");
    update_layout(&root).expect("layout");
    Live { _queue: queue, root, control }
}

fn style(contract: &Contract) -> Strong<DependencyObject> {
    let dictionary = uno_theme_fluent::install().expect("installs");
    match ResourceDictionary::lookup(&dictionary, &ResourceKey::string(contract.style_key), Theme::Light, false) {
        Some(Value::Object(style)) if Style::is_style(&style) => style,
        other => panic!("{} is not a Style: {other:?}", contract.style_key),
    }
}

fn group(control: &DependencyObject, name: &str) -> Option<Strong<DependencyObject>> {
    let root = Control::template_root(control)?;
    VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|group| VisualStateGroup::name(group).as_deref() == Some(name))
}

fn current_state(control: &DependencyObject, group_name: &str) -> Option<String> {
    group(control, group_name)
        .and_then(|group| VisualStateGroup::current_state(&group))
        .and_then(|state| VisualState::name(&state))
}

fn send(live: &Live, kind: InputKind, x: f64, y: f64, pressed: bool) {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if pressed {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    let event = uno_host::input_event::InputEvent::new(kind, 1_000_000)
        .with_pointer(1, PointerDeviceKind::Mouse, x, y)
        .with_flags(flags);
    window_input(&live.root, &event).expect("valid input event");
}

fn brush_color(value: &Value) -> Option<uno_types::Color> {
    match value {
        Value::Object(brush) => SolidColorBrush::color(brush),
        _ => None,
    }
}

fn theme_brush_color(key: &str) -> Option<uno_types::Color> {
    let dictionary = uno_theme_fluent::install().expect("installs");
    brush_color(&ResourceDictionary::lookup(&dictionary, &ResourceKey::string(key), Theme::Light, false)?)
}

#[test]
fn styles_are_registered_and_target_their_control() {
    for contract in CONTRACTS {
        let style = style(contract);
        assert_eq!(Style::target_type(&style), Some(TypeIndex(contract.target)), "{}", contract.style_key);
        let built_in = uno_styling::get_built_in_style_for_key(&ResourceKey::type_key(TypeIndex(contract.target)), Theme::Light, false);
        let Some(Value::Object(implicit)) = built_in else { panic!("{}: no built-in style", contract.style_key) };
        assert!(
            Style::based_on(&implicit).is_some_and(|based_on| based_on.ptr_eq(&style)),
            "the implicit {} style is BasedOn {}",
            contract.target,
            contract.style_key
        );
    }
}

#[test]
fn template_parts_exist_with_their_types() {
    for contract in CONTRACTS {
        let live = live(contract);
        assert!(Control::template_root(&live.control).is_some(), "{}: the template applied", contract.style_key);
        for (name, ty) in contract.parts {
            let part = Control::get_template_child(&live.control, name)
                .unwrap_or_else(|| panic!("{}: part {name} is missing", contract.style_key));
            assert_eq!(part.type_index(), TypeIndex(*ty), "{}: part {name}", contract.style_key);
        }
    }
}

#[test]
fn every_requested_state_exists_and_groups_are_exact() {
    for contract in CONTRACTS {
        let live = live(contract);
        for (group_name, expected) in contract.groups {
            let group = group(&live.control, group_name)
                .unwrap_or_else(|| panic!("{}: no {group_name} group", contract.style_key));
            let states: Vec<String> = VisualStateGroup::states(&group).iter().filter_map(|s| VisualState::name(s)).collect();
            assert_eq!(states, *expected, "{}: {group_name}", contract.style_key);
        }
        let all: Vec<String> = contract
            .groups
            .iter()
            .flat_map(|(name, _)| group(&live.control, name).map(|g| VisualStateGroup::states(&g)).unwrap_or_default())
            .filter_map(|state| VisualState::name(&state))
            .collect();
        for state in contract.requested_states {
            assert!(all.iter().any(|s| s == state), "{}: GoToState(\"{state}\") has no state", contract.style_key);
        }
        assert!(!all.iter().any(|s| s == "Focused"), "the pinned template has no Focused state");
    }
}

#[test]
fn setters_target_real_properties_and_set_values() {
    for contract in CONTRACTS {
        let style = style(contract);
        let setters = SetterBaseCollection::items(&Style::setters(&style));
        assert!(!setters.is_empty());
        let live = live(contract);
        let mut unresolved = Vec::new();
        for setter in &setters {
            let property = Setter::property(setter)
                .unwrap_or_else(|| panic!("{}: a setter has no resolvable Property", contract.style_key));
            assert!(
                uno_meta::metadata_api::property_info(property).is_some(),
                "{}: setter property {} is not registered",
                contract.style_key,
                property.0
            );
            if live.control.get_value(property) == Value::Null {
                let key = uno_styling::theme_resource_key(&Setter::value(setter))
                    .unwrap_or_else(|| panic!("{}: setter for property {} left no value", contract.style_key, property.0));
                unresolved.push(match key {
                    ResourceKey::String(name) => name.to_string(),
                    other => format!("{other:?}"),
                });
            }
        }
        assert_eq!(unresolved, contract.framework_keys, "{}: only framework keys stay unresolved", contract.style_key);
        assert!(matches!(live.control.get_value(PropertyIndex(PROP_CONTROL_TEMPLATE)), Value::Object(_)));
    }
}

#[test]
fn focus_visual_setters_are_the_focus_contract() {
    for contract in CONTRACTS {
        let style = style(contract);
        let setters = SetterBaseCollection::items(&Style::setters(&style));
        let live = live(contract);
        for (property, expected) in contract.focus_setters {
            assert!(
                setters.iter().any(|s| Setter::property(s) == Some(PropertyIndex(*property))),
                "{}: no setter for focus property {property}",
                contract.style_key
            );
            assert_eq!(live.control.get_value(PropertyIndex(*property)), expected(), "{}: {property}", contract.style_key);
        }
    }
}

#[test]
fn button_pointer_input_drives_the_fluent_visual_states() {
    let live = live(&CONTRACTS[0]);
    let button = &live.control;
    assert_eq!(current_state(button, "CommonStates").as_deref(), Some("Normal"));
    let presenter = Control::get_template_child(button, "ContentPresenter").expect("ContentPresenter");
    let background = || brush_color(&presenter.get_value(PropertyIndex(PROP_CONTENTPRESENTER_BACKGROUND)));
    assert_eq!(background(), theme_brush_color("ButtonBackground"), "Normal: TemplateBinding Background");

    send(&live, InputKind::PointerMove, 60.0, 20.0, false);
    assert!(ButtonBase::is_pointer_over(button));
    assert_eq!(current_state(button, "CommonStates").as_deref(), Some("PointerOver"));
    assert_eq!(background(), theme_brush_color("ButtonBackgroundPointerOver"), "the PointerOver storyboard");

    send(&live, InputKind::PointerDown, 60.0, 20.0, true);
    assert!(ButtonBase::is_pressed(button));
    assert_eq!(current_state(button, "CommonStates").as_deref(), Some("Pressed"));
    assert_eq!(background(), theme_brush_color("ButtonBackgroundPressed"));
    assert_eq!(UIElement::focus_state(button), uno_element::FocusState::Pointer);

    send(&live, InputKind::PointerUp, 60.0, 20.0, false);
    assert_eq!(current_state(button, "CommonStates").as_deref(), Some("PointerOver"));

    button.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false)).expect("IsEnabled");
    assert_eq!(current_state(button, "CommonStates").as_deref(), Some("Disabled"));
    assert_eq!(background(), theme_brush_color("ButtonBackgroundDisabled"));

    button.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true)).expect("IsEnabled");
    send(&live, InputKind::PointerMove, 190.0, 190.0, false);
    assert_eq!(current_state(button, "CommonStates").as_deref(), Some("Normal"));
}

