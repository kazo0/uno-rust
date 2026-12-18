//! Diagnostics suite (XAML-07): parse errors are `XamlParseException`s carrying file, line and
//! column, and strict diagnostics turn unresolved names, keys and states into positioned records.

use uno_base::Strong;
use uno_element::{ContentControl, Control, FrameworkTemplate, VisualStateManager};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_TAG, TYPE_CONTROL};
use uno_props::{DependencyObject, Value, namescope};
use uno_props::diagnostics::{self, DiagnosticKind, DiagnosticRecord, XamlPosition};
use uno_xaml::{ParseOptions, XamlParseException, XamlReader};

const PRESENTATION: &str = "http://schemas.microsoft.com/winfx/2006/xaml/presentation";
const XAML: &str = "http://schemas.microsoft.com/winfx/2006/xaml";

fn ns(xaml: &str) -> String {
    xaml.replace("NS", &format!(r#"xmlns="{PRESENTATION}" xmlns:x="{XAML}""#))
}

fn exception(xaml: &str, base_uri: Option<&str>) -> XamlParseException {
    XamlReader::load(&ns(xaml), base_uri).err().expect("load fails").to_exception()
}

#[test]
fn tracer_bad_attribute_reports_file_line_and_column() {
    // The unknown `Bogus` attribute starts on line 3, column 9.
    let xaml = "<Border NS>\n  <Border\n        Bogus=\"1\"/>\n</Border>";
    let error = exception(xaml, Some("ms-appx:///Page.xaml"));
    assert_eq!(error.file, "ms-appx:///Page.xaml");
    assert_eq!((error.line, error.column), (3, 9), "{error}");
    assert!(error.to_string().starts_with("ms-appx:///Page.xaml:3:9: "), "{error}");
    assert!(error.message.contains("Bogus"), "{error}");
}

#[test]
fn tracer_unclosed_tag_reports_line_one() {
    let error = exception("<Border NS><TextBlock>", None);
    assert_eq!(error.line, 1, "{error}");
    assert!(error.column >= 1, "{error}");
    assert!(error.to_string().starts_with("<string>:1:"), "{error}");
}

#[test]
fn markup_extension_failure_is_an_exception_at_the_extension() {
    let xaml = "<Border NS\n  Background=\"{StaticResource Missing}\"/>";
    let error = XamlReader::load(&ns(xaml), None).err().expect("load fails");
    let exception = error.to_exception();
    assert_eq!(exception.line, 2, "{exception}");
    assert!(exception.message.contains("Missing"), "{exception}");
    assert_eq!(error.last_error_string(), exception.to_string());
}

// --- Strict-mode diagnostics -----------------------------------------------------------------

const FILE: &str = "ms-appx:///Strict.xaml";

/// Turns strict diagnostics on (or off) for one test and always restores permissive mode.
struct Strict;

impl Strict {
    fn set(on: bool) -> Strict {
        diagnostics::set_strict(on);
        let _ = diagnostics::take_records();
        Strict
    }
}

impl Drop for Strict {
    fn drop(&mut self) {
        diagnostics::set_strict(false);
        let _ = diagnostics::take_records();
    }
}

fn load(xaml: &str) -> Strong<DependencyObject> {
    XamlReader::load(&ns(xaml), Some(FILE)).expect("loads")
}

fn templated(template: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let control = Control::create_derived(TypeIndex(TYPE_CONTROL), Control::class_vtable());
    Control::set_template(&control, Some(template)).expect("template");
    assert!(Control::apply_template(&control).expect("applies"));
    control
}

fn only(kind: DiagnosticKind) -> DiagnosticRecord {
    let records: Vec<_> = diagnostics::take_records().into_iter().filter(|r| r.kind == kind).collect();
    assert_eq!(records.len(), 1, "{records:?}");
    records.into_iter().next().expect("one record")
}

fn at(record: &DiagnosticRecord) -> (u32, u32) {
    let position = record.position.as_ref().unwrap_or_else(|| panic!("no position: {record:?}"));
    assert_eq!(position.file, FILE);
    (position.line, position.column)
}

const MISSING_THEME_RESOURCE_SETTER: &str = "<Border NS>\n  <Border.Style>\n    <Style TargetType=\"Border\">\n      <Setter Property=\"Background\" Value=\"{ThemeResource MissingKey}\"/>\n    </Style>\n  </Border.Style>\n</Border>";

#[test]
fn theme_resource_unresolved_records_its_position_in_strict_mode() {
    let _strict = Strict::set(true);
    let root = load(MISSING_THEME_RESOURCE_SETTER);
    let record = only(DiagnosticKind::ThemeResourceUnresolved);
    assert_eq!(record.key_or_path, "MissingKey");
    assert_eq!(at(&record).0, 2, "the Border.Style member applies the setter: {record}");
    assert!(record.to_string().starts_with("ms-appx:///Strict.xaml:2:"), "{record}");
    drop(root);
}

#[test]
fn theme_resource_unresolved_is_permissive_by_default() {
    let _strict = Strict::set(false);
    let root = load(MISSING_THEME_RESOURCE_SETTER);
    assert!(diagnostics::take_records().is_empty());
    drop(root);
}

#[test]
fn theme_resource_attribute_fails_the_load_and_strict_mode_records_the_attribute() {
    // WinUI fails the load on an unknown key in an attribute; strict mode adds the record.
    let xaml = "<Border NS\n    Background=\"{ThemeResource MissingKey}\"/>";
    {
        let _strict = Strict::set(false);
        assert!(XamlReader::load(&ns(xaml), Some(FILE)).is_err());
        assert!(diagnostics::take_records().is_empty());
    }
    let _strict = Strict::set(true);
    let error = XamlReader::load(&ns(xaml), Some(FILE)).err().expect("load fails");
    assert_eq!(error.position().line, 2);
    let record = only(DiagnosticKind::ThemeResourceUnresolved);
    assert_eq!(at(&record).0, 2, "{record}");
}

const UNRESOLVED_TEMPLATE_BINDING: &str = "<ControlTemplate NS TargetType=\"Control\">\n  <Border\n      Background=\"{TemplateBinding Border.BorderBrush}\"/>\n</ControlTemplate>";

#[test]
fn template_binding_unresolved_records_its_position_in_strict_mode() {
    let _strict = Strict::set(true);
    let template = load(UNRESOLVED_TEMPLATE_BINDING);
    let control = templated(&template);
    let record = only(DiagnosticKind::TemplateBindingUnresolved);
    assert_eq!(at(&record).0, 3, "{record}");
    drop(control);
}

#[test]
fn template_binding_unresolved_is_permissive_by_default() {
    let _strict = Strict::set(false);
    let template = load(UNRESOLVED_TEMPLATE_BINDING);
    let control = templated(&template);
    assert!(diagnostics::take_records().is_empty());
    drop(control);
}

const STORYBOARD_TEMPLATE: &str = "<ControlTemplate NS TargetType=\"Control\">\n  <Border x:Name=\"Root\">\n    <VisualStateManager.VisualStateGroups>\n      <VisualStateGroup x:Name=\"CommonStates\">\n        <VisualState x:Name=\"Normal\">\n          <Storyboard>\n            <DoubleAnimation Storyboard.TargetName=\"TARGET\" Storyboard.TargetProperty=\"Opacity\" To=\"0.5\" Duration=\"0\"/>\n          </Storyboard>\n        </VisualState>\n      </VisualStateGroup>\n    </VisualStateManager.VisualStateGroups>\n  </Border>\n</ControlTemplate>";

#[test]
fn template_origin_is_stored_on_the_loaded_template() {
    let template = load(&STORYBOARD_TEMPLATE.replace("TARGET", "Root"));
    assert_eq!(
        FrameworkTemplate::origin(&template),
        Some(XamlPosition { file: FILE.into(), line: 1, column: 1 })
    );
}

#[test]
fn storyboard_target_unresolved_records_the_template_origin_in_strict_mode() {
    let _strict = Strict::set(true);
    let template = load(&STORYBOARD_TEMPLATE.replace("TARGET", "NoSuchElement"));
    let control = templated(&template);
    assert!(VisualStateManager::go_to_state(&control, "Normal", false));
    let record = only(DiagnosticKind::StoryboardTargetUnresolved);
    assert_eq!(record.key_or_path, "NoSuchElement");
    assert_eq!(at(&record), (1, 1), "{record}");
}

#[test]
fn storyboard_target_resolved_or_permissive_records_nothing() {
    {
        let _strict = Strict::set(true);
        let control = templated(&load(&STORYBOARD_TEMPLATE.replace("TARGET", "Root")));
        assert!(VisualStateManager::go_to_state(&control, "Normal", false));
        assert!(diagnostics::take_records().is_empty());
    }
    let _strict = Strict::set(false);
    let control = templated(&load(&STORYBOARD_TEMPLATE.replace("TARGET", "NoSuchElement")));
    VisualStateManager::go_to_state(&control, "Normal", false);
    assert!(diagnostics::take_records().is_empty());
}

#[test]
fn visual_state_missing_records_the_template_origin_in_strict_mode() {
    let _strict = Strict::set(true);
    let control = templated(&load(&STORYBOARD_TEMPLATE.replace("TARGET", "Root")));
    assert!(!VisualStateManager::go_to_state(&control, "NoSuchState", false));
    let record = only(DiagnosticKind::VisualStateMissing);
    assert_eq!(record.key_or_path, "NoSuchState");
    assert_eq!(at(&record), (1, 1), "{record}");
}

#[test]
fn visual_state_missing_is_permissive_by_default() {
    let _strict = Strict::set(false);
    let control = templated(&load(&STORYBOARD_TEMPLATE.replace("TARGET", "Root")));
    assert!(!VisualStateManager::go_to_state(&control, "NoSuchState", false));
    assert!(diagnostics::take_records().is_empty());
}

#[test]
fn parse_options_take_strictness_from_the_host_flag_only() {
    {
        let _strict = Strict::set(true);
        assert!(ParseOptions::untrusted().strict);
    }
    assert!(!ParseOptions::untrusted().strict, "permissive is the default");
}

// --- Ported: Given_ThemeResource -------------------------------------------------------------

/// Uno `When_TemplateBinding_And_VisualState_Setter_ClearValue.xaml` (the UserControl's content).
const TEMPLATE_BINDING_CLEAR_VALUE: &str = r#"<Grid NS>
  <ContentControl x:Name="topLevel" Tag="Default Value">
    <ContentControl.Template>
      <ControlTemplate TargetType="ContentControl">
        <Grid>
          <VisualStateManager.VisualStateGroups>
            <VisualStateGroup x:Name="CommonStates">
              <VisualState x:Name="DefaultState" />
              <VisualState x:Name="NewState">
                <VisualState.Setters>
                  <Setter Target="innerContent.Tag" Value="42" />
                </VisualState.Setters>
              </VisualState>
            </VisualStateGroup>
          </VisualStateManager.VisualStateGroups>
          <ContentPresenter x:Name="innerContent" Content="{TemplateBinding Content}" TAG />
        </Grid>
      </ControlTemplate>
    </ContentControl.Template>
  </ContentControl>
</Grid>"#;

fn tag(element: &DependencyObject) -> Value {
    element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG))
}

