//! ItemsRepeater and Layout spine tests (LAYT-04): app-defined virtualizing layouts drive a
//! repeater through its `VirtualizingLayoutContext` and `ViewManager` (D-07, D-08).

mod support;

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{TYPE_NONVIRTUALIZINGLAYOUT, TYPE_VIRTUALIZINGLAYOUT};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{RectF, SizeF};

use uno_element::repeater::{
    ElementManager, ElementOwner, InspectingDataSource, ItemsRepeater,
    ItemsRepeaterElementClearingEventArgs,
    ItemsRepeaterElementIndexChangedEventArgs, ItemsRepeaterElementPreparedEventArgs,
    ItemsSourceView, Layout, LayoutContext, NonVirtualizingLayout, NonVirtualizingLayoutContext,
    NonVirtualizingLayoutOverrides, NotifyCollectionChangedArgs, ScrollOrientation,
    VirtualizingLayout, VirtualizingLayoutContext, VirtualizingLayoutOverrides,
};
use uno_element::{Border, ItemCollection, UIElement, UIElementCollection};

/// State of the test virtualizing layout: stacks every requested index vertically.
#[derive(Default)]
struct StackState {
    measure_count: u32,
    arrange_count: u32,
    item_size: f32,
    /// Realise only the first `limit` indices when set.
    limit: Option<i32>,
    /// Call `Layout::invalidate_measure` from the first `MeasureOverride`.
    invalidate_once: bool,
    /// Recycle the element at this index from `MeasureOverride` (`RecycleElement`).
    recycle_index: Option<i32>,
    seen_item_counts: Vec<i32>,
    seen_visible_rects: Vec<RectF>,
}

fn stack_state(layout: &DependencyObject) -> Rc<RefCell<StackState>> {
    let ctx = VirtualizingLayout::ctx(layout).expect("test layout carries its state");
    match ctx.downcast::<RefCell<StackState>>() {
        Ok(state) => state,
        Err(_) => panic!("StackState context"),
    }
}

fn wanted_count(state: &StackState, context: &Strong<DependencyObject>) -> i32 {
    let count = VirtualizingLayoutContext::item_count(context);
    state.limit.map_or(count, |limit| limit.min(count))
}

fn stack_measure(
    layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    available: SizeF,
) -> SizeF {
    let state = stack_state(layout);
    let (item_size, wanted, invalidate, recycle_index) = {
        let mut state = state.borrow_mut();
        state.measure_count += 1;
        state
            .seen_item_counts
            .push(VirtualizingLayoutContext::item_count(context));
        state
            .seen_visible_rects
            .push(VirtualizingLayoutContext::visible_rect(context));
        let wanted = wanted_count(&state, context);
        let invalidate = state.invalidate_once && state.measure_count == 1;
        (state.item_size, wanted, invalidate, state.recycle_index)
    };
    for index in 0..wanted {
        let element = VirtualizingLayoutContext::get_or_create_element_at(context, index)
            .expect("element realised through the repeater context");
        UIElement::measure(
            &element,
            SizeF {
                width: available.width,
                height: item_size,
            },
        );
    }
    if let Some(index) = recycle_index
        && let Some(element) = VirtualizingLayoutContext::get_or_create_element_at(context, index)
    {
        VirtualizingLayoutContext::recycle_element(context, &element);
    }
    if invalidate {
        Layout::invalidate_measure(layout);
    }
    SizeF {
        width: available.width,
        height: item_size * wanted as f32,
    }
}

fn stack_arrange(
    layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    final_size: SizeF,
) -> SizeF {
    let state = stack_state(layout);
    let (item_size, wanted) = {
        let mut state = state.borrow_mut();
        state.arrange_count += 1;
        (state.item_size, wanted_count(&state, context))
    };
    for index in 0..wanted {
        let Some(element) = VirtualizingLayoutContext::get_or_create_element_at(context, index)
        else {
            continue;
        };
        UIElement::arrange(
            &element,
            RectF {
                x: 0.0,
                y: item_size * index as f32,
                width: final_size.width,
                height: item_size,
            },
        );
    }
    final_size
}

static STACK_OVERRIDES: VirtualizingLayoutOverrides = VirtualizingLayoutOverrides {
    measure_override: Some(stack_measure),
    arrange_override: Some(stack_arrange),
    ..VirtualizingLayoutOverrides::NONE
};

