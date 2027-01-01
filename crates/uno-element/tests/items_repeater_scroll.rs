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
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/EffectiveViewportScrollPresenterTests.mux.cs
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
    PROP_ITEMSREPEATER_VERTICALCACHELENGTH,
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
    DataTemplateComponent, ItemsRepeaterScrollHost, ItemsSourceView, PHASE_REACHED_END, VirtualizingLayout,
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

// --- Task 3: ported upstream repeater test files -------------------------------------------

use uno_element::repeater::{
    NonVirtualizingLayout, NonVirtualizingLayoutContext, NonVirtualizingLayoutOverrides, RecyclePool,
    RecyclingElementFactory,
};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_TEXTBLOCK_TEXT, TYPE_NONVIRTUALIZINGLAYOUT, TYPE_TEXTBLOCK,
};

fn strings_collection(values: &[&str]) -> Strong<DependencyObject> {
    let collection = ItemCollection::create();
    for value in values {
        ItemCollection::append(&collection, Value::Str((*value).into()));
    }
    collection
}

fn numbered_strings(count: usize) -> Strong<DependencyObject> {
    let collection = ItemCollection::create();
    for index in 0..count {
        ItemCollection::append(&collection, Value::Str(format!("Item #{index}").into()));
    }
    collection
}

fn data_context(element: &DependencyObject) -> Value {
    element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT))
}

/// `<TextBlock Text="{Binding}"/>`.
fn bound_text_block_recipe(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let text_block = uno_element::TextBlock::create();
    let binding = uno_binding::Binding::with_path("");
    uno_binding::set_binding(&text_block, PropertyIndex(PROP_TEXTBLOCK_TEXT), &binding);
    text_block
}

fn bound_text_template() -> Strong<DependencyObject> {
    uno_element::DataTemplate::create(TemplateFactory::new(bound_text_block_recipe))
}

/// `<Border Width="100" Height="100"><TextBlock Text="{Binding}"/></Border>`.
fn bound_border_recipe(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let height = cx
        .ctx()
        .and_then(|ctx| ctx.downcast_ref::<f64>().copied())
        .unwrap_or(100.0);
    let border = Border::create();
    size(&border, 100.0, height);
    let text_block = uno_element::TextBlock::create();
    let binding = uno_binding::Binding::with_path("");
    uno_binding::set_binding(&text_block, PropertyIndex(PROP_TEXTBLOCK_TEXT), &binding);
    Border::set_child(&border, Some(&text_block)).expect("child");
    border
}

fn bound_border_template(height: f64) -> Strong<DependencyObject> {
    uno_element::DataTemplate::create(TemplateFactory::with_context(bound_border_recipe, Rc::new(height)))
}

fn text_of(element: &DependencyObject) -> String {
    if element.type_index() == TypeIndex(TYPE_TEXTBLOCK) {
        return match uno_element::TextBlock::text(element) {
            Value::Str(text) => text.to_string(),
            _ => String::new(),
        };
    }
    String::new()
}

fn children_list(repeater: &Strong<DependencyObject>) -> Vec<Strong<DependencyObject>> {
    let Some(children) = ItemsRepeater::children(repeater) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for index in 0..uno_element::UIElementCollection::size(&children) {
        if let Ok(Value::Object(child)) = uno_element::UIElementCollection::get_at(&children, index) {
            out.push(child);
        }
    }
    out
}

/// Upstream `SUT.MaterializedElements`: children that are not parked off-screen.
fn materialized_elements(repeater: &Strong<DependencyObject>) -> Vec<Strong<DependencyObject>> {
    children_list(repeater)
        .into_iter()
        .filter(|child| {
            UIElement::layout_slot(child)
                .map(|slot| slot.y > -1000.0 && slot.x > -1000.0)
                .unwrap_or(false)
        })
        .collect()
}

fn materialized_texts(repeater: &Strong<DependencyObject>) -> Vec<String> {
    materialized_elements(repeater)
        .iter()
        .map(|element| text_of(element))
        .filter(|text| !text.is_empty())
        .collect()
}

fn materialized_data_contexts(repeater: &Strong<DependencyObject>) -> Vec<String> {
    materialized_elements(repeater)
        .iter()
        .filter_map(|child| match data_context(child) {
            Value::Str(text) => Some(text.to_string()),
            Value::I32(value) => Some(value.to_string()),
            _ => None,
        })
        .collect()
}

/// Upstream `SUT`: Border > ScrollViewer > ItemsRepeater (StackLayout, bound Border template).
struct ScrollSut {
    root: Strong<DependencyObject>,
    sv: Strong<DependencyObject>,
    repeater: Strong<DependencyObject>,
    source: Strong<DependencyObject>,
}

fn create_scroll_sut_with(
    source: Strong<DependencyObject>,
    template: Strong<DependencyObject>,
    width: f64,
    height: f64,
) -> ScrollSut {
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(source.clone())).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&template)).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&StackLayout::create())).expect("Layout");
    let sv = vertical_scroll_viewer(width, height, &repeater);
    let root = Border::create();
    size(&root, width, height);
    Border::set_child(&root, Some(&sv)).expect("child");
    ScrollSut {
        root,
        sv,
        repeater,
        source,
    }
}

fn create_scroll_sut(count: usize, width: f64, height: f64) -> ScrollSut {
    create_scroll_sut_with(
        numbered_strings(count),
        bound_border_template(100.0),
        width,
        height,
    )
}

impl ScrollSut {
    fn load(&self) -> support::TestRoot {
        let root = support::TestRoot::new(SizeF { width: 800.0, height: 800.0 }, 1.0);
        root.set_content(&self.root);
        idle(&root);
        root
    }

    fn unload(&self, root: &support::TestRoot) {
        let other = uno_element::TextBlock::create();
        uno_element::TextBlock::set_text(&other, Value::Str("IR unloaded".into())).expect("text");
        Border::set_child(&self.root, Some(&other)).expect("child");
        idle(root);
    }

    fn reload(&self, root: &support::TestRoot) {
        Border::set_child(&self.root, Some(&self.sv)).expect("child");
        idle(root);
    }
}

// Given_ItemsRepeater.cs

#[test]
fn when_no_scroll_viewer_then_show_more_than_first_item() {
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(strings_collection(&["Item_1", "Item_2"])))
        .expect("ItemsSource");
    let root = support::TestRoot::new(SizeF { width: 200.0, height: 300.0 }, 1.0);
    root.set_content(&repeater);
    idle(&root);
    let texts = materialized_texts(&repeater);
    assert!(texts.contains(&"Item_2".to_string()), "second item realized without a ScrollViewer: {texts:?}");
}

#[test]
fn when_unload_and_reload_then_unsubscribe_and_resubscribe_to_effective_viewport_changed() {
    let sut = create_scroll_sut(10, 250.0, 500.0);
    let root = sut.load();
    assert!(!materialized_elements(&sut.repeater).is_empty(), "items realized on first load");

    sut.unload(&root);
    sut.reload(&root);
    assert!(!materialized_elements(&sut.repeater).is_empty(), "items realized again after reload");

    // After reload the repeater is subscribed to its effective viewport again: scrolling drives
    // a new realization window.
    scroll_to(&root, &sut.sv, 500.0);
    let scrolled = materialized_data_contexts(&sut.repeater);
    assert!(
        scrolled.iter().any(|item| item == "Item #5" || item == "Item #6"),
        "a viewport change after reload re-materializes the scrolled-to items: {scrolled:?}"
    );
}

#[test]
fn when_unload_and_reload_then_still_listen_to_collection_changed() {
    let sut = create_scroll_sut(3, 250.0, 500.0);
    let root = sut.load();
    assert_eq!(materialized_elements(&sut.repeater).len(), 3);

    sut.unload(&root);
    sut.reload(&root);
    assert_eq!(materialized_elements(&sut.repeater).len(), 3, "reload state");

    ItemCollection::append(&sut.source, Value::Str("Additional item".into()));
    idle(&root);
    assert_eq!(materialized_elements(&sut.repeater).len(), 4, "add after reload");

    ItemCollection::set_at(&sut.source, 1, Value::Str("Item #1 - Edited".into())).expect("edit");
    idle(&root);
    assert!(
        materialized_data_contexts(&sut.repeater).contains(&"Item #1 - Edited".to_string()),
        "edit after reload"
    );

    ItemCollection::remove_at(&sut.source, 2).expect("remove");
    idle(&root);
    assert_eq!(materialized_elements(&sut.repeater).len(), 3, "remove after reload");

    ItemCollection::clear(&sut.source);
    idle(&root);
    assert_eq!(materialized_elements(&sut.repeater).len(), 0, "clear after reload");
}

#[test]
fn when_unload_and_reload_then_re_materialize_items() {
    let sut = create_scroll_sut(500, 250.0, 500.0);
    let root = sut.load();
    scroll_to(&root, &sut.sv, 10_000.0);
    let middle = materialized_data_contexts(&sut.repeater);
    assert!(!middle.is_empty());

    sut.unload(&root);
    sut.reload(&root);
    let reloaded = materialized_data_contexts(&sut.repeater);
    let kept = middle.iter().filter(|item| reloaded.contains(item)).count();
    assert!(kept > 2, "the reloaded view keeps the middle window: {kept} of {middle:?} in {reloaded:?}");
}