fn clear_value_page(inner_tag: &str, resources: &str) -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let xaml = TEMPLATE_BINDING_CLEAR_VALUE
        .replace("TAG", inner_tag)
        .replace("<ContentControl x:Name", &format!("{resources}<ContentControl x:Name"));
    let page = load(&xaml);
    let top = namescope::find_name(&page, "topLevel").expect("topLevel");
    ContentControl::set_content(&top, Value::Str("test".into())).expect("content");
    assert!(Control::apply_template(&top).expect("applies"));
    let inner = Control::get_template_child(&top, "innerContent").expect("innerContent");
    (top, inner)
}

#[test]
fn when_template_binding_and_visual_state_setter_clear_value() {
    let (top, inner) = clear_value_page(r#"Tag="{TemplateBinding Tag}""#, "");
    assert_eq!(tag(&inner), Value::Str("Default Value".into()));
    VisualStateManager::go_to_state(&top, "NewState", true);
    assert_eq!(tag(&inner), Value::Str("42".into()));
    VisualStateManager::go_to_state(&top, "DefaultState", true);
    assert_eq!(tag(&inner), Value::Str("Default Value".into()));
    top.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), Value::Str("Updated value".into())).expect("tag");
    assert_eq!(tag(&inner), Value::Str("Updated value".into()));
}

#[test]
fn when_static_resource_and_visual_state_setter_clear_value() {
    let resources = r#"<Grid.Resources><x:String x:Key="resource1">my static resource</x:String></Grid.Resources>"#;
    let (top, inner) = clear_value_page(r#"Tag="{StaticResource resource1}""#, resources);
    assert_eq!(tag(&inner), Value::Str("my static resource".into()));
    for _ in 0..2 {
        VisualStateManager::go_to_state(&top, "NewState", true);
        assert_eq!(tag(&inner), Value::Str("42".into()));
        VisualStateManager::go_to_state(&top, "DefaultState", true);
        assert_eq!(tag(&inner), Value::Str("my static resource".into()));
    }
}
