//! ScrollViewer scroll anchoring and scroll chaining (LAYT-05): the ported Uno
//! `Given_ScrollViewer_Anchoring`, `Given_ScrollViewer_AnchoringAllocations` and
//! `Given_ScrollViewer_ScrollChaining` rows, and the touch chaining rows of `Given_ScrollViewer`.
//!
//! The ScrollViewer template is the code-built copy of the Fluent layout `tests/scroll_viewer.rs`
//! uses. Upstream's `await WaitForIdle()` / `ScrollToVerticalAsync` become a layout pass and a pump.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.Anchoring.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.ScrollChaining.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/ScrollViewerTests/Given_ScrollViewer_Anchoring.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/ScrollViewerTests/Given_ScrollViewer_AnchoringAllocations.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/ScrollViewerTests/Given_ScrollViewer_ScrollChaining.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::repeater::{ItemsRepeater, ItemsSourceView, StackLayout};
use uno_element::scrolling::{
    AnchorRequestedEventArgs, IScrollAnchorProvider, ScrollViewer, ScrollViewerViewChangedEventArgs,
    scroll_viewer_anchoring,
};
use uno_element::{
    Border, CompositeTransform, ContentControl, Control, ControlTemplate, DataTemplate, Grid, Panel, RoutedEventArgs,
    ScrollContentPresenter, StackPanel, TemplateContext, TemplateFactory, TextBlock, UIElement, UIElementCollection,
    prepare_frame, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_CHILD, PROP_COMPOSITETRANSFORM_ROTATION, PROP_COMPOSITETRANSFORM_SCALEX,
    PROP_COMPOSITETRANSFORM_TRANSLATEX, PROP_COMPOSITETRANSFORM_TRANSLATEY, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_SCROLLVIEWER_EXTENTHEIGHT, PROP_SCROLLVIEWER_HORIZONTALANCHORRATIO,
    PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE,
    PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, PROP_SCROLLVIEWER_ISVERTICALSCROLLCHAININGENABLED,
    PROP_SCROLLVIEWER_VERTICALANCHORRATIO, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_VERTICALSCROLLMODE, PROP_STACKPANEL_ORIENTATION, PROP_TEXTBLOCK_TEXT,
    PROP_UIELEMENT_RENDERTRANSFORM, PROP_UIELEMENT_RENDERTRANSFORMORIGIN, PROP_UIELEMENT_VISIBILITY, TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Point, Rect, SizeF, Thickness};

/// One 60 Hz frame of pump time.
const FRAME_NS: u64 = 16_666_667;
const ITEM_HEIGHT: f64 = 100.0;
const ITEM_COUNT: usize = 20;
const VIEWPORT_SIZE: f64 = 300.0;

fn set(element: &DependencyObject, property: u32, value: Value) {
    element.set_value(PropertyIndex(property), value).expect("property");
}

fn size(element: &DependencyObject, width: f64, height: f64) {
    if !width.is_nan() {
        set(element, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width));
    }
    if !height.is_nan() {
        set(element, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(height));
    }
}

/// The Fluent template's layout: `Root` > Grid > `ScrollContentPresenter`.
fn scroll_viewer_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("Root", &root).expect("Root");
    let grid = Grid::create();
    let presenter = ScrollContentPresenter::create();
    cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
    support::append_child(&grid, &presenter);
    Border::set_child(&root, Some(&grid)).expect("child");
    root
}

/// A templated ScrollViewer of the given size at the window's top-left corner.
fn scroll_viewer(width: f64, height: f64, content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let sv = ScrollViewer::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLVIEWER), TemplateFactory::new(scroll_viewer_template));
    Control::set_template(&sv, Some(&template)).expect("template");
    ContentControl::set_content(&sv, Value::Object(content.clone())).expect("content");
    size(&sv, width, height);
    set(&sv, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&sv, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    sv
}

fn border(width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    set(&border, PROP_BORDER_BACKGROUND, Value::Object(SolidColorBrush::from_string("#FFADD8E6").expect("brush")));
    size(&border, width, height);
    border
}

fn load(content: &Strong<DependencyObject>) -> support::TestRoot {
    let root = support::TestRoot::new(SizeF { width: 800.0, height: 800.0 }, 1.0);
    root.set_content(content);
    idle(&root);
    root
}

/// `WaitForIdle`: a layout pass, the dispatcher, and another layout pass.
fn idle(root: &support::TestRoot) {
    root.layout().expect("layout");
    root.pump();
    root.layout().expect("layout");
}

/// Upstream's `BuildVertical`: 20 bordered items of `item_height` in a vertical StackPanel, in a
/// 250 x 300 ScrollViewer.
fn build_vertical() -> (Strong<DependencyObject>, Strong<DependencyObject>, Vec<Strong<DependencyObject>>) {
    let panel = StackPanel::create();
    let items: Vec<_> = (0..ITEM_COUNT).map(|_| border(200.0, ITEM_HEIGHT)).collect();
    for item in &items {
        support::append_child(&panel, item);
    }
    let sv = scroll_viewer(250.0, VIEWPORT_SIZE, &panel);
    (sv, panel, items)
}

/// `ScrollToVerticalAsync`: an immediate `ChangeView`, then idle.
fn scroll_to_vertical(root: &support::TestRoot, sv: &Strong<DependencyObject>, offset: f64) {
    let _ = ScrollViewer::change_view_with_animation(sv, None, Some(offset), None, true).expect("finite");
    idle(root);
}

fn insert_child(panel: &Strong<DependencyObject>, index: u32, child: &Strong<DependencyObject>) {
    let children = Panel::children(panel).expect("children");
    UIElementCollection::insert_at(&children, index, Value::Object(child.clone())).expect("insert");
}

/// `TransformToVisual(sv).TransformPoint(0, 0).Y`.
fn y_in(element: &Strong<DependencyObject>, sv: &Strong<DependencyObject>) -> f64 {
    UIElement::transform_to_visual(element, Some(sv)).offset_y
}

fn same(a: Option<Strong<DependencyObject>>, b: &Strong<DependencyObject>) -> bool {
    a.is_some_and(|a| a.ptr_eq(b))
}

fn frames(root: &support::TestRoot, now: &mut u64, count: usize) {
    for _ in 0..count {
        *now += FRAME_NS;
        prepare_frame(&root.content_root(), *now).expect("frame");
        root.pump_at(*now);
    }
}

