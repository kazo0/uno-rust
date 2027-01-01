---
phase: 13-touch-and-scrolling
plan: 01
subsystem: scrolling
tags: [touch, virtualization, listbox, scroll-viewer, chaining]

requires: []
provides:
  - "scroll_by_pixels(presenter, dx, dy, options) -> used pixels: the one path of a finger and its release, for pixel content and for item panels"
  - "ovp::limit_pixel_delta and ovp::requested_offsets"
  - "A test fixture with a real ListBox, a finger, and an outer ScrollViewer in tests/virtualizing_stack_panel.rs"
affects: [13-03, 13-04, 13-06, 13-07]

actuals:
  tokens: 16577
  tasks: 2
  commits: 5
  plan_head_before: 0c7165801afd6b078cbc9f4d53f9b3493e33aa8d
  plan_head_after: 42bb9cc4502562bbc72396973176d66f75e4baee

tech-stack:
  added: []
  patterns:
    - "The used pixels are the limited delta itself, not the difference of two offsets"

key-files:
  created:
    - tracking/deviations/13-01-pixel-translation.md
  modified:
    - crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs
    - crates/uno-element/src/scrolling/scroll_viewer.rs
    - crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs
    - crates/uno-element/tests/virtualizing_stack_panel.rs

key-decisions:
  - "The end of a finger on an item panel is the end of the last item in pixels, not ScrollableHeight, which counts items"
  - "scroll_by_pixels returns the limited delta exactly, so no floating-point rest moves an outer ScrollViewer"
  - "Items without a size are walked over, as in WinUI; the port's own stop at such an item is gone"
  - "A flick on a list ends where the finger lets go until plan 13-03 brings its coast"

patterns-established: []

requirements-completed: []

coverage:
  - id: D1
    description: "A finger moves a long ListBox by its own distance in pixels, also over many moves and at the release"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_stack_panel.rs#a_finger_moves_a_long_list_by_its_own_distance"
        status: pass
    human_judgment: false
  - id: D2
    description: "Both ends are right with items of different height, and the rest of the movement reaches the outer ScrollViewer"
    requirement: CTRL-01
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_stack_panel.rs#the_finger_reaches_the_true_end_of_mixed_items"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_stack_panel.rs#two_moves_before_a_layout_share_the_edge_once"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_stack_panel.rs#a_short_list_leaves_the_finger_to_the_outer_area"
        status: pass
    human_judgment: false
  - id: D3
    description: "No number from outside hangs the translation from pixels to items"
    verification:
      - kind: unit
        ref: "oriented_virtualizing_panel.rs tests: a_huge_delta_ends_at_the_items, a_delta_that_is_not_finite_moves_nothing"
        status: pass
    human_judgment: false

duration: 50min
completed: 2026-12-31
status: complete
---

# Phase 13 Plan 01: A finger moves a long list by its pixels Summary

**A finger moves a ListBox with an item panel by exactly its own distance, reaches the true first and last pixel, and hands what the list cannot use to the next ScrollViewer. Pan and release go through one function, `scroll_by_pixels`.**

Until plan 13-03 a flick on such a list stops where the finger lets go.

## Commits

| Commit | What |
| --- | --- |
| `f419d000` | Task 1, red: five tests with a finger on a long list |
| `26ce10b8` | Task 1, green: `scroll_by_pixels`, `limit_pixel_delta`, `requested_offsets` |
| `16dd08c3` | Task 2, red: ends, sizes, directions, nesting, numbers from outside |
| `41d72e0c` | Task 2, red: the final view of a list whose outer area takes the flick |
| `42bb9cc4` | Task 2, green, and the deviation record |

## Acceptance criteria

| Criterion | Evidence |
| --- | --- |
| Task 1: the red output is in the summary | below |
| Task 1: the tests read the place of an item in the window | they use `transform_to_visual(None)`, helper `place` |
| Task 1: `dm_on_delta` has no test for the kind of panel | it calls `scroll_by_pixels`; the choice is in `stacking_panel`. By reading |
| Task 2: each case of the behaviour list is a test with its own name | yes. The huge numbers are in two places: 1e300, infinity and NaN in unit tests of the translation, 1e30 with a finger (see "Not proven here") |
| Task 2: list plus outer area is the movement of the finger, within 0.5 px | asserted in the nested tests |
| `git diff --stat f510f5fe -- tests/golden size-budget.toml Cargo.lock` | empty |

## Red runs

Task 1, 11 passed and 5 failed:

| Test | Message |
| --- | --- |
| `a_finger_moves_a_long_list_by_its_own_distance` | `item 5 is out of sight: the list stands at offset 30` |
| `many_small_moves_add_up_to_the_distance_of_the_finger` | `item 105 is out of sight: the list stands at offset 130` |
| `the_release_moves_a_long_list_by_its_last_part` | `item 5 is out of sight: the list stands at offset 30` |
| `the_offset_of_a_long_list_stays_a_number_of_items` | `assertion failed: (OrientedVirtualizingPanel::vertical_offset(&list.panel) - 1.5).abs() < 1e-6` |
| `moves_before_a_layout_add_up_and_the_release_keeps_them` | `two moves and the release: moved by (0.0, 0.0) px, the finger by (0.0, -40.0)` |

