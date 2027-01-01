//! `BuildTreeScheduler`: the per-thread priority queue of x:Phase build-tree work, drained
//! on `CompositionTarget.Rendering` within a 40 ms budget (LAYT-04, D-07).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/BuildTreeScheduler.cpp
//!   winui@14364e6c src/controls/dev/Repeater/BuildTreeScheduler.h
//!
//! `RegisterWork(priority, workFunc)` queues a work item and subscribes to the frame callback
//! once (`QueueTick`); `OnRendering` sorts the queue in descending priority order, invokes
//! items from the end while `ShouldYield()` is false, and unsubscribes once the queue empties.
//! The work runs through 07-11's phased-work hook (`composition_target::register_phased_work`),
//! which runs after the second layout pass of `prepare_frame` and keeps the frame loop alive
//! while work remains.
//!
//! **Deviation — the budget is measured on pump time.** WinUI measures the 40 ms budget with
//! `QPCTimer` (`QueryPerformanceCounter`). The core reads no clock (D-18); the frame's pump
//! time (`now_ns`) and the 40 ms budget arrive from the phased-work hook instead
//! (`tracking/deviations/07-30-build-tree-budget-on-pump-time.md`). Because the core cannot
//! read a clock inside a frame, each `should_yield()` check charges one fixed work-item quantum
//! against the frame's budget, so at most `budget_ns / WORK_QUANTUM_NS` (40) work items run per
//! frame and the rest defer to the next frame.

use std::cell::RefCell;

use crate::composition_target::{PhasedWorkToken, register_phased_work, unregister_phased_work};

/// The pump time charged against the frame budget by one `should_yield()` check (one work
/// item). With the 40 ms budget (`m_budgetInMs = 40.0`), 40 work items run per frame.
// ponytail: a fixed quantum approximates QPCTimer; replace with a host-supplied clock if the
// core ever gains one (D-18).
const WORK_QUANTUM_NS: u64 = 1_000_000;

/// A queued work item: `(priority, callback, ctx)`.
type WorkCallback = fn(usize);

struct WorkInfo {
    priority: i32,
    callback: WorkCallback,
    ctx: usize,
}

#[derive(Default)]
struct SchedulerState {
    pending: Vec<WorkInfo>,
    token: Option<PhasedWorkToken>,
    /// The pump time of the frame being processed; `None` between frames.
    frame_now_ns: Option<u64>,
    budget_remaining_ns: u64,
}

thread_local! {
    static SCHEDULER: RefCell<SchedulerState> = RefCell::new(SchedulerState::default());
}

/// `BuildTreeScheduler::RegisterWork(priority, workFunc)` (`BuildTreeScheduler.cpp:13-21`).
pub(crate) fn register_work(priority: i32, callback: WorkCallback, ctx: usize) {
    let needs_token = SCHEDULER.with(|scheduler| {
        let mut scheduler = scheduler.borrow_mut();
        scheduler.pending.push(WorkInfo { priority, callback, ctx });
        scheduler.token.is_none()
    });
    if needs_token {
        let token = register_phased_work(on_phased_work, 0);
        SCHEDULER.with(|scheduler| scheduler.borrow_mut().token = Some(token));
    }
}

/// Forgets the work of an app that ends. The token goes too: with it, [`register_work`] would never
/// ask for phased work again.
pub(crate) fn reset() {
    SCHEDULER.take();
}

/// `BuildTreeScheduler::ShouldYield()` (`BuildTreeScheduler.cpp:23-26`): whether the current
/// frame's pump-time budget is spent. Each check charges one work-item quantum.
pub(crate) fn should_yield() -> bool {
    SCHEDULER.with(|scheduler| {
        let mut scheduler = scheduler.borrow_mut();
        if scheduler.budget_remaining_ns == 0 {
            return true;
        }
        scheduler.budget_remaining_ns = scheduler.budget_remaining_ns.saturating_sub(WORK_QUANTUM_NS);
        false
    })
}

/// `BuildTreeScheduler::OnRendering` (`BuildTreeScheduler.cpp:28-57`), driven by the phased-work
/// hook: runs pending work while the frame budget lasts and reports whether work remains.
fn on_phased_work(_ctx: usize, now_ns: u64, budget_ns: u64) -> bool {
    let has_work = SCHEDULER.with(|scheduler| {
        let mut scheduler = scheduler.borrow_mut();
        if scheduler.frame_now_ns != Some(now_ns) {
            scheduler.frame_now_ns = Some(now_ns);
            scheduler.budget_remaining_ns = budget_ns;
        }
        !scheduler.pending.is_empty()
    });
    if has_work && !should_yield() {
        // Sort in descending order of priority and work from the end of the list to avoid
        // moving around during erase (`:33-40`).
        let mut work = SCHEDULER.with(|scheduler| {
            let mut scheduler = scheduler.borrow_mut();
            let mut work = std::mem::take(&mut scheduler.pending);
            work.sort_by_key(|item| std::cmp::Reverse(item.priority));
            work
        });
        let mut current = work.len() as isize - 1;
        loop {
            let item = &work[current as usize];
            let (callback, ctx) = (item.callback, item.ctx);
            callback(ctx);
            work.remove(current as usize);
            current -= 1;
            if current < 0 || should_yield() {
                break;
            }
        }
        // Work registered while the callbacks ran goes behind the remaining work.
        SCHEDULER.with(|scheduler| {
            let mut scheduler = scheduler.borrow_mut();
            let mut newly_registered = std::mem::take(&mut scheduler.pending);
            work.append(&mut newly_registered);
            scheduler.pending = work;
        });
    }
    let (empty, token) = SCHEDULER.with(|scheduler| {
        let mut scheduler = scheduler.borrow_mut();
        if scheduler.pending.is_empty() {
            scheduler.frame_now_ns = None;
            (true, scheduler.token.take())
        } else {
            (false, None)
        }
    });
    if let Some(token) = token {
        // No more pending work: unhook from the frame callback (`:48-53`).
        unregister_phased_work(token);
    }
    !empty
}
