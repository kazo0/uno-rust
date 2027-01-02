//! What a thread keeps when its dispatcher queue goes, and what happens when the thread itself
//! ends (HOST-02): the next app of the thread gets its events, and the process ends well.
//!
//! The end of a thread is tried in a child process, because a panic in the destructor of a
//! thread-local ends the process.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::io::Read;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use uno_anim::{DoubleAnimation, Storyboard};
use uno_base::{Strong, Weak};
use uno_binding::{
    BindableObject, Binding, BindingMode, ExternalObjectReference, PropertyChangeFn, SourceError, set_binding,
};
use uno_dispatch::{DispatcherQueue, DispatcherTimer};
use uno_element::buttons::ICommandFns;
use uno_element::repeater::{
    ItemCollectionTransition, ItemCollectionTransitionProvider, TRANSITION_OPERATION_ADD,
    TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD,
};
use uno_element::text_editing::TextBox;
use uno_element::selectors::{list_view::ListView, selector::Selector};
use uno_element::window::install_window_factory;
use uno_element::xaml_root::{XamlRoot, XamlRootChangedEventArgs};
use uno_element::{
    Border, Button, Canvas, ContentControl, ContentPresenter, ContentRoot, Control, ControlTemplate, EventIndex,
    FocusState, FontIcon, FrameworkElement, Image, ItemCollection, ItemsControl, Page, PointerRoutedEventArgs, Popup,
    RoutedEventArgs, StackPanel, TemplateContext, TemplateFactory, TextBlock, UIElement, Window, activate_type, is_live,
    register_foreign_vtable, set_live_tree_observer, update_layout, window_input,
};
use uno_gfx::{
    DrawingFactory, Font, FontFace, FontProvider, FontStretch, FontStyle, FontWeight, GfxError, ImageEncoderDecoder,
    ImageFrames,
};
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host::HostCallbacks;
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_imaging::{BitmapImage, ImageData, Subscription, pending_image_releases, subscribe};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_POPUP_CLOSED, EVENT_UIELEMENT_LOSTFOCUS, EVENT_UIELEMENT_POINTERCAPTURELOST, EVENT_UIELEMENT_POINTERPRESSED,
    PROP_BITMAPIMAGE_CREATEOPTIONS, PROP_BORDER_BACKGROUND, PROP_FONTICON_FONTFAMILY, PROP_FRAMEWORKELEMENT_DATACONTEXT,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_IMAGE_SOURCE, PROP_POPUP_ISOPEN, PROP_TEXTBLOCK_TEXT, PROP_TEXTBOX_TEXT,
    PROP_USERCONTROL_CONTENT, TYPE_BORDER, TYPE_BUTTON, TYPE_CONTENTCONTROL,
    PROP_BUTTONBASE_COMMAND, PROP_FLAG_ATTACHED, PROP_MENUFLYOUTITEM_COMMAND, TYPE_MENUFLYOUTITEM, TYPE_UIELEMENT,
    TYPE_XAMLUICOMMAND, VALUE_KIND_OBJECT,
};
use uno_props::{
    ClassVTable, DependencyObject, DependencyProperty, PropertyChange, PropertyMetadata, SolidColorBrush, Theme, Value,
};
use uno_styling::{Application, ResourceDictionary, ResourceKey, SystemSettingsProvider};
use uno_types::{Color, SizeF};

type Element = Strong<DependencyObject>;

extern "C" fn noop(_: *mut c_void) {}

fn queue() -> DispatcherQueue {
    DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    })
}

fn pump(queue: &DispatcherQueue) {
    queue.pump(0).expect("a dispatcher pass");
}

fn root_with(content: &Element) -> ContentRoot {
    let root = ContentRoot::new();
    root.set_size(SizeF { width: 400.0, height: 400.0 });
    root.set_root_visual(Some(content.clone())).expect("root visual");
    root
}

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn log(entry: &str) {
    LOG.with_borrow_mut(|log| log.push(entry.to_string()));
}

fn take_log() -> Vec<String> {
    LOG.take()
}

/// Writes the name that the handler was added with.
extern "C" fn on_event(ctx: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    // SAFETY: `log_event` gives a leaked `String`.
    log(unsafe { &*ctx.cast::<String>() });
}

fn log_event(element: &Element, event: EventIndex, name: &str) {
    let name = Box::into_raw(Box::new(name.to_string()));
    UIElement::add_handler(element, event, on_event, name.cast(), None, false);
}

/// An element that writes its Loaded and Unloaded down.
fn logged(element: Element, name: &str) -> Element {
    log_event(&element, FrameworkElement::LOADED, &format!("{name} loaded"));
    log_event(&element, FrameworkElement::UNLOADED, &format!("{name} unloaded"));
    element
}

// ---- The next queue -----------------------------------------------------------------------------

/// Makes the next queue of the thread, before or after the old one goes.
fn replace(old: DispatcherQueue, new_first: bool) -> DispatcherQueue {
    if new_first {
        let new = queue();
        drop(old);
        new
    } else {
        drop(old);
        queue()
    }
}

#[test]
fn loaded_goes_on_after_the_queue_was_replaced() {
    for new_first in [false, true] {
        let old = queue();
        // The work item waits on the old queue, which never pumps.
        drop(root_with(&Canvas::create()));
        let new = replace(old, new_first);

        let root = root_with(&logged(Canvas::create(), "next"));
        update_layout(&root).expect("layout");
        pump(&new);
        assert_eq!(take_log(), ["next loaded"], "the new queue came first: {new_first}");
        drop(root);
        pump(&new);
        take_log();
    }
}

