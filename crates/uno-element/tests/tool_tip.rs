//! ToolTip / ToolTipService tests (TREE-08): code-built trees driven through `window_input`
//! and the dispatcher clock (D-02, D-11, D-17).
//!
//! Written from WinUI `ToolTipService_Partial.cpp` (`RegisterToolTip`, `OnOwnerEnterInternal`,
//! `GetInitialShowDelay`, `OpenAutomaticToolTip`, `CloseToolTipInternal`) and
//! `ToolTip_Partial.cpp` (`OnIsOpenChanged`, `PerformMousePlacementWithPopup`,
//! `PerformNonMousePlacementWithPopup`, `ToolTipPositioning::QueryRelativePosition`) first; the
//! Uno `Given_ToolTip` cases that need only what Phase 5 built are ported at the end under
//! their mapped names.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_element::{
    Border, ContentControl, ContentRoot, EventIndex, FocusState, Grid, Panel, Popup,
    RoutedEventArgs, TextBlock, ToolTip, UIElement, UIElementCollection, VisualTreeHelper,
    get_actual_tool_tip, get_tool_tip, set_tool_tip, window_input,
};
use uno_props::events::EventList;
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_LEFT_BUTTON,
};
use uno_host::services::{
    HOST_SERVICES_ABI_VERSION, HOST_SERVICES_V1_SIZE, HostServices, install, uninstall,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_POINTERPRESSED, PROP_BORDER_BACKGROUND, PROP_CONTROL_ISENABLED,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_UIELEMENT_VISIBILITY,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_types::{SizeF, Thickness};

const TS: u64 = 1_000_000;

// ---- host hover-time source ----

extern "C" fn hover_400(_: *mut c_void) -> u32 {
    400
}

extern "C" fn hover_1000(_: *mut c_void) -> u32 {
    1000
}

fn install_hover(callback: extern "C" fn(*mut c_void) -> u32) {
    install(HostServices {
        size: HOST_SERVICES_V1_SIZE,
        abi_version: HOST_SERVICES_ABI_VERSION,
        ctx: std::ptr::null_mut(),
        request_frame: None,
        set_cursor: None,
        set_pointer_capture: None,
        set_ime_state: None,
        get_hover_time_ms: Some(callback),
        ..HostServices::EMPTY
    })
    .expect("install host services");
}

// ---- tree and input helpers ----

fn window(width: f32, height: f32) -> support::TestRoot {
    support::TestRoot::new(
        SizeF {
            width,
            height,
        },
        1.0,
    )
}

fn fixed_border(x: f64, y: f64, width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    border
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(SolidColorBrush::create()),
        )
        .expect("background");
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_thickness(
        &border,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left: x,
            top: y,
            right: 0.0,
            bottom: 0.0,
        },
    );
    border
}

fn fixed_control(x: f64, y: f64, width: f64, height: f64) -> Strong<DependencyObject> {
    let control = ContentControl::create();
    support::set_f64(&control, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&control, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    support::set_enum(&control, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&control, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_thickness(
        &control,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left: x,
            top: y,
            right: 0.0,
            bottom: 0.0,
        },
    );
    control
}

fn send(root: &support::TestRoot, event: &InputEvent<'_>) {
    window_input(&root.content_root(), event).expect("valid input event");
}

fn mouse_move(root: &support::TestRoot, x: f64, y: f64, t_ns: u64) {
    send(
        root,
        &support::pointer_event(InputKind::PointerMove, 1, PointerDeviceKind::Mouse, x, y, t_ns),
    );
}

fn mouse_down(root: &support::TestRoot, x: f64, y: f64, t_ns: u64) {
    send(
        root,
        &support::pointer_event(InputKind::PointerDown, 1, PointerDeviceKind::Mouse, x, y, t_ns)
            .with_flags(UNO_INPUT_FLAG_LEFT_BUTTON),
    );
}

fn mouse_up(root: &support::TestRoot, x: f64, y: f64, t_ns: u64) {
    send(
        root,
        &support::pointer_event(InputKind::PointerUp, 1, PointerDeviceKind::Mouse, x, y, t_ns),
    );
}

fn touch_event(kind: InputKind, x: f64, y: f64, t_ns: u64) -> InputEvent<'static> {
    support::pointer_event(kind, 7, PointerDeviceKind::Touch, x, y, t_ns).with_flags(
        UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON,
    )
}

fn touch_down(root: &support::TestRoot, x: f64, y: f64, t_ns: u64) {
    send(root, &touch_event(InputKind::PointerDown, x, y, t_ns));
}

fn touch_cancel(root: &support::TestRoot, x: f64, y: f64, t_ns: u64) {
    send(root, &touch_event(InputKind::PointerCancel, x, y, t_ns));
}

fn key_down(root: &support::TestRoot, key: u32, t_ns: u64) {
    send(
        root,
        &InputEvent::new(InputKind::KeyDown, t_ns).with_key(key, 0x01, 1),
    );
}

fn send_window_event(root: &support::TestRoot, kind: InputKind, t_ns: u64) {
    send(root, &InputEvent::new(kind, t_ns));
}

fn open_popups(root: &support::TestRoot) -> Vec<Strong<DependencyObject>> {
    VisualTreeHelper::get_open_popups(&root.content_root())
}

/// The popup whose child is a `ToolTip`, if one is open.
fn open_tooltip_popup(root: &support::TestRoot) -> Option<Strong<DependencyObject>> {
    open_popups(root).into_iter().find(|popup| {
        Popup::child(popup).is_some_and(|child| ToolTip::is_tool_tip(&child))
    })
}

/// The `ToolTip` object shown by an open popup.
fn open_tooltip(root: &support::TestRoot) -> Option<Strong<DependencyObject>> {
    let popup = open_tooltip_popup(root)?;
    Popup::child(&popup)
}

/// The text of a tooltip's code-built `TextBlock` content.
fn tooltip_text(tooltip: &DependencyObject) -> String {
    match ContentControl::content(tooltip) {
        Value::Object(block) if block.type_index().0 == uno_meta::tables::TYPE_TEXTBLOCK => {
            match TextBlock::text(&block) {
                Value::Str(text) => text.to_string(),
                _ => String::new(),
            }
        }
        _ => String::new(),
    }
}

fn popup_offsets(root: &support::TestRoot) -> (f64, f64) {
    let popup = open_tooltip_popup(root).expect("an open tooltip popup");
    (
        Popup::horizontal_offset(&popup),
        Popup::vertical_offset(&popup),
    )
}

thread_local! {
    static OPENED: Cell<u32> = const { Cell::new(0) };
    static CLOSED: Cell<u32> = const { Cell::new(0) };
    static PRESSED_SOURCES: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

fn addr(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn handler_count(owner: &DependencyObject) -> usize {
    owner
        .event_list::<EventList, _>(|list| list.records.len())
        .unwrap_or(0)
}

fn visibility_observers(owner: &DependencyObject) -> usize {
    owner.property_changed_callback_count(PropertyIndex(PROP_UIELEMENT_VISIBILITY))
}

fn enabled_observers(owner: &DependencyObject) -> usize {
    owner.property_changed_callback_count(PropertyIndex(PROP_CONTROL_ISENABLED))
}

fn take_pressed_sources() -> Vec<usize> {
    PRESSED_SOURCES.with(|sources| std::mem::take(&mut *sources.borrow_mut()))
}

extern "C" fn record_press(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let source = args.original_source().map(|source| addr(source)).unwrap_or(0);
    PRESSED_SOURCES.with(|sources| sources.borrow_mut().push(source));
}

extern "C" fn count_opened(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    OPENED.with(|count| count.set(count.get() + 1));
}

extern "C" fn count_closed(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    CLOSED.with(|count| count.set(count.get() + 1));
}

fn reset_events() {
    OPENED.with(|count| count.set(0));
    CLOSED.with(|count| count.set(0));
}

fn watch_tooltip(tooltip: &Strong<DependencyObject>) {
    ToolTip::add_opened_handler(tooltip, count_opened, std::ptr::null_mut(), None);
    ToolTip::add_closed_handler(tooltip, count_closed, std::ptr::null_mut(), None);
}

fn opened_count() -> u32 {
    OPENED.with(|count| count.get())
}

fn closed_count() -> u32 {
    CLOSED.with(|count| count.get())
}

// ---- Task 1: the tracer ----

#[test]
fn tracer_mouse_hover_opens_tooltip_after_delay_and_closes_on_exit() {
    install_hover(hover_400);
    reset_events();
    let root = window(400.0, 300.0);
    let border = fixed_border(50.0, 50.0, 100.0, 50.0);
    root.set_content(&border);
    root.layout().expect("layout");
    set_tool_tip(&border, Value::Str("Hello".into())).expect("set ToolTip");

    let tooltip = get_actual_tool_tip(&border).expect("the wrapper ToolTip");
    assert!(ToolTip::is_tool_tip(&tooltip));
    assert_eq!(tooltip_text(&tooltip), "Hello", "string shown through a TextBlock");
    watch_tooltip(&tooltip);

    // Mouse rests over the border at t=0.
    mouse_move(&root, 100.0, 75.0, 0);
    root.pump_at(799 * TS);
    assert!(open_popups(&root).is_empty(), "no popup before the 800ms delay");
    assert!(!ToolTip::is_open(&tooltip));
    assert_eq!(opened_count(), 0);

    root.pump_at(800 * TS);
    let popups = open_popups(&root);
    assert_eq!(popups.len(), 1, "one open popup at 800ms");
    let popup = &popups[0];
    let child = Popup::child(popup).expect("popup child");
    assert!(child.ptr_eq(&tooltip), "the popup hosts the ToolTip");
    assert_eq!(tooltip_text(&child), "Hello");
    assert!(ToolTip::is_open(&tooltip));
    assert_eq!(opened_count(), 1, "Opened raised once");
    let (horizontal, vertical) = popup_offsets(&root);
    // Default Placement is Top with the mouse default offset (20): the tooltip docks at the
    // pointer and sits above it (ToolTip_Partial.cpp:1169-1193, 1224-1258).
    assert_eq!(horizontal, 100.0, "placed at the pointer x");
    assert_eq!(vertical, 75.0 - 20.0, "placed above the pointer by the mouse offset");
    assert!(
        (0.0..=400.0).contains(&horizontal) && (0.0..=300.0).contains(&vertical),
        "inside the root bounds"
    );

    // The pointer leaves the border: the tooltip closes.
    mouse_move(&root, 300.0, 200.0, 800 * TS);
    assert!(open_popups(&root).is_empty(), "closed when the pointer leaves");
    assert!(!ToolTip::is_open(&tooltip));
    assert_eq!(closed_count(), 1, "Closed raised once");
    uninstall();
}

// ---- Task 2: input-mode timing, close triggers, single-open rule, programmatic IsOpen ----

fn border_owner(root: &support::TestRoot, x: f64, y: f64, width: f64, height: f64) -> Strong<DependencyObject> {
    let border = fixed_border(x, y, width, height);
    root.set_content(&border);
    root.layout().expect("layout");
    border
}

#[test]
fn keyboard_focus_opens_tooltip_after_keyboard_delay() {
    install_hover(hover_400);
    reset_events();
    let root = window(400.0, 300.0);
    let owner = fixed_control(100.0, 100.0, 100.0, 40.0);
    root.set_content(&owner);
    root.layout().expect("layout");
    set_tool_tip(&owner, Value::Str("tip".into())).expect("set ToolTip");
    let tooltip = get_actual_tool_tip(&owner).expect("tooltip");
    watch_tooltip(&tooltip);

    assert!(UIElement::focus(&owner, FocusState::Keyboard), "keyboard focus");
    support::drain_posted_work();
    root.pump_at(799 * TS);
    assert!(open_popups(&root).is_empty(), "no popup before 2 x 400ms");
    root.pump_at(800 * TS);
    assert_eq!(open_popups(&root).len(), 1, "opened after 2 x 400ms");
    assert_eq!(opened_count(), 1);
    let (_, vertical) = popup_offsets(&root);
    // Keyboard placement falls back to Top and sits above the target.
    assert!(vertical < 100.0, "placed above the owner, got {vertical}");
    uninstall();
}

#[test]
fn programmatic_and_pointer_focus_do_not_open_tooltip() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let panel = Grid::create();
    let owner = fixed_control(50.0, 50.0, 100.0, 40.0);
    let other = fixed_control(50.0, 150.0, 100.0, 40.0);
    support::append_child(&panel, &owner);
    support::append_child(&panel, &other);
    root.set_content(&panel);
    root.layout().expect("layout");
    set_tool_tip(&owner, Value::Str("tip".into())).expect("set ToolTip");
    let tooltip = get_actual_tool_tip(&owner).expect("tooltip");

    assert!(UIElement::focus(&owner, FocusState::Programmatic), "programmatic focus");
    root.pump_at(1000 * TS);
    assert!(open_popups(&root).is_empty(), "programmatic focus does not open a tooltip");

    assert!(UIElement::focus(&other, FocusState::Keyboard), "focus other");
    assert!(UIElement::focus(&owner, FocusState::Pointer), "pointer focus");
    root.pump_at(2000 * TS);
    assert!(open_popups(&root).is_empty(), "pointer focus does not open a tooltip");
    assert!(!ToolTip::is_open(&tooltip));
    uninstall();
}

#[test]
fn touch_pointer_opens_tooltip_after_single_delay_and_closes_on_release() {
    install_hover(hover_400);
    reset_events();
    let root = window(400.0, 300.0);
    let border = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    set_tool_tip(&border, Value::Str("tip".into())).expect("set ToolTip");
    let tooltip = get_actual_tool_tip(&border).expect("tooltip");
    watch_tooltip(&tooltip);

    touch_down(&root, 100.0, 75.0, 0);
    root.pump_at(399 * TS);
    assert!(open_popups(&root).is_empty(), "no popup before 1 x 400ms");
    root.pump_at(400 * TS);
    assert_eq!(open_popups(&root).len(), 1, "touch opens after 1 x 400ms");
    assert_eq!(opened_count(), 1);

    // Pointer canceled closes the tooltip.
    touch_cancel(&root, 100.0, 75.0, 400 * TS);
    assert!(open_popups(&root).is_empty(), "closed on pointer cancel");
    assert_eq!(closed_count(), 1);

    // Past the between-show window, a touch release (which exits the touch pointer) closes it.
    root.pump_at(700 * TS);
    touch_down(&root, 100.0, 75.0, 700 * TS);
    root.pump_at(1100 * TS);
    assert_eq!(open_popups(&root).len(), 1, "touch reopens");
    send(
        &root,
        &touch_event(InputKind::PointerUp, 100.0, 75.0, 1100 * TS).with_flags(UNO_INPUT_FLAG_IN_CONTACT),
    );
    assert!(open_popups(&root).is_empty(), "closed on touch release");
    assert_eq!(closed_count(), 2);
    uninstall();
}

#[test]
fn host_hover_time_1000_scales_mouse_delay_to_2000() {
    install_hover(hover_1000);
    let root = window(400.0, 300.0);
    let border = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    set_tool_tip(&border, Value::Str("tip".into())).expect("set ToolTip");
    let tooltip = get_actual_tool_tip(&border).expect("tooltip");

    mouse_move(&root, 100.0, 75.0, 0);
    root.pump_at(1999 * TS);
    assert!(open_popups(&root).is_empty(), "no popup before 2 x 1000ms");
    root.pump_at(2000 * TS);
    assert_eq!(open_popups(&root).len(), 1, "opened at 2 x 1000ms");
    assert!(ToolTip::is_open(&tooltip));
    uninstall();
}

#[test]
fn no_host_services_uses_400ms_hover_time() {
    uninstall();
    let root = window(400.0, 300.0);
    let border = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    set_tool_tip(&border, Value::Str("tip".into())).expect("set ToolTip");

    mouse_move(&root, 100.0, 75.0, 0);
    root.pump_at(799 * TS);
    assert!(open_popups(&root).is_empty(), "no popup before 800ms");
    root.pump_at(800 * TS);
    assert_eq!(open_popups(&root).len(), 1, "default 400ms hover time");
}

#[test]
fn open_tooltip_closes_after_show_duration() {
    install_hover(hover_400);
    reset_events();
    let root = window(400.0, 300.0);
    let border = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    set_tool_tip(&border, Value::Str("tip".into())).expect("set ToolTip");
    let tooltip = get_actual_tool_tip(&border).expect("tooltip");
    watch_tooltip(&tooltip);

    mouse_move(&root, 100.0, 75.0, 0);
    root.pump_at(800 * TS);
    assert_eq!(open_popups(&root).len(), 1);
    root.pump_at((800 + 4999) * TS);
    assert_eq!(open_popups(&root).len(), 1, "still open before the 5s show duration");
    root.pump_at((800 + 5000) * TS);
    assert!(open_popups(&root).is_empty(), "closed after the 5s show duration");
    assert_eq!(closed_count(), 1);
    uninstall();
}

#[test]
fn between_show_window_shortens_mouse_delay_to_1500ms() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let panel = Grid::create();
    let a = fixed_border(20.0, 50.0, 80.0, 50.0);
    let b = fixed_border(260.0, 50.0, 80.0, 50.0);
    support::append_child(&panel, &a);
    support::append_child(&panel, &b);
    root.set_content(&panel);
    root.layout().expect("layout");
    set_tool_tip(&a, Value::Str("a".into())).expect("tooltip a");
    set_tool_tip(&b, Value::Str("b".into())).expect("tooltip b");
    let tooltip_b = get_actual_tool_tip(&b).expect("tooltip b");
    reset_events();
    watch_tooltip(&tooltip_b);

    // Hover A: full 800ms delay.
    mouse_move(&root, 50.0, 75.0, 0);
    root.pump_at(800 * TS);
    assert_eq!(tooltip_text(&open_tooltip(&root).expect("A open")), "a");

    // Move straight from A to B at 800ms: A closes and B re-shows after 1.5 x 400ms = 600ms.
    mouse_move(&root, 300.0, 75.0, 800 * TS);
    assert_eq!(open_popups(&root).len(), 0, "A closed on leave");
    root.pump_at((800 + 599) * TS);
    assert!(open_popups(&root).is_empty(), "B waits the shortened 600ms");
    root.pump_at((800 + 600) * TS);
    let shown = open_tooltip(&root).expect("B open");
    assert!(shown.ptr_eq(&tooltip_b));
    assert_eq!(opened_count(), 1);

    // Leave B, wait past the 200ms window, hover A: the full 800ms delay applies again.
    mouse_move(&root, 380.0, 250.0, (800 + 600) * TS);
    root.pump_at((800 + 600 + 300) * TS);
    let now = 800 + 600 + 300;
    mouse_move(&root, 50.0, 75.0, now * TS);
    root.pump_at((now + 799) * TS);
    assert!(open_popups(&root).is_empty(), "full delay after the between-show window");
    root.pump_at((now + 800) * TS);
    assert_eq!(open_popups(&root).len(), 1, "A opens after the full delay");
    uninstall();
}

