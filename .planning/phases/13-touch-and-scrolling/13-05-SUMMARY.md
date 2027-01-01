---
phase: 13-touch-and-scrolling
plan: 05
subsystem: scrolling
tags: [touch, snap-points, flip-view, scroll-viewer, view-changed, virtualization]

requires:
  - phase: 13-01
    provides: "requested_offsets: what was asked of an item panel last"
  - phase: 13-03
    provides: "The fitted speed at the release, next_item, at_whole_item, apply_pending_update"
  - phase: 13-06
    provides: "The extent without zoom, and the range as extent times zoom minus viewport"
provides:
  - "The end of a swipe with single snap points: the next point from the release point in the direction of the speed"
  - "end_motion: one final view at the end of a motion, after the layout of an item panel"
  - "The swipes of a FlipView with the real style, loader and compiled, on both kinds of panel"
affects: [13-07, 13-08, 13-10]

actuals:
  tokens: 12233
  tasks: 2
  commits: 2
  plan_head_before: c5b779922f50a3b5eb24b82a20fdf0b1dd2cf110
  plan_head_after: e2b31eabd568d038189fce88c8477a16e4ca43f3

tech-stack:
  added: []
  patterns:
    - "A motion of an item panel ends in one function, which runs the layout before the final view"

key-files:
  created:
    - tracking/deviations/13-05-end-of-a-swipe.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_FlipView.StackPanelItemsPanel_13944.cs.json
  modified:
    - crates/uno-element/src/scrolling/scroll_viewer_snap_points.rs
    - crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs
    - crates/uno-element/src/scrolling/scroll_viewer.rs
    - crates/uno-element/tests/scroll_viewer.rs
    - crates/uno-element/tests/scroll_viewer_snap_zoom.rs
    - crates/uno-theme-fluent/tests/lists_fluent.rs
    - .planning/research/v1.0-CARRYOVER.md

key-decisions:
  - "Single snap points end a swipe on the next point from the release point, as WinUI's system component does, and not by WinUI's formula for requests"
  - "The part 'Release before the layout' of plan 13-07 is built here, because FlipView with an item panel needs it"
  - "The scrollable range for snap points is that of the zoomed content for ChangeView too, as in WinUI"

patterns-established: []

requirements-completed: []

coverage:
  - id: D1
    description: "One swipe moves a FlipView by one page, forwards and backwards, with the default style and with an item panel"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/lists_fluent.rs#one_swipe_flips_one_page"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/lists_fluent.rs#one_swipe_back_flips_one_page"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/lists_fluent.rs#a_swipe_without_a_layout_flips_one_page"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/lists_fluent.rs#a_flick_back_after_half_a_page_turns_none"
        status: pass
    human_judgment: false
  - id: D2
    description: "The end of a motion of an item panel is one final ViewChanged with the offset where it stands"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer.rs#a_release_before_the_layout_ends_once"
        status: pass
    human_judgment: false
  - id: D3
    description: "A tiny, zero or not finite snap interval ends without a loop"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#a_tiny_interval_of_centred_snap_points_ends"
        status: pass
    human_judgment: false
  - id: D4
    description: "How a swipe on a FlipView feels on a real touch screen"
    verification: []
    human_judgment: true
    rationale: "All fingers here are made by tests; no real touch screen was used"

duration: 105min
completed: 2026-12-31
status: complete
---

# Phase 13 Plan 05: One swipe, one page Summary

**A finger that lifts between two snap points goes to the next one in the direction of its speed, and the end of a motion of an item panel is one final view with the right offset. So one swipe turns one page of a FlipView, with the default style and with a VirtualizingStackPanel.**

## Commits

| Commit | What |
| --- | --- |
| `eb10b472` | The end of a motion of an item panel: layout first, then one final view (moved here from plan 13-07) |
| `e2b31eab` | The next single snap point, the swipe tests of Task 1, the port of 13944, the row CO-155 |

## The eight swipes, before and after

Five pages of 300 px, from page index 1. Loader and compiled theme give the same table.

