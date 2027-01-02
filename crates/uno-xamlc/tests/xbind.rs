//! Generated compiled bindings and compiler diagnostics.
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
        theme: None,
        class_less_name: None,
        rust_types_file: None,
        profile: Some(PlatformProfile::SkiaDesktop),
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
    let _window = show(&frame);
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

    let bad = include_str!("fixtures/xbind/bad/BadPath.xaml.in");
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

#[path = "fixtures/xbind/OneWayPage.xaml.rs"]
mod live;
use generated::one_way_page::OneWayPage;
pub use live::OneWayPageCode;
use std::rc::Rc;
use uno_base::Strong;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_FRAMEWORKELEMENT_DATACONTEXT;
use uno_props::DependencyObject;

/// A page whose bindings are initialised, outside a live tree.
fn live_page() -> (Strong<DependencyObject>, Rc<OneWayPage>) {
    let (page, component) = new_page();
    component.update_bindings();
    (page, component)
}

fn new_page() -> (Strong<DependencyObject>, Rc<OneWayPage>) {
    generated::register_all();
    let converter = uno_binding::ValueConverterObject::wrap(Rc::new(Number));
    uno_styling::ResourceDictionary::insert(
        &uno_styling::Application::resources(),
        "Number".into(),
        Value::Object(converter),
    );
    let page = uno_element::activate_type(generated::one_way_page::register()).unwrap();
    let component = Page::component(&page)
        .unwrap()
        .downcast::<OneWayPage>()
        .unwrap();
    (page, component)
}

fn text(element: &DependencyObject) -> String {
    let Value::Str(text) = TextBlock::text(element) else {
        panic!("expected text")
    };
    text.to_string()
}

#[test]
fn tracer_oneway_and_binding_share_notifications() {
    use generated::helpers::events;
    use uno_binding::{BindableObject, ExternalObjectReference};
    extern "C" fn changed(ctx: *mut std::ffi::c_void) {
        if let Some(owner) = events::owner::<OneWayPage>(ctx as usize)
            && owner.get_title() == "B"
        {
            owner.set_title("C".into());
        }
    }
    let _queue = queue();
    let (page, component) = new_page();
    let window = show(&page);
    let dc = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
    page.set_value(
        dc,
        Value::Object(ExternalObjectReference::wrap(component.clone())),
    )
    .unwrap();
    component.set_title("B".into());
    assert_eq!(text(&component.observed), "B");
    assert_eq!(text(&component.runtime), "B");
    component.code.borrow_mut().title = "silent".into();
    assert_eq!(text(&component.observed), "B");
    assert_eq!(text(&component.runtime), "B");
    component.notify_title_changed();
    assert_eq!(text(&component.runtime), "silent");
    let ctx = events::insert(Rc::downgrade(&component) as std::rc::Weak<dyn std::any::Any>);
    let token = component.subscribe("Title", changed, ctx);
    assert_ne!(token, 0);
    component.set("title", Value::Str("B".into())).unwrap();
    assert_eq!(text(&component.observed), "C");
    assert_eq!(text(&component.runtime), "C");
    assert_eq!(
        component.get("Title").unwrap(),
        Some(Value::Str("C".into()))
    );
    component.unsubscribe("title", token);
    events::release(ctx);
    component.set_title("B".into());
    assert_eq!(component.get_title(), "B");
    let weak = Rc::downgrade(&component);
    page.clear_value(dc).unwrap();
    drop(window);
    drop(component);
    drop(page);
    assert!(weak.upgrade().is_none());
    assert_eq!(events::live_slots(), 0);
}

#[test]
fn unsubscribe_during_notification_skips_released_context() {
    use generated::helpers::events;
    use std::cell::Cell;
    thread_local! {static TOKEN: Cell<u64> = const {Cell::new(0)};}
    extern "C" fn first(ctx: *mut std::ffi::c_void) {
        if let Some(owner) = events::owner::<OneWayPage>(ctx as usize) {
            owner.unsubscribe("title", TOKEN.get());
        }
    }
    extern "C" fn second(ctx: *mut std::ffi::c_void) {
        if let Some(owner) = events::owner::<OneWayPage>(ctx as usize) {
            owner.code.borrow_mut().title = "stale callback".into();
        }
    }
    let (_page, component) = live_page();
    let ctx = events::insert(Rc::downgrade(&component) as std::rc::Weak<dyn std::any::Any>);
    let one = component.subscribe("Title", first, ctx);
    TOKEN.set(component.subscribe("Title", second, ctx));
    component.set_title("safe".into());
    component.unsubscribe("Title", one);
    events::release(ctx);
    assert_eq!(component.get_title(), "safe");
}

use uno_element::text_editing::TextBox;
use uno_meta::tables::{EVENT_UIELEMENT_LOSTFOCUS, PROP_TEXTBOX_TEXT};

struct Number;
impl uno_binding::ValueConverter for Number {
    fn convert(
        &self,
        value: &Value,
        _: uno_meta::metadata_api::TypeIndex,
        parameter: &Value,
        language: &str,
    ) -> Result<Option<Value>, String> {
        let (Value::I32(n), Value::Str(unit), "fr") = (value, parameter, language) else {
            return Err("wrong arguments".into());
        };
        Ok((*n >= 0).then(|| Value::Str(format!("{n} {unit}").into())))
    }
    fn convert_back(
        &self,
        value: &Value,
        _: uno_meta::metadata_api::TypeIndex,
        parameter: &Value,
        language: &str,
    ) -> Result<Option<Value>, String> {
        let (Value::Str(s), Value::Str(unit), "fr") = (value, parameter, language) else {
            return Err("wrong arguments".into());
        };
        Ok(s.strip_suffix(&format!(" {unit}"))
            .and_then(|n| n.parse().ok())
            .map(Value::I32))
    }
}

#[test]
fn two_way_routes_only_the_selected_trigger() {
    let (_page, c) = live_page();
    TextBox::set_text(&c.editor, "typed").unwrap();
    assert_eq!(c.get_title(), "typed");
    assert_eq!(text(&c.observed), "typed");
    assert_eq!(text(&c.copy), "typed");
    TextBox::set_text(&c.delayed, "explicit").unwrap();
    assert_eq!(c.get_title(), "typed");
    assert!(c.update_source(&c.delayed, PropertyIndex(PROP_TEXTBOX_TEXT)));
    assert_eq!(c.get_title(), "explicit");
    TextBox::set_text(&c.on_focus, "focus").unwrap();
    assert_eq!(c.get_title(), "explicit");
    uno_props::events::raise_direct_event(
        &c.on_focus,
        uno_props::EventIndex(EVENT_UIELEMENT_LOSTFOCUS),
        &mut uno_props::RoutedEventArgs::new(),
    );
    assert_eq!(c.get_title(), "focus");
}

#[test]
fn bind_back_calls_method_without_echo() {
    let (_page, c) = live_page();
    c.set_title("start".into());
    assert_eq!(TextBox::text(&c.custom), "[start]");
    TextBox::set_text(&c.custom, "edited").unwrap();
    assert_eq!(c.get_title(), "EDITED");
    assert_eq!(text(&c.observed), "EDITED");
    assert_eq!(TextBox::text(&c.custom), "[EDITED]");
}

#[test]
fn converter_in_both_directions_and_unset_fallback() {
    let (_page, c) = live_page();
    c.set_count(4);
    assert_eq!(TextBox::text(&c.amount), "4 points");
    TextBox::set_text(&c.amount, "6 points").unwrap();
    assert_eq!(c.get_count(), 6);
    TextBox::set_text(&c.amount, "bad").unwrap();
    assert_eq!(c.get_count(), 6);
    c.set_count(-1);
    assert_eq!(TextBox::text(&c.amount), "invalid");
    assert_eq!(c.get_count(), -1);
}

#[test]
fn intermediate_replacement_detaches_old_step_and_distinguishes_null() {
    let _queue = queue();
    let (page, c) = new_page();
    let window = show(&page);
    let property = PropertyIndex(PROP_TEXTBOX_TEXT);
    let first = TextBox::create();
    let next = TextBox::create();
    let before = first.property_changed_callback_count(property);
    assert_eq!(text(&c.deep), "missing");
    assert_eq!(
        uno_element::ContentControl::content(&c.nullable),
        Value::Str("empty".into())
    );
    c.set_current(Some(first.clone()));
    TextBox::set_text(&first, "one").unwrap();
    assert_eq!(text(&c.deep), "one");
    assert_eq!(first.property_changed_callback_count(property), before + 1);
    c.set_current(None);
    assert_eq!(text(&c.deep), "missing");
    assert_eq!(first.property_changed_callback_count(property), before);
    c.set_current(Some(next.clone()));
    TextBox::set_text(&next, "two").unwrap();
    TextBox::set_text(&first, "stale").unwrap();
    assert_eq!(text(&c.deep), "two");
    let editor = c.editor.clone();
    let count = editor.property_changed_callback_count(property);
    let weak = Rc::downgrade(&c);
    drop(window);
    drop(c);
    drop(page);
    assert!(weak.upgrade().is_none());
    assert_eq!(next.property_changed_callback_count(property), before);
    assert_eq!(editor.property_changed_callback_count(property), count - 2);
    TextBox::set_text(&editor, "after detach").unwrap();
    assert_eq!(generated::helpers::events::live_slots(), 0);
}

