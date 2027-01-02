---
phase: 28-app-faults-that-end-or-hang-the-app
plan: 05
subsystem: layout
tags: [layout, events, reentrancy, stack, unhandled-exception]

requires:
  - phase: 28-01
    provides: "uno_props::handler_nesting with its stack figures and loop_stopped"
  - phase: 28-03
    provides: "events::raise_direct_event_to_framework, which leaves out the handlers of the app"
provides:
  - "A frame whose layout never comes to rest is drawn with the last places, and the app hears of it once"
  - "The loops of nested Arrange calls do not multiply, and the loop over SizeChanged batches ends"
  - "MAX_LAYOUT_DEPTH: 250 levels of layout or 512 KiB of stack; what is below is left out and reported once"
  - "Measure with NaN, and Arrange with NaN or infinity, count as 0 and come to rest"
affects: [28-04, 28-06, 28-07, 28-10]

actuals:
  tokens: 23460
  tasks: 3
  commits: 5
  plan_head_before: 49ba86cad7e75306672096b0e0348839266e823a
  plan_head_after: f4b55241a3aeb764560834b26cdc1af174c275f6

tech-stack:
  added: []
  patterns:
    - "A call that goes deeper into the tree during layout takes a guard from layout_manager::enter and gives up its element when there is none"
    - "A loop inside measure or arrange asks layout_manager::one_turn before it starts again"

key-files:
  created:
    - crates/uno-element/tests/layout_limits.rs
    - tracking/deviations/28-05-a-layout-cycle-does-not-end-the-frame.md
    - tracking/deviations/28-05-elements-below-250-levels.md
    - tracking/deviations/28-05-sizes-that-are-not-finite.md
  modified:
    - crates/uno-element/src/layout_manager.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/layout_storage.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/tests/layout.rs

key-decisions:
  - "Measure, Arrange and the walk along the dirty path count together towards the 250 levels, because they use the same stack"
  - "An arrange that leaves work puts its ancestors on the arrange path again; without that a dirty element is lost"
  - "One diagnostic record for each element and each of the two calls, not for each frame"

requirements: [OBJM-10]
requirements-completed: []

completed: 2027-01-01
status: complete
---

# Phase 28 Plan 05: A Layout Fault Does Not End the Frame Summary

**Whatever a handler or a panel of the app does to the layout, the frame is drawn and the app hears of it once. The layout of thousands of elements inside each other does not fill the stack, and a size of NaN comes to rest.**

OBJM-10 is not ticked; the orchestrator does that.

## Commits

| Commit | What |
|--------|------|
| 489bddc7 | feat: a layout that never comes to rest is drawn (Task 1) |
| 74fcf1f7 | feat: a tree that is nested too deep does not fill the stack (Task 2) |
| ee5fa465 | fix: sizes that are not finite count as 0 (Task 3) |
| ee6cdbd5 | docs: this summary |
| f4b55241 | test: a layout of a list that invalidates itself in arrange |

BASE is 49ba86ca. The orchestrator ran the full check there.

## Red runs

| Test | Before |
|------|--------|
| `runaway_size_changed`, `_layout_updated`, `_effective_viewport_changed`, `_three_events_in_one_window`, `_one_round_more_than_the_limit`, `_panels_in_measure`, `_report_that_changes_a_text`, `_beside_a_repeater` | `the frame is drawn: Cycle`, and 0 reports through UnhandledException |
| `runaway_size_changed_that_arranges` | never ends; the test stopped it after 10,000 calls |
| `runaway_actual_width_callback`, `runaway_panel_in_arrange` | `10000 calls in the first frame` (the limit of the test) |
| `runaway_actual_width_callback_through_update_layout` | `left: Ok(())` after 10,000 calls, `right: Err(Cycle)` |
| `runaway_actual_width_bound`, `runaway_panels_that_grow` | `this does not end`, after 60 seconds |
| `runaway_deep_tree`, `_comes_and_goes`, `_of_panels_of_the_app` | `thread '<unknown>' has overflowed its stack` |
| `runaway_deep_tree_that_moves_up`, 300 levels | 0 reports |
| `a_measure_with_nan_is_one_with_zero` | 4 measure calls with `[(inf, 50.0), (inf, 50.0), (inf, 50.0), (inf, 50.0)]`, in place of one with `(0.0, 50.0)`; the child took NaN for infinity |
| `an_arrange_with_numbers_that_are_not_finite_is_one_with_zero` | 4 arrange calls in place of 1 |
| `a_number_is_recorded_again_after_a_valid_one` | 0 records |

