---
phase: 28-app-faults-that-end-or-hang-the-app
plan: 01
subsystem: object-model
tags: [events, dependency-properties, bindings, reentrancy, unhandled-exception]

requires: []
provides:
  - "Handlers and property callbacks of an app that start each other without an end are stopped; the app gets one error and its controls work again"
  - "uno_props::handler_nesting: enter, loop_stopped, without_app_listeners, MAX_HANDLER_ROUNDS, note_stack_top, stack_used, stops, deepest"
  - "A second door for listeners of the port: add_framework_handler_record and register_framework_callback"
  - "A binding whose source changes again at each delivery is stopped, with target and source equal"
  - "DiagnosticKind::HandlersStopped and DiagnosticKind::NumberReplaced"
  - "The time of a property change and of an event from before the guard"
affects: [28-03, 28-04, 28-05, 28-06, 28-07, 28-08, 28-09, 28-10]

actuals:
  tokens: 22264
  tasks: 2
  commits: 4
  plan_head_before: 087226e29e14a1754fafa801864e08e35de1963a
  plan_head_after: 4aca8130e2e3bf8c5f3ce50dfc114ca994f071ef

tech-stack:
  added: []
  patterns:
    - "Every place that calls code of the app asks handler_nesting::enter and keeps the value in a local until the handler has returned"
    - "A loop that gives up: without_app_listeners, then loop_stopped, then the last transfer; the report comes when the quiet value drops"

key-files:
  created:
    - crates/uno-props/src/handler_nesting.rs
    - crates/uno-props/examples/handler_cost.rs
    - crates/uno-props/tests/handler_nesting.rs
    - crates/uno-element/tests/app_faults.rs
    - tracking/deviations/28-01-binding-change-during-transfer.md
  modified:
    - crates/uno-props/src/lib.rs
    - crates/uno-props/src/events.rs
    - crates/uno-props/src/property_system.rs
    - crates/uno-props/src/dependency_object.rs
    - crates/uno-props/src/diagnostics.rs
    - crates/uno-meta/src/dynamic_metadata.rs
    - crates/uno-binding/src/bindable_object.rs
    - crates/uno-binding/src/binding_expression.rs
    - crates/uno-binding/src/property_path_listener.rs
    - crates/uno-binding/tests/property_path.rs
    - crates/uno-styling/src/application.rs
    - crates/uno-element/src/layout_manager.rs

key-decisions:
  - "A binding that is part of the chain loops and does not nest: 250 rounds, then one last transfer that no listener of the app hears of (option C, decided by the orchestrator)"
  - "Whether a hook is code of the app is decided by the class that supplies the hook, not by the type of the object"
  - "Adding a handler or an observer shows the guard the stack, so a chain under plain deep calls is counted from the top too"

requirements: [OBJM-10]
requirements-completed: []

completed: 2027-01-01
status: complete
---

# Phase 28 Plan 01: Handlers That Undo Each Other Are Stopped Summary

**One guard in uno-props stops handlers and property callbacks of an app that start each other without an end, at 250 levels or 512 KiB of stack. The app gets one error through `UnhandledException`, and ToolTip, AppBar and bindings work again afterwards.**

OBJM-10 is not ticked; the orchestrator does that.

## Commits

| Commit | What |
|--------|------|
| 6bbdd3b1 | test: the time of a property change and of an event, before the guard |
| 010ef07e | feat: the guard, events, the report, ToolTip (Task 1) |
| ef0c02e5 | feat: property changes, hooks of app classes, bindings, AppBar, the edges (Task 2) |
| 4aca8130 | fix: a binding whose source changes again at each delivery (Task 2, option C) |

BASE is 087226e2.

## How it works

`enter` is called before each handler of an event, each observer, the `changed` callback of the metadata and the property hook of a class of the app. At a limit it refuses the handlers of the app that are running already. From then on, until the outermost handler returns, every handler of the app that is running already is refused, so the way back through the chain ends at once. Writes of a property and hooks of built-in classes are never refused. Listeners of the port are refused only at the hard limit (300 levels or 640 KiB).

