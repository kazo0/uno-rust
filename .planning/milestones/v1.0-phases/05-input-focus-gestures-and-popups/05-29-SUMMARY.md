---
phase: 05-input-focus-gestures-and-popups
plan: 29
subsystem: input-focus-popups
tags: [flyout, popup, live-tree, multi-window, overlay-input-pass-through, gap-closure]
gap_closure: true

# Dependency graph
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: FlyoutBase lifecycle, Popup/PopupRoot layer, live-tree leave hooks and the 05-27 gap-closure fixes
provides:
  - CR-01 fixed: a flyout hides only when its placement target or an ancestor of it leaves the live tree
  - WR-01 fixed: the owned OverlayInputPassThroughElement is kept across close and cleared by a later Standard show
  - WR-02 fixed: the flyout popup and its owned pass-through element belong to the placement target's root (CPopup::SetVisualTree), not the most recently registered root
  - IN-02 fixed: stale #[allow(dead_code)] removed from popup_of
  - IN-03 fixed: is_open rolled back when Popup::set_is_open fails
  - WR-03 documented as upstream behaviour (put_ShowMode write-back), no code change
affects: [05-verification, phase-05-uat]

actuals:
  tokens: 3906
  tasks: 2
  commits: 2

tech-stack:
  added: []
  patterns:
    - "Weak visual_tree_root on PopupState (CPopup::SetVisualTree), consulted by opening_root_state_for before the most-recent-root fallback"
    - "Target-root pass-through element threaded explicitly into set_popup_light_dismiss_behavior instead of resolving from the popup or the most-recent root"
    - "Owned OverlayInputPassThroughElement kept across close; WinUI null-only rule keeps a user-set element and an earlier root's element"

key-files:
  created: []
  modified:
    - crates/uno-element/src/flyout_base.rs
    - crates/uno-element/src/popup.rs
    - crates/uno-element/tests/flyout.rs

key-decisions:
  - "WR-03 gets no code change: UpdateStateToShowMode's put_ShowMode write-back matches WinUI (FlyoutBase_partial.cpp:3915-3922) and Uno (FlyoutBase.cs:333-337); the doc comment now says so"
  - "Ownership of OverlayInputPassThroughElement survives close (WinUI never clears m_ownsOverlayInputPassThroughElement in OnClosed), so a later Standard show clears the stale owned root visual"
  - "A Transient show in root B after an earlier show in root A keeps A's root visual as the owned pass-through element: WinUI sets it only when null, so the port adds no deviation entry"
  - "PopupState::visual_tree_root is kept until the next SetVisualTree (not cleared on close); a dead root fails the upgrade and falls through to the most-recent-root fallback"

requirements-completed: [TREE-08]

coverage:
  - id: D1
    description: "CR-01: a flyout hides only when its placement target or an ancestor leaves the live tree; removing a descendant leaves it open"
    requirement: TREE-08
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/flyout.rs#removing_descendant_of_placement_target_keeps_flyout_open"
        status: pass
      - kind: unit
        ref: "cargo test -p uno-element --test flyout"
        status: pass
    human_judgment: false
  - id: D2
    description: "WR-01/WR-02/IN-02/IN-03: flyout popup and owned pass-through element open in the placement target's root; owned element cleared on a later Standard show; user-set element kept; WR-03 documented"
    requirement: TREE-08
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/flyout.rs#owned_pass_through_element_is_cleared_when_reshown_in_standard_mode"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/flyout.rs#transient_pass_through_element_uses_target_root_in_multi_window"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/flyout.rs#user_set_pass_through_element_is_kept_in_transient_show"
        status: pass
      - kind: unit
        ref: "cargo test -p uno-element --test popup"
        status: pass
      - kind: unit
        ref: "cargo clippy -p uno-element --all-targets -- -D warnings"
        status: pass
    human_judgment: false

# Metrics
duration: 8 min
completed: 2026-12-18
status: complete
---

# Phase 05 Plan 29: Flyout placement-target leave and target-root pass-through Summary

**Flyout hides only when its placement target or an ancestor leaves the live tree, and the flyout popup plus its owned pass-through element open in the target's root even in multi-window hosts (CR-01, WR-01, WR-02, IN-02, IN-03; WR-03 documented)**

## Performance