Three tests were green before and stay green: a layout that comes to rest in round 250, a panel that invalidates itself in its measure, and the error of a wrong RelativePanel.

`an_override_that_returns_nan_comes_to_rest` is green with and without Task 3; it guards what worked already. `runaway_layout_of_a_repeater_that_invalidates_itself_in_arrange` was written after the code and never ran red.

NaN never gave `LayoutError::Cycle`. The child was measured and arranged again each time its parent was.

## Green

| Case | Calls in the first frame | In a later frame |
|------|--------------------------|------------------|
| Callback for ActualWidth that changes the Width | 511 | 11 |
| The three events in one window | 83 | not counted |
| Panels inside each other that grow in each measure | 101,148 measures, 2.2 s in debug | 94 |
| Panel that invalidates itself in arrange | 511 | not counted |

The tests can fail. Each change was put back:

- Without the closing round the list beside the callback shows `[green, 0, 0]`, nothing after scrolling, the pixel of the popup is `[0, 0, 0, 0]` and not red, and the Button beside two endless panels is missing.
- Without the mark that the turns are used up, the callback and the panel in arrange reach 10,000 calls again, and the bound width and the growing panels do not end.

## Stack

Windows, main thread size 1 MiB. Bytes for a tree with 249 levels of layout.

| Element | Release, measure | Release, arrange | Debug, measure | Debug, arrange |
|---------|------------------|------------------|----------------|----------------|
| Border | 251,920 | 227,984 | 227,792 | 319,808 |
| Grid | 403,312 | 331,568 | stops in bytes at about 189 levels | |
| ContentControl with a template | 250,592 | 239,936 | 226,464 | 323,792 |
| StackPanel | 303,712 | 287,744 | 263,648 | 359,648 |

In a release build the 250 levels come first for all four. In debug only Grid reaches the 512 KiB before them. The tests use 250 levels in both builds.

These figures are from Task 2. Task 3 added a few words to both functions; `the_last_level_of_the_limit_is_laid_out` is green in both builds with the final code.

Layout, drawing, removing and dropping of 5,000 nested Borders work in both builds on 1 MiB.

## Size

| State | Bytes |
|-------|-------|
| BASE | 7,028,224 |
| After this plan | 7,031,296 (+3,072) |

`max_bytes` is 7,119,974 and did not change; 88,678 bytes are left.

## Checks

All ran on ee5fa465. f4b55241 only adds one test; clippy for uno-element and the tests layout_limits, layout, listener_doors and event_inventory ran again after it.

| Check | Result |
|-------|--------|
| `cargo test --workspace --no-fail-fast`, without the injection test | 6579 passed, 0 failed, 1 ignored (the documentation example in `control_template.rs`, as before) |
| `uno-theme-fluent` and `catalog` with `--features compiled` | 552 and 112 passed, 0 failed |
| Whole suite with `--nocapture --skip runaway_`, debug | 6526 passed, 0 failed, 0 lines `uno: handlers stopped` |
| The same with `--release` | 6524 passed, 0 failed, 0 lines |
| `layout_limits` with `--release`, 25 tests, and 26 after the last commit | passed |
| `cargo clippy --workspace --all-targets -- -D warnings`, also with `--target x86_64-unknown-linux-gnu` | exit 0 |
| `stub-gate`, `core-purity`, `skia-gate` | exit 0 |
| `port-status --check` with the log | exit 1 the first time, exit 0 with uno-binding run again, see Findings |
| `image-diff --all` | 83 pictures, 0 failed; one more was not rendered in this run, as at BASE |
| The 84 files in `target/golden-candidates` against those of BASE | all the same, byte for byte |
| `tools/wasm/build.ps1 -Mode Adapter` | `ADAPTER_SMOKE_OK groups=5`; the script prints this only after the program in Node said `ADAPTER_OK 5` |

