//! The `RecyclePool` attached properties: `PoolInstance` on a `DataTemplate`, `ReuseKey` and
//! `OriginTemplate` on a recycled element (LAYT-04, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/RecyclePoolFactory.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/RecyclePool.Properties.cs
//!
//! WinUI registers three attached dependency properties on first use
//! (`RecyclePool::EnsureProperties`) and reads them through the `RecyclePool` statics
//! (`GetPoolInstance`/`SetPoolInstance`, `GetReuseKey`/`SetReuseKey`,
//! `GetOriginTemplate`/`SetOriginTemplate`). The API model has no property index for them, so
//! the port keeps them in one side table keyed weakly by the target object. A dead target's
//! entry is dropped the next time the table is written. `OriginTemplate` is held weakly: the
//! pool (strong from its template) holds the element, so a strong back-reference to the
//! template would keep both alive forever (no tracker/GC here, T-07-12).

use std::cell::RefCell;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_props::DependencyObject;

enum Slot {
    /// `PoolInstance` (on a `DataTemplate`).
    PoolInstance(Strong<DependencyObject>),
    /// `ReuseKey` (on an element).
    ReuseKey(Rc<str>),
    /// `OriginTemplate` (on an element).
    OriginTemplate(Weak<DependencyObject>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    PoolInstance,
    ReuseKey,
    OriginTemplate,
}

impl Slot {
    fn kind(&self) -> Kind {
        match self {
            Slot::PoolInstance(_) => Kind::PoolInstance,
            Slot::ReuseKey(_) => Kind::ReuseKey,
            Slot::OriginTemplate(_) => Kind::OriginTemplate,
        }
    }
}

struct Entry {
    /// The target's address; unique while `target` (which keeps the allocation) is held.
    addr: usize,
    target: Weak<DependencyObject>,
    slot: Slot,
}

thread_local! {
    // ponytail: linear scan; a hash map keyed by address if pools grow to thousands of entries.
    // Never dropped at thread exit (the 07-34 teardown-order bug): `PoolInstance` holds the pool
    // strongly, and a pool still holding bound elements would drop them from a TLS destructor
    // after the binding engine's own thread-locals are gone (TLS drop panic, 07-30). Entries are
    // still pruned and dropped on every write during the thread's life.
    static ATTACHED: std::mem::ManuallyDrop<RefCell<Vec<Entry>>> =
        const { std::mem::ManuallyDrop::new(RefCell::new(Vec::new())) };
}

/// Lets go of every pool, for an app that ends: a template can live on with its theme.
pub(crate) fn clear() {
    drop(ATTACHED.with(|table| table.take()));
}

fn addr(object: &DependencyObject) -> usize {
    std::ptr::from_ref(object).addr()
}

fn read<R>(object: &DependencyObject, f: impl Fn(&Slot) -> Option<R>) -> Option<R> {
    let addr = addr(object);
    ATTACHED.with(|table| {
        table
            .borrow()
            .iter()
            .filter(|entry| entry.addr == addr)
            .find_map(|entry| f(&entry.slot))
    })
}

/// Replaces (or with `None`, clears) `object`'s `kind` slot.
fn write(object: &DependencyObject, kind: Kind, value: Option<Slot>) {
    let addr = addr(object);
    let removed: Vec<Entry> = ATTACHED.with(|table| {
        let mut table = table.borrow_mut();
        let (removed, kept): (Vec<Entry>, Vec<Entry>) =
            std::mem::take(&mut *table).into_iter().partition(|entry| {
                (entry.addr == addr && entry.slot.kind() == kind)
                    || entry.target.upgrade().is_none()
            });
        *table = kept;
        if let Some(slot) = value {
            table.push(Entry {
                addr,
                target: Weak::from_ref(object),
                slot,
            });
        }
        removed
    });
    // Released after the table borrow ends: dropping a pool may drop elements.
    drop(removed);
}

/// `RecyclePool::GetPoolInstance(dataTemplate)` (RecyclePoolFactory.cpp:46-54).
pub(crate) fn get_pool_instance(template: &DependencyObject) -> Option<Strong<DependencyObject>> {
    read(template, |slot| match slot {
        Slot::PoolInstance(pool) => Some(pool.clone()),
        _ => None,
    })
}

/// `RecyclePool::SetPoolInstance(dataTemplate, value)` (RecyclePoolFactory.cpp:56-64).
pub(crate) fn set_pool_instance(
    template: &DependencyObject,
    pool: Option<&Strong<DependencyObject>>,
) {
    write(template, Kind::PoolInstance, pool.cloned().map(Slot::PoolInstance));
}

/// `RecyclePool::GetReuseKey(element)` (RecyclePoolFactory.cpp:18-21): `""` when unset.
pub(crate) fn get_reuse_key(element: &DependencyObject) -> String {
    read(element, |slot| match slot {
        Slot::ReuseKey(key) => Some(key.to_string()),
        _ => None,
    })
    .unwrap_or_default()
}

/// `RecyclePool::SetReuseKey(element, value)` (RecyclePoolFactory.cpp:23-26).
pub(crate) fn set_reuse_key(element: &DependencyObject, key: &str) {
    write(element, Kind::ReuseKey, Some(Slot::ReuseKey(Rc::from(key))));
}

/// `RecyclePool::GetOriginTemplate(element)` (RecyclePoolFactory.cpp:67-70).
pub(crate) fn get_origin_template(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    read(element, |slot| match slot {
        Slot::OriginTemplate(template) => template.upgrade(),
        _ => None,
    })
}

/// `RecyclePool::SetOriginTemplate(element, value)` (RecyclePoolFactory.cpp:72-75).
pub(crate) fn set_origin_template(element: &DependencyObject, template: &DependencyObject) {
    write(
        element,
        Kind::OriginTemplate,
        Some(Slot::OriginTemplate(Weak::from_ref(template))),
    );
}
