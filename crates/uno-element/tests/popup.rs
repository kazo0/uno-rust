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
    Border, CompositeTransform, ContentControl, EventIndex, FocusManager, FocusState,
    FrameworkElement, Grid, Panel, Popup, RoutedEventArgs, StackPanel, UIElement,
    UIElementCollection, VisualTreeHelper, top_most_element_at, window_input,
};
use uno_host::input_event::{InputEvent, InputKind, PointerDeviceKind};
use uno_meta::tables::{
    EVENT_POPUP_ACTUALPLACEMENTCHANGED, EVENT_POPUP_CLOSED, EVENT_POPUP_OPENED,
    EVENT_UIELEMENT_POINTERPRESSED, PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_PANEL_BACKGROUND, PROP_UIELEMENT_RENDERTRANSFORM,
    PROP_UIELEMENT_RENDERTRANSFORMORIGIN,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Point, SizeF, Thickness};

const TS: u64 = 1_000_000;
const VK_ESCAPE: u32 = 27;
const VK_TAB: u32 = 9;

thread_local! {
    static OPENED_LOG: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    static CLOSED_LOG: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    static PRESSED_LOG: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    /// `ActualPlacement` read at each `ActualPlacementChanged` raise.
    static ACTUAL_PLACEMENT_LOG: RefCell<Vec<i64>> = const { RefCell::new(Vec::new()) };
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
    ACTUAL_PLACEMENT_LOG.with(|log| log.borrow_mut().clear());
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

fn actual_placement_log() -> Vec<i64> {
    ACTUAL_PLACEMENT_LOG.with(|log| log.borrow().clone())
}

extern "C" fn on_actual_placement_changed(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    ACTUAL_PLACEMENT_LOG.with(|log| log.borrow_mut().push(Popup::actual_placement(sender)));
}

fn attach_actual_placement(popup: &Strong<DependencyObject>) {
    UIElement::add_handler(
        popup,
        EventIndex(EVENT_POPUP_ACTUALPLACEMENTCHANGED),
        on_actual_placement_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
}

/// The element's root-space rectangle `(x, y, width, height)`.
fn root_rect(element: &Strong<DependencyObject>) -> (f32, f32, f32, f32) {
    let matrix = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    (
        matrix.offset_x as f32,
        matrix.offset_y as f32,
        size.width,
        size.height,
    )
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

// ---------------------------------------------------------------------------------------------
// Task 1: target placement, the in-window constraint (D-10), GetOpenPopups and the remaining
// Uno popup tests. Written from WinUI `Popup_Partial.cpp` (`SetPositionFromPlacement` :975-1310,
// `SetPositionFromMajorPlacementAndJustification` :1334-1386,
// `FlipMajorPlacementAndJustificationIfOutOfBounds` :1388-1463,
// `GetMajorPlacementFromPlacement` :1465, `GetJustificationFromPlacement` :1507,
// `GetPlacementFromMajorPlacementAndJustification` :1551,
// `get_IsConstrainedToRootBoundsImpl` :951-970) and `VisualTreeHelper.cpp` (`GetOpenPopups`
// :168, `GetOpenPopupsForXamlRoot` :191, `GetOpenPopupsStatic` :658).
// ---------------------------------------------------------------------------------------------

/// `SetPositionFromPlacement` (Popup_Partial.cpp:975-1310): with `PlacementTarget` set, every
/// `DesiredPlacement` value places the child around the target; a target centred in a large root
/// fits on every side, so no flip occurs and `ActualPlacement` is the desired placement.
#[test]
fn placement_target_positions_child_for_each_desired_placement() {
    reset_logs();
    let root = window(400.0, 400.0);
    let grid = Grid::create();
    let target = fixed_border(190.0, 190.0, 20.0, 20.0);
    support::append_child(&grid, &target);
    root.set_content(&grid);
    root.layout().expect("layout");

    // target bounds (190, 190, 20, 20); child 100x60; available rect (0, 0, 400, 400).
    let cases: [(i64, i64, (f32, f32)); 12] = [
        (Popup::PLACEMENT_TOP, Popup::PLACEMENT_TOP, (150.0, 130.0)),
        (Popup::PLACEMENT_BOTTOM, Popup::PLACEMENT_BOTTOM, (150.0, 210.0)),
        (Popup::PLACEMENT_LEFT, Popup::PLACEMENT_LEFT, (90.0, 170.0)),
        (Popup::PLACEMENT_RIGHT, Popup::PLACEMENT_RIGHT, (210.0, 170.0)),
        (
            Popup::PLACEMENT_TOP_EDGE_ALIGNED_LEFT,
            Popup::PLACEMENT_TOP_EDGE_ALIGNED_LEFT,
            (190.0, 130.0),
        ),
        (
            Popup::PLACEMENT_TOP_EDGE_ALIGNED_RIGHT,
            Popup::PLACEMENT_TOP_EDGE_ALIGNED_RIGHT,
            (110.0, 130.0),
        ),
        (
            Popup::PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT,
            Popup::PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT,
            (190.0, 210.0),
        ),
        (
            Popup::PLACEMENT_BOTTOM_EDGE_ALIGNED_RIGHT,
            Popup::PLACEMENT_BOTTOM_EDGE_ALIGNED_RIGHT,
            (110.0, 210.0),
        ),
        (
            Popup::PLACEMENT_LEFT_EDGE_ALIGNED_TOP,
            Popup::PLACEMENT_LEFT_EDGE_ALIGNED_TOP,
            (90.0, 190.0),
        ),
        (
            Popup::PLACEMENT_LEFT_EDGE_ALIGNED_BOTTOM,
            Popup::PLACEMENT_LEFT_EDGE_ALIGNED_BOTTOM,
            (90.0, 150.0),
        ),
        (
            Popup::PLACEMENT_RIGHT_EDGE_ALIGNED_TOP,
            Popup::PLACEMENT_RIGHT_EDGE_ALIGNED_TOP,
            (210.0, 190.0),
        ),
        (
            Popup::PLACEMENT_RIGHT_EDGE_ALIGNED_BOTTOM,
            Popup::PLACEMENT_RIGHT_EDGE_ALIGNED_BOTTOM,
            (210.0, 150.0),
        ),
    ];
    for (desired, expected_actual, (x, y)) in cases {
        let child = sized_border(100.0, 60.0);
        let popup = Popup::create();
        Popup::set_child(&popup, Some(&child)).expect("child");
        Popup::set_placement_target(&popup, Some(&target)).expect("PlacementTarget");
        Popup::set_desired_placement(&popup, desired).expect("DesiredPlacement");
        support::append_child(&grid, &popup);
        root.layout().expect("layout");

        Popup::set_is_open(&popup, true).expect("open");
        root.layout().expect("layout");
        assert_eq!(
            root_rect(&child),
            (x, y, 100.0, 60.0),
            "root-space rect for desired placement {desired}"
        );
        assert_eq!(
            Popup::actual_placement(&popup),
            expected_actual,
            "ActualPlacement for desired placement {desired}"
        );
        Popup::set_is_open(&popup, false).expect("close");
    }
}

/// `FlipMajorPlacementAndJustificationIfOutOfBounds` (Popup_Partial.cpp:1388-1463): a desired
/// side that does not fit flips to the opposite side; `ActualPlacementChanged`
/// (Popup_Partial.cpp:1286-1305) is raised once per change and not when the placement stays.
#[test]
fn placement_flips_when_desired_side_does_not_fit_and_raises_actual_placement_changed() {
    reset_logs();
    let root = window(400.0, 400.0);
    let grid = Grid::create();
    let target = fixed_border(190.0, 370.0, 20.0, 20.0);
    support::append_child(&grid, &target);
    root.set_content(&grid);
    root.layout().expect("layout");

    let child = sized_border(100.0, 60.0);
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&child)).expect("child");
    Popup::set_placement_target(&popup, Some(&target)).expect("PlacementTarget");
    Popup::set_desired_placement(&popup, Popup::PLACEMENT_BOTTOM).expect("DesiredPlacement");
    support::append_child(&grid, &popup);
    root.layout().expect("layout");
    attach_actual_placement(&popup);

    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    // Bottom at y = 370 + 20 = 390 does not fit (390 + 60 > 400), so it flips to Top at 310.
    assert_eq!(root_rect(&child), (150.0, 310.0, 100.0, 60.0));
    assert_eq!(Popup::actual_placement(&popup), Popup::PLACEMENT_TOP);
    assert_eq!(
        actual_placement_log(),
        vec![Popup::PLACEMENT_TOP],
        "one ActualPlacementChanged for the change from Auto"
    );

    // A second layout pass with nothing changed raises nothing.
    root.layout().expect("layout");
    assert_eq!(actual_placement_log(), vec![Popup::PLACEMENT_TOP]);

    // The target moves to the top edge: the cached (Top, HorizontalCenter) is reused and only
    // bounds-checked (Popup_Partial.cpp:1062-1096), so the child follows the target on the same
    // side (y = 5 - 60 = -55), ActualPlacement stays Top and no event is raised.
    let top_margin = Thickness {
        left: 190.0,
        top: 5.0,
        right: 0.0,
        bottom: 0.0,
    };
    support::set_thickness(&target, PROP_FRAMEWORKELEMENT_MARGIN, top_margin);
    root.layout().expect("layout");
    assert_eq!(root_rect(&child), (150.0, -55.0, 100.0, 60.0));
    assert_eq!(Popup::actual_placement(&popup), Popup::PLACEMENT_TOP);
    assert_eq!(actual_placement_log(), vec![Popup::PLACEMENT_TOP]);

    // Back at the bottom edge, then a DesiredPlacement change invalidates the cache
    // (Popup_Partial.cpp:196-198): Right fits at (210, 350) and ActualPlacement changes.
    support::set_thickness(
        &target,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left: 190.0,
            top: 370.0,
            right: 0.0,
            bottom: 0.0,
        },
    );
    root.layout().expect("layout");
    assert_eq!(root_rect(&child), (150.0, 310.0, 100.0, 60.0));
    assert_eq!(actual_placement_log(), vec![Popup::PLACEMENT_TOP]);

    Popup::set_desired_placement(&popup, Popup::PLACEMENT_RIGHT).expect("DesiredPlacement");
    root.layout().expect("layout");
    assert_eq!(root_rect(&child), (210.0, 350.0, 100.0, 60.0));
    assert_eq!(Popup::actual_placement(&popup), Popup::PLACEMENT_RIGHT);
    assert_eq!(
        actual_placement_log(),
        vec![Popup::PLACEMENT_TOP, Popup::PLACEMENT_RIGHT]
    );
}

