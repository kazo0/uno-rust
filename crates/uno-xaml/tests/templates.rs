//! Template suite (XAML-04, D-10): `ControlTemplate`, `DataTemplate` and `ItemsPanelTemplate`
//! content loads as a replayable `TemplateFactory`, never as a tree built at load time.

use uno_element::{
    Border, ContentControl, Control, ControlTemplate, DataTemplate, FrameworkTemplate,
    ItemsControl, VisualState, VisualStateGroup, VisualStateManager,
};
use uno_element::items_panel_template::ItemsPanelTemplate;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_BORDERBRUSH, PROP_CONTROL_BACKGROUND, TYPE_BORDER,
    TYPE_CONTENTCONTROL, TYPE_STACKPANEL,
};
use uno_props::namescope;
use uno_props::{SolidColorBrush, Theme, Value};
use uno_styling::{ResourceDictionary, ResourceKey};
use uno_types::Color;
use uno_xaml::XamlReader;
use uno_xaml::loader::load_dictionary_from_string;

const ROOT_NS: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;

const RED: Color = Color { a: 0xFF, r: 0xFF, g: 0x00, b: 0x00 };
const GREEN: Color = Color { a: 0xFF, r: 0x00, g: 0x80, b: 0x00 };

fn brush_color(value: Value) -> Option<Color> {
    match value {
        Value::Object(brush) => SolidColorBrush::color(&brush),
        _ => None,
    }
}

const BUTTON_LIKE: &str = r#"<ControlTemplate ROOT TargetType="ContentControl">
  <Border x:Name="RootBorder" Background="{TemplateBinding Background}">
    <VisualStateManager.VisualStateGroups>
      <VisualStateGroup x:Name="CommonStates">
        <VisualState x:Name="Normal"/>
        <VisualState x:Name="PointerOver"/>
      </VisualStateGroup>
    </VisualStateManager.VisualStateGroups>
  </Border>
</ControlTemplate>"#;

fn load_template(text: &str) -> uno_base::Strong<uno_props::DependencyObject> {
    XamlReader::load(&text.replace("ROOT", ROOT_NS), None).expect("template loads")
}

fn templated_control(template: &uno_base::Strong<uno_props::DependencyObject>) -> uno_base::Strong<uno_props::DependencyObject> {
    let control = ContentControl::create();
    control
        .set_value(PropertyIndex(PROP_CONTROL_BACKGROUND), Value::Object(SolidColorBrush::from_string("Red").expect("brush")))
        .expect("background");
    Control::set_template(&control, Some(template)).expect("template");
    assert!(Control::apply_template(&control).expect("applies"), "the template adds visuals");
    control
}

#[test]
fn control_template_replays_names_template_bindings_and_visual_states() {
    let template = load_template(BUTTON_LIKE);
    assert!(ControlTemplate::is_control_template(&template));
    assert_eq!(ControlTemplate::target_type(&template), Some(TypeIndex(TYPE_CONTENTCONTROL)));
    assert!(FrameworkTemplate::has_factory(&template), "content is a recipe");

    let control = templated_control(&template);
    let root = Control::template_root(&control).expect("template root");
    assert_eq!(root.type_index(), TypeIndex(TYPE_BORDER));
    let part = Control::get_template_child(&control, "RootBorder").expect("named part");
    assert!(part.ptr_eq(&root));
    assert_eq!(brush_color(root.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))), Some(RED), "TemplateBinding attached");

    let groups = VisualStateManager::visual_state_groups(&root);
    assert_eq!(groups.len(), 1);
    assert_eq!(VisualStateGroup::name(&groups[0]).as_deref(), Some("CommonStates"));
    let states: Vec<_> = VisualStateGroup::states(&groups[0])
        .iter()
        .map(|s| VisualState::name(s).unwrap_or_default())
        .collect();
    assert_eq!(states, ["Normal", "PointerOver"]);
}

#[test]
fn applying_one_template_twice_builds_independent_trees() {
    let template = load_template(BUTTON_LIKE);
    let first = templated_control(&template);
    let second = templated_control(&template);
    let first_root = Control::template_root(&first).expect("first root");
    let second_root = Control::template_root(&second).expect("second root");
    assert!(!first_root.ptr_eq(&second_root), "each application replays the recipe");
    let first_part = Control::get_template_child(&first, "RootBorder").expect("first part");
    assert!(first_part.ptr_eq(&first_root), "names stay in each control's template namescope");
}

