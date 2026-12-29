---
phase: 09-xaml-compiler-and-theme-trimming
plan: "12"
subsystem: xamlc
tags: [rust, xaml, xbind, binding, events, deferral]
requires:
  - phase: "09-05"
    provides: Scanned field types, parsed paths and generated OneTime assignments
  - phase: "09-11"
    provides: ElementStub builder and deferred namescope registration
provides:
  - Generated BindableObject notifications shared by compiled and runtime binding
  - Tracked fields, dependency properties, conversion and triggered TwoWay writes
  - Function arguments, bound event methods and bound Load on visual components
affects: ["09-13"]
actuals:
  tokens: 38606
  tasks: 3
  commits: 3
  plan_head_before: 97303f839f1404ceeb1d8fe6688417c0bdd2953c
  plan_head_after: 207ec0879237604e6eaf6c55626e79c5a887d3b8
tech-stack:
  added: []
  patterns: [weak callback slots, subscription snapshots, typed getters, dependency property observers]
key-files:
  created:
    - crates/uno-xamlc/tests/fixtures/xbind/OneWayPage.xaml
    - crates/uno-xamlc/tests/fixtures/xbind/OneWayPage.xaml.rs
    - crates/uno-xamlc/tests/fixtures/xbind/ActionControl.xaml
    - crates/uno-xamlc/tests/fixtures/xbind/ActionControl.xaml.rs
    - tracking/deviations/09-12-xbind-modes.md
  modified:
    - crates/uno-xamlc/src/bind/
    - crates/uno-xamlc/src/code_behind.rs
    - crates/uno-xamlc/src/emit/
    - crates/uno-xamlc/tests/xbind.rs
    - crates/uno-xamlc/tests/build_modes.rs
    - crates/uno-xamlc/tests/generated/xbind/
    - tools/xtask/src/xaml_gen.rs
key-decisions:
  - Use the generated BindableObject for field changes and existing dependency property observers for metadata steps.
  - Retain a bound stub while its replacement occupies the parent slot.
  - Allow explicit updates through the generated component and preserve LostFocus as the default for TextBox.Text.
requirements-completed: [BIND-03]
coverage:
  - id: D1
    description: Verify shared field notifications, subscriber removal and reentrant writes
    requirement: BIND-03
    verification:
      - kind: integration
        ref: cargo test -p uno-xamlc --test xbind
        status: pass
    human_judgment: false
  - id: D2
    description: Verify triggered TwoWay updates, converters, nulls, fallbacks and dependency property detach
    requirement: BIND-03
    verification:
      - kind: integration
        ref: cargo test -p uno-xamlc --test xbind
        status: pass
    human_judgment: false
  - id: D3
    description: Verify functions, events, load cycles, release and source positions
    requirement: BIND-03
    verification:
      - kind: integration
        ref: cargo test -p uno-xamlc
        status: pass
    human_judgment: false
duration: 17 min
completed: 2026-12-20
status: complete
---

# Phase 09 Plan 12 — Compiled page and UserControl bindings

**A generated component now updates compiled and runtime bindings from one field notification. TwoWay edits flow back to the source, and a bound Load can repeatedly replace and restore its subtree.**

## Task commits

1. `20779add` generated the shared BindableObject surface. The tracer first failed at the old OneTime restriction. It passes with the component wrapped by ExternalObjectReference as DataContext, including a silent field edit, explicit notification, reentrant setter and removal of a later subscriber during dispatch.
2. `efcaad95` added tracked dependency property reads, write-back, triggers and conversion. The expanded fixture initially failed at the TwoWay restriction. The final tracker reads the deviation note as UTF-8 after correcting its Windows encoding.
3. `207ec087` validates component and helper event methods, tracks function arguments, and retains bound stubs. The initial event fixture failed at OnClick. A further regression test found that a target callback changing its own source left the editor stale. The link now repeats a pending refresh after finishing the write. Three unload cycles verify slot identity, namescope cleanup and release, including while an old element is still held.

## Integration and deviations

- The generation job reads all positive xbind fixtures. The negative file now ends in .xaml.in and still compiles under its original logical path in the diagnostic test. The prior build-mode rejection for bound Load now checks the unknown member at line 2, column 36. Invalid literal checks retain their original positions.
- Read the compiler assignments, triggers and step generators at winui@14364e6c and XBindEventInitializerDefinition at uno@2644c82a6f. The plan requires Explicit and allows BindBack on fields in addition to the pinned function form. Use `component.update_source(&target, property)` for Explicit. TextBox.Text defaults to LostFocus. PropertyChanged writes while typing.
- Helper structs use owned snapshots and notify at their root. Dynamic field access covers values representable by uno_props::Value. Indexes refresh when an observed path changes. Collection mutation alone does not trigger a refresh. See tracking/deviations/09-12-xbind-modes.md.
- The external DataContext tracer clears the strong wrapper before teardown. Compiled links use weak owners, release their event slots and unregister property and focus observers on drop. No RefCell borrow crosses subscriber or method calls. The tests check weak release, callback counts and live slots.
- This is the page and UserControl portion of BIND-03. DataTemplate binding remains with 09-13. The deferred builder supports events, while compiled property bindings inside deferred recipes remain outside the page assignment pass.

## Verification

- Locked build of uno-xamlc and xtask passed. All 182 compiler tests passed, including 21 xbind and 26 xbind_parser tests. All 79 xtask tests passed. No failures or ignored tests. Evidence is in target/compiler-tests.log, target/xbind-final.log and target/xtask-tests.log.
- xaml-gen, xaml-check, stub-gate, core-purity and all-target Clippy with warnings denied passed. The port-status check for closed phases 1 through 8 passed, including 24/24 parser cases. target/combined.log uses the parent merged-09-05-tests.log plus the fresh compiler log. target/tracker.log records the result.
- WebAssembly profile generation and check passed in target/09-12-wasm. Generated Rust matched desktop byte for byte. No browser or WebAssembly runtime was run. The parent owns full workspace integration.
- git diff --check passed. The existing duplicate-module check in emit/mod.rs has a pre-existing rustfmt line-wrap difference. All new formatting differences were corrected.

## Self-Check: PASSED

All 24 implementation paths exist. Three generated types implement BindableObject and expose notify_title_changed. The three local task commits descend from the requested starting commit. The token estimate uses the 154,424-character implementation diff divided by four. No dependency, reference checkout, guard, threshold, unrelated tracker or shared planning file changed.
