---
phase: 15-one-host-driver
plan: 10
subsystem: element-tree
tags: [dispatcher, live-tree, content-root, thread-exit, restart]

requires:
  - phase: 15-02
    provides: "DispatcherQueue::id, a number that no other queue of the process has"
provides:
  - "The mark 'a work item waits' holds the id of its queue (CO-65, part 2)"
  - "The list of events that wait has no destructor (CO-66)"
  - "ContentRoot::set_root_visual(None) without a queue, and a drop without a queue that runs no code of the app (CO-161)"
  - "live_tree::leave_silently"
  - "tests/ends.rs and tests/ends_main.rs: replaced queues, roots without a queue, threads that end"
affects: [15-04, 15-11, 28-05, 28-07]

actuals:
  tokens: 9574
  tasks: 2
  commits: 2
  plan_head_before: 206839a3f1182cc8460a3c147777fe932d5e58cc
  plan_head_after: d6386570a5b39e7419a0081c2061465543fb62e3

tech-stack:
  added: []
  patterns:
    - "A test of the end of a thread starts itself as a child process, in both orders of the thread-locals; ends_main.rs does it on the main thread"

key-files:
  created:
    - crates/uno-element/tests/ends.rs
    - crates/uno-element/tests/ends_main.rs
  modified:
    - crates/uno-element/src/event_manager.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/tests/support/mod.rs
    - crates/uno-element/tests/combo_box_editable.rs
    - crates/uno-element/Cargo.toml
    - crates/uno-meta/src/dynamic_metadata.rs
    - crates/uno-styling/src/framework_theming.rs

key-decisions:
  - "Without a queue a root only takes the live mark off its elements, and off the list that waits for Loaded; an open popup keeps IsOpen = true, because writing it runs code of the app"
  - "A class that was registered at run time is known by the number of its vtable, so the silent walk needs no lookup for it"

requirements-completed: []

duration: 75 min
completed: 2026-12-31
status: complete
---

# Phase 15 Plan 10: Roots, queues and threads that end in any order, Summary

**The next dispatcher queue of a thread gets its Loaded and Unloaded events, a thread may end while events wait or while an app still runs, and a content root may go before or after its queue.**

BASE is `206839a3`.

## CO-66 was red

It could be made red, on Windows, so the repair is proved and not only read from the code. An element that waits for its Unloaded has a handler whose release function uses a thread-local of the app. When that thread-local is made after the list of waiting events, it goes first, and the process ends with `0xc0000409`. This is so on a second thread and on the main thread. The other order is good on Windows; the test tries both, because the order differs by system.

The chain that the item names (a bound TextBlock) was not seen to abort. `8419d46b` cut it, as the plan says.

**The second child process found one more abort that no item names.** An app with an open popup that never ended aborted at the end of its thread, in both orders and on both kinds of thread: the drop of the root state closed the popup, which wrote `IsOpen` and asked a thread-local that was gone. Repaired in Task 2.

## Commits

| Commit | What |
| --- | --- |
| 62e0dcc8 | fix: the id of the queue in the mark, no destructor for the waiting events, the first tests (Task 1) |
| d6386570 | fix: the three ways out of a root, the order in `TestRoot` (Task 2) |

## Red runs

On the code of BASE (Task 1), and on the code of Task 1 (Task 2):

| Test | Message |
| --- | --- |
| `loaded_goes_on_after_the_queue_was_replaced` | `the new queue came first: false`, left `[]`, right `["next loaded"]` |
| `unloaded_of_the_old_app_comes_with_the_next_queue` | left `[]`, right `["parent unloaded", "child unloaded", "next loaded"]` |
| `a_thread_that_ends_with_events_that_wait_ends_well`, second thread | `["last: exit code: 0xc0000409"]` |
| the same in ends_main.rs, main thread | `["last: exit code: 0xc0000409"]` |
| `an_app_that_never_ended_ends_well`, both threads | `["first: exit code: 0xc0000409", "last: exit code: 0xc0000409"]` |
| `content_can_be_taken_out_without_a_queue` | left `Err(NoDispatcherQueue)`, right `Ok(())` |
| `an_element_of_a_dropped_root_enters_another_root` | `an element of type TypeIndex(12) is live` |
| `the_silent_walk_runs_no_code_of_the_app` | left `["IsOpen"]`, right `[]` |

