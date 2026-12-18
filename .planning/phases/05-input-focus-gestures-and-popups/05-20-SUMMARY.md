---
phase: 05-input-focus-gestures-and-popups
plan: 20
subsystem: input
tags: [flyout, flyoutbase, flyout-presenter, placement, show-mode, focus, light-dismiss, tree-08, d-09, d-10, d-11, tdd]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "05-25 Popup target placement and in-window constraint, 05-19 Popup/PopupRoot light dismiss and focus save/restore, 05-18 keyboard routing and accelerators, 05-15 FocusManager, 05-12 FocusManager, Phase 4 styling (Style), 03-12 ContentRoot"
provides:
  - "flyout_base.rs: FlyoutBase DependencyObject (properties, Opening/Opened/Closing/Closed, ShowAt, ShowAtWithOptions, Hide, IsOpen, Target, ShowMode, attached flyout, OverlayInputPassThroughElement, TryInvokeKeyboardAccelerator) hosting a presenter in an internal Popup"
  - "flyout_base_placement.rs: pure placement math (major placement/justification, fit test, fallback flipping, Full max centring, ResizeToFit, position/exclusion-rect UpdateTargetPosition) with 11 unit tests"
  - "flyout_show_options.rs: FlyoutShowOptions (Position, ExclusionRect, Placement, ShowMode)"
  - "flyout.rs / flyout_presenter.rs: Flyout with Content and FlyoutPresenterStyle in a code-built FlyoutPresenter (no ControlTemplate, D-11)"
  - "popup.rs / popup_root.rs / hit_test.rs / pointer_input.rs: flyout-associated popup close cancel hook, should-take-focus, OverlayInputPassThroughElement, window-deactivation flyout hide, pointer-move-away dismiss"
  - "live_tree.rs: flyout closes when its placement target leaves the live tree"
  - "crates/uno-element/tests/flyout.rs: 21 tests (tracer + 20 behaviour tests)"
  - "tracking/deviations/05-19-popups-in-window-only.md: files list gains flyout_base.rs and the flyout constraint test"
affects: [05-26 MenuFlyout (reuses FlyoutBase presenter registry, placement, D-09 deviation record and Uno flyout tests), phase8 ComboBox]

actuals:
  tokens: 41810
  tasks: 2
  commits: 2
  plan_head_before: f43110110d9366c075660e6a39956559a1e7b9d8
  plan_head_after: 605d3acf37a39009f06e9c112c9d14afd8267959

tech-stack:
  added: []
  patterns:
    - "FlyoutBase creates an internal Popup on first show whose Child is the code-built presenter; popup::set_associated_flyout links them weakly and the popup notifies the flyout on open/close and asks it to cancel light-dismiss/Escape/window-deactivation closes"
    - "Presenter creation per flyout type is a static function-pointer table keyed by TypeIndex (PRESENTER_CREATORS), not a ClassVTable slot"
    - "Placement is pure math in flyout_base_placement.rs; FlyoutBase measures the presenter unconstrained, computes the presenter rect against the root bounds and writes the popup HorizontalOffset/VerticalOffset in root coordinates"
    - "A vtable subclass whose base has for_each_child/drain_class_data must repeat those hooks: they are not inherited through the ClassVTable base chain (validate_set, default_value and on_property_changed are)"
    - "Open flyouts are tracked in a thread-local weak list (OPEN_FLYOUTS) for the target-leave and pointer-move-away hooks; the popup owns the open state"
    - "TDD RED evidence captured as a TAP translation under .gsd/tdd-evidence/05-20/ (gitignored), validated with gsd_run check tdd-red-evidence"

key-files:
  created:
    - crates/uno-element/src/flyout_base.rs
    - crates/uno-element/src/flyout_base_placement.rs
    - crates/uno-element/src/flyout_show_options.rs
    - crates/uno-element/src/flyout.rs
    - crates/uno-element/src/flyout_presenter.rs
    - crates/uno-element/tests/flyout.rs
  modified:
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/popup.rs
    - crates/uno-element/src/popup_root.rs
    - crates/uno-element/src/hit_test.rs
    - crates/uno-element/src/pointer_input.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/content_control.rs
    - tracking/deviations/05-19-popups-in-window-only.md

