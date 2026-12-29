---
phase: 02-object-model-and-api-model
plan: 20
subsystem: tooling
tags: [port-tracker, xtask, csharp-extractor, upstream-tests, dispositions]

requires:
  - phase: 02-object-model-and-api-model
    provides: port-status tracker, inventories, uno-props parent link (02-01, 02-13, 02-14)
provides:
  - attribute-skipping C# test extractor with no line cap
  - port-status --check rule rejecting awaiting dispositions that name a completed plan
  - re-captured inventories with all eight stale 02-13/02-14 dispositions replaced
  - ported When_Set_Parent test and unset-value deviation record
affects: [tracking, ci, milestone2-projection]

actuals:
  tokens: 4125
  tasks: 2
  commits: 2
  plan_head_before: fb7884d8d6a4a3b019d14578f898c0302ce87f49
  plan_head_after: ccdcdf1bdacd9e5021607101ed27336416ba9341

tech-stack:
  added: []
  patterns:
    - "awaiting:<phase-or-plan>:<reason> is validated against .planning/phases/*/<token>-SUMMARY.md at --check time"

key-files:
  created:
    - crates/uno-props/tests/parent.rs
    - tracking/deviations/02-20-unset-value-is-clear-value.md
  modified:
    - tools/xtask/src/port_status.rs
    - tracking/README.md
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObjectCollection.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObject.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.DefaultValueProvider.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Animations/Given_Duration.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI/Given_Color.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_GridLength.cs.json

key-decisions:
  - "Completed-plan awaiting violations are reported against the inventory path, one per stale entry (8), not once per citing Rust file (which would duplicate Given_DependencyProperty.cs across three files)."
  - "The unbounded extractor surfaced five additional previously dropped DataRow-heavy tests; four are ported Rust tests already (Given_Duration x3, Given_Color x1) and Given_GridLength When_String stays n/a:winui-differs pointing at its renamed WinUI-behaviour Rust test."
  - "SetValue(UnsetValue) is ClearValue in WinUI's DXaml layer; the Rust core/C ABI expose clear_value / uno_clear_value only, so the test awaits the milestone-two C# projection that maps the sentinel."

patterns-established:
  - "Tracker dispositions are hand-edited only after --capture; the extractor skips blank, attribute and comment lines without a fixed lookahead."
  - "A deviation file of kind test records why an upstream test is deferred or re-dispositioned."

requirements-completed: [TOOL-01, TOOL-02]

coverage:
  - id: D1
    description: "C# test extractor scans past any number of attribute/comment lines and --check rejects awaiting dispositions naming a completed plan"
    requirement: TOOL-02
    verification:
      - kind: unit
        ref: "tools/xtask/src/port_status.rs#extracts_test_after_many_attribute_lines"
        status: pass
      - kind: unit
        ref: "tools/xtask/src/port_status.rs#awaiting_a_completed_plan_is_a_violation"
        status: pass
      - kind: integration
        ref: "cargo xtask port-status --check (exit 0, no violations after Task 2)"
        status: pass
    human_judgment: false
  - id: D2
    description: "When_Set_Parent ported and the seven other stale 02-13/02-14 tests re-dispositioned; dropped DependencyObjectCollection test captured and dispositioned"
    requirement: TOOL-01
    verification:
      - kind: integration
        ref: "cargo test -p uno-props --test parent when_set_parent"
        status: pass
      - kind: integration
        ref: "cargo xtask port-status --check (Given_DependencyObject.cs 2/9 ported, no stale awaiting, no undecided)"
        status: pass
      - kind: integration
        ref: "cargo xtask port-status --capture && git diff --exit-code -- tracking/upstream-tests (idempotent)"
        status: pass
    human_judgment: false
  - id: D3
    description: "UnsetValue-is-ClearValue deviation recorded with upstream citation and evidence"
    requirement: TOOL-01
    verification:
      - kind: other
        ref: "grep -n 'kind: test\\|DependencyObject.cpp:1543' tracking/deviations/02-20-unset-value-is-clear-value.md"
        status: pass
    human_judgment: false

duration: 2 min
completed: 2026-12-16
status: complete
---

# Phase 02 Plan 20: Tracker attribute scan and completed-plan gate Summary

**The C# test extractor now finds tests behind any attribute run, `--check` rejects awaiting dispositions that name completed plans, and all eight stale 02-13/02-14 dispositions are ported or grounded.**

## Performance

- **Duration:** 2 min
- **Started:** 2026-12-16T15:39:20Z
- **Completed:** 2026-12-16T15:41:48Z
- **Tasks:** 2
- **Files modified:** 11

## Accomplishments

