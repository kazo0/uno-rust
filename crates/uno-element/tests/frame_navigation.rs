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
use uno_element::navigation::MAX_NAVIGATION_STATE_BYTES;
use uno_element::{
    Border, Button, ContentControl, EventIndex, FocusManager, FocusState, Frame,
    GettingFocusEventArgs, NavigatingCancelEventArgs, NavigationError, NavigationEventArgs,
    NavigationFailedEventArgs, NavigationTransitionInfo, Page, PageOverrides, PageStackEntry,
    PageStackEntryTrackerCollection, Panel, RoutedEventArgs, StackPanel, UIElement,
    UIElementCollection, UserControl, activate_type, register_foreign_vtable, window_input,
};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_FOCUSMANAGER_GETTINGFOCUS, EVENT_FRAMEWORKELEMENT_LOADED, EVENT_FRAME_NAVIGATED,
    EVENT_FRAME_NAVIGATING, EVENT_FRAME_NAVIGATIONFAILED, EVENT_FRAME_NAVIGATIONSTOPPED,
    PROP_FRAMEWORKELEMENT_NAME, PROP_PAGE_FRAME, TYPE_CONTENTCONTROL, TYPE_PAGE, TYPE_PANEL,
};
use uno_props::{ClassVTable, DependencyObject, LocalValue, PropertyChange, PropertyError, Value};
use uno_host::input_event::{InputEvent, InputKind};
use uno_types::SizeF;

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static CANCEL_NEXT: Cell<bool> = const { Cell::new(false) };
    static HANDLE_FAILURE: Cell<bool> = const { Cell::new(false) };
    static REENTRANT_TARGET: Cell<u32> = const { Cell::new(0) };
    static REENTRANT_IGNORED: Cell<bool> = const { Cell::new(false) };
    static THIEF: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static FOCUS_SEQUENCE: RefCell<Vec<Option<String>>> = const { RefCell::new(Vec::new()) };
    static FIRST_PAGE_FIRST_BUTTON: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static SECOND_PAGE_FIRST_BUTTON: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static CTOR_FRAME: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static CTOR_SECOND: Cell<u32> = const { Cell::new(0) };
    static CTOR_IGNORED: Cell<bool> = const { Cell::new(false) };
    static LOADED_FRAME: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static LOADED_TARGET: Cell<u32> = const { Cell::new(0) };
}

