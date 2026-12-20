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
fn when_programmatic_focus_outside_viewport_then_not_scrolled() {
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

// ---- Task 3: ScrollViewerAutomationPeer (Scroll pattern) ----


use uno_element::automation::automation_event_sink::{
    self as sink, AutomationEventSinkFns, AutomationPropertyId, automation_property,
};
use uno_element::automation::uia_pattern_provider::{PATTERN_SCROLL, scroll as scroll_provider};
use uno_element::automation::{AutomationError, AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::{Popup, RectangleGeometry};
use uno_meta::tables::{PROP_UIELEMENT_CLIP, TYPE_PANEL};
use uno_types::Rect;

static PEER_PANEL_VTABLE: uno_props::ClassVTable = uno_props::ClassVTable {
    type_index: TypeIndex(TYPE_PANEL),
    base: Some(uno_element::Panel::class_vtable()),
    for_each_child: uno_element::Panel::class_vtable().for_each_child,
    on_create_automation_peer: Some(create_peer_panel_peer),
    ..uno_props::ClassVTable::EMPTY
};

fn create_peer_panel_peer(element: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create(element))
}

fn peer_panel(width: f64, height: f64) -> Strong<DependencyObject> {
    let panel = uno_element::Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &PEER_PANEL_VTABLE);
    align(&panel, 0, 0);
    set_f64(&panel, PROP_FRAMEWORKELEMENT_WIDTH, width);
    set_f64(&panel, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    panel
}

#[test]
fn scroll_viewer_automation_peer_exposes_scroll_pattern() {
    let content = Grid::create();
    set_f64(&content, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 1000.0);
    let sv = scroll_viewer(200.0, 200.0, &content);
    let root = load(&sv);
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&sv).expect("peer");

    assert_eq!(AutomationPeer::get_class_name(&peer), Ok("ScrollViewer".to_owned()));
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(33), "AutomationControlType.Pane");
    let pattern = AutomationPeer::get_pattern(&peer, PATTERN_SCROLL).expect("pattern query");
    assert!(pattern.is_some_and(|p| p.ptr_eq(&peer)), "the peer is its own Scroll provider");
    assert!(AutomationPeer::get_pattern(&peer, 0).expect("Invoke query").is_none());

    assert_eq!(scroll_provider::vertically_scrollable(&peer), Ok(true));
    assert_eq!(scroll_provider::horizontally_scrollable(&peer), Ok(false));
    assert_eq!(scroll_provider::vertical_view_size(&peer), Ok(20.0));
    assert_eq!(scroll_provider::vertical_scroll_percent(&peer), Ok(0.0));
    assert_eq!(scroll_provider::horizontal_scroll_percent(&peer), Ok(-1.0));
    assert_eq!(scroll_provider::horizontal_view_size(&peer), Ok(100.0));

    scroll_provider::set_scroll_percent(&peer, -1.0, 50.0).expect("50%");
    assert_eq!(ScrollViewer::vertical_offset(&sv), 400.0);
    assert_eq!(scroll_provider::vertical_scroll_percent(&peer), Ok(50.0));

    // T-07-24: only [0, 100] or the -1 NoScroll sentinel.
    assert_eq!(
        scroll_provider::set_scroll_percent(&peer, -1.0, 101.0),
        Err(AutomationError::InvalidArgument)
    );
    assert_eq!(
        scroll_provider::set_scroll_percent(&peer, -1.0, -2.0),
        Err(AutomationError::InvalidArgument)
    );
    assert_eq!(
        scroll_provider::set_scroll_percent(&peer, -1.0, f64::NAN),
        Err(AutomationError::InvalidArgument)
    );
    // Non-scrollable axes fail with UIA_E_INVALIDOPERATION.
    assert_eq!(
        scroll_provider::set_scroll_percent(&peer, 10.0, -1.0),
        Err(AutomationError::InvalidOperation)
    );
    assert_eq!(scroll_provider::scroll(&peer, 4, 2), Err(AutomationError::InvalidOperation));

    // One small increment scrolls 16 px, animated.
    scroll_provider::scroll(&peer, 2, 4).expect("small increment");
    let mut now = 0u64;
    for _ in 0..80 {
        now += 16_666_667;
        uno_element::prepare_frame(&root.content_root(), now).expect("frame");
        root.pump_at(now);
        if !ScrollViewer::is_in_manipulation(&sv) && !root.has_posted_work() {
            break;
        }
    }
    assert_eq!(ScrollViewer::vertical_offset(&sv), 416.0, "one line is 16 px");
}

thread_local! {
    static RAISED_PROPERTIES: RefCell<Vec<AutomationPropertyId>> = const { RefCell::new(Vec::new()) };
}

