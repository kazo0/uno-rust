---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 40
subsystem: ui
tags: [scrolling, scroll-viewer, direct-manipulation, fling, keyboard, change-view, layt-05, ctrl-01]
status: complete

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-06 managed ScrollViewer and wheel, 07-13 direct-manipulation seam, 07-11 CompositionTarget.Rendering, 07-17 ScrollBar
provides:
  - Touch drag and fling for ScrollViewer through the 07-13 DM seam (ScrollFlingSimulation, ScrollVelocityTracker) on Rendering pump time
  - Animated ChangeView (quartic ease-out, 1.4 ms/px within [175, 475] ms) as a Rendering frame driver
  - ScrollViewer.ChangeView (both overloads), ScrollToHorizontal/VerticalOffset, InvalidateScrollInfo, non-finite rejection
  - Keyboard scrolling (OnKeyDown + HandleKeyDownForXYNavigation), ScrollBar.Scroll -> ChangeView, TrimOverscroll
  - Presenter unload stop/publish for wheel and fling; IsInManipulation; TemplatedParentHandlesScrolling
affects: [07-19 snap/zoom, 07-25 anchoring/chaining/intents, 07-18 viewport/BringIntoView, 08-15 NavigationView]

tech-stack:
  added: []
  patterns:
    - "Every presenter frame driver (wheel, fling, animated scroll) is a Rendering subscription held only while it runs; one thread-local address registry maps the handler ctx back to the presenter"
    - "The ScrollViewer owns the presenter's DmHandlerId and unregisters it on re-template and drop"

key-files:
  created:
    - crates/uno-element/src/scrolling/scroll_fling_simulation.rs
    - crates/uno-element/src/scrolling/scroll_velocity_tracker.rs
    - crates/uno-element/src/scrolling/scroll_viewer_managed.rs
    - crates/uno-element/src/scrolling/scroll_viewer_mux_internal.rs
  modified:
    - crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs
    - crates/uno-element/src/scrolling/scroll_viewer.rs
    - crates/uno-element/src/scrolling/mod.rs
    - crates/uno-element/src/scroll_content_presenter.rs
    - crates/uno-element/src/direct_manipulation.rs
    - crates/uno-element/tests/scroll_viewer.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.Manipulations.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs.json

key-decisions:
  - "ChangeView to an offset past Scrollable clamps and returns false: Uno's presenter Set reports success = (target == requested). This contradicts the plan's flagged assumption (clamp and return success); the port follows Uno and pins it in change_view_clamps_to_the_scrollable_range"
  - "DirectManipulationStarted/Completed and ViewChanging are not raised: Uno's managed ScrollViewer raises none of them"
  - "No Space/Shift+Space scrolling: Uno's ScrollViewer.OnKeyDown has no Space case"
  - "DM args carry the input timestamp (timestamp_us) so the velocity fit uses input time, not dispatch time"
  - "A fling outlives a recogniser coast that completes first (the seam cannot stretch the processor's deceleration as Uno does)"
  - "A press over a coasting fling stops it in on_starting and publishes the final offset at once (no OnInertiaInterrupted in the seam)"

requirements-completed: [LAYT-05, CTRL-01]

estimate:
  tokens: 100000
actuals:
  tokens: 30512
  tasks: 3
  commits: 3
plan_head_before: e62c59425ae104a32aba090913b086aba32adcf9
plan_head_after: c958597c2133c21c63574dcc338df23dc3e1d42b

coverage:
  - id: D1
    description: "A finger drag through window_input moves VerticalOffset by the travel past the 10 px start threshold; a fast flick coasts on Rendering pump time to ScrollableHeight and its subscription ends"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer.rs#tracer_touch_drag_scrolls_and_flick_coasts_to_the_extent"
        status: pass
    human_judgment: false
  - id: D2
    description: "Keyboard End/Home/PageDown and arrows, ChangeView clamp, disableAnimation in one step, NaN/inf rejected, animated ChangeView on pump time"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "cargo test -p uno-element --test scroll_viewer (56 tests)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Given_ScrollViewer 56/71 ported (35 by this plan); every awaiting:07-40 row ported or re-tagged with a body-grounded reason"
    requirement: LAYT-05
    verification:
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 07-40 (exit 0)"
        status: pass
    human_judgment: false

