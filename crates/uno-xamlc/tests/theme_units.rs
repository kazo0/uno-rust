//! Link generated pages and exercise both installation paths in isolated UI threads.
#[path = "generated/byuse/mod.rs"]
mod button;
#[path = "generated/byuse_combo/mod.rs"]
mod combo;
#[path = "generated/byuse_keys/mod.rs"]
mod keys;

use std::path::Path;
use std::sync::Arc;
use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{ContentRoot, Control, FrameworkElement, activate_type, composition_target};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host::HostCallbacks;
use uno_meta::metadata_api::TypeIndex;
use uno_props::{DependencyObject, Theme, Value};
use uno_styling::{
    Application, ResourceDictionary, ResourceKey,
    framework_theming::{
        FixedSystemSettings, install_system_settings, notify_system_settings_changed,
    },
};
use uno_theme_fluent::{compiled, install_compiled};
use uno_types::SizeF;
use uno_xamlc::{Job, compile};

type Install = fn() -> Strong<DependencyObject>;

fn whole() -> Strong<DependencyObject> {
    install_compiled(compiled::ALL)
}

extern "C" fn noop(_: *mut std::ffi::c_void) {}

fn frames(install: Install, register: fn() -> TypeIndex) -> Vec<Vec<u8>> {
    std::thread::spawn(move || {
        let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop,
            request_frame: noop,
        });
        install_system_settings(Arc::new(FixedSystemSettings::light()));
        let theme = install();
        ResourceDictionary::merge(&Application::resources(), &theme).unwrap();
        let page = activate_type(register()).unwrap();
        let subject = FrameworkElement::find_name(&page, "Subject").unwrap();
        let factory = SkiaDrawingFactory::load_default().expect("Skia");
        let root = std::rc::Rc::new(ContentRoot::new());
        root.set_size(SizeF {
            width: 220.0,
            height: 80.0,
        });
        root.set_root_visual(Some(page)).unwrap();
        // Advance the headless clock through pending layout and brush fades.
        let mut now = 0;
        let mut render = || {
            for _ in 0..600 {
                queue.pump(now).unwrap();
                let snapshot = composition_target::frame(&root, &factory, now).unwrap();
                now += 16_666_667;
                if queue.next_wake().is_none()
                    && composition_target::layout_is_clean(&root)
                    && !uno_element::simple_transitions::has_active_brush_transitions()
                {
                    let mut target = factory.create_software_target(220, 80).unwrap();
                    target.session().clear(0);
                    uno_composition::frame_snapshot::replay(&snapshot, target.session());
                    return target.read_pixels();
                }
            }
            panic!("theme did not settle")
        };
        let mut images = vec![render()];
        let template = Control::template_root(&subject).expect("Fluent template");
        for settings in [
            FixedSystemSettings::dark(),
            FixedSystemSettings {
                high_contrast: true,
                palette: ["SystemColorWindowTextColor", "SystemColorButtonTextColor"]
                    .map(|key| {
                        (
                            key,
                            uno_types::Color {
                                a: 255,
                                r: 255,
                                g: 255,
                                b: 255,
                            },
                        )
                    })
                    .into(),
                ..FixedSystemSettings::dark()
            },
        ] {
            install_system_settings(Arc::new(settings));
            notify_system_settings_changed();
            images.push(render());
            assert!(Control::template_root(&subject).unwrap().ptr_eq(&template));
        }
        images
    })
    .join()
    .unwrap()
}

fn check_pixels(install: Install, register: fn() -> TypeIndex) {
    let actual = frames(install, register);
    let reference = frames(whole, register);
    for (i, theme) in ["Light", "Dark", "HighContrast"].into_iter().enumerate() {
        assert_eq!(actual[i].len(), 220 * 80 * 4);
        assert_eq!(actual[i].len(), reference[i].len());
        assert!(
            actual[i]
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p != &actual[i][..4]),
            "blank {theme}"
        );
        assert_eq!(
            actual[i]
                .iter()
                .zip(&reference[i])
                .position(|(a, b)| a != b),
            None,
            "{theme} first changed byte"
        );
        if i > 0 {
            assert!(actual[i] != actual[i - 1], "no change on flip to {theme}");
        }
    }
}

