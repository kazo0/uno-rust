---
phase: 15-one-host-driver
plan: 01
subsystem: hosting
tags: [host, dispatcher, composition, headless, frame-schedule]

requires: []
provides:
  - "uno_element::host_driver: HostDriver, Next, FrameOutcome, DriverError and the pause rule"
  - "HeadlessHost on the driver, with driver(), set_visible() and run_due()"
  - "Key tips that a timer or posted work opens ask for their frame"
  - "The inventory of Given_CompositionTarget.cs: 18 tests, 4 ported"
affects: [15-04, 15-05, 15-06, 15-07, 15-08, 15-10, 15-11, 16]

actuals:
  tokens: 15203
  tasks: 2
  commits: 3
  plan_head_before: ad80ca4d47ec5f3cdf4b37ceed3e5550ced373b8
  plan_head_after: aab5c9a5e0d13eef47d998781306105b36ca144e

tech-stack:
  added: []
  patterns:
    - "A host asks the driver after each call: draw now, wake at a time, or nothing"
    - "Every begin_frame has its finished, also before an error is returned"
    - "A test uses run_due to see whether a change asked for its frame; run_until_idle draws anyway"

key-files:
  created:
    - crates/uno-element/src/host_driver.rs
    - crates/uno-element/tests/host_driver.rs
    - crates/uno-host-headless/tests/idle.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_CompositionTarget.cs.json
  modified:
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/key_tip_manager.rs
    - crates/uno-host-headless/src/headless_host.rs
    - crates/uno-host-headless/src/lib.rs

key-decisions:
  - "The driver drops its root before its queue, as planned; HeadlessHost keeps one more Rc of the root, so its own drop stays as it was"
  - "DriverError has the dispatcher and the layout only; an error of the drawing belongs to the host"
  - "set_visible acts on a change only"
  - "The driver never uses a time older than the latest pump of its queue"

patterns-established:
  - "Compare the pictures of a change of the host byte for byte with BASE; the image policy hides small moves"

requirements-completed: []

duration: 75 min
completed: 2026-12-31
status: complete
---

# Phase 15 Plan 01: One HostDriver, used by the headless host, Summary

**`HostDriver` in uno-element holds the queue and the content root of a window and answers after each call with "draw now", "wake at this time" or nothing; the headless host draws through it, and its 65 catalog pictures are byte for byte those of before.**

BASE is `ad80ca4d47ec5f3cdf4b37ceed3e5550ced373b8`.

## Commits

| Commit | What |
| --- | --- |
| 4a7ff7af | feat: the driver, the headless host on it, tests/idle.rs (Task 1) |
| 33d421ff | fix: the pause after `Empty`, the frame for key tips, tests/host_driver.rs, the inventory (Task 2) |
| aab5c9a5 | fix: the drop order of the headless host (found by comparing pictures with BASE) |

## Public methods of `HostDriver`

| Method | Note |
| --- | --- |
| `new(queue)`, `content_root()` | as planned |
| `queue()` | new against the plan, see deviation 1 |
| `input(&event, now_ns)` | the time is not used yet; 15-04 moves the clock with it |
| `drain(now_ns) -> Result<Next, DispatchError>` | one pump |
| `next(now_ns) -> Next` | reads only |
| `begin_frame()` | |
| `frame(now_ns, factory, settle) -> Result<FrameSnapshot, DriverError>` | |
| `finished(outcome, now_ns) -> Next` | `Shown`, `Again`, `Later`, `Empty` |
| `owe_frame()`, `set_visible(bool)`, `is_visible()` | |
| `failures() -> u32` | failed frames in a row |
| `frames() -> u64` | frames begun, shown or not |
| `drains() -> u64` | calls of `drain`, not the pumps of the settle rounds |

`HeadlessHost` has three new methods: `driver()`, `set_visible(bool)` and `run_due(now_ns) -> Result<Next, HostError>`. No signature that was there changed.

## Red runs