#[test]
fn unloaded_of_the_old_app_comes_with_the_next_queue() {
    let old = queue();
    let parent = logged(StackPanel::create(), "parent");
    support::append_child(&parent, &logged(Canvas::create(), "child"));
    let root = root_with(&parent);
    update_layout(&root).expect("layout");
    pump(&old);
    assert_eq!(take_log(), ["child loaded", "parent loaded"]);
    drop(root);
    let new = replace(old, false);
    pump(&new);
    assert!(take_log().is_empty(), "nothing asked the new queue yet");

    let root = root_with(&logged(Canvas::create(), "next"));
    update_layout(&root).expect("layout");
    pump(&new);
    assert_eq!(take_log(), ["parent unloaded", "child unloaded", "next loaded"]);
    pump(&new);
    assert!(take_log().is_empty(), "once");
}

/// A second work item would raise the events of these handlers in the same dispatcher pass.
#[test]
fn a_work_item_on_the_queue_of_today_is_the_only_one() {
    thread_local! {
        static NEXT: RefCell<Option<ContentRoot>> = const { RefCell::new(None) };
    }
    extern "C" fn drop_next(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        NEXT.take();
    }
    let queue = queue();
    let (first, second) = (Canvas::create(), logged(Canvas::create(), "second"));
    UIElement::add_handler(&first, FrameworkElement::UNLOADED, drop_next, std::ptr::null_mut(), None, false);
    let root = root_with(&first);
    NEXT.set(Some(root_with(&second)));
    drop(root);
    pump(&queue);
    assert!(take_log().is_empty(), "the event of the handler waits for the next pass");
    pump(&queue);
    assert_eq!(take_log(), ["second unloaded"]);
}

// ---- The end of a thread ------------------------------------------------------------------------

const CASE: &str = "UNO_ENDS_CASE";

/// The name of a test and what it does before its thread ends. `first` says that the thread-locals
/// of the app are made before those of the core.
type Scenario = (&'static str, fn(first: bool));

/// The ends of a thread. `ends_main.rs` tries them on the main thread,
/// which the test harness gives to no test.
pub const SCENARIOS: [Scenario; 16] = [
    ("a_thread_that_ends_with_events_that_wait_ends_well", with_events_that_wait),
    ("an_app_that_never_ended_ends_well", with_an_app_that_never_ended),
    ("handlers_of_an_app_that_never_ended_end_well", with_handlers_to_release),
    ("a_storyboard_that_still_runs_ends_well", with_a_storyboard_that_runs),
    ("a_table_with_the_last_reference_ends_well", with_a_table_that_holds_an_item),
    ("an_image_of_an_app_that_never_ended_ends_well", with_an_image),
    ("an_image_that_goes_after_its_table_ends_well", with_an_image_of_the_app),
    ("an_image_that_goes_after_the_timers_ends_well", with_an_image_and_no_timers),
    ("an_image_that_still_loads_ends_well", with_an_image_that_loads),
    ("a_button_with_a_command_that_the_app_keeps_ends_well", with_a_button_of_the_app),
    ("elements_of_every_class_that_the_app_keeps_end_well", with_elements_of_every_class),
    ("a_provider_with_a_pending_transition_ends_well", with_a_pending_transition),
    ("a_root_that_the_app_keeps_ends_well", with_a_root_of_the_app),
    ("a_focused_root_that_the_app_keeps_ends_well", with_a_focused_root),
    ("a_root_with_a_release_that_the_app_keeps_ends_well", with_a_root_with_a_release),
    ("a_xaml_root_that_outlives_its_content_root_ends_well", with_a_xaml_root),
];

/// Runs this program again as a child process for `scenario`, with the thread-locals of the app made
/// before those of the core and after them. They go in the order of the system, so one of the two
/// is the bad one everywhere.
pub fn assert_ends_well(scenario: &str, args: &[&str]) {
    let mut bad = Vec::new();
    for order in ["first", "last"] {
        let case = format!("{scenario} {order}");
        let mut child = Command::new(std::env::current_exe().expect("the test executable"))
            .args(args)
            .env(CASE, &case)
            .stdout(Stdio::piped())
            .spawn()
            .expect("the child process");
        let status = (0..600).find_map(|_| {
            let status = child.try_wait().expect("its status");
            if status.is_none() {
                std::thread::sleep(Duration::from_millis(100));
            }
            status
        });
        let Some(status) = status else {
            child.kill().expect("the child ends");
            child.wait().expect("the child ended");
            panic!("{case}: the child did not end within a minute");
        };
        let mut output = String::new();
        child.stdout.take().expect("its output").read_to_string(&mut output).expect("text");
        if !status.success() || !output.contains(&format!("ran {case}")) {
            bad.push(format!("{order}: {status}"));
        }
    }
    assert!(bad.is_empty(), "{scenario}: {bad:?}");
}

/// In the child process: runs its scenario on this thread. Answers false in the parent.
pub fn run_case() -> bool {
    let Ok(case) = std::env::var(CASE) else {
        return false;
    };
    no_dialog();
    let (name, order) = case.split_once(' ').expect("a case");
    let (_, scenario) = SCENARIOS.iter().find(|(known, _)| *known == name).expect("a scenario");
    scenario(order == "first");
    println!("ran {case}");
    true
}

/// On a second thread: the harness runs each test on one.
fn assert_ends_well_on_a_second_thread(test: &str) {
    if !run_case() {
        assert_ends_well(test, &["--exact", test, "--nocapture"]);
    }
}

#[test]
fn a_thread_that_ends_with_events_that_wait_ends_well() {
    assert_ends_well_on_a_second_thread("a_thread_that_ends_with_events_that_wait_ends_well");
}

#[test]
fn an_app_that_never_ended_ends_well() {
    assert_ends_well_on_a_second_thread("an_app_that_never_ended_ends_well");
}

#[test]
fn handlers_of_an_app_that_never_ended_end_well() {
    assert_ends_well_on_a_second_thread("handlers_of_an_app_that_never_ended_end_well");
}

#[test]
fn a_storyboard_that_still_runs_ends_well() {
    assert_ends_well_on_a_second_thread("a_storyboard_that_still_runs_ends_well");
}

#[test]
fn a_table_with_the_last_reference_ends_well() {
    assert_ends_well_on_a_second_thread("a_table_with_the_last_reference_ends_well");
}

#[test]
fn an_image_of_an_app_that_never_ended_ends_well() {
    assert_ends_well_on_a_second_thread("an_image_of_an_app_that_never_ended_ends_well");
}

#[test]
fn an_image_that_goes_after_its_table_ends_well() {
    assert_ends_well_on_a_second_thread("an_image_that_goes_after_its_table_ends_well");
}

#[test]
fn an_image_that_goes_after_the_timers_ends_well() {
    assert_ends_well_on_a_second_thread("an_image_that_goes_after_the_timers_ends_well");
}

#[test]
fn an_image_that_still_loads_ends_well() {
    assert_ends_well_on_a_second_thread("an_image_that_still_loads_ends_well");
}

#[test]
fn a_button_with_a_command_that_the_app_keeps_ends_well() {
    assert_ends_well_on_a_second_thread("a_button_with_a_command_that_the_app_keeps_ends_well");
}

#[test]
fn elements_of_every_class_that_the_app_keeps_end_well() {
    assert_ends_well_on_a_second_thread("elements_of_every_class_that_the_app_keeps_end_well");
}

#[test]
fn a_provider_with_a_pending_transition_ends_well() {
    assert_ends_well_on_a_second_thread("a_provider_with_a_pending_transition_ends_well");
}

#[test]
fn a_root_that_the_app_keeps_ends_well() {
    assert_ends_well_on_a_second_thread("a_root_that_the_app_keeps_ends_well");
}

#[test]
fn a_focused_root_that_the_app_keeps_ends_well() {
    assert_ends_well_on_a_second_thread("a_focused_root_that_the_app_keeps_ends_well");
}

#[test]
fn a_root_with_a_release_that_the_app_keeps_ends_well() {
    assert_ends_well_on_a_second_thread("a_root_with_a_release_that_the_app_keeps_ends_well");
}

#[test]
fn a_xaml_root_that_outlives_its_content_root_ends_well() {
    assert_ends_well_on_a_second_thread("a_xaml_root_that_outlives_its_content_root_ends_well");
}

/// A process that aborts ends at once, without a window that waits for a click.
fn no_dialog() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn SetErrorMode(mode: u32) -> u32;
        }
        // SAFETY: SEM_FAILCRITICALERRORS and SEM_NOGPFAULTERRORBOX, for this process only.
        unsafe { SetErrorMode(0x0001 | 0x0002) };
    }
}