With one rule left out:

| Rule left out | Red test | Message |
| --- | --- | --- |
| the mark counts only for the queue of today | `a_second_test_root_gets_its_loaded_events_in_time` | left `[]`, right `["one unloaded", "two loaded"]` |
| a work item on the queue of today counts | `a_work_item_on_the_queue_of_today_is_the_only_one` | `the event of the handler waits for the next pass` |
| a class of the app is asked as its class of the port | `the_silent_walk_runs_no_code_of_the_app` | `calls of the class of the app`, left 1, right 0 |
| the element leaves the list that waits for Loaded | the same | left `["late loaded", "next loaded"]`, right `["next loaded"]` |
| the drop without a queue is silent | the same | left `["focus lost", "written", "IsOpen"]`, right `[]` |
| `unregister_theme_root` uses `try_with` | `an_app_that_never_ended_ends_well` | `AccessError` in `unregister_theme_root`, both orders |
| `base_of` uses `try_with` | the same | `AccessError` in `dynamic_metadata::base_of`, order "last" |

## Checks, all on d6386570

| Check | Result |
| --- | --- |
| Size of apps/hello | 6,966,272 bytes at BASE and after: 0 more; limit of this plan 2,000, `max_bytes` 7,119,974 |
| `cargo test --workspace --no-fail-fast` | 6232 passed, 0 failed, 1 ignored (6223, 0 and 1 at BASE; the 9 new ones are in ends.rs). ends_main.rs has no harness and is not in the count; it ran and ended well. No "FAILED" and no "warning:" line. 82 lines have the word "error", the same 82 as at BASE but for a process number in two file names |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0 |
| stub-gate, core-purity, skia-gate | exit 0 |
| `image-diff --all` | `83 golden(s), 0 failed; 1 more not rendered in this run, 0 failed` |
| Candidates against a run of BASE | 84 of 84 byte for byte the same |
| `git diff --stat BASE` over the three golden folders, Cargo.lock, size-budget.toml | empty |
| `grep -c 'work_queued: bool'` in event_manager.rs | 0 |

The tests ran on Windows only; macOS and Linux are for CI. The browser scenario was not run: the plan has none.

## Existing tests that saw the new order in `TestRoot`

Two runs of uno-element with the code of Task 2, one with the old order and one with the new, show three:

| Test | What changed |
| --- | --- |
| `a_handler_may_open_the_list_after_each_close` (combo_box_editable.rs) | Red with the new order, **edited**. Its handler opens the list again after each close. The Unloaded of one page now comes while the next page lives; it closes the old list, and the handler opens it again, in the window of the next page. The test now lets each page go, and raises its events, before the next one. No expectation changed |
| `a_flyout_of_a_window_that_is_gone_opens_in_another_window` (flyout.rs) | Green and unedited, but only because the root now goes while there is a queue. With the old order it is red after Task 2, see the limit below |
| `content_root_dropped_during_display_mode_closes_keytip_without_leak` (key_tips.rs) | The same |

