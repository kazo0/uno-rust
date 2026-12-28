//! Flyout tests (TREE-08): code-built trees driven through the public API and `window_input`
//! (D-02, D-17).
//!
//! Written from WinUI `FlyoutBase_partial.cpp` (`ShowAtImpl` :925, `ShowAtCore` :1125, `Open`
//! :1240, `HideImpl` :1193, `PerformPlacement` :1754, `CalculatePlacementPrivate` :2495) and
//! Uno `Given_Flyout.cs` first; the Task 2 behaviour tests follow the tracer.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_binding::{Binding, set_binding};
use uno_element::{
    Border, ContentControl, ContentPresenter, ControlTemplate, EventIndex, Flyout, FlyoutBase, FlyoutBaseClosingEventArgs,
    FlyoutShowOptions, FocusManager, FocusState, Grid, KeyboardAccelerator,
    KeyboardAcceleratorCollection, MenuFlyout, Panel, Popup, ProcessKeyboardAcceleratorEventArgs,
    RoutedEventArgs, StackPanel, TemplateContext, TemplateFactory, TextBlock, UIElement, UIElementCollection, VisualTreeHelper,
    is_live, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_FRAMEWORKELEMENT_SIZECHANGED, EVENT_POPUP_OPENED, EVENT_UIELEMENT_GOTFOCUS,
    EVENT_UIELEMENT_POINTERPRESSED, PROP_BORDER_BACKGROUND, PROP_BORDER_PADDING,
    PROP_CONTENTCONTROL_CONTENT, PROP_CONTENTPRESENTER_CONTENT, PROP_CONTROL_TEMPLATE,
    PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_FLOWDIRECTION,
    PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_MAXHEIGHT, PROP_FRAMEWORKELEMENT_MAXWIDTH,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_POPUP_ISOPEN, PROP_STACKPANEL_ORIENTATION, PROP_TEXTBLOCK_TEXT, PROP_UIELEMENT_CONTEXTFLYOUT,
    PROP_UIELEMENT_VISIBILITY,
    TYPE_CONTENTCONTROL, TYPE_FLYOUTPRESENTER, TYPE_FLYOUTSHOWOPTIONS, TYPE_MENUFLYOUTPRESENTER,
};
use uno_props::events::EventList;
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_styling::{ResourceDictionary, ResourceKey, Setter, SetterBaseCollection, Style};
use uno_types::{PointF, RectF, SizeF, Thickness};

const VK_ESCAPE: u32 = 27;
const VK_F1: u32 = 112;
const TS: u64 = 1_000_000;

const OPENING: u32 = 1;
const OPENED: u32 = 2;
const CLOSING: u32 = 3;
const CLOSED: u32 = 4;

thread_local! {
    static EVENT_LOG: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    static PRESSED_LOG: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    static ACCEL_LOG: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    static FLYOUT_SLOT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static TARGET_SLOT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static REENTRANT_ACTION: Cell<u32> = const { Cell::new(0) };
}

fn label(n: usize) -> *mut c_void {
    n as *mut c_void
}

fn reset_log() {
    EVENT_LOG.with(|log| log.borrow_mut().clear());
    PRESSED_LOG.with(|log| log.borrow_mut().clear());
    ACCEL_LOG.with(|log| log.borrow_mut().clear());
    FLYOUT_SLOT.with(|slot| *slot.borrow_mut() = None);
    TARGET_SLOT.with(|slot| *slot.borrow_mut() = None);
    REENTRANT_ACTION.with(|action| action.set(0));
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

// ---------------------------------------------------------------------------------------------
// Task 2 helpers
// ---------------------------------------------------------------------------------------------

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

fn pointer_move(root: &support::TestRoot, x: f64, y: f64) -> bool {
    let event = support::pointer_event(InputKind::PointerMove, 1, PointerDeviceKind::Mouse, x, y, TS);
    window_input(&root.content_root(), &event)
        .expect("valid pointer event")
        .handled
}

fn send_key(root: &support::TestRoot, key: u32, modifiers: u32) -> bool {
    let event = InputEvent::new(InputKind::KeyDown, TS)
        .with_key(key, 0x01, 1)
        .with_modifiers(modifiers);
    window_input(&root.content_root(), &event)
        .expect("valid key event")
        .handled
}

fn focused(root: &support::TestRoot) -> Option<Strong<DependencyObject>> {
    FocusManager::get_focused_element(&root.content_root().xaml_root())
}

fn focusable_at(x: f64, y: f64, width: f64, height: f64) -> Strong<DependencyObject> {
    let control = ContentControl::create();
    support::set_f64(&control, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&control, uno_meta::tables::PROP_FRAMEWORKELEMENT_HEIGHT, height);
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

fn flyout_with(content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let flyout = Flyout::create();
    Flyout::set_content(&flyout, Value::Object(content.clone())).expect("Content");
    flyout
}

fn open_popups(root: &support::TestRoot) -> Vec<Strong<DependencyObject>> {
    VisualTreeHelper::get_open_popups(&root.content_root())
}

fn presenter_of(root: &support::TestRoot) -> Strong<DependencyObject> {
    let popups = open_popups(root);
    assert_eq!(popups.len(), 1, "one open popup on the root");
    Popup::child(&popups[0]).expect("the presenter is the popup's child")
}

fn assert_root_rect(root: &support::TestRoot, expected: RectF, label: &str) {
    let presenter = presenter_of(root);
    let (x, y, width, height) = root_rect(&presenter);
    let close = |a: f32, b: f32| (a - b).abs() < 0.01;
    assert!(
        close(x, expected.x)
            && close(y, expected.y)
            && close(width, expected.width)
            && close(height, expected.height),
        "{label}: got ({x}, {y}, {width}, {height}), expected ({}, {}, {}, {})",
        expected.x,
        expected.y,
        expected.width,
        expected.height
    );
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> RectF {
    RectF {
        x,
        y,
        width,
        height,
    }
}

fn target_tree(target: &Strong<DependencyObject>) -> support::TestRoot {
    let root = window(400.0, 300.0);
    let grid = Grid::create();
    support::append_child(&grid, target);
    root.set_content(&grid);
    root.layout().expect("layout");
    root
}

extern "C" fn on_pressed(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    PRESSED_LOG.with(|log| log.borrow_mut().push(ctx as u32));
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

extern "C" fn on_closing_cancel(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if let Some(closing) = args.payload_mut::<FlyoutBaseClosingEventArgs>() {
        closing.set_cancel(true);
    }
}

extern "C" fn on_accelerator_invoked(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    ACCEL_LOG.with(|log| log.borrow_mut().push(ctx as u32));
    if let Some(invoked) = args.payload_mut::<uno_element::KeyboardAcceleratorInvokedEventArgs>() {
        invoked.set_handled(true);
    }
}

extern "C" fn on_opening_hide(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    if REENTRANT_ACTION.with(Cell::get) == 1
        && let Some(flyout) = FLYOUT_SLOT.with(|slot| slot.borrow().clone())
    {
        FlyoutBase::hide(&flyout);
    }
}

extern "C" fn on_closed_reopen(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    if REENTRANT_ACTION.with(Cell::get) == 2
        && let Some(flyout) = FLYOUT_SLOT.with(|slot| slot.borrow().clone())
        && let Some(target) = TARGET_SLOT.with(|slot| slot.borrow().clone())
    {
        let _ = FlyoutBase::show_at(&flyout, &target);
    }
}

// ---------------------------------------------------------------------------------------------
// Task 2: placement modes, show options, show modes, focus hand-off, cancel, attached flyouts
// ---------------------------------------------------------------------------------------------

#[test]
fn placement_flips_to_opposite_side_near_edge() {
    reset_log();
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    attach_events(&flyout);

    // Near the top edge: Top does not fit, the presenter flips to Bottom.
    let top_target = fixed_border(150.0, 5.0, 100.0, 30.0);
    let root = target_tree(&top_target);
    FlyoutBase::set_placement(&flyout, 0).expect("Placement Top");
    FlyoutBase::show_at(&flyout, &top_target).expect("ShowAt");
    root.layout().expect("layout");
    assert_root_rect(&root, rect(160.0, 39.0, 80.0, 40.0), "Top flips to Bottom");
    FlyoutBase::hide(&flyout);

    // Near the bottom edge: Bottom does not fit, the presenter flips to Top.
    let bottom_target = fixed_border(150.0, 270.0, 100.0, 30.0);
    let root = target_tree(&bottom_target);
    FlyoutBase::set_placement(&flyout, 1).expect("Placement Bottom");
    FlyoutBase::show_at(&flyout, &bottom_target).expect("ShowAt");
    root.layout().expect("layout");
    assert_root_rect(&root, rect(160.0, 226.0, 80.0, 40.0), "Bottom flips to Top");
}

#[test]
fn placement_modes_place_around_the_target() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let cases = [
        (0, rect(160.0, 156.0, 80.0, 40.0)),
        (1, rect(160.0, 234.0, 80.0, 40.0)),
        (2, rect(66.0, 195.0, 80.0, 40.0)),
        (3, rect(254.0, 195.0, 80.0, 40.0)),
        (5, rect(150.0, 156.0, 80.0, 40.0)),
        (6, rect(170.0, 156.0, 80.0, 40.0)),
        (7, rect(150.0, 234.0, 80.0, 40.0)),
        (8, rect(170.0, 234.0, 80.0, 40.0)),
        (9, rect(66.0, 200.0, 80.0, 40.0)),
        (10, rect(66.0, 190.0, 80.0, 40.0)),
        (11, rect(254.0, 200.0, 80.0, 40.0)),
        (12, rect(254.0, 190.0, 80.0, 40.0)),
    ];
    for (mode, expected) in cases {
        let flyout = flyout_with(&sized_border(80.0, 40.0));
        FlyoutBase::set_placement(&flyout, mode).expect("Placement");
        FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
        root.layout().expect("layout");
        assert_root_rect(&root, expected, &format!("placement mode {mode}"));
        FlyoutBase::hide(&flyout);
    }
}

#[test]
fn full_placement_fills_the_root_bounds() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    FlyoutBase::set_placement(&flyout, 4).expect("Placement Full");
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert_root_rect(&root, rect(0.0, 0.0, 400.0, 300.0), "Full fills the root");
}

#[test]
fn options_position_places_at_point_relative_to_target() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    let options = FlyoutShowOptions::create();
    FlyoutShowOptions::set_position(&options, Some(PointF { x: 10.0, y: 10.0 })).expect("Position");
    FlyoutShowOptions::set_placement(&options, 1).expect("Placement Bottom");
    FlyoutBase::show_at_with_options(&flyout, Some(&target), Some(&options)).expect("ShowAt");
    root.layout().expect("layout");
    // Point (10, 10) relative to the target at (150, 200) is root (160, 210); Bottom centres
    // the 80px presenter horizontally on the point.
    assert_root_rect(&root, rect(120.0, 210.0, 80.0, 40.0), "Position Bottom");
}

#[test]
fn show_at_with_position_after_negative_resize_does_not_panic() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    // A negative resize must be ignored: before the fix it was stored and `f32::clamp(0.0,
    // -10.0)` panicked when showing at a position.
    root.content_root().set_size(SizeF {
        width: -10.0,
        height: -10.0,
    });
    let options = FlyoutShowOptions::create();
    FlyoutShowOptions::set_position(&options, Some(PointF { x: 10.0, y: 10.0 })).expect("Position");
    FlyoutBase::show_at_with_options(&flyout, Some(&target), Some(&options))
        .expect("ShowAt succeeds after a negative resize");
    assert!(FlyoutBase::is_open(&flyout));
    assert_eq!(
        root.content_root().size(),
        SizeF {
            width: 400.0,
            height: 300.0
        },
        "the negative size was ignored"
    );
}

