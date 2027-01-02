//! The one non-generic observable vector over [`Value`] (OBJM-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/Collection.cpp
//!   winui@14364e6c src/dxaml/xcp/components/Collection/DOCollection.cpp
//!   uno@2644c82a6f src/Uno.Foundation/Collections/Internal/ObservableVector.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_Foundation_Collections/Given_ObservableVector.cs
//!
//! WinUI's `CDOCollection`/`CCollection` keep a list of `CDependencyObject*` and raise
//! `DependencyObject_OnCollectionChanged` after each mutation; Uno's `ObservableVector<T>` is
//! the same shape over a list of values, raising `CollectionChange.ItemInserted`,
//! `ItemRemoved`, `ItemChanged` and `Reset`. This is that vector in Rust: one non-generic list
//! of [`Value`] (no per-element-type instantiation, ARCHITECTURE anti-pattern 2), a list of
//! type-erased observers, and a per-vector pending queue so a mutation raised while observers
//! are dispatching is delivered after the current notification instead of recursing into the
//! observer list.
//!
//! Every mutation updates the list, releases the list borrow, then notifies a snapshot of the
//! observers; no borrow is held across an observer call.
//!
//! Dropping a value can run user code: `ForeignRef::drop` calls its release callback, and
//! releasing the last `Strong<DependencyObject>` drops the object's `ForeignSlot`. Either may
//! re-enter the collection, so a mutation moves every displaced value out of the list borrow,
//! queues its own `VectorChanged` notification, then drops the displaced value with no borrow
//! held, then dispatches. A mutation made by the release callback queues behind the outer
//! notification, so observers receive events in the order the mutations happened (the
//! notification carries an index captured before the drop, which is only valid in that order).
//! The release callback can run before the outer notification is delivered.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::fmt;
use std::rc::Rc;

use uno_base::Strong;
use uno_props::handler_nesting::{self, Listener, MAX_HANDLER_ROUNDS, Raised};
use uno_props::{CollectionSource, DependencyObject, Value};

/// The WinRT `CollectionChange` kind and `VectorChanged` callback live in `uno-props` so the
/// binding indexer seam can name them without depending on this crate (BIND-02).
pub use uno_props::{CollectionChange, VectorChangedFn};

/// Why an indexed vector operation did not apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectionError {
    /// The index is outside the range the operation accepts; nothing was mutated or raised.
    OutOfRange,
    /// The value is not of the kind this collection accepts (a `DependencyObjectCollection`
    /// accepts only [`Value::Object`], a `UIElementCollection` only UIElement-derived objects).
    TypeMismatch,
    /// The element is already the child of another element (WinUI
    /// `AG_E_MANAGED_ELEMENT_ASSOCIATED`: "Element is already the child of another element.").
    AlreadyParented,
    /// Adding the element would form a cycle: it is the collection's owner or one of the
    /// owner's ancestors (WinUI `CDOCollection::CycleCheck`).
    Cycle,
    /// The collection's owner object has been released; no parent can be assigned.
    Detached,
    /// WinUI `ArgumentException` for a structurally invalid item (`InlineCollection`
    /// rejects an `InlineUIContainer` inside a `TextBlock`).
    ArgumentException,
    /// The owner is in a live tree and this thread has no `DispatcherQueue` to raise
    /// Loaded/Unloaded from; nothing was mutated.
    NoDispatcherQueue,
}

impl fmt::Display for CollectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CollectionError::OutOfRange => f.write_str("collection index out of range"),
            CollectionError::TypeMismatch => f.write_str("value is not a DependencyObject"),
            CollectionError::AlreadyParented => {
                f.write_str("element is already the child of another element")
            }
            CollectionError::Cycle => f.write_str("element cannot be added to its own descendant"),
            CollectionError::Detached => f.write_str("collection has no live owner"),
            CollectionError::ArgumentException => {
                f.write_str("InlineUIContainer is not supported in a TextBlock")
            }
            CollectionError::NoDispatcherQueue => {
                f.write_str("no DispatcherQueue on the current thread")
            }
        }
    }
}

impl std::error::Error for CollectionError {}

#[derive(Clone, Copy)]
struct VectorObserver {
    token: u64,
    callback: VectorChangedFn,
    ctx: *mut c_void,
    listener: Listener,
}

thread_local! {
    static NEXT_TOKEN: Cell<u64> = const { Cell::new(1) };
}