/// `SetPositionFromPlacement` (Popup_Partial.cpp:1012-1046, 1270-1284): with `DesiredPlacement`
/// unset (`Auto`), the popup places from its own location plus its offsets even when a
/// `PlacementTarget` is set, and `ActualPlacement` reports `Auto`.
#[test]
fn desired_placement_auto_uses_popup_location_plus_offsets() {
    reset_logs();
    let root = window(400.0, 400.0);
    let grid = Grid::create();
    let target = fixed_border(190.0, 190.0, 20.0, 20.0);
    support::append_child(&grid, &target);
    let child = sized_border(100.0, 60.0);
    let popup = popup_with_child(&child, 40.0, 30.0, false);
    Popup::set_placement_target(&popup, Some(&target)).expect("PlacementTarget");
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");

    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    assert_eq!(
        root_rect(&child),
        (40.0, 30.0, 100.0, 60.0),
        "Auto places from the popup's own location plus offsets"
    );
    assert_eq!(Popup::actual_placement(&popup), Popup::PLACEMENT_AUTO);
}

/// `PopupRoot::ArrangeOverride` applies the popup's transform to the root to its offsets
/// (Popup.cpp:4116-4179; 05-19 placement decision), at a root rasterization scale of 1.5.
#[test]
fn popup_offsets_follow_popup_render_transform_at_scale() {
    reset_logs();
    let root = support::TestRoot::new(
        SizeF {
            width: 450.0,
            height: 450.0,
        },
        1.5,
    );
    let grid = Grid::create();
    let child = sized_border(100.0, 50.0);
    let popup = popup_with_child(&child, 20.0, 15.0, false);
    let transform = CompositeTransform::create();
    CompositeTransform::set_scale_x(&transform, 2.0).expect("ScaleX");
    CompositeTransform::set_scale_y(&transform, 2.0).expect("ScaleY");
    CompositeTransform::set_translate_x(&transform, 10.0).expect("TranslateX");
    CompositeTransform::set_translate_y(&transform, 20.0).expect("TranslateY");
    popup
        .set_value(
            uno_meta::metadata_api::PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM),
            Value::Object(transform),
        )
        .expect("RenderTransform");
    popup
        .set_value(
            uno_meta::metadata_api::PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORMORIGIN),
            Value::Struct(StructValue::Point(Point { x: 0.0, y: 0.0 })),
        )
        .expect("RenderTransformOrigin");
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");

    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    // (20, 15) scaled by 2 and translated by (10, 20) = (50, 50); the 1.5 root scale rounds to
    // device pixels, and 50 * 1.5 is integral.
    assert_eq!(root_rect(&child), (50.0, 50.0, 100.0, 50.0));
}

/// `Popup::OnPlacementTargetLayoutUpdated` (Popup_Partial.cpp:1681-1686): the popup is
/// positioned against the target's current bounds, so a target moving by layout carries the
/// child on the next layout pass.
#[test]
fn popup_child_follows_placement_target_moving_by_layout() {
    reset_logs();
    let root = window(400.0, 400.0);
    let grid = Grid::create();
    let target = fixed_border(100.0, 100.0, 20.0, 20.0);
    support::append_child(&grid, &target);
    root.set_content(&grid);
    root.layout().expect("layout");

    let child = sized_border(100.0, 60.0);
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&child)).expect("child");
    Popup::set_placement_target(&popup, Some(&target)).expect("PlacementTarget");
    Popup::set_desired_placement(&popup, Popup::PLACEMENT_BOTTOM).expect("DesiredPlacement");
    support::append_child(&grid, &popup);
    root.layout().expect("layout");
    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    assert_eq!(root_rect(&child), (60.0, 120.0, 100.0, 60.0));

    support::set_thickness(
        &target,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left: 250.0,
            top: 200.0,
            right: 0.0,
            bottom: 0.0,
        },
    );
    root.layout().expect("layout");
    assert_eq!(
        root_rect(&child),
        (210.0, 220.0, 100.0, 60.0),
        "the child follows the moved target on the next layout pass"
    );
}