key-decisions:
  - "FlyoutBase places the presenter itself (FlyoutBase_partial.cpp PerformPlacement) and sets popup offsets with DesiredPlacement Auto; Popup's own target placement is not used for flyouts, matching WinUI"
  - "The available rectangle is always the root bounds (0, 0, root size) with origin clamped to >= 0; no windowed branch or monitor rect exists (D-10), and FlyoutBase.ShouldConstrainToRootBounds=false is stored with no effect"
  - "ShowAtWithOptions rejects non-finite or negative-size Position/ExclusionRect with PropertyError::InvalidValue before any state change (T-05-45) and clamps Position into the root bounds"
  - "Placement uses the presenter's measured desired size taken before opening the popup; presenter size changes after open do not re-run placement (no SizeChanged hook) — placement runs at show time"
  - "Focus hand-off in Standard mode uses FocusState::Programmatic because this phase tracks no last input device type; the popup's saved focus (captured before the popup takes focus) restores on close"
  - "Transient and TransientWithDismissOnPointerMoveAway set the popup's OverlayInputPassThroughElement to the root visual so presses pass through the light-dismiss layer and close the flyout on pointer-down (WinUI PointerInputProcessor HitTestWithLightDismissAwareness); an explicit OverlayInputPassThroughElement is honoured for Standard mode too"
  - "Closing is cancellable on Hide, light dismiss, Escape and window deactivation; window resize keeps the existing direct light-dismiss close (no Closing gate)"
  - "ShowAt while open on the same target and point is ignored; on another target or point it raises Closing (cancellable), then Closed, then reopens with Opening/Opened (same-flyout close-then-reopen, not WinUI's global staged-flyout metadata)"
  - "A placement target leaving the live tree hides the flyout through the live_tree leave hook; the open-flyout registry is a thread-local weak list"
  - "FlyoutPresenter repeats ContentControl's for_each_child and Control's drain_class_data hooks because vtable base chaining does not cover them, so Content is live and focus/accelerator walks reach it"
  - "keyboard_accelerator_utility.rs needed no change: TryInvokeKeyboardAccelerator delegates to the existing subtree search over the presenter"

patterns-established:
  - "Popup-level flyout integration: associated_flyout weak link + popup::on_closing cancel gate + should_take_focus + OverlayInputPassThroughElement, reused by MenuFlyout in 05-26"
  - "Pure placement module with table-driven unit tests plus tree tests for the popup/presenter result"

requirements-completed: [TREE-08]

coverage:
  - id: D1
    description: "FlyoutBase lifecycle (Opening/Opened/Closing/Closed, ShowAt/Hide, IsOpen, Target) opens a Flyout's code-built FlyoutPresenter in an internal popup positioned above the target inside the root bounds, with no ControlTemplate or default style"
    requirement: TREE-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/flyout.rs#tracer_show_at_opens_presenter_above_target_and_hide_closes_it"
        status: pass
      - kind: other
        ref: "cargo test -p uno-element --test flyout && --test popup && --test activation"
        status: pass
    human_judgment: false
  - id: D2
    description: "Every FlyoutPlacementMode places as FlyoutBase_partial.cpp does: fallback flipping near edges, edge-aligned justification, Full max-size centring, ResizeToFit and clamping inside the root bounds; FlyoutShowOptions Position, ExclusionRect, Placement and ShowMode take precedence and non-finite coordinates are rejected"
    requirement: TREE-08
    verification:
      - kind: unit
        ref: "crates/uno-element/src/flyout_base_placement.rs tests (11: placement_mode_table_in_large_container, flip_*, edge_aligned_modes_clamp_justification_at_far_edge, full_centres_when_clamped_to_max_size, presenter_larger_than_container_is_resized_to_fit, resize_to_fit_clamps_to_best_side_width, update_target_position_places_at_point_and_avoids_exclusion_rect, ...)"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/flyout.rs#placement_flips_to_opposite_side_near_edge, placement_modes_place_around_the_target, full_placement_fills_the_root_bounds, options_position_places_at_point_relative_to_target, options_placement_and_show_mode_take_precedence, options_exclusion_rect_moves_presenter_out_of_the_rect, non_finite_position_is_rejected_and_flyout_stays_closed, presenter_larger_than_root_is_resized_and_clamped_inside"
        status: pass
    human_judgment: false
  - id: D3
    description: "Show modes decide focus and dismissal (Standard focus hand-off/restore and outside press/Escape, Transient keeps focus, TransientWithDismissOnPointerMoveAway closes beyond 80px), Closing cancel keeps the flyout open, re-entrant Opening/Closed, attached flyouts, OverlayInputPassThroughElement pass-through, target-leave close and presenter-subtree keyboard accelerator search"
    requirement: TREE-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/flyout.rs#standard_show_mode_focus_hand_off_and_focus_restore, transient_show_mode_keeps_focus_where_it_was, transient_with_dismiss_on_pointer_move_away_closes_beyond_distance, closing_handler_cancel_keeps_flyout_open, outside_press_and_escape_dismiss_standard_flyout, show_at_while_open_on_another_target_closes_and_reopens, show_at_with_target_not_in_live_tree_does_not_open_and_removed_target_closes, hide_inside_opening_and_show_at_inside_closed_are_reentrant, attached_flyout_opens_on_element_and_missing_is_noop, overlay_input_pass_through_element_receives_press, should_constrain_to_root_bounds_false_is_accepted_and_placement_unchanged, try_invoke_keyboard_accelerator_searches_presenter_subtree"
        status: pass
      - kind: other
        ref: "cargo test -p uno-element --test popup --test focus; cargo xtask core-purity; cargo xtask stub-gate; cargo clippy --workspace --all-targets -- -D warnings"
        status: pass
    human_judgment: false

