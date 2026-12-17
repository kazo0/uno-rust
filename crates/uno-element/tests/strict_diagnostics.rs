//! Strict-diagnostics suites (D-06, TMPL-02, TMPL-04, RES-02): every healthy scenario runs
//! with the diagnostics sink's strict flag on and asserts `take_records()` is empty; the
//! negative scenarios assert exactly their own diagnostic and nothing else. Strict mode only
//! records — the permissive default behaviour is never weakened (D-06).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp
//!     (`DebugSettings::BindingFailed` / missing template part and state fallbacks)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/VisualStateManager.cs (permissive missing state)

mod support;

use std::sync::Arc;

use support::strict::{strict_clean, strict_records};
use support::TestRoot;

use uno_base::Strong;
use uno_element::{
    Border, ContentControl, Control, ControlTemplate, ContentPresenter, TemplateContext,
    TemplateFactory, VisualState, VisualStateGroup, VisualStateManager,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_TAG, PROP_FRAMEWORKELEMENT_STYLE,
    PROP_SOLIDCOLORBRUSH_COLOR, TYPE_CONTENTCONTROL,
};
use uno_props::diagnostics::{strict, take_records, DiagnosticKind};
use uno_props::{BaseSource, DependencyObject, SolidColorBrush, StructValue, Theme, Value};
use uno_styling::framework_theming::{
    self, FixedSystemSettings, install_system_settings, notify_system_settings_changed,
    register_theme_root,
};
use uno_styling::{
    ResourceDictionary, ResourceScope, Setter, SetterBaseCollection, Style, set_theme_resource,
    theme_resource_value,
};
use uno_types::{Color, SizeF};

fn window() -> SizeF {
    SizeF {
        width: 200.0,
        height: 200.0,
    }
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

const LIGHT: Color = Color {
    a: 0xFF,
    r: 0xAD,
    g: 0xD8,
    b: 0xE6,
};
const DARK: Color = Color {
    a: 0xFF,
    r: 0x00,
    g: 0x00,
    b: 0x8B,
};

fn themed_dictionary() -> Strong<DependencyObject> {
    let dictionary = ResourceDictionary::create();
    let light_dictionary = ResourceDictionary::create();
    let dark_dictionary = ResourceDictionary::create();
    for (theme_dictionary, color) in [(&light_dictionary, LIGHT), (&dark_dictionary, DARK)] {
        let brush = SolidColorBrush::create();
        brush
            .set_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), color_value(color))
            .expect("brush Color");
        ResourceDictionary::insert(theme_dictionary, "ThemedBrush".into(), Value::Object(brush));
        ResourceDictionary::insert(theme_dictionary, "ThemedColor".into(), color_value(color));
    }
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", light_dictionary).unwrap();
    ResourceDictionary::add_theme_dictionary(&dictionary, "Dark", dark_dictionary).unwrap();
    dictionary
}

fn attach_resources(element: &DependencyObject, dictionary: &Strong<DependencyObject>) {
    element
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_RESOURCES),
            Value::Object(dictionary.clone()),
        )
        .expect("Resources");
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

/// `<ControlTemplate><Border x:Name="RootBorder"><ContentPresenter/></Border></ControlTemplate>`
fn border_with_presenter(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("RootBorder", &root).expect("RootBorder");
    let presenter = ContentPresenter::create();
    cx.register_name("ContentPresenter", &presenter)
        .expect("ContentPresenter");
    root.set_value(
        PropertyIndex(uno_meta::tables::PROP_BORDER_CHILD),
        Value::Object(presenter),
    )
    .expect("Border.Child");
    root
}

fn border_template() -> Strong<DependencyObject> {
    ControlTemplate::create_for_target(
        TypeIndex(TYPE_CONTENTCONTROL),
        TemplateFactory::new(border_with_presenter),
    )
}

// --- healthy scenarios: strict mode records nothing ---------------------------------------

#[test]
fn strict_template_apply_and_part_lookup_records_nothing() {
    strict_clean(|| {
        let control = ContentControl::create();
        Control::set_template(&control, Some(&border_template())).expect("Template");
        Control::apply_template(&control).expect("apply");
        assert!(Control::get_template_child(&control, "RootBorder").is_some());
        assert!(Control::get_template_child(&control, "ContentPresenter").is_some());
        let root = TestRoot::new(window(), 1.0);
        root.set_content(&control);
        root.layout().expect("layout");
    });
}

/// `ControlTemplate` with a CommonStates group: a valid `GoToState` records nothing.
fn states_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("RootBorder", &root).expect("RootBorder");
    let group = VisualStateGroup::create_named("CommonStates");
    let normal = VisualState::create_named("Normal");
    let over = VisualState::create_named("PointerOver");
    let setter = Setter::create();
    Setter::set_target(&setter, Some(Value::Str("RootBorder.Tag".into()))).expect("Target");
    Setter::set_value(&setter, Value::Str("over".into())).expect("Value");
    VisualState::add_setter(&over, &setter).expect("setter");
    VisualStateGroup::add_state(&group, &normal).expect("Normal");
    VisualStateGroup::add_state(&group, &over).expect("PointerOver");
    VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
    root
}