// ---- Task 1 tracer ----

/// Content scrolled to 300 with `VerticalAnchorRatio` 0: inserting a 100 px element at the top
/// keeps the anchor at the same viewport position, and `VerticalOffset` grows by 100.
#[test]
fn tracer_insert_above_anchor_keeps_it_in_place() {
    let (sv, panel, items) = build_vertical();
    set(&sv, PROP_SCROLLVIEWER_VERTICALANCHORRATIO, Value::F64(0.0));
    let root = load(&sv);
    for item in &items {
        ScrollViewer::register_anchor_candidate(&sv, item);
    }
    scroll_to_vertical(&root, &sv, 300.0);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 300.0);

    let anchor = ScrollViewer::current_anchor(&sv).expect("an anchor at offset 300");
    assert!(same(Some(anchor.clone()), &items[3]), "the candidate at the viewport's top edge is the anchor");
    let before = y_in(&anchor, &sv);

    insert_child(&panel, 0, &border(200.0, 100.0));
    idle(&root);

    assert_eq!(ScrollViewer::vertical_offset(&sv), 400.0, "the offset follows the 100 px inserted above");
    assert_eq!(y_in(&anchor, &sv), before, "the anchor stays where it was in the viewport");
}

// ---- Task 2: touch scroll chaining over the direct-manipulation handoff ----

fn send(root: &support::TestRoot, event: InputEvent<'_>) {
    window_input(&root.content_root(), &event).expect("valid input event");
}

/// A touch contact event at `ts_ms` of input time.
fn touch(kind: InputKind, x: f64, y: f64, ts_ms: f64) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if kind != InputKind::PointerUp {
        flags |= UNO_INPUT_FLAG_IN_CONTACT;
    }
    let event = InputEvent::new(kind, (ts_ms * 1_000_000.0) as u64)
        .with_pointer(1, PointerDeviceKind::Touch, x, y)
        .with_flags(flags);
    if kind == InputKind::PointerUp { event } else { event.with_pressure(1.0) }
}

/// A finger drag from `(x, from_y)` to `(x, to_y)` in `steps` moves `step_ms` apart, lifted
/// `rest_ms` after the last move.
fn drag(root: &support::TestRoot, (x, from_y, to_y): (f64, f64, f64), steps: u32, (start_ms, step_ms, rest_ms): (f64, f64, f64)) {
    send(root, touch(InputKind::PointerDown, x, from_y, start_ms));
    for i in 1..=steps {
        let y = from_y + (to_y - from_y) * f64::from(i) / f64::from(steps);
        send(root, touch(InputKind::PointerMove, x, y, start_ms + step_ms * f64::from(i)));
    }
    send(root, touch(InputKind::PointerUp, x, to_y, start_ms + step_ms * f64::from(steps) + rest_ms));
}

/// Runs frames until no fling and no posted work is left on any of `scroll_viewers`.
fn settle(root: &support::TestRoot, now: &mut u64, scroll_viewers: &[&Strong<DependencyObject>]) {
    let mut count = 0;
    loop {
        frames(root, now, 1);
        count += 1;
        if !scroll_viewers.iter().any(|sv| ScrollViewer::is_fling_running(sv)) && !root.has_posted_work() {
            return;
        }
        assert!(count < 1200, "the motion never settled");
    }
}

/// Upstream's touch chaining fixture: a 100 x 250 parent ScrollViewer whose content is a
/// 100 x 500 child ScrollViewer on a 90 x 1000 Border.
fn nested_touch(inertia: bool) -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
    let child = scroll_viewer(100.0, 500.0, &border(90.0, 1000.0));
    let parent = scroll_viewer(100.0, 250.0, &child);
    for sv in [&parent, &child] {
        set(sv, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, Value::Bool(inertia));
    }
    let root = load(&parent);
    (root, parent, child)
}

/// `Given_ScrollViewer.When_TouchScrollDown_Then_Chain`: a 1000 px drag scrolls the child to its
/// end, then the remainder scrolls the parent to its end.
#[test]
fn when_touch_scroll_down_then_chain() {
    let (root, parent, child) = nested_touch(false);
    assert_eq!(ScrollViewer::vertical_offset(&parent), 0.0);
    assert_eq!(ScrollViewer::vertical_offset(&child), 0.0);
    let (parent_end, child_end) = (ScrollViewer::scrollable_height(&parent), ScrollViewer::scrollable_height(&child));
    assert_eq!((parent_end, child_end), (250.0, 500.0));

    drag(&root, (50.0, 125.0, 125.0 - 1000.0), 50, (1000.0, 16.0, 100.0));
    let mut now = 0;
    settle(&root, &mut now, &[&parent, &child]);

    assert!((ScrollViewer::vertical_offset(&parent) - parent_end).abs() < 1.0, "parent {}", ScrollViewer::vertical_offset(&parent));
    assert!((ScrollViewer::vertical_offset(&child) - child_end).abs() < 1.0, "child {}", ScrollViewer::vertical_offset(&child));
}

/// The inner ScrollViewer opts out of vertical chaining: a drag past its end stops there.
#[test]
fn when_touch_scroll_chaining_disabled_then_drag_stops_at_inner() {
    let (root, parent, child) = nested_touch(false);
    set(&child, PROP_SCROLLVIEWER_ISVERTICALSCROLLCHAININGENABLED, Value::Bool(false));
    drag(&root, (50.0, 125.0, 125.0 - 1000.0), 50, (1000.0, 16.0, 100.0));
    let mut now = 0;
    settle(&root, &mut now, &[&parent, &child]);
    assert_eq!(ScrollViewer::vertical_offset(&child), 500.0);
    assert_eq!(ScrollViewer::vertical_offset(&parent), 0.0, "the opted-out child absorbs the remainder");
}

/// `Given_ScrollViewer.When_TouchScrollDownWithInertia_Then_DoNotChainInertia`: the child claims
/// the fling and coasts to its end; the parent does not move.
#[test]
fn when_touch_scroll_down_with_inertia_then_do_not_chain_inertia() {
    let (root, parent, child) = nested_touch(true);
    let child_end = ScrollViewer::scrollable_height(&child);
    drag(&root, (50.0, 125.0, 125.0 - 300.0), 1, (1000.0, 1.0, 0.0));
    let mut now = 0;
    settle(&root, &mut now, &[&parent, &child]);
    assert!((ScrollViewer::vertical_offset(&child) - child_end).abs() < 1.0, "the child should coast to its end, got {}", ScrollViewer::vertical_offset(&child));
    assert_eq!(ScrollViewer::vertical_offset(&parent), 0.0);
}

