//! Frame navigation tests (APP-02): Frame.Navigate activates a Page subclass through
//! `activation::activate_type`, raises WinUI's events in order, calls the Page navigation
//! overridables, edits the history stacks and cache as WinUI does, and Frame/Page create no
//! automation peer (CTRL-04, A11Y-01).
//!
//! Written from WinUI `Frame_Partial.cpp` (`NavigateWithTransitionInfoImpl` :335,
//! `NotifyNavigation` :423, `ChangeContent` :594), `NavigationHistory.cpp`, `NavigationCache.cpp`
//! and `Page_Partial.cpp` (:221-325) first; the Uno `Given_Frame` unit/runtime cases are ported
//! under their mapped names.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_element::automation::{FrameworkElementAutomationPeer, window_root_children};
use uno_element::{
    ContentControl, EventIndex, Frame, NavigatingCancelEventArgs, NavigationError,
    NavigationEventArgs, NavigationFailedEventArgs, Page, PageOverrides, PageStackEntry,
    PageStackEntryTrackerCollection, Panel, RoutedEventArgs, UIElement, UserControl,
    activate_type, register_foreign_vtable,
};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{
    EVENT_FRAME_NAVIGATED, EVENT_FRAME_NAVIGATING, EVENT_FRAME_NAVIGATIONFAILED,
    EVENT_FRAME_NAVIGATIONSTOPPED, TYPE_CONTENTCONTROL, TYPE_PAGE, TYPE_PANEL,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};
use uno_types::SizeF;

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static CANCEL_NEXT: Cell<bool> = const { Cell::new(false) };
    static HANDLE_FAILURE: Cell<bool> = const { Cell::new(false) };
    static REENTRANT_TARGET: Cell<u32> = const { Cell::new(0) };
    static REENTRANT_IGNORED: Cell<bool> = const { Cell::new(false) };
    static THIEF: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

fn reset() {
    LOG.with(|log| log.borrow_mut().clear());
    CANCEL_NEXT.with(|flag| flag.set(false));
    HANDLE_FAILURE.with(|flag| flag.set(false));
    REENTRANT_TARGET.with(|target| target.set(0));
    REENTRANT_IGNORED.with(|flag| flag.set(false));
    THIEF.with(|thief| *thief.borrow_mut() = None);
}

fn log(message: impl Into<String>) {
    LOG.with(|log| log.borrow_mut().push(message.into()));
}

fn events() -> Vec<String> {
    LOG.with(|log| log.borrow().clone())
}

fn type_str(page_type: Option<TypeIndex>) -> String {
    page_type.map_or("null".to_string(), |ty| ty.0.to_string())
}

extern "C" fn on_navigating(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let payload = args
        .payload::<NavigatingCancelEventArgs>()
        .expect("Navigating carries NavigatingCancelEventArgs");
    log(format!(
        "navigating:{}",
        type_str(payload.source_page_type)
    ));
    if CANCEL_NEXT.with(Cell::get) {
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
        type_str(payload.source_page_type),
        payload.navigation_mode.as_enum_value(),
        payload.parameter
    ));
}

extern "C" fn on_navigation_stopped(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let payload = args
        .payload::<NavigationEventArgs>()
        .expect("NavigationStopped carries NavigationEventArgs");
    log(format!(
        "stopped:{}:{}",
        type_str(payload.source_page_type),
        payload.content.is_none()
    ));
}

extern "C" fn on_navigation_failed(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let payload = args
        .payload::<NavigationFailedEventArgs>()
        .expect("NavigationFailed carries NavigationFailedEventArgs");
    log(format!(
        "failed:{}:{}",
        type_str(payload.source_page_type),
        payload.handled
    ));
    if HANDLE_FAILURE.with(Cell::get) {
        args.payload_mut::<NavigationFailedEventArgs>()
            .expect("payload")
            .handled = true;
    }
}

extern "C" fn on_navigating_reentrant(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(frame) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    let target = REENTRANT_TARGET.with(Cell::get);
    let ignored = Frame::navigate(&frame, TypeIndex(target), None).is_ok_and(|ran| !ran);
    REENTRANT_IGNORED.with(|flag| flag.set(ignored));
}

