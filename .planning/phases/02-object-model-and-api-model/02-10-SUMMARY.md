---
phase: 02-object-model-and-api-model
plan: "10"
subsystem: object-model
tags: [uno-props, precedence, animation, modified-value, template-bound, read-local-value, objm-02, objm-03]

requires:
  - phase: 02-object-model-and-api-model
    plan: "02-09"
    provides: DependencyObject sparse store, Value, single callout pipeline, custom DPs, SolidColorBrush

provides:
  - crates/uno-props/src/modified_value.rs — BaseSource (Default < Inherited < BuiltInStyle < Style < Local) and ModifiedValue (animated value, local-newer flag, stop-template-binding flag)
  - crates/uno-props/src/property_system.rs — Entry { local, style, built_in_style, modifier, template_bound }; set/clear_value_with_source, set/clear_animated_value, is_animated, get_animation_base_value, base_value_source, set_template_bound, full read_local_value/clear_value
  - crates/uno-props/src/dependency_object.rs — LocalValue::TemplateBound; drain_owned releases objects held at every level
  - crates/uno-props/tests/precedence.rs — 14 tests (matrix, edge cases, 5 ported Uno tests)

affects: [02-12, 02-15, phase-4 styles/animation/TemplateBinding]

actuals:
  tokens: 12814   # chars/4 over the realized diff (51,256 chars)
  tasks: 2
  commits: 2      # measured: git rev-list --count af6b1636..7af4918
plan_head_before: af6b1636b962a9991732f3b3846553892ecfae10
plan_head_after: 7af4918dd14e05bb7adab9d0c1202c0956a4ee7a

tech-stack:
  added: []
  patterns:
    - "Every level change runs one path (UpdateEffectiveValue): read old effective, mutate the entry inside one borrow, drop displaced values after the borrow, re-read, call out only if changed"
    - "Store entries are created on demand and removed when they hold nothing (sparse)"

key-files:
  created:
    - crates/uno-props/src/modified_value.rs
    - crates/uno-props/tests/precedence.rs
  modified:
    - crates/uno-props/src/property_system.rs
    - crates/uno-props/src/dependency_object.rs
    - crates/uno-props/src/dependency_property.rs
    - crates/uno-props/src/lib.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Propagation.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Weak.cs.json

key-decisions:
  - "A local value set under an active animation becomes effective (WinUI fvsLocalValueNewerThanAnimatedValue, ModifiedValue.cpp:255-282; Uno matches) until the animation writes again; the plan's 'no callback' expectation was wrong against both upstreams"
  - "ModifiedValue holds only the animated value and flags; the store entry keeps every base level (WinUI reads style values from the Style object, the port stores them), so the base is resolved from the entry, not cached"
  - "Any base re-evaluation sets local_newer = (base is Local), mirroring CModifiedValue::SetBaseValue; set_animated_value clears it"
  - "Template-bound bit: set_template_bound sets it; explicit set_value/clear_value stops it, deferred to clear_animated_value when animated (framework.cpp:430-460)"
  - "set/clear_value_with_source reject Default and Inherited with new PropertyError::InvalidSource; Style/BuiltInStyle writes use the same ReadOnly + kind validation as set_value; set_animated_value uses kind validation"
  - "No WinUI-vs-Uno disagreement found, so no tracking/deviations/02-10-precedence-winui-differs.md (plan allows its absence)"

requirements-completed: [OBJM-02, OBJM-03]

coverage:
  - id: D1
    description: "Precedence matrix: default -> built-in style -> style -> local -> animated and back, with exact (old, new) callback sequence and base source after each of 13 steps"
    requirement: OBJM-02
    verification:
      - kind: unit
        ref: "crates/uno-props/tests/precedence.rs#precedence_matrix_values_sources_and_callbacks"
        status: pass
    human_judgment: false
  - id: D2
    description: "ReadLocalValue (TemplateBound / Unset over a non-local base), GetAnimationBaseValue, clear-local under animation, local newer than animated value, validation, re-entrancy, release"
    requirement: OBJM-03
    verification:
      - kind: unit
        ref: "crates/uno-props/tests/precedence.rs (8 behaviour tests)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Uno precedence tests ported or re-dispositioned; no awaiting:02-10 left"
    requirement: OBJM-02
    verification:
      - kind: other
        ref: "cargo xtask port-status --check (exit 0; property_system.rs 35/116 ported, 35/35 passing)"
        status: pass
    human_judgment: false

duration: 13 min
started: 2026-12-16T04:52:00Z
completed: 2026-12-16T05:05:00Z
status: complete
---

# Phase 2 Plan 10: Value precedence stack with animation modifier Summary

**`uno-props` now resolves Local > Style > BuiltInStyle > Default with an animation modifier on top, following WinUI's `EvaluateBaseValue`/`EvaluateEffectiveValue`. It also has `GetAnimationBaseValue`, a template-bound bit with WinUI's `ReadLocalValue` behaviour, and every level change goes through the one 02-09 callout path. 14 new tests pass and 5 Uno precedence tests are ported.**

## Performance

