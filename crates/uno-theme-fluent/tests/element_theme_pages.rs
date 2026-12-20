//! XamlReader pages from Given_ElementTheme (A11Y-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp (NotifyThemeChangedCore)
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/depends.cpp (EnterImpl)
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs

mod support;

use uno_base::Strong;
use uno_element::{Border, ContentControl, DataTemplate, FrameworkElement, VisualTreeHelper};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_NAME, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME,
    PROP_FRAMEWORKELEMENT_RESOURCES, PROP_FRAMEWORKELEMENT_STYLE, PROP_SHAPE_FILL,
    PROP_TEXTBLOCK_FOREGROUND,
};
use uno_props::{DependencyObject, SolidColorBrush, Theme, Value};
use uno_styling::application::{
    APPLICATION_THEME_DARK as APP_DARK, APPLICATION_THEME_LIGHT as APP_LIGHT,
};
use uno_styling::{Application, ResourceDictionary, ResourceKey};
use uno_types::Color;

const LIGHT: i64 = 1;
const DARK: i64 = 2;
const SIZE: (f32, f32) = (800.0, 600.0);

const BLUE: Color = Color {
    a: 255,
    r: 0,
    g: 0,
    b: 255,
};
const ORANGE: Color = Color {
    a: 255,
    r: 255,
    g: 165,
    b: 0,
};
const RED: Color = Color {
    a: 255,
    r: 255,
    g: 0,
    b: 0,
};
const GREEN: Color = Color {
    a: 255,
    r: 0,
    g: 128,
    b: 0,
};
const YELLOW: Color = Color {
    a: 255,
    r: 255,
    g: 255,
    b: 0,
};

fn named(root: &Strong<DependencyObject>, name: &str) -> Strong<DependencyObject> {
    FrameworkElement::find_name(root, name).unwrap_or_else(|| panic!("no {name}"))
}

fn brush_color(element: &DependencyObject, property: u32) -> Color {
    match element.get_value(PropertyIndex(property)) {
        Value::Object(brush) => SolidColorBrush::color(&brush).expect("SolidColorBrush"),
        other => panic!("expected a brush, got {other:?}"),
    }
}

fn set_theme(host: &mut HeadlessHost, element: &DependencyObject, theme: i64) {
    element
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME),
            Value::Enum(theme),
        )
        .unwrap();
    host.run_until_idle().unwrap();
}

fn background(element: &DependencyObject) -> Color {
    brush_color(element, PROP_BORDER_BACKGROUND)
}

fn foreground(element: &DependencyObject) -> Color {
    brush_color(element, PROP_TEXTBLOCK_FOREGROUND)
}

fn resource(root: &DependencyObject, key: &str) -> Strong<DependencyObject> {
    let Value::Object(resources) = root.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES))
    else {
        panic!("root.Resources");
    };
    match ResourceDictionary::lookup_own(&resources, &ResourceKey::string(key)) {
        Some(Value::Object(object)) => object,
        other => panic!("expected resource {key}, got {other:?}"),
    }
}

/// Load reference brushes before replacing the window content, as in Given_ElementTheme.
fn reference_colors() -> (HeadlessHost, Color, Color) {
    let (host, panel) = support::load_page(
        r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                     xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
            <Border x:Name="lightRef" RequestedTheme="Light" Width="100" Height="100"
                    Background="{ThemeResource SystemControlBackgroundAltHighBrush}" />
            <Border x:Name="darkRef" RequestedTheme="Dark" Width="100" Height="100"
                    Background="{ThemeResource SystemControlBackgroundAltHighBrush}" />
        </StackPanel>"#,
        SIZE,
    );
    let light = background(&named(&panel, "lightRef"));
    let dark = background(&named(&panel, "darkRef"));
    assert_ne!(light, dark);
    (host, light, dark)
}

const DARK_PARENT: &str = r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
    Width="100" Height="100" RequestedTheme="Dark" />"#;

fn themed_child() -> Strong<DependencyObject> {
    support::load(
        r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        Background="{ThemeResource SystemControlBackgroundAltHighBrush}" Width="100" Height="100" />"#,
    )
}

fn replace_content(host: &mut HeadlessHost, xaml: &str) -> Strong<DependencyObject> {
    let root = support::load(xaml);
    host.set_content(root.clone()).unwrap();
    host.run_until_idle().unwrap();
    root
}

fn add_child(host: &mut HeadlessHost, parent: &DependencyObject) -> Strong<DependencyObject> {
    let child = themed_child();
    Border::set_child(parent, Some(&child)).unwrap();
    host.run_until_idle().unwrap();
    child
}

