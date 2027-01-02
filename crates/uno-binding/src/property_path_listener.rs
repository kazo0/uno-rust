//! `PropertyPathListener`: evaluates a parsed path against a source and reports every change
//! (BIND-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPath.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPath.h
//!
//! The listener walks the steps with [`crate::property_path_step::evaluate_path`], holding one
//! subscription per reached step. Any notification (property, attached property or collection)
//! drops the subscriptions and re-walks from the root, so a change to an intermediate source
//! re-subscribes the child chain. Every notification is delivered in mutation order without
//! coalescing; a change raised while the listener is dispatching (a re-entrant set from the
//! consumer's callback) is queued and delivered after the current callback returns. WinUI drops
//! such a change. Queueing it means that a callback which always answers with another change would
//! never come to an end, so that loop is stopped (`uno_props::handler_nesting`) after one last
//! delivery that no listener of the app hears of.
//!
//! No `RefCell` borrow is held across a source call or the consumer callback (ADR 0003): the
//! root and subscriptions are moved out of the state cell before evaluation and the callback
//! runs after the new state is stored.
//!
//! The listener's context is a small integer id looked up in a thread-local registry, so the
//! C-ABI callbacks it hands to sources never dereference a raw pointer.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::ffi::c_void;
use std::rc::{Rc, Weak};

use smallvec::SmallVec;
use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, declaring_type};
use uno_props::handler_nesting::{self, Listener, MAX_HANDLER_ROUNDS, Raised};
use uno_props::{CollectionChange, DependencyObject, Value, VectorChangedFn};

use crate::bindable_object::{BindingSource, HeldSource, PropertyChangeFn, SourceError};
use crate::property_path_parser::{PathParseError, PathStep, parse};
use crate::property_path_step::{Subscription, evaluate_path, leaf_property, set_leaf};

/// Consumer callback: `value` is the leaf value, or `None` when the path is unset (missing
/// property, out-of-range index, null intermediate source). A plain function pointer (never a
/// stored closure, PROJECT.md binary-size rule); the borrow is valid only for the call.
pub type ListenerCallbackFn = fn(ctx: *mut c_void, value: Option<&Value>);

/// Deliveries that were answered with another change before a loop is stopped. With two or more
/// changes in each answer the rounds grow so fast that their number alone is no limit.
const MAX_ANSWERED_DELIVERIES: u32 = 10_000;

struct ListenerState {
    root: Option<HeldSource>,
    subscriptions: Vec<Subscription>,
    value: Option<Value>,
    broken: Option<String>,
    dispatching: bool,
    pending: u32,
    /// Stop count when this listener last gave up replaying changes.
    stopped_at: u32,
    /// Start of the drain in which this listener is queued or delivering its final value.
    scheduled_in: Option<u32>,
}

thread_local! {
    static LISTENERS: RefCell<BTreeMap<u64, Weak<PropertyPathListener>>> =
        const { RefCell::new(BTreeMap::new()) };
    static NEXT_LISTENER: Cell<u64> = const { Cell::new(1) };
    // A final transfer can reach an inner listener that has already returned from its drain.
    // Keep the original stop count and share one recovery budget across the whole chain.
    static DRAIN: Cell<Option<(u32, u32)>> = const { Cell::new(None) };
    // Thread end: the queue only holds integer registry keys, never a source or callback.
    static FINAL_TRANSFERS: RefCell<VecDeque<u64>> = const { RefCell::new(VecDeque::new()) };
}

struct OutermostDrain;

impl Drop for OutermostDrain {
    fn drop(&mut self) {
        DRAIN.set(None);
        if std::thread::panicking() {
            FINAL_TRANSFERS.with_borrow_mut(VecDeque::clear);
        }
    }
}

extern "C" fn property_changed(ctx: *mut c_void) {
    notify_listener(ctx);
}

extern "C" fn collection_changed(ctx: *mut c_void, _change: CollectionChange, _index: u32) {
    notify_listener(ctx);
}

fn notify_listener(ctx: *mut c_void) {
    let id = ctx as usize as u64;
    let listener = LISTENERS.with(|listeners| {
        listeners
            .borrow()
            .get(&id)
            .and_then(Weak::upgrade)
    });
    if let Some(listener) = listener {
        listener.source_changed();
    }
}

/// Evaluates a parsed binding path against a source and reports every change.
pub struct PropertyPathListener {
    id: u64,
    steps: SmallVec<[PathStep; 4]>,
    callback: ListenerCallbackFn,
    ctx: *mut c_void,
    state: RefCell<ListenerState>,
}