#[test]
fn when_add_item_while_unloaded_then_materialize_items() {
    let sut = create_scroll_sut(3, 250.0, 500.0);
    let root = sut.load();
    assert_eq!(materialized_elements(&sut.repeater).len(), 3);
    sut.unload(&root);
    ItemCollection::append(&sut.source, Value::Str("Additional item".into()));
    sut.reload(&root);
    assert_eq!(materialized_elements(&sut.repeater).len(), 4);
}

#[test]
fn when_remove_item_while_unloaded_then_materialize_items() {
    let sut = create_scroll_sut(3, 250.0, 500.0);
    let root = sut.load();
    assert_eq!(materialized_elements(&sut.repeater).len(), 3);
    sut.unload(&root);
    ItemCollection::remove_at(&sut.source, 1).expect("remove");
    sut.reload(&root);
    assert_eq!(materialized_elements(&sut.repeater).len(), 2);
}

#[test]
fn when_edit_item_while_unloaded_then_materialize_items() {
    let sut = create_scroll_sut(3, 250.0, 500.0);
    let root = sut.load();
    assert_eq!(materialized_elements(&sut.repeater).len(), 3);
    sut.unload(&root);
    ItemCollection::set_at(&sut.source, 1, Value::Str("Item #1 - Edited".into())).expect("edit");
    sut.reload(&root);
    assert!(
        materialized_data_contexts(&sut.repeater).contains(&"Item #1 - Edited".to_string()),
        "edited item materialized after reload"
    );
}

#[test]
fn when_clear_items_while_unloaded_then_materialize_items() {
    let sut = create_scroll_sut(3, 250.0, 500.0);
    let root = sut.load();
    assert_eq!(materialized_elements(&sut.repeater).len(), 3);
    sut.unload(&root);
    ItemCollection::clear(&sut.source);
    sut.reload(&root);
    assert_eq!(materialized_elements(&sut.repeater).len(), 0);
}

/// An ElementFactory whose Border height comes from the item index (`[200, 400, 200, 5000, 100, 100]`).
fn variable_height_get(
    _factory: &DependencyObject,
    data: &Value,
    _parent: Option<&Strong<DependencyObject>>,
) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
    const HEIGHTS: [f64; 6] = [200.0, 400.0, 200.0, 5000.0, 100.0, 100.0];
    let index = match data {
        Value::I32(value) => (*value).clamp(0, 5) as usize,
        _ => 0,
    };
    let border = Border::create();
    size(&border, 120.0, HEIGHTS[index]);
    Ok(Some(border))
}

fn variable_height_recycle(
    _factory: &DependencyObject,
    _element: &Strong<DependencyObject>,
    _parent: Option<&Strong<DependencyObject>>,
) -> Result<(), ElementFactoryError> {
    Ok(())
}

static VARIABLE_HEIGHT_OVERRIDES: ElementFactoryOverrides = ElementFactoryOverrides {
    get_element_core: Some(variable_height_get),
    recycle_element_core: Some(variable_height_recycle),
};

static VARIABLE_HEIGHT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ELEMENTFACTORY),
    base: Some(ElementFactory::class_vtable()),
    overrides: Some(&VARIABLE_HEIGHT_OVERRIDES),
    ..ClassVTable::EMPTY
};

#[test]
fn when_item_significantly_taller_then_virtualize_properly() {
    let collection = collection_of(6);
    let factory = ElementFactory::create_derived(TypeIndex(TYPE_ELEMENTFACTORY), &VARIABLE_HEIGHT_VTABLE, None);
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection)).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    { let layout = StackLayout::create(); ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout"); }
    let sv = vertical_scroll_viewer(120.0, 500.0, &repeater);
    let root = load(&sv);

    let original_extent = ScrollViewer::scrollable_height(&sv);
    scroll_to(&root, &sv, 800.0);
    assert!(
        ItemsRepeater::try_get_element(&repeater, 3).is_some(),
        "item 3 (5000 px tall) is materialized"
    );
    assert!(
        ScrollViewer::scrollable_height(&sv) > original_extent,
        "the extent grew once the tall item was measured: {original_extent} -> {}",
        ScrollViewer::scrollable_height(&sv)
    );

    scroll_to(&root, &sv, ScrollViewer::scrollable_height(&sv));
    let at_end = realized(&repeater, 6);
    assert!(ItemsRepeater::try_get_element(&repeater, 0).is_none(), "item 0 de-materialized: {at_end:?}");
    assert!(ItemsRepeater::try_get_element(&repeater, 1).is_none(), "item 1 de-materialized: {at_end:?}");
}

#[test]
fn when_unload_reload_then_materialize_items_for_current_viewport() {
    let sut = create_scroll_sut(30, 100.0, 500.0);
    let root = sut.load();
    let before = materialized_data_contexts(&sut.repeater);
    assert!(before.contains(&"Item #0".to_string()));
    assert!(before.contains(&"Item #5".to_string()));
    assert!(!before.contains(&"Item #10".to_string()));

    sut.unload(&root);
    sut.reload(&root);
    let after = materialized_data_contexts(&sut.repeater);
    assert!(after.contains(&"Item #0".to_string()));
    assert!(after.contains(&"Item #5".to_string()));
    assert!(!after.contains(&"Item #10".to_string()));
    let first = ItemsRepeater::try_get_element(&sut.repeater, 0).expect("item 0 realized");
    assert_eq!(
        UIElement::layout_slot(&first).expect("arranged").y,
        0.0,
        "item 0 is at the repeater origin after reload"
    );
}

#[test]
fn when_repeater_changed_view() {
    let sut = create_scroll_sut(300, 100.0, 500.0);
    let root = sut.load();
    let before = materialized_data_contexts(&sut.repeater);
    assert!(!before.contains(&"Item #299".to_string()));

    let _ = ScrollViewer::change_view_with_animation(&sut.sv, None, Some(1_000_000.0), None, false)
        .expect("finite");
    let mut now_ns = 16_000_000;
    for _ in 0..400 {
        let _ = uno_element::prepare_frame(&root.content_root(), now_ns).expect("frame");
        now_ns += 16_000_000;
        if ItemsRepeater::try_get_element(&sut.repeater, 299).is_some() {
            break;
        }
    }
    let after = materialized_data_contexts(&sut.repeater);
    assert!(
        after.contains(&"Item #299".to_string()),
        "an animated ChangeView to the end materializes the last item: {after:?}"
    );
    assert_ne!(after, before);
}

#[test]
fn when_no_layout_set_then_uses_default_stack_layout() {
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(
        &repeater,
        Value::Object(strings_collection(&["Item_1", "Item_2", "Item_3"])),
    )
    .expect("ItemsSource");
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    root.set_content(&repeater);
    idle(&root);
    let texts = materialized_texts(&repeater);
    assert!(texts.len() >= 3, "expected at least 3 items, got {texts:?}");
    assert_eq!(&texts[0..3], &["Item_1", "Item_2", "Item_3"]);
}

#[test]
fn when_no_layout_set_then_default_stack_layout_grows_cache() {
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection_of(100))).expect("ItemsSource");
    let template = uno_element::DataTemplate::create(TemplateFactory::with_context(
        |_cx: &mut TemplateContext| {
            let border = Border::create();
            size(&border, f64::NAN, 20.0);
            border
        },
        Rc::new(()),
    ));
    ItemsRepeater::set_item_template(&repeater, Some(&template)).expect("ItemTemplate");
    let sv = vertical_scroll_viewer(200.0, 100.0, &repeater);
    let root = load(&sv);
    for _ in 0..12 {
        root.layout().expect("layout");
        root.pump();
    }
    assert!(repeater.get_value(PropertyIndex(uno_meta::tables::PROP_ITEMSREPEATER_LAYOUT)) == Value::Null);
    assert!(
        ItemsRepeater::try_get_element(&repeater, 8).is_some(),
        "the default StackLayout cache buffer grows beyond the immediate viewport"
    );
}

#[test]
fn when_item_removed_then_recycled_element_data_context_is_cleared() {
    let sut = create_scroll_sut_with(
        numbered_strings(4),
        bound_border_template(40.0),
        200.0,
        300.0,
    );
    let root = sut.load();
    let recycled = ItemsRepeater::try_get_element(&sut.repeater, 3).expect("item 3 realized");
    assert_eq!(data_context(&recycled), Value::Str("Item #3".into()), "precondition: repeater pushed the item");

    ItemCollection::remove_at(&sut.source, 3).expect("remove");
    idle(&root);
    assert_eq!(
        ItemsRepeater::get_element_index(&sut.repeater, &recycled),
        -1,
        "the element is recycled"
    );
    assert!(data_context(&recycled) == Value::Null, "a recycled element clears its DataContext");
}

#[test]
fn when_recycled_element_reused_for_same_item_then_data_context_is_re_applied() {
    let sut = create_scroll_sut_with(
        numbered_strings(4),
        bound_border_template(40.0),
        200.0,
        300.0,
    );
    let root = sut.load();
    let element = ItemsRepeater::try_get_element(&sut.repeater, 3).expect("item 3 realized");
    let item = Value::Str("Item #3".into());

    ItemCollection::remove_at(&sut.source, 3).expect("remove");
    idle(&root);
    ItemCollection::append(&sut.source, item.clone());
    idle(&root);

    let reused = ItemsRepeater::try_get_element(&sut.repeater, 3).expect("re-added item realized");
    assert!(reused.ptr_eq(&element), "the pooled element is reused");
    assert!(data_context(&reused) == item, "the reused element carries the item again");
}