#[test]
fn pointer_press_closes_tooltip_and_cancels_pending_timer() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let border = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    set_tool_tip(&border, Value::Str("tip".into())).expect("set ToolTip");
    let tooltip = get_actual_tool_tip(&border).expect("tooltip");

    mouse_move(&root, 100.0, 75.0, 0);
    root.pump_at(800 * TS);
    assert!(ToolTip::is_open(&tooltip));
    mouse_down(&root, 100.0, 75.0, 800 * TS);
    assert!(!ToolTip::is_open(&tooltip), "press closes the open tooltip");
    assert!(open_popups(&root).is_empty());
    mouse_up(&root, 100.0, 75.0, 800 * TS);

    // Pending show timer: press cancels it.
    mouse_move(&root, 380.0, 250.0, 800 * TS);
    root.pump_at(1000 * TS);
    mouse_move(&root, 100.0, 75.0, 1000 * TS);
    mouse_down(&root, 100.0, 75.0, 1000 * TS);
    root.pump_at(1800 * TS);
    assert!(open_popups(&root).is_empty(), "pending open cancelled by the press");
    uninstall();
}

#[test]
fn any_key_down_closes_tooltip_and_cancels_pending_timer() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let border = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    set_tool_tip(&border, Value::Str("tip".into())).expect("set ToolTip");
    let tooltip = get_actual_tool_tip(&border).expect("tooltip");

    mouse_move(&root, 100.0, 75.0, 0);
    root.pump_at(800 * TS);
    assert!(ToolTip::is_open(&tooltip));
    key_down(&root, 0x41, 800 * TS);
    assert!(!ToolTip::is_open(&tooltip), "a key down closes the open tooltip");

    mouse_move(&root, 380.0, 250.0, 800 * TS);
    root.pump_at(1000 * TS);
    mouse_move(&root, 100.0, 75.0, 1000 * TS);
    key_down(&root, 0x41, 1000 * TS);
    root.pump_at(1800 * TS);
    assert!(open_popups(&root).is_empty(), "pending open cancelled by the key down");
    uninstall();
}

#[test]
fn lost_focus_closes_keyboard_opened_tooltip() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let panel = Grid::create();
    let owner = fixed_control(50.0, 50.0, 100.0, 40.0);
    let other = fixed_control(50.0, 150.0, 100.0, 40.0);
    support::append_child(&panel, &owner);
    support::append_child(&panel, &other);
    root.set_content(&panel);
    root.layout().expect("layout");
    set_tool_tip(&owner, Value::Str("tip".into())).expect("set ToolTip");
    let tooltip = get_actual_tool_tip(&owner).expect("tooltip");

    assert!(UIElement::focus(&owner, FocusState::Keyboard));
    support::drain_posted_work();
    root.pump_at(800 * TS);
    assert!(ToolTip::is_open(&tooltip));
    assert!(UIElement::focus(&other, FocusState::Keyboard));
    support::drain_posted_work();
    assert!(!ToolTip::is_open(&tooltip), "lost focus closes the keyboard-opened tooltip");

    // Pending timer: losing focus cancels it.
    assert!(UIElement::focus(&owner, FocusState::Keyboard));
    support::drain_posted_work();
    assert!(UIElement::focus(&other, FocusState::Keyboard));
    support::drain_posted_work();
    root.pump_at(1600 * TS);
    assert!(open_popups(&root).is_empty(), "pending keyboard tooltip cancelled on lost focus");
    uninstall();
}

#[test]
fn window_deactivated_closes_tooltip_and_cancels_pending_timer() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let border = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    set_tool_tip(&border, Value::Str("tip".into())).expect("set ToolTip");
    let tooltip = get_actual_tool_tip(&border).expect("tooltip");

    mouse_move(&root, 100.0, 75.0, 0);
    root.pump_at(800 * TS);
    assert!(ToolTip::is_open(&tooltip));
    send_window_event(&root, InputKind::Deactivated, 800 * TS);
    assert!(!ToolTip::is_open(&tooltip), "deactivation closes the tooltip");

    mouse_move(&root, 380.0, 250.0, 800 * TS);
    root.pump_at(1000 * TS);
    mouse_move(&root, 100.0, 75.0, 1000 * TS);
    send_window_event(&root, InputKind::Deactivated, 1000 * TS);
    root.pump_at(1800 * TS);
    assert!(open_popups(&root).is_empty(), "pending open cancelled by deactivation");
    uninstall();
}

#[test]
fn pointer_leave_before_delay_cancels_tooltip() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let border = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    set_tool_tip(&border, Value::Str("tip".into())).expect("set ToolTip");

    mouse_move(&root, 100.0, 75.0, 0);
    root.pump_at(400 * TS);
    mouse_move(&root, 300.0, 200.0, 400 * TS);
    root.pump_at(800 * TS);
    assert!(open_popups(&root).is_empty(), "left before the delay: no tooltip");
    root.pump_at(2000 * TS);
    assert!(open_popups(&root).is_empty(), "timer was stopped");
    uninstall();
}

#[test]
fn owner_removed_from_tree_stops_timer_closes_tooltip_and_releases_owner() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let panel = Grid::create();
    let border = fixed_border(50.0, 50.0, 100.0, 50.0);
    support::append_child(&panel, &border);
    root.set_content(&panel);
    root.layout().expect("layout");
    set_tool_tip(&border, Value::Str("tip".into())).expect("set ToolTip");
    let tooltip = get_actual_tool_tip(&border).expect("tooltip");
    let weak_owner = border.downgrade();

    // Open, then remove the owner from the tree.
    mouse_move(&root, 100.0, 75.0, 0);
    root.pump_at(800 * TS);
    assert!(ToolTip::is_open(&tooltip));
    let children = Panel::children(&panel).expect("children");
    assert!(UIElementCollection::remove(
        &children,
        &Value::Object(border.clone())
    ));
    assert!(!ToolTip::is_open(&tooltip), "tooltip closed on owner removal");
    assert!(open_popups(&root).is_empty());
    // The registration stays: only `OnToolTipChanged` ends it (ToolTipService_Partial.cpp:1608-1630).
    assert_eq!(handler_count(&border), 6, "the owner keeps its handlers for its next stay");
    assert!(get_actual_tool_tip(&border).is_some_and(|actual| actual.ptr_eq(&tooltip)));
    drop(border);
    drop(tooltip);
    assert!(weak_owner.upgrade().is_none(), "owner not kept alive");

    // Pending timer: removing the owner stops the timer.
    let pending_owner = fixed_border(50.0, 50.0, 100.0, 50.0);
    support::append_child(&panel, &pending_owner);
    root.layout().expect("layout");
    set_tool_tip(&pending_owner, Value::Str("pending".into())).expect("set ToolTip");
    let weak_pending = pending_owner.downgrade();
    mouse_move(&root, 380.0, 250.0, 800 * TS);
    mouse_move(&root, 100.0, 75.0, 800 * TS);
    let children = Panel::children(&panel).expect("children");
    assert!(UIElementCollection::remove(
        &children,
        &Value::Object(pending_owner.clone())
    ));
    root.pump_at(1600 * TS);
    assert!(open_popups(&root).is_empty(), "pending open cancelled on owner removal");
    drop(pending_owner);
    assert!(weak_pending.upgrade().is_none(), "pending owner not kept alive");
    uninstall();
}

#[test]
fn owner_collapsed_or_disabled_closes_tooltip_and_cancels_timer() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let owner = fixed_control(50.0, 50.0, 100.0, 40.0);
    // A hit-testable content so the pointer enters the ContentControl owner.
    let hit_area = fixed_border(0.0, 0.0, 100.0, 40.0);
    ContentControl::set_content(&owner, Value::Object(hit_area)).expect("content");
    root.set_content(&owner);
    root.layout().expect("layout");
    set_tool_tip(&owner, Value::Str("tip".into())).expect("set ToolTip");
    let tooltip = get_actual_tool_tip(&owner).expect("tooltip");

    mouse_move(&root, 100.0, 70.0, 0);
    root.pump_at(800 * TS);
    assert!(ToolTip::is_open(&tooltip));
    support::set_visibility(&owner, false);
    assert!(!ToolTip::is_open(&tooltip), "collapsing the owner closes the tooltip");
    assert!(open_popups(&root).is_empty());

    // Pending timer cancelled by collapse.
    support::set_visibility(&owner, true);
    mouse_move(&root, 380.0, 250.0, 800 * TS);
    root.pump_at(1200 * TS);
    mouse_move(&root, 100.0, 70.0, 1200 * TS);
    support::set_visibility(&owner, false);
    root.pump_at(2000 * TS);
    assert!(open_popups(&root).is_empty(), "collapse cancelled the pending open");

    // Disabling the owner closes the tooltip.
    support::set_visibility(&owner, true);
    mouse_move(&root, 380.0, 250.0, 2000 * TS);
    root.pump_at(2300 * TS);
    mouse_move(&root, 100.0, 70.0, 2300 * TS);
    root.pump_at(3100 * TS);
    assert!(ToolTip::is_open(&tooltip), "reopened");
    owner
        .set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false))
        .expect("disable");
    assert!(!ToolTip::is_open(&tooltip), "disabling the owner closes the tooltip");
    owner
        .set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true))
        .expect("enable");
    uninstall();
}

#[test]
fn clearing_or_replacing_tooltip_closes_old_and_removes_handlers() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let border = border_owner(&root, 50.0, 50.0, 100.0, 50.0);

    let base_handlers = handler_count(&border);
    let base_visibility = visibility_observers(&border);
    let base_enabled = enabled_observers(&border);
    set_tool_tip(&border, Value::Str("a".into())).expect("set ToolTip");
    let old_tooltip = get_actual_tool_tip_helper(&border);
    mouse_move(&root, 100.0, 75.0, 0);
    root.pump_at(800 * TS);
    assert!(ToolTip::is_open(&old_tooltip));

    // Replacing the value closes the open tooltip and keeps a single handler set.
    set_tool_tip(&border, Value::Str("b".into())).expect("replace ToolTip");
    assert!(!ToolTip::is_open(&old_tooltip), "old tooltip closed on replace");
    assert!(open_popups(&root).is_empty());
    let new_tooltip = get_actual_tool_tip(&border).expect("new tooltip");
    assert!(!new_tooltip.ptr_eq(&old_tooltip));
    assert_eq!(tooltip_text(&new_tooltip), "b");
    // Six owner handlers plus the service's root-visual PointerMoved handler (this border is
    // the root visual; the root handler stays attached, as in WinUI).
    assert_eq!(handler_count(&border), base_handlers + 7, "six owner handlers");
    assert_eq!(visibility_observers(&border), base_visibility + 1);
    assert_eq!(enabled_observers(&border), base_enabled + 1);

    // Clearing the attached property removes every owner handler and observer.
    set_tool_tip(&border, Value::Null).expect("clear ToolTip");
    assert!(matches!(get_tool_tip(&border), Value::Null));
    assert_eq!(handler_count(&border), base_handlers + 1);
    assert_eq!(visibility_observers(&border), base_visibility);
    assert_eq!(enabled_observers(&border), base_enabled);

    // 100 set/clear cycles do not grow the handler count.
    for index in 0..100 {
        set_tool_tip(&border, Value::Str(format!("v{index}").into())).expect("set");
        set_tool_tip(&border, Value::Null).expect("clear");
    }
    assert_eq!(handler_count(&border), base_handlers + 1, "no handler growth across cycles");
    assert_eq!(visibility_observers(&border), base_visibility);
    assert_eq!(enabled_observers(&border), base_enabled);
    uninstall();
}

fn get_actual_tool_tip_helper(owner: &DependencyObject) -> Strong<DependencyObject> {
    get_actual_tool_tip(owner).expect("tooltip")
}

#[test]
fn nested_owners_show_innermost_tooltip() {
    install_hover(hover_400);
    reset_events();
    let root = window(400.0, 300.0);
    let panel = Grid::create();
    let outer = fixed_border(50.0, 50.0, 200.0, 100.0);
    let inner = fixed_border(100.0, 75.0, 50.0, 40.0);
    support::append_child(&panel, &outer);
    support::append_child(&panel, &inner);
    root.set_content(&panel);
    root.layout().expect("layout");
    set_tool_tip(&outer, Value::Str("outer".into())).expect("outer tooltip");
    set_tool_tip(&inner, Value::Str("inner".into())).expect("inner tooltip");
    let outer_tooltip = get_actual_tool_tip(&outer).expect("outer wrapper");
    let inner_tooltip = get_actual_tool_tip(&inner).expect("inner wrapper");

    mouse_move(&root, 120.0, 90.0, 0);
    root.pump_at(800 * TS);
    let shown = open_tooltip(&root).expect("inner tooltip open");
    assert!(shown.ptr_eq(&inner_tooltip), "the innermost owner's tooltip is shown");
    assert_eq!(tooltip_text(&shown), "inner");
    assert!(!ToolTip::is_open(&outer_tooltip));

    // Moving back to the outer owner (after leaving the inner one) re-enters it from the
    // nested owners list and shows the outer tooltip.
    mouse_move(&root, 60.0, 60.0, 800 * TS);
    assert!(!ToolTip::is_open(&inner_tooltip), "inner tooltip closed");
    root.pump_at((800 + 600) * TS);
    let shown = open_tooltip(&root).expect("outer tooltip open");
    assert!(shown.ptr_eq(&outer_tooltip), "outer owner re-entered");
    assert_eq!(tooltip_text(&shown), "outer");
    uninstall();
}

#[test]
fn single_open_rule_opening_second_tooltip_closes_first() {
    install_hover(hover_400);
    reset_events();
    let root = window(400.0, 300.0);
    let panel = Grid::create();
    let a = fixed_border(20.0, 50.0, 80.0, 50.0);
    let b = fixed_border(260.0, 50.0, 80.0, 50.0);
    support::append_child(&panel, &a);
    support::append_child(&panel, &b);
    root.set_content(&panel);
    root.layout().expect("layout");
    set_tool_tip(&a, Value::Str("a".into())).expect("tooltip a");
    set_tool_tip(&b, Value::Str("b".into())).expect("tooltip b");
    let tooltip_a = get_actual_tool_tip(&a).expect("wrapper a");
    let tooltip_b = get_actual_tool_tip(&b).expect("wrapper b");
    watch_tooltip(&tooltip_a);
    watch_tooltip(&tooltip_b);

    ToolTip::set_is_open(&tooltip_a, true).expect("open a");
    assert!(ToolTip::is_open(&tooltip_a));
    ToolTip::set_is_open(&tooltip_b, true).expect("open b");
    assert!(!ToolTip::is_open(&tooltip_a), "opening B closes A");
    assert!(ToolTip::is_open(&tooltip_b));
    let popups = open_popups(&root);
    assert_eq!(popups.len(), 1, "only one tooltip popup open");
    assert!(
        Popup::child(&popups[0]).is_some_and(|child| child.ptr_eq(&tooltip_b)),
        "the open popup hosts B"
    );
    assert_eq!(opened_count(), 2);
    assert_eq!(closed_count(), 1);
    ToolTip::set_is_open(&tooltip_b, false).expect("close b");
    uninstall();
}

