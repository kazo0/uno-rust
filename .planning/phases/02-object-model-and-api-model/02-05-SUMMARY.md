---
phase: 02-object-model-and-api-model
plan: "05"
subsystem: dispatch
tags: [dispatcher, dispatcher-queue, dispatcher-timer, run-async, uno-host, pump, fake-clock, rust]

requires:
  - phase: 02-object-model-and-api-model
    plan: "01"
    provides: folded workspace with doc-only uno-dispatch (dep uno-host), workspace clippy stub lints, port-status/stub-gate gates, port header format
  - phase: 01-spikes-baseline-and-tooling
    provides: crates/uno-host pump contract (SPIKE-04) and spikes/s04-winit-pump

provides:
  - uno-dispatch DispatcherQueue with High/Normal/Low/Idle priority lanes, cross-thread try_enqueue via Send DispatcherQueueHandle (wrapping uno_host::Poster), get_for_current_thread, has_thread_access, pump, next_wake, shutdown
  - CoreDispatcherPriority + run_async (Idle drains after Low in the same pump)
  - DispatcherTimer / DispatcherQueueTimer on the fake pump clock (Interval in 100-ns TimeSpan ticks, Start/Stop/IsEnabled, Tick handlers, restart on interval change)
  - uno-host Priority lanes, TimerId/remove_timer, take_due/Due split (no borrow held across callouts), Dispatcher Drop clears pending work
affects: [02-13, 02-16]

actuals:
  tokens: 10271   # chars/4 over the realized diff (41084 diff chars)
  tasks: 3
  commits: 3      # measured: git rev-list --count 806a35dea74858d9fc72602fcf8d4c9042fea24f..HEAD

tech-stack:
  added: []
  patterns:
    - "Thread-local CURRENT RefCell<Option<ThreadState>> holds the uno_host::Dispatcher; pump takes a Due batch under the borrow, drops it, runs callouts, then re-borrows for next_wake"
    - "Callback context carried as usize/TimerId key cast to *mut c_void (no deref, safe under forbid(unsafe_code)); timer state lives in a thread-local HashMap keyed by that key"
    - "Send DispatcherQueueHandle carries only Poster + Arc<AtomicBool> alive flag; last DispatcherQueue on its thread drops Inner -> clears CURRENT -> Dispatcher::drop clears the lanes"

key-files:
  created:
    - crates/uno-dispatch/src/dispatcher_queue.rs
    - crates/uno-dispatch/src/dispatcher_timer.rs
    - crates/uno-dispatch/tests/dispatch.rs
  modified:
    - crates/uno-host/src/lib.rs
    - crates/uno-dispatch/src/lib.rs

key-decisions:
  - "Priority lanes live in uno_host's queue (Priority enum, Poster::post_with, 4 lanes drained High/Normal/Low/Idle) because uno-dispatch is forbid(unsafe_code) and the only Send wake plumbing is uno_host::Shared; DispatcherQueueHandle still wraps uno_host::Poster"
  - "uno-host pump is split into take_due(now_ns) -> Due and Due::run() so uno-dispatch's RefCell borrow is released before callouts; re-entrant enqueue/timer start/stop cannot panic"
  - "DispatcherQueue::pump returns Result<PumpResult, DispatchError> (WrongThread) so wrong-thread misuse returns an error rather than touching another thread's state"
  - "Idle is a real fourth lane in uno_host (Uno NativeDispatcher has 4 queues); CoreDispatcherPriority::Idle maps to Priority::Idle, not Low"
  - "WinUI put_Interval is generated in winrtgeneratedclasses/DispatcherTimer.g.cpp (not DispatcherTimer_Partial.cpp); core timer.cpp ComputeStateImpl compares Interval against last tick time and Uno's simulateDispatcherTimer restarts on change, so set_interval while running reschedules from the last pump time"
  - "No upstream unit tests exist in Uno.UI.UnitTests for DispatcherQueue/DispatcherTimer/DispatcherQueueTimer; the 13 tests here are written from the upstream behaviour on a fake clock"

patterns-established:
  - "extern \"C\" callback ctx may carry an integer key (usize/TimerId) cast to *mut c_void; handlers recover state from a thread-local registry without unsafe"
  - "Timer tick dispatch snapshots handlers, drops the RefCell borrow, then calls out; stop/start/set_interval inside Tick is safe"

requirements-completed: [OBJM-08]