#[test]
fn when_items_source_cleared_after_unload_and_reload_then_does_not_throw() {
    let sut = create_scroll_sut(5, 200.0, 300.0);
    let root = sut.load();
    assert!(!materialized_elements(&sut.repeater).is_empty());

    sut.unload(&root);
    sut.reload(&root);

    ItemsRepeater::set_items_source(&sut.repeater, Value::Null).expect("clear ItemsSource");
    idle(&root);
    assert!(ItemsRepeater::items_source_view(&sut.repeater).is_none(), "ItemsSourceView cleared");

    ItemsRepeater::set_items_source(
        &sut.repeater,
        Value::Object(strings_collection(&["Replaced #0", "Replaced #1"])),
    )
    .expect("replacement");
    idle(&root);
    assert!(
        materialized_data_contexts(&sut.repeater).contains(&"Replaced #0".to_string()),
        "replacement items materialize after the clear"
    );
}

// A recording ElementFactory for the custom-factory rows.
#[derive(Default)]
struct RecordingLog {
    gets: Vec<(String, bool)>,
    recycles: Vec<(usize, bool)>,
}

fn recording_get(
    factory: &DependencyObject,
    data: &Value,
    parent: Option<&Strong<DependencyObject>>,
) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
    if let Some(ctx) = ElementFactory::ctx(factory)
        && let Some(log) = ctx.downcast_ref::<RefCell<RecordingLog>>()
    {
        let value = match data {
            Value::Str(text) => text.to_string(),
            other => format!("{other:?}"),
        };
        let parent_ok = parent.is_some_and(|parent| {
            parent.type_index() == TypeIndex(uno_meta::tables::TYPE_ITEMSREPEATER)
        });
        log.borrow_mut().gets.push((value, parent_ok));
    }
    let text_block = uno_element::TextBlock::create();
    let text = match data {
        Value::Str(text) => text.to_string(),
        Value::I32(value) => format!("Item #{value}"),
        _ => String::new(),
    };
    uno_element::TextBlock::set_text(&text_block, Value::Str(text.into())).expect("text");
    Ok(Some(text_block))
}

fn recording_recycle(
    factory: &DependencyObject,
    element: &Strong<DependencyObject>,
    parent: Option<&Strong<DependencyObject>>,
) -> Result<(), ElementFactoryError> {
    if let Some(ctx) = ElementFactory::ctx(factory)
        && let Some(log) = ctx.downcast_ref::<RefCell<RecordingLog>>()
    {
        let parent_ok = parent.is_some_and(|parent| {
            parent.type_index() == TypeIndex(uno_meta::tables::TYPE_ITEMSREPEATER)
        });
        log.borrow_mut().recycles.push((addr(element), parent_ok));
    }
    Ok(())
}

static RECORDING_OVERRIDES: ElementFactoryOverrides = ElementFactoryOverrides {
    get_element_core: Some(recording_get),
    recycle_element_core: Some(recording_recycle),
};

static RECORDING_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ELEMENTFACTORY),
    base: Some(ElementFactory::class_vtable()),
    overrides: Some(&RECORDING_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn recording_factory() -> (Strong<DependencyObject>, Rc<RefCell<RecordingLog>>) {
    let log = Rc::new(RefCell::new(RecordingLog::default()));
    let ctx: Rc<dyn Any> = log.clone();
    let factory = ElementFactory::create_derived(TypeIndex(TYPE_ELEMENTFACTORY), &RECORDING_VTABLE, Some(ctx));
    (factory, log)
}

#[test]
fn when_item_template_is_custom_element_factory_then_items_are_realized() {
    let (factory, log) = recording_factory();
    let items = ["Item_0", "Item_1", "Item_2"];
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(strings_collection(&items))).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    root.set_content(&repeater);
    idle(&root);

    for (index, item) in items.iter().enumerate() {
        let element = ItemsRepeater::try_get_element(&repeater, index as i32).expect("realized");
        assert_eq!(text_of(&element), *item, "item {index} realized");
    }
    {
        let log = log.borrow();
        for item in items {
            assert!(log.gets.iter().any(|(value, _)| value == item), "GetElement called for {item}");
        }
        assert!(log.gets.iter().all(|(_, parent_ok)| *parent_ok), "GetElement receives the repeater as Parent");
    }
    let realized: Vec<_> = (0..3)
        .map(|index| ItemsRepeater::try_get_element(&repeater, index).expect("realized"))
        .collect();
    ItemsRepeater::set_items_source(&repeater, Value::Object(strings_collection(&["Other"])))
        .expect("ItemsSource");
    idle(&root);
    {
        let log = log.borrow();
        for element in &realized {
            assert_eq!(
                log.recycles.iter().filter(|(candidate, _)| *candidate == addr(element)).count(),
                1,
                "each element is recycled exactly once"
            );
        }
        assert!(log.recycles.iter().all(|(_, parent_ok)| *parent_ok), "RecycleElement receives the repeater");
    }
    let first = ItemsRepeater::try_get_element(&repeater, 0).expect("realized");
    assert_eq!(text_of(&first), "Other");
}

#[test]
fn when_item_template_changes_from_custom_element_factory_then_its_elements_go_back_to_it() {
    let (factory, log) = recording_factory();
    let items = ["Item_0", "Item_1", "Item_2"];
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(strings_collection(&items))).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    root.set_content(&repeater);
    idle(&root);
    let realized: Vec<_> = (0..3)
        .map(|index| ItemsRepeater::try_get_element(&repeater, index).expect("realized"))
        .collect();

    ItemsRepeater::set_item_template(&repeater, Some(&bound_border_template(40.0))).expect("ItemTemplate");
    idle(&root);
    {
        let log = log.borrow();
        for element in &realized {
            assert!(
                log.recycles.iter().any(|(candidate, _)| *candidate == addr(element)),
                "the old factory's element goes back to it"
            );
        }
    }
    for (index, item) in items.iter().enumerate() {
        let element = ItemsRepeater::try_get_element(&repeater, index as i32).expect("realized");
        assert!(
            data_context(&element) == Value::Str((*item).into()),
            "item {index} realized from the new DataTemplate"
        );
    }
}

/// WinUI throws when the template changes during the layout. Uno takes the new one, and so does the
/// port: right after the pass.
#[test]
fn when_item_template_set_to_custom_element_factory_during_layout_then_it_realizes_the_next_items() {
    thread_local! {
        static FACTORY: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    }
    // ElementPrepared is raised from the measure pass, while the layout is in progress.
    extern "C" fn on_element_prepared(
        _: *mut std::ffi::c_void,
        sender: &DependencyObject,
        _: &mut uno_element::RoutedEventArgs,
    ) {
        if let Some(factory) = FACTORY.take() {
            ItemsRepeater::set_item_template(sender, Some(&factory)).expect("ItemTemplate");
        }
    }
    let (factory, log) = recording_factory();
    FACTORY.set(Some(factory.clone()));
    let repeater = ItemsRepeater::create();
    let items = strings_collection(&["Item_0", "Item_1", "Item_2"]);
    ItemsRepeater::set_items_source(&repeater, Value::Object(items)).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&bound_border_template(40.0))).expect("ItemTemplate");
    UIElement::add_handler(
        &repeater,
        uno_element::EventIndex(uno_meta::tables::EVENT_ITEMSREPEATER_ELEMENTPREPARED),
        on_element_prepared,
        std::ptr::null_mut(),
        None,
        false,
    );
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    root.set_content(&repeater);
    idle(&root);

    assert!(ItemsRepeater::item_template(&repeater).is_some_and(|template| template.ptr_eq(&factory)));
    for item in ["Item_1", "Item_2"] {
        let gets = &log.borrow().gets;
        assert!(gets.iter().any(|(value, _)| value == item), "GetElement called for {item}: {gets:?}");
    }

    ItemsRepeater::set_items_source(&repeater, Value::Object(strings_collection(&["Other"]))).expect("ItemsSource");
    idle(&root);
    assert_eq!(text_of(&ItemsRepeater::try_get_element(&repeater, 0).expect("realized")), "Other");
}

fn non_virtual_measure(
    _layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    available: SizeF,
) -> SizeF {
    let children = NonVirtualizingLayoutContext::children(context);
    for child in &children {
        UIElement::measure(
            child,
            SizeF {
                width: available.width,
                height: 40.0,
            },
        );
    }
    SizeF {
        width: available.width,
        height: 40.0 * children.len() as f32,
    }
}

fn non_virtual_arrange(
    _layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    final_size: SizeF,
) -> SizeF {
    for (index, child) in NonVirtualizingLayoutContext::children(context).iter().enumerate() {
        UIElement::arrange(
            child,
            RectF {
                x: 0.0,
                y: 40.0 * index as f32,
                width: final_size.width,
                height: 40.0,
            },
        );
    }
    final_size
}

static NON_VIRTUAL_OVERRIDES: NonVirtualizingLayoutOverrides = NonVirtualizingLayoutOverrides {
    measure_override: Some(non_virtual_measure),
    arrange_override: Some(non_virtual_arrange),
    ..NonVirtualizingLayoutOverrides::NONE
};