/// What code of the app keeps for its thread. It is gone after its destructor ran.
struct OfTheApp;

impl Drop for OfTheApp {
    fn drop(&mut self) {}
}

thread_local! {
    static OF_THE_APP: OfTheApp = const { OfTheApp };
}

extern "C" fn release(_: *mut c_void) {
    OF_THE_APP.with(|_| ());
}

fn with_events_that_wait(first: bool) {
    if first {
        OF_THE_APP.with(|_| ());
    }
    let _queue = queue();
    let element = Canvas::create();
    UIElement::add_handler(
        &element,
        FrameworkElement::UNLOADED,
        on_event,
        std::ptr::null_mut(),
        Some(release),
        false,
    );
    // Only the event that waits still has the element.
    drop(root_with(&element));
    drop(element);
    OF_THE_APP.with(|_| ());
}

struct Source;

impl BindableObject for Source {
    fn get(&self, _name: &str) -> Result<Option<Value>, SourceError> {
        Ok(Some(Value::Str("Bound".into())))
    }

    fn set(&self, _name: &str, _value: Value) -> Result<(), SourceError> {
        log("written");
        Ok(())
    }

    fn subscribe(&self, _name: &str, _callback: PropertyChangeFn, _ctx: *mut c_void) -> u64 {
        0
    }

    fn unsubscribe(&self, _name: &str, _token: u64) {}
}

thread_local! {
    /// How often a function of the class of the app was called.
    static CALLS: Cell<u32> = const { Cell::new(0) };
}

fn children_of_the_app(object: &DependencyObject, visit: &mut dyn FnMut(&Element)) {
    CALLS.set(CALLS.get() + 1);
    if let Some(children) = ContentControl::class_vtable().for_each_child {
        children(object, visit);
    }
}

/// A ContentControl of a class that is registered at run time and answers for its children itself.
fn control_of_the_app(content: &Element) -> Element {
    let base = ContentControl::class_vtable();
    let class = register_type("App.Ends.Control", TypeIndex(TYPE_CONTENTCONTROL)).expect("a new type");
    register_foreign_vtable(Box::leak(Box::new(ClassVTable {
        type_index: class,
        base: Some(base),
        validate_set: base.validate_set,
        on_property_changed: base.on_property_changed,
        for_each_child: Some(children_of_the_app),
        drain_class_data: base.drain_class_data,
        ..ClassVTable::EMPTY
    })));
    let control = activate_type(class).expect("the control");
    ContentControl::set_content(&control, Value::Object(content.clone())).expect("Content");
    control
}

