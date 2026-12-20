//! XamlReader pages from Given_ElementTheme (A11Y-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp (NotifyThemeChangedCore)
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs

mod support;

use uno_base::Strong;
use uno_element::FrameworkElement;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_BORDER_BACKGROUND;
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_styling::Application;
use uno_types::Color;

const APP_LIGHT: i64 = 0;
const APP_DARK: i64 = 1;
const SIZE: (f32, f32) = (800.0, 600.0);

const BLUE: Color = Color { a: 255, r: 0, g: 0, b: 255 };
const ORANGE: Color = Color { a: 255, r: 255, g: 165, b: 0 };

fn named(root: &Strong<DependencyObject>, name: &str) -> Strong<DependencyObject> {
    FrameworkElement::find_name(root, name).unwrap_or_else(|| panic!("no {name}"))
}

fn brush_color(element: &DependencyObject, property: u32) -> Color {
    match element.get_value(PropertyIndex(property)) {
        Value::Object(brush) => SolidColorBrush::color(&brush).expect("SolidColorBrush"),
        other => panic!("expected a brush, got {other:?}"),
    }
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
    assert_eq!(brush_color(&child, PROP_BORDER_BACKGROUND), BLUE);
    assert_eq!(brush_color(&grandchild, PROP_BORDER_BACKGROUND), BLUE);

    Application::set_requested_theme(APP_DARK).unwrap();
    host.run_until_idle().unwrap();
    assert_eq!(brush_color(&child, PROP_BORDER_BACKGROUND), ORANGE);
    assert_eq!(brush_color(&grandchild, PROP_BORDER_BACKGROUND), ORANGE);
}