duration: ~3h (including a usage-limit pause)
completed: 2026-12-19
---

# Phase 07 Plan 40: ScrollViewer drag, inertia, keyboard and ChangeView Summary

**I connected the ScrollViewer's managed presenter to the 07-13 direct-manipulation seam. A touch drag now moves the offsets, and a flick launches Uno's OverScroller-spline fling, using a velocity fitted by `ScrollVelocityTracker`. The fling advances on `CompositionTarget.Rendering` pump time. I also added animated `ChangeView` as a Rendering frame driver, the `ChangeView`/`ScrollTo*` API (non-finite arguments are rejected), keyboard scrolling with XY-navigation focus checks, `ScrollBar.Scroll` handling, overscroll trimming and the unload stop. Wheel, drag, keyboard and touch inertia now all go through `window_input` and the DM seam.**

## Task Commits

1. **Task 1 (tracer): drag and touch inertia through the DM seam:** `9f551aa` (feat). Tracer gate: `<verify>` was re-run after the commit and passed before expanding.
2. **Task 2: keyboard scrolling and ChangeView:** `e6bf63b` (feat)
3. **Task 3: ported rows:** `c958597` (test)

## Accomplishments

- **`scroll_content_presenter_managed.rs`** now ports Uno's `IDirectManipulationHandler` on the presenter:
  - It accepts touch and pen only.
  - It honours the scroll modes, rails, `IsScrollInertiaEnabled` and the scroll-chaining remainder.
  - It ports `StartFling`/`OnFlingFrame`, the animated `Update` branch, `OnUnloaded` and `IsInMotion`.
- **`scroll_fling_simulation.rs`** (exact port, desktop 96 px/in non-Apple curve) and **`scroll_velocity_tracker.rs`** (quadratic least-squares fit).
- **`scroll_viewer.rs`** adds:
  - `change_view`/`change_view_with_animation`, `scroll_to_*`, `invalidate_scroll_info` and the stored zoom request.
  - `OnKeyDown` and `HandleKeyDownForXYNavigation`.
  - ScrollBar `Scroll` handlers, `TrimOverscroll` on viewport change and the content `SizeChanged` subscription.
  - Validation that rejects non-finite Min/MaxZoomFactor.
- **`scroll_viewer_managed.rs`** (`ChangeViewNative`, `TrimOverscroll`) and **`scroll_viewer_mux_internal.rs`** (`IsInManipulation`, `TemplatedParentHandlesScrolling`).
- **Tests:** 56 integration tests in `tests/scroll_viewer.rs`, plus 3 fling unit rows, 2 tracker tests and 1 trim test in the library.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The DM args had no input timestamp**
- **Found during:** Task 1
- **Issue:** The velocity tracker needs the input time of each sample.
- **Fix:** Added `timestamp_us` to `DmDeltaArgs` and `DmInertiaStartingArgs`. These record `Manipulation.CurrentTimestampInMicroseconds`, taken from the last sample fed to the recogniser.
- **Files modified:** `direct_manipulation.rs`
- **Commit:** 9f551aa

**2. [Rule 1 - Bug] Content with no background could not be touch-scrolled**
- **Found during:** Task 3
- **Issue:** The presenter inherited ContentPresenter's brush-only hit test, so content with no background did not respond to touch.
- **Fix:** Ported `ScrollContentPresenter.HitTest => true`.
- **Files modified:** `scroll_content_presenter.rs`
- **Commit:** c958597

**3. [Rule 1 - Bug] The extent went stale when the content grew**
- **Found during:** Task 3
- **Issue:** A content resize never re-arranged the ScrollViewer, so `ExtentHeight`/`ScrollableHeight` kept their old values.
- **Fix:** Ported `UpdateSizeChangedSubscription`.
- **Files modified:** `scroll_viewer.rs`
- **Commit:** c958597

**4. [Rule 1 - Bug] The XY-navigation search covered the wrong tree**
- **Found during:** Task 3
- **Issue:** The search root read the presenter's `ContentControl.Content` (not set) instead of the `ContentPresenter.Content`. The search therefore scanned the whole tree and found the ScrollViewer itself as a focus candidate.
- **Fix:** The search root is now the presenter's content.
- **Files modified:** `scroll_viewer.rs`
- **Commit:** c958597

