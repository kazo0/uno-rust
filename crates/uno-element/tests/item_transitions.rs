//! Item transitions (LAYT-04, D-08a): the `ItemCollectionTransition` family, the
//! `ItemCollectionTransitionProvider` batching/rendering lifecycle and the repeater's
//! `TransitionManager` wiring (winui@14364e6c src/controls/dev/Repeater/TransitionManager.cpp,
//! ItemCollectionTransitionProvider.cpp, ItemsRepeater.cpp, ViewManager.cpp), plus the ported
//! rows of uno@2644c82a6f Given_ItemCollectionTransitionProvider.cs.

mod support;

use std::any::Any;
use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH,
    TYPE_ITEMCOLLECTIONTRANSITIONPROVIDER, TYPE_LINEDFLOWLAYOUTITEMCOLLECTIONTRANSITIONPROVIDER,
};
use uno_props::events::RoutedEventArgs;
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{RectF, SizeF};

use uno_element::repeater::{
    ElementOwner, ItemCollectionTransition, ItemCollectionTransitionCompletedEventArgs,
    ItemCollectionTransitionProgress, ItemCollectionTransitionProvider,
    ItemCollectionTransitionProviderOverrides, ItemsRepeater, Layout,
    LinedFlowLayout, LinedFlowLayoutItemCollectionTransitionProvider, StackLayout,
    TRANSITION_OPERATION_ADD, TRANSITION_OPERATION_MOVE, TRANSITION_OPERATION_REMOVE,
    TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD, TRANSITION_TRIGGER_COLLECTION_CHANGE_REMOVE,
    TRANSITION_TRIGGER_COLLECTION_CHANGE_RESET, TRANSITION_TRIGGER_LAYOUT_TRANSITION,
};
use uno_element::{Border, ItemCollection, UIElement, UIElementCollection, composition_target};

const MS: u64 = 1_000_000;

// --- test provider ---------------------------------------------------------------------------

#[derive(Clone)]
struct StartedTransition {
    transition: Strong<DependencyObject>,
    operation: i64,
    triggers: i64,
    old_bounds: RectF,
    new_bounds: RectF,
    element: Strong<DependencyObject>,
}

#[derive(Default)]
struct ProviderState {
    should_animate: bool,
    /// When set, only transitions of this operation are animated (`ShouldAnimateFunc`).
    animate_operation: Option<i64>,
    auto_complete: bool,
    /// Upstream row mode: assert the progress invariants inside `StartTransitions`.
    check_progress: bool,
    start_calls: u32,
    started: Vec<StartedTransition>,
    has_started_before: bool,
    has_started_after: bool,
    progress_same: bool,
    progress_element_matches: bool,
    progress_transition_matches: bool,
    captured: Option<Strong<DependencyObject>>,
}

fn provider_state(provider: &DependencyObject) -> Rc<RefCell<ProviderState>> {
    let ctx = ItemCollectionTransitionProvider::ctx(provider).expect("test provider carries state");
    match ctx.downcast::<RefCell<ProviderState>>() {
        Ok(state) => state,
        Err(_) => panic!("ProviderState context"),
    }
}

fn test_should_animate_core(
    provider: &DependencyObject,
    transition: &Strong<DependencyObject>,
) -> bool {
    let state = provider_state(provider);
    let state = state.borrow();
    state.should_animate
        && state
            .animate_operation
            .is_none_or(|operation| ItemCollectionTransition::operation(transition) == operation)
}