impl PropertyPathListener {
    /// Creates a listener for `steps`. Call [`PropertyPathListener::start`] (or
    /// [`PropertyPathListener::set_source`]) to subscribe it to a source.
    pub fn new(
        steps: SmallVec<[PathStep; 4]>,
        callback: ListenerCallbackFn,
        ctx: *mut c_void,
    ) -> Rc<Self> {
        let id = NEXT_LISTENER.with(|next| {
            let id = next.get();
            next.set(id.wrapping_add(1));
            id
        });
        let listener = Rc::new(PropertyPathListener {
            id,
            steps,
            callback,
            ctx,
            state: RefCell::new(ListenerState {
                root: None,
                subscriptions: Vec::new(),
                value: None,
                broken: None,
                dispatching: false,
                pending: 0,
                stopped_at: 0,
                scheduled_in: None,
            }),
        });
        LISTENERS.with(|listeners| {
            listeners.borrow_mut().insert(id, Rc::downgrade(&listener));
        });
        listener
    }

    /// Parses `path` and creates a listener for it (a malformed path is a typed error).
    pub fn from_path(
        path: &str,
        callback: ListenerCallbackFn,
        ctx: *mut c_void,
    ) -> Result<Rc<Self>, PathParseError> {
        Ok(Self::new(parse(path)?, callback, ctx))
    }

    /// The path's steps.
    pub fn steps(&self) -> &[PathStep] {
        &self.steps
    }

    /// The last value the listener delivered (`None` when the path was unset).
    pub fn value(&self) -> Option<Value> {
        self.state.borrow().value.clone()
    }

    /// Why the last evaluation did not reach the leaf, when a step named a property its source
    /// does not have (WinUI path error); `None` for a full path or a null intermediate.
    pub fn broken_reason(&self) -> Option<String> {
        self.state.borrow().broken.clone()
    }

    /// The current root source.
    pub fn source(&self) -> Option<BindingSource> {
        self.state.borrow().root.as_ref().and_then(HeldSource::get)
    }

    /// Writes `value` to the path's leaf on the current source (`PropertyPathListener::SetValue`).
    /// The source's change notification re-evaluates the listener as usual.
    pub fn set_value(&self, value: Value) -> Result<(), SourceError> {
        let root = self.source().ok_or(SourceError::Unsupported)?;
        set_leaf(&root, &self.steps, value)
    }

    /// The leaf's dependency property when the leaf source is a dependency object
    /// (`GetLeafType`).
    pub fn leaf_property(&self) -> Option<PropertyIndex> {
        let root = self.source()?;
        leaf_property(&root, &self.steps)
    }

    /// Sets (or clears) the root source, re-subscribes and delivers the current value.
    pub fn set_source(self: &Rc<Self>, source: Option<BindingSource>) {
        self.set_root(source.map(HeldSource::Strong));
    }

    /// [`PropertyPathListener::set_source`] for a source that must not be kept alive by the
    /// listener (`RelativeSource` Self and TemplatedParent).
    pub(crate) fn set_source_weak(self: &Rc<Self>, source: &Strong<DependencyObject>) {
        self.set_root(Some(HeldSource::weak(source)));
    }

    fn set_root(self: &Rc<Self>, root: Option<HeldSource>) {
        self.state.borrow_mut().root = root;
        self.source_changed();
    }

    /// Subscribes the listener to `source` and delivers the current value.
    pub fn start(self: &Rc<Self>, source: BindingSource) {
        self.set_source(Some(source));
    }

    /// Unsubscribes from the current source and clears the held value without delivering.
    pub fn stop(&self) {
        let subscriptions = {
            let mut state = self.state.borrow_mut();
            state.root = None;
            state.value = None;
            state.broken = None;
            std::mem::take(&mut state.subscriptions)
        };
        for subscription in subscriptions {
            subscription.unsubscribe();
        }
    }

    fn source_changed(self: &Rc<Self>) {
        {
            let mut state = self.state.borrow_mut();
            if state.dispatching {
                // A source changed from inside our callback: queue it so notifications are
                // delivered in mutation order without dropping or merging any of them.
                state.pending += 1;
                return;
            }
            // A parent can write a stopped child's source hundreds of times in
            // its last transfer. Read the final value once after the parent returns.
            if let Some((start, remaining)) = DRAIN.get()
                && state.stopped_at > start
            {
                if state.scheduled_in != Some(start) && remaining > 0 {
                    DRAIN.set(Some((start, remaining - 1)));
                    state.scheduled_in = Some(start);
                    FINAL_TRANSFERS.with_borrow_mut(|queue| queue.push_back(self.id));
                }
                return;
            }
            state.dispatching = true;
        }
        // Keep the last handler alive until the drain is clear. The report handler may itself
        // write the source, which starts an independent chain.
        let stops = handler_nesting::stops();
        let _delivery = match DRAIN.get() {
            Some(_) => self.drain(stops),
            None => {
                DRAIN.set(Some((stops, MAX_ANSWERED_DELIVERIES)));
                let _outermost = OutermostDrain;
                let delivery = self.drain(stops);
                if handler_nesting::stops() != stops {
                    let _quiet = handler_nesting::without_app_listeners();
                    Self::finish_transfers();
                }
                delivery
            }
        };
    }