/// Counts the rounds of a queue that code of the app fills again while it is worked off. A round is
/// all the entries that the round before it brought, so a thousand entries from one handler are one
/// round.
#[derive(Default)]
pub(crate) struct Rounds {
    rounds: u32,
    left_in_round: usize,
    /// The length of the queue if nothing adds to it.
    expected: usize,
    /// Entries that were answered with new ones.
    answered: u32,
    /// Loops and chains that were stopped on this thread before the first entry.
    stops: u32,
}

/// With two new entries for each one the rounds grow so fast that their number alone is no limit. The
/// number is small because a list reads the whole collection again at each change.
const MAX_ANSWERED_ENTRIES: u32 = 2_500;

impl Rounds {
    /// Call it before each entry is taken, with the length of the queue, which is not 0. `false`:
    /// the limit is reached and the loop has to end.
    pub(crate) fn go_on(&mut self, waiting: usize) -> bool {
        if self.rounds == 0 {
            self.stops = handler_nesting::stops();
        }
        if waiting > self.expected {
            self.answered += 1;
        }
        self.expected = waiting - 1;
        if self.left_in_round == 0 {
            self.rounds += 1;
            self.left_in_round = waiting;
        }
        self.left_in_round -= 1;
        // A loop inside of this one that was stopped would start again in each round.
        self.rounds <= MAX_HANDLER_ROUNDS
            && self.answered <= MAX_ANSWERED_ENTRIES
            && handler_nesting::stops() == self.stops
    }
}

/// A non-generic observable vector over [`Value`].
pub struct ObservableVector {
    items: RefCell<Vec<Value>>,
    observers: RefCell<Vec<VectorObserver>>,
    pending: RefCell<VecDeque<(CollectionChange, u32)>>,
    dispatching: Cell<bool>,
}

impl Default for ObservableVector {
    fn default() -> Self {
        Self::new()
    }
}

impl ObservableVector {
    pub fn new() -> Self {
        ObservableVector {
            items: RefCell::new(Vec::new()),
            observers: RefCell::new(Vec::new()),
            pending: RefCell::new(VecDeque::new()),
            dispatching: Cell::new(false),
        }
    }

    /// Number of items (`IObservableVector.Size`).
    pub fn size(&self) -> u32 {
        self.items.borrow().len() as u32
    }

    /// The item at `index`, cloned out of the list.
    pub fn get_at(&self, index: u32) -> Result<Value, CollectionError> {
        let items = self.items.borrow();
        let i = checked_item_index(index, items.len())?;
        Ok(items[i].clone())
    }

    /// Replaces the item at `index` and raises `ItemChanged(index)`.
    ///
    /// Like WinUI's `Vector<T>::SetAt` and Uno's indexer, `ItemChanged` is raised even when
    /// the same value is set again.
    pub fn set_at(&self, index: u32, value: Value) -> Result<(), CollectionError> {
        let displaced = {
            let mut items = self.items.borrow_mut();
            let i = checked_item_index(index, items.len())?;
            std::mem::replace(&mut items[i], value)
        };
        self.raise_after_drop(CollectionChange::ItemChanged, index, displaced);
        Ok(())
    }

    /// Inserts `value` at `index`; `index == size()` appends.
    ///
    /// An index past the end returns [`CollectionError::OutOfRange`] and raises nothing.
    pub fn insert_at(&self, index: u32, value: Value) -> Result<(), CollectionError> {
        {
            let mut items = self.items.borrow_mut();
            let i = checked_insert_index(index, items.len())?;
            items.insert(i, value);
        }
        self.raise(CollectionChange::ItemInserted, index);
        Ok(())
    }

    /// Appends `value` and returns its index.
    pub fn append(&self, value: Value) -> u32 {
        let index = {
            let mut items = self.items.borrow_mut();
            let index = items.len() as u32;
            items.push(value);
            index
        };
        self.raise(CollectionChange::ItemInserted, index);
        index
    }

    /// Removes the item at `index` and raises `ItemRemoved(index)`.
    pub fn remove_at(&self, index: u32) -> Result<(), CollectionError> {
        let displaced = {
            let mut items = self.items.borrow_mut();
            let i = checked_item_index(index, items.len())?;
            items.remove(i)
        };
        self.raise_after_drop(CollectionChange::ItemRemoved, index, displaced);
        Ok(())
    }

    /// Moves the item at `index` so it ends up at `destination`, raising nothing
    /// (`CDOCollection::MoveInternal`, DOCollection.cpp:1255-1290). Out-of-range indices are
    /// ignored.
    pub(crate) fn move_internal(&self, index: u32, destination: u32) {
        let mut items = self.items.borrow_mut();
        let (index, destination) = (index as usize, destination as usize);
        if index >= items.len() || destination >= items.len() || index == destination {
            return;
        }
        let item = items.remove(index);
        items.insert(destination, item);
    }

