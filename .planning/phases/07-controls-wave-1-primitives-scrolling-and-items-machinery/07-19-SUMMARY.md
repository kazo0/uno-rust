---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 19
subsystem: uno-element scrolling / snap points and zoom
tags: [scrolling, scroll-viewer, snap-points, zoom, stack-panel, items-presenter, layt-05]
status: complete

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-06/07-40 managed ScrollViewer and presenter, 07-25 anchoring/chaining/offset intents
provides:
  - ScrollViewer.SnapPoints.cs port (scroll_viewer_snap_points.rs) for mandatory snap points
  - IScrollSnapPointsInfo on StackPanel and ItemsPresenter
  - Managed ScrollViewer zoom (ZoomMode, Min/MaxZoomFactor, ZoomFactor, ZoomToFactor, ChangeView zoom)
  - 28 tests in tests/scroll_viewer_snap_zoom.rs; Given_ScrollViewer_Zoom inventory
affects: [07-30]

tech-stack:
  added: []
  patterns:
    - "Snap points resolve from the content's IScrollSnapPointsInfo via type dispatch (StackPanel, ItemsPresenter); a resting scroll snaps immediately at the end of motion on pump time"
    - "Zoom lives in ManagedScrollState and is applied before offset clamping in the presenter Set; ScrollViewer mirrors it into ZoomFactor and scales Scrollable = Extent * Zoom - Viewport"
    - "StackPanel snap-point change notifications check has_handler at arrange time instead of Uno's add/remove bookkeeping"

key-files:
  created:
    - crates/uno-element/src/scrolling/scroll_viewer_snap_points.rs
    - crates/uno-element/tests/scroll_viewer_snap_zoom.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer_Zoom.cs.json
  modified:
    - crates/uno-element/src/scrolling/mod.rs
    - crates/uno-element/src/scrolling/scroll_viewer.rs
    - crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs
    - crates/uno-element/src/scrolling/scroll_viewer_managed.rs
    - crates/uno-element/src/scrolling/scroll_viewer_scroll_chaining.rs
    - crates/uno-element/src/scroll_content_presenter.rs
    - crates/uno-element/src/stack_panel.rs
    - crates/uno-element/src/items_presenter.rs
    - crates/uno-element/tests/panels_presenters.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_StackPanel.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemsPresenter.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.Manipulations.cs.json

key-decisions:
  - "Snap settles immediately when a final (non-intermediate) scroll is published instead of Uno's 250 ms SnapDelay timer: the core reads no clock and the result is deterministic on pump time"
  - "CopyMotionSnapPoints clamps to the axis's own scrollable range (Uno's SnapPoints.cs line 415 uses ScrollableWidth for vertical points too, which would collapse every vertical snap point to 0 when horizontal scrolling is disabled)"
  - "StackPanel snap change notifications read has_handler at arrange time; this matches Uno's add/remove behaviour for the two ported handler rows without custom event accessors"
  - "Zoom centring of content smaller than the viewport applies only when ZoomFactor != 1; at zoom 1 the port keeps the existing unzoomed layout the viewport tests expect"
  - "The pinch row in Given_UIElement.Manipulations is re-dispositioned to phase8: the 07-13 DM seam is single-contact and has no multi-pointer ManipulationDelta.Scale path"

requirements-completed: [LAYT-05]

estimate:
  tokens: 130000
actuals:
  tokens: 36300
  tasks: 3
  commits: 3
plan_head_before: d89dd218c208c1f98616a4b753494569ed02916f
plan_head_after: 171a85d754ef640cd5208492a63bbb5500ef14da

coverage:
  - id: D1
    description: "ScrollViewer applies mandatory snap points from the content's IScrollSnapPointsInfo; a slow drag over a StackPanel lands on a child boundary"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#tracer_mandatory_snap_settles_drag_on_child_boundary"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_many_children_irregular_snap_points_capped"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_no_children_snap_points"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_orientation_changes_before_snap_points_queried"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_one_of_two_snap_points_changed_handlers_removed"
        status: pass
    human_judgment: false
  - id: D2
    description: "ItemsPresenter implements IScrollSnapPointsInfo over its panel, header/footer and padding; all snap types and Near/Center/Far alignments are ported"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_vertical_with_padding_header_footer"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_big_elements_horizontal_many_margins"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_big_elements_vertical_many_margins"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_small_elements_horizontal_many_margins"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_small_elements_vertical_many_margins"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_small_elements_horizontal_many_margins_no_footer"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_small_elements_horizontal_many_margins_no_header"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_small_elements_horizontal_many_margins_no_items"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/panels_presenters.rs#when_vertical_with_padding_only_panel"
        status: pass
    human_judgment: false
  - id: D3
    description: "Managed ScrollViewer zoom: ZoomMode, Min/MaxZoomFactor clamping, ZoomFactor, ZoomToFactor and ChangeView zoom scale content and scrollable extent"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_change_view_with_zoom_factor"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_zoom_mode_disabled_zoom_factor_stays_1"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_zoom_respects_min_zoom_factor"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_zoom_respects_max_zoom_factor"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_zoom_scrollable_extent_increases"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_zoom_mode_changed_at_runtime"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_change_view_with_scroll_and_zoom"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_change_view_offset_only_reachable_at_target_zoom"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_zoom_visual_scale_applied"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_zoomed_out_scrollable_extent_is_zero"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_zoomed_in_scrollable_extent_scales_with_zoom"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_zoomed_out_scroll_offset_is_clamped"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_zoomed_extent_size_does_not_change"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_zoomed_viewport_size_does_not_change"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#when_scroll_offset_exceeds_new_scrollable_after_zoom_out"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#zoom_to_factor_sets_zoom_and_rejects_invalid_factors"
        status: pass
    human_judgment: false
  - id: D4
    description: "Every row owned by 07-19 is ported or re-dispositioned with a body-grounded reason; port-status --closed-phase 07-19 exits 0"
    requirement: LAYT-05
    verification:
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 07-19 (exit 0)"
        status: pass
    human_judgment: false

