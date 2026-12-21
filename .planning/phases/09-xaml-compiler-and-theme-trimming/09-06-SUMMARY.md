---
phase: 09-xaml-compiler-and-theme-trimming
plan: "06"
subsystem: xamlc
tags: [rust, xaml, fluent, reachability, skia]
requires:
  - phase: "09-16"
    provides: Compiled Fluent builders and loader equivalence
  - phase: "09-13"
    provides: Integrated page and template emission
provides:
  - Ordered by-use Fluent installation from XAML and explicit Rust types
  - Positioned missing-key and missing-style diagnostics
  - Live Button and ComboBox pixel comparisons across three themes
affects: ["09-15", "09-07"]
actuals:
  tokens: 25990
  tasks: 2
  commits: 2
  plan_head_before: e3ccc2aadba33f2784d3650692a466fb34df7700
  plan_head_after: 14d813d692dc6b953e5fdc1a5b335c873801da14
tech-stack:
  added: []
  patterns: [ordered unit closure, scoped resource lookup, generated builder arrays]
key-files:
  created:
    - crates/uno-xamlc/src/theme/graph.rs
    - crates/uno-xamlc/src/theme/reachable.rs
    - crates/uno-xamlc/tests/theme_units.rs
    - crates/uno-xamlc/tests/fixtures/byuse/
    - crates/uno-xamlc/tests/generated/byuse/
    - crates/uno-xamlc/tests/generated/byuse_combo/
    - crates/uno-xamlc/tests/generated/byuse_keys/
  modified:
    - crates/uno-xamlc/Cargo.toml
    - crates/uno-xamlc/src/lib.rs
    - crates/uno-xamlc/src/main.rs
    - crates/uno-xamlc/src/theme/mod.rs
    - crates/uno-xamlc/src/emit/mod.rs
    - crates/uno-xamlc/src/emit/resources.rs
    - tools/xtask/src/xaml_gen.rs
key-decisions:
  - Follow outgoing references from the full folded unit. Only emitted entries provide keys.
  - Keep each winning theme variant and emit builders in corpus order.
  - Resolve page references after app and package dictionaries are known.
requirements-completed: [XAML-05]
coverage:
  - id: D-07
    description: Priority01 and overlay bases, variant replacement and merge order
    requirement: XAML-05
    verification:
      - kind: integration
        ref: cargo test --locked -p uno-xamlc
        status: pass
    human_judgment: false
  - id: D-08
    description: Type and key dependencies, dictionary scopes, diagnostics and live pixel parity
    requirement: XAML-05
    verification:
      - kind: integration
        ref: cargo test --locked -p uno-xamlc --test theme_units
        status: pass
    human_judgment: false
  - id: D-09
    description: Feature selection and cache identity against the complete builder list
    requirement: XAML-05
    verification:
      - kind: integration
        ref: cargo test --locked -p uno-xamlc --features whole-theme --test theme_units
        status: pass
    human_judgment: false
duration: 24 min
completed: 2026-12-20
status: complete
---

# Phase 09 Plan 06 — Fluent theme reachability

**Button and ComboBox each select 28 of the 112 Fluent units. The key and Rust type fixture selects 30. Button and ComboBox match the whole compiled theme byte for byte in Light, Dark and HighContrast.**

## Implementation and failure evidence

1. `e6ce6502` added the graph, ordered closure, generated installation paths and Button tracer. The initial test failed because there was no installation module. The first HighContrast capture was blank on both paths. Supplying system text colors and advancing the headless clock through pending layout and brush transitions produced nonuniform frames. Each theme flip must change pixels and preserve the same template root.
2. `14d813d6` added scoped page keys, Rust list input, final graph traversal and regression coverage. Initial tests accepted NoSuchKey, omitted SliderVerticalWidth from a setter and rejected the CLI flag. The first diagnostic pointed at the attribute name. The compiler now uses the existing source position helper to locate the opening brace at MissingKey.xaml line 2 column 25. ItemsControl exercises a real activatable Control without a theme unit.

The independent loader comparison initially found missing SplitButton and TimePicker keys inside unsupported branches. Walking references across the entire folded unit added four files to the original 24. The graph still filters providers through the emitter's entry preparation, including primitive entries without class metadata. The comparison probes the original referenced keys against the loader in all three themes and reports missing or differently typed values. A separate failure demonstrated a Light-only local override trimming a Dark fallback. Local scope resolution now accounts for active theme dictionaries, merged sources and app resources regardless of input order.

## Verification

- Locked build passed for uno-xamlc and xtask. All 212 compiler tests passed with zero failures or ignored tests. All 14 theme_units tests passed independently in each feature mode. Skia comparisons use isolated UI threads, 220 by 80 RGBA frames and exact byte equality.
- Strict all-target Clippy passed for the compiler in both modes and for xtask. Generation, xaml-check, xaml-strict, stub-gate and core-purity passed. A deliberate byte change to the generated Button theme failed xaml-check. Restoring the original bytes returned the check to green.
- The port-status check passed with phases 1 through 8 closed using the parent merged-09-12 test log plus the fresh compiler run. No inventories, thresholds, guards, package dependencies or shared planning files changed.
- WebAssembly-profile generation and check passed for ComboBox. Its theme module matched desktop byte for byte. No browser execution or full workspace gate ran in this checkout. The parent owns workspace verification.

## Integration and 09-15 handoff

- Page emission hands its resolved IR directly to the selector. Small changes to emit/mod.rs and emit/resources.rs share the emitter's existing dictionary and entry rules. Eight existing test job constructors set the two new optional fields to None. Three fixture jobs keep the Button, ComboBox and key plus Rust selections independently testable.
- For the catalog set `theme: Some(uno_xamlc::ThemeMode::ByUse)` and `rust_types_file: Some(path)`. The CLI defaults to by-use and accepts `--rust-types FILE` with a JSON string array of short or fully qualified type names. Component-only library jobs can leave both fields unset. No Rust source scanning or unit manifest is involved.
- Call `generated::theme::install()` and merge its result into application resources. The consumer's `whole-theme` feature selects compiled::ALL. BY_USE_UNITS contains original corpus-relative paths matching UNIT_PATHS, in builder order. Use theme::unit_name for linker symbol paths.
- A temporary compile and drift check of all 11 catalog pages with NavigationView, NavigationViewItem and Frame selected 56 units. This exercises generation only. The actual Rust type list, naming convention, application wiring, dynamic tree checks and linker-map size evidence belong to 09-15. Runtime-only resource names outside markup cannot be inferred by this compiler.

## Self-Check: PASSED

Both implementation commits descend from the assigned base. All 37 implementation paths exist, the diff passed whitespace checks and the worktree was clean before this summary. The implementation diff measured 103,958 characters.
