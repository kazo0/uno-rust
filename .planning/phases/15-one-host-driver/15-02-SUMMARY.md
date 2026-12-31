---
phase: 15-one-host-driver
plan: 02
subsystem: dispatch
tags: [dispatcher, timers, restart, upstream-tests]

requires: []
provides:
  - "DispatcherQueue::id and DispatcherQueue::advance (and Dispatcher::advance)"
  - "A queue that goes after a newer one was made leaves the newer one in place"
  - "Timer numbers of the whole process; sums of timers that saturate"
  - "DispatcherQueueTimer::is_repeating and set_is_repeating"
  - "The inventories of Given_DispatcherTimer.cs, Given_DispatcherQueueTimer.cs and Given_DispatcherQueue.cs: 17 tests, 14 ported"
affects: [15-04, 15-06, 15-07, 15-10]

actuals:
  tokens: 11708
  tasks: 2
  commits: 2
  plan_head_before: 1bf1e0dc4405cf9e74e70024045d7b0b94107be1
  plan_head_after: b7c2ae62545f469d0e25505939f6b8ec0f7b4e3e

tech-stack:
  added: []
  patterns:
    - "A test of time moves the clock with pump or advance; it does not sleep"

key-files:
  created:
    - crates/uno-dispatch/tests/upstream_timers.rs
    - tracking/deviations/15-02-timer-keeps-its-beat.md
    - tracking/deviations/15-02-timer-stays-on-its-thread.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DispatcherTimer.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Windows/System/Given_DispatcherQueueTimer.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Windows/System/Given_DispatcherQueue.cs.json
  modified:
    - crates/uno-host/src/lib.rs
    - crates/uno-dispatch/src/dispatcher_queue.rs
    - crates/uno-dispatch/src/dispatcher_timer.rs
    - crates/uno-dispatch/tests/dispatch.rs

key-decisions:
  - "A changed interval leaves the scheduled tick of a DispatcherQueueTimer where it is, as in Uno"
  - "The next interval counts from the end of the Tick handlers only when the clock of the queue moved in them; without that nothing changes"
  - "The interval of a running DispatcherTimer counts from the last tick, as in WinUI and Uno (repaired at the review, after the runs in this summary)"

requirements-completed: []

duration: 65 min
completed: 2026-12-31
status: complete
---

# Phase 15 Plan 02: Dispatcher and timers across two apps on one thread, Summary

**The dispatcher queue of a new app survives the end of the old one, an old timer stops nothing in it, an interval for "never" never fires, and a host can move the clock on without running work.**

BASE is `1bf1e0dc4405cf9e74e70024045d7b0b94107be1`.

## Two upstream tests to read with care

**The expectation is changed** in `When_StartAndStopFromBackgroundThread`: in Uno another thread calls `Start`, and `IsRunning` is true at once. Here a timer is not `Send`, so the compiler refuses that call. The other thread posts the call, and the ported test pumps once before it asks. Record: `15-02-timer-stays-on-its-thread.md`.

**`When_Sleep_In_Tick` (both files) keeps the bound of upstream, but only on the clock of the test.** The test calls `advance` inside the handler, where upstream sleeps. No host does that today, so behind a handler that is really slow the next tick still comes sooner than in WinUI and Uno (finding 3).

## Commits

| Commit | What |
| --- | --- |
| 652f3306 | fix: CO-63, CO-65 parts 1 and 3, `id`, `advance` (Task 1) |
| b7c2ae62 | test: the upstream tests, the repairs they asked for, records and inventories (Task 2) |

## Red runs

Before the repairs of Task 1:

| Test | Message |
| --- | --- |
| `the_longest_interval_never_fires` (uno-host and dispatch.rs) | `uno-host\src\lib.rs:223:59: attempt to add with overflow` |
| `a_repeating_timer_at_the_end_of_time_does_not_overflow` | `uno-host\src\lib.rs:263:32: attempt to add with overflow` |
| `an_old_queue_that_goes_last_takes_nothing_away` | `the new queue stays` |
| `an_old_timer_stops_no_new_one` | `the timer of the new queue still runs`, left 0, right 1 |