coverage:
  - id: D1
    description: "Cross-thread DispatcherQueue::try_enqueue runs only inside pump on the UI thread; host wake fires once per idle-to-pending transition"
    requirement: OBJM-08
    verification:
      - kind: integration
        ref: "crates/uno-dispatch/tests/dispatch.rs#cross_thread_try_enqueue_runs_only_in_pump_on_ui_thread"
        status: pass
      - kind: integration
        ref: "crates/uno-dispatch/tests/dispatch.rs#wrong_thread_pump_returns_error_and_enqueue_still_works"
        status: pass
    human_judgment: false
  - id: D2
    description: "Within one pump work runs High before Normal before Low (FIFO within a lane); work enqueued during a pump runs next pump; run_async with CoreDispatcherPriority (Idle after Low)"
    requirement: OBJM-08
    verification:
      - kind: integration
        ref: "crates/uno-dispatch/tests/dispatch.rs#priorities_run_high_normal_low_fifo_within_priority"
        status: pass
      - kind: integration
        ref: "crates/uno-dispatch/tests/dispatch.rs#work_enqueued_during_pump_runs_in_next_pump"
        status: pass
      - kind: integration
        ref: "crates/uno-dispatch/tests/dispatch.rs#run_async_runs_in_next_pump_and_idle_after_low"
        status: pass
    human_judgment: false
  - id: D3
    description: "DispatcherTimer ticks at Interval on the fake pump clock (not before, late pump fires once), Stop inside Tick prevents further ticks, start resumes from current pump time, Interval change while running restarts countdown"
    requirement: OBJM-08
    verification:
      - kind: integration
        ref: "crates/uno-dispatch/tests/dispatch.rs#timer_ticks_at_interval_not_before_and_late_pump_fires_once"
        status: pass
      - kind: integration
        ref: "crates/uno-dispatch/tests/dispatch.rs#stop_inside_tick_prevents_further_ticks_and_start_resumes_from_pump_time"
        status: pass
      - kind: integration
        ref: "crates/uno-dispatch/tests/dispatch.rs#setting_interval_while_running_restarts_countdown_from_last_pump_time"
        status: pass
      - kind: integration
        ref: "crates/uno-dispatch/tests/dispatch.rs#timer_start_without_queue_returns_error"
        status: pass
    human_judgment: false
  - id: D4
    description: "Re-entrant callbacks (enqueue work, start a second timer, stop self) run without a borrow panic"
    requirement: OBJM-08
    verification:
      - kind: integration
        ref: "crates/uno-dispatch/tests/dispatch.rs#tick_handler_can_start_a_second_timer_and_enqueue_work"
        status: pass
      - kind: integration
        ref: "crates/uno-dispatch/tests/dispatch.rs#stop_inside_tick_prevents_further_ticks_and_start_resumes_from_pump_time"
        status: pass
    human_judgment: false
  - id: D5
    description: "get_for_current_thread returns this thread's queue or None; has_thread_access true only on the owner; wrong-thread pump/next_wake/run_async error; shutdown drops pending work and rejects later enqueue; next_wake reports pending work, timer due, idle"
    requirement: OBJM-08
    verification:
      - kind: integration
        ref: "crates/uno-dispatch/tests/dispatch.rs#get_for_current_thread_and_has_thread_access"
        status: pass
      - kind: integration
        ref: "crates/uno-dispatch/tests/dispatch.rs#wrong_thread_pump_returns_error_and_enqueue_still_works"
        status: pass
      - kind: integration
        ref: "crates/uno-dispatch/tests/dispatch.rs#shutdown_drops_pending_work_and_rejects_later_enqueue"
        status: pass
      - kind: integration
        ref: "crates/uno-dispatch/tests/dispatch.rs#next_wake_reports_pending_work_timers_and_idle"
        status: pass
    human_judgment: false
  - id: D6
    description: "uno-host stays contract-compatible (5 original tests green, s04-winit-pump builds); no thread spawn/sleep/clock read in uno-dispatch or uno-host sources; stub-gate and port-status --check exit 0"
    requirement: OBJM-08
    verification:
      - kind: unit
        ref: "cargo test -p uno-host -> 5 passed"
        status: pass
      - kind: other
        ref: "cargo build --manifest-path spikes/s04-winit-pump/Cargo.toml -> exit 0"
        status: pass
      - kind: other
        ref: "git grep -e std::thread::spawn -e std::thread::sleep -e Instant::now -e SystemTime::now -- crates/uno-dispatch/src -> no matches; uno-host spawn only in tests"
        status: pass
      - kind: other
        ref: "cargo xtask stub-gate && cargo xtask port-status --check -> exit 0"
        status: pass
    human_judgment: false