static STACK_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VIRTUALIZINGLAYOUT),
    base: Some(VirtualizingLayout::class_vtable()),
    create: Some(create_stack_layout),
    overrides: Some(&STACK_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_stack_layout(type_index: TypeIndex) -> Strong<DependencyObject> {
    let ctx: Rc<dyn Any> = Rc::new(RefCell::new(StackState {
        item_size: 20.0,
        ..StackState::default()
    }));
    VirtualizingLayout::create_derived(type_index, &STACK_VTABLE, Some(ctx))
}

fn stack_layout(state: StackState) -> Strong<DependencyObject> {
    let ctx: Rc<dyn Any> = Rc::new(RefCell::new(state));
    VirtualizingLayout::create_derived(TypeIndex(TYPE_VIRTUALIZINGLAYOUT), &STACK_VTABLE, Some(ctx))
}

fn repeater_with(
    items: &[Strong<DependencyObject>],
    layout: Option<&Strong<DependencyObject>>,
) -> Strong<DependencyObject> {
    let repeater = ItemsRepeater::create();
    let values = items.iter().map(|item| Value::Object(item.clone())).collect();
    let view = ItemsSourceView::from_values(values);
    ItemsRepeater::set_items_source(&repeater, Value::Object(view)).expect("ItemsSource");
    if let Some(layout) = layout {
        ItemsRepeater::set_layout(&repeater, Some(layout)).expect("Layout");
    }
    repeater
}

fn five_borders() -> Vec<Strong<DependencyObject>> {
    (0..5).map(|_| Border::create()).collect()
}

fn children_len(repeater: &Strong<DependencyObject>) -> u32 {
    let children = ItemsRepeater::children(repeater).expect("children collection");
    UIElementCollection::size(&children)
}

#[test]
fn virtualizing_layout_realises_items_in_index_order() {
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    let items = five_borders();
    let layout = stack_layout(StackState {
        item_size: 20.0,
        ..StackState::default()
    });
    let repeater = repeater_with(&items, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");

    for (index, item) in items.iter().enumerate() {
        let index = index as i32;
        let element = ItemsRepeater::try_get_element(&repeater, index).expect("element realised");
        assert!(
            element.ptr_eq(item),
            "index {index} is the UIElement item itself (no ItemTemplate)"
        );
        assert_eq!(ItemsRepeater::get_element_index(&repeater, item), index);
        assert_eq!(
            UIElement::layout_slot(item).expect("arranged"),
            RectF {
                x: 0.0,
                y: 20.0 * index as f32,
                width: 400.0,
                height: 20.0,
            },
            "element {index} arranged at the rect the layout chose"
        );
    }
    assert!(ItemsRepeater::try_get_element(&repeater, 5).is_none());
    assert_eq!(children_len(&repeater), 5);

    let state = stack_state(&layout);
    let state = state.borrow();
    // The first measure sees no viewport yet; the effective viewport raised after arrange
    // becomes the visible window and re-measures (ViewportManagerWithPlatformFeatures).
    assert_eq!(state.measure_count, 2);
    assert_eq!(state.arrange_count, 2);
    assert_eq!(state.seen_item_counts, vec![5, 5]);
    assert_eq!(
        state.seen_visible_rects,
        vec![
            RectF::default(),
            RectF {
                x: 0.0,
                y: 0.0,
                width: 400.0,
                height: 300.0,
            }
        ]
    );
}

#[test]
fn layout_not_requesting_an_index_auto_recycles_it() {
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    let items = five_borders();
    let layout = stack_layout(StackState {
        item_size: 20.0,
        ..StackState::default()
    });
    let repeater = repeater_with(&items, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");
    assert_eq!(children_len(&repeater), 5);
    // The first pass measures twice: the effective viewport arriving after arrange
    // invalidates measure (ViewportManagerWithPlatformFeatures::UpdateViewport).
    let first_pass = stack_state(&layout).borrow().measure_count;

    stack_state(&layout).borrow_mut().limit = Some(1);
    UIElement::invalidate_measure(&repeater);
    root.layout().expect("second layout");

    assert!(ItemsRepeater::try_get_element(&repeater, 0).is_some());
    for index in 1..5 {
        assert!(
            ItemsRepeater::try_get_element(&repeater, index).is_none(),
            "index {index} was not requested and is auto-recycled"
        );
    }
    assert_eq!(children_len(&repeater), 1);
    assert_eq!(stack_state(&layout).borrow().measure_count, first_pass + 1);
}

#[test]
fn layout_invalidation_during_measure_remeasures_without_reentrancy() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        1.0,
    );
    let items = five_borders();
    let layout = stack_layout(StackState {
        item_size: 10.0,
        limit: Some(2),
        invalidate_once: true,
        ..StackState::default()
    });
    let repeater = repeater_with(&items, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("deferred invalidation settles");

    let state = stack_state(&layout);
    let state = state.borrow();
    // One measure, the deferred invalidation's re-measure, then the effective viewport's.
    assert_eq!(state.measure_count, 3, "the deferred invalidation re-measured");
    assert_eq!(state.arrange_count, 3);
    assert!(ItemsRepeater::try_get_element(&repeater, 1).is_some());
    assert_eq!(children_len(&repeater), 2);
}

#[test]
fn pinned_element_survives_auto_recycle_until_unpinned() {
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    let items = five_borders();
    let layout = stack_layout(StackState {
        item_size: 20.0,
        ..StackState::default()
    });
    let repeater = repeater_with(&items, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");

    let pinned = items[4].clone();
    ItemsRepeater::pin_element(&repeater, &pinned);
    {
        let state = stack_state(&layout);
        let mut state = state.borrow_mut();
        state.limit = Some(1);
    }
    UIElement::invalidate_measure(&repeater);
    root.layout().expect("second layout");

    // The auto-recycle sweep clears the pinned element into the pinned pool: still realised
    // (TryGetElement returns it, ItemsRepeater.cpp:295-311) and still a child.
    assert!(ItemsRepeater::try_get_element(&repeater, 4).is_some());
    assert_eq!(children_len(&repeater), 2, "element 0 plus the pinned element");
    assert_eq!(
        ItemsRepeater::virtualization_info(&repeater, &pinned).map(|info| info.owner()),
        Some(ElementOwner::PinnedPool)
    );

    // An explicit RecycleElement on a pinned element held by the layout sends it back to the
    // pinned pool: still a child, no longer held by the layout, arranged off-screen at size 0.
    stack_state(&layout).borrow_mut().recycle_index = Some(4);
    UIElement::invalidate_measure(&repeater);
    root.layout().expect("pinned-pool layout");
    let info = ItemsRepeater::virtualization_info(&repeater, &pinned).expect("pinned info");
    assert_eq!(info.owner(), ElementOwner::PinnedPool);
    assert_eq!(info.pin_count(), 1);
    assert_eq!(children_len(&repeater), 2);
    let slot = UIElement::layout_slot(&pinned).expect("pinned element arranged");
    assert!(
        slot.x < -9000.0,
        "pinned-pool element arranged off-screen: {slot:?}"
    );
    assert_eq!(slot.width, 0.0);
    assert_eq!(slot.height, 0.0);

    ItemsRepeater::unpin_element(&repeater, &pinned);
    root.layout().expect("prune layout");
    assert_eq!(children_len(&repeater), 1);
}

#[test]
fn get_or_create_element_realises_an_unrealised_index() {
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    let items = five_borders();
    let layout = stack_layout(StackState {
        item_size: 20.0,
        limit: Some(2),
        ..StackState::default()
    });
    let repeater = repeater_with(&items, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");
    assert_eq!(children_len(&repeater), 2);

    let element = ItemsRepeater::get_or_create_element(&repeater, 3)
        .expect("GetOrCreateElement realises index 3");
    assert!(element.ptr_eq(&items[3]));
    assert_eq!(children_len(&repeater), 3);
    assert!(ItemsRepeater::try_get_element(&repeater, 3).is_some());
}

// --- Task 2: NonVirtualizingLayout through VirtualLayoutContextAdapter, registration ---------

/// State of the test non-virtualizing layout: stacks the context's children vertically.
#[derive(Default)]
struct NonVirtualStackState {
    measure_count: u32,
    arrange_count: u32,
    item_size: f32,
    seen_children: Vec<usize>,
    seen_state_in_arrange: Option<String>,
}

fn non_virtual_stack_state(layout: &DependencyObject) -> Rc<RefCell<NonVirtualStackState>> {
    let ctx = NonVirtualizingLayout::ctx(layout).expect("test layout carries its state");
    match ctx.downcast::<RefCell<NonVirtualStackState>>() {
        Ok(state) => state,
        Err(_) => panic!("NonVirtualStackState context"),
    }
}

fn non_virtual_stack_measure(
    layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    available: SizeF,
) -> SizeF {
    let state = non_virtual_stack_state(layout);
    let children = NonVirtualizingLayoutContext::children(context);
    {
        let mut state = state.borrow_mut();
        state.measure_count += 1;
        state.seen_children.push(children.len());
    }
    LayoutContext::set_layout_state(context, Value::Str(Rc::from("non-virtual-state")));
    let item_size = state.borrow().item_size;
    for child in &children {
        UIElement::measure(
            child,
            SizeF {
                width: available.width,
                height: item_size,
            },
        );
    }
    SizeF {
        width: available.width,
        height: item_size * children.len() as f32,
    }
}

fn non_virtual_stack_arrange(
    layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    final_size: SizeF,
) -> SizeF {
    let state = non_virtual_stack_state(layout);
    let children = NonVirtualizingLayoutContext::children(context);
    let state_value = match LayoutContext::layout_state(context) {
        Value::Str(value) => Some(value.to_string()),
        _ => None,
    };
    {
        let mut state = state.borrow_mut();
        state.arrange_count += 1;
        state.seen_state_in_arrange = state_value;
    }
    let item_size = state.borrow().item_size;
    for (index, child) in children.iter().enumerate() {
        UIElement::arrange(
            child,
            RectF {
                x: 0.0,
                y: item_size * index as f32,
                width: final_size.width,
                height: item_size,
            },
        );
    }
    final_size
}

static NON_VIRTUAL_STACK_OVERRIDES: NonVirtualizingLayoutOverrides =
    NonVirtualizingLayoutOverrides {
        measure_override: Some(non_virtual_stack_measure),
        arrange_override: Some(non_virtual_stack_arrange),
        ..NonVirtualizingLayoutOverrides::NONE
    };

static NON_VIRTUAL_STACK_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NONVIRTUALIZINGLAYOUT),
    base: Some(NonVirtualizingLayout::class_vtable()),
    overrides: Some(&NON_VIRTUAL_STACK_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn non_virtual_stack_layout(state: NonVirtualStackState) -> Strong<DependencyObject> {
    let ctx: Rc<dyn Any> = Rc::new(RefCell::new(state));
    NonVirtualizingLayout::create_derived(
        TypeIndex(TYPE_NONVIRTUALIZINGLAYOUT),
        &NON_VIRTUAL_STACK_VTABLE,
        Some(ctx),
    )
}

#[test]
fn non_virtualizing_layout_realises_items_through_the_adapter() {
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    let items = five_borders();
    let layout = non_virtual_stack_layout(NonVirtualStackState {
        item_size: 15.0,
        ..NonVirtualStackState::default()
    });
    let repeater = repeater_with(&items, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");

    for (index, item) in items.iter().enumerate() {
        let index = index as i32;
        let element = ItemsRepeater::try_get_element(&repeater, index).expect("element realised");
        assert!(element.ptr_eq(item), "index {index} is the item itself");
        assert_eq!(
            UIElement::layout_slot(item).expect("arranged"),
            RectF {
                x: 0.0,
                y: 15.0 * index as f32,
                width: 400.0,
                height: 15.0,
            },
            "element {index} arranged by the non-virtualizing layout"
        );
    }
    assert_eq!(children_len(&repeater), 5);

    let state = non_virtual_stack_state(&layout);
    let state = state.borrow();
    assert_eq!(state.measure_count, 1);
    assert_eq!(state.arrange_count, 1);
    assert_eq!(state.seen_children, vec![5]);
    assert_eq!(
        state.seen_state_in_arrange.as_deref(),
        Some("non-virtual-state"),
        "LayoutState set through the adapter is read back through the adapter"
    );
}

#[test]
fn public_repeater_types_activate_by_name() {
    let cases = [
        (
            "Microsoft.UI.Xaml.Controls.ItemsRepeater",
            uno_meta::tables::TYPE_ITEMSREPEATER,
        ),
        (
            "Microsoft.UI.Xaml.Controls.ElementFactory",
            uno_meta::tables::TYPE_ELEMENTFACTORY,
        ),
        (
            "Microsoft.UI.Xaml.Controls.RecyclePool",
            uno_meta::tables::TYPE_RECYCLEPOOL,
        ),
        (
            "Microsoft.UI.Xaml.Controls.RecyclingElementFactory",
            uno_meta::tables::TYPE_RECYCLINGELEMENTFACTORY,
        ),
        (
            "Microsoft.UI.Xaml.Controls.SelectTemplateEventArgs",
            uno_meta::tables::TYPE_SELECTTEMPLATEEVENTARGS,
        ),
        (
            "Microsoft.UI.Xaml.Controls.ItemsRepeaterElementClearingEventArgs",
            uno_meta::tables::TYPE_ITEMSREPEATERELEMENTCLEARINGEVENTARGS,
        ),
        (
            "Microsoft.UI.Xaml.Controls.ItemsRepeaterElementIndexChangedEventArgs",
            uno_meta::tables::TYPE_ITEMSREPEATERELEMENTINDEXCHANGEDEVENTARGS,
        ),
        (
            "Microsoft.UI.Xaml.Controls.ItemsRepeaterElementPreparedEventArgs",
            uno_meta::tables::TYPE_ITEMSREPEATERELEMENTPREPAREDEVENTARGS,
        ),
        (
            "Microsoft.UI.Xaml.Controls.ItemsSourceView",
            uno_meta::tables::TYPE_ITEMSSOURCEVIEW,
        ),
        ("Microsoft.UI.Xaml.Controls.Layout", uno_meta::tables::TYPE_LAYOUT),
        (
            "Microsoft.UI.Xaml.Controls.LayoutContext",
            uno_meta::tables::TYPE_LAYOUTCONTEXT,
        ),
        (
            "Microsoft.UI.Xaml.Controls.NonVirtualizingLayout",
            uno_meta::tables::TYPE_NONVIRTUALIZINGLAYOUT,
        ),
        (
            "Microsoft.UI.Xaml.Controls.NonVirtualizingLayoutContext",
            uno_meta::tables::TYPE_NONVIRTUALIZINGLAYOUTCONTEXT,
        ),
        (
            "Microsoft.UI.Xaml.Controls.VirtualizingLayout",
            uno_meta::tables::TYPE_VIRTUALIZINGLAYOUT,
        ),
        (
            "Microsoft.UI.Xaml.Controls.VirtualizingLayoutContext",
            uno_meta::tables::TYPE_VIRTUALIZINGLAYOUTCONTEXT,
        ),
        ("Microsoft.UI.Xaml.Controls.IndexPath", uno_meta::tables::TYPE_INDEXPATH),
        (
            "Microsoft.UI.Xaml.Controls.SelectionModel",
            uno_meta::tables::TYPE_SELECTIONMODEL,
        ),
        (
            "Microsoft.UI.Xaml.Controls.SelectionModelChildrenRequestedEventArgs",
            uno_meta::tables::TYPE_SELECTIONMODELCHILDRENREQUESTEDEVENTARGS,
        ),
        (
            "Microsoft.UI.Xaml.Controls.SelectionModelSelectionChangedEventArgs",
            uno_meta::tables::TYPE_SELECTIONMODELSELECTIONCHANGEDEVENTARGS,
        ),
    ];
    for (name, expected) in cases {
        let object = uno_element::activate(name).unwrap_or_else(|_| panic!("{name} activates"));
        assert_eq!(object.type_index(), TypeIndex(expected), "{name}");
    }
    let vtables = uno_element::repeater::vtables();
    assert_eq!(vtables.len(), 32);
    assert!(
        vtables
            .windows(2)
            .all(|pair| pair[0].type_index < pair[1].type_index),
        "repeater::vtables() is sorted by TypeIndex"
    );
}

thread_local! {
    static INVALIDATED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

extern "C" fn count_invalidated(_ctx: *mut std::ffi::c_void) {
    INVALIDATED.with(|count| count.set(count.get() + 1));
}

#[test]
fn layout_orientation_and_invalidation_events() {
    let layout = VirtualizingLayout::create();
    assert_eq!(Layout::index_based_layout_orientation(&layout), 0);
    Layout::set_index_based_layout_orientation(&layout, 1);
    assert_eq!(Layout::index_based_layout_orientation(&layout), 1);
    assert!(Layout::create_default_item_transition_provider(&layout).is_none());

    INVALIDATED.with(|count| count.set(0));
    let measure_token = Layout::add_measure_invalidated_handler(
        &layout,
        count_invalidated,
        std::ptr::null_mut(),
    );
    let arrange_token = Layout::add_arrange_invalidated_handler(
        &layout,
        count_invalidated,
        std::ptr::null_mut(),
    );
    Layout::invalidate_measure(&layout);
    Layout::invalidate_arrange(&layout);
    assert_eq!(INVALIDATED.with(|count| count.get()), 2);

    Layout::remove_measure_invalidated_handler(&layout, measure_token);
    Layout::remove_arrange_invalidated_handler(&layout, arrange_token);
    Layout::invalidate_measure(&layout);
    Layout::invalidate_arrange(&layout);
    assert_eq!(INVALIDATED.with(|count| count.get()), 2);
}

#[test]
fn repeater_remeasures_when_its_layout_invalidates() {
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    let items = five_borders();
    let layout = stack_layout(StackState {
        item_size: 20.0,
        ..StackState::default()
    });
    let repeater = repeater_with(&items, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");
    let first_pass = stack_state(&layout).borrow().measure_count;

    Layout::invalidate_measure(&layout);
    root.layout().expect("re-layout after layout invalidation");
    assert_eq!(stack_state(&layout).borrow().measure_count, first_pass + 1);
}

// --- 07-33 Task 1: ElementManager, VirtualizationInfo, element events, collection changes ---

/// State of the test windowed layout: realises data indices `first..first + count` through an
/// `ElementManager`, stacked vertically, and forwards collection changes to it.
struct WindowState {
    elements: ElementManager,
    first: i32,
    count: i32,
    item_size: f32,
    changes: Vec<NotifyCollectionChangedArgs>,
}

fn window_state(layout: &DependencyObject) -> Rc<RefCell<WindowState>> {
    let ctx = VirtualizingLayout::ctx(layout).expect("window layout carries its state");
    match ctx.downcast::<RefCell<WindowState>>() {
        Ok(state) => state,
        Err(_) => panic!("WindowState context"),
    }
}

fn window_initialize(layout: &DependencyObject, context: &Strong<DependencyObject>) {
    window_state(layout).borrow_mut().elements.set_context(context);
}

fn window_measure(
    layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    available: SizeF,
) -> SizeF {
    let state = window_state(layout);
    let mut state = state.borrow_mut();
    state.elements.set_context(context);
    let item_count = VirtualizingLayoutContext::item_count(context);
    let first = state.first;
    let end = (state.first + state.count).min(item_count);
    let item_size = state.item_size;
    let elements = &mut state.elements;
    elements.discard_elements_outside_window(true, end);
    elements.discard_elements_outside_window(false, first - 1);
    if elements.realized_element_count() == 0 {
        for index in first..end {
            elements.ensure_element_realized(true, index);
        }
    } else {
        let realized_first = elements.first_realized_data_index();
        for index in (first..realized_first).rev() {
            elements.ensure_element_realized(false, index);
        }
        let realized_last =
            elements.first_realized_data_index() + elements.realized_element_count() - 1;
        for index in realized_last + 1..end {
            elements.ensure_element_realized(true, index);
        }
    }
    for index in first..end {
        let bounds = RectF {
            x: 0.0,
            y: item_size * (index - first) as f32,
            width: available.width,
            height: item_size,
        };
        if let Some(element) = elements.get_realized_element(index) {
            UIElement::measure(
                &element,
                SizeF {
                    width: available.width,
                    height: item_size,
                },
            );
        }
        elements.set_layout_bounds_for_data_index(index, bounds);
    }
    SizeF {
        width: available.width,
        height: item_size * (end - first).max(0) as f32,
    }
}

fn window_arrange(
    layout: &DependencyObject,
    _context: &Strong<DependencyObject>,
    final_size: SizeF,
) -> SizeF {
    let state = window_state(layout);
    let mut state = state.borrow_mut();
    for realized in 0..state.elements.realized_element_count() {
        let bounds = state.elements.layout_bounds_for_realized_index(realized);
        if let Some(element) = state.elements.get_at(realized) {
            UIElement::arrange(&element, bounds);
        }
    }
    final_size
}

fn window_items_changed(
    layout: &DependencyObject,
    _context: &Strong<DependencyObject>,
    _source: &Value,
    args: &NotifyCollectionChangedArgs,
) {
    {
        let state = window_state(layout);
        let mut state = state.borrow_mut();
        state.changes.push(*args);
        state.elements.data_source_changed(args);
    }
    Layout::invalidate_measure(layout);
}

static WINDOW_OVERRIDES: VirtualizingLayoutOverrides = VirtualizingLayoutOverrides {
    initialize_for_context_core: Some(window_initialize),
    measure_override: Some(window_measure),
    arrange_override: Some(window_arrange),
    on_items_changed_core: Some(window_items_changed),
    ..VirtualizingLayoutOverrides::NONE
};

static WINDOW_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VIRTUALIZINGLAYOUT),
    base: Some(VirtualizingLayout::class_vtable()),
    overrides: Some(&WINDOW_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn window_layout(first: i32, count: i32) -> Strong<DependencyObject> {
    let ctx: Rc<dyn Any> = Rc::new(RefCell::new(WindowState {
        elements: ElementManager::new(true),
        first,
        count,
        item_size: 20.0,
        changes: Vec::new(),
    }));
    VirtualizingLayout::create_derived(TypeIndex(TYPE_VIRTUALIZINGLAYOUT), &WINDOW_VTABLE, Some(ctx))
}

/// An `ItemCollection` (an observable vector) of `count` Borders.
fn border_collection(count: usize) -> (Strong<DependencyObject>, Vec<Strong<DependencyObject>>) {
    let collection = ItemCollection::create();
    let items: Vec<_> = (0..count).map(|_| Border::create()).collect();
    for item in &items {
        ItemCollection::append(&collection, Value::Object(item.clone()));
    }
    (collection, items)
}

fn collection_item(collection: &DependencyObject, index: u32) -> Strong<DependencyObject> {
    match ItemCollection::get_at(collection, index).expect("item") {
        Value::Object(item) => item,
        other => panic!("not an object item: {other:?}"),
    }
}

#[derive(Default)]
struct EventLog {
    prepared: Vec<(i32, Strong<DependencyObject>)>,
    clearing: Vec<i32>,
    index_changed: Vec<(i32, i32)>,
    /// Insert a new Border at index 0 of this collection when the element at this index is
    /// prepared.
    insert_on_prepared: Option<(i32, Strong<DependencyObject>)>,
}

thread_local! {
    static EVENTS: RefCell<EventLog> = RefCell::new(EventLog::default());
}

fn payload(args: &uno_props::RoutedEventArgs) -> Strong<DependencyObject> {
    args.payload::<Strong<DependencyObject>>()
        .expect("repeater event args payload")
        .clone()
}

extern "C" fn record_prepared(
    _ctx: *mut std::ffi::c_void,
    _sender: &DependencyObject,
    args: &mut uno_props::RoutedEventArgs,
) {
    let args = payload(args);
    let element = ItemsRepeaterElementPreparedEventArgs::element(&args).expect("prepared element");
    let index = ItemsRepeaterElementPreparedEventArgs::index(&args);
    let insert = EVENTS.with(|log| {
        let mut log = log.borrow_mut();
        log.prepared.push((index, element));
        match log.insert_on_prepared.take() {
            Some((at, collection)) if at == index => Some(collection),
            other => {
                log.insert_on_prepared = other;
                None
            }
        }
    });
    // Mutating the source from a handler that runs during measure: the repeater defers it.
    if let Some(collection) = insert {
        ItemCollection::insert_at(&collection, 0, Value::Object(Border::create())).expect("insert");
    }
}

extern "C" fn record_clearing(
    _ctx: *mut std::ffi::c_void,
    sender: &DependencyObject,
    args: &mut uno_props::RoutedEventArgs,
) {
    let args = payload(args);
    let element = ItemsRepeaterElementClearingEventArgs::element(&args).expect("cleared element");
    let repeater = uno_base::Weak::from_ref(sender).upgrade().expect("repeater");
    let index = ItemsRepeater::get_element_index(&repeater, &element);
    EVENTS.with(|log| log.borrow_mut().clearing.push(index));
}

extern "C" fn record_index_changed(
    _ctx: *mut std::ffi::c_void,
    _sender: &DependencyObject,
    args: &mut uno_props::RoutedEventArgs,
) {
    let args = payload(args);
    let pair = (
        ItemsRepeaterElementIndexChangedEventArgs::old_index(&args),
        ItemsRepeaterElementIndexChangedEventArgs::new_index(&args),
    );
    EVENTS.with(|log| log.borrow_mut().index_changed.push(pair));
}

fn subscribe_element_events(repeater: &Strong<DependencyObject>) {
    use uno_meta::tables::{
        EVENT_ITEMSREPEATER_ELEMENTCLEARING, EVENT_ITEMSREPEATER_ELEMENTINDEXCHANGED,
        EVENT_ITEMSREPEATER_ELEMENTPREPARED,
    };
    use uno_props::EventIndex;
    EVENTS.with(|log| *log.borrow_mut() = EventLog::default());
    for (event, handler) in [
        (
            EVENT_ITEMSREPEATER_ELEMENTPREPARED,
            record_prepared as uno_props::RoutedEventHandlerFn,
        ),
        (EVENT_ITEMSREPEATER_ELEMENTCLEARING, record_clearing),
        (EVENT_ITEMSREPEATER_ELEMENTINDEXCHANGED, record_index_changed),
    ] {
        UIElement::add_handler(
            repeater,
            EventIndex(event),
            handler,
            std::ptr::null_mut(),
            None,
            false,
        );
    }
}

fn windowed_repeater(
    collection: &Strong<DependencyObject>,
    layout: &Strong<DependencyObject>,
) -> Strong<DependencyObject> {
    let repeater = ItemsRepeater::create();
    subscribe_element_events(&repeater);
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection.clone()))
        .expect("ItemsSource");
    ItemsRepeater::set_layout(&repeater, Some(layout)).expect("Layout");
    repeater
}

fn tall_root() -> support::TestRoot {
    support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    )
}

#[test]
fn insert_before_realized_window_shifts_indices_and_raises_element_index_changed() {
    let root = tall_root();
    let (collection, items) = border_collection(100);
    let layout = window_layout(10, 10);
    let repeater = windowed_repeater(&collection, &layout);
    root.set_content(&repeater);
    root.layout().expect("layout");

    let prepared: Vec<i32> = EVENTS.with(|log| log.borrow().prepared.iter().map(|p| p.0).collect());
    assert_eq!(prepared, (10..20).collect::<Vec<_>>(), "ElementPrepared once per element");
    for index in 10..20 {
        let element = ItemsRepeater::try_get_element(&repeater, index).expect("realised");
        assert!(element.ptr_eq(&items[index as usize]));
    }
    assert_eq!(children_len(&repeater), 10);

    ItemCollection::insert_at(&collection, 0, Value::Object(Border::create())).expect("insert");

    let changed = EVENTS.with(|log| log.borrow().index_changed.clone());
    assert_eq!(
        changed,
        (10..20).map(|old| (old, old + 1)).collect::<Vec<_>>(),
        "each shifted element raises ElementIndexChanged(old, new)"
    );
    for (offset, item) in items[10..20].iter().enumerate() {
        let new_index = 11 + offset as i32;
        assert_eq!(ItemsRepeater::get_element_index(&repeater, item), new_index);
        assert!(
            ItemsRepeater::try_get_element(&repeater, new_index)
                .expect("still realised")
                .ptr_eq(item),
            "the realised element keeps its data at the shifted index"
        );
    }
    {
        let state = window_state(&layout);
        let state = state.borrow();
        assert_eq!(state.elements.first_realized_data_index(), 11);
        assert_eq!(state.changes, vec![NotifyCollectionChangedArgs::add(0, 1)]);
    }
    assert_eq!(EVENTS.with(|log| log.borrow().prepared.len()), 10, "no element re-prepared");

    // The next pass realises data index 10 (old item 9) and drops index 20 (old item 19).
    root.layout().expect("relayout");
    let (prepared, cleared) = EVENTS.with(|log| {
        let log = log.borrow();
        (log.prepared.clone(), log.clearing.clone())
    });
    assert_eq!(prepared.len(), 11);
    assert_eq!(prepared[10].0, 10);
    assert!(prepared[10].1.ptr_eq(&items[9]));
    assert_eq!(cleared, vec![20], "old item 19, now at index 20, leaves the window");
    assert!(ItemsRepeater::try_get_element(&repeater, 20).is_none());
    for index in 10..20 {
        let expected = collection_item(&collection, index as u32);
        assert!(ItemsRepeater::try_get_element(&repeater, index)
            .expect("window realised")
            .ptr_eq(&expected));
    }
    assert_eq!(children_len(&repeater), 10);
}

#[test]
fn remove_inside_window_clears_the_element_and_shifts_later_indices() {
    let root = tall_root();
    let (collection, items) = border_collection(30);
    let layout = window_layout(10, 5);
    let repeater = windowed_repeater(&collection, &layout);
    root.set_content(&repeater);
    root.layout().expect("layout");

    ItemCollection::remove_at(&collection, 12).expect("remove");
    let (cleared, changed) = EVENTS.with(|log| {
        let log = log.borrow();
        (log.clearing.clone(), log.index_changed.clone())
    });
    assert_eq!(cleared, vec![12], "ElementClearing for the removed item, index still readable");
    assert_eq!(changed, vec![(13, 12), (14, 13)]);
    assert!(UIElement::layout_slot(&items[12]).is_some());
    assert_eq!(ItemsRepeater::get_element_index(&repeater, &items[12]), -1);

    root.layout().expect("relayout");
    for index in 10..15 {
        let expected = collection_item(&collection, index as u32);
        assert!(ItemsRepeater::try_get_element(&repeater, index)
            .expect("window realised")
            .ptr_eq(&expected));
    }
    assert_eq!(children_len(&repeater), 5);
}

#[test]
fn virtualization_info_tracks_owner_index_and_arrange_bounds() {
    let root = tall_root();
    let (collection, items) = border_collection(10);
    let layout = window_layout(2, 3);
    let repeater = windowed_repeater(&collection, &layout);
    root.set_content(&repeater);
    root.layout().expect("layout");

    let info = ItemsRepeater::virtualization_info(&repeater, &items[3]).expect("info");
    assert_eq!(info.owner(), ElementOwner::Layout);
    assert_eq!(info.index(), 3);
    assert!(!info.auto_recycle_candidate(), "ElementManager realises with SuppressAutoRecycle");
    assert!(!info.keep_alive(), "keep-alive resets after arrange");
    assert_eq!(
        info.arrange_bounds(),
        RectF {
            x: 0.0,
            y: 20.0,
            width: 400.0,
            height: 20.0,
        }
    );
    assert!(ItemsRepeater::virtualization_info(&repeater, &items[0]).is_none());

    ItemsRepeater::pin_element(&repeater, &items[3]);
    assert_eq!(
        ItemsRepeater::virtualization_info(&repeater, &items[3]).map(|info| info.pin_count()),
        Some(1)
    );
    ItemsRepeater::unpin_element(&repeater, &items[3]);
    assert_eq!(
        ItemsRepeater::virtualization_info(&repeater, &items[3]).map(|info| info.pin_count()),
        Some(0)
    );
}

#[test]
fn collection_change_during_measure_is_deferred_until_the_pass_ends() {
    let root = tall_root();
    let (collection, _) = border_collection(30);
    let layout = window_layout(10, 5);
    let repeater = ItemsRepeater::create();
    subscribe_element_events(&repeater);
    // The last element of the first pass mutates the source: the repeater's bookkeeping for
    // the change waits for the pass to end (the data itself changed at once).
    EVENTS.with(|log| log.borrow_mut().insert_on_prepared = Some((14, collection.clone())));
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection.clone()))
        .expect("ItemsSource");
    ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout");
    root.set_content(&repeater);
    root.layout().expect("deferred change settles");

    // The insert raised during measure was processed after the pass: every realised element
    // shifted by one, and the next pass re-realised the window against the new data.
    let changed = EVENTS.with(|log| log.borrow().index_changed.clone());
    assert_eq!(changed, (10..15).map(|old| (old, old + 1)).collect::<Vec<_>>());
    assert_eq!(ItemCollection::size(&collection), 31);
    for index in 10..15 {
        let expected = collection_item(&collection, index as u32);
        assert!(ItemsRepeater::try_get_element(&repeater, index)
            .expect("window realised")
            .ptr_eq(&expected));
    }
    assert_eq!(children_len(&repeater), 5);
    let window = window_state(&layout);
    assert_eq!(window.borrow().elements.first_realized_data_index(), 10);
    assert!(window.borrow().elements.is_window_connected(
        RectF {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 300.0,
        },
        ScrollOrientation::Vertical,
        false,
    ));
}

// --- 07-33 Task 2: InspectingDataSource rows, unique-id reset, LayoutContextAdapter ---------
//
// Rows of uno@2644c82a6f InspectingDataSourceTests.mux.cs. The core has one collection seam
// (an object exposing an observable vector), so `ItemCollection` stands in for every .NET
// collection shape the upstream rows build (IEnumerable, ObservableCollection, IObservableVector).

fn str_value(text: &str) -> Value {
    Value::Str(Rc::from(text))
}

fn value_collection(values: impl IntoIterator<Item = Value>) -> Strong<DependencyObject> {
    let collection = ItemCollection::create();
    for value in values {
        ItemCollection::append(&collection, value);
    }
    collection
}

thread_local! {
    static RECORDED: RefCell<Vec<NotifyCollectionChangedArgs>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_collection_change(
    _ctx: *mut std::ffi::c_void,
    _sender: &DependencyObject,
    args: &NotifyCollectionChangedArgs,
) {
    RECORDED.with(|recorded| recorded.borrow_mut().push(*args));
}

/// Runs the upstream rows' mutation script (insert at 4, remove at 7, replace at 15, clear)
/// against an `InspectingDataSource` over `collection`, returning the view, its count and
/// item 4 before the script, and the `CollectionChanged` args it recorded.
fn run_collection_change_script(
    collection: &Strong<DependencyObject>,
) -> (Strong<DependencyObject>, i32, Value, Vec<NotifyCollectionChangedArgs>) {
    let view = InspectingDataSource::create(&Value::Object(collection.clone())).expect("view");
    RECORDED.with(|recorded| recorded.borrow_mut().clear());
    ItemsSourceView::add_collection_changed(&view, record_collection_change, std::ptr::null_mut());
    let count = ItemsSourceView::count(&view);
    let item4 = ItemsSourceView::get_at(&view, 4);
    ItemCollection::insert_at(collection, 4, str_value("Inserted Item")).expect("insert");
    ItemCollection::remove_at(collection, 7).expect("remove");
    ItemCollection::set_at(collection, 15, str_value("Replaced Item")).expect("replace");
    ItemCollection::clear(collection);
    let recorded = RECORDED.with(|recorded| recorded.borrow().clone());
    (view, count, item4, recorded)
}

fn expected_script_changes() -> Vec<NotifyCollectionChangedArgs> {
    vec![
        NotifyCollectionChangedArgs::add(4, 1),
        NotifyCollectionChangedArgs::remove(7, 1),
        NotifyCollectionChangedArgs::replace(15, 1, 1),
        NotifyCollectionChangedArgs::RESET,
    ]
}

fn item_strings() -> Strong<DependencyObject> {
    value_collection((0..100).map(|i| str_value(&format!("Item #{i}"))))
}

#[test]
fn can_create_from_ibindable_iterable() {
    let view = InspectingDataSource::create(&Value::Object(value_collection(
        (0..100).map(Value::I32),
    )))
    .expect("view");
    assert_eq!(ItemsSourceView::count(&view), 100);
    assert_eq!(ItemsSourceView::get_at(&view, 4), Value::I32(4));
}

#[test]
fn can_create_from_incc_ibindable_vector() {
    let (view, count, item4, recorded) = run_collection_change_script(&item_strings());
    assert_eq!(count, 100);
    assert_eq!(item4, str_value("Item #4"));
    assert_eq!(recorded, expected_script_changes());
    assert_eq!(ItemsSourceView::count(&view), 0, "count refreshed before each event");
}

#[test]
fn can_create_from_iobservable_vector() {
    let (view, count, item4, recorded) = run_collection_change_script(&item_strings());
    assert_eq!(count, 100);
    assert_eq!(item4, str_value("Item #4"));
    assert!(!ItemsSourceView::has_key_index_mapping(&view));
    assert_eq!(recorded, expected_script_changes());
}

/// `IKeyIndexMapping` over a collection: the key of an item is its text form (an `I32` item's
/// decimal value, an object item's address), as `ObservableVectorWithUniqueIds` does.
fn key_of(value: &Value) -> String {
    match value {
        Value::I32(i) => i.to_string(),
        Value::Object(object) => format!("{:p}", &**object),
        other => format!("{other:?}"),
    }
}

fn key_from_index(source: &DependencyObject, index: i32) -> String {
    ItemCollection::get_at(source, index as u32)
        .map(|value| key_of(&value))
        .unwrap_or_default()
}

fn index_from_key(source: &DependencyObject, key: &str) -> i32 {
    (0..ItemCollection::size(source))
        .find(|&i| key_from_index(source, i as i32) == key)
        .map_or(-1, |i| i as i32)
}

static UNIQUE_IDS: uno_element::repeater::KeyIndexMapping = uno_element::repeater::KeyIndexMapping {
    key_from_index,
    index_from_key,
};

fn keyed_view(collection: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    InspectingDataSource::create_with_key_mapping(&Value::Object(collection.clone()), &UNIQUE_IDS)
        .expect("keyed view")
}

#[test]
fn verify_unique_id_mapping_interface() {
    let view = keyed_view(&value_collection((0..10).map(Value::I32)));
    assert_eq!(ItemsSourceView::count(&view), 10);
    assert!(ItemsSourceView::has_key_index_mapping(&view));
    assert_eq!(ItemsSourceView::index_from_key(&view, "5"), 5);
    assert_eq!(ItemsSourceView::key_from_index(&view, 5), "5");
}

#[test]
fn verify_index_of_behavior() {
    let keyed = keyed_view(&value_collection((0..10).map(Value::I32)));
    let plain = InspectingDataSource::create(&Value::Object(value_collection(
        (0..10).map(Value::I32),
    )))
    .expect("view");
    for view in [&keyed, &plain] {
        for i in 0..10 {
            assert_eq!(ItemsSourceView::index_of(view, &Value::I32(i)), i);
        }
        assert_eq!(ItemsSourceView::index_of(view, &Value::I32(11)), -1);
    }

    let null_containing = InspectingDataSource::create(&Value::Object(value_collection([
        str_value("text"),
        Value::Null,
        str_value("foobar"),
        str_value("WinUI is awesome"),
    ])))
    .expect("view");
    assert_eq!(ItemsSourceView::index_of(&null_containing, &Value::Null), 1);
}

/// Upstream runs this row against the default `StackLayout` in a `ScrollViewer`; the windowed
/// test layout drives the same `ElementManager` path (realise with SuppressAutoRecycle, clear the
/// realised range on Reset), which is what the row exercises.
#[test]
fn verify_calling_reset_multiple_times_on_unique_id_items_source() {
    let root = tall_root();
    let (collection, items) = border_collection(5);
    let layout = window_layout(0, 5);
    let repeater = ItemsRepeater::create();
    subscribe_element_events(&repeater);
    ItemsRepeater::set_items_source(&repeater, Value::Object(keyed_view(&collection)))
        .expect("ItemsSource");
    ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout");
    root.set_content(&repeater);
    root.layout().expect("layout");

    let same: Vec<Value> = items.iter().map(|item| Value::Object(item.clone())).collect();
    ItemCollection::replace_all(&collection, same.clone());
    ItemCollection::replace_all(&collection, same);
    root.layout().expect("layout after two resets");

    let view = ItemsRepeater::items_source_view(&repeater).expect("view");
    assert_eq!(ItemsSourceView::count(&view), 5);
    for index in 0..5 {
        assert!(ItemsRepeater::try_get_element(&repeater, index).is_some());
    }
}

#[test]
fn unique_id_reset_reuses_elements_by_key_and_empties_the_pool() {
    let root = tall_root();
    let (collection, items) = border_collection(5);
    let layout = window_layout(0, 5);
    let repeater = ItemsRepeater::create();
    subscribe_element_events(&repeater);
    ItemsRepeater::set_items_source(&repeater, Value::Object(keyed_view(&collection)))
        .expect("ItemsSource");
    ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout");
    root.set_content(&repeater);
    root.layout().expect("layout");
    EVENTS.with(|log| *log.borrow_mut() = EventLog::default());

    // Reset to: item0, item1, a new item, item4, item3 (item2 is gone, 3 and 4 swapped).
    let replacement = Border::create();
    ItemCollection::replace_all(
        &collection,
        [&items[0], &items[1], &replacement, &items[4], &items[3]]
            .into_iter()
            .map(|item| Value::Object(item.clone()))
            .collect(),
    );
    // The realised elements wait in the reset pool: nothing is cleared yet, the old indices are
    // still reported, and no element is realised.
    assert!(EVENTS.with(|log| log.borrow().clearing.is_empty()));
    assert_eq!(
        ItemsRepeater::virtualization_info(&repeater, &items[2]).map(|info| info.owner()),
        Some(ElementOwner::UniqueIdResetPool)
    );
    assert_eq!(ItemsRepeater::get_element_index(&repeater, &items[3]), 3);
    assert!(ItemsRepeater::try_get_element(&repeater, 0).is_none());

    root.layout().expect("layout after reset");
    let (prepared, cleared, mut changed) = EVENTS.with(|log| {
        let log = log.borrow();
        (log.prepared.clone(), log.clearing.clone(), log.index_changed.clone())
    });
    assert_eq!(prepared.len(), 1, "only the new item is prepared");
    assert_eq!(prepared[0].0, 2);
    assert!(prepared[0].1.ptr_eq(&replacement));
    changed.sort_unstable();
    assert_eq!(changed, vec![(3, 4), (4, 3)], "reused elements take their new index");
    assert_eq!(cleared.len(), 1, "the dropped item is cleared after arrange");
    assert!(!items[2].parent().is_some_and(|parent| parent.ptr_eq(&repeater)));
    assert!(ItemsRepeater::virtualization_info(&repeater, &items[2]).is_none());

    // The pool is empty: every child is realised again.
    assert_eq!(children_len(&repeater), 5);
    for (index, item) in [&items[0], &items[1], &replacement, &items[4], &items[3]]
        .into_iter()
        .enumerate()
    {
        let info = ItemsRepeater::virtualization_info(&repeater, item).expect("realised");
        assert_eq!(info.owner(), ElementOwner::Layout);
        assert_eq!(info.index(), index as i32);
    }
}

// LayoutContextAdapter: a virtualizing layout measured against a non-virtualizing context.

thread_local! {
    static ADAPTER_CHILDREN: RefCell<Vec<Strong<DependencyObject>>> = const { RefCell::new(Vec::new()) };
}

fn adapter_children(_context: &Strong<DependencyObject>) -> Vec<Strong<DependencyObject>> {
    ADAPTER_CHILDREN.with(|children| children.borrow().clone())
}

static CHILDREN_CONTEXT_OVERRIDES: uno_element::repeater::NonVirtualizingLayoutContextOverrides =
    uno_element::repeater::NonVirtualizingLayoutContextOverrides {
        children_core: Some(adapter_children),
    };

static CHILDREN_CONTEXT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(uno_meta::tables::TYPE_NONVIRTUALIZINGLAYOUTCONTEXT),
    base: Some(NonVirtualizingLayoutContext::class_vtable()),
    overrides: Some(&CHILDREN_CONTEXT_OVERRIDES),
    ..ClassVTable::EMPTY
};

#[test]
fn virtualizing_layout_runs_against_a_non_virtualizing_context() {
    let children: Vec<_> = (0..3).map(|_| Border::create()).collect();
    ADAPTER_CHILDREN.with(|slot| *slot.borrow_mut() = children.clone());
    let context = NonVirtualizingLayoutContext::create_derived(
        TypeIndex(uno_meta::tables::TYPE_NONVIRTUALIZINGLAYOUTCONTEXT),
        &CHILDREN_CONTEXT_VTABLE,
    );
    let layout = stack_layout(StackState {
        item_size: 10.0,
        ..StackState::default()
    });
    Layout::initialize_for_context(&layout, &context);
    let desired = Layout::measure(
        &layout,
        &context,
        SizeF {
            width: 50.0,
            height: 100.0,
        },
    );
    assert_eq!(
        desired,
        SizeF {
            width: 50.0,
            height: 30.0,
        },
        "every child is realised through the adapter"
    );
    {
        let state = stack_state(&layout);
        let state = state.borrow();
        assert_eq!(state.seen_item_counts, vec![3]);
        assert_eq!(
            state.seen_visible_rects,
            vec![RectF {
                x: 0.0,
                y: 0.0,
                width: f32::INFINITY,
                height: f32::INFINITY,
            }],
            "the adapter's windows are infinite"
        );
    }
    for child in &children {
        assert!(UIElement::desired_size(child).height <= 10.0);
    }

    // LayoutState set by the virtualizing layout lands on the wrapped context.
    let adapter_state = Value::Str(Rc::from("through-adapter"));
    let adapter_seen = {
        fn set_state(_layout: &DependencyObject, context: &Strong<DependencyObject>) {
            LayoutContext::set_layout_state(context, Value::Str(Rc::from("through-adapter")));
            VirtualizingLayoutContext::set_layout_origin(
                context,
                uno_types::PointF { x: 5.0, y: 5.0 },
            );
        }
        static STATE_OVERRIDES: VirtualizingLayoutOverrides = VirtualizingLayoutOverrides {
            initialize_for_context_core: Some(set_state),
            ..VirtualizingLayoutOverrides::NONE
        };
        static STATE_VTABLE: ClassVTable = ClassVTable {
            type_index: TypeIndex(TYPE_VIRTUALIZINGLAYOUT),
            base: Some(VirtualizingLayout::class_vtable()),
            overrides: Some(&STATE_OVERRIDES),
            ..ClassVTable::EMPTY
        };
        let state_layout = VirtualizingLayout::create_derived(
            TypeIndex(TYPE_VIRTUALIZINGLAYOUT),
            &STATE_VTABLE,
            None,
        );
        Layout::initialize_for_context(&state_layout, &context);
        LayoutContext::layout_state(&context)
    };
    assert_eq!(adapter_seen, adapter_state);
}

// --- 07-34: ItemTemplate, element factories and recycle pools --------------------------------

fn text_of(element: &DependencyObject) -> String {
    match uno_element::TextBlock::text(element) {
        Value::Str(text) => text.to_string(),
        other => panic!("TextBlock.Text is a string, got {other:?}"),
    }
}

/// `<TextBlock Text="{Binding}"/>`.
fn bound_text_block(_cx: &mut uno_element::TemplateContext) -> Strong<DependencyObject> {
    let text_block = uno_element::TextBlock::create();
    let binding = uno_binding::Binding::with_path("");
    uno_binding::set_binding(
        &text_block,
        uno_meta::metadata_api::PropertyIndex(uno_meta::tables::PROP_TEXTBLOCK_TEXT),
        &binding,
    );
    text_block
}

fn bound_text_template() -> Strong<DependencyObject> {
    uno_element::DataTemplate::create(uno_element::TemplateFactory::new(bound_text_block))
}

fn data_context(element: &DependencyObject) -> Value {
    element.get_value(uno_meta::metadata_api::PropertyIndex(
        uno_meta::tables::PROP_FRAMEWORKELEMENT_DATACONTEXT,
    ))
}

#[test]
fn data_template_item_template_realises_and_recycles_through_the_template_pool() {
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    let source = value_collection((0..5).map(|i| str_value(&format!("Item #{i}"))));
    let template = bound_text_template();
    let layout = non_virtual_stack_layout(NonVirtualStackState {
        item_size: 20.0,
        ..NonVirtualStackState::default()
    });
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_item_template(&repeater, Some(&template)).expect("ItemTemplate");
    ItemsRepeater::set_items_source(&repeater, Value::Object(source.clone())).expect("ItemsSource");
    ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout");
    root.set_content(&repeater);
    root.layout().expect("layout");

    let first: Vec<Strong<DependencyObject>> = (0..5)
        .map(|index| ItemsRepeater::try_get_element(&repeater, index).expect("realised"))
        .collect();
    for (index, element) in first.iter().enumerate() {
        assert_eq!(text_of(element), format!("Item #{index}"), "bound to its item");
        assert!(
            uno_element::repeater::RecyclePool::get_origin_template(element)
                .expect("origin template recorded")
                .ptr_eq(&template),
            "the template is recorded as the element's origin"
        );
    }
    assert_eq!(children_len(&repeater), 5);

    // Clearing the source recycles every element into the template's pool; they stay
    // parented under the repeater (owned by the element factory) with their DataContext
    // cleared.
    ItemCollection::clear(&source);
    root.layout().expect("layout");
    assert!(ItemsRepeater::try_get_element(&repeater, 0).is_none());
    assert!(
        uno_element::repeater::RecyclePool::get_pool_instance(&template).is_some(),
        "the pool is created on first recycle"
    );
    for element in &first {
        assert_eq!(data_context(element), Value::Null, "DataContext cleared on recycle");
        assert!(element.parent().is_some_and(|parent| parent.ptr_eq(&repeater)));
        assert_eq!(
            ItemsRepeater::virtualization_info(&repeater, element)
                .expect("still tracked")
                .owner(),
            ElementOwner::ElementFactory
        );
    }

    // Re-adding items reuses the pooled elements instead of loading new content.
    for i in 0..5 {
        ItemCollection::append(&source, str_value(&format!("New #{i}")));
    }
    root.layout().expect("layout");
    for index in 0..5 {
        let element = ItemsRepeater::try_get_element(&repeater, index).expect("realised");
        assert!(
            first.iter().any(|old| old.ptr_eq(&element)),
            "index {index} reuses a pooled element"
        );
        assert_eq!(text_of(&element), format!("New #{index}"));
    }
    assert_eq!(children_len(&repeater), 5, "no new element was created");
}

// --- 07-34 Task 2: element factories, RecyclingElementFactory and the upstream rows ---------

use uno_element::repeater::{
    ElementFactory, ElementFactoryError, ElementFactoryOverrides, RecyclePool,
    RecyclingElementFactory, SelectTemplateEventArgs,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_CONTENTCONTROL_CONTENT, PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_TEXTBLOCK_TEXT, TYPE_BORDER, TYPE_BUTTON, TYPE_DATATEMPLATESELECTOR, TYPE_ELEMENTFACTORY,
    TYPE_STACKPANEL, TYPE_TEXTBLOCK,
};

fn content_of(element: &DependencyObject) -> Value {
    element.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT))
}

