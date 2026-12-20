---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 24
subsystem: ui
tags: [pointer-over, visual-state-manager, content-presenter, brush-paint, pointer-replay, scroll-viewer, toggle-switch, input-manager]
gap_closure: true
status: complete

requires:
  - phase: 08
    provides: 08-23 GetTemplateChild realization; ButtonBase/ToggleSwitch (08-02); managed ScrollViewer and direct manipulation (07)
provides:
  - ContentPresenter records its own chrome (Background, BorderBrush, BorderThickness, CornerRadius, BackgroundSizing) through border::paint_border_box
  - ContentPresenter brush changes invalidate render (brush_paint brush properties)
  - WinUI RequestReplayPreviousPointerUpdate: a ScrollViewer offset change replays the previous pointer message at the end of prepare_frame (500 ms throttle)
  - synthetic_hover_puts_button_in_pointer_over; Given_InputManager When_Scroll_No_Delay_For_VisualState_Update and When_ToggleSwitchToggledInScrollViewer_Then_ScrollStillWorks ported
affects: [08-35 control chrome and golden iteration, 08-26, catalog pointerover golden sheets]

actuals:
  tokens: 9032
  tasks: 2
  commits: 2
plan_head_before: 58706e4eef62c657ad2bacd8c6c004a457e71efb
plan_head_after: b2a3212

tech-stack:
  added: []
  patterns:
    - "An element that paints a BorderVisual-style chrome sets ClassVTable.record to a fn that calls border::paint_border_box with its own brush/thickness/corner properties, and lists its brush properties in brush_paint::brush_properties"
    - "Content that moves under a resting pointer calls input_manager::request_replay_previous_pointer_update; prepare_frame replays at the end of the tick"

key-files:
  created:
    - tracking/deviations/08-24-pointer-replay-and-presenter-chrome.md
  modified:
    - crates/uno-element/src/content_presenter.rs
    - crates/uno-element/src/brush_paint.rs
    - crates/uno-element/src/input_manager.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/scrolling/scroll_viewer.rs
    - crates/uno-element/tests/buttons.rs
    - crates/uno-element/tests/input_rows.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Core/Given_InputManager.cs.json
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/deferred-items.md

key-decisions:
  - "The hover chain itself was correct; the Button pointerover sheet was identical because ContentPresenter (the Fluent Button template root) never drew its chrome. Fixed the chrome draw here (Rule 3, blocking) rather than waiting for 08-35"
  - "Pointer-over after a scroll follows WinUI's RequestReplayPreviousPointerUpdate (Uno Skia has no equivalent and ignores the row); replay is synchronous at the end of prepare_frame, throttled to 500 ms, and skips a pressed or untracked pointer"
  - "When_Scroll_No_Delay uses 6 px code-built Buttons so the literal -50 wheel delta (3.125 px in this port's wheel model) moves Button 2 under the pointer (D-17)"

patterns-established:
  - "ContentPresenter chrome: record + brush_properties + invalidate_render on BorderThickness/CornerRadius/BackgroundSizing"

requirements-completed: [CTRL-02, A11Y-02]

coverage:
  - id: D1
    description: "Synthetic hover puts a Button whose template root is a ContentPresenter into PointerOver and the rendered pixels change"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/buttons.rs#synthetic_hover_puts_button_in_pointer_over"
        status: pass
      - kind: integration
        ref: "cargo test -p catalog --test goldens_catalog; cmp catalog-buttons/flyoutsdialogs pointerover vs normal candidates"
        status: pass
  - id: D2
    description: "Given_InputManager When_Scroll_No_Delay_For_VisualState_Update ported (pointer replay after scroll)"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/input_rows.rs#scrolling_rows::when_scroll_no_delay_for_visual_state_update"
        status: pass
  - id: D3
    description: "Given_InputManager When_ToggleSwitchToggledInScrollViewer_Then_ScrollStillWorks ported"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/input_rows.rs#scrolling_rows::when_toggle_switch_toggled_in_scroll_viewer_then_scroll_still_works"
        status: pass