/// `Given_ScrollViewer.When_TouchScrollDownWithInertiaOnNonScrollable_Then_ParentReceiveInertia`:
/// with the child already at its end, the drag scrolls the parent, and the parent (not the child)
/// claims the fling and coasts to its end. Upstream `[Ignore]`s this under injected pointers; the
/// port runs it on pump time.
#[test]
fn when_touch_scroll_down_with_inertia_on_non_scrollable_then_parent_receive_inertia() {
    let (root, parent, child) = nested_touch(true);
    let parent_end = ScrollViewer::scrollable_height(&parent);
    let _ = ScrollViewer::change_view_with_animation(&child, None, Some(ScrollViewer::scrollable_height(&child)), None, true);
    idle(&root);
    let child_at_end = ScrollViewer::vertical_offset(&child);

    send(&root, touch(InputKind::PointerDown, 50.0, 125.0, 1000.0));
    send(&root, touch(InputKind::PointerMove, 50.0, 75.0, 1001.0));
    send(&root, touch(InputKind::PointerMove, 50.0, 25.0, 1002.0));
    root.pump();
    // The move that crosses the start threshold is absorbed (Uno #20473); the next 50 px chain
    // through the child (at its end) to the parent.
    assert!((ScrollViewer::vertical_offset(&parent) - 50.0).abs() < 1.0, "inertia has not kicked in yet: {}", ScrollViewer::vertical_offset(&parent));

    send(&root, touch(InputKind::PointerUp, 50.0, 25.0, 1003.0));
    let mut now = 0;
    settle(&root, &mut now, &[&parent, &child]);
    assert!((ScrollViewer::vertical_offset(&parent) - parent_end).abs() < 1.0, "parent {}", ScrollViewer::vertical_offset(&parent));
    assert_eq!(ScrollViewer::vertical_offset(&child), child_at_end);
}

// ---- Given_ScrollViewer_Anchoring ----

/// Upstream's `BuildHorizontal`: 20 items 100 wide in a horizontal StackPanel, in a 300 x 250
/// horizontally scrolling ScrollViewer.
fn build_horizontal() -> (Strong<DependencyObject>, Strong<DependencyObject>, Vec<Strong<DependencyObject>>) {
    let panel = StackPanel::create();
    set(&panel, PROP_STACKPANEL_ORIENTATION, Value::Enum(1));
    let items: Vec<_> = (0..ITEM_COUNT).map(|_| border(100.0, 200.0)).collect();
    for item in &items {
        support::append_child(&panel, item);
    }
    let sv = scroll_viewer(VIEWPORT_SIZE, 250.0, &panel);
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(1)); // Auto
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(1)); // Enabled
    set(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, Value::Enum(0)); // Disabled
    set(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLMODE, Value::Enum(0)); // Disabled
    (sv, panel, items)
}

type Fixture = (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>, Vec<Strong<DependencyObject>>);

/// `BuildVertical` with `VerticalAnchorRatio` 0.5, loaded, every item registered.
fn centred_vertical() -> Fixture {
    let (sv, panel, items) = build_vertical();
    set(&sv, PROP_SCROLLVIEWER_VERTICALANCHORRATIO, Value::F64(0.5));
    let root = load(&sv);
    for item in &items {
        ScrollViewer::register_anchor_candidate(&sv, item);
    }
    (root, sv, panel, items)
}

fn invalidate_arrange_and_idle(root: &support::TestRoot, sv: &Strong<DependencyObject>) {
    UIElement::invalidate_arrange(sv);
    idle(root);
}

#[test]
fn anchor_ratios_default_is_zero() {
    let sv = ScrollViewer::create();
    // WinUI: "A normalized value (0.0 to 1.0). The default is 0.0."
    assert_eq!(sv.get_value(PropertyIndex(PROP_SCROLLVIEWER_HORIZONTALANCHORRATIO)), Value::F64(0.0));
    assert_eq!(sv.get_value(PropertyIndex(PROP_SCROLLVIEWER_VERTICALANCHORRATIO)), Value::F64(0.0));
    // The values come from the property metadata, not a local value set by the constructor.
    assert_eq!(sv.read_local_value(PropertyIndex(PROP_SCROLLVIEWER_HORIZONTALANCHORRATIO)), uno_props::LocalValue::Unset);
    assert_eq!(sv.read_local_value(PropertyIndex(PROP_SCROLLVIEWER_VERTICALANCHORRATIO)), uno_props::LocalValue::Unset);
}

#[test]
fn current_anchor_null_when_no_ratios() {
    let (sv, _panel, items) = build_vertical();
    let root = load(&sv);
    for item in &items {
        ScrollViewer::register_anchor_candidate(&sv, item);
    }
    idle(&root);
    // With the default 0.0 ratios at the near edge the edge itself is the anchor.
    assert!(ScrollViewer::current_anchor(&sv).is_none(), "CurrentAnchor should be null at the near edge with the default 0.0 ratios.");
}

#[test]
fn current_anchor_null_when_no_candidates() {
    let (sv, _panel, _items) = build_vertical();
    set(&sv, PROP_SCROLLVIEWER_VERTICALANCHORRATIO, Value::F64(0.5));
    let _root = load(&sv);
    assert!(ScrollViewer::current_anchor(&sv).is_none(), "CurrentAnchor should be null when no candidates are registered.");
}

#[test]
fn current_anchor_selects_closest_candidate_vertical() {
    let (root, sv, _panel, items) = centred_vertical();
    // Offset 400: viewport [400, 700], centre 550 inside items[5] (500..600).
    scroll_to_vertical(&root, &sv, 400.0);
    assert!(same(ScrollViewer::current_anchor(&sv), &items[5]));
}

