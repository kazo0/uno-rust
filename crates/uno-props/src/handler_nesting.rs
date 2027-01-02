//! The guard against handlers of an app that start each other without an end (OBJM-10).
//!
//! WinUI has no such guard: where it raises an event in the call, two handlers that undo each
//! other fill the stack and end the process. Here every place that calls code of the app asks
//! [`enter`] first. A chain without an end calls handlers that are running already, so at a limit
//! exactly those are left out. From then on, until the outermost handler has returned, no handler
//! that is running already is called again: every way back through the chain ends at once. A
//! handler with two writes would otherwise mean 2^250 calls.
//!
//! What is never refused: a write of a property and the hook of a built-in class. A listener of
//! the framework ([`Listener::Framework`], for example a binding) is refused only when the hard
//! room above the limits is used up, so a control and a binding hear of every change of the chain.
//!
//! A stop writes a diagnostic record at once. The app hears of it when the outermost handler has
//! returned, because its report handler is code of the app too.
//!
//! All state is in `Cell`s without a destructor: handlers also run while a thread ends.

use std::cell::Cell;
use std::io::Write;
use std::marker::PhantomData;

use uno_meta::metadata_api::{PropertyIndex, TypeIndex, TypeRef, bases, property_info, type_info};

use crate::class_vtable::ClassVTable;
use crate::dependency_object::DependencyObject;
use crate::diagnostics::{DiagnosticKind, record_always};
use crate::events::EventIndex;

/// Nested handlers at which a chain is stopped: the number of WinUI's layout limit
/// (`LayoutManager.h:151`).
pub const MAX_NESTED_HANDLERS: usize = 250;

/// Stack in use at which a chain is stopped. The main thread has 1 MiB on Windows.
pub const MAX_HANDLER_STACK_BYTES: usize = 512 * 1024;

/// Levels above [`MAX_NESTED_HANDLERS`] for handlers that are not part of the chain.
pub const HARD_LEVELS: usize = 50;

/// Stack above [`MAX_HANDLER_STACK_BYTES`] for handlers that are not part of the chain.
pub const HARD_BYTES: usize = 128 * 1024;

/// Rounds of a loop that starts again because of code of the app; then its owner gives up and
/// calls [`loop_stopped`].
pub const MAX_HANDLER_ROUNDS: u32 = 250;

/// Handlers that are still called between a stop and the return of the outermost handler.
const MAX_CALLS_AFTER_STOP: u32 = 10_000;

const MAX_LEVELS: usize = MAX_NESTED_HANDLERS + HARD_LEVELS;

/// What called the handlers, by ids only: the report never shows a value of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Raised {
    /// An event of an object of this type.
    Event { ty: TypeIndex, event: EventIndex },
    /// A change of a property of an object of this type.
    Property { ty: TypeIndex, property: PropertyIndex },
    /// A sentence that names the cause, for a place that has neither.
    Text(&'static str),
}

/// Who listens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listener {
    /// Code of the app.
    App,
    /// A binding or another listener that belongs to the port.
    Framework,
}

/// Gets the text of a stop and returns whether the app handled the error.
type Reporter = fn(&str) -> bool;

/// The addresses of a handler, its context and its sender.
type Running = (usize, usize, usize);

struct State {
    /// The highest address of a local that this thread ever showed. All targets grow downwards.
    top: Cell<usize>,
    /// Handlers that are running.
    level: Cell<usize>,
    /// What they are.
    running: [Cell<Running>; MAX_LEVELS],
    /// From the first refusal until the outermost handler returns.
    stopped: Cell<bool>,
    calls_after_stop: Cell<u32>,
    /// The cause that the app hears of when the outermost handler has returned.
    pending: Cell<Option<Raised>>,
    /// [`Quiet`] values that live.
    quiet: Cell<u32>,
    /// The app is hearing of a stop right now.
    reporting: Cell<bool>,
    reporter: Cell<Option<Reporter>>,
    stops: Cell<u32>,
    deepest_level: Cell<usize>,
    deepest_bytes: Cell<usize>,
}

thread_local! {
    static STATE: State = const {
        State {
            top: Cell::new(0),
            level: Cell::new(0),
            running: [const { Cell::new((0, 0, 0)) }; MAX_LEVELS],
            stopped: Cell::new(false),
            calls_after_stop: Cell::new(0),
            pending: Cell::new(None),
            quiet: Cell::new(0),
            reporting: Cell::new(false),
            reporter: Cell::new(None),
            stops: Cell::new(0),
            deepest_level: Cell::new(0),
            deepest_bytes: Cell::new(0),
        }
    };
}