fn test_start_transitions(provider: &DependencyObject, transitions: &[Strong<DependencyObject>]) {
    let state = provider_state(provider);
    let (auto_complete, check_progress) = {
        let mut state = state.borrow_mut();
        state.start_calls += 1;
        (state.auto_complete, state.check_progress)
    };
    for transition in transitions {
        let element = ItemCollectionTransition::element(transition).expect("transition element");
        let record = StartedTransition {
            transition: transition.clone(),
            operation: ItemCollectionTransition::operation(transition),
            triggers: ItemCollectionTransition::triggers(transition),
            old_bounds: ItemCollectionTransition::old_bounds(transition),
            new_bounds: ItemCollectionTransition::new_bounds(transition),
            element,
        };
        state.borrow_mut().started.push(record);
        if check_progress {
            let has_started_before = ItemCollectionTransition::has_started(transition);
            let progress = ItemCollectionTransition::start(transition);
            let has_started_after = ItemCollectionTransition::has_started(transition);
            let progress_again = ItemCollectionTransition::start(transition);
            let progress_same = progress.ptr_eq(&progress_again);
            let progress_element = ItemCollectionTransitionProgress::element(&progress);
            let progress_transition = ItemCollectionTransitionProgress::transition(&progress);
            let element = ItemCollectionTransition::element(transition);
            {
                let mut state = state.borrow_mut();
                state.has_started_before = has_started_before;
                state.has_started_after = has_started_after;
                state.progress_same = progress_same;
                state.progress_element_matches = progress_element
                    .is_some_and(|progress_element| element.as_ref().is_some_and(|element| progress_element.ptr_eq(element)));
                state.progress_transition_matches =
                    progress_transition.is_some_and(|progress_transition| progress_transition.ptr_eq(transition));
                state.captured = Some(transition.clone());
            }
            ItemCollectionTransitionProgress::complete(&progress);
        } else if auto_complete {
            let progress = ItemCollectionTransition::start(transition);
            ItemCollectionTransitionProgress::complete(&progress);
        } else {
            let _ = ItemCollectionTransition::start(transition);
        }
    }
}

static TEST_PROVIDER_OVERRIDES: ItemCollectionTransitionProviderOverrides =
    ItemCollectionTransitionProviderOverrides {
        should_animate_core: Some(test_should_animate_core),
        start_transitions: Some(test_start_transitions),
    };

static TEST_PROVIDER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMCOLLECTIONTRANSITIONPROVIDER),
    base: Some(ItemCollectionTransitionProvider::class_vtable()),
    create: Some(create_test_provider),
    overrides: Some(&TEST_PROVIDER_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_test_provider(type_index: TypeIndex) -> Strong<DependencyObject> {
    let ctx: Rc<dyn Any> = Rc::new(RefCell::new(ProviderState::default()));
    ItemCollectionTransitionProvider::create_derived(type_index, &TEST_PROVIDER_VTABLE, Some(ctx))
}

fn test_provider(state: ProviderState) -> Strong<DependencyObject> {
    let ctx: Rc<dyn Any> = Rc::new(RefCell::new(state));
    ItemCollectionTransitionProvider::create_derived(
        TypeIndex(TYPE_ITEMCOLLECTIONTRANSITIONPROVIDER),
        &TEST_PROVIDER_VTABLE,
        Some(ctx),
    )
}

// --- TransitionCompleted log -----------------------------------------------------------------

/// A completed transition and its element.
type CompletedEntry = (Strong<DependencyObject>, Option<Strong<DependencyObject>>);

thread_local! {
    static COMPLETED: RefCell<Vec<CompletedEntry>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn on_completed(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(args) = args.payload::<Strong<DependencyObject>>() else {
        return;
    };
    let transition =
        ItemCollectionTransitionCompletedEventArgs::transition(args).expect("completed transition");
    let element = ItemCollectionTransitionCompletedEventArgs::element(args);
    COMPLETED.with(|log| log.borrow_mut().push((transition, element)));
}

fn completed() -> Vec<CompletedEntry> {
    COMPLETED.with(|log| log.borrow().clone())
}

// --- repeater helpers ------------------------------------------------------------------------

fn border(height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    border
}

fn sized_border(width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    border
}

fn collection_of(count: usize) -> (Strong<DependencyObject>, Vec<Strong<DependencyObject>>) {
    let collection = ItemCollection::create();
    let items: Vec<_> = (0..count).map(|_| border(20.0)).collect();
    for item in &items {
        ItemCollection::append(&collection, Value::Object(item.clone()));
    }
    (collection, items)
}

fn children_len(repeater: &Strong<DependencyObject>) -> u32 {
    let children = ItemsRepeater::children(repeater).expect("children collection");
    UIElementCollection::size(&children)
}

fn pump_frame(root: &support::TestRoot, now_ns: u64) {
    composition_target::prepare_frame(&root.content_root(), now_ns).expect("frame");
}

fn repeater_with_provider(
    collection: &Strong<DependencyObject>,
    provider: &Strong<DependencyObject>,
) -> (support::TestRoot, Strong<DependencyObject>) {
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    let layout = StackLayout::create();
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection.clone()))
        .expect("ItemsSource");
    ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout");
    root.set_content(&repeater);
    root.layout().expect("layout");
    // Install the provider after the initial layout so the baseline has no pending transitions
    // (a layout change queues LayoutTransition Add transitions for the elements it realises).
    ItemsRepeater::set_item_transition_provider(&repeater, Some(provider)).expect("provider");
    (root, repeater)
}

