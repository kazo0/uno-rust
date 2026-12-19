//! XAML-built `ResourceDictionary` suite (XAML-04): keyed and type-keyed entries, theme and
//! merged dictionaries (inline and `Source`), lazy entries, element-form `StaticResource` /
//! `ThemeResource`, and forward `{StaticResource}` references such as Fluent's `BasedOn`.

use std::ffi::c_void;

use uno_base::Strong;
use uno_imaging::{PackagePath, install_package_provider};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_BORDER_BACKGROUND, TYPE_BORDER, TYPE_SOLIDCOLORBRUSH};
use uno_props::{DependencyObject, SolidColorBrush, Theme, Value};
use uno_styling::{Application, ResourceDictionary, ResourceKey, Setter, SetterBaseCollection, Style};
use uno_types::Color;
use uno_xaml::loader::{install_styling_loader, load_dictionary_from_string, load_dictionary_from_uri};

const ROOT_NS: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;

const RED: Color = Color { a: 0xFF, r: 0xFF, g: 0x00, b: 0x00 };
const GREEN: Color = Color { a: 0xFF, r: 0x00, g: 0x80, b: 0x00 };
const BLUE: Color = Color { a: 0xFF, r: 0x00, g: 0x00, b: 0xFF };

fn dictionary(body: &str) -> Strong<DependencyObject> {
    let text = format!("<ResourceDictionary {ROOT_NS}>{body}</ResourceDictionary>");
    load_dictionary_from_string(&text, None).expect("dictionary loads")
}

fn get(dictionary: &Strong<DependencyObject>, key: impl Into<ResourceKey>, theme: Theme) -> Option<Value> {
    ResourceDictionary::lookup(dictionary, &key.into(), theme, false)
}

fn object(value: Option<Value>) -> Strong<DependencyObject> {
    match value {
        Some(Value::Object(object)) => object,
        other => panic!("expected an object entry, got {other:?}"),
    }
}

fn color(value: Option<Value>) -> Option<Color> {
    SolidColorBrush::color(&object(value))
}

#[test]
fn x_key_entries_insert_under_string_keys() {
    let d = dictionary(
        r#"<SolidColorBrush x:Key="Accent" Color="Red"/><x:Double x:Key="Size">14</x:Double><Thickness x:Key="Pad">8,5,8,6</Thickness>"#,
    );
    assert_eq!(color(get(&d, "Accent", Theme::Light)), Some(RED));
    assert_eq!(get(&d, "Size", Theme::Light), Some(Value::F64(14.0)));
    assert!(matches!(get(&d, "Pad", Theme::Light), Some(Value::Struct(_))));
    assert_eq!(get(&d, "Missing", Theme::Light), None);
}

#[test]
fn type_key_for_implicit_styles_and_plain_elements() {
    let d = dictionary(
        r#"<Style TargetType="Border"><Setter Property="Background" Value="Blue"/></Style><SolidColorBrush Color="Green"/>"#,
    );
    let style = object(get(&d, ResourceKey::type_key(TypeIndex(TYPE_BORDER)), Theme::Light));
    assert!(Style::is_style(&style));
    assert_eq!(Style::target_type(&style), Some(TypeIndex(TYPE_BORDER)));
    let setter = SetterBaseCollection::get_at(&Style::setters(&style), 0).expect("setter");
    assert_eq!(Setter::property(&setter), Some(PropertyIndex(PROP_BORDER_BACKGROUND)));
    assert_eq!(color(Some(Setter::value(&setter))), Some(BLUE), "Setter.Value converts against Setter.Property");
    assert_eq!(color(get(&d, ResourceKey::type_key(TypeIndex(TYPE_SOLIDCOLORBRUSH)), Theme::Light)), Some(GREEN));
}

#[test]
fn theme_dictionary_entries_follow_the_requested_theme() {
    let d = dictionary(
        r#"<ResourceDictionary.ThemeDictionaries>
             <ResourceDictionary x:Key="Light"><SolidColorBrush x:Key="Fill" Color="Red"/></ResourceDictionary>
             <ResourceDictionary x:Key="Dark"><SolidColorBrush x:Key="Fill" Color="Blue"/></ResourceDictionary>
           </ResourceDictionary.ThemeDictionaries>"#,
    );
    assert!(ResourceDictionary::theme_dictionary(&d, "Light").is_some());
    assert_eq!(color(get(&d, "Fill", Theme::Light)), Some(RED));
    assert_eq!(color(get(&d, "Fill", Theme::Dark)), Some(BLUE));
}