| Test | Rule left out | Message |
| --- | --- | --- |
| `a_hidden_page_draws_nothing` | `next` does not look at `visible` | `hidden for 0 s`, left `Next { draw: true, wake_at_ns: None }`, right `Next { draw: false, wake_at_ns: None }` |
| `a_timer_of_the_app_goes_on_while_hidden` | the same | left `Next { draw: true, wake_at_ns: Some(100000000) }`, right `Next { draw: false, wake_at_ns: Some(100000000) }` |
| `a_frame_with_an_error_does_not_stop_the_next` | no `finished(Later)` | panicked at `the end of the pause`: no pause and no draw, the frame stayed in flight |
| `an_animated_image_stops_when_a_handler_hides_the_page` | no `window_hidden` at the end of `frame` | `the image goes on while it is hidden` |
| `a_failed_first_frame_is_owed` | `Empty` counts as `Shown` | `nothing was ever shown`, left `Next { draw: false, wake_at_ns: None }`, right `Next { draw: false, wake_at_ns: Some(1016000000) }` |
| `a_layout_that_fails_pauses` | the same | `round 1: a pause, not the next frame at once` |
| `key_tips_without_a_key_give_a_draw` | no `request_frame` | `by a timer: false` |
| `a_dropped_host_leaves_the_next_one_its_loaded_events` | the host has no `Rc` of the root of its own | `host 2: Loaded is posted`, left `None`, right `Some(0)` |

`a_hidden_animated_image_stops_by_itself` was red once for a fault of the test (the image was still loading). It was not seen red for its rule; `an_animated_image_stops_when_a_handler_hides_the_page` was.

## Checks, all on aab5c9a5

| Check | Result |
| --- | --- |
| Size of apps/hello | 6,964,736 bytes at BASE, 6,965,760 after: 1,024 more; limit of this plan 5,000, `max_bytes` 7,119,974 |
| `cargo test --workspace --no-fail-fast` | 6199 passed, 0 failed, 1 ignored (the doc example of control_template.rs) |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0; host_driver.rs has 4 of 18 ported, 4 of 4 pass |
| stub-gate, core-purity, skia-gate | exit 0 |
| `image-diff --all` | 83 pictures of this run and the committed `s01-scene`, 0 failed |
| Catalog pictures against a run with the headless host and the key tips of BASE | 65 of 65 byte for byte the same; the other 18 pictures were compared by `image-diff` only |
| `git diff --stat BASE` over uno-host-win32, uno-host-wasm, uno-dispatch, uno-host | empty |
| `git diff --stat BASE` over the three golden folders, Cargo.lock, size-budget.toml | empty |
| Existing tests edited | none; the diff has only new test files |

The browser scenario was not run: the plan has no browser check, and the browser host does not use the driver yet. The tests ran on Windows only; macOS and Linux are for CI.

## Deviations from Plan

**1. [Rule 3] `queue()` is an extra method.** The idle rule of `run_until_idle` asks the dispatcher for `next_wake()`, and the queue is now in the driver.

**2. `DriverError` has no variant for the drawing**, although the plan names one. `composition_target::frame` returns only `LayoutError`, and the replay belongs to the host, which has `HostError::Skia`.

**3. [Rule 1] The headless host keeps a second `Rc` of its content root, dropped last.** The plan asks for "root before queue" in the driver and also for the pictures of before. With the first alone the second was false: seven RangeProgress pictures moved, inside the policy (from 26 to 54 differing pixels of about 73 allowed). `image-diff` was green; only the comparison with BASE showed it. Cause:

- `ContentRoot::drop` leaves the live tree when there is a queue, and that posts the Loaded work item (event_manager.rs:276-290).
- The queue then goes with the item in it, and `work_queued` stays true on this thread.
- The next host gets no Loaded in a pump, only in a frame, so its animations start one step later.

The driver keeps the planned order. The host lets its queue go before its root, as at BASE, which is also what 15-04 asks for ("leave its drop as it is"). One thing is not as at BASE: the drawing factory and the target now go before the tree, not after it. All tests pass with that.