impl State {
    fn stack_used(&self) -> usize {
        let local = 0_u8;
        let here = std::ptr::from_ref(&local).addr();
        if here > self.top.get() {
            self.top.set(here);
        }
        self.top.get() - here
    }

    /// The level, the stack in use, whether a [`Quiet`] lives and whether a stop is on.
    #[inline(always)]
    fn now(&self) -> (usize, usize, bool, bool) {
        (self.level.get(), self.stack_used(), self.quiet.get() > 0, self.stopped.get())
    }

    #[inline(always)]
    fn push(&self, level: usize, handler: Running, used: usize) {
        self.running[level].set(handler);
        self.level.set(level + 1);
        if level >= self.deepest_level.get() {
            self.deepest_level.set(level + 1);
        }
        if used > self.deepest_bytes.get() {
            self.deepest_bytes.set(used);
        }
    }

    fn is_running(&self, handler: Running) -> bool {
        self.running[..self.level.get()].iter().any(|running| running.get() == handler)
    }

    /// Whether the handler may be called although a stop is on or a limit is reached.
    #[cold]
    #[inline(never)]
    fn may_call(
        &self,
        raised: Raised,
        handler: Running,
        sender: Option<&DependencyObject>,
        listener: Listener,
        used: usize,
    ) -> bool {
        let level = self.level.get();
        let stopped = self.stopped.get();
        let calls = self.calls_after_stop.get();
        if level >= MAX_LEVELS
            || used > MAX_HANDLER_STACK_BYTES + HARD_BYTES
            || calls >= MAX_CALLS_AFTER_STOP
            || listener == Listener::App && self.is_running(handler)
        {
            if !stopped {
                self.stopped.set(true);
                self.stop(raised, sender);
            }
            return false;
        }
        if stopped && level > 0 {
            self.calls_after_stop.set(calls + 1);
        } else if stopped {
            // The handler that was refused had no other one above it that could end the stop.
            self.stopped.set(false);
        }
        true
    }

    /// Writes the record, and keeps the cause for the app: one for each outermost call, and none
    /// for a stop inside the report itself.
    fn stop(&self, raised: Raised, target: Option<&DependencyObject>) {
        self.stops.set(self.stops.get() + 1);
        if !self.reporting.get() && self.pending.get().is_none() {
            self.pending.set(Some(raised));
        }
        let property = match raised {
            Raised::Property { property, .. } => Some(property),
            _ => None,
        };
        let record = |target: &DependencyObject| {
            record_always(DiagnosticKind::HandlersStopped, target, property, &name(raised), &text(raised));
        };
        match target {
            Some(target) => record(target),
            None => {
                static NO_CLASS: ClassVTable = ClassVTable::EMPTY;
                record(&DependencyObject::new(&NO_CLASS));
            }
        }
    }
}

/// A handler is running. Dropping it says that the handler has returned.
#[must_use = "the handler counts as running until this value is dropped"]
#[derive(Debug)]
pub struct Nested {
    _not_send: PhantomData<*const ()>,
}

/// Asks whether a handler may be called; `None` means: leave it out and go on. `handler` and `ctx`
/// are the addresses of its function and of its context.
///
/// Every event and every observed change passes here, so the code that decides at a limit stands
/// apart ([`State::may_call`]).
#[inline]
pub fn enter(
    raised: Raised,
    handler: usize,
    ctx: usize,
    sender: Option<&DependencyObject>,
    listener: Listener,
) -> Option<Nested> {
    #[cfg(debug_assertions)]
    look_for_open_borrow(raised);
    let (level, used, quiet, stopped) = STATE.with(State::now);
    if quiet && listener == Listener::App {
        return None;
    }
    let running = (handler, ctx, sender.map_or(0, |sender| std::ptr::from_ref(sender).addr()));
    if (stopped || level >= MAX_NESTED_HANDLERS || used > MAX_HANDLER_STACK_BYTES)
        && !STATE.with(|state| state.may_call(raised, running, sender, listener, used))
    {
        return None;
    }
    STATE.with(|state| state.push(level, running, used));
    Some(Nested { _not_send: PhantomData })
}

/// A handler may come back to the object whose state is borrowed, and a second borrow ends the app.
/// This finds it in every test, also where no second borrow happens. Take the value out of the closure
/// first, and then call.
#[cfg(debug_assertions)]
fn look_for_open_borrow(raised: Raised) {
    if let Some(state) = crate::dependency_object::open_accessor()
        && !std::thread::panicking()
    {
        panic!("uno: handler runs with an open borrow of {state}: {}", name(raised));
    }
}

