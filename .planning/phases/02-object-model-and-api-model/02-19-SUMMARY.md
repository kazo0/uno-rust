---
phase: 02-object-model-and-api-model
plan: "19"
subsystem: object-model
tags: [uno-props, uno-element, objm-05, text-formatting, inheritance, gap-closure, wr-09]

requires:
  - phase: 02-object-model-and-api-model
    plan: "02-17"
    provides: ClassVTable::validate_set field used by the new test vtable literal
  - phase: 02-object-model-and-api-model
    plan: "02-15"
    provides: text formatting family inheritance walk and cross-DP tests

provides:
  - crates/uno-props/src/text_formatting.rs — TextFamily::IsTextScaleFactorEnabled, its five-owner family_of arm, RichTextBlock/Control/ContentPresenter/TextElement corresponding_property arms, subtype-aware owner checks, unit tests
  - crates/uno-element/tests/inheritance.rs — is_text_scale_factor_enabled_cross_dp_inherits_from_control_to_textblock

affects: [phase-3, FontIcon-port]

actuals:
  tokens: 2732    # chars/4 over the realized diff (10,930 chars)
  tasks: 2
  commits: 2      # measured: git rev-list --count 9bd28f36f3330d354a93e4e471811742b1def4aa..eeb1138e55e87af02b7e5825f1ad196b3c7696a2
plan_head_before: 9bd28f36f3330d354a93e4e471811742b1def4aa
plan_head_after: eeb1138e55e87af02b7e5825f1ad196b3c7696a2

tech-stack:
  added: []
  patterns:
    - "TextFamily owner resolution checks assignability (is_assignable_from) rather than exact type equality, matching WinUI's OfTypeByIndex"

key-files:
  created: []
  modified:
    - crates/uno-props/src/text_formatting.rs
    - crates/uno-element/tests/inheritance.rs

key-decisions:
  - "Family owner precedence for IsTextScaleFactorEnabled follows the plan: TextBlock, RichTextBlock, Control, ContentPresenter, TextElement; FontIcon's WinUI TextFormatting slot (icon.cpp:737) remains unmapped, as with the existing seven members, and is left to the FontIcon port plan"

requirements-completed: [OBJM-05]

coverage:
  - id: D1
    description: "Control.IsTextScaleFactorEnabled=false reaches a TextBlock inside a UserControl, with local shadowing, clear fallback and change notification on the TextBlock's own DP"
    requirement: "OBJM-05"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/inheritance.rs#is_text_scale_factor_enabled_cross_dp_inherits_from_control_to_textblock"
        status: pass
    human_judgment: false
  - id: D2
    description: "family_of maps Control, TextBlock, TextElement, ContentPresenter and RichTextBlock IsTextScaleFactorEnabled; corresponding_property returns each owner's own DP and resolves TextElement subtypes (Run) by assignability (WR-09)"
    requirement: "OBJM-05"
    verification:
      - kind: unit
        ref: "crates/uno-props/src/text_formatting.rs#text_formatting::tests::is_text_scale_factor_enabled_maps_every_owner"
        status: pass
      - kind: unit
        ref: "crates/uno-props/src/text_formatting.rs#text_formatting::tests::text_element_subtypes_resolve_family_properties"
        status: pass
    human_judgment: false

# Metrics
duration: 1 min
completed: 2026-12-16
status: complete
---

# Phase 02 Plan 19: IsTextScaleFactorEnabled in the text formatting family Summary

**Control.IsTextScaleFactorEnabled now inherits cross-DP to a TextBlock, and every text formatting owner lookup matches subtypes by assignability (OBJM-05, WR-09)**

## Performance

- **Duration:** 1 min
- **Started:** 2026-12-16T15:42:55Z
- **Completed:** 2026-12-16T15:43:45Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments
- Added the eighth `TextFamily` member `IsTextScaleFactorEnabled` with the five-owner `family_of` mapping (Control, TextBlock, TextElement, ContentPresenter, RichTextBlock) and the corresponding_property arms in the order TextBlock, RichTextBlock, Control, ContentPresenter, TextElement.
- Proved end to end that a UserControl with `Control.IsTextScaleFactorEnabled = false` makes its TextBlock content read `false`, with local shadowing, clear fallback and change notification on the TextBlock's own DP.
- Folded REVIEW WR-09: `is_text_block`, `is_content_presenter` and `is_text_element` now use `is_assignable_from`, so TextElement subclasses such as Run resolve family properties like WinUI's `OfTypeByIndex`.
- `inherited_properties.rs` was not touched; the existing family walk picks up the new arm unchanged.

## Task Commits

1. **Task 1: Tracer - Control.IsTextScaleFactorEnabled=false reaches a TextBlock inside a UserControl** - `28a8929` (fix)
2. **Task 2: Owner mapping for every family member matches subtypes (WR-09) and the RichTextBlock/ContentPresenter/TextElement arms** - `eeb1138` (fix)

**Plan metadata:** (docs commit follows)

## Files Created/Modified
- `crates/uno-props/src/text_formatting.rs` - `TextFamily::IsTextScaleFactorEnabled`, `family_of` arm, `corresponding_property` arms, assignability checks, `#[cfg(test)] mod tests`
- `crates/uno-element/tests/inheritance.rs` - `is_text_scale_factor_enabled_cross_dp_inherits_from_control_to_textblock`

## Decisions Made
- Owner precedence for the new family member is TextBlock, RichTextBlock, Control, ContentPresenter, TextElement (plan-specified).
- FontIcon also carries a TextFormatting slot in WinUI (`icon.cpp:737`) but none of the eight family members maps FontIcon; that breadth is outside this gap and is left to the FontIcon port plan.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
- Task 2's TDD RED was confirmed before GREEN (both new unit tests failed on the intended `None` assertions for `TYPE_RUN`), then the tests and the assignability change were committed together per the plan's single `fix(uno-props): ...` commit instruction (`workflow.tdd_mode` is false).

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- Verification gap 3 (OBJM-05 text scale) is closed; REVIEW WR-09 is folded.
- Workspace gates verified: `cargo test --workspace` (all suites pass, 0 failed), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask port-status --check` all exit 0.

## Self-Check: PASSED

- crates/uno-props/src/text_formatting.rs and crates/uno-element/tests/inheritance.rs exist
- Commits 28a8929 and eeb1138 are ancestors of HEAD
- All plan acceptance criteria and verification commands passed