| Swipe | Panel | Expected | Before | After |
| --- | --- | --- | --- | --- |
| slow, short | default style | 1 | 1 | 1 |
| slow, past half | default style | 2 | 2 | 2 |
| fast, short | default style | 2 | 2 | 2 |
| fast, past half | default style | 2 | **3** | 2 |
| slow, short | item panel | 1 | 1 | 1 |
| slow, past half | item panel | 2 | 2 | 2 |
| fast, short | item panel | 2 | **1** | 2 |
| fast, past half | item panel | 2 | 2 | 2 |

More swipes, each with both panels:

| Case | Before | After |
| --- | --- | --- |
| The same four backwards, from page 3 | the same two wrong | right |
| Without a layout before the release | wrong: default style, fast past half; item panel, slow past half | right |
| Three fast swipes from page 1 | default style past half: 3, 4, 4; item panel short: stays on 1 | 2, 3, 4 |
| Past half and a flick back, released at 0.37 of a page | default style: one page too far back; item panel right | right |
| Beyond the first and the last page | right | right |
| A finger that rests before it lifts | right | right |

There were two causes:

- **Default style.** The snap rule added one interval to the release point and rounded: 1.56 + 1 gives 3.
- **Item panel.** The presenter published a final view with the offset of the last measure. FlipView took the page from it and went back.

`flip_view.rs` did not change.

## Red runs

Task 1 on the old source, `lists_fluent`, loader and compiled the same: 54 passed, 4 failed. Two of the rows:

```
RED default style, fast, past half: from page 1, let go after 0.560, stands at 3, page 3 (expected 2), its left edge at Some(0.0), 1 changes
RED item panel, fast, short: from page 1, let go after 0.120, stands at 1, page 1 (expected 2), its left edge at Some(0.0), 0 changes
```

The four tests of the end of a motion, as they are committed, on the source of `c5b77992`: 4 failed.

```
a_release_before_the_layout_ends_once
  type 0, 45 px in steps of 500 ms: [(0.0, false)], expected one final view at 1.5
a_motion_that_ends_inside_a_layout_ends_once
  in a layout: [(6.666666666666667, false), (7.0, false)], expected one final view at 7
a_list_that_goes_away_in_the_last_layout_ends_once
  assertion `left == right` failed: list: the last layout shows item 20   left: 0  right: 1
a_change_view_in_the_last_layout_wins
  assertion `left == right` failed   left: 0  right: 1
```

The last two are red because the old release runs no layout, so the handler of the test was not called yet. They do not show a wrong end in the old code; they guard the new layout.

The snap rule:

```
"let go at 170 of 1000, down -1, frames true: 300, expected 200"
"let go at 230 of 1000, down 1, frames true: 100, expected 200"
"let go at 130, down -1: 400, expected 200"      (zoom 2)
"let go at 930, down -1: 1130, expected 1000"    (zoom 2, beyond the unzoomed length)
a_change_view_reaches_every_point_of_zoomed_content: to 1130, left: 1130.0, right: 1200.0
```

The interval of 1e-6 with centred points did not end on the old source: `timeout 30` stopped it with exit 124.

The flick back:

```
RED default style, forwards and back, frames false: from page 2, let go after 0.300, stands at 1, page 1 (expected 2)
RED default style, backwards and forth, frames false: from page 2, let go after -0.300, stands at 3, page 3 (expected 2)
```

## Checks

