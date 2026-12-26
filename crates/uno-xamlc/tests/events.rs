//! Compile diagnostics and live event registrations on generated components.
#[path = "fixtures/events/mod.rs"]
mod code;
#[path = "generated/events/mod.rs"]
mod generated;

use generated::{click_page::ClickPage, helpers::events::live_slots, late_steps::LateSteps};
use uno_dispatch::DispatcherQueue;
use uno_element::{
    Frame, Page, TextBlock,
    automation::{FrameworkElementAutomationPeer, uia_pattern_provider::invoke},
};
use uno_host::HostCallbacks;
use uno_props::Value;
use uno_xamlc::{Job, generate};

#[test]
fn tracer_click_handler_wired() {
    extern "C" fn noop(_: *mut std::ffi::c_void) {}
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    generated::register_all();
    assert_eq!(live_slots(), 0);
    {
        let frame = Frame::create();
        assert!(Frame::navigate(&frame, generated::click_page::register(), None).unwrap());
        queue.pump(0).unwrap();
        let Value::Object(page) = Frame::content(&frame) else {
            panic!("page")
        };
        let component = Page::component(&page)
            .unwrap()
            .downcast::<ClickPage>()
            .unwrap();
        assert_eq!(live_slots(), 1);
        let peer =
            FrameworkElementAutomationPeer::create_peer_for_element(&component.button).unwrap();
        invoke::invoke(&peer).unwrap();
        assert!(matches!(TextBlock::text(&component.counter), Value::Str(s) if &*s == "1"));
        // Detach the strong Page.Frame back-reference before dropping the frame.
        Page::set_frame(&page, None).unwrap();
    }
    queue.pump(0).unwrap();
    assert_eq!(live_slots(), 0);
}

#[test]
fn template_instances_do_not_keep_the_user_control_alive() {
    use generated::event_control::{EventControl, register};
    use uno_element::{DataTemplate, EventIndex, RoutedEventArgs, SizeChangedEventArgs};
    use uno_meta::{metadata_api::PropertyIndex, tables::*};
    use uno_props::events::raise_direct_event;
    use uno_styling::ResourceDictionary;

    generated::register_all();
    let control = uno_element::activate_type(register()).unwrap();
    let component = Page::component(&control)
        .unwrap()
        .downcast::<EventControl>()
        .unwrap();
    let mut args = RoutedEventArgs::new();
    args.set_size_changed(Some(SizeChangedEventArgs::default()));
    raise_direct_event(
        &control,
        EventIndex(EVENT_FRAMEWORKELEMENT_SIZECHANGED),
        &mut args,
    );
    assert_eq!(args.size_changed().unwrap().new_size.width, 1.0);
    let Value::Object(dict) = control.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES))
    else {
        panic!("resources")
    };
    let Value::Object(template) = ResourceDictionary::lookup_own(&dict, &"Action".into()).unwrap()
    else {
        panic!("template")
    };
    let button = DataTemplate::load_content(&template).unwrap();
    let click = |button: &uno_props::DependencyObject| {
        raise_direct_event(
            button,
            EventIndex(EVENT_BUTTONBASE_CLICK),
            &mut RoutedEventArgs::new(),
        );
    };
    click(&button);
    let status = component.status.clone();
    assert!(matches!(TextBlock::text(&status), Value::Str(s) if &*s == "Clicked"));
    TextBlock::set_text(&status, Value::Str("Detached".into())).unwrap();
    let owner = std::rc::Rc::downgrade(&component);
    drop(component);
    drop(control);
    assert!(owner.upgrade().is_none());
    assert_eq!(live_slots(), 1);
    click(&button);
    click(&DataTemplate::load_content(&template).unwrap());
    assert!(matches!(TextBlock::text(&status), Value::Str(s) if &*s == "Detached"));
    drop(button);
    assert_eq!(live_slots(), 0);
}

