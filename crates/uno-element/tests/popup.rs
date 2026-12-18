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