#[test]
fn programmatic_is_open_opens_and_closes_with_events_and_placement_target() {
    install_hover(hover_400);
    reset_events();
    let root = window(400.0, 300.0);
    let target = border_owner(&root, 100.0, 100.0, 100.0, 40.0);

    let tooltip = ToolTip::create();
    let content = Border::create();
    content
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(SolidColorBrush::create()),
        )
        .expect("background");
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_WIDTH, 80.0);
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    let _ = ContentControl::set_content(&tooltip, Value::Object(content));
    ToolTip::set_placement_target(&tooltip, Some(&target)).expect("PlacementTarget");
    ToolTip::set_placement(&tooltip, uno_element::tool_tip::PLACEMENT_BOTTOM).expect("Placement");
    watch_tooltip(&tooltip);

    ToolTip::set_is_open(&tooltip, true).expect("open");
    assert!(ToolTip::is_open(&tooltip), "opened at once");
    assert_eq!(opened_count(), 1);
    assert_eq!(open_popups(&root).len(), 1);
    let (horizontal, vertical) = popup_offsets(&root);
    // Bottom placement under the target at (100, 100, 100, 40) for an 80-wide tooltip:
    // y = 140, centered x = 100 + 50 - 40 = 110.
    assert_eq!(vertical, 140.0, "below the placement target");
    assert_eq!(horizontal, 110.0, "horizontally centered on the placement target");

    // Setting the same value twice raises nothing.
    ToolTip::set_is_open(&tooltip, true).expect("open again");
    assert_eq!(opened_count(), 1);
    ToolTip::set_is_open(&tooltip, false).expect("close");
    assert!(!ToolTip::is_open(&tooltip));
    assert_eq!(closed_count(), 1);
    ToolTip::set_is_open(&tooltip, false).expect("close again");
    assert_eq!(closed_count(), 1);
    assert!(open_popups(&root).is_empty());
    uninstall();
}

#[test]
fn press_through_tooltip_reaches_content_underneath() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let panel = Grid::create();
    let content = fixed_border(50.0, 50.0, 200.0, 200.0);
    let owner = fixed_border(50.0, 50.0, 100.0, 50.0);
    support::append_child(&panel, &content);
    support::append_child(&panel, &owner);
    root.set_content(&panel);
    root.layout().expect("layout");
    UIElement::add_handler(
        &content,
        EventIndex(EVENT_UIELEMENT_POINTERPRESSED),
        record_press,
        std::ptr::null_mut(),
        None,
        false,
    );

    // A hit-testable tooltip content (a sized Border with a background) placed over the
    // content beneath: Bottom placement puts it at (50, 140, 80, 30).
    let tooltip = ToolTip::create();
    let tip_content = fixed_border(0.0, 0.0, 80.0, 30.0);
    let _ = ContentControl::set_content(&tooltip, Value::Object(tip_content));
    ToolTip::set_placement_target(&tooltip, Some(&owner)).expect("PlacementTarget");
    ToolTip::set_placement(&tooltip, uno_element::tool_tip::PLACEMENT_BOTTOM).expect("Placement");
    set_tool_tip(&owner, Value::Object(tooltip.clone())).expect("set ToolTip");
    ToolTip::set_is_open(&tooltip, true).expect("open");
    assert!(ToolTip::is_open(&tooltip));
    let (horizontal, vertical) = popup_offsets(&root);
    // Bottom placement under the owner at (50, 50, 100, 50) for an 80-wide tooltip:
    // y = 100, centered x = 50 + 50 - 40 = 60.
    assert_eq!((horizontal, vertical), (60.0, 100.0), "popup over the content beneath");

    // A press at (70, 110) lies inside the tooltip popup (60..140, 100..130) and inside the
    // content border (50..250, 50..250).
    take_pressed_sources();
    mouse_down(&root, 70.0, 110.0, 0);
    let sources = take_pressed_sources();
    assert_eq!(
        sources,
        vec![addr(&content)],
        "the press reaches the content under the tooltip"
    );
    assert!(!ToolTip::is_open(&tooltip), "the press also closes the tooltip");
    uninstall();
}

// ---- Task 3: ported Uno Given_ToolTip.cs cases (D-17: code-built trees, fake clock) ----

fn same_xaml_root(a: &uno_element::XamlRoot, b: &uno_element::XamlRoot) -> bool {
    let a_content = a.content().map(|content| addr(&content));
    let b_content = b.content().map(|content| addr(&content));
    a_content.is_some()
        && a_content == b_content
        && a.size().width == b.size().width
        && a.size().height == b.size().height
}

fn value_is_tooltip(value: &Value, tooltip: &Strong<DependencyObject>) -> bool {
    matches!(value, Value::Object(object) if object.ptr_eq(tooltip))
}

fn string_content(tooltip: &DependencyObject) -> String {
    match ContentControl::content(tooltip) {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    }
}

#[test]
fn when_string_tool_tip_changes_then_latest_value_is_used() {
    let root = window(400.0, 300.0);
    let owner = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    set_tool_tip(&owner, Value::Str("a".into())).expect("set a");
    set_tool_tip(&owner, Value::Str("b".into())).expect("set b");
    set_tool_tip(&owner, Value::Str("c".into())).expect("set c");
    assert_eq!(get_tool_tip(&owner), Value::Str("c".into()));
    set_tool_tip(&owner, Value::Null).expect("clear");
    assert_eq!(get_tool_tip(&owner), Value::Null);
    set_tool_tip(&owner, Value::Str("d".into())).expect("set d");
    assert_eq!(get_tool_tip(&owner), Value::Str("d".into()));
}

#[test]
fn when_string_tool_tip_replaced_by_tool_tip() {
    let root = window(400.0, 300.0);
    let owner = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    set_tool_tip(&owner, Value::Str("text".into())).expect("set string");
    let wrapper = get_actual_tool_tip(&owner).expect("wrapper");
    assert_eq!(tooltip_text(&wrapper), "text");

    let explicit = ToolTip::create();
    ContentControl::set_content(&explicit, Value::Str("explicit".into())).expect("content");
    set_tool_tip(&owner, Value::Object(explicit.clone())).expect("set explicit");
    assert!(
        value_is_tooltip(&get_tool_tip(&owner), &explicit),
        "GetToolTip returns the explicit ToolTip"
    );
    assert!(
        get_actual_tool_tip(&owner).is_some_and(|tip| tip.ptr_eq(&explicit)),
        "the explicit ToolTip is used"
    );

    // Going back to a string creates a new wrapper; the explicit ToolTip is not mutated.
    set_tool_tip(&owner, Value::Str("text again".into())).expect("set string again");
    let new_wrapper = get_actual_tool_tip(&owner).expect("new wrapper");
    assert!(!new_wrapper.ptr_eq(&explicit));
    assert_eq!(tooltip_text(&new_wrapper), "text again");
    assert_eq!(string_content(&explicit), "explicit");
}

#[test]
fn when_string_tool_tip_set_to_null() {
    let root = window(400.0, 300.0);
    let owner = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    set_tool_tip(&owner, Value::Str("text".into())).expect("set");
    let wrapper = get_actual_tool_tip(&owner).expect("wrapper");
    assert_eq_text(&wrapper, "text");

    set_tool_tip(&owner, Value::Null).expect("clear");
    assert_eq!(get_tool_tip(&owner), Value::Null);
    assert!(get_actual_tool_tip(&owner).is_none(), "no tooltip after clearing");

    set_tool_tip(&owner, Value::Str("back".into())).expect("set back");
    let new_wrapper = get_actual_tool_tip(&owner).expect("new wrapper");
    assert!(!new_wrapper.ptr_eq(&wrapper));
    assert_eq!(tooltip_text(&new_wrapper), "back");
}

fn assert_eq_text(tooltip: &DependencyObject, expected: &str) {
    assert_eq!(tooltip_text(tooltip), expected);
}

#[test]
fn when_element_parented_by_explicit_tool_tip_then_that_tool_tip_is_used() {
    let root = window(400.0, 300.0);
    let owner = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    let element = TextBlock::create();
    TextBlock::set_text(&element, Value::Str("inside".into())).expect("text");
    let explicit = ToolTip::create();
    ContentControl::set_content(&explicit, Value::Object(element.clone())).expect("content");
    assert!(
        element.parent().is_some_and(|parent| parent.ptr_eq(&explicit)),
        "premise: the element is parented by the explicit ToolTip"
    );

    set_tool_tip(&owner, Value::Str("text".into())).expect("set string");
    let wrapper = get_actual_tool_tip(&owner).expect("wrapper");

    set_tool_tip(&owner, Value::Object(element.clone())).expect("set element");
    assert!(
        get_actual_tool_tip(&owner).is_some_and(|tip| tip.ptr_eq(&explicit)),
        "the parent ToolTip is used"
    );
    assert_eq!(tooltip_text(&wrapper), "text", "the previous wrapper kept its content");

    set_tool_tip(&owner, Value::Str("again".into())).expect("set string again");
    let new_wrapper = get_actual_tool_tip(&owner).expect("new wrapper");
    assert!(!new_wrapper.ptr_eq(&explicit));
    assert!(
        matches!(ContentControl::content(&explicit), Value::Object(content) if content.ptr_eq(&element)),
        "the explicit ToolTip is unchanged"
    );
}

#[test]
fn when_value_changes_while_open_is_pending_then_tool_tip_does_not_open() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let owner = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    set_tool_tip(&owner, Value::Str("a".into())).expect("set a");
    let wrapper_a = get_actual_tool_tip(&owner).expect("wrapper a");

    mouse_move(&root, 100.0, 75.0, 0);
    assert!(open_popups(&root).is_empty(), "premise: the open is pending");
    set_tool_tip(&owner, Value::Str("b".into())).expect("set b");
    let wrapper_b = get_actual_tool_tip(&owner).expect("wrapper b");

    root.pump_at(800 * TS);
    assert!(open_popups(&root).is_empty(), "the pending open was cancelled");
    assert!(!ToolTip::is_open(&wrapper_a));
    assert!(!ToolTip::is_open(&wrapper_b));
    uninstall();
}

#[test]
fn when_value_changes_while_open_then_closes_and_reopens_once_with_new_content() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let owner = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    set_tool_tip(&owner, Value::Str("a".into())).expect("set a");
    let wrapper_a = get_actual_tool_tip(&owner).expect("wrapper a");

    mouse_move(&root, 100.0, 75.0, 0);
    root.pump_at(800 * TS);
    assert!(ToolTip::is_open(&wrapper_a), "premise: opened on hover");

    // Several changes, as a recycled row would get.
    set_tool_tip(&owner, Value::Str("b".into())).expect("set b");
    set_tool_tip(&owner, Value::Str("c".into())).expect("set c");
    set_tool_tip(&owner, Value::Str("d".into())).expect("set d");
    assert!(!ToolTip::is_open(&wrapper_a), "a value change closes the open tooltip");
    assert!(open_popups(&root).is_empty());
    let wrapper_d = get_actual_tool_tip(&owner).expect("wrapper d");

    mouse_move(&root, 380.0, 250.0, 800 * TS);
    reset_events();
    watch_tooltip(&wrapper_d);
    mouse_move(&root, 100.0, 75.0, 800 * TS);
    root.pump_at(1400 * TS);
    assert!(ToolTip::is_open(&wrapper_d), "reopened on hover");
    root.pump_at(1800 * TS);
    assert_eq!(opened_count(), 1, "opened once, not once per value change");
    assert_eq!(tooltip_text(&wrapper_d), "d");
    uninstall();
}

#[test]
fn when_tool_tip_dismissed_on_pointer_canceled() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let owner = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    set_tool_tip(&owner, Value::Str("tip".into())).expect("set");
    let tooltip = get_actual_tool_tip(&owner).expect("tooltip");

    touch_down(&root, 100.0, 75.0, 0);
    root.pump_at(400 * TS);
    assert_eq!(open_popups(&root).len(), 1, "premise: opened on touch hold");
    touch_cancel(&root, 100.0, 75.0, 400 * TS);
    assert!(open_popups(&root).is_empty(), "dismissed on pointer canceled");
    assert!(!ToolTip::is_open(&tooltip));
    uninstall();
}

#[test]
fn when_tool_tip_popup_xaml_root() {
    let root = window(400.0, 300.0);
    let host = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    let tooltip = ToolTip::create();
    let content = TextBlock::create();
    TextBlock::set_text(&content, Value::Str("Test".into())).expect("text");
    ContentControl::set_content(&tooltip, Value::Object(content)).expect("content");
    set_tool_tip(&host, Value::Object(tooltip.clone())).expect("set");
    ToolTip::set_is_open(&tooltip, true).expect("open");

    let host_root = UIElement::xaml_root(&host).expect("host XamlRoot");
    let tooltip_root = UIElement::xaml_root(&tooltip).expect("tooltip XamlRoot");
    let popup = open_tooltip_popup(&root).expect("open popup");
    let popup_root = UIElement::xaml_root(&popup).expect("popup XamlRoot");
    assert!(same_xaml_root(&host_root, &tooltip_root), "tooltip shares the host's XamlRoot");
    assert!(same_xaml_root(&host_root, &popup_root), "popup shares the host's XamlRoot");
    let child = Popup::child(&popup).expect("child");
    let child_root = UIElement::xaml_root(&child).expect("child XamlRoot");
    assert!(same_xaml_root(&host_root, &child_root), "popup child shares the host's XamlRoot");
    ToolTip::set_is_open(&tooltip, false).expect("close");
}

#[test]
fn when_programmatic_focus_does_not_show_tool_tip_at_pointer_position() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let owner = fixed_control(50.0, 50.0, 200.0, 50.0);
    root.set_content(&owner);
    root.layout().expect("layout");
    set_tool_tip(&owner, Value::Str("ToolTip content".into())).expect("set");
    let tooltip = get_actual_tool_tip(&owner).expect("tooltip");

    assert!(UIElement::focus(&owner, FocusState::Programmatic));
    root.pump_at(1000 * TS);
    assert!(!ToolTip::is_open(&tooltip), "programmatic focus does not open the tooltip");
    assert!(open_popups(&root).is_empty());
    uninstall();
}

#[test]
fn when_keyboard_focus_shows_tool_tip_above_button() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    // Button is replaced by a ContentControl owner (D-17).
    let owner = fixed_control(100.0, 100.0, 200.0, 50.0);
    root.set_content(&owner);
    root.layout().expect("layout");
    set_tool_tip(&owner, Value::Str("ToolTip content".into())).expect("set");
    let tooltip = get_actual_tool_tip(&owner).expect("tooltip");

    assert!(UIElement::focus(&owner, FocusState::Keyboard));
    support::drain_posted_work();
    root.pump_at(800 * TS);
    assert!(ToolTip::is_open(&tooltip), "keyboard focus opens the tooltip");
    let (_, vertical) = popup_offsets(&root);
    assert!(
        vertical < 100.0,
        "placed above the owner (top edge 100), got {vertical}"
    );
    uninstall();
}

#[test]
fn when_tool_tip_owner_clicked() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let owner = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    let tooltip = ToolTip::create();
    let content = TextBlock::create();
    TextBlock::set_text(&content, Value::Str("Tooltip content".into())).expect("text");
    ContentControl::set_content(&tooltip, Value::Object(content)).expect("content");
    set_tool_tip(&owner, Value::Object(tooltip.clone())).expect("set");
    ToolTip::set_is_open(&tooltip, true).expect("open");
    assert!(ToolTip::is_open(&tooltip));

    mouse_down(&root, 100.0, 75.0, 0);
    assert!(!ToolTip::is_open(&tooltip), "clicking the owner closes the tooltip");
    uninstall();
}

#[test]
fn when_closed_then_parent_cleared() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let owner = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    let tooltip = ToolTip::create();
    ContentControl::set_content(&tooltip, Value::Str("tooltip".into())).expect("content");
    set_tool_tip(&owner, Value::Object(tooltip.clone())).expect("set");

    for _ in 0..2 {
        ToolTip::set_is_open(&tooltip, true).expect("open");
        let popup = open_tooltip_popup(&root).expect("open popup");
        assert!(
            tooltip.parent().is_some_and(|parent| parent.ptr_eq(&popup)),
            "the popup is the open tooltip's parent"
        );
        ToolTip::set_is_open(&tooltip, false).expect("close");
        assert!(tooltip.parent().is_none(), "the popup released the closed tooltip");
    }
    uninstall();
}