#[test]
fn template_resources_resolve_against_the_defining_dictionary() {
    let dictionary = load_dictionary_from_string(
        &r#"<ResourceDictionary ROOT>
  <SolidColorBrush x:Key="Accent" Color="Green"/>
  <ControlTemplate x:Key="Template" TargetType="ContentControl">
    <Border x:Name="Part" Background="{StaticResource Accent}" BorderBrush="{ThemeResource Accent}"/>
  </ControlTemplate>
</ResourceDictionary>"#
            .replace("ROOT", ROOT_NS),
        None,
    )
    .expect("dictionary loads");
    let Some(Value::Object(template)) =
        ResourceDictionary::lookup(&dictionary, &ResourceKey::string("Template"), Theme::Light, false)
    else {
        panic!("template entry");
    };
    // The control is not under the dictionary: only the captured definition scope finds Accent.
    let control = templated_control(&template);
    let part = Control::get_template_child(&control, "Part").expect("part");
    assert_eq!(brush_color(part.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))), Some(GREEN));
    assert_eq!(brush_color(part.get_value(PropertyIndex(PROP_BORDER_BORDERBRUSH))), Some(GREEN));
}

#[test]
fn data_template_load_content_builds_a_fresh_root_with_its_own_names() {
    let template = load_template(
        r#"<DataTemplate ROOT><StackPanel><TextBlock x:Name="Title" Text="t"/></StackPanel></DataTemplate>"#,
    );
    assert!(DataTemplate::is_data_template(&template));
    let first = DataTemplate::load_content(&template).expect("content");
    let second = DataTemplate::load_content(&template).expect("content");
    assert_eq!(first.type_index(), TypeIndex(TYPE_STACKPANEL));
    assert!(!first.ptr_eq(&second));
    let title = namescope::find_name(&first, "Title").expect("name in the content's namescope");
    assert!(!title.ptr_eq(&namescope::find_name(&second, "Title").expect("second title")));
}

#[test]
fn items_panel_template_produces_its_panel() {
    let template = load_template(r#"<ItemsPanelTemplate ROOT><StackPanel/></ItemsPanelTemplate>"#);
    let owner = ItemsControl::create();
    let panel = ItemsPanelTemplate::load_content(&template, &owner).expect("panel");
    assert_eq!(panel.type_index(), TypeIndex(TYPE_STACKPANEL));
}

#[test]
fn template_with_an_unknown_child_type_fails_at_load_with_its_position() {
    let error = XamlReader::load(
        &"<ControlTemplate ROOT>\n  <Border>\n    <Bogus/>\n  </Border>\n</ControlTemplate>".replace("ROOT", ROOT_NS),
        None,
    )
    .err().expect("unknown type in a template is a load error");
    assert_eq!((error.position().line, error.position().column), (3, 5), "{error}");
    assert!(error.message().contains("Bogus"), "{error}");
}

#[test]
fn template_content_is_not_built_at_load_time() {
    let template = load_template(BUTTON_LIKE);
    // Nothing named RootBorder exists until the template is applied.
    assert!(namescope::find_name(&template, "RootBorder").is_none());
    let first = templated_control(&template);
    assert!(Border::child(&Control::template_root(&first).expect("root")).is_none());
}

/// WinUI's ObjectWriter resolves `{StaticResource}` through the ResourceDictionary frames on
/// its stack, so a template member sees the `Resources` its template root already populated
/// (the Fluent Slider's `{StaticResource SliderThumbStyle}`). A nested template captures the
/// same frame in its definition scope, and the lookup ends at the application (T-08-27).
#[test]
fn template_static_resource_sees_template_root_resources() {
    let _ = uno_xaml::take_deferred_errors();
    let template = load_template(
        r#"<ControlTemplate ROOT TargetType="ContentControl">
  <Grid>
    <Grid.Resources>
      <Style x:Key="S" TargetType="Border">
        <Setter Property="Background" Value="Green"/>
      </Style>
    </Grid.Resources>
    <Border x:Name="Part" Style="{StaticResource S}"/>
    <ContentControl x:Name="Inner">
      <ContentControl.Template>
        <ControlTemplate TargetType="ContentControl">
          <Border x:Name="NestedPart" Style="{StaticResource S}"/>
        </ControlTemplate>
      </ContentControl.Template>
    </ContentControl>
  </Grid>
</ControlTemplate>"#,
    );
    let control = templated_control(&template);
    let part = Control::get_template_child(&control, "Part").expect("part");
    assert_eq!(brush_color(part.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))), Some(GREEN));

    let inner = Control::get_template_child(&control, "Inner").expect("inner");
    assert!(Control::apply_template(&inner).expect("nested template applies"));
    let nested = Control::get_template_child(&inner, "NestedPart").expect("nested part");
    assert_eq!(brush_color(nested.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))), Some(GREEN));

    let errors = uno_xaml::take_deferred_errors();
    assert!(errors.is_empty(), "no unresolved resource: {errors:?}");
}
