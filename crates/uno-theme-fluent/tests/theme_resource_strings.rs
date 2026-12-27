//! An `x:String` behind `{ThemeResource}` becomes a value of the property's type, as one behind
//! `{StaticResource}` does (plan 11-18, Task 4). The Fluent ScrollViewer takes its delays this way.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/Theming.cpp:391-394
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/ValueBuffer.cpp:97-120, 1110-1175

mod support;

use uno_base::Strong;
use uno_element::{FrameworkElement, VisualStateManager};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::{PropertyIndex, property_by_name};
use uno_meta::tables::PROP_FRAMEWORKELEMENT_REQUESTEDTHEME;
use uno_props::diagnostics::{self, DiagnosticKind};
use uno_props::{DependencyObject, StructValue, Value};
use uno_types::{Duration, KeyTime, Thickness};

type Element = Strong<DependencyObject>;

/// Two seconds in ticks of 100 ns.
const TWO_SECONDS: i64 = 20_000_000;

fn page(content: &str) -> (HeadlessHost, Element) {
    support::load_page(
        &format!(
            r##"<Page xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" RequestedTheme="Light"><Page.Resources><ResourceDictionary>
    <ResourceDictionary.ThemeDictionaries>
      <ResourceDictionary x:Key="Light"><x:String x:Key="Space">10</x:String></ResourceDictionary>
      <ResourceDictionary x:Key="Dark"><x:String x:Key="Space">20</x:String></ResourceDictionary>
    </ResourceDictionary.ThemeDictionaries>
    <x:String x:Key="Time">00:00:02</x:String>
    <x:String x:Key="Icon">&#xE974;</x:String>
    <x:String x:Key="Bad">no value</x:String>
    <x:String x:Key="Length">Auto</x:String>
    <x:String x:Key="Colour">#FF1493</x:String>
    <x:String x:Key="Font">Courier New</x:String>
    <x:String x:Key="Picture">ms-appx:///a.png</x:String>
    <Style x:Key="Spaced" TargetType="Border"><Setter Property="Padding" Value="{{ThemeResource Space}}" /></Style>
    <Storyboard x:Key="Board">
      <DoubleAnimation Duration="{{ThemeResource Time}}" BeginTime="{{ThemeResource Time}}" />
      <ObjectAnimationUsingKeyFrames><DiscreteObjectKeyFrame KeyTime="{{ThemeResource Time}}" /></ObjectAnimationUsingKeyFrames>
    </Storyboard></ResourceDictionary></Page.Resources>{content}</Page>"##
        ),
        (300.0, 300.0),
    )
}

fn get(object: &DependencyObject, name: &str) -> Value {
    object.get_value(property_by_name(object.type_index(), name).unwrap_or_else(|| panic!("no {name}")))
}

fn find(page: &Element, name: &str) -> Element {
    FrameworkElement::find_name(page, name).unwrap_or_else(|| panic!("no {name}"))
}

fn space(size: f64) -> Value {
    Value::Struct(StructValue::Thickness(Thickness { left: size, top: size, right: size, bottom: size }))
}

fn go_dark(host: &mut HeadlessHost, page: &Element) {
    page.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME), Value::Enum(2)).expect("RequestedTheme");
    host.run_until_idle().expect("settles");
}

#[test]
fn a_string_sets_the_times_of_an_animation() {
    let (_host, page) = page("<Grid />");
    let Some(Value::Object(board)) = uno_styling::static_resource(&page, "Board") else { panic!("no Board") };
    let [animation, frames] = &uno_anim::Storyboard::children(&board)[..] else { panic!("two children") };
    assert_eq!(get(animation, "Duration"), Value::Struct(StructValue::Duration(Duration::TimeSpan(TWO_SECONDS))));
    assert_eq!(get(animation, "BeginTime"), Value::Struct(StructValue::TimeSpan(TWO_SECONDS)));
    let Value::Object(frames) = get(frames, "KeyFrames") else { panic!("no KeyFrames") };
    let frame = uno_anim::key_frame_collection::get(&frames, 0).expect("the key frame");
    assert_eq!(get(&frame, "KeyTime"), Value::Struct(StructValue::KeyTime(KeyTime { time_span_ticks: TWO_SECONDS })));
}

