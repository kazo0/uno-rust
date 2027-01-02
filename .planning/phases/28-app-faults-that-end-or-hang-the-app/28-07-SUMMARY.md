---
phase: 28-app-faults-that-end-or-hang-the-app
plan: 07
subsystem: controls
tags: [loaded, selection, collections, x-bind, reentrancy, unhandled-exception]

requires:
  - phase: 28-01
    provides: "uno_props::handler_nesting with the limit of 250, loop_stopped, the quiet state and the report to the app"
  - phase: 28-03
    provides: "add_framework_handler and register_framework_callback, the doors for listeners of the port"
provides:
  - "Endless Loaded handlers: 250 rounds and one report, then one round for each pass, with input and drawing in between"
  - "Endless SelectionChanged handlers, collection observers and x:Bind updates end after 250 rounds with one report and a state that fits together"
  - "The listeners of x:Bind count as listeners of the port"
affects: [28-05, 28-08, 28-09, 14]

actuals:
  tokens: 22227
  tasks: 3
  commits: 5
  plan_head_before: 21524315bbfc9fb5d4ecfec81f3392c60cabd4d4
  plan_head_after: 9ba6ffb70d7ca5332aaf5104ef308fedf2dcd7fa

tech-stack:
  added: []
  patterns:
    - "A queue that code of the app can fill while it is worked off uses Rounds::go_on (observable_vector.rs) before each entry"
    - "A loop is closed, with its queue empty and its flags back, before the report is delivered, because the report runs code of the app"

key-files:
  created:
    - crates/uno-element/tests/handler_loops.rs
    - tracking/deviations/28-07-loops-of-handlers-end.md
  modified:
    - crates/uno-element/src/event_manager.rs
    - crates/uno-element/src/observable_vector.rs
    - crates/uno-element/src/selectors/selector.rs
    - crates/uno-element/tests/listener_doors.rs
    - crates/uno-xamlc/src/bind/bindable.rs
    - crates/uno-xamlc/src/bind/phase.rs
    - crates/uno-xamlc/tests/generated/parity/helpers.rs
    - crates/uno-xamlc/tests/generated/xbind/helpers.rs
    - crates/uno-xamlc/tests/generated/xbind_templates/helpers.rs
    - crates/uno-xamlc/tests/xbind.rs
    - crates/uno-xamlc/tests/xbind_templates.rs

key-decisions:
  - "A loop has a second limit next to the 250 rounds: 2,500 answered entries in a queue and 10,000 answered Loaded events, because a loop that doubles never reaches round 250"
  - "A loop also ends when a loop or chain inside of it was stopped, because it would start that one again in each round"
  - "The Reset of a collection is repeated until no observer that gets it answers, so the last thing a list sees is the final state"

requirements: [OBJM-10]
requirements-completed: []

completed: 2027-01-01
status: complete
---

# Phase 28 Plan 07: Loops of Handlers End Summary

**Handlers of Loaded, SelectionChanged, a collection or an x:Bind that start each other again without an end no longer hang the app. The app gets one error, and the control shows afterwards what its properties say.**

OBJM-10 is not ticked; the orchestrator does that.

**One check is red on this PC, and it is not from this plan:** five tests of `surface_loss_win32` cannot read the pixels of their window. See "The red check".

## Commits

| Commit | What |
|--------|------|
| c8844c98 | test: the loops of uno-element, red |
| 429e0c69 | feat: endless Loaded handlers spread over the passes (Task 1) |
| 94af12c5 | feat: endless selection and collection changes end (Task 2) |
| 4c00f823 | feat: an x:Bind that feeds itself ends, with its tests and the record (Task 3) |
| 9ba6ffb7 | test: the listeners of x:Bind belong to the port |

BASE is 21524315.

## What happens now

| Loop | At the limit | After it |
|------|--------------|----------|
| Loaded | one report | each pass of the dispatcher and each frame raises one round, or stops after 250 answered events. When the list is empty, all is as before |
| Selection | the queue is dropped; one check against the items, which the app hears; one more without the app, which writes the three properties back; one report | the next click selects with one event |
| Collection | the queue is dropped; one Reset to every observer, again to those that remain when one of them answered; one report | the next change raises one change |
| x:Bind | one last transfer without a listener of the app; one report | target and source are equal |

**The answer of the owner (28-CONTEXT.md, below D-06, 2026-12-31):** "yes, an element with more than 250 ancestors gets no `Loaded` after the limit of rounds, as an exception to D-06. It gets it when it is moved higher up." It is the one condition `loaded_is_too_deep`.

**Unloaded of an element that never got Loaded:** it comes once when the element leaves the tree, as in WinUI, which does not ask whether Loaded was raised. `runaway_loaded_left_out_then_moved_up` has this.

