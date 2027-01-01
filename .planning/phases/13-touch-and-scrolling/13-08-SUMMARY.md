---
phase: 13-touch-and-scrolling
plan: 08
subsystem: scrolling
tags: [touch, scroll-viewer, zoom, snap-points, inertia, pinch]

requires:
  - phase: 13-04
    provides: "pointer_distance, pointer_count and timestamp_us of the movements of two fingers"
  - phase: 13-06
    provides: "pinch and pinch_axis: zoom and both offsets in one set call, around a centre in the presenter"
  - phase: 13-07
    provides: "updated_view and end_motion: the one way out for all views and the one end of a gesture"
provides:
  - "ScrollViewer.ZoomSnapPoints: a list of each ScrollViewer, made at the first read, also for markup"
  - "adjust_zoom_factor_for_snap_points: WinUI's choice of the nearest mandatory point"
  - "zoom_inertia: the zoom glides out after a fast pinch, or goes to its snap point in 0.25 s"
  - "zoomed_view: the view that a zoom around a centre gives, without a change of the state"
affects: [13-09, 13-10]

actuals:
  tokens: 19854
  tasks: 2
  commits: 6
  plan_head_before: 7ef8f25f42137de99e0cc8d299aacd9dc1e3340f
  plan_head_after: 052ab9bd3f98b6aefba73c8f7e5059b620969706

tech-stack:
  added: []
  patterns:
    - "A motion computes each frame from the view where it began, so its last frame is exactly the view that the first one named"

key-files:
  created:
    - tracking/deviations/13-08-zoom-inertia.md
  modified:
    - crates/uno-element/src/direct_manipulation.rs
    - crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs
    - crates/uno-element/src/scrolling/scroll_viewer.rs
    - crates/uno-element/src/scrolling/scroll_viewer_snap_points.rs
    - crates/uno-element/tests/scroll_viewer_snap_zoom.rs
    - crates/uno-xaml/tests/loader.rs
    - crates/uno-xamlc/tests/parity.rs
    - .planning/phases/13-touch-and-scrolling/deferred-items.md

key-decisions:
  - "The zoom shares the frame callback and the token of the fling; is_fling_running means only a pan"
  - "ChangeView snaps its zoom, also without a zoom factor; ZoomToFactor and ScrollTo...Offset do not, as in WinUI"
  - "A press stops a gliding zoom; with a mandatory kind it then goes to the nearest point from there"
  - "A movement or two of the last finger give no speed of their own, so the zoom glides and the pan does not"

patterns-established: []

requirements-completed: []

coverage:
  - id: D1
    description: "A pinch ends on the nearest mandatory zoom snap point inside the limits, around the last centre, in the same gesture"
    requirement: TREE-14
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#a_pinch_ends_on_the_nearest_zoom_snap_point"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#a_zoom_without_a_mandatory_snap_point_stays"
        status: pass
    human_judgment: false
  - id: D2
    description: "After a fast pinch the zoom glides out, inside the limits, and ends once"
    requirement: TREE-14
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#a_fast_pinch_glides_out_around_the_last_centre"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#every_stop_of_a_gliding_zoom_ends_it_once"
        status: pass
    human_judgment: false
  - id: D3
    description: "The glide feels right under real fingers"
    requirement: TREE-14
    verification: []
    human_judgment: true
    rationale: "Strength and length of the glide are a matter of feel; the curve is the one of our fling, not WinUI's"

duration: not measured as a whole; 45 min from the first code commit to the last
completed: 2026-12-31
status: complete
---

# Phase 13 Plan 08: Zoom snap points and a zoom that glides out Summary

**After a fast pinch the zoom goes on around the last centre on the curve of the fling, inside its limits. With a mandatory kind of zoom snap points it ends exactly on a point, and ViewChanging names that end from the first frame on.**

Both tasks are done. No expectation of an older test was changed.

## Commits

| Commit | What |
| --- | --- |
| `0098980b` | Task 1, red: the list, the snap, ChangeView, markup |
| `0915a3b2` | Task 1, green |
| `4b2538c5` | Task 2, red |
| `7aeb1755` | Task 2, green, with the record |
| `476316cf` | One more case: no glide while one finger is still there |
| `052ab9bd` | The record and the deferred items after a second look at WinUI |