/// D-10: `ShouldConstrainToRootBounds = false` is accepted and has no effect;
/// `IsConstrainedToRootBounds` reports true (deviation
/// `tracking/deviations/05-19-popups-in-window-only.md`).
#[test]
fn should_constrain_to_root_bounds_false_is_accepted_and_is_constrained_reports_true() {
    reset_logs();
    let root = window(400.0, 400.0);
    let grid = Grid::create();
    let target = fixed_border(190.0, 190.0, 20.0, 20.0);
    support::append_child(&grid, &target);
    root.set_content(&grid);
    root.layout().expect("layout");

    let child = sized_border(100.0, 60.0);
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&child)).expect("child");
    Popup::set_placement_target(&popup, Some(&target)).expect("PlacementTarget");
    Popup::set_desired_placement(&popup, Popup::PLACEMENT_BOTTOM).expect("DesiredPlacement");
    assert!(Popup::should_constrain_to_root_bounds(&popup), "default is true");
    assert!(Popup::is_constrained_to_root_bounds(&popup));
    Popup::set_should_constrain_to_root_bounds(&popup, false)
        .expect("ShouldConstrainToRootBounds=false is accepted");
    assert!(!Popup::should_constrain_to_root_bounds(&popup));
    assert!(
        Popup::is_constrained_to_root_bounds(&popup),
        "D-10: in-window only, so IsConstrainedToRootBounds still reports true"
    );

    support::append_child(&grid, &popup);
    root.layout().expect("layout");
    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    assert_eq!(
        root_rect(&child),
        (150.0, 210.0, 100.0, 60.0),
        "layout is identical to the constrained default"
    );
    assert_eq!(Popup::actual_placement(&popup), Popup::PLACEMENT_BOTTOM);
}

/// A child larger than the root: Popup.cpp measures the child unconstrained and arranges it at
/// its desired size; the flip sequence runs but cannot make it fit (Popup_Partial.cpp:1131-1166),
/// and the in-window surface clips it (D-10).
#[test]
fn popup_child_larger_than_root_is_measured_unconstrained_and_positioned_by_placement() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    let target = fixed_border(140.0, 140.0, 20.0, 20.0);
    support::append_child(&grid, &target);
    root.set_content(&grid);
    root.layout().expect("layout");

    let child = sized_border(500.0, 500.0);
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&child)).expect("child");
    Popup::set_placement_target(&popup, Some(&target)).expect("PlacementTarget");
    Popup::set_desired_placement(&popup, Popup::PLACEMENT_BOTTOM).expect("DesiredPlacement");
    support::append_child(&grid, &popup);
    root.layout().expect("layout");
    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");

    // Bottom at (-100, 160): the child does not fit below (160 + 500 > 300) so the first pass
    // flips Bottom -> Top -> Bottom (Popup_Partial.cpp:1131-1166) and caches Bottom; the pass
    // after the arrange reuses the cached Bottom placement and positions the child at
    // (-100, 160). The child is measured unconstrained and arranged at its 500x500 desired size;
    // the in-window surface clips it (D-10).
    assert_eq!(root_rect(&child), (-100.0, 160.0, 500.0, 500.0));
    assert_eq!(Popup::actual_placement(&popup), Popup::PLACEMENT_BOTTOM);
}

/// `VisualTreeHelper.GetOpenPopupsForXamlRoot` / `GetOpenPopups` (`VisualTreeHelper.cpp:168-207,
/// 658-693`): open popups are listed most recently opened first, closing removes them, and a
/// popup of another root is not listed.
#[test]
fn get_open_popups_for_xaml_root_lists_open_popups_topmost_first() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    support::append_child(&grid, &sized_border(300.0, 300.0));
    let popup_a = popup_with_child(&sized_border(40.0, 40.0), 10.0, 10.0, false);
    let popup_b = popup_with_child(&sized_border(40.0, 40.0), 60.0, 10.0, false);
    support::append_child(&grid, &popup_a);
    support::append_child(&grid, &popup_b);
    root.set_content(&grid);
    root.layout().expect("layout");
    let xaml_root = root.content_root().xaml_root();
    assert!(VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root).is_empty());

    Popup::set_is_open(&popup_a, true).expect("A open");
    Popup::set_is_open(&popup_b, true).expect("B open");
    let open = VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root);
    assert_eq!(open.len(), 2);
    assert!(open[0].ptr_eq(&popup_b), "most recently opened popup first");
    assert!(open[1].ptr_eq(&popup_a));
    let open_root = VisualTreeHelper::get_open_popups(&root.content_root());
    assert_eq!(open_root.len(), 2);
    assert!(open_root[0].ptr_eq(&popup_b), "GetOpenPopups uses the same order");

    Popup::set_is_open(&popup_b, false).expect("B close");
    let open = VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root);
    assert_eq!(open.len(), 1);
    assert!(open[0].ptr_eq(&popup_a));

    let other = window(300.0, 300.0);
    let other_grid = Grid::create();
    support::append_child(&other_grid, &sized_border(300.0, 300.0));
    let other_popup = popup_with_child(&sized_border(40.0, 40.0), 10.0, 10.0, false);
    support::append_child(&other_grid, &other_popup);
    other.set_content(&other_grid);
    other.layout().expect("layout");
    Popup::set_is_open(&other_popup, true).expect("other open");
    assert_eq!(
        VisualTreeHelper::get_open_popups_for_xaml_root(&other.content_root().xaml_root()).len(),
        1
    );
    let open = VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root);
    assert_eq!(open.len(), 1);
    assert!(open[0].ptr_eq(&popup_a), "a popup of another root is not listed");

    Popup::set_is_open(&popup_a, false).expect("A close");
    assert!(VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root).is_empty());
}

/// `CPopup::Open` (Popup.cpp:396-419): a parentless popup without a XamlRoot has no popup root
/// to open on; opening fails (`ERROR_POPUP_XAMLROOT_NOT_SET`) and `IsOpen` stays false.
#[test]
fn parentless_popup_without_xaml_root_fails_to_open() {
    reset_logs();
    // No content root exists on this test thread.
    let child = sized_border(40.0, 40.0);
    let popup = popup_with_child(&child, 0.0, 0.0, false);
    attach_popup_events(&popup, 1);
    let result = Popup::set_is_open(&popup, true);
    assert!(result.is_err(), "opening without a XamlRoot fails");
    assert!(!Popup::is_open(&popup), "IsOpen stays false");
    assert!(opened_log().is_empty(), "Opened is not raised");
}

// ---------------------------------------------------------------------------------------------
// Ported Uno popup tests (uno@2644c82a6f). Names map to the upstream methods (CamelCase ->
// snake_case); code-built trees per D-17.
// ---------------------------------------------------------------------------------------------

/// Uno `Given_Popup.CanReach`: walk the logical parent, else the visual parent.
fn can_reach(starting: &Strong<DependencyObject>, target: &Strong<DependencyObject>) -> bool {
    let mut current = Some(starting.clone());
    while let Some(element) = current {
        if element.ptr_eq(target) {
            return true;
        }
        current = element
            .parent()
            .or_else(|| VisualTreeHelper::get_parent(&element));
    }
    false
}

/// Ported from Uno `Given_Popup.Check_Can_Reach_Main_Visual_Tree`
/// (src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Primitives/Given_Popup.cs): the
/// XAML-built page is translated to a code-built tree (D-17).
#[test]
fn check_can_reach_main_visual_tree() {
    reset_logs();
    let root = window(300.0, 300.0);
    let page = Grid::create();
    let dummy = sized_border(20.0, 20.0);
    support::append_child(&page, &dummy);
    let popup_child = sized_border(40.0, 40.0);
    let popup = popup_with_child(&popup_child, 10.0, 10.0, false);
    support::append_child(&page, &popup);
    root.set_content(&page);
    root.layout().expect("layout");

    assert!(can_reach(&dummy, &page), "the page's content reaches the page");
    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    assert!(
        can_reach(&popup_child, &page),
        "the popup's child reaches the page while open"
    );
    Popup::set_is_open(&popup, false).expect("close");
}

/// Ported from Uno `Given_Popup.When_IsLightDismissEnabled_Default`.
#[test]
fn when_is_light_dismiss_enabled_default() {
    let popup = Popup::create();
    assert!(!Popup::is_light_dismiss_enabled(&popup));
}