fn noop_event(_ctx: usize, _peer: &Strong<DependencyObject>, _event: i64) {}
fn noop_structure(_ctx: usize, _peer: &Strong<DependencyObject>, _change: i64, _child: Option<&Strong<DependencyObject>>) {}
fn noop_invalidate(_ctx: usize, _peer: &Strong<DependencyObject>) {}

fn record_property(
    _ctx: usize,
    _peer: &Strong<DependencyObject>,
    property: AutomationPropertyId,
    _old: &Value,
    _new: &Value,
) {
    RAISED_PROPERTIES.with(|raised| raised.borrow_mut().push(property));
}

fn listener_exists(_ctx: usize, _event: i64) -> bool {
    true
}

static SCROLL_LISTENER_SINK: AutomationEventSinkFns = AutomationEventSinkFns {
    listener_exists,
    on_event: noop_event,
    on_property_changed: record_property,
    on_structure_changed: noop_structure,
    on_invalidate_peer: noop_invalidate,
};

/// Given_AccessibleScrollViewer.When_Extent_Changes_Then_ScrollPattern_Events_Raised.
#[test]
fn when_extent_changes_then_scroll_pattern_events_raised() {
    RAISED_PROPERTIES.with(|raised| raised.borrow_mut().clear());
    let filler = Border::create();
    set_f64(&filler, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    let sv = scroll_viewer(200.0, 200.0, &filler);
    let root = load(&sv);
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&sv).expect("peer");
    let id = sink::register_automation_event_sink(&SCROLL_LISTENER_SINK, 0);

    set_f64(&filler, PROP_FRAMEWORKELEMENT_HEIGHT, 1000.0);
    root.layout().expect("layout after extent change");
    let raised = RAISED_PROPERTIES.with(|raised| std::mem::take(&mut *raised.borrow_mut()));
    sink::unregister_automation_event_sink(id);

    assert!(
        raised.contains(&automation_property::VERTICALLY_SCROLLABLE),
        "VerticallyScrollableProperty raised (got {raised:?})"
    );
    assert!(
        raised.contains(&automation_property::VERTICAL_VIEW_SIZE),
        "VerticalViewSizeProperty raised (got {raised:?})"
    );
    // Sanity: the peer still reports the new geometry.
    assert_eq!(scroll_provider::vertically_scrollable(&peer), Ok(true));
    assert_eq!(scroll_provider::vertical_view_size(&peer), Ok(20.0));
}

// ---- Task 3: Given_AutomationPeer clip-aware bounds rows ----

fn stack_panel(children: &[&Strong<DependencyObject>]) -> Strong<DependencyObject> {
    let panel = StackPanel::create();
    for child in children {
        support::append_child(&panel, child);
    }
    panel
}

/// Given_AutomationPeer.When_Element_Scrolled_Out_Of_ScrollViewer_IsOffscreen.
#[test]
fn when_element_scrolled_out_of_scroll_viewer_is_offscreen() {
    let target = peer_panel(120.0, 40.0);
    let spacer = Border::create();
    set_f64(&spacer, PROP_FRAMEWORKELEMENT_HEIGHT, 1000.0);
    let sv = scroll_viewer(200.0, 200.0, &stack_panel(&[&target, &spacer]));
    let root = load(&sv);
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&target).expect("peer");
    assert_eq!(AutomationPeer::is_offscreen(&peer), Ok(false), "the target is in view before scrolling");

    ScrollViewer::change_view_with_animation(&sv, None, Some(500.0), None, true).expect("scroll");
    root.layout().expect("layout after scroll");
    assert_eq!(AutomationPeer::is_offscreen(&peer), Ok(true), "scrolled out of the viewport");
}

/// Given_AutomationPeer.When_PartiallyClipped_FrameworkElementAutomationPeer_GetClickablePoint.
#[test]
fn when_partially_clipped_framework_element_automation_peer_get_clickable_point() {
    let target = peer_panel(120.0, 40.0);
    let sv = scroll_viewer(80.0, 20.0, &target);
    let _root = load(&sv);
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&target).expect("peer");

    let bounds = AutomationPeer::get_bounding_rectangle(&peer).expect("bounds");
    let point = AutomationPeer::get_clickable_point(&peer).expect("point");
    assert!(bounds.width < 120.0, "width clipped to the viewport: {}", bounds.width);
    assert!(bounds.height < 40.0, "height clipped to the viewport: {}", bounds.height);
    assert!((bounds.x + bounds.width / 2.0 - point.x).abs() <= 0.5);
    assert!((bounds.y + bounds.height / 2.0 - point.y).abs() <= 0.5);
}