#[test]
fn a_string_in_a_style_setter_follows_the_theme() {
    let (mut host, page) = page(r#"<Border x:Name="Box" Style="{StaticResource Spaced}" />"#);
    let element = find(&page, "Box");
    assert_eq!(get(&element, "Padding"), space(10.0));
    go_dark(&mut host, &page);
    assert_eq!(get(&element, "Padding"), space(20.0));
}

#[test]
fn a_string_on_an_attribute_follows_the_theme() {
    let (mut host, page) = page(r#"<Border x:Name="Box" Width="{ThemeResource Space}" />"#);
    let element = find(&page, "Box");
    assert_eq!(get(&element, "Width"), Value::F64(10.0));
    go_dark(&mut host, &page);
    assert_eq!(get(&element, "Width"), Value::F64(20.0));
}

#[test]
fn a_string_in_a_visual_state_setter_follows_the_theme() {
    let (mut host, page) = page(
        r#"<Grid><VisualStateManager.VisualStateGroups><VisualStateGroup>
        <VisualState x:Name="Plain" /><VisualState x:Name="Wide"><VisualState.Setters>
        <Setter Target="Box.Padding" Value="{ThemeResource Space}" /></VisualState.Setters></VisualState>
        </VisualStateGroup></VisualStateManager.VisualStateGroups><Border x:Name="Box" Padding="1" /></Grid>"#,
    );
    let element = find(&page, "Box");
    assert!(VisualStateManager::go_to_state(&page, "Wide", false));
    assert_eq!(get(&element, "Padding"), space(10.0));
    go_dark(&mut host, &page);
    assert_eq!(get(&element, "Padding"), space(20.0));
    assert!(VisualStateManager::go_to_state(&page, "Plain", false));
    assert_eq!(get(&element, "Padding"), space(1.0));
}

/// WinUI fails the call. Here the page goes on, and the property keeps its next value.
#[test]
fn a_string_that_does_not_convert_is_reported() {
    support::install_fluent();
    diagnostics::set_strict(true);
    diagnostics::take_records();
    let (_host, page) = page(r#"<Border x:Name="Box" Padding="{ThemeResource Bad}" />"#);
    assert_eq!(get(&find(&page, "Box"), "Padding"), space(0.0));
    let records = diagnostics::take_records();
    diagnostics::set_strict(false);
    let bad: Vec<_> = records.iter().filter(|record| record.key_or_path == "Bad").collect();
    assert!(!bad.is_empty(), "{records:?}");
    assert!(bad.iter().all(|record| record.kind == DiagnosticKind::ThemeResourceUnresolved), "{bad:?}");
    assert!(bad[0].reason.contains("no value") && bad[0].reason.contains("Padding"), "{bad:?}");
}

#[test]
fn a_string_for_a_string_or_an_object_stays_a_string() {
    let (_host, page) = page(r#"<FontIcon x:Name="Icon" Glyph="{ThemeResource Icon}" Tag="{ThemeResource Time}" />"#);
    let icon = find(&page, "Icon");
    assert_eq!(get(&icon, "Glyph"), Value::Str("\u{E974}".into()));
    assert_eq!(get(&icon, "Tag"), Value::Str("00:00:02".into()));
}

/// The forms that only the XAML converter knows: `Auto`, and strings that make an object.
#[test]
fn a_string_converts_as_it_does_for_a_static_resource() {
    let elements = |kind: &str| {
        format!(
            r#"<Border x:Name="{kind}Box" Width="{{{kind}Resource Length}}" Background="{{{kind}Resource Colour}}" />
            <TextBlock x:Name="{kind}Text" FontFamily="{{{kind}Resource Font}}" /><Image x:Name="{kind}Image" Source="{{{kind}Resource Picture}}" />"#
        )
    };
    support::install_fluent();
    diagnostics::set_strict(true);
    diagnostics::take_records();
    let (_host, page) = page(&format!("<Grid>{}{}</Grid>", elements("Static"), elements("Theme")));
    for kind in ["Static", "Theme"] {
        let object = |name: &str, property: &str, of: &str| {
            let Value::Object(value) = get(&find(&page, &format!("{kind}{name}")), property) else { panic!("{kind} {property}") };
            get(&value, of)
        };
        assert!(matches!(get(&find(&page, &format!("{kind}Box")), "Width"), Value::F64(width) if width.is_nan()), "{kind}");
        let pink = uno_types::Color { a: 255, r: 0xFF, g: 0x14, b: 0x93 };
        assert_eq!(object("Box", "Background", "Color"), Value::Struct(StructValue::Color(pink)), "{kind}");
        assert_eq!(object("Text", "FontFamily", "Source"), Value::Str("Courier New".into()), "{kind}");
        let Value::Object(image) = get(&find(&page, &format!("{kind}Image")), "Source") else { panic!("{kind} Source") };
        assert!(uno_imaging::BitmapImage::uri_source(&image).is_some_and(|uri| uri.to_string().contains("a.png")), "{kind}");
    }
    // `Auto` is also the default of Width.
    let unresolved: Vec<_> = diagnostics::take_records().into_iter()
        .filter(|record| record.kind == DiagnosticKind::ThemeResourceUnresolved).collect();
    diagnostics::set_strict(false);
    assert!(unresolved.is_empty(), "{unresolved:?}");
}

/// A compiled app never runs the XAML loader, so nothing here may load XAML.
#[cfg(feature = "compiled")]
#[test]
fn the_compiled_theme_converts_without_the_loader() {
    let theme = uno_theme_fluent::install_compiled(uno_theme_fluent::compiled::ALL);
    uno_styling::ResourceDictionary::merge(&uno_styling::Application::resources(), &theme).expect("merge");
    let animation = uno_anim::DoubleAnimation::create();
    let duration = property_by_name(animation.type_index(), "Duration").expect("Duration");
    assert!(uno_styling::set_theme_resource(
        &animation,
        duration,
        "ScrollViewerSeparatorContractDelay",
        uno_props::BaseSource::Local,
    ));
    assert_eq!(animation.get_value(duration), Value::Struct(StructValue::Duration(Duration::TimeSpan(TWO_SECONDS))));
}