So 30 px of finger moved the list by 30 items.

Task 2:

| Test | Message |
| --- | --- |
| `a_list_that_asks_for_no_virtualizing_moves_by_pixels` | `a wheel notch: moved by (0.0, 0.0) px, the finger by (0.0, -45.0)` |
| `the_cross_axis_of_a_vertical_list_moves_in_pixels` | `the ScrollViewer knows the wider content`, left 0.0, right 300.0 |
| `an_item_without_height_does_not_stop_the_finger` | `-45 px: the list went -15 px and the outer area 0 px, expected -45 and 0` |
| `every_view_changed_during_a_pan_is_intermediate` | `during the pan: [false, false, false, false, false]` |
| `a_delta_that_is_not_finite_moves_nothing` | left 5.0, right 5.5 |
| `a_huge_delta_ends_at_the_items` | did not end; stopped by a limit of 40 s (exit 124) |
| `a_list_at_its_end_reports_a_final_view_when_the_outer_area_takes_the_flick` | left `[]`, right `[false]` |

The other tests of Task 2 were green at once after Task 1. The three that the plan names for `--exact` are among them.

The red-run check of GSD (`tdd-red-evidence`) does not read the output of cargo, so the messages were read by hand.

## Checks

| Check | Result |
| --- | --- |
| The tracer test and the three tests of Task 2 with `--exact` | 1 passed each |
| `cargo test --workspace --no-fail-fast` | exit 0; 325 results, 6070 passed, 0 failed, 1 ignored (a doc test, as before) |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0, no warning |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0 |
| `stub-gate`, `core-purity`, `skia-gate` | exit 0 each |
| `cargo xtask image-diff --all` | 83 pictures, 0 failed |
| `cargo xtask size` | 6,950,912 bytes before the first change, 6,951,424 after (+512); 168,550 under the limit |
| `cargo check -p uno-element --target wasm32-unknown-emscripten` | exit 0 |

The pictures of the lists page differ from their references by up to 59 pixels (0.0080 %, limit 0.0100 %). That is not from this plan: all 65 catalog pictures are the same byte for byte with the source of the base commit.

`target_offsets` was changed alone first, and the tests of the keyboard and the wheel were run on it: none changed its result.

## Deviations from Plan

**1. The used pixels are the limited delta, not `target - current`.** The plan's table gives the difference of two offsets for pixel content. Its rest of about 1e-14 would move an outer ScrollViewer. The value is the same otherwise.

**2. [Rule 1 - Bug] The wheel moved the offset of an item panel but not its items.** `on_scroll_change` did not ask for a new arrange of the presenter and the ScrollViewer. The ScrollViewer also did not learn of a wider extent. Both faults are in the base commit `0c716580` too (both tests failed there). Fixed in `on_scroll_change`, commit `42bb9cc4`.

**3. [Rule 1 - Bug] An item without a size stopped the movement.** That stop was the port's own; WinUI walks over such an item. Removed from the four loops, commit `42bb9cc4`.

**4. [Rule 1 - Bug] No final ViewChanged when the outer area takes the flick.** A list that moved in the pan and stood at its end when the finger let go never got its final view. `dm_on_completed` now publishes it when the last view was an intermediate one and no snap runs. This also counts for pixel content: it gets an event that was missing, and its movement does not change. Commit `42bb9cc4`.

**5. `IsVirtualizing` false.** The panel virtualises anyway in this setup, as in WinUI, so the branch `!is_virtualizing` of the translation is not reached. The line is as it was. The test for this case is green after deviation 2.

## Notes for the other plans

- **13-02:** no shared file.
- **13-03:**
  - Remove the block marked "Plan 13-03 removes this block" in `dm_on_inertia_starting`.
  - `scroll_by_pixels` returns exactly the pixels used. At an end it returns 0.0, and less than 0.01 px of room counts as none.
  - `max_offsets(presenter, true)` gives the item count as the limit on the stacking axis, so it does not say where a coast ends. Use `limit_pixel_delta` or the used pixels.
  - `target_offsets` of an item panel is now the offset that was asked for last, not the computed one. A new path must not add pixels to it.
  - A single snap point on an item panel still adds pixels to an offset in items.
- **13-04:** the DirectManipulation layer is not changed. The first 10 px of a touch are still kept back as the start distance; the tests allow for that.
- **13-06:** the pinch branch of `dm_on_delta` still has the old calculation.
- **13-07:** a release before a layout gives a final view with the old computed offset, and a second one after the measure. The end of a coast now also gives a final view to a presenter that did not coast itself.

## Not proven here

- No finger on a real screen, and no run in a browser: the browser build was only compiled. The plan asks for neither.
- macOS, Linux and arm64: only CI can show it. The changes use no platform code.
- 1e300 as a position of a finger becomes a number that is not finite in the recognizer and moves nothing, so the finger test uses 1e30.
- One movement that is longer than the realized items can miss the end by the difference between their average and the real sizes. The next measure corrects the offset (deviation record, point 2).
- A huge number costs one step per item. A list of a million items would take a slow moment for it; it was not measured.

## Self-Check: PASSED

The five commits are in the branch, the files are there, no stub is left in them, and every command of both tasks passed on `42bb9cc4`.