// --- Task 1: tracer and lifecycle ------------------------------------------------------------

#[test]
fn inserting_an_item_queues_add_transition_and_completes_on_rendering() {
    COMPLETED.with(|log| log.borrow_mut().clear());
    let (collection, _items) = collection_of(3);
    let provider = test_provider(ProviderState {
        should_animate: true,
        auto_complete: true,
        ..ProviderState::default()
    });
    let token = ItemCollectionTransitionProvider::add_transition_completed(
        &provider,
        on_completed,
        std::ptr::null_mut(),
        None,
    );
    let (root, repeater) = repeater_with_provider(&collection, &provider);

    // The initial realization has no recorded transition context.
    assert_eq!(provider_state(&provider).borrow().started.len(), 0);
    assert_eq!(completed().len(), 0);

    let new_border = border(20.0);
    ItemCollection::append(&collection, Value::Object(new_border.clone()));
    root.layout().expect("relayout");

    assert!(
        composition_target::has_rendering_handlers(),
        "the queued transition subscribed to Rendering"
    );
    assert_eq!(
        UIElement::layout_slot(&new_border),
        Some(RectF {
            x: 0.0,
            y: 60.0,
            width: 400.0,
            height: 20.0,
        }),
        "the new element is arranged at its slot"
    );
    assert_eq!(completed().len(), 0, "completion waits for the Rendering frame");

    pump_frame(&root, 16 * MS);

    {
        let state_rc = provider_state(&provider);
        let state = state_rc.borrow();
        assert_eq!(state.started.len(), 1, "one Add transition started");
        let started = &state.started[0];
        assert_eq!(started.operation, TRANSITION_OPERATION_ADD);
        assert_eq!(started.triggers, TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD);
        assert!(started.element.ptr_eq(&new_border));
        assert_eq!(started.old_bounds, RectF::default());
        assert_eq!(started.new_bounds, RectF::default());
    }
    let done = completed();
    assert_eq!(done.len(), 1, "TransitionCompleted fired once");
    assert!(done[0].1.as_ref().is_some_and(|element| element.ptr_eq(&new_border)));
    assert_eq!(children_len(&repeater), 4);
    ItemCollectionTransitionProvider::remove_transition_completed(&provider, token);
}

