//! Event attributes in the runtime loader (D-21): the app's `EventConnector` receives each one,
//! as `IComponentConnector.Connect` does in WinUI, and a load without a connector refuses them.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_dispatch::DispatcherQueue;
use uno_element::buttons::ToggleButton;
use uno_element::control::DependencyPropertyChangedEventArgs;
use uno_element::dropdowns::combo_box_event_args::ComboBoxTextSubmittedEventArgs;
use uno_element::framework_element::DataContextChangedEventArgs;
use uno_element::selectors::selector;
use uno_element::text_editing::text_event_args::{
    PasswordBoxPasswordChangingEventArgs, TextCompositionChangedEventArgs, TextCompositionEndedEventArgs,
    TextCompositionStartedEventArgs,
};
use uno_element::text_editing::{PasswordBox, TextBox};
use uno_element::{
    Border, ContentRoot, ContextRequestedEventArgs, Control, DataTemplate, FocusState, FrameworkElement, Page,
    UIElement,
};
use uno_host::HostCallbacks;
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON,
};
use uno_imaging::{PackagePath, install_package_provider};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_COMBOBOX_TEXTSUBMITTED, EVENT_CONTROL_ISENABLEDCHANGED,
    EVENT_FRAMEWORKELEMENT_DATACONTEXTCHANGED, EVENT_PASSWORDBOX_PASSWORDCHANGING,
    EVENT_TEXTBOX_TEXTCOMPOSITIONCHANGED, EVENT_TEXTBOX_TEXTCOMPOSITIONENDED,
    EVENT_TEXTBOX_TEXTCOMPOSITIONSTARTED, EVENT_TOGGLEBUTTON_CHECKED, EVENT_UIELEMENT_CONTEXTREQUESTED,
    PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_RESOURCES, TYPE_BUTTON,
};
use uno_props::{DependencyObject, EventIndex, RoutedEventArgs, Value};
use uno_styling::{ResourceDictionary, ResourceKey};
use uno_types::SizeF;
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

// ---- the typed events of Phase 11, on the page that uno-xamlc's events.rs compiles ----

const TYPED_PAGE: &str = include_str!("../../uno-xamlc/tests/fixtures/events/TypedEvents.xaml");
const VK_ENTER: u32 = 13;

thread_local! {
    static HEARD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn heard() -> Vec<String> {
    HEARD.take()
}

extern "C" fn typed(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let entry = match ctx as usize as u32 {
        EVENT_CONTROL_ISENABLEDCHANGED => {
            let args = args.payload_mut::<DependencyPropertyChangedEventArgs>().expect("payload");
            format!("enabled {:?} to {:?}", args.old_value(), args.new_value())
        }
        EVENT_FRAMEWORKELEMENT_DATACONTEXTCHANGED => {
            let args = args.payload_mut::<DataContextChangedEventArgs>().expect("payload");
            format!("context {:?}", args.new_value())
        }
        EVENT_COMBOBOX_TEXTSUBMITTED => {
            let args = args.payload_mut::<ComboBoxTextSubmittedEventArgs>().expect("payload");
            args.set_handled(args.text() == "No");
            format!("submitted {}", args.text())
        }
        EVENT_PASSWORDBOX_PASSWORDCHANGING => {
            let args = args.payload_mut::<PasswordBoxPasswordChangingEventArgs>().expect("payload");
            format!("password {}", args.is_content_changing())
        }
        EVENT_TEXTBOX_TEXTCOMPOSITIONSTARTED => {
            let args = args.payload_mut::<TextCompositionStartedEventArgs>().expect("payload");
            format!("started {} {}", args.start_index(), args.length())
        }
        EVENT_TEXTBOX_TEXTCOMPOSITIONCHANGED => {
            let args = args.payload_mut::<TextCompositionChangedEventArgs>().expect("payload");
            format!("composed {} {}", args.start_index(), args.length())
        }
        EVENT_TEXTBOX_TEXTCOMPOSITIONENDED => {
            let args = args.payload_mut::<TextCompositionEndedEventArgs>().expect("payload");
            format!("ended {} {}", args.start_index(), args.length())
        }
        EVENT_UIELEMENT_CONTEXTREQUESTED => {
            let args = args.payload_mut::<ContextRequestedEventArgs>().expect("payload");
            let sender = Weak::from_ref(sender).upgrade();
            let point = args.try_get_position(sender.as_ref()).expect("a pointer request has a point");
            format!("requested {} {}", point.x, point.y)
        }
        event => panic!("event {event}"),
    };
    HEARD.with_borrow_mut(|heard| heard.push(entry));
}

/// Connects each handler of the page, if the attribute names the event that belongs to it.
fn connect_typed(
    _: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    event: EventIndex,
    handler: &str,
) -> bool {
    let expected = match handler {
        "OnIsEnabledChanged" => EVENT_CONTROL_ISENABLEDCHANGED,
        "OnDataContextChanged" => EVENT_FRAMEWORKELEMENT_DATACONTEXTCHANGED,
        "OnTextSubmitted" => EVENT_COMBOBOX_TEXTSUBMITTED,
        "OnPasswordChanging" => EVENT_PASSWORDBOX_PASSWORDCHANGING,
        "OnCompositionStarted" => EVENT_TEXTBOX_TEXTCOMPOSITIONSTARTED,
        "OnCompositionChanged" => EVENT_TEXTBOX_TEXTCOMPOSITIONCHANGED,
        "OnCompositionEnded" => EVENT_TEXTBOX_TEXTCOMPOSITIONENDED,
        "OnContextRequested" => EVENT_UIELEMENT_CONTEXTREQUESTED,
        _ => return false,
    };
    assert_eq!(event, EventIndex(expected), "{handler}");
    UIElement::add_handler(target, event, typed, expected as usize as *mut c_void, None, false);
    true
}

struct Window {
    queue: DispatcherQueue,
    root: Rc<ContentRoot>,
}

impl Window {
    fn new(content: &Strong<DependencyObject>) -> Self {
        extern "C" fn noop(_: *mut c_void) {}
        let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop,
            request_frame: noop,
        });
        let root = Rc::new(ContentRoot::new());
        root.set_size(SizeF { width: 400.0, height: 300.0 });
        root.set_root_visual(Some(content.clone())).expect("root");
        let window = Self { queue, root };
        window.idle();
        window
    }

    fn idle(&self) {
        for _ in 0..3 {
            uno_element::update_layout(&self.root).expect("layout");
            self.queue.pump(0).expect("pump");
        }
    }

    fn send(&self, event: &InputEvent<'_>) {
        uno_element::window_input(&self.root, event).expect("input");
        self.idle();
    }

    fn focus(&self, element: &Strong<DependencyObject>) {
        assert!(UIElement::focus(element, FocusState::Programmatic), "takes focus");
        self.idle();
    }

    fn submit(&self, text: &str) {
        self.send(&InputEvent::new(InputKind::Character, 1).with_text(text));
        for kind in [InputKind::KeyDown, InputKind::KeyUp] {
            self.send(&InputEvent::new(kind, 1).with_key(VK_ENTER, 0x1C, 1));
        }
    }
}

