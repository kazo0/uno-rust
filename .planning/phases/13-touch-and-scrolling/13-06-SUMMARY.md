---
phase: 13-touch-and-scrolling
plan: 06
subsystem: scrolling
tags: [touch, pinch, zoom, scroll-viewer, hit-test, transforms, item-panel]

requires:
  - phase: 13-03
    provides: "scroll_by_pixels and pixel_length, which already knew the zoom"
  - phase: 13-04
    provides: "one manipulation for two fingers, with pointer_count and previous_position"
provides:
  - "The zoom factor in element_local_matrix: hit tests, TransformToVisual, flyouts and the effective viewport"
  - "ScrollState::drawn_zoom, the factor that was drawn; 1 for an item panel"
  - "pinch and pinch_axis: zoom around the centre of the fingers, then pan"
  - "element_vector_to_window in pointer.rs"
  - "The view of a ScrollContentPresenter clips the hit test"
affects: [13-07, 13-08, 13-09, 13-10, 14, 28]

actuals:
  tokens: 25248
  tasks: 3
  commits: 7
  plan_head_before: 47640a5e94d2061fc6f9d1eeedac9f34e0d4aca0
  plan_head_after: 7b9d540f868b924ff85c0291704a4060c11ced43

tech-stack:
  added: []
  patterns:
    - "A test of zoomed content reads each place from the transforms and from the visuals, and both have to agree"

key-files:
  created:
    - crates/uno-element/tests/pinch_zoom.rs
    - tracking/deviations/13-06-pinch-zoom.md
  modified:
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/hit_test.rs
    - crates/uno-element/src/pointer.rs
    - crates/uno-element/src/scroll_content_presenter.rs
    - crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs
    - crates/uno-element/src/scrolling/scroll_viewer.rs
    - crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs
    - crates/uno-element/tests/hit_test.rs
    - crates/uno-element/tests/transforms.rs
    - crates/uno-element/tests/items_repeater_scroll.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/EffectiveViewportScrollViewerTests.mux.cs.json
    - .planning/phases/13-touch-and-scrolling/deferred-items.md

key-decisions:
  - "Zoomed content is one picture with its margin: its slot is no larger than itself, and the margin grows with the factor"
  - "The innermost ScrollViewer that can zoom takes the scale, also at its limits; one with ZoomMode Disabled and a list leave it to the next one out"
  - "Content that has grown out of the view follows the centre of the fingers in the same gesture, although nobody claimed a pan"
  - "The hit test asks the presenter for its view, as WinUI and Uno do"

patterns-established: []

requirements-completed: []

coverage:
  - id: D1
    description: "Zoomed content is hit, and transformed, where it is drawn"
    requirement: TREE-14
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/hit_test.rs#a_tap_in_zoomed_content_hits_what_is_drawn_there"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/transforms.rs#transform_to_visual_knows_the_zoom"
        status: pass
    human_judgment: false
  - id: D2
    description: "A list that scrolls by items has no zoom, also when a factor was set"
    requirement: TREE-14
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/pinch_zoom.rs#a_scrolled_list_with_a_stored_zoom_stands_at_its_rows"
        status: pass
    human_judgment: false
  - id: D3
    description: "The content point between two fingers stays there, and follows them"
    requirement: TREE-14
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/pinch_zoom.rs#the_point_between_the_fingers_stays"
        status: pass
    human_judgment: false
  - id: D4
    description: "One finger moves a list in zoomed content by its own distance"
    requirement: TREE-14
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/pinch_zoom.rs#a_finger_in_zoomed_content_moves_a_list_by_its_own_distance"
        status: pass
    human_judgment: false
  - id: D5
    description: "How a pinch feels with two real fingers, with a hard stop at the limits and small content that jumps to the middle"
    verification: []
    human_judgment: true
    rationale: "All fingers here are made by tests; no touch screen and no browser was used"

duration: not measured as a whole; 59 min from the first commit to the last
completed: 2026-12-31
status: complete
---

# Phase 13 Plan 06: Zoom around the point between the fingers Summary

**Two fingers zoom a ScrollViewer around the content point between them and pan with them. Hit tests, transforms, flyouts and the scroll range know the factor that is drawn. A list that scrolls by items stays at 1, whatever factor is set.**

All three tasks are done.

## Commits

| Commit | What |
| --- | --- |
| `329ec154` | Task 1, red |
| `6ddf7f79` | Task 1, green |
| `56ccfc12` | Task 2, red |
| `59d9c28c` | Task 2, green |
| `9282fce2` | Task 3: the two upstream tests, the record, the deferred list |
| `01bd0c83` | A fault of Task 2: the range of a long list in the call that sets a zoom |
| `7b9d540f` | One more test, at the smallest zoom (T-13-19) |

## The red runs

Some tests were corrected after their red commit. So the test files of `01bd0c83` were run once more against the old sources. These are the messages of that run.

**Task 1**, with the sources of `47640a5e`:

| Test | Message |
| --- | --- |
| `a_tap_in_zoomed_content_hits_what_is_drawn_there` | `zoom 2: clicked [4], expected [2]`, `scrolled by 100: clicked [1], expected [2]` and more |
| `transform_to_visual_knows_the_zoom` | left `m11: 1.0, offset_x: 110.0, offset_y: 230.0`, right `m11: 2.0, offset_x: 140.0, offset_y: 280.0` |
| `zoom_one_leaves_the_matrices_alone` | the matrix at zoom 2 was that of zoom 1; the comparison at zoom 1 itself was never red |
| `zoomed_content_shows_its_last_pixel` | `(700.0, 700.0), expected (300.0, 300.0)` |
| `a_scrolled_list_with_a_stored_zoom_stands_at_its_rows` | `row 10 stands at the top edge`, left `-300.0`, right `0.0` |
| `a_list_with_a_stored_small_zoom_reaches_its_last_row` | ScrollableHeight left `40.0`, right `90.0` |
| `a_zoom_that_is_set_on_a_long_list_leaves_its_offset` | left `-15000.0`, right `0.0` |
| `a_list_in_place_of_zoomed_content_has_no_zoom` | left `195.0`, right `90.0` |
| `content_that_becomes_a_list_loses_its_scale` | left `2.0`, right `1.0` |
| `flyouts_open_at_the_button_that_is_drawn` | `(120.0, 96.0), expected (340.0, 396.0)` |
| `the_picture_and_the_hit_test_agree_before_the_layout` | `(200.0, 200.0), expected (100.0, 100.0)` |
| `zoomed_content_keeps_its_margin_and_stands_in_the_middle` | `(410.0, 410.0), expected (110.0, 110.0)`; with the matrix right and the slot still old: `alignment 1, zoom 0.5: (205.0, 205.0), expected (120.0, 120.0)` |
| `zoomed_content_that_does_not_fill_its_slot_shows_its_last_pixel` | `the start: (150.0, 225.0), expected (-600.0, -150.0)` |
| `a_point_outside_the_view_hits_no_zoomed_content` | `(190.0, 210.0) is outside, zoom 1` |
| `set_refuses_a_zoom_that_is_not_finite` (from the red commit) | `after inf`: left `10.0`, right `2.0`. NaN was refused before too |

**Task 2**, with the sources of `6ddf7f79`:

| Test | Message |
| --- | --- |
| `the_point_between_the_fingers_stays` | `200 px from the edge, to 2 in 1 steps: the point stands at (190.0, 210.0), expected (380.0, 360.0)`, 46 lines in all |
| `the_zoom_stops_at_its_limits_and_the_way_back_works_at_once` | `on the way back: (199.57, 220.01), expected (200.0, 220.0)` |
| `small_content_can_be_pinched_and_grows_out_of_the_view` | `it zooms` |
| `the_outer_one_gets_only_the_pan_that_is_left` | `a pinch without a pan`: the outer one went from 200, 200 to 0, 0 |
| `two_fingers_pan_a_list_and_do_not_zoom_it` | left `1.7777778`, right `1.0` |
| `a_finger_in_zoomed_content_moves_a_list_by_its_own_distance` | `40 px of the finger: 120.0, expected 160.0`: the row went 80 px |
| `the_last_of_two_fingers_coasts_with_its_own_speed` | `[766.7, -71.0], alone 137.0` |

**Task 3**, with the sources of `47640a5e`:

| Test | Message |
| --- | --- |
| `validate_basic_scroll_viewer_scenario` | left `300, 100, 200, 300`, right `150, 50, 100, 150` |
| `validate_one_scroll_viewer_scenario_async` | left `0, 100, 200, 300`, right `0, 50, 100, 150` |

**Never red:** `an_item_panel_is_hit_where_it_is_drawn`, `one_finger_on_small_content_is_a_tap_a_hold_or_a_pan_of_the_outer_one`, `without_zoom_two_fingers_pan`, `a_finger_that_rests_after_a_pinch_starts_no_coast` and `a_pinch_clicks_no_button` pass on both old sources. They guard what was right. `a_slow_pinch_does_not_drift` and `a_pinch_shows_no_empty_space_beside_large_content` were red only for the transforms of Task 1. `a_pinch_at_the_smallest_zoom_keeps_its_point` was written last and only run on the new code.

**The coast after two fingers.** Before: 767 px with the second finger 60 px below, 71 px the other way with it above, 137 px with one finger. Now: 139, 139 and 137 px. Plan 13-04 gave 644, 44 and 85 px. The setup of its measurement is not in the repository and mine differs, so its 85 px were not reproduced. The fault and its cure are the same.

## Acceptance criteria