#[test]
fn options_placement_and_show_mode_take_precedence() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let content = focusable_at(0.0, 0.0, 80.0, 40.0);
    let flyout = flyout_with(&content);
    FlyoutBase::set_placement(&flyout, 0).expect("Placement Top");
    FlyoutBase::set_show_mode(&flyout, 2).expect("ShowMode Transient");
    let options = FlyoutShowOptions::create();
    FlyoutShowOptions::set_placement(&options, 1).expect("Placement Bottom");
    FlyoutShowOptions::set_show_mode(&options, 1).expect("ShowMode Standard");
    FlyoutBase::show_at_with_options(&flyout, Some(&target), Some(&options)).expect("ShowAt");
    root.layout().expect("layout");
    assert_root_rect(&root, rect(160.0, 234.0, 80.0, 40.0), "options Placement Bottom");
    assert!(
        focused(&root).is_some_and(|current| current.ptr_eq(&content)),
        "options ShowMode Standard moves focus into the presenter"
    );
}

#[test]
fn options_exclusion_rect_moves_presenter_out_of_the_rect() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    let options = FlyoutShowOptions::create();
    FlyoutShowOptions::set_position(&options, Some(PointF { x: 0.0, y: 0.0 })).expect("Position");
    FlyoutShowOptions::set_placement(&options, 1).expect("Placement Bottom");
    FlyoutShowOptions::set_exclusion_rect(&options, Some(rect(0.0, 0.0, 100.0, 30.0)))
        .expect("ExclusionRect");
    FlyoutBase::show_at_with_options(&flyout, Some(&target), Some(&options)).expect("ShowAt");
    root.layout().expect("layout");
    // The exclusion rect relative to the target is root (150, 200, 100, 30); the Bottom
    // placement is shifted below it.
    assert_root_rect(&root, rect(110.0, 230.0, 80.0, 40.0), "ExclusionRect shifts Bottom");
}

#[test]
fn non_finite_position_is_rejected_and_flyout_stays_closed() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    attach_events(&flyout);
    for position in [
        PointF { x: f32::NAN, y: 10.0 },
        PointF { x: 10.0, y: f32::NAN },
        PointF { x: f32::INFINITY, y: 10.0 },
        PointF { x: 10.0, y: f32::NEG_INFINITY },
    ] {
        let options = FlyoutShowOptions::create();
        FlyoutShowOptions::set_position(&options, Some(position)).expect("Position");
        let result = FlyoutBase::show_at_with_options(&flyout, Some(&target), Some(&options));
        assert_eq!(
            result,
            Err(uno_props::PropertyError::InvalidValue),
            "non-finite position {position:?} is rejected"
        );
        assert!(!FlyoutBase::is_open(&flyout));
        assert!(open_popups(&root).is_empty());
        assert!(event_log().is_empty());
    }
}

#[test]
fn standard_show_mode_focus_hand_off_and_focus_restore() {
    reset_log();
    let root = window(400.0, 300.0);
    let grid = Grid::create();
    let before = focusable_at(10.0, 10.0, 100.0, 30.0);
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    support::append_child(&grid, &before);
    support::append_child(&grid, &target);
    root.set_content(&grid);
    root.layout().expect("layout");
    assert!(uno_element::focus_manager::focus_element(
        &before,
        FocusState::Programmatic
    ));

    let content = focusable_at(0.0, 0.0, 80.0, 40.0);
    let flyout = flyout_with(&content);
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert!(
        focused(&root).is_some_and(|current| current.ptr_eq(&content)),
        "Standard mode moves focus into the presenter's first focusable element"
    );
    FlyoutBase::hide(&flyout);
    assert!(
        focused(&root).is_some_and(|current| current.ptr_eq(&before)),
        "closing restores focus to the element focused before"
    );
}

#[test]
fn transient_show_mode_keeps_focus_where_it_was() {
    reset_log();
    let root = window(400.0, 300.0);
    let grid = Grid::create();
    let before = focusable_at(10.0, 10.0, 100.0, 30.0);
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    support::append_child(&grid, &before);
    support::append_child(&grid, &target);
    root.set_content(&grid);
    root.layout().expect("layout");
    assert!(uno_element::focus_manager::focus_element(
        &before,
        FocusState::Programmatic
    ));

    let content = focusable_at(0.0, 0.0, 80.0, 40.0);
    let flyout = flyout_with(&content);
    FlyoutBase::set_show_mode(&flyout, 2).expect("ShowMode Transient");
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert!(FlyoutBase::is_open(&flyout));
    assert!(
        focused(&root).is_some_and(|current| current.ptr_eq(&before)),
        "Transient mode leaves focus where it was"
    );
}

#[test]
fn transient_with_dismiss_on_pointer_move_away_closes_beyond_distance() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    attach_events(&flyout);
    FlyoutBase::set_show_mode(&flyout, 3).expect("TransientWithDismissOnPointerMoveAway");
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert!(FlyoutBase::is_open(&flyout));

    // Inside the presenter (160..240, 156..196): stays open.
    pointer_move(&root, 170.0, 170.0);
    assert!(FlyoutBase::is_open(&flyout), "a pointer over the presenter keeps it open");

    // More than 80px away from the presenter bounds: closes.
    pointer_move(&root, 10.0, 10.0);
    assert!(!FlyoutBase::is_open(&flyout), "a pointer 80px away closes the flyout");
    assert_eq!(event_log(), vec![OPENING, OPENED, CLOSING, CLOSED]);
}

#[test]
fn transient_flyout_in_other_root_is_not_dismissed_by_pointer_move() {
    reset_log();
    let target_a = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root_a = target_tree(&target_a);

    // Root B is a second content root on the same thread dispatcher.
    let target_b = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root_b = Rc::new(uno_element::ContentRoot::new());
    root_b.set_size(SizeF { width: 400.0, height: 300.0 });
    root_b.set_rasterization_scale(1.0);
    let grid_b = Grid::create();
    support::append_child(&grid_b, &target_b);
    root_b.set_root_visual(Some(grid_b)).expect("set root visual");
    uno_element::update_layout(&root_b).expect("layout B");

    let flyout = flyout_with(&sized_border(80.0, 40.0));
    FlyoutBase::set_show_mode(&flyout, 3).expect("TransientWithDismissOnPointerMoveAway");
    FlyoutBase::show_at(&flyout, &target_b).expect("ShowAt");
    uno_element::update_layout(&root_b).expect("layout");
    assert!(FlyoutBase::is_open(&flyout));

    // A pointer move on root A far from B's presenter leaves B's flyout open.
    pointer_move(&root_a, 10.0, 10.0);
    assert!(
        FlyoutBase::is_open(&flyout),
        "a pointer move on root A does not dismiss root B's flyout"
    );

    // A pointer move on root B beyond 80 px closes it.
    let event =
        support::pointer_event(InputKind::PointerMove, 1, PointerDeviceKind::Mouse, 10.0, 10.0, 0);
    window_input(&root_b, &event).expect("valid pointer event");
    assert!(
        !FlyoutBase::is_open(&flyout),
        "a pointer move on root B beyond 80 px closes its flyout"
    );
}

#[test]
fn closing_handler_cancel_keeps_flyout_open() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    attach_events(&flyout);
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");

    let token = FlyoutBase::add_closing_handler(&flyout, on_closing_cancel, std::ptr::null_mut(), None);
    FlyoutBase::hide(&flyout);
    assert!(FlyoutBase::is_open(&flyout), "a cancelled hide leaves the flyout open");
    assert_eq!(event_log(), vec![OPENING, OPENED, CLOSING]);

    // An outside press also raises Closing and is cancelled.
    let handled = pointer_down(&root, 350.0, 50.0);
    assert!(!handled);
    assert!(FlyoutBase::is_open(&flyout), "a cancelled light dismiss leaves it open");

    // Without the cancel handler a later hide closes it.
    assert!(FlyoutBase::remove_handler(&flyout, token));
    FlyoutBase::hide(&flyout);
    assert!(!FlyoutBase::is_open(&flyout));
    assert_eq!(
        event_log(),
        vec![OPENING, OPENED, CLOSING, CLOSING, CLOSING, CLOSED]
    );
}

#[test]
fn outside_press_and_escape_dismiss_standard_flyout() {
    reset_log();
    let root = window(400.0, 300.0);
    let grid = Grid::create();
    let before = focusable_at(10.0, 10.0, 100.0, 30.0);
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    support::append_child(&grid, &before);
    support::append_child(&grid, &target);
    root.set_content(&grid);
    root.layout().expect("layout");
    assert!(uno_element::focus_manager::focus_element(
        &before,
        FocusState::Programmatic
    ));

    let content = focusable_at(0.0, 0.0, 80.0, 40.0);
    let flyout = flyout_with(&content);
    attach_events(&flyout);
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert!(pointer_down(&root, 350.0, 50.0), "the outside press is handled by the dismiss layer");
    assert!(!FlyoutBase::is_open(&flyout));
    assert_eq!(event_log(), vec![OPENING, OPENED, CLOSING, CLOSED]);
    assert!(focused(&root).is_some_and(|current| current.ptr_eq(&before)));

    reset_log();
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert!(send_key(&root, VK_ESCAPE, 0), "Escape is handled");
    assert!(!FlyoutBase::is_open(&flyout));
    assert_eq!(event_log(), vec![OPENING, OPENED, CLOSING, CLOSED]);
}

#[test]
fn show_at_while_open_on_another_target_closes_and_reopens() {
    reset_log();
    let root = window(400.0, 300.0);
    let grid = Grid::create();
    let first = fixed_border(150.0, 200.0, 100.0, 30.0);
    let second = fixed_border(20.0, 20.0, 80.0, 20.0);
    support::append_child(&grid, &first);
    support::append_child(&grid, &second);
    root.set_content(&grid);
    root.layout().expect("layout");

    let flyout = flyout_with(&sized_border(80.0, 40.0));
    attach_events(&flyout);
    FlyoutBase::show_at(&flyout, &first).expect("ShowAt first");
    root.layout().expect("layout");
    assert_root_rect(&root, rect(160.0, 156.0, 80.0, 40.0), "first target");

    FlyoutBase::show_at(&flyout, &second).expect("ShowAt second");
    root.layout().expect("layout");
    assert_root_rect(&root, rect(20.0, 44.0, 80.0, 40.0), "second target");
    assert_eq!(
        event_log(),
        vec![OPENING, OPENED, CLOSING, CLOSED, OPENING, OPENED]
    );

    // Showing on the same target while open is ignored.
    FlyoutBase::show_at(&flyout, &second).expect("ShowAt same target");
    assert_eq!(event_log().len(), 6);
}

#[test]
fn show_at_with_target_not_in_live_tree_does_not_open_and_removed_target_closes() {
    reset_log();
    let detached = sized_border(80.0, 40.0);
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    attach_events(&flyout);
    FlyoutBase::show_at(&flyout, &detached).expect("ShowAt detached");
    assert!(!FlyoutBase::is_open(&flyout));
    assert!(event_log().is_empty());

    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt live");
    root.layout().expect("layout");
    assert!(FlyoutBase::is_open(&flyout));
    let grid = root.content_root().root_visual().expect("root visual");
    let children = Panel::children(&grid).expect("children");
    assert!(UIElementCollection::remove(&children, &Value::Object(target.clone())));
    assert!(!FlyoutBase::is_open(&flyout), "removing the target closes the flyout");
    assert_eq!(event_log(), vec![OPENING, OPENED, CLOSING, CLOSED]);
}