/// A DataTemplate creates its own namescope. Find the named Border in the live visual tree.
fn descendant_named(root: &DependencyObject, name: &str) -> Option<Strong<DependencyObject>> {
    for index in 0..VisualTreeHelper::get_children_count(root) {
        let child = VisualTreeHelper::get_child(root, index as i32)?;
        if matches!(child.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)), Value::Str(n) if &*n == name)
        {
            return Some(child);
        }
        if let Some(found) = descendant_named(&child, name) {
            return Some(found);
        }
    }
    None
}

#[test]
fn when_app_theme_changes_nested_elements_theme_resources_update() {
    Application::set_requested_theme(APP_LIGHT).unwrap();
    let (mut host, root) = support::load_page(
        r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
	<StackPanel.Resources>
		<ResourceDictionary>
			<ResourceDictionary.ThemeDictionaries>
				<ResourceDictionary x:Key="Light">
					<SolidColorBrush x:Key="NestedBrush" Color="Blue" />
				</ResourceDictionary>
				<ResourceDictionary x:Key="Dark">
					<SolidColorBrush x:Key="NestedBrush" Color="Orange" />
				</ResourceDictionary>
			</ResourceDictionary.ThemeDictionaries>
		</ResourceDictionary>
	</StackPanel.Resources>
	<Border x:Name="child" Width="50" Height="50" Background="{ThemeResource NestedBrush}" />
	<StackPanel>
		<Border x:Name="grandchild" Width="50" Height="50" Background="{ThemeResource NestedBrush}" />
	</StackPanel>
</StackPanel>"#,
        SIZE,
    );
    let child = named(&root, "child");
    let grandchild = named(&root, "grandchild");
    assert_eq!(background(&child), BLUE);
    assert_eq!(background(&grandchild), BLUE);

    Application::set_requested_theme(APP_DARK).unwrap();
    host.run_until_idle().unwrap();
    assert_eq!(background(&child), ORANGE);
    assert_eq!(background(&grandchild), ORANGE);
}

#[test]
fn when_app_theme_changes_theme_resource_values_update() {
    Application::set_requested_theme(APP_LIGHT).unwrap();
    let (mut host, root) = support::load_page(
        r#"<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
      xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
    <Grid.Resources>
        <ResourceDictionary>
            <ResourceDictionary.ThemeDictionaries>
                <ResourceDictionary x:Key="Light">
                    <SolidColorBrush x:Key="TestBrush" Color="Green" />
                </ResourceDictionary>
                <ResourceDictionary x:Key="Dark">
                    <SolidColorBrush x:Key="TestBrush" Color="Red" />
                </ResourceDictionary>
            </ResourceDictionary.ThemeDictionaries>
        </ResourceDictionary>
    </Grid.Resources>
    <Border x:Name="border" Width="50" Height="50" Background="{ThemeResource TestBrush}" />
</Grid>"#,
        SIZE,
    );
    let border = named(&root, "border");
    assert_eq!(background(&border), GREEN);

    Application::set_requested_theme(APP_DARK).unwrap();
    host.run_until_idle().unwrap();
    assert_eq!(background(&border), RED);

    Application::set_requested_theme(APP_LIGHT).unwrap();
    host.run_until_idle().unwrap();
    assert_eq!(background(&border), GREEN);
}

#[test]
fn when_app_theme_changes_element_with_explicit_theme_keeps_correct_foreground() {
    Application::set_requested_theme(APP_LIGHT).unwrap();
    let (mut host, root) = support::load_page(
        r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
            RequestedTheme="Dark">
    <TextBlock x:Name="darkText">Dark Theme Text</TextBlock>
</StackPanel>"#,
        SIZE,
    );
    let text = named(&root, "darkText");
    let initial = foreground(&text);
    assert_eq!(FrameworkElement::actual_theme(&text), DARK);

    Application::set_requested_theme(APP_DARK).unwrap();
    host.run_until_idle().unwrap();
    assert_eq!(foreground(&text), initial);
}

#[test]
fn when_app_theme_changes_explicit_element_keeps_own_resources() {
    Application::set_requested_theme(APP_LIGHT).unwrap();
    let (mut host, root) = support::load_page(
        r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
    <Border x:Name="explicitLight" RequestedTheme="Light"
            Background="{ThemeResource SystemControlBackgroundAltHighBrush}"
            Width="100" Height="100" />
    <Border x:Name="darkReference" RequestedTheme="Dark"
            Background="{ThemeResource SystemControlBackgroundAltHighBrush}"
            Width="100" Height="100" />
</StackPanel>"#,
        SIZE,
    );
    let light = named(&root, "explicitLight");
    let initial = background(&light);
    assert_ne!(initial, background(&named(&root, "darkReference")));

    Application::set_requested_theme(APP_DARK).unwrap();
    host.run_until_idle().unwrap();
    assert_eq!(background(&light), initial);
}

