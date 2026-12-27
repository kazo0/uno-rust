---
phase: 11-popup-event-and-lost-edit-fixes
plan: 17
status: complete
subsystem: input, controls
tags: [touch, holding, items-repeater, combo-box, popup, flyout, reentrancy]
requires: []
provides:
  - a touch hold that starts at any pressure
  - an ItemsRepeater that defers changes made by handlers while its Layout changes
  - a limit of one reopen per outer change for ComboBox, Popup and Flyout
  - the upstream row When_CB_Fluent_And_Theme_Changed
affects: [11-SECURITY.md (T-11-29, T-11-30, T-11-31), 11-VERIFICATION.md (gap 3)]
actuals:
  tokens: 16978
  tasks: 3
  commits: 6
  plan_head_before: b188626eb4bd01e5bc8db18e936cf879d6bc3484
  plan_head_after: e990ef25a5c17ca5fd446f6235a84f755cb62bea
tech-stack:
  added: []
  patterns: ["a test that can abort the process runs itself in a child process with a time limit"]
key-files:
  created:
    - tracking/deviations/11-17-reopen-limit.md
  modified:
    - crates/uno-input/src/gesture.rs
    - crates/uno-input/tests/gesture_recognizer.rs
    - crates/uno-element/src/repeater/items_repeater.rs
    - crates/uno-element/src/dropdowns/combo_box.rs
    - crates/uno-element/src/popup.rs
    - crates/uno-element/src/flyout_base.rs
    - crates/uno-element/tests/context_requested_input.rs
    - crates/uno-element/tests/lost_edits.rs
    - crates/uno-element/tests/combo_box_editable.rs
    - crates/uno-theme-fluent/tests/popup_theme_pages.rs
    - tracking/deviations/05-03-gesture-recognition-follows-uno.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ComboBox.cs.json
    - .planning/phases/11-popup-event-and-lost-edit-fixes/11-REVIEW-FIX.md (line 140 only)
key-decisions:
  - A hold has no pressure condition, as in Uno, where nothing reads the constant and the flag.
  - ComboBox, Popup and Flyout open again at most once for each change that comes from outside.
  - A property set during a measure pass of an ItemsRepeater keeps its old behaviour; only a set during a Layout change is deferred in addition.
requirements-completed: []
completed: 2026-12-27
---

# Phase 11 Plan 17: Hold pressure, handler loops and the last ComboBox row Summary

**A touch hold opens the context menu at any pressure. A handler may change an ItemsRepeater while its Layout changes. Handlers that open and close a ComboBox, Popup or Flyout in turn come to an end and leave it closed.**

## Commits

| Commit | What |
| --- | --- |
| `dce66c11` | fix: Task 1, a touch hold at any pressure |
| `07dcab2c` | test: Task 1, the placeholder theme row of ComboBox |
| `a02f5910` | fix: Task 2, T-11-29 |
| `d9db55f9` | fix: Task 3, T-11-30 |
| `a66b4bae` | fix: Task 3, T-11-31, the deviation record and line 140 of the review report |
| `e990ef25` | test: keep the output of the child process out of the log |

A fix and its test are in one commit. The red results come from runs before the fix.

## Red and green

| Item | Red, old code | Green |
| --- | --- | --- |
| Gap 3, hold | `gesture_recognizer` 1 of 49 failed, at pressure 0 and at 0.5: no Holding event. `context_requested_input` 1 of 19 failed: the flyout opened 0 times instead of 1, at both pressures | 49 and 19 passed |
| T-11-29, ItemsRepeater | `lost_edits` 3 of 49 failed. "RefCell already borrowed" in all 8 cases (ItemsSource, layout pass, Layout, ItemTemplate; from a StackLayout and from the default). A collection change ended the child process with 0xc0000409 | 49 passed |
| T-11-30, ComboBox | `combo_box_editable` 1 of 63 failed: 20 events, the limit of the test, instead of 3 | 63 passed |
| T-11-31, Popup and Flyout | `lost_edits` 4 of 53 failed: popup 20 events instead of 3; flyout 20 instead of 5; Hide in Closing 20 instead of 1; two flyouts shown at each other 23 Closing and 2 Closed instead of 2 and 2 | 53 passed |

No red run aborted or hung.

Two tests have no red result from the old code:

- `when_cb_fluent_and_theme_changed` passed at once. It is a port of a row, and the old reason for leaving it out was stale.
- `a_handler_may_open_the_list_after_each_close` is a guard: it passed on the old code. It fails if `open_at_once` is taken out.

`a_change_of_the_layout_keeps_the_pinned_element` also fails if the deferral uses `processing_change` in place of the new flag.