#[test]
fn when_popup_closed_externally_then_service_releases_tool_tip() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let owner = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    set_tool_tip(&owner, Value::Str("ToolTip content".into())).expect("set");
    let tooltip = get_actual_tool_tip(&owner).expect("tooltip");

    mouse_move(&root, 100.0, 75.0, 0);
    root.pump_at(800 * TS);
    assert!(ToolTip::is_open(&tooltip), "premise: opened on hover");
    let popup = open_tooltip_popup(&root).expect("open popup");

    // The pointer stays over the owner; closing the popup directly must close the tooltip and
    // release it from the service.
    Popup::set_is_open(&popup, false).expect("close popup externally");
    assert!(!ToolTip::is_open(&tooltip), "closing the popup closes the tooltip");

    // The service let go of it: hovering again opens a fresh tooltip.
    mouse_move(&root, 380.0, 250.0, 800 * TS);
    root.pump_at(1100 * TS);
    mouse_move(&root, 100.0, 75.0, 1100 * TS);
    root.pump_at(1900 * TS);
    assert!(ToolTip::is_open(&tooltip), "the service reopens the tooltip after release");
    uninstall();
}

#[test]
fn when_popup_closed_externally_then_owner_collected() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let panel = Grid::create();
    let owner = fixed_border(50.0, 50.0, 100.0, 50.0);
    support::append_child(&panel, &owner);
    root.set_content(&panel);
    root.layout().expect("layout");
    set_tool_tip(&owner, Value::Str("ToolTip content".into())).expect("set");
    let tooltip = get_actual_tool_tip(&owner).expect("tooltip");
    let weak_owner = owner.downgrade();

    mouse_move(&root, 100.0, 75.0, 0);
    root.pump_at(800 * TS);
    assert!(ToolTip::is_open(&tooltip));
    let popup = open_tooltip_popup(&root).expect("open popup");
    Popup::set_is_open(&popup, false).expect("close popup externally");
    assert!(!ToolTip::is_open(&tooltip));

    let children = Panel::children(&panel).expect("children");
    assert!(UIElementCollection::remove(
        &children,
        &Value::Object(owner.clone())
    ));
    drop(tooltip);
    drop(owner);
    assert!(weak_owner.upgrade().is_none(), "the owner was collected");
    uninstall();
}

#[test]
fn when_opening_cancelled_then_owner_collected() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let panel = Grid::create();
    let owner = fixed_border(50.0, 50.0, 100.0, 50.0);
    support::append_child(&panel, &owner);
    root.set_content(&panel);
    root.layout().expect("layout");
    set_tool_tip(&owner, Value::Str("ToolTip content".into())).expect("set");
    let weak_owner = owner.downgrade();

    mouse_move(&root, 100.0, 75.0, 0);
    assert!(open_popups(&root).is_empty(), "premise: still waiting to open");
    mouse_move(&root, 380.0, 250.0, 200 * TS);
    assert!(open_popups(&root).is_empty(), "the pointer left before the delay");

    let children = Panel::children(&panel).expect("children");
    assert!(UIElementCollection::remove(
        &children,
        &Value::Object(owner.clone())
    ));
    drop(owner);
    assert!(weak_owner.upgrade().is_none(), "the owner was collected");
    uninstall();
}

#[test]
fn when_pending_tool_tip_opened_and_closed_by_app_then_still_opens_automatically() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let owner = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    let tooltip = ToolTip::create();
    ContentControl::set_content(&tooltip, Value::Str("ToolTip content".into())).expect("content");
    set_tool_tip(&owner, Value::Object(tooltip.clone())).expect("set");

    mouse_move(&root, 100.0, 75.0, 0);
    assert!(!ToolTip::is_open(&tooltip), "premise: waiting to open");
    // Back to back, so the show delay cannot elapse while the app holds the tooltip open.
    ToolTip::set_is_open(&tooltip, true).expect("app open");
    ToolTip::set_is_open(&tooltip, false).expect("app close");

    root.pump_at(800 * TS);
    assert!(ToolTip::is_open(&tooltip), "the hovered tooltip still opens automatically");
    uninstall();
}

#[test]
fn when_automatic_tool_tip_reopened_by_app_then_show_duration_does_not_close_it() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let owner = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    let tooltip = ToolTip::create();
    ContentControl::set_content(&tooltip, Value::Str("ToolTip content".into())).expect("content");
    set_tool_tip(&owner, Value::Object(tooltip.clone())).expect("set");

    mouse_move(&root, 100.0, 75.0, 0);
    root.pump_at(800 * TS);
    assert!(ToolTip::is_open(&tooltip), "premise: the automatic tooltip opened");

    ToolTip::set_is_open(&tooltip, false).expect("app close");
    ToolTip::set_is_open(&tooltip, true).expect("app reopen");
    assert!(ToolTip::is_open(&tooltip), "premise: the app reopened the tooltip");

    root.pump_at((800 + 5000) * TS);
    assert!(
        ToolTip::is_open(&tooltip),
        "the show-duration timer closed a tooltip the app reopened"
    );
    uninstall();
}

#[test]
fn when_pending_tool_tip_opened_by_app_then_show_duration_does_not_close_it() {
    install_hover(hover_400);
    let root = window(400.0, 300.0);
    let owner = border_owner(&root, 50.0, 50.0, 100.0, 50.0);
    let tooltip = ToolTip::create();
    ContentControl::set_content(&tooltip, Value::Str("ToolTip content".into())).expect("content");
    set_tool_tip(&owner, Value::Object(tooltip.clone())).expect("set");

    mouse_move(&root, 100.0, 75.0, 0);
    assert!(!ToolTip::is_open(&tooltip), "premise: waiting to open");
    ToolTip::set_is_open(&tooltip, true).expect("app open");

    root.pump_at(800 * TS);
    assert!(ToolTip::is_open(&tooltip), "the app's tooltip stays open");
    root.pump_at((800 + 5000) * TS);
    assert!(
        ToolTip::is_open(&tooltip),
        "the service took over a tooltip the app opened during the show delay"
    );
    uninstall();
}

// ---- WR-04: multi-root ToolTipService state ----

/// A second content root on the same thread dispatcher with its own root visual.
fn second_root(content: &Strong<DependencyObject>, width: f32, height: f32) -> Rc<ContentRoot> {
    let root = Rc::new(ContentRoot::new());
    root.set_size(SizeF { width, height });
    root.set_rasterization_scale(1.0);
    root.set_root_visual(Some(content.clone())).expect("set root visual");
    root
}

fn send_root(root: &ContentRoot, event: &InputEvent<'_>) {
    window_input(root, event).expect("valid input event");
}

#[test]
fn tooltips_in_first_root_survive_second_root_registration() {
    install_hover(hover_400);
    reset_events();
    let root_a = window(400.0, 300.0);
    let owner_a = fixed_border(50.0, 50.0, 100.0, 50.0);
    root_a.set_content(&owner_a);
    root_a.layout().expect("layout");
    set_tool_tip(&owner_a, Value::Str("tip A".into())).expect("set A");
    let tooltip_a = get_actual_tool_tip(&owner_a).expect("A tooltip");

    let owner_b = fixed_border(50.0, 50.0, 100.0, 50.0);
    let root_b = second_root(&owner_b, 400.0, 300.0);
    uno_element::update_layout(&root_b).expect("layout B");
    set_tool_tip(&owner_b, Value::Str("tip B".into())).expect("set B");

    assert!(
        get_actual_tool_tip(&owner_a).is_some_and(|tooltip| tooltip.ptr_eq(&tooltip_a)),
        "root A's registration survives root B registering"
    );
    assert!(matches!(get_tool_tip(&owner_a), Value::Str(_)));

    mouse_move(&root_a, 100.0, 75.0, 0);
    root_a.pump_at(800 * TS);
    assert!(
        ToolTip::is_open(&tooltip_a),
        "root A's tooltip still opens after root B registers"
    );
    uninstall();
}

#[test]
fn tooltips_in_first_root_survive_intermediate_root_death() {
    install_hover(hover_400);
    reset_events();
    let root_a = window(400.0, 300.0);
    let owner_a = fixed_border(50.0, 50.0, 100.0, 50.0);
    root_a.set_content(&owner_a);
    root_a.layout().expect("layout");
    set_tool_tip(&owner_a, Value::Str("tip A".into())).expect("set A");
    let tooltip_a = get_actual_tool_tip(&owner_a).expect("A tooltip");

    {
        let owner_b = fixed_border(50.0, 50.0, 100.0, 50.0);
        let root_b = second_root(&owner_b, 400.0, 300.0);
        uno_element::update_layout(&root_b).expect("layout B");
        set_tool_tip(&owner_b, Value::Str("tip B".into())).expect("set B");
    } // root B (and its ContentRootState) dies here

    let owner_c = fixed_border(50.0, 50.0, 100.0, 50.0);
    let root_c = second_root(&owner_c, 400.0, 300.0);
    uno_element::update_layout(&root_c).expect("layout C");
    set_tool_tip(&owner_c, Value::Str("tip C".into())).expect("set C");

    assert!(
        get_actual_tool_tip(&owner_a).is_some_and(|tooltip| tooltip.ptr_eq(&tooltip_a)),
        "root A's tooltip survives a dead intermediate root and root C registering"
    );
    mouse_move(&root_a, 100.0, 75.0, 0);
    root_a.pump_at(800 * TS);
    assert!(ToolTip::is_open(&tooltip_a), "root A's tooltip still opens");
    uninstall();
}

#[test]
fn live_root_tooltip_survives_dead_intermediate_root_reregistration() {
    install_hover(hover_400);
    reset_events();
    let root_a = window(400.0, 300.0);
    let panel_a = Grid::create();
    let owner_a = fixed_border(50.0, 50.0, 100.0, 50.0);
    let owner_a2 = fixed_border(250.0, 50.0, 100.0, 50.0);
    support::append_child(&panel_a, &owner_a);
    support::append_child(&panel_a, &owner_a2);
    root_a.set_content(&panel_a);
    root_a.layout().expect("layout");
    set_tool_tip(&owner_a, Value::Str("tip A".into())).expect("set A");
    let tooltip_a = get_actual_tool_tip(&owner_a).expect("A tooltip");

    mouse_move(&root_a, 100.0, 75.0, 0);
    root_a.pump_at(800 * TS);
    assert!(ToolTip::is_open(&tooltip_a), "premise: root A's tooltip is open");

    {
        let owner_b = fixed_border(50.0, 50.0, 100.0, 50.0);
        let root_b = second_root(&owner_b, 400.0, 300.0);
        uno_element::update_layout(&root_b).expect("layout B");
        set_tool_tip(&owner_b, Value::Str("tip B".into())).expect("set B");
    } // root B dies

    // Registering another tooltip in A calls reset_if_new_root(A) after B died.
    set_tool_tip(&owner_a2, Value::Str("second".into())).expect("set A second");

    assert!(
        get_actual_tool_tip(&owner_a).is_some_and(|tooltip| tooltip.ptr_eq(&tooltip_a)),
        "root A's first tooltip registration survives re-registration after a dead intermediate root"
    );
    assert!(ToolTip::is_open(&tooltip_a), "root A's open tooltip stays open");

    mouse_down(&root_a, 100.0, 75.0, 800 * TS);
    assert!(
        !ToolTip::is_open(&tooltip_a),
        "a press on root A closes A's tracked tooltip"
    );
    mouse_up(&root_a, 100.0, 75.0, 800 * TS);

    // Reopen and verify a key down on root A closes it too.
    mouse_move(&root_a, 380.0, 250.0, 800 * TS);
    root_a.pump_at(1000 * TS);
    mouse_move(&root_a, 100.0, 75.0, 1000 * TS);
    root_a.pump_at(1800 * TS);
    assert!(ToolTip::is_open(&tooltip_a), "premise: root A's tooltip reopened");
    key_down(&root_a, 0x41, 1800 * TS);
    assert!(
        !ToolTip::is_open(&tooltip_a),
        "a key down on root A closes A's tracked tooltip"
    );
    uninstall();
}

#[test]
fn root_input_in_one_window_does_not_close_tooltip_in_another() {
    install_hover(hover_400);
    reset_events();
    let root_a = window(400.0, 300.0);
    let owner_a = fixed_border(50.0, 50.0, 100.0, 50.0);
    root_a.set_content(&owner_a);
    root_a.layout().expect("layout");

    let owner_b = fixed_border(50.0, 50.0, 100.0, 50.0);
    let root_b = second_root(&owner_b, 400.0, 300.0);
    uno_element::update_layout(&root_b).expect("layout B");
    set_tool_tip(&owner_b, Value::Str("tip B".into())).expect("set B");
    let tooltip_b = get_actual_tool_tip(&owner_b).expect("B tooltip");

    send_root(
        &root_b,
        &support::pointer_event(InputKind::PointerMove, 1, PointerDeviceKind::Mouse, 100.0, 75.0, 0),
    );
    root_a.pump_at(800 * TS);
    assert!(ToolTip::is_open(&tooltip_b), "premise: B's tooltip is open");

    mouse_down(&root_a, 10.0, 10.0, 800 * TS);
    assert!(
        ToolTip::is_open(&tooltip_b),
        "a press on root A leaves B's tooltip open"
    );
    mouse_up(&root_a, 10.0, 10.0, 800 * TS);
    key_down(&root_a, 0x41, 800 * TS);
    assert!(
        ToolTip::is_open(&tooltip_b),
        "a key down on root A leaves B's tooltip open"
    );
    send_window_event(&root_a, InputKind::Deactivated, 800 * TS);
    assert!(
        ToolTip::is_open(&tooltip_b),
        "deactivating root A leaves B's tooltip open"
    );

    send_root(
        &root_b,
        &support::pointer_event(InputKind::PointerDown, 1, PointerDeviceKind::Mouse, 10.0, 10.0, 800 * TS)
            .with_flags(UNO_INPUT_FLAG_LEFT_BUTTON),
    );
    assert!(
        !ToolTip::is_open(&tooltip_b),
        "a press on root B closes B's tooltip"
    );
    uninstall();
}

// ---- 07-09: the ToolTip control pass (ToolTip_Partial.cpp PrepareState :237, OnApplyTemplate
// :413, PerformPlacement :723, ChangeVisualState :2105, ForceFinishClosing :2057;
// ToolTipAutomationPeer_Partial.cpp) ----