#[test]
fn when_button_in_themed_region_uses_correct_resources() {
    let (_host, root) = support::load_page(
        r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
            RequestedTheme="Dark">
    <Button x:Name="themedButton" Content="Dark Theme Button" />
</StackPanel>"#,
        SIZE,
    );
    assert_eq!(
        FrameworkElement::actual_theme(&named(&root, "themedButton")),
        DARK
    );
}

#[test]
fn when_child_added_to_light_parent_in_dark_app_uses_light_resources() {
    Application::set_requested_theme(APP_DARK).unwrap();
    let (mut host, light, dark) = reference_colors();
    assert_eq!(uno_props::theming::base_theme(), Theme::Dark);
    let parent = replace_content(
        &mut host,
        r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        Width="100" Height="100" RequestedTheme="Light" />"#,
    );
    let child = add_child(&mut host, &parent);
    assert_eq!(FrameworkElement::actual_theme(&child), LIGHT);
    assert_ne!(background(&child), dark);
    assert_eq!(background(&child), light);
}

#[test]
fn when_child_added_to_nested_theme_boundary_uses_nearest_ancestor_theme() {
    let (mut host, light, dark) = reference_colors();
    let root = replace_content(
        &mut host,
        r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" RequestedTheme="Light" Width="100" Height="100">
        <Border x:Name="middle" RequestedTheme="Dark" Width="100" Height="100" />
    </Border>"#,
    );
    let middle = named(&root, "middle");
    assert_eq!(FrameworkElement::actual_theme(&root), LIGHT);
    assert_eq!(FrameworkElement::actual_theme(&middle), DARK);

    let child = add_child(&mut host, &middle);
    assert_eq!(FrameworkElement::actual_theme(&child), DARK);
    assert_ne!(background(&child), light);
    assert_eq!(background(&child), dark);
}

#[test]
fn when_child_has_explicit_theme_parent_change_does_not_affect_child_resources() {
    let (mut host, root) = support::load_page(
        r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
            RequestedTheme="Light">
    <Border x:Name="child" RequestedTheme="Dark"
            Background="{ThemeResource SystemControlBackgroundAltHighBrush}"
            Width="100" Height="100" />
</StackPanel>"#,
        SIZE,
    );
    let child = named(&root, "child");
    let initial = background(&child);
    set_theme(&mut host, &root, DARK);
    assert_eq!(background(&child), initial);
}

#[test]
fn when_child_inherits_theme_uses_correct_resources() {
    let (_host, root) = support::load_page(
        r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
    <StackPanel RequestedTheme="Dark">
        <Border x:Name="child" Background="{ThemeResource SystemControlBackgroundAltHighBrush}" Width="100" Height="100" />
    </StackPanel>
    <Border x:Name="darkReference" RequestedTheme="Dark"
            Background="{ThemeResource SystemControlBackgroundAltHighBrush}" Width="100" Height="100" />
</StackPanel>"#,
        SIZE,
    );
    assert_eq!(
        background(&named(&root, "child")),
        background(&named(&root, "darkReference"))
    );
}

#[test]
fn when_child_loads_after_parent_uses_inherited_theme_for_resources() {
    let (mut host, light, _) = reference_colors();
    let parent = replace_content(&mut host, DARK_PARENT);
    let child = add_child(&mut host, &parent);
    assert_eq!(FrameworkElement::actual_theme(&child), DARK);
    assert_ne!(background(&child), light);
}

#[test]
fn when_child_with_themed_resource_added_after_load() {
    let (mut host, parent) = support::load_page(DARK_PARENT, SIZE);
    let child = add_child(&mut host, &parent);
    assert_eq!(FrameworkElement::actual_theme(&child), DARK);
    let color = background(&child);
    assert!(color.r < 128 || color.g < 128 || color.b < 128, "{color:?}");
}

