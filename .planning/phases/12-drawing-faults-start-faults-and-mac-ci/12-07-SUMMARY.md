---
phase: 12-drawing-faults-start-faults-and-mac-ci
plan: 07
subsystem: composition
tags: [visual-collection, visual-sync, c-abi, CO-87, APP-16]
requires: ["12-01", "12-04", "12-05"]
provides:
  - "`VisualCollectionError::AlreadyParented` and `::Cycle`"
  - "`VisualCollection::insert_at_top` and `insert_at_bottom` return a `Result`"
  - "`uno_visual_children_insert_at_top` and `_bottom` answer `UNO_ERR_INVALID_ARGUMENT` for a refused insert"
affects: [uno-element, uno-capi, C hosts]
actuals:
  tokens: 12800
  tasks: 3
  commits: 3
plan_head_before: c32a4369c99925bac58783262be5bfa18ea7e80d
plan_head_after: 06c0f015eefe038b697d0a493dae2996b68374a1
tech-stack:
  added: []
  patterns:
    - "One guard in the private `insert_at`; the core cuts stale links only after a refusal, so the usual insert costs nothing more"
key-files:
  created: []
  modified:
    - crates/uno-composition/src/visual_collection.rs
    - crates/uno-composition/tests/visuals.rs
    - crates/uno-composition/tests/damage.rs
    - crates/uno-composition/tests/commit.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/focus_rect.rs
    - crates/uno-element/tests/panels_composition.rs
    - crates/uno-capi/src/composition_exports.rs
    - crates/uno-capi/tests/composition.rs
    - crates/uno-host-win32/examples/scene.rs
    - crates/uno-host-win32/tests/render_thread.rs
key-decisions:
  - "A visual that is both an ancestor and parented answers `Cycle`"
  - "The core also cuts the link from a moved visual to an ancestor of its new parent. A capture before the next frame needs it"
requirements-completed: []
coverage:
  - id: D1
    description: "A visual inside itself or a descendant is refused, nothing changes, and a commit ends"
    requirement: APP-16
    verification:
      - kind: unit
        ref: "crates/uno-composition/tests/visuals.rs insert_refuses_* (5 tests)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Elements move and swap between parents in any order, and the next frame inserts nothing"
    requirement: APP-16
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/panels_composition.rs an_element_that_moves_to_another_panel_shows_there_only, two_panels_that_swap_their_children_both_show_the_right_one, a_capture_of_an_element_that_changed_places_with_its_parent"
        status: pass
    human_judgment: false
  - id: D3
    description: "The C functions report a refused insert with a last error"
    requirement: APP-16
    verification:
      - kind: integration
        ref: "crates/uno-capi/tests/composition.rs visual_children_insert_refuses_* (2 tests)"
        status: pass
    human_judgment: false
  - id: D4
    description: "All pictures are as before"
    requirement: APP-16
    verification:
      - kind: integration
        ref: "cargo xtask image-diff --all, and --compare-dirs for the compiled catalog"
        status: pass
    human_judgment: false
duration: 31min
completed: 2026-12-29
status: complete
---

# Phase 12 Plan 07: No Visual Inside Itself Summary

**`VisualCollection` refuses a cycle and a second parent before anything changes, the core takes a moved visual from its old place first,
and the C functions report the refusal (CO-87).**

APP-16 is not complete: CO-77 and CO-78 belong to plan 12-03, which was not merged when this plan ran.

## Task Commits

| Task | Commit | What |
|---|---|---|
| 1 | `c694a130` | the guard, the two new errors, the two new return types |
| 2 | `1d85ffd3` | `reconcile_children` detaches a moved visual; the inserts in `focus_rect.rs` check their result |
| 3 | `06c0f015` | the C functions, the example and the render thread test |

## How the tests failed first

For tasks 1 and 3 the new signatures were in place without the guard or the mapping, so the tests failed on their assertions. No test hung.

| Test | Failure before the fix |
|---|---|
| `insert_refuses_a_visual_into_itself` | `top: 0 into 0`, left `Ok(())`, right `Err(Cycle)` |
| `insert_refuses_a_visual_into_its_descendants` | `top: 0 into 1`, left `Ok(())`, right `Err(Cycle)` |
| `insert_refuses_a_visual_with_a_parent` | `top: 2 into 4`, left `Ok(())`, right `Err(AlreadyParented)` |
| `an_element_that_moves_to_another_panel_shows_there_only` | with the guard and no detach: `Err(AlreadyParented)` in `reconcile_children` |
| `two_panels_that_swap_their_children_both_show_the_right_one` | the same |
| `a_capture_of_an_element_that_changed_places_with_its_parent` | with the guard and no detach: `Err(Cycle)` in `reconcile_children` |
| `visual_children_insert_refuses_a_cycle_and_a_second_parent` | status 0 instead of -11 |
| `visual_children_insert_refuses_a_cycle_of_element_visuals_and_the_frame_ends` | status 0 instead of -11 |

