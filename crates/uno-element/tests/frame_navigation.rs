//! Frame navigation tests (APP-02): Frame.Navigate activates a Page subclass through
//! `activation::activate_type`, raises WinUI's events in order, calls the Page navigation
//! overridables, and Frame/Page create no automation peer (CTRL-04, A11Y-01).
//!
//! Written from WinUI `Frame_Partial.cpp` (`NavigateWithTransitionInfoImpl` :335,
//! `NotifyNavigation` :423, `ChangeContent` :594) and `Page_Partial.cpp` (:221-325) first; the
//! Uno `Given_Frame` unit/runtime cases are ported at the end under their mapped names.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::automation::{FrameworkElementAutomationPeer, window_root_children};
use uno_element::{
    EventIndex, Frame, NavigatingCancelEventArgs, NavigationEventArgs, Page,
    PageOverrides, Panel, RoutedEventArgs, UIElement, UserControl, register_foreign_vtable,
};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{
    EVENT_FRAME_NAVIGATED, EVENT_FRAME_NAVIGATING, EVENT_FRAME_NAVIGATIONSTOPPED, TYPE_PAGE,
    TYPE_PANEL,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::SizeF;

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static CANCEL_NEXT: Cell<bool> = const { Cell::new(false) };
}

fn reset() {
    LOG.with(|log| log.borrow_mut().clear());
    CANCEL_NEXT.with(|flag| flag.set(false));
}

fn log(message: impl Into<String>) {
    LOG.with(|log| log.borrow_mut().push(message.into()));
}

fn events() -> Vec<String> {
    LOG.with(|log| log.borrow().clone())
}

extern "C" fn on_navigating(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let payload = args
        .payload::<NavigatingCancelEventArgs>()
        .expect("Navigating carries NavigatingCancelEventArgs");
    log(format!(
        "navigating:{}",
        payload
            .source_page_type
            .map_or("null".to_string(), |ty| ty.0.to_string())
    ));
    let cancel = CANCEL_NEXT.with(Cell::get);
    if cancel {
        args.payload_mut::<NavigatingCancelEventArgs>()
            .expect("payload")
            .cancel = true;
    }
}

extern "C" fn on_navigated(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let payload = args
        .payload::<NavigationEventArgs>()
        .expect("Navigated carries NavigationEventArgs");
    log(format!(
        "navigated:{}:{}:{:?}",
        payload
            .source_page_type
            .map_or("null".to_string(), |ty| ty.0.to_string()),
        payload.navigation_mode.as_enum_value(),
        payload.parameter
    ));
}

extern "C" fn on_navigation_stopped(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let payload = args
        .payload::<NavigationEventArgs>()
        .expect("NavigationStopped carries NavigationEventArgs");
    log(format!(
        "stopped:{}:{}",
        payload
            .source_page_type
            .map_or("null".to_string(), |ty| ty.0.to_string()),
        payload.content.is_none()
    ));
}

fn page_on_navigated_to(_page: &Strong<DependencyObject>, args: &NavigationEventArgs) {
    log(format!("page:on_navigated_to:{}", args.navigation_mode.as_enum_value()));
}

fn page_on_navigated_from(_page: &Strong<DependencyObject>, args: &NavigationEventArgs) {
    log(format!("page:on_navigated_from:{}", args.navigation_mode.as_enum_value()));
}

fn page_on_navigating_from(
    _page: &Strong<DependencyObject>,
    args: &mut NavigatingCancelEventArgs,
) {
    log("page:on_navigating_from");
    let _ = args;
}

static RECORDING_OVERRIDES: PageOverrides = PageOverrides {
    on_navigated_to: Some(page_on_navigated_to),
    on_navigating_from: Some(page_on_navigating_from),
    on_navigated_from: Some(page_on_navigated_from),
};

static NO_OVERRIDES: PageOverrides = PageOverrides::NONE;

/// Registers a dynamic Page subclass (a host/foreign type) with the given overrides table.
fn register_page_subclass(name: &str, overrides: &'static PageOverrides) -> TypeIndex {
    let index = register_type(name, TypeIndex(TYPE_PAGE)).expect("register dynamic page type");
    let vtable = Box::leak(Box::new(ClassVTable {
        type_index: index,
        base: Some(Page::class_vtable()),
        overrides: Some(overrides),
        // Hooks are read from the object's own class, not chained: name what Page inherits.
        validate_set: Page::class_vtable().validate_set,
        on_property_changed: Page::class_vtable().on_property_changed,
        for_each_child: Page::class_vtable().for_each_child,
        drain_class_data: Page::class_vtable().drain_class_data,
        ..ClassVTable::EMPTY
    }));
    register_foreign_vtable(vtable);
    index
}

fn page_content(frame: &DependencyObject) -> Strong<DependencyObject> {
    match Frame::content(frame) {
        Value::Object(page) => page,
        other => panic!("Frame.Content is not an object: {other:?}"),
    }
}

static PEER_PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PANEL),
    base: Some(Panel::class_vtable()),
    for_each_child: Panel::class_vtable().for_each_child,
    on_create_automation_peer: Some(create_peer_panel_peer),
    ..ClassVTable::EMPTY
};