/// Given_AutomationPeer.When_SelfClipped_FrameworkElementAutomationPeer_GetClickablePoint.
#[test]
fn when_self_clipped_framework_element_automation_peer_get_clickable_point() {
    let target = peer_panel(120.0, 40.0);
    let clip = RectangleGeometry::create();
    RectangleGeometry::set_rect(
        &clip,
        Rect {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 40.0,
        },
    )
    .expect("Rect");
    set(&target, PROP_UIELEMENT_CLIP, Value::Object(clip));
    let root = window();
    root.set_content(&target);
    root.layout().expect("layout");

    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&target).expect("peer");
    let point = AutomationPeer::get_clickable_point(&peer).expect("point");
    assert!((10.0 - point.x).abs() <= 0.5, "centre of the 20 px clipped width: {}", point.x);
    assert!((20.0 - point.y).abs() <= 0.5, "centre of the 40 px height: {}", point.y);
}

/// Given_AutomationPeer.When_Popup_Content_Outside_Window_IsOffscreen.
#[test]
fn when_popup_content_outside_window_is_offscreen() {
    let root = window();
    let host = peer_panel(100.0, 100.0);
    let target = peer_panel(120.0, 40.0);
    let popup = Popup::create();
    Popup::set_horizontal_offset(&popup, 100000.0).expect("HorizontalOffset");
    Popup::set_vertical_offset(&popup, 100000.0).expect("VerticalOffset");
    Popup::set_child(&popup, Some(&target)).expect("popup child");
    support::append_child(&host, &popup);
    root.set_content(&host);
    Popup::set_is_open(&popup, true).expect("IsOpen");
    root.layout().expect("layout");

    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&target).expect("peer");
    assert_eq!(AutomationPeer::is_offscreen(&peer), Ok(true), "popup content far outside the window");
    Popup::set_is_open(&popup, false).expect("IsOpen");
}

/// Given_AutomationPeer.When_Element_Scrolled_Out_Inside_Popup_IsOffscreen.
#[test]
fn when_element_scrolled_out_inside_popup_is_offscreen() {
    {
        let root = window();
        let host = peer_panel(100.0, 100.0);
        let target = peer_panel(120.0, 40.0);
        let spacer = Border::create();
        set_f64(&spacer, PROP_FRAMEWORKELEMENT_HEIGHT, 1000.0);
        let sv = scroll_viewer(200.0, 200.0, &stack_panel(&[&target, &spacer]));
        let popup = Popup::create();
        Popup::set_horizontal_offset(&popup, 50.0).expect("HorizontalOffset");
        Popup::set_vertical_offset(&popup, 50.0).expect("VerticalOffset");
        Popup::set_child(&popup, Some(&sv)).expect("popup child");
        support::append_child(&host, &popup);
        root.set_content(&host);
        Popup::set_is_open(&popup, true).expect("IsOpen");
        root.layout().expect("layout");
        root.pump();

        let peer = FrameworkElementAutomationPeer::create_peer_for_element(&target).expect("peer");
        assert_eq!(AutomationPeer::is_offscreen(&peer), Ok(false), "in-window open popup content is on-screen");

        ScrollViewer::change_view_with_animation(&sv, None, Some(500.0), None, true).expect("scroll");
        root.layout().expect("layout after scroll");
        assert_eq!(
            AutomationPeer::is_offscreen(&peer),
            Ok(true),
            "scrolled out of the popup's ScrollViewer"
        );
        Popup::set_is_open(&popup, false).expect("IsOpen");
        root.pump();
    }
    let _ = uno_element::scope_count();
}


// ---- Task 3: ported Given_UIElement.BringIntoView row ----

/// Given_UIElement.BringIntoView.When_StartBringIntoView_In_Live_Tree_Before_Loaded: an element
/// in the live tree (not yet Loaded) raises BringIntoViewRequested on its parent panel.
#[test]
fn when_start_bring_into_view_in_live_tree_before_loaded() {
    let panel = StackPanel::create();
    let sv = scroll_viewer(200.0, 100.0, &panel);
    let root = load(&sv);
    let raised = std::rc::Rc::new(std::cell::Cell::new(false));
    let flag = raised.clone();
    extern "C" fn mark(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
        // SAFETY: ctx points at the Rc<Cell<bool>> kept alive by the test for this call.
        unsafe { (*(ctx as *const std::cell::Cell<bool>)).set(true) };
    }
    UIElement::add_handler(
        &panel,
        UIElement::BRING_INTO_VIEW_REQUESTED,
        mark,
        (&*flag as *const std::cell::Cell<bool>) as *mut c_void,
        None,
        false,
    );
    let element = Border::create();
    set_f64(&element, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    set_f64(&element, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    support::append_child(&panel, &element);
    root.layout().expect("layout");
    UIElement::start_bring_into_view_with_options(
        &element,
        &BringIntoViewOptions {
            animation_desired: false,
            ..BringIntoViewOptions::default()
        },
    )
    .expect("options");
    assert!(raised.get(), "BringIntoViewRequested reached the panel");
}

// ---- Task 3: ported Given_FrameworkElement_EffectiveViewport rows ----

/// Given_FrameworkElement_EffectiveViewport.EffectiveViewport_When_BottomRightAligned.
#[test]
fn effective_viewport_when_bottom_right_aligned() {
    take_viewports();
    let sut = Border::create();
    align(&sut, 2, 2);
    set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 42.0);
    set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 42.0);
    let content = Grid::create();
    support::append_child(&content, &sut);
    let sv = scroll_viewer(142.0, 142.0, &content);
    listen(&sut);
    let _root = load(&sv);
    let seen = take_viewports();
    assert_eq!(seen.len(), 1);
    assert_eq!(
        seen[0].effective_viewport,
        uno_types::Rect {
            x: -100.0,
            y: -100.0,
            width: 142.0,
            height: 142.0,
        }
    );
}

