//! ItemContainerGenerator and VirtualizingPanel tests (LAYT-03): the `ItemsControl`
//! `IGeneratorHost` surface, container generation/preparation/recycling and the virtualizing
//! panel base. Tests are written from WinUI `ItemContainerGenerator_Partial.cpp` and
//! `VirtualizingPanel_Partial.cpp` (Uno has no ItemContainerGenerator tests).

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_ITEMSCONTROL;
use uno_props::{ClassVTable, CollectionChange, DependencyObject, Value};

use uno_element::{
    ContentPresenter, GeneratorDirection, GeneratorPosition, ItemCollection,
    ItemContainerGenerator, ItemsChangedEventArgs, ItemsControl, ItemsControlOverrides,
};

fn text(value: &str) -> Value {
    Value::Str(Rc::from(value))
}

fn control_with_items(count: usize) -> Strong<DependencyObject> {
    let control = ItemsControl::create();
    let items = ItemsControl::items(&control);
    for index in 0..count {
        ItemCollection::append(&items, text(&format!("item {index}")));
    }
    control
}

/// `StartAt` + `count` `GenerateNext` calls + `Stop`.
fn realize(
    generator: &Strong<DependencyObject>,
    position: GeneratorPosition,
    count: usize,
) -> Vec<Strong<DependencyObject>> {
    assert!(ItemContainerGenerator::start_at(
        generator,
        position,
        GeneratorDirection::Forward,
        false
    ));
    let mut containers = Vec::with_capacity(count);
    for _ in 0..count {
        let (container, _newly_realized) =
            ItemContainerGenerator::generate_next(generator).expect("generated container");
        ItemContainerGenerator::prepare_item_container(generator, &container);
        containers.push(container);
    }
    assert!(ItemContainerGenerator::stop(generator));
    containers
}

fn content_of(container: &DependencyObject) -> Value {
    ContentPresenter::content(container)
}

#[test]
fn tracer_generator_realizes_first_item_through_generator_host() {
    let control = control_with_items(3);
    let generator = ItemsControl::item_container_generator(&control);
    assert_eq!(
        ItemContainerGenerator::generator_position_from_index(&generator, 0),
        Some(GeneratorPosition::new(-1, 1)),
        "item 0 is the first item of an unrealized run"
    );
    assert!(
        ItemContainerGenerator::start_at(
            &generator,
            GeneratorPosition::new(-1, 0),
            GeneratorDirection::Forward,
            false
        ),
        "StartAt begins the generation loop"
    );
    let (container, newly_realized) =
        ItemContainerGenerator::generate_next(&generator).expect("item 0 container");
    assert!(newly_realized, "item 0 was unrealized before generation");
    ItemContainerGenerator::prepare_item_container(&generator, &container);
    assert!(ItemContainerGenerator::stop(&generator));

    assert_eq!(
        container.type_index(),
        TypeIndex(uno_meta::tables::TYPE_CONTENTPRESENTER),
        "the default container is a ContentPresenter"
    );
    assert_eq!(
        ContentPresenter::content(&container),
        text("item 0"),
        "the ContentPresenter is prepared for item 0"
    );
    assert_eq!(
        ItemsControl::container_from_index(&control, 0).map(|found| found.ptr_eq(&container)),
        Some(true),
        "ContainerFromIndex(0) returns the realized container"
    );
}

