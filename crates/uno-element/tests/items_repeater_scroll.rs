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

// --- Task 2: ScrollHost, phasing, automation peer and tab order ---

use std::any::Any;
use std::rc::Rc;

use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::repeater::{
    DataTemplateComponent, ItemsRepeaterScrollHost, PHASE_REACHED_END, VirtualizingLayout,
    VirtualizingLayoutContext, VirtualizingLayoutOverrides, set_data_template_component,
};
use uno_element::scrolling::IScrollAnchorProvider;
use uno_element::{
    FindNextElementOptions, FocusManager, FocusNavigationDirection, FocusState,
};
use uno_meta::tables::{
    PROP_UIELEMENT_TABFOCUSNAVIGATION, TYPE_REPEATERAUTOMATIONPEER, TYPE_VIRTUALIZINGLAYOUT,
};
use uno_types::RectF;

/// A test layout that realizes the items in the order stored in its context (then any
/// remaining indices ascending), so the repeater's children order differs from data-index order.
fn ordered_measure(
    layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    available: SizeF,
) -> SizeF {
    let order = VirtualizingLayout::ctx(layout)
        .and_then(|ctx| ctx.downcast_ref::<Vec<i32>>().cloned())
        .unwrap_or_default();
    let count = VirtualizingLayoutContext::item_count(context);
    for index in order.into_iter().chain(0..count) {
        if let Some(element) = VirtualizingLayoutContext::get_or_create_element_at(context, index) {
            UIElement::measure(
                &element,
                SizeF {
                    width: available.width,
                    height: 40.0,
                },
            );
        }
    }
    SizeF {
        width: available.width,
        height: 40.0 * count as f32,
    }
}

fn ordered_arrange(
    _layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    final_size: SizeF,
) -> SizeF {
    let count = VirtualizingLayoutContext::item_count(context);
    for index in 0..count {
        if let Some(element) = VirtualizingLayoutContext::get_or_create_element_at(context, index) {
            UIElement::arrange(
                &element,
                RectF {
                    x: 0.0,
                    y: 40.0 * index as f32,
                    width: final_size.width,
                    height: 40.0,
                },
            );
        }
    }
    final_size
}

static ORDERED_OVERRIDES: VirtualizingLayoutOverrides = VirtualizingLayoutOverrides {
    measure_override: Some(ordered_measure),
    arrange_override: Some(ordered_arrange),
    ..VirtualizingLayoutOverrides::NONE
};

static ORDERED_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VIRTUALIZINGLAYOUT),
    base: Some(VirtualizingLayout::class_vtable()),
    overrides: Some(&ORDERED_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn ordered_layout(order: Vec<i32>) -> Strong<DependencyObject> {
    let ctx: Rc<dyn Any> = Rc::new(order);
    VirtualizingLayout::create_derived(TypeIndex(TYPE_VIRTUALIZINGLAYOUT), &ORDERED_VTABLE, Some(ctx))
}

/// An ElementFactory producing focusable `ContentControl`s (for tab order) or `TextBlock`s
/// (for the automation peer test: TextBlock ships its peer, ContentControl has none yet).
fn element_get(
    factory: &DependencyObject,
    data: &Value,
    _parent: Option<&Strong<DependencyObject>>,
) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
    let text = ElementFactory::ctx(factory)
        .and_then(|ctx| ctx.downcast_ref::<bool>().copied())
        .unwrap_or(false);
    let element = if text {
        let block = uno_element::TextBlock::create();
        let label = match data {
            Value::I32(value) => format!("Item #{value}"),
            _ => String::new(),
        };
        uno_element::TextBlock::set_text(&block, Value::Str(label.into())).expect("text");
        block
    } else {
        let control = uno_element::ContentControl::create();
        uno_element::ContentControl::set_content(&control, data.clone()).expect("content");
        control
    };
    size(&element, 100.0, 40.0);
    Ok(Some(element))
}