static NON_VIRTUAL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NONVIRTUALIZINGLAYOUT),
    base: Some(NonVirtualizingLayout::class_vtable()),
    overrides: Some(&NON_VIRTUAL_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn non_virtual_layout() -> Strong<DependencyObject> {
    NonVirtualizingLayout::create_derived(TypeIndex(TYPE_NONVIRTUALIZINGLAYOUT), &NON_VIRTUAL_VTABLE, None)
}

#[test]
fn when_non_virtualizing_layout_resets_then_custom_element_factory_recycles_without_parent() {
    let (factory, log) = recording_factory();
    let items = ["Item_0", "Item_1", "Item_2"];
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(strings_collection(&items))).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&non_virtual_layout())).expect("Layout");
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    root.set_content(&repeater);
    idle(&root);
    let realized: Vec<_> = (0..3)
        .map(|index| ItemsRepeater::try_get_element(&repeater, index).expect("realized"))
        .collect();
    let texts: Vec<String> = realized.iter().map(|element| text_of(element)).collect();
    assert_eq!(texts, items);

    ItemsRepeater::set_items_source(&repeater, Value::Object(strings_collection(&["Other"])))
        .expect("ItemsSource");
    idle(&root);
    let log = log.borrow();
    for element in &realized {
        let calls: Vec<_> = log
            .recycles
            .iter()
            .filter(|(candidate, _)| *candidate == addr(element))
            .collect();
        assert_eq!(calls.len(), 1, "element recycled exactly once");
        assert!(!calls[0].1, "a non-virtualizing reset recycles without a Parent");
    }
}

#[test]
fn when_custom_element_factory_delegates_to_data_template_then_items_are_realized() {
    // A factory whose GetElementCore delegates to a DataTemplate (ItemTemplateWrapper).
    fn get(
        factory: &DependencyObject,
        data: &Value,
        parent: Option<&Strong<DependencyObject>>,
    ) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
        let template = ElementFactory::ctx(factory)
            .and_then(|ctx| ctx.downcast_ref::<Strong<DependencyObject>>().cloned())
            .expect("template");
        ElementFactory::get_element(&template, data, parent)
    }
    fn recycle(
        factory: &DependencyObject,
        element: &Strong<DependencyObject>,
        parent: Option<&Strong<DependencyObject>>,
    ) -> Result<(), ElementFactoryError> {
        let template = ElementFactory::ctx(factory)
            .and_then(|ctx| ctx.downcast_ref::<Strong<DependencyObject>>().cloned())
            .expect("template");
        ElementFactory::recycle_element(&template, element, parent)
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
    let items = ["Item_0", "Item_1", "Item_2"];
    let ctx: Rc<dyn Any> = Rc::new(bound_text_template());
    let factory = ElementFactory::create_derived(TypeIndex(TYPE_ELEMENTFACTORY), &VTABLE, Some(ctx));
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(strings_collection(&items))).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    root.set_content(&repeater);
    idle(&root);
    let texts: Vec<String> = (0..3)
        .map(|index| text_of(&ItemsRepeater::try_get_element(&repeater, index).expect("realized")))
        .collect();
    assert_eq!(texts, items);

    ItemsRepeater::set_items_source(&repeater, Value::Object(strings_collection(&["Other"])))
        .expect("ItemsSource");
    idle(&root);
    let first = ItemsRepeater::try_get_element(&repeater, 0).expect("realized");
    assert_eq!(text_of(&first), "Other");
}

#[test]
fn when_item_template_is_element_factory_shim_then_items_are_realized_and_recycled() {
    // Any IElementFactory subclass goes through the same shim path in the port.
    let (factory, log) = recording_factory();
    let items = ["Item_0", "Item_1", "Item_2"];
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(strings_collection(&items))).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    root.set_content(&repeater);
    idle(&root);
    let texts: Vec<String> = (0..3)
        .map(|index| text_of(&ItemsRepeater::try_get_element(&repeater, index).expect("realized")))
        .collect();
    assert_eq!(texts, items);
    assert!(log.borrow().gets.iter().all(|(_, parent_ok)| *parent_ok));

    let realized: Vec<_> = (0..3)
        .map(|index| ItemsRepeater::try_get_element(&repeater, index).expect("realized"))
        .collect();
    ItemsRepeater::set_items_source(&repeater, Value::Object(strings_collection(&["Other"])))
        .expect("ItemsSource");
    idle(&root);
    let log = log.borrow();
    for element in &realized {
        assert!(
            log.recycles.iter().any(|(candidate, _)| *candidate == addr(element)),
            "every element realized for the old source is recycled"
        );
    }
}

// Given_ItemsRepeater_Leak.cs

#[test]
fn when_never_loaded_then_not_rooted_by_items_source() {
    let source = strings_collection(&["a", "b"]);
    let baseline = uno_base::live_objects();
    let weak = {
        let mut repeaters = Vec::new();
        for _ in 0..5 {
            let repeater = ItemsRepeater::create();
            ItemsRepeater::set_items_source(&repeater, Value::Object(source.clone())).expect("ItemsSource");
            repeaters.push(repeater.downgrade());
        }
        repeaters
    };
    assert!(weak.iter().all(|repeater| repeater.upgrade().is_none()), "a never-loaded ItemsRepeater is not rooted by its ItemsSource");
    let _ = baseline;
}

#[test]
fn when_never_loaded_then_not_rooted_by_items_source_view() {
    let view = ItemsSourceView::from_values(vec![Value::Str("a".into()), Value::Str("b".into())]);
    let baseline = uno_base::live_objects();
    let weak = {
        let mut repeaters = Vec::new();
        for _ in 0..5 {
            let repeater = ItemsRepeater::create();
            ItemsRepeater::set_items_source(&repeater, Value::Object(view.clone())).expect("ItemsSource");
            repeaters.push(repeater.downgrade());
        }
        repeaters
    };
    assert!(weak.iter().all(|repeater| repeater.upgrade().is_none()), "a never-loaded ItemsRepeater is not rooted by its ItemsSourceView");
    let _ = baseline;
}

#[test]
fn when_never_loaded_then_not_rooted_by_shared_item_transition_provider() {
    let provider = uno_element::repeater::ItemCollectionTransitionProvider::create();
    let baseline = uno_base::live_objects();
    let weak = {
        let mut repeaters = Vec::new();
        for _ in 0..5 {
            let repeater = ItemsRepeater::create();
            ItemsRepeater::set_items_source(&repeater, Value::Object(strings_collection(&["a", "b"]))).expect("ItemsSource");
            ItemsRepeater::set_item_transition_provider(&repeater, Some(&provider)).expect("provider");
            repeaters.push(repeater.downgrade());
        }
        repeaters
    };
    assert!(weak.iter().all(|repeater| repeater.upgrade().is_none()), "a never-loaded ItemsRepeater is not rooted by its ItemTransitionProvider");
    let _ = baseline;
}

#[test]
fn when_repeater_collected_then_subscription_removed_from_source() {
    let source = strings_collection(&["a", "b"]);
    let baseline = uno_base::live_objects();
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(source.clone())).expect("ItemsSource");
    let view = ItemsRepeater::items_source_view(&repeater).expect("view");
    let weak_repeater = repeater.downgrade();
    let weak_view = view.downgrade();
    drop(view);
    drop(repeater);
    assert!(weak_repeater.upgrade().is_none(), "the repeater is collected");
    assert!(weak_view.upgrade().is_none(), "the ItemsSourceView is collected with it");
    let _ = baseline;
}

#[test]
fn when_loaded_then_source_changes_are_applied() {
    let sut = create_scroll_sut(2, 200.0, 400.0);
    let root = sut.load();
    assert_eq!(materialized_elements(&sut.repeater).len(), 2);

    ItemCollection::append(&sut.source, Value::Str("Item #2".into()));
    idle(&root);
    assert_eq!(materialized_elements(&sut.repeater).len(), 3, "an item added to the source is realized");

    sut.unload(&root);
    ItemCollection::append(&sut.source, Value::Str("Item #3".into()));
    sut.reload(&root);
    ItemCollection::append(&sut.source, Value::Str("Item #4".into()));
    idle(&root);
    assert_eq!(materialized_elements(&sut.repeater).len(), 5, "the repeater still follows its source after a reload");
}

#[test]
fn when_repeater_collected_then_raising_collection_changed_is_safe_and_subscription_removed() {
    let source = strings_collection(&["a", "b"]);
    let baseline = uno_base::live_objects();
    let weak_repeater = {
        let repeater = ItemsRepeater::create();
        ItemsRepeater::set_items_source(&repeater, Value::Object(source.clone())).expect("ItemsSource");
        repeater.downgrade()
    };
    assert!(weak_repeater.upgrade().is_none(), "the repeater is collected before the raise");
    // Raising a collection change after the repeater is gone must not panic or re-subscribe.
    ItemCollection::append(&source, Value::Str("c".into()));
    assert!(weak_repeater.upgrade().is_none());
    let _ = baseline;
}

#[test]
fn when_repeater_and_source_dropped_together_then_source_collected_without_dispatcher() {
    let baseline = uno_base::live_objects();
    let (weak_repeater, weak_source) = {
        let source = strings_collection(&["a", "b"]);
        let repeater = ItemsRepeater::create();
        ItemsRepeater::set_items_source(&repeater, Value::Object(source.clone())).expect("ItemsSource");
        (repeater.downgrade(), source.downgrade())
    };
    assert!(weak_repeater.upgrade().is_none(), "the repeater is collected");
    assert!(weak_source.upgrade().is_none(), "the source is collected with it");
    let _ = baseline;
}

// RepeaterTests.mux.cs

