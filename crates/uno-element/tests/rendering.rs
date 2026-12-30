//! `CompositionTarget.Rendering` and the phased-work hook in the frame pipeline (LAYT-05,
//! LAYT-04): winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp `CCoreServices::Tick` raises
//! Rendering after layout, lays out again, then runs phased work and lays out again.

mod support;

use std::cell::{Cell, RefCell};

use uno_anim::{DoubleAnimation, Storyboard};
use uno_base::Strong;
use uno_element::{Border, Canvas, FrameStatus, UIElement, composition_target, frame_status};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_DOUBLEANIMATION_TO, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_TIMELINE_BEGINTIME,
};
use uno_props::visual_sync::{clear_frame_request, request_frame};
use uno_props::{DependencyObject, StructValue, Value};
use uno_types::SizeF;

const MS: u64 = 1_000_000;

fn root_with_border() -> (support::TestRoot, Strong<DependencyObject>) {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        1.0,
    );
    let canvas = Canvas::create();
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    support::append_child(&canvas, &border);
    root.set_content(&canvas);
    (root, border)
}

thread_local! {
    static BORDER: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static SEEN: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

fn widen_border(_ctx: usize, rendering_time_ns: u64) {
    SEEN.with(|s| s.borrow_mut().push(rendering_time_ns));
    BORDER.with(|b| {
        let border = b.borrow().clone().expect("border");
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 120.0);
    });
}

#[test]
fn rendering_handler_runs_between_layout_passes() {
    let (root, border) = root_with_border();
    BORDER.with(|b| *b.borrow_mut() = Some(border.clone()));
    let token = composition_target::add_rendering_handler(widen_border, 0);

    composition_target::prepare_frame(&root.content_root(), 16 * MS).expect("frame");

    assert_eq!(SEEN.with(|s| s.borrow().clone()), vec![16 * MS]);
    // The handler's Width change is arranged in the same frame (second layout pass).
    assert_eq!(UIElement::render_size(&border).width, 120.0);
    composition_target::remove_rendering_handler(token);
    BORDER.with(|b| b.borrow_mut().take());
}

fn noop_handler(_ctx: usize, _rendering_time_ns: u64) {}

#[test]
fn rendering_subscriber_keeps_frames_flowing() {
    let (root, _border) = root_with_border();
    let content_root = root.content_root();
    composition_target::prepare_frame(&content_root, 0).expect("settle");
    assert!(!composition_target::prepare_frame(&content_root, MS).expect("idle"));

    let token = composition_target::add_rendering_handler(noop_handler, 0);
    assert!(composition_target::has_rendering_handlers());
    assert!(composition_target::prepare_frame(&content_root, 2 * MS).expect("subscribed"));

    composition_target::remove_rendering_handler(token);
    assert!(!composition_target::has_rendering_handlers());
    assert!(!composition_target::prepare_frame(&content_root, 3 * MS).expect("unsubscribed"));
}