fn reset() {
    LOG.with(|log| log.borrow_mut().clear());
    CANCEL_NEXT.with(|flag| flag.set(false));
    HANDLE_FAILURE.with(|flag| flag.set(false));
    REENTRANT_TARGET.with(|target| target.set(0));
    REENTRANT_IGNORED.with(|flag| flag.set(false));
    THIEF.with(|thief| *thief.borrow_mut() = None);
    FOCUS_SEQUENCE.with(|sequence| sequence.borrow_mut().clear());
    FIRST_PAGE_FIRST_BUTTON.with(|slot| *slot.borrow_mut() = None);
    SECOND_PAGE_FIRST_BUTTON.with(|slot| *slot.borrow_mut() = None);
    CTOR_FRAME.with(|slot| *slot.borrow_mut() = None);
    CTOR_SECOND.with(|slot| slot.set(0));
    CTOR_IGNORED.with(|flag| flag.set(false));
    LOADED_FRAME.with(|slot| *slot.borrow_mut() = None);
    LOADED_TARGET.with(|slot| slot.set(0));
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
    ..PageOverrides::NONE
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
    ..PageOverrides::NONE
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

static INITIALIZING: PageOverrides = PageOverrides {
    initialize_component: Some(|page| {
        assert!(Page::component(page).is_none());
        Page::set_component(page, std::rc::Rc::new(42_i32));
        uno_element::namescope::register_name(page, "Root", page).expect("namescope installed");
        Page::set_navigation_cache_mode(page, 1).expect("required");
        log("initialize");
    }),
    ..PageOverrides::NONE
};

#[test]
fn component_initializes_after_class_data_and_preserves_theme_listener() {
    reset();
    let ty = register_page_subclass("Tests.Initialized", &INITIALIZING);
    for _ in 0..2 {
        let page = activate_type(ty).expect("activate");
        let component = Page::component(&page).expect("class data");
        assert_eq!(component.downcast_ref::<i32>(), Some(&42));
        for theme in [2, 1] {
            support::set_enum(&page, uno_meta::tables::PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, theme);
            assert_eq!(uno_element::FrameworkElement::actual_theme(&page), theme);
        }
    }
    assert_eq!(events(), ["initialize", "initialize"]);
}

#[test]
fn required_component_initializes_once_on_return() {
    reset();
    let ty = register_page_subclass("Tests.Cached", &INITIALIZING);
    let other = register_page_subclass("Tests.Other", &NO_OVERRIDES);
    let frame = Frame::create();
    for target in [ty, other, ty] {
        Frame::navigate(&frame, target, None).expect("navigate");
    }
    assert_eq!(events(), ["initialize"]);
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

// ---------------------------------------------------------------------------------------------
// Task 3: navigation state round-trip, bounded parser and the ported FocusManager rows.
// ---------------------------------------------------------------------------------------------

#[test]
fn when_navigation_state_round_trips() {
    reset();
    let page_a = register_page_subclass("Uno.Element.FrameTests.StateA", &RECORDING_OVERRIDES);
    let page_b = register_page_subclass("Uno.Element.FrameTests.StateB", &RECORDING_OVERRIDES);
    let page_c = register_page_subclass("Uno.Element.FrameTests.StateC", &RECORDING_OVERRIDES);
    let frame = Frame::create();
    Frame::navigate(&frame, page_a, Some(Value::Str("alpha".into()))).expect("a");
    Frame::navigate(&frame, page_b, Some(Value::I32(42))).expect("b");
    let transition = NavigationTransitionInfo::create();
    NavigationTransitionInfo::set_navigation_state(&transition, "slide-state");
    Frame::navigate_with_transition_info(&frame, page_c, Some(Value::Bool(true)), Some(transition))
        .expect("c");

    reset();
    let state = Frame::get_navigation_state(&frame).expect("serialize");
    assert_eq!(
        events(),
        vec!["page:on_navigated_from:2".to_string()],
        "GetNavigationState notifies the current page OnNavigatedFrom with NavigationMode.Forward"
    );

    let restored = Frame::create();
    reset();
    Frame::set_navigation_state(&restored, &state).expect("restore");
    assert_eq!(
        events(),
        vec!["page:on_navigated_to:1".to_string()],
        "SetNavigationState notifies the restored page OnNavigatedTo with NavigationMode.Back"
    );

    assert_eq!(page_content(&restored).type_index(), page_c);
    assert_eq!(Frame::source_page_type(&restored), Some(page_c));
    assert_eq!(Frame::current_source_page_type(&restored), Some(page_c));
    assert_eq!(frame_stack_sizes(&restored), (2, 0));
    assert!(Frame::can_go_back(&restored));
    assert!(!Frame::can_go_forward(&restored));
    assert_eq!(Frame::back_stack_depth(&restored), 2);

    let back = Frame::back_stack(&restored).expect("back stack");
    let entry_a = PageStackEntryTrackerCollection::get_at(&back, 0).expect("entry a");
    assert_eq!(PageStackEntry::source_page_type(&entry_a), Some(page_a));
    assert_eq!(PageStackEntry::parameter(&entry_a), Value::Str("alpha".into()));
    let entry_b = PageStackEntryTrackerCollection::get_at(&back, 1).expect("entry b");
    assert_eq!(PageStackEntry::source_page_type(&entry_b), Some(page_b));
    assert_eq!(PageStackEntry::parameter(&entry_b), Value::I32(42));

    let reserialized = Frame::get_navigation_state(&restored).expect("re-serialize");
    assert_eq!(reserialized, state, "serialization is stable across a round trip");

    // The current entry's transition info survived; GoBack moves it onto the forward stack.
    reset();
    Frame::go_back(&restored).expect("go back");
    assert_eq!(page_content(&restored).type_index(), page_b);
    assert_eq!(frame_stack_sizes(&restored), (1, 1));
    let forward = Frame::forward_stack(&restored).expect("forward stack");
    let moved = PageStackEntryTrackerCollection::get_at(&forward, 0).expect("moved entry");
    let info = PageStackEntry::navigation_transition_info(&moved).expect("transition restored");
    assert_eq!(NavigationTransitionInfo::navigation_state(&info), "slide-state");

    // A state with a forward stack restores both directions.
    let with_forward = Frame::get_navigation_state(&restored).expect("state with forward");
    let third = Frame::create();
    Frame::set_navigation_state(&third, &with_forward).expect("restore with forward");
    assert_eq!(page_content(&third).type_index(), page_b);
    assert_eq!(frame_stack_sizes(&third), (1, 1));
    assert!(Frame::can_go_back(&third));
    assert!(Frame::can_go_forward(&third));
    Frame::go_forward(&third).expect("go forward");
    assert_eq!(page_content(&third).type_index(), page_c);
}

/// WR-05 regression: string lengths in the navigation state count UTF-16 code units, as WinUI's
/// `WindowsGetStringLen` and Uno's `string.Length` do, so non-ASCII parameters round-trip and
/// the format matches theirs.
#[test]
fn when_navigation_state_has_non_ascii_parameter() {
    reset();
    let page_a = register_page_subclass("Uno.Element.FrameTests.Utf16A", &NO_OVERRIDES);
    let page_b = register_page_subclass("Uno.Element.FrameTests.Utf16B", &NO_OVERRIDES);
    let frame = Frame::create();
    // "café" is 4 UTF-16 units (5 UTF-8 bytes); "😀x" is 3 units (a surrogate pair + 1).
    Frame::navigate(&frame, page_a, Some(Value::Str("café".into()))).expect("a");
    Frame::navigate(&frame, page_b, Some(Value::Str("😀x".into()))).expect("b");
    let state = Frame::get_navigation_state(&frame).expect("serialize");
    assert!(state.contains(",12,4,café,"), "UTF-16 length for café: {state}");
    assert!(state.ends_with(",12,3,😀x,0"), "UTF-16 length for a surrogate pair: {state}");

    let restored = Frame::create();
    Frame::set_navigation_state(&restored, &state).expect("restore");
    assert_eq!(Frame::source_page_type(&restored), Some(page_b));
    let back = Frame::back_stack(&restored).expect("back stack");
    let entry_a = PageStackEntryTrackerCollection::get_at(&back, 0).expect("entry a");
    assert_eq!(PageStackEntry::parameter(&entry_a), Value::Str("café".into()));
    assert_eq!(Frame::get_navigation_state(&restored).expect("re-serialize"), state);

    // A length that ends inside the surrogate pair, or runs past the input, is malformed.
    let page_name = "Uno.Element.FrameTests.Utf16A";
    for case in [
        format!("1,1,0,{},{page_name},12,1,😀,0", page_name.len()),
        format!("1,1,0,{},{page_name},12,5,café,0", page_name.len()),
    ] {
        assert_eq!(Frame::set_navigation_state(&restored, &case), Err(NavigationError::InvalidState), "{case:?}");
    }
}

#[test]
fn when_set_navigation_state_rejects_malformed_state() {
    reset();
    let page_a = register_page_subclass("Uno.Element.FrameTests.MalformedA", &NO_OVERRIDES);
    let page_b = register_page_subclass("Uno.Element.FrameTests.MalformedB", &NO_OVERRIDES);
    let frame = Frame::create();
    Frame::navigate(&frame, page_a, None).expect("a");
    Frame::navigate(&frame, page_b, None).expect("b");
    let content = page_content(&frame);

    let page_name = "Uno.Element.FrameTests.MalformedA";
    let non_page = "Microsoft.UI.Xaml.Controls.ContentControl";
    let unknown = "Uno.Element.FrameTests.DoesNotExist";
    let cases = [
        String::new(),
        "1".to_string(),
        "2,0".to_string(),
        "1,x".to_string(),
        "1,1".to_string(),
        "1,1,0".to_string(),
        "1,1,1,4,Page,0,0".to_string(),
        format!("1,1,0,{},{},0,0", unknown.len(), unknown),
        format!("1,1,0,{},{},0,0", non_page.len(), non_page),
        format!("1,1,0,{},{},99,0", page_name.len(), page_name),
        format!("1,1,0,{},{},4,3,abc,0", page_name.len(), page_name),
        format!("1,1,0,{},{},0,4,Bogus,0", page_name.len(), page_name),
        format!("1,1,0,1000,{page_name},0,0"),
    ];
    for case in &cases {
        assert_eq!(
            Frame::set_navigation_state(&frame, case),
            Err(NavigationError::InvalidState),
            "malformed state {case:?}"
        );
    }

    // A state string over 1 MiB is rejected.
    let oversized = format!("1,{}", "0".repeat(MAX_NAVIGATION_STATE_BYTES));
    assert_eq!(
        Frame::set_navigation_state(&frame, &oversized),
        Err(NavigationError::InvalidState),
        "oversized state"
    );

    // Every truncation of a valid state is refused without panicking.
    let valid = Frame::get_navigation_state(&frame).expect("valid state");
    for length in 0..valid.len() {
        let prefix = &valid[..length];
        assert_eq!(
            Frame::set_navigation_state(&frame, prefix),
            Err(NavigationError::InvalidState),
            "truncated at {length}: {prefix:?}"
        );
    }

    // None of the failed attempts changed the history.
    assert!(page_content(&frame).ptr_eq(&content));
    assert_eq!(frame_stack_sizes(&frame), (1, 0));
    assert_eq!(Frame::source_page_type(&frame), Some(page_b));
    assert_eq!(Frame::back_stack_depth(&frame), 1);
}

#[test]
fn when_set_navigation_state_suppressed_clears_content() {
    reset();
    let page_a = register_page_subclass("Uno.Element.FrameTests.SuppressA", &NO_OVERRIDES);
    let page_b = register_page_subclass("Uno.Element.FrameTests.SuppressB", &NO_OVERRIDES);
    let frame = Frame::create();
    Frame::navigate(&frame, page_a, None).expect("a");
    Frame::navigate(&frame, page_b, None).expect("b");
    let state = Frame::get_navigation_state(&frame).expect("state");

    let restored = Frame::create();
    Frame::set_navigation_state_with_navigation_control(&restored, &state, true)
        .expect("restore suppressed");
    assert!(matches!(Frame::content(&restored), Value::Null));
    assert_eq!(frame_stack_sizes(&restored), (2, 0));
    assert_eq!(Frame::back_stack_depth(&restored), 2);
    // CommitSetNavigationState is skipped when suppressed, so CanGoBack stays at its default.
    assert!(!Frame::can_go_back(&restored));
}

thread_local! {
    static STACK_OBSERVER_FRAME: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static STACK_OBSERVER_READS: Cell<u32> = const { Cell::new(0) };
    static STACK_OBSERVER_PANICKED: Cell<bool> = const { Cell::new(false) };
}

/// A `VectorChanged` observer on a frame stack that reads frame state, as a binding or an
/// ItemsControl bound to `Frame.BackStack` would. A held `FrameData` borrow makes these panic.
extern "C" fn read_frame_on_stack_changed(_ctx: *mut c_void, _change: uno_element::CollectionChange, _index: u32) {
    let Some(frame) = STACK_OBSERVER_FRAME.with(|frame| frame.borrow().clone()) else {
        return;
    };
    let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = Frame::source_page_type(&frame);
        let _ = Frame::current_source_page_type(&frame);
    }));
    if read.is_err() {
        STACK_OBSERVER_PANICKED.with(|flag| flag.set(true));
    }
    STACK_OBSERVER_READS.with(|reads| reads.set(reads.get() + 1));
}