#[test]
fn merged_dictionary_children_are_merged_last_first() {
    let d = dictionary(
        r#"<ResourceDictionary.MergedDictionaries>
             <ResourceDictionary><SolidColorBrush x:Key="Fill" Color="Red"/><SolidColorBrush x:Key="Only" Color="Green"/></ResourceDictionary>
             <ResourceDictionary><SolidColorBrush x:Key="Fill" Color="Blue"/></ResourceDictionary>
           </ResourceDictionary.MergedDictionaries>"#,
    );
    assert_eq!(ResourceDictionary::merged_count(&d), 2);
    assert_eq!(color(get(&d, "Fill", Theme::Light)), Some(BLUE));
    assert_eq!(color(get(&d, "Only", Theme::Light)), Some(GREEN));
}

fn package(_ctx: *mut c_void, path: &PackagePath) -> Option<&'static str> {
    match path.as_str() {
        "App/Dict.xaml" => Some(
            r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"><SolidColorBrush x:Key="FromSource" Color="Green"/><Style TargetType="Border"/></ResourceDictionary>"#,
        ),
        "App/Relative.xaml" => Some(
            r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"><ResourceDictionary.MergedDictionaries><ResourceDictionary Source="Dict.xaml"/></ResourceDictionary.MergedDictionaries></ResourceDictionary>"#,
        ),
        "App/Cycle.xaml" => Some(
            r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
  <ResourceDictionary.MergedDictionaries><ResourceDictionary Source="ms-appx:///App/Cycle.xaml"/></ResourceDictionary.MergedDictionaries>
</ResourceDictionary>"#,
        ),
        "App/Page.xaml" => Some(
            r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Background="Red"/>"#,
        ),
        _ => None,
    }
}

#[test]
fn merged_dictionary_source_loads_through_the_package_provider() {
    install_package_provider(std::ptr::null_mut(), package);
    let d = dictionary(
        r#"<ResourceDictionary.MergedDictionaries><ResourceDictionary Source="ms-appx:///App/Dict.xaml"/></ResourceDictionary.MergedDictionaries>"#,
    );
    assert_eq!(color(get(&d, "FromSource", Theme::Light)), Some(GREEN));
    assert!(get(&d, ResourceKey::type_key(TypeIndex(TYPE_BORDER)), Theme::Light).is_some(), "type keys load too");

    let relative = load_dictionary_from_uri("ms-appx:///App/Relative.xaml").expect("relative Source resolves");
    assert_eq!(color(get(&relative, "FromSource", Theme::Light)), Some(GREEN));
}

#[test]
fn merged_dictionary_source_cycle_is_a_positioned_error() {
    install_package_provider(std::ptr::null_mut(), package);
    let error = load_dictionary_from_uri("ms-appx:///App/Cycle.xaml").err().expect("a dictionary cannot merge itself");
    assert_eq!(error.position().line, 2, "{error}");
}

