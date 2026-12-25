//! Positioned compiler diagnostics. Cases from Given_Parser.Errors.cs are reduced
//! to the offending assignments. Compile separately when Uno collects several
//! errors, so an earlier failure cannot hide a later one.
use std::path::Path;
use uno_xaml::namespace::PlatformProfile;
use uno_xamlc::{Job, compile};

fn page(body: &str) -> Result<String, uno_xamlc::CompileError> {
    let text = format!(
        r#"<Page xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
 xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" x:Class="fixtures.ClickPage"
 xmlns:desktop="http://uno.ui/desktop" xmlns:not_win="http://uno.ui/not_win"
 xmlns:bad="using:Does.Not.Exist" xmlns:d="http://schemas.microsoft.com/expression/blend/2008"
 xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="desktop d" {body}</Page>"#
    );
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/events");
    let job = Job {
        xaml_dir: dir.clone(),
        out_dir: dir.join("out"),
        profile: PlatformProfile::SkiaDesktop,
        types_file: None,
        theme: None,
        class_less_name: None,
        rust_types_file: None,
        code_behind_dir: Some(dir),
    };
    let mut files = compile(&job, &[("ClickPage.xaml".into(), text)].into())?;
    Ok(files.remove("click_page.rs").expect("compiled module"))
}

fn compile_body(body: &str) -> Result<String, uno_xamlc::CompileError> {
    page(&format!(">\n  {body}"))
}

fn assert_error(body: &str, column: u32, message: &str) {
    let error = compile_body(body).expect_err("invalid input must fail compilation");
    assert!(
        error
            .to_string()
            .starts_with(&format!("ClickPage.xaml:6:{column}: "))
            && error.message().contains(message),
        "{error}"
    );
}