/// Given_FrameworkElement_EffectiveViewport.EVP_When_BasicVisualTree.
#[test]
fn evp_when_basic_visual_tree() {
    take_viewports();
    let sut = Border::create();
    let container = Border::create();
    align(&container, 0, 0);
    set_f64(&container, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    set_f64(&container, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    margin(&container, 42.0, 42.0);
    Border::set_child(&container, Some(&sut)).expect("child");
    let tree = Grid::create();
    support::append_child(&tree, &container);
    listen(&sut);
    let root = window();
    root.set_content(&tree);
    root.layout().expect("layout");

    let seen = take_viewports();
    assert_eq!(seen.len(), 1);
    assert_eq!(
        seen[0].effective_viewport,
        uno_types::Rect {
            x: -42.0,
            y: -42.0,
            width: 800.0,
            height: 800.0,
        },
        "relative to sut"
    );
    let matrix = UIElement::transform_to_visual(&sut, None);
    let absolute = uno_element::routed_event_args::EffectiveViewportChangedEventArgs {
        effective_viewport: seen[0].effective_viewport,
        ..seen[0]
    };
    let _ = absolute;
    assert!((matrix.offset_x - 42.0).abs() <= 0.5);
    assert!((matrix.offset_y - 42.0).abs() <= 0.5);
}

/// Given_FrameworkElement_EffectiveViewport.EVP_When_ScrollViewer.
#[test]
fn evp_when_scroll_viewer() {
    take_viewports();
    let sut = Border::create();
    set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
    let sv = scroll_viewer(100.0, 100.0, &sut);
    margin(&sv, 42.0, 42.0);
    let tree = Grid::create();
    support::append_child(&tree, &sv);
    listen(&sut);
    let root = window();
    root.set_content(&tree);
    root.layout().expect("layout");

    ScrollViewer::change_view_with_animation(&sv, None, Some(150.0), None, true).expect("change view");
    root.layout().expect("layout after scroll");
    let seen = take_viewports();
    let last = seen.last().expect("an EffectiveViewportChanged event");
    assert_eq!(
        last.effective_viewport,
        uno_types::Rect {
            x: 0.0,
            y: 150.0,
            width: 100.0,
            height: 100.0,
        },
        "relative to sut"
    );
    let matrix = UIElement::transform_to_visual(&sut, None);
    assert_eq!(
        uno_types::Rect {
            x: matrix.offset_x + last.effective_viewport.x,
            y: matrix.offset_y + last.effective_viewport.y,
            width: last.effective_viewport.width,
            height: last.effective_viewport.height,
        },
        uno_types::Rect {
            x: 42.0,
            y: 42.0,
            width: 100.0,
            height: 100.0,
        },
        "absolute"
    );
}

/// Given_FrameworkElement_EffectiveViewport.EVP_When_UnconstrainedNotClipped.
#[test]
fn evp_when_unconstrained_not_clipped() {
    take_viewports();
    let sut = Border::create();
    listen(&sut);
    let root = window();
    root.set_content(&sut);
    root.layout().expect("layout");
    let seen = take_viewports();
    assert_eq!(seen.len(), 1);
    assert_eq!(
        seen[0].effective_viewport,
        uno_types::Rect {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 800.0,
        }
    );
}

/// Given_FrameworkElement_EffectiveViewport.EVP_When_SVTree.
#[test]
fn evp_when_svtree() {
    take_viewports();
    let sut = Border::create();
    set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 256.0);
    set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 1024.0);
    let sv = scroll_viewer(512.0, 512.0, &sut);
    align(&sv, 0, 0);
    let root_border = Border::create();
    align(&root_border, 0, 0);
    Border::set_child(&root_border, Some(&sv)).expect("child");
    listen(&sv);
    listen(&sut);
    let root = window();
    root.set_content(&root_border);
    root.layout().expect("layout");
    let presenter = ScrollViewer::presenter(&sv).expect("presenter");
    listen(&presenter);
    UIElement::invalidate_measure(&sv);
    root.layout().expect("layout with presenter listener");

    let seen = take_viewports();

    let window_bounds = uno_types::Rect {
        x: 0.0,
        y: 0.0,
        width: 800.0,
        height: 800.0,
    };
    let sut_viewport = seen
        .iter()
        .find(|entry| entry.effective_viewport.width == 512.0 && entry.effective_viewport.height == 512.0)
        .expect("sut viewport")
        .effective_viewport;
    assert_eq!(
        sut_viewport,
        uno_types::Rect {
            x: -128.0,
            y: 0.0,
            width: 512.0,
            height: 512.0,
        }
    );
    assert!(seen.iter().filter(|entry| entry.effective_viewport == window_bounds).count() >= 2);

    take_viewports();
    ScrollViewer::change_view_with_animation(&sv, None, Some(512.0), None, true).expect("scroll");
    root.layout().expect("layout after scroll");
    let seen = take_viewports();
    assert_eq!(seen.len(), 1, "only the sut's viewport changed");
    assert_eq!(
        seen[0].effective_viewport,
        uno_types::Rect {
            x: -128.0,
            y: 512.0,
            width: 512.0,
            height: 512.0,
        }
    );
}

