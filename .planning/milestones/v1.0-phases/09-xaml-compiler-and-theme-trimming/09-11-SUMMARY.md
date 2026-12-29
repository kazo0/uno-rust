---
phase: 09-xaml-compiler-and-theme-trimming
plan: "11"
subsystem: xamlc
tags: [xaml, compiler, deferral, diagnostics]
requires:
  - phase: "09-04"
    provides: Page and template event handlers, compiler jobs and Rust sidecar validation
provides:
  - Explicit loader opt-out and per-job coverage
  - Profile branch reporting and literal deferred subtree compilation
  - Positioned diagnostics and parser-error ports
affects: ["09-12", "09-13", "09-16", "10"]
actuals:
  tokens: 25321
  tasks: 3
  commits: 5
  plan_head_before: 3859814eb59e32fd7209932db4b6fe5c4466cd89
  plan_head_after: 01e80b2a8efe7c1845f79869ccfdeee60143cac5
tech-stack:
  added: []
  patterns: [shared parser decisions, generated function pointers, weak namescope owners]
key-files:
  created:
    - crates/uno-xamlc/src/coverage.rs
    - crates/uno-xamlc/src/emit/deferred.rs
    - crates/uno-xamlc/tests/build_modes.rs
    - crates/uno-xamlc/tests/diagnostics.rs
    - tracking/deviations/09-11-compiler-constructs.md
    - tracking/upstream-tests/uno/src/SourceGenerators/Uno.UI.SourceGenerators.Tests/XamlCodeGeneratorTests/Given_Parser.Errors.cs.json
  modified:
    - crates/uno-xaml/src/loader.rs
    - crates/uno-xaml/src/parser.rs
    - crates/uno-xaml/src/node.rs
    - crates/uno-xamlc/src/emit/mod.rs
    - crates/uno-xamlc/src/emit/object.rs
    - tools/xtask/src/xaml_gen.rs
key-decisions:
  - Populate the already activated subclass to preserve page identity.
  - Record branch decisions when the shared parser evaluates them.
  - Reserve deferred names during compilation and register descendants on realization.
requirements-completed: [XAML-05]
coverage:
  - id: D1
    description: Opted-out navigation, pixel equivalence, positioned failure without opt-out and byte drift
    requirement: XAML-05
    verification:
      - {kind: integration, ref: "cargo test -p uno-xamlc --test build_modes", status: pass}
      - {kind: integration, ref: "cargo xtask xaml-check", status: pass}
    human_judgment: false
  - id: D2
    description: Desktop and WASM branch selection, literal deferral and realization
    requirement: XAML-05
    verification:
      - {kind: integration, ref: "cargo test -p uno-xamlc --test build_modes", status: pass}
    human_judgment: false
  - id: D3
    description: Positioned errors and 18 upstream parser cases
    requirement: XAML-05
    verification:
      - {kind: integration, ref: "cargo test -p uno-xamlc --test diagnostics", status: pass}
      - {kind: integration, ref: "cargo xtask port-status --check --test-log target/final-combined.log", status: pass}
    human_judgment: false
duration: 16min
completed: 2026-12-20
status: complete
---

# Phase 09 Plan 11 Summary

**The compiler reports the selected backend and profile for every source, emits lazy element builders and rejects invalid assignments at source positions.**

## Accomplishments

- Only the private root directive selects runtime loading. Six jobs now drift-check sorted JSON. A navigated opt-out and a loader page produced identical nonuniform Skia pixels.
- Conditional platform and predicate choices are captured before skipped branches disappear. Literal Load and Lazy instantiate through ElementStub with weak ownership and definition scope.
- The diagnostics suite exercises all 18 cases in the pinned Uno parser-error inventory, reduced to relevant expressions. The construct matrix documents supported forms, planned work and differences.

## Task commits

| Task | Commits | Result |
| --- | --- | --- |
| 1 | `fae35487` | Explicit loader mode and coverage |
| 2 | `0fb8e7b2`, `19e761af` | Failing profile and deferral controls followed by implementation and runtime parity |
| 3 | `1b7c3931`, `01e80b2a` | Failing diagnostics cases followed by fixes, matrix, inventory and lint cleanup |

## Verification

- Focused locked build and tests for uno-xaml and uno-xamlc passed. All 314 tests passed with zero ignored, including 7 build-mode and 27 diagnostics cases. The diagnostics listing confirmed 27 tests.
- Clippy for both packages and all targets passed with warnings denied. XAML drift, stub-gate, core-purity and diff whitespace checks passed.
- Negative controls failed as intended for removed, invalid, misplaced or wrong-namespace opt-outs, wrong output profile, altered coverage, invalid deferral, bound Load, invalid handler signatures, duplicate assignments and duplicate deferred names.
- Captured the inventory in a disposable workspace under target with only this plan's source header. Verified pinned blob `21310b806770ffffa5fae5a0a9b446ac4619619c` and each passing test before applying 18 rows. Port status passed 18/18 using parent evidence for base `3859814e` combined with fresh focused results. Removing the WMC0907 result in a disposable log caused the expected violation. The unmodified evidence passed again.

## Deviations from Plan

- The existing load_with_options allocates a separate root. Its new shared load_into_with_options path uses the object writer's existing in-place support to preserve navigation type, resources and namescope. The generated module embeds source only on opt-out.
- The parent approved narrow edits to loader.rs, the split object, event, template and markup emitters and the obsolete rejection list in emit_pages.rs. Positive parity and invalid-input tests replace the old unconditional rejection of deferral.
- The upstream generator aggregates errors. The Rust compiler returns the first, so multi-error ports compile each offending assignment independently. Conditional duplicate members previously compiled successfully. They now fail at the second assignment.
- Clippy prompted direct return of bare deferred roots and fixed-size pixel iteration. No dependency, lock, shared planning state or other inventory changed.

## Threat flags and handoff

T-9-16 and T-9-31 have executable negative controls. No installations occurred. WASM was compiled in memory as a XAML profile only. A checked-in WASM job belongs to Phase 10. Bound Load and Phase remain positioned errors pending 09-12 and 09-13. Loader-backed pages link the runtime reader and have no generated content fields or event wiring. Workspace-wide validation and shared state updates belong to the parent.

## Self-Check: PASSED

All five implementation commits and the listed artifacts were verified against the isolated checkout.