`insert_refuses_no_visual_that_lost_its_parent` and `insert_refuses_an_unknown_sibling_before_a_cycle` passed before the fix. They guard
what must stay.

The last check of the swap test, that the next frame inserts nothing, was tried on its own: with the early return of `reconcile_children`
for an unchanged list switched off, the test fails with `a child was inserted again`. The change was taken back.

The three tests of task 2 were not run on the code before this plan. They show that the guard alone would have broken moves in the core,
not that moves were broken before.

## Pictures

Baseline (before task 1) and the run after task 3 used the two command lines of the plan. The folders with candidates were deleted between
the two runs.

| | Baseline | After |
|---|---|---|
| First command line | exit 0 | exit 0 |
| Second command line (compiled catalog) | exit 0 | exit 0 |
| `RESULT=PASS` lines | 149 | 149 |
| `FAIL` lines | 0 | 0 |

All 149 result lines are the same text in both runs, and the 84 files in `target/golden-candidates` are the same bytes.

## Verification

| Command | Result |
|---|---|
| `cargo test -p uno-composition --no-fail-fast` | exit 0, 42 passed, 0 failed |
| `cargo clippy -p uno-composition --all-targets -- -D warnings` | exit 0, no warning |
| `cargo test -p uno-element --no-fail-fast` | exit 0, 3493 passed, 0 failed, 1 ignored (a doc test); no "stale visual" line |
| `cargo clippy -p uno-element --all-targets -- -D warnings` | exit 0, no warning |
| `cargo test -p uno-capi --no-fail-fast` | exit 0, 71 passed, 0 failed |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0, no warning |
| The two golden command lines | exit 0 both, see above |
| `cargo test -p uno-host-win32 --test render_thread` | exit 0, 15 passed, 0 failed |
| `cargo xtask capi-header-check` (cbindgen 0.29.4 is installed) | `capi-header-check: ok` |
| `cargo test -p uno-theme-fluent -p uno-host-headless -p uno-xaml -p uno-xamlc -p uno-host-wasm -p catalog -p hello --no-fail-fast -- --skip golden` | exit 0, 1249 passed, 0 failed |

`git diff` shows no change under `tests/golden`, `bindings`, `baseline` or in `Cargo.lock`.

Not run: `cargo test --workspace` and `cargo xtask size` (the orchestrator runs them after the wave), and the other test targets of
uno-host-win32.

## Deviations from Plan

1. **[Rule 1 - Bug] A second case in which the core moves a visual.** The plan expects only a child that hangs on its old parent. There is
   one more: a panel and its child change places, and `RenderTargetBitmap` captures the new parent before the next frame. The capture
   synchronises only that subtree, so the new parent still hangs under its new child, and the insert is a `Cycle`. With the guard alone a
   debug build would panic there and a release build would leave the child out. `detach_moved` cuts that link too. Links that are still
   wanted come back in the same pass, because the child is new in its parent and its whole subtree is synchronised. File:
   `composition_target.rs`, in the plan. Commit `1d85ffd3`.
2. **Detach only after a refusal.** The plan asks to detach before the insert. The code inserts, and detaches and inserts again when that is
   refused. The result is the same.
3. **An existing test inserted a visual that had a parent.** `when_child_removed_total_matrix_updated` in `visuals.rs` comes from Uno's
   `Given_ContainerVisual.When_Child_Removed_TotalMatrix_Updated`, which puts the child into the second parent without a removal. WinUI
   refuses that, so the test removes the child first. The comment of the test says so (D-07).
4. **The text about refusals is in a normal comment** above the two C functions, because their doc comments are in the C header.
5. **Tests and fix of a task are in one commit**, not in two. The failing runs above were made before each fix.

No file outside the plan was changed.

## Known Stubs

None.

## Open Points

- `uno_window_frame` does not commit, so the C test cannot reach the walk that ran without end. The proof that a commit ends after a
  refused insert is in `uno-composition/tests/visuals.rs`.
- The leaving elements of all windows of a thread are shown in each window (`TransitionTarget::active_elements` does not look at the
  window). This is old behaviour. With two windows, their frames now take such a visual from each other while the fade runs. Each frame
  still shows it, because the sync and the commit are one call. No test has two windows and a leaving element.
- The WinUI evidence is a comment about a caller (`HWCompNodeWinRT.cpp:3525-3527`), not the implementation or a documentation page.

## Self-Check: PASSED

All files of the list exist, and the three commits are in the history of the branch.
