//! `Microsoft.UI.Xaml.Controls.ItemContainerGenerator`: generates, prepares and tracks the
//! containers an `ItemsControl` host uses for its items (LAYT-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ItemContainerGenerator_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ItemContainerGenerator_Partial.h
//! Implements: Microsoft.UI.Xaml.Controls.ItemContainerGenerator
//!
//! The generator owns the item map WinUI calls `m_pItemMap`: one slot per item, either
//! `Unrealized` or `Realized` with the item and the container that shows it. WinUI stores it as
//! a linked list of realized/unrealized blocks (`ItemContainerGenerator_Partial.h:520-780`); the
//! slot vector keeps the same public `GeneratorPosition` semantics (`GetBlockAndPosition`
//! `:1881-1933`, `IndexFromGeneratorPositionImpl` `:663-717`): a realized item maps to
//! `(realized containers before it, 0)`, an unrealized item maps to
//! `(realized containers before its unrealized run - 1, offset within the run + 1)`, and index
//! `-1` is the fictitious boundary before the first container.
//!
//! A generation loop is `StartAt` (`:208-240`), repeated `GenerateNext` (`:241-257`,
//! `Generator::GenerateNext` `:1347-1513`) and `Stop` (`:258-275`). `GenerateNext` returns an
//! existing container for a realized item (`isNewlyRealized = false`), or takes a recycled
//! container / asks the host (`IGeneratorHost::GetContainerForItem`) for one, links it to the
//! item (`LinkContainerToItem` `:2093-2123`) and realizes the slot. `PrepareItemContainer`
//! (`:276-297`) runs the host's `PrepareContainerForItemOverride` once the container is in the
//! tree.
//!
//! `Remove`/`Recycle` (`:299-623`) return realized slots to unrealized ones; `Recycle` also
//! queues the containers for reuse by the next `GenerateNext`. `RemoveAll` (`:563-621`) clears
//! the map and unlinks every realized container. Collection changes (`OnItemCollectionChanged`
//! `:2264-2347`) keep the map in step and raise `ItemsChanged` (`RaiseItemsChanged`
//! `:2636-2672`): insert/remove/replace/refresh update the map and report WinUI's
//! `ItemsChangedEventArgs` (`Action`, `Position`, `OldPosition`, `ItemCount`, `ItemUICount`).
//!
//! Re-entrancy (T-07-10, ADR 0003): the map is taken out of the generator's class data before
//! any host callout or `ItemsChanged` raise, so no `RefCell` borrow is held while app code
//! (`GetContainerForItemOverride`, `PrepareContainerForItemOverride`,
//! `ClearContainerForItemOverride`, handlers) runs. A collection change raised while the
//! generator is busy (for example an item added from `PrepareContainerForItemOverride`) is
//! queued and applied after the current operation finishes, like `items_control.rs`'s queued
//! container sync (T-04-36).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_DATACONTEXT, TYPE_FRAMEWORKELEMENT, TYPE_ITEMCONTAINERGENERATOR,
};
use uno_props::handler_nesting::{self, Listener, Raised};
use uno_props::{ClassVTable, CollectionChange, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::item_collection::ItemCollection;
use crate::items_control::ItemsControl;

/// `Microsoft.UI.Xaml.Controls.Primitives.GeneratorPosition`: a position in the generator's
/// container map (`index` is the container index, `-1` for the boundary before the first
/// container; `offset` is the number of items after that container).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GeneratorPosition {
    /// Container index, or `-1` for the fictitious boundary item.
    pub index: i32,
    /// Offset from the container at `index` (or from the boundary when `index == -1`).
    pub offset: i32,
}

impl GeneratorPosition {
    /// `GeneratorPosition(index, offset)`.
    pub const fn new(index: i32, offset: i32) -> Self {
        GeneratorPosition { index, offset }
    }
}

/// `Microsoft.UI.Xaml.Controls.Primitives.GeneratorDirection`: which way `GenerateNext` walks
/// from the `StartAt` position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeneratorDirection {
    /// Generate towards the end of the items collection.
    Forward,
    /// Generate towards the start of the items collection.
    Backward,
}

/// `Microsoft.UI.Xaml.Controls.Primitives.ItemsChangedEventArgs`: the payload of the
/// generator's `ItemsChanged` event (`RaiseItemsChanged`, `:2636-2672`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemsChangedEventArgs {
    /// The collection change that caused the event.
    pub action: CollectionChange,
    /// The position of the changed item(s) in the map.
    pub position: GeneratorPosition,
    /// `OldPosition` (always `(-1, 0)` in WinUI).
    pub old_position: GeneratorPosition,
    /// The number of items changed.
    pub item_count: i32,
    /// The number of containers involved.
    pub item_ui_count: i32,
}

