//! Popup tests (TREE-08): code-built trees driven through the public API and `window_input`
//! (D-02, D-17).
//!
//! Written from WinUI `Popup.cpp` (`CPopup::Open` :396, `Close` :638, `SetValue` :176,
//! `CPopupRoot::OnPointerPressed` :5139, `CPopupRoot::OnKeyDown` :5155, `BoundsTestChildrenImpl`
//! :4457) and `Popup_Partial.cpp` (`OnWindowActivated` :424, `OnXamlRootChanged` :622,
//! `GetNextTabStopOverride` :503) first; the Uno `Given_Popup_LightDismiss_UITest` cases that
//! need only the popup layer are ported at the end under their mapped names.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    Border, ContentControl, EventIndex, FocusManager, FocusState, Grid, Panel, Popup,
    RoutedEventArgs, StackPanel, UIElement, UIElementCollection, top_most_element_at,
    window_input,
};
use uno_host::input_event::{InputEvent, InputKind, PointerDeviceKind};
use uno_meta::tables::{
    EVENT_POPUP_CLOSED, EVENT_POPUP_OPENED, EVENT_UIELEMENT_POINTERPRESSED, PROP_BORDER_BACKGROUND,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_PANEL_BACKGROUND,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_types::{Point, SizeF, Thickness};

const TS: u64 = 1_000_000;
const VK_ESCAPE: u32 = 27;
const VK_TAB: u32 = 9;

thread_local! {
    static OPENED_LOG: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    static CLOSED_LOG: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    static PRESSED_LOG: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    /// A popup the Opened handler closes (ctx label 99) or the Closed handler re-opens.
    static REENTRANT_POPUP: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    /// 1: the Opened handler sets IsOpen = false; 2: the Closed handler sets IsOpen = true.
    static REENTRANT_ACTION: Cell<u32> = const { Cell::new(0) };
}

fn label(n: usize) -> *mut c_void {
    n as *mut c_void
}

fn addr(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

fn reset_logs() {
    OPENED_LOG.with(|log| log.borrow_mut().clear());
    CLOSED_LOG.with(|log| log.borrow_mut().clear());
    PRESSED_LOG.with(|log| log.borrow_mut().clear());
    REENTRANT_POPUP.with(|slot| *slot.borrow_mut() = None);
    REENTRANT_ACTION.with(|action| action.set(0));
}

fn opened_log() -> Vec<usize> {
    OPENED_LOG.with(|log| log.borrow().clone())
}

fn closed_log() -> Vec<usize> {
    CLOSED_LOG.with(|log| log.borrow().clone())
}

fn pressed_log() -> Vec<usize> {
    PRESSED_LOG.with(|log| log.borrow().clone())
}

extern "C" fn on_opened(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    OPENED_LOG.with(|log| log.borrow_mut().push(ctx as usize));
    if ctx as usize == 99
        && REENTRANT_ACTION.with(Cell::get) == 1
        && let Some(popup) = REENTRANT_POPUP.with(|slot| slot.borrow().clone())
    {
        let _ = Popup::set_is_open(&popup, false);
    }
}

extern "C" fn on_closed(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    CLOSED_LOG.with(|log| log.borrow_mut().push(ctx as usize));
    if ctx as usize == 99
        && REENTRANT_ACTION.with(Cell::get) == 2
        && let Some(popup) = REENTRANT_POPUP.with(|slot| slot.borrow().clone())
    {
        let _ = Popup::set_is_open(&popup, true);
    }
}

extern "C" fn on_pressed(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    PRESSED_LOG.with(|log| log.borrow_mut().push(ctx as usize));
}

/// The `closeButton` stand-in of `When_MultiplePopups_WithOneNonDismissablePopup`: closes its
/// popup when pressed.
extern "C" fn close_popup_on_pressed(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    PRESSED_LOG.with(|log| log.borrow_mut().push(5));
    if let Some(popup) = REENTRANT_POPUP.with(|slot| slot.borrow().clone()) {
        let _ = Popup::set_is_open(&popup, false);
    }
}

fn attach_popup_events(popup: &Strong<DependencyObject>, tag: usize) {
    UIElement::add_handler(
        popup,
        EventIndex(EVENT_POPUP_OPENED),
        on_opened,
        label(tag),
        None,
        false,
    );
    UIElement::add_handler(
        popup,
        EventIndex(EVENT_POPUP_CLOSED),
        on_closed,
        label(tag),
        None,
        false,
    );
}

fn attach_pressed(element: &Strong<DependencyObject>, tag: usize) {
    UIElement::add_handler(
        element,
        EventIndex(EVENT_UIELEMENT_POINTERPRESSED),
        on_pressed,
        label(tag),
        None,
        false,
    );
}

fn window(width: f32, height: f32) -> support::TestRoot {
    support::TestRoot::new(
        SizeF {
            width,
            height,
        },
        1.0,
    )
}

fn set_background(border: &DependencyObject) {
    border
        .set_value(
            uno_meta::metadata_api::PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(SolidColorBrush::create()),
        )
        .expect("border background");
}

fn set_panel_background(panel: &DependencyObject) {
    panel
        .set_value(
            uno_meta::metadata_api::PropertyIndex(PROP_PANEL_BACKGROUND),
            Value::Object(SolidColorBrush::create()),
        )
        .expect("panel background");
}

fn fixed_border(x: f64, y: f64, width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    set_background(&border);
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

fn sized_border(width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    set_background(&border);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    border
}

fn popup_with_child(child: &Strong<DependencyObject>, h: f64, v: f64, light_dismiss: bool) -> Strong<DependencyObject> {
    let popup = Popup::create();
    Popup::set_child(&popup, Some(child)).expect("popup child");
    Popup::set_horizontal_offset(&popup, h).expect("HorizontalOffset");
    Popup::set_vertical_offset(&popup, v).expect("VerticalOffset");
    Popup::set_is_light_dismiss_enabled(&popup, light_dismiss).expect("IsLightDismissEnabled");
    popup
}

fn pointer_down(root: &support::TestRoot, x: f64, y: f64) -> bool {
    let event = support::pointer_event(InputKind::PointerDown, 1, PointerDeviceKind::Mouse, x, y, TS);
    window_input(&root.content_root(), &event)
        .expect("valid pointer event")
        .handled
}

fn pointer_up(root: &support::TestRoot, x: f64, y: f64) -> bool {
    let event = support::pointer_event(InputKind::PointerUp, 1, PointerDeviceKind::Mouse, x, y, TS);
    window_input(&root.content_root(), &event)
        .expect("valid pointer event")
        .handled
}

fn tap(root: &support::TestRoot, x: f64, y: f64) {
    pointer_down(root, x, y);
    pointer_up(root, x, y);
}

fn send_key(root: &support::TestRoot, key: u32, modifiers: u32) -> bool {
    let event = InputEvent::new(InputKind::KeyDown, TS)
        .with_key(key, 0x01, 1)
        .with_modifiers(modifiers);
    window_input(&root.content_root(), &event)
        .expect("valid key event")
        .handled
}

fn focused(root: &support::TestRoot) -> Option<usize> {
    FocusManager::get_focused_element(&root.content_root().xaml_root()).map(|element| addr(&element))
}

// ---------------------------------------------------------------------------------------------
// Task 1: the tracer — an open Popup shows its child above the content and takes pointer input
// first.
// ---------------------------------------------------------------------------------------------

#[test]
fn tracer_open_popup_shows_child_above_content_and_receives_pointer_first() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    let below = sized_border(300.0, 300.0);
    support::append_child(&grid, &below);

    let panel = sized_border(100.0, 50.0);
    let popup = popup_with_child(&panel, 40.0, 30.0, false);
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");

    // Before opening, (50, 40) hits the content beneath.
    let before = top_most_element_at(&root.content_root(), Point { x: 50.0, y: 40.0 })
        .expect("a hit");
    assert!(before.ptr_eq(&below), "before opening the hit is the content below");

    attach_popup_events(&popup, 1);
    attach_pressed(&panel, 1);
    attach_pressed(&below, 2);

    Popup::set_is_open(&popup, true).expect("IsOpen");
    root.layout().expect("layout");

    // The child is arranged at (40, 30) in root coordinates.
    let offset = UIElement::layout_offset(&panel);
    assert_eq!((offset.x, offset.y), (40.0, 30.0), "child arranged at its offsets");
    let matrix = UIElement::transform_to_visual(&panel, None);
    assert_eq!((matrix.offset_x, matrix.offset_y), (40.0, 30.0));

    let hit = top_most_element_at(&root.content_root(), Point { x: 50.0, y: 40.0 })
        .expect("a hit");
    assert!(hit.ptr_eq(&panel), "the popup child is hit above the content");

    pointer_down(&root, 50.0, 40.0);
    assert_eq!(pressed_log(), vec![1], "the press reaches the popup child only");
    assert_eq!(opened_log(), vec![1], "Opened raised once");

    Popup::set_is_open(&popup, false).expect("IsOpen");
    let after = top_most_element_at(&root.content_root(), Point { x: 50.0, y: 40.0 })
        .expect("a hit");
    assert!(after.ptr_eq(&below), "after closing the content below is hit again");
    assert_eq!(closed_log(), vec![1], "Closed raised once");
}

#[test]
fn parentless_popup_opens_at_xaml_root_origin_plus_offsets() {
    reset_logs();
    let root = window(300.0, 300.0);
    let below = sized_border(300.0, 300.0);
    root.set_content(&below);
    root.layout().expect("layout");

    let panel = sized_border(100.0, 50.0);
    // Not appended to any tree: opens against its XamlRoot's origin.
    let popup = popup_with_child(&panel, 40.0, 30.0, false);
    Popup::set_is_open(&popup, true).expect("IsOpen");
    root.layout().expect("layout");

    let matrix = UIElement::transform_to_visual(&panel, None);
    assert_eq!((matrix.offset_x, matrix.offset_y), (40.0, 30.0));
    let hit = top_most_element_at(&root.content_root(), Point { x: 50.0, y: 40.0 })
        .expect("a hit");
    assert!(hit.ptr_eq(&panel));
}

// ---------------------------------------------------------------------------------------------
// Task 2: light dismiss, z-order and nesting, Escape, focus and tab handling, popup lifetime.
// ---------------------------------------------------------------------------------------------

/// `CPopupRoot::OnPointerPressed` (Popup.cpp:5139-5152): a press on the light-dismiss layer
/// closes the topmost light-dismiss popup and is handled (`m_bHandled = didCloseAPopup`), so the
/// content beneath never receives `PointerPressed`.
#[test]
fn light_dismiss_pointer_outside_closes_and_swallows_press() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    let below = sized_border(300.0, 300.0);
    support::append_child(&grid, &below);
    let panel = sized_border(100.0, 50.0);
    let popup = popup_with_child(&panel, 40.0, 30.0, true);
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");

    attach_popup_events(&popup, 1);
    attach_pressed(&below, 2);
    Popup::set_is_open(&popup, true).expect("IsOpen");
    root.layout().expect("layout");
    assert!(Popup::is_open(&popup));

    let handled = pointer_down(&root, 250.0, 250.0);
    assert!(handled, "the dismissing press is handled (Popup.cpp:5150)");
    assert!(!Popup::is_open(&popup), "the light-dismiss popup closed");
    assert_eq!(closed_log(), vec![1], "Closed raised once");
    assert!(pressed_log().is_empty(), "content beneath never receives the press");
}

#[test]
fn non_light_dismiss_popup_stays_open_and_content_beneath_receives_press() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    let below = sized_border(300.0, 300.0);
    support::append_child(&grid, &below);
    let panel = sized_border(100.0, 50.0);
    let popup = popup_with_child(&panel, 40.0, 30.0, false);
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");

    attach_popup_events(&popup, 1);
    attach_pressed(&below, 2);
    Popup::set_is_open(&popup, true).expect("IsOpen");
    root.layout().expect("layout");

    let handled = pointer_down(&root, 250.0, 250.0);
    assert!(!handled, "no popup closed, so the press is not marked handled");
    assert!(Popup::is_open(&popup), "a non-light-dismiss popup stays open");
    assert_eq!(pressed_log(), vec![2], "the content beneath receives the press");
    assert!(closed_log().is_empty());
}

