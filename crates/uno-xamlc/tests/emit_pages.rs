//! Execute the checked-in output through the same activation path as an app.
#[path = "generated/pages/mod.rs"]
mod generated;

use uno_dispatch::DispatcherQueue;
use uno_element::{Frame, FrameworkElement, Page, TextBlock};
use uno_host::HostCallbacks;
use uno_props::Value;

extern "C" fn noop(_: *mut std::ffi::c_void) {}

#[test]
fn tracer_hello_page_navigates_initialized() {
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    generated::register_all();
    let frame = Frame::create();
    let ty = generated::hello::register();
    assert!(Frame::navigate(&frame, ty, None).expect("navigate"));
    queue.pump(0).expect("UI thread");
    assert_ne!(queue.next_wake(), Some(0));
    let Value::Object(page) = Frame::content(&frame) else {
        panic!("expected page")
    };
    let component = Page::component(&page).expect("component");
    let hello = component
        .downcast_ref::<generated::hello::HelloPage>()
        .expect("HelloPage");
    assert!(matches!(TextBlock::text(&hello.greeting), Value::Str(s) if &*s == "Hello, world!"));
    assert!(
        FrameworkElement::find_name(&page, "Greeting")
            .expect("Greeting")
            .ptr_eq(&hello.greeting)
    );
}

use std::fs;
use uno_xaml::{XamlReader, namespace::PlatformProfile};
use uno_xamlc::{Job, check, generate};

const NS: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" xmlns:f="using:fixtures""#;