#[test]
fn moving_an_element_queues_move_transition_with_old_and_new_bounds() {
    COMPLETED.with(|log| log.borrow_mut().clear());
    let (collection, items) = collection_of(3);
    let provider = test_provider(ProviderState {
        should_animate: true,
        auto_complete: true,
        ..ProviderState::default()
    });
    let (root, _repeater) = repeater_with_provider(&collection, &provider);

    let inserted = border(20.0);
    ItemCollection::insert_at(&collection, 0, Value::Object(inserted.clone())).expect("insert");
    root.layout().expect("relayout");
    pump_frame(&root, 16 * MS);

    let started = provider_state(&provider).borrow().started.clone();
    let add = started
        .iter()
        .find(|transition| transition.operation == TRANSITION_OPERATION_ADD)
        .expect("Add transition for the inserted item");
    assert!(add.element.ptr_eq(&inserted));

    let moved = started
        .iter()
        .find(|transition| {
            transition.operation == TRANSITION_OPERATION_MOVE
                && transition.element.ptr_eq(&items[0])
        })
        .expect("Move transition for the shifted item");
    assert_eq!(
        moved.old_bounds,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 20.0,
        }
    );
    assert_eq!(
        moved.new_bounds,
        RectF {
            x: 0.0,
            y: 20.0,
            width: 400.0,
            height: 20.0,
        }
    );
    assert_eq!(moved.triggers, TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD);
}

#[test]
fn removing_an_item_keeps_element_until_remove_transition_completes() {
    COMPLETED.with(|log| log.borrow_mut().clear());
    let (collection, items) = collection_of(4);
    let provider = test_provider(ProviderState {
        should_animate: true,
        auto_complete: false,
        ..ProviderState::default()
    });
    let token = ItemCollectionTransitionProvider::add_transition_completed(
        &provider,
        on_completed,
        std::ptr::null_mut(),
        None,
    );
    let (root, repeater) = repeater_with_provider(&collection, &provider);
    assert_eq!(children_len(&repeater), 4);

    ItemCollection::remove_at(&collection, 1).expect("remove");
    assert_eq!(
        children_len(&repeater),
        4,
        "the removed element stays a child while it animates out"
    );
    assert_eq!(
        ItemsRepeater::virtualization_info(&repeater, &items[1])
            .expect("virtualization info")
            .owner(),
        ElementOwner::Animator
    );
    root.layout().expect("relayout");
    assert_eq!(children_len(&repeater), 4);

    pump_frame(&root, 16 * MS);
    let started = provider_state(&provider).borrow().started.clone();
    let remove = started
        .iter()
        .find(|transition| transition.operation == TRANSITION_OPERATION_REMOVE)
        .expect("Remove transition");
    assert!(remove.element.ptr_eq(&items[1]));
    assert_eq!(remove.triggers, TRANSITION_TRIGGER_COLLECTION_CHANGE_REMOVE);
    assert_eq!(completed().len(), 0, "nothing completed yet");
    assert_eq!(
        children_len(&repeater),
        4,
        "the element stays realised until its Remove transition completes"
    );

    let progress = ItemCollectionTransition::start(&remove.transition);
    ItemCollectionTransitionProgress::complete(&progress);

    let done = completed();
    assert!(done.iter().any(|(transition, _)| transition.ptr_eq(&remove.transition)));
    assert_eq!(children_len(&repeater), 3, "completing the transition returns the element");
    assert!(items[1].parent().is_none(), "the element left the repeater's children");
    ItemCollectionTransitionProvider::remove_transition_completed(&provider, token);
}

#[test]
fn provider_never_completing_is_released_after_unload() {
    COMPLETED.with(|log| log.borrow_mut().clear());
    let (collection, items) = collection_of(3);
    let provider = test_provider(ProviderState {
        should_animate: true,
        auto_complete: false,
        ..ProviderState::default()
    });
    let (root, repeater) = repeater_with_provider(&collection, &provider);

    ItemCollection::remove_at(&collection, 1).expect("remove");
    root.layout().expect("relayout");
    pump_frame(&root, 16 * MS);
    let started = provider_state(&provider).borrow().started.clone();
    let remove = started
        .iter()
        .find(|transition| transition.operation == TRANSITION_OPERATION_REMOVE)
        .expect("Remove transition")
        .transition
        .clone();
    let weak_element = items[1].downgrade();
    let weak_transition = remove.downgrade();

    // Unload: nothing holds the repeater or its provider, so the batch and the element it
    // retained must be released (T-07-52).
    drop(started);
    drop(remove);
    drop(items);
    drop(collection);
    drop(provider);
    drop(repeater);
    drop(root);

    assert!(weak_element.upgrade().is_none(), "the retained element is released");
    assert!(weak_transition.upgrade().is_none(), "the pending transition is released");
    assert!(
        !composition_target::has_rendering_handlers(),
        "the provider's Rendering subscription is removed"
    );
}