## The red runs

**Task 1**, at `0098980b`: 5 tests of `scroll_viewer_snap_zoom` and 1 of `loader` failed, all because there was no list (`no list: Null`; `ScrollViewer.ZoomSnapPoints: the property has no collection to add to`). To see the behaviour red too, they were run once more with the list in place and a snap function that changes nothing:

| Test | Message |
| --- | --- |
| `a_pinch_ends_on_the_nearest_zoom_snap_point` | `type 2, 0.5 to 4, from 1, let go at 1.4: the way to the point belongs to the gesture` |
| `a_change_view_goes_to_the_nearest_zoom_snap_point` | `to Some(1.4), disable_animation true`: left `(900.0, 1.399999976158142)`, right `(900.0, 1.0)` |
| `a_zoom_on_its_way_to_a_point_ends_once` | `a tap: in the middle, 1.6` |

`zoom_snap_points_are_a_list_of_each_scroll_viewer` was green with the list. `a_zoom_without_a_mandatory_snap_point_stays` was green too: it guards what does not change. The unit test `only_points_inside_the_limits_count` came with the green commit.

**Task 2**, at `4b2538c5`: 6 failed.

| Test | Message |
| --- | --- |
| `a_fast_pinch_glides_out_around_the_last_centre` | `0.1 to 10, 4 px: the glide belongs to the gesture` |
| `a_gliding_zoom_ends_on_a_snap_point` | `type 2, 4 px, up to 10`: left `2.0`, right `4.0` |
| `a_gliding_zoom_that_leaves_the_middle_names_its_end` | `300 px, from 1: 350.9434103965759 px, then 350.9434103965759` |
| `every_stop_of_a_gliding_zoom_ends_it_once` | `a press: it glides` |
| `a_change_view_in_a_handler_stops_a_gliding_zoom` | left `0`, right `4` |
| `only_the_inner_scroll_viewer_zooms_on` | `zoom_factor(&inner) > release * 1.05` |

`a_pinch_without_speed_stands` and `strange_movements_make_no_jump` were green at once: they guard that nothing moves.

**Changed after the red commit**, in `7aeb1755`:

- Three numbers of two of these tests. The limits 2.5 and 1.25 were almost reached when the fingers left, so nothing was left to glide; they are 3.0 and 1.1 now. A step of 6 px let small content into the view before the release; it is 4 px now.
- `the_last_finger_decides_whether_the_zoom_glides` is new there. It was run later on the source of `0915a3b2`: `after 95 ms`, zoom 2.1886792 before and after. The other six failed in that run as well.

Each test stops at its first case, so the later cases of their tables were not seen red one by one.

## How it works

- `pinch` is split. `zoomed_view` calculates the view that a zoom around a centre gives, and changes nothing. `pinch`, each frame of a glide and the `final_view` all use it.
- Two fingers leave their last centre, distance and time behind, and a second `ScrollVelocityTracker` gets the distance. When the last finger leaves, `start_zoom_inertia` makes a `ScrollFlingSimulation` of that speed. The end is limited and snapped first, and the curve is scaled to it.
- `updated_view` asks for the snap of the zoom at the place where it asked for the one of the offsets. The zoom goes first, because the points of the offsets depend on it.
- `zoom_inertia` runs on the token of the fling. So `stop_fling`, `lift`, `is_in_motion` and the unload end it without a rule of their own (T-13-22). Each frame calculates from the view at the start. The last one goes through `end_motion`.
- Entries of the list that are no finite positive number are outside the limits and do not count (T-13-23).

`ScrollViewer::is_fling_running` is false while only the zoom glides. `is_in_manipulation` is true then.

## What WinUI does

All in ScrollViewer_Partial.cpp at 14364e6c.

- **Both mandatory kinds take the nearest point** inside the limits. Of two at the same distance the first in the list wins (:12550).
- **`ChangeView` snaps its zoom factor**, before the offsets, and also when none is given: then the current one goes to its point (:3683, :4291).
- **`ZoomToFactor` and `ScrollToHorizontalOffset`/`ScrollToVerticalOffset` do not snap** (:6507, :1789).
- **WinUI's own controls call the public `ChangeView`**: Selector (Selector_Partial.cpp:3467) and ItemsRepeater (ItemsRepeaterScrollHost.cpp:266). So their scrolling snaps the zoom too, and it does in the port. The scroll anchoring snaps it in WinUI (:16756), and does not in the port.
- What a fast pinch, or Ctrl and the wheel, does with mandatory points is in the closed component of WinUI and not known.

