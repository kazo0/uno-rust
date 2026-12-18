---
phase: 05-input-focus-gestures-and-popups
plan: 25
subsystem: input
tags: [popup, placement, actual-placement, in-window, get-open-popups, tree-08, d-10, tdd]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "05-19 Popup/PopupRoot (open list, child layout at popup offsets, light dismiss, Escape default step, popup tab cycling), 05-18 keyboard routing, 03-12 ContentRoot composition root, Phase 4 theming"
provides:
  - "popup.rs: PlacementTarget, DesiredPlacement, ActualPlacement, ActualPlacementChanged, ShouldConstrainToRootBounds, IsConstrainedToRootBounds and Popup_Partial.cpp's placement calculation (major placement/justification, edge flipping, cached placement)"
  - "popup_root.rs: arranges the popup child at the placement result plus offsets in root coordinates; updates ActualPlacement and raises ActualPlacementChanged"
  - "visual_tree_helper.rs: get_open_popups and get_open_popups_for_xaml_root (most recently opened first)"
  - "Opening a parentless popup with no XamlRoot fails (PropertyError::InvalidValue, IsOpen stays false)"
  - "Popup Escape class handler (CPopup::OnKeyDown -> ClosePopupOnKeyEventIfNecessary)"
  - "tracking/deviations/05-19-popups-in-window-only.md (D-10 in-window deviation)"
  - "tests/popup.rs: 53 tests (29 new: 9 placement/constraint/GetOpenPopups + 20 ported Uno Given_Popup, HVAlign, Given_VisualTreeHelper and Given_ElementTheme cases)"
  - "Inventories for Given_Popup.cs (14 ported / 25) and Given_Popup_HVAlign_UITest.cs (1/1); every awaiting:05-19 and awaiting:05-25 row settled"
affects: [05-20 FlyoutBase placement, 05-26 MenuFlyout, phase8 ComboBox]

actuals:
  tokens: 28601
  tasks: 1
  commits: 1
  plan_head_before: 2e602b8ca239d902734145d53db74dcb532be95b
  plan_head_after: 8adc521359fead1730639a7a295a18007ca27567

tech-stack:
  added: []
  patterns:
    - "Placement is computed in the popup-root layout pass from the child's measured desired size and the target's root-space bounds (Popup_Partial.cpp SetPositionFromPlacement), not on property writes; layout invalidation on PlacementTarget/DesiredPlacement/offsets triggers the recompute"
    - "The chosen major placement/justification is cached until DesiredPlacement/PlacementTarget change or the popup closes (m_placementAndJustificationCalculated); a moved target follows on the same side and only re-checks bounds"
    - "Placement result is in root coordinates; HorizontalOffset/VerticalOffset shift it in root space, while Auto keeps the 05-19 popup-transform-applied offsets"
    - "ActualPlacement is a read-only DP written through set_value_internal; ActualPlacementChanged is a direct event raised after the write with no borrow held"
    - "Popup Escape is a class handler on the KeyDown route (keyboard.rs) matching CPopup::OnKeyDown, alongside the popup-root default step for light-dismiss popups"

key-files:
  created:
    - tracking/deviations/05-19-popups-in-window-only.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Primitives/Given_Popup.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Popup_HVAlign_UITest.cs.json
  modified:
    - crates/uno-element/src/popup.rs
    - crates/uno-element/src/popup_root.rs
    - crates/uno-element/src/visual_tree_helper.rs
    - crates/uno-element/src/keyboard.rs
    - crates/uno-element/tests/popup.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_Transform.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_VisualTreeHelper.cs.json