#[test]
fn light_dismiss_pointer_inside_child_keeps_popup_open() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    let below = sized_border(300.0, 300.0);
    support::append_child(&grid, &below);
    let panel = sized_border(100.0, 50.0);
    let popup = popup_with_child(&panel, 40.0, 30.0, true);
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");

    attach_popup_events(&popup, 1);
    attach_pressed(&panel, 3);
    attach_pressed(&below, 2);
    Popup::set_is_open(&popup, true).expect("IsOpen");
    root.layout().expect("layout");

    let handled = pointer_down(&root, 50.0, 40.0);
    assert!(!handled);
    assert!(Popup::is_open(&popup), "a press inside the child does not dismiss");
    assert_eq!(pressed_log(), vec![3]);
}

/// `CPopupRoot::OnKeyDown` (Popup.cpp:5155-5169): Escape closes the topmost light-dismiss popup
/// and the key is handled; with none open the key is unhandled.
#[test]
fn escape_closes_topmost_light_dismiss_popup_and_handles_key() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    let below = sized_border(300.0, 300.0);
    support::append_child(&grid, &below);
    let panel = sized_border(100.0, 50.0);
    let popup = popup_with_child(&panel, 40.0, 30.0, true);
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");

    attach_popup_events(&popup, 1);
    Popup::set_is_open(&popup, true).expect("IsOpen");
    root.layout().expect("layout");

    let handled = send_key(&root, VK_ESCAPE, 0);
    assert!(handled, "Escape is handled when a popup closed");
    assert!(!Popup::is_open(&popup), "the light-dismiss popup closed");
    assert_eq!(closed_log(), vec![1]);
}