/// The page of an app and its popup: a bound TextBlock, a popup with a child and a class of the app
/// with content.
fn page_of_the_app() -> (Element, Element) {
    let panel = StackPanel::create();
    let text = TextBlock::create();
    set_binding(&text, PropertyIndex(PROP_TEXTBLOCK_TEXT), &Binding::with_path("Item"));
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&Border::create())).expect("Child");
    for child in [&text, &control_of_the_app(&Border::create()), &popup] {
        support::append_child(&panel, child);
    }
    let page = Page::create();
    page.set_value(
        PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
        Value::Object(ExternalObjectReference::wrap(Rc::new(Source))),
    )
    .expect("DataContext");
    page.set_value(PropertyIndex(PROP_USERCONTROL_CONTENT), Value::Object(panel)).expect("Content");
    (page, popup)
}

fn with_an_app_that_never_ended(first: bool) {
    if first {
        // The list of the classes of the app is then made before the window of the app.
        register_type("App.Ends.First", TypeIndex(TYPE_CONTENTCONTROL)).expect("a new type");
    }
    let (page, popup) = page_of_the_app();
    let (queue, root) = start_app(&page);
    Popup::set_is_open(&popup, true).expect("IsOpen");
    update_layout(&root).expect("layout");
    pump(&queue);
    assert!(is_live(&page));
}

/// Starts an app that shows `page`. Only the window holds the root after the test.
fn start_app(page: &Element) -> (DispatcherQueue, Rc<ContentRoot>) {
    support::install_committed_fonts();
    install_window_factory();
    let queue = queue();
    Application::start(|| Application::create_subclass(Application::class_vtable())).expect("start");
    let window = Application::window().expect("the window");
    let root = Rc::new(ContentRoot::new());
    root.set_size(SizeF { width: 400.0, height: 400.0 });
    Window::bind_content_root(&window, Rc::clone(&root)).expect("the root of the window");
    Window::set_content(&window, Some(page.clone())).expect("Content");
    update_layout(&root).expect("layout");
    pump(&queue);
    (queue, root)
}

extern "C" fn on_root_changed(_: *mut c_void, _: &XamlRoot, _: &XamlRootChangedEventArgs) {}

/// Handlers with a release function of the app: on an element, on the window and on the root.
fn with_handlers_to_release(first: bool) {
    if first {
        OF_THE_APP.with(|_| ());
    }
    let page = Canvas::create();
    let nobody = std::ptr::null_mut();
    UIElement::add_handler(&page, FrameworkElement::UNLOADED, on_event, nobody, Some(release), false);
    let (_queue, root) = start_app(&page);
    Window::add_closed_handler(&Application::window().expect("the window"), on_event, nobody, Some(release));
    root.xaml_root().add_changed_handler(on_root_changed, nobody, Some(release));
    OF_THE_APP.with(|_| ());
}