    /// Removes the last item and raises `ItemRemoved(size() - 1)`.
    pub fn remove_at_end(&self) -> Result<(), CollectionError> {
        let (index, displaced) = {
            let mut items = self.items.borrow_mut();
            let Some(index) = items.len().checked_sub(1) else {
                return Err(CollectionError::OutOfRange);
            };
            (index as u32, items.pop())
        };
        self.raise_after_drop(CollectionChange::ItemRemoved, index, displaced);
        Ok(())
    }

    /// Removes the first item equal to `value`, returning whether one was found.
    pub fn remove(&self, value: &Value) -> bool {
        let index = {
            let items = self.items.borrow();
            items.iter().position(|item| item == value)
        };
        match index {
            Some(index) => {
                // The index was just read from the list and no callout ran in between.
                let _ = self.remove_at(index as u32);
                true
            }
            None => false,
        }
    }

    /// Removes every item and raises `Reset(0)`.
    ///
    /// Uno's `ObservableVector.Clear` and `DependencyObjectCollection.Clear` raise `Reset`
    /// unconditionally, including on an already-empty collection.
    pub fn clear(&self) {
        let displaced = std::mem::take(&mut *self.items.borrow_mut());
        self.raise_after_drop(CollectionChange::Reset, 0, displaced);
    }

    /// The index of the first item equal to `value`, or `-1` when absent.
    pub fn index_of(&self, value: &Value) -> i32 {
        self.items
            .borrow()
            .iter()
            .position(|item| item == value)
            .map_or(-1, |i| i as i32)
    }

    /// Replaces every item and raises `Reset(0)`.
    pub fn replace_all(&self, items: Vec<Value>) {
        let displaced = std::mem::replace(&mut *self.items.borrow_mut(), items);
        self.raise_after_drop(CollectionChange::Reset, 0, displaced);
    }

    /// Registers a `VectorChanged` observer and returns its token.
    pub fn add_vector_changed(&self, callback: VectorChangedFn, ctx: *mut c_void) -> u64 {
        self.add_observer(callback, ctx, Listener::App)
    }

    fn add_observer(&self, callback: VectorChangedFn, ctx: *mut c_void, listener: Listener) -> u64 {
        let token = NEXT_TOKEN.with(|c| {
            let token = c.get();
            c.set(token.wrapping_add(1));
            token
        });
        self.observers.borrow_mut().push(VectorObserver {
            token,
            callback,
            ctx,
            listener,
        });
        token
    }

    /// Removes the observer registered under `token`.
    pub fn remove_vector_changed(&self, token: u64) {
        self.observers.borrow_mut().retain(|o| o.token != token);
    }

    /// Moves every item out without raising a notification (class-data release).
    pub(crate) fn drain_items(&self) -> Vec<Value> {
        std::mem::take(&mut *self.items.borrow_mut())
    }

    /// Queues one notification and drains the queue when this vector is not already
    /// dispatching. A mutation made by an observer queues its notification behind the current
    /// one; the outer dispatch delivers it after the current observer loop finishes.
    fn raise(&self, change: CollectionChange, index: u32) {
        self.pending.borrow_mut().push_back((change, index));
        self.drain_pending();
    }

    /// Queues the notification for a mutation that displaced `displaced`, drops it with no
    /// borrow held, then drains. A mutation made by the displaced value's release callback
    /// queues behind this notification, so observers receive events in mutation order.
    fn raise_after_drop<T>(&self, change: CollectionChange, index: u32, displaced: T) {
        self.pending.borrow_mut().push_back((change, index));
        drop(displaced);
        self.drain_pending();
    }

    fn drain_pending(&self) {
        if self.dispatching.replace(true) {
            return;
        }
        let mut rounds = Rounds::default();
        loop {
            let waiting = self.pending.borrow().len();
            if waiting == 0 {
                break;
            }
            if !rounds.go_on(waiting) {
                return self.stop_loop();
            }
            let Some((change, index)) = self.pending.borrow_mut().pop_front() else {
                break;
            };
            let snapshot: Vec<VectorObserver> = self.observers.borrow().clone();
            for observer in &snapshot {
                self.notify(observer, change, index, observer.listener);
            }
        }
        self.dispatching.set(false);
    }