#[test]
fn escape_is_unhandled_with_no_popup_open() {
    reset_logs();
    let root = window(300.0, 300.0);
    let below = sized_border(300.0, 300.0);
    root.set_content(&below);
    root.layout().expect("layout");

    let handled = send_key(&root, VK_ESCAPE, 0);
    assert!(!handled, "Escape is unhandled with no popup open");
    assert!(closed_log().is_empty());
}

/// Two light-dismiss popups, B opened after A: a press outside both closes B only; a second
/// press closes A.
#[test]
fn nested_light_dismiss_popups_close_topmost_only_then_next() {
    reset_logs();
    let root = window(400.0, 400.0);
    let grid = Grid::create();
    let below = sized_border(400.0, 400.0);
    support::append_child(&grid, &below);
    let child_a = sized_border(75.0, 50.0);
    let popup_a = popup_with_child(&child_a, 150.0, 150.0, true);
    let child_b = sized_border(75.0, 50.0);
    let popup_b = popup_with_child(&child_b, 250.0, 150.0, true);
    support::append_child(&grid, &popup_a);
    support::append_child(&grid, &popup_b);
    root.set_content(&grid);
    root.layout().expect("layout");

    attach_popup_events(&popup_a, 1);
    attach_popup_events(&popup_b, 2);
    Popup::set_is_open(&popup_a, true).expect("A open");
    Popup::set_is_open(&popup_b, true).expect("B open");
    root.layout().expect("layout");

    pointer_down(&root, 5.0, 5.0);
    assert!(Popup::is_open(&popup_a), "only the topmost popup closes");
    assert!(!Popup::is_open(&popup_b));
    assert_eq!(closed_log(), vec![2]);

    pointer_down(&root, 5.0, 5.0);
    assert!(!Popup::is_open(&popup_a));
    assert_eq!(closed_log(), vec![2, 1]);
}

