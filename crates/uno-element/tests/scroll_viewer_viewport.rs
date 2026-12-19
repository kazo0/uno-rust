//! ScrollViewer viewport, BringIntoView and focus tests (LAYT-05, A11Y-01): the
//! `ScrollContentPresenter` scroller viewport hook feeding the effective-viewport walk,
//! `BringIntoViewRequested` handling, focus-driven scrolling and the Scroll pattern peer.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ScrollViewer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollContentPresenter/ScrollContentPresenter.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_EffectiveViewport.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.BringIntoView.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs
//!
//! The ScrollViewer template is a code-built copy of the Fluent layout (`Root` Border over a
//! Grid holding `ScrollContentPresenter`), as in `tests/scroll_viewer.rs`.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::routed_event_args::EffectiveViewportChangedEventArgs;
use uno_element::scrolling::ScrollViewer;
use uno_element::{
    Border, ContentControl, Control, ControlTemplate, FrameworkElement, Grid, RoutedEventArgs,
    ScrollContentPresenter, TemplateContext, TemplateFactory, UIElement,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, StructValue, Value};
use uno_types::{SizeF, Thickness};

fn set(element: &DependencyObject, property: u32, value: Value) {
    element.set_value(PropertyIndex(property), value).expect("property");
}

fn set_f64(element: &DependencyObject, property: u32, value: f64) {
    set(element, property, Value::F64(value));
}

fn set_enum(element: &DependencyObject, property: u32, value: i64) {
    set(element, property, Value::Enum(value));
}

fn align(element: &DependencyObject, horizontal: i64, vertical: i64) {
    set_enum(element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, horizontal);
    set_enum(element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, vertical);
}

fn margin(element: &DependencyObject, left: f64, top: f64) {
    set(
        element,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Value::Struct(StructValue::Thickness(Thickness {
            left,
            top,
            right: 0.0,
            bottom: 0.0,
        })),
    );
}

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

/// A ScrollViewer with the code-built template hosting `content`.
fn templated(content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let sv = ScrollViewer::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLVIEWER), TemplateFactory::new(scroll_viewer_template));
    Control::set_template(&sv, Some(&template)).expect("template");
    ContentControl::set_content(&sv, Value::Object(content.clone())).expect("content");
    sv
}