#[test]
fn invalid_tracking_options_name_the_offending_argument() {
    for (expr, bad) in [
        (
            "Title, UpdateSourceTrigger=LostFocus",
            "UpdateSourceTrigger",
        ),
        (
            "Title, Mode=TwoWay, UpdateSourceTrigger=Unknown",
            "UpdateSourceTrigger",
        ),
        ("Title, ConverterLanguage=en", "ConverterLanguage"),
        ("Title, ConverterParameter=123", "ConverterParameter"),
        ("Title, Converter=Wrong", "Converter"),
        (
            "Title, FallbackValue={StaticResource Invalid}",
            "FallbackValue",
        ),
        ("Title, Mode=TwoWay, BindBack=SetCount", "SetCount"),
        ("Format(Title, 'x', 2.5), Mode=TwoWay", "Format"),
        ("Format(Title, 'x', 2.5, 77)", "77"),
    ] {
        diagnostic(expr, bad);
    }
    compile(
        &job(),
        &[(
            "BindPage.xaml".into(),
            input("Format(Title, 'x', 2.5), Mode=TwoWay, BindBack=SetTitle"),
        )]
        .into(),
    )
    .unwrap();
}

#[path = "fixtures/xbind/ActionControl.xaml.rs"]
mod actions;
pub use actions::{ActionControlCode, CommandModel};
use generated::action_control::ActionControl;
use uno_props::{EventIndex, RoutedEventArgs};

fn control() -> (Strong<DependencyObject>, Rc<ActionControl>) {
    generated::register_all();
    let root = uno_element::activate_type(generated::action_control::register()).unwrap();
    let owner = Page::component(&root)
        .unwrap()
        .downcast::<ActionControl>()
        .unwrap();
    (root, owner)
}

fn click(button: &DependencyObject) -> bool {
    let mut args = RoutedEventArgs::new();
    uno_props::events::raise_direct_event(
        button,
        EventIndex(uno_meta::tables::EVENT_BUTTONBASE_CLICK),
        &mut args,
    );
    args.handled()
}

#[test]
fn function_tracks_all_argument_roots_only_in_one_way() {
    let (_root, owner) = control();
    owner.update_bindings();
    assert_eq!(text(&owner.once), "x2.5");
    assert_eq!(text(&owner.output), "x2.5");
    owner.code.borrow_mut().title = "new".into();
    owner.notify_title_changed();
    assert_eq!(text(&owner.once), "x2.5");
    assert_eq!(text(&owner.output), "newx2.5");
    assert_eq!(text(&owner.combined), "new1");
    owner.set_model(CommandModel {
        name: "model".into(),
    });
    assert_eq!(text(&owner.combined), "newmodel1");
}

#[test]
fn event_uses_current_model_and_releases_owner() {
    let (root, owner) = control();
    click(&owner.run);
    assert_eq!(owner.get_title(), "clicked");
    owner.set_model(CommandModel {
        name: "saved".into(),
    });
    let button = owner.save_button.clone();
    assert!(click(&button));
    assert_eq!(
        uno_element::ContentControl::content(&button),
        Value::Str("saved".into())
    );
    let weak = Rc::downgrade(&owner);
    drop(root);
    drop(owner);
    assert!(weak.upgrade().is_none());
    assert!(!click(&button));
    drop(button);
    assert_eq!(generated::helpers::events::live_slots(), 0);
}

#[test]
fn bound_load_replaces_the_same_slot_and_releases_old_names_and_handlers() {
    use uno_element::{Panel, UIElementCollection, element_stub::ElementStub};
    use uno_props::namescope::find_name;
    let _queue = queue();
    let (root, owner) = control();
    let window = show(&root);
    let children = Panel::children(&owner.host).unwrap();
    let child = || {
        let Value::Object(obj) = UIElementCollection::get_at(&children, 5).unwrap() else {
            panic!("child")
        };
        obj
    };
    let stub = child();
    assert!(ElementStub::is_element_stub(&stub));
    let baseline = generated::helpers::events::live_slots();
    for _ in 0..3 {
        owner.set_is_loaded(true);
        let real = child();
        assert!(ElementStub::content(&stub).unwrap().ptr_eq(&real));
        assert!(find_name(&root, "Conditional").unwrap().ptr_eq(&real));
        let nested = find_name(&root, "Nested").unwrap();
        owner.set_title("".into());
        click(&nested);
        assert_eq!(owner.get_title(), "clicked");
        assert_eq!(generated::helpers::events::live_slots(), baseline + 1);
        owner.set_is_loaded(false);
        assert!(child().ptr_eq(&stub));
        assert!(!ElementStub::is_materialized(&stub));
        assert!(find_name(&root, "Nested").is_none());
        assert!(find_name(&root, "Conditional").unwrap().ptr_eq(&stub));
        let weak = real.downgrade();
        drop(real);
        drop(nested);
        assert!(weak.upgrade().is_none());
        assert_eq!(generated::helpers::events::live_slots(), baseline);
    }
    drop(window);
    drop(owner);
    drop(root);
    drop(children);
    drop(stub);
    assert_eq!(generated::helpers::events::live_slots(), 0);
}

/// The old element is held across the reload, so its name must be free again.
#[test]
fn bound_load_releases_a_plain_name_while_the_old_element_is_held() {
    use uno_props::namescope::find_name;
    let _queue = queue();
    let (root, owner) = control();
    let _window = show(&root);
    let baseline = generated::helpers::events::live_slots();
    owner.set_is_loaded(true);
    let old = find_name(&root, "PlainInner").unwrap();
    owner.set_is_loaded(false);
    let unloaded = find_name(&root, "PlainInner");
    owner.set_is_loaded(true);
    let new = find_name(&root, "PlainInner").unwrap();
    assert!(!new.ptr_eq(&old));
    assert!(unloaded.is_none());
    assert_eq!(generated::helpers::events::live_slots(), baseline + 1);
}

#[test]
fn event_and_load_diagnostics_point_to_offending_steps() {
    let source = include_str!("fixtures/xbind/ActionControl.xaml");
    for (original, replacement, bad, why) in [
        ("Model.Save", "Model.Absent", "Absent", "missing handler"),
        ("OnClick", "Format", "Format", "wrong signature"),
        ("OnClick", "NoModel.Save", "NoModel", "invalid receiver"),
        (
            "IsLoaded",
            "Title",
            "Title, Mode=OneWay}\"",
            "target type mismatch",
        ),
    ] {
        let text = source.replace(original, replacement);
        let start = source.find(original).unwrap();
        let offset = start + text[start..].find(bad).unwrap();
        let line = text[..offset].matches('\n').count() + 1;
        let col = text[..offset].rsplit('\n').next().unwrap().len() + 1;
        let msg = compile(&job(), &[("ActionControl.xaml".into(), text)].into())
            .unwrap_err()
            .to_string();
        assert!(
            msg.starts_with(&format!("ActionControl.xaml:{line}:{col}:")) && msg.contains(why),
            "{msg}"
        );
    }
}

#[test]
fn element_write_back_and_nested_field_replacement() {
    let (_root, owner) = control();
    owner.update_bindings();
    owner.set_model(CommandModel { name: "one".into() });
    assert_eq!(TextBox::text(&owner.other), "one");
    assert!(!owner.update_source(&owner.run, PropertyIndex(PROP_TEXTBOX_TEXT)));
    TextBox::set_text(&owner.other, "two").unwrap();
    assert_eq!(TextBox::text(&owner.rename), "two");
    assert_eq!(owner.get_model().name, "one");
    uno_props::events::raise_direct_event(
        &owner.rename,
        EventIndex(EVENT_UIELEMENT_LOSTFOCUS),
        &mut RoutedEventArgs::new(),
    );
    assert_eq!(owner.get_model().name, "two");
    assert_eq!(text(&owner.combined), "two1");
}

#[test]
fn source_change_during_target_callback_reapplies_latest_value() {
    use generated::helpers::events;
    extern "C" fn redirect(
        ctx: *mut std::ffi::c_void,
        _: *const DependencyObject,
        _: *const uno_props::PropertyChange,
    ) {
        if let Some(owner) = events::owner::<OneWayPage>(ctx as usize)
            && owner.get_title() == "before"
        {
            owner.set_title("after".into());
        }
    }
    let (_root, owner) = live_page();
    let ctx = events::insert(Rc::downgrade(&owner) as std::rc::Weak<dyn std::any::Any>);
    let prop = PropertyIndex(PROP_TEXTBOX_TEXT);
    let token = owner
        .editor
        .register_property_changed_callback(prop, redirect, ctx);
    owner.set_title("before".into());
    owner
        .editor
        .unregister_property_changed_callback(prop, token);
    events::release(ctx);
    assert_eq!(owner.get_title(), "after");
    assert_eq!(TextBox::text(&owner.editor), "after");
    assert_eq!(text(&owner.copy), "after");
}