fn element_recycle(
    _factory: &DependencyObject,
    _element: &Strong<DependencyObject>,
    _parent: Option<&Strong<DependencyObject>>,
) -> Result<(), ElementFactoryError> {
    Ok(())
}

static ELEMENT_FACTORY_OVERRIDES: ElementFactoryOverrides = ElementFactoryOverrides {
    get_element_core: Some(element_get),
    recycle_element_core: Some(element_recycle),
};

static ELEMENT_FACTORY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ELEMENTFACTORY),
    base: Some(ElementFactory::class_vtable()),
    overrides: Some(&ELEMENT_FACTORY_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn element_factory(text_blocks: bool) -> Strong<DependencyObject> {
    let ctx: Rc<dyn Any> = Rc::new(text_blocks);
    ElementFactory::create_derived(TypeIndex(TYPE_ELEMENTFACTORY), &ELEMENT_FACTORY_VTABLE, Some(ctx))
}

fn addr(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

#[test]
fn tab_order_follows_data_index_when_children_are_realized_out_of_order() {
    let collection = collection_of(3);
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection)).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&element_factory(false))).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&ordered_layout(vec![1, 0, 2]))).expect("Layout");
    // WinUI's ItemsRepeater ctor sets TabFocusNavigation = Once; the upstream focus test
    // switches it to Local to walk every child.
    set(&repeater, PROP_UIELEMENT_TABFOCUSNAVIGATION, Value::Enum(0));
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    root.set_content(&repeater);
    idle(&root);

    let item = |index: i32| ItemsRepeater::try_get_element(&repeater, index).expect("realised");
    let (zero, one, two) = (item(0), item(1), item(2));
    // Children were realized in order 1, 0, 2 (so the raw children order is not index order).
    let children = ItemsRepeater::children(&repeater).expect("children");
    let first_child = match uno_element::UIElementCollection::get_at(&children, 0).expect("child") {
        Value::Object(child) => child,
        _ => panic!("child is an object"),
    };
    assert!(first_child.ptr_eq(&one), "children order is the realization order");

    let search = FindNextElementOptions::with_search_root(
        root.content_root().root_visual().expect("root visual"),
    );
    UIElement::focus(&two, FocusState::Keyboard);
    let next = FocusManager::find_next_element(FocusNavigationDirection::Next, Some(&search)).expect("next");
    assert!(next.ptr_eq(&zero), "Tab from index 2 goes to index 0, not the next child");
    UIElement::focus(&next, FocusState::Keyboard);
    let next = FocusManager::find_next_element(FocusNavigationDirection::Next, Some(&search)).expect("next");
    assert!(next.ptr_eq(&one), "Tab from index 0 goes to index 1");
    UIElement::focus(&next, FocusState::Keyboard);
    let next = FocusManager::find_next_element(FocusNavigationDirection::Next, Some(&search)).expect("next");
    assert!(next.ptr_eq(&two), "Tab from index 1 goes to index 2");

    UIElement::focus(&zero, FocusState::Keyboard);
    let previous =
        FocusManager::find_next_element(FocusNavigationDirection::Previous, Some(&search)).expect("previous");
    assert!(previous.ptr_eq(&two), "Shift+Tab from index 0 wraps to index 2");
}

#[test]
fn automation_peer_children_are_sorted_by_element_index() {
    let collection = collection_of(3);
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection)).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&element_factory(true))).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&ordered_layout(vec![1, 0, 2]))).expect("Layout");
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    root.set_content(&repeater);
    idle(&root);

    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&repeater).expect("peer");
    assert_eq!(peer.type_index(), TypeIndex(TYPE_REPEATERAUTOMATIONPEER));
    assert_eq!(AutomationPeer::get_automation_control_type(&peer).expect("type"), 26, "Group");

    let children = AutomationPeer::get_children(&peer).expect("children");
    let owners: Vec<usize> = children
        .iter()
        .map(|child| {
            let owner = FrameworkElementAutomationPeer::owner(child).expect("owner");
            addr(&owner)
        })
        .collect();
    let expected: Vec<usize> = (0..3)
        .map(|index| addr(&ItemsRepeater::try_get_element(&repeater, index).expect("realised")))
        .collect();
    assert_eq!(owners, expected, "peer children are ordered by data index");
}