#[test]
fn current_anchor_selects_closest_candidate_horizontal() {
    let (sv, _panel, items) = build_horizontal();
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALANCHORRATIO, Value::F64(0.5));
    let root = load(&sv);
    for item in &items {
        ScrollViewer::register_anchor_candidate(&sv, item);
    }
    let _ = ScrollViewer::change_view_with_animation(&sv, Some(400.0), None, None, true).expect("finite");
    idle(&root);
    assert_eq!(ScrollViewer::horizontal_offset(&sv), 400.0);
    assert!(same(ScrollViewer::current_anchor(&sv), &items[5]));
}

#[test]
fn current_anchor_updates_on_scroll() {
    let (root, sv, _panel, items) = centred_vertical();
    scroll_to_vertical(&root, &sv, 400.0);
    invalidate_arrange_and_idle(&root, &sv);
    let first = ScrollViewer::current_anchor(&sv).expect("first");
    scroll_to_vertical(&root, &sv, 1000.0);
    invalidate_arrange_and_idle(&root, &sv);
    let second = ScrollViewer::current_anchor(&sv).expect("second");
    assert!(!first.ptr_eq(&second), "CurrentAnchor should change as the viewport moves.");
    assert!(second.ptr_eq(&items[11]), "At offset 1000, centre 1150 is items[11] (1100..1200).");
}

#[test]
fn register_unregister_roundtrip() {
    let (root, sv, _panel, items) = centred_vertical();
    ScrollViewer::unregister_anchor_candidate(&sv, &items[5]);
    scroll_to_vertical(&root, &sv, 400.0);
    let anchor = ScrollViewer::current_anchor(&sv);
    assert!(!same(anchor.clone(), &items[5]), "Unregistered item should not be chosen.");
    assert!(same(anchor.clone(), &items[4]) || same(anchor, &items[6]));
}

#[test]
fn register_duplicate_allowed_unregister_removes_one() {
    let (sv, _panel, items) = build_vertical();
    set(&sv, PROP_SCROLLVIEWER_VERTICALANCHORRATIO, Value::F64(0.5));
    let root = load(&sv);
    for _ in 0..3 {
        ScrollViewer::register_anchor_candidate(&sv, &items[5]);
    }
    ScrollViewer::unregister_anchor_candidate(&sv, &items[5]);
    scroll_to_vertical(&root, &sv, 400.0);
    invalidate_arrange_and_idle(&root, &sv);
    assert!(
        same(ScrollViewer::current_anchor(&sv), &items[5]),
        "Register does not dedup; a single Unregister after triple-register still leaves the item as a candidate."
    );
    ScrollViewer::unregister_anchor_candidate(&sv, &items[5]);
    ScrollViewer::unregister_anchor_candidate(&sv, &items[5]);
    invalidate_arrange_and_idle(&root, &sv);
    assert!(ScrollViewer::current_anchor(&sv).is_none(), "After as many Unregisters as Registers, no candidate remains.");
}

#[derive(Default)]
struct AnchorRequestedLog {
    raised: usize,
    seen_candidates: Vec<Strong<DependencyObject>>,
    /// Set as `e.Anchor` by the handler.
    override_anchor: Option<Strong<DependencyObject>>,
    /// Removed from `e.AnchorCandidates` by the handler.
    remove: Vec<Strong<DependencyObject>>,
}