/// Documented `GeneratorPosition` cases (`GetBlockAndPosition` `:1881-1933`,
/// `IndexFromGeneratorPositionImpl` `:663-717`): realized items, unrealized runs and the
/// `-1` boundary.
#[test]
fn generator_position_maps_realized_and_unrealized_items() {
    let control = control_with_items(5);
    let generator = ItemsControl::item_container_generator(&control);
    // Realize items 0 and 1; items 2..5 stay in one unrealized run.
    realize(&generator, GeneratorPosition::new(-1, 0), 2);

    assert_eq!(
        ItemContainerGenerator::generator_position_from_index(&generator, -1),
        Some(GeneratorPosition::new(-1, 0)),
        "index -1 is the boundary position"
    );
    assert_eq!(
        ItemContainerGenerator::generator_position_from_index(&generator, 0),
        Some(GeneratorPosition::new(0, 0)),
        "realized item 0"
    );
    assert_eq!(
        ItemContainerGenerator::generator_position_from_index(&generator, 1),
        Some(GeneratorPosition::new(1, 0)),
        "realized item 1"
    );
    assert_eq!(
        ItemContainerGenerator::generator_position_from_index(&generator, 2),
        Some(GeneratorPosition::new(1, 1)),
        "first unrealized item after container 1"
    );
    assert_eq!(
        ItemContainerGenerator::generator_position_from_index(&generator, 4),
        Some(GeneratorPosition::new(1, 3)),
        "last unrealized item"
    );
    assert_eq!(
        ItemContainerGenerator::generator_position_from_index(&generator, 5),
        None,
        "out-of-range index has no position"
    );

    assert_eq!(
        ItemContainerGenerator::index_from_generator_position(
            &generator,
            GeneratorPosition::new(-1, 0)
        ),
        -1
    );
    assert_eq!(
        ItemContainerGenerator::index_from_generator_position(
            &generator,
            GeneratorPosition::new(-1, 1)
        ),
        0
    );
    assert_eq!(
        ItemContainerGenerator::index_from_generator_position(
            &generator,
            GeneratorPosition::new(-1, -1)
        ),
        4,
        "negative offset counts back from the end"
    );
    assert_eq!(
        ItemContainerGenerator::index_from_generator_position(
            &generator,
            GeneratorPosition::new(1, 2)
        ),
        3,
        "realized container 1 plus offset 2"
    );
    assert_eq!(
        ItemContainerGenerator::index_from_generator_position(
            &generator,
            GeneratorPosition::new(9, 0)
        ),
        -1,
        "container index past the realized block has no item"
    );
}

/// `GenerateNext` returns an existing container with `isNewlyRealized = false` when the loop
/// starts on a realized item (`Generator::GenerateNext` `:1480-1490`).
#[test]
fn generate_next_returns_existing_container_for_realized_item() {
    let control = control_with_items(3);
    let generator = ItemsControl::item_container_generator(&control);
    let containers = realize(&generator, GeneratorPosition::new(-1, 0), 1);

    assert!(ItemContainerGenerator::start_at(
        &generator,
        GeneratorPosition::new(0, 0),
        GeneratorDirection::Forward,
        true
    ));
    let (container, newly_realized) =
        ItemContainerGenerator::generate_next(&generator).expect("existing container");
    assert!(!newly_realized, "a realized item returns its existing container");
    assert!(container.ptr_eq(&containers[0]));
    ItemContainerGenerator::stop(&generator);
}

/// `StartAt` from a `GeneratorPosition` for an unrealized item generates that item; the
/// `StartAt` position advances one item when `allowStartAtRealizedItem` is false
/// (`MoveToPosition` `:1566-1644`).
#[test]
fn start_at_positions_generate_the_next_item() {
    let control = control_with_items(4);
    let generator = ItemsControl::item_container_generator(&control);
    let position = ItemContainerGenerator::generator_position_from_index(&generator, 2)
        .expect("position of item 2");
    assert_eq!(position, GeneratorPosition::new(-1, 3));
    let containers = realize(&generator, position, 1);
    assert_eq!(content_of(&containers[0]), text("item 2"));

    // From realized container 0 (item 2) without allowStartAtRealizedItem: next is item 3.
    assert!(ItemContainerGenerator::start_at(
        &generator,
        GeneratorPosition::new(0, 0),
        GeneratorDirection::Forward,
        false
    ));
    let (container, newly_realized) =
        ItemContainerGenerator::generate_next(&generator).expect("item 3");
    assert!(newly_realized);
    ItemContainerGenerator::prepare_item_container(&generator, &container);
    assert_eq!(content_of(&container), text("item 3"));
    ItemContainerGenerator::stop(&generator);
}