/// WR-01 regression: commit_navigation and SetNavigationState mutate the back/forward stacks
/// with no `FrameData` borrow held, so a `VectorChanged` observer can read the frame (ADR 0003).
#[test]
fn when_stack_observer_reads_frame_during_navigation() {
    reset();
    let page_a = register_page_subclass("Uno.Element.FrameTests.ObserverA", &NO_OVERRIDES);
    let page_b = register_page_subclass("Uno.Element.FrameTests.ObserverB", &NO_OVERRIDES);
    let frame = Frame::create();
    for stack in [Frame::back_stack(&frame).expect("back"), Frame::forward_stack(&frame).expect("forward")] {
        let source = stack.class().find_collection().and_then(|hook| hook(&stack)).expect("collection source");
        source.add_vector_changed(read_frame_on_stack_changed, std::ptr::null_mut());
    }
    STACK_OBSERVER_FRAME.with(|slot| *slot.borrow_mut() = Some(frame.clone()));
    STACK_OBSERVER_READS.with(|reads| reads.set(0));
    STACK_OBSERVER_PANICKED.with(|flag| flag.set(false));

    Frame::navigate(&frame, page_a, None).expect("a");
    Frame::navigate(&frame, page_b, None).expect("b");
    Frame::go_back(&frame).expect("back");
    Frame::go_forward(&frame).expect("forward");
    let state = Frame::get_navigation_state(&frame).expect("state");
    Frame::set_navigation_state(&frame, &state).expect("restore");

    STACK_OBSERVER_FRAME.with(|slot| *slot.borrow_mut() = None);
    assert!(STACK_OBSERVER_READS.with(Cell::get) >= 6, "observers ran for each stack mutation");
    assert!(!STACK_OBSERVER_PANICKED.with(Cell::get), "an observer hit a held FrameData borrow");
    assert_eq!(frame_stack_sizes(&frame), (1, 0));
    assert_eq!(Frame::source_page_type(&frame), Some(page_b));
}