thread_local! {
    static SELF_TOKEN: Cell<Option<composition_target::RenderingToken>> = const { Cell::new(None) };
    static FIRST_RUNS: Cell<u32> = const { Cell::new(0) };
    static SECOND_RUNS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

fn second_handler(_ctx: usize, rendering_time_ns: u64) {
    SECOND_RUNS.with(|s| s.borrow_mut().push(rendering_time_ns));
}

fn swapping_handler(_ctx: usize, _rendering_time_ns: u64) {
    FIRST_RUNS.with(|r| r.set(r.get() + 1));
    let second = composition_target::add_rendering_handler(second_handler, 0);
    SELF_TOKEN.with(|t| {
        composition_target::remove_rendering_handler(t.get().expect("own token"));
        t.set(Some(second));
    });
}

#[test]
fn subscription_changes_during_rendering_apply_next_frame() {
    let (root, _border) = root_with_border();
    let content_root = root.content_root();
    let token = composition_target::add_rendering_handler(swapping_handler, 0);
    SELF_TOKEN.with(|t| t.set(Some(token)));

    composition_target::prepare_frame(&content_root, 16 * MS).expect("frame 1");
    assert_eq!(FIRST_RUNS.with(Cell::get), 1);
    assert!(SECOND_RUNS.with(|s| s.borrow().is_empty()), "new handler waits a frame");

    composition_target::prepare_frame(&content_root, 32 * MS).expect("frame 2");
    assert_eq!(FIRST_RUNS.with(Cell::get), 1, "removed handler does not run again");
    assert_eq!(SECOND_RUNS.with(|s| s.borrow().clone()), vec![32 * MS]);

    composition_target::remove_rendering_handler(SELF_TOKEN.with(Cell::get).expect("token"));
}

thread_local! {
    /// (now_ns, budget_ns, Border width seen) per phased-work call.
    static PHASED_CALLS: RefCell<Vec<(u64, u64, f32)>> = const { RefCell::new(Vec::new()) };
    static PHASED_REMAINING: Cell<u32> = const { Cell::new(0) };
}

fn phased_work(_ctx: usize, now_ns: u64, budget_ns: u64) -> bool {
    let width = BORDER.with(|b| UIElement::render_size(b.borrow().as_ref().expect("border")).width);
    PHASED_CALLS.with(|c| c.borrow_mut().push((now_ns, budget_ns, width)));
    let remaining = PHASED_REMAINING.with(|r| {
        r.set(r.get().saturating_sub(1));
        r.get()
    });
    remaining > 0
}

#[test]
fn phased_work_runs_after_second_layout_with_budget() {
    let (root, border) = root_with_border();
    let content_root = root.content_root();
    BORDER.with(|b| *b.borrow_mut() = Some(border.clone()));
    let rendering = composition_target::add_rendering_handler(widen_border, 0);
    PHASED_REMAINING.with(|r| r.set(3));
    let work = composition_target::register_phased_work(phased_work, 0);

    assert!(composition_target::prepare_frame(&content_root, 16 * MS).expect("frame 1"));
    composition_target::remove_rendering_handler(rendering);
    // Work remains, so another frame is needed even without a Rendering subscriber.
    assert!(composition_target::prepare_frame(&content_root, 32 * MS).expect("frame 2"));
    // Work is done: the tree goes idle.
    assert!(!composition_target::prepare_frame(&content_root, 48 * MS).expect("frame 3"));

    let calls = PHASED_CALLS.with(|c| c.borrow().clone());
    // Frame 1 sees the Rendering handler's width already arranged (after the second pass).
    assert_eq!(calls[0], (16 * MS, 40_000_000, 120.0));
    assert_eq!(calls[1], (32 * MS, 40_000_000, 120.0));
    assert_eq!(calls.len(), 3, "a registered callback is called every frame");

    composition_target::unregister_phased_work(work);
    composition_target::prepare_frame(&content_root, 64 * MS).expect("frame 4");
    assert_eq!(PHASED_CALLS.with(|c| c.borrow().len()), 3, "unregistered work is not called");
    BORDER.with(|b| b.borrow_mut().take());
}

const AT_REST: FrameStatus = FrameStatus { again: false, wake_at_ns: None };
const NOW: FrameStatus = FrameStatus { again: true, wake_at_ns: None };

/// A tree whose first frame, at 0, has run.
fn settled_root() -> (support::TestRoot, Strong<DependencyObject>) {
    let (root, border) = root_with_border();
    composition_target::prepare_frame(&root.content_root(), 0).expect("settle");
    (root, border)
}

/// Begins a fade of `target` that waits `begin_ms`, and runs the frame at `now_ns` that starts its clock.
fn begin_fade(root: &support::TestRoot, target: &Strong<DependencyObject>, begin_ms: i64, now_ns: u64) {
    let animation = DoubleAnimation::create();
    for (property, value) in [
        (PROP_DOUBLEANIMATION_TO, Value::F64(0.0)),
        (PROP_TIMELINE_BEGINTIME, Value::Struct(StructValue::TimeSpan(begin_ms * 10_000))),
    ] {
        animation.set_value(PropertyIndex(property), value).expect("set");
    }
    Storyboard::set_target(&animation, target).expect("target");
    Storyboard::set_target_property(&animation, "Opacity").expect("target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("child");
    Storyboard::begin(&storyboard).expect("begin");
    assert!(composition_target::prepare_frame(&root.content_root(), now_ns).expect("frame"));
}

#[test]
fn frame_status_of_a_tree_at_rest_is_empty() {
    let (root, _border) = settled_root();
    assert_eq!(frame_status(&root.content_root(), MS), AT_REST);
}

#[test]
fn frame_status_asks_again_for_a_rendering_handler() {
    let (root, _border) = settled_root();
    let token = composition_target::add_rendering_handler(noop_handler, 0);
    assert_eq!(frame_status(&root.content_root(), MS), NOW);
    composition_target::remove_rendering_handler(token);
    assert_eq!(frame_status(&root.content_root(), MS), AT_REST);
}

#[test]
fn frame_status_asks_again_for_a_requested_frame() {
    let (root, _border) = settled_root();
    request_frame();
    assert_eq!(frame_status(&root.content_root(), MS), NOW);
    assert_eq!(frame_status(&root.content_root(), MS), NOW, "asking changes nothing");
}

#[test]
fn frame_status_asks_again_for_layout_that_is_not_clean() {
    let (root, border) = settled_root();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    // Only the layout is left to ask for the frame.
    clear_frame_request();
    assert_eq!(frame_status(&root.content_root(), MS), NOW);
}

#[test]
fn frame_status_asks_again_for_a_storyboard_that_runs() {
    let (root, border) = settled_root();
    begin_fade(&root, &border, 0, MS);
    clear_frame_request();
    assert_eq!(frame_status(&root.content_root(), MS), NOW);
}

#[test]
fn frame_status_gives_the_start_of_a_storyboard_that_waits() {
    let (root, border) = settled_root();
    begin_fade(&root, &border, 2000, 16 * MS);
    let start = 2016 * MS;
    let content_root = root.content_root();
    let waits = FrameStatus { again: false, wake_at_ns: Some(start) };
    assert_eq!(frame_status(&content_root, 16 * MS), waits);
    assert_eq!(frame_status(&content_root, start - 1), waits);
    assert_eq!(frame_status(&content_root, start), NOW);
    assert_eq!(frame_status(&content_root, start + MS), NOW);
    // A frame that is needed now does not hide the later one.
    request_frame();
    assert_eq!(frame_status(&content_root, 16 * MS), FrameStatus { again: true, ..waits });
}