/// Only the time manager still has the storyboard.
fn with_a_storyboard_that_runs(first: bool) {
    if first {
        OF_THE_APP.with(|_| ());
    }
    let page = Canvas::create();
    let _app = start_app(&page);
    let animation = DoubleAnimation::create();
    Storyboard::set_target(&animation, &page).expect("target");
    Storyboard::set_target_property(&animation, "Opacity").expect("target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("child");
    uno_anim::register_completed_callback(&storyboard, on_event, std::ptr::null_mut(), Some(release));
    Storyboard::begin(&storyboard).expect("begin");
    OF_THE_APP.with(|_| ());
}

/// A list that is gone, whose selected item is still in the table of the selections.
fn with_a_table_that_holds_an_item(first: bool) {
    if first {
        OF_THE_APP.with(|_| ());
    }
    let _app = start_app(&Canvas::create());
    let item = Border::create();
    UIElement::add_handler(&item, FrameworkElement::UNLOADED, on_event, std::ptr::null_mut(), Some(release), false);
    let list = ListView::create();
    ItemCollection::append(&ItemsControl::items(&list), Value::Object(item.clone()));
    Selector::set_selected_index(&list, 0).expect("SelectedIndex");
    let (gone, kept) = (list.downgrade(), item.downgrade());
    drop((list, item));
    assert!(gone.upgrade().is_none() && kept.upgrade().is_some(), "only the table has the item");
    OF_THE_APP.with(|_| ());
}

/// Answers each request with the file of the test package.
extern "C" fn load_asset(_: *mut c_void, request: u64, _: *const u8, _: usize) {
    let path = uno_imaging::request_path(request).expect("path");
    let bytes = std::fs::read(support::repo_root().join("tests/assets/package").join(path.as_str()));
    uno_imaging::complete_load(request, bytes.map(Into::into).map_err(|_| uno_imaging::LoadError::NotFound));
}

/// An image file whose decoded data is not in the cache, so it waits when nothing shows it any more.
fn image_source() -> Element {
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    uno_imaging::install_image_decoder(factory.create_image_decoder());
    uno_imaging::install_asset_loader(uno_imaging::AssetLoader::new(std::ptr::null_mut(), load_asset));
    image_of_the_package()
}

fn image_of_the_package() -> Element {
    const IGNORE_IMAGE_CACHE: i64 = 8;
    let source = BitmapImage::create();
    source.set_value(PropertyIndex(PROP_BITMAPIMAGE_CREATEOPTIONS), Value::Enum(IGNORE_IMAGE_CACHE)).expect("options");
    BitmapImage::set_uri_source_from_string(&source, Some("ms-appx:///Assets/square100.png"));
    source
}

/// The table of the images that wait is made before the app or after it.
fn with_an_image(first: bool) {
    if first {
        pending_image_releases::pending_bytes();
    }
    let source = image_source();
    let image = Image::create();
    image.set_value(PropertyIndex(PROP_IMAGE_SOURCE), Value::Object(source.clone())).expect("Source");
    let _app = start_app(&image);
    assert!(BitmapImage::is_opened(&source));
    pending_image_releases::pending_bytes();
}

extern "C" fn ignore_data(_: *mut c_void, _: &DependencyObject, _: &ImageData) {}

thread_local! {
    /// An image that the app has in a thread-local of its own.
    static SHOWN: RefCell<Option<(Subscription, Element)>> = const { RefCell::new(None) };
}

fn show_an_image_of_the_app() {
    let source = image_source();
    let shown = subscribe(&source, ignore_data, std::ptr::null_mut(), None, None, true);
    assert!(BitmapImage::is_opened(&source));
    SHOWN.set(Some((shown, source)));
}

/// The same with an image that the app has in a thread-local of its own.
fn with_an_image_of_the_app(first: bool) {
    if first {
        pending_image_releases::pending_bytes();
    }
    let _queue = queue();
    show_an_image_of_the_app();
    pending_image_releases::pending_bytes();
}

/// The image goes when the table of the timers is gone and the one of the images that wait is not.
fn with_an_image_and_no_timers(first: bool) {
    let waits = || _ = pending_image_releases::pending_bytes();
    let shown = || SHOWN.with(|_| ());
    let timers = || drop(DispatcherTimer::new());
    if first {
        waits();
        shown();
        timers();
    } else {
        timers();
        shown();
        waits();
    }
    let _queue = queue();
    show_an_image_of_the_app();
}

extern "C" fn never_load(_: *mut c_void, _: u64, _: *const u8, _: usize) {}

extern "C" fn on_image_opened(_: *mut c_void, _: &DependencyObject) {}

/// Only the request that nobody has answered still has the image.
fn with_an_image_that_loads(first: bool) {
    if first {
        OF_THE_APP.with(|_| ());
    }
    uno_imaging::install_asset_loader(uno_imaging::AssetLoader::new(std::ptr::null_mut(), never_load));
    let source = image_of_the_package();
    BitmapImage::add_image_opened_handler(&source, on_image_opened, std::ptr::null_mut(), Some(release));
    let _shown = subscribe(&source, ignore_data, std::ptr::null_mut(), None, None, true);
    assert!(!BitmapImage::is_opened(&source));
    let kept = source.downgrade();
    drop(source);
    assert!(kept.upgrade().is_some(), "the request has the image");
    OF_THE_APP.with(|_| ());
}

thread_local! {
    /// Elements that the app has in a thread-local of its own.
    static KEPT: RefCell<Vec<Element>> = const { RefCell::new(Vec::new()) };
    /// A root that the app has in a thread-local of its own, with the queue.
    static KEPT_ROOT: RefCell<Option<(Rc<ContentRoot>, DispatcherQueue)>> = const { RefCell::new(None) };
}

fn can_execute(_: &Element, _: &Value) -> bool {
    true
}

fn execute(_: &Element, _: &Value) {}

static COMMAND_FNS: ICommandFns = ICommandFns { can_execute, execute };
static COMMAND_VTABLE: ClassVTable =
    ClassVTable { type_index: TypeIndex(TYPE_XAMLUICOMMAND), overrides: Some(&COMMAND_FNS), ..ClassVTable::EMPTY };

/// Buttons and menu items with a command, which the app keeps after the end of its window.
fn with_a_button_of_the_app(first: bool) {
    if first {
        KEPT.with(|_| ());
    }
    let command = DependencyObject::new(&COMMAND_VTABLE);
    for (class, property) in
        [(TYPE_BUTTON, PROP_BUTTONBASE_COMMAND), (TYPE_MENUFLYOUTITEM, PROP_MENUFLYOUTITEM_COMMAND)]
    {
        let button = activate_type(TypeIndex(class)).expect("the button");
        button.set_value(PropertyIndex(property), Value::Object(command.clone())).expect("Command");
        KEPT.with_borrow_mut(|kept| kept.push(button));
    }
    KEPT.with_borrow_mut(|kept| kept.push(command));
}

/// One object of every class, which the app keeps. The elements were on a page with a layout, so
/// the tables of the framework know them.
fn with_elements_of_every_class(first: bool) {
    if first {
        KEPT.with(|_| ());
    }
    let panel = StackPanel::create();
    let (queue, root) = start_app(&panel);
    for index in 0..uno_meta::tables::TYPES.len() as u32 {
        let Ok(object) = activate_type(TypeIndex(index)) else { continue };
        if is_assignable_from(TypeIndex(TYPE_UIELEMENT), TypeIndex(index)) {
            support::append_child(&panel, &object);
            update_layout(&root).expect("layout");
        }
        KEPT.with_borrow_mut(|kept| kept.push(object));
    }
    pump(&queue);
    assert!(KEPT.with_borrow(Vec::len) > 150, "the classes of the framework");
}

/// Keep the provider past the first Rendering subscription, without pumping a frame.
fn with_a_pending_transition(first: bool) {
    if first {
        KEPT.with(|_| ());
    }
    let provider = ItemCollectionTransitionProvider::create();
    let transition = ItemCollectionTransition::create(
        &provider,
        &Border::create(),
        TRANSITION_OPERATION_ADD,
        TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD,
    );
    ItemCollectionTransitionProvider::queue_transition(&provider, &transition);
    assert!(uno_element::composition_target::has_rendering_handlers());
    KEPT.with_borrow_mut(|kept| kept.push(provider));
}

/// The queue and root registry outlive the app's slot. Leave can lose other tables first.
fn with_a_root_of_the_app(first: bool) {
    let queue = queue();
    let root = Rc::new(ContentRoot::new());
    root.set_root_visual(Some(Canvas::create())).expect("a page");
    if first {
        KEPT_ROOT.with(|_| ());
    }
    root.set_size(SizeF { width: 400.0, height: 400.0 });
    let (page, popup) = page_of_the_app();
    root.set_root_visual(Some(page)).expect("the page");
    Popup::set_is_open(&popup, true).expect("IsOpen");
    update_layout(&root).expect("layout");
    pump(&queue);
    KEPT_ROOT.set(Some((root, queue)));
}

#[test]
fn a_root_without_a_queue_still_releases_its_changed_handlers() {
    thread_local! {
        static RELEASES: Cell<u32> = const { Cell::new(0) };
    }
    extern "C" fn released(_: *mut c_void) {
        RELEASES.set(RELEASES.get() + 1);
    }
    let queue = queue();
    let root = root_with(&Canvas::create());
    let handle = root.xaml_root();
    handle.add_changed_handler(on_root_changed, std::ptr::null_mut(), Some(released));
    drop(queue);
    drop(root);
    assert_eq!(RELEASES.get(), 0);
    drop(handle);
    assert_eq!(RELEASES.get(), 1);
}

/// The ordinary leave tables can still be there when the first focus tables have gone.
fn with_a_focused_root(first: bool) {
    let queue = queue();
    let root = Rc::new(root_with(&Canvas::create()));
    root.set_root_visual(None).expect("ordinary leave");
    let button = Button::create();
    root.set_root_visual(Some(button.clone())).expect("button");
    if first {
        KEPT_ROOT.with(|_| ());
    }
    assert!(UIElement::focus(&button, FocusState::Keyboard));
    pump(&queue);
    KEPT_ROOT.set(Some((root, queue)));
}

/// Releasing XamlRoot.Changed can call back into a destroyed thread-local of the app.
fn with_a_root_with_a_release(first: bool) {
    if first {
        KEPT_ROOT.with(|_| ());
    }
    let queue = queue();
    let page = Canvas::create();
    UIElement::add_handler(&page, FrameworkElement::LOADED, on_event, std::ptr::null_mut(), Some(release), false);
    let root = Rc::new(root_with(&page));
    root.xaml_root().add_changed_handler(on_root_changed, std::ptr::null_mut(), Some(release));
    OF_THE_APP.with(|_| ());
    KEPT_ROOT.set(Some((root, queue)));
}

/// The XamlRoot alone can keep the handler list alive after an ordinary close.
fn with_a_xaml_root(first: bool) {
    thread_local! {
        static HANDLE: RefCell<Option<XamlRoot>> = const { RefCell::new(None) };
    }
    if first {
        HANDLE.with(|_| ());
    }
    let _queue = queue();
    let root = root_with(&Canvas::create());
    let handle = root.xaml_root();
    handle.add_changed_handler(on_root_changed, std::ptr::null_mut(), Some(release));
    drop(root);
    OF_THE_APP.with(|_| ());
    HANDLE.set(Some(handle));
}

// What the app has put into an object that the thread keeps, also after a good end of the app.

/// Runs `fill` on a thread that then ends, with an element that only `fill` can keep. Says how often
/// the release function of the element ran: a thread-local of the app could be gone by then.
fn releases_at_the_end(fill: fn(Element)) -> u32 {
    extern "C" fn count(released: *mut c_void) {
        // SAFETY: the counter below, which is leaked.
        unsafe { &*released.cast::<AtomicU32>() }.fetch_add(1, Ordering::Relaxed);
    }
    let released: &AtomicU32 = Box::leak(Box::new(AtomicU32::new(0)));
    let run = move || {
        let element = Border::create();
        let ctx = std::ptr::from_ref(released).cast_mut().cast();
        UIElement::add_handler(&element, FrameworkElement::UNLOADED, on_event, ctx, Some(count), false);
        fill(element);
        assert_eq!(released.load(Ordering::Relaxed), 0, "the thread keeps the element");
    };
    std::thread::spawn(run).join().expect("the thread ends");
    released.load(Ordering::Relaxed)
}

/// Gives `object` the element as the value of an attached property of the app.
fn hang_on(object: &Element, element: Element) {
    let owner = TypeIndex(TYPE_BORDER);
    let flags = PROP_FLAG_ATTACHED;
    let kept = DependencyProperty::register(owner, "Kept", VALUE_KIND_OBJECT, PropertyMetadata::default(), flags);
    object.set_value(kept.expect("a property"), Value::Object(element)).expect("Kept");
}

#[test]
fn a_thread_that_ends_keeps_the_default_styles() {
    let library = |element| {
        let dictionary = ResourceDictionary::create();
        ResourceDictionary::insert(&dictionary, ResourceKey::string("Kept"), Value::Object(element));
        assert!(uno_styling::register_library_generic("App.Ends", &dictionary));
    };
    let framework = |element| {
        let dictionary = uno_styling::default_styles::framework_generic();
        ResourceDictionary::insert(&dictionary, ResourceKey::string("Kept"), Value::Object(element));
    };
    assert_eq!([library, framework].map(releases_at_the_end), [0, 0], "of a library and of the framework");
}

#[test]
fn a_thread_that_ends_keeps_the_default_of_a_property() {
    let fill = |element| {
        let metadata = PropertyMetadata { default: Value::Object(element), ..PropertyMetadata::default() };
        DependencyProperty::register(TypeIndex(TYPE_BORDER), "Default", VALUE_KIND_OBJECT, metadata, 0).expect("a property");
    };
    assert_eq!(releases_at_the_end(fill), 0);
}

#[test]
fn a_thread_that_ends_keeps_the_system_brushes() {
    let fill = |element| {
        let key = ResourceKey::string("SystemControlTransparentBrush");
        let brush = uno_styling::lookup(&Border::create(), &key, Theme::Light, false);
        let Some(Value::Object(brush)) = brush else { panic!("{brush:?}") };
        hang_on(&brush, element);
    };
    assert_eq!(releases_at_the_end(fill), 0);
}

#[test]
fn a_thread_that_ends_keeps_the_symbol_font() {
    let fill = |element| {
        let family = FontIcon::create().get_value(PropertyIndex(PROP_FONTICON_FONTFAMILY));
        let Value::Object(family) = family else { panic!("{family:?}") };
        hang_on(&family, element);
    };
    assert_eq!(releases_at_the_end(fill), 0);
}

#[test]
fn a_thread_that_ends_keeps_a_frozen_foreground() {
    let fill = |element| {
        let brush = SolidColorBrush::create();
        hang_on(&brush, element);
        uno_props::text_formatting::freeze_foreground(&Border::create(), Value::Object(brush));
    };
    assert_eq!(releases_at_the_end(fill), 0);
}

#[cfg(feature = "sample-edit")]
#[test]
fn a_thread_that_ends_keeps_the_sample_edits() {
    let fill = |element| hang_on(&uno_element::SampleEdit::new().element(), element);
    assert_eq!(releases_at_the_end(fill), 0);
}

/// What an app or its host installs for the thread, with something of the app in it.
struct Installed(#[allow(dead_code)] Element);

impl SystemSettingsProvider for Installed {
    fn base_theme(&self) -> Theme {
        Theme::Light
    }
    fn high_contrast(&self) -> bool {
        false
    }
    fn accent_color(&self) -> Color {
        Color::default()
    }
}

impl ImageEncoderDecoder for Installed {
    fn decode(&self, _: &[u8]) -> Result<ImageFrames, GfxError> {
        Err(GfxError::Decode)
    }
    fn decode_header(&self, _: &[u8]) -> Result<(u32, u32, u32), GfxError> {
        Err(GfxError::Decode)
    }
    fn encode_png(&self, _: &dyn uno_gfx::Image) -> Result<Vec<u8>, GfxError> {
        Err(GfxError::PngEncode)
    }
}

impl FontProvider for Installed {
    fn create_face(
        &self,
        _: Arc<[u8]>,
        _: Option<&str>,
        _: FontWeight,
        _: FontStretch,
        _: FontStyle,
    ) -> Option<Arc<dyn FontFace>> {
        None
    }
    fn create_font(
        &self,
        _: Arc<[u8]>,
        _: Option<&str>,
        _: FontWeight,
        _: FontStretch,
        _: FontStyle,
        _: f32,
    ) -> Option<Arc<dyn Font>> {
        None
    }
}

#[test]
#[allow(clippy::arc_with_non_send_sync)] // the functions take an `Arc`, and it stays on its thread
fn a_thread_that_ends_keeps_what_was_installed() {
    let settings = |element| uno_styling::install_system_settings(Arc::new(Installed(element)));
    let decoder = |element| uno_imaging::install_image_decoder(Box::new(Installed(element)));
    let fonts = |element| uno_text::install_font_provider(Arc::new(Installed(element)));
    assert_eq!([settings, decoder, fonts].map(releases_at_the_end), [0, 0, 0], "settings, decoder and fonts");
}

// ---- A root without a queue ---------------------------------------------------------------------

#[test]
fn content_can_be_taken_out_without_a_queue() {
    let old = queue();
    let element = logged(Canvas::create(), "content");
    let root = root_with(&element);
    update_layout(&root).expect("layout");
    pump(&old);
    assert_eq!(take_log(), ["content loaded"]);
    drop(old);

    assert_eq!(root.set_root_visual(None), Ok(()));
    assert!(!is_live(&element));
    assert!(root.root_visual().is_none());
    assert_eq!(root.set_root_visual(None), Ok(()), "an empty root");
    assert!(take_log().is_empty(), "Unloaded waits for a queue");

    let new = queue();
    let next = root_with(&element);
    update_layout(&next).expect("layout");
    pump(&new);
    assert_eq!(take_log(), ["content unloaded", "content loaded"]);
}

thread_local! {
    /// The elements that entered a live tree.
    static ENTERED: RefCell<Vec<Element>> = const { RefCell::new(Vec::new()) };
}

fn collect(element: &DependencyObject, entering: bool) {
    if entering {
        let element = Weak::from_ref(element).upgrade().expect("the element");
        ENTERED.with_borrow_mut(|entered| entered.push(element));
    }
}

fn button_template(_: &mut TemplateContext) -> Element {
    let root = StackPanel::create();
    support::append_child(&root, &logged(ContentPresenter::create(), "part"));
    root
}

#[test]
fn an_element_of_a_dropped_root_enters_another_root() {
    let old = queue();
    support::install_committed_fonts();
    let button = Button::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_BUTTON), TemplateFactory::new(button_template));
    Control::set_template(&button, Some(&template)).expect("Template");
    ContentControl::set_content(&button, Value::Object(Border::create())).expect("Content");
    let content_control = ContentControl::create();
    ContentControl::set_content(&content_control, Value::Object(Border::create())).expect("Content");
    let (popup, popup_child) = (Popup::create(), Border::create());
    Popup::set_child(&popup, Some(&popup_child)).expect("Child");
    let of_the_app = control_of_the_app(&Border::create());
    let page = StackPanel::create();
    for child in [&button, &content_control, &popup, &of_the_app] {
        support::append_child(&page, child);
    }
    set_live_tree_observer(Some(collect));
    let root = root_with(&page);
    Popup::set_is_open(&popup, true).expect("IsOpen");
    // This one has no parent, so only the root knows it.
    let (alone, alone_child) = (Popup::create(), Border::create());
    Popup::set_child(&alone, Some(&alone_child)).expect("Child");
    Popup::set_is_open(&alone, true).expect("IsOpen");
    update_layout(&root).expect("layout");
    pump(&old);
    set_live_tree_observer(None);
    let entered = ENTERED.take();
    assert!(entered.len() >= 12, "{} elements", entered.len());
    assert_eq!(take_log(), ["part loaded"]);

    // The wrong order.
    drop(old);
    drop(root);
    for element in &entered {
        assert!(!is_live(element), "an element of type {:?} is live", element.type_index());
    }

    let new = queue();
    let root = root_with(&page);
    update_layout(&root).expect("layout");
    pump(&new);
    assert_eq!(take_log(), ["part loaded"]);
    for popup in [&popup, &alone] {
        Popup::set_is_open(popup, false).expect("IsOpen");
        Popup::set_is_open(popup, true).expect("IsOpen");
    }
    for element in &entered {
        assert!(is_live(element), "an element of type {:?} is not live", element.type_index());
    }
}