#[test]
fn removing_descendant_of_placement_target_keeps_flyout_open() {
    reset_log();
    let root = window(400.0, 300.0);
    let outer = Grid::create();
    let middle = Grid::create();
    let target = Grid::create();
    support::set_f64(&target, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&target, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    let child = sized_border(20.0, 10.0);
    support::append_child(&target, &child);
    support::append_child(&middle, &target);
    support::append_child(&outer, &middle);
    root.set_content(&outer);
    root.layout().expect("layout");

    let flyout = flyout_with(&sized_border(80.0, 40.0));
    attach_events(&flyout);
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert!(FlyoutBase::is_open(&flyout));

    // Removing a descendant of the placement target leaves the flyout open: only the target
    // itself or an ancestor of it leaving hides the flyout (WinUI `Unloaded` on the target).
    let target_children = Panel::children(&target).expect("children");
    assert!(UIElementCollection::remove(
        &target_children,
        &Value::Object(child.clone())
    ));
    assert!(
        FlyoutBase::is_open(&flyout),
        "removing a descendant of the placement target leaves the flyout open"
    );
    assert_eq!(event_log(), vec![OPENING, OPENED]);

    // Removing an ancestor of the placement target takes the target out of the live tree too.
    let outer_children = Panel::children(&outer).expect("children");
    assert!(UIElementCollection::remove(
        &outer_children,
        &Value::Object(middle.clone())
    ));
    assert!(
        !FlyoutBase::is_open(&flyout),
        "removing an ancestor of the placement target closes the flyout"
    );
    assert_eq!(event_log(), vec![OPENING, OPENED, CLOSING, CLOSED]);
}

#[test]
fn hide_inside_opening_and_show_at_inside_closed_are_reentrant() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    attach_events(&flyout);
    FLYOUT_SLOT.with(|slot| *slot.borrow_mut() = Some(flyout.clone()));
    TARGET_SLOT.with(|slot| *slot.borrow_mut() = Some(target.clone()));

    // Hide inside Opening cancels the open: Closing raised, no Opened, no popup.
    REENTRANT_ACTION.with(|action| action.set(1));
    FlyoutBase::add_opening_handler(&flyout, on_opening_hide, std::ptr::null_mut(), None);
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    assert!(!FlyoutBase::is_open(&flyout));
    assert!(open_popups(&root).is_empty());
    assert_eq!(event_log(), vec![OPENING, CLOSING]);

    // ShowAt inside Closed reopens the flyout.
    reset_log();
    FLYOUT_SLOT.with(|slot| *slot.borrow_mut() = Some(flyout.clone()));
    TARGET_SLOT.with(|slot| *slot.borrow_mut() = Some(target.clone()));
    REENTRANT_ACTION.with(|action| action.set(2));
    FlyoutBase::add_closed_handler(&flyout, on_closed_reopen, std::ptr::null_mut(), None);
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    FlyoutBase::hide(&flyout);
    assert!(FlyoutBase::is_open(&flyout), "ShowAt inside Closed leaves the flyout open");
    assert_eq!(
        event_log(),
        vec![OPENING, OPENED, CLOSING, CLOSED, OPENING, OPENED]
    );
    FlyoutBase::hide(&flyout);
}

#[test]
fn attached_flyout_opens_on_element_and_missing_is_noop() {
    reset_log();
    let root = window(400.0, 300.0);
    let grid = Grid::create();
    let owner = fixed_border(150.0, 200.0, 100.0, 30.0);
    let other = fixed_border(10.0, 10.0, 40.0, 20.0);
    support::append_child(&grid, &owner);
    support::append_child(&grid, &other);
    root.set_content(&grid);
    root.layout().expect("layout");

    let flyout = flyout_with(&sized_border(80.0, 40.0));
    attach_events(&flyout);
    FlyoutBase::set_attached_flyout(&owner, Some(&flyout)).expect("SetAttachedFlyout");
    assert!(FlyoutBase::get_attached_flyout(&owner).is_some_and(|current| current.ptr_eq(&flyout)));

    FlyoutBase::show_attached_flyout(&owner);
    root.layout().expect("layout");
    assert!(FlyoutBase::is_open(&flyout));
    assert_root_rect(&root, rect(160.0, 156.0, 80.0, 40.0), "attached flyout placement");
    FlyoutBase::hide(&flyout);

    // An element with no attached flyout is a no-op.
    reset_log();
    FlyoutBase::show_attached_flyout(&other);
    assert!(event_log().is_empty());
    assert!(open_popups(&root).is_empty());
}

#[test]
fn overlay_input_pass_through_element_receives_press() {
    reset_log();
    let root = window(400.0, 300.0);
    let grid = Grid::create();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let pass_through = fixed_border(10.0, 10.0, 50.0, 50.0);
    pass_through
        .set_value(
            uno_meta::metadata_api::PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(SolidColorBrush::create()),
        )
        .expect("background");
    attach_pressed(&pass_through, 7);
    support::append_child(&grid, &target);
    support::append_child(&grid, &pass_through);
    root.set_content(&grid);
    root.layout().expect("layout");

    let flyout = flyout_with(&sized_border(80.0, 40.0));
    attach_events(&flyout);
    FlyoutBase::set_overlay_input_pass_through_element(&flyout, Some(&pass_through))
        .expect("OverlayInputPassThroughElement");
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");

    // A press on the pass-through element reaches it and closes the flyout.
    pointer_down(&root, 20.0, 20.0);
    pointer_up(&root, 20.0, 20.0);
    assert_eq!(PRESSED_LOG.with(|log| log.borrow().clone()), vec![7]);
    assert!(!FlyoutBase::is_open(&flyout));

    // A press elsewhere is consumed by the dismiss layer and never reaches content.
    reset_log();
    attach_pressed(&pass_through, 7);
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert!(pointer_down(&root, 350.0, 50.0));
    assert!(PRESSED_LOG.with(|log| log.borrow().is_empty()));
    assert!(!FlyoutBase::is_open(&flyout));
}

#[test]
fn owned_pass_through_element_is_cleared_when_reshown_in_standard_mode() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let root_visual = root.content_root().root_visual().expect("root visual");
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    FlyoutBase::set_show_mode(&flyout, 2).expect("ShowMode Transient");
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert!(
        FlyoutBase::overlay_input_pass_through_element(&flyout)
            .is_some_and(|element| element.ptr_eq(&root_visual)),
        "a Transient show owns the root visual as its pass-through element"
    );

    FlyoutBase::hide(&flyout);
    FlyoutBase::set_show_mode(&flyout, 1).expect("ShowMode Standard");
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert!(
        FlyoutBase::overlay_input_pass_through_element(&flyout).is_none(),
        "a later Standard show clears the owned pass-through element"
    );
    FlyoutBase::hide(&flyout);
}

#[test]
fn transient_pass_through_element_uses_target_root_in_multi_window() {
    reset_log();
    // Root A is registered first; root B is registered after it, so the most-recent-root
    // fallback resolves to B while the flyout's placement target is in A.
    let target_a = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root_a = target_tree(&target_a);
    let root_a_visual = root_a.content_root().root_visual().expect("root A visual");

    let target_b = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root_b = Rc::new(uno_element::ContentRoot::new());
    root_b.set_size(SizeF {
        width: 400.0,
        height: 300.0,
    });
    root_b.set_rasterization_scale(1.0);
    let grid_b = Grid::create();
    support::append_child(&grid_b, &target_b);
    root_b.set_root_visual(Some(grid_b)).expect("set root visual");
    uno_element::update_layout(&root_b).expect("layout B");
    let root_b_visual = root_b.root_visual().expect("root B visual");

    let flyout = flyout_with(&sized_border(80.0, 40.0));
    FlyoutBase::set_show_mode(&flyout, 2).expect("ShowMode Transient");
    FlyoutBase::show_at(&flyout, &target_a).expect("ShowAt A");
    root_a.layout().expect("layout A");
    assert_eq!(open_popups(&root_a).len(), 1, "the popup opens in root A");
    assert!(VisualTreeHelper::get_open_popups(&root_b).is_empty(), "no popup opens in root B");
    assert!(
        FlyoutBase::overlay_input_pass_through_element(&flyout)
            .is_some_and(|element| element.ptr_eq(&root_a_visual)),
        "the owned pass-through element is root A's root visual"
    );

    FlyoutBase::hide(&flyout);
    FlyoutBase::show_at(&flyout, &target_b).expect("ShowAt B");
    uno_element::update_layout(&root_b).expect("layout B");
    assert!(open_popups(&root_a).is_empty(), "the popup left root A");
    assert_eq!(VisualTreeHelper::get_open_popups(&root_b).len(), 1, "the popup opens in root B");
    assert!(
        FlyoutBase::overlay_input_pass_through_element(&flyout)
            .is_some_and(|element| element.ptr_eq(&root_a_visual)),
        "WinUI sets the owned pass-through element only when it is null, so it stays A's"
    );
    assert!(
        !FlyoutBase::overlay_input_pass_through_element(&flyout)
            .is_some_and(|element| element.ptr_eq(&root_b_visual)),
        "the pass-through element is not replaced with root B's root visual"
    );
    FlyoutBase::hide(&flyout);
}

#[test]
fn user_set_pass_through_element_is_kept_in_transient_show() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let custom = sized_border(50.0, 50.0);
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    FlyoutBase::set_overlay_input_pass_through_element(&flyout, Some(&custom))
        .expect("OverlayInputPassThroughElement");
    FlyoutBase::set_show_mode(&flyout, 2).expect("ShowMode Transient");
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert!(
        FlyoutBase::overlay_input_pass_through_element(&flyout)
            .is_some_and(|element| element.ptr_eq(&custom)),
        "a user-set pass-through element is not replaced by a Transient show"
    );
    FlyoutBase::hide(&flyout);
}

#[test]
fn should_constrain_to_root_bounds_false_is_accepted_and_placement_unchanged() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");
    let default_rect = rect(160.0, 156.0, 80.0, 40.0);
    assert_root_rect(&root, default_rect, "default placement");
    FlyoutBase::hide(&flyout);

    FlyoutBase::set_should_constrain_to_root_bounds(&flyout, false).expect("ShouldConstrain");
    assert!(!FlyoutBase::should_constrain_to_root_bounds(&flyout));
    assert!(FlyoutBase::is_constrained_to_root_bounds(&flyout));
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert_root_rect(&root, default_rect, "placement with ShouldConstrainToRootBounds=false");
}

#[test]
fn presenter_larger_than_root_is_resized_and_clamped_inside() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(80.0, 500.0));
    FlyoutBase::set_placement(&flyout, 0).expect("Placement Top");
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert_root_rect(&root, rect(160.0, 0.0, 80.0, 200.0), "presenter shrinks inside the root");
}

#[test]
fn try_invoke_keyboard_accelerator_searches_presenter_subtree() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let panel = StackPanel::create();
    let content = focusable_at(0.0, 0.0, 80.0, 40.0);
    support::append_child(&panel, &content);
    let accelerator = KeyboardAccelerator::create();
    KeyboardAccelerator::set_key(&accelerator, VK_F1).expect("key");
    KeyboardAccelerator::set_modifiers(&accelerator, 0).expect("modifiers");
    let collection = UIElement::keyboard_accelerators(&content);
    KeyboardAcceleratorCollection::add(&collection, &accelerator).expect("add");
    KeyboardAccelerator::add_invoked_handler(
        &accelerator,
        on_accelerator_invoked,
        label(3),
        None,
    );

    let flyout = flyout_with(&panel);
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");
    let mut args = ProcessKeyboardAcceleratorEventArgs::new(VK_F1, 0);
    FlyoutBase::try_invoke_keyboard_accelerator(&flyout, &mut args);
    assert!(args.handled(), "the presenter subtree accelerator is invoked");
    assert_eq!(ACCEL_LOG.with(|log| log.borrow().clone()), vec![3]);
}

// ---------------------------------------------------------------------------------------------
// MenuFlyout (TREE-08, D-09): open/close/placement members and the code-built presenter.
// ---------------------------------------------------------------------------------------------