mod control_pass {
    use super::*;
    use uno_anim::Storyboard;
    use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};
    use uno_element::{
        Control, ControlTemplate, FadeOutThemeAnimation, TemplateContext, TemplateFactory,
        ToolTipTemplateSettings, VisualState, VisualStateGroup, VisualStateManager,
    };
    use uno_meta::metadata_api::TypeIndex;
    use uno_meta::tables::{
        PROP_FADEOUTTHEMEANIMATION_TARGETNAME, PROP_TOOLTIP_TEMPLATESETTINGS, TYPE_TOOLTIP,
    };

    fn tick_ms(ms: u64) {
        uno_anim::time_manager::tick(ms * 1_000_000);
    }

    /// `<ControlTemplate><ContentPresenter x:Name="LayoutRoot">` with an `OpenStates` group whose
    /// `Closed` state fades LayoutRoot out over 167 ms (the Fluent shape).
    fn open_states_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let root = uno_element::ContentPresenter::create();
        cx.register_name("LayoutRoot", &root).expect("register LayoutRoot");
        let group = VisualStateGroup::create_named("OpenStates");
        let closed = VisualState::create_named("Closed");
        let opened = VisualState::create_named("Opened");
        let animation = FadeOutThemeAnimation::create();
        animation
            .set_value(PropertyIndex(PROP_FADEOUTTHEMEANIMATION_TARGETNAME), Value::Str("LayoutRoot".into()))
            .expect("TargetName");
        let storyboard = Storyboard::create();
        Storyboard::add_child(&storyboard, &animation).expect("child");
        VisualState::set_storyboard(&closed, Some(&storyboard)).expect("Storyboard");
        VisualStateGroup::add_state(&group, &closed).expect("Closed");
        VisualStateGroup::add_state(&group, &opened).expect("Opened");
        VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
        root
    }

    fn current_state(tooltip: &DependencyObject) -> Option<String> {
        let root = Control::template_root(tooltip)?;
        let group = VisualStateManager::visual_state_groups(&root).into_iter().next()?;
        VisualStateGroup::current_state(&group).and_then(|state| VisualState::name(&state))
    }

    #[test]
    fn tool_tip_has_template_settings_with_unfilled_offsets() {
        let tooltip = ToolTip::create();
        let Value::Object(settings) =
            tooltip.get_value(PropertyIndex(PROP_TOOLTIP_TEMPLATESETTINGS))
        else {
            panic!("PrepareState gives every ToolTip a ToolTipTemplateSettings");
        };
        assert_eq!(ToolTipTemplateSettings::from_horizontal_offset(&settings), 0.0);
        assert_eq!(ToolTipTemplateSettings::from_vertical_offset(&settings), 0.0);
        assert!(
            tooltip
                .set_value(PropertyIndex(PROP_TOOLTIP_TEMPLATESETTINGS), Value::Null)
                .is_err(),
            "TemplateSettings is read-only for app code"
        );
    }

    #[test]
    fn tool_tip_peer_reports_tool_tip_class_and_control_type() {
        let tooltip = ToolTip::create();
        let peer = FrameworkElementAutomationPeer::from_element(&tooltip).expect("peer");
        assert_eq!(AutomationPeer::get_class_name(&peer).as_deref(), Ok("ToolTip"));
        assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(22));
    }

    #[test]
    fn templated_tool_tip_plays_open_states_and_closes_after_the_closed_storyboard() {
        install_hover(hover_400);
        reset_events();
        let root = window(400.0, 300.0);
        let target = border_owner(&root, 100.0, 100.0, 100.0, 40.0);
        let tooltip = ToolTip::create();
        let template = ControlTemplate::create_for_target(
            TypeIndex(TYPE_TOOLTIP),
            TemplateFactory::new(open_states_root),
        );
        Control::set_template(&tooltip, Some(&template)).expect("Template");
        let _ = ContentControl::set_content(&tooltip, Value::Str("tip".into()));
        ToolTip::set_placement_target(&tooltip, Some(&target)).expect("PlacementTarget");
        watch_tooltip(&tooltip);
        tick_ms(0);

        ToolTip::set_is_open(&tooltip, true).expect("open");
        assert!(
            Control::get_template_child(&tooltip, "LayoutRoot").is_some(),
            "opening applies the template"
        );
        assert_eq!(current_state(&tooltip).as_deref(), Some("Opened"));
        assert_eq!(open_popups(&root).len(), 1);

        ToolTip::set_is_open(&tooltip, false).expect("close");
        assert_eq!(current_state(&tooltip).as_deref(), Some("Closed"));
        assert_eq!(open_popups(&root).len(), 1, "the popup stays while Closed plays");
        assert_eq!(closed_count(), 0, "Closed is raised when the popup closes");

        tick_ms(16);
        tick_ms(200);
        assert!(open_popups(&root).is_empty(), "the Closed storyboard's Completed closes the popup");
        assert_eq!(closed_count(), 1);

        // Reopening during a close finishes it first (OnIsOpenChanged :330).
        ToolTip::set_is_open(&tooltip, true).expect("reopen");
        ToolTip::set_is_open(&tooltip, false).expect("close again");
        ToolTip::set_is_open(&tooltip, true).expect("reopen while closing");
        assert_eq!(closed_count(), 2, "the pending close finished before reopening");
        assert_eq!(open_popups(&root).len(), 1);
        assert_eq!(current_state(&tooltip).as_deref(), Some("Opened"));
        ToolTip::set_is_open(&tooltip, false).expect("close");
        tick_ms(300);
        tick_ms(500);
        uninstall();
    }

    fn set_data_context(element: &DependencyObject, value: &str) {
        element
            .set_value(
                PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_DATACONTEXT),
                Value::Str(value.into()),
            )
            .expect("DataContext");
    }

    #[test]
    fn owner_data_context_changes_reach_the_registered_tool_tip() {
        install_hover(hover_400);
        let root = window(400.0, 300.0);
        let panel = uno_element::StackPanel::create();
        let owner = TextBlock::create();
        support::append_child(&panel, &owner);
        root.set_content(&panel);
        root.layout().expect("layout");
        let tooltip = ToolTip::create();
        set_tool_tip(&owner, Value::Object(tooltip.clone())).expect("set ToolTip");

        let dc = |object: &DependencyObject| object.get_value(PropertyIndex(
            uno_meta::tables::PROP_FRAMEWORKELEMENT_DATACONTEXT,
        ));
        set_data_context(&panel, "DataContext1");
        assert_eq!(dc(&tooltip), Value::Str("DataContext1".into()), "inherited change on the owner");
        ToolTip::set_is_open(&tooltip, true).expect("open");
        set_data_context(&panel, "DataContext2");
        assert_eq!(dc(&tooltip), Value::Str("DataContext2".into()), "while open");
        ToolTip::set_is_open(&tooltip, false).expect("close");
        assert_eq!(dc(&tooltip), Value::Str("DataContext2".into()), "kept after close");
        uninstall();
    }
}

// ---- 07-09: Uno Given_ToolTip rows that needed the ToolTip control pass, under their mapped
// names (uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs) ----

mod given_tool_tip_control_pass {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Arc;

    use uno_binding::{Binding, set_binding};
    use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
    use uno_element::{Button, Image, ItemCollection, ItemsControl, StackPanel};
    use uno_gfx::DrawingFactory;
    use uno_gfx_skia::SkiaDrawingFactory;
    use uno_imaging::{
        AssetLoader, BitmapImage, LoadError, complete_load, install_asset_loader,
        install_image_decoder,
    };
    use uno_meta::tables::{
        PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_IMAGE_SOURCE, PROP_TEXTBLOCK_TEXT,
    };

    fn dc(object: &DependencyObject) -> Value {
        object.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT))
    }

    fn set_dc(object: &DependencyObject, value: &str) {
        object
            .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT), Value::Str(value.into()))
            .expect("DataContext");
    }

    fn s(value: &str) -> Value {
        Value::Str(value.into())
    }

    fn button(content: &str) -> Strong<DependencyObject> {
        let button = Button::create();
        let _ = ContentControl::set_content(&button, s(content));
        button
    }

    fn text_of(block: &DependencyObject) -> Value {
        block.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT))
    }

    fn load(root: &support::TestRoot, content: &Strong<DependencyObject>) {
        root.set_content(content);
        root.layout().expect("layout");
    }

    #[test]
    fn when_data_context_set_on_tool_tip_owner() {
        install_hover(hover_400);
        let root = window(400.0, 300.0);
        let text_block = TextBlock::create();
        let sut = ToolTip::create();
        set_tool_tip(&text_block, Value::Object(sut.clone())).expect("SetToolTip");
        let stack_panel = StackPanel::create();
        support::append_child(&stack_panel, &text_block);
        load(&root, &stack_panel);

        set_dc(&stack_panel, "DataContext1");
        assert_eq!(dc(&text_block), s("DataContext1"));
        assert_eq!(dc(&sut), s("DataContext1"));

        ToolTip::set_is_open(&sut, true).expect("open");
        set_dc(&stack_panel, "DataContext2");
        root.layout().expect("layout");
        assert_eq!(dc(&text_block), s("DataContext2"));
        assert_eq!(dc(&sut), s("DataContext2"));
        ToolTip::set_is_open(&sut, false).expect("close");
        uninstall();
    }

    #[test]
    fn when_closed_then_data_context_kept() {
        install_hover(hover_400);
        let root = window(400.0, 300.0);
        let owner = button("owner");
        let content = TextBlock::create();
        set_binding(&content, PropertyIndex(PROP_TEXTBLOCK_TEXT), &Binding::create());
        let sut = ToolTip::create();
        let _ = ContentControl::set_content(&sut, Value::Object(content.clone()));
        set_tool_tip(&owner, Value::Object(sut.clone())).expect("SetToolTip");
        load(&root, &owner);
        set_dc(&owner, "VM1");

        ToolTip::set_is_open(&sut, true).expect("open");
        root.layout().expect("layout");
        assert_eq!(text_of(&content), s("VM1"), "the content received the DataContext");
        assert_eq!(dc(&sut), s("VM1"));

        ToolTip::set_is_open(&sut, false).expect("close");
        root.layout().expect("layout");
        assert_eq!(dc(&sut), s("VM1"), "The DataContext was lost on close.");
        assert_eq!(text_of(&content), s("VM1"), "The content lost the DataContext on close.");

        set_dc(&owner, "VM2");
        assert_eq!(dc(&sut), s("VM2"));

        ToolTip::set_is_open(&sut, true).expect("reopen");
        root.layout().expect("layout");
        set_dc(&owner, "VM3");
        assert_eq!(text_of(&content), s("VM3"), "second open");
        assert_eq!(dc(&sut), s("VM3"));

        ToolTip::set_is_open(&sut, false).expect("close");
        assert_eq!(dc(&sut), s("VM3"), "The DataContext was lost on the second close.");
        assert_eq!(text_of(&content), s("VM3"), "The content lost the DataContext on the second close.");
        uninstall();
    }

    #[test]
    fn when_placement_target_then_data_context_from_owner() {
        install_hover(hover_400);
        let root = window(400.0, 300.0);
        let owner = button("owner");
        set_dc(&owner, "Owner");
        let target = button("target");
        set_dc(&target, "Target");
        let sut = ToolTip::create();
        let _ = ContentControl::set_content(&sut, s("tooltip"));
        uno_element::tool_tip_service::set_placement_target(&owner, Some(&target))
            .expect("PlacementTarget");
        set_tool_tip(&owner, Value::Object(sut.clone())).expect("SetToolTip");
        let panel = StackPanel::create();
        support::append_child(&panel, &owner);
        support::append_child(&panel, &target);
        load(&root, &panel);

        ToolTip::set_is_open(&sut, true).expect("open");
        assert_eq!(dc(&sut), s("Owner"));
        set_dc(&owner, "Owner2");
        assert_eq!(dc(&sut), s("Owner2"));
        set_dc(&target, "Target2");
        assert_eq!(dc(&sut), s("Owner2"), "The placement target only positions the tooltip.");
        ToolTip::set_is_open(&sut, false).expect("close");
        assert_eq!(dc(&sut), s("Owner2"));
        uninstall();
    }

    #[test]
    fn when_moved_to_another_owner_while_open_then_former_owner_not_followed() {
        install_hover(hover_400);
        let root = window(400.0, 300.0);
        let first = button("first");
        set_dc(&first, "First");
        let second = button("second");
        set_dc(&second, "Second");
        let sut = ToolTip::create();
        let _ = ContentControl::set_content(&sut, s("tooltip"));
        set_tool_tip(&first, Value::Object(sut.clone())).expect("SetToolTip first");
        let panel = StackPanel::create();
        support::append_child(&panel, &first);
        support::append_child(&panel, &second);
        load(&root, &panel);

        ToolTip::set_is_open(&sut, true).expect("open");
        assert_eq!(dc(&sut), s("First"));
        set_tool_tip(&second, Value::Object(sut.clone())).expect("SetToolTip second");
        ToolTip::set_is_open(&sut, false).expect("close");
        set_tool_tip(&first, Value::Null).expect("clear first");
        set_dc(&first, "First2");
        assert_ne!(
            dc(&sut),
            s("First2"),
            "The tooltip still follows an element it is no longer set on."
        );
        uninstall();
    }

    #[test]
    fn when_local_data_context_cleared_after_close_then_not_kept() {
        install_hover(hover_400);
        let root = window(400.0, 300.0);
        let owner = button("owner");
        set_dc(&owner, "Owner");
        let sut = ToolTip::create();
        let _ = ContentControl::set_content(&sut, s("tooltip"));
        set_tool_tip(&owner, Value::Object(sut.clone())).expect("SetToolTip");
        load(&root, &owner);
        set_dc(&sut, "Local");

        ToolTip::set_is_open(&sut, true).expect("open");
        assert_eq!(dc(&sut), s("Local"));
        ToolTip::set_is_open(&sut, false).expect("close");
        assert!(sut.parent().is_none(), "The popup kept the closed tooltip.");
        assert_eq!(dc(&sut), s("Local"));

        sut.clear_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT)).expect("ClearValue");
        assert_ne!(dc(&sut), s("Local"), "The tooltip's own DataContext outlived it.");
        set_dc(&owner, "Owner2");
        assert_eq!(dc(&sut), s("Owner2"));
        uninstall();
    }

    #[test]
    fn when_content_realizes_on_load_then_measured_on_first_open() {
        install_hover(hover_400);
        support::install_committed_fonts();
        let root = window(400.0, 300.0);
        let items = ItemsControl::create();
        let source = ItemCollection::create();
        ItemCollection::append(&source, s("first error"));
        ItemCollection::append(&source, s("second error"));
        ItemsControl::set_items_source(&items, Value::Object(source)).expect("ItemsSource");
        let owner = button("owner");
        let sut = ToolTip::create();
        let _ = ContentControl::set_content(&sut, Value::Object(items.clone()));
        set_tool_tip(&owner, Value::Object(sut.clone())).expect("SetToolTip");
        load(&root, &owner);

        ToolTip::set_is_open(&sut, true).expect("open");
        root.layout().expect("layout");
        let size = UIElement::render_size(&items);
        assert!(
            size.width > 0.0 && size.height > 0.0,
            "The tooltip content was never measured on its first open."
        );
        ToolTip::set_is_open(&sut, false).expect("close");
        uninstall();
    }

    // ---- When_Image_Source_Loads_While_Open: the image.rs deferred package loader ----

    type Completion = (u64, Result<Arc<[u8]>, LoadError>);

    thread_local! {
        static COMPLETIONS: RefCell<Vec<Completion>> = const { RefCell::new(Vec::new()) };
        static IMAGE_LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    }

    fn package_root() -> PathBuf {
        support::repo_root().join("tests/assets/package")
    }

    extern "C" fn deferred_loader(_ctx: *mut c_void, request_id: u64, _ptr: *const u8, _len: usize) {
        let Some(path) = uno_imaging::request_path(request_id) else {
            return;
        };
        let result = match std::fs::read(package_root().join(path.as_str())) {
            Ok(bytes) => Ok(Arc::from(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(LoadError::NotFound),
            Err(error) => Err(LoadError::Io(error.to_string())),
        };
        COMPLETIONS.with(|completions| completions.borrow_mut().push((request_id, result)));
        let queue = DispatcherQueue::get_for_current_thread().expect("test dispatcher");
        queue.try_enqueue(DispatcherQueuePriority::Normal, complete_deferred, std::ptr::null_mut());
    }

    extern "C" fn complete_deferred(_ctx: *mut c_void) {
        let completed = COMPLETIONS.with(|completions| std::mem::take(&mut *completions.borrow_mut()));
        for (request_id, result) in completed {
            complete_load(request_id, result);
        }
    }

    extern "C" fn image_opened(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        IMAGE_LOG.with(|log| log.borrow_mut().push("opened"));
    }

    extern "C" fn image_failed(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        IMAGE_LOG.with(|log| log.borrow_mut().push("failed"));
    }

    fn take_image_log() -> Vec<&'static str> {
        IMAGE_LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
    }

    fn settle(root: &support::TestRoot) {
        root.layout().expect("layout");
        for _ in 0..256 {
            if !root.has_posted_work() {
                break;
            }
            root.pump();
            root.layout().expect("layout");
        }
    }

    fn set_source(image: &DependencyObject, uri: &str) {
        let source = BitmapImage::create();
        BitmapImage::set_uri_source_from_string(&source, Some(uri));
        image
            .set_value(PropertyIndex(PROP_IMAGE_SOURCE), Value::Object(source))
            .expect("Source");
    }

    /// Upstream's second asset (`StoreLogo.png`) is not in the test package; `square100.png`
    /// stands in for it.
    #[test]
    fn when_image_source_loads_while_open() {
        install_hover(hover_400);
        let factory = SkiaDrawingFactory::load_default().expect("libSkiaSharp loads");
        install_image_decoder(factory.create_image_decoder());
        install_asset_loader(AssetLoader::new(std::ptr::null_mut(), deferred_loader));
        take_image_log();
        let root = window(400.0, 300.0);
        let owner = button("owner");
        let image = Image::create();
        support::set_f64(&image, PROP_FRAMEWORKELEMENT_WIDTH, 180.0);
        support::set_f64(&image, PROP_FRAMEWORKELEMENT_HEIGHT, 120.0);
        UIElement::add_handler(&image, Image::IMAGE_OPENED, image_opened, std::ptr::null_mut(), None, false);
        UIElement::add_handler(&image, Image::IMAGE_FAILED, image_failed, std::ptr::null_mut(), None, false);
        let sut = ToolTip::create();
        let _ = ContentControl::set_content(&sut, Value::Object(image.clone()));
        set_tool_tip(&owner, Value::Object(sut.clone())).expect("SetToolTip");
        load(&root, &owner);

        ToolTip::set_is_open(&sut, true).expect("open");
        settle(&root);
        set_source(&image, "ms-appx:///Assets/my500x200.jpg");
        settle(&root);
        assert_eq!(take_image_log(), vec!["opened"], "The image did not open while the tooltip was showing.");
        let size = UIElement::render_size(&image);
        assert!(size.width > 0.0 && size.height > 0.0, "The image was not laid out with its bitmap.");

        ToolTip::set_is_open(&sut, false).expect("close");
        settle(&root);
        ToolTip::set_is_open(&sut, true).expect("reopen");
        settle(&root);
        set_source(&image, "ms-appx:///Assets/square100.png");
        settle(&root);
        assert_eq!(
            take_image_log(),
            vec!["opened"],
            "The image did not open while the reopened tooltip was showing."
        );
        ToolTip::set_is_open(&sut, false).expect("close");
        uninstall();
    }
    /// The Given_ToolTip ToggleButton rows (08-02): a ToggleButton owner whose tooltip content
    /// binds `Text` to its DataContext.
    fn toggle_button_owner(content: &Strong<DependencyObject>) -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>, Strong<DependencyObject>) {
        install_hover(hover_400);
        let root = window(400.0, 300.0);
        let toggle_button = uno_element::buttons::ToggleButton::create();
        let sut = ToolTip::create();
        let _ = ContentControl::set_content(&sut, Value::Object(content.clone()));
        set_tool_tip(&toggle_button, Value::Object(sut.clone())).expect("SetToolTip");
        let stack_panel = StackPanel::create();
        support::append_child(&stack_panel, &toggle_button);
        load(&root, &stack_panel);
        (root, toggle_button, sut, stack_panel)
    }

    fn bound_text_block() -> Strong<DependencyObject> {
        let text_block = TextBlock::create();
        set_binding(&text_block, PropertyIndex(PROP_TEXTBLOCK_TEXT), &Binding::create());
        text_block
    }

    #[test]
    fn when_toggle_button_data_context_set_on_tool_tip_owner_after() {
        let text_block = bound_text_block();
        let (root, toggle_button, sut, stack_panel) = toggle_button_owner(&text_block);
        set_dc(&stack_panel, "DataContext1");
        assert_eq!(dc(&toggle_button), s("DataContext1"));
        assert_eq!(dc(&sut), s("DataContext1"));
        ToolTip::set_is_open(&sut, true).expect("open");
        set_dc(&stack_panel, "DataContext2");
        root.layout().expect("layout");
        assert_eq!(dc(&toggle_button), s("DataContext2"));
        assert_eq!(dc(&sut), s("DataContext2"));
        assert_eq!(dc(&text_block), s("DataContext2"));
        ToolTip::set_is_open(&sut, false).expect("close");
        uninstall();
    }

    #[test]
    fn when_toggle_button_data_context_set_on_tool_tip_owner_before() {
        let text_block = bound_text_block();
        let (root, toggle_button, sut, stack_panel) = toggle_button_owner(&text_block);
        set_dc(&stack_panel, "DataContext1");
        assert_eq!(dc(&toggle_button), s("DataContext1"));
        assert_eq!(dc(&sut), s("DataContext1"));
        set_dc(&stack_panel, "DataContext2");
        ToolTip::set_is_open(&sut, true).expect("open");
        root.layout().expect("layout");
        for object in [&toggle_button, &sut, &text_block] {
            assert_eq!(dc(object), s("DataContext2"));
        }
        set_dc(&stack_panel, "DataContext3");
        root.layout().expect("layout");
        for object in [&toggle_button, &sut, &text_block] {
            assert_eq!(dc(object), s("DataContext3"));
        }
        ToolTip::set_is_open(&sut, false).expect("close");
        root.layout().expect("layout");
        set_dc(&stack_panel, "DataContext4");
        ToolTip::set_is_open(&sut, true).expect("reopen");
        root.layout().expect("layout");
        for object in [&toggle_button, &sut, &text_block] {
            assert_eq!(dc(object), s("DataContext4"));
        }
        ToolTip::set_is_open(&sut, false).expect("close");
        uninstall();
    }

    #[test]
    fn when_toggle_button_data_context_set_on_tool_tip_owner_nested() {
        let text_block = bound_text_block();
        let inner = StackPanel::create();
        support::append_child(&inner, &text_block);
        let (root, toggle_button, sut, stack_panel) = toggle_button_owner(&inner);
        set_dc(&stack_panel, "DataContext1");
        assert_eq!(dc(&toggle_button), s("DataContext1"));
        assert_eq!(dc(&sut), s("DataContext1"));
        ToolTip::set_is_open(&sut, true).expect("open");
        set_dc(&stack_panel, "DataContext2");
        root.layout().expect("layout");
        for object in [&toggle_button, &sut, &text_block] {
            assert_eq!(dc(object), s("DataContext2"));
        }
        ToolTip::set_is_open(&sut, false).expect("close");
        uninstall();
    }
}