/// A templated ScrollViewer of the given size at the window's top-left corner.
fn scroll_viewer(width: f64, height: f64, content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let sv = templated(content);
    if !width.is_nan() {
        set_f64(&sv, PROP_FRAMEWORKELEMENT_WIDTH, width);
    }
    if !height.is_nan() {
        set_f64(&sv, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    }
    align(&sv, 0, 0);
    sv
}

fn window() -> support::TestRoot {
    support::TestRoot::new(
        SizeF {
            width: 800.0,
            height: 800.0,
        },
        1.0,
    )
}

fn load(content: &Strong<DependencyObject>) -> support::TestRoot {
    let root = window();
    root.set_content(content);
    root.layout().expect("layout");
    root.pump();
    root
}

thread_local! {
    static VIEWPORTS: RefCell<Vec<EffectiveViewportChangedEventArgs>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_viewport(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let payload = *args
        .payload::<EffectiveViewportChangedEventArgs>()
        .expect("EffectiveViewportChanged args");
    VIEWPORTS.with(|seen| seen.borrow_mut().push(payload));
}

fn take_viewports() -> Vec<EffectiveViewportChangedEventArgs> {
    VIEWPORTS.with(|seen| std::mem::take(&mut *seen.borrow_mut()))
}

fn listen(element: &Strong<DependencyObject>) {
    UIElement::add_handler(
        element,
        FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED,
        record_viewport,
        std::ptr::null_mut(),
        None,
        false,
    );
}

/// Tracer (07-18 Task 1): a child inside a 200 px ScrollViewer over 1,000 px content, scrolled
/// to 300, receives `EffectiveViewport` Y = -200 relative to itself and
/// `BringIntoViewDistanceY` as WinUI computes (the child's bottom edge is 50 px below the
/// viewport).
#[test]
fn tracer_child_in_scrolled_scroll_viewer_gets_effective_viewport() {
    take_viewports();
    let content = Grid::create();
    set_f64(&content, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 1000.0);
    let child = Border::create();
    align(&child, 0, 0);
    set_f64(&child, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    set_f64(&child, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    margin(&child, 0.0, 500.0);
    support::append_child(&content, &child);
    let sv = scroll_viewer(200.0, 200.0, &content);
    listen(&child);
    let root = load(&sv);
    assert_eq!(ScrollViewer::scrollable_height(&sv), 800.0);

    let initial = take_viewports();
    assert_eq!(initial.len(), 1, "the child is in view at offset 0");

    ScrollViewer::change_view_with_animation(&sv, None, Some(300.0), None, true).expect("change view");
    root.layout().expect("layout after scroll");
    let seen = take_viewports();
    assert_eq!(seen.len(), 1, "scrolling raises exactly one viewport change");
    assert_eq!(
        seen[0].effective_viewport,
        uno_types::Rect {
            x: 0.0,
            y: -200.0,
            width: 200.0,
            height: 200.0,
        },
        "viewport in the child's own space: the child sits at y=200 in the viewport"
    );
    assert_eq!(
        seen[0].max_viewport,
        uno_types::Rect {
            x: 0.0,
            y: -200.0,
            width: 200.0,
            height: 200.0,
        },
        "the scroller viewport bounds MaxViewport"
    );
    assert_eq!(seen[0].bring_into_view_distance_y, 50.0, "the child's bottom edge is 50 px below the viewport");
    assert_eq!(seen[0].bring_into_view_distance_x, 0.0);
}

#[test]
fn scroll_viewer_viewport_clips_a_child_before_it_is_scrolled_to() {
    take_viewports();
    let content = Grid::create();
    set_f64(&content, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 1000.0);
    let child = Border::create();
    align(&child, 0, 0);
    set_f64(&child, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    set_f64(&child, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    margin(&child, 0.0, 400.0);
    support::append_child(&content, &child);
    let sv = scroll_viewer(200.0, 200.0, &content);
    listen(&child);
    let root = load(&sv);

    let seen = take_viewports();
    assert_eq!(seen.len(), 1);
    assert_eq!(
        seen[0].effective_viewport,
        uno_types::Rect {
            x: 0.0,
            y: -400.0,
            width: 200.0,
            height: 200.0,
        }
    );
    assert_eq!(seen[0].bring_into_view_distance_y, 250.0, "400 + 50 - 200 below the viewport");

    ScrollViewer::change_view_with_animation(&sv, None, Some(400.0), None, true).expect("change view");
    root.layout().expect("layout after scroll");
    let seen = take_viewports();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].bring_into_view_distance_y, 0.0, "the child is now fully in view");
}

#[test]
fn the_presenter_exposes_the_scroller_viewport_hook() {
    assert!(ScrollContentPresenter::class_vtable().find_scroller_viewport().is_some());
}

// ---- Task 2: BringIntoView ----

use uno_element::routed_event_args::BringIntoViewOptions;
use uno_element::{FocusState, StackPanel, window_input};
use uno_host::input_event::{InputEvent, InputKind};
use uno_meta::tables::{
    PROP_SCROLLVIEWER_BRINGINTOVIEWONFOCUSCHANGE, PROP_UIELEMENT_ISTABSTOP,
    PROP_UIELEMENT_VISIBILITY,
};

const VK_TAB: u32 = 9;
const TS: u64 = 1_000_000;

fn set_bool(element: &DependencyObject, property: u32, value: bool) {
    set(element, property, Value::Bool(value));
}

/// A 200x200 ScrollViewer over a 200x1000 Grid with a 100x50 Border at content y=500.
fn tall_scene() -> (
    support::TestRoot,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let content = Grid::create();
    set_f64(&content, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 1000.0);
    let target = Border::create();
    align(&target, 0, 0);
    set_f64(&target, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    set_f64(&target, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    margin(&target, 0.0, 500.0);
    support::append_child(&content, &target);
    let sv = scroll_viewer(200.0, 200.0, &content);
    let root = load(&sv);
    (root, sv, content, target)
}

/// Given_ScrollViewer.When_Direct_Content_BringIntoView: the content itself (a Border with a
/// 500 px top margin) is brought into view.
#[test]
fn when_direct_content_bring_into_view() {
    let rectangle = Border::create();
    set_f64(&rectangle, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    set_f64(&rectangle, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    margin(&rectangle, 0.0, 500.0);
    let sv = scroll_viewer(200.0, 200.0, &rectangle);
    let root = load(&sv);

    UIElement::start_bring_into_view_with_options(
        &rectangle,
        &BringIntoViewOptions {
            animation_desired: false,
            ..BringIntoViewOptions::default()
        },
    )
    .expect("options");
    root.layout().expect("layout");
    assert_eq!(ScrollViewer::vertical_offset(&sv), 400.0, "content bottom (600) minus the 200 px viewport");
}

#[test]
fn start_bring_into_view_scrolls_the_target_into_the_viewport() {
    let (root, sv, _content, target) = tall_scene();
    UIElement::start_bring_into_view_with_options(
        &target,
        &BringIntoViewOptions {
            animation_desired: false,
            ..BringIntoViewOptions::default()
        },
    )
    .expect("options");
    root.layout().expect("layout");
    assert_eq!(ScrollViewer::vertical_offset(&sv), 350.0, "target bottom (550) minus the 200 px viewport");
    assert_eq!(ScrollViewer::horizontal_offset(&sv), 0.0);
}

#[test]
fn start_bring_into_view_honours_alignment_ratio_and_offset() {
    let (root, sv, _content, target) = tall_scene();
    UIElement::start_bring_into_view_with_options(
        &target,
        &BringIntoViewOptions {
            animation_desired: false,
            vertical_alignment_ratio: 0.0,
            ..BringIntoViewOptions::default()
        },
    )
    .expect("options");
    root.layout().expect("layout");
    assert_eq!(ScrollViewer::vertical_offset(&sv), 500.0, "ratio 0 aligns the target's top with the viewport top");

    // A -50 offset request moves the target 50 px below the top.
    ScrollViewer::change_view_with_animation(&sv, None, Some(0.0), None, true).expect("reset");
    root.layout().expect("layout");
    UIElement::start_bring_into_view_with_options(
        &target,
        &BringIntoViewOptions {
            animation_desired: false,
            vertical_alignment_ratio: 0.0,
            vertical_offset: -50.0,
            ..BringIntoViewOptions::default()
        },
    )
    .expect("options");
    root.layout().expect("layout");
    assert_eq!(
        ScrollViewer::vertical_offset(&sv),
        550.0,
        "a negative offset scrolls 50 px past the top-aligned position (Uno's applied-offset rule)"
    );
}

#[test]
fn bring_into_view_on_a_visible_target_does_not_scroll() {
    let (root, sv, _content, target) = tall_scene();
    ScrollViewer::change_view_with_animation(&sv, None, Some(400.0), None, true).expect("scroll");
    root.layout().expect("layout");
    // The target at content y=500..550 is fully inside the viewport (400..600).
    UIElement::start_bring_into_view_with_options(
        &target,
        &BringIntoViewOptions {
            animation_desired: false,
            ..BringIntoViewOptions::default()
        },
    )
    .expect("options");
    root.layout().expect("layout");
    assert_eq!(ScrollViewer::vertical_offset(&sv), 400.0, "an in-view target leaves the offset alone");
}

/// Given_ScrollViewer.When_Nested_Scroll_BringIntoView: an item deep in a nested ScrollViewer
/// scrolls both the inner and the outer scroller. Upstream's 20 px padding is omitted (Padding
/// is not part of the managed presenter yet), so the inner offset is 500 instead of 540.
#[test]
fn when_nested_scroll_bring_into_view() {
    let item = Border::create();
    align(&item, 0, 0);
    set_f64(&item, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    margin(&item, 0.0, 600.0);
    let inner = scroll_viewer(200.0, 200.0, &item);
    align(&inner, 0, 0);
    margin(&inner, 0.0, 400.0);
    let outer = scroll_viewer(200.0, 300.0, &inner);
    let root = load(&outer);

    UIElement::start_bring_into_view_with_options(
        &item,
        &BringIntoViewOptions {
            animation_desired: false,
            ..BringIntoViewOptions::default()
        },
    )
    .expect("options");
    root.layout().expect("layout after bring into view");
    assert_eq!(ScrollViewer::vertical_offset(&inner), 500.0, "inner scrolls the item's bottom to its viewport bottom");
    assert_eq!(ScrollViewer::horizontal_offset(&inner), 0.0);
    assert_eq!(ScrollViewer::vertical_offset(&outer), 300.0, "outer then scrolls the inner ScrollViewer into view");
    assert_eq!(ScrollViewer::horizontal_offset(&outer), 0.0);
}

/// Given_ScrollViewer.When_Nested_Stretched_Content_BringIntoView_Then_Outer_Scrolls: the inner
/// viewport is taller than its content asks for; the request must still reach the outer scroller.
#[test]
fn when_nested_stretched_content_bring_into_view_then_outer_scrolls() {
    let item = Border::create();
    align(&item, 0, 2);
    set_f64(&item, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    let inner_content = Grid::create();
    support::append_child(&inner_content, &item);
    let inner = scroll_viewer(200.0, 200.0, &inner_content);
    align(&inner, 0, 0);
    margin(&inner, 0.0, 400.0);
    let outer = scroll_viewer(200.0, 300.0, &inner);
    let root = load(&outer);

    UIElement::start_bring_into_view_with_options(
        &item,
        &BringIntoViewOptions {
            animation_desired: false,
            ..BringIntoViewOptions::default()
        },
    )
    .expect("options");
    root.layout().expect("layout after bring into view");
    assert_eq!(ScrollViewer::vertical_offset(&inner), 0.0, "the item is already visible in the inner viewport");
    assert_eq!(ScrollViewer::vertical_offset(&outer), 300.0, "the outer ScrollViewer scrolls the item into view");
}

// ---- Task 2: focus-driven scrolling ----

fn send_key(root: &support::TestRoot, key: u32, modifiers: u32) -> bool {
    let event = InputEvent::new(InputKind::KeyDown, TS)
        .with_key(key, 0x0F, 1)
        .with_modifiers(modifiers);
    window_input(&root.content_root(), &event)
        .expect("valid input event")
        .handled
}

fn focusable_button() -> Strong<DependencyObject> {
    let button = ContentControl::create();
    set_bool(&button, PROP_UIELEMENT_ISTABSTOP, true);
    set_f64(&button, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    set_f64(&button, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    button
}

/// Three children in a StackPanel: a button, a 1,000 px spacer, and an offscreen button.
fn tab_scene() -> (
    support::TestRoot,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let panel = StackPanel::create();
    let top = focusable_button();
    let spacer = Border::create();
    set_f64(&spacer, PROP_FRAMEWORKELEMENT_HEIGHT, 1000.0);
    let bottom = focusable_button();
    support::append_child(&panel, &top);
    support::append_child(&panel, &spacer);
    support::append_child(&panel, &bottom);
    let sv = scroll_viewer(200.0, 200.0, &panel);
    let root = load(&sv);
    (root, sv, top, bottom)
}

#[test]
fn tab_to_an_offscreen_button_scrolls_it_into_view() {
    let (root, sv, top, bottom) = tab_scene();
    assert!(UIElement::focus(&top, FocusState::Keyboard));
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0);
    assert!(send_key(&root, VK_TAB, 0), "Tab moves focus");
    root.layout().expect("layout after focus bring-into-view");
    assert_eq!(UIElement::focus_state(&bottom), FocusState::Keyboard, "focus reached the offscreen button");
    assert_eq!(
        ScrollViewer::vertical_offset(&sv),
        880.0,
        "the button (y=1040..1080) is brought to the viewport bottom (1080 - 200)"
    );
}

#[test]
fn programmatic_focus_does_not_scroll_the_scroll_viewer() {
    let (root, sv, _top, bottom) = tab_scene();
    assert!(UIElement::focus(&bottom, FocusState::Programmatic));
    root.layout().expect("layout");
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0, "programmatic focus does not bring into view");
}

#[test]
fn bring_into_view_on_focus_is_suppressed_when_bring_into_view_on_focus_change_is_false() {
    let (root, sv, top, _bottom) = tab_scene();
    set_bool(&sv, PROP_SCROLLVIEWER_BRINGINTOVIEWONFOCUSCHANGE, false);
    assert!(UIElement::focus(&top, FocusState::Keyboard));
    assert!(send_key(&root, VK_TAB, 0));
    root.layout().expect("layout");
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0, "BringIntoViewOnFocusChange=false suppresses the scroll");
}

#[test]
fn bring_into_view_ignores_a_collapsed_target() {
    let (root, sv, _content, target) = tall_scene();
    set_enum(&target, PROP_UIELEMENT_VISIBILITY, 1);
    root.layout().expect("layout");
    UIElement::start_bring_into_view_with_options(
        &target,
        &BringIntoViewOptions {
            animation_desired: false,
            ..BringIntoViewOptions::default()
        },
    )
    .expect("options");
    root.layout().expect("layout");
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0, "a collapsed target is not scrolled to");
}

// ---- Task 2: XY focus scroll participation ----

use uno_element::xy_focus::tree_walker::find_elements_in;

/// Given_XYFocusTreeWalker.VerifyElementParticipatingInScrollAddedToList.
#[test]
fn verify_element_participating_in_scroll_added_to_list() {
    let root = window();
    let host = Grid::create();
    let sv = ScrollViewer::create();
    set_bool(&sv, PROP_UIELEMENT_ISTABSTOP, false);
    let current = focusable_button();
    let candidate = focusable_button();
    ContentControl::set_content(&sv, Value::Object(candidate.clone())).expect("content");
    support::append_child(&host, &sv);
    root.set_content(&host);
    root.layout().expect("layout");

    let candidates = find_elements_in(&host, Some(&current), Some(&sv), false);
    assert_eq!(candidates.len(), 1);
    assert!(candidates[0].element.ptr_eq(&candidate));
}

/// Given_XYFocusTreeWalker.VerifyElementInNonActiveScrollviewerAddedToList: an element in a
/// ScrollViewer that is not the active scroller is still collected when its clipped bounds are
/// not empty (here the candidate is laid out in view). Upstream [Ignore]s the row; the
/// unloaded-tree variant is not reproducible, the laid-out behaviour is.
#[test]
fn verify_element_in_non_active_scrollviewer_added_to_list() {
    let root = window();
    let host = Grid::create();
    let candidate = focusable_button();
    let sv = scroll_viewer(200.0, 200.0, &candidate);
    set_bool(&sv, PROP_UIELEMENT_ISTABSTOP, false);
    let active = scroll_viewer(200.0, 200.0, &focusable_button());
    set_bool(&active, PROP_UIELEMENT_ISTABSTOP, false);
    support::append_child(&host, &sv);
    support::append_child(&host, &active);
    root.set_content(&host);
    root.layout().expect("layout");

    let current = focusable_button();
    let candidates = find_elements_in(&host, Some(&current), Some(&active), false);
    assert!(
        candidates.iter().any(|params| params.element.ptr_eq(&candidate)),
        "the in-view candidate in the non-active ScrollViewer is collected"
    );
}

/// Given_XYFocusTreeWalker.VerifyOccludedElementInNonActiveScrollviewerNotAddedToList: an element
/// scrolled out of an inactive ScrollViewer is excluded from XY focus candidates.
#[test]
fn verify_occluded_element_in_non_active_scrollviewer_not_added_to_list() {
    let root = window();
    let host = Grid::create();
    let content = Grid::create();
    set_f64(&content, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 1000.0);
    let candidate = focusable_button();
    align(&candidate, 0, 0);
    margin(&candidate, 0.0, 0.0);
    support::append_child(&content, &candidate);
    let sv = scroll_viewer(200.0, 200.0, &content);
    set_bool(&sv, PROP_UIELEMENT_ISTABSTOP, false);
    let active = scroll_viewer(200.0, 200.0, &focusable_button());
    set_bool(&active, PROP_UIELEMENT_ISTABSTOP, false);
    support::append_child(&host, &sv);
    support::append_child(&host, &active);
    root.set_content(&host);
    root.layout().expect("layout");
    ScrollViewer::change_view_with_animation(&sv, None, Some(500.0), None, true).expect("scroll");
    root.layout().expect("layout after scroll");

    let current = focusable_button();
    let candidates = find_elements_in(&host, Some(&current), Some(&active), false);
    assert!(
        !candidates.iter().any(|params| params.element.ptr_eq(&candidate)),
        "a scrolled-out element in an inactive ScrollViewer is occluded and excluded"
    );
}
