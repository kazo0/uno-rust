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
    ItemsRepeater, ItemsSourceView, Layout, LayoutContext, NonVirtualizingLayout,
    NonVirtualizingLayoutContext, NonVirtualizingLayoutOverrides, VirtualizingLayout,
    VirtualizingLayoutContext, VirtualizingLayoutOverrides,
};
use uno_element::{Border, UIElement, UIElementCollection};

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
    assert_eq!(state.measure_count, 1);
    assert_eq!(state.arrange_count, 1);
    assert_eq!(state.seen_item_counts, vec![5]);
    assert_eq!(
        state.seen_visible_rects,
        vec![RectF {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 300.0,
        }]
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
    assert_eq!(stack_state(&layout).borrow().measure_count, 2);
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
    assert_eq!(state.measure_count, 2, "the deferred invalidation re-measured");
    assert_eq!(state.arrange_count, 2);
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

    // A pin keeps the element from the auto-recycle sweep, so it stays held by the layout.
    assert!(ItemsRepeater::try_get_element(&repeater, 4).is_some());
    assert_eq!(children_len(&repeater), 2, "element 0 plus the pinned element");

    // An explicit RecycleElement on a pinned element moves it to the pinned pool: still a
    // child, no longer held by the layout, arranged off-screen at size 0.
    stack_state(&layout).borrow_mut().recycle_index = Some(4);
    UIElement::invalidate_measure(&repeater);
    root.layout().expect("pinned-pool layout");
    assert!(ItemsRepeater::try_get_element(&repeater, 4).is_none());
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
    ];
    for (name, expected) in cases {
        let object = uno_element::activate(name).unwrap_or_else(|_| panic!("{name} activates"));
        assert_eq!(object.type_index(), TypeIndex(expected), "{name}");
    }
    let vtables = uno_element::repeater::vtables();
    assert_eq!(vtables.len(), 8);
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
    assert_eq!(stack_state(&layout).borrow().measure_count, 1);

    Layout::invalidate_measure(&layout);
    root.layout().expect("re-layout after layout invalidation");
    assert_eq!(stack_state(&layout).borrow().measure_count, 2);
}
