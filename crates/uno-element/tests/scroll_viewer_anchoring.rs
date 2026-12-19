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

use uno_base::Strong;
use uno_element::scrolling::ScrollViewer;
use uno_element::{
    Border, ContentControl, Control, ControlTemplate, Grid, Panel, ScrollContentPresenter, StackPanel, TemplateContext,
    TemplateFactory, UIElement, UIElementCollection, prepare_frame,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_SCROLLVIEWER_VERTICALANCHORRATIO,
    TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_types::SizeF;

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

#[allow(dead_code)]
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