key-decisions:
  - "Placement math is ported from Popup_Partial.cpp's SetPositionFromPlacement (major placement + justification, flip-if-out-of-bounds, second flip, cached placement), not Uno's PopupPanel.Placement.cs; Uno's file guides only where it mirrors WinUI"
  - "The child is arranged in root coordinates at the placement position plus HorizontalOffset/VerticalOffset; WinUI's calculatedHOffset = position - popupTransformOrigin conversion is unnecessary because PopupRoot arranges children in root coordinates (Auto placement keeps the popup-transform-applied offsets from 05-19)"
  - "Placement runs in the popup-root layout pass once the child is measured; a moved target follows on the same cached side (Popup_Partial.cpp:1062-1096) and DesiredPlacement/PlacementTarget changes reset the cache"
  - "WinUI's parent-popup adjustment (tryMovingParentPlacementPopup, Popup_Partial.cpp:1170-1245) is not ported; a placement target inside an absolute popup does not move its parent popup"
  - "D-10: ShouldConstrainToRootBounds is stored with no effect; IsConstrainedToRootBounds is set true at creation; the deviation is recorded in tracking/deviations/05-19-popups-in-window-only.md"
  - "A parentless popup with no content root on the thread fails to open in validate_set (PropertyError::InvalidValue) so IsOpen stays false and Opened is not raised (CPopup::Open ERROR_POPUP_XAMLROOT_NOT_SET)"
  - "get_open_popups takes the ContentRoot (no Window type in the port yet) and both open-popup APIs reverse the popup root's opening-order list to most-recent-first"
  - "Popup Escape is handled by a class handler on the KeyDown route (CPopup::OnKeyDown -> ClosePopupOnKeyEventIfNecessary); the flyout OnClosing cancel hook remains for plan 05-20"
  - "Uno Given_Popup cases needing a separate visual-parent link, SystemNavigationManager back-button integration, FeatureConfiguration.ConstrainByVisibleBounds or PopupPanel are re-dispositioned n/a with the upstream-body reason; Flyout/MenuFlyout/window-event cases await 05-20/05-26/phase6"

patterns-established:
  - "Placement pass in popup_root::layout: measure child -> popup::calculate_placement(popup, desired, root_size) -> arrange at position + offsets -> apply_actual_placement (set_value_internal + direct event)"
  - "Cached placement in PopupState::calculated_placement, cleared on close and on DesiredPlacement/PlacementTarget changes"

requirements-completed: [TREE-08]

coverage:
  - id: D1
    description: "With PlacementTarget and DesiredPlacement set, the popup child is positioned by Popup_Partial.cpp's placement math (all 12 placement modes, edge flipping, cached placement, Auto offsets, popup RenderTransform at root scale 1.5, target moved by layout, child larger than the root), ActualPlacement reports the placement used and ActualPlacementChanged is raised once per change"
    requirement: TREE-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/popup.rs#placement_target_positions_child_for_each_desired_placement, placement_flips_when_desired_side_does_not_fit_and_raises_actual_placement_changed, desired_placement_auto_uses_popup_location_plus_offsets, popup_offsets_follow_popup_render_transform_at_scale, popup_child_follows_placement_target_moving_by_layout, popup_child_larger_than_root_is_measured_unconstrained_and_positioned_by_placement"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test popup && --test transforms"
        status: pass
    human_judgment: false
  - id: D2
    description: "D-10 in-window constraint: ShouldConstrainToRootBounds=false is accepted with no effect, IsConstrainedToRootBounds reports true, layout identical to the default, and the deviation is recorded with WinUI citations"
    requirement: TREE-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/popup.rs#should_constrain_to_root_bounds_false_is_accepted_and_is_constrained_reports_true, popup_child_larger_than_root_is_measured_unconstrained_and_positioned_by_placement"
        status: pass
      - kind: other
        ref: "tracking/deviations/05-19-popups-in-window-only.md; cargo xtask port-status --check"
        status: pass
    human_judgment: false
  - id: D3
    description: "get_open_popups and get_open_popups_for_xaml_root list a root's open popups topmost first (empty, A then B -> B,A, close B -> A, another root excluded); a parentless popup without a XamlRoot fails to open with IsOpen staying false"
    requirement: TREE-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/popup.rs#get_open_popups_for_xaml_root_lists_open_popups_topmost_first, parentless_popup_without_xaml_root_fails_to_open, open_popups_popups_unique, open_popups_popups_include_instance, when_multiple_popups_opened_order_is_most_recent_first, when_removed_from_visual_tree"
        status: pass
    human_judgment: false
  - id: D4
    description: "Uno's Given_Popup.cs (14/25 ported, rest re-dispositioned with reasons), Given_Popup_HVAlign_UITest.cs (1/1 ported), the popup theme rows and the GetOpenPopups rows are ported under their mapped names; no awaiting:05-19 or awaiting:05-25 row remains"
    requirement: TREE-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/popup.rs (20 ported Uno cases: check_can_reach_main_visual_tree, when_is_light_dismiss_enabled_default, when_closed_immediately, when_child_logical_parents_include_popup, when_child_logical_parent_is_popup, when_removed_from_visual_tree, when_escape_handled, when_close_light_dismissable_popups, when_window_deactivated_then_light_dismiss_popup_closed, when_window_activated_then_light_dismiss_popup_left_open, when_window_deactivated_then_light_dismiss_popup_without_child_left_open, when_xaml_root_changed_without_resize_then_light_dismiss_popup_left_open, when_window_resized_then_light_dismiss_popup_closed, when_multiple_popups_opened_order_is_most_recent_first, when_popup_opens_without_placement_target, open_popups_popups_unique, open_popups_popups_include_instance, when_popup_child_inherits_theme_from_popup_owner, when_popup_owner_theme_changes_at_runtime_popup_content_updates, when_popup_root_skips_parented_popups)"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check (exit 0, popup.rs 15/15 ported passing, 0 violations); grep -rho awaiting:05-25|awaiting:05-19 tracking/upstream-tests == 0"
        status: pass
    human_judgment: false