#[test]
fn lazy_entries_materialise_on_first_lookup() {
    // The entry refers to a key the dictionary does not have yet: a lazy entry only resolves
    // it when first looked up.
    let d = dictionary(r#"<SolidColorBrush x:Key="Late" Color="{StaticResource LateColor}"/>"#);
    ResourceDictionary::insert(&d, ResourceKey::string("LateColor"), Value::Struct(uno_props::StructValue::Color(GREEN)));
    let first = object(get(&d, "Late", Theme::Light));
    assert_eq!(SolidColorBrush::color(&first), Some(GREEN));
    assert!(first.ptr_eq(&object(get(&d, "Late", Theme::Light))), "shared entries materialise once");
}

#[test]
fn lazy_not_shared_entries_build_a_fresh_value_per_lookup() {
    let d = dictionary(r#"<SolidColorBrush x:Key="Fresh" x:Shared="False" Color="Red"/>"#);
    let first = object(get(&d, "Fresh", Theme::Light));
    let second = object(get(&d, "Fresh", Theme::Light));
    assert!(!first.ptr_eq(&second));
}

#[test]
fn static_resource_element_aliases_another_key_in_the_same_dictionary() {
    let d = dictionary(
        r#"<StaticResource x:Key="AccentButtonBackground" ResourceKey="AccentFill"/>
           <SolidColorBrush x:Key="AccentFill" Color="Green"/>"#,
    );
    let alias = object(get(&d, "AccentButtonBackground", Theme::Light));
    assert!(alias.ptr_eq(&object(get(&d, "AccentFill", Theme::Light))));
}

#[test]
fn static_resource_element_inside_a_theme_dictionary_resolves_against_the_outer_dictionary() {
    let d = dictionary(
        r#"<ResourceDictionary.ThemeDictionaries>
             <ResourceDictionary x:Key="Default"><StaticResource x:Key="ButtonFill" ResourceKey="Base"/></ResourceDictionary>
           </ResourceDictionary.ThemeDictionaries>
           <SolidColorBrush x:Key="Base" Color="Red"/>"#,
    );
    assert_eq!(color(get(&d, "ButtonFill", Theme::Light)), Some(RED));
}

#[test]
fn theme_resource_element_follows_the_active_theme() {
    let d = dictionary(
        r#"<ResourceDictionary.ThemeDictionaries>
             <ResourceDictionary x:Key="Light"><SolidColorBrush x:Key="Fill" Color="Red"/></ResourceDictionary>
             <ResourceDictionary x:Key="Dark"><SolidColorBrush x:Key="Fill" Color="Blue"/></ResourceDictionary>
           </ResourceDictionary.ThemeDictionaries>
           <ThemeResource x:Key="Alias" ResourceKey="Fill"/>"#,
    );
    assert_eq!(color(get(&d, "Alias", Theme::Light)), Some(RED));
    assert_eq!(color(get(&d, "Alias", Theme::Dark)), Some(BLUE));
}

#[test]
fn forward_based_on_resolves_a_style_defined_later() {
    let d = dictionary(
        r#"<Style x:Key="AccentButtonStyle" TargetType="Button" BasedOn="{StaticResource DefaultButtonStyle}"/>
           <Style x:Key="DefaultButtonStyle" TargetType="Button"/>
           <Style TargetType="Button" BasedOn="{StaticResource DefaultButtonStyle}"/>"#,
    );
    let accent = object(get(&d, "AccentButtonStyle", Theme::Light));
    let default = object(get(&d, "DefaultButtonStyle", Theme::Light));
    assert!(Style::based_on(&accent).expect("BasedOn").ptr_eq(&default));
}

#[test]
fn duplicate_keys_are_a_positioned_error() {
    let error = load_dictionary_from_string(
        &format!("<ResourceDictionary {ROOT_NS}>\n<x:Double x:Key=\"A\">1</x:Double>\n<x:Double x:Key=\"A\">2</x:Double>\n</ResourceDictionary>"),
        None,
    )
    .err().expect("duplicate key");
    assert_eq!(error.position().line, 3, "{error}");
}

#[test]
fn element_resources_scope_static_resources_of_children() {
    let root = uno_xaml::XamlReader::load(
        &format!(
            r#"<Border {ROOT_NS}><Border.Resources><SolidColorBrush x:Key="Fill" Color="Green"/></Border.Resources><Border Background="{{StaticResource Fill}}"/></Border>"#
        ),
        None,
    )
    .expect("loads");
    let child = uno_element::Border::child(&root).expect("child");
    assert_eq!(SolidColorBrush::color(&object(Some(child.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))))), Some(GREEN));
}

#[test]
fn application_load_component_goes_through_the_loader_seam() {
    install_package_provider(std::ptr::null_mut(), package);
    install_styling_loader();
    let page = Application::load_component("ms-appx:///App/Page.xaml").expect("loads");
    assert_eq!(page.type_index(), TypeIndex(TYPE_BORDER));
    let error = Application::load_component("ms-appx:///App/Missing.xaml").err().expect("missing file");
    assert!(error.to_string().contains("Missing.xaml"), "{error}");
}

// --- Ported: Uno Given_ResourceDictionary (XAML-backed rows) -----------------------------
//
// The upstream tests load Uno's compiled test app (`UnitTestsApp.App`, `Test_Control`,
// `Test_Page_Other`). Here the same XAML goes through the runtime loader. The fixtures are the
// pinned files from `src/Uno.UI.UnitTests/App`, trimmed of entries that need test-only host
// types (`views:MyPoco`, `Subclassed_Dictionary`, `{CustomResource}`); every asserted key is
// kept verbatim.