#[test]
fn tracer_button_page_links_by_use() {
    let paths = button::theme::BY_USE_UNITS;
    assert!(paths.len() < compiled::ALL.len());
    for &file in compiled::UNIT_PATHS {
        if file.starts_with("Priority01/") || file.starts_with("PriorityOverlay/") {
            assert!(paths.contains(&file), "missing {file}");
        }
    }
    assert!(paths.contains(&"PriorityDefault/Button_themeresources.xaml"));
    assert!(!paths.contains(&"PriorityDefault/CalendarView_themeresources.xaml"));
    check_pixels(button::theme::install, || {
        button::register_all();
        button::button_only::register()
    });
}

fn job() -> Job {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    Job {
        xaml_dir: tests.join("fixtures/byuse"),
        out_dir: tests.join("generated/byuse"),
        profile: Default::default(),
        code_behind_dir: None,
        types_file: None,
        theme: Some(Default::default()),
        class_less_name: None,
        rust_types_file: None,
    }
}

fn page(body: &str) -> String {
    format!(
        r#"<Page xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
    {body}
</Page>"#
    )
}

#[test]
fn missing_page_key_reports_reference_position() {
    let src = page(r#"<Border Background="{StaticResource NoSuchKey}"/>"#);
    let result = compile(&job(), &[("MissingKey.xaml".into(), src)].into());
    let error = result.expect_err("unresolved key must stop generation");
    assert_eq!(error.position().file, "MissingKey.xaml");
    assert_eq!(error.position().line, 2);
    assert_eq!(error.position().column, 25);
    assert!(error.to_string().contains("NoSuchKey"));
}

#[test]
fn setter_value_seeds_primitive_resource() {
    let src = include_str!("fixtures/byuse/KeyRefs.xaml").to_owned();
    let files = compile(&job(), &[("KeyRefs.xaml".into(), src)].into()).unwrap();
    assert!(files["theme.rs"].contains("Slider_themeresources.xaml"));
}

#[test]
fn cli_accepts_rust_types() {
    let dir = job().xaml_dir;
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_uno-xamlc"))
        .arg("check")
        .arg("--xaml")
        .arg(dir.join("KeyRefs.xaml"))
        .arg("--rust-types")
        .arg(dir.join("byuse-rust-types.json"))
        .arg("--out")
        .arg(job().out_dir.with_file_name("byuse_keys"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn combo_box_template_and_live_theme_flips_match_whole() {
    let paths = combo::theme::BY_USE_UNITS;
    for name in ["ComboBox", "ScrollViewer", "ScrollBar", "RepeatButton"] {
        let path = format!("PriorityDefault/{name}_themeresources.xaml");
        assert!(paths.contains(&path.as_str()), "missing {name}");
    }
    assert!(paths.len() < compiled::ALL.len());
    check_pixels(combo::theme::install, || {
        combo::register_all();
        combo::combo_box_page::register()
    });
}

#[test]
fn generated_install_selects_the_requested_builders() {
    let paths = button::theme::BY_USE_UNITS;
    let builders: Vec<_> = compiled::UNIT_PATHS
        .iter()
        .zip(compiled::ALL)
        .filter(|(path, _)| paths.contains(path))
        .map(|(_, build)| *build)
        .collect();
    assert_eq!(paths.len(), builders.len());
    let installed = button::theme::install();
    if cfg!(feature = "whole-theme") {
        assert!(installed.ptr_eq(&whole()));
    } else {
        assert!(installed.ptr_eq(&install_compiled(&builders)));
        assert!(!installed.ptr_eq(&whole()));
    }
}

#[test]
fn page_keys_aliases_and_rust_only_styles_resolve() {
    let paths = keys::theme::BY_USE_UNITS;
    assert!(paths.contains(&"PriorityDefault/ToggleSwitch_themeresources.xaml"));
    assert!(
        !button::theme::BY_USE_UNITS.contains(&"PriorityDefault/ToggleSwitch_themeresources.xaml")
    );
    let theme = keys::theme::install();
    ResourceDictionary::merge(&Application::resources(), &theme).unwrap();
    keys::register_all();
    let page = activate_type(keys::key_refs::register()).unwrap();
    let Value::Object(local) = page.get_value(uno_meta::metadata_api::PropertyIndex(
        uno_meta::tables::PROP_FRAMEWORKELEMENT_RESOURCES,
    )) else {
        panic!("page dictionary")
    };
    let Value::Object(style) =
        ResourceDictionary::lookup_own(&local, &ResourceKey::string("SpecialButton")).unwrap()
    else {
        panic!("style")
    };
    let base = uno_styling::Style::based_on(&style).unwrap();
    assert!(
        matches!(ResourceDictionary::lookup_own(&theme,&ResourceKey::string("DefaultButtonStyle")),Some(Value::Object(obj)) if obj.ptr_eq(&base))
    );
    assert_eq!(
        ResourceDictionary::lookup_own(&theme, &ResourceKey::string("SliderVerticalWidth")),
        Some(Value::F64(32.0))
    );
    for variant in ["Default", "Light", "HighContrast"] {
        let dict = ResourceDictionary::theme_dictionary(&theme, variant).unwrap();
        for key in ["CardBackgroundFillColorDefaultBrush", "ComboBoxBackground"] {
            assert!(
                matches!(
                    ResourceDictionary::lookup_own(&dict, &ResourceKey::string(key)),
                    Some(Value::Object(_))
                ),
                "{variant} {key}"
            );
        }
    }
    assert!(
        ResourceDictionary::lookup_own(
            &theme,
            &ResourceKey::type_key(TypeIndex(uno_meta::tables::TYPE_TOGGLESWITCH))
        )
        .is_some()
    );
}

fn module(body: &str) -> String {
    compile(&job(), &[("Example.xaml".into(), page(body))].into())
        .unwrap()
        .remove("theme.rs")
        .unwrap()
}

#[test]
fn page_local_resources_shadow_only_in_scope() {
    let local = r#"<Page.Resources><x:Double x:Key="SliderVerticalWidth">4</x:Double></Page.Resources>
        <Border Width="{StaticResource SliderVerticalWidth}"/>"#;
    assert!(!module(local).contains("Slider_themeresources.xaml"));
    let body = r#"<StackPanel><Border><Border.Resources><SolidColorBrush x:Key="Other" Color="Red"/></Border.Resources></Border><Border Background="{StaticResource Other}"/></StackPanel>"#;
    let error = compile(&job(), &[("Scope.xaml".into(), page(body))].into()).unwrap_err();
    assert!(error.to_string().contains("Other"), "{error}");
}

#[test]
fn light_only_local_key_still_reaches_dark_and_contrast_fallback() {
    let body = r#"<Page.Resources>
        <ResourceDictionary>
            <ResourceDictionary.ThemeDictionaries>
                <ResourceDictionary x:Key="Light">
                    <x:Double x:Key="SliderVerticalWidth">4</x:Double>
                </ResourceDictionary>
            </ResourceDictionary.ThemeDictionaries>
        </ResourceDictionary>
    </Page.Resources>
    <Border Width="{ThemeResource SliderVerticalWidth}"/>"#;
    assert!(module(body).contains("Slider_themeresources.xaml"));
}

#[test]
fn app_and_merged_dictionary_keys_are_visible_regardless_of_file_order() {
    let body =
        r#"<Border Background="{StaticResource Shared}" Width="{StaticResource AppWidth}"/>"#;
    let app = r#"<Application xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" x:Class="fixtures.App">
            <Application.Resources><ResourceDictionary>
              <ResourceDictionary.MergedDictionaries><ResourceDictionary Source="Colors.xaml"/></ResourceDictionary.MergedDictionaries>
              <x:Double x:Key="AppWidth">8</x:Double>
            </ResourceDictionary></Application.Resources></Application>"#;
    let colors = r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
            <SolidColorBrush x:Key="Shared" Color="Red"/>
        </ResourceDictionary>"#;
    let sources = [
        ("A.xaml".into(), page(body)),
        ("App.xaml".into(), app.into()),
        ("Colors.xaml".into(), colors.into()),
    ]
    .into();
    assert_eq!(
        compile(&job(), &sources).unwrap()["theme.rs"],
        module("<Border/>")
    );
}

#[test]
fn element_type_based_on_and_theme_reference_seed_distinct_units() {
    let empty = module("<StackPanel><Rectangle/><TextBlock/></StackPanel>");
    for (body, name) in [
        ("<Slider/>", "Slider"),
        (
            r#"<Page.Resources><DataTemplate x:Key="Row"><ToggleSwitch/></DataTemplate></Page.Resources>"#,
            "ToggleSwitch",
        ),
        (
            r#"<Page.Resources><Style x:Key="Local" TargetType="ToggleSwitch" BasedOn="{StaticResource DefaultToggleSwitchStyle}"/></Page.Resources>"#,
            "ToggleSwitch",
        ),
        (
            r#"<Border Background="{ThemeResource ToggleSwitchContainerBackground}"/>"#,
            "ToggleSwitch",
        ),
        (
            r#"<Page.Resources><StaticResource x:Key="Alias" ResourceKey="SliderVerticalWidth"/></Page.Resources>"#,
            "Slider",
        ),
    ] {
        let file = format!("{name}_themeresources.xaml");
        assert!(!empty.contains(&file));
        let first = module(body);
        assert!(first.contains(&file), "{body}");
        assert_eq!(first, module(body));
    }
}

#[test]
fn missing_xaml_control_unit_has_element_position() {
    let error = compile(
        &job(),
        &[("NoStyle.xaml".into(), page("<AppBar/>"))].into(),
    )
    .unwrap_err();
    assert_eq!(error.position().file, "NoStyle.xaml");
    assert_eq!((error.position().line, error.position().column), (2, 5));
    assert!(
        error
            .to_string()
            .contains("no Fluent style unit for AppBar"),
        "{error}"
    );
}

#[test]
fn rust_type_errors_identify_list_and_entry() {
    let mut job = job();
    let path = std::env::temp_dir().join(format!("uno-xamlc-types-{}.json", std::process::id()));
    job.rust_types_file = Some(path.clone());
    for name in ["AppBar", "Control", "NoSuchControl"] {
        std::fs::write(&path, format!(r#"["Button","{name}"]"#)).unwrap();
        let error = compile(&job, &[("Example.xaml".into(), page("<Grid/>"))].into()).unwrap_err();
        assert_eq!(error.position().file, path.to_string_lossy());
        assert!(
            error.to_string().contains("entry [1]") && error.to_string().contains(name),
            "{error}"
        );
    }
    std::fs::remove_file(path).unwrap();
}

// Independent oracle: read the original units and compare every key they
// request to the merged loader. This includes aliases and nested bindings.
#[test]
fn reached_references_have_every_loader_variant() {
    use std::collections::BTreeSet;
    use uno_xaml::{
        MarkupExtensionValue,
        markup_extensions::{MarkupArgument, parse_markup_extension, resource_key},
        object_writer::{ObjectNode, ValueNode},
    };
    fn extension(ext: &MarkupExtensionValue, keys: &mut BTreeSet<String>) {
        if matches!(ext.local_name(), "StaticResource" | "ThemeResource") {
            keys.insert(resource_key(ext).unwrap());
        }
        for arg in ext.named.iter().map(|pair| &pair.1).chain(&ext.positional) {
            if let MarkupArgument::Extension(inner) = arg {
                extension(inner, keys);
            }
        }
    }
    fn collect(node: &ObjectNode, keys: &mut BTreeSet<String>) {
        if let Some(name) = node.attribute("ResourceKey") {
            keys.insert(name.into());
        }
        for member in &node.members {
            for value in &member.values {
                match value {
                    ValueNode::Object(child) => collect(child, keys),
                    ValueNode::Attribute(text, pos) => {
                        if let Some(ext) = parse_markup_extension(text, *pos).unwrap() {
                            extension(&ext, keys);
                        }
                    }
                    ValueNode::Text(..) => {}
                }
            }
        }
    }
    let loader = uno_theme_fluent::install().unwrap();
    for (paths, trimmed) in [
        (combo::theme::BY_USE_UNITS, combo::theme::install()),
        (keys::theme::BY_USE_UNITS, keys::theme::install()),
    ] {
        let mut names = BTreeSet::new();
        for path in paths {
            let text =
                uno_theme_fluent::lookup(&format!("Uno.UI.FluentTheme/Resources/{path}")).unwrap();
            let doc = uno_xaml::parse_and_fold(
                text.trim_start_matches('\u{feff}'),
                path,
                &uno_theme_fluent::parse_options(),
            )
            .unwrap();
            collect(&doc.roots[0], &mut names);
        }
        assert!(names.contains("AccentFillColorDefaultBrush"));
        let mut missing = Vec::new();
        for name in names {
            let key = ResourceKey::string(&name);
            for (theme, hc) in [
                (Theme::Light, false),
                (Theme::Dark, false),
                (Theme::Dark, true),
            ] {
                if let Some(expected) = ResourceDictionary::lookup(&loader, &key, theme, hc)
                    && ResourceDictionary::lookup(&trimmed, &key, theme, hc)
                        .is_none_or(|v| v.kind() != expected.kind())
                {
                    missing.push(format!("{name} {theme:?} hc={hc}"));
                }
            }
        }
        assert!(missing.is_empty(), "{}", missing.join("\n"));
    }
}

const TOOL_TIP: &str = "ToolTip_themeresources.xaml";
const FLYOUT_PRESENTER: &str = "FlyoutPresenter_themeresources.xaml";

#[test]
fn controls_created_by_the_framework_link_their_units() {
    assert!(!module("<TextBlock/>").contains(TOOL_TIP));
    for (body, files) in [
        ("<Slider/>", &[TOOL_TIP][..]),
        (
            "<TextBox/>",
            &[
                FLYOUT_PRESENTER,
                "/CommandBar_themeresources.xaml",
                "AppBarButton_themeresources.xaml",
            ],
        ),
        // Created by a control that only a theme template names.
        ("<NumberBox/>", &[FLYOUT_PRESENTER]),
        (
            "<Border><FlyoutBase.AttachedFlyout><Flyout/></FlyoutBase.AttachedFlyout></Border>",
            &[FLYOUT_PRESENTER],
        ),
    ] {
        let module = module(body);
        for file in files {
            assert!(module.contains(file), "{body}: {file}");
        }
    }
}

#[test]
fn properties_that_create_controls_link_their_units() {
    let style = |setter: &str| {
        format!(
            r#"<Page.Resources><Style x:Key="S" TargetType="TextBlock">{setter}</Style></Page.Resources>"#
        )
    };
    for body in [
        r#"<TextBlock ToolTipService.ToolTip="Tip"/>"#.to_owned(),
        r#"<TextBlock ToolTipService.ToolTip="False"/>"#.into(),
        "<TextBlock><ToolTipService.ToolTip>Tip</ToolTipService.ToolTip></TextBlock>".into(),
        style(r#"<Setter Property="ToolTipService.ToolTip" Value="Tip"/>"#),
        style(r#"<Setter Property="(ToolTipService.ToolTip)" Value="Tip"/>"#),
        r#"<Page.Resources><VisualState x:Key="S"><VisualState.Setters><Setter Target="Block.(ToolTipService.ToolTip)" Value="Tip"/></VisualState.Setters></VisualState></Page.Resources>"#.into(),
    ] {
        assert!(module(&body).contains(TOOL_TIP), "{body}");
    }
}

/// An AppBarButton with accelerator text gives itself a tooltip (AppBarButtonHelpers.h:265-321).
#[test]
fn accelerator_texts_and_uids_link_the_tool_tip_units() {
    let mut missing = Vec::new();
    for body in [
        r#"<AppBarButton Label="Save" KeyboardAcceleratorTextOverride="Ctrl+S"/>"#,
        r#"<AppBarButton KeyboardAcceleratorTextOverride="{Binding Text}"/>"#,
        r#"<AppBarToggleButton Label="Bold" KeyboardAcceleratorTextOverride="Ctrl+B"/>"#,
        r#"<Page.Resources><Style x:Key="S" TargetType="AppBarButton"><Setter Property="KeyboardAcceleratorTextOverride" Value="Ctrl+S"/></Style></Page.Resources>"#,
        r#"<Page.Resources><Style x:Key="S" TargetType="AppBarToggleButton"><Setter Property="AppBarToggleButton.KeyboardAcceleratorTextOverride" Value="Ctrl+B"/></Style></Page.Resources>"#,
        // The .resw file can set ToolTipService.ToolTip on any element.
        r#"<TextBlock x:Uid="Hint"/>"#,
        r#"<Border><Button x:Uid="Save" Content="Save"/></Border>"#,
        r#"<Page.Resources><DataTemplate x:Key="Row"><Border x:Uid="Row"/></DataTemplate></Page.Resources>"#,
    ] {
        if !module(body).contains(TOOL_TIP) {
            missing.push(body);
        }
    }
    assert!(missing.is_empty(), "{missing:#?}");
    for body in [
        "<TextBlock/>",
        r#"<AppBarButton Label="Save"/>"#,
        r#"<AppBarToggleButton Label="Bold"/>"#,
        // Only an element can own a tooltip.
        r#"<TextBlock><Run x:Uid="Hint"/></TextBlock>"#,
        r#"<Page.Resources><SolidColorBrush x:Key="B" x:Uid="Brush"/></Page.Resources>"#,
    ] {
        assert!(!module(body).contains(TOOL_TIP), "{body}");
    }
}

fn failure(body: &str) -> uno_xamlc::CompileError {
    match compile(&job(), &[("Example.xaml".into(), page(body))].into()) {
        Err(error) => error,
        Ok(_) => panic!("must not compile: {body}"),
    }
}

#[test]
fn system_keys_compile_and_unknown_keys_do_not() {
    for key in [
        "SystemAccentColor",
        "SystemBaseHighColor",
        "ApplicationForegroundThemeBrush",
        "SystemControlForegroundBaseHighBrush",
        "SystemColorWindowColor",
        "ControlContentThemeFontSize",
    ] {
        module(&format!(r#"<Border Tag="{{ThemeResource {key}}}"/>"#));
    }
    // The second key has the prefix of the system brushes, and the framework supplies neither.
    for key in ["NoSuchKey", "SystemControlNoSuchBrush"] {
        let error = failure(&format!(r#"<Border Tag="{{ThemeResource {key}}}"/>"#));
        assert_eq!(error.position().file, "Example.xaml");
        assert_eq!((error.position().line, error.position().column), (2, 18));
        assert!(error.to_string().contains(key), "{error}");
    }
}

#[test]
fn a_converter_in_x_bind_must_name_a_known_resource() {
    let bind = |key: &str| {
        format!(
            r#"<Border><TextBlock x:Name="A" Text="x"/><Border.Child><TextBlock Text="{{x:Bind A.Text, Converter={{StaticResource {key}}}, ConverterParameter='{{0}}'}}"/></Border.Child></Border>"#
        )
    };
    let error = failure(&bind("Missing"));
    assert_eq!(error.position().file, "Example.xaml");
    assert_eq!(error.position().line, 2);
    assert!(error.to_string().contains("Missing"), "{error}");
}

#[test]
fn an_alias_of_its_own_name_links_the_outer_definition() {
    const SLIDER: &str = "Slider_themeresources.xaml";
    const ALIAS: &str =
        r#"<StaticResource x:Key="SliderVerticalWidth" ResourceKey="SliderVerticalWidth"/>"#;
    let resources = |entries: &str| format!("<Page.Resources>{entries}</Page.Resources>");
    let variants = ["Light", "Dark", "HighContrast"]
        .map(|name| format!(r#"<ResourceDictionary x:Key="{name}">{ALIAS}</ResourceDictionary>"#))
        .concat();
    for body in [
        resources(ALIAS),
        resources(&format!("<ResourceDictionary>{ALIAS}</ResourceDictionary>")),
        resources(&format!(
            "<ResourceDictionary><ResourceDictionary.MergedDictionaries><ResourceDictionary>{ALIAS}</ResourceDictionary></ResourceDictionary.MergedDictionaries></ResourceDictionary>"
        )),
        resources(&format!(
            "<ResourceDictionary><ResourceDictionary.ThemeDictionaries>{variants}</ResourceDictionary.ThemeDictionaries></ResourceDictionary>"
        )),
        format!("<Border><Border.Resources>{ALIAS}</Border.Resources></Border>"),
    ] {
        assert!(module(&body).contains(SLIDER), "{body}");
    }
    // The outer definition can also be the page's own, in which case no unit is needed.
    let outer = r#"<x:Double x:Key="SliderVerticalWidth">4</x:Double>"#;
    for body in [
        format!(
            "{}<Border><Border.Resources>{ALIAS}</Border.Resources></Border>",
            resources(outer)
        ),
        resources(&format!(
            "<ResourceDictionary><ResourceDictionary.MergedDictionaries><ResourceDictionary>{ALIAS}</ResourceDictionary></ResourceDictionary.MergedDictionaries>{outer}</ResourceDictionary>"
        )),
    ] {
        assert!(!module(&body).contains(SLIDER), "{body}");
    }
    // An alias that nothing outside defines is an error, not a silent null.
    let error = failure(&resources(
        r#"<StaticResource x:Key="Mine" ResourceKey="Mine"/>"#,
    ));
    assert!(error.to_string().contains("'Mine'"), "{error}");
}

#[test]
fn an_alias_of_its_own_name_in_an_app_or_a_dictionary_file_links_the_unit() {
    const XMLNS: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;
    const ALIAS: &str =
        r#"<StaticResource x:Key="SliderVerticalWidth" ResourceKey="SliderVerticalWidth"/>"#;
    let app = |entries: &str| {
        format!(
            r#"<Application {XMLNS} x:Class="fixtures.App"><Application.Resources><ResourceDictionary>{entries}</ResourceDictionary></Application.Resources></Application>"#
        )
    };
    let merged = r#"<ResourceDictionary.MergedDictionaries><ResourceDictionary Source="Sizes.xaml"/></ResourceDictionary.MergedDictionaries>"#;
    let file = format!("<ResourceDictionary {XMLNS}>{ALIAS}</ResourceDictionary>");
    for sources in [
        vec![("App.xaml", app(ALIAS))],
        vec![("App.xaml", app(merged)), ("Sizes.xaml", file)],
    ] {
        let sources = sources
            .into_iter()
            .chain([("A.xaml", page("<Border/>"))])
            .map(|(name, text)| (name.to_owned(), text))
            .collect();
        let theme = &compile(&job(), &sources).unwrap()["theme.rs"];
        assert!(theme.contains("Slider_themeresources.xaml"));
    }
}

#[test]
fn an_opted_out_dictionary_may_define_any_key() {
    let resources = |compile: &str| {
        format!(
            r#"<Page.Resources><ResourceDictionary><ResourceDictionary.MergedDictionaries><ResourceDictionary Source="Skins/Runtime.xaml" xmlns:xamlc="urn:uno-rust:xamlc" {compile}/></ResourceDictionary.MergedDictionaries></ResourceDictionary></Page.Resources><Border Background="{{StaticResource RuntimeBrush}}" Width="{{StaticResource SliderVerticalWidth}}"/>"#
        )
    };
    // It still selects the Fluent unit of a key that Fluent defines.
    let module = module(&resources(r#"xamlc:Compile="False""#));
    assert!(module.contains("Slider_themeresources.xaml"));
    assert!(failure(&resources("")).to_string().contains("runtime.xaml"));
    // Outside that scope the key is still unknown.
    let error = failure(&format!(
        r#"<StackPanel><Border>{}</Border><Border Background="{{StaticResource RuntimeBrush}}"/></StackPanel>"#,
        r#"<Border.Resources><ResourceDictionary Source="Skins/Runtime.xaml" xmlns:xamlc="urn:uno-rust:xamlc" xamlc:Compile="False"/></Border.Resources>"#
    ));
    assert!(error.to_string().contains("'RuntimeBrush'"), "{error}");
}

/// An extension can name any dictionary of the job, so the build cannot know the keys.
#[test]
fn a_computed_source_may_define_any_key() {
    const XMLNS: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;
    const COMPUTED: &str = r#"<ResourceDictionary Source="{CustomResource Which}"/>"#;
    const USE: &str = r#"<Border Background="{StaticResource PalBrush}"/>"#;
    let dictionary = |entries: &str| format!("<ResourceDictionary {XMLNS}>{entries}</ResourceDictionary>");
    let merged = |entries: &str| {
        format!("<ResourceDictionary.MergedDictionaries>{entries}</ResourceDictionary.MergedDictionaries>")
    };
    let resources = |entries: &str| {
        format!("<Page.Resources><ResourceDictionary>{entries}</ResourceDictionary></Page.Resources>")
    };
    let themed = |name: &str, entries: &str| {
        format!(
            r#"<ResourceDictionary.ThemeDictionaries><ResourceDictionary x:Key="{name}">{entries}</ResourceDictionary></ResourceDictionary.ThemeDictionaries>"#
        )
    };
    let build = |body: &str, file: Option<(&str, String)>| {
        let pal = dictionary(r#"<SolidColorBrush x:Key="PalBrush" Color="Lime"/>"#);
        let sources = [("A.xaml", page(body)), ("Pal.xaml", pal)]
            .into_iter()
            .chain(file)
            .map(|(name, text)| (name.to_owned(), text))
            .collect();
        compile(&job(), &sources).map(|mut files| files.remove("theme.rs").unwrap())
    };
    let app = format!(
        r#"<Application {XMLNS} x:Class="fixtures.App"><Application.Resources><ResourceDictionary>{}</ResourceDictionary></Application.Resources></Application>"#,
        merged(COMPUTED)
    );
    for (place, body, file) in [
        ("page", resources(&merged(COMPUTED)) + USE, None),
        ("app", USE.into(), Some(("App.xaml", app))),
        (
            "theme dictionary",
            resources(&themed("Default", &merged(COMPUTED))) + USE,
            None,
        ),
        (
            "file",
            resources(&merged(r#"<ResourceDictionary Source="Skin.xaml"/>"#)) + USE,
            Some(("Skin.xaml", dictionary(&merged(COMPUTED)))),
        ),
    ] {
        build(&body, file).unwrap_or_else(|e| panic!("{place}: {e}"));
    }
    // It still selects the Fluent unit of a key that Fluent defines.
    let slider = r#"<Border Width="{StaticResource SliderVerticalWidth}"/>"#;
    let theme = build(&(resources(&merged(COMPUTED)) + slider), None).unwrap();
    assert!(theme.contains("Slider_themeresources.xaml"));
    // Outside its scope the key is still unknown, and so it is for the other themes.
    let error = build(
        &format!("<StackPanel><Border><Border.Resources>{COMPUTED}</Border.Resources></Border>{USE}</StackPanel>"),
        None,
    )
    .unwrap_err();
    assert!(error.to_string().contains("'PalBrush'"), "{error}");
    let light = resources(&themed("Light", &merged(COMPUTED))) + USE;
    let error = build(&light, None).unwrap_err().to_string();
    assert!(error.contains("'PalBrush' for Dark, HighContrast"), "{error}");
}

/// Only ItemsControl itself has a presenter without a style.
#[test]
fn an_app_type_derived_from_items_control_needs_a_unit() {
    let mut job = job();
    let path = std::env::temp_dir().join(format!("uno-xamlc-items-{}.json", std::process::id()));
    job.types_file = Some(path.clone());
    std::fs::write(
        &path,
        r#"[{"name":"fixtures.MyItems","base":"Microsoft.UI.Xaml.Controls.ItemsControl","properties":[]}]"#,
    )
    .unwrap();
    let body = page(r#"<local:MyItems xmlns:local="using:fixtures"/>"#);
    let error = compile(&job, &[("A.xaml".into(), body)].into()).unwrap_err();
    std::fs::remove_file(path).unwrap();
    assert!(
        error.to_string().contains("no Fluent style unit for MyItems"),
        "{error}"
    );
}

#[test]
fn a_key_that_fluent_lacks_must_be_defined_for_every_theme() {
    let variants = |names: &[&str], key: &str| {
        let entries: String = names
            .iter()
            .map(|name| format!(r#"<ResourceDictionary x:Key="{name}"><x:Double x:Key="{key}">4</x:Double><StaticResource x:Key="Alias{name}" ResourceKey="{key}"/></ResourceDictionary>"#))
            .collect();
        format!(
            r#"<Page.Resources><ResourceDictionary><ResourceDictionary.ThemeDictionaries>{entries}</ResourceDictionary.ThemeDictionaries></ResourceDictionary></Page.Resources><Border Width="{{StaticResource {key}}}"/>"#
        )
    };
    let error = failure(&variants(&["Light"], "OnlyHere"));
    let column = page(&variants(&["Light"], "OnlyHere"))
        .lines()
        .nth(1)
        .unwrap()
        .find("{StaticResource OnlyHere")
        .unwrap();
    assert_eq!((error.position().line, error.position().column), (2, column as u32 + 1));
    let text = error.to_string();
    assert!(text.contains("'OnlyHere'") && text.contains("Dark, HighContrast"), "{text}");
    assert!(!text.contains("Light"), "{text}");
    let text = failure(&variants(&["Light", "HighContrast"], "OnlyHere")).to_string();
    assert!(text.contains("Dark") && !text.contains("HighContrast"), "{text}");
    // High contrast uses Dark as its base, and every theme falls back to Default.
    for names in [&["Light", "Dark"][..], &["Default"], &["Light", "Default"]] {
        module(&variants(names, "OnlyHere"));
    }
    assert!(
        module(&variants(&["Light"], "SliderVerticalWidth"))
            .contains("Slider_themeresources.xaml")
    );
    // An entry of the Light dictionary is only read in Light, so Light is all it needs.
    let app = format!(
        r#"<Application xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" x:Class="fixtures.App"><Application.Resources>{}</Application.Resources></Application>"#,
        r#"<ResourceDictionary><ResourceDictionary.ThemeDictionaries><ResourceDictionary x:Key="Light"><x:Double x:Key="AppLight">4</x:Double></ResourceDictionary></ResourceDictionary.ThemeDictionaries></ResourceDictionary>"#
    );
    let user = |name: &str| {
        let body = format!(
            r#"<Page.Resources><ResourceDictionary><ResourceDictionary.ThemeDictionaries><ResourceDictionary x:Key="{name}"><StaticResource x:Key="Mine" ResourceKey="AppLight"/></ResourceDictionary><ResourceDictionary x:Key="Default"/></ResourceDictionary.ThemeDictionaries></ResourceDictionary></Page.Resources>"#
        );
        let sources = [("App.xaml".into(), app.clone()), ("A.xaml".into(), page(&body))];
        compile(&job(), &sources.into())
    };
    user("Light").expect("Light only");
    assert!(user("Dark").unwrap_err().to_string().contains("'AppLight'"));
}