/// Backward generation walks from the boundary to the last item and towards the start.
#[test]
fn generate_next_backward_walks_towards_start() {
    let control = control_with_items(4);
    let generator = ItemsControl::item_container_generator(&control);
    assert!(ItemContainerGenerator::start_at(
        &generator,
        GeneratorPosition::new(-1, 0),
        GeneratorDirection::Backward,
        false
    ));
    let (last, newly_realized) = ItemContainerGenerator::generate_next(&generator).expect("item 3");
    assert!(newly_realized);
    ItemContainerGenerator::prepare_item_container(&generator, &last);
    assert_eq!(content_of(&last), text("item 3"));
    let (previous, _) = ItemContainerGenerator::generate_next(&generator).expect("item 2");
    ItemContainerGenerator::prepare_item_container(&generator, &previous);
    assert_eq!(content_of(&previous), text("item 2"));
    ItemContainerGenerator::stop(&generator);
}

/// `StartAt` refuses a second generation loop while one is in progress
/// (`ItemContainerGenerator_GenerationInProgress`).
#[test]
fn start_at_refuses_generation_in_progress() {
    let control = control_with_items(2);
    let generator = ItemsControl::item_container_generator(&control);
    assert!(ItemContainerGenerator::start_at(
        &generator,
        GeneratorPosition::new(-1, 0),
        GeneratorDirection::Forward,
        false
    ));
    assert!(!ItemContainerGenerator::start_at(
        &generator,
        GeneratorPosition::new(-1, 0),
        GeneratorDirection::Forward,
        false
    ));
    ItemContainerGenerator::stop(&generator);
    assert!(ItemContainerGenerator::start_at(
        &generator,
        GeneratorPosition::new(-1, 0),
        GeneratorDirection::Forward,
        false
    ));
    ItemContainerGenerator::stop(&generator);
}

/// `OnItemAdded`/`OnItemRemoved` keep the index/item/container maps right when the change is
/// before, inside and after a realized block (`:2349-2474`).
#[test]
fn insert_and_remove_before_inside_and_after_realized_block_keep_maps_right() {
    let control = control_with_items(5);
    let items = ItemsControl::items(&control);
    let generator = ItemsControl::item_container_generator(&control);
    // Realize items 1, 2 and 3 (one realized run in the middle).
    let containers = realize(&generator, GeneratorPosition::new(-1, 2), 3);
    assert_eq!(content_of(&containers[0]), text("item 1"));
    assert_eq!(content_of(&containers[2]), text("item 3"));
    assert_eq!(
        ItemContainerGenerator::index_from_container(&generator, &containers[0]),
        1
    );

    // Insert before the realized block: the containers shift right by one.
    ItemCollection::insert_at(&items, 0, text("new")).expect("insert before");
    assert!(
        ItemContainerGenerator::container_from_index(&generator, 0).is_none(),
        "the inserted item is unrealized"
    );
    assert_eq!(
        ItemContainerGenerator::index_from_container(&generator, &containers[0]),
        2
    );
    assert_eq!(
        ItemContainerGenerator::generator_position_from_index(&generator, 0),
        Some(GeneratorPosition::new(-1, 1)),
        "item 0 starts an unrealized run"
    );
    assert_eq!(
        ItemContainerGenerator::generator_position_from_index(&generator, 2),
        Some(GeneratorPosition::new(0, 0)),
        "item 1 is now the first realized container"
    );

    // Insert inside the realized block: the new item is unrealized between containers.
    ItemCollection::insert_at(&items, 3, text("middle")).expect("insert inside");
    assert!(ItemContainerGenerator::container_from_index(&generator, 3).is_none());
    assert_eq!(
        ItemContainerGenerator::index_from_container(&generator, &containers[1]),
        4,
        "the second old container moved past the inserted item"
    );
    assert_eq!(
        ItemContainerGenerator::generator_position_from_index(&generator, 3),
        Some(GeneratorPosition::new(0, 1)),
        "the inserted item is offset 1 after container 0"
    );
    assert_eq!(
        ItemContainerGenerator::generator_position_from_index(&generator, 4),
        Some(GeneratorPosition::new(1, 0)),
        "realized container 1 (item 2)"
    );

    // Insert after the realized block: maps for realized items are unchanged.
    let size = ItemCollection::size(&items);
    ItemCollection::append(&items, text("tail"));
    assert_eq!(ItemCollection::size(&items), size + 1);
    assert_eq!(
        ItemContainerGenerator::index_from_container(&generator, &containers[2]),
        5
    );
    assert_eq!(
        ItemContainerGenerator::generator_position_from_index(&generator, 6),
        Some(GeneratorPosition::new(2, 1)),
        "the unrealized run after the realized block starts at offset 1"
    );

    // Remove before the realized block: containers shift left.
    ItemCollection::remove_at(&items, 0).expect("remove before");
    assert_eq!(
        ItemContainerGenerator::index_from_container(&generator, &containers[0]),
        1
    );

    // Remove the inserted middle item: the containers close the gap.
    ItemCollection::remove_at(&items, 2).expect("remove inside");
    assert_eq!(
        ItemContainerGenerator::index_from_container(&generator, &containers[1]),
        2
    );
    assert_eq!(
        ItemContainerGenerator::container_from_index(&generator, 2).map(|c| c.ptr_eq(&containers[1])),
        Some(true)
    );

    // Remove after the realized block: maps for realized items are unchanged.
    let tail = ItemCollection::size(&items) - 1;
    ItemCollection::remove_at(&items, tail).expect("remove after");
    assert_eq!(
        ItemContainerGenerator::index_from_container(&generator, &containers[2]),
        3
    );
    assert_eq!(
        ItemContainerGenerator::item_from_container(&generator, &containers[0]),
        text("item 1")
    );
    assert_eq!(
        ItemContainerGenerator::container_from_item(&generator, &text("item 3"))
            .map(|c| c.ptr_eq(&containers[2])),
        Some(true)
    );
}