fn create_peer_panel_peer(element: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create(element))
}

fn peer_panel() -> Strong<DependencyObject> {
    Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &PEER_PANEL_VTABLE)
}

fn window() -> support::TestRoot {
    support::TestRoot::new(
        SizeF {
            width: 300.0,
            height: 300.0,
        },
        1.0,
    )
}

fn add_frame_handlers(frame: &Strong<DependencyObject>) {
    let ctx = std::ptr::null_mut();
    UIElement::add_handler(
        frame,
        EventIndex(EVENT_FRAME_NAVIGATING),
        on_navigating,
        ctx,
        None,
        false,
    );
    UIElement::add_handler(
        frame,
        EventIndex(EVENT_FRAME_NAVIGATED),
        on_navigated,
        ctx,
        None,
        false,
    );
    UIElement::add_handler(
        frame,
        EventIndex(EVENT_FRAME_NAVIGATIONSTOPPED),
        on_navigation_stopped,
        ctx,
        None,
        false,
    );
}

// ---------------------------------------------------------------------------------------------
// Task 1: the tracer — navigate to a Page subclass; events, args and page overrides in order.
// ---------------------------------------------------------------------------------------------

#[test]
fn tracer_navigate_activates_page_and_raises_events() {
    reset();
    let page_type = register_page_subclass("Uno.Element.FrameTests.TracerPage", &RECORDING_OVERRIDES);
    let frame = Frame::create();
    add_frame_handlers(&frame);

    let navigated = Frame::navigate(&frame, page_type, Some(Value::Str("payload".into())))
        .expect("navigate returns Ok");
    assert!(navigated, "the navigation ran");

    let content = page_content(&frame);
    assert_eq!(content.type_index(), page_type, "Content is the activated page");
    assert_eq!(Frame::source_page_type(&frame), Some(page_type));
    assert_eq!(Frame::current_source_page_type(&frame), Some(page_type));
    assert!(
        Page::frame(&content).is_some_and(|host| host.ptr_eq(&frame)),
        "Page.Frame points at the frame"
    );

    // WinUI order (Frame_Partial.cpp:444-660): Navigating, Content/CommitNavigation, Navigated,
    // old page OnNavigatedFrom (none here), new page OnNavigatedTo.
    assert_eq!(
        events(),
        vec![
            format!("navigating:{}", page_type.0),
            format!("navigated:{}:0:Str(\"payload\")", page_type.0),
            "page:on_navigated_to:0".to_string(),
        ]
    );
}

#[test]
fn navigating_cancel_raises_navigation_stopped_and_keeps_content() {
    reset();
    let first = register_page_subclass("Uno.Element.FrameTests.CancelFirst", &RECORDING_OVERRIDES);
    let second = register_page_subclass("Uno.Element.FrameTests.CancelSecond", &RECORDING_OVERRIDES);
    let frame = Frame::create();
    add_frame_handlers(&frame);
    Frame::navigate(&frame, first, None).expect("first navigation");
    let content = page_content(&frame);
    reset();

    CANCEL_NEXT.with(|flag| flag.set(true));
    let result = Frame::navigate(&frame, second, None).expect("cancel is not an error");
    assert!(result, "a canceled navigation still reports success, as WinUI does");

    assert!(
        page_content(&frame).ptr_eq(&content),
        "the old page stays as Content"
    );
    assert_eq!(
        events(),
        vec![
            format!("navigating:{}", second.0),
            format!("stopped:{}:true", second.0),
        ],
        "Navigating cancels before the old page's OnNavigatingFrom runs; NavigationStopped follows"
    );
    assert_eq!(Frame::current_source_page_type(&frame), Some(first));
}

#[test]
fn frame_and_page_have_no_automation_peer_and_walk_reaches_content() {
    reset();
    let page_type = register_page_subclass("Uno.Element.FrameTests.PeerPage", &NO_OVERRIDES);
    let frame = Frame::create();
    Frame::navigate(&frame, page_type, None).expect("navigate");
    let page = page_content(&frame);
    let inner = peer_panel();
    UserControl::set_content(&page, Value::Object(inner.clone())).expect("page content");

    let root = window();
    root.set_content(&frame);
    root.layout().expect("layout");

    assert!(
        FrameworkElementAutomationPeer::create_peer_for_element(&frame).is_none(),
        "Frame has no automation peer (Frame_Partial.cpp has no OnCreateAutomationPeer)"
    );
    assert!(
        FrameworkElementAutomationPeer::create_peer_for_element(&page).is_none(),
        "Page has no automation peer (Page_Partial.cpp has no OnCreateAutomationPeer)"
    );
    let top = window_root_children(&root.content_root());
    assert_eq!(
        top.len(),
        1,
        "the walk descends through Frame and Page to the content's peer"
    );
    assert!(
        FrameworkElementAutomationPeer::owner(&top[0]).is_ok_and(|owner| owner.ptr_eq(&inner)),
        "the content element's peer is returned directly"
    );
}