/// A `DataTemplateComponent` that records every `ProcessBindings` call and advances one phase
/// per call until `num_phases - 1`.
struct TestPhasing {
    num_phases: i32,
    calls: RefCell<Vec<(i32, i32)>>,
}

impl DataTemplateComponent for TestPhasing {
    fn process_bindings(&self, item: &Value, _item_index: i32, phase: i32) -> i32 {
        let data = match item {
            Value::I32(value) => *value,
            _ => -1,
        };
        self.calls.borrow_mut().push((data, phase));
        if phase >= self.num_phases - 1 {
            PHASE_REACHED_END
        } else {
            phase + 1
        }
    }

    fn recycle(&self) {}
}

thread_local! {
    static PHASING_COMPONENTS: RefCell<Vec<Rc<TestPhasing>>> = const { RefCell::new(Vec::new()) };
}

fn phasing_factory(num_phases: i32) -> Strong<DependencyObject> {
    fn get(
        factory: &DependencyObject,
        _data: &Value,
        _parent: Option<&Strong<DependencyObject>>,
    ) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
        let num_phases = ElementFactory::ctx(factory)
            .and_then(|ctx| ctx.downcast_ref::<i32>().copied())
            .unwrap_or(1);
        let border = Border::create();
        size(&border, VIEWPORT_SIZE, ITEM_HEIGHT);
        let component = Rc::new(TestPhasing {
            num_phases,
            calls: RefCell::new(Vec::new()),
        });
        PHASING_COMPONENTS.with(|components| components.borrow_mut().push(Rc::clone(&component)));
        let _ = &component;
        set_data_template_component(
            &border,
            Some(Rc::clone(&component) as Rc<dyn DataTemplateComponent>),
        );
        Ok(Some(border))
    }
    fn recycle(
        _factory: &DependencyObject,
        _element: &Strong<DependencyObject>,
        _parent: Option<&Strong<DependencyObject>>,
    ) -> Result<(), ElementFactoryError> {
        Ok(())
    }
    static OVERRIDES: ElementFactoryOverrides = ElementFactoryOverrides {
        get_element_core: Some(get),
        recycle_element_core: Some(recycle),
    };
    static VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_ELEMENTFACTORY),
        base: Some(ElementFactory::class_vtable()),
        overrides: Some(&OVERRIDES),
        ..ClassVTable::EMPTY
    };
    PHASING_COMPONENTS.with(|components| components.borrow_mut().clear());
    let ctx: Rc<dyn Any> = Rc::new(num_phases);
    ElementFactory::create_derived(TypeIndex(TYPE_ELEMENTFACTORY), &VTABLE, Some(ctx))
}