fn page_on_navigated_to(_page: &Strong<DependencyObject>, args: &NavigationEventArgs) {
    log(format!(
        "page:on_navigated_to:{}",
        args.navigation_mode.as_enum_value()
    ));
}

fn page_on_navigated_from(_page: &Strong<DependencyObject>, args: &NavigationEventArgs) {
    log(format!(
        "page:on_navigated_from:{}",
        args.navigation_mode.as_enum_value()
    ));
}

fn page_on_navigating_from(
    _page: &Strong<DependencyObject>,
    _args: &mut NavigatingCancelEventArgs,
) {
    log("page:on_navigating_from");
}

static RECORDING_OVERRIDES: PageOverrides = PageOverrides {
    on_navigated_to: Some(page_on_navigated_to),
    on_navigating_from: Some(page_on_navigating_from),
    on_navigated_from: Some(page_on_navigated_from),
};

fn source_navigating_from(page: &Strong<DependencyObject>, _args: &mut NavigatingCancelEventArgs) {
    let frame = Page::frame(page).expect("page frame");
    log(format!(
        "page:navigating_from:{}:{}",
        type_str(Frame::source_page_type(&frame)),
        type_str(Frame::current_source_page_type(&frame))
    ));
}

fn source_navigated_from(page: &Strong<DependencyObject>, _args: &NavigationEventArgs) {
    let frame = Page::frame(page).expect("page frame");
    log(format!(
        "page:navigated_from:{}:{}",
        type_str(Frame::source_page_type(&frame)),
        type_str(Frame::current_source_page_type(&frame))
    ));
}

fn source_navigated_to(page: &Strong<DependencyObject>, _args: &NavigationEventArgs) {
    let frame = Page::frame(page).expect("page frame");
    log(format!(
        "page:navigated_to:{}:{}",
        type_str(Frame::source_page_type(&frame)),
        type_str(Frame::current_source_page_type(&frame))
    ));
}

static SOURCE_TYPE_OVERRIDES: PageOverrides = PageOverrides {
    on_navigated_to: Some(source_navigated_to),
    on_navigating_from: Some(source_navigating_from),
    on_navigated_from: Some(source_navigated_from),
};

extern "C" fn on_navigating_source(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    log(format!(
        "frame:navigating:{}:{}",
        type_str(Frame::source_page_type(sender)),
        type_str(Frame::current_source_page_type(sender))
    ));
}

extern "C" fn on_navigated_source(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    log(format!(
        "frame:navigated:{}:{}",
        type_str(Frame::source_page_type(sender)),
        type_str(Frame::current_source_page_type(sender))
    ));
}

static NO_OVERRIDES: PageOverrides = PageOverrides::NONE;