/// A `DataTemplate` whose root is a `TextBlock` with the fixed text in its context.
fn static_text_template(text: &'static str) -> Strong<DependencyObject> {
    fn recipe(cx: &mut uno_element::TemplateContext) -> Strong<DependencyObject> {
        let text = cx
            .ctx()
            .and_then(|ctx| ctx.downcast_ref::<&'static str>().copied())
            .unwrap_or_default();
        let text_block = uno_element::TextBlock::create();
        let _ = text_block.set_value(PropertyIndex(PROP_TEXTBLOCK_TEXT), str_value(text));
        text_block
    }
    uno_element::DataTemplate::create(uno_element::TemplateFactory::with_context(
        recipe,
        Rc::new(text),
    ))
}

/// `<DataTemplate><Border/></DataTemplate>`.
fn border_template() -> Strong<DependencyObject> {
    fn recipe(_cx: &mut uno_element::TemplateContext) -> Strong<DependencyObject> {
        Border::create()
    }
    uno_element::DataTemplate::create(uno_element::TemplateFactory::new(recipe))
}

/// `<DataTemplate><Button Content="{Binding}" Height="100"/></DataTemplate>`.
fn bound_button_template() -> Strong<DependencyObject> {
    fn recipe(_cx: &mut uno_element::TemplateContext) -> Strong<DependencyObject> {
        let button = uno_element::Button::create();
        let _ = button.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(100.0));
        let binding = uno_binding::Binding::with_path("");
        uno_binding::set_binding(&button, PropertyIndex(PROP_CONTENTCONTROL_CONTENT), &binding);
        button
    }
    uno_element::DataTemplate::create(uno_element::TemplateFactory::new(recipe))
}

