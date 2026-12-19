//! ItemsRepeater inside a ScrollViewer (LAYT-04, SC3): anchoring, ItemsRepeaterScrollHost,
//! phasing on pump time, RepeaterAutomationPeer and tab order, and the scroll-dependent
//! upstream repeater tests.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ItemsRepeaterScrollHost.cpp
//!   winui@14364e6c src/controls/dev/Repeater/Phaser.cpp
//!   winui@14364e6c src/controls/dev/Repeater/BuildTreeScheduler.cpp
//!   winui@14364e6c src/controls/dev/Repeater/RepeaterAutomationPeer.cpp
//!   winui@14364e6c src/controls/dev/Repeater/ChildrenInTabFocusOrderIterable.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/Given_ItemsRepeater.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/Given_ItemsRepeater_FastScroll.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/Given_ItemsRepeater_Leak.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/RepeaterTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/RepeaterFocusTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/EffectiveViewportScrollViewerTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/PhasingTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ViewportTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/AccessibilityTests.mux.cs

mod support;

use std::cell::RefCell;

use uno_base::Strong;
use uno_element::repeater::{
    ElementFactory, ElementFactoryError, ElementFactoryOverrides, ItemsRepeater, StackLayout,
};
use uno_element::scrolling::ScrollViewer;
use uno_element::{
    Border, ContentControl, Control, ControlTemplate, Grid, ItemCollection, ScrollContentPresenter,
    TemplateContext, TemplateFactory, UIElement,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE,
    PROP_SCROLLVIEWER_VERTICALANCHORRATIO, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_VERTICALSCROLLMODE, TYPE_ELEMENTFACTORY, TYPE_SCROLLVIEWER,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::SizeF;

const ITEM_HEIGHT: f64 = 100.0;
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

/// Vertical-only scrolling ScrollViewer around `content`.
fn vertical_scroll_viewer(width: f64, height: f64, content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let sv = scroll_viewer(width, height, content);
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(0));
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(0));
    set(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, Value::Enum(1));
    set(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLMODE, Value::Enum(1));
    sv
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

/// The data indices realised by the repeater's layout.
fn realized(repeater: &Strong<DependencyObject>, count: i32) -> Vec<i32> {
    (0..count)
        .filter(|&index| ItemsRepeater::try_get_element(repeater, index).is_some())
        .collect()
}

fn scroll_to(root: &support::TestRoot, sv: &Strong<DependencyObject>, vertical: f64) {
    let _ = ScrollViewer::change_view_with_animation(sv, None, Some(vertical), None, true).expect("finite");
    idle(root);
    // A second pass lets the freshly realised elements enter the prepared-and-arranged list
    // that the next measure registers as scroll anchor candidates.
    root.layout().expect("layout");
}

// --- Task 1: tracer ---

/// A counting `ElementFactory` that creates fixed-height Borders.
#[derive(Default)]
struct FactoryState {
    created: usize,
    recycled: usize,
}

fn factory_get(
    factory: &DependencyObject,
    _data: &Value,
    _parent: Option<&Strong<DependencyObject>>,
) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
    if let Some(ctx) = ElementFactory::ctx(factory)
        && let Some(state) = ctx.downcast_ref::<RefCell<FactoryState>>()
    {
        state.borrow_mut().created += 1;
    }
    let border = Border::create();
    size(&border, VIEWPORT_SIZE, ITEM_HEIGHT);
    Ok(Some(border))
}

fn factory_recycle(
    factory: &DependencyObject,
    _element: &Strong<DependencyObject>,
    _parent: Option<&Strong<DependencyObject>>,
) -> Result<(), ElementFactoryError> {
    if let Some(ctx) = ElementFactory::ctx(factory)
        && let Some(state) = ctx.downcast_ref::<RefCell<FactoryState>>()
    {
        state.borrow_mut().recycled += 1;
    }
    Ok(())
}

static FACTORY_OVERRIDES: ElementFactoryOverrides = ElementFactoryOverrides {
    get_element_core: Some(factory_get),
    recycle_element_core: Some(factory_recycle),
};