`tests`, `image-diff-policy.toml`, `size-budget.toml`, `Cargo.lock`, `composition_target.rs`, both hosts, `tests/layout_manager.rs` and `tests/effective_viewport.rs` are unchanged.

## Deviations from Plan

1. **[Rule 1]** An arrange that leaves work for the next round puts its ancestors on the arrange path again. The plan said that the flags stay as they are. Then the pass says that it is at rest while an element below is dirty, and that element costs 250 calls in a later frame.
2. **[Rule 2]** The closing round also places the popups. Without it an open list of a ComboBox keeps its old place.
3. **[Rule 2]** An element that is left out also takes the places of all elements below it (`forget_places_below`). Without it a part that was laid out before, and then moves too deep, is still drawn at its old place.
4. Measure, Arrange and the walk along the dirty path count together towards the 250 levels. WinUI counts the first two apart and not the third. `update_layout` reports the depth too, not only a frame.
5. `crates/uno-element/src/lib.rs` (one export) and `layout_storage.rs` (two flags) were not in the list.
6. The endless tests of the binding and of the growing panels have a limit of 60 seconds, not 20. The test of the bound width uses a horizontal StackPanel, because a Grid cuts the size to that of the window and comes to rest.
7. There can be two diagnostic records for one element, one for Measure and one for Arrange.

## Findings

- **The callbacks for the invalidation of a `Layout` are plain recursion.** `Layout::invalidate_measure` and `invalidate_arrange` (`repeater/layout.rs`) call their list directly, and a handler of the app that invalidates again fills the stack (tried once: `has overflowed its stack`). This is not a layout loop, so the limit of this plan does not see it. The fix is a call of `handler_nesting::enter` in both loops. The file belongs to plan 28-04. A layout that invalidates itself while it arranges is ended by this plan: 511 calls, one report, and a click works.
- **A click on a very deep tree fills the stack outside the layout.** 1,500 nested Borders work in debug and 2,000 in release; 2,000 in debug and 2,500 in release end the process.
- **A class of the app without `drain_class_data` drops its children inside each other.** The entry is not inherited from Panel. More than about 300 such panels inside each other end the process in debug when they are dropped. The test panel passes the entry of Panel on.
- **An ArrangeOverride that returns NaN** gives a new SizeChanged at each arrange, because NaN is never equal to the size from before. By itself it comes to rest. With a handler that arranges again it is a layout cycle, which is drawn and reported.
- **`port-status` can read a passed test as missing.** The line `uno: handlers stopped` of uno-binding came between the name of `when_parse_complex_path` and its `ok` in the log. Any check can hit that by chance. Run the suite of the crate again and add its output to the log.
- The report ends with the fixed advice of the guard, "Do not undo a change in the handler that reports it." That fits a tree that is too deep only loosely.
- After a cycle from a handler, another change lets the window come to rest. So the next start of the same cycle is reported again. The depth is reported again after a layout that left nothing out.
- Popups in a window without content are laid out without a pass, and the app can call Arrange outside a pass. The limit for turns does not count there; each loop still has its own 250 turns.

## For the plans that follow

- **28-04:** see the first finding.
- **28-10:** the figures for the stack are from Windows. Measure the browser.
- `layout_limits.rs` has `within_a_minute` for tests that may never end.

## Not checked

- macOS, Linux at run time, and a page in the browser with an endless layout.
- The injection test `synthetic_touch_and_pen_streams_arrive_as_input_events` was left out.

## Self-Check: PASSED
