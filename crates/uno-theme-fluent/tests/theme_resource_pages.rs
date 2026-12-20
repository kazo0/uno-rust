//! Given_ThemeResource rows that need XAML-loaded pages or a live window (G4, A11Y-02): the
//! default text brush, a default-style setter, a page-level style override and ThemeResource
//! visual-state setters re-resolve on a system theme swap. Pages are the upstream XAML without
//! `x:Class` and the designer namespaces, mounted in a `HostView` Grid as `UnitTestsApp` does.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp (NotifyThemeChangedForInheritedProperties)
//!   winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml (DefaultTextForegroundThemeBrush)
//!   winui@14364e6c src/dxaml/xcp/components/vsm/CVisualStateManager2.cpp (RefreshAllAppliedPropertySetters)
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ThemeResource.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionary.cs

mod support;

use std::sync::Arc;

use uno_base::Strong;
use uno_element::{ContentControl, Control, FrameworkElement, VisualStateManager};
use uno_host_headless::{HeadlessHost, apply_system_settings};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_CONTROL_FOREGROUND, PROP_SHAPE_STROKE, PROP_TEXTBLOCK_FOREGROUND};
use uno_props::{DependencyObject, Value};
use uno_styling::framework_theming::FixedSystemSettings;
use uno_types::Color;

const BLACK: Color = Color { a: 0xFF, r: 0, g: 0, b: 0 };
const WHITE: Color = Color { a: 0xFF, r: 0xFF, g: 0xFF, b: 0xFF };
const RED: Color = Color { a: 0xFF, r: 0xFF, g: 0, b: 0 };
const ORANGE: Color = Color { a: 0xFF, r: 0xFF, g: 0xA5, b: 0 };
const PERU: Color = Color { a: 0xFF, r: 0xCD, g: 0x85, b: 0x3F };
const DARK_GREEN: Color = Color { a: 0xFF, r: 0, g: 0x64, b: 0 };
const LIGHT_GREEN: Color = Color { a: 0xFF, r: 0x90, g: 0xEE, b: 0x90 };

const XMLNS: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
      xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;

/// `app.HostView` (the `UnitTestsApp` window content, a Grid) holding `page`.
fn host_view(page: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let grid = uno_element::Grid::create();
    let children = uno_element::Panel::children(&grid).expect("Children");
    uno_element::UIElementCollection::append(&children, Value::Object(page.clone())).expect("HostView.Children.Add");
    grid
}

/// `app.HostView.Children.Add(page)` for a XAML page, under the Fluent theme.
fn load_page(xaml: &str) -> (HeadlessHost, Strong<DependencyObject>) {
    support::load_page_wrapped(xaml, (800.0, 600.0), host_view)
}

/// `ThemeHelper.SwapSystemTheme()`: the system theme flips and the window settles.
fn swap_system_theme(host: &mut HeadlessHost, dark: bool) {
    let settings = if dark { FixedSystemSettings::dark() } else { FixedSystemSettings::light() };
    apply_system_settings(Arc::new(settings), 1.0);
    host.run_until_idle().expect("the page settles after the theme swap");
}

/// `(element.<property> as SolidColorBrush).Color` (`AssertEx.AssertHasColor`).
fn brush_color(element: &DependencyObject, property: u32) -> Color {
    match element.get_value(PropertyIndex(property)) {
        Value::Object(brush) => uno_props::SolidColorBrush::color(&brush).expect("a SolidColorBrush"),
        other => panic!("not a SolidColorBrush: {other:?}"),
    }
}

fn named(root: &Strong<DependencyObject>, name: &str) -> Strong<DependencyObject> {
    FrameworkElement::find_name(root, name).unwrap_or_else(|| panic!("no {name}"))
}

/// Uno `When_Theme_Changed_ContentControl`: an unstyled ContentControl's Foreground is the
/// framework default text brush (`DefaultTextForegroundThemeBrush`, generic.xaml), Black in Light
/// and White after the swap. `UnitTestsApp` has no XamlControlsResources, so neither does this.
#[test]
fn when_theme_changed_content_control() {
    let mut host = HeadlessHost::new(800.0, 600.0, 1.0).expect("headless host");
    let control = ContentControl::create();
    ContentControl::set_content(&control, Value::Str("Unstyled control".into())).expect("Content");
    host.set_content(host_view(&control)).expect("content");
    host.run_until_idle().expect("idle");
    assert_eq!(brush_color(&control, PROP_CONTROL_FOREGROUND), BLACK);

    swap_system_theme(&mut host, true);
    assert_eq!(brush_color(&control, PROP_CONTROL_FOREGROUND), WHITE);
}