/// An `ItemsChanged` handler: `(ctx, generator, args)`.
pub type ItemsChangedHandlerFn = fn(
    ctx: *mut c_void,
    sender: &Strong<DependencyObject>,
    args: &ItemsChangedEventArgs,
);

/// One realized item and its container.
struct RealizedEntry {
    item: Value,
    container: Strong<DependencyObject>,
}

/// One item's place in the map.
enum Slot {
    Realized(RealizedEntry),
    Unrealized,
}

/// An active `StartAt`..`Stop` generation loop.
#[derive(Clone, Copy)]
struct GeneratorRun {
    next_index: i64,
    direction: GeneratorDirection,
    done: bool,
}

#[derive(Clone, Copy)]
struct ItemsChangedListener {
    token: u64,
    handler: ItemsChangedHandlerFn,
    ctx: *mut c_void,
}

/// The generator's state in its `class_data` slot.
struct GeneratorData {
    link: u64,
    host: Option<Weak<DependencyObject>>,
    items: Option<(Strong<DependencyObject>, u64)>,
    slots: Vec<Slot>,
    recycled: Vec<Strong<DependencyObject>>,
    run: Option<GeneratorRun>,
    listeners: Vec<ItemsChangedListener>,
    next_listener_token: u64,
    depth: u32,
    draining: bool,
    pending: VecDeque<(CollectionChange, u32)>,
}

fn empty_generator_data() -> GeneratorData {
    GeneratorData {
        link: 0,
        host: None,
        items: None,
        slots: Vec::new(),
        recycled: Vec::new(),
        run: None,
        listeners: Vec::new(),
        next_listener_token: 1,
        depth: 0,
        draining: false,
        pending: VecDeque::new(),
    }
}

pub(crate) static ITEM_CONTAINER_GENERATOR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMCONTAINERGENERATOR),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_generator_object),
    drain_class_data: Some(drain_generator_class_data),
    ..ClassVTable::EMPTY
};

fn create_generator_object(type_index: TypeIndex) -> Strong<DependencyObject> {
    let generator = DependencyObject::with_type(type_index, &ITEM_CONTAINER_GENERATOR_VTABLE);
    generator.set_class_data(empty_generator_data());
    generator
}

thread_local! {
    static LINKS: RefCell<Vec<(u64, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_LINK: Cell<u64> = const { Cell::new(1) };
}

fn next_link() -> u64 {
    NEXT_LINK.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    })
}

fn link_ctx(id: u64) -> *mut c_void {
    std::ptr::without_provenance_mut::<c_void>(id as usize)
}

fn generator_for(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    let id = ctx.addr() as u64;
    LINKS.with(|links| {
        links
            .borrow()
            .iter()
            .find(|(link, _)| *link == id)
            .and_then(|(_, generator)| generator.upgrade())
    })
}

fn host_of(generator: &DependencyObject) -> Option<Strong<DependencyObject>> {
    generator
        .class_data::<GeneratorData, _>(|data| data.host.as_ref().and_then(Weak::upgrade))
        .flatten()
}

/// Enters an operation: increments the nesting depth. While any operation is in progress a
/// collection change raised by a callout is queued instead of applied (T-07-10).
fn begin_op(generator: &DependencyObject) {
    generator.class_data_mut::<GeneratorData, _>(|data| data.depth += 1);
}

/// Leaves an operation; when the outermost operation ends, applies the queued collection
/// changes in order (each may queue more, which the drain loop picks up).
fn end_op(generator: &DependencyObject) {
    let should_drain = generator
        .class_data_mut::<GeneratorData, _>(|data| {
            data.depth = data.depth.saturating_sub(1);
            data.depth == 0 && !data.draining && !data.pending.is_empty()
        })
        .unwrap_or(false);
    if should_drain {
        drain_pending(generator);
    }
}

fn drain_pending(generator: &DependencyObject) {
    generator.class_data_mut::<GeneratorData, _>(|data| data.draining = true);
    loop {
        let pending = generator
            .class_data_mut::<GeneratorData, _>(|data| data.pending.pop_front())
            .flatten();
        match pending {
            Some((change, index)) => {
                begin_op(generator);
                apply_collection_change(generator, change, index);
                end_op(generator);
            }
            None => break,
        }
    }
    generator.class_data_mut::<GeneratorData, _>(|data| data.draining = false);
}