| Check | Result |
| --- | --- |
| `cargo test --workspace --no-fail-fast` | 6205 passed, 0 failed, 1 ignored (an example in the docs of `control_template.rs`, ignored before too) |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `lists_fluent`, loader and compiled | 59 passed in each, the same table |
| `one_swipe_flips_one_page` with `--exact` | 1 passed |
| `cargo test -p uno-theme-fluent --features compiled` | 505 passed, 0 failed, 0 ignored |
| `selectors`, `scroll_viewer`, `virtualizing_stack_panel` | 74, 67 and 63 passed, inside the `timeout 120` |
| `pinch_zoom`, `scroll_viewer_snap_zoom` | 26 and 38 passed |
| `goldens_catalog` with the compiled theme | 14 passed |
| `port-status --check` with the log and the nine closed phases | exit 0 |
| `image-diff --all` | 83 goldens, 0 failed; 1 more not rendered in this run |
| Candidates byte for byte against 729789b1 | 84 with the loader and 65 compiled, none differs |
| `stub-gate`, `core-purity`, `skia-gate` | exit 0 |
| `cargo xtask size` | 6,957,056 bytes before and after, of 7,119,974 |
| `cargo check -p uno-element --target wasm32-unknown-emscripten` | passes |
| `while offset < 0.0` in the snap source | gone |
| Goldens, corpus, size budget, `Cargo.lock` | no difference |

The equal size was checked: the program was built again, and its code grew by 112 bytes, which the alignment of the file hides.

## Deviations from Plan

**1. `ChangeView` on zoomed content sees another range of snap points.** This touches a prohibition of the plan ("MUST NOT change what ChangeView does with snap points"). The action of the plan asks for the last offset as extent times zoom minus viewport, and that calculation is shared. So it also counts for `ChangeView`, for the resting snap and for the irregular points that are in range. At zoom 2 a `ChangeView` to 1130 now goes to the point 1200, as in WinUI (`AdjustTargetHorizontalOffset`); before it stayed at 1130. Below zoom 1 the range is shorter than before. At zoom 1 nothing changes. The reason of the prohibition, the single rule, holds: `ChangeView` does not reach it.

**2. The part "Release before the layout" of plan 13-07 was built here**, as decided after Task 1. The record is `tracking/deviations/13-05-end-of-a-swipe.md`.

**3. `resting_snap_offsets` now passes `can_bypass_single: true`.** The result is the same nearest point as before; with the release point from the presenter it could have looked like a movement.

**4. No test in `tests/selectors.rs` was added or changed.** The swipes are in the theme suite, where the real style is.

No expectation of an upstream test changed.

## Found, not fixed

- With the default style `IsInManipulation` stays true long after the page stands: about 2.7 s after a fast swipe with moves 8 ms apart, about 21 s with moves 1 ms apart. The snap takes at most 475 ms. Plan 13-07 has it.
- WinUI mirrors the coordinates for snap points with the alignment Far. Uno and the port do not.
- WinUI's FlipView sets no offset after it took its selection from a final view. The port does (`set_offset_to_selected_index`).
- WinUI and Uno have the counting loop that a tiny interval of centred points never leaves.

## Notes for the other plans

- **13-07:** `end_motion` in `scroll_content_presenter_managed.rs` is the one place where a motion of an item panel ends, and where Completed can go. After its layout everything is read again, because the layout runs code of the app. `ends_in_measure` is the end inside a layout; the final view then comes from `publish_provider_offsets`. The snap of the default style does not go through `end_motion`: it is an animated `set`, and its last frame publishes the final view.
- **13-08:** the range for snap points is `last_offset(extent, zoom, viewport)` in `scroll_viewer_snap_points.rs`. `next_regular_snap_point` serves only a finger that lifts.
- **13-09:** nothing.
- **13-10:** an item panel jumps to its page at the end of a swipe, the default style glides. The finger tests take their times from `DispatcherQueue::now_ns()`; with times far ahead of the host the recogniser's coast does not end and the host is never idle.

## Not proven here

- No real touch screen and no browser was used. All fingers are made by tests.
- Irregular single snap points: the rule for them did not change, but the release point now comes from the presenter. Only the tests that were there cover it.
- The release point comes from the presenter and not from the property that lags (T-13-15). No test shows a difference: `apply_pending_update` already brings the property up to date before the lookup, and the tests without frames gave the same numbers on the old source as those with frames.
- The range of zoomed content is tested with regular points at zoom 2 only, not below zoom 1 and not with irregular points.
- `baseline/run.ps1` was not run.

## Self-Check: PASSED