thread_local! {
    static CLOSING_CALLED: Cell<bool> = const { Cell::new(false) };
    static FLYOUT1_SLOT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static FLYOUT2_SLOT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static NESTED_LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// A `MenuFlyout` whose code-built presenter is given a fixed size through
/// `MenuFlyoutPresenterStyle` (the D-09 presenter has no menu items to size it).
fn menu_flyout_with_presenter_size(width: f64, height: f64) -> Strong<DependencyObject> {
    let menu = MenuFlyout::create();
    let style = Style::create_for_target(TypeIndex(TYPE_MENUFLYOUTPRESENTER));
    let setters = Style::setters(&style);
    for (property, value) in [
        (PROP_FRAMEWORKELEMENT_WIDTH, width),
        (PROP_FRAMEWORKELEMENT_HEIGHT, height),
    ] {
        let setter = Setter::create_with(PropertyIndex(property), Value::F64(value));
        SetterBaseCollection::add(&setters, &setter).expect("add setter");
    }
    MenuFlyout::set_menu_flyout_presenter_style(&menu, Value::Object(style)).expect("style");
    menu
}

#[test]
fn menu_flyout_show_at_point_places_presenter_corner_at_point() {
    reset_log();
    // The target sits at the root origin so a point in its coordinates is a root point.
    let target = fixed_border(0.0, 0.0, 100.0, 30.0);
    let root = target_tree(&target);
    let menu = menu_flyout_with_presenter_size(80.0, 40.0);
    attach_events(&menu);

    MenuFlyout::show_at_point(&menu, &target, PointF { x: 200.0, y: 150.0 }).expect("ShowAt");
    root.layout().expect("layout");
    assert_eq!(event_log(), vec![OPENING, OPENED]);
    assert!(FlyoutBase::is_open(&menu));
    assert!(FlyoutBase::target(&menu).is_some_and(|current| current.ptr_eq(&target)));
    // MenuFlyout ignores Placement at a point: the presenter's top-left corner is the point.
    assert_root_rect(&root, rect(200.0, 150.0, 80.0, 40.0), "menu corner at the point");

    FlyoutBase::hide(&menu);
    assert_eq!(event_log(), vec![OPENING, OPENED, CLOSING, CLOSED]);
    assert!(!FlyoutBase::is_open(&menu));
    assert!(open_popups(&root).is_empty());
}

#[test]
fn menu_flyout_near_corner_stays_inside_root_and_outside_press_closes() {
    reset_log();
    let target = fixed_border(0.0, 0.0, 100.0, 30.0);
    let root = target_tree(&target);
    let menu = menu_flyout_with_presenter_size(80.0, 40.0);
    attach_events(&menu);

    MenuFlyout::show_at_point(&menu, &target, PointF { x: 390.0, y: 290.0 }).expect("ShowAt");
    root.layout().expect("layout");
    let presenter = presenter_of(&root);
    let (x, y, width, height) = root_rect(&presenter);
    assert!(
        x >= 0.0 && y >= 0.0 && x + width <= 400.0 && y + height <= 300.0,
        "the menu presenter ({x}, {y}, {width}, {height}) stays inside the root"
    );
    assert_eq!(event_log(), vec![OPENING, OPENED]);

    let handled = pointer_down(&root, 10.0, 10.0);
    assert!(handled, "the outside press is handled by the dismiss layer");
    assert!(!FlyoutBase::is_open(&menu));
    assert_eq!(event_log(), vec![OPENING, OPENED, CLOSING, CLOSED]);
}

#[test]
fn menu_flyout_show_at_point_rejects_non_finite_point() {
    reset_log();
    let target = fixed_border(0.0, 0.0, 100.0, 30.0);
    let root = target_tree(&target);
    let menu = menu_flyout_with_presenter_size(80.0, 40.0);
    attach_events(&menu);
    for point in [
        PointF { x: f32::NAN, y: 10.0 },
        PointF { x: 10.0, y: f32::INFINITY },
    ] {
        let result = MenuFlyout::show_at_point(&menu, &target, point);
        assert_eq!(result, Err(uno_props::PropertyError::InvalidValue));
        assert!(!FlyoutBase::is_open(&menu));
        assert!(open_popups(&root).is_empty());
        assert!(event_log().is_empty());
    }
}

// ---------------------------------------------------------------------------------------------
// Ported Uno flyout tests: Given_Flyout.cs, Given_FlowDirection.cs, Given_Popup.cs,
// Given_ElementTheme.cs (code-built trees, D-17).
// ---------------------------------------------------------------------------------------------

fn simple_flyout() -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let content = sized_border(64.0, 64.0);
    let flyout = flyout_with(&content);
    (flyout, content)
}

#[derive(Clone, Copy)]
enum HPos {
    BeyondLeft,
    LeftFlush,
    Center,
    RightFlush,
    BeyondRight,
}

#[derive(Clone, Copy)]
enum VPos {
    BeyondTop,
    TopFlush,
    Center,
    BottomFlush,
    BeyondBottom,
}

fn close_enough(a: f32, b: f32, delta: f32) -> bool {
    (a - b).abs() <= delta
}

/// Uno `Given_Flyout.VerifyRelativeContentPosition` against the target's bounds.
fn assert_relative_to_target(
    h: HPos,
    v: VPos,
    content: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    min_offset: f32,
    label: &str,
) {
    let (cx, cy, cw, ch) = root_rect(content);
    let (tx, ty, tw, th) = root_rect(target);
    let ccx = cx + cw / 2.0;
    let ccy = cy + ch / 2.0;
    let tcx = tx + tw / 2.0;
    let tcy = ty + th / 2.0;
    assert!(
        tcx > min_offset && tcy > min_offset,
        "{label}: target centre ({tcx}, {tcy}) is past {min_offset}"
    );
    match h {
        HPos::BeyondLeft => assert!(
            cx + cw <= tx + 0.01,
            "{label}: content right {} <= target left {tx}",
            cx + cw
        ),
        HPos::LeftFlush => assert!(
            close_enough(cx, tx, 2.0),
            "{label}: left flush {cx} vs {tx}"
        ),
        HPos::Center => assert!(
            close_enough(ccx, tcx, 2.0),
            "{label}: centre {ccx} vs {tcx}"
        ),
        HPos::RightFlush => assert!(
            close_enough(cx + cw, tx + tw, 2.0),
            "{label}: right flush {} vs {}",
            cx + cw,
            tx + tw
        ),
        HPos::BeyondRight => assert!(
            cx >= tx + tw - 0.01,
            "{label}: content left {cx} >= target right {}",
            tx + tw
        ),
    }
    match v {
        VPos::BeyondTop => assert!(
            cy + ch <= ty + 0.01,
            "{label}: content bottom {} <= target top {ty}",
            cy + ch
        ),
        VPos::TopFlush => assert!(
            close_enough(cy, ty, 3.0),
            "{label}: top flush {cy} vs {ty}"
        ),
        VPos::Center => assert!(
            close_enough(ccy, tcy, 2.0),
            "{label}: centre {ccy} vs {tcy}"
        ),
        VPos::BottomFlush => assert!(
            close_enough(cy + ch, ty + th, 3.0),
            "{label}: bottom flush {} vs {}",
            cy + ch,
            ty + th
        ),
        VPos::BeyondBottom => assert!(
            cy >= ty + th - 0.01,
            "{label}: content top {cy} >= target bottom {}",
            ty + th
        ),
    }
}

/// Uno `Given_Flyout.VerifyRelativeContentPosition` against a show-options position.
fn assert_relative_to_point(
    h: HPos,
    v: VPos,
    content: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    point: PointF,
    min_offset: f32,
    label: &str,
) {
    let (cx, cy, cw, ch) = root_rect(content);
    let (tx, ty, tw, th) = root_rect(target);
    let ax = tx + point.x;
    let ay = ty + point.y;
    let ccx = cx + cw / 2.0;
    let ccy = cy + ch / 2.0;
    assert!(
        tx + tw / 2.0 > min_offset && ty + th / 2.0 > min_offset,
        "{label}: target centre is past {min_offset}"
    );
    match h {
        HPos::BeyondLeft => assert!(
            ax >= cx + cw - 0.01,
            "{label}: anchor {ax} >= content right {}",
            cx + cw
        ),
        HPos::LeftFlush => assert!(
            close_enough(ax, cx, 2.0),
            "{label}: left flush {cx} vs anchor {ax}"
        ),
        HPos::Center => assert!(
            close_enough(ax, ccx, 2.0),
            "{label}: centre {ccx} vs anchor {ax}"
        ),
        HPos::RightFlush => assert!(
            close_enough(ax, cx + cw, 2.0),
            "{label}: right flush {} vs anchor {ax}",
            cx + cw
        ),
        HPos::BeyondRight => assert!(
            ax <= cx + 0.01,
            "{label}: anchor {ax} <= content left {cx}"
        ),
    }
    match v {
        VPos::BeyondTop => assert!(
            ay >= cy + ch - 0.01,
            "{label}: anchor {ay} >= content bottom {}",
            cy + ch
        ),
        VPos::TopFlush => assert!(
            close_enough(ay, cy, 2.0),
            "{label}: top flush {cy} vs anchor {ay}"
        ),
        VPos::Center => assert!(
            close_enough(ay, ccy, 2.0),
            "{label}: centre {ccy} vs anchor {ay}"
        ),
        VPos::BottomFlush => assert!(
            close_enough(ay, cy + ch, 2.0),
            "{label}: bottom flush {} vs anchor {ay}",
            cy + ch
        ),
        VPos::BeyondBottom => assert!(
            ay <= cy + 0.01,
            "{label}: anchor {ay} <= content top {cy}"
        ),
    }
}

const PLACEMENT_CASES: [(i64, HPos, VPos); 12] = [
    (0, HPos::Center, VPos::BeyondTop),
    (1, HPos::Center, VPos::BeyondBottom),
    (2, HPos::BeyondLeft, VPos::Center),
    (3, HPos::BeyondRight, VPos::Center),
    (5, HPos::LeftFlush, VPos::BeyondTop),
    (6, HPos::RightFlush, VPos::BeyondTop),
    (7, HPos::LeftFlush, VPos::BeyondBottom),
    (8, HPos::RightFlush, VPos::BeyondBottom),
    (9, HPos::BeyondLeft, VPos::TopFlush),
    (10, HPos::BeyondLeft, VPos::BottomFlush),
    (11, HPos::BeyondRight, VPos::TopFlush),
    (12, HPos::BeyondRight, VPos::BottomFlush),
];

#[test]
fn when_default_show_mode() {
    let flyout = Flyout::create();
    assert_eq!(
        FlyoutBase::show_mode(&flyout),
        1,
        "Flyout.ShowMode defaults to Standard"
    );
    let menu = MenuFlyout::create();
    assert_eq!(
        FlyoutBase::show_mode(&menu),
        1,
        "MenuFlyout.ShowMode defaults to Standard"
    );
}

#[test]
fn when_unloaded_before_shown() {
    reset_log();
    let root = window(400.0, 300.0);
    let host = focusable_at(20.0, 20.0, 100.0, 30.0);
    let grid = Grid::create();
    support::append_child(&grid, &host);
    root.set_content(&grid);
    root.layout().expect("layout");
    let flyout = flyout_with(&sized_border(50.0, 30.0));
    FlyoutBase::set_attached_flyout(&host, Some(&flyout)).expect("SetAttachedFlyout");

    root.set_content(&Grid::create());
    root.layout().expect("layout");
    assert!(!FlyoutBase::is_open(&flyout));
    assert!(open_popups(&root).is_empty());
}

#[test]
fn when_attached_to_border_check_placement() {
    reset_log();
    let (flyout, content) = simple_flyout();
    let target = fixed_border(105.0, 105.0, 88.0, 23.0);
    let root = target_tree(&target);
    FlyoutBase::set_attached_flyout(&target, Some(&flyout)).expect("SetAttachedFlyout");
    FlyoutBase::show_attached_flyout(&target);
    root.layout().expect("layout");

    let (tx, _ty, tw, _th) = root_rect(&target);
    let (cx, _cy, cw, _ch) = root_rect(&content);
    assert!(tx + tw / 2.0 > 105.0, "the target sits right of its margin");
    assert!(
        close_enough(cx + cw / 2.0, tx + tw / 2.0, 2.0),
        "the content is centred on the target"
    );
    FlyoutBase::hide(&flyout);
}

#[test]
fn when_attached_to_text_block_check_placement() {
    reset_log();
    let (flyout, content) = simple_flyout();
    let target = TextBlock::create();
    target
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_TEXT),
            Value::Str("Tweetle beetle battle".into()),
        )
        .expect("Text");
    support::set_f64(&target, PROP_FRAMEWORKELEMENT_WIDTH, 88.0);
    support::set_f64(&target, PROP_FRAMEWORKELEMENT_HEIGHT, 23.0);
    support::set_enum(&target, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&target, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_thickness(
        &target,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left: 105.0,
            top: 105.0,
            right: 0.0,
            bottom: 0.0,
        },
    );
    let root = target_tree(&target);
    FlyoutBase::set_attached_flyout(&target, Some(&flyout)).expect("SetAttachedFlyout");
    FlyoutBase::show_attached_flyout(&target);
    root.layout().expect("layout");

    let (tx, _ty, tw, _th) = root_rect(&target);
    let (cx, _cy, cw, _ch) = root_rect(&content);
    assert!(tx + tw / 2.0 > 105.0, "the target sits right of its margin");
    assert!(
        close_enough(cx + cw / 2.0, tx + tw / 2.0, 2.0),
        "the content is centred on the TextBlock target"
    );
    FlyoutBase::hide(&flyout);
}