// --- Task 2: LinedFlowLayout provider ---------------------------------------------------------

#[test]
fn lined_flow_layout_installs_its_default_transition_provider() {
    COMPLETED.with(|log| log.borrow_mut().clear());
    let root = support::TestRoot::new(
        SizeF {
            width: 600.0,
            height: 300.0,
        },
        1.0,
    );
    let collection = ItemCollection::create();
    let item0 = sized_border(100.0, 100.0);
    let item1 = sized_border(100.0, 100.0);
    ItemCollection::append(&collection, Value::Object(item0.clone()));
    ItemCollection::append(&collection, Value::Object(item1.clone()));
    let layout = LinedFlowLayout::create();
    LinedFlowLayout::set_line_height(&layout, 100.0).expect("LineHeight");
    assert_eq!(
        Layout::create_default_item_transition_provider(&layout)
            .expect("CreateDefaultItemTransitionProvider returns the provider")
            .type_index(),
        TypeIndex(TYPE_LINEDFLOWLAYOUTITEMCOLLECTIONTRANSITIONPROVIDER)
    );
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection.clone()))
        .expect("ItemsSource");
    ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout");
    root.set_content(&repeater);
    root.layout().expect("layout");
    // Flush the LayoutTransition Add transitions of the initial realization.
    pump_frame(&root, 16 * MS);

    let new_item = sized_border(100.0, 100.0);
    ItemCollection::append(&collection, Value::Object(new_item.clone()));
    root.layout().expect("relayout");
    assert_eq!(
        UIElement::layout_slot(&new_item),
        Some(RectF {
            x: 200.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        }),
        "the final layout is the untransformed line position (D-24 option B)"
    );
    pump_frame(&root, 32 * MS);

    // The installed default provider animates a removal out: the element stays realised as the
    // animator's until the next Rendering frame, when the provider completes the transition.
    ItemCollection::remove_at(&collection, 1).expect("remove");
    assert_eq!(
        ItemsRepeater::virtualization_info(&repeater, &item1)
            .expect("virtualization info")
            .owner(),
        ElementOwner::Animator,
        "a default provider was installed for the repeater"
    );
    root.layout().expect("relayout");
    pump_frame(&root, 48 * MS);
    assert!(
        item1.parent().is_none(),
        "the LinedFlowLayout provider completed the Remove transition on the Rendering frame"
    );
    assert_eq!(
        UIElement::layout_slot(&new_item),
        Some(RectF {
            x: 100.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        }),
        "the surviving item reflows to its new line position"
    );

    // An explicit provider is not replaced by the layout's default.
    let explicit = test_provider(ProviderState {
        should_animate: true,
        auto_complete: true,
        ..ProviderState::default()
    });
    let repeater2 = ItemsRepeater::create();
    ItemsRepeater::set_item_transition_provider(&repeater2, Some(&explicit)).expect("provider");
    let layout2 = LinedFlowLayout::create();
    LinedFlowLayout::set_line_height(&layout2, 100.0).expect("LineHeight");
    ItemsRepeater::set_layout(&repeater2, Some(&layout2)).expect("Layout");
    assert!(
        ItemsRepeater::item_transition_provider(&repeater2)
            .is_some_and(|installed| installed.ptr_eq(&explicit)),
        "an explicit ItemTransitionProvider is kept across a layout change"
    );
}