thread_local! {
    static ANCHOR_REQUESTED: RefCell<AnchorRequestedLog> = RefCell::new(AnchorRequestedLog::default());
    static VIEW_CHANGED: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn on_anchor_requested(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let payload = args.payload_mut::<AnchorRequestedEventArgs>().expect("AnchorRequested args");
    ANCHOR_REQUESTED.with(|log| {
        let mut log = log.borrow_mut();
        log.raised += 1;
        log.seen_candidates = payload.anchor_candidates.clone();
        if let Some(anchor) = &log.override_anchor {
            payload.anchor = Some(anchor.clone());
        }
        for removed in &log.remove {
            payload.anchor_candidates.retain(|candidate| !candidate.ptr_eq(removed));
        }
    });
}

fn subscribe_anchor_requested(sv: &Strong<DependencyObject>, log: AnchorRequestedLog) {
    ANCHOR_REQUESTED.with(|cell| *cell.borrow_mut() = log);
    UIElement::add_handler(sv, ScrollViewer::ANCHOR_REQUESTED, on_anchor_requested, std::ptr::null_mut(), None, false);
}

#[test]
fn anchor_requested_raised_with_candidates() {
    let (sv, _panel, items) = build_vertical();
    set(&sv, PROP_SCROLLVIEWER_VERTICALANCHORRATIO, Value::F64(0.5));
    let root = load(&sv);
    ScrollViewer::register_anchor_candidate(&sv, &items[3]);
    ScrollViewer::register_anchor_candidate(&sv, &items[7]);
    subscribe_anchor_requested(&sv, AnchorRequestedLog::default());
    scroll_to_vertical(&root, &sv, 400.0);
    let _ = ScrollViewer::current_anchor(&sv);
    ANCHOR_REQUESTED.with(|log| {
        let log = log.borrow();
        assert!(log.raised > 0, "AnchorRequested should have fired.");
        assert!(log.seen_candidates.iter().any(|c| c.ptr_eq(&items[3])));
        assert!(log.seen_candidates.iter().any(|c| c.ptr_eq(&items[7])));
    });
}

#[test]
fn anchor_requested_handler_override_anchor() {
    let (root, sv, _panel, items) = centred_vertical();
    subscribe_anchor_requested(&sv, AnchorRequestedLog { override_anchor: Some(items[0].clone()), ..Default::default() });
    scroll_to_vertical(&root, &sv, 400.0);
    assert!(same(ScrollViewer::current_anchor(&sv), &items[0]), "Handler override via e.Anchor should take precedence.");
}

#[test]
fn anchor_requested_handler_can_modify_candidates() {
    let (root, sv, _panel, items) = centred_vertical();
    let remove = vec![items[5].clone(), items[4].clone(), items[6].clone()];
    subscribe_anchor_requested(&sv, AnchorRequestedLog { remove, ..Default::default() });
    scroll_to_vertical(&root, &sv, 400.0);
    let anchor = ScrollViewer::current_anchor(&sv);
    for removed in [4, 5, 6] {
        assert!(!same(anchor.clone(), &items[removed]));
    }
    assert!(same(anchor.clone(), &items[3]) || same(anchor, &items[7]));
}

#[test]
fn anchoring_preserves_position_on_content_grow_above() {
    let (root, sv, panel, _items) = centred_vertical();
    scroll_to_vertical(&root, &sv, 400.0);
    invalidate_arrange_and_idle(&root, &sv);
    let anchor = ScrollViewer::current_anchor(&sv).expect("anchor");
    let before = y_in(&anchor, &sv);
    insert_child(&panel, 0, &border(200.0, 100.0));
    invalidate_arrange_and_idle(&root, &sv);
    assert!((y_in(&anchor, &sv) - before).abs() <= 2.0, "Anchor's Y position within the viewport should be preserved.");
}

/// Upstream clears the intents (as a touch press does) and moves the presenter as touch; here a
/// real touch contact does both: the press clears the intents, content grows above the anchor
/// while the finger is down, and the drag that follows must not be pulled back to the anchoring
/// shift once the contact ends.
#[test]
fn when_anchoring_shift_during_touch_then_touch_offset_holds() {
    let (root, sv, panel, _items) = centred_vertical();
    set(&sv, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, Value::Bool(false));
    scroll_to_vertical(&root, &sv, 400.0);

    send(&root, touch(InputKind::PointerDown, 100.0, 290.0, 1000.0));
    insert_child(&panel, 0, &border(200.0, 100.0));
    idle(&root);
    let anchored = ScrollViewer::vertical_offset(&sv);
    assert!((anchored - 500.0).abs() <= 2.0, "Anchoring should have compensated the 100px inserted above ({anchored}).");

    for (i, y) in [280.0, 200.0, 120.0, 40.0].into_iter().enumerate() {
        send(&root, touch(InputKind::PointerMove, 100.0, y, 1016.0 + 16.0 * i as f64));
    }
    send(&root, touch(InputKind::PointerUp, 100.0, 40.0, 1200.0));
    idle(&root);
    let dragged = ScrollViewer::vertical_offset(&sv);
    assert!(dragged > anchored + 200.0, "the drag scrolled ({dragged})");

    UIElement::invalidate_measure(&sv);
    idle(&root);
    assert!(
        (ScrollViewer::vertical_offset(&sv) - dragged).abs() <= 2.0,
        "The anchoring shift to {anchored} must not be replayed as a programmatic intent once the touch motion ends."
    );
}

#[test]
fn anchoring_preserves_position_on_content_shrink_above() {
    let (root, sv, panel, items) = centred_vertical();
    scroll_to_vertical(&root, &sv, 400.0);
    invalidate_arrange_and_idle(&root, &sv);
    let anchor = ScrollViewer::current_anchor(&sv).expect("anchor");
    let before = y_in(&anchor, &sv);
    UIElementCollection::remove_at(&Panel::children(&panel).expect("children"), 0).expect("remove");
    ScrollViewer::unregister_anchor_candidate(&sv, &items[0]);
    invalidate_arrange_and_idle(&root, &sv);
    assert!((y_in(&anchor, &sv) - before).abs() <= 2.0, "Anchor's Y position should be preserved after content removal above.");
    assert_eq!(ScrollViewer::vertical_offset(&sv), 300.0);
}

#[test]
fn anchoring_ignored_collapsed_candidate() {
    let (sv, _panel, items) = build_vertical();
    set(&sv, PROP_SCROLLVIEWER_VERTICALANCHORRATIO, Value::F64(0.5));
    let root = load(&sv);
    ScrollViewer::register_anchor_candidate(&sv, &items[5]);
    set(&items[5], PROP_UIELEMENT_VISIBILITY, Value::Enum(1));
    scroll_to_vertical(&root, &sv, 400.0);
    assert!(ScrollViewer::current_anchor(&sv).is_none(), "A collapsed candidate must not be chosen.");
}

#[test]
fn anchoring_ignored_non_descendant_candidate() {
    let (sv, _panel, _items) = build_vertical();
    set(&sv, PROP_SCROLLVIEWER_VERTICALANCHORRATIO, Value::F64(0.5));
    let root = load(&sv);
    let outsider = border(50.0, 50.0);
    ScrollViewer::register_anchor_candidate(&sv, &outsider);
    scroll_to_vertical(&root, &sv, 400.0);
    assert!(ScrollViewer::current_anchor(&sv).is_none(), "A non-descendant candidate must not be chosen.");
}

#[test]
fn far_edge_anchoring_vertical_ratio1() {
    let (sv, panel, _items) = build_vertical();
    set(&sv, PROP_SCROLLVIEWER_VERTICALANCHORRATIO, Value::F64(1.0));
    let root = load(&sv);
    scroll_to_vertical(&root, &sv, ScrollViewer::scrollable_height(&sv));
    let offset_before = ScrollViewer::vertical_offset(&sv);
    assert_eq!(offset_before, 1700.0);
    assert_eq!(sv.get_value(PropertyIndex(PROP_SCROLLVIEWER_EXTENTHEIGHT)), Value::F64(2000.0));
    insert_child(&panel, 0, &border(200.0, 100.0));
    idle(&root);
    idle(&root);
    assert_eq!(sv.get_value(PropertyIndex(PROP_SCROLLVIEWER_EXTENTHEIGHT)), Value::F64(2100.0), "Extent should have grown.");
    assert!((ScrollViewer::vertical_offset(&sv) - (offset_before + 100.0)).abs() <= 1.5, "Offset should follow the bottom edge.");
}

#[test]
fn near_edge_no_adjustment_at_ratio0() {
    let (sv, panel, _items) = build_vertical();
    set(&sv, PROP_SCROLLVIEWER_VERTICALANCHORRATIO, Value::F64(0.0));
    let root = load(&sv);
    support::append_child(&panel, &border(200.0, 100.0));
    idle(&root);
    idle(&root);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0, "At near edge with ratio 0, offset should remain at 0.");
}

#[test]
fn iscroll_anchor_provider_cast_works() {
    let (sv, _panel, items) = build_vertical();
    set(&sv, PROP_SCROLLVIEWER_VERTICALANCHORRATIO, Value::F64(0.5));
    let root = load(&sv);
    assert!(IScrollAnchorProvider::is_implemented_by(&sv));
    for item in &items {
        IScrollAnchorProvider::register_anchor_candidate(&sv, item);
    }
    scroll_to_vertical(&root, &sv, 400.0);
    assert!(same(IScrollAnchorProvider::current_anchor(&sv), &items[5]));
    IScrollAnchorProvider::unregister_anchor_candidate(&sv, &items[5]);
    idle(&root);
    assert!(!same(IScrollAnchorProvider::current_anchor(&sv), &items[5]));
}

