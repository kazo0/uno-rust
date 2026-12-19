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