/// Ported from Uno `Given_Popup.When_Closed_Immediately`: opening and immediately closing a
/// parentless popup with a XamlRoot does not throw.
#[test]
fn when_closed_immediately() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    support::append_child(&grid, &sized_border(300.0, 300.0));
    root.set_content(&grid);
    root.layout().expect("layout");

    let popup = Popup::create();
    Popup::set_is_open(&popup, true).expect("open");
    Popup::set_is_open(&popup, false).expect("close immediately");
    assert!(!Popup::is_open(&popup));
}

/// Ported from Uno `Given_Popup.When_Child_Logical_Parents_Include_Popup`: the child's parent
/// chain includes the Popup. (`VisualTreeHelper.GetParent` returns the single parent link in
/// this port, so the logical-parent walk is the visual-parent walk.)
#[test]
fn when_child_logical_parents_include_popup() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    support::append_child(&grid, &sized_border(300.0, 300.0));
    root.set_content(&grid);
    root.layout().expect("layout");

    let popup = Popup::create();
    let child = sized_border(40.0, 40.0);
    Popup::set_child(&popup, Some(&child)).expect("child");
    support::append_child(&grid, &popup);
    Popup::set_is_open(&popup, true).expect("open");

    let mut found = false;
    let mut current = Some(child.clone());
    while let Some(element) = current {
        if element.ptr_eq(&popup) {
            found = true;
            break;
        }
        current = VisualTreeHelper::get_parent(&element);
    }
    assert!(found, "the child's logical parent chain includes the Popup");
    Popup::set_is_open(&popup, false).expect("close");
}

/// Ported from Uno `Given_Popup.When_Child_Logical_Parent_Is_Popup`.
#[test]
fn when_child_logical_parent_is_popup() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    support::append_child(&grid, &sized_border(300.0, 300.0));
    root.set_content(&grid);
    root.layout().expect("layout");

    let popup = Popup::create();
    let child = sized_border(40.0, 40.0);
    Popup::set_child(&popup, Some(&child)).expect("child");
    support::append_child(&grid, &popup);
    Popup::set_is_open(&popup, true).expect("open");
    let parent = VisualTreeHelper::get_parent(&child).expect("the child has a parent");
    assert!(parent.ptr_eq(&popup), "the child's parent is the Popup");
    Popup::set_is_open(&popup, false).expect("close");
}

/// Ported from Uno `Given_Popup.When_Removed_From_VisualTree`: removing an open popup from the
/// tree closes it and empties `GetOpenPopupsForXamlRoot`; it can be reopened.
#[test]
fn when_removed_from_visual_tree() {
    reset_logs();
    let root = window(300.0, 300.0);
    let stack = StackPanel::create();
    let button = sized_border(20.0, 20.0);
    let popup_child = sized_border(40.0, 40.0);
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&popup_child)).expect("child");
    support::append_child(&stack, &button);
    support::append_child(&stack, &popup);
    root.set_content(&stack);
    root.layout().expect("layout");
    let xaml_root = root.content_root().xaml_root();

    assert!(!Popup::is_open(&popup));
    Popup::set_is_open(&popup, true).expect("open");
    assert_eq!(VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root).len(), 1);

    let children = Panel::children(&stack).expect("stack children");
    UIElementCollection::remove(&children, &Value::Object(popup.clone()));
    root.layout().expect("layout");
    assert!(!Popup::is_open(&popup), "removing the popup from the tree closes it");
    assert!(VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root).is_empty());

    Popup::set_is_open(&popup, true).expect("reopen");
    assert_eq!(VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root).len(), 1);
    Popup::set_is_open(&popup, false).expect("close");
}

/// Ported from Uno `Given_Popup.When_Escape_Handled`: Escape raised at the popup is handled and
/// closes it (`CPopup::OnKeyDown` -> `ClosePopupOnKeyEventIfNecessary`, Popup.cpp:3435-3445,
/// 3558-3578; Uno `Popup.OnKeyDown`). Input is driven through `window_input` (D-02); a
/// light-dismiss popup takes focus on open, so the Escape route starts at the popup.
#[test]
fn when_escape_handled() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    support::append_child(&grid, &sized_border(300.0, 300.0));
    let popup_child = sized_border(40.0, 40.0);
    let popup = popup_with_child(&popup_child, 10.0, 10.0, true);
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");
    let xaml_root = root.content_root().xaml_root();

    assert!(!Popup::is_open(&popup));
    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    assert_eq!(VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root).len(), 1);
    assert_eq!(focused(&root), Some(addr(&popup)), "the light-dismiss popup takes focus");

    let handled = send_key(&root, VK_ESCAPE, 0);
    assert!(handled, "Escape is handled");
    assert!(!Popup::is_open(&popup), "the popup closed");
    assert!(VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root).is_empty());

    Popup::set_is_open(&popup, true).expect("reopen");
    root.layout().expect("layout");
    assert_eq!(VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root).len(), 1);
    Popup::set_is_open(&popup, false).expect("close");
}

/// Ported from Uno `Given_Popup.When_CloseLightDismissablePopups(bool isLightDismissEnabled)`:
/// closing the light-dismissable popups closes the light-dismiss popup and leaves the rest open.
/// The upstream test calls `PopupRoot.CloseLightDismissablePopups` directly; here the window
/// size change that triggers it is driven through `window_input` (`Popup::OnXamlRootChanged`,
/// Popup_Partial.cpp:622-655).
#[test]
fn when_close_light_dismissable_popups() {
    for is_light_dismiss_enabled in [false, true] {
        reset_logs();
        let root = window(300.0, 300.0);
        let popup = popup_with_child(
            &sized_border(40.0, 40.0),
            10.0,
            10.0,
            is_light_dismiss_enabled,
        );
        root.set_content(&popup);
        root.layout().expect("layout");
        Popup::set_is_open(&popup, true).expect("open");
        assert!(Popup::is_open(&popup));

        window_input(
            &root.content_root(),
            &InputEvent::new(InputKind::Resize, TS).with_size(320.0, 320.0),
        )
        .expect("resize");
        assert_eq!(
            !is_light_dismiss_enabled,
            Popup::is_open(&popup),
            "light-dismiss popups close; the rest stay open (isLightDismissEnabled={is_light_dismiss_enabled})"
        );
    }
}

/// Ported from Uno `Given_Popup.When_Window_Deactivated_Then_LightDismiss_Popup_Closed`.
#[test]
fn when_window_deactivated_then_light_dismiss_popup_closed() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    support::append_child(&grid, &sized_border(300.0, 300.0));
    let popup = popup_with_child(&sized_border(40.0, 40.0), 10.0, 10.0, true);
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");

    window_input(&root.content_root(), &InputEvent::new(InputKind::Activated, TS))
        .expect("activated");
    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    window_input(&root.content_root(), &InputEvent::new(InputKind::Deactivated, TS))
        .expect("deactivated");
    assert!(!Popup::is_open(&popup));
}

