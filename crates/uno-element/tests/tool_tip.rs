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

use uno_base::Strong;
use uno_element::{
    Border, ContentControl, EventIndex, FocusState, Grid, Panel, Popup, RoutedEventArgs,
    TextBlock, ToolTip, UIElement, UIElementCollection, VisualTreeHelper, get_actual_tool_tip,
    get_tool_tip, set_tool_tip, window_input,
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
    root.pump_at(800 * TS);
    assert!(ToolTip::is_open(&tooltip));
    assert!(UIElement::focus(&other, FocusState::Keyboard));
    assert!(!ToolTip::is_open(&tooltip), "lost focus closes the keyboard-opened tooltip");

    // Pending timer: losing focus cancels it.
    assert!(UIElement::focus(&owner, FocusState::Keyboard));
    assert!(UIElement::focus(&other, FocusState::Keyboard));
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
    assert_eq!(handler_count(&border), 0, "handlers removed");
    assert_eq!(visibility_observers(&border), 0);
    assert_eq!(enabled_observers(&border), 0);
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