/// Popup B opened from inside popup A's child: a press inside A but outside B closes B only.
#[test]
fn popup_opened_from_inside_another_popup_closes_only_topmost() {
    reset_logs();
    let root = window(400.0, 400.0);
    let grid = Grid::create();
    let below = sized_border(400.0, 400.0);
    support::append_child(&grid, &below);

    let child_a = Grid::create();
    set_panel_background(&child_a);
    support::set_f64(&child_a, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&child_a, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    let child_b = sized_border(50.0, 50.0);
    let popup_b = popup_with_child(&child_b, 20.0, 20.0, true);
    support::append_child(&child_a, &popup_b);
    let popup_a = popup_with_child(&child_a, 10.0, 10.0, true);
    support::append_child(&grid, &popup_a);
    root.set_content(&grid);
    root.layout().expect("layout");

    attach_popup_events(&popup_a, 1);
    attach_popup_events(&popup_b, 2);
    Popup::set_is_open(&popup_a, true).expect("A open");
    Popup::set_is_open(&popup_b, true).expect("B open");
    root.layout().expect("layout");

    // (150, 150) is inside A's child (10..210) but outside B's child (30..80).
    pointer_down(&root, 150.0, 150.0);
    assert!(Popup::is_open(&popup_a), "A stays open");
    assert!(!Popup::is_open(&popup_b), "B closes");
    assert_eq!(closed_log(), vec![2]);
}

#[test]
fn opening_order_defines_z_order_and_reopening_moves_to_top() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    let below = sized_border(300.0, 300.0);
    support::append_child(&grid, &below);
    let child_a = sized_border(100.0, 100.0);
    let popup_a = popup_with_child(&child_a, 0.0, 0.0, false);
    let child_b = sized_border(100.0, 100.0);
    let popup_b = popup_with_child(&child_b, 0.0, 0.0, false);
    support::append_child(&grid, &popup_a);
    support::append_child(&grid, &popup_b);
    root.set_content(&grid);
    root.layout().expect("layout");

    Popup::set_is_open(&popup_a, true).expect("A open");
    Popup::set_is_open(&popup_b, true).expect("B open");
    root.layout().expect("layout");
    let top = top_most_element_at(&root.content_root(), Point { x: 50.0, y: 50.0 })
        .expect("a hit");
    assert!(top.ptr_eq(&child_b), "the later-opened popup is on top");

    Popup::set_is_open(&popup_b, false).expect("B close");
    Popup::set_is_open(&popup_a, false).expect("A close");
    Popup::set_is_open(&popup_b, true).expect("B reopen");
    Popup::set_is_open(&popup_a, true).expect("A reopen");
    root.layout().expect("layout");
    let top = top_most_element_at(&root.content_root(), Point { x: 50.0, y: 50.0 })
        .expect("a hit");
    assert!(top.ptr_eq(&child_a), "re-opening A moves it to the top");
}