/// `Remove` returns realized slots to unrealized and unlinks the containers; an invalid
/// position (offset != 0, unrealized range) is refused (`:299-507`).
#[test]
fn remove_unrealizes_slots_and_unlinks_containers() {
    let control = control_with_items(4);
    let generator = ItemsControl::item_container_generator(&control);
    let containers = realize(&generator, GeneratorPosition::new(-1, 0), 2);
    assert!(
        !ItemContainerGenerator::remove(&generator, GeneratorPosition::new(0, 1), 1),
        "Remove requires offset 0"
    );
    assert!(
        !ItemContainerGenerator::remove(&generator, GeneratorPosition::new(1, 0), 2),
        "Remove cannot span an unrealized slot"
    );
    assert!(ItemContainerGenerator::remove(
        &generator,
        GeneratorPosition::new(0, 0),
        2
    ));
    assert!(ItemContainerGenerator::container_from_index(&generator, 0).is_none());
    assert!(ItemContainerGenerator::container_from_index(&generator, 1).is_none());
    assert_eq!(
        ItemContainerGenerator::index_from_container(&generator, &containers[0]),
        -1
    );
    assert_eq!(
        ItemContainerGenerator::item_from_container(&generator, &containers[0]),
        Value::Null
    );
    assert_eq!(
        ItemContainerGenerator::generator_position_from_index(&generator, 0),
        Some(GeneratorPosition::new(-1, 1)),
        "every slot is unrealized again"
    );
}

/// `Recycle` queues the container and the next `GenerateNext` reuses it
/// (`Generator::GenerateNext` `:1394-1430`).
#[test]
fn recycle_then_generate_reuses_container() {
    let control = control_with_items(3);
    let generator = ItemsControl::item_container_generator(&control);
    let containers = realize(&generator, GeneratorPosition::new(-1, 0), 1);
    assert!(ItemContainerGenerator::recycle(
        &generator,
        GeneratorPosition::new(0, 0),
        1
    ));

    assert!(ItemContainerGenerator::start_at(
        &generator,
        GeneratorPosition::new(-1, 0),
        GeneratorDirection::Forward,
        false
    ));
    let (container, newly_realized) =
        ItemContainerGenerator::generate_next(&generator).expect("recycled container");
    ItemContainerGenerator::stop(&generator);
    assert!(
        container.ptr_eq(&containers[0]),
        "the recycled container is reused for item 0"
    );
    assert!(
        !newly_realized,
        "a level-0 recycled container is still in the visual tree"
    );
    ItemContainerGenerator::prepare_item_container(&generator, &container);
    assert_eq!(content_of(&container), text("item 0"));
}