- **Duration:** about 13 min
- **Tasks:** 2/2
- **Files:** 2 created, 7 modified
- **Tests:** `cargo test -p uno-props`: 74 passed (57 store, 3 reentrancy, 14 precedence)

## Accomplishments
- `BaseSource` and `ModifiedValue` (`modified_value.rs`, ported from `ModifiedValue.h`/`.cpp`).
- `Entry` stores the local, style and built-in-style levels, the animation modifier and the template-bound bit. Empty entries are removed, so the store stays sparse.
- New store calls: `set_value_with_source`, `clear_value_with_source`, `set_animated_value`, `clear_animated_value`, `is_animated`, `get_animation_base_value`, `base_value_source`, `set_template_bound`, and `LocalValue::TemplateBound`.
- Re-entrant callouts work: a callback can change any level of the property that is firing and no borrow panics.
- Inventories: 5 Uno tests ported. The rest have new dispositions: style-object tests are `awaiting:phase4:style`, inheritance tests are `awaiting:02-15:inheritance`, DataContext leak tests are `awaiting:phase4:binding`, the UnsetValue sentinel test is `awaiting:02-14:unset-value-sentinel`, and Uno's DefaultValue-precedence API test is `n/a:uno-only-precedence-api`.

## Task Commits

1. **Task 1: Tracer – full precedence stack and matrix test** - `2ca650a` (feat)
2. **Task 2: ReadLocalValue, template-bound, edge cases, ported Uno tests** - `7af4918` (test)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug in plan spec] A local value set under an active animation is effective**
- **Found during:** Task 1, reading `ModifiedValue.cpp`
- **Issue:** The plan's must-have and Task 2's behaviour list said that setting a local value under an active animation leaves the effective value unchanged and fires no callback. WinUI does the opposite. `CModifiedValue::SetBaseValue(Local)` sets `fvsLocalValueNewerThanAnimatedValue`, and `GetEffectiveValue` then returns the local value until the next `SetAnimatedValue`. Uno's `DependencyPropertyDetails.CurrentHighestValuePrecedence` does the same, so this is not a WinUI-vs-Uno disagreement and needs no deviation file.
- **Fix:** Implemented the WinUI behaviour. `local_set_under_animation_is_newer_until_the_animation_writes_again` asserts the change and the callback sequence. Clearing the animation still restores the local value with one callback. Clearing the local value under an animation fires nothing, as the plan says.
- **Commit:** `2ca650a`, `7af4918`

**2. [Design] `ModifiedValue` does not cache the base value**
- The plan sketched `ModifiedValue { base, base_source, animated }`. The entry already stores every base level, so the base is resolved from the entry each time. A cached copy would have to be kept in sync. `ModifiedValue` holds the animated value and the `local_newer` and `stop_template_binding` flags.

**3. [Scope] Two more inventories updated**
- `Given_DependencyProperty.Propagation.cs.json` (3 tests) and `Given_DependencyProperty.Weak.cs.json` (1 test) also held `awaiting:02-10` dispositions. The plan's `<files>` listed only `Given_DependencyProperty.cs.json`. These inventories were changed only to clear the `awaiting:02-10` entries.

**4. [API] New `PropertyError::InvalidSource`**
- Returned when `set_value_with_source` or `clear_value_with_source` is called with `Default` or `Inherited`.

### TDD note
Task 2 is `tdd="true"`, but there was no separate failing (RED) run. Task 1's implementation was already complete, so the Task 2 tests passed on their first run, the same as in plan 02-09.

## Known Stubs
None. `BaseSource::Inherited` exists, but nothing produces it until plan 02-15 adds inheritance. FillBehavior=HoldEnd (`ClearAnimatedValue`'s `holdEndValue`) is not taken: an animation caller can do the same with `set_value`.

## Follow-ups for the orchestrator
- `When_Setting_UnsetValue_Then_Property_Reverts_To_Default` is now `awaiting:02-14:unset-value-sentinel`. In WinUI, `SetValue(UnsetValue)` maps to `ClearValue` at the DXaml boundary (`DependencyObject.cpp:1543`). That mapping belongs in the ABI (02-14), but plan 02-14 does not mention it yet.

## Verification
- `cargo test -p uno-props`: exit 0, 74 passed (precedence binary: 14 passed)
- `cargo test -p uno-props -- --list` lists `when_each_precedence_set_then_highest_wins`
- `cargo clippy -p uno-props --all-targets -- -D warnings`: clean
- `cargo xtask stub-gate`: exit 0
- `cargo xtask port-status --check`: exit 0
- `grep -c 'awaiting:02-10'` over every DependencyProperty inventory: 0
- `modified_value.rs` line 1 is `//! Port of:` and cites `winui@14364e6c src/dxaml/xcp/core/inc/ModifiedValue.h`; neither it nor `property_system.rs` contains `Coercion`

---
*Phase: 02-object-model-and-api-model*
*Completed: 2026-12-16*

## Self-Check: PASSED

- Files exist: `crates/uno-props/src/modified_value.rs`, `crates/uno-props/tests/precedence.rs`
- Commits `2ca650a` and `7af4918` are ancestors of HEAD
