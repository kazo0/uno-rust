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

/// A synthetic scroll container (a stand-in for ScrollViewer's presenter until 07-18): a Panel
/// that arranges its children at the negative scroll offset and reports its render bounds as
/// its viewport through the `scroller_viewport` hook, like WinUI's `IsScroller` elements.
pub mod scroller {
    use std::cell::Cell;

    use uno_base::Strong;
    use uno_element::{Panel, UIElement, UIElementCollection};
    use uno_meta::metadata_api::TypeIndex;
    use uno_meta::tables::TYPE_PANEL;
    use uno_props::{ClassVTable, DependencyObject, ScrollerViewport, Value};
    use uno_types::{RectF, SizeF};

    thread_local! {
        static OFFSET: Cell<(f32, f32)> = const { Cell::new((0.0, 0.0)) };
    }

    static SCROLLER_VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_PANEL),
        base: Some(Panel::class_vtable()),
        for_each_child: Some(for_each_child),
        measure_override: Some(measure),
        arrange_override: Some(arrange),
        scroller_viewport: Some(viewport),
        ..ClassVTable::EMPTY
    };

    pub fn create() -> Strong<DependencyObject> {
        OFFSET.with(|offset| offset.set((0.0, 0.0)));
        Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &SCROLLER_VTABLE)
    }

    /// Scrolls to `(x, y)`; the caller invalidates arrange, as a presenter does.
    pub fn set_offset(x: f32, y: f32) {
        OFFSET.with(|offset| offset.set((x, y)));
    }

    fn children(element: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        let Some(children) = Panel::children(element) else {
            return Vec::new();
        };
        (0..UIElementCollection::size(&children))
            .filter_map(|index| match UIElementCollection::get_at(&children, index) {
                Ok(Value::Object(child)) => Some(child),
                _ => None,
            })
            .collect()
    }

    fn for_each_child(element: &DependencyObject, f: &mut dyn FnMut(&Strong<DependencyObject>)) {
        for child in children(element) {
            f(&child);
        }
    }

    fn measure(element: &DependencyObject, _available: SizeF) -> SizeF {
        for child in children(element) {
            UIElement::measure(
                &child,
                SizeF {
                    width: f32::INFINITY,
                    height: f32::INFINITY,
                },
            );
        }
        SizeF::default()
    }

    fn arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
        let (x, y) = OFFSET.with(Cell::get);
        for child in children(element) {
            let desired = UIElement::desired_size(&child);
            UIElement::arrange(
                &child,
                RectF {
                    x: -x,
                    y: -y,
                    width: desired.width,
                    height: desired.height,
                },
            );
        }
        SizeF {
            width: final_size.width,
            height: final_size.height,
        }
    }

    fn viewport(element: &DependencyObject) -> Option<ScrollerViewport> {
        let size = UIElement::render_size(element);
        Some(ScrollerViewport {
            visible: RectF {
                x: 0.0,
                y: 0.0,
                width: size.width,
                height: size.height,
            },
        })
    }
}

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
    let scroller = scroller::create();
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

    scroller::set_offset(30.0, 0.0);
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