// Given_DataTemplateSelector element-factory rows.

/// `ByTypeTemplateSelector(stringTemplate, otherTemplate)`: overrides `SelectTemplateCore(item)`.
fn by_type_select(selector: &DependencyObject, item: &Value) -> Option<Strong<DependencyObject>> {
    let ctx = uno_element::DataTemplateSelector::ctx(selector)?;
    let (string_template, other_template) =
        ctx.downcast_ref::<(Strong<DependencyObject>, Strong<DependencyObject>)>()?;
    Some(if matches!(item, Value::Str(_)) {
        string_template.clone()
    } else {
        other_template.clone()
    })
}

static BY_TYPE_OVERRIDES: uno_element::DataTemplateSelectorOverrides =
    uno_element::DataTemplateSelectorOverrides {
        select_template_core: None,
        select_template_for_item_core: Some(by_type_select),
    };

static BY_TYPE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DATATEMPLATESELECTOR),
    base: Some(uno_element::DataTemplateSelector::class_vtable()),
    overrides: Some(&BY_TYPE_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `ContainerOnlyTemplateSelector(template)`: overrides only `SelectTemplateCore(item, container)`.
fn container_only_select(
    selector: &DependencyObject,
    _item: &Value,
    _container: Option<&DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    let ctx = uno_element::DataTemplateSelector::ctx(selector)?;
    ctx.downcast_ref::<Strong<DependencyObject>>().cloned()
}

static CONTAINER_ONLY_OVERRIDES: uno_element::DataTemplateSelectorOverrides =
    uno_element::DataTemplateSelectorOverrides {
        select_template_core: Some(container_only_select),
        select_template_for_item_core: None,
    };

static CONTAINER_ONLY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DATATEMPLATESELECTOR),
    base: Some(uno_element::DataTemplateSelector::class_vtable()),
    overrides: Some(&CONTAINER_ONLY_OVERRIDES),
    ..ClassVTable::EMPTY
};