With one rule taken out again:

| Rule left out | Red test | Message |
| --- | --- | --- |
| the second sum in `take_due` saturates | `a_repeating_timer_at_the_end_of_time_does_not_overflow` | `attempt to add with overflow` |
| `advance` keeps the higher time | `advance_moves_the_clock_and_runs_nothing` | `the clock does not go back`, left `Some(200000000)`, right `Some(300000000)` |
| `advance` moves the clock | the same, and `advance_without_timers_changes_only_the_time` | left `Some(0)`, right `Some(300000000)` |
| a dropped timer counts as stopped | `a_timer_dropped_in_its_tick_leaves_no_wake` | left `Some(300000000)`, right `None` |

`id_differs_between_queues` was not seen red: without `id` it does not compile.

The upstream tests on the timers after Task 1:

| Test | Message |
| --- | --- |
| `when_sleep_in_tick`, both modules | `100000000 ns after the end of the first tick` (at least 180 ms wanted) |
| `given_dispatcher_queue_timer::when_change_interval_higher` | `600000000 ns after the change` (at most 400 ms wanted) |
| `when_schedule_non_repeating_work_item` | `assertion failed: !timer.is_running()`, with the lines about `is_repeating` taken out because that did not exist |

The other ten were green at once.

## Checks, all on b7c2ae62

| Check | Result |
| --- | --- |
| Size of apps/hello | 6,965,760 bytes at BASE, 6,966,272 after Task 1 and after Task 2: 512 more; limit of this plan 1,000, `max_bytes` 7,119,974 |
| `cargo test --workspace --no-fail-fast` | 6223 passed, 0 failed, 1 ignored (6199, 0 and 1 at BASE; 24 tests are new). No "FAILED" and no "warning:" line. 82 lines have the word "error", the same 82 as at BASE: names of tests, and messages that the surface-loss tests expect |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0; dispatcher_queue.rs 2 of 3 ported, dispatcher_timer.rs 12 of 14, all of them pass |
| stub-gate, core-purity, skia-gate | exit 0 |
| `image-diff --all` | `83 golden(s), 0 failed; 1 more not rendered in this run, 0 failed` |
| Candidates against a run of BASE | 84 of 84 byte for byte the same |
| uno-capi: host_contract, host_contract_preinit, threads | 27, 1 and 4 passed |
| `git diff --stat BASE` over the three golden folders, Cargo.lock, size-budget.toml, uno-element and uno-host-headless | empty |
| Existing tests edited | none |

The tests ran on Windows only; macOS and Linux are for CI. The browser scenario was not run: the plan has none.

## Findings about upstream

1. **A changed interval, `DispatcherTimer`.** WinUI (timer.cpp:89) and Uno (`Restart`) count the new interval from the last tick; the port counted it from the change, and a test of the port held that. From 300 to 600 ms after 100 ms the tick came 600 ms after the change, upstream 500 ms. Repaired at the review: `an_interval_set_while_running_counts_from_the_last_tick` replaces the old test, and `when_change_interval_higher` has an upper bound now. Both were red first (250 ms for 400 ms; `600000000 ns after the change`). The deviation record is gone.
2. **A changed interval, `DispatcherQueueTimer`.** Uno leaves the scheduled tick alone and uses the new interval after it. The port moved the tick. Repaired. An interval that is set in a tick still counts from that pump, as before (`an_interval_set_in_a_tick_counts_from_that_pump`, green on the old code too); animated images and `RepeatButton` need that.
3. **The end of a tick.** WinUI (`WorkComplete`) and Uno (`RaiseTick`) count the next interval from the end of the handlers. The port does so now when the clock of the queue moved in a handler. No host moves it there today, so for real slow handlers and late pumps the difference stays: the next tick counts from the time the last one was due. To count from each late pump would change `next_wake`, which this plan forbids. Record: `15-02-timer-keeps-its-beat.md`.
4. **An interval of 0** is 1 ns in the port, as before. Uno waits at least 1 ms, and WinUI ticks once for each frame. So a timer without an interval that is left running wakes a host again at once, without end. Not repaired, because it changes `next_wake`.