fn rejects(code: &str) -> uno_xamlc::CompileError {
    let dir = std::env::temp_dir().join(format!(
        "xamlc-event-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let job = Job {
        xaml_dir: dir.clone(),
        out_dir: dir.join("out"),
        profile: uno_xaml::namespace::PlatformProfile::WebAssembly,
        code_behind_dir: Some(dir.clone()),
        types_file: None,
        theme: None,
        class_less_name: None,
        rust_types_file: None,
    };
    std::fs::write(
        dir.join("ClickPage.xaml"),
        include_str!("fixtures/events/ClickPage.xaml"),
    )
    .unwrap();
    std::fs::write(dir.join("ClickPage.xaml.rs"), code).unwrap();
    let error = generate(&job).unwrap_err();
    assert!(!job.out_dir.exists());
    std::fs::remove_dir_all(dir).unwrap();
    error
}

#[test]
fn missing_handler_is_positioned() {
    let error = rejects("impl Other { fn on_click(&self) {} }");
    assert!(
        error.to_string().starts_with("ClickPage.xaml:5:33:"),
        "{error}"
    );
    assert!(error.message().contains("missing handler"));
}

#[test]
fn wrong_signature_is_positioned() {
    for params in [
        "(&mut self)",
        "(&self) -> bool",
        "(&self, sender: &DependencyObject, args: &mutRoutedEventArgs)",
        "(&self, sender: &DependencyObject, args: &mut SizeChangedEventArgs)",
    ] {
        let error = rejects(&format!("impl ClickPage {{ fn on_click{params} {{}} }}"));
        assert!(
            error.to_string().starts_with("ClickPage.xaml:5:33:"),
            "{error}"
        );
        assert!(error.message().contains("wrong signature"));
    }
}

#[test]
fn malformed_impl_names_the_rust_file() {
    for source in [
        "impl ClickPage {\n    nonsense\n}",
        "impl ClickPage {\n    fn bad(&self] {} }",
        "impl ClickPage {\n    /*",
    ] {
        let error = rejects(source);
        assert!(error.position().file.ends_with("ClickPage.xaml.rs"));
        assert_eq!(error.position().line, 2);
    }
}

/// WinUI keeps the old text when BeforeTextChanging is cancelled (TextBox.cpp:380-401). The
/// handler is connected before the text of the markup is set.
#[test]
fn a_literal_that_a_handler_refuses_is_reported() {
    use generated::refused_text::{RefusedText, register};
    generated::register_all();
    let page = uno_element::activate_type(register()).unwrap();
    let c = Page::component(&page)
        .unwrap()
        .downcast::<RefusedText>()
        .unwrap();
    assert_eq!(uno_element::text_editing::TextBox::text(&c.editor), "");
    assert_eq!(TextBlock::text(&c.after), Value::Str("after".into()));
    let errors = uno_xaml::take_deferred_errors();
    let messages: Vec<_> = errors.iter().map(|e| e.message().to_owned()).collect();
    assert_eq!(messages.len(), 1, "{messages:?}");
    for part in ["Microsoft.UI.Xaml.Controls.TextBox", "Text"] {
        assert!(messages[0].contains(part), "{messages:?}");
    }
}

/// Handlers run while the page is built. One that gives the element another parent makes the page
/// refuse it as a child: an error on record, not a panic (T-9-66).
#[test]
fn an_item_that_a_handler_moves_away_is_reported() {
    use generated::moved_item::{MovedItem, register};
    generated::register_all();
    let page = uno_element::activate_type(register()).unwrap();
    let c = Page::component(&page)
        .unwrap()
        .downcast::<MovedItem>()
        .unwrap();
    assert_eq!(TextBlock::text(&c.after), Value::Str("after".into()));
    let errors = uno_xaml::take_deferred_errors();
    let messages: Vec<_> = errors.iter().map(|e| e.message().to_owned()).collect();
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains("cannot add an item to"), "{messages:?}");
}

/// Builds LateSteps while `early` runs before the members of its named elements are set, and
/// returns its component and what was recorded. The page is whole behind the refused steps.
fn late_steps(early: code::late_steps::Early) -> (std::rc::Rc<LateSteps>, Vec<String>) {
    code::late_steps::EARLY.set(early);
    generated::register_all();
    let page = uno_element::activate_type(generated::late_steps::register()).unwrap();
    let c = Page::component(&page).unwrap().downcast().unwrap();
    let c: std::rc::Rc<LateSteps> = c;
    assert_eq!(TextBlock::text(&c.after), Value::Str("after".into()));
    (c, recorded())
}

fn recorded() -> Vec<String> {
    let errors = uno_xaml::take_deferred_errors();
    errors.iter().map(|e| e.message().to_owned()).collect()
}

/// `parts` are in the only message.
fn assert_one(messages: &[String], parts: &[&str]) {
    assert_eq!(messages.len(), 1, "{messages:?}");
    for part in parts {
        assert!(messages[0].contains(part), "{part}: {messages:?}");
    }
}

#[test]
fn a_page_that_no_handler_changes_records_nothing() {
    let (c, messages) = late_steps(|_, _| ());
    assert!(messages.is_empty(), "{messages:?}");
    let noted = Page::component(&c.noted).unwrap();
    let noted = noted
        .downcast::<generated::event_control::EventControl>()
        .unwrap();
    assert_eq!(
        TextBlock::text(&noted.status),
        Value::Str("from the page".into())
    );
}

