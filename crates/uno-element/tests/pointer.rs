//! Pointer input tests (TREE-04): code-built trees driven through `window_input` (D-02, D-17).

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    Border, EventIndex, Grid, InputError, InputResult, PointerRoutedEventArgs, RoutedEventArgs,
    UIElement, window_input,
};
use uno_host::input_event::{
    InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_LEFT_BUTTON,
    UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_POINTERPRESSED, PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_types::{SizeF, Thickness};

const POINTER_PRESSED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERPRESSED);

fn addr(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PressCall {
    sender: usize,
    original_source: usize,
    point_x: f64,
    point_y: f64,
    pointer_id: i32,
}

thread_local! {
    static PRESS_LOG: RefCell<Vec<PressCall>> = const { RefCell::new(Vec::new()) };
    static TARGET: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

fn take_press_log() -> Vec<PressCall> {
    PRESS_LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

extern "C" fn record_press(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let pointer_args = args
        .payload::<PointerRoutedEventArgs>()
        .expect("PointerRoutedEventArgs payload");
    let point = TARGET.with(|target| {
        let target = target.borrow();
        pointer_args.get_current_point(target.as_ref()).position
    });
    let call = PressCall {
        sender: addr(sender),
        original_source: args.original_source().map(|source| addr(source)).unwrap_or(0),
        point_x: point.x,
        point_y: point.y,
        pointer_id: pointer_args.pointer().pointer_id,
    };
    PRESS_LOG.with(|log| log.borrow_mut().push(call));
}

fn set_background(element: &DependencyObject) {
    element
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(SolidColorBrush::create()),
        )
        .expect("background");
}

/// A 200x200 Grid holding a 100x100 Border at (20,20) (margin 20), laid out.
fn laid_out_border() -> (
    support::TestRoot,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let grid = Grid::create();
    let border = Border::create();
    set_background(&border);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_thickness(
        &border,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left: 20.0,
            top: 20.0,
            right: 0.0,
            bottom: 0.0,
        },
    );
    support::append_child(&grid, &border);
    root.set_content(&grid);
    root.layout().expect("layout");
    (root, grid, border)
}

fn press_at(x: f64, y: f64) -> uno_host::input_event::InputEvent<'static> {
    support::pointer_event(InputKind::PointerDown, 1, PointerDeviceKind::Mouse, x, y, 1_000_000)
        .with_flags(UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_PRIMARY | UNO_INPUT_FLAG_LEFT_BUTTON)
}

// ---- Task 1 tracer ----

#[test]
fn tracer_pointer_press_through_window_input_reaches_border_handler() {
    let (root, _grid, border) = laid_out_border();
    UIElement::add_handler(&border, POINTER_PRESSED, record_press, std::ptr::null_mut(), None, false);
    TARGET.with(|target| *target.borrow_mut() = Some(border.clone()));

    let result = window_input(&root.content_root(), &press_at(50.0, 50.0)).expect("valid event");
    assert_eq!(result, InputResult { handled: false });

    let log = take_press_log();
    assert_eq!(log.len(), 1, "the Border handler runs once");
    assert_eq!(log[0].sender, addr(&border));
    assert_eq!(log[0].original_source, addr(&border), "OriginalSource is the hit Border");
    assert_eq!((log[0].point_x, log[0].point_y), (30.0, 30.0), "element-relative position");
    assert_eq!(log[0].pointer_id, 1);

    // Outside the Border: no press handler call.
    window_input(&root.content_root(), &press_at(5.0, 5.0)).expect("valid event");
    assert!(take_press_log().is_empty(), "a press outside the Border invokes nothing");

    // A NaN coordinate is rejected at the boundary and changes nothing.
    let nan = press_at(f64::NAN, 50.0);
    assert_eq!(
        window_input(&root.content_root(), &nan),
        Err(InputError::NonFinite("x"))
    );
    assert!(take_press_log().is_empty(), "a rejected event invokes nothing");
}
