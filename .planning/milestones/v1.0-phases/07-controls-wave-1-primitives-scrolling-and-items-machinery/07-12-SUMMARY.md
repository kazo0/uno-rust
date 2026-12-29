---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 12
subsystem: tracking
tags: [xtask, port-status, tracker, CTRL-04]
status: complete
requires: []
provides:
  - "cargo xtask port-status --check --closed-phase <token> (phase or plan owner, repeatable)"
  - "Phase 7 test queue owned plan by plan (no awaiting:phase7 rows)"
affects: [07-03, 07-04, 07-05, 07-06, 07-07, 07-18, 07-19, 07-20, 07-23, 07-24, 07-34, 08-01]
tech-stack:
  added: []
  patterns: ["closed-phase gate: exact owner-segment match on awaiting tokens"]
key-files:
  created: []
  modified:
    - tools/xtask/src/port_status.rs
    - tracking/upstream-tests/** (35 inventories, disposition values only)
decisions:
  - "Tier 2 rows use the pre-split ROADMAP Phase 8 numbers (08-01 buttons/toggles, 08-03 text input, 08-04 lists/grouping, 08-05 ComboBox), which 08-01 Task 3 re-maps to the split plan IDs"
  - "RichEditBox rows -> awaiting:v2 (the precedent the inventories already use for RichEdit features)"
  - "Five Frame-navigation FocusManager rows whose outer focus stops are ToggleButtons go to 08-01, not 07-05"
metrics:
  duration: ~40m
  completed: 2026-12-19
actuals:
  tokens: 30000
  tasks: 2
  commits: 2
plan_head_before: 603332a57fecdcda7d12c6fc314da31c7c8de3c0
plan_head_after: 89e507df1544481e23a22a5e9db68eee6491955d
---

# Phase 7 Plan 12: Phase 7 test queue ownership and the closed-phase check Summary

`port-status --check --closed-phase <token>` fails every row still `awaiting:<token>:*`. All 209 `awaiting:phase7` rows now name the plan that ports them, each with a reason read from the upstream body at uno@2644c82a6f.

## Tasks

| Task | Name | Commit |
|------|------|--------|
| 1 | `--closed-phase` option + 3 unit tests (phase token, exact plan-segment match, usage error without `--check`) | 3a99a2e |
| 2 | Re-tag 209 Phase 7 queue rows to owning plans | 89e507d |

## Verification

- `cargo test -p xtask port_status`: 20 passed (including `closed_phase_flags_awaiting_rows_for_that_phase`, `closed_phase_matches_a_plan_token_exactly`, `closed_phase_without_check_is_a_usage_error`)
- `cargo clippy -p xtask --all-targets -- -D warnings`: clean
- `cargo xtask port-status --check --closed-phase phase7`: exit 0, 0 violations (this run includes the full `cargo test --workspace`)
- `grep -rho 'awaiting:07-[0-9]*' tracking/upstream-tests | wc -l` = 160 (>=150); `awaiting:08-*` = 110 (>=50); `awaiting:phase7` = 0

Where the re-tagged rows went: 07-03 +29, 07-04 5, 07-05 2, 07-06 +2, 07-07 2, 07-18 11, 07-19 13, 07-20 13, 07-23 48, 07-24 18, 07-34 2; 08-01 +32, 08-03 9, 08-04 +12, 08-05 8; v2 3.

## Deviations from Plan

1. **[Rule 1 - body proves mapping wrong] FocusManager Frame rows.** The plan sent all seven Frame-navigation rows to 07-05. Five of them (`*_With_Outer_*`, `Focus_Outside_Frame`) put `ToggleButton`s around the Frame as focus stops. ToggleButton is Tier 2 (08-01), so those five go to 08-01. The two `*_Without_Outer_Wrapper` rows stay with 07-05.
2. **[Rule 1] Rows that the plan mapped by name but whose body needs a Tier 2 control:** `Given_FrameworkElement_LayoutSlot.When_Border_Applied_In_Templated_Control_And_Page` creates a Button and goes to 08-01, not 07-05. `Given_ItemsPresenter.When_Inside_ScrollContentPresenter` creates a ListView and goes to 08-04, not 07-18. `Given_UIElement.TransformToVisual.When_TransformToVisual_Through_ListView_Scrolled` (old tag `scrollviewer`) uses ListView and goes to 08-04.
3. **Rows not in the plan's mapping, added since planning (209 rows, not 189):** `Given_ContentPresenter` (8 rows) goes to 07-03 (ContentPresenter test pages; the templated Buttons on the bindings page have explicit ControlTemplates). The runtime `Given_ItemsControl.Check_Creation_Count_*` (2 rows) goes to 07-07 (a ContentControl-container ItemsControl that counts container and template creation).
4. **NumberBox and SwipeControl:** the ElementTheme NumberBox row goes to 08-03 (text input, pre-split). The InputManager SwipeControl-in-ListView row goes to 08-04, and 08-01 Task 3 decides whether SwipeControl moves to v2.
5. **RightTappedUnhandled (5), ProtectedCursor (3), SystemFocusVisual (1):** each subclasses or hosts the 06-09 minimal Button only as a plain focusable/hit-testable element, so they stay in Phase 7 (07-03 / 07-18 / 07-20) as the plan says. The reasons say so.

No row was marked `ported` or `n/a`. Only `disposition` values changed: the diff has 209 changed lines, and every one is a `"disposition"` line.

## Known Stubs

None.

## Next Phase Readiness

Each Phase 7 plan can gate with `cargo xtask port-status --check --closed-phase 07-NN` before writing its SUMMARY. 08-01 inherits the pre-split 08-01/03/04/05 rows to re-map.

## Self-Check: PASSED

- tools/xtask/src/port_status.rs: FOUND (`closed-phase` occurs more than twice)
- commits 3a99a2e, 89e507d: FOUND on HEAD