#[test]
fn when_get_navigation_state_rejects_unsupported_parameter() {
    reset();
    let page = register_page_subclass("Uno.Element.FrameTests.UnsupportedParam", &NO_OVERRIDES);
    let frame = Frame::create();
    let parameter = Border::create();
    Frame::navigate(&frame, page, Some(Value::Object(parameter))).expect("navigate");
    assert_eq!(
        Frame::get_navigation_state(&frame),
        Err(NavigationError::UnsupportedParameter)
    );
}

fn build_two_button_page(
    first_name: &str,
    second_name: &str,
) -> (
    Strong<DependencyObject>,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let panel = StackPanel::create();
    let first = Button::create();
    first
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME), Value::Str(first_name.into()))
        .expect("first button name");
    let second = Button::create();
    second
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_NAME),
            Value::Str(second_name.into()),
        )
        .expect("second button name");
    let children = Panel::children(&panel).expect("stack panel children");
    UIElementCollection::append(&children, Value::Object(first.clone())).expect("append first");
    UIElementCollection::append(&children, Value::Object(second.clone())).expect("append second");
    (panel, first, second)
}

fn created_two_button_first(page: &Strong<DependencyObject>) {
    let (panel, first, _) =
        build_two_button_page("FirstPageFirstButton", "FirstPageSecondButton");
    UserControl::set_content(page, Value::Object(panel)).expect("page content");
    FIRST_PAGE_FIRST_BUTTON.with(|slot| *slot.borrow_mut() = Some(first));
}

