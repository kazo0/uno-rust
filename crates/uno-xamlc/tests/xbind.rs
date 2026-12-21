//! Generated OneTime bindings and compiler diagnostics.
#[path = "fixtures/xbind/BindPage.xaml.rs"]
mod code;
pub use code::{BindPageCode, Model};
#[path = "generated/xbind/mod.rs"]
mod generated;

use generated::bind_page::BindPage;
use uno_dispatch::DispatcherQueue;
use uno_element::{Frame, Page, TextBlock};
use uno_host::HostCallbacks;
use uno_props::Value;
use uno_xaml::namespace::PlatformProfile;
use uno_xamlc::{Job, compile};

fn job() -> Job {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/xbind");
    Job {
        xaml_dir: dir.clone(),
        code_behind_dir: Some(dir),
        out_dir: Default::default(),
        types_file: None,
        profile: PlatformProfile::SkiaDesktop,
    }
}

#[test]
fn tracer_xbind_onetime_and_bad_path() {
    extern "C" fn noop(_: *mut std::ffi::c_void) {}
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    generated::register_all();
    let converter = uno_binding::ValueConverterObject::wrap(std::rc::Rc::new(FormatNumber));
    assert!(uno_styling::ResourceDictionary::insert(
        &uno_styling::Application::resources(),
        "FormatNumber".into(),
        Value::Object(converter)
    ));
    let frame = Frame::create();
    assert!(Frame::navigate(&frame, generated::bind_page::register(), None).unwrap());
    queue.pump(0).unwrap();
    let Value::Object(page) = Frame::content(&frame) else {
        panic!("page")
    };
    let component = Page::component(&page)
        .unwrap()
        .downcast::<BindPage>()
        .unwrap();
    assert!(matches!(TextBlock::text(&component.headline), Value::Str(s) if &*s == "Welcome"));
    for (element, expected) in [
        (&component.copy, "Later"),
        (&component.converted, "3 items"),
        (&component.from_child, "Later"),
        (&component.from_call, "LaterWelcome3"),
        (&component.nested, "Nested title"),
        (&component.indexed, "Item 2"),
        (&component.formatted, "Welcome 'ok', 2.5"),
    ] {
        assert!(
            matches!(TextBlock::text(element),Value::Str(s) if &*s==expected),
            "{expected}"
        );
    }
    assert!(
        matches!(uno_element::ContentControl::content(&component.mirror),Value::Str(s) if &*s=="Run")
    );
    assert_eq!(
        component
            .mirror
            .get_value(uno_meta::metadata_api::PropertyIndex(
                uno_meta::tables::PROP_GRID_ROW
            )),
        Value::I32(3)
    );
    assert!(
        matches!(uno_element::ContentControl::content(&component.lookup),Value::Str(s) if &*s=="Keyed title")
    );
    assert!(
        matches!(TextBlock::text(&component.literal),Value::Str(s) if &*s==r#"Welcome"); println!("quoted"); //-3"#)
    );
    component.set_model(Model {
        name: "Updated".into(),
    });
    component.set_count(4);
    component.set_title("Changed".into());
    queue.pump(0).unwrap();
    assert_eq!(component.get_title(), "Changed");
    assert!(matches!(TextBlock::text(&component.nested),Value::Str(s) if &*s=="Nested title"));
    assert!(matches!(TextBlock::text(&component.converted),Value::Str(s) if &*s=="3 items"));
    assert!(matches!(TextBlock::text(&component.headline), Value::Str(s) if &*s == "Welcome"));
    Page::set_frame(&page, None).unwrap();

    let bad = include_str!("fixtures/xbind/bad/BadPath.xaml");
    let message = compile(&job(), &[("bad/BadPath.xaml".into(), bad.into())].into())
        .unwrap_err()
        .to_string();
    assert!(message.starts_with("bad/BadPath.xaml:4:30:"), "{message}");
    assert!(message.contains("Missing"), "{message}");
}

struct FormatNumber;

impl uno_binding::ValueConverter for FormatNumber {
    fn convert(
        &self,
        value: &Value,
        _: uno_meta::metadata_api::TypeIndex,
        parameter: &Value,
        language: &str,
    ) -> Result<Option<Value>, String> {
        let (Value::I32(n), Value::Str(s)) = (value, parameter) else {
            return Err("expected a number and a label".into());
        };
        assert_eq!(language, "en");
        Ok(Some(Value::Str(format!("{n} {s}").into())))
    }

    fn convert_back(
        &self,
        _: &Value,
        _: uno_meta::metadata_api::TypeIndex,
        _: &Value,
        _: &str,
    ) -> Result<Option<Value>, String> {
        panic!("OneTime must not write back")
    }
}

fn input(expr: &str) -> String {
    format!(
        r#"<UserControl xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
      xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
      xmlns:local="using:fixtures"
      x:Class="fixtures.BindPage">
    <StackPanel>
        <TextBlock Text = "{{x:Bind {expr}}}" />
        <TextBox x:Name="Box" Text="Example" />
    </StackPanel>
</UserControl>"#
    )
}

fn diagnostic(expr: &str, bad: &str) {
    let text = input(expr);
    let prefix = text.split_once(bad).unwrap().0;
    let line = prefix.matches('\n').count() + 1;
    let column = prefix.rsplit('\n').next().unwrap().chars().count() + 1;
    let err = compile(&job(), &[("BindPage.xaml".into(), text)].into())
        .unwrap_err()
        .to_string();
    assert!(
        err.starts_with(&format!("BindPage.xaml:{line}:{column}:")) && err.contains(bad),
        "{expr} {err}"
    );
}

#[test]
fn paths_resolve_from_named_elements_and_code() {
    for expr in [
        "Box.Text",
        "Model.Name",
        "Items[2].Name",
        "((TextBox)Box).Text",
        "Box.As(TextBox).Text",
        "Format(Title, 'a,b', 2.5)",
        "Count, Converter={StaticResource FormatNumber}",
    ] {
        compile(&job(), &[("BindPage.xaml".into(), input(expr))].into())
            .unwrap_or_else(|e| panic!("{expr}: {e}"));
    }
}

#[test]
fn attached_owner_resolves_in_document_namespace() {
    let mut job = job();
    job.types_file = Some(job.xaml_dir.join("xamlc-types.json"));
    compile(
        &job,
        &[("BindPage.xaml".into(), input("(local:Owner.Prop)"))].into(),
    )
    .unwrap();
}

#[test]
fn bad_steps_report_their_own_columns() {
    for (expr, bad) in [
        ("Model.NoSuch", "NoSuch"),
        ("Box.Unknown", "Unknown"),
        ("Title[2]", "[2]"),
        ("Items[2].NoName", "NoName"),
        ("((Button)Box).Content", "(Button)"),
        ("((Missing)Box).Text", "(Missing)"),
        ("Box.(Grid.Fake)", "(Grid.Fake)"),
        ("Title, BindBack=Absent", "Absent"),
        ("Count", "Count"),
        ("Box.Width", "Width"),
        ("Path=Box.\n     Bogus", "Bogus"),
        ("Box..Text", ".Text"),
        ("Box.Text;bad", ";bad"),
        ("Format(Title, 'é&amp;', Broken)", "Broken"),
    ] {
        diagnostic(expr, bad);
    }
}

#[test]
fn method_signatures_are_checked_before_rustc() {
    for (expr, bad) in [
        ("Missing(Title)", "Missing"),
        ("Format(Title)", "Format"),
        ("Format(Title, 'ok', x:True)", "x:True"),
        ("Format(Count, 'ok', 2.5)", "Count"),
    ] {
        diagnostic(expr, bad);
    }
}

#[test]
fn unsupported_field_names_its_source_location() {
    let text = input("Title").replace("fixtures.BindPage", "fixtures.BadField");
    let message = compile(&job(), &[("bad/BadField.xaml".into(), text)].into())
        .unwrap_err()
        .to_string();
    assert!(
        message.starts_with("bad/BadField.xaml.rs:2:9:")
            && message.contains("unsupported")
            && message.contains("usize"),
        "{message}"
    );
}

#[test]
fn element_names_precede_code_fields_and_cast_targets_are_checked() {
    let text = input("((Button)Box).Content")
        .replace(r#"<TextBlock Text ="#, r#"<Button Content ="#)
        .replace(
            r#"<TextBox x:Name="Box" Text="#,
            r#"<Button x:Name="Box" Content="#,
        );
    let code = compile(&job(), &[("BindPage.xaml".into(), text)].into()).unwrap();
    assert!(code["bind_page.rs"].contains("component.box_"));
    let text = input("Title.Text").replace(r#"x:Name="Box""#, r#"x:Name="Title""#);
    let code = compile(&job(), &[("BindPage.xaml".into(), text)].into()).unwrap();
    assert!(code["bind_page.rs"].contains("component.title.clone().get_value("));
}

#[test]
fn tracking_modes_validate_bind_back_before_emission() {
    for mode in ["OneWay", "TwoWay"] {
        let text = input(&format!("Title, Mode={mode}, BindBack=Format"));
        let message = compile(&job(), &[("BindPage.xaml".into(), text)].into())
            .unwrap_err()
            .to_string();
        assert!(
            message.contains("invalid BindBack method") && message.contains("Format"),
            "{message}"
        );
    }
}