const APP_XAML: &str = r#"<Application x:Class="UnitTestsApp.App"
			 xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
			 xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
			 xmlns:win="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
			 xmlns:not_win="http://uno.ui/not_win"
			 xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"
			 mc:Ignorable="not_win">
	<Application.Resources>
		<ResourceDictionary>
			<ResourceDictionary.MergedDictionaries>
				<not_win:ResourceDictionary Source="Xaml/Test_Dictionary.xaml" />
				<win:ResourceDictionary Source="App/Xaml/Test_Dictionary.xaml" />
				<ResourceDictionary>
					<ResourceDictionary.MergedDictionaries>
						<ResourceDictionary>
							<SolidColorBrush x:Key="HangingOutInRecursiveMergedColorBrush" Color="DarkMagenta" />
						</ResourceDictionary>
					</ResourceDictionary.MergedDictionaries>
					<SolidColorBrush x:Key="JustHangingOutInMergedDictColorBrush" Color="Maroon" />
					<SolidColorBrush x:Key="HangingOutTooColorBrush" Color="Magenta" />
					<SolidColorBrush x:Name="CadetColorBrush" Color="CadetBlue" />
				</ResourceDictionary>
			</ResourceDictionary.MergedDictionaries>
			<ResourceDictionary.ThemeDictionaries>
				<ResourceDictionary x:Key="Light">
					<SolidColorBrush x:Key="LucrativeColorBrush" Color="Azure" />
					<x:String x:Key="ThemedString1">ApplicationLevelLight</x:String>
				</ResourceDictionary>
			</ResourceDictionary.ThemeDictionaries>
			<x:String x:Key="MultilevelString1">ApplicationLevel</x:String>
			<x:String x:Key="MultilevelString2">ApplicationLevel</x:String>
			<Style TargetType="RadioButton">
				<Setter Property="Tag" Value="AppLevelImplicit" />
				<Setter Property="Background">
					<Setter.Value>
						<StaticResource ResourceKey="RedoubtableColorBrush" />
					</Setter.Value>
				</Setter>
			</Style>
			<SolidColorBrush x:Name="AliceTheColorBrush" Color="AliceBlue" />
			<Color x:Key="RedoubtableColor">OliveDrab</Color>
			<SolidColorBrush x:Key="RedoubtableColorBrush" Color="{StaticResource RedoubtableColor}" />
			<StaticResource x:Key="AccentColorAlias" ResourceKey="SystemAccentColor" />
		</ResourceDictionary>
	</Application.Resources>
</Application>"#;

const TEST_DICTIONARY: &str = r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
					xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
	<ResourceDictionary.MergedDictionaries>
		<ResourceDictionary Source="Test_Dictionary_Inner.xaml" />
	</ResourceDictionary.MergedDictionaries>
	<ResourceDictionary.ThemeDictionaries>
		<ResourceDictionary x:Key="Light">
			<SolidColorBrush x:Key="PlayfulColorBrush" Color="RosyBrown" />
			<Color x:Key="ReferenceInSameDictionaryColor">Sienna</Color>
			<SolidColorBrush x:Key="ReferenceInSameDictionaryColorBrush" Color="{StaticResource ReferenceInSameDictionaryColor}" />
			<SolidColorBrush x:Key="LexicallyBackwardColorBrush" Color="{StaticResource LexicallyForwardColor}" />
			<Color x:Key="LexicallyForwardColor">Coral</Color>
		</ResourceDictionary>
		<ResourceDictionary x:Key="Dark" Source="Test_Dictionary_Theme.xaml" />
	</ResourceDictionary.ThemeDictionaries>
	<x:String x:Key="GlobalCoordinates">11.22, 33</x:String>
	<Style TargetType="Button" x:Key="ExplicitButtonStyle">
		<Setter Property="FontSize" Value="{StaticResource GoodSize}" />
		<Setter Property="BorderThickness" Value="{StaticResource thicc}" />
	</Style>
	<x:Double x:Key="GoodSize">33</x:Double>
	<SolidColorBrush x:Key="SuperiorColorBrush" Color="MediumSpringGreen" />
	<Style TargetType="CheckBox">
		<Setter Property="Foreground" Value="LightGoldenrodYellow" />
		<Setter Property="Width" Value="{StaticResource DoubleOrNothing}" />
	</Style>
	<x:Double x:Key="DoubleOrNothing">256</x:Double>
	<GridLength x:Key="GridLength256">256</GridLength>
	<StaticResource x:Key="ResourceKeyLocalReference" ResourceKey="SuperiorColorBrush" />
	<ControlTemplate x:Key="TemplateUsingStaticResourceAlias" TargetType="Button">
		<Grid>
			<TextBlock Foreground="{ThemeResource ResourceKeyLocalReference}" />
		</Grid>
	</ControlTemplate>
	<SolidColorBrush x:Key="Resource With Space In Key" Color="SlateBlue" />