#[test]
fn validate_element_to_index_mapping() {
    let factory = RecyclingElementFactory::create();
    RecyclingElementFactory::set_recycle_pool(&factory, Some(&RecyclePool::create()));
    RecyclingElementFactory::set_template(&factory, "Item", &bound_text_template());
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(numbered_strings(10))).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    let sv = vertical_scroll_viewer(400.0, 800.0, &repeater);
    let host = ItemsRepeaterScrollHost::create();
    size(&host, 400.0, 800.0);
    ItemsRepeaterScrollHost::set_scroll_viewer(&host, Some(&sv)).expect("ScrollViewer");
    let root = load(&host);
    let _ = root;

    for index in 0..10 {
        let element = ItemsRepeater::try_get_element(&repeater, index).expect("realized");
        assert_eq!(text_of(&element), format!("Item #{index}"), "element {index} text");
        assert_eq!(ItemsRepeater::get_element_index(&repeater, &element), index, "element {index} index");
    }
    assert!(ItemsRepeater::try_get_element(&repeater, 20).is_none());
}

#[test]
fn validate_repeater_defaults() {
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(numbered_strings(10))).expect("ItemsSource");
    let sv = vertical_scroll_viewer(400.0, 800.0, &repeater);
    let host = ItemsRepeaterScrollHost::create();
    size(&host, 400.0, 800.0);
    ItemsRepeaterScrollHost::set_scroll_viewer(&host, Some(&sv)).expect("ScrollViewer");
    let _root = load(&host);
    for index in 0..10 {
        let element = ItemsRepeater::try_get_element(&repeater, index).expect("realized");
        assert_eq!(text_of(&element), format!("Item #{index}"));
        assert_eq!(ItemsRepeater::get_element_index(&repeater, &element), index);
    }
    assert!(ItemsRepeater::try_get_element(&repeater, 20).is_none());
}

#[test]
fn can_set_items_source() {
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Null).expect("null");
    ItemsRepeater::set_items_source(&repeater, Value::Object(numbered_strings(5))).expect("5 items");

    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(numbered_strings(5))).expect("5 items");
    ItemsRepeater::set_items_source(&repeater, Value::Object(numbered_strings(5))).expect("5 more");
    ItemsRepeater::set_items_source(&repeater, Value::Null).expect("null");
    ItemsRepeater::set_items_source(&repeater, Value::Object(numbered_strings(5))).expect("5 items");
    ItemsRepeater::set_items_source(&repeater, Value::Null).expect("null");
    assert!(ItemsRepeater::items_source_view(&repeater).is_none());
}

#[test]
fn validate_get_set_items_source() {
    let repeater = ItemsRepeater::create();
    let source = ItemsSourceView::from_values(
        (0..10).map(|i| Value::Str(format!("Item #{i}").into())).collect(),
    );
    ItemsRepeater::set_items_source(&repeater, Value::Object(source.clone())).expect("ItemsSource");
    match repeater.get_value(PropertyIndex(uno_meta::tables::PROP_ITEMSREPEATER_ITEMSSOURCE)) {
        Value::Object(value) => assert!(value.ptr_eq(&source), "ItemsSource returns the view"),
        other => panic!("ItemsSource is an object, got {other:?}"),
    }
    assert!(
        ItemsRepeater::items_source_view(&repeater).is_some_and(|view| view.ptr_eq(&source)),
        "ItemsSourceView mirrors ItemsSource"
    );
}

#[test]
fn validate_get_set_background() {
    let repeater = ItemsRepeater::create();
    let red = uno_props::SolidColorBrush::from_string("#FFFF0000").expect("red");
    let _ = repeater.set_value(PropertyIndex(uno_meta::tables::PROP_ITEMSREPEATER_BACKGROUND), Value::Object(red.clone()));
    match repeater.get_value(PropertyIndex(uno_meta::tables::PROP_ITEMSREPEATER_BACKGROUND)) {
        Value::Object(value) => assert!(value.ptr_eq(&red), "Background returns the brush"),
        other => panic!("Background is an object, got {other:?}"),
    }
    let blue = uno_props::SolidColorBrush::from_string("#FF0000FF").expect("blue");
    let _ = repeater.set_value(PropertyIndex(uno_meta::tables::PROP_ITEMSREPEATER_BACKGROUND), Value::Object(blue.clone()));
    match repeater.get_value(PropertyIndex(uno_meta::tables::PROP_ITEMSREPEATER_BACKGROUND)) {
        Value::Object(value) => assert!(value.ptr_eq(&blue), "Background updated"),
        other => panic!("Background is an object, got {other:?}"),
    }
}

#[test]
fn verify_current_anchor() {
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection_of(500))).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&bound_border_template(50.0))).expect("ItemTemplate");
    set(&repeater, PROP_ITEMSREPEATER_VERTICALCACHELENGTH, Value::F64(0.0));
    let sv = vertical_scroll_viewer(400.0, 600.0, &repeater);
    let host = ItemsRepeaterScrollHost::create();
    size(&host, 400.0, 600.0);
    ItemsRepeaterScrollHost::set_scroll_viewer(&host, Some(&sv)).expect("ScrollViewer");
    let root = load(&host);

    // Items are 50 px tall.
    let item_height = {
        let first = ItemsRepeater::try_get_element(&repeater, 0).expect("realized");
        UIElement::layout_slot(&first).expect("arranged").height
    };
    assert_eq!(item_height, 50.0);
    for step in 1..10 {
        scroll_to(&root, &sv, f64::from(step) * 200.0);
        assert_eq!(ScrollViewer::vertical_offset(&sv), f64::from(step) * 200.0);
        let anchor = ScrollViewer::current_anchor(&sv).expect("the ScrollViewer has an anchor");
        let anchor_index = ItemsRepeater::get_element_index(&repeater, &anchor);
        assert!(
            anchor_index >= 0,
            "the anchor is one of the repeater's children (index {anchor_index})"
        );
        let expected = (f64::from(step) * 200.0 / f64::from(item_height)).round() as i32;
        assert!(
            (anchor_index - expected).abs() <= 1,
            "step {step}: anchor index {anchor_index} is at the viewport edge {expected}"
        );
    }
}

#[test]
fn verify_uielements_in_items_source() {
    let collection = ItemCollection::create();
    let mut elements = Vec::new();
    for index in 0..10 {
        let block = uno_element::TextBlock::create();
        uno_element::TextBlock::set_text(&block, Value::Str(format!("{index}").into())).expect("text");
        elements.push(block.clone());
        ItemCollection::append(&collection, Value::Object(block));
    }
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection)).expect("ItemsSource");
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 800.0 }, 1.0);
    root.set_content(&repeater);
    idle(&root);
    for (index, expected) in elements.iter().enumerate() {
        let element = ItemsRepeater::try_get_element(&repeater, index as i32).expect("realized");
        assert!(element.ptr_eq(expected), "item {index} is the UIElement from ItemsSource");
    }
}

#[test]
fn bring_into_view_of_existing_items_does_not_change_scroll_offset() {
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection_of(100))).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&bound_text_template())).expect("ItemTemplate");
    let sv = vertical_scroll_viewer(200.0, 400.0, &repeater);
    let root = load(&sv);
    scroll_to(&root, &sv, ScrollViewer::scrollable_height(&sv));
    let end_offset = ScrollViewer::vertical_offset(&sv);
    let last = ItemsRepeater::get_or_create_element(&repeater, 99).expect("last item");
    UIElement::start_bring_into_view(&last);
    idle(&root);
    assert!(
        (ScrollViewer::vertical_offset(&sv) - end_offset).abs() < 1.0,
        "bringing an existing item into view does not change the scroll offset: {end_offset} -> {}",
        ScrollViewer::vertical_offset(&sv)
    );
}

// RepeaterFocusTests.mux.cs

fn focusable_recipe(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let control = ContentControl::create();
    size(&control, 100.0, 40.0);
    control
}

fn focusable_template() -> Strong<DependencyObject> {
    uno_element::DataTemplate::create(TemplateFactory::new(focusable_recipe))
}

#[test]
fn validate_tab_navigation() {
    let sut = create_scroll_sut_with(collection_of(50), focusable_template(), 400.0, 400.0);
    let root = sut.load();
    // The upstream focus test switches the ctor's Once to Local to walk every child; the Fluent
    // ScrollViewer style makes the scroller itself non-tab-stop.
    set(&sut.repeater, PROP_UIELEMENT_TABFOCUSNAVIGATION, Value::Enum(0));
    set(&sut.sv, uno_meta::tables::PROP_UIELEMENT_ISTABSTOP, Value::Bool(false));
    idle(&root);

    let search = FindNextElementOptions::with_search_root(
        root.content_root().root_visual().expect("root visual"),
    );
    let realized_range = |repeater: &Strong<DependencyObject>| -> Vec<Strong<DependencyObject>> {
        let mut elements: Vec<(i32, Strong<DependencyObject>)> = materialized_elements(repeater)
            .into_iter()
            .filter_map(|element| {
                let index = ItemsRepeater::get_element_index(repeater, &element);
                (index >= 0).then_some((index, element))
            })
            .collect();
        elements.sort_by_key(|(index, _)| *index);
        elements.into_iter().map(|(_, element)| element).collect()
    };
    let sequence = realized_range(&sut.repeater);
    assert!(sequence.len() >= 4, "enough items realized: {}", sequence.len());

    // Forward: start at the last realized item and tab through index order.
    UIElement::focus(sequence.last().expect("last"), FocusState::Keyboard);
    for expected in &sequence {
        let actual = FocusManager::find_next_element(FocusNavigationDirection::Next, Some(&search))
            .expect("next tab stop");
        assert!(actual.ptr_eq(expected), "forward tab navigation follows index order");
        UIElement::focus(&actual, FocusState::Keyboard);
    }
    // Backward: the forward loop left the last realized item focused.
    for expected in sequence.iter().rev().skip(1) {
        let actual =
            FocusManager::find_next_element(FocusNavigationDirection::Previous, Some(&search))
                .expect("previous tab stop");
        assert!(actual.ptr_eq(expected), "backward tab navigation follows index order");
        UIElement::focus(&actual, FocusState::Keyboard);
    }

    // Scroll: the window moves and tab navigation follows the new realized range.
    scroll_to(&root, &sut.sv, 2000.0);
    let sequence = realized_range(&sut.repeater);
    assert!(sequence.len() >= 3);
    let first_index = ItemsRepeater::get_element_index(&sut.repeater, &sequence[0]);
    assert!(first_index >= 10, "the realized range moved down: first index {first_index}");
    UIElement::focus(sequence.last().expect("last"), FocusState::Keyboard);
    let actual = FocusManager::find_next_element(FocusNavigationDirection::Next, Some(&search))
        .expect("next tab stop");
    assert!(actual.ptr_eq(&sequence[0]), "tab navigation wraps within the new realized range");
}