fn queue() -> DispatcherQueue {
    extern "C" fn noop(_: *mut std::ffi::c_void) {}
    DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    })
}

/// Puts `root` in a live tree and lays it out, which raises Loading. Needs a [`queue`].
fn show(root: &Strong<DependencyObject>) -> uno_element::ContentRoot {
    let window = uno_element::ContentRoot::new();
    window.set_size(uno_types::SizeF {
        width: 400.0,
        height: 300.0,
    });
    window.set_root_visual(Some(root.clone())).unwrap();
    uno_element::update_layout(&window).unwrap();
    window
}

/// CSharpPagePass2.tt:300 and 990: `Loading += bindings.Loading`, which calls `Initialize()`.
#[test]
fn tracer_state_set_after_navigation_reaches_a_one_time_target() {
    let _queue = queue();
    generated::register_all();
    let frame = Frame::create();
    assert!(Frame::navigate(&frame, generated::bind_page::register(), None).unwrap());
    let Value::Object(page) = Frame::content(&frame) else {
        panic!("page")
    };
    let component = Page::component(&page)
        .unwrap()
        .downcast::<BindPage>()
        .unwrap();
    component.set_title("late".into());
    let _window = show(&frame);
    assert_eq!(text(&component.headline), "late");
    Page::set_frame(&page, None).unwrap();
}

#[path = "fixtures/xbind/LoadingChild.xaml.rs"]
mod loading_child;
#[path = "fixtures/xbind/LoadingPage.xaml.rs"]
mod loading_page;
use generated::{
    helpers::events::live_slots, loading_child::LoadingChild, loading_page::LoadingPage,
};
pub use loading_page::{LOG, LoadingPageCode};
use uno_element::{FrameworkElement, UIElement};
use uno_meta::tables::PROP_FRAMEWORKELEMENT_ACTUALHEIGHT;

fn loading_page() -> (Strong<DependencyObject>, Rc<LoadingPage>) {
    generated::register_all();
    let page = uno_element::activate_type(generated::loading_page::register()).unwrap();
    let owner = Page::component(&page).unwrap().downcast().unwrap();
    (page, owner)
}

/// Adds a Loading handler as app code does after InitializeComponent.
fn on_loading(page: &Strong<DependencyObject>, handler: uno_props::RoutedEventHandlerFn) {
    UIElement::add_handler(
        page,
        FrameworkElement::LOADING,
        handler,
        std::ptr::null_mut(),
        None,
        false,
    );
}

/// The parser connects a plain event attribute of the root before the binding connector
/// (binaryformatobjectwriter.cpp:604-650), and the connector adds its own Loading handler before
/// those of `{x:Bind}` events (CSharpPagePass2.tt:300-316).
#[test]
fn bindings_initialise_before_app_handlers_and_a_parent_before_its_child() {
    extern "C" fn handler(
        _: *mut std::ffi::c_void,
        sender: &DependencyObject,
        _: &mut RoutedEventArgs,
    ) {
        LOG.with_borrow_mut(|log| log.push("page handler"));
        let owner: Rc<LoadingPage> = Page::component(sender).unwrap().downcast().unwrap();
        assert_eq!(text(&owner.once), "first");
        assert_eq!(text(&owner.observed), "first");
        // The binding tracks its source by now.
        owner.set_title("from the handler".into());
    }
    let _queue = queue();
    let (page, owner) = loading_page();
    on_loading(&page, handler);
    owner.set_title("first".into());
    assert!(LOG.with_borrow(Vec::is_empty));
    let _window = show(&page);
    assert_eq!(
        LOG.take(),
        [
            "page attribute",
            "page bindings",
            "page handler",
            "child bindings",
            "child x:Bind handler",
        ]
    );
    assert_eq!(text(&owner.once), "first");
    assert_eq!(text(&owner.observed), "from the handler");
    let child: Rc<LoadingChild> = Page::component(&owner.child).unwrap().downcast().unwrap();
    assert_eq!(text(&child.once), "child");
}

/// CSharpPagePass2.tt:870-877: `Initialize()` does nothing when initialised.
#[test]
fn a_page_that_re_enters_the_tree_keeps_one_time_values_and_tracking() {
    let queue = queue();
    let (page, owner) = loading_page();
    owner.set_title("first".into());
    let window = show(&page);
    LOG.take();
    window.set_root_visual(None).unwrap();
    queue.pump(0).unwrap();
    owner.set_title("away".into());
    assert_eq!(text(&owner.observed), "away");
    window.set_root_visual(Some(page.clone())).unwrap();
    uno_element::update_layout(&window).unwrap();
    assert_eq!(LOG.take(), ["page attribute", "child x:Bind handler"]);
    assert_eq!(text(&owner.once), "first");
    owner.set_title("back".into());
    assert_eq!(text(&owner.observed), "back");
}

#[test]
fn update_bindings_before_loading_initialises_the_page() {
    let _queue = queue();
    let (page, owner) = loading_page();
    owner.set_title("early".into());
    owner.update_bindings();
    assert_eq!(text(&owner.once), "early");
    owner.set_title("later".into());
    let _window = show(&page);
    assert_eq!(text(&owner.once), "early");
    assert_eq!(text(&owner.observed), "later");
    owner.update_bindings();
    assert_eq!(text(&owner.once), "later");
}

/// A binding target without a name is held weakly, and the app may remove it.
#[test]
fn a_target_removed_before_loading_is_skipped() {
    use uno_element::{Panel, UIElementCollection};
    let _queue = queue();
    let (page, owner) = loading_page();
    UIElementCollection::remove_at(&Panel::children(&owner.panel).unwrap(), 0).unwrap();
    owner.set_title("first".into());
    let _window = show(&page);
    assert_eq!(text(&owner.once), "first");
}

#[test]
fn a_getter_that_changes_an_earlier_source_refreshes_its_target() {
    let _queue = queue();
    let (page, owner) = loading_page();
    owner.set_title("first".into());
    owner.set_rename(true);
    let _window = show(&page);
    assert_eq!(text(&owner.once), "renamed");
    assert_eq!(text(&owner.observed), "renamed");
}

#[test]
fn a_bound_load_subtree_is_in_the_first_layout() {
    use uno_props::namescope::find_name;
    let _queue = queue();
    let (page, owner) = loading_page();
    owner.set_show_extra(true);
    let _window = show(&page);
    let extra = find_name(&page, "Extra").unwrap();
    assert!(!uno_element::element_stub::ElementStub::is_element_stub(
        &extra
    ));
    assert_eq!(
        extra.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_ACTUALHEIGHT)),
        Value::F64(20.0)
    );
}

/// CSharpPagePass2.tt:1428: a two-way update checks `initialized`.
#[test]
fn nothing_moves_between_source_and_target_before_loading() {
    let _queue = queue();
    let (page, c) = new_page();
    TextBox::set_text(&c.editor, "typed").unwrap();
    TextBox::set_text(&c.delayed, "typed").unwrap();
    TextBox::set_text(&c.custom, "typed").unwrap();
    c.update_source(&c.delayed, PropertyIndex(PROP_TEXTBOX_TEXT));
    raise_lost_focus(&c.on_focus);
    assert_eq!(c.get_title(), "");
    c.set_title("source".into());
    assert_eq!(TextBox::text(&c.editor), "typed");
    assert_eq!(TextBlock::text(&c.observed), Value::Null);
    let _window = show(&page);
    assert_eq!(c.get_title(), "source");
    assert_eq!(TextBox::text(&c.editor), "source");
    assert_eq!(text(&c.observed), "source");
    TextBox::set_text(&c.editor, "typed").unwrap();
    assert_eq!(c.get_title(), "typed");
}

fn raise_lost_focus(element: &DependencyObject) {
    uno_props::events::raise_direct_event(
        element,
        EventIndex(EVENT_UIELEMENT_LOSTFOCUS),
        &mut RoutedEventArgs::new(),
    );
}

#[test]
fn a_dropped_page_leaves_no_slot_whether_it_was_shown_or_not() {
    let _queue = queue();
    for shown in [false, true] {
        let (page, owner) = loading_page();
        assert_ne!(live_slots(), 0);
        let window = shown.then(|| show(&page));
        let weak = Rc::downgrade(&owner);
        drop(window);
        drop(owner);
        drop(page);
        assert!(weak.upgrade().is_none());
        assert_eq!(live_slots(), 0);
    }
}