#[test]
fn when_get_element_then_selected_template_is_used_and_element_is_recycled_into_it() {
    let text_template = static_text_template("");
    let border_template = border_template();
    let ctx: Rc<dyn Any> = Rc::new((text_template.clone(), border_template.clone()));
    let sut = uno_element::DataTemplateSelector::create_derived(
        TypeIndex(TYPE_DATATEMPLATESELECTOR),
        &BY_TYPE_VTABLE,
        Some(ctx),
    );
    let parent = uno_element::StackPanel::create();

    let text = ElementFactory::get_element(&sut, &str_value("a"), Some(&parent))
        .expect("no error")
        .expect("element");
    let border = ElementFactory::get_element(&sut, &Value::I32(1), Some(&parent))
        .expect("no error")
        .expect("element");
    assert_eq!(text.type_index(), TypeIndex(TYPE_TEXTBLOCK));
    assert_eq!(border.type_index(), TypeIndex(TYPE_BORDER));

    ElementFactory::recycle_element(&sut, &border, Some(&parent)).expect("recycled");
    let again = ElementFactory::get_element(&border_template, &Value::Null, Some(&parent))
        .expect("no error")
        .expect("element");
    assert!(
        again.ptr_eq(&border),
        "the element goes back to the template that produced it"
    );
}