// EffectiveViewportScrollViewerTests.mux.cs

struct MonitorCtx {
    desired: SizeF,
    measure_rects: Rc<RefCell<Vec<RectF>>>,
    arrange_rects: Rc<RefCell<Vec<RectF>>>,
    visible_rects: Rc<RefCell<Vec<RectF>>>,
}

fn monitoring_measure(
    layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    _available: SizeF,
) -> SizeF {
    let ctx = VirtualizingLayout::ctx(layout)
        .and_then(|ctx| ctx.downcast_ref::<Rc<MonitorCtx>>().cloned())
        .expect("monitor ctx");
    ctx.measure_rects
        .borrow_mut()
        .push(VirtualizingLayoutContext::realization_rect(context));
    ctx.visible_rects
        .borrow_mut()
        .push(VirtualizingLayoutContext::visible_rect(context));
    ctx.desired
}

fn monitoring_arrange(
    layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    final_size: SizeF,
) -> SizeF {
    let ctx = VirtualizingLayout::ctx(layout)
        .and_then(|ctx| ctx.downcast_ref::<Rc<MonitorCtx>>().cloned())
        .expect("monitor ctx");
    ctx.arrange_rects
        .borrow_mut()
        .push(VirtualizingLayoutContext::realization_rect(context));
    final_size
}

static MONITOR_OVERRIDES: VirtualizingLayoutOverrides = VirtualizingLayoutOverrides {
    measure_override: Some(monitoring_measure),
    arrange_override: Some(monitoring_arrange),
    ..VirtualizingLayoutOverrides::NONE
};

static MONITOR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VIRTUALIZINGLAYOUT),
    base: Some(VirtualizingLayout::class_vtable()),
    overrides: Some(&MONITOR_OVERRIDES),
    ..ClassVTable::EMPTY
};

struct MonitorLayout {
    layout: Strong<DependencyObject>,
    measure_rects: Rc<RefCell<Vec<RectF>>>,
    arrange_rects: Rc<RefCell<Vec<RectF>>>,
    visible_rects: Rc<RefCell<Vec<RectF>>>,
}

fn monitoring_layout(desired: SizeF) -> MonitorLayout {
    let measure_rects = Rc::new(RefCell::new(Vec::new()));
    let arrange_rects = Rc::new(RefCell::new(Vec::new()));
    let visible_rects = Rc::new(RefCell::new(Vec::new()));
    let ctx: Rc<dyn Any> = Rc::new(Rc::new(MonitorCtx {
        desired,
        measure_rects: measure_rects.clone(),
        arrange_rects: arrange_rects.clone(),
        visible_rects: visible_rects.clone(),
    }));
    let layout = VirtualizingLayout::create_derived(
        TypeIndex(TYPE_VIRTUALIZINGLAYOUT),
        &MONITOR_VTABLE,
        Some(ctx),
    );
    MonitorLayout {
        layout,
        measure_rects,
        arrange_rects,
        visible_rects,
    }
}

fn rectf(x: f32, y: f32, width: f32, height: f32) -> RectF {
    RectF { x, y, width, height }
}

#[test]
fn validate_basic_scroll_viewer_scenario() {
    let monitor = monitoring_layout(SizeF { width: 500.0, height: 600.0 });
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_layout(&repeater, Some(&monitor.layout)).expect("Layout");
    set(&repeater, uno_meta::tables::PROP_ITEMSREPEATER_HORIZONTALCACHELENGTH, Value::F64(0.0));
    set(&repeater, uno_meta::tables::PROP_ITEMSREPEATER_VERTICALCACHELENGTH, Value::F64(0.0));
    let sv = scroll_viewer(200.0, 300.0, &repeater);
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(2)); // Hidden
    set(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, Value::Enum(2));
    let root = load(&sv);

    {
        let rects = monitor.measure_rects.borrow();
        assert_eq!(rects[0], rectf(0.0, 0.0, 0.0, 0.0), "first measure sees an empty window");
        assert_eq!(rects[1], rectf(0.0, 0.0, 200.0, 300.0));
    }

    let _ = ScrollViewer::change_view_with_animation(&sv, None, Some(100.0), Some(1.0), true).expect("finite");
    idle(&root);
    assert_eq!(*monitor.measure_rects.borrow().last().expect("measured"), rectf(0.0, 100.0, 200.0, 300.0));

    let _ = ScrollViewer::change_view_with_animation(&sv, Some(400.0), Some(100.0), Some(1.0), true).expect("finite");
    idle(&root);
    assert_eq!(*monitor.measure_rects.borrow().last().expect("measured"), rectf(300.0, 100.0, 200.0, 300.0));

    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(2.0), true).expect("finite");
    idle(&root);
    assert_eq!(*monitor.measure_rects.borrow().last().expect("measured"), rectf(150.0, 50.0, 100.0, 150.0));
}

#[test]
fn validate_one_scroll_viewer_scenario_async() {
    let monitor = monitoring_layout(SizeF { width: 500.0, height: 600.0 });
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_layout(&repeater, Some(&monitor.layout)).expect("Layout");
    set(&repeater, uno_meta::tables::PROP_ITEMSREPEATER_HORIZONTALCACHELENGTH, Value::F64(0.0));
    set(&repeater, uno_meta::tables::PROP_ITEMSREPEATER_VERTICALCACHELENGTH, Value::F64(0.0));
    let sv = vertical_scroll_viewer(200.0, 300.0, &repeater);
    let root = load(&sv);

    {
        let rects = monitor.measure_rects.borrow();
        assert_eq!(rects.len(), 2, "two passes recorded: {rects:?}");
        assert_eq!(rects[0], rectf(0.0, 0.0, 0.0, 0.0));
        assert_eq!(rects[1], rectf(0.0, 0.0, 200.0, 300.0));
    }
    scroll_to(&root, &sv, 100.0);
    assert_eq!(*monitor.measure_rects.borrow().last().expect("measured"), rectf(0.0, 100.0, 200.0, 300.0));
    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(2.0), true).expect("finite");
    idle(&root);
    assert_eq!(*monitor.measure_rects.borrow().last().expect("measured"), rectf(0.0, 50.0, 100.0, 150.0));
}

#[test]
fn validate_two_scroll_viewer_scenario_async() {
    let monitor = monitoring_layout(SizeF { width: 500.0, height: 500.0 });
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_layout(&repeater, Some(&monitor.layout)).expect("Layout");
    set(&repeater, uno_meta::tables::PROP_ITEMSREPEATER_HORIZONTALCACHELENGTH, Value::F64(0.0));
    set(&repeater, uno_meta::tables::PROP_ITEMSREPEATER_VERTICALCACHELENGTH, Value::F64(0.0));
    let horizontal = scroll_viewer(f64::NAN, f64::NAN, &repeater);
    set(&horizontal, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(1)); // Auto
    set(&horizontal, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, Value::Enum(0)); // Disabled
    set(&horizontal, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(1)); // Enabled
    set(&horizontal, PROP_SCROLLVIEWER_VERTICALSCROLLMODE, Value::Enum(0)); // Disabled
    let vertical = scroll_viewer(200.0, 200.0, &horizontal);
    let root = load(&vertical);

    {
        let rects = monitor.measure_rects.borrow();
        assert!(rects.len() >= 2, "two passes recorded: {rects:?}");
        assert_eq!(rects[0], rectf(0.0, 0.0, 0.0, 0.0));
        assert_eq!(rects[1], rectf(0.0, 0.0, 200.0, 200.0));
    }
    scroll_to(&root, &vertical, 100.0);
    assert_eq!(*monitor.measure_rects.borrow().last().expect("measured"), rectf(0.0, 100.0, 200.0, 200.0));
    let _ = ScrollViewer::change_view_with_animation(&horizontal, Some(400.0), Some(100.0), None, true).expect("finite");
    idle(&root);
    assert_eq!(*monitor.measure_rects.borrow().last().expect("measured"), rectf(300.0, 100.0, 200.0, 200.0));
}