#[test]
fn names_that_the_bindings_add_are_reserved() {
    let error = |file: &str, text: String| {
        compile(&job(), &[(file.into(), text)].into())
            .unwrap_err()
            .to_string()
    };
    let text = input("Title").replace("fixtures.BindPage", "fixtures.Reserved");
    let message = error(
        "bad/Reserved.xaml",
        text.replace("{x:Bind Title}", "{x:Bind Box.Text}"),
    );
    assert!(
        message.starts_with("bad/Reserved.xaml.rs:2:5:") && message.contains("update_bindings"),
        "{message}"
    );
    // The method is free when the page has no binding.
    let unbound = text.replace("{x:Bind Title}", "Title");
    compile(&job(), &[("bad/Reserved.xaml".into(), unbound)].into()).unwrap();

    let named =
        |name: &str| input("Title").replace("x:Name=\"Box\"", &format!("x:Name=\"{name}\""));
    let message = error("BindPage.xaml", named("UpdateBindings"));
    assert!(
        message.starts_with("BindPage.xaml:7:9:") && message.contains("'UpdateBindings'"),
        "{message}"
    );
    // A page has stop_tracking only when it tracks a source.
    let stop = named("StopTracking");
    compile(&job(), &[("BindPage.xaml".into(), stop.clone())].into()).unwrap();
    let message = error(
        "BindPage.xaml",
        stop.replace("Title}", "Title, Mode=OneWay}"),
    );
    assert!(
        message.starts_with("BindPage.xaml:7:9:") && message.contains("'StopTracking'"),
        "{message}"
    );
}

#[path = "fixtures/xbind/ConverterPage.xaml.rs"]
mod converter_page;
pub use converter_page::ConverterPageCode;
use uno_props::diagnostics::{self, DiagnosticKind};

/// Fails for the text "refuse".
struct Strict;
impl uno_binding::ValueConverter for Strict {
    fn convert(
        &self,
        value: &Value,
        _: uno_meta::metadata_api::TypeIndex,
        _: &Value,
        _: &str,
    ) -> Result<Option<Value>, String> {
        if *value == Value::Str("refuse".into()) {
            return Err("refused".into());
        }
        Ok(Some(value.clone()))
    }
    fn convert_back(
        &self,
        _: &Value,
        _: uno_meta::metadata_api::TypeIndex,
        _: &Value,
        _: &str,
    ) -> Result<Option<Value>, String> {
        panic!("no two-way binding uses this converter")
    }
}

/// WR-08. Each failed converter gives one record, and the target takes its fallback or default.
#[test]
fn a_broken_converter_is_recorded_with_its_key_and_position() {
    use generated::converter_page::{ConverterPage, register};
    generated::register_all();
    diagnostics::set_strict(true);
    uno_styling::ResourceDictionary::insert(
        &uno_styling::Application::resources(),
        "Strict".into(),
        Value::Object(uno_binding::ValueConverterObject::wrap(Rc::new(Strict))),
    );
    // The lookup starts at the target, so the page's own resources need its live tree.
    let _queue = queue();
    let page = uno_element::activate_type(register()).unwrap();
    let c: Rc<ConverterPage> = Page::component(&page).unwrap().downcast().unwrap();
    let _window = show(&page);
    let source = include_str!("fixtures/xbind/ConverterPage.xaml");
    let position = |name: &str| {
        let element = source.find(&format!("x:Name=\"{name}\"")).unwrap();
        let offset = element + source[element..].find("Converter=").unwrap();
        let line = source[..offset].matches('\n').count() + 1;
        let column = source[..offset].rsplit('\n').next().unwrap().len() + 1;
        format!("ConverterPage.xaml:{line}:{column}")
    };
    let records = || -> Vec<_> {
        diagnostics::take_records()
            .iter()
            .map(|r| {
                assert_eq!(r.kind, DiagnosticKind::BindingConvertFailed, "{r}");
                let at = r.position.as_ref().map(ToString::to_string);
                (r.key_or_path.clone(), at.unwrap_or_default())
            })
            .collect()
    };
    let expected = [
        ("NoSuch", "Missing"),
        ("Brush", "WrongType"),
        ("Strict", "Failing"),
        ("AlsoMissing", "Editor"),
        ("Strict", "NotANumber"),
    ]
    .map(|(key, name)| (key.to_owned(), position(name)));
    assert_eq!(records(), expected);
    assert_eq!(text(&c.good), "text");
    assert_eq!(text(&c.missing), "fallback");
    assert_eq!(TextBlock::text(&c.wrong_type), Value::Null);
    assert_eq!(text(&c.failing), "fallback");
    let width = PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_WIDTH);
    assert_eq!(c.not_a_number.get_value(width), Value::F64(7.0));
    // A write-back is one evaluation, although it also converts TargetNullValue.
    TextBox::set_text(&c.editor, "typed").unwrap();
    assert_eq!(c.get_title(), "text");
    assert_eq!(records(), [("AlsoMissing".to_owned(), position("Editor"))]);
}

/// CSharpPagePass2.tt:888-895 releases the listeners and clears `initialized`.
#[test]
fn stop_tracking_ends_both_directions_until_the_next_initialisation() {
    let queue = queue();
    let (page, c) = new_page();
    let window = show(&page);
    let property = PropertyIndex(PROP_TEXTBOX_TEXT);
    let source = TextBox::create();
    let before = source.property_changed_callback_count(property);
    c.set_current(Some(source.clone()));
    c.set_title("one".into());
    assert_eq!(source.property_changed_callback_count(property), before + 1);

    c.stop_tracking();
    assert_eq!(source.property_changed_callback_count(property), before);
    c.set_title("two".into());
    TextBox::set_text(&source, "deep").unwrap();
    assert_eq!(text(&c.observed), "one");
    assert_eq!(text(&c.deep), "");
    TextBox::set_text(&c.editor, "typed").unwrap();
    raise_lost_focus(&c.on_focus);
    assert_eq!(c.get_title(), "two");
    assert_eq!(text(&c.copy), "one");

    c.update_bindings();
    assert_eq!(text(&c.observed), "two");
    assert_eq!(TextBox::text(&c.editor), "two");
    assert_eq!(text(&c.deep), "deep");
    assert_eq!(source.property_changed_callback_count(property), before + 1);
    c.set_title("three".into());
    assert_eq!(text(&c.observed), "three");
    TextBox::set_text(&c.editor, "typed").unwrap();
    assert_eq!(c.get_title(), "typed");

    // The next Loading initialises again, too.
    c.stop_tracking();
    c.set_title("four".into());
    window.set_root_visual(None).unwrap();
    queue.pump(0).unwrap();
    window.set_root_visual(Some(page.clone())).unwrap();
    uno_element::update_layout(&window).unwrap();
    assert_eq!(text(&c.observed), "four");
    c.set_title("five".into());
    assert_eq!(text(&c.observed), "five");
}

#[path = "fixtures/xbind/HandlerPage.xaml.rs"]
mod handler_page;
use generated::handler_page::HandlerPage;
pub use handler_page::HandlerPageCode;

/// The parser connects both kinds of handlers before it sets the properties of an element
/// (binaryformatobjectwriter.cpp:597-660, CSharpPagePass2.tt:118-140, 558-568), so a handler
/// can run while its page is half built.
#[test]
fn a_handler_during_the_load_can_use_the_component() {
    use generated::handler_page::register;
    use uno_element::{Panel, UIElementCollection, element_stub::ElementStub};
    use uno_props::namescope::find_name;
    let _queue = queue();
    generated::register_all();
    LOG.take();
    let page = uno_element::activate_type(register()).unwrap();
    let c: Rc<HandlerPage> = Page::component(&page).unwrap().downcast().unwrap();
    assert_eq!(LOG.take(), ["x:Bind handler", "handler", "handler"]);
    let children = Panel::children(&c.panel).unwrap();
    assert_eq!(UIElementCollection::size(&children), 7);

    // Loading evaluates every binding, also those that the handlers have evaluated.
    c.set_title("late".into());
    let _window = show(&page);
    let child = |index| match UIElementCollection::get_at(&children, index) {
        Ok(Value::Object(child)) => child,
        other => panic!("child {index}: {other:?}"),
    };
    assert_eq!(text(&child(2)), "late");
    assert_eq!(text(&child(3)), "late");
    assert_eq!(TextBox::text(&c.later), "late");
    c.set_title("later".into());
    assert_eq!(text(&child(2)), "late");
    assert_eq!(text(&child(3)), "later");
    for shown in [true, false, true] {
        c.set_show_extra(shown);
        let extra = find_name(&page, "Extra").unwrap();
        assert_eq!(!ElementStub::is_element_stub(&extra), shown);
    }
    assert!(LOG.with_borrow(Vec::is_empty), "nothing is connected twice");
}

/// The flag of `initialize_component` is on every page, also without a binding.
#[test]
fn the_name_of_the_content_flag_is_reserved() {
    let text = input("Title")
        .replace("{x:Bind Title}", "Title")
        .replace("x:Name=\"Box\"", "x:Name=\"__content_loaded\"");
    let message = compile(&job(), &[("BindPage.xaml".into(), text)].into())
        .unwrap_err()
        .to_string();
    assert!(
        message.starts_with("BindPage.xaml:7:9:") && message.contains("reserved"),
        "{message}"
    );
}

#[path = "fixtures/xbind/RefusedPage.xaml.rs"]
mod refused_page;
use generated::refused_page::RefusedPage;
pub use refused_page::RefusedPageCode;
use uno_meta::tables::PROP_REPEATBUTTON_DELAY;