/// T-07-31: candidates are held weakly, so the registry never keeps one alive.
#[test]
fn dropped_candidate_is_not_kept_alive() {
    let (sv, _panel, _items) = build_vertical();
    let outsider = border(50.0, 50.0);
    let before = uno_base::live_objects();
    ScrollViewer::register_anchor_candidate(&sv, &outsider);
    drop(outsider);
    assert!(uno_base::live_objects() < before, "the registry must not keep a candidate alive");
}

// ---- Given_ScrollViewer_AnchoringAllocations ----

fn bordered_text(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let text = TextBlock::create();
    uno_binding::set_binding(&text, PropertyIndex(PROP_TEXTBLOCK_TEXT), &uno_binding::Binding::with_path(""));
    let border = Border::create();
    set(&border, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(40.0));
    set(&border, PROP_BORDER_CHILD, Value::Object(text));
    border
}

/// Upstream measures `GC.GetAllocatedBytesForCurrentThread` per scroll step and allows 150,000
/// bytes. The core has no allocation counter; the objects a step could allocate on the anchoring
/// path are DependencyObjects (Uno's transforms are `GeneralTransform` objects, here `Matrix` is a
/// value), so the mapping is `uno_base::live_objects()`: after warm-up, 20 steps through a
/// 1,000-item repeater must not grow the live object count.
#[test]
fn when_items_repeater_scroll_step_does_not_allocate_transforms() {
    let repeater = ItemsRepeater::create();
    let items = (0..1000).map(|i| Value::Str(format!("Item {i}").into())).collect();
    ItemsRepeater::set_items_source(&repeater, Value::Object(ItemsSourceView::from_values(items))).expect("ItemsSource");
    ItemsRepeater::set_layout(&repeater, Some(&StackLayout::create())).expect("Layout");
    ItemsRepeater::set_item_template(&repeater, Some(&DataTemplate::create(TemplateFactory::new(bordered_text))))
        .expect("ItemTemplate");
    let sv = scroll_viewer(300.0, 600.0, &repeater);
    let root = load(&sv);

    let step = |offset: f64| {
        let _ = ScrollViewer::change_view_with_animation(&sv, None, Some(offset), None, true).expect("finite");
        root.layout().expect("layout");
        root.pump();
    };
    for i in 1..=10 {
        step(f64::from(i) * 400.0);
    }
    assert!(ScrollViewer::vertical_offset(&sv) > 0.0, "the warm-up scrolled");
    let before = uno_base::live_objects();
    for i in 11..31 {
        step(f64::from(i) * 400.0);
    }
    let growth = uno_base::live_objects().saturating_sub(before);
    assert_eq!(growth, 0, "20 scroll steps grew the live objects by {growth}");
}

#[test]
fn when_descendant_transformed_bounds_match_transform_to_visual() {
    let inner = border(50.0, 30.0);
    let thickness = |left, top| Value::Struct(StructValue::Thickness(Thickness { left, top, right: 0.0, bottom: 0.0 }));
    set(&inner, PROP_FRAMEWORKELEMENT_MARGIN, thickness(7.0, 11.0));
    set(&inner, PROP_UIELEMENT_RENDERTRANSFORMORIGIN, Value::Struct(StructValue::Point(Point { x: 0.5, y: 0.5 })));
    let transform = CompositeTransform::create();
    for (property, value) in [
        (PROP_COMPOSITETRANSFORM_ROTATION, 30.0),
        (PROP_COMPOSITETRANSFORM_SCALEX, 1.5),
        (PROP_COMPOSITETRANSFORM_TRANSLATEX, 9.0),
        (PROP_COMPOSITETRANSFORM_TRANSLATEY, 4.0),
    ] {
        set(&transform, property, Value::F64(value));
    }
    set(&inner, PROP_UIELEMENT_RENDERTRANSFORM, Value::Object(transform));
    let content = StackPanel::create();
    set(&content, PROP_FRAMEWORKELEMENT_MARGIN, thickness(13.0, 5.0));
    support::append_child(&content, &border(f64::NAN, 20.0));
    support::append_child(&content, &inner);
    let sv = scroll_viewer(300.0, 300.0, &content);
    let _root = load(&sv);

    // `inner.TransformToVisual(content).TransformBounds(Rect(content.Margin.Left, content.Margin.Top, w, h))`.
    let m = UIElement::transform_to_visual(&inner, Some(&content));
    assert!(m.m12 != 0.0, "the rotation reaches the transform");
    let size = UIElement::render_size(&inner);
    let rect = Rect { x: 13.0, y: 5.0, width: f64::from(size.width), height: f64::from(size.height) };
    let corners = [
        (rect.x, rect.y),
        (rect.x + rect.width, rect.y),
        (rect.x, rect.y + rect.height),
        (rect.x + rect.width, rect.y + rect.height),
    ]
    .map(|(x, y)| (m.m11 * x + m.m21 * y + m.offset_x, m.m12 * x + m.m22 * y + m.offset_y));
    let min_x = corners.iter().map(|c| c.0).fold(f64::INFINITY, f64::min);
    let max_x = corners.iter().map(|c| c.0).fold(f64::NEG_INFINITY, f64::max);
    let min_y = corners.iter().map(|c| c.1).fold(f64::INFINITY, f64::min);
    let max_y = corners.iter().map(|c| c.1).fold(f64::NEG_INFINITY, f64::max);

    let actual = scroll_viewer_anchoring::get_descendant_bounds(&content, &inner);
    assert!((actual.x - min_x).abs() < 0.01, "{actual:?}");
    assert!((actual.y - min_y).abs() < 0.01, "{actual:?}");
    assert!((actual.width - (max_x - min_x)).abs() < 0.01, "{actual:?}");
    assert!((actual.height - (max_y - min_y)).abs() < 0.01, "{actual:?}");
}

// ---- Given_ScrollViewer_ScrollChaining ----

const CHAIN_VIEWPORT: f64 = 200.0;

type Nested = (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>, Strong<DependencyObject>);