duration: 4 min
started: 2026-12-16T04:21:41Z
completed: 2026-12-16T04:25:00Z
plan_head_before: 806a35dea74858d9fc72602fcf8d4c9042fea24f
plan_head_after: a346bc1339827b00b74e71e552dcfcba72ab2dcc
commits: 3
status: complete
---

# Phase 2 Plan 5: DispatcherQueue, DispatcherTimer and RunAsync Summary

**`uno-dispatch` built over the SPIKE-04 pump: cross-thread `DispatcherQueue` with four priority lanes, `run_async`, and `DispatcherTimer` on a fake clock — all work and ticks run only inside `pump(now_ns)` with no thread or clock in the core.**

## Performance

- **Duration:** ~4 min
- **Started:** 2026-12-16T04:21:41Z
- **Completed:** 2026-12-16T04:25:00Z
- **Tasks:** 3/3
- **Files modified:** 5

## Accomplishments
- `crates/uno-dispatch/src/dispatcher_queue.rs`: `DispatcherQueue` (cheap clonable handle over thread-local state holding the `uno_host::Dispatcher` in a `RefCell` never borrowed across a callout), `DispatcherQueuePriority` (Low=-10, Normal=0, High=10), `CoreDispatcherPriority` (Idle/Low/Normal/High), `DispatchError`, `DispatcherQueueHandle` (Send handle wrapping `uno_host::Poster` + alive flag), `run_async`, `create_on_current_thread`, `get_for_current_thread`, `has_thread_access`, `try_enqueue`, `pump`, `next_wake`.
- `crates/uno-dispatch/src/dispatcher_timer.rs`: `DispatcherTimer` / `DispatcherQueueTimer` (Interval in 100-ns TimeSpan ticks, `start`/`stop`/`is_enabled`, `add_tick`/`remove_tick` with `EventToken`, restart on interval change from the last pump time, errors instead of panics without a queue).
- `crates/uno-host/src/lib.rs`: `Priority` lanes on the queue (`Poster::post_with`, `post` = Normal), `TimerId` returned by `add_timer`, `remove_timer`, `take_due(now_ns) -> Due` / `Due::run()` split so callouts run with no borrow held, `Drop for Dispatcher` discards pending work; the 5 original tests are unchanged and green.
- 13 behaviour tests in `crates/uno-dispatch/tests/dispatch.rs`; `spikes/s04-winit-pump` still builds against the extended `uno-host`.
- No upstream unit tests exist in `Uno.UI.UnitTests` for `DispatcherQueue`, `DispatcherTimer` or `DispatcherQueueTimer`, so all tests are written from the upstream behaviour (recorded here as the plan asked).

## Verification Evidence (all exit 0, run locally 2026-12-16 on final HEAD `a346bc1`)

| Command | Result |
|---|---|
| `cargo test -p uno-host -p uno-dispatch` | uno-host 5 passed (original 5); uno-dispatch 13 passed |
| `cargo clippy -p uno-dispatch -p uno-host --all-targets -- -D warnings` | exit 0 |
| `cargo build --manifest-path spikes/s04-winit-pump/Cargo.toml` | exit 0 |
| `cargo xtask stub-gate` | exit 0, no findings |
| `cargo xtask port-status --check` | exit 0; `dispatcher_queue.rs` and `dispatcher_timer.rs` listed with `not in model` warnings for the 3 Implements types (SPIKE-08 model has 21 types until 02-06; `UNKNOWN_TYPE_IS_ERROR` stays false) |
| `git grep -n -e 'std::thread::spawn' -e 'std::thread::sleep' -e 'Instant::now' -e 'SystemTime::now' -- crates/uno-dispatch/src` | no matches (exit 1) |
| `git grep -n 'std::thread::spawn' -- crates/uno-host/src/lib.rs` | one match at line 332, inside `#[cfg(test)] mod tests` (line 279) |

## Task Commits

Each task was committed atomically (each commit builds and its tests pass):

1. **Task 1: Tracer - cross-thread try_enqueue runs inside pump on the UI thread** - `93149d9` (feat)
2. **Task 2: Priorities, RunAsync, re-entrancy, DispatcherTimer on a fake clock** - `3949313` (feat; behavior tests written first, landed in the same commit as the implementation)
3. **Task 3: Wrong-thread and teardown edges** - `a346bc1` (test)