duration: 28min
completed: 2026-12-18
status: complete
---

# Phase 5 Plan 20: FlyoutBase Lifecycle, Placement, Show Options, Show Modes and Focus Hand-off Summary

**WinUI's FlyoutBase and Flyout: code-built FlyoutPresenter in an internal popup, all 13 placement modes with fallback flipping/edge justification/Full/resize/clamping inside the window, FlyoutShowOptions with finite validation, Standard/Transient/pointer-move-away show modes with focus hand-off and restore, cancellable Closing, attached flyouts and pass-through — 21 tree tests and 11 placement unit tests.**

## Performance

- **Duration:** 28 min (approx)
- **Started:** 2026-12-18T05:51:00Z
- **Completed:** 2026-12-18T06:19:00Z
- **Tasks:** 2
- **Files modified:** 15 (6 created, 9 modified)

## Accomplishments
- `crates/uno-element/src/flyout_base.rs`: `FlyoutBase` (`DependencyObject`) with its properties, `Opening`/`Opened`/`Closing`/`Closed`, `show_at`/`show_at_with_options`/`hide`, `is_open`, `target`, `show_mode`, attached flyout (`get/set/show_attached_flyout`), `OverlayInputPassThroughElement`, `try_invoke_keyboard_accelerator`, `FlyoutBaseClosingEventArgs` cancel payload, presenter registry, internal popup hosting, open-flyout weak registry for target-leave and pointer-move-away hooks.
- `crates/uno-element/src/flyout_base_placement.rs`: pure port of `FlyoutBase_partial.cpp`'s placement helpers — major placement/justification tables, `TryPlacement`, `PerformPlacementWithFallback`, `CalculateAvailableSpace`, `SelectSideWithMoreSpace`, `ResizeToFit`, `CalculatePlacementPrivate` (Full max centring included), 4px `FlyoutMargin`, `UpdateTargetPosition` for point/exclusion-rect placement — with 11 unit tests.
- `crates/uno-element/src/flyout_show_options.rs`: `FlyoutShowOptions` with nullable Position/ExclusionRect (local-value presence), Placement and ShowMode.
- `crates/uno-element/src/flyout.rs`, `flyout_presenter.rs`: `Flyout` (`Content`, `FlyoutPresenterStyle`) creating a code-built `FlyoutPresenter` (ContentControl-derived, hosts Content directly with no template) and assigning the style to the presenter's `Style`.
- `popup.rs`, `popup_root.rs`, `hit_test.rs`, `pointer_input.rs`, `live_tree.rs`: flyout-associated popup link, `on_closing` cancel gate for light dismiss/Escape/window deactivation, `should_take_focus`, `OverlayInputPassThroughElement` pass-through hit testing and pointer-down close, pointer-move-away dismiss, target-leave close.
- `crates/uno-element/tests/flyout.rs`: 21 tests — the tracer and 20 Task 2 behaviour tests.
- Tracking: `tracking/deviations/05-19-popups-in-window-only.md` files list gains `flyout_base.rs` and the flyout constraint test.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — Flyout.ShowAt(target) opens a presenter above the target and Hide closes it** - `b51ebaa` (feat)
2. **Task 2: Every placement mode with flipping, FlyoutShowOptions, show modes, focus hand-off, cancel, attached flyouts** - `605d3ac` (feat)

**Plan metadata:** (this commit) (docs: complete 05-20 plan)