#[test]
fn phased_elements_prepare_over_several_frames_within_the_budget() {
    const ITEMS: usize = 10;
    const PHASES: i32 = 6;
    let collection = collection_of(ITEMS);
    let layout = StackLayout::create();
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection)).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&phasing_factory(PHASES))).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout");
    let sv = vertical_scroll_viewer(VIEWPORT_SIZE, 1000.0, &repeater);
    let root = load(&sv);

    // Phase 0 ran when the elements were prepared.
    let calls = |from: usize| -> Vec<(i32, i32)> {
        PHASING_COMPONENTS.with(|components| {
            components
                .borrow()
                .iter()
                .flat_map(|component| component.calls.borrow()[from..].to_vec())
                .collect()
        })
    };
    let initial = calls(0);
    for index in 0..ITEMS as i32 {
        assert!(
            initial.contains(&(index, 0)),
            "phase 0 ran for item {index}: {initial:?}"
        );
    }

    // Drain the phased work through prepare_frame: each frame has a 40 ms budget and 40 work
    // items are charged 1 ms each, so 50 phase steps take at least two frames.
    let mut frames = Vec::new();
    let mut now_ns = 16_000_000;
    for _ in 0..20 {
        let before = PHASING_COMPONENTS.with(|components| {
            components
                .borrow()
                .iter()
                .map(|component| component.calls.borrow().len())
                .sum::<usize>()
        });
        let needs_frame = uno_element::prepare_frame(&root.content_root(), now_ns).expect("frame");
        let after = PHASING_COMPONENTS.with(|components| {
            components
                .borrow()
                .iter()
                .map(|component| component.calls.borrow().len())
                .sum::<usize>()
        });
        frames.push(after - before);
        now_ns += 16_000_000;
        if !needs_frame {
            break;
        }
    }
    assert!(frames.len() >= 2, "phased work spans several frames: {frames:?}");
    assert!(
        frames.iter().all(|&count| count <= 40),
        "each frame stays within the 40 ms budget: {frames:?}"
    );

    // Every item that stayed realized ran each phase in order (a discarded early element
    // leaves a component with only phase 0).
    let expected: Vec<i32> = (0..PHASES).collect();
    let mut complete: Vec<i32> = PHASING_COMPONENTS.with(|components| {
        components
            .borrow()
            .iter()
            .filter_map(|component| {
                let calls = component.calls.borrow();
                let phases: Vec<i32> = calls.iter().map(|(_, phase)| *phase).collect();
                (phases == expected).then(|| calls[0].0)
            })
            .collect()
    });
    complete.sort_unstable();
    complete.dedup();
    assert_eq!(
        complete,
        (0..ITEMS as i32).collect::<Vec<_>>(),
        "every item ran phases 0..{PHASES} in order"
    );
}

#[test]
fn scroll_host_hosts_scroll_viewer_and_provides_anchoring() {
    let collection = collection_of(1000);
    let (factory, _state) = counting_factory();
    let layout = StackLayout::create();
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection)).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout");
    let sv = vertical_scroll_viewer(VIEWPORT_SIZE, VIEWPORT_SIZE, &repeater);
    let host = ItemsRepeaterScrollHost::create();
    size(&host, 300.0, 300.0);
    set(&host, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&host, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    ItemsRepeaterScrollHost::set_scroll_viewer(&host, Some(&sv)).expect("ScrollViewer");
    // Upstream uses HorizontalAnchorRatio for the vertical edge (`GetAnchorElement`).
    ItemsRepeaterScrollHost::set_horizontal_anchor_ratio(&host, 0.5).expect("ratio");
    let root = load(&host);

    assert!(ItemsRepeaterScrollHost::scroll_viewer(&host).expect("hosted").ptr_eq(&sv));
    assert_eq!(
        UIElement::layout_slot(&sv).expect("arranged"),
        RectF {
            x: 0.0,
            y: 0.0,
            width: 300.0,
            height: 300.0
        },
        "the host measures and arranges its ScrollViewer at its final size"
    );

    scroll_to(&root, &sv, 15_000.0);
    for index in 148..=154 {
        if let Some(element) = ItemsRepeater::try_get_element(&repeater, index) {
            IScrollAnchorProvider::register_anchor_candidate(&host, &element);
        }
    }
    let anchor = IScrollAnchorProvider::current_anchor(&host).expect("anchor");
    let anchor_index = (0..1000)
        .find(|&index| {
            ItemsRepeater::try_get_element(&repeater, index).is_some_and(|e| e.ptr_eq(&anchor))
        })
        .expect("anchor is a realised element");
    assert_eq!(anchor_index, 151, "the anchor is the element at the viewport centre");
    assert!(
        ItemsRepeaterScrollHost::current_anchor(&host).is_some_and(|a| a.ptr_eq(&anchor)),
        "CurrentAnchor matches the provider's anchor"
    );

    IScrollAnchorProvider::unregister_anchor_candidate(&host, &anchor);
    let next = IScrollAnchorProvider::current_anchor(&host).expect("next anchor");
    assert!(!next.ptr_eq(&anchor), "an unregistered candidate is not selected");
}