#[test]
fn strict_visual_state_change_records_nothing() {
    strict_clean(|| {
        let control = ContentControl::create();
        let template = ControlTemplate::create(TemplateFactory::new(states_template));
        Control::set_template(&control, Some(&template)).expect("Template");
        Control::apply_template(&control).expect("apply");
        assert!(VisualStateManager::go_to_state(&control, "Normal", false));
        assert!(VisualStateManager::go_to_state(&control, "PointerOver", true));
        let root = Control::get_template_child(&control, "RootBorder").expect("RootBorder");
        assert_eq!(
            root.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
            Value::Str("over".into())
        );
        assert!(VisualStateManager::go_to_state(&control, "Normal", false));
    });
}

/// A template member whose `Tag` is a `ThemeResource` resolved through the template's
/// definition scope: flipping the theme records nothing.
fn themed_template_member(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("RootBorder", &root).expect("RootBorder");
    assert!(cx.set_theme_resource(
        &root,
        PropertyIndex(PROP_FRAMEWORKELEMENT_TAG),
        "ThemedColor",
        BaseSource::Local,
    ));
    root
}

#[test]
fn strict_theme_flip_inside_template_records_nothing() {
    strict_clean(|| {
        install_theme(Theme::Light);
        let control = ContentControl::create();
        let template = ControlTemplate::create_with_scope(
            None,
            TemplateFactory::new(themed_template_member),
            ResourceScope::from_dictionary(themed_dictionary()),
        );
        Control::set_template(&control, Some(&template)).expect("Template");
        let root = TestRoot::new(window(), 1.0);
        root.set_content(&control);
        root.layout().expect("layout");
        let part = Control::get_template_child(&control, "RootBorder").expect("RootBorder");
        assert_eq!(
            part.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
            color_value(LIGHT)
        );
        install_theme(Theme::Dark);
        notify_system_settings_changed();
        assert_eq!(
            part.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
            color_value(DARK)
        );
    });
}

#[test]
fn strict_style_and_theme_resource_records_nothing() {
    strict_clean(|| {
        install_theme(Theme::Light);
        let element = Border::create();
        attach_resources(&element, &themed_dictionary());
        let style = Style::create_for_target(TypeIndex(uno_meta::tables::TYPE_BORDER));
        let setter = Setter::create_with(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            theme_resource_value("ThemedBrush"),
        );
        SetterBaseCollection::add(&Style::setters(&style), &setter).expect("setter");
        element
            .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), Value::Object(style))
            .expect("Style");
        register_theme_root(&element);
        notify_system_settings_changed();
        assert_eq!(background_color(&element), LIGHT);
        install_theme(Theme::Dark);
        notify_system_settings_changed();
        assert_eq!(background_color(&element), DARK);
    });
}

#[test]
fn strict_binding_path_records_nothing() {
    strict_clean(|| {
        let source = Border::create();
        source
            .set_value(
                PropertyIndex(PROP_FRAMEWORKELEMENT_TAG),
                Value::Str("bound".into()),
            )
            .expect("Tag");
        let target = Border::create();
        target
            .set_value(
                PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_DATACONTEXT),
                Value::Object(source),
            )
            .expect("DataContext");
        let binding = uno_binding::Binding::with_path("Tag");
        uno_binding::set_binding(&target, PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), &binding);
        assert_eq!(
            target.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
            Value::Str("bound".into())
        );
    });
}

// --- negative scenarios: exactly one record and nothing else ------------------------------

#[test]
fn strict_missing_part_records_exactly_one_diagnostic() {
    let control = ContentControl::create();
    Control::set_template(&control, Some(&border_template())).expect("Template");
    Control::apply_template(&control).expect("apply");
    take_records();

    // Permissive (the WinUI-faithful default): None, no record.
    assert!(Control::get_template_child(&control, "PART_Missing").is_none());
    assert!(take_records().is_empty());

    let (result, records) =
        strict_records(|| Control::get_template_child(&control, "PART_Missing").is_some());
    assert!(!result);
    assert_eq!(records.len(), 1, "exactly one record: {records:?}");
    assert_eq!(records[0].kind, DiagnosticKind::TemplatePartMissing);
    assert_eq!(records[0].key_or_path, "PART_Missing");
    assert!(!strict(), "strict flag cleared after the scenario");
}

#[test]
fn strict_missing_state_records_exactly_one_diagnostic() {
    let control = ContentControl::create();
    let template = ControlTemplate::create(TemplateFactory::new(states_template));
    Control::set_template(&control, Some(&template)).expect("Template");
    Control::apply_template(&control).expect("apply");
    take_records();

    // Permissive: returns false without recording or panicking.
    assert!(!VisualStateManager::go_to_state(&control, "NoSuchState", true));
    assert!(take_records().is_empty());

    let (result, records) =
        strict_records(|| VisualStateManager::go_to_state(&control, "NoSuchState", true));
    assert!(!result);
    assert_eq!(records.len(), 1, "exactly one record: {records:?}");
    assert_eq!(records[0].kind, DiagnosticKind::VisualStateMissing);
    assert_eq!(records[0].key_or_path, "NoSuchState");
}

#[test]
fn strict_harness_drains_records_and_restores_the_flag() {
    let element = Border::create();
    let ((), records) = strict_records(|| {
        assert!(strict());
        // A miss in strict mode records one diagnostic.
        assert!(!set_theme_resource(
            &element,
            PropertyIndex(PROP_BORDER_BACKGROUND),
            "MissingKey",
            BaseSource::Local,
        ));
    });
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].kind, DiagnosticKind::ThemeResourceUnresolved);
    assert!(!strict());
    assert!(take_records().is_empty(), "records are drained by the harness");
}