/// Takes the item map out of the generator's class data, so no borrow is held across host
/// callouts (ADR 0003).
fn take_map(generator: &DependencyObject) -> (Vec<Slot>, Vec<Strong<DependencyObject>>) {
    generator
        .class_data_mut::<GeneratorData, _>(|data| {
            (
                std::mem::take(&mut data.slots),
                std::mem::take(&mut data.recycled),
            )
        })
        .unwrap_or_default()
}

/// Puts the item map back after a callout-free section.
fn put_map(
    generator: &DependencyObject,
    slots: Vec<Slot>,
    recycled: Vec<Strong<DependencyObject>>,
) {
    generator.class_data_mut::<GeneratorData, _>(|data| {
        data.slots = slots;
        data.recycled = recycled;
    });
}

/// The item at `index` in the host's `Items` view.
fn host_item(host: &DependencyObject, index: u32) -> Option<Value> {
    ItemCollection::get_at(&ItemsControl::items(host), index).ok()
}

/// `LinkContainerToItem` (ItemContainerGenerator_Partial.cpp:2093-2123): the container's
/// `DataContext` is the item for every non-own container.
pub(crate) fn link_container(container: &Strong<DependencyObject>, item: &Value) {
    let own = matches!(item, Value::Object(object) if object.ptr_eq(container));
    if own {
        return;
    }
    if is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), container.type_index()) {
        let _ = container.set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
            item.clone(),
        );
    }
}

/// `GetBlockAndPosition` (ItemContainerGenerator_Partial.cpp:1881-1933) over the slot map.
fn position_from_index_inner(slots: &[Slot], item_index: i32) -> Option<GeneratorPosition> {
    if item_index < 0 {
        return if item_index == -1 {
            Some(GeneratorPosition::new(-1, 0))
        } else {
            None
        };
    }
    let index = item_index as usize;
    if index >= slots.len() {
        return None;
    }
    let realized_before = |end: usize| -> i32 {
        slots[..end]
            .iter()
            .filter(|slot| matches!(slot, Slot::Realized(_)))
            .count() as i32
    };
    match &slots[index] {
        Slot::Realized(_) => Some(GeneratorPosition::new(realized_before(index), 0)),
        Slot::Unrealized => {
            let mut start = index;
            while start > 0 && matches!(slots[start - 1], Slot::Unrealized) {
                start -= 1;
            }
            Some(GeneratorPosition::new(
                realized_before(start) - 1,
                (index - start) as i32 + 1,
            ))
        }
    }
}

/// `IndexFromGeneratorPositionImpl` (ItemContainerGenerator_Partial.cpp:663-717).
fn index_from_position_inner(slots: &[Slot], position: GeneratorPosition) -> i32 {
    if position.index == -1 {
        return if position.offset >= 0 {
            position.offset - 1
        } else {
            slots.len() as i32 + position.offset
        };
    }
    if position.index < 0 {
        return -1;
    }
    let mut container_index = 0i32;
    for (index, slot) in slots.iter().enumerate() {
        if matches!(slot, Slot::Realized(_)) {
            if container_index == position.index {
                return index as i32 + position.offset;
            }
            container_index += 1;
        }
    }
    -1
}

/// The item index of the `container_index`-th realized container, if any.
fn item_index_of_container(slots: &[Slot], container_index: i32) -> Option<i64> {
    if container_index < 0 {
        return None;
    }
    let mut seen = 0i32;
    for (index, slot) in slots.iter().enumerate() {
        if matches!(slot, Slot::Realized(_)) {
            if seen == container_index {
                return Some(index as i64);
            }
            seen += 1;
        }
    }
    None
}

fn advance_run(
    generator: &DependencyObject,
    from: i64,
    direction: GeneratorDirection,
    len: usize,
) {
    generator.class_data_mut::<GeneratorData, _>(|data| {
        if let Some(run) = data.run.as_mut() {
            let next = match direction {
                GeneratorDirection::Forward => from + 1,
                GeneratorDirection::Backward => from - 1,
            };
            run.next_index = next;
            if next < 0 || next as usize >= len {
                run.done = true;
            }
        }
    });
}

fn finish_run(generator: &DependencyObject) {
    generator.class_data_mut::<GeneratorData, _>(|data| {
        if let Some(run) = data.run.as_mut() {
            run.done = true;
        }
    });
}

/// `OnMapChanged` case B (insert): an item inserted at or before the next item shifts the loop.
fn adjust_run_insert(generator: &DependencyObject, index: usize, len: usize) {
    generator.class_data_mut::<GeneratorData, _>(|data| {
        if let Some(run) = data.run.as_mut() {
            if run.next_index >= index as i64 {
                run.next_index += 1;
            }
            if run.next_index < 0 || run.next_index as usize >= len {
                run.done = true;
            }
        }
    });
}