#[test]
fn when_only_container_overload_is_implemented_then_get_element_uses_it() {
    let ctx: Rc<dyn Any> = Rc::new(static_text_template(""));
    let sut = uno_element::DataTemplateSelector::create_derived(
        TypeIndex(TYPE_DATATEMPLATESELECTOR),
        &CONTAINER_ONLY_VTABLE,
        Some(ctx),
    );
    let parent = uno_element::StackPanel::create();
    let element = ElementFactory::get_element(&sut, &str_value("a"), Some(&parent))
        .expect("no error")
        .expect("element");
    assert_eq!(element.type_index(), TypeIndex(TYPE_TEXTBLOCK));
}

// RecyclePoolTests rows.

#[test]
fn validate_elements_have_correct_keys() {
    const BUTTON_KEY: &str = "ButtonKey";
    const TEXT_BLOCK_KEY: &str = "TextBlockKey";
    const STACK_PANEL_KEY: &str = "StackPanelKey";
    let pool = RecyclePool::create();
    for _ in 0..3 {
        RecyclePool::put_element(&pool, &uno_element::Button::create(), BUTTON_KEY, None).expect("put");
        RecyclePool::put_element(&pool, &uno_element::TextBlock::create(), TEXT_BLOCK_KEY, None)
            .expect("put");
        RecyclePool::put_element(&pool, &uno_element::StackPanel::create(), STACK_PANEL_KEY, None)
            .expect("put");
    }
    for (key, type_index) in [
        (BUTTON_KEY, TYPE_BUTTON),
        (TEXT_BLOCK_KEY, TYPE_TEXTBLOCK),
        (STACK_PANEL_KEY, TYPE_STACKPANEL),
    ] {
        for _ in 0..3 {
            let element = RecyclePool::try_get_element(&pool, key, None)
                .expect("no error")
                .expect("pooled element");
            assert_eq!(element.type_index(), TypeIndex(type_index), "{key}");
        }
        assert!(RecyclePool::try_get_element(&pool, key, None).expect("no error").is_none());
    }
    // A null key is not expressible (`&str`); a non-panel owner is rejected (WinUI throws).
    let not_a_panel = uno_element::Button::create();
    assert_eq!(
        RecyclePool::put_element(&pool, &uno_element::Button::create(), BUTTON_KEY, Some(&not_a_panel)),
        Err(ElementFactoryError::OwnerNotPanel)
    );
    assert_eq!(
        RecyclePool::try_get_element(&pool, BUTTON_KEY, Some(&not_a_panel)).err(),
        Some(ElementFactoryError::OwnerNotPanel)
    );
}