fn with_job(text: &str, test: impl FnOnce(&Job)) {
    let dir = std::env::temp_dir().join(format!(
        "xamlc-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let job = Job {
        xaml_dir: dir.join("in"),
        out_dir: dir.join("out"),
        profile: Some(PlatformProfile::WebAssembly),
        code_behind_dir: None,
        types_file: None,
        theme: None,
        class_less_name: None,
        rust_types_file: None,
    };
    fs::create_dir_all(&job.xaml_dir).expect("input directory");
    fs::write(job.xaml_dir.join("Example.xaml"), text.replace("NS", NS)).expect("input page");
    test(&job);
    fs::remove_dir_all(dir).expect("remove test directory");
}

#[test]
fn class_less_page_registered_under_job_name() {
    #[path = "generated/catalog_regressions/mod.rs"]
    mod pages;
    let text = include_str!("fixtures/catalog_regressions/Welcome.xaml");
    with_job(text, |job| {
        let named = Job {
            class_less_name: Some("fixtures.{Stem}Page".into()),
            ..job.clone()
        };
        let files =
            uno_xamlc::compile(&named, &[("Welcome.xaml".into(), text.into())].into()).unwrap();
        assert_eq!(
            files["welcome.rs"],
            include_str!("generated/catalog_regressions/welcome.rs").replace("\r\n", "\n")
        );
    });
    let _queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    pages::register_all();
    let ty = uno_meta::metadata_api::type_by_name("fixtures.WelcomePage").unwrap();
    let frame = Frame::create();
    assert!(Frame::navigate(&frame, ty, None).unwrap());
    let Value::Object(page) = Frame::content(&frame) else {
        panic!("expected page")
    };
    assert!(
        Page::component(&page)
            .unwrap()
            .is::<pages::welcome::WelcomePage>()
    );
    assert!(FrameworkElement::find_name(&page, "Launcher").is_some());
}

#[test]
fn class_less_name_without_stem_is_rejected() {
    with_job("\n<Page NS/>", |job| {
        for (template, message) in [
            ("catalog.Fixed", "{Stem}"),
            ("bad-name.{Stem}", "invalid class"),
        ] {
            let job = Job {
                class_less_name: Some(template.into()),
                ..job.clone()
            };
            let err = generate(&job).unwrap_err();
            assert!(err.message().contains(message), "{err}");
            assert_eq!(err.position().line, 2);
            assert_eq!(err.position().file, "Example.xaml");
        }
    });
}

fn rejects(text: &str) -> String {
    let mut message = String::new();
    with_job(text, |job| {
        let error = generate(job).expect_err("invalid markup must be rejected");
        let pos = error.position();
        assert!(
            pos.line > 0 && pos.column > 0 && pos.file == "Example.xaml",
            "{error}"
        );
        message = error.message().to_owned();
    });
    message
}

#[test]
fn invalid_and_duplicate_names_fail_before_writing_rust() {
    for name in ["match", "9lives", "a-b", "self", "_", "page", "ñ"] {
        rejects(&format!(r#"<Page NS><Border x:Name="{name}"/></Page>"#));
    }
    for name in ["MyBorder", "my_border"] {
        rejects(&format!(
            r#"<Page NS><Grid><Border x:Name="MyBorder"/><Border x:Name="{name}"/></Grid></Page>"#
        ));
    }
    rejects(r#"<Page NS x:Class="fixtures.Not-Rust"/>"#);
}

#[test]
fn field_modifier_controls_root_and_child_visibility() {
    for (modifier, visibility) in [
        ("public", "pub "),
        ("Public", "pub "),
        ("private", ""),
        ("Private", ""),
    ] {
        let markup = format!(
            r#"<Page NS x:Name="Root" x:FieldModifier="{modifier}"><Border x:Name="Child" x:FieldModifier="{modifier}"/></Page>"#
        );
        with_job(&markup, |job| {
            generate(job).expect("field modifier");
            let source = fs::read_to_string(job.out_dir.join("example.rs")).expect("page");
            for field in [
                "root: Weak<DependencyObject>,",
                "child: Strong<DependencyObject>,",
            ] {
                let declaration = format!("{visibility}{field}");
                assert!(
                    source.lines().any(|line| line.trim() == declaration),
                    "{declaration}"
                );
            }
        });
    }
    for modifier in ["internal", "PUBLIC", ""] {
        assert!(
            rejects(&format!(r#"<Page NS x:FieldModifier="{modifier}"/>"#))
                .contains("expected public or private x:FieldModifier")
        );
    }
}

#[test]
fn positioned_errors_match_the_loader() {
    for text in [
        "<Page NS><Bogus/></Page>",
        r#"<Page NS><Border Bogus="1"/></Page>"#,
        r#"<Page NS><Border Width="bad"/></Page>"#,
    ] {
        let error = XamlReader::load(&text.replace("NS", NS), None)
            .err()
            .expect("loader error");
        assert_eq!(rejects(text), error.message());
    }
}

#[test]
fn empty_document_is_positioned() {
    rejects("");
}

#[test]
fn deferred_directives_are_explicit_errors() {
    for directive in ["Phase", "Shared", "Type", "Null"] {
        let message = rejects(&format!(
            r#"<Page NS><Border x:{directive}="true"/></Page>"#
        ));
        assert!(
            message.contains("not supported by the compiler yet"),
            "{message}"
        );
    }
}

#[test]
fn recursive_component_is_rejected() {
    assert!(
        rejects(r#"<Page NS x:Class="fixtures.Example"><f:Example/></Page>"#).contains("cycle")
    );
}

#[test]
fn drift_is_byte_exact_and_reports_extra_and_missing_files() {
    with_job("<Page NS/>", |job| {
        generate(job).expect("generate");
        assert!(check(job).expect("no drift").is_empty());
        fs::write(job.out_dir.join("extra.rs"), "").expect("extra");
        fs::write(job.out_dir.join("mod.rs"), "changed").expect("changed");
        fs::remove_file(job.out_dir.join("helpers.rs")).expect("missing");
        let drift = check(job).expect("drift");
        assert_eq!(drift.len(), 3);
        for suffix in ["mod.rs: drifted", "helpers.rs: missing", "extra.rs: extra"] {
            assert!(drift.iter().any(|line| line.ends_with(suffix)));
        }
    });
}

use uno_base::Strong;
use uno_element::{
    ContentRoot, FontFamily, Geometry, Grid, Panel, RowDefinitionCollection, UIElementCollection,
    UserControl, activate_type, composition_target,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, property_by_name, type_by_name, type_info};
use uno_meta::tables::*;
use uno_props::DependencyObject;
use uno_types::SizeF;

fn object(value: Value) -> Strong<DependencyObject> {
    let Value::Object(obj) = value else {
        panic!("expected object: {value:?}")
    };
    obj
}

fn named(page: &DependencyObject, name: &str) -> Strong<DependencyObject> {
    FrameworkElement::find_name(page, name).unwrap_or_else(|| panic!("missing {name}"))
}

fn render(page: &Strong<DependencyObject>) -> Vec<u8> {
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    let factory = SkiaDrawingFactory::load_default().expect("Skia");
    let root = std::rc::Rc::new(ContentRoot::new());
    root.set_size(SizeF {
        width: 160.0,
        height: 96.0,
    });
    root.set_root_visual(Some(page.clone())).expect("attach");
    uno_element::update_layout(&root).expect("layout");
    queue.pump(0).expect("pump");
    let snapshot = composition_target::frame(&root, &factory, 0).expect("frame");
    let mut target = factory.create_software_target(160, 96).expect("surface");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    target.read_pixels()
}

fn values() -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    uno_imaging::install_package_provider(std::ptr::null_mut(), |_, path| match path.as_str() {
        "Strings/Resources.resw" => Some(
            r#"<root>
        <data name="Title.Text"><value>Localized!</value></data>
        <data name="Title.Width"><value>96</value></data>
        <data name="Title.AutomationProperties.Name"><value>Label</value></data>
        </root>"#,
        ),
        _ => None,
    });
    let generated = activate_type(generated::values::register()).expect("generated");
    let loaded =
        XamlReader::load(include_str!("fixtures/pages/Values.xaml"), None).expect("loader");
    (generated, loaded)
}

#[test]
fn values_render_pixel_equal_to_loader() {
    let (compiled, loaded) = values();
    let pixels = render(&compiled);
    let reference = render(&loaded);
    assert!(
        pixels.as_chunks::<4>().0.iter().any(|p| p != &pixels[..4]),
        "expected visible content"
    );
    assert_eq!(
        pixels
            .iter()
            .zip(&reference)
            .filter(|(a, b)| a != b)
            .count(),
        0
    );
    assert_eq!(pixels.len(), reference.len());
}

#[test]
fn properties_and_collections_match_loader() {
    let (compiled, loaded) = values();
    for (name, properties) in [
        ("Layout", &[PROP_PANEL_BACKGROUND][..]),
        (
            "Card",
            &[
                PROP_BORDER_PADDING,
                PROP_BORDER_CORNERRADIUS,
                PROP_BORDER_BACKGROUND,
                PROP_FRAMEWORKELEMENT_WIDTH,
                PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
                PROP_UIELEMENT_ISHITTESTVISIBLE,
            ],
        ),
        ("Caption", &[PROP_TEXTBLOCK_TEXT, PROP_TEXTBLOCK_FONTFAMILY]),
        ("Layer", &[PROP_GRID_ROW]),
        (
            "Triangle",
            &[PROP_CANVAS_LEFT, PROP_PATH_DATA, PROP_SHAPE_FILL],
        ),
        (
            "Localized",
            &[
                PROP_CANVAS_LEFT,
                PROP_TEXTBLOCK_TEXT,
                PROP_FRAMEWORKELEMENT_WIDTH,
                PROP_AUTOMATIONPROPERTIES_NAME,
            ],
        ),
    ] {
        let a = named(&compiled, name);
        let b = named(&loaded, name);
        assert_eq!(a.type_index(), b.type_index());
        for &prop in properties {
            let x = a.get_value(PropertyIndex(prop));
            let y = b.get_value(PropertyIndex(prop));
            match (&x, &y) {
                (Value::F64(x), Value::F64(y)) if x.is_nan() && y.is_nan() => {}
                (Value::Object(x), Value::Object(y)) => {
                    assert!(!x.ptr_eq(y));
                    assert_eq!(x.type_index(), y.type_index());
                    match prop {
                        PROP_TEXTBLOCK_FONTFAMILY => {
                            assert_eq!(FontFamily::source(x), FontFamily::source(y))
                        }
                        PROP_PATH_DATA => assert_eq!(Geometry::bounds(x), Geometry::bounds(y)),
                        _ => assert_eq!(
                            x.get_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR)),
                            y.get_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR))
                        ),
                    }
                }
                _ => assert_eq!(x, y, "{name} {prop}"),
            }
        }
    }
    for page in [&compiled, &loaded] {
        let grid = object(UserControl::content(page));
        assert!(grid.ptr_eq(&named(page, "Layout")));
        let children = Panel::children(&grid).expect("children");
        assert_eq!(UIElementCollection::size(&children), 2);
        for (index, name) in [(0, "Card"), (1, "Layer")] {
            assert!(
                object(UIElementCollection::get_at(&children, index).expect("child"))
                    .ptr_eq(&named(page, name))
            );
        }
        assert!(
            object(named(page, "Card").get_value(PropertyIndex(PROP_BORDER_CHILD)))
                .ptr_eq(&named(page, "Caption"))
        );
        let rows = Grid::row_definitions(&grid);
        assert_eq!(RowDefinitionCollection::size(&rows), 2);
        for index in 0..2 {
            let height = |rows: &DependencyObject| {
                object(RowDefinitionCollection::get_at(rows, index).expect("row"))
                    .get_value(PropertyIndex(PROP_ROWDEFINITION_HEIGHT))
            };
            assert_eq!(
                height(&rows),
                height(&Grid::row_definitions(&named(&loaded, "Layout")))
            );
        }
        assert!(
            matches!(TextBlock::text(&named(page,"Localized")),Value::Str(t) if &*t=="Localized!")
        );
    }
}

#[test]
fn nested_user_control_owns_a_separate_namescope() {
    let page = activate_type(generated::nested_user_control::register()).expect("outer");
    let component = Page::component(&page).expect("component");
    let outer = component
        .downcast_ref::<generated::nested_user_control::NestedPage>()
        .expect("outer type");
    let inner = Page::component(&outer.inner).expect("inner component");
    let widget = inner
        .downcast_ref::<generated::widget::Widget>()
        .expect("widget");
    assert!(outer.caption.ptr_eq(&named(&page, "Caption")));
    assert!(widget.caption.ptr_eq(&named(&outer.inner, "Caption")));
    assert!(!outer.caption.ptr_eq(&widget.caption));
    let weak = page.downgrade();
    drop(page);
    assert!(
        weak.upgrade().is_none(),
        "the component cannot keep its page alive"
    );
}

#[test]
fn app_metadata_uses_runtime_ids_and_typed_defaults() {
    use uno_meta::dynamic_metadata::{register_property, register_type};
    let other = register_type("unrelated.Control", TypeIndex(TYPE_CONTROL)).expect("other");
    register_property(other, "Test", VALUE_KIND_STRING, 0, 0).expect("other property");
    generated::register_all();
    generated::register_all();
    let ty = type_by_name("fixtures.Badge").expect("badge");
    assert_eq!(
        type_info(ty).expect("metadata").base(),
        Some(TypeIndex(TYPE_USERCONTROL))
    );
    let prop = property_by_name(ty, "Count").expect("Count");
    let page = activate_type(generated::nested_user_control::register()).expect("page");
    let serial = property_by_name(ty, "Serial").expect("64-bit property");
    assert_eq!(
        named(&page, "Badge").get_value(serial),
        Value::I64(i64::MAX - 1)
    );
    assert_eq!(
        named(&page, "DefaultBadge").get_value(serial),
        Value::I64(-1)
    );
    assert_eq!(named(&page, "Badge").get_value(prop), Value::I32(37));
    assert_eq!(named(&page, "DefaultBadge").get_value(prop), Value::I32(7));
}

#[test]
fn field_modifier_only_hides_the_private_field() {
    let code = include_str!("generated/pages/nested_user_control.rs");
    assert!(code.contains("pub badge: Strong<DependencyObject>"));
    assert!(code.contains("\n    default_badge: Strong<DependencyObject>"));
}

#[test]
fn root_only_page_renders_like_an_empty_page() {
    let page = activate_type(generated::empty::register()).expect("empty");
    assert!(
        Page::component(&page)
            .expect("component")
            .is::<generated::empty::EmptyPage>()
    );
    assert!(matches!(UserControl::content(&page), Value::Null));
    assert!(render(&page) == render(&Page::create()));
}

#[test]
fn image_sources_are_created_per_instance() {
    let ty = generated::nested_user_control::register();
    let source = || {
        let page = activate_type(ty).expect("page");
        object(named(&page, "Logo").get_value(PropertyIndex(PROP_IMAGE_SOURCE)))
    };
    let (a, b) = (source(), source());
    assert!(!a.ptr_eq(&b));
    assert_eq!(
        uno_imaging::BitmapImage::absolute_uri(&a).as_deref(),
        Some("ms-appx:///Assets/logo.png")
    );
}

#[test]
fn uri_and_mixed_inline_content_match_loader() {
    let compiled = activate_type(generated::nested_user_control::register()).expect("page");
    let loaded = XamlReader::load(include_str!("fixtures/pages/NestedUserControl.xaml"), None)
        .expect("loader");
    for page in [&compiled, &loaded] {
        let link = named(page, "Link");
        let uri = uno_element::buttons::HyperlinkButton::navigate_uri(&link).expect("absolute URI");
        assert_eq!(uri.to_string(), "https://example.com/docs");
    }
    let text = |page: &DependencyObject| TextBlock::text(&named(page, "Mixed"));
    assert_eq!(text(&compiled), text(&loaded));
    assert!(matches!(text(&compiled),Value::Str(s) if &*s=="Hello there!"));
}

#[test]
fn cli_distinguishes_drift_and_compiler_errors() {
    with_job("<Page NS/>", |job| {
        let run = |command: &str| {
            std::process::Command::new(env!("CARGO_BIN_EXE_uno-xamlc"))
                .args([
                    command,
                    "--class-less-name",
                    "catalog.{Stem}Page",
                    "--profile",
                    "wasm",
                    "--xaml",
                ])
                .arg(&job.xaml_dir)
                .arg("--out")
                .arg(&job.out_dir)
                .output()
                .expect("run compiler")
        };
        assert!(run("gen").status.success());
        assert!(run("check").status.success());
        assert!(
            fs::read_to_string(job.out_dir.join("example.rs"))
                .unwrap()
                .contains("catalog.ExamplePage")
        );
        fs::write(job.out_dir.join("mod.rs"), "drift").expect("alter output");
        let drift = run("check");
        assert_eq!(drift.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&drift.stdout).contains("mod.rs: drifted"));
        fs::write(job.xaml_dir.join("Example.xaml"), "<").expect("malformed input");
        let bad = run("gen");
        assert_eq!(bad.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&bad.stderr).contains("Example.xaml:1:"));
        assert_eq!(
            fs::read_to_string(job.out_dir.join("mod.rs")).expect("preserved"),
            "drift"
        );
    });
}

