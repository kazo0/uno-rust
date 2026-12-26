//! Loaded after layout on the headless host's run loop (D-22): the frame lays out, raises Loaded
//! and lays out again, before it renders.
//!
//! Expectations come from the pinned WinUI C++ (winui@14364e6c):
//! - `CCoreServices::NWDrawTree` runs `UpdateLayout`, then `RaiseLoadedEvent`, then `UpdateLayout`
//!   again (src/dxaml/xcp/core/dll/xcpcore.cpp:6121, 6166-6177).
//! - `CEventManager::RaiseLoadedEvent` re-reads the list length, so an element that a handler adds
//!   is raised in the same pass (src/dxaml/xcp/core/dll/eventmgr.cpp:797-811).

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    Border, ContentControl, Control, ControlTemplate, EventIndex, FrameworkElement, Grid, Panel,
    RoutedEventArgs, TemplateContext, TemplateFactory, UIElement, UIElementCollection,
};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_ACTUALWIDTH, PROP_FRAMEWORKELEMENT_WIDTH, PROP_UIELEMENT_VISIBILITY,
    TYPE_CONTENTCONTROL,
};
use uno_props::{DependencyObject, Value};

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn log(entry: impl Into<String>) {
    LOG.with(|log| log.borrow_mut().push(entry.into()));
}

fn take_log() -> Vec<String> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

type Handler = Box<dyn Fn(&DependencyObject)>;

extern "C" fn call(ctx: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    // SAFETY: ctx is the `Box<Handler>` made by `on`; it lives until `release` runs.
    let handler = unsafe { &*(ctx as *const Handler) };
    handler(sender);
}

extern "C" fn release(ctx: *mut c_void) {
    // SAFETY: ctx came from `Box::into_raw` in `on`, and release runs once.
    drop(unsafe { Box::from_raw(ctx as *mut Handler) });
}

fn on(element: &Strong<DependencyObject>, event: EventIndex, handler: impl Fn(&DependencyObject) + 'static) {
    let ctx = Box::into_raw(Box::new(Box::new(handler) as Handler)) as *mut c_void;
    UIElement::add_handler(element, event, call, ctx, Some(release), false);
}

/// Logs `<name> Loading` and `<name> Loaded`.
fn log_both(element: &Strong<DependencyObject>, name: &'static str) {
    on(element, FrameworkElement::LOADING, move |_| log(format!("{name} Loading")));
    on(element, FrameworkElement::LOADED, move |_| log(format!("{name} Loaded")));
}

fn append(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append");
}

fn actual_width(element: &DependencyObject) -> f64 {
    match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_ACTUALWIDTH)) {
        Value::F64(width) => width,
        other => panic!("ActualWidth is {other:?}"),
    }
}

fn host() -> HeadlessHost {
    HeadlessHost::new(200.0, 100.0, 1.0).expect("headless host")
}

#[test]
fn content_set_before_the_first_frame_gets_loading_then_loaded() {
    let mut host = host();
    let sut = Border::create();
    log_both(&sut, "sut");
    host.set_content(sut).expect("content");
    host.run_until_idle().expect("idle");
    assert_eq!(take_log(), ["sut Loading", "sut Loaded"]);
}

#[test]
fn a_child_added_between_frames_gets_loading_then_loaded() {
    let mut host = host();
    let panel = Grid::create();
    host.set_content(panel.clone()).expect("content");
    host.run_until_idle().expect("idle");

    let sut = Border::create();
    log_both(&sut, "sut");
    append(&panel, &sut);
    host.run_until_idle().expect("idle");
    assert_eq!(take_log(), ["sut Loading", "sut Loaded"]);
}

fn border_root(_: &mut TemplateContext) -> Strong<DependencyObject> {
    Border::create()
}

/// xcpcore.cpp:6166: "We want to do this after layout - so any templates will have been applied."
#[test]
fn a_loaded_handler_sees_the_size_and_the_template() {
    let mut host = host();
    let sut = ContentControl::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_CONTENTCONTROL),
        TemplateFactory::new(border_root),
    );
    Control::set_template(&sut, Some(&template)).expect("Template");
    on(&sut, FrameworkElement::LOADED, |sender| {
        log(format!("width {}, template {}", actual_width(sender), Control::template_root(sender).is_some()));
    });
    host.set_content(sut).expect("content");
    host.run_until_idle().expect("idle");
    assert_eq!(take_log(), ["width 200, template true"]);
}

/// xcpcore.cpp:6168-6175: Loaded runs before rendering, and layout runs again after it.
#[test]
fn a_size_set_by_a_loaded_handler_is_laid_out_in_the_same_frame() {
    let mut host = host();
    let panel = Grid::create();
    let sut = Border::create();
    append(&panel, &sut);
    on(&sut, FrameworkElement::LOADED, |sender| {
        log(format!("was {}", actual_width(sender)));
        sender
            .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(40.0))
            .expect("Width");
    });
    host.set_content(panel).expect("content");
    host.pump_frames(1).expect("frame");
    assert_eq!(take_log(), ["was 200"]);
    assert_eq!(UIElement::render_size(&sut).width, 40.0);
}

/// eventmgr.cpp:797-811: the pass re-reads the list length, so the child is raised in it, before
/// the layout pass that raises its Loading. The order is WinUI's own.
#[test]
fn a_child_added_by_a_loaded_handler_gets_loaded_in_the_same_pass_then_loading() {
    let mut host = host();
    let panel = Grid::create();
    let child = Border::create();
    log_both(&child, "child");
    log_both(&panel, "panel");
    let target = panel.clone();
    on(&panel, FrameworkElement::LOADED, move |_| append(&target, &child));
    host.set_content(panel.clone()).expect("content");
    host.pump_frames(1).expect("frame");
    let expected = ["panel Loading", "panel Loaded", "child Loaded", "child Loading"];
    assert_eq!(take_log(), expected);
    host.run_until_idle().expect("idle");
    assert!(take_log().is_empty(), "each once");
}

/// src/dxaml/xcp/core/core/elements/uielement.cpp:4065-4078: a collapsed element does not reach
/// `MeasureCore`, so its Loading waits. The Loaded list does not look at Visibility.
#[test]
fn a_collapsed_element_gets_loaded_on_the_first_frame_and_loading_when_shown() {
    let mut host = host();
    let panel = Grid::create();
    let sut = Border::create();
    log_both(&sut, "sut");
    let set_visibility = |value| {
        sut.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(value)).expect("Visibility");
    };
    set_visibility(1);
    append(&panel, &sut);
    host.set_content(panel).expect("content");
    host.pump_frames(1).expect("frame");
    assert_eq!(take_log(), ["sut Loaded"]);

    set_visibility(0);
    host.run_until_idle().expect("idle");
    assert_eq!(take_log(), ["sut Loading"]);
}