**T-9-59, T-9-72 and T-9-73 of milestone 1.0.** T-9-59 was closed because the work item never queues itself again. It does so now in the slow state, once for each pass. It stays closed, because input and drawing come in between; a test clicks a button between two passes. T-9-72 and T-9-73 are closed with this plan. The archived files are unchanged.

## Red runs

On BASE with the new tests. Each handler gives up after 10,000 calls.

| Test | Before |
|------|--------|
| `runaway_loaded_is_spread_over_the_passes`, `runaway_loaded_raises_one_round_in_a_frame` | `left: 10001`, `right: 250` events in one pass |
| `runaway_begins_with_the_251st_loaded_handler` | `left: 251`, `right: 250` |
| `runaway_loaded_that_doubles` | `40001 events in one pass` |
| `runaway_loaded_into_the_last_element`, `..._left_out_then_moved_up`, `..._in_one_window_leaves_the_others_alone`, `..._when_the_report_adds_an_element` | `left: 0`, `right: 1` reports |
| `runaway_selection_ends_with_one_state` | `left: 10001`, `right: 250` calls |
| `runaway_selection_with_a_removed_item`, `..._that_doubles`, `..._when_the_report_selects` | `left: 0`, `right: 1` reports |
| `runaway_collection_ends_with_the_same_items`, `..._begins_with_round_251`, `..._when_the_report_appends` | `left: 0`, `right: 1` reports |
| `runaway_collection_that_doubles` | 100,001 changes |
| `runaway_binding_ends` | `left: 10000`, `right: 250` |
| `runaway_function_that_writes_its_own_source` | `left: (10000, 10000)`, `right: (251, 251)` |
| `runaway_nested_with_a_binding_in_the_chain` | `10000 answers` |
| `runaway_binding_when_the_report_changes_the_source` | `left: "answer 10000"`, `right: "from the report"` |

Green before and after: a chain of 250 Loaded handlers, 1,000 elements from one handler, 300 nested elements, a corrected selection, a collection that empties itself, 1,000 items from one observer.

`runaway_selection_with_an_observer`, `runaway_collections_that_feed_each_other` and `the_listeners_of_a_binding_are_not_those_of_the_app` came later. They were proved with the mutations below.

## The tests can fail

Each line was taken out or changed, and then put back.

| Left out | Red |
|----------|-----|
| The write-back, which is the second check of the selection | `runaway_selection_with_a_removed_item`: `SelectedIndex is 0`, `left: Null`, `right: Str("a")` |
| Both checks | `runaway_selection_ends_with_one_state`: `SelectedIndex is 0`, `left: Str("b")`, `right: Str("a")`; also the two others |
| The first check, which the app hears (step 2 of the plan) | `runaway_selection_with_a_removed_item`: 250 calls, the event for the removed item is missing |
| The quiet state around the second check | `runaway_selection_with_an_observer`: `SelectedIndex is 2`, `left: Null`, `right: Str("d")` |
| The Reset | `runaway_collection_ends_with_the_same_items`: the ListView has other items than the collection |
| The Reset is not repeated | the same test |
| `loaded_is_too_deep` | `runaway_loaded_into_the_last_element`: `left: (273, 271)`, `right: (253, 251)`; also the test about moving up |
| The limit of answered changes | `runaway_collection_that_doubles`: 100,001 changes |
| The look at loops that were stopped inside | `runaway_collections_that_feed_each_other`: 99,803 changes |
| Each of the four framework doors in the x:Bind helper | `the_listeners_of_a_binding_are_not_those_of_the_app` or `a_template_hears_of_its_context_where_the_app_does_not` |

The plan says that `runaway_selection_ends_with_one_state` is red without the write-back. Here the write-back and the check are the same call, and the first one writes too, so this test needs both of them gone.

## Checks

All ran on 9ba6ffb7.