#[test]
fn lined_flow_layout_provider_partitions_add_remove_move_and_completes_immediately() {
    COMPLETED.with(|log| log.borrow_mut().clear());
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let provider = LinedFlowLayoutItemCollectionTransitionProvider::create();
    let token = ItemCollectionTransitionProvider::add_transition_completed(
        &provider,
        on_completed,
        std::ptr::null_mut(),
        None,
    );
    let move_element = Border::create();
    let remove_element = Border::create();
    let add_element = Border::create();
    let move_transition = ItemCollectionTransition::create_move(
        &provider,
        &move_element,
        TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
        },
        RectF {
            x: 0.0,
            y: 50.0,
            width: 100.0,
            height: 50.0,
        },
    );
    let remove_transition = ItemCollectionTransition::create(
        &provider,
        &remove_element,
        TRANSITION_OPERATION_REMOVE,
        TRANSITION_TRIGGER_COLLECTION_CHANGE_REMOVE,
    );
    let add_transition = ItemCollectionTransition::create(
        &provider,
        &add_element,
        TRANSITION_OPERATION_ADD,
        TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD,
    );
    assert!(ItemCollectionTransitionProvider::should_animate(&provider, &add_transition));

    // Queued Move, Remove, Add: StartTransitions starts them in Add, Remove, Move order.
    ItemCollectionTransitionProvider::queue_transition(&provider, &move_transition);
    ItemCollectionTransitionProvider::queue_transition(&provider, &remove_transition);
    ItemCollectionTransitionProvider::queue_transition(&provider, &add_transition);
    pump_frame(&root, 16 * MS);

    let done = completed();
    assert_eq!(done.len(), 3);
    let completed_element = |index: usize| done[index].1.clone();
    assert!(completed_element(0).is_some_and(|element| element.ptr_eq(&add_element)));
    assert!(completed_element(1).is_some_and(|element| element.ptr_eq(&remove_element)));
    assert!(completed_element(2).is_some_and(|element| element.ptr_eq(&move_element)));
    assert!(ItemCollectionTransition::has_started(&add_transition));
    assert!(ItemCollectionTransition::has_started(&remove_transition));
    assert!(ItemCollectionTransition::has_started(&move_transition));
    assert_eq!(ItemCollectionTransition::old_bounds(&move_transition).y, 0.0);
    assert_eq!(ItemCollectionTransition::new_bounds(&move_transition).y, 50.0);
    ItemCollectionTransitionProvider::remove_transition_completed(&provider, token);
}

#[test]
fn lined_flow_layout_provider_skips_reset_remove_with_adds_and_layout_move() {
    COMPLETED.with(|log| log.borrow_mut().clear());
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let provider = LinedFlowLayoutItemCollectionTransitionProvider::create();
    let token = ItemCollectionTransitionProvider::add_transition_completed(
        &provider,
        on_completed,
        std::ptr::null_mut(),
        None,
    );
    let add_element = Border::create();
    let reset_remove_element = Border::create();
    let layout_move_element = Border::create();
    let remove_element = Border::create();
    let add_transition = ItemCollectionTransition::create(
        &provider,
        &add_element,
        TRANSITION_OPERATION_ADD,
        TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD,
    );
    let reset_remove = ItemCollectionTransition::create(
        &provider,
        &reset_remove_element,
        TRANSITION_OPERATION_REMOVE,
        TRANSITION_TRIGGER_COLLECTION_CHANGE_RESET,
    );
    let layout_move = ItemCollectionTransition::create_move(
        &provider,
        &layout_move_element,
        TRANSITION_TRIGGER_LAYOUT_TRANSITION,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
        },
        RectF {
            x: 100.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
        },
    );
    let remove_transition = ItemCollectionTransition::create(
        &provider,
        &remove_element,
        TRANSITION_OPERATION_REMOVE,
        TRANSITION_TRIGGER_COLLECTION_CHANGE_REMOVE,
    );
    ItemCollectionTransitionProvider::queue_transition(&provider, &add_transition);
    ItemCollectionTransitionProvider::queue_transition(&provider, &reset_remove);
    ItemCollectionTransitionProvider::queue_transition(&provider, &layout_move);
    ItemCollectionTransitionProvider::queue_transition(&provider, &remove_transition);
    pump_frame(&root, 16 * MS);

    assert!(ItemCollectionTransition::has_started(&add_transition));
    assert!(ItemCollectionTransition::has_started(&remove_transition));
    assert!(
        !ItemCollectionTransition::has_started(&reset_remove),
        "a Reset Remove is skipped when the batch has Add transitions"
    );
    assert!(
        !ItemCollectionTransition::has_started(&layout_move),
        "a Move with LayoutTransition is skipped"
    );
    let done = completed();
    assert_eq!(done.len(), 4, "every queued transition receives TransitionCompleted");
    let completed_element = |index: usize| done[index].1.clone();
    // Started transitions complete in Add, Remove, Move partition order; skipped ones are
    // completed by the base provider in batch order afterwards.
    assert!(completed_element(0).is_some_and(|element| element.ptr_eq(&add_element)));
    assert!(completed_element(1).is_some_and(|element| element.ptr_eq(&remove_element)));
    assert!(completed_element(2).is_some_and(|element| element.ptr_eq(&reset_remove_element)));
    assert!(completed_element(3).is_some_and(|element| element.ptr_eq(&layout_move_element)));
    ItemCollectionTransitionProvider::remove_transition_completed(&provider, token);
}