#[test]
fn validate_ownership_with_stack_panel() {
    let pool = RecyclePool::create();
    let owner = uno_element::StackPanel::create();
    let child = uno_element::Button::create();
    let children = uno_element::Panel::children(&owner).expect("children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append");
    RecyclePool::put_element(&pool, &child, "Key", Some(&owner)).expect("put");
    let recycled = RecyclePool::try_get_element(&pool, "Key", Some(&owner))
        .expect("no error")
        .expect("pooled element");
    assert!(recycled.ptr_eq(&child));
    assert_eq!(
        UIElementCollection::index_of(&children, &Value::Object(child.clone())),
        0,
        "same owner: the element stays in its children"
    );
}

#[test]
fn recycle_pool_detaches_an_element_handed_to_another_owner() {
    let pool = RecyclePool::create();
    let first = uno_element::StackPanel::create();
    let second = uno_element::StackPanel::create();
    let child = uno_element::Button::create();
    let children = uno_element::Panel::children(&first).expect("children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append");
    RecyclePool::put_element(&pool, &child, "Key", Some(&first)).expect("put");
    let recycled = RecyclePool::try_get_element(&pool, "Key", Some(&second))
        .expect("no error")
        .expect("pooled element");
    assert!(recycled.ptr_eq(&child));
    assert_eq!(UIElementCollection::size(&children), 0, "removed from its old owner");
    assert!(child.parent().is_none());
}

// ItemTemplateTests rows.

extern "C" fn select_even_odd(
    _ctx: *mut std::ffi::c_void,
    _sender: &DependencyObject,
    args: &mut uno_props::RoutedEventArgs,
) {
    let args = payload(args);
    let Value::I32(value) = SelectTemplateEventArgs::data_context(&args) else {
        return;
    };
    SelectTemplateEventArgs::set_template_key(&args, if value % 2 == 0 { "even" } else { "odd" });
}

#[test]
fn validate_recycling() {
    let factory = RecyclingElementFactory::create();
    RecyclingElementFactory::set_recycle_pool(&factory, Some(&RecyclePool::create()));
    RecyclingElementFactory::set_template(&factory, "even", &static_text_template("even"));
    RecyclingElementFactory::set_template(&factory, "odd", &static_text_template("odd"));
    RecyclingElementFactory::add_select_template_key(&factory, select_even_odd, std::ptr::null_mut());
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(value_collection((0..10).map(Value::I32))))
        .expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    let get = |data: i32| {
        ElementFactory::get_element(&factory, &Value::I32(data), Some(&repeater))
            .expect("no error")
            .expect("element")
    };

    // Element0 is of type even, a new one should be created.
    let element0 = get(0);
    assert_eq!(text_of(&element0), "even");
    ElementFactory::recycle_element(&factory, &element0, Some(&repeater)).expect("recycled");

    // Element1 is of type odd, a new one should be created.
    let element1 = get(1);
    assert!(!element0.ptr_eq(&element1));
    assert_eq!(text_of(&element1), "odd");
    ElementFactory::recycle_element(&factory, &element1, Some(&repeater)).expect("recycled");

    // Element0 should be recycled for element2, element1 for element3.
    let element2 = get(2);
    assert_eq!(text_of(&element2), "even");
    assert!(element0.ptr_eq(&element2));
    let element3 = get(3);
    assert_eq!(text_of(&element3), "odd");
    assert!(element1.ptr_eq(&element3));
}

#[test]
fn validate_reycling_element_factory_with_no_template() {
    let factory = RecyclingElementFactory::create();
    RecyclingElementFactory::set_recycle_pool(&factory, Some(&RecyclePool::create()));
    assert_eq!(
        ElementFactory::get_element(&factory, &Value::I32(0), None).err(),
        Some(ElementFactoryError::NoTemplates)
    );
}

#[test]
fn recycling_element_factory_rejects_an_unknown_or_missing_template_key() {
    extern "C" fn select_missing(
        _ctx: *mut std::ffi::c_void,
        _sender: &DependencyObject,
        args: &mut uno_props::RoutedEventArgs,
    ) {
        SelectTemplateEventArgs::set_template_key(&payload(args), "missing");
    }
    let factory = RecyclingElementFactory::create();
    RecyclingElementFactory::set_recycle_pool(&factory, Some(&RecyclePool::create()));
    RecyclingElementFactory::set_template(&factory, "even", &static_text_template("even"));
    RecyclingElementFactory::set_template(&factory, "odd", &static_text_template("odd"));
    // No handler sets a key.
    assert_eq!(
        ElementFactory::get_element(&factory, &Value::I32(0), None).err(),
        Some(ElementFactoryError::EmptyTemplateKey)
    );
    RecyclingElementFactory::add_select_template_key(&factory, select_missing, std::ptr::null_mut());
    assert_eq!(
        ElementFactory::get_element(&factory, &Value::I32(0), None).err(),
        Some(ElementFactoryError::UnknownTemplateKey("missing".to_owned()))
    );
}

#[test]
fn data_template_selector_item_template_recycles_into_the_selected_templates() {
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    let text_template = bound_text_template();
    let border_template = border_template();
    let ctx: Rc<dyn Any> = Rc::new((text_template.clone(), border_template.clone()));
    let selector = uno_element::DataTemplateSelector::create_derived(
        TypeIndex(TYPE_DATATEMPLATESELECTOR),
        &BY_TYPE_VTABLE,
        Some(ctx),
    );
    let source = value_collection([str_value("a"), Value::I32(1), str_value("b")]);
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_item_template(&repeater, Some(&selector)).expect("ItemTemplate");
    ItemsRepeater::set_items_source(&repeater, Value::Object(source.clone())).expect("ItemsSource");
    ItemsRepeater::set_layout(&repeater, Some(&window_layout(0, 10))).expect("Layout");
    root.set_content(&repeater);
    root.layout().expect("layout");

    let types: Vec<TypeIndex> = (0..3)
        .map(|index| ItemsRepeater::try_get_element(&repeater, index).expect("realised").type_index())
        .collect();
    assert_eq!(
        types,
        vec![TypeIndex(TYPE_TEXTBLOCK), TypeIndex(TYPE_BORDER), TypeIndex(TYPE_TEXTBLOCK)]
    );
    let border = ItemsRepeater::try_get_element(&repeater, 1).expect("realised");
    ItemCollection::clear(&source);
    root.layout().expect("layout");
    let text_pool = RecyclePool::get_pool_instance(&text_template).expect("text pool");
    let border_pool = RecyclePool::get_pool_instance(&border_template).expect("border pool");
    let from_border_pool = RecyclePool::try_get_element(&border_pool, "", Some(&repeater))
        .expect("no error")
        .expect("pooled");
    assert!(from_border_pool.ptr_eq(&border), "recycled into the template that made it");
    for _ in 0..2 {
        let text = RecyclePool::try_get_element(&text_pool, "", Some(&repeater))
            .expect("no error")
            .expect("pooled");
        assert_eq!(text.type_index(), TypeIndex(TYPE_TEXTBLOCK));
    }
}

// ViewManagerTests rows (MockElementFactory).

enum MockBehavior {
    /// `MockElementFactory.CreateElementFactory(mapping)`: the n-th call returns `mapping[n]`.
    Mapping(Vec<Strong<DependencyObject>>),
    /// `DataAsElementElementFactory`: the item is the element.
    DataAsElement,
    /// `ElementFromElementElementFactory` / `GetElementFunc = new Button { Content = data }`.
    ButtonWithContent,
}

struct MockFactoryState {
    behavior: MockBehavior,
    get_calls: Vec<(Value, Option<Strong<DependencyObject>>)>,
    /// `(element, parent, element.DataContext at recycle time)`.
    recycle_calls: Vec<(Strong<DependencyObject>, Option<Strong<DependencyObject>>, Value)>,
}

fn mock_state(factory: &DependencyObject) -> Rc<RefCell<MockFactoryState>> {
    match ElementFactory::ctx(factory).expect("mock state").downcast() {
        Ok(state) => state,
        Err(_) => panic!("MockFactoryState context"),
    }
}

fn mock_get_element(
    factory: &DependencyObject,
    data: &Value,
    parent: Option<&Strong<DependencyObject>>,
) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
    let state = mock_state(factory);
    let mut state = state.borrow_mut();
    state.get_calls.push((data.clone(), parent.cloned()));
    let call = state.get_calls.len() - 1;
    Ok(Some(match &state.behavior {
        MockBehavior::Mapping(mapping) => mapping[call].clone(),
        MockBehavior::DataAsElement => match data {
            Value::Object(element) => element.clone(),
            other => panic!("data is an element, got {other:?}"),
        },
        MockBehavior::ButtonWithContent => {
            let button = uno_element::Button::create();
            let _ = button.set_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT), data.clone());
            button
        }
    }))
}