/// Ported from Uno `Given_Popup.When_Window_Deactivated_Then_Earlier_Handler_Sees_LightDismiss_Popup_Open`.
#[test]
fn when_window_deactivated_then_earlier_handler_sees_light_dismiss_popup_open() {
    use uno_element::Window;
    use uno_element::window::{WINDOW_ACTIVATION_STATE_DEACTIVATED, WindowActivatedEventArgs, create_window};

    thread_local! {
        static WAS_OPEN: Cell<Option<bool>> = const { Cell::new(None) };
    }
    extern "C" fn on_activated(_: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
        if args.payload::<WindowActivatedEventArgs>().is_some_and(|args| {
            args.window_activation_state == WINDOW_ACTIVATION_STATE_DEACTIVATED
        }) {
            WAS_OPEN.set(Window::content(sender).map(|popup| Popup::is_open(&popup)));
        }
    }

    let root = window(300.0, 300.0);
    let window = create_window();
    Window::bind_content_root(&window, root.content_root()).expect("bind");
    window_input(&root.content_root(), &InputEvent::new(InputKind::Activated, TS))
        .expect("activated");
    Window::add_activated_handler(&window, on_activated, std::ptr::null_mut(), None);
    let popup = popup_with_child(&sized_border(40.0, 40.0), 10.0, 10.0, true);
    Window::set_content(&window, Some(popup.clone())).expect("content");
    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");

    window_input(&root.content_root(), &InputEvent::new(InputKind::Deactivated, TS))
        .expect("deactivated");
    assert_eq!(WAS_OPEN.take(), Some(true), "the earlier handler sees the popup open");
    assert!(!Popup::is_open(&popup), "deactivation then dismisses the popup");
}

/// Ported from Uno `Given_Popup.When_Window_Activated_Then_LightDismiss_Popup_Left_Open`:
/// only deactivation dismisses; a popup opened while deactivated stays open on activation.
#[test]
fn when_window_activated_then_light_dismiss_popup_left_open() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    support::append_child(&grid, &sized_border(300.0, 300.0));
    let popup = popup_with_child(&sized_border(40.0, 40.0), 10.0, 10.0, true);
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");

    window_input(&root.content_root(), &InputEvent::new(InputKind::Deactivated, TS))
        .expect("deactivated");
    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    window_input(&root.content_root(), &InputEvent::new(InputKind::Activated, TS))
        .expect("activated");
    assert!(Popup::is_open(&popup), "activation leaves the popup open");
}

/// Ported from Uno
/// `Given_Popup.When_Window_Deactivated_Then_LightDismiss_Popup_Without_Child_Left_Open`.
#[test]
fn when_window_deactivated_then_light_dismiss_popup_without_child_left_open() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    support::append_child(&grid, &sized_border(300.0, 300.0));
    let popup = Popup::create();
    Popup::set_is_light_dismiss_enabled(&popup, true).expect("IsLightDismissEnabled");
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");

    Popup::set_is_open(&popup, true).expect("open");
    window_input(&root.content_root(), &InputEvent::new(InputKind::Deactivated, TS))
        .expect("deactivated");
    assert!(Popup::is_open(&popup), "a light-dismiss popup without a child stays open");
}

/// Ported from Uno
/// `Given_Popup.When_XamlRoot_Changed_Without_Resize_Then_LightDismiss_Popup_Left_Open`: a
/// `XamlRoot.Changed` that is not a size change (a scale change) leaves the popup open.
#[test]
fn when_xaml_root_changed_without_resize_then_light_dismiss_popup_left_open() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    support::append_child(&grid, &sized_border(300.0, 300.0));
    let popup = popup_with_child(&sized_border(40.0, 40.0), 10.0, 10.0, true);
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");
    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    assert!(Popup::is_open(&popup));

    root.content_root().set_rasterization_scale(2.0);
    root.layout().expect("layout");
    assert!(
        Popup::is_open(&popup),
        "a XamlRoot change without a size change leaves the popup open"
    );
}

/// Ported from Uno `Given_Popup.When_Window_Resized_Then_LightDismiss_Popup_Closed`.
#[test]
fn when_window_resized_then_light_dismiss_popup_closed() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    support::append_child(&grid, &sized_border(300.0, 300.0));
    let popup = popup_with_child(&sized_border(40.0, 40.0), 10.0, 10.0, true);
    support::append_child(&grid, &popup);
    root.set_content(&grid);
    root.layout().expect("layout");
    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    assert!(Popup::is_open(&popup));

    window_input(
        &root.content_root(),
        &InputEvent::new(InputKind::Resize, TS).with_size(320.0, 340.0),
    )
    .expect("resize");
    assert!(!Popup::is_open(&popup), "a window resize closes the light-dismiss popup");
}

/// Ported from Uno `Given_Popup.When_Multiple_Popups_Opened_Order_Is_Most_Recent_First`.
#[test]
fn when_multiple_popups_opened_order_is_most_recent_first() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    support::append_child(&grid, &sized_border(300.0, 300.0));
    let popup1 = popup_with_child(&sized_border(20.0, 20.0), 10.0, 10.0, false);
    let popup2 = popup_with_child(&sized_border(20.0, 20.0), 40.0, 10.0, false);
    let popup3 = popup_with_child(&sized_border(20.0, 20.0), 70.0, 10.0, false);
    for popup in [&popup1, &popup2, &popup3] {
        support::append_child(&grid, popup);
    }
    root.set_content(&grid);
    root.layout().expect("layout");
    let xaml_root = root.content_root().xaml_root();

    Popup::set_is_open(&popup1, true).expect("open 1");
    Popup::set_is_open(&popup2, true).expect("open 2");
    Popup::set_is_open(&popup3, true).expect("open 3");
    let open = VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root);
    assert_eq!(open.len(), 3);
    assert!(open[0].ptr_eq(&popup3), "most recently opened popup first");
    assert!(open[1].ptr_eq(&popup2));
    assert!(open[2].ptr_eq(&popup1));
    Popup::set_is_open(&popup1, false).expect("close 1");
    Popup::set_is_open(&popup2, false).expect("close 2");
    Popup::set_is_open(&popup3, false).expect("close 3");
}

/// Ported from Uno `Given_Popup_HVAlign_UITest.When_Popup_Opens_Without_PlacementTarget`:
/// a popup with no PlacementTarget arranges itself at zero size, so its own alignment moves
/// its anchor point within its parent's bounds and the open content renders anchored there.
/// The four DataRows: Stretch/Stretch (0,0), Left/Top (0,0), Center/Center (0.5,0.5),
/// Right/Bottom (1,1).
#[test]
fn when_popup_opens_without_placement_target() {
    let cases: [(i64, i64, f32, f32); 4] = [
        (3, 3, 0.0, 0.0),
        (0, 0, 0.0, 0.0),
        (1, 1, 0.5, 0.5),
        (2, 2, 1.0, 1.0),
    ];
    for (ha, va, x_mul, y_mul) in cases {
        reset_logs();
        let root = window(300.0, 300.0);
        let zone = Grid::create();
        support::set_f64(&zone, PROP_FRAMEWORKELEMENT_WIDTH, 80.0);
        support::set_f64(&zone, PROP_FRAMEWORKELEMENT_HEIGHT, 80.0);
        support::set_thickness(
            &zone,
            PROP_FRAMEWORKELEMENT_MARGIN,
            Thickness {
                left: 40.0,
                top: 60.0,
                right: 0.0,
                bottom: 0.0,
            },
        );
        support::set_enum(&zone, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
        support::set_enum(&zone, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);

        let popup_content = sized_border(312.0, 20.0);
        let popup = Popup::create();
        Popup::set_child(&popup, Some(&popup_content)).expect("child");
        support::set_enum(&popup, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, ha);
        support::set_enum(&popup, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, va);
        Popup::set_is_light_dismiss_enabled(&popup, true).expect("IsLightDismissEnabled");
        support::append_child(&zone, &popup);
        root.set_content(&zone);
        root.layout().expect("layout");

        Popup::set_is_open(&popup, true).expect("open");
        root.layout().expect("layout");
        let (zone_x, zone_y, _, _) = root_rect(&zone);
        let (popup_x, popup_y, _, _) = root_rect(&popup_content);
        let expected_x = zone_x + 80.0 * x_mul;
        let expected_y = zone_y + 80.0 * y_mul;
        assert!(
            (popup_x - expected_x).abs() <= 1.0,
            "popup X placement ({ha}, {va}): {popup_x} vs {expected_x}"
        );
        assert!(
            (popup_y - expected_y).abs() <= 1.0,
            "popup Y placement ({ha}, {va}): {popup_y} vs {expected_y}"
        );
        Popup::set_is_open(&popup, false).expect("close");
    }
}

/// Ported from Uno `Given_VisualTreeHelper.OpenPopups_Popups_Unique`.
#[test]
fn open_popups_popups_unique() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    support::append_child(&grid, &sized_border(300.0, 300.0));
    root.set_content(&grid);
    root.layout().expect("layout");
    let xaml_root = root.content_root().xaml_root();

    let popup = popup_with_child(&sized_border(40.0, 40.0), 10.0, 10.0, false);
    support::append_child(&grid, &popup);
    assert!(VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root).is_empty());
    Popup::set_is_open(&popup, true).expect("open");
    assert_eq!(VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root).len(), 1);
    Popup::set_is_open(&popup, false).expect("close");
    assert!(VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root).is_empty());
}

