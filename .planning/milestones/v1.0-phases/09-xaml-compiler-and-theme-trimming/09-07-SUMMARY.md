---
phase: 09-xaml-compiler-and-theme-trimming
plan: "07"
subsystem: catalog
tags: [rust, xamlc, catalog, parity, ci]
requires:
  - phase: "09-15"
    provides: Generated catalog registry, by-use theme and size check
  - phase: "09-08"
    provides: Repeater tracker coverage
provides:
  - Separate compiled and loader renders with symmetric directory comparison
  - Theme flip and catalog IR equality tests
  - CI parity and size checks with tracker closure through Phase 9
affects: [catalog, xtask, ci]
actuals:
  tokens: 5844
  tasks: 3
  commits: 3
  plan_head_before: 3582ce7e8ba6db859dd58d6c8786b7e0920b207e
  plan_head_after: 5eb1a87f6a74d26c0afac593ea2e72a0d1b23ead
tech-stack:
  added: []
  patterns: [per-thread theme isolation, same-host image comparison]
key-files:
  created:
    - apps/catalog/tests/compiled_theme_flip.rs
  modified:
    - apps/catalog/tests/goldens_catalog.rs
    - crates/uno-host-headless/src/golden.rs
    - crates/uno-xamlc/tests/ir_equivalence.rs
    - tools/xtask/src/image_diff.rs
    - .github/workflows/ci.yml
key-decisions:
  - Run the full catalog test binary in each build to include tiered_matrix_candidates_render.
  - Load XAML into the Page activated by Frame to preserve navigation identity.
  - Gate same-host parity on both runners and keep cross-OS Uno comparison informational on Ubuntu.
requirements-completed: [XAML-05, XAML-06]
coverage:
  - id: D-11
    description: All 65 catalog files rendered separately in both builds
    requirement: XAML-05
    verification:
      - {kind: integration, ref: "cargo test -p catalog --test goldens_catalog", status: pass}
      - {kind: integration, ref: "cargo test -p catalog --features compiled --test goldens_catalog", status: pass}
    human_judgment: false
  - id: D-12
    description: Full pair coverage and unchanged Uno comparison
    requirement: XAML-05
    verification:
      - {kind: unit, ref: "cargo test -p xtask image_diff", status: pass}
      - {kind: integration, ref: "cargo xtask image-diff --compare-dirs target/golden-candidates-compiled target/golden-candidates --only=catalog-", status: pass}
      - {kind: integration, ref: "cargo xtask image-diff --all", status: pass}
    human_judgment: false
  - id: SC2
    description: Live theme changes on all 11 pages
    requirement: XAML-05
    verification:
      - {kind: integration, ref: "cargo test -p catalog --features compiled --test compiled_theme_flip", status: pass}
    human_judgment: false
  - id: SC4
    description: Desktop and WebAssembly catalog IR comparisons
    requirement: XAML-06
    verification:
      - {kind: integration, ref: "cargo test -p uno-xamlc --test ir_equivalence", status: pass}
    human_judgment: false
duration: 16min
completed: 2026-12-20
status: complete
---

# Phase 09 Plan 07 — Compiled catalog parity and CI gates

All 65 compiled catalog PNGs were byte-identical to their loader counterparts on Windows. The unchanged Uno comparison passed all 84 references.

## Task commits and failure evidence

1. `867cc03d` separated candidate paths and added directory comparison. The loader baseline passed 11 tests. The new directory test first failed on the unknown flag. After implementation all 13 image-diff tests passed, covering a changed pixel, policy selection, empty filters and both missing-file directions. During rendering the real Buttons comparison failed with two passes and one missing pointer-over capture. All three passed once that capture existed.
2. `8c8ae269` checked matrix names against the frozen 65 sidecars and added live theme changes and IR coverage. Holding compiled pages at Light made the Dark Buttons step fail on 30,959 of 737,280 pixels. Applying settings on both threads passed all 44 comparisons across Light, Dark, HighContrast and Light again. Both sides must change at every transition. All nine IR tests passed, including 11 pages under both profiles.
3. `5eb1a87f` added the five missing CI commands or flags identified by the initial workflow check. The updated YAML parsed and all required commands were present. The existing XAML drift and compiled Fluent steps remain. Both render and diff directories are uploaded. No tracker dispositions changed.

## Verification

- Both catalog golden suites passed 11 tests each on the final rerun. Every pair compared all 737,280 pixels with zero above threshold. The CPU and GL policies, references, sidecars and masks are unchanged from the recorded base.
- All 20 compiled catalog page tests passed, including all three dialog cases. All 181 compiled Fluent tests passed. Strict Clippy passed for xtask and the headless host across all targets, the compiled catalog golden and flip tests, and the IR test.
- The MSVC dist size check passed for 58 by-use units and 112 whole-theme units. XAML generation drift, strict XAML, template contract, corpus unknowns, stub, core purity, Skia, API generation and C header checks passed.
- Port status passed for phases 1 through 9 using the completed parent workspace log plus fresh focused test logs. The parent log had 4,730 passes and one existing ignored control-template doctest. No rows await Phase 9 or a 09-series plan.
- The parent owns the combined workspace run. WebAssembly was exercised as a parsing profile. Linux CI and a browser runtime were not run locally.

## Deviations from plan

The suggested `-- golden` filter skips the catalog matrix. Both CI invocations run the whole test binary. The catalog writes the host's final frame after activation and input, while other headless scenes can use the new directory helper. The flip test uses the runtime reader's existing-component entry to populate the actual navigated page and reuse grouped-list data. No dependency, compiler fix, policy change or deviation record was needed.

## Self-Check: PASSED

The three task commits descend from the recorded base. All six implementation paths exist and the guarded diff and whitespace checks passed.