fn mock_recycle_element(
    factory: &DependencyObject,
    element: &Strong<DependencyObject>,
    parent: Option<&Strong<DependencyObject>>,
) -> Result<(), ElementFactoryError> {
    let data_context = element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT));
    mock_state(factory)
        .borrow_mut()
        .recycle_calls
        .push((element.clone(), parent.cloned(), data_context));
    Ok(())
}

static MOCK_FACTORY_OVERRIDES: ElementFactoryOverrides = ElementFactoryOverrides {
    get_element_core: Some(mock_get_element),
    recycle_element_core: Some(mock_recycle_element),
};

static MOCK_FACTORY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ELEMENTFACTORY),
    base: Some(ElementFactory::class_vtable()),
    overrides: Some(&MOCK_FACTORY_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn mock_factory(behavior: MockBehavior) -> Strong<DependencyObject> {
    let ctx: Rc<dyn Any> = Rc::new(RefCell::new(MockFactoryState {
        behavior,
        get_calls: Vec::new(),
        recycle_calls: Vec::new(),
    }));
    ElementFactory::create_derived(TypeIndex(TYPE_ELEMENTFACTORY), &MOCK_FACTORY_VTABLE, Some(ctx))
}

#[test]
fn can_query_element_factory() {
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    let data = value_collection(std::iter::empty());
    let content_control = uno_element::ContentControl::create();
    let factory = mock_factory(MockBehavior::Mapping(vec![content_control.clone()]));
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(data.clone())).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&stack_layout(StackState::default()))).expect("Layout");
    root.set_content(&repeater);
    root.layout().expect("layout");
    {
        let state = mock_state(&factory);
        let state = state.borrow();
        assert!(state.get_calls.is_empty());
        assert!(state.recycle_calls.is_empty());
    }

    ItemCollection::append(&data, str_value("Item #1"));
    root.layout().expect("layout");
    let children = ItemsRepeater::children(&repeater).expect("children");
    let Ok(Value::Object(item1)) = UIElementCollection::get_at(&children, 0) else {
        panic!("child 0");
    };
    {
        let state = mock_state(&factory);
        let mut state = state.borrow_mut();
        assert_eq!(state.get_calls.len(), 1);
        let (data, parent) = state.get_calls.remove(0);
        assert_eq!(data, str_value("Item #1"));
        assert!(parent.expect("parent").ptr_eq(&repeater));
        assert!(state.recycle_calls.is_empty());
    }
    assert!(ItemsRepeater::try_get_element(&repeater, 0).expect("realised").ptr_eq(&item1));
    assert!(item1.ptr_eq(&content_control));

    ItemCollection::remove_at(&data, 0).expect("remove");
    root.layout().expect("layout");
    let state = mock_state(&factory);
    let state = state.borrow();
    assert!(state.get_calls.is_empty());
    assert_eq!(state.recycle_calls.len(), 1);
    assert!(state.recycle_calls[0].0.ptr_eq(&item1));
    assert!(state.recycle_calls[0].1.as_ref().expect("parent").ptr_eq(&repeater));
}

/// `new Button { Content = "Element1_Content", DataContext = "Element1_DataContext" }`.
fn button_with_data_context() -> Strong<DependencyObject> {
    let button = uno_element::Button::create();
    let _ = button.set_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT), str_value("Element1_Content"));
    let _ = button.set_value(
        PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
        str_value("Element1_DataContext"),
    );
    button
}

/// A repeater over `items` with `factory` as its `ItemTemplate`. Upstream leaves `Layout`
/// null (the default `StackLayout`, 07-31); the test stack layout stands in for it.
fn factory_repeater(
    root: &support::TestRoot,
    items: Vec<Value>,
    factory: &Strong<DependencyObject>,
) -> Strong<DependencyObject> {
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(ItemsSourceView::from_values(items)))
        .expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(factory)).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&stack_layout(StackState::default()))).expect("Layout");
    root.set_content(&repeater);
    root.layout().expect("layout");
    repeater
}

#[test]
fn validate_data_context_does_not_get_overwritten() {
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    let data = button_with_data_context();
    let factory = mock_factory(MockBehavior::DataAsElement);
    let repeater = factory_repeater(&root, vec![Value::Object(data.clone())], &factory);
    let first = ItemsRepeater::try_get_element(&repeater, 0).expect("realised");
    assert!(first.ptr_eq(&data));
    assert_eq!(data_context(&first), str_value("Element1_DataContext"));
}

#[test]
fn validate_data_context_gets_propagated() {
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    let data = button_with_data_context();
    let factory = mock_factory(MockBehavior::ButtonWithContent);
    let repeater = factory_repeater(&root, vec![Value::Object(data.clone())], &factory);
    let first = ItemsRepeater::try_get_element(&repeater, 0).expect("realised");
    assert_eq!(content_of(&first), Value::Object(data.clone()));
    assert_eq!(
        data_context(&first),
        str_value("Element1_DataContext"),
        "the item's DataContext propagates to the element"
    );
}

#[test]
fn validate_element_clearing_clears_data_context() {
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    let factory = mock_factory(MockBehavior::ButtonWithContent);
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(value_collection((0..100).map(Value::I32))))
        .expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    // StackLayout clears through its ElementManager on the reset; the windowed test layout
    // does the same.
    ItemsRepeater::set_layout(&repeater, Some(&window_layout(0, 15))).expect("Layout");
    root.set_content(&repeater);
    root.layout().expect("layout");
    let realised = ItemsRepeater::try_get_element(&repeater, 3).expect("realised");
    assert_eq!(data_context(&realised), Value::I32(3), "the item is the element's DataContext");

    ItemsRepeater::set_items_source(&repeater, Value::Null).expect("ItemsSource");
    let state = mock_state(&factory);
    let state = state.borrow();
    assert!(!state.recycle_calls.is_empty(), "ItemsRepeater should have cleared some elements");
    for (_, _, data_context) in &state.recycle_calls {
        assert_eq!(*data_context, Value::Null, "DataContext cleared before RecycleElement");
    }
}

thread_local! {
    /// What the caching layout saw: `[e0 != e1, get(1) again == e1, e10 distinct, get(0) after
    /// recycling e1 == e0]`.
    static CACHING_CHECKS: RefCell<Option<(i32, [bool; 4])>> = const { RefCell::new(None) };
}

fn caching_measure(
    _layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    _available: SizeF,
) -> SizeF {
    let get = |index| VirtualizingLayoutContext::get_or_create_element_at(context, index).expect("element");
    let element0 = get(0);
    let element1 = get(1);
    let element1_again = get(1);
    let element10 = get(10);
    VirtualizingLayoutContext::recycle_element(context, &element1);
    let element0_new = get(0);
    VirtualizingLayoutContext::recycle_element(context, &element10);
    VirtualizingLayoutContext::recycle_element(context, &element0);
    let checks = [
        !element0.ptr_eq(&element1),
        element1.ptr_eq(&element1_again),
        !element10.ptr_eq(&element0) && !element10.ptr_eq(&element1),
        element0.ptr_eq(&element0_new),
    ];
    CACHING_CHECKS.with(|slot| {
        *slot.borrow_mut() = Some((VirtualizingLayoutContext::item_count(context), checks));
    });
    SizeF {
        width: 10.0,
        height: 10.0,
    }
}

static CACHING_OVERRIDES: VirtualizingLayoutOverrides = VirtualizingLayoutOverrides {
    measure_override: Some(caching_measure),
    ..VirtualizingLayoutOverrides::NONE
};

static CACHING_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VIRTUALIZINGLAYOUT),
    base: Some(VirtualizingLayout::class_vtable()),
    overrides: Some(&CACHING_OVERRIDES),
    ..ClassVTable::EMPTY
};

#[test]
fn validate_get_element_at_caching_for_layout() {
    // Upstream hosts the repeater in a ScrollViewer (SetupRepeater) with a RecyclingElementFactory
    // of bound Buttons; the layout's GetOrCreateElementAt caching does not depend on the host.
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    CACHING_CHECKS.with(|slot| *slot.borrow_mut() = None);
    let factory = RecyclingElementFactory::create();
    RecyclingElementFactory::set_recycle_pool(&factory, Some(&RecyclePool::create()));
    RecyclingElementFactory::set_template(&factory, "Item", &bound_button_template());
    let repeater = ItemsRepeater::create();
    let source = InspectingDataSource::create(&Value::Object(value_collection((0..15).map(Value::I32))))
        .expect("data source");
    ItemsRepeater::set_items_source(&repeater, Value::Object(source)).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    let layout = VirtualizingLayout::create_derived(TypeIndex(TYPE_VIRTUALIZINGLAYOUT), &CACHING_VTABLE, None);
    ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout");
    root.set_content(&repeater);
    root.layout().expect("layout");

    let (item_count, checks) = CACHING_CHECKS
        .with(|slot| slot.borrow_mut().take())
        .expect("layout ran");
    assert_eq!(item_count, 15);
    assert_eq!(checks, [true; 4]);
}

// LayoutTests row.

#[test]
fn validate_non_virtual_layout_with_items_repeater() {
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_layout(
        &repeater,
        Some(&non_virtual_stack_layout(NonVirtualStackState {
            item_size: 100.0,
            ..NonVirtualStackState::default()
        })),
    )
    .expect("Layout");
    ItemsRepeater::set_items_source(&repeater, Value::Object(value_collection((0..10).map(Value::I32))))
        .expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&bound_button_template())).expect("ItemTemplate");
    root.set_content(&repeater);
    root.layout().expect("layout");

    let view = ItemsRepeater::items_source_view(&repeater).expect("view");
    let mut expected_y_offset = 0.0;
    for index in 0..ItemsSourceView::count(&view) {
        let child = ItemsRepeater::try_get_element(&repeater, index).expect("realised");
        assert_eq!(child.type_index(), TypeIndex(TYPE_BUTTON));
        assert_eq!(UIElement::layout_slot(&child).expect("arranged").y, expected_y_offset);
        assert_eq!(content_of(&child), Value::I32(index));
        expected_y_offset += 100.0;
    }
}