const DELAY: PropertyIndex = PropertyIndex(PROP_REPEATBUTTON_DELAY);

fn refused_page() -> (Strong<DependencyObject>, Rc<RefusedPage>) {
    generated::register_all();
    let page = uno_element::activate_type(generated::refused_page::register()).unwrap();
    let c = Page::component(&page).unwrap().downcast().unwrap();
    diagnostics::take_records();
    (page, c)
}

/// The records of refused values, each as its path and place. They do not need strict mode.
fn refused() -> Vec<String> {
    assert!(!diagnostics::strict());
    diagnostics::take_records()
        .iter()
        .map(|r| {
            assert_eq!(r.kind, DiagnosticKind::BindingSetterFailed, "{r}");
            assert!(r.reason.starts_with("cannot set target"), "{r}");
            format!("{} at {}", r.key_or_path, r.position.as_ref().unwrap())
        })
        .collect()
}

/// T-9-65. As `{Binding}` does in `write_target` (binding_expression.rs).
#[test]
fn a_value_that_the_first_evaluation_cannot_set_is_reported() {
    let _queue = queue();
    let (page, c) = refused_page();
    c.set_wait(-1);
    c.set_title("shown".into());
    let _window = show(&page);
    assert_eq!(c.repeat.get_value(DELAY), c.repeat.default_value_for(DELAY));
    assert_eq!(text(&c.after), "shown");
    assert_eq!(refused(), ["Wait at RefusedPage.xaml:6:23"]);
}

#[test]
fn a_refused_value_from_a_source_callback_keeps_the_valid_one() {
    let _queue = queue();
    let (page, c) = refused_page();
    c.set_wait(7);
    let _window = show(&page);
    assert_eq!(c.repeat.get_value(DELAY), Value::I32(7));
    c.set_wait(-1);
    assert_eq!(c.repeat.get_value(DELAY), Value::I32(7));
    assert_eq!(refused(), ["Wait at RefusedPage.xaml:6:23"]);
    c.set_wait(9);
    assert_eq!(c.repeat.get_value(DELAY), Value::I32(9));
    assert!(refused().is_empty());
}

/// WR-06. The refresh that is running ends after its current write.
#[test]
fn stop_tracking_from_a_target_callback_ends_the_refresh() {
    use generated::helpers::events;
    extern "C" fn stop(
        ctx: *mut std::ffi::c_void,
        _: *const DependencyObject,
        _: *const uno_props::PropertyChange,
    ) {
        let owner = events::owner::<OneWayPage>(ctx as usize).unwrap();
        if text(&owner.deep) == "one" {
            TextBox::set_text(&owner.get_current().unwrap(), "two").unwrap();
            owner.stop_tracking();
        }
    }
    let _queue = queue();
    let (page, c) = new_page();
    let _window = show(&page);
    let property = PropertyIndex(PROP_TEXTBOX_TEXT);
    let source = TextBox::create();
    let before = source.property_changed_callback_count(property);
    c.set_current(Some(source.clone()));
    let ctx = events::insert(Rc::downgrade(&c) as std::rc::Weak<dyn std::any::Any>);
    let shown = PropertyIndex(uno_meta::tables::PROP_TEXTBLOCK_TEXT);
    let token = c
        .deep
        .register_property_changed_callback(shown, stop, ctx);

    TextBox::set_text(&source, "one").unwrap();
    assert_eq!(text(&c.deep), "one");
    assert_eq!(source.property_changed_callback_count(property), before);
    TextBox::set_text(&source, "three").unwrap();
    assert_eq!(text(&c.deep), "one");

    c.update_bindings();
    assert_eq!(text(&c.deep), "three");
    TextBox::set_text(&source, "four").unwrap();
    assert_eq!(text(&c.deep), "four");
    c.deep.unregister_property_changed_callback(shown, token);
    events::release(ctx);
}

/// The same from a method of the path: what it reads after the call is not observed.
#[test]
fn stop_tracking_from_a_bound_method_observes_nothing_more() {
    let _queue = queue();
    let (page, c) = refused_page();
    let _window = show(&page);
    let property = PropertyIndex(PROP_TEXTBOX_TEXT);
    let tracked = c.source.property_changed_callback_count(property);
    c.set_title("stop".into());
    assert_eq!(text(&c.joined), "stop source");
    assert_eq!(
        c.source.property_changed_callback_count(property),
        tracked - 1
    );
    TextBox::set_text(&c.source, "changed").unwrap();
    assert_eq!(text(&c.joined), "stop source");
    c.set_title("go".into());
    c.update_bindings();
    TextBox::set_text(&c.source, "again").unwrap();
    assert_eq!(text(&c.joined), "go again");
}

#[path = "fixtures/xbind/EditChild.xaml.rs"]
mod edit_child;
#[path = "fixtures/xbind/EditPage.xaml.rs"]
mod edit_page;
pub use edit_child::EditChildCode;
use edit_page::ON_SAVE;
pub use edit_page::{EditPageCode, SAVED};
use generated::{edit_child::EditChild, edit_page::EditPage};
use uno_element::{FocusState, Panel, UIElementCollection, window_input};
use uno_host::input_event::{InputEvent, InputKind};

/// A page that is shown, with nothing written yet.
fn edit_page() -> (Strong<DependencyObject>, Rc<EditPage>, uno_element::ContentRoot) {
    generated::register_all();
    let page = uno_element::activate_type(generated::edit_page::register()).unwrap();
    let c = Page::component(&page).unwrap().downcast().unwrap();
    let window = show(&page);
    SAVED.take();
    (page, c, window)
}

fn focus(element: &Strong<DependencyObject>) {
    assert!(UIElement::focus(element, FocusState::Programmatic));
}

/// An edit of the focused `Editor`, which has not lost the focus yet.
fn type_in_editor(queue: &DispatcherQueue, c: &EditPage) {
    focus(&c.editor);
    queue.pump(0).unwrap();
    TextBox::set_text(&c.editor, "typed").unwrap();
    assert!(saved("Editor").is_empty());
}

/// What the binding of `target` has written to its source.
fn saved(target: &str) -> Vec<String> {
    SAVED.with_borrow(|saved| {
        let of_target = saved.iter().filter(|(name, _)| *name == target);
        of_target.map(|(_, text)| text.clone()).collect()
    })
}

fn remove(panel: &DependencyObject, child: &Strong<DependencyObject>) {
    let children = Panel::children(panel).unwrap();
    let index = (0..UIElementCollection::size(&children)).find(|&index| {
        matches!(UIElementCollection::get_at(&children, index), Ok(Value::Object(o)) if o.ptr_eq(child))
    });
    UIElementCollection::remove_at(&children, index.unwrap()).unwrap();
}

/// WinUI raises the LostFocus of a control that leaves the tree (Control.cpp:372-396,
/// eventmgr.cpp:1083-1107), and the generated handler writes (CSharpPagePass2.tt:1403-1440).
#[test]
fn an_edit_is_written_when_the_root_visual_is_removed() {
    let queue = queue();
    let (_page, c, window) = edit_page();
    type_in_editor(&queue, &c);
    window.set_root_visual(None).unwrap();
    assert_eq!(saved("Editor"), ["typed"]);
    assert_eq!(c.get_title(), "typed");
    queue.pump(0).unwrap();
    assert_eq!(saved("Editor"), ["typed"]);
}

#[test]
fn an_edit_is_written_when_a_frame_drops_its_page() {
    let queue = queue();
    generated::register_all();
    let frame = Frame::create();
    assert!(Frame::navigate(&frame, generated::edit_page::register(), None).unwrap());
    let Value::Object(page) = Frame::content(&frame) else {
        panic!("page")
    };
    let c: Rc<EditPage> = Page::component(&page).unwrap().downcast().unwrap();
    let _window = show(&frame);
    SAVED.take();
    type_in_editor(&queue, &c);
    let freed = Rc::downgrade(&c);
    drop((page, c));
    assert!(Frame::navigate(&frame, generated::bind_page::register(), None).unwrap());
    assert_eq!(saved("Editor"), ["typed"]);
    queue.pump(0).unwrap();
    assert_eq!(saved("Editor"), ["typed"]);
    assert!(freed.upgrade().is_none(), "the binding keeps nothing alive");
}

#[test]
fn an_edit_is_written_when_the_page_leaves_before_its_lost_focus_is_raised() {
    let queue = queue();
    let (_page, c, window) = edit_page();
    type_in_editor(&queue, &c);
    focus(&c.other);
    assert!(saved("Editor").is_empty(), "the dispatcher raises LostFocus");
    window.set_root_visual(None).unwrap();
    queue.pump(0).unwrap();
    assert_eq!(saved("Editor"), ["typed"]);
}

#[test]
fn an_edit_is_written_when_the_root_visual_is_replaced() {
    let queue = queue();
    let (_page, c, window) = edit_page();
    type_in_editor(&queue, &c);
    window.set_root_visual(Some(TextBlock::create())).unwrap();
    queue.pump(0).unwrap();
    assert_eq!(saved("Editor"), ["typed"]);
}