/// `OnMapChanged` case B (remove): items removed before the next item shift the loop back.
fn adjust_run_remove(
    generator: &DependencyObject,
    start: usize,
    count: usize,
    len: usize,
) {
    generator.class_data_mut::<GeneratorData, _>(|data| {
        if let Some(run) = data.run.as_mut() {
            let start = start as i64;
            let count = count as i64;
            if run.next_index >= start + count {
                run.next_index -= count;
            } else if run.next_index >= start {
                run.next_index = start;
            }
            if run.next_index < 0 || run.next_index as usize >= len {
                run.done = true;
            }
        }
    });
}

/// `OnMapChanged` case C (refresh): all items are unrealized; the loop continues at the same
/// item index when it is still in range.
fn clamp_run(generator: &DependencyObject, len: usize) {
    generator.class_data_mut::<GeneratorData, _>(|data| {
        if let Some(run) = data.run.as_mut()
            && (run.next_index < 0 || run.next_index as usize >= len)
        {
            run.done = true;
        }
    });
}

/// `RaiseItemsChanged` (ItemContainerGenerator_Partial.cpp:2636-2672): snapshots the listener
/// list and raises `ItemsChanged` outside any class-data borrow.
fn raise_items_changed(generator: &DependencyObject, args: &ItemsChangedEventArgs) {
    let listeners = generator
        .class_data::<GeneratorData, _>(|data| data.listeners.clone())
        .unwrap_or_default();
    if listeners.is_empty() {
        return;
    }
    let Some(sender) = Weak::from_ref(generator).upgrade() else {
        return;
    };
    for listener in listeners {
        let registered = generator
            .class_data::<GeneratorData, _>(|data| {
                data.listeners.iter().any(|entry| entry.token == listener.token)
            })
            .unwrap_or(false);
        if registered {
            if let Some(_nested) = handler_nesting::enter(
                Raised::Text("The handlers of ItemContainerGenerator.ItemsChanged keep calling each other."),
                listener.handler as usize,
                listener.ctx.addr(),
                Some(generator),
                Listener::Framework,
            ) {
                (listener.handler)(listener.ctx, &sender, args);
            }
        }
    }
}

fn reset_args(action: CollectionChange) -> ItemsChangedEventArgs {
    ItemsChangedEventArgs {
        action,
        position: GeneratorPosition::new(-1, 0),
        old_position: GeneratorPosition::new(-1, 0),
        item_count: 0,
        item_ui_count: 0,
    }
}

/// `OnItemAdded` (ItemContainerGenerator_Partial.cpp:2349-2417).
fn on_item_added(generator: &DependencyObject, index: u32) {
    let (mut slots, recycled) = take_map(generator);
    let index = (index as usize).min(slots.len());
    slots.insert(index, Slot::Unrealized);
    let position = position_from_index_inner(&slots, index as i32)
        .unwrap_or_else(|| GeneratorPosition::new(-1, 0));
    let len = slots.len();
    adjust_run_insert(generator, index, len);
    put_map(generator, slots, recycled);
    raise_items_changed(
        generator,
        &ItemsChangedEventArgs {
            action: CollectionChange::ItemInserted,
            position,
            old_position: GeneratorPosition::new(-1, 0),
            item_count: 1,
            item_ui_count: 0,
        },
    );
}

/// `OnItemRemoved` (ItemContainerGenerator_Partial.cpp:2419-2474): the map drops the slot and
/// raises `ItemsChanged`, then the removed container is unlinked from its item.
fn on_item_removed(generator: &DependencyObject, index: u32) {
    let (mut slots, recycled) = take_map(generator);
    let index = index as usize;
    if index >= slots.len() {
        put_map(generator, slots, recycled);
        return;
    }
    let position = position_from_index_inner(&slots, index as i32)
        .unwrap_or_else(|| GeneratorPosition::new(-1, 0));
    let removed = std::mem::replace(&mut slots[index], Slot::Unrealized);
    slots.remove(index);
    let len = slots.len();
    adjust_run_remove(generator, index, 1, len);
    put_map(generator, slots, recycled);
    let container_count = if matches!(removed, Slot::Realized(_)) { 1 } else { 0 };
    raise_items_changed(
        generator,
        &ItemsChangedEventArgs {
            action: CollectionChange::ItemRemoved,
            position,
            old_position: GeneratorPosition::new(-1, 0),
            item_count: 1,
            item_ui_count: container_count,
        },
    );
    if let Slot::Realized(entry) = removed
        && let Some(host) = host_of(generator)
    {
        ItemsControl::clear_container_for_item(&host, &entry.container, &entry.item);
    }
}

