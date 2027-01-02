//! Effective-viewport pass tests (LAYT-05): `FrameworkElement.EffectiveViewportChanged` raised by
//! the layout manager after arrange and before SizeChanged.
//!
//! Expectations come from WinUI's `CLayoutManager::UpdateLayout` (LayoutManager.cpp:346-388),
//! `CUIElement::ComputeEffectiveViewportChangedEventArgsAndNotifyLayoutManager`
//! (uielement.cpp:4673-4745) and the unidimensional helpers in UIElementLayout.cpp:14-185 at
//! 14364e6c. Upstream tests that need a real ScrollViewer (`Given_FrameworkElement_EffectiveViewport`)
//! are ported with ScrollViewer (07-18); the scroller here is a synthetic class vtable.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH,
};
use uno_props::DependencyObject;
use uno_types::{Rect, SizeF, Thickness};

use uno_element::routed_event_args::EffectiveViewportChangedEventArgs;
use uno_element::{Border, FrameworkElement, RoutedEventArgs, UIElement};

thread_local! {
    static SEEN: RefCell<Vec<EffectiveViewportChangedEventArgs>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let payload = *args
        .payload::<EffectiveViewportChangedEventArgs>()
        .expect("EffectiveViewportChanged carries its args");
    SEEN.with(|seen| seen.borrow_mut().push(payload));
}

fn take_seen() -> Vec<EffectiveViewportChangedEventArgs> {
    SEEN.with(|seen| std::mem::take(&mut *seen.borrow_mut()))
}

fn listen(element: &Strong<DependencyObject>) {
    UIElement::add_handler(
        element,
        FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED,
        record,
        std::ptr::null_mut(),
        None,
        false,
    );
}

/// A `width` x `height` Border placed at `(left, top)` by Left/Top alignment and a margin.
fn placed_border(left: f64, top: f64, width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    support::set_thickness(
        &border,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left,
            top,
            right: 0.0,
            bottom: 0.0,
        },
    );
    border
}

#[test]
fn subscribed_border_receives_window_viewport_once() {
    take_seen();
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    let border = placed_border(10.0, 20.0, 100.0, 50.0);
    listen(&border);
    root.set_content(&border);

    root.layout().expect("layout");
    let seen = take_seen();
    assert_eq!(seen.len(), 1, "EffectiveViewportChanged fires once per change");
    assert_eq!(
        seen[0].effective_viewport,
        Rect {
            x: -10.0,
            y: -20.0,
            width: 400.0,
            height: 300.0,
        },
        "the window viewport in the Border's own space"
    );
    assert_eq!(seen[0].max_viewport, seen[0].effective_viewport);
    assert_eq!(seen[0].bring_into_view_distance_x, 0.0);
    assert_eq!(seen[0].bring_into_view_distance_y, 0.0);

    UIElement::invalidate_measure(&border);
    root.layout().expect("second layout");
    assert!(take_seen().is_empty(), "no change, no event");
}

// --- Task 2: the walk through a synthetic scroller ---

fn window_root() -> support::TestRoot {
    support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    )
}

/// A 200x100 scroller at (50, 50) holding one child Border of `width` x `height` at content
/// position `(left, top)`.
fn scrolled_child(left: f64, top: f64, width: f64, height: f64) -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let scroller = support::scroller::create();
    support::set_enum(&scroller, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&scroller, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_f64(&scroller, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&scroller, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    support::set_thickness(
        &scroller,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left: 50.0,
            top: 50.0,
            right: 0.0,
            bottom: 0.0,
        },
    );
    let child = placed_border(left, top, width, height);
    support::append_child(&scroller, &child);
    (scroller, child)
}

#[test]
fn child_partly_scrolled_out_gets_clipped_viewport_and_distances() {
    take_seen();
    let root = window_root();
    // Child at global (200, 130)-(300, 180); scroller viewport (50, 50)-(250, 150).
    let (scroller, child) = scrolled_child(150.0, 80.0, 100.0, 50.0);
    listen(&child);
    root.set_content(&scroller);
    root.layout().expect("layout");

    let seen = take_seen();
    assert_eq!(seen.len(), 1);
    let clipped = Rect {
        x: -150.0,
        y: -80.0,
        width: 200.0,
        height: 100.0,
    };
    assert_eq!(seen[0].effective_viewport, clipped, "window clipped to the scroller viewport");
    assert_eq!(seen[0].max_viewport, clipped, "the smaller scroller viewport bounds the max viewport");
    assert_eq!(seen[0].bring_into_view_distance_x, 50.0, "300 - 250 past the right edge");
    assert_eq!(seen[0].bring_into_view_distance_y, 30.0, "180 - 150 past the bottom edge");
}