#[test]
fn an_edit_in_a_user_control_is_written_when_its_page_stays() {
    let queue = queue();
    let (_page, c, _window) = edit_page();
    let child: Rc<EditChild> = Page::component(&c.child).unwrap().downcast().unwrap();
    focus(&child.editor);
    queue.pump(0).unwrap();
    TextBox::set_text(&child.editor, "typed").unwrap();
    remove(&c.panel, &c.child);
    assert_eq!(saved("Child"), ["typed"]);
    queue.pump(0).unwrap();
    assert_eq!(saved("Child"), ["typed"]);
}

/// A window that is activated again raises GotFocus without a change of FocusState.
#[test]
fn an_edit_after_the_window_was_activated_again_is_written() {
    let queue = queue();
    let (_page, c, window) = edit_page();
    type_in_editor(&queue, &c);
    window_input(&window, &InputEvent::new(InputKind::Activated, 1)).unwrap();
    queue.pump(0).unwrap();
    window_input(&window, &InputEvent::new(InputKind::Deactivated, 1)).unwrap();
    queue.pump(0).unwrap();
    assert_eq!(saved("Editor"), ["typed"], "LostFocus of the window");
    window_input(&window, &InputEvent::new(InputKind::Activated, 1)).unwrap();
    queue.pump(0).unwrap();
    TextBox::set_text(&c.editor, "again").unwrap();
    window.set_root_visual(None).unwrap();
    assert_eq!(saved("Editor"), ["typed", "again"]);
}

#[test]
fn focus_edit_and_removal_in_one_dispatcher_pass_write_the_edit() {
    let queue = queue();
    let (_page, c, _window) = edit_page();
    focus(&c.editor);
    TextBox::set_text(&c.editor, "typed").unwrap();
    remove(&c.panel, &c.editor);
    assert_eq!(saved("Editor"), ["typed"]);
    queue.pump(0).unwrap();
    assert_eq!(saved("Editor"), ["typed"]);
}

/// The bound control is not the one that has the focus, so its FocusState never changes.
#[test]
fn an_edit_is_written_when_the_focus_is_inside_the_bound_control() {
    let queue = queue();
    let (_page, c, window) = edit_page();
    focus(&uno_element::Control::get_template_child(&c.combo, "EditableText").unwrap());
    queue.pump(0).unwrap();
    let property = PropertyIndex(uno_meta::tables::PROP_COMBOBOX_TEXT);
    c.combo
        .set_value(property, Value::Str("typed".into()))
        .unwrap();
    assert!(saved("Combo").is_empty());
    window.set_root_visual(None).unwrap();
    assert_eq!(saved("Combo"), ["typed"]);
    assert_eq!(c.get_choice(), "typed");
}

#[test]
fn a_page_that_is_not_tracking_writes_nothing_when_it_leaves() {
    let queue = queue();
    let (_page, c, window) = edit_page();
    type_in_editor(&queue, &c);
    c.stop_tracking();
    window.set_root_visual(None).unwrap();
    queue.pump(0).unwrap();
    assert!(SAVED.take().is_empty());
    assert_eq!(c.get_title(), "");
}

/// No LostFocus is due, so WinUI writes nothing either.
#[test]
fn a_page_that_never_had_the_focus_writes_nothing_when_it_leaves() {
    let queue = queue();
    for text in [None, Some("by code")] {
        let (_page, c, window) = edit_page();
        if let Some(text) = text {
            TextBox::set_text(&c.editor, text).unwrap();
        }
        window.set_root_visual(None).unwrap();
        queue.pump(0).unwrap();
        assert!(SAVED.take().is_empty());
    }
}

#[test]
fn a_setter_may_change_the_page_that_is_leaving() {
    let queue = queue();
    let (_page, c, window) = edit_page();
    type_in_editor(&queue, &c);
    let owner = c.clone();
    ON_SAVE.set(Some(Box::new(move || {
        remove(&owner.panel, &owner.child);
        remove(&owner.panel, &owner.editor);
        TextBox::set_text(&owner.editor, "changed").unwrap();
    })));
    window.set_root_visual(None).unwrap();
    queue.pump(0).unwrap();
    assert!(ON_SAVE.take().is_none());
    assert_eq!(saved("Editor"), ["typed"]);

    // The setter of a control that is removed alone changes the tree that stays.
    let (_page, c, _window) = edit_page();
    type_in_editor(&queue, &c);
    let owner = c.clone();
    ON_SAVE.set(Some(Box::new(move || remove(&owner.panel, &owner.other))));
    remove(&c.panel, &c.editor);
    queue.pump(0).unwrap();
    assert!(ON_SAVE.take().is_none());
    assert_eq!(saved("Editor"), ["typed"]);
}

/// The binding goes with its page. A target that lives on has no part of it left.
#[test]
fn a_target_that_outlives_its_page_can_still_be_changed() {
    let queue = queue();
    let (page, c, window) = edit_page();
    type_in_editor(&queue, &c);
    let editor = c.editor.clone();
    let property = PropertyIndex(PROP_TEXTBOX_TEXT);
    let focus_state = PropertyIndex(uno_meta::tables::PROP_UIELEMENT_FOCUSSTATE);
    remove(&c.panel, &editor);
    assert_eq!(saved("Editor"), ["typed"]);
    let observed = editor.property_changed_callback_count(focus_state);
    window.set_root_visual(None).unwrap();
    queue.pump(0).unwrap();
    let freed = Rc::downgrade(&c);
    drop((page, c, window));
    assert!(freed.upgrade().is_none());
    assert_eq!(live_slots(), 0);
    assert!(!editor.has_expression(property));
    assert_eq!(
        editor.property_changed_callback_count(focus_state),
        observed - 1
    );
    TextBox::set_text(&editor, "free").unwrap();
    raise_lost_focus(&editor);
    assert_eq!(TextBox::text(&editor), "free");
    assert_eq!(saved("Editor"), ["typed"]);
}

/// Another expression that took the place of the binding is not removed with it.
#[test]
fn a_dropped_page_leaves_the_expression_of_another_owner() {
    struct Own;
    impl uno_props::PropertyExpression for Own {}
    let _queue = queue();
    let (page, c, window) = edit_page();
    let editor = c.editor.clone();
    let property = PropertyIndex(PROP_TEXTBOX_TEXT);
    editor.set_expression(property, Rc::new(Own));
    window.set_root_visual(None).unwrap();
    remove(&c.panel, &editor);
    drop((page, c, window));
    assert!(editor.has_expression(property));
}

#[test]
fn a_page_that_returns_writes_each_edit_once() {
    let queue = queue();
    let (page, c, window) = edit_page();
    type_in_editor(&queue, &c);
    window.set_root_visual(None).unwrap();
    queue.pump(0).unwrap();
    for (count, text) in [(2, "second"), (3, "third")] {
        window.set_root_visual(Some(page.clone())).unwrap();
        uno_element::update_layout(&window).unwrap();
        c.set_title(format!("source of {text}"));
        assert_eq!(TextBox::text(&c.editor), format!("source of {text}"));
        focus(&c.editor);
        queue.pump(0).unwrap();
        TextBox::set_text(&c.editor, text).unwrap();
        assert_eq!(saved("Editor").len(), count - 1);
        if count == 2 {
            focus(&c.other);
            queue.pump(0).unwrap();
        }
        window.set_root_visual(None).unwrap();
        queue.pump(0).unwrap();
        assert_eq!(saved("Editor").len(), count);
        assert_eq!(c.get_title(), text);
    }
}

#[test]
fn the_other_triggers_write_nothing_more_when_the_page_leaves() {
    let queue = queue();
    let (_page, c, window) = edit_page();
    focus(&c.live);
    queue.pump(0).unwrap();
    TextBox::set_text(&c.live, "live").unwrap();
    assert_eq!(saved("Live"), ["live"]);
    remove(&c.panel, &c.live);
    focus(&c.manual);
    queue.pump(0).unwrap();
    TextBox::set_text(&c.manual, "manual").unwrap();
    window.set_root_visual(None).unwrap();
    queue.pump(0).unwrap();
    assert_eq!(saved("Live"), ["live"]);
    assert_eq!(c.get_title(), "live");
}

/// Takes `child` out of its panel and puts it back at the end.
fn move_child(panel: &DependencyObject, child: &Strong<DependencyObject>) {
    remove(panel, child);
    let children = Panel::children(panel).unwrap();
    UIElementCollection::append(&children, Value::Object(child.clone())).unwrap();
}

/// The LostFocus of a target that is back in the tree is raised, after the write of its leave.
#[test]
fn a_target_that_moves_in_one_dispatcher_pass_writes_its_edit_once() {
    let queue = queue();
    let (_page, c, _window) = edit_page();
    type_in_editor(&queue, &c);
    move_child(&c.panel, &c.editor);
    queue.pump(0).unwrap();
    assert_eq!(saved("Editor"), ["typed"]);
    // Every later LostFocus writes, also without an edit (CSharpPagePass2.tt:1400-1428).
    focus(&c.editor);
    queue.pump(0).unwrap();
    focus(&c.other);
    queue.pump(0).unwrap();
    assert_eq!(saved("Editor"), ["typed", "typed"]);
}