/// `OnItemReplaced` (ItemContainerGenerator_Partial.cpp:2476-2574): a realized item gets a new
/// container and raises `ItemsChanged(ItemChanged)`; an unrealized item is left alone.
fn on_item_replaced(generator: &DependencyObject, index: u32) {
    let Some(host) = host_of(generator) else {
        return;
    };
    let (mut slots, recycled) = take_map(generator);
    let slot_index = index as usize;
    if slot_index >= slots.len() || !matches!(slots[slot_index], Slot::Realized(_)) {
        put_map(generator, slots, recycled);
        return;
    }
    let position = position_from_index_inner(&slots, slot_index as i32)
        .unwrap_or_else(|| GeneratorPosition::new(-1, 0));
    let old = std::mem::replace(&mut slots[slot_index], Slot::Unrealized);
    put_map(generator, slots, recycled);
    let Slot::Realized(old_entry) = old else {
        return;
    };
    let Some(new_item) = host_item(&host, index) else {
        if let Some(host) = host_of(generator) {
            ItemsControl::clear_container_for_item(&host, &old_entry.container, &old_entry.item);
        }
        return;
    };
    let new_container = ItemsControl::get_container_for_item_for(&host, &new_item, None);
    link_container(&new_container, &new_item);
    let (mut slots, recycled) = take_map(generator);
    if slot_index < slots.len() {
        slots[slot_index] = Slot::Realized(RealizedEntry {
            item: new_item.clone(),
            container: new_container.clone(),
        });
    }
    put_map(generator, slots, recycled);
    raise_items_changed(
        generator,
        &ItemsChangedEventArgs {
            action: CollectionChange::ItemChanged,
            position,
            old_position: GeneratorPosition::new(-1, 0),
            item_count: 1,
            item_ui_count: 1,
        },
    );
    ItemsControl::clear_container_for_item(&host, &old_entry.container, &old_entry.item);
    ItemsControl::prepare_item_container(&host, &new_container, &new_item);
}

/// `OnRefresh` (ItemContainerGenerator_Partial.cpp:2624-2634): raises `ItemsChanged(Reset)`
/// then removes every container.
fn on_refresh(generator: &DependencyObject) {
    raise_items_changed(generator, &reset_args(CollectionChange::Reset));
    remove_all_inner(generator);
}

fn apply_collection_change(
    generator: &DependencyObject,
    change: CollectionChange,
    index: u32,
) {
    match change {
        CollectionChange::ItemInserted => on_item_added(generator, index),
        CollectionChange::ItemRemoved => on_item_removed(generator, index),
        CollectionChange::ItemChanged => on_item_replaced(generator, index),
        CollectionChange::Reset => on_refresh(generator),
    }
}

/// The generator's `Items` collection observer (`OnItemCollectionChanged`
/// `:2264-2347`). A change raised while the generator is busy is queued (T-07-10).
extern "C" fn on_items_vector_changed(
    ctx: *mut c_void,
    change: CollectionChange,
    index: u32,
) {
    let Some(generator) = generator_for(ctx) else {
        return;
    };
    let queued = generator
        .class_data_mut::<GeneratorData, _>(|data| {
            if data.depth > 0 {
                data.pending.push_back((change, index));
                true
            } else {
                data.depth = 1;
                false
            }
        })
        .unwrap_or(true);
    if queued {
        return;
    }
    apply_collection_change(&generator, change, index);
    end_op(&generator);
}

/// `RemoveAll` (`:563-621`): unlinks every realized container, clears the recycle queue and
/// resets the map to one unrealized slot per item in `Items`.
fn remove_all_inner(generator: &DependencyObject) {
    let (mut slots, _recycled) = take_map(generator);
    let count = host_of(generator)
        .map(|host| ItemCollection::size(&ItemsControl::items(&host)) as usize)
        .unwrap_or(slots.len());
    let mut removed = Vec::new();
    for slot in slots.drain(..) {
        if let Slot::Realized(entry) = slot {
            removed.push(entry);
        }
    }
    let slots: Vec<Slot> = (0..count).map(|_| Slot::Unrealized).collect();
    clamp_run(generator, count);
    put_map(generator, slots, Vec::new());
    for entry in removed {
        if let Some(host) = host_of(generator) {
            ItemsControl::clear_container_for_item(&host, &entry.container, &entry.item);
        }
    }
}