/// `Popup::OnWindowActivated` -> `OnXamlLostFocus` (Popup_Partial.cpp:424-469): window
/// deactivation closes open light-dismiss popups with a child; a popup without a child stays.
#[test]
fn window_deactivated_closes_light_dismiss_popups_with_child() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    let below = sized_border(300.0, 300.0);
    support::append_child(&grid, &below);
    let child = sized_border(100.0, 50.0);
    let light_dismiss = popup_with_child(&child, 40.0, 30.0, true);
    let child2 = sized_border(100.0, 50.0);
    let non_dismiss = popup_with_child(&child2, 200.0, 200.0, false);
    let no_child = Popup::create();
    Popup::set_is_light_dismiss_enabled(&no_child, true).expect("IsLightDismissEnabled");
    support::append_child(&grid, &light_dismiss);
    support::append_child(&grid, &non_dismiss);
    support::append_child(&grid, &no_child);
    root.set_content(&grid);
    root.layout().expect("layout");

    attach_popup_events(&light_dismiss, 1);
    attach_popup_events(&non_dismiss, 2);
    attach_popup_events(&no_child, 3);
    Popup::set_is_open(&light_dismiss, true).expect("open");
    Popup::set_is_open(&non_dismiss, true).expect("open");
    Popup::set_is_open(&no_child, true).expect("open");

    window_input(&root.content_root(), &InputEvent::new(InputKind::Deactivated, TS))
        .expect("deactivation");

    assert!(!Popup::is_open(&light_dismiss), "the light-dismiss popup with a child closed");
    assert!(Popup::is_open(&non_dismiss), "a non-light-dismiss popup stays open");
    assert!(Popup::is_open(&no_child), "a light-dismiss popup without a child stays open");
    assert_eq!(closed_log(), vec![1]);
}

/// `Popup::OnXamlRootChanged` (Popup_Partial.cpp:622-655): a root size change closes open
/// light-dismiss popups.
#[test]
fn window_resize_closes_light_dismiss_popups() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    let below = sized_border(300.0, 300.0);
    support::append_child(&grid, &below);
    let child = sized_border(100.0, 50.0);
    let light_dismiss = popup_with_child(&child, 40.0, 30.0, true);
    let child2 = sized_border(100.0, 50.0);
    let non_dismiss = popup_with_child(&child2, 200.0, 200.0, false);
    support::append_child(&grid, &light_dismiss);
    support::append_child(&grid, &non_dismiss);
    root.set_content(&grid);
    root.layout().expect("layout");

    attach_popup_events(&light_dismiss, 1);
    attach_popup_events(&non_dismiss, 2);
    Popup::set_is_open(&light_dismiss, true).expect("open");
    Popup::set_is_open(&non_dismiss, true).expect("open");

    window_input(
        &root.content_root(),
        &InputEvent::new(InputKind::Resize, TS).with_size(400.0, 350.0),
    )
    .expect("resize");

    assert!(!Popup::is_open(&light_dismiss), "the light-dismiss popup closed on resize");
    assert!(Popup::is_open(&non_dismiss), "a non-light-dismiss popup stays open");
    assert_eq!(closed_log(), vec![1]);
}

/// `CPopup::Open`/`Close` focus handling (Popup.cpp:525-570, 782-870): a light-dismiss popup
/// saves the focused element and its FocusState and takes focus; closing restores it.
#[test]
fn focus_restores_to_saved_element_when_light_dismiss_popup_closes() {
    reset_logs();
    let root = window(300.0, 300.0);
    let panel = StackPanel::create();
    let outside = ContentControl::create();
    support::append_child(&panel, &outside);
    let inside = ContentControl::create();
    let inside_host = StackPanel::create();
    support::append_child(&inside_host, &inside);
    let popup = popup_with_child(&inside_host, 40.0, 30.0, true);
    support::append_child(&panel, &popup);
    root.set_content(&panel);
    root.layout().expect("layout");

    assert!(UIElement::focus(&outside, FocusState::Keyboard));
    assert_eq!(focused(&root), Some(addr(&outside)));

    Popup::set_is_open(&popup, true).expect("open");
    assert_eq!(focused(&root), Some(addr(&popup)), "the light-dismiss popup takes focus");
    root.layout().expect("layout");

    // A press on the light-dismiss layer closes the popup and restores focus to the saved
    // element with FocusState::Pointer (the dismissing input).
    pointer_down(&root, 250.0, 250.0);
    assert!(!Popup::is_open(&popup));
    assert_eq!(focused(&root), Some(addr(&outside)), "focus returns to the saved element");
    assert_eq!(UIElement::focus_state(&outside), FocusState::Pointer);
}

/// `CFocusManager::GetNextTabStop` popup-subtree cycling (focusmgr.cpp:871-891): Tab with focus
/// inside an open popup cycles within the popup's child subtree.
#[test]
fn tab_with_focus_inside_popup_cycles_within_popup() {
    reset_logs();
    let root = window(300.0, 300.0);
    let panel = StackPanel::create();
    let outside = ContentControl::create();
    support::append_child(&panel, &outside);
    let p1 = ContentControl::create();
    let p2 = ContentControl::create();
    let popup_child = StackPanel::create();
    support::append_child(&popup_child, &p1);
    support::append_child(&popup_child, &p2);
    let popup = popup_with_child(&popup_child, 40.0, 30.0, true);
    support::append_child(&panel, &popup);
    root.set_content(&panel);
    root.layout().expect("layout");

    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    assert!(UIElement::focus(&p1, FocusState::Keyboard));

    assert!(send_key(&root, VK_TAB, 0));
    assert_eq!(focused(&root), Some(addr(&p2)), "Tab moves p1 -> p2 inside the popup");
    assert!(send_key(&root, VK_TAB, 0));
    assert_eq!(focused(&root), Some(addr(&p1)), "Tab wraps within the popup, not to outside");
    assert!(send_key(&root, VK_TAB, uno_element::keyboard::VIRTUAL_KEY_MODIFIER_SHIFT));
    assert_eq!(focused(&root), Some(addr(&p2)), "Shift+Tab wraps backwards within the popup");
}