## TDD (Task 2)

- **RED:** the 20 Task 2 tree tests were added to `tests/flyout.rs` with only the public API surface (`show_at_with_options`, `FlyoutShowOptions`, `FlyoutBaseClosingEventArgs`, attached flyout, `try_invoke_keyboard_accelerator`) and the Task 1 placement slice in place; `cargo test -p uno-element --test flyout --no-fail-fast` exited 101 with **4 passed, 17 failed**. The target test `placement_flips_to_opposite_side_near_edge` failed on its planned assertion (`Top flips to Bottom: got (160, 0, 80, 40), expected (160, 39, 80, 40)`); also failing on planned assertions were the placement mode table, edge/Full/resize placement, options position/exclusion/precedence, non-finite rejection, focus hand-off/restore, transient focus, pointer-move-away, cancel, outside press/Escape, re-show on another target, target leave, pass-through and the accelerator search. Raw output at `.gsd/tdd-evidence/05-20/red-raw.txt`, TAP translation at `red.tap`, record at `red.json`; `gsd_run check tdd-red-evidence .gsd/tdd-evidence/05-20/red.json --raw` returned `RED_EVIDENCE_OK` (`target_test_failed`, exit 101, format tap, 21 tests / 17 failed, no report errors). Semantic assessment: the test binary compiled and all 21 tests ran; the 17 failures were on planned assertions because the Task 2 fallback/flip placement, show options, show modes, cancel, focus hand-off and pass-through behaviours were not yet implemented — no compile, load or fixture failure. One failure (`hide_inside_opening_and_show_at_inside_closed_are_reentrant`) was a test setup bug (`reset_log` cleared the flyout/target slots before the second phase), fixed in the test before GREEN and unrelated to the target test.
- **GREEN:** implemented the full placement math and unit tests, `show_at_with_options`, show modes (focus hand-off, pass-through, pointer-move-away), Closing cancel payload, attached flyouts, target-leave hook, popup pass-through/cancel/focus hooks and the presenter child-walk hooks; all 11 unit tests and 21 tree tests pass.
- **REFACTOR:** clippy fixes (struct-update initialisation in `create_popup`, dead field removal); no behaviour change.
- **Commit shape:** one `feat(element)` commit for Task 2 (same as plans 05-13..05-25); `workflow.tdd_mode` is not enabled in the project config, so the RED evidence record and this section are the durable evidence.

## TDD Gate Compliance

`workflow.tdd_mode` is not enabled for this project, so the RED/GREEN commit gate does not apply; the Task 2 RED evidence was validated with `gsd_run check tdd-red-evidence` (`RED_EVIDENCE_OK`) before the implementation was written, and Task 2 carries the single `feat(element)` commit shape used by the earlier Phase 5 plans.

## Files Created/Modified
- `crates/uno-element/src/flyout_base.rs` - `FlyoutBase` lifecycle, events, show options handling, placement orchestration, focus hand-off, cancel, attached flyout, open-flyout hooks
- `crates/uno-element/src/flyout_base_placement.rs` - pure placement math + 11 unit tests
- `crates/uno-element/src/flyout_show_options.rs` - `FlyoutShowOptions`
- `crates/uno-element/src/flyout.rs` - `Flyout` Content and FlyoutPresenterStyle
- `crates/uno-element/src/flyout_presenter.rs` - code-built `FlyoutPresenter` (ContentControl-derived, hosts Content directly)
- `crates/uno-element/src/popup.rs` - associated flyout link, `on_closing`, `should_take_focus`, overlay pass-through element
- `crates/uno-element/src/popup_root.rs` - cancellable light dismiss, window-deactivation flyout hide, pass-through hit/close helpers
- `crates/uno-element/src/hit_test.rs` - pass-through over the light-dismiss layer
- `crates/uno-element/src/pointer_input.rs` - pass-through pointer-down close and pointer-move-away notification
- `crates/uno-element/src/live_tree.rs` - target-leave flyout close hook
- `crates/uno-element/src/content_control.rs` - `content_control_for_each_child` made `pub(crate)` for `FlyoutPresenter`
- `crates/uno-element/src/lib.rs`, `activation.rs` - module registration and Flyout (275), FlyoutPresenter (276), FlyoutShowOptions (375) vtables
- `crates/uno-element/tests/flyout.rs` - 21 tests
- `tracking/deviations/05-19-popups-in-window-only.md` - D-10 deviation record extended to FlyoutBase