**The loop of a binding.** `PropertyPathListener` queues a change that comes while it delivers. A binding with an observer on its target that changes the source therefore never nests: the level stays at 3, and it ran without an end at BASE too (50,001 calls counted). The guard cannot see that. The listener now counts rounds. A round is all the changes that the round before it brought, so 1,000 writes in one callback are one round and are all delivered. After 250 rounds, or after 10,000 deliveries that were answered with another change, it drops what waits, and the last value goes to the target once more without a listener of the app.

The second number is needed because a loop with two or more writes at each delivery grows with every round; 250 rounds of it would never end.

## Red runs

| Test | Before |
|------|--------|
| `runaway_tool_tip_is_stopped_and_works_again`, `runaway_without_an_application_ends_too` | `thread '<unknown>' has overflowed its stack` (STATUS_STACK_OVERFLOW) |
| The pairs of observers, metadata callbacks and hooks; two writes; twelve handlers; inside a click | `has overflowed its stack` |
| AppBar, beside a binding, the report that loops, the deep measure | `has overflowed its stack`, with the guard switched off |
| `runaway_while_the_thread_ends` | `cannot access a Thread Local Storage value during or after destruction` |
| `runaway_with_a_binding_in_the_chain`, `runaway_with_a_two_way_binding_in_the_chain` | `10,000 calls: this does not end; source 10002, target 10002, level 3, stops 0` |
| `runaway_listener_is_stopped_and_listens_again`, `runaway_listener_with_three_writes_in_each_round` | `this does not end` after 200,000 deliveries |
| `runaway_loop_in_the_last_transfer_gives_no_second_report` | did not end in 60 seconds |

`a_thousand_writes_from_one_callback_are_all_delivered` and `two_hundred_and_fifty_rounds_are_allowed` were green before and stay green: they guard honest apps.

The tests can fail; each change was put back afterwards:

- Without the stopped state, `runaway_two_writes_in_each_handler`: `10000 calls: this does not end`.
- With the bytes counted from the outermost handler, `runaway_started_in_a_deep_measure`: `600352 bytes`, more than the limit.
- Without the quiet state in the last transfer, `runaway_with_a_binding_in_the_chain`: `left: 253.0, right: 254.0`.

## Stack

| Case | Debug | Release |
|------|-------|---------|
| ToolTip, calls at the stop | 119 | 189 |
| AppBar, calls at the stop | 125 | 197 |
| ToolTip under 100 nested Borders | 101 calls, 521,584 bytes | 152 calls, 522,688 bytes |
| ToolTip under 400 KiB of plain calls | 23 calls, 522,640 bytes | 37 calls, 524,352 bytes |
| Honest: chain of 100 bindings | level 100, 549,648 bytes | level 100, 319,968 bytes |
| Honest: 40 nested ContentControls | level 1, 3,792 bytes | level 1, 1,943 bytes |

One round of ToolTip or AppBar takes about 8 KiB in debug and 5 KiB in release. The bytes end these chains, not the levels.

## Cost

`handler_cost`, ns for one call. The first figures at 6bbdd3b1 were 158.1, 208.9 and 60.4. The comparison ran both programs in turn, seven times, while other builds used the PC:

| Case | Before, median (best) | After, median (best) |
|------|-----------------------|----------------------|
| `set_value`, no observer | 182.9 (107.1) | 176.3 (112.8) |
| `set_value`, one observer | 217.2 (146.7) | 244.0 (150.1) |
| event, one handler | 67.4 (48.6) | 78.0 (51.5) |

By the median an event is 16 % and an observed change 12 % slower, by the best run 6 % and 2 %. The PC was not quiet enough for a better answer.

## Size

| State | Bytes |
|-------|-------|
| Before the guard (6bbdd3b1) | 6,970,368 |
| After this plan | 6,977,536 (+7,168) |

`max_bytes` is 7,119,974 and did not change; 142,438 bytes are left.

## Checks

All ran on 4aca8130, the last commit with code.

