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

use std::cell::Cell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    Border, ContentControl, Popup, RoutedEventArgs, TextBlock, ToolTip, VisualTreeHelper,
    get_actual_tool_tip, set_tool_tip, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_LEFT_BUTTON,
};
use uno_host::services::{
    HOST_SERVICES_ABI_VERSION, HOST_SERVICES_V1_SIZE, HostServices, install, uninstall,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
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
        horizontal >= 0.0 && horizontal <= 400.0 && vertical >= 0.0 && vertical <= 300.0,
        "inside the root bounds"
    );

    // The pointer leaves the border: the tooltip closes.
    mouse_move(&root, 300.0, 200.0, 800 * TS);
    assert!(open_popups(&root).is_empty(), "closed when the pointer leaves");
    assert!(!ToolTip::is_open(&tooltip));
    assert_eq!(closed_count(), 1, "Closed raised once");
    uninstall();
}
