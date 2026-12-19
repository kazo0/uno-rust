//! BringIntoView tests (LAYT-05): `UIElement::start_bring_into_view` and
//! `start_bring_into_view_with_options` raising the bubbling `BringIntoViewRequested` event.
//!
//! Expectations come from WinUI's `UIElement::StartBringIntoViewImpl` /
//! `StartBringIntoViewWithOptionsImpl` (UIElement_Partial.cpp:1677-1744),
//! `CUIElement::RaiseRequestBringIntoViewEvent` (uielement.cpp:6722-6760) and
//! `BringIntoViewOptions_Partial.cpp` at 14364e6c. Upstream tests that need a real ScrollViewer
//! (`Given_UIElement.BringIntoView`) are ported with ScrollViewer (07-18); the scroller here is
//! the synthetic class vtable in `support::scroller`.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH,
};
use uno_props::{DependencyObject, PropertyError};
use uno_types::{Rect, SizeF, Thickness};

use uno_element::routed_event_args::{BringIntoViewOptions, BringIntoViewRequestedEventArgs};
use uno_element::{Border, RoutedEventArgs, UIElement};

/// One handler call: (element, target element, target rect, horizontal ratio).
type Seen = (usize, usize, Rect, f64);

thread_local! {
    static SEEN: RefCell<Vec<Seen>> = const { RefCell::new(Vec::new()) };
}

fn addr(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn take_seen() -> Vec<Seen> {
    SEEN.with(|seen| std::mem::take(&mut *seen.borrow_mut()))
}

extern "C" fn record(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let payload = args
        .payload::<BringIntoViewRequestedEventArgs>()
        .expect("BringIntoViewRequested carries its args");
    let entry = (
        addr(sender),
        addr(&payload.target_element),
        payload.target_rect,
        payload.horizontal_alignment_ratio,
    );
    SEEN.with(|seen| seen.borrow_mut().push(entry));
    if !ctx.is_null() {
        args.set_handled(true);
    }
}

fn listen(element: &Strong<DependencyObject>, handle: bool) {
    let ctx = if handle { std::ptr::dangling_mut::<u8>().cast() } else { std::ptr::null_mut() };
    UIElement::add_handler(element, UIElement::BRING_INTO_VIEW_REQUESTED, record, ctx, None, false);
}

fn place(element: &DependencyObject, left: f64, top: f64, width: f64, height: f64) {
    support::set_enum(element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_f64(element, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(element, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    support::set_thickness(
        element,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left,
            top,
            right: 0.0,
            bottom: 0.0,
        },
    );
}

struct Scene {
    _root: support::TestRoot,
    outer: Strong<DependencyObject>,
    scroller: Strong<DependencyObject>,
    target: Strong<DependencyObject>,
}

/// outer Border > 200x100 scroller at (50, 50) > 100x50 target at content (150, 80).
fn scene() -> Scene {
    take_seen();
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    let outer = Border::create();
    let scroller = support::scroller::create();
    place(&scroller, 50.0, 50.0, 200.0, 100.0);
    let target = Border::create();
    place(&target, 150.0, 80.0, 100.0, 50.0);
    support::append_child(&scroller, &target);
    Border::set_child(&outer, Some(&scroller)).expect("set child");
    root.set_content(&outer);
    root.layout().expect("layout");
    Scene {
        _root: root,
        outer,
        scroller,
        target,
    }
}

fn target_rect() -> Rect {
    Rect {
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 50.0,
    }
}

#[test]
fn request_bubbles_and_is_retargeted_by_the_scroller() {
    let scene = scene();
    listen(&scene.target, false);
    listen(&scene.scroller, false);
    listen(&scene.outer, false);

    UIElement::start_bring_into_view(&scene.target);
    let seen = take_seen();
    let target = addr(&scene.target);
    let scroller = addr(&scene.scroller);
    let routed: Vec<(usize, usize, Rect)> = seen.iter().map(|entry| (entry.0, entry.1, entry.2)).collect();
    assert_eq!(
        routed,
        vec![
            (target, target, target_rect()),
            (scroller, target, target_rect()),
            (
                addr(&scene.outer),
                scroller,
                Rect {
                    x: 150.0,
                    y: 80.0,
                    width: 100.0,
                    height: 50.0,
                },
            ),
        ],
        "target space below the scroller, scroller space above it"
    );
    assert!(seen.iter().all(|entry| entry.3.is_nan()), "ratios stay unset by default");
    assert_eq!(support::scroller::override_calls(), 1, "OnBringIntoViewRequested ran on the scroller");
}

#[test]
fn handled_stops_bubbling() {
    let scene = scene();
    listen(&scene.target, true);
    listen(&scene.scroller, false);
    listen(&scene.outer, false);

    UIElement::start_bring_into_view(&scene.target);
    let seen = take_seen();
    assert_eq!(seen.len(), 1, "only the handler that marked it handled ran");
    assert_eq!(seen[0].0, addr(&scene.target));
    assert_eq!(support::scroller::override_calls(), 0, "class overrides skip a handled request");
}

#[test]
fn options_set_target_rect_and_clamp_ratios() {
    let scene = scene();
    listen(&scene.target, false);
    let options = BringIntoViewOptions {
        target_rect: Some(Rect {
            x: 10.0,
            y: 5.0,
            width: 20.0,
            height: 10.0,
        }),
        horizontal_alignment_ratio: 2.0,
        ..BringIntoViewOptions::default()
    };
    UIElement::start_bring_into_view_with_options(&scene.target, &options).expect("valid options");
    let seen = take_seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(
        seen[0].2,
        Rect {
            x: 10.0,
            y: 5.0,
            width: 20.0,
            height: 10.0,
        }
    );
    assert_eq!(seen[0].3, 1.0, "ratios clamp to [0, 1] (SetClampedAlignmentRatio)");
}

#[test]
fn non_finite_offsets_are_rejected_before_raising() {
    let scene = scene();
    listen(&scene.target, false);
    for options in [
        BringIntoViewOptions {
            horizontal_offset: f64::NAN,
            ..BringIntoViewOptions::default()
        },
        BringIntoViewOptions {
            vertical_offset: f64::INFINITY,
            ..BringIntoViewOptions::default()
        },
    ] {
        assert_eq!(
            UIElement::start_bring_into_view_with_options(&scene.target, &options),
            Err(PropertyError::InvalidValue)
        );
    }
    assert!(take_seen().is_empty(), "nothing is raised for rejected options");
}

#[test]
fn element_outside_a_live_tree_raises_nothing() {
    take_seen();
    let detached = Border::create();
    listen(&detached, false);
    UIElement::start_bring_into_view(&detached);
    assert!(take_seen().is_empty());
}