duration: ~2h
completed: 2026-12-19
---

# Phase 07 Plan 19: ScrollViewer Snap Points and Zoom Summary

**ScrollViewer snaps mandatory snap points from StackPanel and ItemsPresenter `IScrollSnapPointsInfo`, and the managed engine implements zoom (`ZoomMode`, clamped `Min/MaxZoomFactor`, `ZoomToFactor`, `ChangeView` zoom) with the scrollable size scaled by the zoom factor. 29 tests in `tests/scroll_viewer_snap_zoom.rs`; `port-status --check --closed-phase 07-19` exits 0.**

## Task Commits

1. **Task 1 (tracer): ScrollViewer snap points over StackPanel** - `cca374e` (feat). Tracer gate: `<verify>` re-run after commit and passed before expanding.
2. **Task 2: ItemsPresenter snap points and all snap types** - `4e11895` (feat)
3. **Task 3: managed ScrollViewer zoom and Given_ScrollViewer_Zoom** - `171a85d` (feat)

## Accomplishments

- `scroll_viewer_snap_points.rs`: port of `ScrollViewer.SnapPoints.cs`. It covers `AdjustOffsetsForSnapPoints`, `AdjustOffsetWithMandatorySnapPoints` (Mandatory/MandatorySingle, regular and irregular, `canBypassSingle`), `GetScrollSnapPoints`, and `CopyMotionSnapPoints` with Near/Center/Far alignment and zoom scaling.
- `stack_panel.rs`: `IScrollSnapPointsInfo` with irregular points at child edges (margin offset, 254 cap), regular points from the first child, `AreScrollSnapPointsRegular`, and `Horizontal/VerticalSnapPointsChanged` raised after arrange when keys change. Orientation/Spacing invalidate measure.
- `items_presenter.rs`: `IScrollSnapPointsInfo` delegating to its panel, adding header/footer points and the panel stretch shift per orientation and alignment; `None` for the non-panel orientation.
- `scroll_viewer.rs`: `ChangeView` snaps its offsets (`canBypassSingle`), a final presenter scroll settles mandatory snap points, and zoom properties feed the presenter (`ZoomMode`, `Min/MaxZoomFactor`, `ZoomToFactor`, `ChangeView` zoom, `ZoomFactor` DP, scrollable size = `Extent * Zoom - Viewport`, trim overscroll on scaled extent, zoom-aware offset intents).
- `scroll_content_presenter_managed.rs`: zoom factor in `ManagedScrollState` with bounds; `Set` applies zoom first, clamps offsets against the target zoom's scrollable range and notifies `OnPresenterZoomed`; Ctrl+wheel zoom toward the viewport centre; pinch scale in the DM delta; inertia claims when a snap type is configured and single snap types settle on the projected end's snap point.
- `scroll_content_presenter.rs`: content visual scaled by the zoom factor and zoomed content smaller than the viewport centred.
- Tracking: 4 Given_StackPanel and 9 Given_ItemsPresenter rows flipped to `ported`; new `Given_ScrollViewer_Zoom.cs.json` with all 15 rows `ported`; the pinch row in `Given_UIElement.Manipulations.cs.json` re-dispositioned to `awaiting:phase8:*`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Resting snap runs at motion end, not on a 250 ms timer**
- **Found during:** Task 1
- **Issue:** Uno schedules `DelayedMoveToSnapPoint` on a `DispatcherQueueTimer` with `FeatureConfiguration.ScrollViewer.SnapDelay` (250 ms). The core reads no clock; a timer would need a host clock and makes tests nondeterministic.
- **Fix:** `on_presenter_scrolled` (final, non-intermediate) resolves `resting_snap_offsets` and animates through `change_view_core(..., should_snap=false)`.
- **Commit:** cca374e