    fn finish_transfers() {
        // Keep the queue unborrowed and the listener marked during its own callback.
        // A later callback may correct its source again within the shared budget.
        while let Some(id) = FINAL_TRANSFERS.with_borrow_mut(VecDeque::pop_front) {
            let listener = LISTENERS.with_borrow(|all| all.get(&id).and_then(Weak::upgrade));
            if let Some(listener) = listener {
                listener.reevaluate_and_deliver();
                listener.state.borrow_mut().scheduled_in = None;
            }
        }
    }

    fn drain(self: &Rc<Self>, stops: u32) -> Option<handler_nesting::Nested> {
        // A round is all the changes that the round before it brought. Changes are no measure: an
        // honest callback may make a thousand at once.
        let (mut rounds, mut left_in_round, mut answered) = (0, 0, 0);
        loop {
            let before = self.state.borrow().pending;
            let delivery = self.reevaluate_and_deliver();
            let mut state = self.state.borrow_mut();
            if state.pending > before {
                answered += 1;
            }
            if left_in_round == 0 {
                if state.pending == 0 {
                    state.dispatching = false;
                    return delivery;
                }
                left_in_round = std::mem::take(&mut state.pending);
                rounds += 1;
            }
            left_in_round -= 1;
            if rounds > MAX_HANDLER_ROUNDS
                || answered > MAX_ANSWERED_DELIVERIES
                || handler_nesting::stops() != stops
            {
                drop(state);
                self.stop_loop();
                return delivery;
            }
        }
    }

    /// Ends a loop that the app starts again at every delivery: what still waits is dropped, and the
    /// last value goes through once more without a listener of the app, so that the target of a
    /// binding is equal to its source.
    fn stop_loop(self: &Rc<Self>) {
        // The source itself is known when the path has one step only.
        let object = match self.source() {
            Some(BindingSource::Object(object)) if self.steps.len() == 1 => Some(object),
            _ => None,
        };
        let raised = self.leaf_property().and_then(|property| {
            let ty = object.as_ref().map(|object| object.type_index()).or_else(|| declaring_type(property))?;
            Some(Raised::Property { ty, property })
        });
        let quiet = handler_nesting::without_app_listeners();
        handler_nesting::loop_stopped(
            object.as_deref(),
            raised.unwrap_or(Raised::Text("The source of a binding changes again at each delivery, so it was stopped.")),
        );
        self.state.borrow_mut().stopped_at = handler_nesting::stops();
        let _delivery = self.reevaluate_and_deliver();
        Self::finish_transfers();
        {
            let mut state = self.state.borrow_mut();
            state.pending = 0;
            state.dispatching = false;
        }
        // A report must only run after this listener can accept another change.
        drop(quiet);
    }

    fn reevaluate_and_deliver(self: &Rc<Self>) -> Option<handler_nesting::Nested> {
        let (root, old_subscriptions) = {
            let mut state = self.state.borrow_mut();
            (state.root.clone(), std::mem::take(&mut state.subscriptions))
        };
        for subscription in old_subscriptions {
            subscription.unsubscribe();
        }

        let mut subscriptions = Vec::new();
        let mut broken = None;
        let value = match &root {
            Some(root) => evaluate_path(
                root,
                &self.steps,
                self.id as usize as *mut c_void,
                property_changed as PropertyChangeFn,
                collection_changed as VectorChangedFn,
                &mut subscriptions,
                &mut broken,
            ),
            None => None,
        };

        {
            let mut state = self.state.borrow_mut();
            state.subscriptions = subscriptions;
            state.value = value.clone();
            state.broken = broken;
        }

        let nested = handler_nesting::enter(
            Raised::Text("The handlers of PropertyPath keep calling each other."),
            self.callback as usize,
            self.ctx.addr(),
            None,
            Listener::Framework,
        )?;
        (self.callback)(self.ctx, value.as_ref());
        Some(nested)
    }
}

impl Drop for PropertyPathListener {
    fn drop(&mut self) {
        // At thread exit the registry may already be destroyed; there is nothing to clean up
        // then, and panicking here aborts the process.
        let _ = LISTENERS.try_with(|listeners| {
            listeners.borrow_mut().remove(&self.id);
        });
        let subscriptions = std::mem::take(&mut self.state.get_mut().subscriptions);
        for subscription in subscriptions {
            subscription.unsubscribe();
        }
    }
}