#[test]
fn unknown_extension() {
    assert_error(r#"<TextBlock Text="{Missing}"/>"#, 14, "Missing");
}

#[test]
fn malformed_extension() {
    assert_error(r#"<TextBlock Text="{Binding"/>"#, 22, "unbalanced");
}

#[test]
fn missing_event_handler() {
    assert_error(
        r#"<Button Click="Unknown"/>"#,
        11,
        "missing handler 'Unknown'",
    );
}

#[test]
fn handler_signature_mismatch() {
    assert_error(
        r#"<Button SizeChanged="OnClick"/>"#,
        11,
        "wrong signature for 'OnClick'",
    );
}

#[test]
fn unknown_and_unsupported_directives() {
    for name in ["Unknown", "Compile", "Phase", "Shared", "Null", "Type"] {
        assert_error(
            &format!(r#"<Border x:{name}="true"/>"#),
            11,
            &format!("x:{name}"),
        );
    }
}

#[test]
fn duplicate_resource_key() {
    assert_error(
        r#"<Page.Resources><Border x:Key="K"/><Border x:Key="K"/></Page.Resources>"#,
        38,
        "duplicate resource key",
    );
}

#[test]
fn control_template_rejects_x_bind() {
    assert_error(
        r#"<Page.Resources><ControlTemplate x:Key="T"><TextBlock Text="{x:Bind Title}"/></ControlTemplate></Page.Resources>"#,
        57,
        "x:Bind",
    );
}

#[test]
fn invalid_identifier() {
    assert_error(r#"<Border x:Name="9bad"/>"#, 3, "9bad");
}

#[test]
fn when_invalid_xaml_case001() {
    for attribute in [
        r#"Justify="SpaceBetween""#,
        r#"CounterAxisAlignment="Center""#,
        r#"CounterAxisAlignment="Stretch""#,
    ] {
        assert_error(
            &format!("<StackPanel {attribute}/>"),
            15,
            attribute.split('=').next().unwrap(),
        );
    }
    for command in ["OpenItemCommand", "CommentCommand"] {
        assert_error(
            &format!(
                r#"<Button Command="{{Binding {command} RelativeSource={{RelativeSource AncestorType=Page}}}}"/>"#
            ),
            11,
            "Missing comma",
        );
    }
}

#[test]
fn when_invalid_xaml_case001_binding_error() {
    assert_error(
        r#"<TextBlock Text="{Binding ThePath RelativeSource={RelativeSource TemplatedParent}}"/>"#,
        14,
        "Missing comma",
    );
    assert!(compile_body(r#"<TextBlock Text="{Binding ThePath, RelativeSource={RelativeSource TemplatedParent}}"/>"#).is_ok());
}

#[test]
fn when_invalid_xaml_case001_invalid_resource_source_property() {
    assert_error(
        r#"<TextBlock Text="{Binding ThePath, RelativeSource={RelativeSource AncestorType=Page}}"/>"#,
        14,
        "AncestorType",
    );
}

#[test]
fn when_invalid_xaml_case001_invalid_resource_source_mode() {
    assert_error(
        r#"<TextBlock Text="{Binding ThePath, RelativeSource={RelativeSource Mode=Page}}"/>"#,
        14,
        "unknown mode 'Page'",
    );
}

#[test]
fn when_invalid_xaml_invalid_enum_value() {
    assert_error(
        r#"<StackPanel Orientation="InvalidOrientation"/>"#,
        15,
        "InvalidOrientation",
    );
}

#[test]
fn when_invalid_xaml_multiple_invalid_enum_values() {
    assert_error(
        r#"<StackPanel Orientation="BadValue"><TextBlock TextWrapping="BadWrap"/></StackPanel>"#,
        15,
        "BadValue",
    );
    assert_error(
        r#"<StackPanel Orientation="Vertical"><TextBlock TextWrapping="BadWrap"/></StackPanel>"#,
        49,
        "BadWrap",
    );
}

#[test]
fn when_invalid_xaml_case002() {
    assert_error(
        r#"<Button Command="{Binding EditDurationCommand ElementName=ActivitiesList}"/>"#,
        11,
        "Missing comma",
    );
    assert!(
        compile_body(
            r#"<Button Command="{Binding EditDurationCommand, ElementName=ActivitiesList}"/>"#
        )
        .is_ok()
    );
}

#[test]
fn when_invalid_xaml_case003() {
    let code = compile_body(r#"<StackPanel><TextBlock Text="Découvrir"/><ListView ItemsSource="{Binding TravelIdeas}"/><ListView ItemsSource="{Binding SavedPlaces}"/></StackPanel>"#).expect("valid page");
    assert!(
        code.contains("Découvrir") && code.contains("TravelIdeas") && code.contains("SavedPlaces")
    );
}

#[test]
fn when_wmc0907_x_nameless_x_load() {
    assert_error(r#"<Border x:Load="False"/>"#, 11, "must have x:Name");
}

#[test]
fn when_wmc0913_x_load_root_element() {
    let error = page("\nx:Name=\"Root\" x:Load=\"True\">").expect_err("root");
    assert!(
        error
            .to_string()
            .starts_with("ClickPage.xaml:6:15: x:Load cannot be used on the root"),
        "{error}"
    );
}

#[test]
fn when_wmc0913_x_load_data_template_root() {
    assert_error(
        r#"<Page.Resources><DataTemplate x:Key="T"><Border x:Name="B" x:Load="False"/></DataTemplate></Page.Resources>"#,
        62,
        "x:Load cannot be used on the root",
    );
}

#[test]
fn when_wmc0913_x_load_explicit_res_dict_root() {
    assert_error(
        r#"<Page.Resources><ResourceDictionary><Border x:Name="B" x:Load="False"/></ResourceDictionary></Page.Resources>"#,
        58,
        "x:Load cannot be used on the root",
    );
}

#[test]
fn when_conditional_prefixes_set_the_same_member() {
    assert_error(
        r#"<Button not_win:IsEnabled="True" desktop:IsEnabled="False"/>"#,
        36,
        "is set more than once",
    );
}

#[test]
fn when_wmc0913_x_load_implicit_res_dict_root() {
    assert_error(
        r#"<Page.Resources><Border x:Name="B" x:Load="False"/></Page.Resources>"#,
        38,
        "x:Load cannot be used on the root",
    );
}

#[test]
fn when_wmc0913_x_load_data_template_nested_member_ok() {
    let code = compile_body(r#"<Page.Resources><DataTemplate x:Key="T"><Border><Border x:Name="RootBorder" x:Load="False"/></Border></DataTemplate></Page.Resources>"#).expect("nested element");
    assert!(code.contains("ElementStub::create_with_builder"));
}

#[test]
fn when_wmc0913_x_load_res_dict_nested_member_ok() {
    let code = compile_body(r#"<Page.Resources><Button x:Key="TestButtonResource"><Border x:Name="NestedMember" x:Load="False"/></Button></Page.Resources>"#).expect("nested member");
    assert!(code.contains("ElementStub::create_with_builder"));
}

#[test]
fn when_binding_on_unresolved_attached_property_owner() {
    for prop in ["ListViewBaseCommand.Command", "Missing.Value"] {
        assert_error(
            &format!(r#"<ListView bad:{prop}="{{Binding Path}}"/>"#),
            13,
            prop,
        );
    }
}

#[test]
fn when_binding_on_resolved_or_ignorable_attached_property_ok() {
    let code = compile_body(r#"<ListView Grid.Row="{Binding Row}" ToolTipService.ToolTip="{Binding Tip}" d:DesignItems="{Binding Samples}"/>"#).expect("attached and ignored");
    assert!(code.contains("\"Row\"") && code.contains("\"Tip\"") && !code.contains("Samples"));
}

#[test]
fn deferred_descendant_names_are_reserved_before_realization() {
    let error = compile_body(r#"<Grid><Border x:Name="Later" x:Load="False"><Border x:Name="Inner"/></Border><Border x:Name="Inner"/></Grid>"#).expect_err("duplicate");
    assert!(
        error.message().contains("duplicate name 'Inner'"),
        "{error}"
    );
}

/// The loader refuses these, and does not check a FontFamily given by a Setter.
#[test]
fn a_refused_font_uri_fails_the_build() {
    for uri in ["ms-appx:///../Fonts/x.ttf#X", "Arial, MS-APPX:///Fonts/%2e%2e/%2e%2e/x.ttf"] {
        assert_error(
            &format!(r#"<TextBlock FontFamily="{uri}"/>"#),
            14,
            "contains a '..' path segment",
        );
    }
    for body in [
        r#"<TextBlock FontFamily="ms-appx:///Fonts/Missing.ttf#X"/>"#,
        r#"<TextBlock FontFamily="Arial"/>"#,
        r#"<Page.Resources><Style x:Key="S" TargetType="TextBlock"><Setter Property="FontFamily" Value="ms-appx:///../x.ttf"/></Style></Page.Resources>"#,
    ] {
        compile_body(body).unwrap();
    }
}

#[test]
fn a_refused_ms_resource_uri_fails_the_build() {
    for uri in ["ms-resource:///Files/../x.png", "ms-resource:"] {
        assert_error(&format!(r#"<Image Source="{uri}"/>"#), 10, uri);
    }
}