#[test]
fn can_grow_cache_buffer_with_scroll_viewer_async() {
    let monitor = monitoring_layout(SizeF { width: 1000.0, height: 2000.0 });
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_layout(&repeater, Some(&monitor.layout)).expect("Layout");
    let sv = scroll_viewer(400.0, 400.0, &repeater);
    let root = load(&sv);
    for _ in 0..20 {
        root.layout().expect("layout");
        root.pump();
        if monitor
            .arrange_rects
            .borrow()
            .last()
            .is_some_and(|rect| rect.height == 1200.0)
        {
            break;
        }
    }
    let expected = rectf(-400.0, -400.0, 1200.0, 1200.0);
    assert_eq!(*monitor.measure_rects.borrow().last().expect("measured"), expected, "full cache window");
    assert_eq!(*monitor.arrange_rects.borrow().last().expect("arranged"), expected, "full cache window (arrange)");
    let rects = monitor.measure_rects.borrow();
    for index in 2..rects.len() {
        let delta_x = rects[index].x - rects[index - 1].x;
        let delta_y = rects[index].y - rects[index - 1].y;
        let delta_w = rects[index].width - rects[index - 1].width;
        let delta_h = rects[index].height - rects[index - 1].height;
        assert!(
            (delta_x + 40.0).abs() < 0.01 && (delta_y + 40.0).abs() < 0.01 && (delta_w - 80.0).abs() < 0.01 && (delta_h - 80.0).abs() < 0.01,
            "the cache grows by 40 px per side each pass: {delta_x}, {delta_y}, {delta_w}, {delta_h}"
        );
    }
}

#[test]
fn can_bring_into_view_elements_async() {
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(numbered_strings(400))).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&bound_border_template(50.0))).expect("ItemTemplate");
    { let layout = StackLayout::create(); ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout"); }
    set(&repeater, uno_meta::tables::PROP_ITEMSREPEATER_HORIZONTALCACHELENGTH, Value::F64(0.0));
    set(&repeater, uno_meta::tables::PROP_ITEMSREPEATER_VERTICALCACHELENGTH, Value::F64(0.0));
    let sv = vertical_scroll_viewer(400.0, 600.0, &repeater);
    let root = load(&sv);

    let target = ItemsRepeater::get_or_create_element(&repeater, 100).expect("item 100");
    idle(&root);
    let target = ItemsRepeater::try_get_element(&repeater, 100).unwrap_or(target);
    UIElement::start_bring_into_view(&target);
    let mut now_ns = 16_000_000;
    for _ in 0..120 {
        let _ = uno_element::prepare_frame(&root.content_root(), now_ns).expect("frame");
        now_ns += 16_000_000;
    }
    idle(&root);
    assert!(ScrollViewer::vertical_offset(&sv) > 0.0, "bringing item 100 into view scrolled");
    assert!(
        ItemsRepeater::try_get_element(&repeater, 100).is_some(),
        "item 100 is realized after bring-into-view"
    );
    let realized_range = materialized_data_contexts(&repeater);
    assert!(
        realized_range.iter().any(|item| item == "Item #100"),
        "the realized range covers item 100: {realized_range:?}"
    );
}

// PhasingTests.mux.cs

#[test]
fn validate_phase_invoke_and_ordering() {
    let collection = collection_of(10);
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection)).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&phasing_factory(6))).expect("ItemTemplate");
    { let layout = StackLayout::create(); ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout"); }
    let sv = vertical_scroll_viewer(400.0, 400.0, &repeater);
    let host = ItemsRepeaterScrollHost::create();
    size(&host, 400.0, 400.0);
    ItemsRepeaterScrollHost::set_scroll_viewer(&host, Some(&sv)).expect("ScrollViewer");
    let root = load(&host);

    let mut now_ns = 16_000_000;
    for _ in 0..40 {
        let needs = uno_element::prepare_frame(&root.content_root(), now_ns).expect("frame");
        now_ns += 16_000_000;
        if !needs {
            break;
        }
    }
    let expected: Vec<i32> = (0..6).collect();
    let mut complete = 0;
    for component in PHASING_COMPONENTS.with(|components| components.borrow().clone()) {
        let calls = component.calls.borrow();
        let phases: Vec<i32> = calls.iter().map(|(_, phase)| *phase).collect();
        if phases == expected {
            complete += 1;
        }
    }
    assert!(complete >= 6, "the realized items ran phases 0..5 in order ({complete} complete)");
}

#[test]
fn validate_xbind_without_phasing() {
    let collection = collection_of(10);
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection)).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&phasing_factory(1))).expect("ItemTemplate");
    { let layout = StackLayout::create(); ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout"); }
    let sv = vertical_scroll_viewer(400.0, 400.0, &repeater);
    let root = load(&sv);
    let mut now_ns = 16_000_000;
    for _ in 0..4 {
        let _ = uno_element::prepare_frame(&root.content_root(), now_ns).expect("frame");
        now_ns += 16_000_000;
    }
    let components = PHASING_COMPONENTS.with(|components| components.borrow().clone());
    assert!(!components.is_empty());
    for component in components {
        let calls = component.calls.borrow();
        assert!(calls.iter().all(|(_, phase)| *phase == 0), "only phase 0 runs: {calls:?}");
    }
}

// ViewportTests.mux.cs

#[test]
fn validate_no_scrolling_surface_scenario() {
    let monitor = monitoring_layout(SizeF { width: 500.0, height: 500.0 });
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_layout(&repeater, Some(&monitor.layout)).expect("Layout");
    set(&repeater, uno_meta::tables::PROP_ITEMSREPEATER_HORIZONTALCACHELENGTH, Value::F64(0.0));
    set(&repeater, uno_meta::tables::PROP_ITEMSREPEATER_VERTICALCACHELENGTH, Value::F64(0.0));
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    root.set_content(&repeater);
    root.layout().expect("layout");

    let rects = monitor.measure_rects.borrow();
    let visible = monitor.visible_rects.borrow();
    assert!(rects.len() >= 2, "the first arrange invalidates measure for a viewport: {rects:?}");
    assert_eq!(rects[0], rectf(0.0, 0.0, 0.0, 0.0));
    assert_eq!(*rects.last().expect("measured"), rectf(0.0, 0.0, 400.0, 300.0), "the window is the effective viewport");
    assert_eq!(*visible.last().expect("visible"), rectf(0.0, 0.0, 400.0, 300.0));
}

#[test]
fn validate_items_repeater_scroll_host_scenario() {
    let monitor = monitoring_layout(SizeF { width: 500.0, height: 600.0 });
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_layout(&repeater, Some(&monitor.layout)).expect("Layout");
    set(&repeater, uno_meta::tables::PROP_ITEMSREPEATER_HORIZONTALCACHELENGTH, Value::F64(0.0));
    set(&repeater, uno_meta::tables::PROP_ITEMSREPEATER_VERTICALCACHELENGTH, Value::F64(0.0));
    let sv = scroll_viewer(f64::NAN, f64::NAN, &repeater);
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(2)); // Hidden
    set(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, Value::Enum(2));
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(1));
    set(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLMODE, Value::Enum(1));
    let host = ItemsRepeaterScrollHost::create();
    size(&host, 200.0, 300.0);
    ItemsRepeaterScrollHost::set_scroll_viewer(&host, Some(&sv)).expect("ScrollViewer");
    let root = load(&host);

    assert_eq!(*monitor.measure_rects.borrow().last().expect("measured"), rectf(0.0, 0.0, 200.0, 300.0));
    scroll_to(&root, &sv, 100.0);
    assert_eq!(*monitor.measure_rects.borrow().last().expect("measured"), rectf(0.0, 100.0, 200.0, 300.0));
    let _ = ScrollViewer::change_view_with_animation(&sv, Some(400.0), Some(100.0), None, true).expect("finite");
    idle(&root);
    assert_eq!(*monitor.measure_rects.borrow().last().expect("measured"), rectf(300.0, 100.0, 200.0, 300.0));
}

// AccessibilityTests.mux.cs

fn accessibility_measure(
    _layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    _available: SizeF,
) -> SizeF {
    // Realize elements 2, 0, 1 in that order, then recycle 1 so it is unrealized.
    let _ = VirtualizingLayoutContext::get_or_create_element_at(context, 2);
    let _ = VirtualizingLayoutContext::get_or_create_element_at(context, 0);
    if let Some(element1) = VirtualizingLayoutContext::get_or_create_element_at(context, 1) {
        VirtualizingLayoutContext::recycle_element(context, &element1);
    }
    SizeF::default()
}

static ACCESSIBILITY_OVERRIDES: VirtualizingLayoutOverrides = VirtualizingLayoutOverrides {
    measure_override: Some(accessibility_measure),
    ..VirtualizingLayoutOverrides::NONE
};

static ACCESSIBILITY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VIRTUALIZINGLAYOUT),
    base: Some(VirtualizingLayout::class_vtable()),
    overrides: Some(&ACCESSIBILITY_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn accessibility_get(
    factory: &DependencyObject,
    data: &Value,
    _parent: Option<&Strong<DependencyObject>>,
) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
    let mapping = ElementFactory::ctx(factory)
        .and_then(|ctx| ctx.downcast_ref::<Vec<Strong<DependencyObject>>>().cloned())
        .expect("mapping");
    let index = match data {
        Value::I32(value) => *value as usize,
        _ => 0,
    };
    Ok(mapping.get(index).cloned())
}