#[test]
fn an_edit_after_a_target_came_back_is_written_by_its_lost_focus() {
    let queue = queue();
    let (_page, c, _window) = edit_page();
    type_in_editor(&queue, &c);
    move_child(&c.panel, &c.editor);
    TextBox::set_text(&c.editor, "more").unwrap();
    queue.pump(0).unwrap();
    assert_eq!(saved("Editor"), ["typed", "more"]);
    assert_eq!(c.get_title(), "more");
}

/// A leave inside a write of the same binding writes nothing, so its LostFocus still has to.
#[test]
fn an_edit_and_a_move_inside_the_setter_are_written_by_the_lost_focus() {
    let queue = queue();
    let (_page, c, _window) = edit_page();
    type_in_editor(&queue, &c);
    let owner = c.clone();
    ON_SAVE.set(Some(Box::new(move || {
        TextBox::set_text(&owner.editor, "during").unwrap();
        move_child(&owner.panel, &owner.editor);
    })));
    assert!(c.update_source(&c.editor, PropertyIndex(PROP_TEXTBOX_TEXT)));
    TextBox::set_text(&c.editor, "after").unwrap();
    queue.pump(0).unwrap();
    assert_eq!(saved("Editor"), ["typed", "after"]);
}

#[test]
fn the_lost_focus_of_an_element_inside_the_target_writes() {
    let queue = queue();
    let (_page, c, _window) = edit_page();
    focus(&uno_element::Control::get_template_child(&c.combo, "EditableText").unwrap());
    queue.pump(0).unwrap();
    let property = PropertyIndex(uno_meta::tables::PROP_COMBOBOX_TEXT);
    c.combo
        .set_value(property, Value::Str("typed".into()))
        .unwrap();
    focus(&c.other);
    queue.pump(0).unwrap();
    assert_eq!(saved("Combo"), ["typed"]);
    assert_eq!(c.get_choice(), "typed");
}

#[path = "fixtures/xbind/RetryPage.xaml.rs"]
mod retry_page;
pub use retry_page::RetryPageCode;

/// Takes a text back only the second time.
#[derive(Default)]
struct Second(std::cell::Cell<bool>);
impl uno_binding::ValueConverter for Second {
    fn convert(
        &self,
        value: &Value,
        _: uno_meta::metadata_api::TypeIndex,
        _: &Value,
        _: &str,
    ) -> Result<Option<Value>, String> {
        Ok(Some(value.clone()))
    }
    fn convert_back(
        &self,
        value: &Value,
        _: uno_meta::metadata_api::TypeIndex,
        _: &Value,
        _: &str,
    ) -> Result<Option<Value>, String> {
        if self.0.replace(true) {
            Ok(Some(value.clone()))
        } else {
            Err("not yet".into())
        }
    }
}

/// A write that fails during the leave has not saved the edit.
#[test]
fn a_leave_that_cannot_write_leaves_the_edit_to_the_lost_focus() {
    use generated::retry_page::{RetryPage, register};
    let queue = queue();
    generated::register_all();
    uno_styling::ResourceDictionary::insert(
        &uno_styling::Application::resources(),
        "Second".into(),
        Value::Object(uno_binding::ValueConverterObject::wrap(Rc::new(
            Second::default(),
        ))),
    );
    let page = uno_element::activate_type(register()).unwrap();
    let c: Rc<RetryPage> = Page::component(&page).unwrap().downcast().unwrap();
    let _window = show(&page);
    focus(&c.editor);
    queue.pump(0).unwrap();
    TextBox::set_text(&c.editor, "typed").unwrap();
    move_child(&c.panel, &c.editor);
    assert_eq!(c.get_title(), "");
    queue.pump(0).unwrap();
    assert_eq!(c.get_title(), "typed");
}

#[path = "fixtures/xbind/NumberPage.xaml.rs"]
mod number_page;
use generated::number_page::NumberPage;
pub use number_page::{NUMBERS, NumberPageCode};

fn number_page() -> (Strong<DependencyObject>, Rc<NumberPage>, uno_element::ContentRoot) {
    generated::register_all();
    let page = uno_element::activate_type(generated::number_page::register()).unwrap();
    let c = Page::component(&page).unwrap().downcast().unwrap();
    let window = show(&page);
    NUMBERS.take();
    (page, c, window)
}

/// Types 7 into `number_box`, which keeps the focus.
fn type_seven(queue: &DispatcherQueue, number_box: &Strong<DependencyObject>, window: &uno_element::ContentRoot) {
    let input = uno_element::Control::get_template_child(number_box, "InputBox").unwrap();
    focus(&input);
    queue.pump(0).unwrap();
    TextBox::select_all(&input);
    window_input(window, &InputEvent::new(InputKind::Character, 1).with_text("7")).unwrap();
    assert_eq!(TextBox::text(&input), "7");
}

/// NumberBox takes its text over on LostFocus, which the port does not raise on a control that
/// left the tree; it commits while it leaves (NumberBox.cpp, `OnNumberBoxLostFocus`).
#[test]
fn a_typed_number_reaches_its_source_when_the_page_leaves() {
    let queue = queue();
    let (_page, c, window) = number_page();
    type_seven(&queue, &c.plain, &window);
    assert_eq!(c.get_count(), 0.0);
    window.set_root_visual(None).unwrap();
    assert_eq!(c.get_count(), 7.0);
    queue.pump(0).unwrap();
    assert_eq!(c.get_count(), 7.0);
    assert!(NUMBERS.take().is_empty(), "the other boxes have no edit");
}

#[test]
fn a_typed_number_is_written_back_once_when_the_page_leaves() {
    let queue = queue();
    for (late, name) in [(false, "Recorded"), (true, "Late")] {
        let (_page, c, window) = number_page();
        type_seven(&queue, if late { &c.late } else { &c.recorded }, &window);
        assert!(NUMBERS.with_borrow(Vec::is_empty));
        window.set_root_visual(None).unwrap();
        assert_eq!(NUMBERS.with_borrow(Clone::clone), [(name, 7.0)]);
        queue.pump(0).unwrap();
        assert_eq!(NUMBERS.take(), [(name, 7.0)]);
    }
}

/// No LostFocus trigger here: with the focus inside, that one writes the unchanged value, as in
/// WinUI (CSharpPagePass2.tt:1400-1428).
#[test]
fn a_number_without_an_edit_is_not_written_back_when_the_page_leaves() {
    let queue = queue();
    for focused in [false, true] {
        let (_page, c, window) = number_page();
        if focused {
            focus(&uno_element::Control::get_template_child(&c.recorded, "InputBox").unwrap());
            queue.pump(0).unwrap();
        }
        window.set_root_visual(None).unwrap();
        queue.pump(0).unwrap();
        assert!(NUMBERS.take().is_empty(), "focused: {focused}");
    }
}

// ---- bindings that feed themselves (OBJM-10, CO-85) ----