fn created_two_button_second(page: &Strong<DependencyObject>) {
    let (panel, first, _) =
        build_two_button_page("SecondPageFirstButton", "SecondPageSecondButton");
    UserControl::set_content(page, Value::Object(panel)).expect("page content");
    SECOND_PAGE_FIRST_BUTTON.with(|slot| *slot.borrow_mut() = Some(first));
}

extern "C" fn on_fm_getting_focus(_ctx: *mut c_void, args: &mut RoutedEventArgs) {
    let Some(payload) = args.payload::<GettingFocusEventArgs>() else {
        return;
    };
    let name = payload.new_focused_element().and_then(|element| {
        match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)) {
            Value::Str(name) if !name.is_empty() => Some(name.to_string()),
            _ => None,
        }
    });
    FOCUS_SEQUENCE.with(|sequence| sequence.borrow_mut().push(name));
}

#[test]
fn when_page_navigates_focus_without_outer_wrapper() {
    reset();
    let first_type = register_page_subclass_with(
        "Uno.Element.FrameTests.FocusTwoButtonFirst",
        &NO_OVERRIDES,
        Some(created_two_button_first),
    );
    let second_type = register_page_subclass_with(
        "Uno.Element.FrameTests.FocusTwoButtonSecond",
        &NO_OVERRIDES,
        Some(created_two_button_second),
    );
    let root = window();
    let frame = Frame::create();
    root.set_content(&frame);
    root.layout().expect("layout");
    // The upstream test runs in an active window (`FocusManager.IsPluginFocused()`).
    let activated = InputEvent::new(InputKind::Activated, 1);
    window_input(&root.content_root(), &activated).expect("activate window");
    Frame::navigate(&frame, first_type, None).expect("navigate first");
    root.layout().expect("layout");
    root.pump();
    let first_button =
        FIRST_PAGE_FIRST_BUTTON.with(|slot| slot.borrow().clone()).expect("first button");
    assert!(
        UIElement::focus(&first_button, FocusState::Programmatic),
        "the first page's first button takes focus"
    );
    root.pump();

    let token = FocusManager::add_handler(
        EventIndex(EVENT_FOCUSMANAGER_GETTINGFOCUS),
        on_fm_getting_focus,
        std::ptr::null_mut(),
        None,
    );
    Frame::navigate(&frame, second_type, None).expect("navigate second");
    root.layout().expect("layout");
    root.pump();
    FocusManager::remove_handler(token);

    let sequence = FOCUS_SEQUENCE.with(|sequence| sequence.borrow().clone());
    assert_eq!(
        sequence,
        vec![None, Some("SecondPageFirstButton".to_string())],
        "focus clears on the old page and moves to the new page's first button"
    );
}

