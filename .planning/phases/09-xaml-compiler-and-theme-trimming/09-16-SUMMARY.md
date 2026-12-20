---
phase: 09-xaml-compiler-and-theme-trimming
plan: "16"
subsystem: xamlc
tags: [fluent, resources, compiler, templates, skia]
requires:
  - phase: "09-11"
    provides: Shared XAML front end, template recipes, markup extensions and deferred elements
provides:
  - 112 independently selectable Fluent resource units
  - Compiled theme installation and loader parity coverage
affects: ["09-06", "09-15", "10"]
actuals:
  tokens: 1888074
  tasks: 2
  commits: 2
  plan_head_before: 41272056d72245c3aa93d423c5a52f84d840cf0b
  plan_head_after: 1507d2face5758bf60ce04a78b8f4cd14d4cb702
tech-stack:
  added: []
  patterns: [lazy resource factories, named per-unit data, ordered unit installation]
key-files:
  created:
    - crates/uno-xamlc/src/theme/mod.rs
    - crates/uno-theme-fluent/src/compiled/mod.rs
    - crates/uno-theme-fluent/tests/compiled_theme.rs
  modified:
    - crates/uno-xamlc/src/emit/resources.rs
    - crates/uno-xamlc/src/lib.rs
    - crates/uno-theme-fluent/src/lib.rs
    - crates/uno-theme-fluent/build.rs
    - crates/uno-theme-fluent/Cargo.toml
    - crates/uno-theme-fluent/tests/template_contract.rs
    - tools/xtask/src/xaml_gen.rs
    - .github/workflows/ci.yml
key-decisions:
  - Cache the current ordered selection of builder functions per thread.
  - Use the existing shared markup extension API with precompiled Binding arguments.
requirements-completed: [XAML-05]
coverage:
  - id: D1
    description: Whole-theme dictionary, style, drop and merge parity
    requirement: XAML-05
  - id: D2
    description: Forty contracts on both backends and twelve live render comparisons
    requirement: XAML-05
status: complete
duration: 30 min
completed: 2026-12-20
---

# Phase 9 Plan 16 — Compiled Fluent theme

The Fluent theme now installs from 112 independently selectable Rust builders. The loader keeps its own embedded merged dictionary and install cache.

## Implementation

- `1460a31c` adds the generator, drift check, optional compiled backend, installation cache and dictionary tests. The shared front end parses each file with the corpus options. The builders use lazy factories, replace existing keys in order, remove earlier top-level keys when a theme key appears and fold Dark into Default. The generated index records 49 dropped entries with source positions. Units with literal data pack their UTF-8 bytes and offsets into a named DATA static. Ten files have no surviving entries and carry no literal payload.
- `1507d2fa` runs all 40 JSON contracts against each backend, adds the live theme-flip tests and enables the compiled suite in CI. Separate threads isolate the application dictionaries. Each Button, CheckBox, ToggleSwitch and TextBox keeps its template through Light, Dark and HighContrast. The tests require exact RGBA equality with the loader and changed pixels after each flip.

## Measurements

The final `cargo build --locked -p uno-theme-fluent --features compiled` took 31.44 seconds wall time with dependencies already built, one Cargo job, no incremental build and dev debug information disabled. The 114 generated Rust files total 101,189 lines and 7,361,313 bytes. Linker-map attribution and size comparisons remain with 09-15.

## Integration notes and deviations

- The crate already depended on uno-element. Existing dev dependencies uno-meta, uno-types and uno-anim now serve generated code as normal workspace dependencies. No new package or lockfile change was needed. Bindings use compiler-validated argument trees and the shared extension resolver. No compiled builder invokes the XAML parser or loader.
- The loader retains keyed styles with unported targets. Its member walk can skip unavailable properties or setters, keep a live unresolved theme expression, leave an unsupported Vector3 translation unset, or retain an empty TransitionCollection. Compiled units mirror these cases. A metadata-only ThemeShadow retains its lazy key and yields null when activation fails. The merge and install code for the loader is unchanged.
- The dictionary has no key iterator. The test derives candidate keys from every input file, including shadowed keys and the injected fonts, and probes each local dictionary independently. It resolves the loader's dropped-entry coordinates against the merged XAML to compare the key multiset. The oracle checks value types and style metadata. Pixel parity covers the four requested controls.
- The worktree stayed on its assigned branch. Shared planning files, tracked inventories and pinned source checkouts were untouched. The parent owns workspace-wide integration.

## Verification

- The locked compiler suite passed 103 tests. The locked Fluent suite passed 170 tests without the feature and 175 with it. No tests failed or were ignored. Both backend contract tests and all four compiled-theme integration tests passed.
- All-target Clippy with warnings denied passed for uno-theme-fluent with compiled enabled, uno-xamlc and xtask. The compiler files, xtask job and new integration test passed rustfmt checks.
- Generation, xaml-check, xaml-strict, corpus-unknowns --check (89 baseline names), template-contract --check, stub-gate and core-purity passed. The WebAssembly compiler profile matched the checked-in units byte for byte. No browser execution was performed. Both dev and optimized test rlibs contained 102 distinct per-unit DATA symbol paths.
- A deliberate byte edit to the Button unit failed xaml-check and was restored. Removing DefaultButtonStyle in a temporary negative test broke a dependent static resource lookup. Invalid known entries, malformed type extensions and non-shared aliases have compiler regression coverage.
- The port tracker passed with phase7 and phase8 closed using the parent’s merged-09-11-combined.log plus fresh logs from all three suites. No inventories were recaptured.

## Self-Check: PASSED

Both implementation commits are ancestors of the summary. All 124 changed paths exist, no tracked files were deleted, and the implementation diff passed whitespace checks. The diff measured 7,552,296 characters before the summary commit.