/// Ported from Uno `Given_VisualTreeHelper.OpenPopups_Popups_Include_Instance`.
#[test]
fn open_popups_popups_include_instance() {
    reset_logs();
    let root = window(300.0, 300.0);
    let grid = Grid::create();
    support::append_child(&grid, &sized_border(300.0, 300.0));
    root.set_content(&grid);
    root.layout().expect("layout");
    let xaml_root = root.content_root().xaml_root();

    let child = sized_border(40.0, 40.0);
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&child)).expect("child");
    Popup::set_is_open(&popup, true).expect("open");
    let open = VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root);
    assert!(
        open.iter().any(|candidate| candidate.ptr_eq(&popup)),
        "the open popup instance is listed"
    );
    Popup::set_is_open(&popup, false).expect("close");
}

/// Ported from Uno `Given_ElementTheme.When_Popup_Child_Inherits_Theme_From_Popup_Owner`:
/// a popup in a Dark region passes its theme to its Child (`CPopup::NotifyThemeChangedCore`,
/// Popup.cpp:3535-3555).
#[test]
fn when_popup_child_inherits_theme_from_popup_owner() {
    reset_logs();
    let root = window(300.0, 300.0);
    let panel = StackPanel::create();
    support::set_f64(&panel, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&panel, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    support::set_enum(&panel, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, 2);
    let popup_content = sized_border(50.0, 50.0);
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&popup_content)).expect("child");
    support::append_child(&panel, &popup);
    root.set_content(&panel);
    root.layout().expect("layout");

    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    assert_eq!(
        FrameworkElement::actual_theme(&popup_content),
        2,
        "popup content inherits Dark from its owner"
    );
    Popup::set_is_open(&popup, false).expect("close");
}

/// Ported from Uno
/// `Given_ElementTheme.When_Popup_Owner_Theme_Changes_At_Runtime_Popup_Content_Updates`.
#[test]
fn when_popup_owner_theme_changes_at_runtime_popup_content_updates() {
    reset_logs();
    let root = window(300.0, 300.0);
    let panel = StackPanel::create();
    support::set_f64(&panel, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&panel, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    support::set_enum(&panel, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, 1);
    let popup_content = sized_border(50.0, 50.0);
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&popup_content)).expect("child");
    support::append_child(&panel, &popup);
    root.set_content(&panel);
    root.layout().expect("layout");

    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    assert_eq!(FrameworkElement::actual_theme(&popup_content), 1, "Light initially");

    support::set_enum(&panel, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, 2);
    assert_eq!(
        FrameworkElement::actual_theme(&popup_content),
        2,
        "popup content updates when its owner's theme changes at runtime"
    );
    Popup::set_is_open(&popup, false).expect("close");
}

/// Ported from Uno `Given_ElementTheme.When_PopupRoot_Skips_Parented_Popups`: a parented popup's
/// content inherits and follows the parent's theme.
#[test]
fn when_popup_root_skips_parented_popups() {
    reset_logs();
    let root = window(300.0, 300.0);
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, 2);
    let popup_content = sized_border(50.0, 50.0);
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&popup_content)).expect("child");
    Border::set_child(&border, Some(&popup)).expect("Border.Child");
    root.set_content(&border);
    root.layout().expect("layout");

    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    assert_eq!(
        FrameworkElement::actual_theme(&popup_content),
        2,
        "parented popup content inherits Dark from its parent"
    );

    support::set_enum(&border, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, 1);
    assert_eq!(
        FrameworkElement::actual_theme(&popup_content),
        1,
        "parented popup content updates when the parent theme changes"
    );
    Popup::set_is_open(&popup, false).expect("close");
}

// ---------------------------------------------------------------------------------------------
// 261227-f73: the template of CommandBar moves its overflow menu with a `TransformGroup` on the
// popup, which bindings and storyboards change while the popup is open.
// ---------------------------------------------------------------------------------------------

mod moving_popups {
    use super::*;
    use uno_anim::{DoubleAnimation, Storyboard};
    use uno_element::composition_target::prepare_frame;
    use uno_element::{TransformCollection, TransformGroup, TranslateTransform};
    use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
    use uno_meta::tables::{
        PROP_DOUBLEANIMATION_FROM, PROP_DOUBLEANIMATION_TO, PROP_TIMELINE_DURATION, TYPE_PANEL,
    };
    use uno_props::ClassVTable;
    use uno_types::{Duration, RectF};

    const FRAME: u64 = 16_666_667;

    thread_local! {
        /// How often the element beside the popup was measured or arranged.
        static LAYOUTS: Cell<u32> = const { Cell::new(0) };
    }