/// Upstream's `BuildNested`: a 100 x 500 origin in a 150 x 200 inner ScrollViewer, above a 2,000 px
/// Border in the outer 200 x 200 ScrollViewer.
fn build_nested() -> Nested {
    let origin = border(100.0, 500.0);
    let inner = scroll_viewer(150.0, CHAIN_VIEWPORT, &origin);
    let outer_content = StackPanel::create();
    support::append_child(&outer_content, &inner);
    support::append_child(&outer_content, &border(f64::NAN, 2000.0));
    let outer = scroll_viewer(200.0, CHAIN_VIEWPORT, &outer_content);
    let root = load(&outer);
    (root, outer, inner, origin)
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() <= 0.01
}

#[test]
fn when_inner_can_scroll_then_outer_is_untouched() {
    let (root, outer, inner, origin) = build_nested();
    let result = ScrollViewer::chain_scroll_from_descendant(&origin, 0.0, 50.0, true, false);
    idle(&root);
    assert!(result.did_scroll);
    assert!(close(result.remaining_vertical_delta, 0.0));
    assert!(close(ScrollViewer::vertical_offset(&inner), 50.0));
    assert!(close(ScrollViewer::vertical_offset(&outer), 0.0));
}

#[test]
fn when_inner_reaches_boundary_then_residual_chains_to_outer() {
    let (root, outer, inner, origin) = build_nested();
    let scrollable_height = ScrollViewer::scrollable_height(&inner);
    assert!(scrollable_height > 0.0, "The inner ScrollViewer must be scrollable for this test to mean anything.");
    let result = ScrollViewer::chain_scroll_from_descendant(&origin, 0.0, scrollable_height + 80.0, true, false);
    idle(&root);
    assert!(result.did_scroll);
    assert!(close(result.remaining_vertical_delta, 0.0));
    assert!(close(ScrollViewer::vertical_offset(&inner), scrollable_height));
    assert!(close(ScrollViewer::vertical_offset(&outer), 80.0));
}

/// Upstream `[Ignore]`s this as flaky on every target (uno#24489); on pump time it is deterministic.
#[test]
fn when_chaining_backwards_then_residual_chains_to_outer() {
    let (root, outer, inner, origin) = build_nested();
    let _ = ScrollViewer::chain_scroll_from_descendant(&origin, 0.0, ScrollViewer::scrollable_height(&inner) + 200.0, true, false);
    idle(&root);
    assert!(close(ScrollViewer::vertical_offset(&outer), 200.0));
    // Dragging back empties the inner one first, then pulls the outer one up.
    let back = -(ScrollViewer::scrollable_height(&inner) + 150.0);
    let result = ScrollViewer::chain_scroll_from_descendant(&origin, 0.0, back, true, false);
    idle(&root);
    assert!(result.did_scroll);
    assert!(close(result.remaining_vertical_delta, 0.0));
    assert!(close(ScrollViewer::vertical_offset(&inner), 0.0));
    assert!(close(ScrollViewer::vertical_offset(&outer), 50.0));
}

#[test]
fn when_inner_scrolling_is_disabled_then_outer_consumes_everything() {
    let origin = border(100.0, 500.0);
    let inner = scroll_viewer(150.0, CHAIN_VIEWPORT, &origin);
    set(&inner, PROP_SCROLLVIEWER_VERTICALSCROLLMODE, Value::Enum(0));
    set(&inner, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, Value::Enum(0));
    let outer_content = StackPanel::create();
    support::append_child(&outer_content, &inner);
    support::append_child(&outer_content, &border(f64::NAN, 2000.0));
    let outer = scroll_viewer(200.0, CHAIN_VIEWPORT, &outer_content);
    let root = load(&outer);
    let result = ScrollViewer::chain_scroll_from_descendant(&origin, 0.0, 60.0, true, false);
    idle(&root);
    assert!(result.did_scroll);
    assert!(close(ScrollViewer::vertical_offset(&inner), 0.0));
    assert!(close(ScrollViewer::vertical_offset(&outer), 60.0));
}

#[test]
fn when_nothing_can_consume_then_delta_is_returned_as_residual() {
    let (root, _outer, _inner, origin) = build_nested();
    let result = ScrollViewer::chain_scroll_from_descendant(&origin, 0.0, -40.0, true, false);
    idle(&root);
    assert!(!result.did_scroll);
    assert!(close(result.remaining_vertical_delta, -40.0));
}

#[test]
fn when_chained_past_boundary_then_growing_extent_does_not_jump() {
    let origin = border(f64::NAN, 100.0);
    let spacer = border(f64::NAN, 600.0);
    let content = StackPanel::create();
    support::append_child(&content, &origin);
    support::append_child(&content, &spacer);
    let outer = scroll_viewer(200.0, CHAIN_VIEWPORT, &content);
    let root = load(&outer);
    let scrollable_height = ScrollViewer::scrollable_height(&outer);
    assert!(scrollable_height > 0.0);
    let result = ScrollViewer::chain_scroll_from_descendant(&origin, 0.0, scrollable_height + 300.0, true, false);
    idle(&root);
    assert!((ScrollViewer::vertical_offset(&outer) - scrollable_height).abs() <= 1.0);
    assert!((result.remaining_vertical_delta - 300.0).abs() <= 1.0, "The unconsumed overshoot must be reported back as residual.");

    set(&spacer, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(1000.0));
    idle(&root);
    assert!(ScrollViewer::scrollable_height(&outer) > scrollable_height + 300.0, "The extent must grow past the overshoot.");
    assert!(
        (ScrollViewer::vertical_offset(&outer) - scrollable_height).abs() <= 1.0,
        "The view must stay where the chained scroll left it, not jump to the overshot offset."
    );
}

#[test]
fn when_chaining_is_disabled_then_residual_is_absorbed() {
    let (root, outer, inner, origin) = build_nested();
    set(&inner, PROP_SCROLLVIEWER_ISVERTICALSCROLLCHAININGENABLED, Value::Bool(false));
    let scrollable_height = ScrollViewer::scrollable_height(&inner);
    let result = ScrollViewer::chain_scroll_from_descendant(&origin, 0.0, scrollable_height + 120.0, true, false);
    idle(&root);
    assert!(close(ScrollViewer::vertical_offset(&inner), scrollable_height));
    assert!(close(ScrollViewer::vertical_offset(&outer), 0.0), "The outer ScrollViewer must not be chained into when the inner one opts out.");
    assert!(close(result.remaining_vertical_delta, 0.0), "The opted-out ScrollViewer absorbs the residual.");
}