#[test]
fn cli_compiles_for_one_platform_or_for_the_target_of_the_build() {
    let page = r#"<Page NS xmlns:android="http://uno.ui/android" xmlns:ios="http://uno.ui/ios"><StackPanel android:Tag="android" ios:Tag="ios"/></Page>"#;
    with_job(page, |job| {
        let run = |options: &[&str]| {
            let status = std::process::Command::new(env!("CARGO_BIN_EXE_uno-xamlc"))
                .args(["gen", "--xaml"])
                .arg(&job.xaml_dir)
                .arg("--out")
                .arg(&job.out_dir)
                .args(options)
                .output()
                .expect("run compiler")
                .status;
            let read = |name: &str| fs::read_to_string(job.out_dir.join(name)).unwrap_or_default();
            (status.code(), ["example.rs", "android/example.rs", "desktop/example.rs"].map(read))
        };
        for platform in ["android", "ios"] {
            let (code, [page, ..]) = run(&["--profile", platform]);
            assert_eq!(code, Some(0), "{platform}");
            assert!(page.contains(&format!("\"{platform}\"")), "{page}");
        }
        let (code, [page, android, desktop]) = run(&[]);
        assert_eq!(code, Some(0));
        assert!(page.is_empty());
        assert!(android.contains("\"android\"") && !desktop.is_empty() && !desktop.contains("\"android\""));
        assert_eq!(run(&["--profile", "beos"]).0, Some(2));
    });
}

