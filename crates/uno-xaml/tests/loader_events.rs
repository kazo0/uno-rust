//! Event attributes in the runtime loader (D-21): the app's `EventConnector` receives each one,
//! as `IComponentConnector.Connect` does in WinUI, and a load without a connector refuses them.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::buttons::ToggleButton;
use uno_element::{DataTemplate, FrameworkElement, Page, UIElement};
use uno_imaging::{PackagePath, install_package_provider};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_TOGGLEBUTTON_CHECKED, PROP_FRAMEWORKELEMENT_RESOURCES, TYPE_BUTTON,
};
use uno_props::{DependencyObject, EventIndex, RoutedEventArgs, Value};
use uno_styling::{ResourceDictionary, ResourceKey};
use uno_xaml::{
    ParseOptions, XamlError, XamlReader, load_component_with_events, take_deferred_errors, type_registry,
};

const NS: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;
const FILE: &str = "ms-appx:///Pages/Events.xaml";

struct Call {
    component: usize,
    target: usize,
    event: EventIndex,
    handler: String,
}

thread_local! {
    static CALLS: RefCell<Vec<Call>> = const { RefCell::new(Vec::new()) };
    static RAISED: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn raised(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    RAISED.set(RAISED.get() + 1);
}

fn id(object: &DependencyObject) -> usize {
    std::ptr::from_ref(object) as usize
}

/// The app's connector: it knows `OnChoice` only.
fn connect(
    component: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    event: EventIndex,
    handler: &str,
) -> bool {
    CALLS.with_borrow_mut(|calls| {
        calls.push(Call { component: id(component), target: id(target), event, handler: handler.into() });
    });
    if handler != "OnChoice" {
        return false;
    }
    UIElement::add_handler(target, event, raised, std::ptr::null_mut(), None, false);
    true
}

fn calls() -> Vec<Call> {
    CALLS.take()
}

fn load_into(page: &Strong<DependencyObject>, content: &str) -> Result<(), XamlError> {
    let text = format!("<Page {NS}>\n{content}\n</Page>");
    XamlReader::load_into_with_events(&text, Some(FILE), &ParseOptions::untrusted(), page, connect)
}

fn plain_error(content: &str) -> XamlError {
    XamlReader::load(&format!("<Page {NS}>\n{content}\n</Page>"), Some(FILE)).err().expect("the load fails")
}

/// `error` is reported in [`FILE`] at `line`:`column` and its message has every one of `parts`.
fn assert_error(error: &XamlError, line: u32, column: u32, parts: &[&str]) {
    let at = error.position();
    assert_eq!((at.file.as_str(), at.line, at.column), (FILE, line, column), "{error}");
    for part in parts {
        assert!(error.message().contains(part), "'{part}' missing: {error}");
    }
}

fn package(_: *mut c_void, path: &PackagePath) -> Option<&'static str> {
    (path.as_str() == "Pages/Events.xaml").then_some(
        r#"<Page xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"><StackPanel><RadioButton x:Name="Choice" Checked="OnChoice"/></StackPanel></Page>"#,
    )
}

#[test]
fn tracer_page_event_attribute_runs_the_connected_handler() {
    install_package_provider(std::ptr::null_mut(), package);
    let page = Page::create();
    if let Err(error) = load_component_with_events(&page, FILE, connect) {
        panic!("{error}");
    }

    let choice = FrameworkElement::find_name(&page, "Choice").expect("Choice");
    let calls = calls();
    assert_eq!(calls.len(), 1);
    assert_eq!((calls[0].component, calls[0].target), (id(&page), id(&choice)));
    assert_eq!(calls[0].event, EventIndex(EVENT_TOGGLEBUTTON_CHECKED));
    assert_eq!(calls[0].handler, "OnChoice");

    assert_eq!(RAISED.get(), 0, "loading raises nothing");
    ToggleButton::set_is_checked(&choice, Some(true)).expect("checks");
    assert_eq!(RAISED.get(), 1);
}