duration: 25min
completed: 2026-12-18
status: complete
---

# Phase 5 Plan 25: Popup Target Placement, In-Window Constraint and GetOpenPopups Summary

**Popup_Partial.cpp's target placement (12 placement modes, edge flipping, cached placement, ActualPlacement/ActualPlacementChanged), the D-10 in-window constraint with its deviation record, VisualTreeHelper GetOpenPopups, and 20 ported Uno popup tests — 53 popup tests passing.**

## Performance

- **Duration:** 25 min
- **Completed:** 2026-12-18
- **Tasks:** 1
- **Files modified:** 11 (3 created, 8 modified)

## Accomplishments
- `crates/uno-element/src/popup.rs`: `PlacementTarget`, `DesiredPlacement`, `ActualPlacement`, `ShouldConstrainToRootBounds`, `IsConstrainedToRootBounds`, `PopupPlacementMode` constants, `ActualPlacementChanged`; `calculate_placement` (major placement/justification tables, `position_from_placement`, `flip_if_out_of_bounds`, `placement_from`, target root-space bounds via `transform_to_visual`, cached placement, finite-input guards), `apply_actual_placement`, `handle_escape_key_down`; `IsConstrainedToRootBounds` set true at creation; opening without a resolvable content root refused in `validate_set`.
- `crates/uno-element/src/popup_root.rs`: `layout` measures the child, computes placement with the root size, arranges at the placement position plus offsets (or the popup transform applied to offsets for Auto), and applies `ActualPlacement`; non-finite offsets treated as zero (T-05-53).
- `crates/uno-element/src/visual_tree_helper.rs`: `get_open_popups(&ContentRoot)` and `get_open_popups_for_xaml_root(&XamlRoot)`, most recently opened first.
- `crates/uno-element/src/keyboard.rs`: Popup class handler on the KeyDown route closes the popup on Escape and marks it handled (`CPopup::OnKeyDown` -> `ClosePopupOnKeyEventIfNecessary`).
- `crates/uno-element/tests/popup.rs`: 53 tests — 24 from 05-19, 9 new placement/constraint/GetOpenPopups tests, and 20 ported Uno cases (14 `Given_Popup`, 1 `Given_Popup_HVAlign_UITest`, 2 `Given_VisualTreeHelper`, 3 `Given_ElementTheme`).
- Tracking: `Given_Popup.cs.json` (25 rows: 14 ported, 11 re-dispositioned), `Given_Popup_HVAlign_UITest.cs.json` (1 ported); `Given_ElementTheme` 3 popup rows ported; `Given_VisualTreeHelper` 2 rows ported and 2 re-dispositioned to 05-20/05-26; `Given_Transform` popup GC row n/a; no `awaiting:05-19` or `awaiting:05-25` remains. `tracking/deviations/05-19-popups-in-window-only.md` (D-10).