/// Re-entrancy (T-05-43, ADR 0003): setting `IsOpen = false` inside an Opened handler ends
/// closed with no borrow panic and each event raised once per transition.
#[test]
fn reentrant_is_open_false_in_opened_handler_ends_closed() {
    reset_logs();
    let root = window(300.0, 300.0);
    let child = sized_border(100.0, 50.0);
    let popup = popup_with_child(&child, 40.0, 30.0, false);
    root.set_content(&sized_border(300.0, 300.0));
    root.layout().expect("layout");

    REENTRANT_POPUP.with(|slot| *slot.borrow_mut() = Some(popup.clone()));
    REENTRANT_ACTION.with(|action| action.set(1));
    UIElement::add_handler(
        &popup,
        EventIndex(EVENT_POPUP_OPENED),
        on_opened,
        label(99),
        None,
        false,
    );
    UIElement::add_handler(
        &popup,
        EventIndex(EVENT_POPUP_CLOSED),
        on_closed,
        label(99),
        None,
        false,
    );

    Popup::set_is_open(&popup, true).expect("IsOpen");
    assert!(!Popup::is_open(&popup), "the last write (false) wins");
    assert_eq!(opened_log(), vec![99]);
    assert_eq!(closed_log(), vec![99]);
}

/// Setting `IsOpen = true` inside a Closed handler ends open with each event raised once per
/// transition.
#[test]
fn reentrant_is_open_true_in_closed_handler_ends_open() {
    reset_logs();
    let root = window(300.0, 300.0);
    let child = sized_border(100.0, 50.0);
    let popup = popup_with_child(&child, 40.0, 30.0, false);
    root.set_content(&sized_border(300.0, 300.0));
    root.layout().expect("layout");

    REENTRANT_POPUP.with(|slot| *slot.borrow_mut() = Some(popup.clone()));
    REENTRANT_ACTION.with(|action| action.set(2));
    UIElement::add_handler(
        &popup,
        EventIndex(EVENT_POPUP_OPENED),
        on_opened,
        label(99),
        None,
        false,
    );
    UIElement::add_handler(
        &popup,
        EventIndex(EVENT_POPUP_CLOSED),
        on_closed,
        label(99),
        None,
        false,
    );

    Popup::set_is_open(&popup, true).expect("IsOpen");
    Popup::set_is_open(&popup, false).expect("IsOpen");
    assert!(Popup::is_open(&popup), "the last write (true) wins");
    assert_eq!(closed_log(), vec![99]);
    assert_eq!(opened_log().len(), 2, "one Opened per transition");
}

/// A popup removed from the tree while open closes without raising `Closed` on the dead
/// element and is not kept alive.
#[test]
fn removed_popup_from_tree_closes_without_events_on_dead_elements() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    let below = sized_border(300.0, 300.0);
    support::append_child(&grid, &below);
    let child = sized_border(100.0, 50.0);
    let popup = popup_with_child(&child, 40.0, 30.0, true);
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");

    attach_popup_events(&popup, 1);
    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    assert!(Popup::is_open(&popup));

    let weak_popup = popup.downgrade();
    let weak_child = child.downgrade();
    let children = Panel::children(&grid).expect("grid children");
    assert!(
        UIElementCollection::remove(&children, &Value::Object(popup.clone())),
        "the popup was removed from the grid"
    );
    drop(popup);
    drop(child);

    assert!(closed_log().is_empty(), "no Closed raised on a dead element");
    assert!(weak_popup.upgrade().is_none(), "the closed popup is not leaked");
    assert!(weak_child.upgrade().is_none(), "the popup child is not leaked");
    let hit = top_most_element_at(&root.content_root(), Point { x: 50.0, y: 40.0 })
        .expect("a hit");
    assert!(hit.ptr_eq(&below), "the removed popup no longer takes hits");
}

/// A content root dropped with popups open closes them and releases the popups (weak check).
#[test]
fn content_root_dropped_with_open_popups_closes_without_leak() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    let below = sized_border(300.0, 300.0);
    support::append_child(&grid, &below);
    let child = sized_border(100.0, 50.0);
    let popup = popup_with_child(&child, 40.0, 30.0, true);
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");

    attach_popup_events(&popup, 1);
    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");

    let weak_popup = popup.downgrade();
    let weak_child = child.downgrade();
    drop(popup);
    drop(child);
    drop(grid);
    drop(below);
    drop(root);

    assert!(closed_log().is_empty(), "no Closed raised during root teardown");
    assert!(weak_popup.upgrade().is_none(), "the popup is not leaked by the dropped root");
    assert!(weak_child.upgrade().is_none(), "the popup child is not leaked");
}