#[test]
fn when_inertia_is_disabled_then_inertial_delta_is_refused() {
    let (root, outer, inner, origin) = build_nested();
    set(&inner, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, Value::Bool(false));
    let result = ScrollViewer::chain_scroll_from_descendant(&origin, 0.0, 50.0, true, true);
    idle(&root);
    assert!(!result.did_scroll);
    assert!(close(ScrollViewer::vertical_offset(&inner), 0.0));
    assert!(close(ScrollViewer::vertical_offset(&outer), 0.0), "The fling must not continue past the ScrollViewer that opted out of inertia.");
    assert!(close(result.remaining_vertical_delta, 0.0), "The opted-out ScrollViewer absorbs the inertial delta.");
}

#[test]
fn when_inertia_is_disabled_then_drag_still_scrolls() {
    let (root, _outer, inner, origin) = build_nested();
    set(&inner, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, Value::Bool(false));
    let result = ScrollViewer::chain_scroll_from_descendant(&origin, 0.0, 50.0, true, false);
    idle(&root);
    assert!(result.did_scroll);
    assert!(close(ScrollViewer::vertical_offset(&inner), 50.0));
}

#[test]
fn when_inertia_is_enabled_then_inertial_delta_scrolls() {
    let (root, _outer, inner, origin) = build_nested();
    let result = ScrollViewer::chain_scroll_from_descendant(&origin, 0.0, 50.0, true, true);
    idle(&root);
    assert!(result.did_scroll);
    assert!(close(ScrollViewer::vertical_offset(&inner), 50.0));
}

#[test]
fn when_horizontal_then_residual_chains_to_outer() {
    let origin = border(500.0, 100.0);
    let inner = scroll_viewer(CHAIN_VIEWPORT, 150.0, &origin);
    set(&inner, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(1));
    set(&inner, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(1));
    set(&inner, PROP_SCROLLVIEWER_VERTICALSCROLLMODE, Value::Enum(0));
    set(&inner, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, Value::Enum(0));
    let outer_content = StackPanel::create();
    set(&outer_content, PROP_STACKPANEL_ORIENTATION, Value::Enum(1));
    support::append_child(&outer_content, &inner);
    support::append_child(&outer_content, &border(2000.0, f64::NAN));
    let outer = scroll_viewer(CHAIN_VIEWPORT, 200.0, &outer_content);
    set(&outer, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(1));
    set(&outer, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(1));
    let root = load(&outer);

    let scrollable_width = ScrollViewer::scrollable_width(&inner);
    assert!(scrollable_width > 0.0, "The inner ScrollViewer must be horizontally scrollable for this test to mean anything.");
    let result = ScrollViewer::chain_scroll_from_descendant(&origin, scrollable_width + 70.0, 0.0, true, false);
    idle(&root);
    assert!(result.did_scroll);
    assert!(close(ScrollViewer::horizontal_offset(&inner), scrollable_width));
    assert!(close(ScrollViewer::horizontal_offset(&outer), 70.0));
}

/// The four upstream DataRows: NaN and infinite deltas on either axis are rejected.
#[test]
fn when_delta_is_not_finite_then_it_is_rejected() {
    for (horizontal, vertical) in [(f64::NAN, 0.0), (0.0, f64::NAN), (f64::INFINITY, 0.0), (0.0, f64::NEG_INFINITY)] {
        let (root, outer, inner, origin) = build_nested();
        let result = ScrollViewer::chain_scroll_from_descendant(&origin, horizontal, vertical, true, false);
        idle(&root);
        assert!(!result.did_scroll);
        assert!(close(ScrollViewer::vertical_offset(&inner), 0.0));
        assert!(close(ScrollViewer::vertical_offset(&outer), 0.0));
    }
}

extern "C" fn record_view_changed(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let payload = args.payload::<ScrollViewerViewChangedEventArgs>().expect("ViewChanged args");
    VIEW_CHANGED.with(|log| log.borrow_mut().push(payload.is_intermediate));
}

#[test]
fn when_gesture_is_intermediate_then_final_view_changed_is_not_intermediate() {
    let (root, outer, _inner, origin) = build_nested();
    VIEW_CHANGED.with(|log| log.borrow_mut().clear());
    UIElement::add_handler(&outer, ScrollViewer::VIEW_CHANGED, record_view_changed, std::ptr::null_mut(), None, false);

    let _ = ScrollViewer::chain_scroll_from_descendant(&origin, 0.0, 4000.0, true, false);
    idle(&root);
    let log = VIEW_CHANGED.with(|log| log.borrow().clone());
    assert!(!log.is_empty() && !log.contains(&false), "Every in-flight delta must be reported as intermediate: {log:?}");

    ScrollViewer::complete_chained_scroll_from_descendant(&origin);
    idle(&root);
    let log = VIEW_CHANGED.with(|log| log.borrow().clone());
    assert!(log.contains(&false), "Completing the gesture must raise a non-intermediate ViewChanged: {log:?}");
}

/// Not upstream: as under a finger, the delta counts from what is drawn, not from the target of the
/// animation that it ends.
#[test]
fn a_chained_delta_during_an_animated_change_view_counts_from_the_drawn_offset() {
    let (root, outer, inner, origin) = build_nested();
    let _ = ScrollViewer::change_view(&inner, None, Some(ScrollViewer::scrollable_height(&inner)), None).expect("finite");
    let mut now = 0;
    frames(&root, &mut now, 5);
    let drawn = ScrollViewer::vertical_offset(&inner);
    assert!(drawn > 0.0 && drawn < ScrollViewer::scrollable_height(&inner) - 10.0, "on its way: {drawn}");
    let result = ScrollViewer::chain_scroll_from_descendant(&origin, 0.0, 5.0, true, false);
    frames(&root, &mut now, 60);
    // An animated offset is reported rounded.
    assert!((ScrollViewer::vertical_offset(&inner) - drawn - 5.0).abs() <= 0.5, "{}", ScrollViewer::vertical_offset(&inner));
    assert!(close(result.remaining_vertical_delta, 0.0));
    assert!(close(ScrollViewer::vertical_offset(&outer), 0.0));
}