## Task Commits

Each task was committed atomically:

1. **Task 1: Target placement, the in-window constraint (D-10), GetOpenPopups, and the remaining Uno popup tests** - `8adc521` (feat)

**Plan metadata:** (this commit) (docs: complete 05-25 plan)

## TDD (Task 1)

- **RED:** 29 tests were added to `tests/popup.rs` first, with only the public accessors and empty `get_open_popups*` present; `cargo test -p uno-element --test popup --no-fail-fast` exited 101 with **41 passed, 12 failed**. The target test `placement_target_positions_child_for_each_desired_placement` failed on its planned assertion (`root-space rect for desired placement 1`: `(0.0, 0.0, 100.0, 60.0)` vs `(150.0, 130.0, 100.0, 60.0)`); also failing on planned assertions were the flip/ActualPlacementChanged, Auto-vs-placement, target-move, large-child, constraint-property, GetOpenPopups, parentless-without-root and ported popup-list cases. Raw output at `.gsd/tdd-evidence/05-25/red-raw.txt`, TAP translation at `red.tap`, record at `red.json`; `gsd_run check tdd-red-evidence .gsd/tdd-evidence/05-25/red.json --raw` returned `RED_EVIDENCE_OK` (`target_test_failed`, exit 101, format tap, 53 tests / 12 failed, no report errors). Semantic assessment: the test binary compiled and all 53 tests ran; the 12 failures were on the planned assertions because placement calculation, `ActualPlacement`, `IsConstrainedToRootBounds` and `GetOpenPopups` were not yet implemented — no compile, load or fixture failure.
- **GREEN:** implemented `calculate_placement`/`apply_actual_placement`, the popup-root placement pass, `IsConstrainedToRootBounds`, the open-without-root refusal, `get_open_popups*` and the Popup Escape class handler; all 53 tests pass. Two test expectations were corrected to Popup_Partial.cpp's actual behaviour (the cached placement keeps its side when the target moves; the second, cached pass re-positions the oversized child at (-100, 160)).
- **REFACTOR:** no further change beyond formatting fixes; clippy workspace clean.
- **Commit shape:** one `feat(element)` commit for the task (same as plans 05-13..05-19); `workflow.tdd_mode` is not enabled in the project config, so the RED evidence record and this section are the durable evidence.

## TDD Gate Compliance

`workflow.tdd_mode` is not enabled for this project, so the RED/GREEN commit gate does not apply; the Task 1 RED evidence was validated with `gsd_run check tdd-red-evidence` (`RED_EVIDENCE_OK`) before the implementation was written, and the task carries the single `feat(element)` commit shape used by the earlier Phase 5 plans.

