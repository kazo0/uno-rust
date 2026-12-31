---
phase: 13-touch-and-scrolling
plan: 03
subsystem: scrolling
tags: [touch, fling, snap-points, scroll-bar, chaining, virtualization, scroll-viewer]

requires:
  - phase: 13-01
    provides: "scroll_by_pixels, limit_pixel_delta, requested_offsets, and the list fixture"
provides:
  - "The fling as steps in pixels, for pixel content and item panels (fling_position_h, fling_position_v)"
  - "The end of a swipe on an item panel: next item, nearest item, or the full way"
  - "Arrow and track of the scroll bar on the line and page of an item panel"
  - "chain_scroll_from_descendant on scroll_by_pixels"
affects: [13-05, 13-06, 13-07]

actuals:
  tokens: 23531
  tasks: 3
  commits: 10
  plan_head_before: 4432dfb76cbfa029732c221c8d3d5b0d0adfb116
  plan_head_after: 21404f285dadc8faa9b622b769a27db1688c495e

tech-stack:
  added: []
  patterns:
    - "A frame of a coast is a step in pixels through the path of the finger, never an absolute offset"

key-files:
  created:
    - tracking/deviations/13-03-fling-steps.md
    - .planning/phases/13-touch-and-scrolling/deferred-items.md
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Input/Given_ScrollVelocityTracker.cs.json
  modified:
    - crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs
    - crates/uno-element/src/scrolling/scroll_viewer.rs
    - crates/uno-element/src/scrolling/scroll_viewer_scroll_chaining.rs
    - crates/uno-element/src/scrolling/scroll_viewer_snap_points.rs
    - crates/uno-element/src/scrolling/scroll_velocity_tracker.rs
    - crates/uno-element/tests/virtualizing_stack_panel.rs
    - crates/uno-element/tests/scroll_viewer.rs
    - crates/uno-element/tests/scroll_viewer_anchoring.rs
    - crates/uno-element/tests/scroll_viewer_snap_zoom.rs

key-decisions:
  - "The frames of a coast are not chained outwards, because an upstream test forbids it; the last movement of the release is, once"
  - "An item panel snaps for the alignment Near only, as in WinUI"
  - "A single snap uses the fitted speed, so a finger that rested goes to the nearest item"
  - "A finger that rested starts no fling; the final view comes at once"

patterns-established: []

requirements-completed: []

coverage:
  - id: D1
    description: "A flick moves a long ListBox as far as pixel content and ends inside its range"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_stack_panel.rs#a_flick_moves_a_long_list_as_far_as_pixel_content"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_stack_panel.rs#a_flick_that_is_too_strong_ends_at_the_last_offset"
        status: pass
    human_judgment: false
  - id: D2
    description: "Arrow 16 px, track one page of the list"
    requirement: CTRL-01
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_stack_panel.rs#a_scroll_bar_arrow_moves_a_long_list_by_sixteen_pixels"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_stack_panel.rs#the_track_of_the_scroll_bar_moves_a_long_list_by_a_page"
        status: pass
    human_judgment: false
  - id: D3
    description: "The parts of nested ScrollViewers add up to the movement"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_stack_panel.rs#three_scroll_viewers_share_a_chained_delta_without_a_rest"
        status: pass
    human_judgment: false
  - id: D4
    description: "How a flick on a list feels on a real touch screen"
    verification: []
    human_judgment: true
    rationale: "All fingers here are made by tests; no real touch screen was used"

duration: 130min
completed: 2026-12-31
status: complete
---

# Phase 13 Plan 03: Flick, scroll bar and chaining move a long list by its pixels Summary

**A flick moves a ListBox with an item panel as many pixels as it moves pixel content. The arrows and the track of the scroll bar use the panel's own line and page, and nested ScrollViewers share a movement in pixels without a rest.**

## Commits

| Commit | What |
| --- | --- |
| `b925ebc2` | The eleven upstream tests of the speed tracker, and their tracker file |
| `cc4fb28c` | Task 1, red |
| `2222cf24` | Task 1, green, and the deviation record |
| `d0ff34e7` | Task 2, red |
| `63a51ec9` | Task 2, green |
| `049a294f` | Task 3, red |
| `d453336b` | Task 3, green |
| `f0e99eb9` | First version of this summary |
| `edb40e55` | Fix: the end of zoomed content, with its test |
| `21404f28` | One more point in the deviation record, and `deferred-items.md` |

## One reading of the plan

**The truth "what an inner list cannot use of a finger or a flick reaches the outer ScrollViewer" is met for the finger and for its release, but not for the coast. The owner may want to decide on this.** The plan says that what a list cannot use "of a finger or a flick" reaches the outer ScrollViewer exactly once. The ported upstream test `when_touch_scroll_down_with_inertia_then_do_not_chain_inertia` asserts that the outer one does not move at all during the coast of the inner one. That test was not changed. So:

- The last movement, the one that comes with the release, goes outwards once with the part that the list cannot use. It was lost before.
- The frames of the coast go nowhere else. A list that coasts to its last pixel stops there, and the next finger moves the outer area.
- If the list is already at its end when the finger lets go, the outer area takes the coast, as before.