// ---- ToolTipService.ToolTip as a property (11-03): the change registers the owner ----

/// `OnToolTipChanged` (ToolTipService_Partial.cpp:1608-1630) runs on every change of the property
/// (DependencyObject.cpp:2199-2216), whoever sets it.
mod tool_tip_property {
    use uno_binding::{Binding, set_binding};
    use uno_element::commands::AppBarButton;
    use uno_element::{Control, ControlTemplate, StackPanel, TemplateContext, TemplateFactory, activate_type};
    use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
    use uno_meta::tables::{
        PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_STYLE, PROP_TOOLTIPSERVICE_TOOLTIP,
        TYPE_APPBARBUTTON, TYPE_BORDER, TYPE_FRAMEWORKELEMENT, TYPES,
    };
    use uno_styling::{Setter, SetterBaseCollection, Style};

    use super::*;

    const TOOL_TIP: PropertyIndex = PropertyIndex(PROP_TOOLTIPSERVICE_TOOLTIP);
    /// The owner handlers of one registration.
    const HANDLERS: usize = 6;

    fn text(value: &str) -> Value {
        Value::Str(value.into())
    }

    /// Sets the property as the loader, a style or a C host does.
    fn set(owner: &DependencyObject, value: Value) {
        owner.set_value(TOOL_TIP, value).expect("ToolTipService.ToolTip");
    }

    fn owner() -> Strong<DependencyObject> {
        fixed_border(50.0, 50.0, 100.0, 50.0)
    }

    /// A page with `owner` in it, so that the owner is not the root visual.
    fn page_with(owner: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        let page = Grid::create();
        support::append_child(&page, owner);
        page
    }

    fn show(root: &support::TestRoot, page: &Strong<DependencyObject>) {
        root.set_content(page);
        root.layout().expect("layout");
    }

    /// Moves the mouse away, then onto the owner at `at` ms, waits the 800 ms delay and returns
    /// the text of the tooltip that opened.
    fn hover(root: &support::TestRoot, at: u64) -> Option<String> {
        mouse_move(root, 380.0, 250.0, at * TS);
        root.pump_at(at * TS);
        assert!(open_tooltip(root).is_none(), "the pointer left");
        mouse_move(root, 100.0, 75.0, at * TS);
        root.pump_at((at + 800) * TS);
        open_tooltip(root).map(|tooltip| tooltip_text(&tooltip))
    }

    #[test]
    fn tool_tip_set_as_a_property_opens_on_hover_and_keyboard_focus() {
        install_hover(hover_400);
        let root = window(400.0, 300.0);
        let owner = fixed_control(50.0, 50.0, 100.0, 50.0);
        let hit_area = fixed_border(0.0, 0.0, 100.0, 50.0);
        ContentControl::set_content(&owner, Value::Object(hit_area)).expect("content");
        show(&root, &page_with(&owner));

        set(&owner, text("Save"));
        assert_eq!(hover(&root, 0).as_deref(), Some("Save"));

        mouse_move(&root, 380.0, 250.0, 800 * TS);
        assert!(open_tooltip(&root).is_none());
        root.pump_at(2000 * TS);
        assert!(UIElement::focus(&owner, FocusState::Keyboard), "keyboard focus");
        support::drain_posted_work();
        root.pump_at(2800 * TS);
        assert_eq!(open_tooltip(&root).map(|tip| tooltip_text(&tip)).as_deref(), Some("Save"));
        uninstall();
    }

    #[test]
    fn tool_tip_property_set_before_the_owner_enters_the_tree_opens_on_hover() {
        install_hover(hover_400);
        let owner = owner();
        set(&owner, text("early"));
        let tooltip = get_actual_tool_tip(&owner).expect("registered off the tree");
        assert_eq!(tooltip_text(&tooltip), "early");

        let root = window(400.0, 300.0);
        show(&root, &page_with(&owner));
        assert_eq!(hover(&root, 0).as_deref(), Some("early"));
        assert!(open_tooltip(&root).is_some_and(|open| open.ptr_eq(&tooltip)));
        uninstall();
    }

    #[test]
    fn tool_tip_from_a_style_setter_follows_the_style() {
        install_hover(hover_400);
        let root = window(400.0, 300.0);
        let owner = owner();
        show(&root, &page_with(&owner));
        let style = Style::create_for_target(TypeIndex(TYPE_BORDER));
        SetterBaseCollection::add(&Style::setters(&style), &Setter::create_with(TOOL_TIP, text("styled")))
            .expect("setter");

        let property = PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE);
        owner.set_value(property, Value::Object(style)).expect("Style");
        assert_eq!(hover(&root, 0).as_deref(), Some("styled"));
        owner.set_value(property, Value::Null).expect("no Style");
        assert!(open_tooltip(&root).is_none(), "the setter's tooltip closed");
        assert!(get_actual_tool_tip(&owner).is_none());
        assert_eq!(hover(&root, 1000), None);
        uninstall();
    }

    #[test]
    fn tool_tip_from_a_binding_follows_the_source() {
        install_hover(hover_400);
        let root = window(400.0, 300.0);
        let owner = owner();
        show(&root, &page_with(&owner));
        set_binding(&owner, TOOL_TIP, &Binding::with_path(""));
        let data_context = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);

        owner.set_value(data_context, text("one")).expect("DataContext");
        assert_eq!(hover(&root, 0).as_deref(), Some("one"));
        owner.set_value(data_context, text("two")).expect("DataContext");
        assert_eq!(hover(&root, 1000).as_deref(), Some("two"));
        owner.clear_value(TOOL_TIP).expect("clear");
        assert!(get_actual_tool_tip(&owner).is_none());
        assert_eq!(hover(&root, 2000), None);
        uninstall();
    }

    #[test]
    fn tool_tip_opens_again_after_its_page_left_the_tree_and_came_back() {
        install_hover(hover_400);
        let root = window(400.0, 300.0);
        let owner = owner();
        let page = page_with(&owner);
        show(&root, &page);
        set(&owner, text("back"));
        let tooltip = get_actual_tool_tip(&owner).expect("tooltip");
        assert_eq!(hover(&root, 0).as_deref(), Some("back"));

        // Leaving closes the open tooltip.
        let other = Grid::create();
        show(&root, &other);
        assert!(!ToolTip::is_open(&tooltip));
        assert!(open_popups(&root).is_empty());

        // The page comes back, and leaves again while the tooltip waits to open.
        show(&root, &page);
        assert_eq!(hover(&root, 1000).as_deref(), Some("back"));
        mouse_move(&root, 380.0, 250.0, 1800 * TS);
        root.pump_at(2500 * TS);
        mouse_move(&root, 100.0, 75.0, 2500 * TS);
        show(&root, &other);
        root.pump_at(3500 * TS);
        assert!(open_popups(&root).is_empty(), "leaving stopped the timer");

        show(&root, &page);
        assert_eq!(hover(&root, 4000).as_deref(), Some("back"));
        assert!(get_actual_tool_tip(&owner).is_some_and(|tip| tip.ptr_eq(&tooltip)), "the same ToolTip");
        // An open tooltip has one more: it follows the theme of its owner (Uno ToolTip.cs:249-263).
        assert_eq!(handler_count(&owner), HANDLERS + 1);
        ToolTip::set_is_open(&tooltip, false).expect("IsOpen");
        assert_eq!(handler_count(&owner), HANDLERS);
        uninstall();
    }

    /// The handler on the root visual belongs to the root the owner is in now: from a nested
    /// owner back to the outer one, only the root's PointerMoved can reopen the outer tooltip
    /// (`OnRootVisualPointerMoved`, ToolTipService_Partial.cpp:1483-1587).
    #[test]
    fn nested_owners_registered_off_the_tree_use_the_handler_of_their_root() {
        install_hover(hover_400);
        let outer = Grid::create();
        outer
            .set_value(
                PropertyIndex(uno_meta::tables::PROP_PANEL_BACKGROUND),
                Value::Object(SolidColorBrush::create()),
            )
            .expect("background");
        let inner = owner();
        support::append_child(&outer, &inner);
        set(&outer, text("outer"));
        set(&inner, text("inner"));
        let page = page_with(&outer);

        let root = window(400.0, 300.0);
        show(&root, &page);
        mouse_move(&root, 300.0, 200.0, 0);
        mouse_move(&root, 100.0, 75.0, 0);
        root.pump_at(800 * TS);
        assert_eq!(open_tooltip(&root).map(|tip| tooltip_text(&tip)).as_deref(), Some("inner"));
        mouse_move(&root, 300.0, 200.0, 1500 * TS);
        mouse_move(&root, 301.0, 200.0, 1500 * TS);
        root.pump_at(3000 * TS);
        assert_eq!(open_tooltip(&root).map(|tip| tooltip_text(&tip)).as_deref(), Some("outer"));
        uninstall();
    }

    /// The first hover connects the root to the service; the single-open rule must still know a
    /// tooltip that the app opened before that.
    #[test]
    fn the_first_hover_closes_a_tool_tip_that_the_app_opened_before_it() {
        install_hover(hover_400);
        let owner = owner();
        let page = page_with(&owner);
        let other = fixed_border(200.0, 50.0, 50.0, 50.0);
        support::append_child(&page, &other);
        set(&owner, text("hovered"));
        let opened = ToolTip::create();
        set(&other, Value::Object(opened.clone()));
        let root = window(400.0, 300.0);
        show(&root, &page);

        ToolTip::set_is_open(&opened, true).expect("open");
        mouse_move(&root, 100.0, 75.0, 0);
        root.pump_at(800 * TS);
        assert!(!ToolTip::is_open(&opened), "at most one tooltip is open");
        assert_eq!(open_popups(&root).len(), 1);
        uninstall();
    }

    #[test]
    fn changing_the_property_while_open_closes_the_old_tool_tip_and_shows_the_new_one_next() {
        install_hover(hover_400);
        let root = window(400.0, 300.0);
        let owner = owner();
        show(&root, &page_with(&owner));
        set(&owner, text("a"));
        let old = get_actual_tool_tip(&owner).expect("tooltip a");
        assert_eq!(hover(&root, 0).as_deref(), Some("a"));

        set(&owner, text("b"));
        assert!(!ToolTip::is_open(&old), "the old tooltip closed");
        assert!(open_popups(&root).is_empty());
        assert_eq!(hover(&root, 1000).as_deref(), Some("b"));
        uninstall();
    }

    extern "C" fn set_from_closed(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
        // SAFETY: the test keeps its owner alive while the tooltip can raise Closed.
        let owner = unsafe { &*ctx.cast::<DependencyObject>() };
        set(owner, text("from Closed"));
    }

    /// The change that runs last wins, whether the outer change replaces or clears the value.
    #[test]
    fn a_closed_handler_that_sets_another_tool_tip_wins() {
        install_hover(hover_400);
        for (at, new_value) in [(0, text("outer")), (2000, Value::Null)] {
            let root = window(400.0, 300.0);
            let owner = owner();
            show(&root, &page_with(&owner));
            set(&owner, text("first"));
            let first = get_actual_tool_tip(&owner).expect("tooltip");
            let ctx = std::ptr::from_ref::<DependencyObject>(&owner).cast_mut().cast();
            ToolTip::add_closed_handler(&first, set_from_closed, ctx, None);
            assert_eq!(hover(&root, at).as_deref(), Some("first"));

            set(&owner, new_value);
            assert!(open_popups(&root).is_empty());
            assert_eq!(get_tool_tip(&owner), text("from Closed"));
            let actual = get_actual_tool_tip(&owner).expect("the handler's tooltip");
            assert_eq!(tooltip_text(&actual), "from Closed");
            assert_eq!(handler_count(&owner), HANDLERS, "one registration");
            assert_eq!(hover(&root, at + 1000).as_deref(), Some("from Closed"));
        }
        uninstall();
    }

    #[test]
    fn one_owner_has_one_set_of_handlers_after_ten_changes() {
        let root = window(400.0, 300.0);
        let owner = owner();
        show(&root, &page_with(&owner));
        let (handlers, visibility, enabled) =
            (handler_count(&owner), visibility_observers(&owner), enabled_observers(&owner));
        for index in 0..5 {
            set(&owner, text(&format!("property {index}")));
            set_tool_tip(&owner, text(&format!("function {index}"))).expect("set ToolTip");
        }
        // The same value again changes nothing.
        let tooltip = get_actual_tool_tip(&owner).expect("tooltip");
        set(&owner, text("function 4"));
        set_tool_tip(&owner, text("function 4")).expect("set ToolTip");
        assert!(get_actual_tool_tip(&owner).is_some_and(|tip| tip.ptr_eq(&tooltip)));

        assert_eq!(handler_count(&owner), handlers + HANDLERS);
        assert_eq!(visibility_observers(&owner), visibility + 1);
        assert_eq!(enabled_observers(&owner), enabled + 1);
        owner.clear_value(TOOL_TIP).expect("clear");
        assert!(get_actual_tool_tip(&owner).is_none());
        assert_eq!(handler_count(&owner), handlers);
        assert_eq!(visibility_observers(&owner), visibility);
        assert_eq!(enabled_observers(&owner), enabled);
    }

    /// T-11-06: the registration belongs to the owner.
    #[test]
    fn a_dropped_owner_frees_its_tool_tip() {
        install_hover(hover_400);
        for value in [None, Some("string")] {
            let make = || match value {
                Some(string) => text(string),
                None => Value::Object(ToolTip::create()),
            };
            let off_tree = owner();
            set(&off_tree, make());
            let weak = (
                off_tree.downgrade(),
                get_actual_tool_tip(&off_tree).expect("tooltip").downgrade(),
            );
            drop(off_tree);
            assert!(weak.0.upgrade().is_none(), "the owner off the tree is freed");
            assert!(weak.1.upgrade().is_none(), "and its tooltip");

            let root = window(400.0, 300.0);
            let owner = owner();
            let page = page_with(&owner);
            show(&root, &page);
            set(&owner, make());
            assert!(hover(&root, 0).is_some(), "opened once");
            let weak = (owner.downgrade(), get_actual_tool_tip(&owner).expect("tooltip").downgrade());
            show(&root, &Grid::create());
            root.pump_at(900 * TS);
            drop((owner, page));
            assert!(weak.0.upgrade().is_none(), "the owner that was in the tree is freed");
            assert!(weak.1.upgrade().is_none(), "and its tooltip");
        }
        uninstall();
    }

    /// `OnToolTipChanged` registers a FrameworkElement only.
    #[test]
    fn an_object_that_is_not_a_framework_element_keeps_the_value_and_registers_nothing() {
        let run = uno_element::Run::create();
        set(&run, text("tip"));
        assert_eq!(get_tool_tip(&run), text("tip"));
        assert!(get_actual_tool_tip(&run).is_none());
        set_tool_tip(&run, text("other")).expect("set ToolTip");
        assert_eq!(get_tool_tip(&run), text("other"));
        assert!(get_actual_tool_tip(&run).is_none());
        assert_eq!(handler_count(&run), 0);
    }

    /// Every class hook reaches FrameworkElement's, where the registration happens.
    #[test]
    fn every_framework_element_that_can_be_created_registers() {
        let _root = window(400.0, 300.0);
        let mut created = 0;
        for ty in TYPES {
            let index = TypeIndex(ty.id);
            if !is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), index) {
                continue;
            }
            let Ok(element) = activate_type(index) else { continue };
            created += 1;
            set(&element, text("tip"));
            assert!(get_actual_tool_tip(&element).is_some(), "{} registers", ty.name);
        }
        assert!(created > 50, "only {created} types were created");
    }

    // ---- the tooltip that an AppBarButton gives itself ----

    fn hit_testable(_: &mut TemplateContext) -> Strong<DependencyObject> {
        fixed_border(0.0, 0.0, 100.0, 50.0)
    }

    /// `UpdateToolTip` (AppBarButtonHelpers.h:265-321) only sets the property. The accelerator text
    /// comes from `KeyboardAcceleratorTextOverride`: the text of a `KeyboardAccelerator` is not
    /// ported (tracking/deviations/08-13-command-bar.md).
    #[test]
    fn app_bar_button_with_accelerator_text_opens_its_own_tool_tip() {
        install_hover(hover_400);
        let root = window(400.0, 300.0);
        let button = AppBarButton::create();
        let template = ControlTemplate::create_for_target(TypeIndex(TYPE_APPBARBUTTON), TemplateFactory::new(hit_testable));
        Control::set_template(&button, Some(&template)).expect("template");
        AppBarButton::set_label(&button, "Save").expect("Label");
        AppBarButton::set_keyboard_accelerator_text_override(&button, "Ctrl+S").expect("accelerator text");
        support::set_thickness(
            &button,
            PROP_FRAMEWORKELEMENT_MARGIN,
            Thickness { left: 50.0, top: 50.0, right: 0.0, bottom: 0.0 },
        );
        support::set_enum(&button, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
        let page = StackPanel::create();
        support::append_child(&page, &button);
        show(&root, &page);
        assert_eq!(hover(&root, 0).as_deref(), Some("Save (Ctrl+S)"));

        set(&button, text("The app's"));
        AppBarButton::set_keyboard_accelerator_text_override(&button, "Ctrl+Q").expect("accelerator text");
        assert_eq!(hover(&root, 2000).as_deref(), Some("The app's"));
        uninstall();
    }
}