#[test]
fn element_touching_viewport_edge_has_zero_distance() {
    take_seen();
    let root = window_root();
    // Child at global (150, 50)-(250, 150): its right and bottom edges touch the viewport's.
    let (scroller, child) = scrolled_child(100.0, 0.0, 100.0, 100.0);
    listen(&child);
    root.set_content(&scroller);
    root.layout().expect("layout");

    let seen = take_seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].bring_into_view_distance_x, 0.0);
    assert_eq!(seen[0].bring_into_view_distance_y, 0.0);
}

#[test]
fn scrolling_raises_exactly_one_change() {
    take_seen();
    let root = window_root();
    let (scroller, child) = scrolled_child(150.0, 80.0, 100.0, 50.0);
    listen(&child);
    root.set_content(&scroller);
    root.layout().expect("layout");
    take_seen();

    support::scroller::set_offset(30.0, 0.0);
    UIElement::invalidate_arrange(&scroller);
    root.layout().expect("layout after scroll");
    let seen = take_seen();
    assert_eq!(seen.len(), 1, "one change, one event");
    // Child now at global (170, 130)-(270, 180).
    assert_eq!(
        seen[0].effective_viewport,
        Rect {
            x: -120.0,
            y: -80.0,
            width: 200.0,
            height: 100.0,
        }
    );
    assert_eq!(seen[0].bring_into_view_distance_x, 20.0);
    assert_eq!(seen[0].bring_into_view_distance_y, 30.0);

    UIElement::invalidate_arrange(&scroller);
    root.layout().expect("layout with no change");
    assert!(take_seen().is_empty());
}

extern "C" fn grow(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    SEEN.with(|seen| seen.borrow_mut().push(EffectiveViewportChangedEventArgs::default()));
    // Centred, so a wider element moves left and its effective viewport changes again.
    let width = UIElement::render_size(sender).width;
    support::set_f64(sender, PROP_FRAMEWORKELEMENT_WIDTH, f64::from(width) + 2.0);
}

#[test]
fn handler_that_keeps_resizing_ends_in_layout_cycle() {
    take_seen();
    let root = window_root();
    let border = Border::create();
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 1);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    UIElement::add_handler(
        &border,
        FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED,
        grow,
        std::ptr::null_mut(),
        None,
        false,
    );
    root.set_content(&border);

    assert_eq!(root.layout(), Err(uno_element::LayoutError::Cycle));
    // Each cycle is three iterations (measure, arrange, effective-viewport raise).
    assert_eq!(take_seen().len(), (uno_element::MAX_LAYOUT_ITERATIONS / 3) as usize);
}

// Transform-only changes are sampled once at the start of a frame (25-04).
use uno_element::{Grid, TranslateTransform, composition_target};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_UIELEMENT_RENDERTRANSFORM;
use uno_props::Value;

type Element = Strong<DependencyObject>;

fn translate(element: &DependencyObject, x: f64, y: f64) -> Element {
    let transform = TranslateTransform::create();
    TranslateTransform::set_x(&transform, x).unwrap();
    TranslateTransform::set_y(&transform, y).unwrap();
    element.set_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM), Value::Object(transform.clone())).unwrap();
    transform
}

fn frame(root: &support::TestRoot, tick: u64) {
    composition_target::prepare_frame(&root.content_root(), tick * 16_666_667).expect("frame");
}

fn listening_tree() -> (support::TestRoot, Element, Element) {
    let root = window_root();
    let grid = Grid::create();
    let child = Border::create();
    support::append_child(&grid, &child);
    listen(&child);
    root.set_content(&grid);
    frame(&root, 0);
    take_seen();
    (root, grid, child)
}

#[test]
fn a_transform_above_a_listener_raises_one_change() {
    let (root, grid, _) = listening_tree();
    translate(&grid, 23.0, 0.0);
    root.layout().unwrap();
    assert!(take_seen().is_empty(), "UpdateLayout must not consume a transform");
    assert!(composition_target::frame_status(&root.content_root(), 0).again);
    frame(&root, 1);
    let seen = take_seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].effective_viewport.x, -23.0);
    frame(&root, 2);
    assert!(take_seen().is_empty());
}

