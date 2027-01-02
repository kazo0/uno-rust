//! The `IAsyncOperation<FocusMovementResult>` returned by `FocusManager.TryFocusAsync` and
//! `FocusManager.TryMoveFocusAsync`.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FocusAsyncOperation.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/Internal/FocusAsyncOperation.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/MUX/Input/Focus/FocusTests.cs
//!
//! WinUI creates the operation with no dispatcher "so that the async operation can be completed
//! synchronously if possible" (`CreateFocusAsyncOperation`): the focus manager holds it while the
//! focus change runs (`CFocusManager::TrySetAsyncOperation`) and completes it from
//! `UpdateFocus`'s cleanup (`CancelCurrentAsyncOperation`, focusmgr.cpp:2160). The operation is
//! therefore already `Completed` when `TryFocusAsync`/`TryMoveFocusAsync` returns on the UI
//! thread. The core is single-threaded, so this is the WinRT operation shape the tests and the
//! C ABI poll, not a Rust future: [`FocusAsyncOperation::status`] and
//! [`FocusAsyncOperation::get_results`] read it, and [`FocusAsyncOperation::set_completed`]
//! registers the `Completed` handler, which runs at once when the operation has already
//! completed (WinRT `put_Completed` semantics).
//!
//! The operation completes exactly once (T-08-35): later `core_set_results`/`core_fire_completion`
//! calls are ignored, and no borrow is held while the completed handler runs.

use std::cell::Cell;
use std::ffi::c_void;
use std::rc::Rc;

use uno_props::handler_nesting::{self, Listener, Raised};

use crate::focus_events::FocusMovementResult;

/// `Windows.Foundation.AsyncStatus` for a focus operation. A focus operation never reports
/// `Canceled` or `Error`: a cancelled focus change completes with `Succeeded == false`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsyncStatus {
    /// `AsyncStatus.Started`.
    Started,
    /// `AsyncStatus.Completed`.
    Completed,
}

/// `IAsyncOperationCompletedHandler<FocusMovementResult>`: called once with the operation's
/// result when it completes.
pub type FocusAsyncCompletedFn = extern "C" fn(ctx: *mut c_void, result: FocusMovementResult);

struct Inner {
    /// `m_uniqueAsyncActionId`.
    id: u64,
    /// `m_correlationId`: the correlation id of the focus change the operation reports.
    correlation_id: u64,
    /// `m_focusMovementResult`.
    results: Cell<Option<FocusMovementResult>>,
    completed: Cell<bool>,
    handler: Cell<Option<(FocusAsyncCompletedFn, *mut c_void)>>,
}

/// `FocusAsyncActionBase` (FocusAsyncOperation.h): a reference-counted handle; clones share
/// one operation.
#[derive(Clone)]
pub struct FocusAsyncOperation(Rc<Inner>);

thread_local! {
    static NEXT_ASYNC_ACTION_ID: Cell<u64> = const { Cell::new(1) };
}

impl FocusAsyncOperation {
    /// `CreateFocusAsyncOperation(cid)`: a started operation for the focus change `correlation_id`.
    pub(crate) fn create(correlation_id: u64) -> FocusAsyncOperation {
        let id = NEXT_ASYNC_ACTION_ID.with(|cell| {
            let id = cell.get();
            cell.set(id.wrapping_add(1));
            id
        });
        FocusAsyncOperation(Rc::new(Inner {
            id,
            correlation_id,
            results: Cell::new(None),
            completed: Cell::new(false),
            handler: Cell::new(None),
        }))
    }

    /// `IAsyncInfo.Id`.
    pub fn id(&self) -> u64 {
        self.0.id
    }

    /// `GetCorrelationId()`.
    pub fn correlation_id(&self) -> u64 {
        self.0.correlation_id
    }

    /// `IAsyncInfo.Status`.
    pub fn status(&self) -> AsyncStatus {
        if self.0.completed.get() {
            AsyncStatus::Completed
        } else {
            AsyncStatus::Started
        }
    }

    /// `GetResults()`: the result once the operation has completed, else `None`.
    pub fn get_results(&self) -> Option<FocusMovementResult> {
        if self.0.completed.get() {
            Some(self.0.results.get().unwrap_or_default())
        } else {
            None
        }
    }

    /// `put_Completed`: registers the completion handler. It runs once, immediately when the
    /// operation has already completed.
    pub fn set_completed(&self, handler: FocusAsyncCompletedFn, ctx: *mut c_void) {
        if self.0.completed.get() {
            self.call_completed(handler, ctx);
        } else {
            self.0.handler.set(Some((handler, ctx)));
        }
    }

    fn call_completed(&self, handler: FocusAsyncCompletedFn, ctx: *mut c_void) {
        if let Some(_nested) = handler_nesting::enter(
            Raised::Text("The handlers of FocusAsyncOperation.Completed keep calling each other."),
            handler as usize,
            ctx.addr(),
            None,
            Listener::App,
        ) {
            handler(ctx, self.0.results.get().unwrap_or_default());
        }
    }

    /// Whether `self` and `other` are the same operation.
    pub fn ptr_eq(&self, other: &FocusAsyncOperation) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    /// `CoreSetResults`: `Succeeded` is `WasMoved() && !WasCanceled()`.
    pub(crate) fn core_set_results(&self, core_result: FocusMovementResult) {
        if self.0.completed.get() {
            return;
        }
        let was_moved = core_result.was_moved && !core_result.was_canceled;
        self.0.results.set(Some(FocusMovementResult {
            succeeded: was_moved,
            ..core_result
        }));
    }

    /// `CoreFireCompletion`: completes the operation (once) and runs the completed handler.
    pub(crate) fn core_fire_completion(&self) {
        if self.0.completed.replace(true) {
            return;
        }
        if let Some((handler, ctx)) = self.0.handler.take() {
            self.call_completed(handler, ctx);
        }
    }

    /// `CoreSetResults` then `CoreFireCompletion`.
    pub(crate) fn complete(&self, core_result: FocusMovementResult) {
        self.core_set_results(core_result);
        self.core_fire_completion();
    }
}