#[test]
fn check_placement_all() {
    reset_log();
    let target = fixed_border(97.0, 97.0, 88.0, 23.0);
    let root = target_tree(&target);
    for (mode, h, v) in PLACEMENT_CASES {
        let (flyout, content) = simple_flyout();
        FlyoutBase::set_placement(&flyout, mode).expect("Placement");
        FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
        root.layout().expect("layout");
        assert_relative_to_target(h, v, &content, &target, 97.0, &format!("placement {mode}"));
        FlyoutBase::hide(&flyout);
    }
}

#[test]
fn check_placement_all_with_position() {
    reset_log();
    let target = fixed_border(97.0, 97.0, 88.0, 23.0);
    let root = target_tree(&target);
    let point = PointF { x: 50.0, y: 50.0 };
    for (mode, h, v) in PLACEMENT_CASES {
        let (flyout, content) = simple_flyout();
        let options = FlyoutShowOptions::create();
        FlyoutShowOptions::set_position(&options, Some(point)).expect("Position");
        FlyoutShowOptions::set_placement(&options, mode).expect("Placement");
        FlyoutBase::show_at_with_options(&flyout, Some(&target), Some(&options)).expect("ShowAt");
        root.layout().expect("layout");
        assert_relative_to_point(
            h,
            v,
            &content,
            &target,
            point,
            97.0,
            &format!("placement {mode} at a point"),
        );
        FlyoutBase::hide(&flyout);
    }
}

#[test]
fn check_placement_all_menu_flyout() {
    reset_log();
    let target = fixed_border(97.0, 97.0, 88.0, 23.0);
    let root = target_tree(&target);
    for (mode, h, v) in PLACEMENT_CASES {
        let menu = menu_flyout_with_presenter_size(64.0, 64.0);
        FlyoutBase::set_placement(&menu, mode).expect("Placement");
        FlyoutBase::show_at(&menu, &target).expect("ShowAt");
        root.layout().expect("layout");
        let presenter = presenter_of(&root);
        assert_relative_to_target(
            h,
            v,
            &presenter,
            &target,
            97.0,
            &format!("menu placement {mode}"),
        );
        FlyoutBase::hide(&menu);
    }
}

#[test]
fn when_flyout_content_takes_focus() {
    reset_log();
    let root = window(400.0, 300.0);
    let grid = Grid::create();
    let host = focusable_at(20.0, 20.0, 100.0, 30.0);
    support::append_child(&grid, &host);
    root.set_content(&grid);
    root.layout().expect("layout");
    assert!(uno_element::focus_manager::focus_element(
        &host,
        FocusState::Pointer
    ));
    assert!(focused(&root).is_some_and(|current| current.ptr_eq(&host)));

    let content = focusable_at(0.0, 0.0, 80.0, 40.0);
    let flyout = flyout_with(&content);
    FlyoutBase::set_attached_flyout(&host, Some(&flyout)).expect("SetAttachedFlyout");
    FlyoutBase::show_attached_flyout(&host);
    root.layout().expect("layout");

    let popup = open_popups(&root)[0].clone();
    assert!(
        matches!(
            popup.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)),
            Value::Enum(0)
        ),
        "the popup is visible while open"
    );
    assert!(
        focused(&root).is_some_and(|current| current.ptr_eq(&content)),
        "focus moves into the flyout content"
    );
    assert!(uno_element::focus_manager::focus_element(
        &content,
        FocusState::Pointer
    ));
    assert!(focused(&root).is_some_and(|current| current.ptr_eq(&content)));

    FlyoutBase::hide(&flyout);
    assert!(
        matches!(
            popup.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)),
            Value::Enum(0)
        ),
        "popup visibility stays visible after closing"
    );
    assert!(
        focused(&root).is_some_and(|current| current.ptr_eq(&host)),
        "focus returns to the owner"
    );
}

#[test]
fn when_flyout_has_focusable_child() {
    reset_log();
    let root = window(400.0, 300.0);
    let grid = Grid::create();
    let host = focusable_at(20.0, 20.0, 100.0, 30.0);
    support::append_child(&grid, &host);
    root.set_content(&grid);
    root.layout().expect("layout");
    assert!(uno_element::focus_manager::focus_element(
        &host,
        FocusState::Pointer
    ));

    let content = focusable_at(0.0, 0.0, 80.0, 40.0);
    let flyout = flyout_with(&content);
    FlyoutBase::set_attached_flyout(&host, Some(&flyout)).expect("SetAttachedFlyout");
    FlyoutBase::show_attached_flyout(&host);
    root.layout().expect("layout");
    assert!(
        focused(&root).is_some_and(|current| current.ptr_eq(&content)),
        "the flyout's first focusable child takes focus"
    );
    FlyoutBase::hide(&flyout);
}

extern "C" fn on_closing_set_flag(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    CLOSING_CALLED.with(|called| called.set(true));
}

#[test]
fn when_hide_always_closing() {
    CLOSING_CALLED.with(|called| called.set(false));
    let flyout = Flyout::create();
    FlyoutBase::add_closing_handler(&flyout, on_closing_set_flag, std::ptr::null_mut(), None);
    FlyoutBase::hide(&flyout);
    assert!(
        CLOSING_CALLED.with(Cell::get),
        "Hide raises Closing even when the flyout is not open"
    );
}

#[test]
fn when_opening_canceled() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let content = sized_border(100.0, 100.0);
    let flyout = flyout_with(&content);
    FLYOUT_SLOT.with(|slot| *slot.borrow_mut() = Some(flyout.clone()));
    REENTRANT_ACTION.with(|action| action.set(1));
    FlyoutBase::add_opening_handler(&flyout, on_opening_hide, std::ptr::null_mut(), None);

    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    assert!(!FlyoutBase::is_open(&flyout));
    assert!(!is_live(&content), "the cancelled flyout's content never loads");
    assert!(open_popups(&root).is_empty());
}

#[test]
fn when_opening_and_closing_canceled() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let content = sized_border(100.0, 100.0);
    let flyout = flyout_with(&content);
    FLYOUT_SLOT.with(|slot| *slot.borrow_mut() = Some(flyout.clone()));
    REENTRANT_ACTION.with(|action| action.set(1));
    FlyoutBase::add_opening_handler(&flyout, on_opening_hide, std::ptr::null_mut(), None);
    let token =
        FlyoutBase::add_closing_handler(&flyout, on_closing_cancel, std::ptr::null_mut(), None);

    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert!(
        FlyoutBase::is_open(&flyout),
        "the cancelled close leaves the flyout open"
    );
    assert!(is_live(&content), "the flyout content loads");

    assert!(FlyoutBase::remove_handler(&flyout, token));
    FlyoutBase::hide(&flyout);
    assert!(!FlyoutBase::is_open(&flyout));
}

extern "C" fn nested_closing1(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let cancel = args
        .payload::<FlyoutBaseClosingEventArgs>()
        .is_some_and(FlyoutBaseClosingEventArgs::cancel);
    let f1 = FLYOUT1_SLOT.with(|slot| slot.borrow().clone()).expect("flyout1");
    let f2 = FLYOUT2_SLOT.with(|slot| slot.borrow().clone()).expect("flyout2");
    NESTED_LOG.with(|log| {
        log.borrow_mut().push(format!(
            "closing1 {} {} {}",
            u8::from(FlyoutBase::is_open(&f1)),
            u8::from(FlyoutBase::is_open(&f2)),
            u8::from(cancel)
        ))
    });
}

extern "C" fn nested_closing2(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let cancel = args
        .payload::<FlyoutBaseClosingEventArgs>()
        .is_some_and(FlyoutBaseClosingEventArgs::cancel);
    let f1 = FLYOUT1_SLOT.with(|slot| slot.borrow().clone()).expect("flyout1");
    let f2 = FLYOUT2_SLOT.with(|slot| slot.borrow().clone()).expect("flyout2");
    NESTED_LOG.with(|log| {
        log.borrow_mut().push(format!(
            "closing2 {} {} {}",
            u8::from(FlyoutBase::is_open(&f1)),
            u8::from(FlyoutBase::is_open(&f2)),
            u8::from(cancel)
        ))
    });
}

extern "C" fn nested_closed1(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let f1 = FLYOUT1_SLOT.with(|slot| slot.borrow().clone()).expect("flyout1");
    let f2 = FLYOUT2_SLOT.with(|slot| slot.borrow().clone()).expect("flyout2");
    NESTED_LOG.with(|log| {
        log.borrow_mut().push(format!(
            "closed1 {} {}",
            u8::from(FlyoutBase::is_open(&f1)),
            u8::from(FlyoutBase::is_open(&f2))
        ))
    });
}

extern "C" fn nested_closed2(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let f1 = FLYOUT1_SLOT.with(|slot| slot.borrow().clone()).expect("flyout1");
    let f2 = FLYOUT2_SLOT.with(|slot| slot.borrow().clone()).expect("flyout2");
    NESTED_LOG.with(|log| {
        log.borrow_mut().push(format!(
            "closed2 {} {}",
            u8::from(FlyoutBase::is_open(&f1)),
            u8::from(FlyoutBase::is_open(&f2))
        ))
    });
}

#[test]
fn when_opening_and_closing_nested_flyouts_not_open() {
    reset_log();
    NESTED_LOG.with(|log| log.borrow_mut().clear());
    let target1 = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target1);
    let flyout1 = Flyout::create();
    let flyout2 = Flyout::create();
    let target2 = fixed_border(10.0, 10.0, 40.0, 20.0);
    Flyout::set_content(&flyout1, Value::Object(target2)).expect("content1");
    Flyout::set_content(&flyout2, Value::Object(sized_border(50.0, 20.0))).expect("content2");
    FLYOUT1_SLOT.with(|slot| *slot.borrow_mut() = Some(flyout1.clone()));
    FLYOUT2_SLOT.with(|slot| *slot.borrow_mut() = Some(flyout2.clone()));
    FlyoutBase::add_closing_handler(&flyout1, nested_closing1, std::ptr::null_mut(), None);
    FlyoutBase::add_closing_handler(&flyout2, nested_closing2, std::ptr::null_mut(), None);
    FlyoutBase::add_closed_handler(&flyout1, nested_closed1, std::ptr::null_mut(), None);
    FlyoutBase::add_closed_handler(&flyout2, nested_closed2, std::ptr::null_mut(), None);

    FlyoutBase::show_at(&flyout1, &target1).expect("ShowAt");
    root.layout().expect("layout");
    assert_eq!(open_popups(&root).len(), 1);
    // flyout2 is not open, so Closing is not invoked for it.
    FlyoutBase::hide(&flyout1);
    assert!(open_popups(&root).is_empty());
    assert_eq!(
        NESTED_LOG.with(|log| log.borrow().clone()),
        vec!["closing1 1 0 0", "closed1 0 0"]
    );
}

#[test]
fn test_flyout_binding_with_set_attached_flyout() {
    reset_log();
    let root = window(400.0, 300.0);
    let panel = StackPanel::create();
    let b1 = fixed_border(10.0, 10.0, 10.0, 10.0);
    let b2 = fixed_border(30.0, 10.0, 10.0, 10.0);
    b1.set_value(
        PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
        Value::Str("41".into()),
    )
    .expect("b1 DataContext");
    b2.set_value(
        PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
        Value::Str("42".into()),
    )
    .expect("b2 DataContext");
    support::append_child(&panel, &b1);
    support::append_child(&panel, &b2);
    root.set_content(&panel);
    root.layout().expect("layout");

    let text = TextBlock::create();
    set_binding(&text, PropertyIndex(PROP_TEXTBLOCK_TEXT), &Binding::with_path("."));
    let flyout = flyout_with(&text);
    FlyoutBase::set_attached_flyout(&b1, Some(&flyout)).expect("b1 flyout");
    FlyoutBase::set_attached_flyout(&b2, Some(&flyout)).expect("b2 flyout");

    FlyoutBase::show_attached_flyout(&b1);
    root.layout().expect("layout");
    assert_eq!(
        text.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)),
        Value::Str("41".into())
    );
    FlyoutBase::hide(&flyout);

    FlyoutBase::show_attached_flyout(&b2);
    root.layout().expect("layout");
    assert_eq!(
        text.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)),
        Value::Str("42".into())
    );
    FlyoutBase::hide(&flyout);
}