</ResourceDictionary>"#;

const TEST_DICTIONARY_INNER: &str = r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
					xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
	<ResourceDictionary.ThemeDictionaries>
		<ResourceDictionary x:Key="Default">
			<SolidColorBrush x:Key="MediocreColorBrush" Color="LemonChiffon" />
		</ResourceDictionary>
	</ResourceDictionary.ThemeDictionaries>
	<SolidColorBrush x:Key="StrangeColorBrush" Color="Gainsboro" />
	<Thickness x:Key="thicc">1,2,3,4</Thickness>
</ResourceDictionary>"#;

const TEST_DICTIONARY_THEME: &str = r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
					xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
	<SolidColorBrush x:Key="MoodyColorBrush" Color="DarkKhaki" />
	<SolidColorBrush x:Key="PlayfulColorBrush" Color="SandyBrown" />
	<x:String x:Key="ThemedString1">ApplicationMergedDark</x:String>
</ResourceDictionary>"#;

const TEST_DICTIONARY_ABS: &str = r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
					xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
					xmlns:win="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
					xmlns:ext="using:Uno.UI.Tests.ViewLibrary">
	<SolidColorBrush x:Key="BituminousColorBrush" Color="SlateGray" />
</ResourceDictionary>"#;

/// `Test_Control.xaml`'s resource-bearing elements.
const TEST_CONTROL: &str = r#"<UserControl xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
			 xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
	<UserControl.Resources>
		<SolidColorBrush x:Key="LocalColorBrush" Color="Linen" />
		<x:String x:Key="MultilevelString1">OuterVisualTree</x:String>
	</UserControl.Resources>
	<Grid x:Name="topGrid">
		<Grid x:Name="TestGrid">
			<Grid.Resources>
				<ResourceDictionary>
					<SolidColorBrush x:Key="LocalToGridColorBrush" Color="LimeGreen" />
				</ResourceDictionary>
			</Grid.Resources>
		</Grid>
	</Grid>
</UserControl>"#;

fn test_app_package(_ctx: *mut c_void, path: &PackagePath) -> Option<&'static str> {
    match path.as_str() {
        "App/App.xaml" => Some(APP_XAML),
        "App/Xaml/Test_Dictionary.xaml" => Some(TEST_DICTIONARY),
        "App/Xaml/Test_Dictionary_Inner.xaml" => Some(TEST_DICTIONARY_INNER),
        "App/Xaml/Test_Dictionary_Theme.xaml" => Some(TEST_DICTIONARY_THEME),
        "Uno.UI.Tests.ViewLibrary/Themes/More/Test_Dictionary_Abs.xaml" => Some(TEST_DICTIONARY_ABS),
        _ => None,
    }
}

fn named(name: &str) -> Color {
    uno_types::color_from_string(name).expect("known color")
}

/// `UnitTestsApp.App.EnsureApplication()`: App.xaml loaded into `Application.Current`.
fn ensure_application() -> Strong<DependencyObject> {
    install_package_provider(std::ptr::null_mut(), test_app_package);
    install_styling_loader();
    let app = Application::current();
    if Application::existing_resources().is_none() {
        Application::load_component_into(&app, "ms-appx:///App/App.xaml").expect("App.xaml loads");
    }
    Application::resources()
}

fn assert_contains_color_brush(dictionary: &Strong<DependencyObject>, key: &str, expected: &str) {
    assert_eq!(color(get(dictionary, key, Theme::Light)), Some(named(expected)), "{key}");
}

fn source_dictionary(uri: &str) -> Strong<DependencyObject> {
    install_package_provider(std::ptr::null_mut(), test_app_package);
    install_styling_loader();
    let rd = ResourceDictionary::create();
    ResourceDictionary::set_source(&rd, uri).expect("valid Source");
    ResourceDictionary::load_source(&rd).expect("Source loads");
    rd
}