duration: ~95min
completed: 2026-12-20
---

# Phase 8 Plan 24: Synthetic hover drives ButtonBase PointerOver Summary

**Fluent Button hover now shows: ContentPresenter draws its own Background/Border chrome, so the PointerOver state the input chain already reached is visible. Content scrolled under a resting pointer now updates PointerOver through WinUI's pointer-update replay. Both deferred Given_InputManager pointer rows are ported.**

## Performance

- **Duration:** ~95 min
- **Started:** 2026-12-20T07:22:30Z
- **Completed:** 2026-12-20
- **Tasks:** 2
- **Files modified:** 10

## Accomplishments

- Found where the chain broke, as the plan asked. `Mouse::move_to` -> `window_input` PointerMove -> PointerEntered -> `IsPointerOver` -> `GoToState(PointerOver)` already worked on the catalog `DefaultButton`: the state was `PointerOver`, and `ContentPresenter.Background` switched to `ButtonBackgroundPointerOver`. But 0 pixels changed, because `ContentPresenter` had no `record` hook. The Fluent Button template root never painted its Background or BorderBrush, so the button had no chrome in any state.
- `content_presenter.rs` now records its chrome through `border::paint_border_box`, the same path `Border` and the Panels use (Uno `ContentPresenter.OnBackgroundChanged` -> `BorderHelper`). `brush_paint.rs` lists the ContentPresenter brush properties, so a state or brush change invalidates render.
- Candidates after the fix (`cargo xtask image-diff`, policy unchanged):
  - catalog-buttons-light-ts100-pointerover-100 vs catalog-buttons-light-ts100-100: **2.9579%** differing (before: byte-identical).
  - catalog-flyoutsdialogs-light-ts100-pointerover-100 vs catalog-flyoutsdialogs-light-ts100-100: **0.8271%** (before: identical).
  - Against the Uno references: catalog-buttons-light-ts100-100 is 4.3233% -> **3.2987%**, catalog-buttons-light-ts100-pointerover-100 4.3233% -> **2.9949%**, catalog-flyoutsdialogs-light-ts100-100 **0.9394%**, catalog-flyoutsdialogs-light-ts100-pointerover-100 **0.5237%**.
- `When_Scroll_No_Delay_For_VisualState_Update` failed on the existing engine: after a wheel scroll, Button 1 stayed PointerOver. Ported WinUI's `RequestReplayPreviousPointerUpdate`:
  - ScrollViewer offset changes (`CScrollViewer::OnContentOffsetChanged`) request a replay.
  - `prepare_frame` replays the previous update/down/up message as a pointer update at the end of the tick, at most once per 500 ms (`MIN_POINTER_REPLAY_PERIOD_IN_MS`).
- `When_ToggleSwitchToggledInScrollViewer_Then_ScrollStillWorks` passes on the existing engine with a touch contact that carries the first-button flag (as the Win32 host maps it).

## Task Commits

1. **Task 1: Tracer, hover over the catalog DefaultButton enters PointerOver end to end.** `4d44a8d` (fix)
2. **Task 2: Port the 2 Given_InputManager pointer rows.** `b2a3212` (test, includes the replay engine fix)

## Verification (exact results)

- `cargo test -p uno-element --test buttons`: 68 passed.
- `cargo test -p catalog --test goldens_catalog`: 5 passed.
- `! cmp -s` buttons pointerover/normal candidates: differ. `! cmp -s` flyoutsdialogs pointerover/normal: differ.
- `cargo xtask stub-gate`: exit 0. `cargo xtask core-purity`: exit 0.
- `cargo test -p uno-element --test input_rows`: 8 passed.
- `cargo xtask port-status --check`: exit 0.
- Acceptance checks:
  - `--list | grep -c synthetic_hover_puts_button_in_pointer_over` = 1.
  - `grep -c 'not ported at the Phase 8 close' Given_InputManager.cs.json` = 2 (only the two ProtectedCursor rows are left).
  - `--list | grep -c` for the 2 new rows = 2.