// --- ported rows: Given_ItemCollectionTransitionProvider.cs ---------------------------------

#[test]
fn when_items_changed_transition_provider_receives_correct_calls() {
    COMPLETED.with(|log| log.borrow_mut().clear());
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let provider = test_provider(ProviderState {
        should_animate: true,
        auto_complete: true,
        ..ProviderState::default()
    });
    let token = ItemCollectionTransitionProvider::add_transition_completed(
        &provider,
        on_completed,
        std::ptr::null_mut(),
        None,
    );

    let add_element = Border::create();
    let remove_element = Border::create();
    let move_element = Border::create();
    let add = ItemCollectionTransition::create(
        &provider,
        &add_element,
        TRANSITION_OPERATION_ADD,
        TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD,
    );
    let remove = ItemCollectionTransition::create(
        &provider,
        &remove_element,
        TRANSITION_OPERATION_REMOVE,
        TRANSITION_TRIGGER_COLLECTION_CHANGE_REMOVE,
    );
    let move_transition = ItemCollectionTransition::create_move(
        &provider,
        &move_element,
        TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD | TRANSITION_TRIGGER_COLLECTION_CHANGE_REMOVE,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
        },
        RectF {
            x: 0.0,
            y: 50.0,
            width: 100.0,
            height: 50.0,
        },
    );
    ItemCollectionTransitionProvider::queue_transition(&provider, &add);
    ItemCollectionTransitionProvider::queue_transition(&provider, &remove);
    ItemCollectionTransitionProvider::queue_transition(&provider, &move_transition);
    pump_frame(&root, 16 * MS);

    let started = provider_state(&provider).borrow().started.clone();
    let adds: Vec<_> = started
        .iter()
        .filter(|transition| transition.operation == TRANSITION_OPERATION_ADD)
        .collect();
    let removes: Vec<_> = started
        .iter()
        .filter(|transition| transition.operation == TRANSITION_OPERATION_REMOVE)
        .collect();
    let moves: Vec<_> = started
        .iter()
        .filter(|transition| transition.operation == TRANSITION_OPERATION_MOVE)
        .collect();
    assert_eq!(adds.len(), 1, "Expected 1 add call");
    assert_eq!(adds[0].triggers, TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD);
    assert_eq!(removes.len(), 1, "Expected 1 remove call");
    assert_eq!(removes[0].triggers, TRANSITION_TRIGGER_COLLECTION_CHANGE_REMOVE);
    assert_eq!(moves.len(), 1, "Expected 1 move call");
    assert_eq!(
        moves[0].triggers,
        TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD | TRANSITION_TRIGGER_COLLECTION_CHANGE_REMOVE
    );
    assert_eq!(moves[0].old_bounds.y, 0.0, "Old Y bound should be 0");
    assert_eq!(moves[0].new_bounds.y, 50.0, "New Y bound should be 50");

    // Filtering: only animate Add operations.
    provider_state(&provider).borrow_mut().started.clear();
    provider_state(&provider).borrow_mut().animate_operation = Some(TRANSITION_OPERATION_ADD);
    COMPLETED.with(|log| log.borrow_mut().clear());

    let add_element2 = Border::create();
    let remove_element2 = Border::create();
    let move_element2 = Border::create();
    let add2 = ItemCollectionTransition::create(
        &provider,
        &add_element2,
        TRANSITION_OPERATION_ADD,
        TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD,
    );
    let remove2 = ItemCollectionTransition::create(
        &provider,
        &remove_element2,
        TRANSITION_OPERATION_REMOVE,
        TRANSITION_TRIGGER_COLLECTION_CHANGE_REMOVE,
    );
    let move2 = ItemCollectionTransition::create_move(
        &provider,
        &move_element2,
        TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD | TRANSITION_TRIGGER_COLLECTION_CHANGE_REMOVE,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
        },
        RectF {
            x: 0.0,
            y: 50.0,
            width: 100.0,
            height: 50.0,
        },
    );
    ItemCollectionTransitionProvider::queue_transition(&provider, &add2);
    ItemCollectionTransitionProvider::queue_transition(&provider, &remove2);
    ItemCollectionTransitionProvider::queue_transition(&provider, &move2);
    pump_frame(&root, 32 * MS);

    let started = provider_state(&provider).borrow().started.clone();
    assert_eq!(started.len(), 1, "only the Add transition is started when filtered");
    assert_eq!(started[0].operation, TRANSITION_OPERATION_ADD);
    assert_eq!(started[0].triggers, TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD);
    assert_eq!(
        completed().len(),
        3,
        "every queued transition still receives TransitionCompleted"
    );
    ItemCollectionTransitionProvider::remove_transition_completed(&provider, token);
}