fn accessibility_recycle(
    _factory: &DependencyObject,
    _element: &Strong<DependencyObject>,
    _parent: Option<&Strong<DependencyObject>>,
) -> Result<(), ElementFactoryError> {
    Ok(())
}

static ACCESSIBILITY_FACTORY_OVERRIDES: ElementFactoryOverrides = ElementFactoryOverrides {
    get_element_core: Some(accessibility_get),
    recycle_element_core: Some(accessibility_recycle),
};

static ACCESSIBILITY_FACTORY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ELEMENTFACTORY),
    base: Some(ElementFactory::class_vtable()),
    overrides: Some(&ACCESSIBILITY_FACTORY_OVERRIDES),
    ..ClassVTable::EMPTY
};

#[test]
fn validate_children_peers() {
    let group = uno_element::StackPanel::create();
    let group_child_a = uno_element::TextBlock::create();
    uno_element::TextBlock::set_text(&group_child_a, Value::Str("Group child A".into())).expect("text");
    let group_child_b = uno_element::TextBlock::create();
    uno_element::TextBlock::set_text(&group_child_b, Value::Str("Group child B".into())).expect("text");
    support::append_child(&group, &group_child_a);
    support::append_child(&group, &group_child_b);
    let element0 = uno_element::TextBlock::create();
    uno_element::TextBlock::set_text(&element0, Value::Str("Item 0".into())).expect("text");
    let element1 = uno_element::TextBlock::create();
    uno_element::TextBlock::set_text(&element1, Value::Str("Item 1".into())).expect("text");

    let mapping: Vec<Strong<DependencyObject>> = vec![element0.clone(), element1.clone(), group.clone()];
    let ctx: Rc<dyn Any> = Rc::new(mapping);
    let factory = ElementFactory::create_derived(
        TypeIndex(TYPE_ELEMENTFACTORY),
        &ACCESSIBILITY_FACTORY_VTABLE,
        Some(ctx),
    );
    let layout = VirtualizingLayout::create_derived(
        TypeIndex(TYPE_VIRTUALIZINGLAYOUT),
        &ACCESSIBILITY_VTABLE,
        None,
    );
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection_of(3))).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout");
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    root.set_content(&repeater);
    idle(&root);

    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&repeater).expect("peer");
    let children = AutomationPeer::get_children(&peer).expect("children");
    let owners: Vec<Strong<DependencyObject>> = children
        .iter()
        .map(|child| FrameworkElementAutomationPeer::owner(child).expect("owner"))
        .collect();
    assert_eq!(owners.len(), 3, "three peers: item 0 and the group's two children");
    assert!(owners[0].ptr_eq(&element0), "index 0 first");
    assert!(owners[1].ptr_eq(&group_child_a), "group's first child next (recycled item 1 ignored)");
    assert!(owners[2].ptr_eq(&group_child_b), "group's second child last");
}

// Given_ItemsRepeater_FastScroll.cs

#[test]
fn when_realized_item_grows_then_layout_remains_consistent() {
    const ORIGINAL_HEIGHT: f64 = 60.0;
    let collection = collection_of(10);
    fn get(
        _factory: &DependencyObject,
        _data: &Value,
        _parent: Option<&Strong<DependencyObject>>,
    ) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
        let border = Border::create();
        size(&border, 300.0, ORIGINAL_HEIGHT);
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
    let factory = ElementFactory::create_derived(TypeIndex(TYPE_ELEMENTFACTORY), &VTABLE, None);
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection)).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    { let layout = StackLayout::create(); ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout"); }
    let sv = vertical_scroll_viewer(300.0, 800.0, &repeater);
    let root = load(&sv);

    let item5 = ItemsRepeater::try_get_element(&repeater, 5).expect("item 5 realized");
    assert!(ItemsRepeater::try_get_element(&repeater, 6).is_some(), "item 6 realized");
    let grown = 1500.0;
    set(&item5, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(grown));
    idle(&root);

    let item5 = ItemsRepeater::try_get_element(&repeater, 5).expect("item 5 remains realized");
    assert!((UIElement::layout_slot(&item5).expect("arranged").height as f64 - grown).abs() < 0.5);
    let item6 = ItemsRepeater::try_get_element(&repeater, 6).expect("item 6 remains realized");
    let expected = 6.0 * ORIGINAL_HEIGHT + (grown - ORIGINAL_HEIGHT);
    assert!(
        (f64::from(UIElement::layout_slot(&item6).expect("arranged").y) - expected).abs() < 1.0,
        "item 6 shifts down by the growth delta: {} vs {expected}",
        UIElement::layout_slot(&item6).expect("arranged").y
    );
}

// LayoutTests.mux.cs rows parked on 07-30

#[test]
fn validate_stack_layout_disabled_virtualization_with_items_repeater() {
    let collection = collection_of(1000);
    let (factory, _state) = counting_factory();
    let layout = StackLayout::create();
    set(&layout, uno_meta::tables::PROP_STACKLAYOUT_ISVIRTUALIZATIONENABLED, Value::Bool(false));
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection)).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout");
    let sv = vertical_scroll_viewer(300.0, 300.0, &repeater);
    let _root = load(&sv);
    assert!(
        ItemsRepeater::try_get_element(&repeater, 0).is_some()
            && ItemsRepeater::try_get_element(&repeater, 999).is_some(),
        "a non-virtualizing StackLayout realizes every item inside the ScrollViewer"
    );
}

#[test]
fn verify_uniform_grid_layout_doesnt_crash_when_trying_to_scroll_to_end() {
    let collection = collection_of(1000);
    let (factory, _state) = counting_factory();
    let layout = uno_element::repeater::UniformGridLayout::create();
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection)).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout");
    let sv = vertical_scroll_viewer(300.0, 300.0, &repeater);
    let root = load(&sv);
    let end = ScrollViewer::scrollable_height(&sv);
    scroll_to(&root, &sv, end + 1000.0);
    assert!(!realized(&repeater, 1000).is_empty(), "scrolling a UniformGridLayout repeater to its end keeps realizing items");
}

#[test]
fn verify_clearing_items_source_clears_elements() {
    let (factory, _log) = recording_factory();
    let mapping: Vec<Strong<DependencyObject>> = (0..4)
        .map(|_| {
            let control = ContentControl::create();
            size(&control, 40.0, 40.0);
            control
        })
        .collect();
    let collection = collection_of(4);
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection)).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&non_virtual_layout())).expect("Layout");
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    root.set_content(&repeater);
    idle(&root);
    let realized: Vec<_> = (0..4)
        .map(|index| ItemsRepeater::try_get_element(&repeater, index).expect("realized"))
        .collect();
    ItemsRepeater::set_items_source(&repeater, Value::Null).expect("clear ItemsSource");
    idle(&root);
    for element in &realized {
        assert!(element.parent().is_none(), "clearing a non-virtualizing repeater's source unparents its elements");
    }
    let _ = mapping;
}

// --- 08-05: a NumberBox realised by the repeater ---

fn number_box_item(
    _factory: &DependencyObject,
    _data: &Value,
    _parent: Option<&Strong<DependencyObject>>,
) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
    // `<Border><Grid><NumberBox Value="10" /></Grid></Border>`.
    let number_box = uno_element::text_editing::NumberBox::create();
    uno_element::text_editing::NumberBox::set_value(&number_box, 10.0).expect("Value");
    let grid = Grid::create();
    support::append_child(&grid, &number_box);
    let border = Border::create();
    Border::set_child(&border, Some(&grid)).expect("child");
    Ok(Some(border))
}

static NUMBER_BOX_FACTORY_OVERRIDES: ElementFactoryOverrides = ElementFactoryOverrides {
    get_element_core: Some(number_box_item),
    recycle_element_core: None,
};

static NUMBER_BOX_FACTORY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ELEMENTFACTORY),
    base: Some(ElementFactory::class_vtable()),
    overrides: Some(&NUMBER_BOX_FACTORY_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn find_number_box(element: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    if element.type_index() == TypeIndex(uno_meta::tables::TYPE_NUMBERBOX) {
        return Some(element.clone());
    }
    (0..uno_element::VisualTreeHelper::get_children_count(element) as i32)
        .filter_map(|index| uno_element::VisualTreeHelper::get_child(element, index))
        .find_map(|child| find_number_box(&child))
}

/// Uno `When_NumberBox_In_Repeater_Then_CanFocus_And_Edit`: a realised NumberBox keeps its
/// Value, takes focus and accepts a new Value.
#[test]
fn when_number_box_in_repeater_then_can_focus_and_edit() {
    use uno_element::text_editing::NumberBox;
    let factory = ElementFactory::create_derived(TypeIndex(TYPE_ELEMENTFACTORY), &NUMBER_BOX_FACTORY_VTABLE, None);
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection_of(10))).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&StackLayout::create())).expect("Layout");
    let sv = vertical_scroll_viewer(120.0, 500.0, &repeater);
    let root = load(&sv);
    let first = ItemsRepeater::try_get_element(&repeater, 0).expect("realised item");
    let number_box = find_number_box(&first).expect("NumberBox in the item");
    assert_eq!(NumberBox::value(&number_box), 10.0);
    assert!(UIElement::focus(&number_box, uno_element::FocusState::Programmatic));
    idle(&root);
    NumberBox::set_value(&number_box, 42.0).expect("Value");
    idle(&root);
    assert_eq!(NumberBox::value(&number_box), 42.0);
}