#[test]
fn when_too_large_for_any_fallback() {
    reset_log();
    let target = fixed_border(150.0, 270.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(90.0, 450.0));
    FlyoutBase::set_placement(&flyout, 0).expect("Placement Top");
    FlyoutBase::set_attached_flyout(&target, Some(&flyout)).expect("SetAttachedFlyout");
    FlyoutBase::show_attached_flyout(&target);
    root.layout().expect("layout");

    let presenter = presenter_of(&root);
    let (px, py, pw, ph) = root_rect(&presenter);
    let (tx, ty, tw, _th) = root_rect(&target);
    assert!(
        py + ph <= ty + 0.01,
        "the shrunk presenter ({py}..{}) sits above the target (top {ty})",
        py + ph
    );
    assert!(
        close_enough(px + pw / 2.0, tx + tw / 2.0, 2.0),
        "the shrunk presenter is centred on the target"
    );
    assert!(
        px >= 0.0 && py >= 0.0 && px + pw <= 400.0 && py + ph <= 300.0,
        "the shrunk presenter ({px}, {py}, {pw}, {ph}) stays inside the root"
    );
    FlyoutBase::hide(&flyout);
}

#[test]
fn when_unbound_full_flyout_any() {
    reset_log();
    let host = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&host);
    let flyout = flyout_with(&sized_border(100.0, 50.0));
    FlyoutBase::set_placement(&flyout, 4).expect("Placement Full");
    FlyoutBase::set_attached_flyout(&host, Some(&flyout)).expect("SetAttachedFlyout");
    FlyoutBase::show_attached_flyout(&host);
    root.layout().expect("layout");

    let presenter = presenter_of(&root);
    let (px, py, pw, ph) = root_rect(&presenter);
    assert!(
        pw >= 400.0 && ph >= 300.0,
        "the Full flyout ({px}, {py}, {pw}, {ph}) takes the root size"
    );
    FlyoutBase::hide(&flyout);
}

#[test]
fn when_escape_canceled() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let menu = menu_flyout_with_presenter_size(80.0, 40.0);
    attach_events(&menu);
    FlyoutBase::show_at(&menu, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert_eq!(open_popups(&root).len(), 1);

    FlyoutBase::add_closing_handler(&menu, on_closing_cancel, std::ptr::null_mut(), None);
    let handled = send_key(&root, VK_ESCAPE, 0);
    // WinUI `CPopup::ClosePopupOnKeyEventIfNecessary` (Popup.cpp:3558-3577): Escape is handled
    // even when the associated flyout cancels the close (Uno's SKIA branch of this test).
    assert!(handled, "Escape is handled even when the close is cancelled");
    assert!(FlyoutBase::is_open(&menu));
    assert_eq!(open_popups(&root).len(), 1);
}

#[test]
fn when_flyout_closed_target_does_not_hold_flyout() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let weak;
    {
        let flyout = flyout_with(&sized_border(50.0, 50.0));
        weak = flyout.downgrade();
        FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
        root.layout().expect("layout");
        FlyoutBase::hide(&flyout);
    }
    assert!(
        weak.upgrade().is_none(),
        "the flyout is collected after Hide and release"
    );
    assert!(open_popups(&root).is_empty());
}

#[test]
fn when_window_deactivated_and_flyout_closing_canceled() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    attach_events(&flyout);
    let token =
        FlyoutBase::add_closing_handler(&flyout, on_closing_cancel, std::ptr::null_mut(), None);
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert!(FlyoutBase::is_open(&flyout));

    window_input(
        &root.content_root(),
        &InputEvent::new(InputKind::Deactivated, TS),
    )
    .expect("deactivated");
    // The flyout is asked once and stays open when it declines.
    assert!(FlyoutBase::is_open(&flyout));
    assert_eq!(event_log(), vec![OPENING, OPENED, CLOSING]);
    assert!(FlyoutBase::remove_handler(&flyout, token));
    FlyoutBase::hide(&flyout);
    assert!(!FlyoutBase::is_open(&flyout));
}

#[test]
fn when_closed_flyout_content_has_active_logical_owner_should_not_accept_focus() {
    reset_log();
    let root = window(400.0, 300.0);
    let grid = Grid::create();
    let owner = focusable_at(20.0, 20.0, 100.0, 30.0);
    support::append_child(&grid, &owner);
    root.set_content(&grid);
    root.layout().expect("layout");
    assert!(uno_element::focus_manager::focus_element(
        &owner,
        FocusState::Programmatic
    ));

    let content = focusable_at(0.0, 0.0, 80.0, 40.0);
    let flyout = flyout_with(&content);
    FlyoutBase::set_attached_flyout(&owner, Some(&flyout)).expect("SetAttachedFlyout");
    assert!(
        !uno_element::focus_manager::focus_element(&content, FocusState::Programmatic),
        "closed flyout content does not accept focus"
    );
    assert!(focused(&root).is_some_and(|current| current.ptr_eq(&owner)));
}

#[test]
fn open_popups_flyouts_unique() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    FlyoutBase::set_attached_flyout(&target, Some(&flyout)).expect("SetAttachedFlyout");
    assert!(open_popups(&root).is_empty());
    FlyoutBase::show_attached_flyout(&target);
    root.layout().expect("layout");
    assert_eq!(open_popups(&root).len(), 1);
    FlyoutBase::hide(&flyout);
    assert!(open_popups(&root).is_empty());
}

#[test]
fn when_flyout_content_tap_does_not_dismiss_transparent_area_tap_dismisses() {
    reset_log();
    let root = window(400.0, 300.0);
    let grid = Grid::create();
    let owner = fixed_border(150.0, 100.0, 100.0, 40.0);
    support::append_child(&grid, &owner);
    root.set_content(&grid);
    root.layout().expect("layout");

    let opaque = Border::create();
    support::set_f64(&opaque, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&opaque, PROP_FRAMEWORKELEMENT_HEIGHT, 60.0);
    support::set_enum(&opaque, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&opaque, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    opaque
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(SolidColorBrush::create()),
        )
        .expect("background");
    attach_pressed(&opaque, 9);
    let flyout_root = Grid::create();
    support::set_f64(&flyout_root, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&flyout_root, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    support::append_child(&flyout_root, &opaque);
    let flyout = flyout_with(&flyout_root);
    FlyoutBase::set_placement(&flyout, 1).expect("Placement Bottom");
    attach_events(&flyout);
    FlyoutBase::show_at(&flyout, &owner).expect("ShowAt");
    root.layout().expect("layout");
    assert!(FlyoutBase::is_open(&flyout));
    let presenter = presenter_of(&root);
    let (px, py, _, _) = root_rect(&presenter);

    // A tap inside the opaque content reaches it and does not dismiss the flyout.
    pointer_down(&root, f64::from(px) + 50.0, f64::from(py) + 20.0);
    pointer_up(&root, f64::from(px) + 50.0, f64::from(py) + 20.0);
    assert_eq!(PRESSED_LOG.with(|log| log.borrow().clone()), vec![9]);
    assert!(FlyoutBase::is_open(&flyout));

    // A tap on the uncovered transparent area falls through to the dismiss layer.
    pointer_down(&root, f64::from(px) + 150.0, f64::from(py) + 150.0);
    assert!(
        !FlyoutBase::is_open(&flyout),
        "a tap on the transparent area dismisses the flyout"
    );
}

#[test]
fn when_flyout_opened_from_ltr_target() {
    reset_log();
    let content = sized_border(40.0, 20.0);
    let flyout = flyout_with(&content);
    let target = focusable_at(150.0, 150.0, 100.0, 30.0);
    let root = target_tree(&target);
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");

    let presenter = presenter_of(&root);
    assert!(
        matches!(
            presenter.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION)),
            Value::Enum(0) | Value::Null
        ),
        "the presenter inherits LeftToRight from the target"
    );
    FlyoutBase::hide(&flyout);
}

#[test]
fn when_flyout_opened_from_rtl_target() {
    reset_log();
    let first = sized_border(40.0, 20.0);
    let second = sized_border(40.0, 20.0);
    let panel = StackPanel::create();
    support::set_enum(&panel, PROP_STACKPANEL_ORIENTATION, 1);
    support::append_child(&panel, &first);
    support::append_child(&panel, &second);
    let flyout = flyout_with(&panel);
    let target = focusable_at(150.0, 150.0, 100.0, 30.0);
    support::set_enum(&target, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, 1);
    let root = target_tree(&target);
    FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
    root.layout().expect("layout");

    let presenter = presenter_of(&root);
    assert!(
        matches!(
            presenter.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION)),
            Value::Enum(1)
        ),
        "the presenter inherits RightToLeft from the target"
    );
    assert!(
        matches!(
            panel.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION)),
            Value::Enum(1)
        ),
        "the flyout content inherits RightToLeft"
    );
    let first_x = UIElement::transform_to_visual(&first, None).offset_x;
    let second_x = UIElement::transform_to_visual(&second, None).offset_x;
    assert!(
        first_x > second_x,
        "mirrored layout puts the first child ({first_x}) right of the second ({second_x})"
    );
    FlyoutBase::hide(&flyout);
}

// ---------------------------------------------------------------------------------------------
// Placement with the presenter's real size (11-01): a presenter gets its default style and its
// template when it enters the tree, and can change size while the flyout is open
// (`FlyoutBase::OnPresenterSizeChanged`, FlyoutBase_partial.cpp:2185-2204).
// ---------------------------------------------------------------------------------------------

/// The presenter's template: 20 px of padding on each side of the content.
fn padded_presenter_recipe(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    support::set_thickness(
        &root,
        PROP_BORDER_PADDING,
        Thickness { left: 20.0, top: 20.0, right: 20.0, bottom: 20.0 },
    );
    let content = ContentPresenter::create();
    cx.template_bind(
        &content,
        PropertyIndex(PROP_CONTENTPRESENTER_CONTENT),
        PropertyIndex(PROP_CONTENTCONTROL_CONTENT),
    );
    Border::set_child(&root, Some(&content)).expect("child");
    root
}

/// Registers the presenter's default style, which only applies once the presenter is live.
fn install_presenter_style(extra: &[(u32, f64)]) {
    let style = Style::create_for_target(TypeIndex(TYPE_FLYOUTPRESENTER));
    let setters = Style::setters(&style);
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_FLYOUTPRESENTER),
        TemplateFactory::new(padded_presenter_recipe),
    );
    let template = Setter::create_with(PropertyIndex(PROP_CONTROL_TEMPLATE), Value::Object(template));
    SetterBaseCollection::add(&setters, &template).expect("add setter");
    for (property, value) in extra {
        let setter = Setter::create_with(PropertyIndex(*property), Value::F64(*value));
        SetterBaseCollection::add(&setters, &setter).expect("add setter");
    }
    ResourceDictionary::insert(
        &uno_styling::framework_generic(),
        ResourceKey::type_key(TypeIndex(TYPE_FLYOUTPRESENTER)),
        Value::Object(style),
    );
}

fn move_to(element: &Strong<DependencyObject>, x: f64, y: f64) {
    support::set_thickness(
        element,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness { left: x, top: y, right: 0.0, bottom: 0.0 },
    );
}

/// The open presenter lies inside a window of this size and does not cover `target`.
fn assert_beside(
    root: &support::TestRoot,
    target: &Strong<DependencyObject>,
    window: (f32, f32),
    label: &str,
) {
    let (x, y, w, h) = root_rect(&presenter_of(root));
    let (tx, ty, tw, th) = root_rect(target);
    assert!(
        x >= 0.0 && y >= 0.0 && x + w <= window.0 && y + h <= window.1,
        "{label}: the presenter ({x}, {y}, {w}, {h}) is outside the window"
    );
    assert!(
        x + w <= tx || tx + tw <= x || y + h <= ty || ty + th <= y,
        "{label}: the presenter ({x}, {y}, {w}, {h}) covers the target ({tx}, {ty}, {tw}, {th})"
    );
}