| Check | Result |
|-------|--------|
| `cargo test --workspace --no-fail-fast`, without the injection test | exit 101: 6605 passed, 1 ignored (as before), and 5 tests of `surface_loss_win32` failed, which has its own counter. BASE: 6573 passed, all of `surface_loss_win32` green. The 32 more are the new tests |
| `uno-theme-fluent` with `--features compiled` | 552 passed, 0 failed |
| `catalog` with `--features compiled --no-fail-fast` | 112 passed, and the same 5 failed. All targets ran; the time limit of the shell ended the command just after the last line of cargo |
| `handler_loops`, also with `--release` | 24 passed |
| `xbind`, `xbind_templates`, `ported_xbind` | 70, 17 and 5 passed |
| `cargo clippy --workspace --all-targets -- -D warnings`, also for `x86_64-unknown-linux-gnu` | exit 0 |
| `port-status --check` with the log, `stub-gate`, `core-purity`, `skia-gate`, `xaml-strict`, `xaml-check` | exit 0 |
| `image-diff --all` | 83 pictures, 0 failed; one more was not rendered in this run |
| The 84 files in `target/golden-candidates` against those of BASE | all the same, byte for byte |
| `cargo xtask size` | 7,030,784 (BASE 7,027,712, +3,072); `max_bytes` is 7,119,974 and did not change |
| `tools/wasm/build.ps1 -Mode Adapter` | `ADAPTER_SMOKE_OK groups=5` |
| `loop_stopped` in the generated files | 2 files; `handler_nesting::enter` 3 files |
| `git diff --stat` of BASE in `tests/generated` of uno-xamlc | the three helpers only, written by `cargo xtask xaml-gen` |
| `git diff --stat` of BASE for `tests`, `size-budget.toml`, `Cargo.lock`, `uno-props`, `uno-dispatch`, `composition_target.rs` | empty |

### The red check

`creation_fails`, `lost_then_software`, `lost_then_again`, `empty_frames` and `close_order` of `surface_loss_win32` say `only 0 of 100 points of the window were readable`. They read the window with GetPixel. They were green in the run of BASE on the same day. Between the two runs the PC ran out of resources and the session was started again.

It was run alone again and failed in the same way. Then the same test program from the worktree of phase 28, which was built without this plan, ran twice at the same time of day: the same five failures. So the failures do not come from this plan, and something on the PC changed between the two runs. **What changed is not known.** It is not only the disconnected session, because that was disconnected in the run of BASE too. Nothing was changed for it. Until it is solved, each full run on this PC has these five failures. **To do before the merge: run `cargo test -p catalog --test surface_loss_win32` on this code again, when the pixels of a window can be read.**

## Deviations from Plan

1. **[Rule 2] A second limit.** Two new entries for each one double with every round, so round 250 never comes. A queue stops after 2,500 answered entries, Loaded after 10,000 answered events, and a slow pass after 250. 2,500 and not 10,000, because a ListView reads the whole collection at each change: two observers took about 76 s in a debug build. **The price:** an honest batch of more than 2,500 waiting changes, where another observer answers each one with a change of its own, is stopped too.
2. **[Rule 2] A loop ends when a stop happened inside of it.** Two collections that feed each other would make 250 times 250 rounds otherwise. So an honest request or change that waits in the same call is dropped, or becomes a Reset, and there can be one report more.
3. **The order of the Reset.** The plan sends it first to the observers that added changes in the last round. Here it goes to all of them, and again to the rest until nobody answers. It does not need to know who added what. Its limit is in the `ponytail:` comment: a list whose own Items have an observer that changes the source each time can miss the last change.
4. **The write-back of the selection** is a second `Op::Revalidate` in the quiet state, and not calls of `write_property`.
5. **The last transfer of an x:Bind.** The plan only leaves the loop. Then the target has the value before the last one, so one more transfer runs without the listeners of the app.
6. **`listener_doors.rs` and `xbind_templates.rs`** are not in the list of the plan. The first one now looks at uno-xamlc too, with the two places that stay code of the app; the second one has the test for the door in `phase.rs`.
7. **The nested x:Bind test** runs inside of a handler, as in an app. Outside of any handler each binding is an outermost call and reports for itself; `runaway_bindings_outside_of_a_handler_report_one_by_one` pins that.
8. The tests of Task 3 were committed together with the code. Their red run was made before it.

## Findings

- **The slow state is for the whole thread.** While one window has such a loop, chains of Loaded in other windows also get one round for each pass, and the rule with 250 ancestors holds for them too. No event is lost.
- **Collections that feed each other report once each.**
- No expectation of an upstream test changed.

## For the plans that follow

- **28-05:** after the merge run `handler_loops` again. The nested tests look only at reports about Loaded, so a report about the depth of the layout does not disturb them.
- **28-08:** the nested Loaded case runs here on a stack of 16 MiB and without frames. The case with frames on 1 MiB is there.
- **Phase 14:** take its side of the three generated helpers, keep the lines of this plan in `bindable.rs` and `phase.rs`, run `cargo xtask xaml-gen`, then `cargo xtask xaml-check`.

## Not checked

- macOS, Linux at run time, and a page in the browser.
- The injection test `synthetic_touch_and_pen_streams_arrive_as_input_events`: left out with `--skip`, because the desktop session is disconnected.
- The five tests of `surface_loss_win32` on the code of this plan, see above.

## Self-Check: PASSED

The five commits are in the branch, the files of `key-files` exist, and every number above comes from a log of this run. The one red check is named above and is red without this plan too.