#[test]
fn when_page_navigates_back_without_outer_wrapper() {
    reset();
    let first_type = register_page_subclass_with(
        "Uno.Element.FrameTests.FocusBackFirst",
        &NO_OVERRIDES,
        Some(created_two_button_first),
    );
    let second_type = register_page_subclass_with(
        "Uno.Element.FrameTests.FocusBackSecond",
        &NO_OVERRIDES,
        Some(created_two_button_second),
    );
    let root = window();
    let frame = Frame::create();
    root.set_content(&frame);
    root.layout().expect("layout");
    let activated = InputEvent::new(InputKind::Activated, 1);
    window_input(&root.content_root(), &activated).expect("activate window");
    Frame::navigate(&frame, first_type, None).expect("navigate first");
    Frame::navigate(&frame, second_type, None).expect("navigate second");
    root.layout().expect("layout");
    root.pump();
    let second_button =
        SECOND_PAGE_FIRST_BUTTON.with(|slot| slot.borrow().clone()).expect("second button");
    assert!(
        UIElement::focus(&second_button, FocusState::Programmatic),
        "the second page's first button takes focus"
    );
    root.pump();

    let token = FocusManager::add_handler(
        EventIndex(EVENT_FOCUSMANAGER_GETTINGFOCUS),
        on_fm_getting_focus,
        std::ptr::null_mut(),
        None,
    );
    Frame::go_back(&frame).expect("go back");
    root.layout().expect("layout");
    root.pump();
    FocusManager::remove_handler(token);

    let sequence = FOCUS_SEQUENCE.with(|sequence| sequence.borrow().clone());
    assert_eq!(
        sequence,
        vec![None, Some("FirstPageFirstButton".to_string())],
        "focus clears on the old page and moves to the restored page's first button"
    );
}

/// The outer `ToggleButton`s and the frame of the `When_Page_Navigates_*_Outer_*` rows.
struct OuterCase {
    before: bool,
    after: bool,
    /// `true`: navigate first then second, focus the second page and `GoBack`; `false`: focus
    /// the first page and navigate to the second.
    back: bool,
    /// `When_Page_Navigates_Focus_Outside_Frame`: the outer button has focus, not the page.
    focus_outer: bool,
}

fn named_toggle_button(name: &str) -> Strong<DependencyObject> {
    let button = uno_element::buttons::ToggleButton::create();
    button
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME), Value::Str(name.into()))
        .expect("toggle button name");
    button
}

/// Runs one `When_Page_Navigates_*` row with outer focus stops and returns the
/// `FocusManager.GettingFocus` sequence the navigation raised (`AssertNavigationFocusSequence`).
fn run_outer_case(prefix: &str, case: OuterCase) -> Vec<Option<String>> {
    reset();
    let first_type = register_page_subclass_with(
        &format!("Uno.Element.FrameTests.{prefix}First"),
        &NO_OVERRIDES,
        Some(created_two_button_first),
    );
    let second_type = register_page_subclass_with(
        &format!("Uno.Element.FrameTests.{prefix}Second"),
        &NO_OVERRIDES,
        Some(created_two_button_second),
    );
    let root = window();
    let panel = StackPanel::create();
    let frame = Frame::create();
    let children = Panel::children(&panel).expect("stack panel children");
    let outer = named_toggle_button("OuterButton");
    if case.before {
        UIElementCollection::append(&children, Value::Object(outer.clone())).expect("outer");
    }
    UIElementCollection::append(&children, Value::Object(frame.clone())).expect("frame");
    if case.after {
        let after = named_toggle_button("OuterButtonAfter");
        UIElementCollection::append(&children, Value::Object(after)).expect("outer after");
    }
    root.set_content(&panel);
    root.layout().expect("layout");
    let activated = InputEvent::new(InputKind::Activated, 1);
    window_input(&root.content_root(), &activated).expect("activate window");

    Frame::navigate(&frame, first_type, None).expect("navigate first");
    if case.back {
        Frame::navigate(&frame, second_type, None).expect("navigate second");
    }
    root.layout().expect("layout");
    root.pump();
    let target = if case.focus_outer {
        outer
    } else if case.back {
        SECOND_PAGE_FIRST_BUTTON.with(|slot| slot.borrow().clone()).expect("second button")
    } else {
        FIRST_PAGE_FIRST_BUTTON.with(|slot| slot.borrow().clone()).expect("first button")
    };
    assert!(UIElement::focus(&target, FocusState::Programmatic), "the start element takes focus");
    root.pump();

    let token = FocusManager::add_handler(
        EventIndex(EVENT_FOCUSMANAGER_GETTINGFOCUS),
        on_fm_getting_focus,
        std::ptr::null_mut(),
        None,
    );
    if case.back {
        Frame::go_back(&frame).expect("go back");
    } else {
        Frame::navigate(&frame, second_type, None).expect("navigate second");
    }
    root.layout().expect("layout");
    root.pump();
    FocusManager::remove_handler(token);
    FOCUS_SEQUENCE.with(|sequence| sequence.borrow().clone())
}

fn names(expected: &[&str]) -> Vec<Option<String>> {
    expected.iter().map(|name| Some((*name).to_string())).collect()
}