fn show_and_layout(
    root: &support::TestRoot,
    flyout: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
) {
    FlyoutBase::show_at(flyout, target).expect("ShowAt");
    root.layout().expect("layout");
}

#[test]
fn first_open_is_placed_with_the_size_the_template_gives() {
    reset_log();
    install_presenter_style(&[]);
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    // One layout pass, which is what the first drawn frame shows.
    show_and_layout(&root, &flyout, &target);
    let expected = rect(140.0, 116.0, 120.0, 80.0);
    assert_root_rect(&root, expected, "first open");
    FlyoutBase::hide(&flyout);
    root.layout().expect("layout");
    show_and_layout(&root, &flyout, &target);
    assert_root_rect(&root, expected, "second open");
}

#[test]
fn first_full_open_is_centred_with_the_maximum_size_of_the_style() {
    reset_log();
    install_presenter_style(&[
        (PROP_FRAMEWORKELEMENT_MAXWIDTH, 200.0),
        (PROP_FRAMEWORKELEMENT_MAXHEIGHT, 100.0),
    ]);
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    FlyoutBase::set_placement(&flyout, 4).expect("Placement Full");
    for open in ["first", "second"] {
        show_and_layout(&root, &flyout, &target);
        assert_root_rect(&root, rect(100.0, 100.0, 200.0, 100.0), open);
        FlyoutBase::hide(&flyout);
        root.layout().expect("layout");
    }
}

#[test]
fn reopen_at_the_same_size_uses_the_present_target_and_window() {
    reset_log();
    install_presenter_style(&[]);
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    show_and_layout(&root, &flyout, &target);
    FlyoutBase::hide(&flyout);

    move_to(&target, 60.0, 120.0);
    root.layout().expect("layout");
    show_and_layout(&root, &flyout, &target);
    assert_root_rect(&root, rect(50.0, 36.0, 120.0, 80.0), "the target moved");
    FlyoutBase::hide(&flyout);

    move_to(&target, 190.0, 0.0);
    root.content_root().set_size(SizeF { width: 300.0, height: 200.0 });
    root.layout().expect("layout");
    show_and_layout(&root, &flyout, &target);
    assert_root_rect(&root, rect(180.0, 34.0, 120.0, 80.0), "the window shrank");
}

#[test]
fn reopen_with_new_content_of_the_same_size_is_placed_beside_the_target() {
    reset_log();
    install_presenter_style(&[]);
    // The content gets its size from a default style too, so it has none before it enters.
    let content_type = uno_meta::dynamic_metadata::register_type(
        "Uno.Element.FlyoutTests.StyledContent",
        TypeIndex(TYPE_CONTENTCONTROL),
    )
    .expect("type");
    let style = Style::create_for_target(content_type);
    for (property, value) in [
        (PROP_FRAMEWORKELEMENT_WIDTH, 80.0),
        (PROP_FRAMEWORKELEMENT_HEIGHT, 40.0),
    ] {
        let setter = Setter::create_with(PropertyIndex(property), Value::F64(value));
        SetterBaseCollection::add(&Style::setters(&style), &setter).expect("add setter");
    }
    ResourceDictionary::insert(
        &uno_styling::framework_generic(),
        ResourceKey::type_key(content_type),
        Value::Object(style),
    );
    let styled = || DependencyObject::with_type(content_type, ContentControl::class_vtable());

    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&styled());
    for open in ["first content", "second content"] {
        show_and_layout(&root, &flyout, &target);
        assert_root_rect(&root, rect(140.0, 116.0, 120.0, 80.0), open);
        FlyoutBase::hide(&flyout);
        root.layout().expect("layout");
        Flyout::set_content(&flyout, Value::Object(styled())).expect("Content");
    }
}

#[test]
fn first_open_at_every_edge_and_corner_stays_inside_the_window() {
    reset_log();
    install_presenter_style(&[]);
    let target = fixed_border(0.0, 0.0, 60.0, 30.0);
    let root = target_tree(&target);
    for y in [0.0, 135.0, 270.0] {
        for x in [0.0, 170.0, 340.0] {
            move_to(&target, x, y);
            root.layout().expect("layout");
            for mode in 0..=12 {
                let flyout = flyout_with(&sized_border(80.0, 40.0));
                FlyoutBase::set_placement(&flyout, mode).expect("Placement");
                show_and_layout(&root, &flyout, &target);
                let label = format!("placement {mode}, target at ({x}, {y})");
                if mode == 4 {
                    assert_root_rect(&root, rect(0.0, 0.0, 400.0, 300.0), &label);
                } else {
                    assert_beside(&root, &target, (400.0, 300.0), &label);
                }
                FlyoutBase::hide(&flyout);
                root.layout().expect("layout");
            }
        }
    }
}

#[test]
fn content_that_grows_while_open_places_the_flyout_again() {
    reset_log();
    let target = fixed_border(150.0, 100.0, 100.0, 30.0);
    let root = target_tree(&target);
    let content = sized_border(80.0, 40.0);
    let flyout = flyout_with(&content);
    show_and_layout(&root, &flyout, &target);
    assert_root_rect(&root, rect(160.0, 56.0, 80.0, 40.0), "Top");

    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 60.0);
    root.layout().expect("layout");
    assert_root_rect(&root, rect(160.0, 36.0, 80.0, 60.0), "Top, taller");

    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 150.0);
    root.layout().expect("layout");
    assert_root_rect(&root, rect(160.0, 134.0, 80.0, 150.0), "no room above: Bottom");

    // A flipped side is not what the app asked for: with room above again, Top is used.
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    root.layout().expect("layout");
    assert_root_rect(&root, rect(160.0, 56.0, 80.0, 40.0), "Top again");
}

#[test]
fn a_size_change_follows_a_target_that_moved_but_keeps_a_point() {
    reset_log();
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let content = sized_border(80.0, 40.0);
    let flyout = flyout_with(&content);
    show_and_layout(&root, &flyout, &target);
    move_to(&target, 100.0, 150.0);
    root.layout().expect("layout");
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    root.layout().expect("layout");
    assert_root_rect(&root, rect(110.0, 96.0, 80.0, 50.0), "beside the moved target");
    FlyoutBase::hide(&flyout);

    let content = sized_border(80.0, 40.0);
    let flyout = flyout_with(&content);
    let options = FlyoutShowOptions::create();
    FlyoutShowOptions::set_position(&options, Some(PointF { x: 10.0, y: 10.0 })).expect("Position");
    FlyoutShowOptions::set_placement(&options, 5).expect("TopEdgeAlignedLeft");
    FlyoutBase::show_at_with_options(&flyout, Some(&target), Some(&options)).expect("ShowAt");
    root.layout().expect("layout");
    assert_root_rect(&root, rect(110.0, 120.0, 80.0, 40.0), "above the point");
    move_to(&target, 0.0, 0.0);
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 60.0);
    root.layout().expect("layout");
    assert_root_rect(&root, rect(110.0, 100.0, 80.0, 60.0), "still above the point");
}

#[test]
fn a_full_flyout_shown_at_a_point_keeps_its_own_size() {
    reset_log();
    let target = fixed_border(0.0, 0.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    let options = FlyoutShowOptions::create();
    FlyoutShowOptions::set_position(&options, Some(PointF { x: 50.0, y: 60.0 })).expect("Position");
    FlyoutShowOptions::set_placement(&options, 4).expect("Full");
    FlyoutBase::show_at_with_options(&flyout, Some(&target), Some(&options)).expect("ShowAt");
    root.layout().expect("layout");
    assert_root_rect(&root, rect(50.0, 60.0, 80.0, 40.0), "at the point");
}

#[test]
fn a_flyout_larger_than_the_window_is_reduced_and_gets_its_size_back() {
    reset_log();
    install_presenter_style(&[]);
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let flyout = flyout_with(&sized_border(460.0, 460.0));
    show_and_layout(&root, &flyout, &target);
    assert_root_rect(&root, rect(0.0, 0.0, 400.0, 200.0), "reduced to the window");
    root.layout().expect("a second pass has nothing left to do");
    FlyoutBase::hide(&flyout);

    root.content_root().set_size(SizeF { width: 1000.0, height: 1000.0 });
    move_to(&target, 450.0, 600.0);
    root.layout().expect("layout");
    show_and_layout(&root, &flyout, &target);
    assert_root_rect(&root, rect(250.0, 96.0, 500.0, 500.0), "its own size in a larger window");
}

/// The place stays the same and only the size is reduced, so nothing but the size asks for the
/// second arrange of this frame.
#[test]
fn a_flyout_that_outgrows_the_window_is_reduced_in_the_same_layout() {
    reset_log();
    let target = fixed_border(150.0, 50.0, 100.0, 30.0);
    let root = target_tree(&target);
    let content = sized_border(80.0, 100.0);
    let flyout = flyout_with(&content);
    FlyoutBase::set_placement(&flyout, 1).expect("Placement Bottom");
    show_and_layout(&root, &flyout, &target);
    assert_root_rect(&root, rect(160.0, 84.0, 80.0, 100.0), "Bottom");
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 400.0);
    root.layout().expect("layout");
    let (x, y, w, h) = root_rect(&presenter_of(&root));
    // `CalculatePlacementPrivate` reduces to the space beside the target (220) and then adds
    // the 4 px margin (FlyoutBase_partial.cpp:2614-2645).
    assert_eq!((x, y, w, h), (160.0, 84.0, 80.0, 220.0));
}

thread_local! {
    static GOT_FOCUS: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn count_got_focus(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    GOT_FOCUS.with(|count| count.set(count.get() + 1));
}

#[test]
fn opened_and_focus_come_once_however_often_the_flyout_is_placed() {
    reset_log();
    install_presenter_style(&[]);
    GOT_FOCUS.with(|count| count.set(0));
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);
    let first = focusable_at(0.0, 0.0, 80.0, 20.0);
    let second = focusable_at(0.0, 0.0, 80.0, 20.0);
    let panel = StackPanel::create();
    support::append_child(&panel, &first);
    support::append_child(&panel, &second);
    UIElement::add_handler(
        &first,
        EventIndex(EVENT_UIELEMENT_GOTFOCUS),
        count_got_focus,
        std::ptr::null_mut(),
        None,
        false,
    );
    let flyout = flyout_with(&panel);
    attach_events(&flyout);
    show_and_layout(&root, &flyout, &target);
    support::drain_posted_work();
    assert!(focused(&root).is_some_and(|current| current.ptr_eq(&first)));
    assert!(UIElement::focus(&second, FocusState::Programmatic));

    support::set_f64(&second, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    root.layout().expect("layout");
    support::drain_posted_work();
    assert_root_rect(&root, rect(140.0, 86.0, 120.0, 110.0), "placed again");
    assert_eq!(event_log(), vec![OPENING, OPENED]);
    assert_eq!(GOT_FOCUS.with(Cell::get), 1);
    assert!(focused(&root).is_some_and(|current| current.ptr_eq(&second)));
}

extern "C" fn hide_the_slot(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    if let Some(flyout) = FLYOUT_SLOT.with(|slot| slot.borrow().clone()) {
        FlyoutBase::hide(&flyout);
    }
}

#[test]
fn hiding_from_size_changed_or_opened_is_safe() {
    reset_log();
    install_presenter_style(&[]);
    let target = fixed_border(150.0, 200.0, 100.0, 30.0);
    let root = target_tree(&target);

    // SizeChanged of the content, on the first open and while open.
    let content = sized_border(80.0, 40.0);
    let flyout = flyout_with(&content);
    let hide_on_size_changed = |element: &Strong<DependencyObject>| {
        UIElement::add_handler(
            element,
            EventIndex(EVENT_FRAMEWORKELEMENT_SIZECHANGED),
            hide_the_slot,
            std::ptr::null_mut(),
            None,
            false,
        );
    };
    hide_on_size_changed(&content);
    FLYOUT_SLOT.with(|slot| *slot.borrow_mut() = Some(flyout.clone()));
    show_and_layout(&root, &flyout, &target);
    assert!(!FlyoutBase::is_open(&flyout));
    assert!(open_popups(&root).is_empty());

    // SizeChanged of the presenter itself.
    let content = sized_border(80.0, 40.0);
    let flyout = flyout_with(&content);
    show_and_layout(&root, &flyout, &target);
    hide_on_size_changed(&presenter_of(&root));
    FLYOUT_SLOT.with(|slot| *slot.borrow_mut() = Some(flyout.clone()));
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
    root.layout().expect("layout");
    assert!(!FlyoutBase::is_open(&flyout));

    // Opened, and the flyout dropped with its last reference.
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    FlyoutBase::add_opened_handler(&flyout, hide_the_slot, std::ptr::null_mut(), None);
    FLYOUT_SLOT.with(|slot| *slot.borrow_mut() = Some(flyout.clone()));
    show_and_layout(&root, &flyout, &target);
    assert!(!FlyoutBase::is_open(&flyout));
    FLYOUT_SLOT.with(|slot| *slot.borrow_mut() = None);
    let content = sized_border(80.0, 40.0);
    let flyout = flyout_with(&content);
    show_and_layout(&root, &flyout, &target);
    drop(flyout);
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 60.0);
    root.layout().expect("a dropped flyout is ignored");
}