## Acceptance criteria

| Criterion | Evidence |
| --- | --- |
| Task 1: no existing fling test changed | None in `scroll_viewer.rs`. One line of plan 13-01's own `the_release_moves_a_long_list_by_its_last_part` changed: it asserted that nothing coasts "until 13-03", and now asserts that the coast follows |
| Task 1: a NaN or infinite speed starts no fling | unit test `a_speed_that_is_not_finite_starts_no_fling` |
| Task 2: the tests raise the Scroll event of the bar in the template | helper `scroll_bar` gets the part with `get_template_child` and raises `EVENT_SCROLLBAR_SCROLL` on it |
| Task 2: the keyboard tests did not change | no change in them |
| Task 3: the ported chaining tests pass without a change | all 13 pass; the only change in their file is a new test at its end |
| Task 3: no golden changed | `git diff --stat 4432dfb7 -- tests/golden size-budget.toml Cargo.lock` is empty |
| No caller in the scrolling folder adds pixels to an offset of an item panel | by reading. One is left: the pinch branch of `dm_on_delta`, which belongs to plan 13-06 |

## Red runs

**Task 1**, 33 passed and 15 failed. The upstream tracker tests were green at once.

| Test | Message |
| --- | --- |
| `a_flick_moves_a_long_list_as_far_as_pixel_content` | `it runs over several frames: 0` |
| `a_flick_that_is_too_strong_ends_at_the_last_offset` | `it does not run on at the edge: 0 frames` |
| `an_axis_that_ended_leaves_the_flick_to_the_other_one` | `the items run the full way: 120 of 1509.2284124568937` |
| `items_of_different_height_do_not_jump_during_a_flick` | `it coasts: 0 frames` |
| `a_single_mandatory_snap_ends_at_the_next_item` | `released at 3.4 forwards`, left 3.2, right 4.0 |
| `a_mandatory_snap_without_speed_ends_at_the_nearest_item` | type 2, from 2.8: left 3.4, right 3.0 |
| `the_other_snap_kinds_let_a_flick_of_a_list_run` | `type 1: 4, expected 50.30761374856312` |
| `a_snap_without_a_layout_starts_at_the_requested_offset` | left 3.2026, right 4.0 |
| `a_flick_reaches_the_true_end_of_mixed_items_before_the_outer_area_moves` | `the list stands at -1180 px, its end is -1980` |
| `the_rest_of_a_release_moves_the_outer_area_once` | `the list went -12 px and the outer area 0 px, expected -12 and -18` |
| wheel notch, key, ChangeView, press | `<what>: the list coasts` |
| unload | `assertion failed: is_fling_running` |
| `a_single_snap_counts_the_last_movement_of_the_release` | left 100.0, right 200.0 |
| `an_optional_single_snap_runs_the_way_of_the_coast` | `the content rests at 80.00987022262326 px` |
| `a_speed_that_is_not_finite_starts_no_fling` | `(NaN, 0)` |

Later in Task 1: `a_mandatory_snap_that_is_not_near_leaves_a_list_alone` with `type 2, alignment 1: 3`.

**Task 2**, 53 passed and 4 failed:

| Test | Message |
| --- | --- |
| `a_scroll_bar_arrow_moves_a_long_list_by_sixteen_pixels` | `the list went -480 px and the outer area 0 px, expected -16 and 0` |
| `the_track_of_the_scroll_bar_moves_a_long_list_by_a_page` | left 300.0, right 10.0 |
| `the_scroll_bars_of_a_horizontal_list_move_it_by_the_same_numbers` | `HorizontalScrollBar SmallIncrement: (16.0, 0.0), expected (0.533, 0.0)` |
| `the_scroll_bar_ends_the_flick_of_a_long_list` | `SmallIncrement: went 480 px, expected 16` |

The tests for both ends, the thumb and pixel content were green before the change; they hold what must stay.

**Task 3**, 4 failed:

| Test | Message |
| --- | --- |
| `a_chained_delta_moves_a_long_list_by_its_pixels` | `the list went -1500 px and the outer area 0 px, expected -50 and 0` |
| `a_chained_delta_leaves_a_list_at_its_end_for_the_outer_area` | `the list went -20 px and the outer area -39 px, expected -20 and -30` |
| `three_scroll_viewers_share_a_chained_delta_without_a_rest` | `120.3 px: [50.0, 100.0, 59.0, ...], expected 70.3` |
| `a_chained_delta_out_of_range_harms_no_list` | `999998600` |

`a_chained_delta_during_an_animated_change_view_counts_from_the_drawn_offset` was written after the change. Without the change it fails: the content ends at 300, the target of the animation.

The opt-out test and the test with the turning finger were green before the change.

**After the review of the finished plan**, `a_finger_a_flick_and_a_chained_delta_reach_the_end_of_zoomed_content`:

- with the source of `d453336b`: `finger at zoom 2: 800 of 1800`, `flick at zoom 2: 800 of 1800`, `chained at zoom 2: 800 of 1800, rest 1450`, `chained at zoom 0.5: 300 of 300, rest 0`
- with the source of the base commit: only the finger and the flick at zoom 2

`a_key_ends_the_flick_of_a_long_list` was changed between its red and its green commit. In a ListBox an arrow key moves the focus, which scrolled the list by itself. The test now uses a plain ItemsControl, whose ScrollViewer takes the keys.

Three guards were taken out one at a time, and a test failed for each: the stop at the wheel, the end of the gesture at a programmatic scroll, and the stop at a key. For the key no test failed at first, so `a_key_that_changes_nothing_ends_the_flick_too` was added.

## Checks

All on `21404f28`.

| Check | Result |
| --- | --- |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo test --workspace --no-fail-fast` | exit 0; 325 results, 6117 passed, 0 failed, 1 ignored (as before) |
| `cargo test -p uno-theme-fluent --features compiled` | 496 passed, 0 failed |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0 |
| `cargo xtask image-diff --all` | 83 pictures, 0 failed |
| `stub-gate`, `core-purity`, `skia-gate` | exit 0 each |
| `cargo xtask size` | 6,951,424 bytes before and after; limit 7,119,974 |
| `cargo check -p uno-element --target wasm32-unknown-emscripten` | exit 0 |

The size is the same number although the files differ. A build of the base source and one of `d453336b` were compared: the code section grew by 352 bytes, which fit into the padding of the section.

## Deviations from Plan

**1. [Rule 1 - Bug] The single snap mixed two units of speed.** It used a speed in pixels per millisecond as one per second, so OptionalSingle pixel content moved by 0.0099 px after a flick. It now projects from the fitted speed in pixels per second. Commit `2222cf24`.

**2. [Rule 1 - Bug] The rest of the release was lost.** The recognizer commits the last movement with the release, and only the handler that takes the coast sees it. That handler now hands the rest outwards. Commit `2222cf24`.

**3. Snapping looks at the alignment.** WinUI cuts to whole items for the alignment Near only (ScrollViewer_Partial.cpp:12329). The plan does not name this. Commit `2222cf24`.

**4. No fling for a finger that rested.** It would wait one frame and then end, and the final view came late. This also counts for pixel content. Commit `2222cf24`.

**5. A chained delta during an animated ChangeView counts from the drawn offset.** This comes with `scroll_by_pixels`, which plan 13-01 made so for the finger. Before, the content jumped to the target of the animation. Commit `d453336b`.

**6. [Rule 1 - Bug] Zoomed content ended at its length without the zoom.** `scroll_by_pixels` took its limit from the extent of the presenter, which does not know the zoom factor. The finger had this fault before; Task 3 brought it to the chained delta, where a new test found it. The limit is now the length that `set` keeps to, as in Uno's `GetScrollableOffsets`. Commit `edb40e55`.

**7. More files than planned:** `scroll_viewer_snap_points.rs` has the new `mandatory_item_type`, and `tests/scroll_viewer_snap_zoom.rs` the test of point 6.

The knowing differences to Uno and WinUI are in `tracking/deviations/13-03-fling-steps.md`.

## Found, not fixed

A list whose ScrollViewer gets a new template after it was loaded does not scroll any more: its offset and its `ScrollableHeight` stay 0. A test with only a ChangeView shows it with the source of the base commit `4432dfb7` too, so it is not from this plan. The cause was not looked for. It is in `deferred-items.md`.

## Notes for the other plans

- **13-05:**
  - A single snap uses the fitted speed, and the last movement of the release counts before it.
  - `scroll_viewer::apply_pending_update` brings the offsets of the ScrollViewer up to date before the snap points are looked up.
  - The stacking axis of an item panel is snapped in the presenter (`next_item`, `at_whole_item`), not in `resting_snap_offsets`. `mandatory_item_type` decides.
  - The rule for regular intervals was not touched.
- **13-06:**
  - The pinch branch of `dm_on_delta` still has the old calculation, and it is the last one that adds pixels to an offset.
  - `scroll_axis_by_pixels` counts from the drawn offset for pixel content, and `pixel_length` is the scrollable length with the zoom factor. A finger on zoomed content now reaches the true end.
- **13-07:**
  - `clear_gesture` is the place where a gesture ends; each stop of a coast goes through it.
  - The end of a coast or a snap of an item panel can give a final view with the old computed offset, and a second one after the measure.
  - An outer area that got only the rest of a release gets its final view when the coast of the recognizer ends.

## Not proven here

- No finger on a real touch screen, and no run in a browser: the browser build was only compiled. The plan asks for neither.
- macOS, Linux and arm64: only CI can show it.
- With a mandatory snap, the nearest whole item at the end of a list can leave the last item partly below the view. WinUI's cut to the lower item does so too.
- The arrow keys of a ListBox move its focus. If the focused item is already in view nothing scrolls, and then nothing ends a coast.

## Self-Check: PASSED

The commits are in the branch, the files are there, no stub is left in them, and every command of the three tasks passed on `21404f28`; the tests that the plan names were read out of the log of the whole run.