What the first one shows is real: a popup without a live root opens on the newest root of the thread (Uno's rule for the core window), so a control of an old app can open something in the window of the new one. A clean end that raises the waiting events prevents it.

No expectation of an upstream test changed.

## A limit of the drop without a queue

**A popup or flyout that is open when its root goes without a queue still says that it is open.** At BASE it was closed there, and that ran observers and bindings of the app. The plan asks for the silent way. After that:

- A `Popup` that is closed and opened again works in the next root (tested, with a parent and without).
- A `Flyout` opens at another target, after its Closing and Closed events. **At the same target `ShowAt` does nothing until the app calls `Hide`.** Both tried once with a test that is not committed.
- A `ToolTip`, a `ContentDialog` and the list of a `ComboBox` keep their own state too (from reading).

All three hosts still let their queue go before their root, so until 15-04 a host that is dropped goes this way. `end` must close them.

Also from reading: children that only a class of the app knows, and its class of the port does not, stay live. And the release functions of handlers still run when the last reference to an element goes, as before; the walk does not call them, but the drop of the tree after it does. An element that is freed at the end of a thread can therefore still run such a function.

## Deviations from Plan

**1. [Rule 3] Two files outside the list, one line each.** `unregister_theme_root` in uno-styling and `dynamic_metadata::base_of` in uno-meta use `try_with`. The child process aborted in both. The lookup the plan means with "a lookup that fails" is the one of the class in the registry of run-time types. The walk does not need it, as it reads the number in the vtable. `base_of` is the type check inside `get_value`, which the walk still reaches.

**2. The main thread needs a second test file.** The test harness runs each test on a thread of its own, also with `--test-threads=1`. So tests/ends_main.rs is a program without harness that runs the scenarios of ends.rs, and Cargo.toml names it. Cargo.lock does not change.

**3. `an_app_that_never_ended_ends_well` is in the commit of Task 2**, because it stays red until the popups go silently.

**4. The silent walk also takes the element off the list that waits for Loaded.** The plan says "the live flag and nothing else". Without this the Loaded handler of a dropped tree runs in the next app.

**5. One existing test is edited**, see above.

**6. Two tests more than the plan lists**: `a_work_item_on_the_queue_of_today_is_the_only_one` and `a_second_test_root_gets_its_loaded_events_in_time`.

## For later plans

**15-04**

- **The try that was asked for:** with the headless host letting its root go first (an empty root in `_root`), `a_dropped_host_leaves_the_next_one_its_loaded_events` stays green, unedited. So do all 42 tests of uno-host-headless and the 14 of goldens_catalog, and the 65 pictures of the catalog are byte for byte those of BASE. Tried on the working tree of Task 2, not committed. By that, `_root` is no longer needed; its comment still tells the old reason.
- With the root first, the Unloaded events of a dropped host wait in the thread and come in the first dispatcher pass of the next one that has a work item. `end` should pump once after it took the content out, before the queue goes.
- `end` can call `set_root_visual(None)` also when the queue is gone, but it is better before. Tried once, not committed, with a page that holds a focused TextBox with a pending edit, an open Popup, a ToolTip, a class of the app, an element that waits for Loaded, and with and without an open Flyout: the answer is Ok, nothing stays live, the popup is closed, and the Unloaded events come once the next queue gets a work item. Two differences from the same call with a queue. A new queue that gets no request delivers nothing of the old. And LostFocus is raised at once, inside the call, since `focus_manager.rs` has no queue to post it on (not changed by this plan); with a queue the app did not see it at all in this tree.
- Close popups, flyouts, tool tips and dialogs in `end`, while the queue lives.
- `schedule` now answers `NoDispatcherQueue` whenever there is no queue. Before, a stale mark made it answer Ok.

**15-11**

- A test with a second app on one thread: pump the queue once after the root is gone, or expect the Unloaded events of the first in the second.
- The scenarios of ends.rs are a list, `SCENARIOS`. One more line there runs on both kinds of thread and in both orders.

**28-05, 28-07**

- In event_manager.rs only the field (`work_queue`, 0 for none), its three uses and the wrapper of `PENDING` changed. `remove_from_loaded_list` still uses `try_with`, which can no longer fail.

**14-07**

- The body of `children_of` in live_tree.rs moved to `children_as(element, class)`. A change to `children_of` from another branch belongs there.
- "Class of the app" in the silent walk means a type number at or above `DYNAMIC_BASE`. A Rust vtable that uses a number of the port with its own `for_each_child`, like the panels in tests/support, is still walked with its own function.

## Not checked

- macOS and Linux (only CI can).
- ToolTip, ContentDialog and ComboBox after a drop without a queue: from reading only.
- A class of the app with a hook for default values, in the silent walk: from reading, the C interface cannot make one.

## Threat model

- T-15-09: `a_thread_that_ends_with_events_that_wait_ends_well`, `an_app_that_never_ended_ends_well`, each on two threads and in two orders. What stays is named in the limit above.
- T-15-10: `the_silent_walk_runs_no_code_of_the_app`.
- T-15-11: accepted, as planned.
- T-15-SC: Cargo.lock is unchanged.

Each child process turns the error dialogs of Windows off for itself, and the parent ends it after one minute.

## Known Stubs

None.

## Self-Check: PASSED

The files of this summary exist, and both commits are in the branch.