/// `LightDismissOverlayMode = On`: the dismiss layer covers the root and takes the press; the
/// overlay's themed fill is not drawn (deviation 05-19-light-dismiss-overlay-fill).
#[test]
fn light_dismiss_overlay_mode_on_covers_root_and_takes_press() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    let below = sized_border(300.0, 300.0);
    support::append_child(&grid, &below);
    let child = sized_border(100.0, 50.0);
    let popup = popup_with_child(&child, 40.0, 30.0, true);
    Popup::set_light_dismiss_overlay_mode(&popup, Popup::LIGHT_DISMISS_OVERLAY_ON)
        .expect("LightDismissOverlayMode");
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");

    attach_popup_events(&popup, 1);
    attach_pressed(&below, 2);
    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");

    assert!(Popup::is_overlay_visible(&popup), "overlay mode On with a child and light dismiss");
    let handled = pointer_down(&root, 250.0, 250.0);
    assert!(handled, "the dismiss layer takes the press");
    assert!(!Popup::is_open(&popup));
    assert!(pressed_log().is_empty(), "the press does not reach the content beneath");
}

// ---------------------------------------------------------------------------------------------
// Ported Uno tests (D-17): XAML-built trees rebuilt in code; Buttons replaced by Borders with
// PointerPressed handlers.
// ---------------------------------------------------------------------------------------------

fn open_states(popups: &[&Strong<DependencyObject>]) -> Vec<bool> {
    popups.iter().map(|popup| Popup::is_open(popup)).collect()
}

fn four_light_dismiss_popups() -> [Strong<DependencyObject>; 4] {
    [
        popup_with_child(&sized_border(75.0, 50.0), 150.0, 150.0, true),
        popup_with_child(&sized_border(75.0, 50.0), 250.0, 150.0, true),
        popup_with_child(&sized_border(75.0, 50.0), 150.0, 250.0, true),
        popup_with_child(&sized_border(75.0, 50.0), 250.0, 250.0, true),
    ]
}

#[test]
fn when_multiple_popups_dismissed_forward_order() {
    reset_logs();
    let root = window(400.0, 400.0);
    let grid = Grid::create();
    let outside = fixed_border(0.0, 0.0, 10.0, 10.0);
    support::append_child(&grid, &outside);
    let [popup1, popup2, popup3, popup4] = four_light_dismiss_popups();
    for popup in [&popup1, &popup2, &popup3, &popup4] {
        support::append_child(&grid, popup);
    }
    root.set_content(&grid);
    root.layout().expect("layout");

    let popups = [&popup1, &popup2, &popup3, &popup4];
    assert_eq!(open_states(&popups), vec![false, false, false, false]);

    for popup in popups {
        Popup::set_is_open(popup, true).expect("open");
    }
    root.layout().expect("layout");
    assert_eq!(open_states(&popups), vec![true, true, true, true]);

    tap(&root, 5.0, 5.0);
    assert_eq!(open_states(&popups), vec![true, true, true, false]);
    tap(&root, 5.0, 5.0);
    assert_eq!(open_states(&popups), vec![true, true, false, false]);
    tap(&root, 5.0, 5.0);
    assert_eq!(open_states(&popups), vec![true, false, false, false]);
    tap(&root, 5.0, 5.0);
    assert_eq!(open_states(&popups), vec![false, false, false, false]);
}

#[test]
fn when_multiple_popups_dismissed_reverse_order() {
    reset_logs();
    let root = window(400.0, 400.0);
    let grid = Grid::create();
    let outside = fixed_border(0.0, 0.0, 10.0, 10.0);
    support::append_child(&grid, &outside);
    let [popup1, popup2, popup3, popup4] = four_light_dismiss_popups();
    for popup in [&popup1, &popup2, &popup3, &popup4] {
        support::append_child(&grid, popup);
    }
    root.set_content(&grid);
    root.layout().expect("layout");

    let popups = [&popup1, &popup2, &popup3, &popup4];
    // Open in reverse order (4, 3, 2, 1); popup1 (opened last) is topmost.
    for popup in [&popup4, &popup3, &popup2, &popup1] {
        Popup::set_is_open(popup, true).expect("open");
    }
    root.layout().expect("layout");
    assert_eq!(open_states(&popups), vec![true, true, true, true]);

    tap(&root, 5.0, 5.0);
    assert_eq!(open_states(&popups), vec![false, true, true, true]);
    tap(&root, 5.0, 5.0);
    assert_eq!(open_states(&popups), vec![false, false, true, true]);
    tap(&root, 5.0, 5.0);
    assert_eq!(open_states(&popups), vec![false, false, false, true]);
    tap(&root, 5.0, 5.0);
    assert_eq!(open_states(&popups), vec![false, false, false, false]);
}