## Files Created/Modified
- `crates/uno-host/src/lib.rs` - `Priority` (Idle/Low/Normal/High), `Lanes`, `Poster::post_with`, `TimerId`, `add_timer -> TimerId`, `remove_timer`, `take_due`/`Due`, `Drop for Dispatcher`
- `crates/uno-dispatch/src/lib.rs` - module wiring and re-exports (`WorkFn` re-exported from `uno_host`)
- `crates/uno-dispatch/src/dispatcher_queue.rs` - new; port header cites Uno `DispatcherQueue.cs`, `DispatcherQueuePriority.cs`, `NativeDispatcher.cs`; `Implements: Microsoft.UI.Dispatching.DispatcherQueue`
- `crates/uno-dispatch/src/dispatcher_timer.rs` - new; port header cites WinUI `DispatcherTimer_Partial.cpp`, `core/animation/timer.cpp`, `winrtgeneratedclasses/DispatcherTimer.g.cpp`, Uno `DispatcherTimer.cs`, `DispatcherQueueTimer.cs`, `DispatcherQueueTimer.others.cs`; `Implements: Microsoft.UI.Xaml.DispatcherTimer, Microsoft.UI.Dispatching.DispatcherQueueTimer`
- `crates/uno-dispatch/tests/dispatch.rs` - new; 13 tests (tracer, priorities, RunAsync, timers, re-entrancy, wrong-thread, shutdown, next_wake)

## Decisions Made
- Priority lanes live in `uno_host`'s shared queue rather than in `uno-dispatch`: `DispatcherQueueHandle` is required to wrap `uno_host::Poster`, the `Send` wake plumbing (`Shared` with `unsafe impl Send/Sync`) lives in `uno-host`, and `uno-dispatch` is `#![forbid(unsafe_code)]` so it cannot build its own `Send` wake wrapper or reclaim boxed cross-thread items.
- `uno_host::Dispatcher::pump` is now `take_due(now_ns)` + `Due::run()`; `uno-dispatch::pump` calls them separately so its `RefCell<Dispatcher>` borrow is released before any callback, which is what makes re-entrant `try_enqueue`/timer start/stop safe.
- `Idle` is a fourth lane (Uno `NativeDispatcher` has four queues); `CoreDispatcherPriority::Idle` maps to `Priority::Idle`, so it drains after Low in the same pump.
- Shutdown is tied to dropping the last `DispatcherQueue` on its thread: `Inner::drop` sets `alive=false`, clears `CURRENT` (dropping the `Dispatcher`, whose `Drop` clears the lanes), and handles then reject `try_enqueue`.
- Callback context is carried as an integer key cast to `*mut c_void` (no dereference in `uno-dispatch`), with timer state in a thread-local `HashMap`; this keeps the crate free of `unsafe` while still passing a timer identity through `uno_host`'s `TimerFn` context.
- WinUI confirmation for interval changes: `DispatcherTimer_Partial.cpp` has no `put_Interval`; the setter is generated in `winrtgeneratedclasses/DispatcherTimer.g.cpp` (stores the value via `SetValueByKnownIndex`), and `core/animation/timer.cpp::ComputeStateImpl` compares the interval against `m_rLastTickTime`. Uno's `simulateDispatcherTimer` restarts the countdown when `Interval` changes while running. Implemented as the plan states: restart from the last pump time.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing critical] Priority lanes added to `uno-host`'s queue**
- **Found during:** Task 1 (DispatcherQueue over the pump contract)
- **Issue:** The plan described three priority lanes in `uno-dispatch` while requiring `DispatcherQueueHandle` to wrap `uno_host::Poster` and keeping `uno-dispatch` `forbid(unsafe_code)`. `Poster::post(f, ctx)` carries no priority and `uno_host::Shared` is the only `Send` wake plumbing; a safe `uno-dispatch` cannot reclaim boxed cross-thread items or wrap `HostCallbacks` in a `Send` type.
- **Fix:** Added `uno_host::Priority` (Idle/Low/Normal/High), `Poster::post_with`, four lanes in the shared queue drained High→Normal→Low→Idle, plus `take_due`/`Due::run` (for the no-borrow-across-callout split) and `Drop for Dispatcher` (clear pending work on shutdown). `Poster::post` is unchanged (Normal lane) and all 5 existing `uno-host` tests pass untouched.
- **Files modified:** crates/uno-host/src/lib.rs, crates/uno-dispatch/src/dispatcher_queue.rs
- **Verification:** `cargo test -p uno-host -p uno-dispatch`, priority test, `spikes/s04-winit-pump` build.
- **Committed in:** `93149d9` (Task 1)