impl Drop for Nested {
    fn drop(&mut self) {
        let outermost = STATE.with(|state| {
            let level = state.level.get() - 1;
            state.level.set(level);
            if level == 0 && state.stopped.get() {
                state.stopped.set(false);
                state.calls_after_stop.set(0);
            }
            level == 0 && state.pending.get().is_some()
        });
        if outermost {
            report();
        }
    }
}

/// A loop that code of the app starts again and again gave up after [`MAX_HANDLER_ROUNDS`]. Writes
/// the record and tells the app, at once or when the outermost handler has returned. Other
/// handlers go on. Call it with no borrow open.
pub fn loop_stopped(target: Option<&DependencyObject>, raised: Raised) {
    let outermost = STATE.with(|state| {
        state.stop(raised, target);
        state.level.get() == 0
    });
    if outermost {
        report();
    }
}

/// While it lives, no listener of the app is called on this thread and the app hears of no stop.
#[must_use = "the app is called again when this value is dropped"]
#[derive(Debug)]
pub struct Quiet {
    _not_send: PhantomData<*const ()>,
}

/// For the end of a loop that gave up: its last change reaches bindings and built-in classes, and
/// no listener of the app can answer with another one.
pub fn without_app_listeners() -> Quiet {
    STATE.with(|state| state.quiet.set(state.quiet.get() + 1));
    Quiet { _not_send: PhantomData }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        let outermost = STATE.with(|state| {
            state.quiet.set(state.quiet.get() - 1);
            state.level.get() == 0
        });
        if outermost {
            report();
        }
    }
}

/// Tells the app of the stop that waits. No handler is running, so the stack is free and no
/// control is in the middle of a change.
#[cold]
fn report() {
    struct Reporting;
    impl Drop for Reporting {
        fn drop(&mut self) {
            STATE.with(|state| state.reporting.set(false));
        }
    }
    // In the quiet state the cause waits; the end of that state comes here again.
    let pending = STATE.with(|state| if state.quiet.get() == 0 { state.pending.take() } else { None });
    let Some(raised) = pending else { return };
    if std::thread::panicking() {
        return;
    }
    let text = text(raised);
    write_report(std::io::stderr(), &text);
    if let Some(reporter) = STATE.with(|state| state.reporter.get()) {
        STATE.with(|state| state.reporting.set(true));
        let _reporting = Reporting;
        // The app goes on whether or not it handled the error.
        reporter(&text);
    }
}

fn write_report(mut out: impl Write, text: &str) {
    // Build the line before writing it. When stdout and stderr share a pipe, a test
    // result can otherwise land between the prefix and the message. Ignore I/O errors.
    let line = format!("uno: handlers stopped: {text}\n");
    let _ = out.write_all(line.as_bytes());
}

/// `ToolTip.Opened`, or the sentence. An id that the metadata does not know stays a number.
fn name(raised: Raised) -> String {
    let (ty, id, member) = match raised {
        Raised::Text(text) => return text.to_owned(),
        Raised::Event { ty, event } => (ty, event.0, event_name(ty, event).map(str::to_owned)),
        Raised::Property { ty, property } => {
            (ty, property.0, property_info(property).map(|info| info.name().to_owned()))
        }
    };
    let ty = type_info(ty).map_or_else(
        || ty.0.to_string(),
        |info| info.name().rsplit('.').next().unwrap_or_default().to_owned(),
    );
    format!("{ty}.{}", member.unwrap_or_else(|| id.to_string()))
}

fn event_name(ty: TypeIndex, event: EventIndex) -> Option<&'static str> {
    std::iter::once(ty).chain(bases(ty)).find_map(|ty| match type_info(ty)? {
        TypeRef::Static(info) => info.events.iter().find(|e| e.id == event.0).map(|e| e.name),
        TypeRef::Dynamic(_) => None,
    })
}

fn text(raised: Raised) -> String {
    const ADVICE: &str = "Do not undo a change in the handler that reports it.";
    match raised {
        Raised::Text(text) => format!("{text} {ADVICE}"),
        _ => format!(
            "The handlers of {} start each other again without an end, so the last ones were not called. {ADVICE}",
            name(raised)
        ),
    }
}

/// Says who gets the text of a stop on this thread; `true` means that the app handled the error.
pub fn set_reporter(reporter: fn(&str) -> bool) {
    STATE.with(|state| state.reporter.set(Some(reporter)));
}