#[test]
fn when_created_from_local_source_in_codebehind_app_x() {
    let rd = source_dictionary("ms-appx:///App/Xaml/Test_Dictionary.xaml");
    assert_contains_color_brush(&rd, "SuperiorColorBrush", "MediumSpringGreen");
}

#[test]
fn when_created_from_source_in_codebehind() {
    let uri = "ms-appx:///Uno.UI.Tests.ViewLibrary/Themes/More/Test_Dictionary_Abs.xaml";
    let rd = source_dictionary(uri);
    assert_contains_color_brush(&rd, "BituminousColorBrush", "SlateGray");
    let rd2 = source_dictionary(uri);
    ResourceDictionary::remove(&rd2, &ResourceKey::string("BituminousColorBrush"));
    assert!(!ResourceDictionary::contains_key(&rd2, &ResourceKey::string("BituminousColorBrush"), Theme::Light, false));
    assert!(ResourceDictionary::contains_key(&rd, &ResourceKey::string("BituminousColorBrush"), Theme::Light, false));
}

#[test]
fn when_has_themes_inline_xaml() {
    let resources = ensure_application();
    assert_contains_color_brush(&resources, "PlayfulColorBrush", "RosyBrown");
    assert_contains_color_brush(&resources, "LucrativeColorBrush", "Azure");
}

#[test]
fn when_has_themes_merged_xaml() {
    let resources = ensure_application();
    let first = ResourceDictionary::merged_at(&resources, 0).expect("first merged dictionary");
    let dark = ResourceDictionary::theme_dictionary(&first, "Dark").expect("Dark theme dictionary");
    assert_contains_color_brush(&dark, "MoodyColorBrush", "DarkKhaki");
}

#[test]
fn when_resource_in_merged_inline_xaml() {
    let resources = ensure_application();
    assert_contains_color_brush(&resources, "JustHangingOutInMergedDictColorBrush", "Maroon");
    assert_contains_color_brush(&resources, "HangingOutInRecursiveMergedColorBrush", "DarkMagenta");
}

#[test]
fn when_resource_in_merged_source_xaml() {
    let resources = ensure_application();
    assert_contains_color_brush(&resources, "SuperiorColorBrush", "MediumSpringGreen");
    assert_contains_color_brush(&resources, "StrangeColorBrush", "Gainsboro");
}

#[test]
fn when_resource_referencing_resource() {
    let resources = ensure_application();
    assert_eq!(Application::requested_theme(), uno_styling::application::APPLICATION_THEME_LIGHT);
    assert_contains_color_brush(&resources, "ReferenceInSameDictionaryColorBrush", "Sienna");
    assert_contains_color_brush(&resources, "LexicallyBackwardColorBrush", "Coral");
}

#[test]
fn when_x_name_in_dictionary() {
    let resources = ensure_application();
    assert_contains_color_brush(&resources, "AliceTheColorBrush", "AliceBlue");
}

#[test]
fn when_x_name_in_merged_dictionary() {
    let resources = ensure_application();
    assert_contains_color_brush(&resources, "CadetColorBrush", "CadetBlue");
}

#[test]
fn when_space_in_key() {
    ensure_application();
    let border = uno_xaml::XamlReader::load(
        &format!(r#"<Border {ROOT_NS} x:Name="SpaceInKeyBorder" Background="{{StaticResource Resource With Space In Key}}"/>"#),
        None,
    )
    .expect("loads");
    let background = border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND));
    assert_eq!(color(Some(background)), Some(named("SlateBlue")));
}

#[test]
fn when_only_theme_dictionaries() {
    let root = uno_xaml::XamlReader::load(
        &format!(
            r#"<Border {ROOT_NS}>
	<Border.Resources>
		<ResourceDictionary>
			<ResourceDictionary.ThemeDictionaries>
				<ResourceDictionary x:Key="Default">
					<SolidColorBrush x:Key="KeyInDictionaryWithOnlyThemeDictionaries" Color="MediumPurple" />
				</ResourceDictionary>
			</ResourceDictionary.ThemeDictionaries>
		</ResourceDictionary>
	</Border.Resources>
	<TextBlock x:Name="ThemeDictionaryOnlyTextBlock" Text="Warfarin' terrapin" Foreground="{{StaticResource KeyInDictionaryWithOnlyThemeDictionaries}}" />
</Border>"#
        ),
        None,
    )
    .expect("loads");
    let tb = uno_props::namescope::find_name(&root, "ThemeDictionaryOnlyTextBlock").expect("named");
    let foreground = tb.get_value(PropertyIndex(uno_meta::tables::PROP_TEXTBLOCK_FOREGROUND));
    assert_eq!(color(Some(foreground)), Some(named("MediumPurple")));
}