#[test]
fn typed_event_attributes_run_their_handlers_with_their_arguments() {
    let page = Page::create();
    XamlReader::load_into_with_events(TYPED_PAGE, Some(FILE), &ParseOptions::untrusted(), &page, connect_typed)
        .expect("loads");
    let named = |name| FrameworkElement::find_name(&page, name).expect(name);
    let context = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);

    // The page gets its data context from the element that it enters.
    let host = Border::create();
    host.set_value(context, Value::Str("first".into())).expect("DataContext");
    Border::set_child(&host, Some(&page)).expect("child");
    assert!(heard().is_empty(), "loading raises nothing");
    let window = Window::new(&host);
    assert_eq!(heard(), [r#"context Str("first")"#]);
    host.set_value(context, Value::Str("second".into())).expect("DataContext");
    window.idle();
    assert_eq!(heard(), [r#"context Str("second")"#]);

    let editor = named("Editor");
    window.focus(&editor);
    window.send(&InputEvent::new(InputKind::Character, 1).with_text("ab"));
    assert!(heard().is_empty(), "typing is no composition");
    window.send(&InputEvent::new(InputKind::CompositionStart, 1));
    window.send(&InputEvent::new(InputKind::CompositionUpdate, 1).with_text("xyz").with_caret(3, 0));
    window.send(&InputEvent::new(InputKind::CompositionCommit, 1).with_text("xyz"));
    assert_eq!(heard(), ["started 2 0", "composed 2 3", "ended 2 3"]);
    assert_eq!(TextBox::text(&editor), "abxyz");

    editor.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false)).expect("IsEnabled");
    window.idle();
    assert_eq!(heard(), ["enabled Bool(true) to Bool(false)"]);

    let secret = named("Secret");
    window.focus(&secret);
    window.send(&InputEvent::new(InputKind::Character, 1).with_text("p"));
    assert_eq!(heard(), ["password true"]);
    PasswordBox::set_password(&secret, "other").expect("Password");
    window.idle();
    assert_eq!(heard(), ["password true"]);

    let choice = named("Choice");
    let text_box = Control::get_template_child(&choice, "EditableText").expect("EditableText");
    window.focus(&text_box);
    window.submit("Yes");
    assert_eq!(heard(), ["submitted Yes"]);
    assert_eq!(selector::selected_item(&choice), Value::Str("Yes".into()), "the ComboBox takes the text");
    TextBox::select_all(&text_box);
    window.submit("No");
    assert_eq!(heard(), ["submitted No"]);
    assert_eq!(selector::selected_item(&choice), Value::Str("Yes".into()), "the handler set Handled");

    // Area is 40 high below three controls of 40.
    for (kind, flags) in [
        (InputKind::PointerDown, UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_RIGHT_BUTTON),
        (InputKind::PointerUp, 0),
    ] {
        window.send(
            &InputEvent::new(kind, 1)
                .with_pointer(1, PointerDeviceKind::Mouse, 30.0, 135.0)
                .with_flags(flags | UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY),
        );
    }
    assert_eq!(heard(), ["requested 30 15"]);
}