/// Shows the guard an address of this thread, so that a first handler deep inside other calls is
/// not taken for the top of the stack.
pub fn note_stack_top() {
    stack_used();
}

/// Bytes of the stack in use, from the highest address that this thread ever showed.
pub fn stack_used() -> usize {
    STATE.with(State::stack_used)
}

/// Chains and loops that were stopped on this thread.
pub fn stops() -> u32 {
    STATE.with(|state| state.stops.get())
}

/// The highest number of nested handlers and of bytes of the stack that [`enter`] let through on
/// this thread.
pub fn deepest() -> (usize, usize) {
    STATE.with(|state| (state.deepest_level.get(), state.deepest_bytes.get()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOP: Raised = Raised::Text("A list never comes to its end.");

    thread_local! {
        static REPORTS: Cell<u32> = const { Cell::new(0) };
    }

    #[test]
    fn the_report_reaches_the_writer_in_one_piece() {
        struct Writes(Vec<Vec<u8>>);
        impl Write for Writes {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.push(bytes.to_vec());
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let mut out = Writes(Vec::new());
        write_report(&mut out, "loop");
        assert_eq!(out.0.len(), 1);
        assert_eq!(out.0[0], b"uno: handlers stopped: loop\n");
    }

    fn count(text: &str) -> bool {
        assert_eq!(text, "A list never comes to its end. Do not undo a change in the handler that reports it.");
        REPORTS.set(REPORTS.get() + 1);
        false
    }

    /// Raises an event once after the closure of an accessor and once inside it.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "uno: handler runs with an open borrow")]
    fn a_handler_with_an_open_borrow_is_found() {
        use crate::events::{RoutedEventArgs, add_handler_record, raise_direct_event};
        extern "C" fn nothing(_: *mut std::ffi::c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {}
        static NO_CLASS: ClassVTable = ClassVTable::EMPTY;
        let (object, event) = (DependencyObject::new(&NO_CLASS), EventIndex(1));
        object.set_class_data(0_u32);
        add_handler_record(&object, event, nothing, std::ptr::null_mut(), None, false);
        let raise = || raise_direct_event(&object, event, &mut RoutedEventArgs::new());
        object.class_data_mut::<u32, _>(|data| *data += 1);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(raise)).is_ok(), "after the closure");
        object.class_data::<u32, _>(|_| raise());
    }

    #[test]
    fn runaway_loop_is_reported_when_no_handler_runs() {
        set_reporter(count);
        loop_stopped(None, LOOP);
        assert_eq!((stops(), REPORTS.get()), (1, 1), "at once");

        let outer = enter(LOOP, 1, 0, None, Listener::App).expect("the first handler");
        let inner = enter(LOOP, 2, 0, None, Listener::App).expect("the second handler");
        loop_stopped(None, LOOP);
        // No other handler is switched off, also not one that is running already.
        drop(enter(LOOP, 1, 0, None, Listener::App).expect("the first handler again"));
        drop(inner);
        assert_eq!((stops(), REPORTS.get()), (2, 1), "the outermost handler still runs");
        drop(outer);
        assert_eq!((stops(), REPORTS.get()), (2, 2));
    }

    #[test]
    fn runaway_loop_in_the_quiet_state_is_reported_once_at_its_end() {
        set_reporter(count);
        let enters = |listener| enter(LOOP, 1, 0, None, listener).is_some();
        let outer = without_app_listeners();
        assert!(!enters(Listener::App));
        assert!(enters(Listener::Framework));
        loop_stopped(None, LOOP);
        let inner = without_app_listeners();
        loop_stopped(None, LOOP);
        drop(inner);
        assert!(!enters(Listener::App), "the outer one still lives");
        // A listener of the port that returns does not bring the report either.
        assert!(enters(Listener::Framework));
        assert_eq!((stops(), REPORTS.get()), (2, 0));
        drop(outer);
        assert_eq!((stops(), REPORTS.get()), (2, 1));
        assert!(enters(Listener::App));
    }

    #[test]
    fn runaway_loop_with_a_panic_in_the_quiet_state_ends_that_state() {
        set_reporter(count);
        let result = std::panic::catch_unwind(|| {
            let _quiet = without_app_listeners();
            loop_stopped(None, LOOP);
            panic!("below the last transfer");
        });
        assert!(result.is_err());
        assert_eq!(REPORTS.get(), 0, "nothing is reported while the thread panics");
        assert!(enter(LOOP, 1, 0, None, Listener::App).is_some());
        assert_eq!(REPORTS.get(), 0, "and not later either");
    }
}