    static COUNTING_VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_PANEL),
        base: Some(Panel::class_vtable()),
        measure_override: Some(count_measure),
        arrange_override: Some(count_arrange),
        ..ClassVTable::EMPTY
    };

    fn count_measure(_: &DependencyObject, _: SizeF) -> SizeF {
        LAYOUTS.set(LAYOUTS.get() + 1);
        SizeF::default()
    }

    fn count_arrange(_: &DependencyObject, slot: RectF) -> SizeF {
        LAYOUTS.set(LAYOUTS.get() + 1);
        SizeF { width: slot.width, height: slot.height }
    }

    struct Page {
        root: support::TestRoot,
        child: Strong<DependencyObject>,
        /// The second transform of the group.
        transform: Strong<DependencyObject>,
    }

    impl Page {
        fn frame(&self, number: u64) {
            prepare_frame(&self.root.content_root(), number * FRAME).expect("frame");
        }
    }

    /// An open popup at (20, 15), moved by (10, 5) and (0, 0), beside a counting element.
    fn page() -> Page {
        let root = window(400.0, 400.0);
        let grid = Grid::create();
        let child = sized_border(100.0, 50.0);
        let popup = popup_with_child(&child, 20.0, 15.0, false);
        let group = TransformGroup::create();
        let children = TransformGroup::children(&group).expect("Children");
        let margin = TranslateTransform::create();
        TranslateTransform::set_x(&margin, 10.0).expect("X");
        TranslateTransform::set_y(&margin, 5.0).expect("Y");
        let transform = TranslateTransform::create();
        for part in [&margin, &transform] {
            TransformCollection::append(&children, Value::Object(part.clone())).expect("append");
        }
        popup
            .set_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM), Value::Object(group))
            .expect("RenderTransform");
        support::append_child(&grid, &popup);
        support::append_child(&grid, &Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &COUNTING_VTABLE));
        root.set_content(&grid);
        Popup::set_is_open(&popup, true).expect("open");
        let page = Page { root, child, transform };
        page.frame(0);
        assert_eq!(root_rect(&page.child), (30.0, 20.0, 100.0, 50.0));
        page
    }

    #[test]
    fn the_child_follows_a_render_transform_that_changes_while_the_popup_is_open() {
        let page = page();
        let before = LAYOUTS.get();
        TranslateTransform::set_y(&page.transform, 64.0).expect("Y");
        page.frame(1);
        assert_eq!(root_rect(&page.child), (30.0, 84.0, 100.0, 50.0));
        assert!(uno_element::composition_target::layout_is_clean(&page.root.content_root()));
        assert_eq!(LAYOUTS.get(), before, "the page content is not measured or arranged again");
    }

    #[test]
    fn the_child_follows_a_storyboard_on_the_render_transform() {
        let page = page();
        let before = LAYOUTS.get();
        let animation = DoubleAnimation::create();
        for (property, value) in [
            (PROP_DOUBLEANIMATION_FROM, Value::F64(48.0)),
            (PROP_DOUBLEANIMATION_TO, Value::F64(64.0)),
            (PROP_TIMELINE_DURATION, Value::Struct(StructValue::Duration(Duration::TimeSpan(1_000_000)))),
        ] {
            animation.set_value(PropertyIndex(property), value).expect("animation property");
        }
        Storyboard::set_target(&animation, &page.transform).expect("Target");
        Storyboard::set_target_property(&animation, "Y").expect("TargetProperty");
        let storyboard = Storyboard::create();
        Storyboard::add_child(&storyboard, &animation).expect("child");
        Storyboard::begin(&storyboard).expect("begin");
        let mut last = 0.0;
        // 100 ms, and a few frames more.
        for number in 1..10 {
            page.frame(number);
            let top = root_rect(&page.child).1;
            assert!(top >= last, "frame {number}: {top} after {last}");
            last = top;
        }
        assert_eq!(last, 84.0, "the child is where the animation ended");
        assert_eq!(LAYOUTS.get(), before, "the page content is not measured or arranged again");
    }
}

// ---------------------------------------------------------------------------------------------
// 07-09: PopupAutomationPeer / PopupRootAutomationPeer (WinUI PopupAutomationPeer_Partial.cpp,
// PopupRootAutomationPeer_Partial.cpp, CUIElement::GetAPPopupChildren uielement.cpp:5169).
// ---------------------------------------------------------------------------------------------

mod automation_peers {
    use super::*;
    use uno_element::automation::uia_pattern_provider::{
        PATTERN_INVOKE, PATTERN_WINDOW, invoke, window,
    };
    use uno_element::automation::{
        AutomationError, AutomationPeer, FrameworkElementAutomationPeer, window_root_children,
    };

    fn owner_of(peer: &DependencyObject) -> Strong<DependencyObject> {
        FrameworkElementAutomationPeer::owner(peer).expect("owner alive")
    }

    fn class_name(peer: &Strong<DependencyObject>) -> String {
        AutomationPeer::get_class_name(peer).expect("class name")
    }

    #[test]
    fn tracer_open_popup_peer_has_window_pattern_whose_close_closes_it() {
        let root = super::window(300.0, 300.0);
        let content = sized_border(300.0, 300.0);
        root.set_content(&content);
        let child = sized_border(50.0, 50.0);
        let popup = popup_with_child(&child, 10.0, 10.0, true);
        Popup::set_is_open(&popup, true).expect("IsOpen");
        root.layout().expect("layout");

        let top = window_root_children(&root.content_root());
        assert_eq!(top.len(), 2, "the open popup's peer, then the light-dismiss peer");
        assert!(owner_of(&top[0]).ptr_eq(&popup));
        assert_eq!(class_name(&top[0]), "Popup");
        assert_eq!(AutomationPeer::get_automation_control_type(&top[0]), Ok(32));
        assert_eq!(AutomationPeer::get_name(&top[0]).as_deref(), Ok("Popup"));
        let light_dismiss = &top[1];
        assert_eq!(class_name(light_dismiss), "PopupRoot");
        assert_eq!(AutomationPeer::get_name(light_dismiss).as_deref(), Ok("Close"));
        assert_eq!(
            AutomationPeer::get_automation_id(light_dismiss).as_deref(),
            Ok("Light Dismiss")
        );
        assert_eq!(AutomationPeer::get_automation_control_type(light_dismiss), Ok(0));
        assert!(AutomationPeer::get_children(light_dismiss).expect("children").is_empty());
        let flows = AutomationPeer::get_flows_to_core(light_dismiss).expect("flows to");
        assert!(flows.len() == 1 && flows[0].ptr_eq(&top[0]));

        // The popup peer's child is its Child (Popup::GetChildrenCount); Border has no peer, so
        // the walk finds none beneath it.
        assert!(AutomationPeer::get_children(&top[0]).expect("children").is_empty());

        let provider = AutomationPeer::get_pattern(&top[0], PATTERN_WINDOW)
            .expect("pattern")
            .expect("a light-dismiss popup exposes the Window pattern");
        assert_eq!(window::is_modal(&provider), Ok(true));
        assert_eq!(window::is_topmost(&provider), Ok(true));
        assert_eq!(window::interaction_state(&provider), Ok(0), "Running");
        assert_eq!(window::maximizable(&provider), Ok(false));
        assert_eq!(window::minimizable(&provider), Ok(false));
        assert_eq!(window::visual_state(&provider), Ok(0));
        assert_eq!(window::set_visual_state(&provider, 3), Err(AutomationError::InvalidArgument));
        window::close(&provider).expect("Close");
        assert!(!Popup::is_open(&popup), "Window.Close closes the popup");
        assert_eq!(window::interaction_state(&provider), Ok(1), "Closing");
        assert_eq!(
            window::close(&provider),
            Err(AutomationError::ElementNotAvailable),
            "Close on a closed popup"
        );

        assert!(
            window_root_children(&root.content_root()).is_empty(),
            "the closed popup's peer is no longer reached"
        );
    }

    #[test]
    fn popup_without_light_dismiss_has_no_window_pattern_and_no_light_dismiss_peer() {
        let root = super::window(300.0, 300.0);
        root.set_content(&sized_border(300.0, 300.0));
        let popup = popup_with_child(&sized_border(50.0, 50.0), 0.0, 0.0, false);
        Popup::set_is_open(&popup, true).expect("IsOpen");
        root.layout().expect("layout");

        let top = window_root_children(&root.content_root());
        assert_eq!(top.len(), 1, "only the popup's peer");
        assert!(matches!(AutomationPeer::get_pattern(&top[0], PATTERN_WINDOW), Ok(None)));
        Popup::set_is_open(&popup, false).expect("close");
    }

    #[test]
    fn parented_popup_is_reached_through_the_content_walk_not_the_root() {
        let root = super::window(300.0, 300.0);
        let grid = Grid::create();
        let popup = popup_with_child(&sized_border(50.0, 50.0), 0.0, 0.0, true);
        support::append_child(&grid, &popup);
        root.set_content(&grid);
        Popup::set_is_open(&popup, true).expect("IsOpen");
        root.layout().expect("layout");

        let top = window_root_children(&root.content_root());
        assert_eq!(top.len(), 1, "the popup's peer via the content walk; no root duplicate");
        assert!(owner_of(&top[0]).ptr_eq(&popup));
        Popup::set_is_open(&popup, false).expect("close");
    }

