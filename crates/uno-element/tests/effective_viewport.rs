//! Effective-viewport pass tests (LAYT-05): `FrameworkElement.EffectiveViewportChanged` raised by
//! the layout manager after arrange and before SizeChanged.
//!
//! Expectations come from WinUI's `CLayoutManager::UpdateLayout` (LayoutManager.cpp:346-388),
//! `CUIElement::ComputeEffectiveViewportChangedEventArgsAndNotifyLayoutManager`
//! (uielement.cpp:4673-4745) and the unidimensional helpers in UIElementLayout.cpp:14-185 at
//! 14364e6c. The synthetic scroller isolates the walk. The Uno cases use a real ScrollViewer.
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_EffectiveViewport.cs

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

// uno@2644c82a6f Given_FrameworkElement_EffectiveViewport.cs. Keep the most
// recent event for each subscriber across scrolls that leave its viewport unchanged.
use uno_element::scrolling::ScrollViewer;
use uno_element::{
    CompositeTransform, ContentControl, Control, ControlTemplate, RectangleGeometry,
    ScrollContentPresenter, StackPanel, TemplateFactory,
};
use uno_meta::tables::{
    PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE,
    PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_VERTICALSCROLLMODE,
    PROP_UIELEMENT_CLIP,
};

thread_local! {
    static VIEWPORTS: RefCell<[Option<Rect>; 3]> = const { RefCell::new([None; 3]) };
}

fn watch(elements: &[&Element]) {
    extern "C" fn changed(ctx: *mut c_void, _: &DependencyObject, args: &mut RoutedEventArgs) {
        let vp = args.payload::<EffectiveViewportChangedEventArgs>().unwrap().effective_viewport;
        VIEWPORTS.with_borrow_mut(|seen| seen[ctx as usize] = Some(vp));
    }

    VIEWPORTS.with_borrow_mut(|seen| seen.fill(None));
    for (i, element) in elements.iter().enumerate() {
        UIElement::add_handler(element, FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED, changed,
            i as *mut c_void, None, false);
    }
}

fn viewport(index: usize) -> Rect {
    VIEWPORTS.with_borrow(|seen| seen[index].expect("viewport event"))
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect { x, y, width, height }
}

fn load(content: &Element) -> support::TestRoot {
    let root = support::TestRoot::new(SizeF { width: 800.0, height: 800.0 }, 1.0);
    root.set_content(content);
    root.layout().unwrap();
    root.pump();
    root.layout().unwrap();
    root
}

fn scroll_axes(viewer: &Element, horizontal: bool, vertical: bool) {
    for (bar, mode, enabled) in [
        (PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, horizontal),
        (PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_VERTICALSCROLLMODE, vertical),
    ] {
        support::set_enum(viewer, bar, i64::from(enabled));
        support::set_enum(viewer, mode, i64::from(enabled));
    }
}