| Criterion | Evidence |
| --- | --- |
| The 15 ported tests of Given_ScrollViewer_Zoom are green and unchanged | `scroll_viewer_snap_zoom.rs` has no diff; 33 tests pass |
| `ui_element.rs`: only `element_local_matrix` and what it needs | The diff to `f510f5fe` is that one function, 10 lines more and 5 less |
| Task 2: injected fingers, not calls of `dm_on_delta` | `Hand` in `pinch_zoom.rs` goes through `window_input` |
| Task 2: each case of the behaviour list is a test | See the tests above |
| Task 3: each of the two rows is `ported` | The tracker file; no change in the repeater was needed |
| No golden and no lock file changed | No diff in `tests/golden`, `Cargo.lock` or the policy |
| Each task committed | See the commits |

## Checks

One full run on `01bd0c83`, after the last change of a source file:

| Check | Result |
| --- | --- |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo test --workspace --no-fail-fast` | 6182 passed, 0 failed, 1 ignored, 326 results |
| `cargo xtask port-status --check`, phases 1 to 9 closed | pass |
| `cargo xtask image-diff --all` | 83 goldens, 0 failed |
| `stub-gate`, `core-purity`, `skia-gate` | pass |
| `cargo test -p uno-theme-fluent --features compiled` | 496 passed, 0 failed |
| `cargo check -p uno-element --target wasm32-unknown-emscripten` | pass |
| `cargo xtask size` | 6957056 of 7119974 bytes; before the first change 6955520, so 1536 bytes more |

After it came only the test in `7b9d540f`: `pinch_zoom` 26 passed, clippy of the crate clean. No browser was started; the plan asks for none.

## Deviations from Plan

1. **[Rule 1 - Bug] The slot of zoomed content.** The arrange gave zoomed content the slot of the whole view. Content that is centred went to the middle twice, a margin did not grow, and the range of the offsets came from another size than the picture. No point could stay under the fingers there. Now the slot is as large as the content, and all ranges come from `calculate_extent` of the ScrollViewer. For that it is `pub(crate)`, one word more in `scroll_viewer.rs` than the plan allows. Commit `6ddf7f79`.
2. **[Rule 2 - Missing] The view clips the hit test.** `hit_test.rs` is not in the list of files. Content outside the view of a ScrollViewer took the tap of what stands beside it, at zoom 1 too. The right matrix would have made it worse, as zoomed content reaches further out, and T-13-17 asks that a tap hits what is drawn. WinUI and Uno both clip here. This is the one change of behaviour at zoom 1. Commit `6ddf7f79`.
3. **[Rule 1 - Bug] A fault of my own.** After Task 2 the range of an item panel was in pixels in the call that sets a zoom, so a list of 1000 rows lost its place. A review found it; no test did. Commit `01bd0c83` has the test and the cure.
4. **`HandleManipulationDelta`, not `ProcessManipulationDelta`,** is the name of the function in WinUI (ScrollViewer_Partial.cpp:13432 at 14364e6c).
5. **`scrollable_offsets` was right already** since plan 13-03.
6. **The two upstream tests existed,** without their part for the zoom. That part was added, with the upstream numbers.

## Open

Four rows in `deferred-items.md`:

- A changed ItemsPanel in a shown ScrollViewer does not reach the presenter.
- Content that is taken out of a zoomed ScrollViewer keeps the scale on its visual. Read in the source, not tried.
- `chain_scroll_from_descendant` does not change the movement of a release into the coordinates of a scaled outer ScrollViewer.
- With `IsScrollInertiaEnabled` false the movement that comes with the release is lost.

## For the next plans

- **13-07:** `on_presenter_zoomed` still raises a final ViewChanged in the middle of a pinch. `set` calls it, after `update` has published the offsets as intermediate. A pinch is one `set` call for each event, and each finger makes its own event.
- **13-08:** use `pinch(presenter, centre, pan, scale, options)` with no pan for a zoom around a centre. `centre` is in the coordinates of the presenter. The last centre stands in `ManagedScrollState::centre`, in the window, and is the place of the one finger again after a finger has lifted; keep the one of two fingers if you need it. `can_zoom` says no for an item panel. A change of the factor below 0.0001 is dropped by `set`. Scales that are not finite or not above 0 count as 1.
- **13-08:** two fingers move in two events. The first one can take the factor off its limit by one small step, and the second one brings it back.
- **13-09 and 13-10:** a pinch starts after 10 px. Content that fits can be pinched. Small content at the left or top jumps to the middle with the first step.
- **Phase 14:** `transform_to_visual` has the zoom, so a tooltip needs nothing of its own. `element_transform_matrix` is as it was. The hit test now stops at the view of a ScrollContentPresenter, unless `CanContentRenderOutsideBounds` is set.
- **The merge with 13-05:** run `cargo test -p uno-element --test pinch_zoom --test scroll_viewer_snap_zoom` once more.

## Self-Check: PASSED

- All files of `key-files` exist, and every changed file is named there.
- All seven commits are ancestors of HEAD.
- The four commands of the plan that ask for one test by its exact name pass.
- The numbers of the tables were read from the logs of the runs.
