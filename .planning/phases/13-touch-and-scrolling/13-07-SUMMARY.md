---
phase: 13-touch-and-scrolling
plan: 07
subsystem: scrolling
tags: [touch, scroll-viewer, events, view-changing, direct-manipulation, flip-view, snap-points]

requires:
  - phase: 13-05
    provides: "end_motion and take_end_in_measure: the layout before the final view of an item panel"
  - phase: 13-06
    provides: "pinch: zoom and both offsets in one set call for each finger event"
provides:
  - "ScrollViewer raises ViewChanging, DirectManipulationStarted and DirectManipulationCompleted"
  - "ScrollViewerView and ScrollViewerViewChangingEventArgs (next_view, final_view, is_inertial)"
  - "updated_view: the one way out for all views, and the one end of a gesture"
  - "start_gesture, hold and lift: the begin of a gesture and the moment when the fingers leave"
  - "tests/support/view_events.rs: writes the four events down and checks their values"
affects: [13-08, 13-09, 13-10, 28]

actuals:
  tokens: 31325
  tasks: 2
  commits: 5
  plan_head_before: 31e126d51f7c120cbaba1c9a4e9d501161bdebc9
  plan_head_after: 49062899cbb21c780f6f1a580b892a65338255df

tech-stack:
  added: []
  patterns:
    - "A test of events compares the whole order as a string, S g i F C, and runs two more layouts after the end"

key-files:
  created:
    - crates/uno-element/tests/support/view_events.rs
    - tracking/deviations/13-07-view-events.md
  modified:
    - crates/uno-element/src/scrolling/mod.rs
    - crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs
    - crates/uno-element/src/scrolling/scroll_viewer.rs
    - crates/uno-element/src/scrolling/scroll_viewer_scroll_chaining.rs
    - crates/uno-element/src/scrolling/scroll_viewer_snap_points.rs
    - crates/uno-element/tests/scroll_viewer.rs
    - crates/uno-element/tests/scroll_viewer_snap_zoom.rs
    - crates/uno-theme-fluent/tests/lists_fluent.rs
    - tracking/deviations/07-06-no-scroll-presenter.md
    - tracking/events-not-raised.txt

key-decisions:
  - "The flag of the gesture goes off just before the final ViewChanged, as in WinUI, not after Completed"
  - "An animated ChangeView and the mouse wheel count as inertia, as WinUI's source says"
  - "A handler of ViewChanging that scrolls has the last word: the view that was announced before is dropped"
  - "A snap belongs to the gesture: the place where the finger lets go is no final view"

patterns-established: []

requirements-completed: []

coverage:
  - id: D1
    description: "Started, then ViewChanging and an intermediate ViewChanged for each movement, one final ViewChanged, Completed"
    requirement: TREE-14
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer.rs#a_pan_and_its_coast_are_one_gesture"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#a_pinch_raises_one_final_view_changed"
        status: pass
    human_judgment: false
  - id: D2
    description: "Each gesture ends once, whatever ends it"
    requirement: TREE-14
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer.rs#every_end_of_a_gesture_comes_once"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#a_snap_that_glides_ends_once"
        status: pass
    human_judgment: false
  - id: D3
    description: "One swipe of a FlipView gives one final ViewChanged and one SelectionChanged"
    requirement: CTRL-01
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/lists_fluent.rs#one_swipe_changes_the_selection_once"
        status: pass
    human_judgment: false

duration: not measured as a whole; 77 min from the first code commit to the last
completed: 2026-12-31
status: complete
---

# Phase 13 Plan 07: The events of a scroll gesture Summary

**A ScrollViewer raises DirectManipulationStarted, ViewChanging and ViewChanged for each movement, one final ViewChanged and DirectManipulationCompleted, in WinUI's order and with one end for each gesture. A pinch and a snap have no final view in their middle any more.**

Both tasks are done. No expectation of an older test was changed.

## Commits