/// T-9-65. The nested build of the template registers its names first, so the outer one is refused.
#[test]
fn a_handler_that_builds_its_own_template_again_is_reported() {
    use uno_element::{ContentPresenter, VisualTreeHelper};
    code::late_steps::IN_TEMPLATE.set(|page| {
        ContentPresenter::set_content(&page.host, Value::Str("second".into())).unwrap();
    });
    let (c, messages) = late_steps(|_, _| ());
    assert_one(&messages, &["Label", "DuplicateName"]);
    let root = VisualTreeHelper::get_child(&c.host, 0).unwrap();
    assert_eq!(VisualTreeHelper::get_children_count(&root), 3);
}

#[test]
fn a_timeline_that_a_handler_takes_away_is_reported() {
    use uno_element::Storyboard;
    thread_local! {
        static OTHER: uno_base::Strong<uno_props::DependencyObject> = Storyboard::create();
    }
    let (c, messages) = late_steps(|page, _| {
        OTHER.with(|other| Storyboard::add_child(other, &page.fade).unwrap());
    });
    assert_one(&messages, &["Microsoft.UI.Xaml.Media.Animation.Storyboard"]);
    assert!(Storyboard::children(&c.board).is_empty());
}

/// The first use of a Style seals it.
fn use_style(style: &uno_base::Strong<uno_props::DependencyObject>) {
    use uno_meta::{metadata_api::PropertyIndex, tables::PROP_FRAMEWORKELEMENT_STYLE};
    let text = TextBlock::create();
    text.set_value(
        PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE),
        Value::Object(style.clone()),
    )
    .unwrap();
    assert!(uno_styling::Style::is_sealed(style));
}

#[test]
fn a_style_that_a_handler_uses_too_early_is_reported() {
    let (c, messages) = late_steps(|page, _| use_style(&page.look));
    assert_one(&messages, &["Microsoft.UI.Xaml.Style", "sealed"]);
    assert_eq!(uno_styling::Style::target_type(&c.look), None);
}

/// A setter that is in a used Style takes neither its property nor its value.
#[test]
fn a_setter_that_a_handler_uses_too_early_is_reported() {
    use uno_styling::{Setter, SetterBaseCollection, Style};
    let (c, messages) = late_steps(|page, _| {
        let style = Style::create();
        Setter::set_property(&page.paint, Some(uno_meta::metadata_api::PropertyIndex(
            uno_meta::tables::PROP_TEXTBLOCK_TEXT,
        )))
        .unwrap();
        SetterBaseCollection::add(&Style::setters(&style), &page.paint).unwrap();
        use_style(&style);
    });
    assert!(messages.len() >= 2, "{messages:?}");
    for message in &messages {
        assert!(message.contains("Microsoft.UI.Xaml.Setter"), "{messages:?}");
        assert!(message.contains("sealed"), "{messages:?}");
    }
    assert_eq!(Setter::value(&c.paint), Value::Null);
}

/// Gives `name` to another element in the scope of `owner`.
fn take_name(owner: &uno_base::Strong<uno_props::DependencyObject>, name: &str) {
    thread_local! {
        static HOLDER: uno_base::Strong<uno_props::DependencyObject> = TextBlock::create();
    }
    HOLDER.with(|holder| uno_props::namescope::register_name(owner, name, holder).unwrap());
}

#[test]
fn a_name_that_a_handler_takes_is_reported() {
    let (_, messages) = late_steps(|_, whole| take_name(whole, "After"));
    assert_one(&messages, &["After", "Microsoft.UI.Xaml.Controls.TextBlock"]);
}

/// An inline UserControl has a scope of its own.
#[test]
fn a_name_that_a_handler_takes_in_an_inline_control_is_reported() {
    let (_, messages) = late_steps(|page, _| take_name(&page.inner, "Inside"));
    assert_one(&messages, &["Inside", "Microsoft.UI.Xaml.Controls.Border"]);
}

#[test]
fn a_component_that_a_handler_replaces_is_reported() {
    let (_, messages) = late_steps(|page, _| Page::set_component(&page.noted, std::rc::Rc::new(())));
    assert_one(&messages, &["note", "fixtures.EventControl"]);
}

/// Both builds make the template and record the second name, at the same place.
#[test]
fn a_repeated_name_in_a_template_is_reported_as_in_the_loader() {
    generated::register_all();
    let _page = uno_element::activate_type(generated::duplicate_name::register()).unwrap();
    let compiled = uno_xaml::take_deferred_errors();
    let text = include_str!("fixtures/events/DuplicateName.xaml");
    let _page = uno_xaml::XamlReader::load(text, None).unwrap();
    let loader = uno_xaml::take_deferred_errors();
    let show = |errors: &[uno_xaml::XamlError]| -> Vec<_> {
        let at = errors.iter().map(uno_xaml::XamlError::position);
        at.map(|e| (e.line, e.column, e.message.clone())).collect()
    };
    assert_eq!(show(&loader).len(), 1, "{loader:?}");
    assert_eq!(show(&compiled), show(&loader));
}