    /// Returns whether the observer changed the collection.
    fn notify(&self, observer: &VectorObserver, change: CollectionChange, index: u32, listener: Listener) -> bool {
        // An observer removed during an earlier callback of this dispatch does not receive the
        // notification.
        let registered = self.observers.borrow().iter().any(|o| o.token == observer.token);
        let before = self.pending.borrow().len();
        // A callback can change a different vector before this one drains. Bindings and
        // controls share this list, including the final Reset during a quiet transfer.
        if registered
            && let Some(_nested) = handler_nesting::enter(
                Raised::Text("The observers of VectorChanged keep changing other collections."),
                observer.callback as usize,
                observer.ctx.addr(),
                None,
                listener,
            )
        {
            (observer.callback)(observer.ctx, change, index);
        }
        self.pending.borrow().len() > before
    }

    /// Ends a loop of observers that answer each change with another one. One Reset stands for all
    /// the changes that still wait, and it tells every observer to read the collection again. An
    /// observer that changes the collection even then does not get another one; all the others get
    /// it again after that, so the last thing that a list sees is the final state.
    fn stop_loop(&self) {
        let quiet = handler_nesting::without_app_listeners();
        handler_nesting::loop_stopped(
            None,
            Raised::Text(
                "An observer of a collection changes it again at each change without an end, so the last \
                 changes came as one reset.",
            ),
        );
        let mut observers: Vec<VectorObserver> = self.observers.borrow().clone();
        loop {
            let count = observers.len();
            // The source owes its observers a final Reset, even in the quiet pass. A
            // list mirroring that Reset into its own Items still calls its framework
            // listeners, but an app observer there cannot change this source again.
            observers.retain(|observer| !self.notify(observer, CollectionChange::Reset, 0, Listener::Framework));
            if observers.len() == count {
                break;
            }
        }
        self.pending.borrow_mut().clear();
        self.dispatching.set(false);
        // Last, because the app hears of the stop now and may change the collection.
        drop(quiet);
    }
}

impl CollectionSource for ObservableVector {
    fn size(&self) -> u32 {
        ObservableVector::size(self)
    }

    fn get_at(&self, index: u32) -> Option<Value> {
        ObservableVector::get_at(self, index).ok()
    }

    fn set_at(&self, index: u32, value: Value) -> bool {
        ObservableVector::set_at(self, index, value).is_ok()
    }

    fn add_vector_changed(&self, callback: VectorChangedFn, ctx: *mut c_void) -> u64 {
        ObservableVector::add_vector_changed(self, callback, ctx)
    }

    fn add_framework_vector_changed(&self, callback: VectorChangedFn, ctx: *mut c_void) -> u64 {
        self.add_observer(callback, ctx, Listener::Framework)
    }

    fn remove_vector_changed(&self, token: u64) {
        ObservableVector::remove_vector_changed(self, token)
    }
}

fn checked_item_index(index: u32, len: usize) -> Result<usize, CollectionError> {
    let i = index as usize;
    if i < len {
        Ok(i)
    } else {
        Err(CollectionError::OutOfRange)
    }
}

fn checked_insert_index(index: u32, len: usize) -> Result<usize, CollectionError> {
    let i = index as usize;
    if i <= len {
        Ok(i)
    } else {
        Err(CollectionError::OutOfRange)
    }
}

/// The [`ObservableVector`] stored in a collection object's `class_data` slot.
///
/// Cloning the `Rc` releases the `class_data` borrow before any vector operation, so a
/// `VectorChanged` observer can call back into the collection without hitting a borrow panic.
pub(crate) fn class_data_vector(object: &DependencyObject) -> Option<Rc<ObservableVector>> {
    object.class_data::<Rc<ObservableVector>, _>(Rc::clone)
}

/// `ClassVTable::collection` hook for a collection whose `class_data` is directly an
/// `Rc<ObservableVector>` (DependencyObjectCollection, ItemCollection).
pub(crate) fn class_data_collection(object: &DependencyObject) -> Option<Rc<dyn CollectionSource>> {
    class_data_vector(object).map(|vector| vector as Rc<dyn CollectionSource>)
}

/// Wraps a vector owned inside a class-specific data struct as the type-erased collection seam.
pub(crate) fn as_collection_source(vector: &Rc<ObservableVector>) -> Rc<dyn CollectionSource> {
    Rc::clone(vector) as Rc<dyn CollectionSource>
}

/// `ClassVTable::drain_class_data` hook shared by the collection classes: moves the owned
/// `Value::Object` items into the release worklist so they are released iteratively.
pub(crate) fn drain_vector_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    let Some(vector) = class_data_vector(object) else {
        return;
    };
    for value in vector.drain_items() {
        if let Value::Object(inner) = value {
            out.push(inner);
        }
    }
}
