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
//! existing container for a realized item (`isNewlyRealized = false`) or asks the host
//! (`IGeneratorHost::GetContainerForItem`) for a container, links it to the item
//! (`LinkContainerToItem` `:2093-2123`) and realizes the slot. `PrepareItemContainer` (`:276-297`)
//! runs the host's `PrepareContainerForItemOverride` once the container is in the tree.
//!
//! Realized entries are taken out of the generator's class data before any host callout (ADR
//! 0003): `PrepareContainerForItemOverride`, `GetContainerForItemOverride` and
//! `ClearContainerForItemOverride` run app code, so no `RefCell` borrow is held across them.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_DATACONTEXT, TYPE_ITEMCONTAINERGENERATOR};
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

/// The generator's state in its `class_data` slot.
struct GeneratorData {
    link: u64,
    host: Option<Weak<DependencyObject>>,
    slots: Vec<Slot>,
    recycled: Vec<Strong<DependencyObject>>,
    run: Option<GeneratorRun>,
    busy: bool,
    pending: VecDeque<(CollectionChange, u32)>,
}

fn empty_generator_data() -> GeneratorData {
    GeneratorData {
        link: 0,
        host: None,
        slots: Vec::new(),
        recycled: Vec::new(),
        run: None,
        busy: false,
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
fn link_container(
    host: &DependencyObject,
    container: &Strong<DependencyObject>,
    item: &Value,
) {
    let own = matches!(item, Value::Object(object) if object.ptr_eq(container));
    if own {
        return;
    }
    let _ = host;
    if uno_meta::metadata_api::is_assignable_from(
        TypeIndex(uno_meta::tables::TYPE_FRAMEWORKELEMENT),
        container.type_index(),
    ) {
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
        generator.set_class_data(GeneratorData {
            link,
            host: Some(host.downgrade()),
            slots: (0..count).map(|_| Slot::Unrealized).collect(),
            recycled: Vec::new(),
            run: None,
            busy: false,
            pending: VecDeque::new(),
        });
        generator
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
        let host = host_of(generator)?;
        loop {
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
            link_container(&host, &container, &item);
            slots[index] = Slot::Realized(RealizedEntry {
                item,
                container: container.clone(),
            });
            advance_run(generator, next_index, direction, slots.len());
            put_map(generator, slots, recycled);
            return Some((container, is_newly_realized));
        }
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

fn drain_generator_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    let Some(data) = object.class_data_mut::<GeneratorData, _>(|data| {
        std::mem::replace(data, empty_generator_data())
    }) else {
        return;
    };
    LINKS.with(|links| links.borrow_mut().retain(|(id, _)| *id != data.link));
    for slot in data.slots {
        if let Slot::Realized(entry) = slot {
            out.push(entry.container);
        }
    }
    out.extend(data.recycled);
}