- **Duration:** 8 min
- **Started:** 2026-12-18T20:46:00Z
- **Completed:** 2026-12-18T20:55:00Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments
- `FlyoutBase::on_element_leaving` now calls `is_self_or_ancestor(&target, &leaving)` (CR-01): removing a descendant of the placement target keeps the flyout open; removing the target or an ancestor closes it. Regression test `removing_descendant_of_placement_target_keeps_flyout_open` (51 passed on the flyout suite).
- `PopupState` gains a weak `visual_tree_root` and `popup::set_visual_tree_root` (`CPopup::SetVisualTree`); `opening_root_state_for` consults it after the live tree and before the most-recent-root fallback. `open_flyout` sets it before `Popup::set_is_open`, so the popup's `open_root` and its light-dismiss layer land in the placement target's root (WR-02).
- `set_popup_light_dismiss_behavior` takes the target's `root_state` explicitly instead of `root_state_for_element(popup).or_else(most_recent_root_state)`; `update_state_to_show_mode` resolves the open popup's registered root (or the target's). A Transient show at root A's target opens the popup in A and sets A's root visual even when root B registered later; a later show at B's target moves the popup to B but keeps A's root visual as the owned element (WinUI null-only rule) (WR-02).
- The owned `OverlayInputPassThroughElement` is no longer reset in `on_popup_closed` (WR-01), so a later Standard show clears the stale owned root visual; a user-set element is never replaced.
- Removed the stale `#[allow(dead_code)]` on `popup_of` (IN-02); `open_flyout` rolls back `is_open` when `Popup::set_is_open` returns `Err` (IN-03); `update_state_to_show_mode`'s doc comment records that the `put_ShowMode` write-back is intentional upstream behaviour (WR-03, no code change).

## Task Commits

Each task was committed atomically:

1. **Task 1: Hide the flyout only when its placement target leaves (CR-01)** - `e1acdf5` (fix)
2. **Task 2: Flyout popup and owned pass-through element in the target root; IN-02/IN-03 cleanup (WR-01, WR-02, WR-03, IN-02, IN-03)** - `fec4199` (fix)

**Plan metadata:** committed separately with this SUMMARY.

_Note: Task 2 was `tdd="true"`: the RED run at HEAD failed `owned_pass_through_element_is_cleared_when_reshown_in_standard_mode` (old root visual still set after the Standard show) and `transient_pass_through_element_uses_target_root_in_multi_window` (popup opened in root B, not A); `user_set_pass_through_element_is_kept_in_transient_show` passed at HEAD as the guard it is. GREEN after the implementation. Committed as one fix commit per the plan's commit message (matching the phase's one-commit-per-task convention)._

## Files Created/Modified
- `crates/uno-element/src/flyout_base.rs` - CR-01 predicate swap; target-root pass-through element; ownership kept across close; `set_visual_tree_root` before open; `is_open` rollback; dead-code attribute removed; WR-03 doc comment
- `crates/uno-element/src/popup.rs` - `PopupState::visual_tree_root`, `set_visual_tree_root`, `opening_root_state_for` order
- `crates/uno-element/tests/flyout.rs` - four regression tests

## Decisions Made
- WR-03: no code change; the `ShowMode` write-back is intentional WinUI (`put_ShowMode`, FlyoutBase_partial.cpp:3915-3922) and Uno behaviour, now stated in the `update_state_to_show_mode` doc comment.
- WR-01: ownership survives close (WinUI's `m_ownsOverlayInputPassThroughElement` is never cleared in `OnClosed`), so the next Standard show clears the owned element.
- WR-02: a Transient show in another root keeps the previously owned root visual (WinUI sets the element only when null); no deviation entry needed.
- `visual_tree_root` is weak and kept until the next `SetVisualTree`; a dead root falls through to the most-recent-root fallback.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
- None. Plan verification results (all exit 0): `cargo test -p uno-element --test flyout` (54 passed), `cargo test -p uno-element --test popup` (53 passed), `cargo clippy -p uno-element --all-targets -- -D warnings`.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- CR-01, WR-01, WR-02, IN-02 and IN-03 are closed with regression tests; WR-03 is documented as upstream behaviour. Ready for 05-30 (size gate and full workspace run).
- The orchestrator owns STATE.md/ROADMAP.md updates and the shared requirement traceability marks.

---
*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED
- FOUND: crates/uno-element/src/flyout_base.rs
- FOUND: crates/uno-element/src/popup.rs
- FOUND: crates/uno-element/tests/flyout.rs
- FOUND: e1acdf5 (Task 1 commit is an ancestor of HEAD)
- FOUND: fec4199 (Task 2 commit is an ancestor of HEAD)