### Plan text and scope notes

- **ChangeView return value:** an offset past `Scrollable` returns `false`, as Uno does. This contradicts the plan's flagged assumption.
- **Events not raised:** `DirectManipulationStarted`/`Completed` and `ViewChanging` are never raised, because Uno raises none of them.
- **No Space scrolling:** Space and Shift+Space are not handled, because Uno's ScrollViewer does not handle them.
- **Start threshold:** the tracer drags 110 px to scroll 100 px. The 10 px touch start threshold is absorbed rather than replayed, as in Uno (#20473 and the upstream `When_ScrollViewer_Touch_Scrolled`).
- **`scroll_viewer_managed.rs`:** this file landed in the Task 2 commit, not Task 1, so that each commit builds without dead-code warnings.
- **Re-tagged rows:**
  - `When_Key_Press_Can/Cannot/Must_Scroll` go to 08-15, because they need NavigationView.
  - `When_Tap_During_Fling_Then_It_Stops_And_Is_Not_Delivered` goes to 07-25, because swallowing the press needs the seam to resume an inertial manipulation.
  - The Manipulations pinch row goes to 07-19 (multi-contact DM and pinch zoom).
  - The Flyout presenter row goes to 08-01 (Fluent corpus in a flyout test, plus ApplicationView bounds).
- **Seam limits (07-13 four callbacks):**
  - A press during a fling stops the fling but is still routed to the element under the finger.
  - The recogniser's own coast keeps ticking (and requesting frames) until it expires after the fling ends.
  - The tracker is not reset when the contact count changes, because a DM is single-contact here.
- **ponytail:** the first fling or animation frame is anchored one nominal 60 Hz interval back. Use the host frame interval once the frame clock exposes one.

**Total deviations:** 4 auto-fixed (1 blocking, 3 bugs), plus the plan-text and scope notes above.

## Deferred

- To 07-19: snap points in `OnInertiaStarting`, zoom (applying the stored `ChangeView` zoom, Ctrl+/- and Ctrl+wheel, pinch).
- To 07-25: offset intents (`ClearOffsetIntents`, `RecomputeOffsetsFromIntent`), constant-velocity pan and the tap-swallow row.
- To 07-18: the effective-viewport update on scroll.
- Not ported: Uno's lazy scroll bar materialization, and the scroll indicator and separator visual states. The bars are attached when the template is applied.

## Known Stubs

None.

## Threat Flags

None. T-07-08: `ChangeView` and `ScrollTo*` reject NaN and infinity with `PropertyError::InvalidValue`, and `validate_set` rejects non-finite Min/MaxZoomFactor (`change_view_rejects_non_finite_arguments`); offsets are clamped to `[0, Scrollable]`. T-07-43: the fling clamps its launch velocity at 5000 px/s and its position at the extent, stops when both axes settle, and unsubscribes from Rendering on its last frame or on unload. The tracer and `when_unloaded_mid_fling_then_frame_driver_is_released` both check this. T-07-SC: no packages were installed.

## Verification

- `cargo test -p uno-element`: 1,960 passed, 0 failed. This includes `scroll_viewer` (56), `direct_manipulation` (7), `keyboard` (15) and `flyout`.
- `cargo test -p uno-theme-fluent`: 20 passed.
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean.
- `cargo xtask stub-gate`, `cargo xtask core-purity` and `cargo xtask port-status --check --closed-phase 07-40`: all exit 0.
- Acceptance checks:
  - `register_direct_manipulation_handler` appears in `scroll_content_presenter_managed.rs`.
  - `ScrollFlingSimulation.cs` appears in `scroll_fling_simulation.rs`.
  - `fn change_view` appears in `scroll_viewer.rs`.
  - `awaiting:07-40` appears 0 times in `Given_ScrollViewer.cs.json`.
  - `-- --list` lists 56 tests.

## Self-Check: PASSED

- Created files exist: scroll_fling_simulation.rs, scroll_velocity_tracker.rs, scroll_viewer_managed.rs, scroll_viewer_mux_internal.rs.
- Commits 9f551aa, e6bf63b and c958597 are ancestors of HEAD (`git rev-list --count e62c594..HEAD` = 3 before this SUMMARY).