/// `RemoveAll` unlinks every container and clears the recycle queue (`:563-621`).
#[test]
fn remove_all_clears_map_and_recycle_queue() {
    let control = control_with_items(3);
    let generator = ItemsControl::item_container_generator(&control);
    let containers = realize(&generator, GeneratorPosition::new(-1, 0), 2);
    assert!(ItemContainerGenerator::recycle(
        &generator,
        GeneratorPosition::new(1, 0),
        1
    ));
    ItemContainerGenerator::remove_all(&generator);
    assert!(ItemContainerGenerator::container_from_index(&generator, 0).is_none());
    assert_eq!(
        ItemContainerGenerator::index_from_container(&generator, &containers[0]),
        -1
    );
    let regenerated = realize(&generator, GeneratorPosition::new(-1, 0), 1);
    assert!(
        !regenerated[0].ptr_eq(&containers[1]),
        "RemoveAll clears the recycle queue"
    );
}

thread_local! {
    static CHANGES: RefCell<Vec<ItemsChangedEventArgs>> = const { RefCell::new(Vec::new()) };
}

fn record_items_changed(
    _ctx: *mut c_void,
    _sender: &Strong<DependencyObject>,
    args: &ItemsChangedEventArgs,
) {
    CHANGES.with(|changes| changes.borrow_mut().push(*args));
}

fn take_changes() -> Vec<ItemsChangedEventArgs> {
    CHANGES.with(|changes| changes.borrow_mut().drain(..).collect())
}

/// Collection changes update the map and raise `ItemsChanged` with WinUI's argument values
/// (`OnItemCollectionChanged` `:2264-2347`, `RaiseItemsChanged` `:2636-2672`).
#[test]
fn items_changed_raised_for_insert_remove_replace_reset() {
    take_changes();
    let control = control_with_items(3);
    let items = ItemsControl::items(&control);
    let generator = ItemsControl::item_container_generator(&control);
    ItemContainerGenerator::add_items_changed(&generator, record_items_changed, std::ptr::null_mut());
    let containers = realize(&generator, GeneratorPosition::new(-1, 0), 1);

    // Insert at the end: position is the first offset after the realized container.
    ItemCollection::append(&items, text("tail"));
    let changes = take_changes();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].action, CollectionChange::ItemInserted);
    assert_eq!(changes[0].position, GeneratorPosition::new(0, 3));
    assert_eq!(changes[0].item_count, 1);
    assert_eq!(changes[0].item_ui_count, 0);

    // Replace the realized item: a new container is realized and ItemChanged is raised.
    ItemCollection::set_at(&items, 0, text("replaced")).expect("replace");
    let changes = take_changes();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].action, CollectionChange::ItemChanged);
    assert_eq!(changes[0].position, GeneratorPosition::new(0, 0));
    assert_eq!(changes[0].item_count, 1);
    assert_eq!(changes[0].item_ui_count, 1);
    let replacement = ItemContainerGenerator::container_from_index(&generator, 0)
        .expect("replacement container");
    assert!(!replacement.ptr_eq(&containers[0]), "replace generates a new container");
    assert_eq!(content_of(&replacement), text("replaced"));
    assert_eq!(
        ItemContainerGenerator::item_from_container(&generator, &containers[0]),
        Value::Null,
        "the old container is unlinked"
    );

    // Replace an unrealized item: the map does not change and nothing is raised.
    ItemCollection::set_at(&items, 2, text("unrealized replace")).expect("replace unrealized");
    assert!(take_changes().is_empty());

    // Remove the realized item: ItemRemoved reports the container count, then unlinks.
    ItemCollection::remove_at(&items, 0).expect("remove");
    let changes = take_changes();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].action, CollectionChange::ItemRemoved);
    assert_eq!(changes[0].position, GeneratorPosition::new(0, 0));
    assert_eq!(changes[0].item_count, 1);
    assert_eq!(changes[0].item_ui_count, 1);
    assert_eq!(
        ItemContainerGenerator::index_from_container(&generator, &replacement),
        -1,
        "the removed container is unlinked"
    );

    // Reset raises ItemsChanged(Reset) and removes every container.
    ItemCollection::clear(&items);
    let changes = take_changes();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].action, CollectionChange::Reset);
    assert_eq!(changes[0].position, GeneratorPosition::new(-1, 0));
    assert_eq!(changes[0].item_count, 0);
    assert_eq!(changes[0].item_ui_count, 0);
    assert_eq!(
        ItemContainerGenerator::generator_position_from_index(&generator, -1),
        Some(GeneratorPosition::new(-1, 0))
    );
}