/// Uno `When_Theme_Changed_From_Setter`: a Button's Foreground comes from its default style's
/// `{ThemeResource ButtonForeground}` setter and follows the swap. Translated: the port's default
/// Button style is the Fluent one (WinUI generic.xaml and the Fluent style share the setter;
/// XamlControlsResources resolves it to `TextFillColorPrimaryBrush`, #E4000000 Light, White Dark),
/// where `UnitTestsApp`'s pre-Fluent generic.xaml resolves Black.
#[test]
fn when_theme_changed_from_setter() {
    let (mut host, button) = load_page(&format!(r#"<Button {XMLNS} Content="Bu'on" />"#));
    assert_eq!(brush_color(&button, PROP_CONTROL_FOREGROUND), Color { a: 0xE4, r: 0, g: 0, b: 0 });

    swap_system_theme(&mut host, true);
    assert_eq!(brush_color(&button, PROP_CONTROL_FOREGROUND), WHITE);
}

/// `ThemeResource_Themed_Color_Page.xaml` (its `ThemeResource_Themed_Color.xaml` source
/// dictionary inlined as the page resources).
fn themed_color_page() -> String {
    format!(
        r#"<Page {XMLNS} Background="{{ThemeResource ApplicationPageBackgroundThemeBrush}}">
	<Page.Resources>
		<ResourceDictionary>
			<ResourceDictionary.ThemeDictionaries>
				<ResourceDictionary x:Key="Light">
					<Color x:Key="UnremarkableColor">LightBlue</Color>
				</ResourceDictionary>
				<ResourceDictionary x:Key="Dark">
					<Color x:Key="UnremarkableColor">DarkBlue</Color>
				</ResourceDictionary>
			</ResourceDictionary.ThemeDictionaries>
			<SolidColorBrush x:Key="UnremarkableColorBrush" Color="{{ThemeResource UnremarkableColor}}" />
		</ResourceDictionary>
	</Page.Resources>
	<Grid>
		<Border x:Name="TestBorder" Background="{{ThemeResource UnremarkableColorBrush}}" />
		<Button x:Name="TestButton" Content="Press here">
			<Button.Style>
				<Style TargetType="Button">
					<Setter Property="Foreground" Value="Peru" />
				</Style>
			</Button.Style>
		</Button>
	</Grid>
</Page>"#
    )
}

/// Uno `When_Theme_Changed_Default_Style_Overridden`: a page Style setting Foreground="Peru"
/// replaces the default style's ThemeResource Foreground and keeps it across the swap.
#[test]
fn when_theme_changed_default_style_overridden() {
    let (mut host, page) = load_page(&themed_color_page());
    let button = named(&page, "TestButton");
    assert_eq!(brush_color(&button, PROP_CONTROL_FOREGROUND), PERU);

    swap_system_theme(&mut host, true);
    assert_eq!(brush_color(&button, PROP_CONTROL_FOREGROUND), PERU);
}

/// Uno `ThemeResource_When_Setter_Override_From_Visual_Parent`: the page's implicit ToggleButton
/// style sets `Foreground="{ThemeResource ButtonForegroundThemeBrush}"`, and the Grid holding the
/// ToggleButton overrides that key with Red; the template's TextBlock (TemplateBinding Foreground)
/// shows Red, because the setter value resolves from the visual parent.
#[test]
fn theme_resource_when_setter_override_from_visual_parent() {
    let xaml = format!(
        r#"<Page {XMLNS} Background="{{ThemeResource ApplicationPageBackgroundThemeBrush}}">
	<Page.Resources>
		<Style TargetType="ToggleButton">
			<Setter Property="Foreground" Value="{{ThemeResource ButtonForegroundThemeBrush}}" />
			<Setter Property="Template">
				<Setter.Value>
					<ControlTemplate TargetType="ToggleButton">
						<Grid>
							<TextBlock x:Name="MarkTextBlock" Text="42" Tag="{{ThemeResource ButtonForegroundThemeBrush}}" Foreground="{{TemplateBinding Foreground}}" />
						</Grid>
					</ControlTemplate>
				</Setter.Value>
			</Setter>
		</Style>
	</Page.Resources>
	<Grid>
		<Grid.Resources>
			<SolidColorBrush x:Key="ButtonForegroundThemeBrush" Color="Red" />
		</Grid.Resources>
		<ToggleButton x:Name="SubjectToggleButton" Margin="10" IsChecked="True" />
	</Grid>
</Page>"#
    );
    let (_host, page) = load_page(&xaml);
    let toggle = named(&page, "SubjectToggleButton");
    let tb = Control::get_template_child(&toggle, "MarkTextBlock").expect("MarkTextBlock");
    assert_eq!(brush_color(&tb, PROP_TEXTBLOCK_FOREGROUND), RED);
}

/// Uno `ThemeResource_When_Setter_Override_State_From_Visual_Parent`: the Checked state's
/// `{ThemeResource ButtonForegroundThemeBrush}` setter resolves from the ToggleButton's visual
/// parent (Orange), not the application theme.
#[test]
fn theme_resource_when_setter_override_state_from_visual_parent() {
    let xaml = format!(
        r#"<Page {XMLNS} Background="{{ThemeResource ApplicationPageBackgroundThemeBrush}}">
	<Page.Resources>
		<Style TargetType="ToggleButton">
			<Setter Property="Template">
				<Setter.Value>
					<ControlTemplate TargetType="ToggleButton">
						<StackPanel>
							<VisualStateManager.VisualStateGroups>
								<VisualStateGroup x:Name="CommonStates">
									<VisualState x:Name="Normal" />
									<VisualState x:Name="Pressed" />
									<VisualState x:Name="PointerOver" />
									<VisualState x:Name="Checked">
										<VisualState.Setters>
											<Setter Target="MarkTextBlock.Foreground" Value="{{ThemeResource ButtonForegroundThemeBrush}}" />
										</VisualState.Setters>
									</VisualState>
								</VisualStateGroup>
							</VisualStateManager.VisualStateGroups>
							<TextBlock x:Name="MarkTextBlock" Text="42" Foreground="Black" />
						</StackPanel>
					</ControlTemplate>
				</Setter.Value>
			</Setter>
		</Style>
	</Page.Resources>
	<Grid>
		<Grid.Resources>
			<SolidColorBrush x:Key="ButtonForegroundThemeBrush" Color="Orange" />
		</Grid.Resources>
		<ToggleButton x:Name="SubjectToggleButton" Margin="10" />
	</Grid>
</Page>"#
    );
    let (mut host, page) = load_page(&xaml);
    let toggle = named(&page, "SubjectToggleButton");
    assert!(VisualStateManager::go_to_state(&toggle, "Checked", false), "GoToState(Checked)");
    host.run_until_idle().expect("idle");
    let tb = Control::get_template_child(&toggle, "MarkTextBlock").expect("MarkTextBlock");
    assert_eq!(brush_color(&tb, PROP_TEXTBLOCK_FOREGROUND), ORANGE);
}

/// Uno `When_VisualState_Setter_Value`: the checked ToggleButton's Checked state sets
/// `MarkTextBlock.Foreground` to `{ThemeResource ButtonForegroundThemeBrush}`; the value is at
/// animation precedence (`DependencyPropertyValuePrecedences.Animations`) and follows each swap.
#[test]
fn when_visual_state_setter_value() {
    let xaml = format!(
        r#"<Page {XMLNS} Background="{{ThemeResource ApplicationPageBackgroundThemeBrush}}">
	<Page.Resources>
		<Style TargetType="ToggleButton" x:Key="MyToggleButtonStyle">
			<Setter Property="Template">
				<Setter.Value>
					<ControlTemplate TargetType="ToggleButton">
						<Grid>
							<VisualStateManager.VisualStateGroups>
								<VisualStateGroup x:Name="CommonStates">
									<VisualState x:Name="Normal" />
									<VisualState x:Name="Pressed" />
									<VisualState x:Name="PointerOver" />
									<VisualState x:Name="Checked">
										<VisualState.Setters>
											<Setter Target="MarkTextBlock.Foreground" Value="{{ThemeResource ButtonForegroundThemeBrush}}" />
										</VisualState.Setters>
									</VisualState>
									<VisualState x:Name="CheckedPressed">
										<VisualState.Setters>
											<Setter Target="MarkTextBlock.Foreground" Value="{{ThemeResource ButtonForegroundThemeBrush}}" />
										</VisualState.Setters>
									</VisualState>
									<VisualState x:Name="CheckedPointerOver">
										<VisualState.Setters>
											<Setter Target="MarkTextBlock.Foreground" Value="{{ThemeResource ButtonForegroundThemeBrush}}" />
										</VisualState.Setters>
									</VisualState>
								</VisualStateGroup>
							</VisualStateManager.VisualStateGroups>
							<TextBlock x:Name="MarkTextBlock" Text="ooo" Foreground="{{ThemeResource ButtonDisabledForegroundThemeBrush}}" />
						</Grid>
					</ControlTemplate>
				</Setter.Value>
			</Setter>
		</Style>
	</Page.Resources>
	<Grid>
		<ToggleButton x:Name="SubjectToggleButton" Style="{{StaticResource MyToggleButtonStyle}}" Margin="10" IsChecked="True" />
	</Grid>
</Page>"#
    );
    let (mut host, page) = load_page(&xaml);
    let toggle = named(&page, "SubjectToggleButton");
    let tb = Control::get_template_child(&toggle, "MarkTextBlock").expect("MarkTextBlock");
    let foreground = PropertyIndex(PROP_TEXTBLOCK_FOREGROUND);

    assert_eq!(brush_color(&tb, PROP_TEXTBLOCK_FOREGROUND), BLACK);
    assert!(tb.is_animated(foreground), "Animations precedence");
    for (dark, expected) in [(true, WHITE), (false, BLACK), (true, WHITE), (false, BLACK)] {
        swap_system_theme(&mut host, dark);
        assert_eq!(brush_color(&tb, PROP_TEXTBLOCK_FOREGROUND), expected, "dark={dark}");
        assert!(tb.is_animated(foreground), "Animations precedence, dark={dark}");
    }
}

/// Uno `When_VisualState_Setter_Value_Complex_Path`: the Checked state's setter targets
/// `MarkEllipse.(Shape.Stroke).(SolidColorBrush.Color)` with a themed Color from the page's theme
/// dictionaries, DarkGreen in Light and LightGreen in Dark, across swaps.
#[test]
fn when_visual_state_setter_value_complex_path() {
    let complex = "MarkEllipse.(Shape.Stroke).(SolidColorBrush.Color)";
    let states = ["Checked", "CheckedPressed", "CheckedPointerOver"]
        .map(|state| {
            format!(
                r#"<VisualState x:Name="{state}">
					<VisualState.Setters>
						<Setter Target="{complex}" Value="{{ThemeResource PleasingGreenStrokeColor}}" />
					</VisualState.Setters>
				</VisualState>"#
            )
        })
        .join("\n");
    let xaml = format!(
        r#"<Page {XMLNS} Background="{{ThemeResource ApplicationPageBackgroundThemeBrush}}">
	<Page.Resources>
		<ResourceDictionary>
			<ResourceDictionary.ThemeDictionaries>
				<ResourceDictionary x:Key="Light">
					<Color x:Key="PleasingGreenStrokeColor">DarkGreen</Color>
				</ResourceDictionary>
				<ResourceDictionary x:Key="Dark">
					<Color x:Key="PleasingGreenStrokeColor">LightGreen</Color>
				</ResourceDictionary>
			</ResourceDictionary.ThemeDictionaries>
			<Style TargetType="ToggleButton" x:Key="MyToggleButtonEllipseStyle">
				<Setter Property="Template">
					<Setter.Value>
						<ControlTemplate TargetType="ToggleButton">
							<Grid>
								<VisualStateManager.VisualStateGroups>
									<VisualStateGroup x:Name="CommonStates">
										<VisualState x:Name="Normal" />
										<VisualState x:Name="Pressed" />
										<VisualState x:Name="PointerOver" />
										{states}
									</VisualStateGroup>
								</VisualStateManager.VisualStateGroups>
								<Border HorizontalAlignment="Center" VerticalAlignment="Center" Background="Transparent">
									<Ellipse x:Name="MarkEllipse" Width="60" Height="25" Stroke="Gray" StrokeThickness="4" />
								</Border>
							</Grid>
						</ControlTemplate>
					</Setter.Value>
				</Setter>
			</Style>
		</ResourceDictionary>
	</Page.Resources>
	<Grid>
		<ToggleButton x:Name="SubjectToggleButton" Style="{{StaticResource MyToggleButtonEllipseStyle}}" Margin="10" IsChecked="True" />
	</Grid>
</Page>"#
    );
    let (mut host, page) = load_page(&xaml);
    let toggle = named(&page, "SubjectToggleButton");
    let ellipse = Control::get_template_child(&toggle, "MarkEllipse").expect("MarkEllipse");

    assert_eq!(brush_color(&ellipse, PROP_SHAPE_STROKE), DARK_GREEN);
    for (dark, expected) in [(true, LIGHT_GREEN), (false, DARK_GREEN), (true, LIGHT_GREEN), (false, DARK_GREEN)] {
        swap_system_theme(&mut host, dark);
        assert_eq!(brush_color(&ellipse, PROP_SHAPE_STROKE), expected, "dark={dark}");
    }
}

// --- Given_ResourceDictionary rows -------------------------------------------------------

/// Uno `Given_ResourceDictionary.When_App_RequestedTheme_Matches_Default_InternalRequestedTheme_ThemesActive_Syncs`:
/// an explicit `Application.RequestedTheme = Dark` (App.xaml `RequestedTheme="Dark"`) moves the
/// resolution leaf's active theme to Dark, so an indexer lookup on a Light/Dark theme dictionary
/// returns the Dark entry.
#[test]
fn when_app_requested_theme_matches_default_internal_requested_theme_themes_active_syncs() {
    use uno_props::{SolidColorBrush, StructValue, Theme};
    use uno_styling::{Application, ResourceDictionary};
    Application::set_requested_theme(1).expect("RequestedTheme = ApplicationTheme.Dark");
    assert!(Application::explicit_requested_theme().is_some(), "IsThemeSetExplicitly");
    assert_eq!(uno_props::theming::base_theme(), Theme::Dark, "The resolution leaf must follow Application.RequestedTheme.");

    let brush = |color: Color| {
        let brush = SolidColorBrush::create();
        brush.set_value(PropertyIndex(uno_meta::tables::PROP_SOLIDCOLORBRUSH_COLOR), Value::Struct(StructValue::Color(color))).expect("Color");
        Value::Object(brush)
    };
    let rd = ResourceDictionary::create();
    let light = ResourceDictionary::create();
    ResourceDictionary::insert(&light, "Brushie".into(), brush(WHITE));
    let dark = ResourceDictionary::create();
    ResourceDictionary::insert(&dark, "Brushie".into(), brush(BLACK));
    ResourceDictionary::add_theme_dictionary(&rd, "Light", light).expect("ThemeDictionaries[Light]");
    ResourceDictionary::add_theme_dictionary(&rd, "Dark", dark).expect("ThemeDictionaries[Dark]");

    // `rd["Brushie"]`: the indexer resolves against the active theme.
    let found = ResourceDictionary::lookup(&rd, &"Brushie".into(), uno_props::theming::base_theme(), false).expect("rd[Brushie]");
    let Value::Object(found) = found else { panic!("a brush") };
    assert_eq!(
        SolidColorBrush::color(&found),
        Some(BLACK),
        "ThemeDictionary lookup should return the Dark entry when Application.RequestedTheme=Dark."
    );
}

/// Uno `Given_ResourceDictionary.When_Implicit_Style_From_Code`: `Test_Control`'s
/// `UserControl.Resources` implicit `RadioButton` style is reachable from code by type key.
/// The page is the upstream `Test_Control.xaml` resources' implicit RadioButton style (the
/// row's only subject), without `x:Class`.
#[test]
fn when_implicit_style_from_code() {
    use uno_meta::metadata_api::TypeIndex;
    use uno_meta::tables::{PROP_FRAMEWORKELEMENT_RESOURCES, TYPE_RADIOBUTTON};
    use uno_props::Theme;
    use uno_styling::resource_dictionary::ResourceKey;
    use uno_styling::{ResourceDictionary, Style};
    let control = support::load(&format!(
        r#"<UserControl {XMLNS}>
	<UserControl.Resources>
		<SolidColorBrush x:Key="LocalColorBrush" Color="Linen" />
		<x:String x:Key="MultilevelString1">OuterVisualTree</x:String>
		<!--Implicit RadioButton style-->
		<Style TargetType="RadioButton">
			<Setter Property="Tag" Value="OuterTreeImplicit" />
		</Style>
		<x:Double x:Key="OuterTreeDoubleValue">105.5</x:Double>
	</UserControl.Resources>
	<Grid />
</UserControl>"#
    ));
    let Value::Object(resources) = control.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES)) else {
        panic!("control.Resources");
    };
    let key = ResourceKey::type_key(TypeIndex(TYPE_RADIOBUTTON));
    assert!(ResourceDictionary::contains_key(&resources, &key, Theme::Light, false));
    match ResourceDictionary::lookup(&resources, &key, Theme::Light, false) {
        Some(Value::Object(style)) => assert!(Style::is_style(&style), "control.Resources[typeof(RadioButton)] as Style"),
        other => panic!("control.Resources[typeof(RadioButton)] is {other:?}"),
    }
}