#[test]
fn when_content_template_materialized_in_themed_subtree_uses_subtree_theme() {
    Application::set_requested_theme(APP_DARK).unwrap();
    let (_host, root) = support::load_page(
        r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        RequestedTheme="Light">
    <Border.Resources>
        <ResourceDictionary>
            <ResourceDictionary.ThemeDictionaries>
                <ResourceDictionary x:Key="Light">
                    <SolidColorBrush x:Key="K475TestBrush" Color="Green" />
                </ResourceDictionary>
                <ResourceDictionary x:Key="Default">
                    <SolidColorBrush x:Key="K475TestBrush" Color="Red" />
                </ResourceDictionary>
            </ResourceDictionary.ThemeDictionaries>
        </ResourceDictionary>
    </Border.Resources>
    <ContentControl x:Name="cc">
        <ContentControl.ContentTemplate>
            <DataTemplate>
                <Border x:Name="materialized"
                        Width="50"
                        Height="50"
                        Background="{ThemeResource K475TestBrush}" />
            </DataTemplate>
        </ContentControl.ContentTemplate>
    </ContentControl>
</Border>"#,
        SIZE,
    );
    assert_eq!(uno_props::theming::base_theme(), Theme::Dark);
    let control = named(&root, "cc");
    let border = descendant_named(&control, "materialized").expect("materialized template Border");
    assert_eq!(background(&border), GREEN);
}

#[test]
fn when_data_template_load_content_inside_light_subtree_resolves_light() {
    Application::set_requested_theme(APP_DARK).unwrap();
    let (mut host, root) = support::load_page(
        r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        RequestedTheme="Light">
    <Border.Resources>
        <ResourceDictionary>
            <ResourceDictionary.ThemeDictionaries>
                <ResourceDictionary x:Key="Light">
                    <SolidColorBrush x:Key="K475ManualBrush" Color="Green" />
                </ResourceDictionary>
                <ResourceDictionary x:Key="Default">
                    <SolidColorBrush x:Key="K475ManualBrush" Color="Red" />
                </ResourceDictionary>
            </ResourceDictionary.ThemeDictionaries>
            <DataTemplate x:Key="ManualTemplate">
                <Border x:Name="materialized"
                        Width="50"
                        Height="50"
                        Background="{ThemeResource K475ManualBrush}" />
            </DataTemplate>
        </ResourceDictionary>
    </Border.Resources>
    <ContentControl x:Name="anchor" />
</Border>"#,
        SIZE,
    );
    assert_eq!(uno_props::theming::base_theme(), Theme::Dark);
    let anchor = named(&root, "anchor");
    let template = resource(&root, "ManualTemplate");
    let border = DataTemplate::load_content(&template).expect("materialized template Border");

    // WinUI establishes the inherited theme at EnterImpl (depends.cpp:1023-1048).
    ContentControl::set_content(&anchor, Value::Object(border.clone())).unwrap();
    host.run_until_idle().unwrap();
    assert_eq!(FrameworkElement::actual_theme(&border), LIGHT);
    assert_eq!(background(&border), GREEN);
}

#[test]
fn when_element_has_light_theme_uses_light_resources() {
    let (_host, root) = support::load_page(
        r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
    <Border x:Name="lightBorder" RequestedTheme="Light"
            Background="{ThemeResource SystemControlBackgroundAltHighBrush}"
            Width="100" Height="100" />
    <Border x:Name="darkBorder" RequestedTheme="Dark"
            Background="{ThemeResource SystemControlBackgroundAltHighBrush}"
            Width="100" Height="100" />
</StackPanel>"#,
        SIZE,
    );
    assert_ne!(
        background(&named(&root, "lightBorder")),
        background(&named(&root, "darkBorder"))
    );
}

#[test]
fn when_grandchild_loads_after_ancestor_uses_inherited_theme_for_resources() {
    let (mut host, light, dark) = reference_colors();
    let grandparent = replace_content(&mut host, DARK_PARENT);
    let parent = support::load(
        r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        Width="100" Height="100" />"#,
    );
    let child = themed_child();
    Border::set_child(&parent, Some(&child)).unwrap();
    Border::set_child(&grandparent, Some(&parent)).unwrap();
    host.run_until_idle().unwrap();

    assert_eq!(FrameworkElement::actual_theme(&parent), DARK);
    assert_eq!(FrameworkElement::actual_theme(&child), DARK);
    assert_ne!(background(&child), light);
    assert_eq!(background(&child), dark);
}

#[test]
fn when_grandparent_theme_changes_grandchild_resources_update() {
    let (mut host, root) = support::load_page(
        r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        RequestedTheme="Light">
    <StackPanel>
        <Border x:Name="grandchild" Background="{ThemeResource SystemControlBackgroundAltHighBrush}" Width="100" Height="100" />
    </StackPanel>
</Border>"#,
        SIZE,
    );
    let child = named(&root, "grandchild");
    let initial = background(&child);
    set_theme(&mut host, &root, DARK);
    assert_ne!(background(&child), initial);
}

