---
phase: 11-popup-event-and-lost-edit-fixes
plan: 06
status: complete
subsystem: testing
tags: [context-menu, routed-events, gestures, touch, keyboard, flyout, upstream-tests]
requires: [11-02]
provides:
  - Uno's ContextRequested and ContextFlyout tests, 63 rows ported and 1 excluded
  - ContextRequestedEventArgs::default(), WinUI's public constructor
  - port-status --capture works again
affects: [11-09]
actuals:
  tokens: 25776
  tasks: 3
  commits: 5
  plan_head_before: 73649c37d809805e214ce4ccb3c1bf8227767ac6
  plan_head_after: a98e9227518ff8e0bc8b87fe489c7654ffe4b716
tech-stack:
  added: []
  patterns: [real window input in place of upstream's calls to internal processors]
key-files:
  created:
    - crates/uno-element/tests/context_requested_rows.rs
    - crates/uno-element/tests/context_requested_input.rs
    - six inventories for Given_UIElement.* and Given_ContextRequested*
  modified:
    - crates/uno-element/tests/gestures.rs
    - crates/uno-element/tests/button.rs
    - crates/uno-element/src/gesture_events.rs
    - crates/uno-theme-fluent/tests/keyboard_accelerator_pages.rs
    - crates/uno-theme-fluent/tests/control_release.rs
    - tracking/deviations/05-10-gesture-order-adaptations.md
    - inventories of Given_Button.cs and KeyboardAcceleratorTests.cs
key-decisions:
  - Tests send a real right click, key or touch hold where upstream calls its internal processor.
  - ContextRequestedEventArgs gets WinUI's public constructor, because an upstream row creates one.
requirements-completed: [CTRL-01, CTRL-02]
duration: 20min
completed: 2026-12-27
---

# Phase 11 Plan 06: Upstream context request tests Summary

**Uno's ContextRequested and ContextFlyout tests pass against the code of 11-02. 63 rows are ported and one is excluded. They found no wrong behaviour in 11-02, only a missing public constructor.**

## What changed

- **`30a9d06b`:** one header line in `control_release.rs` is indented. The wrapped note could not be parsed, so `port-status --capture` failed for everybody.
- **`ff672244`:** `ContextRequestedEventArgs` derives `Default`. WinUI's class has a public constructor (`microsoft.ui.xaml.coretypes.idl:3703`).
- **Task 1, `a1566321`:** 39 rows in `context_requested_rows.rs`.
- **Task 2, `86b38d72`:** 16 upstream rows and one own test in `context_requested_input.rs`. The three ContextRequested tests of `gestures.rs` now assert everything upstream asserts.
- **Task 3, `a98e9227`:** four Button rows and four keyboard accelerator rows.

## Rows

| Upstream file | Ported | Excluded |
| --- | --- | --- |
| Given_UIElement.ContextRequested.cs | 6 | 0 |
| Given_UIElement.ContextFlyoutParentChain.cs | 5 | 0 |
| Given_UIElement.GamepadContextMenu.cs | 4 | 0 |
| Input/Given_ContextRequested.cs | 24 | 0 |
| Input/Given_ContextRequested.Injection.cs | 11 | 1 |
| Input/Given_ContextRequested.Injection.Bubbling.cs | 5 | 0 |
| Controls/Given_Button.cs | 4 rows that were excluded | not touched |
| KeyboardAcceleratorTests.cs | 4 rows that were excluded | not touched |

The excluded row is `When_Touch_Hold_Starts_Drag_Delayed_ContextFlyout_Does_Not_Open`. It waits for `UIElement.DragStarting` and `DropCompleted`, and drag and drop of an element is not ported. The own test `a_finger_that_moves_after_its_hold_on_a_draggable_element_opens_no_flyout` keeps its last assertion.

Given_UIElement.GestureEventOrder.cs was already all `ported`, so its inventory did not change.

Two upstream files are not part of the plan and were not ported: `Given_UIElement.ContextFlyoutLeak.cs` (DataContext of shared flyouts) and `Given_TextBox.ContextMenuPosition.cs` (an internal method of Uno).

## Do the tests fail without 11-02 (D-04)

The new files do not compile at the commit before 11-02, because the args type did not exist. So the parts of 11-02 that raise the request were taken out of five source files, the tests were run, and the files were restored.

| Tests | Failed without the code |
| --- | --- |
| context_requested_rows | 22 of 39 |
| context_requested_input | 14 of 17 |
| gestures | 3 of 25, the three ContextRequested ones |
| button, new rows | 3 of 4 |
| keyboard_accelerator_pages, new rows | 0 of 4 |

The four accelerator rows were never red: the search through a ContextFlyout came with an earlier phase, and only the rows were still excluded.

The other tests that passed without the code do not depend on a raised request, or expect that nothing happens. For four that expect nothing after a touch, the code that stops the delayed request was broken on purpose, one place at a time. Each failed: two fingers held, second finger pressed, touch released before the flyout, and the own drag test. `When_Touch_Hold_On_Non_Pannable...` failed there too. Read from the code, the 17 rows of the first file that stayed green need no request: 15 read properties, args or menu items, and two assert that nothing is raised without input. None of them sends a touch.

## Commands

| Command | Result |
| --- | --- |
| `cargo test -p uno-element` | 102 result lines, 3145 passed, 0 failed, 1 ignored (a doc example of `control_template.rs`, as before) |
| `cargo test -p uno-theme-fluent` | 24 result lines, 184 passed, 0 failed |
| of these | context_requested_rows 39, context_requested_input 17, gestures 25, button 14, keyboard_accelerator_pages 8 |
| `cargo clippy -p uno-element` and `-p uno-theme-fluent`, `--all-targets -- -D warnings` | exit 0 each |
| `cargo xtask core-purity`, `stub-gate`, `xaml-check` | exit 0 each |
| `cargo xtask port-status --check --test-log <log of both crates>` | **exit 1**, 1430 violations. None is in a file or inventory of this plan, and all are "is not passing" for tests that this log does not contain. |

Not run: the workspace suite, workspace clippy, the catalog tests and goldens, and `port-status --check` with a complete log. `Cargo.lock` did not change. Only the two new files were formatted with rustfmt.

`port-status --capture` rewrote about 60 inventories that the plan does not list. They were restored.

## Deviations from Plan

**1. [Rule 2 - Missing API] `crates/uno-element/src/gesture_events.rs` (not in the plan's files).** The derive described above. `When_ContextRequestedEventArgs_Created` could not compile without it.

**2. [Rule 3 - Blocking] `crates/uno-theme-fluent/tests/control_release.rs` (not in the plan's files).** The header line described above. The bad line came with `7f68f64a`.

**3. Upstream's handler throws, ours does not.** A Rust handler cannot throw across the callback, so `when_context_requested_handler_throws_then_release_completes` takes the hit element out of the tree instead. This is the only difference left in deviation record 05-10.

**4. More done in `gestures.rs` than planned.** `when_tapped_handler_moves_focus_outside_scroll_viewer_scroll_viewer_does_not_steal_it` was only partly ported and now runs with a real ScrollViewer, TextBox and Buttons. The `touch` helper sends the left button flag, as the real hosts do. Without it a touch press gives a ScrollViewer no focus, and the test proved nothing.

## Left open

- **A removed element that has the capture hears no `PointerCaptureLost`.** WinUI raises it (`InputServices.cpp:382-415`). The port does not, and `pointer_capture.rs::capture_released_when_owner_removed_from_tree` accepts that. This is older than phase 11 and was not changed.
- **A held pen without its button:** no context test of Uno uses a pen, so the question of 11-02 stays open.
- **For 11-09:** three rows are still excluded with "ContextFlyout is not ported", which is no longer true: `When_Button_ContextFlyout_XamlRoot` and `When_PlacementTarget_Binding` in Given_Flyout.cs, and `When_ContextFlyout` in Given_FindName.cs. That plan already lists them.
- A touch in a test needs `.with_pressure(1.0)` and the left button flag, or holds do not start.

## Self-Check: PASSED

The two created test files and the six inventories exist, and the five commits are ancestors of HEAD.