fn viewer(width: f64, height: f64, child: &Element) -> Element {
    let sv = ScrollViewer::create();
    let template = ControlTemplate::create(TemplateFactory::new(|cx| {
        let presenter = ScrollContentPresenter::create();
        cx.register_name("ScrollContentPresenter", &presenter).unwrap();
        let border = Border::create();
        cx.register_name("Root", &border).unwrap();
        Border::set_child(&border, Some(&presenter)).unwrap();
        border
    }));
    Control::set_template(&sv, Some(&template)).unwrap();
    ContentControl::set_content(&sv, Value::Object(child.clone())).unwrap();
    support::set_f64(&sv, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&sv, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    support::set_enum(&sv, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&sv, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    scroll_axes(&sv, true, true);
    sv
}

fn scroll(sv: &Element, x: f64, y: f64) {
    ScrollViewer::change_view_with_animation(sv, Some(x), Some(y), None, true).unwrap();
}

fn clip(element: &Element, bounds: Rect) {
    let geometry = RectangleGeometry::create();
    RectangleGeometry::set_rect(&geometry, bounds).unwrap();
    element.set_value(PropertyIndex(PROP_UIELEMENT_CLIP), Value::Object(geometry)).unwrap();
}

#[test]
fn evp_when_constrained() {
    let position = |align, size| match align {
        0 => 0.0,
        2 => 800.0 - size,
        _ => (800.0 - size) / 2.0,
    };
    for h in 0..4 {
        for v in 0..4 {
            for (width, height) in [(true, false), (false, true), (false, false)] {
                let border = Border::create();
                support::set_enum(&border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, h);
                support::set_enum(&border, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, v);
                if width {
                    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
                }
                if height {
                    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
                }
                watch(&[&border]);
                let _root = load(&border);
                let size = UIElement::render_size(&border);
                assert_eq!(viewport(0), rect(-position(h, f64::from(size.width)),
                    -position(v, f64::from(size.height)), 800.0, 800.0));
            }
        }
    }
}

#[test]
fn evp_when_unconstrained_clipped() {
    let border = Border::create();
    clip(&border, rect(50.0, 50.0, 100.0, 100.0));
    watch(&[&border]);
    let _root = load(&border);
    assert_eq!(viewport(0), rect(0.0, 0.0, 800.0, 800.0));
}

#[test]
fn evp_when_constrained_in_sv() {
    let child = placed_border(0.0, 0.0, 200.0, 200.0);
    let sv = viewer(100.0, 100.0, &child);
    watch(&[&child]);
    let root = load(&sv);
    assert_eq!(viewport(0), rect(0.0, 0.0, 100.0, 100.0));
    scroll(&sv, ScrollViewer::scrollable_width(&sv), ScrollViewer::scrollable_height(&sv));
    root.layout().unwrap();
    assert_eq!(viewport(0), rect(100.0, 100.0, 100.0, 100.0));
}

#[test]
fn evp_when_constrained_in_non_scrollable_sv() {
    for h in [false, true] {
        for v in [false, true] {
            let child = Border::create();
            support::set_f64(&child, PROP_FRAMEWORKELEMENT_WIDTH, 90.0);
            support::set_f64(&child, PROP_FRAMEWORKELEMENT_HEIGHT, 90.0);
            let sv = viewer(100.0, 100.0, &child);
            scroll_axes(&sv, h, v);
            watch(&[&child]);
            let _root = load(&sv);
            assert_eq!(viewport(0), rect(-5.0, -5.0, 100.0, 100.0), "h={h} v={v}");
        }
    }
}

#[test]
fn evp_when_nested_sv() {
    let child = placed_border(0.0, 0.0, 2048.0, 2048.0);
    let inner = viewer(1024.0, 1024.0, &child);
    support::set_thickness(&inner, PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness { left: 1024.0, top: 1024.0, right: 1024.0, bottom: 1024.0 });
    let border = Border::create();
    Border::set_child(&border, Some(&inner)).unwrap();
    let outer = viewer(512.0, 512.0, &border);
    watch(&[&outer, &inner, &child]);
    let root = load(&outer);
    let end = ScrollViewer::scrollable_width(&outer);
    assert_eq!(end, 2560.0);
    assert_eq!(ScrollViewer::scrollable_height(&outer), end);
    let check = |x: f64, y: f64, dx: f64, dy: f64, empty| {
        scroll(&outer, x, y);
        scroll(&inner, dx, dy);
        root.layout().unwrap();
        assert_eq!(viewport(0), rect(0.0, 0.0, 800.0, 800.0));
        assert_eq!(viewport(1), rect(x - 1024.0, y - 1024.0, 512.0, 512.0));
        let expected = if empty {
            rect(f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY)
        } else {
            let (left, top) = (x + dx - 1024.0, y + dy - 1024.0);
            rect(left.max(0.0), top.max(0.0), (512.0 + left).min(512.0), (512.0 + top).min(512.0))
        };
        assert_eq!(viewport(2), expected, "outer {x},{y} inner {dx},{dy}");
    };
    for x in [0.0, 1024.0, end - 1024.0, end] {
        for y in [0.0, 1024.0, end - 1024.0, end] {
            if x == 0.0 || y == 0.0 || x == end || y == end {
                check(x, y, 0.0, 0.0, true);
            } else {
                for (dx, dy) in [(0.0, 0.0), (0.0, 42.0), (42.0, 0.0), (42.0, 42.0)] {
                    check(x, y, dx, dy, false);
                    if dx + dy > 0.0 {
                        check(x - dx, y - dy, 0.0, 0.0, false);
                    }
                }
            }
        }
    }
}

#[test]
fn evp_when_items_in_sv() {
    let stack = StackPanel::create();
    support::set_f64(&stack, PROP_FRAMEWORKELEMENT_HEIGHT, 2048.0);
    support::set_enum(&stack, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&stack, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    let first = placed_border(0.0, 0.0, 100.0, 512.0);
    let second = placed_border(0.0, 0.0, 100.0, 512.0);
    support::append_child(&stack, &first);
    support::append_child(&stack, &second);
    let sv = viewer(512.0, 256.0, &stack);
    watch(&[&first, &second]);
    let root = load(&sv);
    for y in [0.0, 384.0, 768.0, ScrollViewer::scrollable_height(&sv)] {
        scroll(&sv, 0.0, y);
        root.layout().unwrap();
        assert_eq!(viewport(0), rect(0.0, y, 512.0, 256.0));
        assert_eq!(viewport(1), rect(0.0, y - 512.0, 512.0, 256.0));
    }
}

#[test]
fn evp_when_transform() {
    for x in [0.0, 1024.0] {
        for y in [0.0, 1024.0] {
            let parent = placed_border(0.0, 0.0, 512.0, 512.0);
            let child = placed_border(x, y, 100.0, 100.0);
            translate(&child, 50.0, 25.0);
            Border::set_child(&parent, Some(&child)).unwrap();
            watch(&[&child]);
            let _root = load(&parent);
            assert_eq!(viewport(0), rect(-x - 50.0, -y - 25.0, 800.0, 800.0));
        }
    }
}

fn viewports_before_and_after_scroll(grid: &Element, child: &Element) -> [Rect; 2] {
    support::set_f64(grid, PROP_FRAMEWORKELEMENT_HEIGHT, 1024.0);
    support::append_child(grid, child);
    let sv = viewer(512.0, 512.0, grid);
    watch(&[child]);
    let root = load(&sv);
    let before = viewport(0);
    scroll(&sv, 0.0, 512.0);
    root.layout().unwrap();
    [before, viewport(0)]
}

#[test]
fn evp_when_clipped_in_sv() {
    let grid = Grid::create();
    clip(&grid, rect(50.0, 50.0, 100.0, 100.0));
    assert_eq!(viewports_before_and_after_scroll(&grid, &Border::create()), [
        rect(0.0, 0.0, 512.0, 512.0),
        rect(0.0, 512.0, 512.0, 512.0),
    ]);
}

#[test]
fn evp_when_transform_in_sv() {
    let child = placed_border(0.0, 0.0, 100.0, 100.0);
    translate(&child, 50.0, 25.0);
    assert_eq!(viewports_before_and_after_scroll(&Grid::create(), &child), [
        rect(-50.0, -25.0, 512.0, 512.0),
        rect(-50.0, 487.0, 512.0, 512.0),
    ]);
}

#[test]
fn evp_when_transform_with_scaling_in_sv() {
    let child = placed_border(0.0, 0.0, 100.0, 100.0);
    let transform = CompositeTransform::create();
    CompositeTransform::set_translate_x(&transform, 50.0).unwrap();
    CompositeTransform::set_translate_y(&transform, 25.0).unwrap();
    CompositeTransform::set_scale_y(&transform, 2.0).unwrap();
    child.set_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM), Value::Object(transform)).unwrap();
    assert_eq!(viewports_before_and_after_scroll(&Grid::create(), &child), [
        rect(-50.0, -12.5, 512.0, 256.0),
        rect(-50.0, 243.5, 512.0, 256.0),
    ]);
}

#[test]
fn the_clip_of_a_scroller_cuts_the_viewport() {
    let child = placed_border(0.0, 0.0, 1000.0, 1000.0);
    let sv = viewer(200.0, 100.0, &child);
    clip(&sv, rect(20.0, 10.0, 250.0, 60.0));
    watch(&[&child]);
    let root = load(&sv);
    assert_eq!(viewport(0), rect(20.0, 10.0, 180.0, 60.0));
    let presenter = Control::get_template_child(&sv, "ScrollContentPresenter").unwrap();
    clip(&presenter, rect(0.0, 20.0, 150.0, 80.0));
    frame(&root, 1);
    assert_eq!(viewport(0), rect(20.0, 20.0, 130.0, 50.0));
    scroll(&sv, 125.0, 40.0);
    root.layout().unwrap();
    assert_eq!(viewport(0), rect(145.0, 60.0, 130.0, 50.0));
    let Value::Object(geometry) = sv.get_value(PropertyIndex(PROP_UIELEMENT_CLIP)) else { panic!("clip") };
    RectangleGeometry::set_rect(&geometry, rect(80.0, 30.0, 30.0, 40.0)).unwrap();
    frame(&root, 2);
    assert_eq!(viewport(0), rect(205.0, 70.0, 30.0, 40.0));
}

fn zoomed_page(list_view: bool) {
    use uno_element::repeater::{ItemsRepeater, StackLayout};
    use uno_element::selectors::list_view::ListView;
    use uno_element::{DataTemplate, ItemCollection, ItemsControl};
    use uno_meta::tables::{
        PROP_SCROLLVIEWER_MAXZOOMFACTOR, PROP_SCROLLVIEWER_MINZOOMFACTOR, PROP_SCROLLVIEWER_ZOOMMODE,
    };

    let list = if list_view { ListView::create() } else { ItemsRepeater::create() };
    let items = if list_view { ItemsControl::items(&list) } else { ItemCollection::create() };
    for index in 0..1000 {
        ItemCollection::append(&items, Value::Str(format!("Row {index}").into()));
    }
    if list_view {
        // No Fluent theme here. Give each generated ListViewItem its row height.
        use uno_meta::metadata_api::TypeIndex;
        use uno_meta::tables::TYPE_LISTVIEWITEM;
        use uno_styling::{Setter, SetterBaseCollection, Style};
        let style = Style::create_for_target(TypeIndex(TYPE_LISTVIEWITEM));
        let height = Setter::create_with(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(20.0));
        SetterBaseCollection::add(&Style::setters(&style), &height).unwrap();
        ItemsControl::set_item_container_style(&list, Some(&style)).unwrap();
    } else {
        let template = DataTemplate::create(TemplateFactory::new(|_| {
            let row = Border::create();
            support::set_f64(&row, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
            row
        }));
        ItemsRepeater::set_item_template(&list, Some(&template)).unwrap();
        ItemsRepeater::set_items_source(&list, Value::Object(items)).unwrap();
        ItemsRepeater::set_layout(&list, Some(&StackLayout::create())).unwrap();
    }
    let sv = viewer(200.0, 400.0, &list);
    scroll_axes(&sv, false, true);
    support::set_enum(&sv, PROP_SCROLLVIEWER_ZOOMMODE, 1);
    support::set_f64(&sv, PROP_SCROLLVIEWER_MINZOOMFACTOR, 0.5);
    support::set_f64(&sv, PROP_SCROLLVIEWER_MAXZOOMFACTOR, 4.0);
    let root = load(&sv);
    for zoom in [0.5, 1.0, 2.0, 4.0] {
        for offset in [0.0, 400.0, 3000.0] {
            ScrollViewer::change_view_with_animation(&sv, None, Some(offset), Some(zoom), true).unwrap();
            for _ in 0..8 {
                root.layout().unwrap();
                root.pump();
            }
            root.layout().unwrap();
            assert_eq!(ScrollViewer::zoom_factor(&sv), zoom);
            assert_eq!(ScrollViewer::vertical_offset(&sv), offset);
            let mut count = 0;
            let height = 20.0 * f64::from(zoom);
            for i in 0..1000 {
                let row = if list_view {
                    ItemsControl::container_from_index(&list, i)
                } else {
                    ItemsRepeater::try_get_element(&list, i as i32)
                };
                count += usize::from(row.is_some());
                let top = height * f64::from(i) - offset;
                if top < 400.0 && top + height > 0.0 {
                    let row = row.unwrap_or_else(|| panic!("missing row {i}, zoom {zoom}, offset {offset}"));
                    assert_eq!(UIElement::render_size(&row).height, 20.0);
                    let actual = UIElement::transform_to_visual(&row, None);
                    assert_eq!(actual.offset_y, top, "row {i}, zoom {zoom}, offset {offset}");
                    assert_eq!(actual.m22, f64::from(zoom));
                }
            }
            assert!(count < 200, "made {count} at zoom {zoom}, offset {offset}");
        }
    }
}

#[test]
fn a_repeater_in_a_zoomed_page_makes_what_is_visible() {
    zoomed_page(false);
}

#[test]
fn a_list_view_in_a_zoomed_page_makes_what_is_visible() {
    zoomed_page(true);
}