/// `ToolTip::OnToolTipSizeChanged` (ToolTip_Partial.cpp:95-107, 1899-1905): an open tooltip that
/// changes size is placed again.
mod size_changes {
    use uno_meta::tables::EVENT_FRAMEWORKELEMENT_SIZECHANGED;

    use super::*;

    /// `PlacementMode.Bottom` and `PlacementMode.Mouse`.
    const BOTTOM: i64 = 2;
    const MOUSE: i64 = 7;

    /// (left, top, width, height) in the window.
    type Bounds = (f64, f64, f64, f64);
    /// Opens the tooltip at a time in ms.
    type Open = dyn Fn(&Page, u64);

    struct Page {
        root: support::TestRoot,
        owner: Strong<DependencyObject>,
        /// Another control, to move the focus to.
        other: Strong<DependencyObject>,
        tooltip: Strong<DependencyObject>,
        text: Strong<DependencyObject>,
    }

    /// A 400x300 window with a 100x40 owner at (100, `top`), and a tooltip of one line of text.
    fn page(top: f64) -> Page {
        install_hover(hover_400);
        support::install_committed_fonts();
        let root = window(400.0, 300.0);
        let owner = fixed_control(100.0, top, 100.0, 40.0);
        let area = Value::Object(fixed_border(0.0, 0.0, 100.0, 40.0));
        ContentControl::set_content(&owner, area).expect("Content");
        let grid = Grid::create();
        support::append_child(&grid, &owner);
        let other = fixed_control(300.0, 200.0, 20.0, 20.0);
        support::append_child(&grid, &other);
        root.set_content(&grid);
        root.layout().expect("layout");
        let text = TextBlock::create();
        TextBlock::set_text(&text, Value::Str("one line".into())).expect("Text");
        let tooltip = ToolTip::create();
        ContentControl::set_content(&tooltip, Value::Object(text.clone())).expect("Content");
        set_tool_tip(&owner, Value::Object(tooltip.clone())).expect("ToolTip");
        Page { root, owner, other, tooltip, text }
    }

    impl Page {
        fn open(&self) {
            ToolTip::set_is_open(&self.tooltip, true).expect("IsOpen");
            self.root.layout().expect("layout");
        }

        fn grow(&self, lines: usize) {
            let text = vec!["a much longer line"; lines].join("\n");
            TextBlock::set_text(&self.text, Value::Str(text.into())).expect("Text");
            self.root.layout().expect("layout");
        }

        fn bounds(&self) -> Bounds {
            self.root.layout().expect("layout");
            let (left, top) = popup_offsets(&self.root);
            let size = UIElement::render_size(&self.tooltip);
            (left, top, f64::from(size.width), f64::from(size.height))
        }
    }

    /// In the window, and above or below the owner at `top`.
    fn assert_placed((left, y, width, height): Bounds, top: f64, label: &str) {
        let bounds = (left, y, width, height);
        assert!(left >= 0.0 && left + width <= 400.0, "{label}: {bounds:?}");
        assert!(y >= 0.0 && y + height <= 300.0, "{label}: {bounds:?}");
        assert!(y + height <= top || y >= top + 40.0, "{label}: covers its owner: {bounds:?}");
    }

    #[test]
    fn an_open_tool_tip_that_grows_stays_in_the_window_and_off_its_owner() {
        // Above its owner at the bottom edge, and below it with room above only.
        for (placement, top) in [(None, 255.0), (Some(BOTTOM), 220.0)] {
            let page = page(top);
            if let Some(placement) = placement {
                ToolTip::set_placement(&page.tooltip, placement).expect("Placement");
            }
            page.open();
            let before = page.bounds();
            assert_placed(before, top, "one line");
            page.grow(5);
            let after = page.bounds();
            assert!(after.3 > before.3 + 40.0, "it grew: {before:?} {after:?}");
            assert_placed(after, top, "five lines");

            // The same as a tooltip that opens with this text.
            ToolTip::set_is_open(&page.tooltip, false).expect("IsOpen");
            page.open();
            assert_eq!(page.bounds(), after, "{placement:?}: opened again");
            uninstall();
        }
    }

    #[test]
    fn the_first_open_has_the_bounds_of_the_second() {
        let hover = |page: &Page, at: u64| {
            mouse_move(&page.root, 150.0, 120.0, at * TS);
            page.root.pump_at((at + 800) * TS);
        };
        let focus = |page: &Page, at: u64| {
            page.root.pump_at(at * TS);
            assert!(UIElement::focus(&page.owner, FocusState::Keyboard));
            support::drain_posted_work();
            page.root.pump_at((at + 800) * TS);
        };
        let set = |page: &Page, _: u64| page.open();
        let ways: [(&str, &Open); 3] =
            [("hover", &hover), ("focus", &focus), ("IsOpen", &set)];
        for (label, open) in ways {
            let page = page(100.0);
            open(&page, 0);
            let first = page.bounds();
            assert_placed(first, 100.0, label);
            mouse_move(&page.root, 380.0, 280.0, 900 * TS);
            ToolTip::set_is_open(&page.tooltip, false).expect("IsOpen");
            assert!(UIElement::focus(&page.other, FocusState::Keyboard));
            support::drain_posted_work();
            assert!(open_popups(&page.root).is_empty(), "{label}: closed");
            open(&page, 5000);
            assert_eq!(page.bounds(), first, "{label}");
            uninstall();
        }
    }

    #[test]
    fn a_tool_tip_at_the_pointer_stays_where_it_opened() {
        for placement in [None, Some(MOUSE)] {
            let page = page(200.0);
            if let Some(placement) = placement {
                ToolTip::set_placement(&page.tooltip, placement).expect("Placement");
            }
            mouse_move(&page.root, 120.0, 220.0, 0);
            page.root.pump_at(800 * TS);
            assert!(ToolTip::is_open(&page.tooltip), "{placement:?}");
            let opened = page.bounds();
            mouse_move(&page.root, 190.0, 220.0, 900 * TS);
            assert_eq!(page.bounds(), opened, "{placement:?}: the pointer moves on its owner");
            page.grow(3);
            let grown = page.bounds();
            // The room on the right does not change the side, so only the pointer could move it.
            if placement == Some(MOUSE) {
                assert_eq!(grown.0, opened.0, "{placement:?}: the pointer it opened with");
            } else {
                let centre = |bounds: Bounds| bounds.0 + bounds.2 / 2.0;
                assert!(
                    (centre(grown) - centre(opened)).abs() <= 1.0,
                    "{placement:?}: {opened:?} {grown:?}"
                );
            }
            uninstall();
        }
    }

    thread_local! {
        static TO_CLOSE: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    }

    extern "C" fn close(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        if let Some(tooltip) = TO_CLOSE.take() {
            ToolTip::set_is_open(&tooltip, false).expect("IsOpen");
        }
    }

    #[test]
    fn a_size_changed_handler_may_close_the_tool_tip() {
        for on_content in [false, true] {
            let page = page(255.0);
            page.open();
            let sender = if on_content { &page.text } else { &page.tooltip };
            uno_props::events::add_handler_record(
                sender,
                EventIndex(EVENT_FRAMEWORKELEMENT_SIZECHANGED),
                close,
                std::ptr::null_mut(),
                None,
                false,
            );
            TO_CLOSE.set(Some(page.tooltip.clone()));
            page.grow(5);
            assert!(TO_CLOSE.take().is_none(), "the handler ran");
            assert!(!ToolTip::is_open(&page.tooltip));
            assert!(open_popups(&page.root).is_empty());
            page.open();
            assert_placed(page.bounds(), 255.0, "opened again");
            uninstall();
        }
    }
}

mod closed_while_it_opens {
    use uno_meta::tables::{EVENT_FRAMEWORKELEMENT_ACTUALTHEMECHANGED, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME};

    use super::*;

    thread_local! {
        /// The tooltip, and the values of `IsOpen` that the next handler sets on it.
        static ACTION: RefCell<Option<(Strong<DependencyObject>, &'static [bool])>> = const { RefCell::new(None) };
    }

    extern "C" fn act(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        if let Some((tooltip, values)) = ACTION.take() {
            for value in values {
                ToolTip::set_is_open(&tooltip, *value).expect("IsOpen");
            }
        }
    }

    /// The `Closed` handler of the tooltip that was open, or a handler of the theme that the
    /// tooltip takes from its owner, closes the tooltip before its popup is open.
    #[test]
    fn a_tool_tip_that_a_handler_closes_while_it_opens_leaves_no_popup() {
        for (by_theme, values) in [(false, &[false][..]), (false, &[false, true]), (true, &[false])] {
            let case = format!("theme: {by_theme}, {values:?}");
            let page = Grid::create();
            let owners = [50.0, 200.0].map(|x| fixed_border(x, 50.0, 50.0, 50.0));
            let [first, second] = owners.each_ref().map(|owner| {
                support::append_child(&page, owner);
                let tooltip = ToolTip::create();
                set_tool_tip(owner, Value::Object(tooltip.clone())).expect("ToolTip");
                tooltip
            });
            let root = window(400.0, 300.0);
            root.set_content(&page);
            root.layout().expect("layout");
            let handlers = handler_count(&owners[1]);

            if by_theme {
                // The tooltip keeps the dark theme of its first open until it opens again.
                support::set_enum(&owners[1], PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, 2);
                for open in [true, false] {
                    ToolTip::set_is_open(&second, open).expect("IsOpen");
                }
                support::set_enum(&owners[1], PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, 0);
                let event = EventIndex(EVENT_FRAMEWORKELEMENT_ACTUALTHEMECHANGED);
                uno_props::events::add_handler_record(&second, event, act, std::ptr::null_mut(), None, false);
            } else {
                ToolTip::add_closed_handler(&first, act, std::ptr::null_mut(), None);
                ToolTip::set_is_open(&first, true).expect("IsOpen");
            }
            ACTION.set(Some((second.clone(), values)));
            reset_events();
            watch_tooltip(&second);
            ToolTip::set_is_open(&second, true).expect("IsOpen");
            assert!(ACTION.take().is_none(), "{case}: the handler ran");

            let open = *values.last().unwrap();
            assert_eq!(ToolTip::is_open(&second), open, "{case}");
            assert_eq!(open_popups(&root).len(), usize::from(open), "{case}: the popups");
            assert_eq!(uno_element::is_live(&second), open, "{case}: live");
            assert_eq!(second.parent().is_some(), open, "{case}: the popup lets it go");
            assert_eq!(handler_count(&owners[1]), handlers + usize::from(open), "{case}: the theme handler");
            assert_eq!((opened_count(), closed_count()), (u32::from(open), 1), "{case}: Opened and Closed");

            // It works as before.
            for open in [true, false] {
                ToolTip::set_is_open(&second, open).expect("IsOpen");
                assert_eq!(open_popups(&root).len(), usize::from(open), "{case}: {open}");
                assert_eq!(handler_count(&owners[1]), handlers + usize::from(open), "{case}: {open}");
            }
        }
    }
}

/// When the popup of a closing tooltip goes: after the transition to `Closed` and the storyboard of
/// the state, and at once when nothing would tell the end (T-14-28).
mod every_close_ends {
    use uno_anim::{ClockState, DoubleAnimation, Storyboard};
    use uno_base::Weak;
    use uno_element::scrolling::ScrollBar;
    use uno_element::{
        Control, ControlTemplate, FadeOutThemeAnimation, TemplateContext, TemplateFactory,
        VisualState, VisualStateGroup, VisualStateManager, VisualTransition,
    };
    use uno_meta::metadata_api::TypeIndex;
    use uno_meta::tables::{
        PROP_DOUBLEANIMATION_FROM, PROP_DOUBLEANIMATION_TO, PROP_FADEOUTTHEMEANIMATION_TARGETNAME,
        PROP_TIMELINE_DURATION, TYPE_TOOLTIP,
    };
    use uno_props::StructValue;
    use uno_types::Duration;

    use super::*;

    /// The storyboard of a state or of a transition.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Plays {
        No,
        /// 100 ms on the opacity.
        Fade,
        /// The animation names no target: its begin fails.
        NoTarget,
        /// The animation names a part that is not there: it is dropped.
        UnknownName,
        /// Two animations of one property: the begin fails.
        Twice,
        /// A `FadeOutThemeAnimation`, 167 ms on the hidden opacity.
        ThemeFade,
        /// The same without a target, and with a part that is not there.
        ThemeNoTarget,
        ThemeUnknownName,
    }
    use Plays::*;

    /// A transition of the test template: the length in ms that is generated, and a storyboard.
    type Transition = Option<(i64, Plays)>;