## Checks

On `476316cf`, whose sources are those of `7aeb1755`. `size`, `size-report`, the browser build and the compiled theme ran on `7aeb1755`; only a test changed after them.

| Check | Result |
| --- | --- |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo test --workspace --no-fail-fast`, without the test below | 6236 passed, 0 failed, 1 ignored, 1 skipped, 326 results; before 6220 passed |
| `cargo xtask port-status --check`, phases 1 to 9 closed | pass |
| The two tests of the plan by their exact names | 1 passed each |
| `uno-element`: scroll_viewer_snap_zoom 55, pinch_zoom 26, scroll_viewer 79, direct_manipulation 34 | all passed |
| `cargo test -p uno-xaml` | passed |
| `cargo test -p uno-theme-fluent --features compiled` | 506 passed, 0 failed, as before |
| `cargo xtask image-diff --all` | 83 goldens, 0 failed |
| Pictures byte for byte against those of `7ef8f25f` | 84 files after the workspace run, 84 after the compiled run, all the same |
| `stub-gate`, `core-purity`, `skia-gate`, `size-report --check` | pass |
| `cargo xtask size` | 6981120 of 7119974 bytes; before 6965248, so 15872 bytes more |
| `tools/wasm/build.ps1 -Mode Adapter` | `ADAPTER_SMOKE_OK` |
| `Cargo.lock`, goldens, policies, the ported tests, `view_events.rs` | no diff |

Skipped: `synthetic_touch_and_pen_streams_arrive_as_input_events` in `uno-host-win32`, because it takes the focus of the desktop here. It is repaired on another branch.

## Deviations from Plan

1. **Two test files outside the list:** one test in `crates/uno-xaml/tests/loader.rs` and one line in `crates/uno-xamlc/tests/parity.rs`, because markup has to fill the list. No source had to change for it. The line in `parity.rs` shows only that the compiler takes the markup; at run time both builds use the same `add_item`.
2. **A press does not always leave the zoom where it is.** With a mandatory kind it goes to the nearest point from there. Otherwise a tap would leave a zoom between two points. The snap of the offsets does the same since 13-07.
3. **One or two movements of the last finger count as no speed.** The plan says "no pan with speed". The recogniser would give such a finger a speed from too few samples, and then hardly any pinch would glide.

What differs from WinUI stands in `tracking/deviations/13-08-zoom-inertia.md`, eight points.

## Open

- **Repaired at the review:** a fast pinch that the system cancels, or that the app ends with `CancelDirectManipulations`, glided out like one whose fingers leave. `DmCompletedArgs::is_cancelled` (`crates/uno-element/src/direct_manipulation.rs`) now tells the presenter, and two more cases of `a_pinch_without_speed_stands` hold it. Both were red without it.
- No real finger and no browser with touch was used.

## For the next plans

- **13-09:** a ScrollViewer with `ZoomSnapPoints` 1, 2, 4 and `ZoomSnapPointsType` Mandatory shows both parts on one page. Fill the list in markup with `<x:Double>` items.
- **13-10, what to feel:**
  - Spread two fingers fast and lift both: the zoom goes on and slows down. At 500 px/s and 200 px distance it grows by about 40 percent. Very fast pinches go far, to the limit most of the time.
  - The fingers should leave at almost the same time. When the last one stays on the glass and moves on for three movements or more, the content coasts with it and the zoom stands. If the glide seems to fail now and then under real fingers, this is the first place to look: `pans` in `start_coast`.
  - Close to a limit the glide is slow, because the same curve is scaled to the short way. Look whether it seems to creep.
  - With mandatory points a slow pinch goes to its point in a quarter of a second, and a fast one glides there.
  - Ctrl and the wheel do not go to a point.

## Self-Check: PASSED

- All files of `key-files` exist, and every changed file is named there.
- The commits of the table are ancestors of HEAD.
- The two commands of the plan that ask for one test by its exact name pass.
- The numbers of the tables were read from the logs of the runs.