#[test]
fn when_local_theme_resource_in_different_regions_uses_correct_theme_dictionary() {
    let (_host, root) = support::load_page(
        r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
    <StackPanel.Resources>
        <ResourceDictionary>
            <ResourceDictionary.ThemeDictionaries>
                <ResourceDictionary x:Key="Dark">
                    <SolidColorBrush x:Key="LocalThemeColor" Color="Blue" />
                </ResourceDictionary>
                <ResourceDictionary x:Key="Light">
                    <SolidColorBrush x:Key="LocalThemeColor" Color="Yellow" />
                </ResourceDictionary>
            </ResourceDictionary.ThemeDictionaries>
        </ResourceDictionary>
    </StackPanel.Resources>

    <StackPanel RequestedTheme="Light">
        <Border x:Name="lightBorder" Width="100" Height="50"
                Background="{ThemeResource LocalThemeColor}" />
    </StackPanel>
    <StackPanel RequestedTheme="Dark">
        <Border x:Name="darkBorder" Width="100" Height="50"
                Background="{ThemeResource LocalThemeColor}" />
    </StackPanel>
</StackPanel>"#,
        SIZE,
    );
    assert_eq!(background(&named(&root, "lightBorder")), YELLOW);
    assert_eq!(background(&named(&root, "darkBorder")), BLUE);
}

#[test]
fn when_new_style_without_theme_resource_clears_old_theme_expression() {
    let (mut host, root) = support::load_page(
        r#"<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
      xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
      Width="100" Height="100"
      RequestedTheme="Dark">
    <Grid.Resources>
        <SolidColorBrush x:Key="redBrush" Color="Red" />
        <Style x:Key="redStyle" TargetType="Rectangle">
            <Setter Property="Fill" Value="{ThemeResource redBrush}" />
        </Style>
        <Style x:Key="blueStyle" TargetType="Rectangle">
            <Setter Property="Fill" Value="Blue" />
        </Style>
    </Grid.Resources>
    <Rectangle x:Name="myRectangle" Width="50" Height="50" Style="{StaticResource redStyle}" />
</Grid>"#,
        SIZE,
    );
    let rectangle = named(&root, "myRectangle");
    assert_eq!(brush_color(&rectangle, PROP_SHAPE_FILL), RED);
    set_theme(&mut host, &root, LIGHT);
    assert_eq!(brush_color(&rectangle, PROP_SHAPE_FILL), RED);

    let blue = resource(&root, "blueStyle");
    rectangle
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE),
            Value::Object(blue),
        )
        .unwrap();
    host.run_until_idle().unwrap();
    assert_eq!(brush_color(&rectangle, PROP_SHAPE_FILL), BLUE);
    set_theme(&mut host, &root, DARK);
    assert_eq!(brush_color(&rectangle, PROP_SHAPE_FILL), BLUE);
}

#[test]
fn when_page_theme_changes_runtime_default_column_inherits_and_explicit_column_keeps() {
    let (mut host, root) = support::load_page(
        r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
            RequestedTheme="Light">
    <StackPanel x:Name="defaultColumn" RequestedTheme="Default">
        <TextBlock x:Name="defaultText">Default Column</TextBlock>
    </StackPanel>
    <StackPanel x:Name="darkColumn" RequestedTheme="Dark">
        <TextBlock x:Name="darkText">Dark Column</TextBlock>
    </StackPanel>
    <StackPanel x:Name="lightColumn" RequestedTheme="Light">
        <TextBlock x:Name="lightText">Light Column</TextBlock>
    </StackPanel>
</StackPanel>"#,
        SIZE,
    );
    let default = named(&root, "defaultText");
    let dark = named(&root, "darkText");
    let light = named(&root, "lightText");
    let initial_default = foreground(&default);
    let initial_dark = foreground(&dark);
    let initial_light = foreground(&light);
    assert_eq!(initial_default, initial_light);
    assert_ne!(initial_light, initial_dark);

    set_theme(&mut host, &root, DARK);
    assert_ne!(foreground(&default), initial_default);
    assert_eq!(foreground(&default), initial_dark);
    assert_eq!(foreground(&dark), initial_dark);
    assert_eq!(foreground(&light), initial_light);
}

#[test]
fn when_requested_theme_changes_at_runtime_text_block_foreground_updates() {
    let (mut host, root) = support::load_page(
        r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
            RequestedTheme="Light">
    <StackPanel x:Name="defaultColumn" RequestedTheme="Default">
        <TextBlock x:Name="textBlock">Test Text</TextBlock>
    </StackPanel>
</StackPanel>"#,
        SIZE,
    );
    let text = named(&root, "textBlock");
    let initial = foreground(&text);
    set_theme(&mut host, &root, DARK);
    assert_ne!(foreground(&text), initial);
}