fn test_control() -> Strong<DependencyObject> {
    uno_xaml::XamlReader::load(TEST_CONTROL, Some("ms-appx:///App/Xaml/Test_Control.xaml")).expect("Test_Control loads")
}

fn element_resources(element: &DependencyObject) -> Strong<DependencyObject> {
    object(Some(element.get_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_RESOURCES))))
}

#[test]
fn when_resource_on_top_control_xaml() {
    let control = test_control();
    let brush = object(get(&element_resources(&control), "LocalColorBrush", Theme::Light));
    assert_eq!(SolidColorBrush::color(&brush), Some(named("Linen")));
}

#[test]
fn when_resource_on_inner_control_xaml() {
    let control = test_control();
    let grid = uno_props::namescope::find_name(&control, "TestGrid").expect("TestGrid");
    let brush = object(get(&element_resources(&grid), "LocalToGridColorBrush", Theme::Light));
    assert_eq!(SolidColorBrush::color(&brush), Some(named("LimeGreen")));
}

#[test]
fn when_different_control_instances() {
    let key = ResourceKey::string("LocalColorBrush");
    let control1 = element_resources(&test_control());
    let control2 = element_resources(&test_control());
    assert!(ResourceDictionary::contains_key(&control1, &key, Theme::Light, false));
    assert!(ResourceDictionary::contains_key(&control2, &key, Theme::Light, false));
    assert!(!control1.ptr_eq(&control2));
    ResourceDictionary::remove(&control2, &key);
    assert!(ResourceDictionary::contains_key(&control1, &key, Theme::Light, false));
    assert!(!ResourceDictionary::contains_key(&control2, &key, Theme::Light, false));
}

#[test]
fn drop_unresolved_entries_leaves_out_an_entry_with_an_unknown_type() {
    let text = format!(
        r#"<ResourceDictionary {ROOT_NS}>
  <SolidColorBrush x:Key="Kept" Color="Red"/>
  <SolidColorBrush x:Key="UnknownMember" Color="Red" NotAMember="1"/>
  <NotAType x:Key="Gone"/>
  <Style TargetType="NotAControl"/>
  <ResourceDictionary.ThemeDictionaries>
    <ResourceDictionary x:Key="Light"><NotAType x:Key="AlsoGone"/></ResourceDictionary>
  </ResourceDictionary.ThemeDictionaries>
</ResourceDictionary>"#
    );
    // The default is a positioned load error.
    let Err(error) = load_dictionary_from_string(&text, None) else { panic!("unknown type fails by default") };
    assert!(error.message().contains("NotAType"), "{error}");

    let options = uno_xaml::ParseOptions { drop_unresolved_entries: true, ..uno_xaml::ParseOptions::untrusted() };
    let loaded = uno_xaml::XamlReader::load_with_options(&text, None, &options).expect("loads with the gaps dropped");
    let dropped = uno_xaml::take_dropped_entries();
    let messages: Vec<&str> = dropped.iter().map(|e| e.message()).collect();
    assert_eq!(dropped.len(), 3, "{messages:?}");
    assert!(messages[0].contains("NotAType") && messages[1].contains("NotAControl") && messages[2].contains("NotAType"));
    assert_eq!(color(get(&loaded, "Kept", Theme::Light)), Some(RED));
    // A member the schema does not know is skipped when the entry is built.
    assert_eq!(color(get(&loaded, "UnknownMember", Theme::Light)), Some(RED));
    assert!(get(&loaded, "Gone", Theme::Light).is_none());
    assert!(get(&loaded, "AlsoGone", Theme::Light).is_none());
    assert!(uno_xaml::take_dropped_entries().is_empty(), "taking drains the list");
}