    thread_local! {
        /// `Closed` of the next template, and the transition to it.
        static TEMPLATE: Cell<(Plays, Transition)> = const { Cell::new((No, None)) };
        /// The start of the present step, in ms: the clock never goes back.
        static START: Cell<u64> = const { Cell::new(0) };
        static REOPEN: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    }

    fn duration(ms: i64) -> Duration {
        Duration::TimeSpan(ms * 10_000)
    }

    fn storyboard(plays: Plays, from: f64, to: f64) -> Option<Strong<DependencyObject>> {
        let targets: &[Option<&str>] = match plays {
            No => return None,
            Fade | ThemeFade => &[Some("LayoutRoot")],
            NoTarget | ThemeNoTarget => &[None],
            UnknownName | ThemeUnknownName => &[Some("Nobody")],
            Twice => &[Some("LayoutRoot"); 2],
        };
        let storyboard = Storyboard::create();
        for target in targets {
            if matches!(plays, ThemeFade | ThemeNoTarget | ThemeUnknownName) {
                let animation = FadeOutThemeAnimation::create();
                if let Some(target) = target {
                    let property = PropertyIndex(PROP_FADEOUTTHEMEANIMATION_TARGETNAME);
                    animation.set_value(property, Value::Str((*target).into())).expect("TargetName");
                }
                Storyboard::add_child(&storyboard, &animation).expect("child");
                continue;
            }
            let animation = DoubleAnimation::create();
            for (property, value) in [
                (PROP_DOUBLEANIMATION_FROM, Value::F64(from)),
                (PROP_DOUBLEANIMATION_TO, Value::F64(to)),
                (PROP_TIMELINE_DURATION, Value::Struct(StructValue::Duration(duration(100)))),
            ] {
                animation.set_value(PropertyIndex(property), value).expect("set");
            }
            if let Some(target) = target {
                Storyboard::set_target_name(&animation, target).expect("TargetName");
            }
            Storyboard::set_target_property(&animation, "Opacity").expect("TargetProperty");
            Storyboard::add_child(&storyboard, &animation).expect("child");
        }
        Some(storyboard)
    }

    fn template_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let (closed_plays, transition) = TEMPLATE.get();
        let root = uno_element::ContentPresenter::create();
        cx.register_name("LayoutRoot", &root).expect("register LayoutRoot");
        let group = VisualStateGroup::create_named("OpenStates");
        for (name, storyboard) in
            [("Closed", storyboard(closed_plays, 1.0, 0.0)), ("Opened", storyboard(Fade, 0.0, 1.0))]
        {
            let state = VisualState::create_named(name);
            VisualState::set_storyboard(&state, storyboard.as_ref()).expect("Storyboard");
            VisualStateGroup::add_state(&group, &state).expect("state");
        }
        if let Some((ms, plays)) = transition {
            let transition = VisualTransition::create_between(None, Some("Closed"));
            VisualTransition::set_generated_duration(&transition, duration(ms)).expect("duration");
            let own = storyboard(plays, 1.0, 0.0);
            VisualTransition::set_storyboard(&transition, own.as_ref()).expect("Storyboard");
            VisualStateGroup::add_transition(&group, &transition).expect("transition");
        }
        VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
        root
    }

    struct Tip {
        root: support::TestRoot,
        tooltip: Strong<DependencyObject>,
    }

    /// A tick `ms` after the start of the present step.
    fn at(ms: u64) {
        uno_anim::time_manager::tick((START.get() + ms) * 1_000_000);
    }

    fn play_to_the_end() {
        for ms in [0, 300, 316, 600, 616] {
            at(ms);
        }
        START.set(START.get() + 1000);
        at(0);
    }

    /// An open tooltip whose `Opened` storyboard is over.
    fn open_tip(closed: Plays, transition: Transition) -> Tip {
        TEMPLATE.set((closed, transition));
        let root = window(400.0, 300.0);
        let target = border_owner(&root, 100.0, 100.0, 100.0, 40.0);
        let tooltip = ToolTip::create();
        let template = ControlTemplate::create_for_target(
            TypeIndex(TYPE_TOOLTIP),
            TemplateFactory::new(template_root),
        );
        Control::set_template(&tooltip, Some(&template)).expect("Template");
        let _ = ContentControl::set_content(&tooltip, Value::Str("tip".into()));
        ToolTip::set_placement_target(&tooltip, Some(&target)).expect("PlacementTarget");
        let tip = Tip { root, tooltip };
        at(0);
        tip.set_open(true);
        play_to_the_end();
        reset_events();
        watch_tooltip(&tip.tooltip);
        tip
    }

    impl Tip {
        fn set_open(&self, open: bool) {
            ToolTip::set_is_open(&self.tooltip, open).expect("IsOpen");
        }

        fn has_popup(&self) -> bool {
            !open_popups(&self.root).is_empty()
        }

        fn group(&self) -> Strong<DependencyObject> {
            let root = Control::template_root(&self.tooltip).expect("template root");
            VisualStateManager::visual_state_groups(&root).remove(0)
        }

        /// It is open, its `Opened` storyboard plays from here to its end, and nothing closes it.
        fn assert_it_opens(&self, what: &str) {
            assert!(ToolTip::is_open(&self.tooltip), "{what}: IsOpen");
            assert!(self.has_popup(), "{what}: the popup");
            let opened = VisualStateGroup::states(&self.group()).remove(1);
            let storyboard = VisualState::storyboard(&opened).expect("Storyboard");
            assert_eq!(Storyboard::get_current_state(&storyboard), ClockState::Active, "{what}: Opened plays");
            let closed = closed_count();
            play_to_the_end();
            assert_eq!(Storyboard::get_current_state(&storyboard), ClockState::Filling, "{what}: Opened holds");
            assert!(self.has_popup(), "{what}: it stays open");
            assert_eq!(closed_count(), closed, "{what}: no Closed after it opened");
            let state = VisualStateGroup::current_state(&self.group()).expect("a state");
            assert_eq!(VisualState::name(&state).as_deref(), Some("Opened"), "{what}");
        }
    }

    #[test]
    fn a_close_that_nothing_would_end_ends_at_once() {
        for (closed, transition) in [
            (No, None),
            (NoTarget, None),
            (UnknownName, None),
            (Twice, None),
            (ThemeNoTarget, None),
            (ThemeUnknownName, None),
            (No, Some((0, No))),
            // The storyboard of the transition fails, so there is nothing to wait for.
            (No, Some((100, NoTarget))),
            (Fade, Some((0, NoTarget))),
            (No, Some((100, ThemeNoTarget))),
        ] {
            let what = format!("{closed:?}, {transition:?}");
            let tip = open_tip(closed, transition);
            tip.set_open(false);
            assert!(!tip.has_popup(), "{what}: the popup is closed");
            assert_eq!(closed_count(), 1, "{what}: Closed");
            play_to_the_end();
            assert_eq!(closed_count(), 1, "{what}: Closed comes once");
            tip.set_open(true);
            tip.assert_it_opens(&what);
        }
    }

    #[test]
    fn a_close_ends_after_the_transition_and_the_storyboard() {
        for (closed, transition, open_at, closed_at) in [
            (Fade, None, &[0, 50][..], 116),
            (ThemeFade, None, &[0, 50, 150], 183),
            (No, Some((0, ThemeFade)), &[0, 50, 150], 183),
            (Fade, Some((100, No)), &[0, 50, 150], 250),
            (Fade, Some((0, Fade)), &[0, 50, 150], 250),
            (No, Some((100, No)), &[0, 50], 116),
            // The transition ends, and then the state has nothing that runs.
            (NoTarget, Some((100, No)), &[0, 50], 116),
        ] {
            let what = format!("{closed:?}, {transition:?}");
            let tip = open_tip(closed, transition);
            tip.set_open(false);
            for ms in open_at {
                at(*ms);
                assert!(tip.has_popup(), "{what}: open at {ms} ms");
                assert_eq!(closed_count(), 0, "{what}: at {ms} ms");
                // The end of the transition comes with a frame of its own.
                if *ms == 50 && closed_at > 200 {
                    at(116);
                    assert!(tip.has_popup(), "{what}: the transition is over, not the state");
                }
            }
            at(closed_at);
            at(closed_at + 16);
            assert!(!tip.has_popup(), "{what}: closed at {closed_at} ms");
            assert_eq!(closed_count(), 1, "{what}: Closed");
            play_to_the_end();
            assert_eq!(closed_count(), 1, "{what}: Closed comes once");
            tip.set_open(true);
            tip.assert_it_opens(&what);
        }
    }

    /// D-09: nothing is left to wait for, so the popup does not stay for a frame.
    #[test]
    fn a_fade_does_not_hold_the_popup_when_animations_are_off() {
        let tip = open_tip(ThemeFade, None);
        ScrollBar::set_animations_enabled(false);
        tip.set_open(false);
        assert!(!tip.has_popup(), "the popup is closed");
        assert_eq!(closed_count(), 1, "Closed");
        ScrollBar::set_animations_enabled(true);
        tip.set_open(true);
        tip.assert_it_opens("animations on again");
    }

    /// T-14-17: a fade that nobody sees ends too.
    #[test]
    fn a_tool_tip_that_is_hidden_while_it_fades_closes() {
        let tip = open_tip(ThemeFade, None);
        support::set_visibility(&tip.tooltip, false);
        tip.set_open(false);
        assert!(tip.has_popup(), "it fades");
        play_to_the_end();
        assert!(!tip.has_popup(), "the popup is closed");
        assert_eq!(closed_count(), 1, "Closed comes once");
    }

    /// T-14-19: what the fades made does not pile up, and goes with the tooltip.
    #[test]
    fn a_tool_tip_that_opens_and_closes_leaves_no_object_behind() {
        let tip = open_tip(ThemeFade, None);
        let closed = VisualStateGroup::states(&tip.group()).remove(0);
        let storyboard = VisualState::storyboard(&closed).expect("Storyboard");
        let fade = Storyboard::children(&storyboard).remove(0);
        let mut made: Vec<Weak<DependencyObject>> = Vec::new();
        for round in 0..50 {
            tip.set_open(false);
            let generated = Storyboard::children(&fade).remove(0);
            made.push(generated.downgrade());
            made.extend(Storyboard::children(&generated).iter().map(Strong::downgrade));
            drop(generated);
            play_to_the_end();
            assert!(!tip.has_popup(), "round {round}: closed");
            tip.set_open(true);
            play_to_the_end();
            let left = made.iter().filter(|object| object.upgrade().is_some()).count();
            assert_eq!(left, 0, "round {round}: objects left of {}", made.len());
        }
        assert_eq!(made.len(), 100, "a storyboard and an animation in each round");
        tip.set_open(false);
        play_to_the_end();
        made.extend([&tip.tooltip, &closed, &storyboard, &fade].map(Strong::downgrade));
        drop((closed, storyboard, fade, tip));
        play_to_the_end();
        let left = made.iter().filter(|object| object.upgrade().is_some()).count();
        assert_eq!(left, 0, "objects left after the tooltip");
    }

    /// The `Closed` of the close that was cut short comes before the tooltip opens again
    /// (ToolTip_Partial.cpp:330-334), and none comes after.
    #[test]
    fn a_tool_tip_that_opens_again_while_it_closes_stays_open() {
        for (closed, transition, ms) in
            [(Fade, None, 50), (Fade, Some((100, No)), 50), (Fade, Some((100, No)), 150), (No, Some((100, No)), 50)]
        {
            let what = format!("{closed:?}, {transition:?} at {ms} ms");
            let tip = open_tip(closed, transition);
            tip.set_open(false);
            for ms in [0, ms.min(116), ms] {
                at(ms);
            }
            assert_eq!(closed_count(), 0, "{what}: it still closes");
            tip.set_open(true);
            assert_eq!((closed_count(), opened_count()), (1, 1), "{what}: Closed, then Opened");
            tip.assert_it_opens(&what);
        }
    }

    extern "C" fn reopen(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        if let Some(tooltip) = REOPEN.take() {
            ToolTip::set_is_open(&tooltip, true).expect("IsOpen");
        }
    }

    #[test]
    fn a_closed_handler_may_open_the_tool_tip_again() {
        for (closed, transition) in [
            (No, None),
            (NoTarget, None),
            (Fade, None),
            (No, Some((100, No))),
            (Fade, Some((100, No))),
            (No, Some((100, NoTarget))),
        ] {
            let what = format!("{closed:?}, {transition:?}");
            let tip = open_tip(closed, transition);
            ToolTip::add_closed_handler(&tip.tooltip, reopen, std::ptr::null_mut(), None);
            REOPEN.set(Some(tip.tooltip.clone()));
            tip.set_open(false);
            for ms in (0..300).step_by(10) {
                if opened_count() == 0 {
                    at(ms);
                }
            }
            assert_eq!((closed_count(), opened_count()), (1, 1), "{what}: Closed, then Opened");
            tip.assert_it_opens(&what);

            // The service still knows it: another tooltip closes it.
            let other = ToolTip::create();
            ToolTip::set_is_open(&other, true).expect("IsOpen");
            assert!(!ToolTip::is_open(&tip.tooltip), "{what}: only one tooltip is open");
            ToolTip::set_is_open(&other, false).expect("IsOpen");
            play_to_the_end();
            assert!(!tip.has_popup(), "{what}: it closes");
        }
    }

    #[test]
    fn a_tool_tip_may_leave_the_tree_while_it_closes() {
        for (closed, transition, ms) in
            [(Fade, None, 50), (Fade, Some((100, No)), 50), (Fade, Some((100, No)), 150), (No, Some((100, No)), 50)]
        {
            for goes in ["the popup", "the window"] {
                let what = format!("{closed:?}, {transition:?} at {ms} ms: {goes}");
                let tip = open_tip(closed, transition);
                tip.set_open(false);
                for ms in [0, ms.min(116), ms] {
                    at(ms);
                }
                if goes == "the popup" {
                    let popup = open_popups(&tip.root).remove(0);
                    Popup::set_is_open(&popup, false).expect("IsOpen");
                    assert!(!tip.has_popup(), "{what}");
                    play_to_the_end();
                    assert_eq!(closed_count(), 1, "{what}: Closed comes once");
                    tip.set_open(true);
                    tip.assert_it_opens(&what);
                } else {
                    drop(tip);
                    play_to_the_end();
                    assert!(closed_count() <= 1, "{what}: Closed at most once");
                }
            }
        }
    }

    /// The app moves the template to another state, so the `Closed` storyboard stops before its end.
    #[test]
    fn a_tool_tip_closes_when_the_app_leaves_the_closed_state() {
        for (closed, transition) in [(Fade, None), (No, Some((100, No))), (Fade, Some((100, No)))] {
            let what = format!("{closed:?}, {transition:?}");
            let tip = open_tip(closed, transition);
            tip.set_open(false);
            at(0);
            at(50);
            assert!(VisualStateManager::go_to_state(&tip.tooltip, "Opened", false));
            play_to_the_end();
            assert!(!tip.has_popup(), "{what}: the popup is closed");
            assert_eq!(closed_count(), 1, "{what}: Closed comes once");
            tip.set_open(true);
            tip.assert_it_opens(&what);
        }
    }

    /// What would end the close goes with the template.
    #[test]
    fn a_tool_tip_that_loses_its_template_while_it_closes_ends_the_close() {
        for (closed, transition) in [(Fade, None), (No, Some((100, No))), (Fade, Some((100, No)))] {
            for replace in [false, true] {
                let what = format!("{closed:?}, {transition:?}, a new template: {replace}");
                let tip = open_tip(closed, transition);
                tip.set_open(false);
                at(0);
                at(50);
                let template = Control::template(&tip.tooltip).expect("Template");
                Control::set_template(&tip.tooltip, None).expect("Template");
                if replace {
                    Control::set_template(&tip.tooltip, Some(&template)).expect("Template");
                }
                tip.root.layout().expect("layout");
                play_to_the_end();
                assert!(!tip.has_popup(), "{what}: the popup is closed");
                assert_eq!(closed_count(), 1, "{what}: Closed comes once");
                Control::set_template(&tip.tooltip, Some(&template)).expect("Template");
                tip.set_open(true);
                tip.assert_it_opens(&what);
            }
        }
    }

    /// The thread ends while something still holds the tooltip: the list of the handlers may be gone
    /// before the handlers are.
    #[test]
    fn a_tool_tip_may_outlive_the_list_of_its_handlers() {
        thread_local! {
            static KEPT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
        }
        let thread = std::thread::spawn(|| {
            // The last list that a thread uses goes first: that of the handlers comes with the template.
            KEPT.set(None);
            let tip = open_tip(Fade, None);
            // Its open popup and the tooltip would hold each other.
            tip.set_open(false);
            play_to_the_end();
            KEPT.set(Some(tip.tooltip));
        });
        thread.join().expect("the thread ends");
    }
}