thread_local! {
    static DETACH_CALLS: RefCell<u32> = const { RefCell::new(0) };
    static DETACH_TOKEN: RefCell<Option<uno_element::HandlerToken>> = const { RefCell::new(None) };
}

extern "C" fn detach_on_raise(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let token = DETACH_TOKEN.with(|token| token.borrow_mut().take());
    if let Some(token) = token {
        UIElement::remove_handler(sender, token);
        DETACH_CALLS.with(|calls| *calls.borrow_mut() += 1);
    }
}

/// Given_FrameworkElement_EffectiveViewport.EVP_When_RemoveHandlerWhileRaisingEvent.
#[test]
fn evp_when_remove_handler_while_raising_event() {
    DETACH_CALLS.with(|calls| *calls.borrow_mut() = 0);
    let sut = Border::create();
    set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    let content = Grid::create();
    set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 1024.0);
    support::append_child(&content, &sut);
    let sv = scroll_viewer(512.0, 512.0, &content);
    let root = load(&sv);
    let token = UIElement::add_handler(
        &sut,
        FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED,
        detach_on_raise,
        std::ptr::null_mut(),
        None,
        false,
    );
    DETACH_TOKEN.with(|slot| *slot.borrow_mut() = Some(token));

    ScrollViewer::change_view_with_animation(&sv, None, Some(512.0), None, true).expect("scroll");
    root.layout().expect("layout after scroll");
    assert_eq!(DETACH_CALLS.with(|calls| *calls.borrow()), 1, "the handler ran once and detached");
}

thread_local! {
    static EVP_CALLS: RefCell<u32> = const { RefCell::new(0) };
}

extern "C" fn count_viewport(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    EVP_CALLS.with(|calls| *calls.borrow_mut() += 1);
}

/// Given_FrameworkElement_EffectiveViewport.When_EVP_ScrollContentPresenter.
#[test]
fn when_evp_scroll_content_presenter() {
    EVP_CALLS.with(|calls| *calls.borrow_mut() = 0);
    let border = Border::create();
    set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 4192.0);
    set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 256.0);
    let sv = scroll_viewer(256.0, 512.0, &border);
    let root = load(&sv);
    let presenter = ScrollViewer::presenter(&sv).expect("presenter");
    for element in [&presenter, &border] {
        UIElement::add_handler(
            element,
            FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED,
            count_viewport,
            std::ptr::null_mut(),
            None,
            false,
        );
    }
    ScrollViewer::scroll_to_vertical_offset(&sv, 100.0).expect("scroll");
    root.layout().expect("layout after scroll");
    assert_eq!(EVP_CALLS.with(|calls| *calls.borrow()), 2, "one event for the presenter and one for the border");
}

/// Given_FrameworkElement_EffectiveViewport.When_EVP_ZeroHeight_ScrollViewer_Then_Empty.
#[test]
fn when_evp_zero_height_scroll_viewer_then_empty() {
    take_viewports();
    let border = Border::create();
    set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 256.0);
    let sv = scroll_viewer(256.0, 0.0, &border);
    listen(&border);
    let _root = load(&sv);
    let seen = take_viewports();
    assert!(!seen.is_empty());
    let viewport = seen.last().expect("viewport").effective_viewport;
    assert!(
        viewport.width == f64::NEG_INFINITY || viewport.height == f64::NEG_INFINITY,
        "an empty effective viewport (inf, inf, -inf, -inf), got {viewport:?}"
    );
}