## Decisions Made
- FlyoutBase computes placement itself and writes the popup's `HorizontalOffset`/`VerticalOffset` in root coordinates (`DesiredPlacement` Auto), matching `FlyoutBase::PerformPlacement`; Popup's own target placement is not used for flyouts.
- The available rectangle is always the root bounds and the result origin is clamped to >= 0 (D-10); `ShouldConstrainToRootBounds=false` is stored with no effect.
- Non-finite or negative-size `Position`/`ExclusionRect` are rejected with `PropertyError::InvalidValue` before any state change (T-05-45); `Position` is clamped into the root bounds.
- Placement runs at show time from the presenter's measured desired size; presenter size changes after open do not re-run placement.
- Standard-mode focus hand-off uses `FocusState::Programmatic` (no input-device tracking in this phase); the popup's saved focus restores on close.
- Transient modes point the popup's `OverlayInputPassThroughElement` at the root visual so presses pass through and close the flyout on pointer-down; an explicit pass-through element works in Standard mode too.
- Closing is cancellable on Hide, light dismiss, Escape and window deactivation; window resize keeps the direct close.
- `show_at` while open on the same target and point is ignored; otherwise it raises Closing (cancellable), Closed, Opening, Opened (same-flyout close-then-reopen; WinUI's global staged-flyout metadata is not ported).
- FlyoutPresenter repeats `for_each_child` and `drain_class_data` hooks because they are not inherited via the vtable base chain.
- `keyboard_accelerator_utility.rs` was unchanged: `TryInvokeKeyboardAccelerator` delegates to the existing subtree search over the presenter.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `popup.rs` modified in Task 1**
- **Found during:** Task 1
- **Issue:** the flyout's Opened/Closed events must follow the popup open/close and the popup must know its flyout; `popup.rs` was not in Task 1's file list.
- **Fix:** added `PopupState::associated_flyout`, `set_associated_flyout`/`associated_flyout`, and open/close notifications calling `flyout_base::on_popup_opened`/`on_popup_closed`.
- **Files modified:** `crates/uno-element/src/popup.rs`
- **Verification:** tracer test and the 53 popup tests pass.
- **Committed in:** `b51ebaa` (Task 1)

**2. [Rule 3 - Blocking] `FlyoutPresenter` vtable hooks and `content_control_for_each_child` visibility**
- **Found during:** Task 2 (focus and accelerator tests)
- **Issue:** `for_each_child` and `drain_class_data` are not inherited through the `ClassVTable` base chain, so the presenter's Content never entered the live tree and focus/accelerator walks could not reach it.
- **Fix:** `FLYOUT_PRESENTER_VTABLE` sets `for_each_child: Some(content_control_for_each_child)` and `drain_class_data: Some(control_drain_class_data)`; `content_control_for_each_child` made `pub(crate)`; `FLYOUT_VTABLE` drains the flyout base state.
- **Files modified:** `crates/uno-element/src/flyout_presenter.rs`, `content_control.rs`, `flyout.rs`, `flyout_base.rs`
- **Verification:** focus hand-off, accelerator search and all existing tests pass.
- **Committed in:** `605d3ac` (Task 2)

**3. [Rule 3 - Blocking] Popup/hit-test/pointer/live-tree hooks for the Task 2 behaviours**
- **Found during:** Task 2
- **Issue:** pass-through input, pointer-move-away dismiss and target-leave close need cooperation from the popup layer, hit testing, pointer input and the live tree, beyond the planned `popup.rs`/`popup_root.rs`.
- **Fix:** `popup.rs` gained `should_take_focus`, `overlay_input_pass_through_element` and `on_closing`; `popup_root.rs` gained cancellable light dismiss, window-deactivation flyout hide and pass-through helpers; `hit_test.rs` passes the hit through the dismiss layer over the pass-through element; `pointer_input.rs` closes pass-through flyouts on pointer-down and notifies pointer moves; `live_tree.rs` calls `flyout_base::on_element_leaving`.
- **Files modified:** `crates/uno-element/src/popup.rs`, `popup_root.rs`, `hit_test.rs`, `pointer_input.rs`, `live_tree.rs`
- **Verification:** `overlay_input_pass_through_element_receives_press`, `transient_with_dismiss_on_pointer_move_away_closes_beyond_distance`, `show_at_with_target_not_in_live_tree_does_not_open_and_removed_target_closes`, `closing_handler_cancel_keeps_flyout_open`, popup (53) and focus (41) tests pass.
- **Committed in:** `605d3ac` (Task 2)

---

**Total deviations:** 3 auto-fixed (3 blocking)
**Impact on plan:** No scope creep; all changes are the popup-layer and vtable cooperation the plan named ("adding the pointer-move-away and pass-through hooks to popup_root.rs/popup.rs where the popup layer must cooperate"). `keyboard_accelerator_utility.rs` was listed in the plan but needed no change.

## Prohibitions Check

- **No ControlTemplate, default style or theme transition required (D-11):** the FlyoutPresenter hosts `Content` directly (measure/arrange overrides) and no template or transition is created; every test builds its tree in code.
- **No placement outside the root bounds or separate OS window (D-10):** the available rectangle is `(0, 0, root size)`; placement is clamped to the root and the origin is clamped to >= 0; no window creation exists; `tracking/deviations/05-19-popups-in-window-only.md` records the deviation for `flyout_base.rs`.
- **No `RefCell`/class-data borrow held across Opening/Opened/Closing/Closed handlers (ADR 0003):** state is snapshotted, events are raised, and state is read again; re-entrancy tests (`hide_inside_opening_and_show_at_inside_closed_are_reentrant`, `closing_handler_cancel_keeps_flyout_open`) pass.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: none | n/a | No new network, auth, file-access or schema surface; T-05-44 is mitigated by the state-snapshot re-entrancy pattern and re-entrancy tests; T-05-45 is mitigated by finite-value validation at `show_at_with_options`, clamping to root bounds and the `non_finite`/corner tests |

## Known Stubs
None - no stub patterns in the created/modified files. Documented ceilings: placement runs at show time from the measured presenter size (no re-placement on later presenter size changes); focus hand-off uses `FocusState::Programmatic` (no input-device tracking); WinUI's global staged-flyout metadata / nested child flyouts are not ported (same-flyout re-show closes then reopens); the AppBar placement correction is not ported; RTL point placement is ported in the pure function but not tree-tested. `MenuFlyout`, the D-09 deviation record and Uno's flyout tests follow in plan 05-26.

## Issues Encountered
- A RED-phase test setup bug (`reset_log` clearing the flyout/target slots before the re-entrant Closed phase) caused one spurious RED failure; fixed in the test before GREEN and disclosed in the TDD section.
- The WinUI margin clamp only clamps the origin to 0 (not the far edge), so a presenter shrunk on the right extends 4px past the right edge; the unit test asserts this upstream behaviour.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Plan 05-26 (`MenuFlyout`) appends its presenter creator to `PRESENTER_CREATORS`, reuses `FlyoutBase`'s lifecycle/placement/show-mode/cancel/pass-through machinery and the `FlyoutPresenter` pattern, and owns the `awaiting:05-20` rows (`When_Window_Deactivated_And_Flyout_Closing_Canceled`, `OpenPopups_Flyouts_Unique`).
- Open for verify-work: same-flyout close-then-reopen vs WinUI's staged-flyout metadata; placement at show time only; Programmatic focus state; RTL point placement untested at tree level.

## Verification Results
- `cargo test -p uno-element --lib flyout_base_placement` - 11 passed
- `cargo test -p uno-element --test flyout` - 21 passed
- `cargo test -p uno-element --test popup` - 53 passed
- `cargo test -p uno-element --test focus` - 41 passed
- `cargo test -p uno-element --test activation` - 7 passed
- `cargo test -p uno-element` (all binaries) - pass
- `cargo xtask core-purity`, `cargo xtask stub-gate` - exit 0
- `cargo clippy --workspace --all-targets -- -D warnings` - clean
- `gsd_run check tdd-red-evidence .gsd/tdd-evidence/05-20/red.json --raw` - `RED_EVIDENCE_OK`

---

*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: `crates/uno-element/src/flyout_base.rs`, `crates/uno-element/src/flyout_base_placement.rs`, `crates/uno-element/src/flyout_show_options.rs`, `crates/uno-element/src/flyout.rs`, `crates/uno-element/src/flyout_presenter.rs`, `crates/uno-element/tests/flyout.rs`, `tracking/deviations/05-19-popups-in-window-only.md`, `05-20-SUMMARY.md`.
- Commits verified as ancestors of HEAD: `b51ebaa`, `605d3ac`.
- Gates: placement unit tests (11), flyout (21), popup (53), focus (41), activation (7), full `cargo test -p uno-element`, core-purity, stub-gate, clippy workspace (clean), RED evidence (RED_EVIDENCE_OK).