/// Registers a dynamic Page subclass (a host/foreign type) with the given overrides table and
/// optional construction hook.
fn register_page_subclass_with(
    name: &str,
    overrides: &'static PageOverrides,
    on_created: Option<fn(&Strong<DependencyObject>)>,
) -> TypeIndex {
    let index = register_type(name, TypeIndex(TYPE_PAGE)).expect("register dynamic page type");
    let vtable = Box::leak(Box::new(ClassVTable {
        type_index: index,
        base: Some(Page::class_vtable()),
        overrides: Some(overrides),
        on_created,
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

fn register_page_subclass(name: &str, overrides: &'static PageOverrides) -> TypeIndex {
    register_page_subclass_with(name, overrides, None)
}

/// A page type whose constructor sets `NavigationCacheMode.Required`.
fn created_required(page: &Strong<DependencyObject>) {
    let _ = Page::set_navigation_cache_mode(page, 1);
}

/// A page type whose constructor sets `NavigationCacheMode.Enabled`.
fn created_enabled(page: &Strong<DependencyObject>) {
    let _ = Page::set_navigation_cache_mode(page, 2);
}

fn page_content(frame: &DependencyObject) -> Strong<DependencyObject> {
    match Frame::content(frame) {
        Value::Object(page) => page,
        other => panic!("Frame.Content is not an object: {other:?}"),
    }
}

fn stack_size(stack: &DependencyObject) -> u32 {
    PageStackEntryTrackerCollection::size(stack)
}

fn frame_stack_sizes(frame: &DependencyObject) -> (u32, u32) {
    let back = Frame::back_stack(frame).expect("back stack");
    let forward = Frame::forward_stack(frame).expect("forward stack");
    (stack_size(&back), stack_size(&forward))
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

fn add_failure_handler(frame: &Strong<DependencyObject>) {
    UIElement::add_handler(
        frame,
        EventIndex(EVENT_FRAME_NAVIGATIONFAILED),
        on_navigation_failed,
        std::ptr::null_mut(),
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
fn when_navigating_cancels() {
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

// ---------------------------------------------------------------------------------------------
// Task 2: history stacks, page cache, stack edits and the ported Given_Frame cases.
// ---------------------------------------------------------------------------------------------

#[test]
fn when_created_has_no_history() {
    let frame = Frame::create();
    assert!(!Frame::can_go_back(&frame));
    assert!(!Frame::can_go_forward(&frame));
    assert_eq!(Frame::back_stack_depth(&frame), 0);
    assert_eq!(frame_stack_sizes(&frame), (0, 0));
    assert_eq!(Frame::source_page_type(&frame), None);
    assert_eq!(Frame::current_source_page_type(&frame), None);
}

#[test]
fn when_navigated_once_cannot_go_forward() {
    let page_type = register_page_subclass("Uno.Element.FrameTests.OncePage", &NO_OVERRIDES);
    let frame = Frame::create();
    Frame::navigate(&frame, page_type, None).expect("navigate");
    assert!(!Frame::can_go_back(&frame));
    assert!(!Frame::can_go_forward(&frame));
    assert_eq!(frame_stack_sizes(&frame), (0, 0));
}

#[test]
fn when_is_navigation_stack_enabled_false() {
    let page_type = register_page_subclass("Uno.Element.FrameTests.NoStackPage", &NO_OVERRIDES);
    let frame = Frame::create();
    Frame::set_is_navigation_stack_enabled(&frame, false).expect("set stack flag");
    Frame::navigate(&frame, page_type, None).expect("navigate");
    assert_eq!(frame_stack_sizes(&frame), (0, 0));
    assert!(!Frame::can_go_back(&frame));
}

#[test]
fn when_is_navigation_stack_enabled_false_after_start() {
    reset();
    let first = register_page_subclass("Uno.Element.FrameTests.NoStackFirst", &NO_OVERRIDES);
    let second = register_page_subclass("Uno.Element.FrameTests.NoStackSecond", &NO_OVERRIDES);
    let third = register_page_subclass("Uno.Element.FrameTests.NoStackThird", &NO_OVERRIDES);
    let other = register_page_subclass("Uno.Element.FrameTests.NoStackOther", &NO_OVERRIDES);
    let frame = Frame::create();
    Frame::navigate(&frame, first, None).expect("first");
    Frame::navigate(&frame, second, None).expect("second");
    Frame::navigate(&frame, third, None).expect("third");
    assert_eq!(frame_stack_sizes(&frame), (2, 0));

    Frame::go_back(&frame).expect("go back");
    assert_eq!(frame_stack_sizes(&frame), (1, 1));
    Frame::set_is_navigation_stack_enabled(&frame, false).expect("disable stack");

    Frame::navigate(&frame, other, None).expect("navigate other");
    Frame::navigate(&frame, other, None).expect("navigate other again");
    assert_eq!(page_content(&frame).type_index(), other);
    assert_eq!(frame_stack_sizes(&frame), (1, 1));

    Frame::go_back(&frame).expect("go back with stack disabled");
    assert_eq!(page_content(&frame).type_index(), first);
    assert_eq!(frame_stack_sizes(&frame), (1, 1));

    Frame::go_forward(&frame).expect("go forward with stack disabled");
    assert_eq!(page_content(&frame).type_index(), third);
    assert_eq!(frame_stack_sizes(&frame), (1, 1));
}

#[test]
fn when_is_navigation_stack_enabled_can_enable() {
    reset();
    let first = register_page_subclass("Uno.Element.FrameTests.EnableFirst", &NO_OVERRIDES);
    let second = register_page_subclass("Uno.Element.FrameTests.EnableSecond", &NO_OVERRIDES);
    let third = register_page_subclass("Uno.Element.FrameTests.EnableThird", &NO_OVERRIDES);
    let frame = Frame::create();
    Frame::navigate(&frame, first, None).expect("first");
    Frame::navigate(&frame, second, None).expect("second");
    Frame::navigate(&frame, third, None).expect("third");
    Frame::go_back(&frame).expect("go back");
    assert_eq!(frame_stack_sizes(&frame), (1, 1));

    Frame::set_is_navigation_stack_enabled(&frame, false).expect("disable");
    Frame::go_back(&frame).expect("go back disabled");
    assert_eq!(page_content(&frame).type_index(), first);
    assert_eq!(frame_stack_sizes(&frame), (1, 1));

    Frame::set_is_navigation_stack_enabled(&frame, true).expect("enable");
    Frame::go_back(&frame).expect("go back enabled");
    assert_eq!(page_content(&frame).type_index(), first);
    assert_eq!(frame_stack_sizes(&frame), (0, 2));
}

#[test]
fn when_removed_page() {
    let my_page = register_page_subclass("Uno.Element.FrameTests.RemovedPage", &NO_OVERRIDES);
    let frame = Frame::create();
    Frame::navigate(&frame, my_page, None).expect("first");
    let my_page1 = page_content(&frame);
    assert!(Page::frame(&my_page1).is_some_and(|host| host.ptr_eq(&frame)));

    Frame::navigate(&frame, my_page, None).expect("second");
    let my_page2 = page_content(&frame);
    assert!(!my_page1.ptr_eq(&my_page2));
    assert!(Page::frame(&my_page2).is_some_and(|host| host.ptr_eq(&frame)));

    Frame::go_back(&frame).expect("go back");
    let back_page = page_content(&frame);
    assert!(
        !my_page1.ptr_eq(&back_page) && !my_page2.ptr_eq(&back_page),
        "with NavigationCacheMode.Disabled GoBack creates a fresh page"
    );
    assert!(Page::frame(&back_page).is_some_and(|host| host.ptr_eq(&frame)));

    Frame::navigate(&frame, my_page, None).expect("third");
    let my_page3 = page_content(&frame);
    assert!(Page::frame(&my_page3).is_some_and(|host| host.ptr_eq(&frame)));
}

#[test]
fn when_tracking_source_page_type() {
    reset();
    let page1 = register_page_subclass("Uno.Element.FrameTests.SourceTypePage1", &SOURCE_TYPE_OVERRIDES);
    let page2 = register_page_subclass("Uno.Element.FrameTests.SourceTypePage2", &SOURCE_TYPE_OVERRIDES);
    let frame = Frame::create();
    let ctx = std::ptr::null_mut();
    UIElement::add_handler(
        &frame,
        EventIndex(EVENT_FRAME_NAVIGATING),
        on_navigating_source,
        ctx,
        None,
        false,
    );
    UIElement::add_handler(
        &frame,
        EventIndex(EVENT_FRAME_NAVIGATED),
        on_navigated_source,
        ctx,
        None,
        false,
    );

    assert_eq!(Frame::source_page_type(&frame), None);
    assert_eq!(Frame::current_source_page_type(&frame), None);

    // Navigate from null to page1: Navigating still sees the old (null) type.
    Frame::navigate(&frame, page1, None).expect("navigate page1");
    assert_eq!(Frame::source_page_type(&frame), Some(page1));
    assert_eq!(Frame::current_source_page_type(&frame), Some(page1));
    assert_eq!(
        events(),
        vec![
            "frame:navigating:null:null".to_string(),
            format!("frame:navigated:{}:{}", page1.0, page1.0),
            format!("page:navigated_to:{}:{}", page1.0, page1.0),
        ]
    );

    // page1 -> page2: Navigating and the old page's OnNavigatingFrom see page1; Navigated and
    // the old page's OnNavigatedFrom see page2.
    reset();
    Frame::navigate(&frame, page2, None).expect("navigate page2");
    assert_eq!(Frame::source_page_type(&frame), Some(page2));
    assert_eq!(Frame::current_source_page_type(&frame), Some(page2));
    assert_eq!(
        events(),
        vec![
            format!("frame:navigating:{}:{}", page1.0, page1.0),
            format!("page:navigating_from:{}:{}", page1.0, page1.0),
            format!("frame:navigated:{}:{}", page2.0, page2.0),
            format!("page:navigated_from:{}:{}", page2.0, page2.0),
            format!("page:navigated_to:{}:{}", page2.0, page2.0),
        ]
    );

    // page2 -> page1.
    reset();
    Frame::navigate(&frame, page1, None).expect("navigate page1 again");
    assert_eq_types(&frame, page1);
    assert_eq!(
        events(),
        vec![
            format!("frame:navigating:{}:{}", page2.0, page2.0),
            format!("page:navigating_from:{}:{}", page2.0, page2.0),
            format!("frame:navigated:{}:{}", page1.0, page1.0),
            format!("page:navigated_from:{}:{}", page1.0, page1.0),
            format!("page:navigated_to:{}:{}", page1.0, page1.0),
        ]
    );
}

fn assert_eq_types(frame: &DependencyObject, page_type: TypeIndex) {
    assert_eq!(Frame::source_page_type(frame), Some(page_type));
    assert_eq!(Frame::current_source_page_type(frame), Some(page_type));
}

#[test]
fn when_source_page_type_set() {
    let my_page = register_page_subclass("Uno.Element.FrameTests.SetSourceType", &NO_OVERRIDES);
    let frame = Frame::create();
    let ran = Frame::set_source_page_type(&frame, Some(my_page)).expect("set SourcePageType");
    assert!(ran);
    assert_eq!(page_content(&frame).type_index(), my_page);
    assert_eq!(Frame::source_page_type(&frame), Some(my_page));
    assert_eq!(Frame::current_source_page_type(&frame), Some(my_page));
}

#[test]
fn when_source_page_type_set_null() {
    let my_page = register_page_subclass("Uno.Element.FrameTests.SetSourceTypeNull", &NO_OVERRIDES);
    let frame = Frame::create();
    Frame::navigate(&frame, my_page, None).expect("navigate");
    let error = Frame::set_source_page_type(&frame, None).expect_err("null is refused");
    assert_eq!(error, NavigationError::NullSourcePageType);
    assert_eq!(Frame::source_page_type(&frame), Some(my_page));
}

#[test]
fn when_content_changes_page() {
    let my_page = register_page_subclass("Uno.Element.FrameTests.ContentPage", &NO_OVERRIDES);
    let first_page = register_page_subclass("Uno.Element.FrameTests.ContentOther", &NO_OVERRIDES);
    let frame = Frame::create();
    Frame::navigate(&frame, my_page, None).expect("navigate");
    assert_eq!(Frame::source_page_type(&frame), Some(my_page));
    assert_eq!(Frame::current_source_page_type(&frame), Some(my_page));

    let other = activate_type(first_page).expect("activate other page");
    ContentControl::set_content(&frame, Value::Object(other)).expect("set Content directly");
    assert_eq!(Frame::source_page_type(&frame), Some(my_page));
    assert_eq!(Frame::current_source_page_type(&frame), Some(my_page));
}

#[test]
fn when_navigating_between_pages() {
    reset();
    let tracking = register_page_subclass("Uno.Element.FrameTests.TrackingPage", &RECORDING_OVERRIDES);
    let frame = Frame::create();
    add_frame_handlers(&frame);
    Frame::navigate(&frame, tracking, None).expect("first navigation");
    reset();

    Frame::navigate(&frame, tracking, None).expect("second navigation");

    // Frame.Navigated first, then the old page's OnNavigatedFrom, then the new page's
    // OnNavigatedTo (Frame_Partial.cpp:653-660; `When_NavigatingBetweenPages`).
    assert_eq!(
        events(),
        vec![
            format!("navigating:{}", tracking.0),
            "page:on_navigating_from".to_string(),
            format!("navigated:{}:0:Null", tracking.0),
            "page:on_navigated_from:0".to_string(),
            "page:on_navigated_to:0".to_string(),
        ]
    );
}

#[test]
fn when_back_stack_then_go_back() {
    reset();
    let first = register_page_subclass("Uno.Element.FrameTests.BackStackFirst", &NO_OVERRIDES);
    let second = register_page_subclass("Uno.Element.FrameTests.BackStackSecond", &NO_OVERRIDES);
    let frame = Frame::create();
    Frame::navigate(&frame, first, None).expect("navigate first");

    let entry = PageStackEntry::create(second, Value::Null, None).expect("create entry");
    let back = Frame::back_stack(&frame).expect("back stack");
    PageStackEntryTrackerCollection::append(&back, &entry).expect("append to BackStack");
    assert_eq!(stack_size(&back), 1);
    assert_eq!(Frame::back_stack_depth(&frame), 1);
    assert!(Frame::can_go_back(&frame));
    assert!(
        PageStackEntry::frame(&entry).is_some_and(|owner| owner.ptr_eq(&frame)),
        "the stack takes ownership of the entry"
    );

    Frame::go_back(&frame).expect("go back");
    assert_eq!(page_content(&frame).type_index(), second);
    assert_eq!(frame_stack_sizes(&frame), (0, 1));
    assert!(!Frame::can_go_back(&frame));
    assert!(Frame::can_go_forward(&frame));
    assert_eq!(Frame::back_stack_depth(&frame), 0);
}

#[test]
fn when_back_stack_entry_removed_by_app_updates_can_go_back() {
    let first = register_page_subclass("Uno.Element.FrameTests.RemoveFirst", &NO_OVERRIDES);
    let second = register_page_subclass("Uno.Element.FrameTests.RemoveSecond", &NO_OVERRIDES);
    let third = register_page_subclass("Uno.Element.FrameTests.RemoveThird", &NO_OVERRIDES);
    let frame = Frame::create();
    Frame::navigate(&frame, first, None).expect("first");
    Frame::navigate(&frame, second, None).expect("second");
    Frame::navigate(&frame, third, None).expect("third");
    assert_eq!(frame_stack_sizes(&frame), (2, 0));

    let back = Frame::back_stack(&frame).expect("back stack");
    let removed = PageStackEntryTrackerCollection::get_at(&back, 0).expect("first entry");
    PageStackEntryTrackerCollection::remove_at(&back, 0).expect("remove entry");
    assert_eq!(stack_size(&back), 1);
    assert_eq!(Frame::back_stack_depth(&frame), 1);
    assert!(Frame::can_go_back(&frame));
    assert!(
        PageStackEntry::frame(&removed).is_none(),
        "the removed entry loses its frame"
    );

    PageStackEntryTrackerCollection::remove_at(&back, 0).expect("remove last entry");
    assert_eq!(stack_size(&back), 0);
    assert_eq!(Frame::back_stack_depth(&frame), 0);
    assert!(!Frame::can_go_back(&frame));

    // Ownership: an entry added to one frame cannot be added to another.
    let other_frame = Frame::create();
    let entry = PageStackEntry::create(first, Value::Null, None).expect("entry");
    PageStackEntryTrackerCollection::append(&back, &entry).expect("append");
    let other_back = Frame::back_stack(&other_frame).expect("other back stack");
    assert_eq!(
        PageStackEntryTrackerCollection::append(&other_back, &entry),
        Err(NavigationError::EntryOwnedByAnotherFrame)
    );

    PageStackEntryTrackerCollection::clear(&back).expect("clear");
    assert_eq!(stack_size(&back), 0);
    assert_eq!(Frame::back_stack_depth(&frame), 0);
    assert!(!Frame::can_go_back(&frame));
    assert!(PageStackEntry::frame(&entry).is_none());
}

#[test]
fn when_required_cache_reuses_page() {
    let required = register_page_subclass_with(
        "Uno.Element.FrameTests.RequiredPage",
        &NO_OVERRIDES,
        Some(created_required),
    );
    let other = register_page_subclass("Uno.Element.FrameTests.RequiredOther", &NO_OVERRIDES);
    let frame = Frame::create();
    Frame::navigate(&frame, required, None).expect("navigate required");
    let first = page_content(&frame);

    Frame::navigate(&frame, other, None).expect("navigate other");
    assert_eq!(page_content(&frame).type_index(), other);

    Frame::navigate(&frame, required, None).expect("navigate required again");
    let second = page_content(&frame);
    assert!(
        second.ptr_eq(&first),
        "NavigationCacheMode.Required reuses the cached page instance"
    );
}

#[test]
fn when_enabled_cache_is_bounded_by_cache_size_with_lru() {
    let page_a = register_page_subclass_with(
        "Uno.Element.FrameTests.EnabledA",
        &NO_OVERRIDES,
        Some(created_enabled),
    );
    let page_b = register_page_subclass_with(
        "Uno.Element.FrameTests.EnabledB",
        &NO_OVERRIDES,
        Some(created_enabled),
    );
    let page_c = register_page_subclass_with(
        "Uno.Element.FrameTests.EnabledC",
        &NO_OVERRIDES,
        Some(created_enabled),
    );
    let frame = Frame::create();
    Frame::set_cache_size(&frame, 2).expect("set CacheSize");

    Frame::navigate(&frame, page_a, None).expect("a");
    let a1 = page_content(&frame);
    Frame::navigate(&frame, page_b, None).expect("b");
    let b1 = page_content(&frame);
    Frame::navigate(&frame, page_c, None).expect("c");
    let c1 = page_content(&frame);

    // Cache is full (a1, b1); c evicts the LRU entry a1.
    Frame::navigate(&frame, page_a, None).expect("a again");
    let a2 = page_content(&frame);
    assert!(!a2.ptr_eq(&a1), "a1 was evicted when c was cached");
    Frame::navigate(&frame, page_b, None).expect("b again");
    let b2 = page_content(&frame);
    assert!(!b2.ptr_eq(&b1), "b1 was evicted when a2 was cached");

    // Cache now holds [a2, b2]. Touching a2 makes b2 the LRU entry.
    Frame::navigate(&frame, page_a, None).expect("a touch");
    let a3 = page_content(&frame);
    assert!(a3.ptr_eq(&a2), "a2 is still cached");
    Frame::navigate(&frame, page_c, None).expect("c again");
    let c2 = page_content(&frame);
    assert!(!c2.ptr_eq(&c1), "c1 was evicted earlier");
    Frame::navigate(&frame, page_a, None).expect("a after c");
    let a4 = page_content(&frame);
    assert!(a4.ptr_eq(&a2), "a2 survived: it was the most recently used");
    Frame::navigate(&frame, page_b, None).expect("b after c");
    let b3 = page_content(&frame);
    assert!(!b3.ptr_eq(&b2), "b2 was evicted as the least recently used");
}

#[test]
fn when_disabling_cache_mode_uncaches_page() {
    let required = register_page_subclass_with(
        "Uno.Element.FrameTests.UncachePage",
        &NO_OVERRIDES,
        Some(created_required),
    );
    let other = register_page_subclass("Uno.Element.FrameTests.UncacheOther", &NO_OVERRIDES);
    let frame = Frame::create();
    Frame::navigate(&frame, required, None).expect("navigate required");
    let first = page_content(&frame);

    Page::set_navigation_cache_mode(&first, 0).expect("set Disabled");
    Frame::navigate(&frame, other, None).expect("navigate other");
    Frame::navigate(&frame, required, None).expect("navigate required again");
    let second = page_content(&frame);
    assert!(
        !second.ptr_eq(&first),
        "setting NavigationCacheMode.Disabled removes the page from the frame's cache"
    );
}

fn prepare_cached_page_conflict() -> (TypeIndex, TypeIndex, Strong<DependencyObject>) {
    reset();
    let required = register_page_subclass_with(
        "Uno.Element.FrameTests.FailedRequired",
        &NO_OVERRIDES,
        Some(created_required),
    );
    let other = register_page_subclass("Uno.Element.FrameTests.FailedOther", &NO_OVERRIDES);
    let frame = Frame::create();
    add_failure_handler(&frame);
    Frame::navigate(&frame, required, None).expect("navigate required");
    let cached = page_content(&frame);
    Frame::navigate(&frame, other, None).expect("navigate other");

    // Give the cached page another parent so setting it as Frame.Content fails with
    // AlreadyParented (WinUI `AG_E_MANAGED_ELEMENT_ASSOCIATED`).
    let thief = ContentControl::create();
    ContentControl::set_content(&thief, Value::Object(cached)).expect("steal cached page");
    // Keep the other parent alive: its weak link is the cached page's parent.
    THIEF.with(|slot| *slot.borrow_mut() = Some(thief));
    (required, other, frame)
}

#[test]
fn when_navigation_failed_unhandled_returns_error() {
    reset();
    let (required, other, frame) = prepare_cached_page_conflict();
    let error = Frame::navigate(&frame, required, None).expect_err("unhandled failure returns Err");
    assert_eq!(error, NavigationError::Property(PropertyError::AlreadyParented));
    assert_eq!(page_content(&frame).type_index(), other, "content unchanged");
    assert_eq!(
        events(),
        vec![format!("failed:{}:false", required.0)],
        "NavigationFailed is raised with the target page type"
    );
}

#[test]
fn when_navigation_failed_handled_restores_content() {
    reset();
    let (required, other, frame) = prepare_cached_page_conflict();
    HANDLE_FAILURE.with(|flag| flag.set(true));
    let result = Frame::navigate(&frame, required, None).expect("handled failure is not an error");
    assert!(!result, "navigation did not happen");
    assert_eq!(page_content(&frame).type_index(), other, "content unchanged");
    assert_eq!(events(), vec![format!("failed:{}:false", required.0)]);
}

#[test]
fn when_go_back_and_forward_on_empty_stack_return_errors() {
    let first = register_page_subclass("Uno.Element.FrameTests.EmptyFirst", &NO_OVERRIDES);
    let second = register_page_subclass("Uno.Element.FrameTests.EmptySecond", &NO_OVERRIDES);
    let frame = Frame::create();
    assert_eq!(Frame::go_back(&frame), Err(NavigationError::CannotGoBack));
    assert_eq!(Frame::go_forward(&frame), Err(NavigationError::CannotGoForward));

    Frame::navigate(&frame, first, None).expect("first");
    assert_eq!(Frame::go_back(&frame), Err(NavigationError::CannotGoBack));
    assert_eq!(Frame::go_forward(&frame), Err(NavigationError::CannotGoForward));

    Frame::navigate(&frame, second, None).expect("second");
    Frame::go_back(&frame).expect("go back");
    Frame::go_forward(&frame).expect("go forward");
    assert_eq!(Frame::go_forward(&frame), Err(NavigationError::CannotGoForward));
}

#[test]
fn when_reentrant_navigate_is_ignored() {
    reset();
    let first = register_page_subclass("Uno.Element.FrameTests.ReentrantFirst", &NO_OVERRIDES);
    let second = register_page_subclass("Uno.Element.FrameTests.ReentrantSecond", &NO_OVERRIDES);
    let frame = Frame::create();
    UIElement::add_handler(
        &frame,
        EventIndex(EVENT_FRAME_NAVIGATING),
        on_navigating_reentrant,
        std::ptr::null_mut(),
        None,
        false,
    );
    REENTRANT_TARGET.with(|target| target.set(second.0));

    let ran = Frame::navigate(&frame, first, None).expect("outer navigation");
    assert!(ran);
    assert_eq!(page_content(&frame).type_index(), first);
    assert!(
        REENTRANT_IGNORED.with(Cell::get),
        "the re-entrant Navigate returned Ok(false) and was ignored"
    );
}

#[test]
fn when_navigate_rejects_non_page_types() {
    let frame = Frame::create();
    assert_eq!(
        Frame::navigate(&frame, TypeIndex(TYPE_CONTENTCONTROL), None),
        Err(NavigationError::NotAPage)
    );
    assert_eq!(
        Frame::navigate(&frame, TypeIndex(999_999), None),
        Err(NavigationError::UnknownType)
    );
    assert!(matches!(Frame::content(&frame), Value::Null));
}