/// Given_FrameworkElement_EffectiveViewport.When_EVP_Initial_Proc_Base.
#[test]
fn when_evp_initial_proc_base() {
    take_viewports();
    let panel = StackPanel::create();
    let filler = Border::create();
    set_f64(&filler, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    set_f64(&filler, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    let sut = Border::create();
    set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    support::append_child(&panel, &filler);
    support::append_child(&panel, &sut);
    listen(&sut);
    let root = window();
    root.set_content(&panel);
    root.layout().expect("layout");
    assert_eq!(take_viewports().len(), 1, "EVPChanged proc'd once");
}

/// Given_FrameworkElement_EffectiveViewport.When_EVP_Initial_Proc_SVNested.
#[test]
fn when_evp_initial_proc_svnested() {
    take_viewports();
    let panel = StackPanel::create();
    let filler = Border::create();
    set_f64(&filler, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    set_f64(&filler, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    let sut = Border::create();
    set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    support::append_child(&panel, &filler);
    support::append_child(&panel, &sut);
    let sv = scroll_viewer(50.0, 100.0, &panel);
    listen(&sut);
    let root = window();
    root.set_content(&sv);
    root.layout().expect("layout");
    assert_eq!(take_viewports().len(), 1, "EVPChanged proc'd once");
}

// ---- Task 3: ported Given_UIElement.TransformToVisual rows ----

use uno_meta::tables::PROP_CONTROL_PADDING;

fn set_padding(element: &DependencyObject, padding: Thickness) {
    set(element, PROP_CONTROL_PADDING, Value::Struct(StructValue::Thickness(padding)));
}

/// Emulates the Fluent template's `ScrollContentPresenter Margin="{TemplateBinding Padding}"`.
fn bind_presenter_padding(root: &support::TestRoot, sv: &Strong<DependencyObject>) {
    let padding = match sv.get_value(PropertyIndex(PROP_CONTROL_PADDING)) {
        Value::Struct(StructValue::Thickness(padding)) => padding,
        _ => return,
    };
    let Some(presenter) = ScrollViewer::presenter(sv) else {
        return;
    };
    set(
        &presenter,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Value::Struct(StructValue::Thickness(padding)),
    );
    UIElement::invalidate_measure(&presenter);
    UIElement::invalidate_arrange(sv);
    root.layout().expect("layout with padding");
}

fn transformed_point(from: &Strong<DependencyObject>, to: &Strong<DependencyObject>) -> (f64, f64) {
    let matrix = UIElement::transform_to_visual(from, Some(to));
    (matrix.offset_x, matrix.offset_y)
}

/// Given_UIElement.TransformToVisual.When_TransformToVisual_From_ScrollViewer.
#[test]
fn when_transform_to_visual_from_scroll_viewer() {
    let inner_border = Border::create();
    set_f64(&inner_border, PROP_FRAMEWORKELEMENT_WIDTH, 140.0);
    set_f64(&inner_border, PROP_FRAMEWORKELEMENT_HEIGHT, 60.0);
    let top = Border::create();
    set_f64(&top, PROP_FRAMEWORKELEMENT_WIDTH, 170.0);
    set_f64(&top, PROP_FRAMEWORKELEMENT_HEIGHT, 140.0);
    let bottom = Border::create();
    set_f64(&bottom, PROP_FRAMEWORKELEMENT_WIDTH, 170.0);
    set_f64(&bottom, PROP_FRAMEWORKELEMENT_HEIGHT, 640.0);
    let panel = StackPanel::create();
    support::append_child(&panel, &top);
    support::append_child(&panel, &inner_border);
    support::append_child(&panel, &bottom);
    let sv = scroll_viewer(f64::NAN, f64::NAN, &panel);
    let grid = Grid::create();
    set_f64(&grid, PROP_FRAMEWORKELEMENT_HEIGHT, 320.0);
    margin(&grid, 76.0, 76.0);
    support::append_child(&grid, &sv);
    let host = Grid::create();
    align(&host, 0, 0);
    support::append_child(&host, &grid);
    let root = window();
    root.set_content(&host);
    root.layout().expect("layout");

    assert!((transformed_point(&sv, &host).1 - 76.0).abs() <= 1.0);
    assert!((transformed_point(&inner_border, &host).1 - 216.0).abs() <= 1.0);

    ScrollViewer::change_view_with_animation(&sv, None, Some(96.0), None, true).expect("scroll 96");
    root.layout().expect("layout");
    assert!((transformed_point(&sv, &host).1 - 76.0).abs() <= 1.0);
    assert!((transformed_point(&inner_border, &host).1 - 120.0).abs() <= 1.0);

    ScrollViewer::change_view_with_animation(&sv, None, Some(2000.0), None, true).expect("scroll to end");
    root.layout().expect("layout");
    assert_eq!(ScrollViewer::vertical_offset(&sv), 520.0);
    assert!((transformed_point(&sv, &host).1 - 76.0).abs() <= 1.0);
    assert!((transformed_point(&inner_border, &host).1 - -304.0).abs() <= 1.0);
}

/// Given_UIElement.TransformToVisual.When_PaddedElementInScrollViewer_Then_TransformToVisual.
#[test]
fn when_padded_element_in_scroll_viewer_then_transform_to_visual() {
    for (h_align, v_align, margin_value) in [(0, 0, 0.0), (0, 0, 10.0), (1, 1, 0.0), (2, 2, 10.0), (3, 3, 0.0)] {
        let sut = Border::create();
        align(&sut, h_align, v_align);
        set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
        set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
        set(
            &sut,
            PROP_FRAMEWORKELEMENT_MARGIN,
            Value::Struct(StructValue::Thickness(Thickness {
                left: margin_value,
                top: margin_value,
                right: margin_value,
                bottom: margin_value,
            })),
        );
        let sv = scroll_viewer(200.0, 200.0, &sut);
        let root = window();
        root.set_content(&sv);
        root.layout().expect("layout");

        let expected_x = match h_align {
            0 => margin_value,
            2 => 200.0 - 100.0 - margin_value,
            _ => (200.0 - 2.0 * margin_value - 100.0) / 2.0 + margin_value,
        };
        let expected_y = match v_align {
            0 => margin_value,
            2 => 200.0 - 100.0 - margin_value,
            _ => (200.0 - 2.0 * margin_value - 100.0) / 2.0 + margin_value,
        };
        let (x, y) = transformed_point(&sut, &sv);
        assert!((x - expected_x).abs() <= 1.0, "hAlign {h_align} margin {margin_value}: x={x}");
        assert!((y - expected_y).abs() <= 1.0, "vAlign {v_align} margin {margin_value}: y={y}");
    }
}

/// Given_UIElement.TransformToVisual.When_PaddedElementBiggerThanParentScrollViewer_Then_TransformToVisual.
/// The Skia rows allow Center and Right/Bottom only on a scrollable axis.
#[test]
fn when_padded_element_bigger_than_parent_scroll_viewer_then_transform_to_visual() {
    use uno_meta::tables::{
        PROP_BORDER_BACKGROUND, PROP_BORDER_BORDERBRUSH, PROP_BORDER_BORDERTHICKNESS,
        PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE,
        PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_VERTICALSCROLLMODE,
    };

    let axes = [(0, false), (3, false), (0, true), (1, true), (2, true), (3, true)];
    let uniform = |v| Thickness { left: v, top: v, right: v, bottom: v };
    let brush = |color| Value::Object(uno_props::SolidColorBrush::from_string(color).unwrap());
    for (h, horizontal) in axes {
        for (v, vertical) in axes {
            for (border, margin) in [(0.0, 0.0), (10.0, 0.0), (0.0, 10.0), (10.0, 10.0)] {
                let sut = Border::create();
                align(&sut, h, v);
                set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
                set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
                support::set_thickness(&sut, PROP_FRAMEWORKELEMENT_MARGIN, uniform(margin));
                support::set_thickness(&sut, PROP_BORDER_BORDERTHICKNESS, uniform(border));
                set(&sut, PROP_BORDER_BORDERBRUSH, brush("#FFFF0000"));
                set(&sut, PROP_BORDER_BACKGROUND, brush("#FFFFC0CB"));

                let sv = scroll_viewer(200.0, 200.0, &sut);
                // Auto / Disabled visibility and Enabled / Disabled scroll mode.
                set_enum(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, horizontal.into());
                set_enum(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, horizontal.into());
                set_enum(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, vertical.into());
                set_enum(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLMODE, vertical.into());
                let outer = Border::create();
                set_f64(&outer, PROP_FRAMEWORKELEMENT_WIDTH, 204.0);
                set_f64(&outer, PROP_FRAMEWORKELEMENT_HEIGHT, 204.0);
                support::set_thickness(&outer, PROP_BORDER_BORDERTHICKNESS, uniform(2.0));
                set(&outer, PROP_BORDER_BORDERBRUSH, brush("#FF0000FF"));
                Border::set_child(&outer, Some(&sv)).unwrap();
                let root = load(&outer);

                let width = ScrollViewer::scrollable_width(&sv);
                let height = ScrollViewer::scrollable_height(&sv);
                let mut offsets = vec![(0.0, 0.0)];
                if horizontal {
                    assert!(width > 0.0);
                    offsets.extend([(width / 2.0, 0.0), (width, 0.0)]);
                }
                if vertical {
                    assert!(height > 0.0);
                    offsets.extend([(0.0, height / 2.0), (0.0, height)]);
                }
                if horizontal && vertical {
                    offsets.extend([(width / 2.0, height / 2.0), (width, height)]);
                }
                for (x, y) in offsets {
                    ScrollViewer::change_view_with_animation(&sv, Some(x), Some(y), None, true).unwrap();
                    root.layout().expect("layout after ChangeView");
                    let m = UIElement::transform_to_visual(&sut, Some(&sv));
                    // TransformBounds of (0, 0, 300, 300) under the affine matrix.
                    let actual = [
                        m.offset_x + 300.0 * (m.m11.min(0.0) + m.m21.min(0.0)),
                        m.offset_y + 300.0 * (m.m12.min(0.0) + m.m22.min(0.0)),
                        300.0 * (m.m11.abs() + m.m21.abs()),
                        300.0 * (m.m12.abs() + m.m22.abs()),
                    ];
                    let expected = [margin - x, margin - y, 300.0, 300.0];
                    assert!(
                        actual.iter().zip(expected).all(|(a, e)| (a - e).abs() <= 1.0),
                        "align=({h},{v}) scroll=({horizontal},{vertical}) border={border} margin={margin} \
                         offset=({x},{y}): {actual:?} != {expected:?}"
                    );
                }
            }
        }
    }
}

/// The triple-nesting scene: outer > middle > inner > item, each ScrollViewer with 20 px Padding.
fn triple_scene() -> (
    support::TestRoot,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let item = Border::create();
    set_f64(&item, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    let inner = templated(&item);
    set_padding(&inner, Thickness { left: 20.0, top: 20.0, right: 20.0, bottom: 20.0 });
    let middle = templated(&inner);
    set_padding(&middle, Thickness { left: 20.0, top: 20.0, right: 20.0, bottom: 20.0 });
    let outer = templated(&middle);
    set_f64(&outer, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    set_f64(&outer, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    set_padding(&outer, Thickness { left: 20.0, top: 20.0, right: 20.0, bottom: 20.0 });
    let root = load(&outer);
    bind_presenter_padding(&root, &outer);
    bind_presenter_padding(&root, &middle);
    bind_presenter_padding(&root, &inner);
    root.layout().expect("layout");
    (root, outer, middle, inner, item)
}

/// Given_UIElement.TransformToVisual.When_Basic_Triple_Nesting.
#[test]
fn when_basic_triple_nesting() {
    let (_root, outer, middle, inner, item) = triple_scene();
    assert_eq!(transformed_point(&item, &inner), (60.0, 60.0));
    assert_eq!(transformed_point(&item, &middle), (80.0, 80.0));
    assert_eq!(transformed_point(&item, &outer), (100.0, 100.0));
}

/// Given_UIElement.TransformToVisual.When_Triple_Nesting_Margin_Item.
#[test]
fn when_triple_nesting_margin_item() {
    let (root, outer, middle, inner, item) = triple_scene();
    margin(&item, 0.0, 500.0);
    root.layout().expect("layout");
    assert_eq!(transformed_point(&item, &inner), (60.0, 520.0));
    assert_eq!(transformed_point(&item, &middle), (80.0, 540.0));
    assert_eq!(transformed_point(&item, &outer), (100.0, 560.0));
}

/// Given_UIElement.TransformToVisual.When_Triple_Nesting_Scroll_Paddings.
#[test]
fn when_triple_nesting_scroll_paddings() {
    let (root, outer, middle, inner, item) = triple_scene();
    margin(&item, 0.0, 500.0);
    set_padding(&middle, Thickness { left: 30.0, top: 300.0, right: 0.0, bottom: 0.0 });
    set_padding(&outer, Thickness { left: 0.0, top: 200.0, right: 10.0, bottom: 0.0 });
    root.layout().expect("layout");
    bind_presenter_padding(&root, &outer);
    bind_presenter_padding(&root, &middle);
    bind_presenter_padding(&root, &inner);
    root.layout().expect("layout");
    assert_eq!(transformed_point(&item, &inner), (80.0, 520.0));
    assert_eq!(transformed_point(&item, &middle), (110.0, 820.0));
    assert_eq!(transformed_point(&item, &outer), (110.0, 1020.0));
}

/// Given_UIElement.TransformToVisual.When_Double_Nesting_Scroll_Offsets.
#[test]
fn when_double_nesting_scroll_offsets() {
    let item = Border::create();
    set_f64(&item, PROP_FRAMEWORKELEMENT_WIDTH, 500.0);
    set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
    let inner = scroll_viewer(400.0, 400.0, &item);
    set_padding(&inner, Thickness { left: 20.0, top: 20.0, right: 20.0, bottom: 20.0 });
    let outer = scroll_viewer(300.0, 300.0, &inner);
    set_padding(&outer, Thickness { left: 20.0, top: 20.0, right: 20.0, bottom: 20.0 });
    let root = load(&outer);
    bind_presenter_padding(&root, &outer);
    bind_presenter_padding(&root, &inner);
    root.layout().expect("layout");

    ScrollViewer::change_view_with_animation(&inner, Some(0.0), Some(100.0), None, true).expect("scroll");
    root.layout().expect("layout");
    assert_eq!(transformed_point(&item, &inner), (20.0, -80.0));
    assert_eq!(transformed_point(&item, &outer), (40.0, -60.0));
}