// ---- a `Popup.Opened` handler that closes the popup of the flyout ----

/// Closes the popup, once, and shows the flyout of the slot again when there is one.
extern "C" fn close_popup_once(_: *mut c_void, popup: &DependencyObject, _: &mut RoutedEventArgs) {
    if REENTRANT_ACTION.with(|action| action.replace(0)) == 0 {
        return;
    }
    let _ = popup.set_value(PropertyIndex(PROP_POPUP_ISOPEN), Value::Bool(false));
    let flyout = FLYOUT_SLOT.with(|slot| slot.borrow().clone());
    let target = TARGET_SLOT.with(|slot| slot.borrow().clone());
    if let (Some(flyout), Some(target)) = (flyout, target) {
        let _ = FlyoutBase::show_at(&flyout, &target);
    }
}

fn handler_count(owner: &DependencyObject) -> usize {
    owner
        .event_list::<EventList, _>(|list| list.records.len())
        .unwrap_or(0)
}

#[test]
fn a_flyout_whose_popup_is_closed_in_popup_opened_can_be_shown_again() {
    for show_again in [false, true] {
        reset_log();
        install_presenter_style(&[]);
        let grid = Grid::create();
        let targets = [50.0, 250.0].map(|x| fixed_border(x, 200.0, 50.0, 30.0));
        let [first, second] = &targets;
        support::append_child(&grid, first);
        support::append_child(&grid, second);
        let root = window(400.0, 300.0);
        root.set_content(&grid);
        root.layout().expect("layout");
        let flyout = flyout_with(&sized_border(80.0, 40.0));

        // The first show gives the app the popup of the flyout.
        show_and_layout(&root, &flyout, first);
        let popup = open_popups(&root).remove(0);
        FlyoutBase::hide(&flyout);
        let handlers = targets.each_ref().map(|target| handler_count(target));
        let event = EventIndex(EVENT_POPUP_OPENED);
        UIElement::add_handler(&popup, event, close_popup_once, std::ptr::null_mut(), None, false);
        attach_events(&flyout);
        if show_again {
            FLYOUT_SLOT.with(|slot| *slot.borrow_mut() = Some(flyout.clone()));
            TARGET_SLOT.with(|slot| *slot.borrow_mut() = Some(second.clone()));
        }

        REENTRANT_ACTION.with(|action| action.set(1));
        show_and_layout(&root, &flyout, first);
        assert_eq!(REENTRANT_ACTION.with(Cell::get), 0, "{show_again}: the handler ran");
        assert_eq!(FlyoutBase::is_open(&flyout), show_again, "{show_again}: the flyout");
        assert_eq!(open_popups(&root).len(), usize::from(show_again), "{show_again}: the popups");
        let expected: &[u32] = if show_again { &[OPENING, CLOSED, OPENING, OPENED] } else { &[OPENING, CLOSED] };
        assert_eq!(event_log(), expected, "{show_again}");

        FlyoutBase::hide(&flyout);
        for target in [first, second, first] {
            show_and_layout(&root, &flyout, target);
            assert!(FlyoutBase::is_open(&flyout) && open_popups(&root).len() == 1, "{show_again}: shown");
            FlyoutBase::hide(&flyout);
            assert!(!FlyoutBase::is_open(&flyout) && open_popups(&root).is_empty(), "{show_again}: hidden");
        }
        assert_eq!(targets.each_ref().map(|target| handler_count(target)), handlers, "{show_again}: handlers");
    }
}

/// A flyout that was open when its window went away, or when its root visual was replaced, opens in
/// another window like the first time.
#[test]
fn a_flyout_of_a_window_that_is_gone_opens_in_another_window() {
    for replace in [false, true] {
        reset_log();
        install_presenter_style(&[]);
        let targets = [0, 1].map(|_| fixed_border(150.0, 200.0, 100.0, 30.0));
        let flyout = flyout_with(&sized_border(80.0, 40.0));
        attach_events(&flyout);
        let root = target_tree(&targets[0]);
        show_and_layout(&root, &flyout, &targets[0]);
        assert_eq!(event_log(), [OPENING, OPENED], "{replace}");
        if replace {
            root.set_content(&Grid::create());
        } else {
            drop(root);
        }
        assert!(!FlyoutBase::is_open(&flyout), "{replace}");
        let root = target_tree(&targets[1]);
        EVENT_LOG.with(|log| log.borrow_mut().clear());
        show_and_layout(&root, &flyout, &targets[1]);
        assert_eq!(event_log(), [OPENING, OPENED], "{replace}: again");
        assert_eq!(open_popups(&root).len(), 1, "{replace}");
        FlyoutBase::hide(&flyout);
        assert!(!FlyoutBase::is_open(&flyout), "{replace}: hidden");
    }
}

// ---------------------------------------------------------------------------------------------
// The place of a flyout that is shown at a point (quick plan 261227-vgp)
// ---------------------------------------------------------------------------------------------

/// The middle of the window of 400 x 300, and a point near its right and its bottom edge.
const POINTS: [(f64, f64); 3] = [(200.0, 150.0), (390.0, 150.0), (200.0, 290.0)];

/// A window filled by one element that takes the right-click and has `flyout` as its
/// `ContextFlyout`.
fn page_with_context_flyout(flyout: &Strong<DependencyObject>) -> support::TestRoot {
    let page = Border::create();
    let brush = Value::Object(SolidColorBrush::create());
    page.set_value(PropertyIndex(PROP_BORDER_BACKGROUND), brush).expect("Background");
    page.set_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT), Value::Object(flyout.clone()))
        .expect("ContextFlyout");
    target_tree(&page)
}

/// Right-clicks each of `POINTS` and returns where the presenter is.
fn places_after_a_right_click(flyout: &Strong<DependencyObject>) -> [(f32, f32, f32, f32); 3] {
    places_on(&page_with_context_flyout(flyout), flyout, POINTS)
}

/// Right-clicks each of `points` and returns the left, top, width and height of the presenter,
/// also of a mirrored one.
fn places_on(
    root: &support::TestRoot,
    flyout: &Strong<DependencyObject>,
    points: [(f64, f64); 3],
) -> [(f32, f32, f32, f32); 3] {
    points.map(|(x, y)| {
        let hover = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
        let pressed = hover | UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_RIGHT_BUTTON;
        for (kind, flags) in [(InputKind::PointerDown, pressed), (InputKind::PointerUp, hover)] {
            let event = support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, TS).with_flags(flags);
            window_input(&root.content_root(), &event).expect("right click");
        }
        root.layout().expect("layout");
        assert!(FlyoutBase::is_open(flyout), "the right-click at ({x}, {y}) opens the flyout");
        let presenter = presenter_of(root);
        let (x, y, width, height) = root_rect(&presenter);
        let mirrored = UIElement::transform_to_visual(&presenter, None).m11 < 0.0;
        FlyoutBase::hide(flyout);
        (if mirrored { x - width } else { x }, y, width, height)
    })
}

/// A Flyout without a Placement has the type default Top (FlyoutBase_partial.cpp:3254-3257): above
/// the point and centred on it, inside the window.
#[test]
fn a_context_flyout_opens_above_the_pointer() {
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    assert_eq!(
        places_after_a_right_click(&flyout),
        [(160.0, 110.0, 80.0, 40.0), (270.0, 110.0, 80.0, 40.0), (160.0, 250.0, 80.0, 40.0)]
    );
}

/// Options with only a position leave the placement to the flyout
/// (FlyoutShowOptions_partial.cpp, `m_placement = Auto`; FlyoutBase_partial.cpp:1077-1081).
/// For BottomEdgeAlignedLeft the point is the top left corner (:3279-3283).
#[test]
fn a_context_flyout_with_a_placement_opens_there() {
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    FlyoutBase::set_placement(&flyout, 7).expect("BottomEdgeAlignedLeft");
    assert_eq!(
        places_after_a_right_click(&flyout),
        [(200.0, 150.0, 80.0, 40.0), (310.0, 150.0, 80.0, 40.0), (200.0, 250.0, 80.0, 40.0)]
    );
}

#[test]
fn new_show_options_leave_the_placement_to_the_flyout() {
    let activated = uno_element::activation::activate_type(TypeIndex(TYPE_FLYOUTSHOWOPTIONS))
        .expect("FlyoutShowOptions");
    for options in [FlyoutShowOptions::create(), activated] {
        assert_eq!(FlyoutShowOptions::placement(&options), 13, "Auto");
    }
}

/// The points of a right-to-left page: the second is near the left edge.
const POINTS_RIGHT_TO_LEFT: [(f64, f64); 3] = [(200.0, 150.0), (10.0, 150.0), (200.0, 290.0)];

fn places_right_to_left(flyout: &Strong<DependencyObject>) -> [(f32, f32, f32, f32); 3] {
    let root = page_with_context_flyout(flyout);
    let page = root.content_root().root_visual().expect("the page");
    support::set_enum(&page, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, 1);
    root.layout().expect("layout");
    places_on(&root, flyout, POINTS_RIGHT_TO_LEFT)
}

/// WinUI takes half the width off the point and then makes that the right edge, so the default
/// placement Top is not centred here (FlyoutBase_partial.cpp:3256-3259, 3616).
#[test]
fn a_context_flyout_right_to_left() {
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    assert_eq!(
        places_right_to_left(&flyout),
        [(80.0, 110.0, 80.0, 40.0), (0.0, 110.0, 80.0, 40.0), (80.0, 250.0, 80.0, 40.0)]
    );
}

/// The top right corner is at the point, and near the left edge the flyout opens to the right.
#[test]
fn a_context_flyout_with_a_placement_right_to_left() {
    let flyout = flyout_with(&sized_border(80.0, 40.0));
    FlyoutBase::set_placement(&flyout, 7).expect("BottomEdgeAlignedLeft");
    assert_eq!(
        places_right_to_left(&flyout),
        [(120.0, 150.0, 80.0, 40.0), (10.0, 150.0, 80.0, 40.0), (120.0, 250.0, 80.0, 40.0)]
    );
}

#[test]
fn a_context_menu_right_to_left() {
    let menu = menu_flyout_with_presenter_size(80.0, 40.0);
    assert_eq!(
        places_right_to_left(&menu),
        [(120.0, 150.0, 80.0, 40.0), (10.0, 150.0, 80.0, 40.0), (120.0, 250.0, 80.0, 40.0)]
    );
}

/// A MenuFlyout ignores Placement (FlyoutBase_partial.cpp:3247-3250): its corner is the point.
#[test]
fn a_context_menu_opens_with_its_corner_at_the_pointer() {
    let menu = menu_flyout_with_presenter_size(80.0, 40.0);
    assert_eq!(
        places_after_a_right_click(&menu),
        [(200.0, 150.0, 80.0, 40.0), (310.0, 150.0, 80.0, 40.0), (200.0, 250.0, 80.0, 40.0)]
    );
}