thread_local! {
    /// Answers that [`answer`] still gives, and how many it gave.
    static ANSWERS: std::cell::Cell<(u32, u32)> = const { std::cell::Cell::new((0, 0)) };
    static STOPS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

extern "C" fn keep_stop(_: *mut std::ffi::c_void, args: &mut uno_props::UnhandledExceptionEventArgs) {
    STOPS.with_borrow_mut(|stops| stops.push(args.message.clone()));
}

/// The next new title for an observer of the app, as long as it may still answer.
fn next_answer() -> Option<String> {
    let (left, given) = ANSWERS.get();
    ANSWERS.set((left.checked_sub(1)?, given + 1));
    Some(format!("answer {}", given + 1))
}

/// An observer of the app on a target of a [`LoadingPage`]: it changes the source.
extern "C" fn answer(
    ctx: *mut std::ffi::c_void,
    _: *const DependencyObject,
    _: *const uno_props::PropertyChange,
) {
    let owner = generated::helpers::events::owner::<LoadingPage>(ctx as usize).unwrap();
    if let Some(title) = next_answer() {
        owner.set_title(title);
    }
}

/// A page whose target `Observed` has [`answer`] as an observer, with the number of its answers.
fn answering_page(answers: u32) -> (Strong<DependencyObject>, Rc<LoadingPage>, uno_element::ContentRoot) {
    uno_styling::Application::add_unhandled_exception(keep_stop, std::ptr::null_mut());
    let (page, owner) = loading_page();
    let window = show(&page);
    let ctx = generated::helpers::events::insert(Rc::downgrade(&owner) as std::rc::Weak<dyn std::any::Any>);
    let shown = PropertyIndex(uno_meta::tables::PROP_TEXTBLOCK_TEXT);
    owner.observed.register_property_changed_callback(shown, answer, ctx);
    ANSWERS.set((answers, 0));
    (page, owner, window)
}

#[track_caller]
fn assert_one_stop() {
    let stops = STOPS.take();
    assert_eq!(stops.len(), 1, "{stops:?}");
    assert!(stops[0].contains("x:Bind"), "{stops:?}");
}

#[test]
fn runaway_binding_ends() {
    let _queue = queue();
    let (_page, owner, _window) = answering_page(10_000);
    owner.set_title("start".into());
    assert_eq!(ANSWERS.get().1, 250);
    assert_eq!(owner.get_title(), "answer 250");
    assert_eq!(text(&owner.observed), "answer 250");
    assert_one_stop();
    // The observer only looks on from now on: a change of the source reaches the target once.
    ANSWERS.set((1, 0));
    owner.set_title("end".into());
    assert_eq!(ANSWERS.get(), (0, 1));
    assert_eq!(text(&owner.observed), "answer 1");
    owner.set_title("quiet".into());
    assert_eq!(text(&owner.observed), "quiet");
    assert!(STOPS.take().is_empty());
}

#[test]
fn a_binding_whose_source_is_corrected_ends_with_the_last_value() {
    let _queue = queue();
    for answers in [1, 200, 249] {
        let (_page, owner, _window) = answering_page(answers);
        owner.set_title("start".into());
        assert_eq!(ANSWERS.get(), (0, answers));
        assert_eq!(owner.get_title(), format!("answer {answers}"));
        assert_eq!(text(&owner.observed), owner.get_title());
        assert!(STOPS.take().is_empty());
    }
}

/// What a function does that writes the property it reads: each run asks for another one.
#[test]
fn runaway_function_that_writes_its_own_source() {
    uno_styling::Application::add_unhandled_exception(keep_stop, std::ptr::null_mut());
    let link = generated::helpers::Link::default();
    let (source, target) = (std::cell::Cell::new(0), std::cell::Cell::new(0));
    link.refresh(|| {
        if source.get() < 10_000 {
            source.set(source.get() + 1);
            link.refresh(|| unreachable!("a refresh inside another one only asks for the next round"));
        }
        target.set(source.get());
    });
    assert_eq!((source.get(), target.get()), (251, 251));
    assert_one_stop();
    link.refresh(|| target.set(-1));
    assert_eq!(target.get(), -1);
    assert!(STOPS.take().is_empty());
}

/// Two targets of one source, each with an observer that writes the source: the loop of the second
/// binding runs inside of each round of the first one.
#[test]
fn runaway_nested_with_a_binding_in_the_chain() {
    extern "C" fn answer(
        ctx: *mut std::ffi::c_void,
        _: *const DependencyObject,
        _: *const uno_props::PropertyChange,
    ) {
        let owner = generated::helpers::events::owner::<EditPage>(ctx as usize).unwrap();
        if let Some(title) = next_answer() {
            owner.set_title(title);
        }
    }
    let _queue = queue();
    uno_styling::Application::add_unhandled_exception(keep_stop, std::ptr::null_mut());
    let (_page, c, _window) = edit_page();
    for target in [&c.editor, &c.live, &c.manual] {
        let ctx = generated::helpers::events::insert(Rc::downgrade(&c) as std::rc::Weak<dyn std::any::Any>);
        target.register_property_changed_callback(PropertyIndex(PROP_TEXTBOX_TEXT), answer, ctx);
    }
    ANSWERS.set((10_000, 0));
    // As in an app, where such a write is in a handler: the report comes when that one returns.
    use uno_props::handler_nesting::{Listener, Raised, enter};
    let handler = enter(Raised::Text("a click"), 1, 0, None, Listener::App).unwrap();
    TextBox::set_text(&c.live, "typed").unwrap();
    drop(handler);
    assert!(ANSWERS.get().1 < 2_000, "{} answers", ANSWERS.get().1);
    assert_one_stop();
    for target in [&c.editor, &c.live, &c.manual] {
        assert_eq!(TextBox::text(target), c.get_title());
    }
    ANSWERS.set((0, 0));
    c.set_title("end".into());
    for target in [&c.editor, &c.live, &c.manual] {
        assert_eq!(TextBox::text(target), "end");
    }
    assert!(STOPS.take().is_empty());
}

/// Without a handler of the app around it, each binding of the source is an outermost listener, and
/// each has its own report.
#[test]
fn runaway_bindings_outside_of_a_handler_report_one_by_one() {
    let _queue = queue();
    let (_page, owner, _window) = answering_page(10_000);
    for _ in 0..2 {
        ANSWERS.set((10_000, 0));
        owner.set_title("start".into());
        assert_eq!(ANSWERS.get().1, 250);
        assert_one_stop();
    }
}

/// The listeners of a binding belong to the port: where those of the app are left out, as in the last
/// transfer of a loop that was stopped, they still hear of each change.
#[test]
fn the_listeners_of_a_binding_are_not_those_of_the_app() {
    extern "C" fn unheard(_: *mut std::ffi::c_void, _: *const DependencyObject, _: *const uno_props::PropertyChange) {
        panic!("an observer of the app");
    }
    let _queue = queue();
    let (page, c) = new_page();
    let _window = show(&page);
    let source = TextBox::create();
    c.set_current(Some(source.clone()));
    let shown = PropertyIndex(uno_meta::tables::PROP_TEXTBLOCK_TEXT);
    c.observed.register_property_changed_callback(shown, unheard, std::ptr::null_mut());

    let _quiet = uno_props::handler_nesting::without_app_listeners();
    c.set_title("title".into());
    assert_eq!(text(&c.observed), "title", "a property of the page");
    TextBox::set_text(&source, "source").unwrap();
    assert_eq!(text(&c.deep), "source", "a property on the path");
    TextBox::set_text(&c.editor, "typed").unwrap();
    assert_eq!(c.get_title(), "typed", "the target");
    TextBox::set_text(&c.on_focus, "focus").unwrap();
    raise_lost_focus(&c.on_focus);
    assert_eq!(c.get_title(), "focus", "LostFocus of the target");
}

#[test]
fn runaway_binding_when_the_report_changes_the_source() {
    extern "C" fn change(ctx: *mut std::ffi::c_void, _: &mut uno_props::UnhandledExceptionEventArgs) {
        let owner = generated::helpers::events::owner::<LoadingPage>(ctx as usize).unwrap();
        ANSWERS.set((0, 0));
        owner.set_title("from the report".into());
    }
    let _queue = queue();
    let (_page, owner, _window) = answering_page(10_000);
    let ctx = generated::helpers::events::insert(Rc::downgrade(&owner) as std::rc::Weak<dyn std::any::Any>);
    uno_styling::Application::add_unhandled_exception(change, ctx);
    owner.set_title("start".into());
    assert_eq!(text(&owner.observed), "from the report");
    assert_one_stop();
}

/// `Page.Frame` is a weak value (WinUI `IsDependencyPropertyWeakRef`): bindings read through it
/// and hear the frame, and they do not keep the frame when the app drops it.
#[test]
fn bindings_read_the_frame_of_the_page_and_do_not_keep_it() {
    let queue = queue();
    generated::register_all();
    let frame = Frame::create();
    let window = show(&frame);
    let tag = |element: &Strong<DependencyObject>| {
        element.get_value(uno_meta::metadata_api::PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_TAG))
    };
    let (page, other) = (generated::frame_page::register(), generated::loading_page::register());
    let mut pages = Vec::new();
    for (target, can_go_back) in [(page, false), (other, false), (page, true)] {
        assert!(Frame::navigate(&frame, target, None).unwrap());
        uno_element::update_layout(&window).unwrap();
        queue.pump(0).unwrap();
        let Value::Object(page) = Frame::content(&frame) else { panic!("page") };
        if let Ok(component) = Page::component(&page).unwrap().downcast::<generated::frame_page::FramePage>() {
            let root = component.root.upgrade().unwrap();
            for element in [&component.once, &component.live, &root] {
                assert_eq!(tag(element), Value::Bool(can_go_back));
            }
            if can_go_back {
                let back = Frame::back_stack(&frame).unwrap();
                uno_element::PageStackEntryTrackerCollection::clear(&back).unwrap();
                queue.pump(0).unwrap();
                assert_eq!(tag(&component.once), Value::Bool(true));
                for element in [&component.live, &root] {
                    assert_eq!(tag(element), Value::Bool(false));
                }
            }
        }
        pages.push(page.downgrade());
    }
    let weak = frame.downgrade();
    window.set_root_visual(None).unwrap();
    drop((frame, window));
    queue.pump(0).unwrap();
    assert!(weak.upgrade().is_none(), "the frame");
    assert!(pages.iter().all(|page| page.upgrade().is_none()), "its pages");
}

/// A page that was never shown hears no leave, so each step of its bindings holds the frame weakly.
#[test]
fn a_frame_that_was_never_shown_is_not_kept_by_a_binding() {
    let queue = queue();
    generated::register_all();
    let frame = Frame::create();
    assert!(Frame::navigate(&frame, generated::frame_page::register(), None).unwrap());
    queue.pump(0).unwrap();
    let Value::Object(page) = Frame::content(&frame) else { panic!("page") };
    let weak = [frame.downgrade(), page.downgrade()];
    drop((frame, page));
    assert!(weak.iter().all(|object| object.upgrade().is_none()), "the frame and its page");
}