/// `Given_FocusManager.When_Page_Navigates_Focus_With_Outer_Before`: the page's focused button
/// leaves with the page, so focus moves to the next focusable element outside it, wrapping to
/// the outer button before the frame; the new page then keeps its hands off focus.
#[test]
fn when_page_navigates_focus_with_outer_before() {
    let sequence = run_outer_case(
        "OuterBefore",
        OuterCase { before: true, after: false, back: false, focus_outer: false },
    );
    assert_eq!(sequence, names(&["OuterButton"]));
}

/// `Given_FocusManager.When_Page_Navigates_Focus_Outside_Frame`: focus outside the frame is
/// left alone.
#[test]
fn when_page_navigates_focus_outside_frame() {
    let sequence = run_outer_case(
        "OutsideFrame",
        OuterCase { before: true, after: false, back: false, focus_outer: true },
    );
    assert_eq!(sequence, names(&[]));
}

/// `Given_FocusManager.When_Page_Navigates_Focus_With_Outer_After`: focus moves forward to the
/// first focus stop after the frame, not back to the start of the window.
#[test]
fn when_page_navigates_focus_with_outer_after() {
    let sequence = run_outer_case(
        "OuterAfter",
        OuterCase { before: true, after: true, back: false, focus_outer: false },
    );
    assert_eq!(sequence, names(&["OuterButtonAfter"]));
}

/// `Given_FocusManager.When_Page_Navigates_Back_With_Outer_Before` (upstream `[Ignore]`d as
/// flaky on CI, uno#9080; deterministic here).
#[test]
fn when_page_navigates_back_with_outer_before() {
    let sequence = run_outer_case(
        "BackOuterBefore",
        OuterCase { before: true, after: false, back: true, focus_outer: false },
    );
    assert_eq!(sequence, names(&["OuterButton"]));
}

/// `Given_FocusManager.When_Page_Navigates_Back_With_Outer_After`.
#[test]
fn when_page_navigates_back_with_outer_after() {
    let sequence = run_outer_case(
        "BackOuterAfter",
        OuterCase { before: true, after: true, back: true, focus_outer: false },
    );
    assert_eq!(sequence, names(&["OuterButtonAfter"]));
}

fn created_navigates_on_ctor(page: &Strong<DependencyObject>) {
    let _ = page;
    let frame = CTOR_FRAME.with(|slot| slot.borrow().clone());
    if let Some(frame) = frame {
        let target = TypeIndex(CTOR_SECOND.with(Cell::get));
        let ignored = Frame::navigate(&frame, target, None).is_ok_and(|ran| !ran);
        CTOR_IGNORED.with(|flag| flag.set(ignored));
    }
}

#[test]
fn when_page_ctor_navigates() {
    reset();
    let first = register_page_subclass_with(
        "Uno.Element.FrameTests.CtorNavigateFirst",
        &NO_OVERRIDES,
        Some(created_navigates_on_ctor),
    );
    let second = register_page_subclass("Uno.Element.FrameTests.CtorNavigateSecond", &NO_OVERRIDES);
    let frame = Frame::create();
    add_frame_handlers(&frame);
    CTOR_FRAME.with(|slot| *slot.borrow_mut() = Some(frame.clone()));
    CTOR_SECOND.with(|slot| slot.set(second.0));

    let ran = Frame::navigate(&frame, first, None).expect("outer navigation");
    assert!(ran);
    assert_eq!(
        page_content(&frame).type_index(),
        first,
        "the re-entrant Navigate from the page constructor was ignored"
    );
    assert!(CTOR_IGNORED.with(Cell::get));
    assert_eq!(
        events(),
        vec![
            format!("navigating:{}", first.0),
            format!("navigated:{}:0:Null", first.0),
        ],
        "Navigating and Navigated fire once for the outer navigation"
    );
}

extern "C" fn on_page_loaded_navigate(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let frame = LOADED_FRAME.with(|slot| slot.borrow().clone());
    if let Some(frame) = frame {
        let target = TypeIndex(LOADED_TARGET.with(Cell::get));
        let _ = Frame::navigate(&frame, target, None);
    }
}