#[test]
fn event_of_a_base_type_resolves() {
    let button = TypeIndex(TYPE_BUTTON);
    let event = |name| type_registry::resolve_event(button, name).map(|event| event.id);
    assert_eq!((event("Click"), event("Clack")), (Some(EVENT_BUTTONBASE_CLICK), None));
    // A type the app registers at run time has no events of its own; its bases do.
    let custom = register_type("LoaderEvents.CustomButton", button).expect("registers");
    let click = type_registry::resolve_event(custom, "Click").map(|event| event.id);
    assert_eq!(click, Some(EVENT_BUTTONBASE_CLICK));

    let page = Page::create();
    load_into(&page, r#"<Button Click="OnChoice"/>"#).expect("loads");
    assert_eq!(calls()[0].event, EventIndex(EVENT_BUTTONBASE_CLICK));
}

/// WinUI connects an element (`x:ConnectionId`, a directive) before it sets the element's
/// properties (winui@14364e6c core/Parser/XamlScanner.cpp:408-416), so a value in markup
/// raises the event whichever attribute is written first.
#[test]
fn events_connect_before_the_elements_properties() {
    let page = Page::create();
    load_into(&page, r#"<StackPanel><CheckBox IsChecked="True" Checked="OnChoice"/></StackPanel>"#).expect("loads");
    assert_eq!(RAISED.get(), 1);
}

#[test]
fn handler_the_connector_refuses_is_a_positioned_error() {
    let error = load_into(&Page::create(), r#"<Button Click="OnNothing"/>"#).expect_err("refused");
    assert_error(&error, 2, 9, &["Click", "OnNothing"]);
    assert_eq!(calls().len(), 1);
}

#[test]
fn event_without_a_connector_needs_code_behind() {
    let error = plain_error(r#"<Button Click="OnChoice"/>"#);
    assert_error(&error, 2, 9, &["Click", "code-behind"]);
}

/// Template content and dictionary entries are built after the load, where an error can no
/// longer fail it, so the missing connector is found while loading.
#[test]
fn deferred_event_without_a_connector_fails_the_load() {
    for content in [
        r#"<ListView><ListView.ItemTemplate><DataTemplate><Button Click="A"/></DataTemplate></ListView.ItemTemplate></ListView>"#,
        r#"<Page.Resources><Button x:Key="B" Click="A"/></Page.Resources>"#,
        r#"<StackPanel><Button x:Name="B" x:Load="False" Click="A"/></StackPanel>"#,
    ] {
        let error = plain_error(content);
        let column = content.find("Click").expect("an event") as u32 + 1;
        assert_error(&error, 2, column, &["Click", "code-behind"]);
    }
}

#[test]
fn bound_event_is_refused_with_a_position() {
    for content in [
        r#"<Button Click="{x:Bind OnChoice}"/>"#,
        r#"<Page.Resources><DataTemplate x:Key="T"><Button Click="{x:Bind OnChoice}"/></DataTemplate></Page.Resources>"#,
    ] {
        let error = load_into(&Page::create(), content).expect_err("refused");
        let column = content.find("Click").expect("an event") as u32 + 1;
        assert_error(&error, 2, column, &["Click", "x:Bind"]);
    }
    assert!(calls().is_empty());
}

#[test]
fn misspelt_member_is_still_unknown() {
    let error = load_into(&Page::create(), r#"<Button Clack="OnChoice"/>"#).expect_err("unknown");
    assert_error(&error, 2, 9, &["unknown member 'Clack' on 'Button'"]);
    assert!(calls().is_empty());
}

/// The template under `x:Key="T"` in the page's resources.
fn template(page: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let Value::Object(resources) = page.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES)) else {
        panic!("Resources");
    };
    let Some(Value::Object(template)) = ResourceDictionary::lookup_own(&resources, &ResourceKey::string("T")) else {
        panic!("template");
    };
    template
}

const TEMPLATE: &str =
    r#"<Page.Resources><DataTemplate x:Key="T"><RadioButton Checked="OnChoice"/></DataTemplate></Page.Resources>"#;

#[test]
fn template_event_connects_in_every_instance() {
    let page = Page::create();
    load_into(&page, TEMPLATE).expect("loads");
    assert!(calls().is_empty(), "nothing is instantiated yet");

    let template = template(&page);
    for _ in 0..2 {
        let button = DataTemplate::load_content(&template).expect("content");
        let calls = calls();
        assert_eq!(calls.len(), 1);
        assert_eq!((calls[0].component, calls[0].target), (id(&page), id(&button)));
        RAISED.set(0);
        ToggleButton::set_is_checked(&button, Some(true)).expect("checks");
        assert_eq!(RAISED.get(), 1);
    }
}

#[test]
fn deferred_element_and_lazy_resource_connect_when_built() {
    let page = Page::create();
    load_into(
        &page,
        r#"<Page.Resources><RadioButton x:Key="T" Checked="OnChoice"/></Page.Resources><StackPanel><RadioButton x:Name="Late" x:Load="False" Checked="OnChoice"/></StackPanel>"#,
    )
    .expect("loads");
    assert!(calls().is_empty());

    let resource = template(&page);
    let late = FrameworkElement::find_name(&page, "Late").expect("realizes");
    let targets: Vec<usize> = calls().iter().map(|call| call.target).collect();
    assert_eq!(targets, [id(&resource), id(&late)]);
}

/// The target does not exist at load, so a refusal inside a template is reported when the
/// template is instantiated, with the same position.
#[test]
fn refused_template_handler_is_a_positioned_deferred_error() {
    let page = Page::create();
    load_into(&page, &TEMPLATE.replace("OnChoice", "OnNothing")).expect("loads");
    let _ = take_deferred_errors();
    DataTemplate::load_content(&template(&page)).expect("content");
    let errors = take_deferred_errors();
    assert_eq!(errors.len(), 1, "{errors:?}");
    let column = TEMPLATE.find("Checked").expect("an event") as u32 + 1;
    assert_error(&errors[0], 2, column, &["Checked", "OnNothing"]);
}

#[test]
fn template_that_outlives_its_page_does_not_call_the_connector() {
    let page = Page::create();
    load_into(&page, TEMPLATE).expect("loads");
    let template = template(&page);
    let weak = page.downgrade();
    drop(page);
    assert!(weak.upgrade().is_none(), "the loader keeps no page alive");

    let _ = take_deferred_errors();
    let button = DataTemplate::load_content(&template).expect("content");
    assert!(calls().is_empty());
    assert_eq!(take_deferred_errors(), []);
    ToggleButton::set_is_checked(&button, Some(true)).expect("checks");
    assert_eq!(RAISED.get(), 0);
}