#[test]
fn when_multiple_popups_with_one_non_dismissable_popup() {
    reset_logs();
    let root = window(400.0, 400.0);
    let grid = Grid::create();
    let outside = fixed_border(0.0, 0.0, 10.0, 10.0);
    support::append_child(&grid, &outside);
    let [popup1, popup2, popup3, popup4] = four_light_dismiss_popups();
    for popup in [&popup1, &popup2, &popup3, &popup4] {
        support::append_child(&grid, popup);
    }
    // Button stand-in: a Border whose PointerPressed closes popup5.
    let close_button = sized_border(120.0, 40.0);
    let popup5 = popup_with_child(&close_button, 150.0, 350.0, false);
    support::append_child(&grid, &popup5);
    root.set_content(&grid);
    root.layout().expect("layout");

    REENTRANT_POPUP.with(|slot| *slot.borrow_mut() = Some(popup5.clone()));
    UIElement::add_handler(
        &close_button,
        EventIndex(EVENT_UIELEMENT_POINTERPRESSED),
        close_popup_on_pressed,
        std::ptr::null_mut(),
        None,
        false,
    );

    assert!(!Popup::is_open(&popup1) && !Popup::is_open(&popup5));
    for popup in [&popup1, &popup2, &popup3, &popup4, &popup5] {
        Popup::set_is_open(popup, true).expect("open");
    }
    root.layout().expect("layout");
    for popup in [&popup1, &popup2, &popup3, &popup4, &popup5] {
        assert!(Popup::is_open(popup));
    }

    // Tapping the border inside the non-dismissable popup closes only that popup.
    tap(&root, 210.0, 370.0);
    assert!(Popup::is_open(&popup1));
    assert!(Popup::is_open(&popup2));
    assert!(Popup::is_open(&popup3));
    assert!(Popup::is_open(&popup4));
    assert!(!Popup::is_open(&popup5));

    tap(&root, 5.0, 5.0);
    assert!(Popup::is_open(&popup1) && Popup::is_open(&popup2) && Popup::is_open(&popup3));
    assert!(!Popup::is_open(&popup4));
    tap(&root, 5.0, 5.0);
    assert!(Popup::is_open(&popup1) && Popup::is_open(&popup2));
    assert!(!Popup::is_open(&popup3));
    tap(&root, 5.0, 5.0);
    assert!(Popup::is_open(&popup1));
    assert!(!Popup::is_open(&popup2));
    tap(&root, 5.0, 5.0);
    assert!(!Popup::is_open(&popup1));
}

#[test]
fn when_dismissible_popup_outside_tap_dismisses_without_click_through() {
    reset_logs();
    let root = window(400.0, 400.0);
    let grid = Grid::create();
    let popup_content = sized_border(220.0, 140.0);
    let action_button = fixed_border(0.0, 200.0, 150.0, 40.0);
    support::append_child(&grid, &action_button);
    let popup = popup_with_child(&popup_content, 0.0, 0.0, true);
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");

    attach_pressed(&popup_content, 1);
    attach_pressed(&action_button, 2);
    assert!(!Popup::is_open(&popup));

    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    assert!(Popup::is_open(&popup));

    // Tapping the popup's own content does not dismiss it.
    tap(&root, 110.0, 70.0);
    assert_eq!(pressed_log(), vec![1], "the popup content receives the press");
    assert!(Popup::is_open(&popup));

    // Tapping outside closes it; the light-dismiss layer swallows the press.
    PRESSED_LOG.with(|log| log.borrow_mut().clear());
    tap(&root, 75.0, 220.0);
    assert!(!Popup::is_open(&popup));
    assert!(pressed_log().is_empty(), "the underlying element never receives the press");
}

#[test]
fn when_undismissible_popup_outside_tap_clicks_through_without_dismissing() {
    reset_logs();
    let root = window(400.0, 400.0);
    let grid = Grid::create();
    let popup_content = sized_border(220.0, 140.0);
    let action_button = fixed_border(0.0, 200.0, 150.0, 40.0);
    support::append_child(&grid, &action_button);
    let popup = popup_with_child(&popup_content, 0.0, 0.0, false);
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");

    attach_pressed(&popup_content, 1);
    attach_pressed(&action_button, 2);

    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    assert!(Popup::is_open(&popup));

    tap(&root, 110.0, 70.0);
    assert_eq!(pressed_log(), vec![1]);
    assert!(Popup::is_open(&popup));

    // A non-dismissable popup does not occupy the light-dismiss layer: the press falls through.
    tap(&root, 75.0, 220.0);
    assert_eq!(pressed_log(), vec![1, 2], "the underlying element receives the press");
    assert!(Popup::is_open(&popup));

    Popup::set_is_open(&popup, false).expect("close");
    assert!(!Popup::is_open(&popup));
}
