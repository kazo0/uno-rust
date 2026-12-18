//! Flyout tests (TREE-08): code-built trees driven through the public API and `window_input`
//! (D-02, D-17).
//!
//! Written from WinUI `FlyoutBase_partial.cpp` (`ShowAtImpl` :925, `ShowAtCore` :1125, `Open`
//! :1240, `HideImpl` :1193, `PerformPlacement` :1754, `CalculatePlacementPrivate` :2495) and
//! Uno `Given_Flyout.cs` first; the Task 2 behaviour tests follow the tracer.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    Border, Flyout, FlyoutBase, Grid, Popup, UIElement, VisualTreeHelper,
};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
};
use uno_props::{DependencyObject, RoutedEventArgs, Value};
use uno_types::{SizeF, Thickness};

const OPENING: u32 = 1;
const OPENED: u32 = 2;
const CLOSING: u32 = 3;
const CLOSED: u32 = 4;

thread_local! {
    static EVENT_LOG: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

fn label(n: usize) -> *mut c_void {
    n as *mut c_void
}

fn reset_log() {
    EVENT_LOG.with(|log| log.borrow_mut().clear());
}

fn event_log() -> Vec<u32> {
    EVENT_LOG.with(|log| log.borrow().clone())
}

extern "C" fn on_event(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    EVENT_LOG.with(|log| log.borrow_mut().push(ctx as u32));
}

fn attach_events(flyout: &Strong<DependencyObject>) {
    FlyoutBase::add_opening_handler(flyout, on_event, label(OPENING as usize), None);
    FlyoutBase::add_opened_handler(flyout, on_event, label(OPENED as usize), None);
    FlyoutBase::add_closing_handler(flyout, on_event, label(CLOSING as usize), None);
    FlyoutBase::add_closed_handler(flyout, on_event, label(CLOSED as usize), None);
}

fn window(width: f32, height: f32) -> support::TestRoot {
    support::TestRoot::new(SizeF { width, height }, 1.0)
}

fn sized_border(width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, uno_meta::tables::PROP_FRAMEWORKELEMENT_HEIGHT, height);
    border
}

fn fixed_border(x: f64, y: f64, width: f64, height: f64) -> Strong<DependencyObject> {
    let border = sized_border(width, height);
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

// ---------------------------------------------------------------------------------------------
// Task 1: the tracer — Flyout.ShowAt(target) opens a presenter above the target and Hide closes
// it.
// ---------------------------------------------------------------------------------------------

#[test]
fn tracer_show_at_opens_presenter_above_target_and_hide_closes_it() {
    reset_log();
    let root = window(400.0, 300.0);
    let grid = Grid::create();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    support::append_child(&grid, &target);
    root.set_content(&grid);
    root.layout().expect("layout");

    let flyout = Flyout::create();
    let content = sized_border(80.0, 40.0);
    Flyout::set_content(&flyout, Value::Object(content)).expect("Content");
    attach_events(&flyout);

    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");

    assert_eq!(event_log(), vec![OPENING, OPENED]);
    assert!(FlyoutBase::is_open(&flyout));
    assert!(FlyoutBase::target(&flyout).is_some_and(|current| current.ptr_eq(&target)));
    let popups = VisualTreeHelper::get_open_popups(&root.content_root());
    assert_eq!(popups.len(), 1, "one open popup on the root");
    let presenter = Popup::child(&popups[0]).expect("the presenter is the popup's child");
    let (px, py, pw, ph) = root_rect(&presenter);
    let (tx, ty, tw, _th) = root_rect(&target);
    assert!(
        py + ph <= ty + 0.01,
        "the presenter ({py}..{}) sits above the target (top {ty})",
        py + ph
    );
    assert!(
        (py + ph - (ty - 4.0)).abs() < 0.01,
        "FlyoutMargin (4px) between the presenter bottom {} and target top {ty}",
        py + ph
    );
    assert!(
        (px + pw / 2.0 - (tx + tw / 2.0)).abs() < 0.01,
        "the presenter is horizontally centred on the target"
    );
    assert!(
        px >= 0.0 && py >= 0.0 && px + pw <= 400.0 && py + ph <= 300.0,
        "the presenter is inside the root bounds"
    );

    FlyoutBase::hide(&flyout);
    assert_eq!(event_log(), vec![OPENING, OPENED, CLOSING, CLOSED]);
    assert!(!FlyoutBase::is_open(&flyout));
    assert!(VisualTreeHelper::get_open_popups(&root.content_root()).is_empty());
}