static FACTORY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ELEMENTFACTORY),
    base: Some(ElementFactory::class_vtable()),
    overrides: Some(&FACTORY_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn counting_factory() -> (Strong<DependencyObject>, std::rc::Rc<RefCell<FactoryState>>) {
    let state = std::rc::Rc::new(RefCell::new(FactoryState::default()));
    let ctx: std::rc::Rc<dyn std::any::Any> = state.clone();
    let factory = ElementFactory::create_derived(TypeIndex(TYPE_ELEMENTFACTORY), &FACTORY_VTABLE, Some(ctx));
    (factory, state)
}

fn collection_of(count: usize) -> Strong<DependencyObject> {
    let collection = ItemCollection::create();
    for index in 0..count {
        ItemCollection::append(&collection, Value::I32(index as i32));
    }
    collection
}

#[test]
fn stack_layout_repeater_in_scroll_viewer_virtualises_and_recycles_on_change_view() {
    let collection = collection_of(1000);
    let (factory, state) = counting_factory();
    let layout = StackLayout::create();
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection)).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout");
    let sv = vertical_scroll_viewer(VIEWPORT_SIZE, VIEWPORT_SIZE, &repeater);
    let root = load(&sv);

    let initial = realized(&repeater, 1000);
    assert!(
        initial.first() == Some(&0) && initial.len() <= 10,
        "the 300 px viewport realises only its first items, got {initial:?}"
    );
    let created_initially = state.borrow().created;
    assert!(created_initially <= 10, "bounded initial realisation, created {created_initially}");

    scroll_to(&root, &sv, 15_000.0);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 15_000.0);

    // The realisation window is the 15,000..15,300 viewport plus the cache buffer; it must
    // cover the new window and hold nothing from the old one.
    let scrolled = realized(&repeater, 1000);
    assert!(
        [150, 151, 152].iter().all(|i| scrolled.contains(i))
            && scrolled.iter().all(|&i| (120..=180).contains(&i))
            && scrolled.len() <= 30,
        "the new visible window after ChangeView to 15,000; got {scrolled:?}"
    );
    assert!(
        (0..4).all(|i| !scrolled.contains(&i)),
        "the earlier elements were recycled"
    );
    let state = state.borrow();
    assert!(state.recycled > 0, "the earlier elements were recycled through the factory; created {} recycled {}", state.created, state.recycled);
    assert!(state.created <= 40, "live element count stays bounded, created {}", state.created);
    drop(state);

    let anchor = ScrollViewer::current_anchor(&sv)
        .expect("the repeater's realised children register as anchor candidates with the ScrollViewer");
    assert!(
        anchor.parent().is_some_and(|parent| parent.ptr_eq(&repeater)),
        "the current anchor is a child of the repeater"
    );
}

#[test]
fn scrolling_keeps_the_anchor_element_in_place_when_content_grows_above_it() {
    let collection = collection_of(1000);
    let (factory, _state) = counting_factory();
    let layout = StackLayout::create();
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection)).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout");
    let sv = vertical_scroll_viewer(VIEWPORT_SIZE, VIEWPORT_SIZE, &repeater);
    set(&sv, PROP_SCROLLVIEWER_VERTICALANCHORRATIO, Value::F64(0.5));
    let root = load(&sv);

    scroll_to(&root, &sv, 15_000.0);
    let anchor = ScrollViewer::current_anchor(&sv).expect("anchor");
    let anchor_index = (0..1000)
        .find(|&index| ItemsRepeater::try_get_element(&repeater, index).is_some_and(|e| e.ptr_eq(&anchor)))
        .expect("the anchor is a realised element");
    let before = UIElement::layout_slot(&anchor).expect("arranged").y - ScrollViewer::vertical_offset(&sv) as f32;

    // Grow an item above the anchor: everything from item 150 down moves by 100 px.
    let above = ItemsRepeater::try_get_element(&repeater, anchor_index - 2).expect("realised item above the anchor");
    set(&above, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(ITEM_HEIGHT * 2.0));
    idle(&root);

    let after = UIElement::layout_slot(&anchor).expect("arranged").y - ScrollViewer::vertical_offset(&sv) as f32;
    assert!(
        (after - before).abs() < 0.5,
        "the anchor stays at the same viewport position: before {before}, after {after}, offset {}",
        ScrollViewer::vertical_offset(&sv)
    );
    let offset = ScrollViewer::vertical_offset(&sv);
    assert!(
        offset >= 15_100.0,
        "the offset shifted with the growth above the anchor, got {offset}"
    );
    // The estimate settles over the next passes; the anchor stays put and the offset stops
    // moving.
    idle(&root);
    let settled = ScrollViewer::vertical_offset(&sv);
    let relative = UIElement::layout_slot(&anchor).expect("arranged").y - settled as f32;
    assert!(
        (relative - before).abs() < 0.5,
        "the anchor stays at the same viewport position: before {before}, now {relative}"
    );
    idle(&root);
    assert!(
        (ScrollViewer::vertical_offset(&sv) - settled).abs() < 0.5,
        "the anchored offset is stable, {settled} -> {}",
        ScrollViewer::vertical_offset(&sv)
    );
}