#[test]
fn when_progress_complete_transition_completed_is_raised() {
    COMPLETED.with(|log| log.borrow_mut().clear());
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let provider = test_provider(ProviderState {
        should_animate: true,
        auto_complete: false,
        check_progress: true,
        ..ProviderState::default()
    });
    let token = ItemCollectionTransitionProvider::add_transition_completed(
        &provider,
        on_completed,
        std::ptr::null_mut(),
        None,
    );
    let element = Border::create();
    let transition = ItemCollectionTransition::create(
        &provider,
        &element,
        TRANSITION_OPERATION_ADD,
        TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD,
    );
    ItemCollectionTransitionProvider::queue_transition(&provider, &transition);
    pump_frame(&root, 16 * MS);

    let (captured, has_started_before, has_started_after, progress_same,
        progress_element_matches, progress_transition_matches) = {
        let state_rc = provider_state(&provider);
        let state = state_rc.borrow();
        (
            state.captured.clone().expect("captured transition"),
            state.has_started_before,
            state.has_started_after,
            state.progress_same,
            state.progress_element_matches,
            state.progress_transition_matches,
        )
    };
    assert!(!has_started_before, "HasStarted should be false before Start()");
    assert!(has_started_after, "HasStarted should be true after Start()");
    assert!(progress_same, "Repeated Start() calls should return the same progress object");
    assert!(progress_element_matches, "Progress.Element should be the transition's element");
    assert!(progress_transition_matches, "Progress.Transition should match");

    let done = completed();
    assert!(!done.is_empty(), "TransitionCompleted should be raised");
    assert!(done[0].0.ptr_eq(&captured), "CompletedEventArgs.Transition should match");
    assert!(
        done[0].1.as_ref().is_some_and(|completed_element| completed_element.ptr_eq(&element)),
        "CompletedEventArgs.Element should match the transition element"
    );
    ItemCollectionTransitionProvider::remove_transition_completed(&provider, token);
}