#[test]
fn the_own_transform_of_a_listener_counts() {
    let (root, _, child) = listening_tree();
    let transform = translate(&child, 0.0, 0.0);
    TranslateTransform::set_y(&transform, 14.0).unwrap();
    frame(&root, 1);
    assert_eq!(take_seen()[0].effective_viewport.y, -14.0);
}

#[test]
fn a_frame_in_another_window_leaves_the_change_pending() {
    let (root, grid, _) = listening_tree();
    let other = uno_element::ContentRoot::new();
    other.set_size(SizeF { width: 250.0, height: 200.0 });
    other.set_root_visual(Some(Border::create())).unwrap();
    composition_target::prepare_frame(&other, 0).unwrap();
    translate(&grid, 17.0, 0.0);
    composition_target::prepare_frame(&other, 1).unwrap();
    assert!(take_seen().is_empty());
    assert!(composition_target::frame_status(&root.content_root(), 1).again);
    frame(&root, 1);
    assert_eq!(take_seen()[0].effective_viewport.x, -17.0);
}

#[cfg(debug_assertions)]
use uno_element::layout_manager::viewport_counts;

#[test]
#[cfg(debug_assertions)]
fn a_transform_elsewhere_causes_no_walk() {
    let (root, grid, _) = listening_tree();
    let sibling = Border::create();
    support::append_child(&grid, &sibling);
    let transform = translate(&sibling, 0.0, 0.0);
    frame(&root, 1);
    let before = viewport_counts(&root.content_root());
    for tick in 2..12 {
        TranslateTransform::set_x(&transform, tick as f64).unwrap();
        frame(&root, tick);
        assert_eq!(viewport_counts(&root.content_root()), before);
    }
    assert!(take_seen().is_empty());
}

#[test]
#[cfg(debug_assertions)]
fn the_same_matrix_again_makes_no_note() {
    let (root, grid, _) = listening_tree();
    translate(&grid, 5.0, 0.0);
    frame(&root, 1);
    let before = viewport_counts(&root.content_root());
    translate(&grid, 5.0, 0.0);
    assert_eq!(viewport_counts(&root.content_root()), before);
    frame(&root, 2);
    assert_eq!(viewport_counts(&root.content_root()), before);
}

#[test]
#[cfg(debug_assertions)]
fn a_note_keeps_no_element_alive() {
    let (root, grid, _) = listening_tree();
    let sibling = Border::create();
    support::append_child(&grid, &sibling);
    frame(&root, 1);
    let transform = translate(&sibling, 0.0, 0.0);
    for x in 1..=1000 {
        TranslateTransform::set_x(&transform, f64::from(x)).unwrap();
    }
    assert_eq!(viewport_counts(&root.content_root()).1, 1);
    let weak = sibling.downgrade();
    let children = uno_element::Panel::children(&grid).unwrap();
    uno_element::UIElementCollection::remove_at(&children, 1).unwrap();
    drop(sibling);
    root.pump();
    assert!(weak.upgrade().is_none());
    frame(&root, 2);
    assert_eq!(viewport_counts(&root.content_root()).1, 0);
}

extern "C" fn move_again(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record(ctx, sender, args);
    let x = args.payload::<EffectiveViewportChangedEventArgs>().unwrap().effective_viewport.x;
    if x > -100.0 {
        translate(sender, 1.0 - x, 0.0);
    }
}

#[test]
fn a_handler_that_moves_the_transform_gets_one_walk_in_a_frame() {
    let root = window_root();
    let child = Border::create();
    UIElement::add_handler(&child, FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED, move_again,
        std::ptr::null_mut(), None, false);
    root.set_content(&child);
    // Rendering forces a second layout opportunity in the same frame.
    let token = composition_target::add_rendering_handler(|_, _| {}, 0);
    frame(&root, 0);
    composition_target::remove_rendering_handler(token);
    assert_eq!(take_seen().len(), 1);
    for tick in 1..=10 {
        assert!(composition_target::frame_status(&root.content_root(), tick).again);
        #[cfg(debug_assertions)]
        let before = viewport_counts(&root.content_root()).0;
        frame(&root, tick);
        let seen = take_seen();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].effective_viewport.x, -(tick as f64));
        #[cfg(debug_assertions)]
        assert_eq!(viewport_counts(&root.content_root()).0, before + 1);
    }
}