| Check | Result |
|-------|--------|
| `cargo test --workspace --no-fail-fast`, without the injection test | 6272 passed, 0 failed, 1 ignored (a documentation example in `control_template.rs`, as before) |
| `uno-theme-fluent` and `catalog` with `--features compiled` | 540 and 110 passed, 0 failed |
| `app_faults`, uno-props and uno-binding with `--release` | all passed |
| `cargo clippy --workspace --all-targets -- -D warnings`, also with `--target x86_64-unknown-linux-gnu` | exit 0. Cargo prints one warning for Linux that `uno-host-win32` does not use `uno-host-headless`; its Cargo.toml is as before |
| `port-status --check` with the log, `stub-gate`, `core-purity`, `skia-gate` | exit 0 |
| `image-diff --all` | 83 pictures, 0 failed; one more was not rendered in this run |
| The 84 files in `target/golden-candidates` against those of BASE | all the same, byte for byte |
| Report lines in the whole debug suite | only from the new tests: no honest test meets the guard |

`size-budget.toml`, `tests`, `Cargo.lock`, `tool_tip.rs`, its tests and `reentrancy.rs` are unchanged.

## Deviations from Plan

1. **[Decision]** `property_path_listener.rs` and its test were not in the list. The orchestrator chose option C for the loop of a binding. Record: `tracking/deviations/28-01-binding-change-during-transfer.md`.
2. **[Rule 2]** The listener has a second limit beside the rounds, 10,000 answered deliveries, because rounds can grow.
3. **[Rule 1]** `crates/uno-meta/src/dynamic_metadata.rs` was not in the list. Two lookups now work while the thread ends; otherwise a stop there ends the process for an object of an app class.
4. **[Rule 2]** Adding a handler or an observer calls `note_stack_top()` too.
5. A handler that is refused when no other one runs (more than 640 KiB in use) is reported when the next handler returns, because the stack has no room for the report at that moment.
6. The level-251 case for properties climbs with events, because writes reach the limit in bytes first in a debug build.
7. The cases with bindings are in `app_faults.rs`, because uno-props cannot use uno-binding without a change of Cargo.lock.
8. The report goes directly to stderr, so it appears even for passing tests. The writer ignores I/O errors to avoid a panic. See the CI follow-up below.
9. The reporter is the existing public function in `application.rs`, not a private one.

The records for the guard itself (WinUI has no limit, and the app goes on) belong to plan 28-03.

## CI follow-up on 2027-01-02

The [Ubuntu run on `cf38b83d`](https://github.com/kazo0/uno-rust/actions/runs/53312904883/job/165104054398) passed the read-only indexer test. Its result landed between the diagnostic prefix and the message on the combined output stream. The tracker missed the test and rejected two rows. A writer test counted three writes before the fix. The reporter now builds the line before calling `write_all`. It still ignores I/O errors.

In 100 eight-thread runs of the property path suite, all 5,300 tests passed. None of the 700 reports contained a test result. In 29 cases a complete report followed the result before its newline. The tracker now recognizes an exact `ok` or `FAILED` before the diagnostic prefix. The old tracker rejected the same two rows on a captured run. The updated tracker passed on the same combined log with 45/45 binder and 31/31 property path tests. Missing, failed, ignored and malformed results remain non-passing.

The affected builds, strict Clippy, 288 property and binding tests and 131 xtask tests passed. The Windows executable measured 7,051,264 bytes, leaving 68,710 bytes under the unchanged maximum. Logs are under `target/28-ci-*`. Full platform checks run in CI.

## For the plans that follow

- **28-03, cost:** the event case is above 10 % by the median and below it by the best run. Measure on a quiet PC first.
- **28-03, limits:** the honest chain of 100 bindings uses 61 % of 512 KiB in release and 105 % in debug. The rule "below half of the limits" cannot be met with these limits. It is no stop, because bindings are listeners of the port.
- **28-03, listeners:** until the listeners of the port have their own door, those that still use the door of the app are left out in the last transfer of a stopped binding as well.
- **28-07:** `without_app_listeners` is there for other loops that end with a last transfer. Clear the marks of the loop before the value drops, because the app hears of the stop at that moment and may change something.
- **28-09:** `property_path_listener.rs` has changed.

## Not checked

- The whole suite with `--release` (28-03 does it), macOS, Linux at run time and the browser.
- The injection test for touch and pen was left out of the run, because the desktop session is disconnected.

## Self-Check: PASSED