/// `Remove(position, count, isRecycling)` (`:299-507`): returns `count` realized slots starting
/// at `position` to unrealized; `isRecycling` queues their containers for reuse.
fn remove_impl(
    generator: &DependencyObject,
    position: GeneratorPosition,
    count: i32,
    is_recycling: bool,
) -> bool {
    if position.offset != 0 || count <= 0 {
        return false;
    }
    let (mut slots, mut recycled) = take_map(generator);
    let Some(start) = item_index_of_container(&slots, position.index) else {
        put_map(generator, slots, recycled);
        return false;
    };
    let start = start as usize;
    let count = count as usize;
    if start + count > slots.len()
        || (start..start + count).any(|index| !matches!(slots[index], Slot::Realized(_)))
    {
        put_map(generator, slots, recycled);
        return false;
    }
    let mut removed = Vec::with_capacity(count);
    for slot in slots.iter_mut().skip(start).take(count) {
        let replaced = std::mem::replace(slot, Slot::Unrealized);
        if let Slot::Realized(entry) = replaced {
            removed.push(entry);
        }
    }
    if is_recycling {
        for entry in &removed {
            recycled.push(entry.container.clone());
        }
    }
    let len = slots.len();
    adjust_run_remove(generator, start, count, len);
    put_map(generator, slots, recycled);
    for entry in &removed {
        if let Some(host) = host_of(generator) {
            ItemsControl::clear_container_for_item(&host, &entry.container, &entry.item);
        }
    }
    true
}