thread_local! {
    static REENTRANT_APPENDED: Cell<bool> = const { Cell::new(false) };
}

fn reentrant_prepare(
    control: &Strong<DependencyObject>,
    container: &Strong<DependencyObject>,
    item: &Value,
) {
    ItemsControl::prepare_container_for_item_override_default(control, container, item);
    if !REENTRANT_APPENDED.with(Cell::get) {
        REENTRANT_APPENDED.with(|appended| appended.set(true));
        ItemCollection::append(&ItemsControl::items(control), text("added during prepare"));
    }
}

static REENTRANT_OVERRIDES: ItemsControlOverrides = ItemsControlOverrides {
    prepare_container_for_item_override: Some(reentrant_prepare),
    ..ItemsControlOverrides::NONE
};

static REENTRANT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMSCONTROL),
    base: Some(ItemsControl::class_vtable()),
    overrides: Some(&REENTRANT_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// T-07-10: an item added from `PrepareContainerForItemOverride` is queued and applied after
/// the current generator operation finishes, without a borrow panic.
#[test]
fn reentrant_item_add_from_prepare_is_queued() {
    REENTRANT_APPENDED.with(|appended| appended.set(false));
    take_changes();
    let control = ItemsControl::create_derived(TypeIndex(TYPE_ITEMSCONTROL), &REENTRANT_VTABLE);
    let items = ItemsControl::items(&control);
    ItemCollection::append(&items, text("item 0"));
    let generator = ItemsControl::item_container_generator(&control);
    ItemContainerGenerator::add_items_changed(&generator, record_items_changed, std::ptr::null_mut());

    assert!(ItemContainerGenerator::start_at(
        &generator,
        GeneratorPosition::new(-1, 0),
        GeneratorDirection::Forward,
        false
    ));
    let (container, _) = ItemContainerGenerator::generate_next(&generator).expect("container");
    // Appends "added during prepare" while the generator is busy inside the prepare callout.
    ItemContainerGenerator::prepare_item_container(&generator, &container);
    ItemContainerGenerator::stop(&generator);

    assert!(REENTRANT_APPENDED.with(Cell::get));
    assert_eq!(ItemCollection::size(&items), 2, "the queued append applied");
    assert_eq!(
        ItemContainerGenerator::container_from_index(&generator, 0)
            .map(|found| found.ptr_eq(&container)),
        Some(true),
        "the realized container survived the queued change"
    );
    assert_eq!(
        ItemContainerGenerator::generator_position_from_index(&generator, 1),
        Some(GeneratorPosition::new(0, 1)),
        "the queued insert updated the map after the realized container"
    );
    let changes = take_changes();
    assert!(
        changes
            .iter()
            .any(|change| change.action == CollectionChange::ItemInserted
                && change.position == GeneratorPosition::new(0, 1)),
        "ItemsChanged(ItemInserted) was raised for the queued change"
    );
}