- `extract_csharp_tests` skips blank, attribute and comment lines without the old 6-line cap; `Given_DependencyObjectCollection.When_ReplaceRange_Mutates_Then_Indexed_Walk_Is_Invalidated` is now in its inventory.
- `Disposition::Awaiting` carries its `<phase-or-plan>` token; `run_check` rejects an awaiting token when `<token>-SUMMARY.md` exists under `.planning/phases/`. At the Task 1 commit the gate reported exactly the 8 stale entries Task 2 fixes.
- Re-capture dispositioned five additional dropped DataRow-heavy tests (Given_Duration ×3, Given_Color ×1, Given_GridLength ×1) that the unbounded extractor surfaced.
- `crates/uno-props/tests/parent.rs when_set_parent` ports `When_Set_Parent`; the seven other stale tests are re-dispositioned with reasons grounded in their upstream bodies.
- `tracking/deviations/02-20-unset-value-is-clear-value.md` records that WinUI maps `SetValue(UnsetValue)` to `ClearValue` in the DXaml layer and the Rust/C surface exposes it as `clear_value` / `uno_clear_value`.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — attribute-skipping extractor and completed-plan awaiting check** - `74da07b` (fix)
2. **Task 2: Port When_Set_Parent and re-disposition stale tests** - `ccdcdf1` (test)

**Plan metadata:** (docs commit follows this file)

## Files Created/Modified

- `tools/xtask/src/port_status.rs` - attribute-skipping extractor, `Disposition::Awaiting(String)`, `completed_plan_ids`, two unit tests
- `tracking/README.md` - documents the completed-plan awaiting rule
- `crates/uno-props/tests/parent.rs` - `when_set_parent`
- `tracking/deviations/02-20-unset-value-is-clear-value.md` - unset-value deviation
- `tracking/upstream-tests/.../Given_DependencyObjectCollection.cs.json` - captured and dispositioned the dropped test
- `tracking/upstream-tests/.../Given_DependencyObject.cs.json`, `Given_DependencyProperty.cs.json`, `Given_DependencyProperty.DefaultValueProvider.cs.json` - eight stale dispositions replaced
- `tracking/upstream-tests/.../Given_Duration.cs.json`, `Given_Color.cs.json`, `Given_GridLength.cs.json` - newly captured tests dispositioned

## Decisions Made

- Completed-plan violations name the inventory path and are emitted once per stale entry (8), matching the plan's acceptance count; reporting per citing Rust file would have repeated `Given_DependencyProperty.cs` across three files (14).
- `When_String` is `n/a:winui-differs;ported-as-when_string_matches_winui_grid_length_from_string`: its WinUI-behaviour port exists under a different name (02-03), so `ported` (which requires the mapped `when_string`) would fail the gate.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Completed-plan awaiting violation deduplicated per inventory entry**
- **Found during:** Task 1 (verify against the plan's expected count of 8)
- **Issue:** Emitting the citing Rust file as `{file}` produced 14 violations for the same 8 stale entries because three Rust files cite `Given_DependencyProperty.cs`.
- **Fix:** Use the inventory path as `{file}` so each stale entry is reported once.
- **Files modified:** `tools/xtask/src/port_status.rs`
- **Verification:** `cargo xtask port-status --check` at the Task 1 commit reported exactly 8 "names a completed plan" violations and no others.
- **Committed in:** `74da07b` (Task 1 commit)

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** The gate message is clearer and matches the plan's 8-violation acceptance criterion; no behaviour change to what is rejected.

## Issues Encountered

- None. The re-capture changed three inventories beyond the plan's file list (Given_Duration, Given_Color, Given_GridLength); per the Task 1 action their new entries were dispositioned from their upstream bodies and committed with Task 1.
- Note: Task 2 is marked `tdd="true"` at the task level, but the plan frontmatter is not `type: tdd` and the behaviour (`DependencyObject::set_parent`) already existed from 02-13; the ported test passed immediately and was committed in the single `test(...)` commit the plan specifies.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- TOOL-01/TOOL-02 gap 4 is closed: no inventory names a completed plan in `awaiting:`, the dropped test is captured and dispositioned, and `--check` gates both regressions.
- Full workspace verification: `cargo test --workspace` 358 passed, `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo xtask stub-gate` exit 0, `cargo xtask port-status --check` exit 0, second `--capture` idempotent.

## Self-Check: PASSED

- Files exist: `crates/uno-props/tests/parent.rs`, `tracking/deviations/02-20-unset-value-is-clear-value.md`, `.planning/phases/02-object-model-and-api-model/02-20-SUMMARY.md`
- Commits exist on HEAD: `74da07b`, `ccdcdf1`
- Note: `gsd_run check evaluation-scope --plan 02-20` reports no matching commits because the plan-specified commit subjects use crate scopes (`fix(xtask)`, `test(uno-props)`) rather than `(02-20)`; both commits are ancestors of HEAD.