// --- Ported: Uno Given_ResourceDictionary host-subclass rows (06-10, ABI-02/04) -----------
//
// Upstream compiles `Subclassed_Dictionary_With_Property` (a `ResourceDictionary` subclass whose
// `Test` property's changed callback writes `TestKey`) into its test app. Here the subclass is a
// host type registered at run time with its own class vtable (`register_foreign_vtable`), the
// way a projection registers it, and the same XAML goes through the runtime loader.

const SUBCLASSED_DICTIONARY: &str = "Uno.UI.Tests.App.Xaml.Subclassed_Dictionary_With_Property";

thread_local! {
    static SUBCLASSED: std::cell::Cell<Option<(TypeIndex, PropertyIndex)>> = const { std::cell::Cell::new(None) };
}

/// `Subclassed_Dictionary_With_Property.OnPropertyChanged`: add or replace `TestKey`.
fn subclassed_dictionary_property_changed(object: &DependencyObject, change: &uno_props::PropertyChange) {
    if SUBCLASSED.with(std::cell::Cell::get).is_some_and(|(_, test)| test == change.property) {
        ResourceDictionary::insert(object, ResourceKey::string("TestKey"), change.new_value.clone());
    }
}

/// Registers the host subclass on this thread (once) and returns its type.
fn register_subclassed_dictionary() -> TypeIndex {
    if let Some((ty, _)) = SUBCLASSED.with(std::cell::Cell::get) {
        return ty;
    }
    let ty = uno_meta::dynamic_metadata::register_type(
        SUBCLASSED_DICTIONARY,
        TypeIndex(uno_meta::tables::TYPE_RESOURCEDICTIONARY),
    )
    .expect("register type");
    let test = uno_props::DependencyProperty::register(
        ty,
        "Test",
        uno_meta::tables::VALUE_KIND_STRING,
        uno_props::PropertyMetadata::default(),
        0,
    )
    .expect("Test property");
    uno_element::register_foreign_vtable(Box::leak(Box::new(uno_props::ClassVTable {
        type_index: ty,
        base: Some(ResourceDictionary::class_vtable()),
        on_property_changed: Some(subclassed_dictionary_property_changed),
        drain_class_data: ResourceDictionary::class_vtable().drain_class_data,
        ..uno_props::ClassVTable::EMPTY
    })));
    SUBCLASSED.with(|cell| cell.set(Some((ty, test))));
    ty
}

#[test]
fn when_custom_resource_dictionary_with_custom_property() {
    let ty = register_subclassed_dictionary();
    // App.xaml's merged entry `<local:Subclassed_Dictionary_With_Property Test="Test123"/>`.
    let resources = load_dictionary_from_string(
        r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
             xmlns:local="using:Uno.UI.Tests.App.Xaml">
             <ResourceDictionary.MergedDictionaries>
               <ResourceDictionary />
               <local:Subclassed_Dictionary_With_Property Test="Test123"/>
             </ResourceDictionary.MergedDictionaries>
           </ResourceDictionary>"#,
        None,
    )
    .expect("App.xaml resources load");
    let rd = ResourceDictionary::merged_dictionaries(&resources)
        .into_iter()
        .find(|rd| rd.type_index() == ty);
    let rd = rd.expect("a merged Subclassed_Dictionary_With_Property");
    assert!(ResourceDictionary::contains_key(&rd, &ResourceKey::string("TestKey"), Theme::Light, false));
    assert_eq!(get(&rd, "TestKey", Theme::Light), Some(Value::Str("Test123".into())));
}

#[test]
fn when_custom_resource_dictionary_with_custom_property_in_custom_control() {
    register_subclassed_dictionary();
    install_styling_loader();
    // Test_Control_With_Subclassed_ResourceDictionary_With_Custom_Property.xaml.
    let ctrl = uno_xaml::loader::XamlReader::load(
        r#"<UserControl xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
             xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
             xmlns:local="using:Uno.UI.Tests.App.Xaml">
             <UserControl.Resources>
               <local:Subclassed_Dictionary_With_Property Test="Test123"/>
             </UserControl.Resources>
             <Grid />
           </UserControl>"#,
        None,
    )
    .expect("control loads");
    let resources = match ctrl.get_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_RESOURCES)) {
        Value::Object(resources) => resources,
        other => panic!("Resources is {other:?}"),
    };
    assert!(ResourceDictionary::contains_key(&resources, &ResourceKey::string("TestKey"), Theme::Light, false));
    assert_eq!(get(&resources, "TestKey", Theme::Light), Some(Value::Str("Test123".into())));
}