## What changed

- **gesture.rs**: the constant, the flag and the condition for the pressure are gone.
- **items_repeater.rs**: `changing_layout` is set while `on_layout_changed` runs. The deferral in `items_repeater_property_changed` reads `is_changing`. Both checks in `flush_deferred_changes` and the one in `is_layout_busy` read `is_busy`, which adds the layout pass. `flushing` stops the flush from entering itself.
- **combo_box.rs**: a second request to reopen in one outer change sets `IsDropDownOpen` back to false.
- **popup.rs, flyout_base.rs**: a request made in `Closed` waits until all handlers of `Closed` have run. A flyout that is being hidden ignores another `Hide`.

## Existing test that changed

`gesture_holding_requires_min_pressure` expected no hold below a minimum pressure. Uno starts the hold without that condition (uno@2644c82a6f, `GestureRecognizer.Gesture.cs:225-228`). `gesture_holding_starts_at_any_pressure` replaces it, with the pressures 0, 0.5 and 1. No other existing test needed a change.

## Checks

| Check | Result |
| --- | --- |
| `cargo test -p uno-input` | 16, 49 and 55 passed |
| `cargo test -p uno-element --no-fail-fast` | 3372 passed, 0 failed, 1 ignored (older than this plan) |
| `cargo test -p uno-theme-fluent` | 219 passed, 0 failed |
| `popup_theme_pages`, loader and `--features compiled` | 21 passed in each |
| `cargo test -p uno-capi --test capi` | 28 passed |
| `cargo test -p uno-xaml` | 235 passed, 0 failed, 47 of them in `repeater_templates` |
| `cargo test -p uno-xamlc` | 326 passed, 0 failed |
| `cargo test -p uno-host-headless --test stress_small` | 4 passed |
| Catalog `popup_lifecycle` and `catalog_pages` | 11 and 26 passed |
| Catalog with `compiled`, four targets | 5, 5, 2 and 11 passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo xtask core-purity`, `stub-gate`, `xaml-check` | exit 0 |
| `cargo xtask port-status --check --test-log` with the logs above | exit 1, 609 violations, see below |

The last code commit only changes a test. After it, `lost_edits` (53 passed), clippy for uno-element, uno-xaml, uno-xamlc, `catalog_pages` and `stress_small` ran; the other results are from just before it.

**port-status does not pass on this partial log.** All 609 violations are "is not passing". Those in uno-element, uno-theme-fluent, uno-xaml and uno-xamlc name tests that are defined in uno-styling, uno-binding, uno-composition, uno-props and uno-appmodel, which did not run here. The other violations are in crates that did not run either. The new ComboBox row gives no violation. A real result needs the log of the full suite.

**Not run:** the workspace suite, as instructed, so no tests of the crates below uno-element except uno-input. No golden, reference, image policy, threshold, size budget, manifest or `Cargo.lock` changed.

## Deviations from Plan

1. **[Rule 1 - Bug] Hide in the flyout's own Closing handler** also ran without an end. The mark for flyouts shown at each other covers it, and a test proves it.
2. **[Rule 1 - Bug] `popup::open_at_once`** is new. ComboBox puts the focus into its list right after the open, so the list may not wait when the request comes inside `Popup.Closed` (light dismiss).
3. **Two predicates instead of one** in `items_repeater.rs`, `is_changing` and `is_busy`. With one, a property set during a measure pass would have changed its behaviour.
4. **The child process test** runs itself again through an environment variable, not through an ignored inner test. So the count of ignored tests stays the same.
5. **A statement in the plan is not right for ComboBox.** The plan says WinUI raises all these events a pass later. WinUI raises the two ComboBox events in the call; only a `Closed` storyboard delays `DropDownClosed`. The deviation record says so.

## Open points

- **ToolTip and CommandBar/AppBar nest without a limit in the same way**, when handlers of `Opened` and `Closed` set `IsOpen` in turn. A temporary probe, since deleted, reached its limit of 20 calls for both. Their files are outside this plan, so this is not fixed. It is the same class as T-11-30 and T-11-31.
- `FlowLayoutAlgorithm` still holds the borrow of the element manager while app code runs. The guards cover the known ways in, not the cause.
- 11-SECURITY.md still lists T-11-29, T-11-30 and T-11-31 as open. The audit closes them.
- CTRL-01, CTRL-02, TREE-08 and RES-05 are not ticked here; the orchestrator owns REQUIREMENTS.md.

There are no stubs and no new security surface.

## Self-Check: PASSED

The created file exists, all six commits are ancestors of HEAD, and `git status` was clean before this summary.