- Regression: all of `cargo test -p uno-element`, `cargo test -p uno-theme-fluent` and `cargo test -p uno-host-headless` pass, and so do `catalog_pages` and `catalog_a11y`.
- The TDD red check: with the ContentPresenter `record` hook removed, `synthetic_hover_puts_button_in_pointer_over` fails at the Normal pixel ([0,0,0,0] vs blue). Without the replay, `when_scroll_no_delay_for_visual_state_update` fails (Button 1 still PointerOver).

## Decisions Made

- I fixed the chrome draw in this plan, not in 08-35. Without it, no Button-derived hover can change pixels, and this plan's verify requires the candidates to differ. I kept the change to the draw path only: record, brush properties and render invalidation. 08-35 keeps the pixel tests, the `When_BorderThickness_Zero` row and the golden iteration.
- The pointer replay follows WinUI. Uno's managed Skia input has no replay and `[Ignore]`s the row on Skia (uno-private#878).
- `goldens_catalog.rs` and `drive_state` are unchanged. Hover still uses only synthetic `Mouse::move_to` (D-03, T-08-29).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] ContentPresenter never drew its chrome**
- **Found during:** Task 1
- **Issue:** The Fluent Button template root is a `ContentPresenter`, which had no `record` hook. Hover changed the state and the brush but no pixels. This defect is G2, which 08-35 owns.
- **Fix:** `content_presenter_record` paints through `border::paint_border_box`. ContentPresenter `Background`/`BorderBrush` are added to `brush_paint::brush_properties`, and the render is invalidated on BorderThickness, CornerRadius and BackgroundSizing changes.
- **Files modified:** crates/uno-element/src/content_presenter.rs, crates/uno-element/src/brush_paint.rs
- **Commit:** 4d44a8d

**2. [Rule 1 - Bug] Pointer over state not recomputed after a scroll**
- **Found during:** Task 2 (`When_Scroll_No_Delay_For_VisualState_Update`)
- **Fix:** Ported WinUI's previous-pointer-update replay (input_manager.rs, composition_target.rs, scroll_viewer.rs). These files are outside the plan's list, but each one owns a step of the replay.
- **Commit:** b2a3212

**3. Test translations (D-17).**
- **When_Scroll_No_Delay_For_VisualState_Update:** the Buttons are 6 px tall code-built templates, so that the literal `Wheel(-50)` (3.125 px in this port's wheel model) moves Button 2 under the pointer.
- **When_ToggleSwitchToggledInScrollViewer_Then_ScrollStillWorks:** the ToggleSwitch uses a code-built template with the SwitchKnobBounds, SwitchKnob and SwitchThumb parts, and the touch contact carries the first-button flag.
- Both are recorded in tracking/deviations/08-24-pointer-replay-and-presenter-chrome.md.

The plan listed `input.rs` and `pointer_input.rs` as candidate files. Neither needed a change.

## Issues Encountered

- **BrushTransition animates the shared theme brush.** It also fades in on the first template-bound Background. Now that chrome is drawn, the normal catalog candidates are captured mid-fade, and the Accent label is invisible in catalog-buttons-light-ts100-100. Logged in deferred-items.md for 08-35.
- **The headless `Finger` sends no left-button flag.** A headless touch therefore cannot drive a Thumb. Logged in deferred-items.md.

## Known Stubs

None.

## Next Phase Readiness

- 08-35 starts from a ContentPresenter that draws its chrome. Its tracer test (`fluent_standard_button_draws_background_border_and_corners`) and the golden iteration still apply, including the BrushTransition residual.
- Self-check: the files and commits are listed below.

## Self-Check: PASSED

- FOUND: crates/uno-element/src/content_presenter.rs, crates/uno-element/tests/buttons.rs, crates/uno-element/tests/input_rows.rs, tracking/deviations/08-24-pointer-replay-and-presenter-chrome.md
- FOUND commits: 4d44a8d, b2a3212