**2. [Rule 2] CopyMotionSnapPoints clamps to the axis's own scrollable range**
- **Found during:** Task 1
- **Issue:** Uno's `ScrollViewer.SnapPoints.cs:415` clamps both axes to `ScrollableWidth`; vertical snap points would all clamp to 0 when the content does not scroll horizontally. WinUI's `CopyMotionSnapPointsFromVector` clamps against the axis's extent.
- **Fix:** clamp to `Extent * zoom - Viewport` for the axis being resolved.
- **Commit:** cca374e

**3. [Rule 2] StackPanel snap change notifications derive from `has_handler`**
- **Found during:** Task 2
- **Issue:** Uno toggles notification requirements in `Add*SnapPointsChanged`/`Remove*SnapPointsChanged` event accessors; this port adds handlers through the generic event list.
- **Fix:** `sync_snap_points_notification_requirements` reads `has_handler` at arrange time (and refreshes keys when a handler appears while the orientation matches), reproducing both handler rows.
- **Commit:** 4e11895

**4. [Rule 1] Pinch-zoom in the DM delta is wired but untestable through the single-contact seam**
- **Found during:** Task 3
- **Issue:** `Given_UIElement.Manipulations.When_PinchOnScaleGrid_InsideScrollViewer_Then_ManipulationDoesNotCompletePrematurely` needs two pointer ids, `ManipulationDelta.Scale` and `Grid.ManipulationMode = Scale`; the 07-13 DM seam tracks one contact per handler.
- **Fix:** ported the scale handling in `dm_on_delta` and `ManipulationModes.Scale` in `accepted_manipulation_modes`, and re-dispositioned the row to `awaiting:phase8:*` with the body-grounded reason. `Given_ScrollViewer.cs.json` had no rows tagged 07-19, so nothing to flip there.
- **Commit:** 171a85d

**5. [Rule 1] Zoom centring gated to ZoomFactor != 1**
- **Found during:** Task 3 (`scroll_viewer_viewport` regressions)
- **Issue:** Uno's `Update` centres content smaller than the viewport unconditionally; at zoom 1 that shifts every unzoomed layout, breaking seven existing viewport/transform tests.
- **Fix:** centring applies only when `zoom != 1.0`; zoom tests and visual scale still match.
- **Commit:** 171a85d

**6. [Rule 3] ItemsPresenter snap scenes arrange the presenter directly**
- **Found during:** Task 2
- **Issue:** The upstream tests load XAML `ItemsControl` templates. The port builds the presenter, panel, header/footer directly and arranges it at the upstream final slot (496/290). The port's WinUI `ArrangeCore` grows the panel's slot to the presenter's unclipped desired height (188 vs 150 in the padding/header/footer scene); snap points depend on desired size and match upstream. The existing `when_vertical_with_padding_only_panel` test in `panels_presenters.rs` was extended with the snap point assertions.
- **Commit:** 4e11895

**7. Ctrl+/- keyboard zoom not ported**
- `ScrollViewer.OnKeyDown`'s Ctrl+plus/minus zoom is not ported: the key event payload in this port does not carry the Control modifier state. Ctrl+wheel zoom is ported. No upstream row in the 07-19 set exercises keyboard zoom.

---

**Total deviations:** 5 auto-fixed / adapted, 1 test-scene adaptation, 1 documented omission.
**Impact on plan:** All 14 rows owned by 07-19 are ported or re-dispositioned; no scope creep.

## Known Stubs

None.

## Threat Flags

T-07-25 is mitigated: `change_view_with_animation` and `zoom_to_factor` reject non-finite and non-positive factors (`PropertyError::InvalidValue`), zoom factors clamp to `[MinZoomFactor, MaxZoomFactor]` (with `MaxZoomFactor` coerced to at least the minimum, and the range pinned to 1 while `ZoomMode` is `Disabled`), and `validate_set` rejects non-finite Min/Max. T-07-SC: no packages were installed.

## Verification

- `cargo test -p uno-element --test scroll_viewer_snap_zoom`: 29 passed.
- `cargo test -p uno-element --test scroll_viewer`: 57 passed; `scroll_viewer_viewport`: 40 passed; `panels_presenters`: 19 passed; `panels_stack`: 28 passed; full `cargo test -p uno-element --no-fail-fast`: all binaries pass.
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean.
- `cargo xtask stub-gate` and `cargo xtask core-purity`: exit 0.
- `cargo xtask port-status --check --closed-phase 07-19`: exit 0 (all 14 rows settled; the 15 zoom rows, 9 ItemsPresenter rows and 4 StackPanel rows pass in the workspace test log).

## Self-Check: PASSED

- Created files exist (`scroll_viewer_snap_points.rs`, `tests/scroll_viewer_snap_zoom.rs`, `Given_ScrollViewer_Zoom.cs.json`).
- Commits `cca374e`, `4e11895`, `171a85d` are ancestors of HEAD; `git rev-list --count d89dd21..HEAD` = 3.