#[test]
fn compile_sets_do_not_leak_types_or_replace_runtime_registrations() {
    let runtime =
        uno_meta::dynamic_metadata::register_type("fixtures.Example", TypeIndex(TYPE_CONTROL))
            .expect("runtime type");
    with_job(r#"<Page NS x:Class="fixtures.Example"/>"#, |job| {
        generate(job).expect("different base in compiler");
        assert!(check(job).expect("same compile set").is_empty());
        assert_eq!(type_by_name("fixtures.Example"), Some(runtime));
        assert_eq!(
            type_info(runtime).expect("restored").base(),
            Some(TypeIndex(TYPE_CONTROL))
        );
        fs::write(
            job.xaml_dir.join("Example.xaml"),
            format!(r#"<Page {NS} x:Class="fixtures.Temporary"><f:Example/></Page>"#),
        )
        .expect("unknown outside the set");
        let error = generate(job).expect_err("runtime types must be invisible to compiler");
        assert!(error.message().contains("unknown type"));
        assert_eq!(type_by_name("fixtures.Example"), Some(runtime));
        assert!(type_by_name("fixtures.Temporary").is_none());
    });
}

/// A compiled app without the Fluent theme: `register_all` is all that runs before its pages, and
/// a string behind `{ThemeResource}` still becomes a value of the property's type.
#[test]
fn a_string_theme_resource_converts_without_the_loader_and_the_theme() {
    generated::register_all();
    let resources = uno_styling::Application::resources();
    uno_styling::ResourceDictionary::insert(&resources, "Space".into(), Value::Str("10".into()));
    let border = uno_element::Border::create();
    let padding = uno_meta::metadata_api::PropertyIndex(uno_meta::tables::PROP_BORDER_PADDING);
    assert!(uno_styling::set_theme_resource(&border, padding, "Space", uno_props::BaseSource::Local));
    let ten = uno_types::Thickness { left: 10.0, top: 10.0, right: 10.0, bottom: 10.0 };
    assert_eq!(border.get_value(padding), Value::Struct(uno_props::StructValue::Thickness(ten)));
}