## Files Created/Modified
- `crates/uno-element/src/popup.rs` - placement properties, placement math, ActualPlacement/ActualPlacementChanged, constraint properties, open validation, Escape handler
- `crates/uno-element/src/popup_root.rs` - placement pass in layout; finite offset guard
- `crates/uno-element/src/visual_tree_helper.rs` - `get_open_popups`, `get_open_popups_for_xaml_root`
- `crates/uno-element/src/keyboard.rs` - Popup KeyDown class handler (Escape)
- `crates/uno-element/tests/popup.rs` - 53 tests (29 new)
- `tracking/deviations/05-19-popups-in-window-only.md` - D-10 deviation record
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Primitives/Given_Popup.cs.json` - 25-row inventory
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Popup_HVAlign_UITest.cs.json` - 1-row inventory
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json`, `Media/Given_Transform.cs.json`, `Media/Given_VisualTreeHelper.cs.json` - dispositions settled

## Decisions Made
- Placement math follows WinUI `Popup_Partial.cpp` (`SetPositionFromPlacement` and its major-placement/justification/flip helpers), not Uno's `PopupPanel.Placement.cs`.
- The placement position is in root coordinates and the child is arranged at `position + HorizontalOffset/VerticalOffset`; Auto placement keeps the popup-transform-applied offsets from 05-19. WinUI's `- topLeftCorner` conversion is not needed because `PopupRoot` arranges children in root coordinates.
- Placement runs in the popup-root layout pass from the measured child size; the chosen placement is cached until `DesiredPlacement`/`PlacementTarget` change or the popup closes (a moved target follows on the same side and only re-checks bounds).
- The parent-popup adjustment (`tryMovingParentPlacementPopup`) is not ported.
- `ShouldConstrainToRootBounds = false` is accepted and stored with no effect; `IsConstrainedToRootBounds` reports true; deviation `05-19-popups-in-window-only.md`.
- A parentless popup with no content root fails `IsOpen = true` with `PropertyError::InvalidValue` (IsOpen stays false, no Opened).
- `get_open_popups` takes `&ContentRoot` (no `Window` type yet); both APIs return most recently opened first.
- Popup Escape is a KeyDown class handler (`CPopup::OnKeyDown` -> `ClosePopupOnKeyEventIfNecessary`); the flyout `OnClosing` cancel hook remains for 05-20.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Uno inventories for `Given_Popup.cs` and `Given_Popup_HVAlign_UITest.cs` written in the capture schema**
- **Found during:** Task 1
- **Issue:** `cargo xtask port-status --capture` exits 3 repo-wide (pre-existing: `crates/uno-binding/src/property_path_listener.rs` cites WinUI paths that do not exist at pin `14364e6c`; recorded in 05-03 through 05-19).
- **Fix:** generated both inventories from the pinned Uno blob (`2644c82a6f`, blobs `7a41a86e1b766843a5b16d20ad536549e68923a8` and `985e206f007be2cd7ef8c71db77a5c9c3d7e9b73`) with the tracker's test-name extraction and dispositions.
- **Files modified:** `tracking/upstream-tests/.../Given_Popup.cs.json`, `.../Given_Popup_HVAlign_UITest.cs.json`
- **Verification:** `cargo xtask port-status --check` exits 0 (`popup.rs | 14/16 | 15/26 | 15/15`, 0 violations).
- **Committed in:** `8adc521` (Task 1)

**2. [Rule 2 - Missing critical] Popup Escape class handler added in `keyboard.rs`**
- **Found during:** Task 1
- **Issue:** `When_Escape_Handled` requires Escape raised on the popup itself to be handled and close it regardless of light dismiss (`CPopup::OnKeyDown` -> `ClosePopupOnKeyEventIfNecessary`); the port only had the popup-root light-dismiss step.
- **Fix:** the KeyDown class-handler closure calls `popup::handle_escape_key_down` for Popup elements on the route (sets `focus_state_after_closing = Keyboard`, closes, marks handled).
- **Files modified:** `crates/uno-element/src/keyboard.rs`, `crates/uno-element/src/popup.rs`
- **Verification:** `when_escape_handled` and all existing escape/popup tests pass.
- **Committed in:** `8adc521` (Task 1)

**3. [Rule 2 - Missing critical] Open-without-XamlRoot refusal in `popup_validate_set`**
- **Found during:** Task 1
- **Issue:** a parentless popup with no content root previously left `IsOpen = true` and raised `Opened`; the plan requires the open to fail and `IsOpen` to stay false.
- **Fix:** `validate_set` returns `PropertyError::InvalidValue` for `IsOpen = true` when no content root resolves (`root_state_for_element` or the most-recent fallback is `None`).
- **Files modified:** `crates/uno-element/src/popup.rs`
- **Verification:** `parentless_popup_without_xaml_root_fails_to_open` passes.
- **Committed in:** `8adc521` (Task 1)

**4. [Rule 1 - Bug] Test expectations aligned to Popup_Partial.cpp's cached placement**
- **Found during:** Task 1 (GREEN)
- **Issue:** two new test expectations assumed the placement re-flips when the target moves or the oversized child is arranged twice; `Popup_Partial.cpp:1062-1096` reuses the cached placement and only bounds-checks it.
- **Fix:** the flip test now asserts the cached side is kept on a target move and triggers a change via `DesiredPlacement`; the oversized-child test asserts the stable cached result `(-100, 160, 500, 500)` with `ActualPlacement = Bottom`.
- **Files modified:** `crates/uno-element/tests/popup.rs`
- **Verification:** all 53 popup tests pass.
- **Committed in:** `8adc521` (Task 1)

---

**Total deviations:** 4 auto-fixed (1 blocking, 2 missing critical, 1 bug in new test expectations)
**Impact on plan:** No scope creep; the keyboard.rs change is the Popup class handler the ported Uno case requires, and the other changes implement stated plan behaviour.

## Prohibitions Check

- **No separate OS window for any popup (D-10):** every popup is a visual child of the per-root `PopupRoot`; no window creation exists; deviation recorded.
- **`IsConstrainedToRootBounds` never reports false and no unconstrained placement (D-10):** `create_popup` sets it true, `ShouldConstrainToRootBounds` has no effect, and placement is computed against the root bounds `(0, 0, root size)`. A child larger than the root is measured unconstrained and clipped by the in-window surface, as Popup.cpp arranges it.
- **No `ControlTemplate`, theme resource or theme transition for placement (D-11):** all tests build trees in code; placement is pure layout math.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: none | n/a | No new network, auth, file-access or schema surface; T-05-53 is mitigated by finite-input checks on placement inputs and offsets (`calculate_placement`, `finite_offset`) and table-driven placement/edge tests; the in-window clip (D-10) keeps the presenter on the root surface |

## Known Stubs
None - no stub patterns in the created/modified files. Documented ceilings: WinUI's parent-popup adjustment (`tryMovingParentPlacementPopup`) is not ported; `CPopup::OnClosing`'s flyout cancel hook awaits plan 05-20; `get_open_popups` takes the content root until a `Window` type exists; Uno visual-parent/PopupPanel/back-button/visible-bounds cases are dispositioned n/a or awaiting in the tracker.

## Issues Encountered
- `cargo xtask port-status --capture` still fails repo-wide (pre-existing, Deviation 1); inventories were generated in the capture schema from the pinned blobs.
- Flagged for verify-work (edge-probe assumptions): a parentless popup needs a XamlRoot (no fallback invented beyond the most-recent root); the placement edge handling is read from Popup_Partial.cpp and asserted with citations — check against a live WinUI run.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Plan 05-20 (`FlyoutBase`, `flyout_base_placement.rs`) can reuse the root-bounds placement model and `Popup` placement properties; it also owns the `OnClosing` cancel hook and the `awaiting:05-20` rows (`When_Window_Deactivated_And_Flyout_Closing_Canceled`, `OpenPopups_Flyouts_Unique`).
- Plan 05-26 (`MenuFlyout`) owns `When_Escape_Canceled` and `OpenPopups_MenuFlyout_HitTest` (`awaiting:05-26`).
- `Given_Popup.When_Window_Deactivated_Then_Earlier_Handler_Sees_LightDismiss_Popup_Open` awaits the `Window.Activated` event (06-08).

## Verification Results
- `cargo test -p uno-element --test popup` - 53 passed
- `cargo test -p uno-element --test transforms` - 42 passed
- `cargo xtask port-status --check` - exit 0, 0 violations (`popup.rs | 14/16 | 15/26 | 15/15`; `visual_tree_helper.rs | 5/10 | 1/5 | 1/1`)
- `cargo xtask core-purity` - exit 0
- `cargo xtask stub-gate` - exit 0
- `cargo clippy -p uno-element --all-targets -- -D warnings` - clean
- `cargo clippy --workspace --all-targets -- -D warnings` - clean

---

*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: `crates/uno-element/src/popup.rs`, `crates/uno-element/src/popup_root.rs`, `crates/uno-element/src/visual_tree_helper.rs`, `crates/uno-element/tests/popup.rs`, `tracking/deviations/05-19-popups-in-window-only.md`, `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Primitives/Given_Popup.cs.json`, `05-25-SUMMARY.md`.
- Commits verified as ancestors of HEAD: `8adc521`.
- Gates: popup (53 passed), transforms (42 passed), port-status --check (exit 0), core-purity, stub-gate, clippy workspace (clean).