**2. [Rule 1 - Correctness] `DispatcherQueue::pump` returns `Result<PumpResult, DispatchError>`**
- **Found during:** Task 3 (wrong-thread edges)
- **Issue:** Task 1 named `pump(now_ns) -> PumpResult`, but Task 3 requires UI-thread-only APIs called on a thread without the queue to return an error instead of touching another thread's state; `PumpResult` has no error channel.
- **Fix:** `pump` returns `Result<PumpResult, DispatchError>`; wrong-thread calls return `Err(DispatchError::WrongThread)` and do not touch the owner's dispatcher. `next_wake` returns `None` on a non-owning thread.
- **Files modified:** crates/uno-dispatch/src/dispatcher_queue.rs, crates/uno-dispatch/tests/dispatch.rs
- **Verification:** `wrong_thread_pump_returns_error_and_enqueue_still_works`.
- **Committed in:** `93149d9` / `a346bc1`

**3. [Rule 2 - Missing critical] Timer APIs return `Result` and reject negative intervals**
- **Found during:** Task 2 (DispatcherTimer)
- **Issue:** Plan requires `start()` without a queue to return an error value, not panic; Uno throws `ArgumentException` for a negative `Interval`.
- **Fix:** `start`, `stop` and `set_interval` return `Result<(), DispatchError>`; `DispatchError::NegativeInterval` for ticks < 0 (value unchanged); `WrongThread` when the current thread has no queue.
- **Files modified:** crates/uno-dispatch/src/dispatcher_queue.rs, crates/uno-dispatch/src/dispatcher_timer.rs
- **Verification:** `timer_start_without_queue_returns_error`, negative-interval assertion in `setting_interval_while_running_restarts_countdown_from_last_pump_time`.
- **Committed in:** `3949313` (Task 2)

**4. [Rule 2 - Upstream reference] `put_Interval` source correction**
- **Found during:** Task 2 read_first
- **Issue:** Plan pointed at `DispatcherTimer_Partial.cpp` for interval-change behaviour, but that file has only `get_IsEnabled`/`Start`/`Stop`; the setter is generated (`winrtgeneratedclasses/DispatcherTimer.g.cpp`) and the countdown rule is in `core/animation/timer.cpp`.
- **Fix:** Header cites both WinUI files; behaviour implemented as the plan states (restart from the last pump time) and documented above.
- **Files modified:** crates/uno-dispatch/src/dispatcher_timer.rs
- **Verification:** `setting_interval_while_running_restarts_countdown_from_last_pump_time`.
- **Committed in:** `3949313`

---

**Total deviations:** 4 auto-fixed (3 missing-critical/correctness, 1 upstream-reference correction)
**Impact on plan:** All within the plan's intent; the `uno-host` extension is additive and keeps SPIKE-04 compatibility. No scope creep.

## Issues Encountered
- `port-status --check` prints `not in model` warnings for `Microsoft.UI.Dispatching.DispatcherQueue`, `Microsoft.UI.Dispatching.DispatcherQueueTimer` and `Microsoft.UI.Xaml.DispatcherTimer` because the SPIKE-08 model still has 21 types (`UNKNOWN_TYPE_IS_ERROR` stays false until 02-06 lands the full model). Exit code is 0.
- No upstream unit tests exist in Uno's `Uno.UI.UnitTests` for these types (confirmed while reading the pinned sources); tests are written from upstream behaviour.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Plan 02-13's deferred Loaded/Unloaded queue can post through `DispatcherQueue::try_enqueue`/`run_async` and be drained inside the host's `pump(now_ns)`; `DispatcherTimer` is available for control timers.
- `uno-host`'s `Dispatcher::pump` behaviour is unchanged for `spikes/s04-winit-pump`; new `Priority`/`TimerId`/`take_due`/`Due` are additive.

---
*Phase: 02-object-model-and-api-model*
*Completed: 2026-12-16*

## Self-Check: PASSED

All created files exist on disk; all three task commits (`93149d9`, `3949313`, `a346bc1`) are ancestors of HEAD.