## Deviations from Plan

**1. dispatcher_timer.rs needed no change for CO-63.** The change from ticks to nanoseconds saturated already.

**2. [Rule 1] Repairs for findings 2 and 3**, as the plan asks when an upstream test shows a difference. `DispatcherQueueTimer` has no source in WinUI, so Uno decides there.

**3. [Rule 2] `is_repeating` and `set_is_repeating`** are new; `When_ScheduleRepeatingWorkItem` and `When_ScheduleNonRepeatingWorkItem` need them.

**4. The inventories were written by a script**, not by `port-status --capture`, which stops on a header of scroll_viewer.rs (see 15-01). The names were compared with the upstream files; `port-status --check` accepts them.

**5. More tests than the plan lists**: `advance_without_timers_changes_only_the_time`, `a_timer_dropped_in_its_tick_leaves_no_wake`, `an_interval_set_in_a_tick_counts_from_that_pump`.

**6. The type of b7c2ae62 is `test`**, but the commit also has the repairs of findings 2 and 3 and the two new functions.

**n/a:** both `When_Exception_In_Tick` (a Tick handler is an `extern "C"` function, and a panic in it ends the process in every profile) and the test about the continuation of C# tasks. `Given_NativeDispatcher.cs` is not cited; its order of priorities is covered by `run_async_runs_in_next_pump_and_idle_after_low`.

## For later plans

**15-10**

- `queue.id()` is a `u64`, never 0, and never given twice in the process. It also answers on another thread. For the queue of today: `DispatcherQueue::get_for_current_thread().map(|queue| queue.id())`.
- `uno_init` still drops the old queue first. That is no longer needed, and it does no harm.
- When a queue is replaced while a handle to it lives, `try_enqueue` on the old handle still answers true and the work never runs. Compare ids; do not trust the answer.

**15-04**

- `queue.advance(now_ns)` gives `Err(WrongThread)` on another thread and when a newer queue replaced this one. An earlier time is `Ok` and changes nothing.
- It does not change `next_wake`. A timer that became due by `advance` fires in the next pump, also when that pump gets an earlier time.
- When the driver calls `advance` from inside a Tick handler, that timer counts its next interval from the new time.
- A timer that outlived its queue still says that it runs, but it never ticks. `start` puts it on the queue of today.

**Every host**

- `next_wake` can now be `Some(u64::MAX)`: a timer that never fires. The C interface uses that value for "none", which fits. `HeadlessHost::run_until_idle` sees it as pending, like any timer, and ends with `NotIdle`.
- **CO-63 is closed in the core; the hosts were not tested with such a timer.** `control_flow` in crates/uno-host-win32/src/host.rs adds the wake to an `Instant`, and that sum panics when it does not fit. On Windows x64 `Instant::now()` plus `u64::MAX` ns fits (tried with a small program); other systems were not tried. `checked_add`, with `Wait` when it fails, is safe everywhere, as the research says. The needless wake of each second in `arm_timer` is still there.

## Threat model

- T-15-04: `the_longest_interval_never_fires`, `a_repeating_timer_at_the_end_of_time_does_not_overflow`.
- T-15-05: `an_old_timer_stops_no_new_one`.
- T-15-SC: Cargo.lock is unchanged.

## Known Stubs

None.

## After the review

The rule for a changed interval was repaired after the runs above. All checks ran again on the result: 6223 passed, 0 failed, 1 ignored; clippy, port-status, stub-gate, core-purity and skia-gate exit 0; image-diff 83 goldens, 0 failed; hello 6,966,272 bytes, as before the repair.

## Self-Check: PASSED

The files of this summary exist, and 652f3306 and b7c2ae62 are in the branch.
