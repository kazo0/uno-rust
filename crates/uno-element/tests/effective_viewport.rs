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