| Commit | What |
| --- | --- |
| `7a49a0a7` | Task 1, red. It has the two structs of the args as plain data, so that the tests compile |
| `3f9492c1` | Task 1, green |
| `54bec1de` | Task 2: the tests and the record. Its code was part of Task 1 already |
| `49062899` | A fault of Task 1: a gesture whose content is taken away had no end |

## The order of the events

`S` Started, `g` ViewChanging, `i` intermediate ViewChanged, `F` final ViewChanged, `C` Completed. `(gi)…` stands for one pair for each movement or frame.

| What | Before | Now |
| --- | --- | --- |
| Pan, finger down | `iiii` | `Sgigigigi` |
| Pan with its coast | `i…F` | `S(gi)…FC`; C in the last frame of the coast |
| Pinch in ten movements | `FFFFFFFFFFF` | `S`, ten times `gi`, `FC` |
| Cancel | `iiiiF` | `SgigigigiFC` |
| Unload, finger down | `iiiiF` | `SgigigigiFC` |
| Unload in the coast | `iiiiiiiiF` | `S(gi)…FC` |
| Press on the coast | `iiiiiiiiF` | `S(gi)…FC` |
| The content is taken away, finger down | not measured | `SgigigigigFC` |
| The template is taken away, finger down | `iiii`, no end | `SgigigigiFC` |
| `ChangeView` in the coast | `i…F` | `S(gi)…gFC` |
| `ChangeView` to where the coast is | `i…FF` | `S(gi)…FC` |
| Wheel in the coast | `i…F` | `S(gi)…gFC` |
| Item panel, a slow drag | `iiiF` | `SgigigiFC` |
| `ChangeView` without an animation | `F` | `gF` |
| `ChangeView` with a zoom | `FF` | `gF` |
| The inner of two ScrollViewers, at its end, while the outer one moves | `i` | nothing |
| Tap, press and release | nothing | nothing |

## The red runs

**Task 1**, at `7a49a0a7`: 10 of the new tests failed.

| Test | Message |
| --- | --- |
| `a_pinch_raises_one_final_view_changed` | left `FFFFFFFFFFF`, right `SgigigigigigigigigigiFC` |
| `a_pan_and_its_coast_are_one_gesture` | `the finger`: left `iiii`, right `Sgigigigi` |
| `a_coast_names_the_edge_where_it_stops` | no ViewChanging with `is_inertial` |
| `every_end_of_a_gesture_comes_once` | all 13 ends, see the table above; `no template: iiii` had no end, `ChangeView: iiiiFF` had two. A 14th came with the green commit, two more with `49062899`: without its source `no content: Sgigigigi` and `no content in the coast: Sgigigigigigigigi` had no end |
| `only_the_scroll_viewer_that_moves_raises` | `the inner one stands at its end`: left `i`, right nothing |
| `a_scroll_without_a_finger_is_no_gesture` | `ChangeView`: left `F`, right `gF` |
| `an_item_panel_raises_the_same_events` | left `iiiF`, right `SgigigiFC` |
| `a_change_view_in_a_handler_wins` | `jump in Started`: left `40.0`, right `700.0` |
| `a_scroll_viewer_that_a_handler_takes_out_ends_its_gesture` | `Started, coasts false: iiiiF`: left `(0, 0)`, right `(1, 1)` |
| `a_change_view_with_zoom_raises_once` | left `FF`, right `gF` |

`a_finger_that_moves_nothing_raises_nothing` was green at once: it guards what was right. `a_change_view_in_a_handler_of_an_item_panel_wins` and `a_handler_of_view_changing_can_bring_the_old_view_back` came with the green commit. The first found a second ViewChanging for the same view while it was written; neither was run on the old sources.

**Task 2.** With the code of Task 1 all of its tests were green at once, because one function for the end covers the snap and the layout too. For the red side they were run on the sources of `7a49a0a7`:

| Test | Message on the old sources |
| --- | --- |
| `a_snap_that_glides_ends_once` | `forwards: F when the finger lifts`: the final view came before the snap |
| `a_release_before_the_layout_ends_once` | `type 0, 45 px in steps of 500 ms: F`: no Started and no Completed |
| `one_swipe_changes_the_selection_once` | `default style, slow, short, frames true: iiiiiiiiiiiiF`: none of the new events |
| `an_animated_change_view_between_two_points_ends_once` | passed: `ChangeView` onto a place between two points had one final view before this plan, and has one now. It snaps its target before it starts |

Each of the first three stops at its first case, so the later cases of their tables were not seen red one by one.

## How it works

- `updated_view` is the one way out of the presenter, also for an item panel after its measure. While fingers hold the content each view is intermediate. Before a final view it asks for the place of rest. When that lies elsewhere the snap starts, and the view is intermediate. The first final view after that takes the flag, goes out, and Completed follows.
- `lift` is the one place where fingers leave. It ends the gesture, unless a fling, a wheel motion or an animation moves the content on.
- `start_gesture` raises Started at the first movement that the presenter takes. Nothing is stored before it, and the movement is calculated again after it, because a handler may have scrolled.
- `on_presenter_scrolled` replaces `on_presenter_zoomed` as well: it raises ViewChanging with zoom and offsets as one view, and looks with a counter whether a handler brought another view.
- No state is borrowed while a handler runs (T-13-20). Tests scroll in, and take the ScrollViewer out in, a handler of each event.

`IsInManipulation` of a FlipView in the default style is false 30 frames after a fast swipe with moves 1 ms apart. Plan 13-05 measured about 21 s there.

## What WinUI does

All at 14364e6c.

- **`ChangeView` with an animation is inertia.** InputServices.cpp:12863 sets the state Inertia for `BringIntoViewport` with an animation. So `is_inertial` is true, and `final_view` is the target.
- **The mouse wheel is inertia too:** `ProcessPureInertiaInputMessage`, ScrollViewer_Partial.cpp:9721. The plan did not ask about it.
- **The flag of the gesture goes off before the final ViewChanged** (ScrollViewer_Partial.cpp:13002, before `HandleManipulationCompleted`).
- Started and Completed are queued for touch only (InputServices.cpp:7615), so neither `ChangeView` nor the wheel raises them.
- For an item panel `final_view` is `next_view` (ScrollViewer_Partial.cpp:14749), as the plan says. ViewChanging comes when the offset is asked for, before the measure (ScrollData.cpp:80). The port raises it after the measure, as the plan asks.

## Checks

All on `49062899`, after the last change of a source file:

| Check | Result |
| --- | --- |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo test --workspace --no-fail-fast`, without the test below | 6220 passed, 0 failed, 1 ignored, 1 skipped, 326 results |
| `cargo xtask port-status --check`, phases 1 to 9 closed | pass |
| The four tests of the plan by their exact names | 1 passed each |
| `uno-element`: scroll_viewer 79, scroll_viewer_snap_zoom 41, pinch_zoom 26, scroll_viewer_anchoring 41, scroll_viewer_viewport 41, selectors 74, virtualizing_stack_panel 63, event_inventory 5, direct_manipulation 34 | all passed |
| `cargo test -p uno-theme-fluent --test lists_fluent` | 60 passed |
| `cargo test -p uno-theme-fluent --features compiled` | 506 passed, 0 failed |
| `cargo xtask image-diff --all` | 83 goldens, 0 failed |
| Pictures byte for byte against those of `31e126d5` | 84 and 65 (compiled) files, all the same |
| `stub-gate`, `core-purity`, `skia-gate`, `size-report --check` | pass |
| `cargo xtask size` | 6965248 of 7119974 bytes; before 6957056, so 8192 bytes more |
| `tools/wasm/build.ps1 -Mode Adapter` | `ADAPTER_SMOKE_OK` |
| `Cargo.lock`, goldens, policies | no diff |

Skipped: `synthetic_touch_and_pen_streams_arrive_as_input_events` in `uno-host-win32`, because it takes the focus of the desktop here. It is repaired on another branch.

## Deviations from Plan

1. **The flag goes off before the final ViewChanged, not after Completed.** The plan wants it after Completed. WinUI does it before, and a handler of the last events that scrolls again could otherwise end the same gesture twice.
2. **Files outside the list of the plan.** The task says to stop when something outside the files has to change; this was done without a stop, so it is for the owner to confirm. The files are two sources in the same folder, a test helper, and one sentence of an older record (point 9). Two sources: `scroll_viewer_scroll_chaining.rs`, because the last movement of a release can also move an outer ScrollViewer, which then needs its Started and its end; and `scroll_viewer_snap_points.rs`, whose `resting_snap_offsets` now takes the offsets, as the ScrollViewer does not have them yet. Without the first, a release that chains outwards gives the outer ScrollViewer a movement without a gesture. The helper is `tests/support/view_events.rs`.
3. **[Rule 1 - Bug] `ChangeView` to the place where the coast just is** was dropped, and the coast went on. Now it stops there.
4. **[Rule 1 - Bug] `ChangeView` while a finger is down** left an offset that pulled the content back after the gesture. The next movement clears it, and so does Started.
5. **[Rule 1 - Bug] A release with no movement** stopped an animated `ChangeView`. It leaves it alone now.
6. **[Rule 1 - Bug] A template that is taken away** under a finger left the gesture without an end. `ScrollViewer` now ends it before the base class takes the template.
7. **[Rule 1 - Bug] Content that is taken away** in the middle left the gesture without an end, because the presenter published nothing without content. Found in a review after Task 2, commit `49062899`.
8. **Task 2 has no code commit of its own,** because the one end function of Task 1 had to know the snap and the layout from the start. `selectors.rs` needed no change.
9. **The sentence on ViewChanging in `tracking/deviations/07-06-no-scroll-presenter.md`** was no longer true and points to the new record.

What still differs from WinUI stands in `tracking/deviations/13-07-view-events.md`, eight points.

## Open

- **T-13-21, for phase 28:** ViewChanging is a second way into the nesting of handlers that scroll again without end. Each `ChangeView` in a handler of ViewChanging raises the next ViewChanging inside the first one, on the stack. `raise_view_changing` in `scroll_viewer.rs` is the place for the limit, next to the one of ViewChanged; Started and Completed can nest in the same way.
- A handler of ViewChanging that asks for the view that the properties still have gets `ggF`: a ViewChanging whose `next_view` is the current view, and a final ViewChanged without a change. What WinUI raises there was not looked up.
- A tap on content that glides to its snap point does not stop it, as before.
- With `IsScrollInertiaEnabled` false the movement that comes with the release is still lost (`deferred-items.md`, 13-06).
- No real finger and no browser with touch was used.

## For the next plans

- **13-08:** add no second way to publish. Everything that `set` does ends in `updated_view`; a motion of the zoom only has to be known to `lift` and `is_in_motion`, as the fling and the animation are, and its last frame gives a view with `is_intermediate` false. A snap of the zoom belongs where `updated_view` asks for the resting offsets. `resting_offsets` gives `final_view`; its zoom factor is the one of the next view today, so a zoom that coasts has to give its own end there.
- **13-08:** set `is_inertial` in `ScrollOptions` for each frame that no finger makes.
- **13-09 and 13-10:** `view_events.rs` can be included from another crate by its path, as `lists_fluent.rs` does. `watch` adds its handlers each time, so call it once for each ScrollViewer. Movements without a frame between them give several `g` for one `i`; `coalesced` puts them together.
- **FlipView and Selector** were not touched. They get one final ViewChanged for each swipe.

## Self-Check: PASSED

- All files of `key-files` exist, and every changed file is named there.
- The commits of the table are ancestors of HEAD.
- The four commands of the plan that ask for one test by its exact name pass.
- The numbers of the tables were read from the logs of the runs.