const PRESSED: u32 = UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY | UNO_INPUT_FLAG_LEFT_BUTTON;

extern "C" fn capture(_: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let pointer = args.payload::<PointerRoutedEventArgs>().expect("payload").pointer();
    let sender = Weak::from_ref(sender).upgrade().expect("sender");
    assert!(UIElement::capture_pointer(&sender, &pointer));
    log("captured");
}

extern "C" fn on_is_open(_: *mut c_void, _: *const DependencyObject, _: *const PropertyChange) {
    log("IsOpen");
}

#[test]
fn the_silent_walk_runs_no_code_of_the_app() {
    let old = queue();
    support::install_committed_fonts();
    let captured = Border::create();
    captured.set_value(PropertyIndex(PROP_BORDER_BACKGROUND), Value::Object(SolidColorBrush::create())).expect("Background");
    support::set_f64(&captured, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    UIElement::add_handler(&captured, EventIndex(EVENT_UIELEMENT_POINTERPRESSED), capture, std::ptr::null_mut(), None, false);
    log_event(&captured, EventIndex(EVENT_UIELEMENT_POINTERCAPTURELOST), "capture lost");
    let edited = logged(TextBox::create(), "text box");
    log_event(&edited, EventIndex(EVENT_UIELEMENT_LOSTFOCUS), "focus lost");
    let binding = Binding::with_path("Item");
    Binding::set_mode(&binding, BindingMode::TwoWay).expect("Mode");
    Binding::set_source(&binding, Value::Object(ExternalObjectReference::wrap(Rc::new(Source)))).expect("Source");
    set_binding(&edited, PropertyIndex(PROP_TEXTBOX_TEXT), &binding);
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&logged(Border::create(), "popup child"))).expect("Child");
    log_event(&popup, EventIndex(EVENT_POPUP_CLOSED), "popup closed");
    popup.register_property_changed_callback(PropertyIndex(PROP_POPUP_ISOPEN), on_is_open, std::ptr::null_mut());
    let of_the_app = control_of_the_app(&logged(Border::create(), "content of the app"));
    let page = logged(StackPanel::create(), "page");
    for child in [&captured, &edited, &popup, &of_the_app] {
        support::append_child(&page, child);
    }
    let root = root_with(&page);
    Popup::set_is_open(&popup, true).expect("IsOpen");
    update_layout(&root).expect("layout");
    pump(&old);

    let press = support::pointer_event(InputKind::PointerDown, 1, PointerDeviceKind::Mouse, 10.0, 10.0, 1).with_flags(PRESSED);
    window_input(&root, &press).expect("input");
    assert!(UIElement::focus(&edited, FocusState::Keyboard));
    pump(&old);
    window_input(&root, &InputEvent::new(InputKind::Character, 1).with_text("x")).expect("input");
    assert!(CALLS.get() > 0, "the class is asked in the usual walks");
    let entries = take_log();
    assert!(entries.iter().any(|entry| entry == "captured"), "{entries:?}");
    assert!(!entries.iter().any(|entry| entry == "written"), "the edit is pending: {entries:?}");
    // One more that still waits for its Loaded.
    let late = logged(Canvas::create(), "late");
    support::append_child(&page, &late);

    CALLS.set(0);
    drop(old);
    drop(root);
    assert_eq!(take_log(), [""; 0]);
    assert_eq!(CALLS.get(), 0, "calls of the class of the app");
    for element in [&page, &captured, &edited, &popup, &of_the_app, &late] {
        assert!(!is_live(element));
    }

    // Nothing of it comes later either.
    let new = queue();
    let root = root_with(&logged(Canvas::create(), "next"));
    update_layout(&root).expect("layout");
    pump(&new);
    assert_eq!(take_log(), ["next loaded"]);
    assert_eq!(CALLS.get(), 0, "calls of the class of the app");
}

/// `TestRoot` lets its content go while its queue is there, and the queue takes the work item for
/// Unloaded with it.
#[test]
fn a_second_test_root_gets_its_loaded_events_in_time() {
    for events in [["one loaded"].as_slice(), &["one unloaded", "two loaded"]] {
        let root = support::TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
        root.set_content(&logged(Canvas::create(), if events.len() == 1 { "one" } else { "two" }));
        root.layout().expect("layout");
        root.pump();
        assert_eq!(take_log(), events);
    }
}