**4. The inventory was written by a script.** `cargo xtask port-status --capture` stops with exit code 3 on a header that has nothing to do with this plan: crates/uno-element/src/scrolling/scroll_viewer.rs:7 names two line ranges in one `Port of:` line. The 18 names were compared with the upstream file; `port-status --check` accepts the result.

**5. More tests than the plan lists**, for the rules that the plan states without a test: a driver without content, `Again`, a time that goes back, a window that is seen again, the order of commit and settle rounds, the caret, and a handler that hides the page.

## For later plans

**For every host**

- **A driver that is dropped without `end` leaves its thread dirty** (deviation 3). Until 15-04 a second driver on the same thread gets its Loaded events late. The pump after the clearing in `end` cures it. Without `end`, only the headless host is protected.
- `wake_at_ns` can be `Some(0)` or a time that is over. Both mean: call `drain` now.
- During a pause `owe_frame` and `set_visible(true)` do not shorten it. A repaint can wait up to one second after repeated faults, as the table of the plan says.

**15-04**

- `input` has the parameter `_now_ns`. `frame`, `next` and `finished` go through the private `time()`, which takes the later of the given time and `queue.now_ns()`.
- `HeadlessHost::_root` holds the content root until the host is dropped. A test that looks for a dead `ContentRoot` after `end` has to drop the host first, or `end` has to come with a way to let it go.
- `a_dropped_host_leaves_the_next_one_its_loaded_events` must stay green.

**15-06, 15-07**

- Take the queue from `queue()` and the root from `content_root()`.
- `set_visible` may be called with each event of the system; only a change does something.
- Call `finished` before an error is handed on, in one place, as `HeadlessHost::draw` does.
- `Empty` looks at `frame_status().again` only. An animation that merely waits is rest plus its wake.
- 15-07 removes `retry_delay` and its tests from the Windows host; they are in host_driver.rs.
- Not tested, from reading only: the caret of a focused text box is an ordinary timer, so it goes on waking a hidden window unless that window is also deactivated.
- A page that loads images gives many `Some(0)` wakes at its start, one for each file name with a scale that is tried.

**15-10, 15-11**

- 15-10 puts the root before the queue in `TestRoot`. That is the order that leaves `work_queued` set (deviation 3), so a second `TestRoot` on the same thread gets its Loaded events late. Pump the queue once after the root is gone, or expect such tests to change.
- `LayoutError::Cycle` can leave a clean tree, and the next frame then succeeds. A test for a layout that fails for good has to make it dirty again in each round, as `a_layout_that_fails_pauses` does.

**When pictures matter:** compare the candidates byte for byte with those of BASE. `image-diff` alone would have hidden deviation 3.

## Given_CompositionTargetFrameDispatcher.cs

The file is not cited. `raise_rendering` (composition_target.rs:92) copies the handlers, ends the borrow and then calls them.

- A handler that removes itself: `subscription_changes_during_rendering_apply_next_frame` in crates/uno-element/tests/rendering.rs shows it.
- A handler that raises `Rendering` again from inside: no existing test shows it. From the code it meets no open borrow. The new `a_call_from_a_handler_finds_the_driver` shows calls from a `Rendering` handler into the driver, which is less.

## Threat model

- T-15-01: `a_layout_that_fails_pauses`, `the_pause_doubles_to_one_second`.
- T-15-02: `a_call_from_a_handler_finds_the_driver`.
- T-15-03: `a_time_that_goes_back_does_not_begin_the_pause_again`; the sums saturate.
- T-15-SC: Cargo.lock is unchanged.

The prohibition "no loop, no thread and no clock in the driver" has no test. The struct has the root, the queue and `Cell`s of flags, counters and one time; it starts nothing.

## Known Stubs

None.

## Self-Check: PASSED

The files of this summary exist, and 4a7ff7af, 33d421ff and aab5c9a5 are in the branch.