    #[test]
    fn light_dismiss_peer_invoke_closes_the_topmost_popup() {
        let root = super::window(300.0, 300.0);
        root.set_content(&sized_border(300.0, 300.0));
        let lower = popup_with_child(&sized_border(50.0, 50.0), 0.0, 0.0, true);
        let upper = popup_with_child(&sized_border(50.0, 50.0), 0.0, 0.0, true);
        Popup::set_is_open(&lower, true).expect("open");
        Popup::set_is_open(&upper, true).expect("open");
        root.layout().expect("layout");

        let top = window_root_children(&root.content_root());
        assert_eq!(top.len(), 3, "both popups in opening order, then the light-dismiss peer");
        assert!(owner_of(&top[0]).ptr_eq(&lower) && owner_of(&top[1]).ptr_eq(&upper));
        let provider = AutomationPeer::get_pattern(&top[2], PATTERN_INVOKE)
            .expect("pattern")
            .expect("Invoke while the chain holds");
        invoke::invoke(&provider).expect("Invoke");
        assert!(!Popup::is_open(&upper) && Popup::is_open(&lower), "topmost only");
        Popup::set_is_open(&lower, false).expect("close");
    }

    #[test]
    fn popup_peer_of_a_dropped_popup_is_not_available() {
        let popup = popup_with_child(&sized_border(10.0, 10.0), 0.0, 0.0, true);
        let peer = FrameworkElementAutomationPeer::from_element(&popup);
        assert!(peer.is_none(), "a closed popup has no peer");
        let root = super::window(100.0, 100.0);
        root.set_content(&sized_border(100.0, 100.0));
        Popup::set_is_open(&popup, true).expect("open");
        let peer = FrameworkElementAutomationPeer::from_element(&popup).expect("peer");
        let provider = AutomationPeer::get_pattern(&peer, PATTERN_WINDOW)
            .expect("pattern")
            .expect("window");
        Popup::set_is_open(&popup, false).expect("close");
        drop(popup);
        assert_eq!(window::is_modal(&provider), Err(AutomationError::ElementNotAvailable));
        assert_eq!(window::close(&provider), Err(AutomationError::ElementNotAvailable));
    }
}

/// The child of a popup in a right-to-left tree (`CUIElement::GetShouldFlipRTL`, uielement.cpp:
/// 2130-2168): it lies in the mirrored space of the popup.
mod right_to_left {
    use super::*;
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::{PROP_FRAMEWORKELEMENT_FLOWDIRECTION, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT};

    const LEFT_TO_RIGHT: i64 = 0;
    const RIGHT_TO_LEFT: i64 = 1;
    /// `HorizontalAlignment.Left`: the side where the reading starts.
    const START: i64 = 0;

    fn set_enum(element: &DependencyObject, property: u32, value: i64) {
        element.set_value(PropertyIndex(property), Value::Enum(value)).expect("set");
    }

    /// The left and right edge in the window.
    fn edges(element: &Strong<DependencyObject>) -> (f64, f64) {
        let matrix = UIElement::transform_to_visual(element, None);
        let far = matrix.offset_x + matrix.m11 * f64::from(UIElement::render_size(element).width);
        (matrix.offset_x.min(far), matrix.offset_x.max(far))
    }

    /// The edges of the 100 wide child of a popup at (20, 15), and of the 30 wide start of its
    /// content. The window is 400 wide. A direction of `None` is not set.
    fn open(page: i64, popup: Option<i64>, child: Option<i64>, in_tree: bool) -> [(f64, f64); 2] {
        let root = window(400.0, 400.0);
        let grid = Grid::create();
        set_enum(&grid, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, page);
        // The root itself is never mirrored.
        let content = Grid::create();
        support::append_child(&content, &grid);
        root.set_content(&content);
        let border = sized_border(100.0, 50.0);
        let start = sized_border(30.0, 10.0);
        set_enum(&start, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, START);
        Border::set_child(&border, Some(&start)).expect("child");
        let owner = popup_with_child(&border, 20.0, 15.0, false);
        for (element, direction) in [(&owner, popup), (&border, child)] {
            if let Some(direction) = direction {
                set_enum(element, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, direction);
            }
        }
        if in_tree {
            support::append_child(&grid, &owner);
        }
        root.layout().expect("layout");
        Popup::set_is_open(&owner, true).expect("open");
        root.layout().expect("layout");
        [edges(&border), edges(&start)]
    }

    #[test]
    fn the_child_grows_to_the_left_and_is_mirrored_once() {
        let mirrored = [(280.0, 380.0), (350.0, 380.0)];
        assert_eq!(open(RIGHT_TO_LEFT, None, None, true), mirrored);
        assert_eq!(open(RIGHT_TO_LEFT, None, Some(RIGHT_TO_LEFT), true), mirrored);
        // Its own direction mirrors it back in the same place.
        assert_eq!(open(RIGHT_TO_LEFT, None, Some(LEFT_TO_RIGHT), true), [(280.0, 380.0), (280.0, 310.0)]);
    }

    #[test]
    fn the_child_of_a_popup_in_a_left_to_right_tree_stays_as_it_is() {
        assert_eq!(open(LEFT_TO_RIGHT, None, None, true), [(20.0, 120.0), (20.0, 50.0)]);
        assert_eq!(open(LEFT_TO_RIGHT, None, Some(RIGHT_TO_LEFT), true), [(20.0, 120.0), (90.0, 120.0)]);
    }

    #[test]
    fn the_child_of_a_popup_without_a_parent_stays_as_it_is() {
        for direction in [LEFT_TO_RIGHT, RIGHT_TO_LEFT] {
            assert_eq!(open(direction, None, None, false), [(20.0, 120.0), (20.0, 50.0)]);
            assert_eq!(open(direction, None, Some(RIGHT_TO_LEFT), false), [(20.0, 120.0), (90.0, 120.0)]);
        }
    }

    /// The placement is calculated in the window, with the right corner of the child as its
    /// position (Popup_Partial.cpp:1380-1384). The offset of the popup counts to the left.
    /// The window is wide, because `FlipMajorPlacementAndJustificationIfOutOfBounds` adds the width
    /// of the child to that right corner too.
    #[test]
    fn a_placement_target_positions_the_child_in_a_mirrored_tree() {
        // The target is at 390..410, the child is 100 wide.
        for (desired, offset, expected) in [
            (Popup::PLACEMENT_BOTTOM, 0.0, (350.0, 450.0)),
            (Popup::PLACEMENT_BOTTOM, 10.0, (340.0, 440.0)),
            (Popup::PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT, 0.0, (310.0, 410.0)),
            (Popup::PLACEMENT_BOTTOM_EDGE_ALIGNED_RIGHT, 0.0, (390.0, 490.0)),
            (Popup::PLACEMENT_LEFT, 0.0, (410.0, 510.0)),
            (Popup::PLACEMENT_RIGHT, 0.0, (290.0, 390.0)),
        ] {
            let root = window(800.0, 400.0);
            let grid = Grid::create();
            set_enum(&grid, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, RIGHT_TO_LEFT);
            let content = Grid::create();
            support::append_child(&content, &grid);
            root.set_content(&content);
            let target = fixed_border(390.0, 190.0, 20.0, 20.0);
            support::append_child(&grid, &target);
            let child = sized_border(100.0, 60.0);
            let popup = popup_with_child(&child, offset, 0.0, false);
            Popup::set_placement_target(&popup, Some(&target)).expect("PlacementTarget");
            Popup::set_desired_placement(&popup, desired).expect("DesiredPlacement");
            support::append_child(&grid, &popup);
            root.layout().expect("layout");
            Popup::set_is_open(&popup, true).expect("open");
            root.layout().expect("layout");
            assert_eq!(edges(&target), (390.0, 410.0));
            assert_eq!(edges(&child), expected, "placement {desired}, offset {offset}");
        }
    }
}