fn remove_checked(
    generator: &DependencyObject,
    position: GeneratorPosition,
    count: i32,
    is_recycling: bool,
) -> bool {
    begin_op(generator);
    let result = remove_impl(generator, position, count, is_recycling);
    end_op(generator);
    result
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ItemContainerGenerator`.
pub struct ItemContainerGenerator;

impl ItemContainerGenerator {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEM_CONTAINER_GENERATOR_VTABLE
    }

    /// `ItemContainerGenerator::CreateGenerator` (`:71-112`): creates a generator for `host`,
    /// hooking the host's `Items` collection and initializing one unrealized slot per item.
    pub fn create(host: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        let generator = DependencyObject::with_type(
            TypeIndex(TYPE_ITEMCONTAINERGENERATOR),
            &ITEM_CONTAINER_GENERATOR_VTABLE,
        );
        let link = next_link();
        LINKS.with(|links| links.borrow_mut().push((link, generator.downgrade())));
        let items = ItemsControl::items(host);
        let count = ItemCollection::size(&items) as usize;
        let token = ItemCollection::add_vector_changed(
            &items,
            on_items_vector_changed,
            link_ctx(link),
        );
        generator.set_class_data(GeneratorData {
            link,
            host: Some(host.downgrade()),
            items: Some((items, token)),
            slots: (0..count).map(|_| Slot::Unrealized).collect(),
            recycled: Vec::new(),
            run: None,
            listeners: Vec::new(),
            next_listener_token: 1,
            depth: 0,
            draining: false,
            pending: VecDeque::new(),
        });
        generator
    }

    /// Subscribes an `ItemsChanged` handler; returns its token.
    pub fn add_items_changed(
        generator: &DependencyObject,
        handler: ItemsChangedHandlerFn,
        ctx: *mut c_void,
    ) -> u64 {
        generator
            .class_data_mut::<GeneratorData, _>(|data| {
                let token = data.next_listener_token;
                data.next_listener_token += 1;
                data.listeners.push(ItemsChangedListener {
                    token,
                    handler,
                    ctx,
                });
                token
            })
            .unwrap_or(0)
    }

    /// Removes the `ItemsChanged` handler registered under `token`.
    pub fn remove_items_changed(generator: &DependencyObject, token: u64) {
        generator.class_data_mut::<GeneratorData, _>(|data| {
            data.listeners.retain(|listener| listener.token != token);
        });
    }

    /// `StartAt` (`:208-240`): begins a generation loop at `position`. Returns `false` when a
    /// loop is already in progress (`ItemContainerGenerator_GenerationInProgress`).
    pub fn start_at(
        generator: &DependencyObject,
        position: GeneratorPosition,
        direction: GeneratorDirection,
        allow_start_at_realized_item: bool,
    ) -> bool {
        let in_progress = generator
            .class_data::<GeneratorData, _>(|data| data.run.is_some())
            .unwrap_or(false);
        if in_progress {
            return false;
        }
        let (slots, recycled) = take_map(generator);
        let count = slots.len() as i64;
        let next_index = if position.index == -1 {
            if position.offset == 0 {
                match direction {
                    GeneratorDirection::Forward => 0,
                    GeneratorDirection::Backward => count - 1,
                }
            } else if position.offset > 0 {
                position.offset as i64 - 1
            } else {
                count + position.offset as i64
            }
        } else if let Some(item_index) = item_index_of_container(&slots, position.index) {
            let offset = if position.offset == 0 && !allow_start_at_realized_item {
                match direction {
                    GeneratorDirection::Forward => 1,
                    GeneratorDirection::Backward => -1,
                }
            } else {
                position.offset as i64
            };
            item_index + offset
        } else {
            count
        };
        put_map(generator, slots, recycled);
        let done = next_index < 0 || next_index >= count;
        generator
            .class_data_mut::<GeneratorData, _>(|data| {
                data.run = Some(GeneratorRun {
                    next_index,
                    direction,
                    done,
                });
            })
            .is_some()
    }

    /// `GenerateNext` (`:241-257`, `Generator::GenerateNext` `:1347-1513`): returns the next
    /// container and whether it was newly realized. Returns `None` when no loop is in progress
    /// or the loop reached the end of the items collection.
    pub fn generate_next(
        generator: &DependencyObject,
    ) -> Option<(Strong<DependencyObject>, bool)> {
        begin_op(generator);
        let result = generate_next_inner(generator);
        end_op(generator);
        result
    }

    /// `Stop` (`:258-275`): ends the generation loop. Returns `false` when none was in progress.
    pub fn stop(generator: &DependencyObject) -> bool {
        generator
            .class_data_mut::<GeneratorData, _>(|data| data.run.take().is_some())
            .unwrap_or(false)
    }

    /// `PrepareItemContainer` (`:276-297`): runs the host's `PrepareItemContainer` for the
    /// item the container was linked to.
    pub fn prepare_item_container(
        generator: &DependencyObject,
        container: &Strong<DependencyObject>,
    ) {
        begin_op(generator);
        prepare_item_container_inner(generator, container);
        end_op(generator);
    }

    /// `Remove` (`:299-307`): returns `count` realized containers starting at `position` to
    /// unrealized slots and unlinks them from their items. Returns whether the range applied.
    pub fn remove(
        generator: &DependencyObject,
        position: GeneratorPosition,
        count: i32,
    ) -> bool {
        remove_checked(generator, position, count, false)
    }

    /// `Recycle` (`:624-630`): like `Remove`, and queues the containers for the next
    /// `GenerateNext` to reuse.
    pub fn recycle(
        generator: &DependencyObject,
        position: GeneratorPosition,
        count: i32,
    ) -> bool {
        remove_checked(generator, position, count, true)
    }

    /// `RemoveAll` (`:563-621`): unlinks every realized container and resets the map.
    pub fn remove_all(generator: &DependencyObject) {
        begin_op(generator);
        remove_all_inner(generator);
        end_op(generator);
    }

    /// `Refresh` (`OnRefresh` `:2624-2634`): raises `ItemsChanged(Reset)` then `RemoveAll`.
    pub fn refresh(generator: &DependencyObject) {
        begin_op(generator);
        on_refresh(generator);
        end_op(generator);
    }

    /// `GeneratorPositionFromIndex` (`:632-661`): the position of `item_index` in the map.
    /// `Some((-1, 0))` for index `-1`; `None` for an index outside the items collection.
    pub fn generator_position_from_index(
        generator: &DependencyObject,
        item_index: i32,
    ) -> Option<GeneratorPosition> {
        generator
            .class_data::<GeneratorData, _>(|data| {
                position_from_index_inner(&data.slots, item_index)
            })
            .flatten()
    }

    /// `IndexFromGeneratorPosition` (`:663-717`): the item index for `position`, or `-1` when
    /// the position names no container.
    pub fn index_from_generator_position(
        generator: &DependencyObject,
        position: GeneratorPosition,
    ) -> i32 {
        generator
            .class_data::<GeneratorData, _>(|data| {
                index_from_position_inner(&data.slots, position)
            })
            .unwrap_or(-1)
    }

    /// `ContainerFromIndex` (`:1167-1283`): the realized container for the item at `index`.
    pub fn container_from_index(
        generator: &DependencyObject,
        index: i32,
    ) -> Option<Strong<DependencyObject>> {
        if index < 0 {
            return None;
        }
        generator
            .class_data::<GeneratorData, _>(|data| match data.slots.get(index as usize) {
                Some(Slot::Realized(entry)) => Some(entry.container.clone()),
                _ => None,
            })
            .flatten()
    }

    /// `ContainerFromItem` (`:761-776`): the realized container for `item`, if any.
    pub fn container_from_item(
        generator: &DependencyObject,
        item: &Value,
    ) -> Option<Strong<DependencyObject>> {
        generator
            .class_data::<GeneratorData, _>(|data| {
                data.slots.iter().find_map(|slot| match slot {
                    Slot::Realized(entry) if entry.item == *item => Some(entry.container.clone()),
                    _ => None,
                })
            })
            .flatten()
    }

    /// `ItemFromContainer` (`:719-759`): the item a realized container shows.
    pub fn item_from_container(
        generator: &DependencyObject,
        container: &DependencyObject,
    ) -> Value {
        generator
            .class_data::<GeneratorData, _>(|data| {
                data.slots.iter().find_map(|slot| match slot {
                    Slot::Realized(entry) if std::ptr::eq(&*entry.container, container) => {
                        Some(entry.item.clone())
                    }
                    _ => None,
                })
            })
            .flatten()
            .unwrap_or(Value::Null)
    }

    /// `IndexFromContainer` (`:778-791`): the item index of a realized container, or `-1`.
    pub fn index_from_container(
        generator: &DependencyObject,
        container: &DependencyObject,
    ) -> i32 {
        generator
            .class_data::<GeneratorData, _>(|data| {
                data.slots
                    .iter()
                    .position(|slot| {
                        matches!(slot, Slot::Realized(entry)
                            if std::ptr::eq(&*entry.container, container))
                    })
                    .map_or(-1, |index| index as i32)
            })
            .unwrap_or(-1)
    }
}

fn generate_next_inner(
    generator: &DependencyObject,
) -> Option<(Strong<DependencyObject>, bool)> {
    let host = host_of(generator)?;
    let (mut slots, mut recycled) = take_map(generator);
    let Some((next_index, direction, done)) = generator
        .class_data::<GeneratorData, _>(|data| {
            data.run.map(|run| (run.next_index, run.direction, run.done))
        })
        .flatten()
    else {
        put_map(generator, slots, recycled);
        return None;
    };
    if done || next_index < 0 || next_index as usize >= slots.len() {
        finish_run(generator);
        put_map(generator, slots, recycled);
        return None;
    }
    let index = next_index as usize;
    if let Slot::Realized(entry) = &slots[index] {
        let container = entry.container.clone();
        advance_run(generator, next_index, direction, slots.len());
        put_map(generator, slots, recycled);
        return Some((container, false));
    }
    let Some(item) = host_item(&host, index as u32) else {
        finish_run(generator);
        put_map(generator, slots, recycled);
        return None;
    };
    let own = ItemsControl::is_item_its_own_container(&host, &item);
    let reused = if !own && !recycled.is_empty() {
        Some(recycled.remove(0))
    } else {
        None
    };
    let is_newly_realized = reused.is_none();
    let container = match reused {
        Some(container) => container,
        None => ItemsControl::get_container_for_item_for(&host, &item, None),
    };
    // App code runs inside link_container; the map is out of class data (ADR 0003).
    link_container(&container, &item);
    slots[index] = Slot::Realized(RealizedEntry {
        item,
        container: container.clone(),
    });
    advance_run(generator, next_index, direction, slots.len());
    put_map(generator, slots, recycled);
    Some((container, is_newly_realized))
}

fn prepare_item_container_inner(
    generator: &DependencyObject,
    container: &Strong<DependencyObject>,
) {
    let Some(host) = host_of(generator) else {
        return;
    };
    let item = generator
        .class_data::<GeneratorData, _>(|data| {
            data.slots.iter().find_map(|slot| match slot {
                Slot::Realized(entry) if entry.container.ptr_eq(container) => {
                    Some(entry.item.clone())
                }
                _ => None,
            })
        })
        .flatten();
    if let Some(item) = item {
        ItemsControl::prepare_item_container(&host, container, &item);
    }
}

fn drain_generator_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    let Some(data) = object.class_data_mut::<GeneratorData, _>(|data| {
        std::mem::replace(data, empty_generator_data())
    }) else {
        return;
    };
    // At thread exit the table may already be destroyed: nothing is left to remove then.
    let _ = LINKS.try_with(|links| links.borrow_mut().retain(|(id, _)| *id != data.link));
    if let Some((items, token)) = data.items {
        ItemCollection::remove_vector_changed(&items, token);
    }
    for slot in data.slots {
        if let Slot::Realized(entry) = slot {
            out.push(entry.container);
        }
    }
    out.extend(data.recycled);
}