#[test]
fn when_page_loaded_navigates_without_yield() {
    reset();
    let first = register_page_subclass("Uno.Element.FrameTests.LoadedNavigateFirst", &NO_OVERRIDES);
    let second = register_page_subclass("Uno.Element.FrameTests.LoadedNavigateSecond", &NO_OVERRIDES);
    let root = window();
    let frame = Frame::create();
    add_frame_handlers(&frame);
    root.set_content(&frame);
    root.layout().expect("layout");
    Frame::navigate(&frame, first, None).expect("navigate first");
    let page = page_content(&frame);
    LOADED_FRAME.with(|slot| *slot.borrow_mut() = Some(frame.clone()));
    LOADED_TARGET.with(|slot| slot.set(second.0));
    UIElement::add_handler(
        &page,
        EventIndex(EVENT_FRAMEWORKELEMENT_LOADED),
        on_page_loaded_navigate,
        std::ptr::null_mut(),
        None,
        false,
    );
    root.layout().expect("layout");
    root.pump();

    assert_eq!(
        page_content(&frame).type_index(),
        second,
        "the Loaded handler navigates to the second page"
    );
    assert_eq!(
        events(),
        vec![
            format!("navigating:{}", first.0),
            format!("navigated:{}:0:Null", first.0),
            format!("navigating:{}", second.0),
            format!("navigated:{}:0:Null", second.0),
        ]
    );
}

extern "C" fn on_page_frame_changed(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    change: *const PropertyChange,
) {
    let change = unsafe { &*change };
    let side = |value: &Value| if *value == Value::Null { "null" } else { "frame" };
    log(format!("frame:{}->{}", side(&change.old_value), side(&change.new_value)));
}

/// A page does not keep its frame: WinUI stores `Page.Frame` weakly
/// (`CDependencyObject::IsDependencyPropertyWeakRef`, PropertySystem.cpp:128-162), and Uno gives
/// the property `WeakStorage`. The frame keeps its page, its cache and its history.
#[test]
fn when_frame_is_dropped_its_pages_go_with_it() {
    reset();
    let other = register_page_subclass("Uno.Element.FrameTests.DropOther", &SOURCE_TYPE_OVERRIDES);
    for (name, created) in [
        ("Uno.Element.FrameTests.DropDisabled", None),
        ("Uno.Element.FrameTests.DropRequired", Some(created_required as fn(&Strong<DependencyObject>))),
        ("Uno.Element.FrameTests.DropEnabled", Some(created_enabled)),
    ] {
        let page = register_page_subclass_with(name, &SOURCE_TYPE_OVERRIDES, created);
        let steps: [&[&str]; 2] = [&["page"], &["page", "other", "back", "forward", "back", "page", "other"]];
        for steps in steps {
            let frame = Frame::create();
            let mut watched = vec![frame.downgrade()];
            for step in steps {
                match *step {
                    "back" => Frame::go_back(&frame).expect("back"),
                    "forward" => Frame::go_forward(&frame).expect("forward"),
                    target => {
                        Frame::navigate(&frame, if target == "page" { page } else { other }, None).expect("navigate");
                    }
                }
                let content = page_content(&frame);
                assert!(Page::frame(&content).is_some_and(|found| found.ptr_eq(&frame)), "{name}: {step}");
                watched.push(content.downgrade());
            }
            drop(frame);
            let alive = watched.iter().filter(|object| object.upgrade().is_some()).count();
            assert_eq!(alive, 0, "{name} after {steps:?}: a frame or a page is still there");
        }
    }
}

/// The other way round: a page that the app holds longer than its frame answers null.
#[test]
fn when_page_outlives_its_frame_then_frame_is_null() {
    reset();
    let ty = register_page_subclass("Uno.Element.FrameTests.Outlives", &NO_OVERRIDES);
    let frame = Frame::create();
    Frame::navigate(&frame, ty, None).expect("navigate");
    let page = page_content(&frame);
    drop(frame);
    assert!(Page::frame(&page).is_none());
    assert_eq!(page.get_value(PropertyIndex(PROP_PAGE_FRAME)), Value::Null);
    let next = Frame::create();
    Page::set_frame(&page, Some(&next)).expect("another frame");
    assert!(Page::frame(&page).is_some_and(|found| found.ptr_eq(&next)));
}

#[test]
fn when_page_frame_changes_then_each_change_is_heard_once() {
    reset();
    let page = Page::create();
    let property = PropertyIndex(PROP_PAGE_FRAME);
    page.register_property_changed_callback(property, on_page_frame_changed, std::ptr::null_mut());
    let (one, two) = (Frame::create(), Frame::create());
    for frame in [Some(&one), Some(&one), Some(&two), None] {
        Page::set_frame(&page, frame).expect("Frame");
    }
    assert_eq!(events(), ["frame:null->frame", "frame:frame->frame", "frame:frame->null"]);
    Page::set_frame(&page, Some(&one)).expect("Frame");
    assert!(matches!(page.read_local_value(property), LocalValue::Value(Value::Object(found)) if found.ptr_eq(&one)));
    page.clear_value(property).expect("clear");
    assert!(Page::frame(&page).is_none());
}
