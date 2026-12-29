---
phase: 09-xaml-compiler-and-theme-trimming
plan: "02"
subsystem: xaml
tags: [rust, xaml, compiler, navigation, codegen]
requires:
  - phase: "09-01"
    provides: Shared folded documents, schema validation and conversion
provides:
  - Page and UserControl component initialization with named fields
  - Compiler library and CLI, fixture generation and CI drift check
  - Scoped schema registration and typed object graph emission
affects: [09-03, 09-05, 09-10, 09-11, 09-14, 09-15]
tech-stack:
  added: []
  patterns: [Checked-in Rust modules, scoped dynamic metadata, page-owned components]
key-files:
  created:
    - crates/uno-xamlc/src/main.rs
    - crates/uno-xamlc/src/types.rs
    - crates/uno-xamlc/src/emit/mod.rs
    - crates/uno-xamlc/src/emit/page.rs
    - crates/uno-xamlc/src/emit/object.rs
    - crates/uno-xamlc/src/emit/value.rs
    - crates/uno-xamlc/src/emit/ident.rs
    - crates/uno-xamlc/tests/emit_pages.rs
    - crates/uno-xamlc/tests/generated/pages/mod.rs
    - tools/xtask/src/xaml_gen.rs
  modified:
    - crates/uno-element/src/page.rs
    - crates/uno-element/tests/frame_navigation.rs
    - crates/uno-meta/src/dynamic_metadata.rs
    - crates/uno-xamlc/src/lib.rs
    - tools/xtask/src/main.rs
    - .github/workflows/ci.yml
key-decisions:
  - "Keep the page reference weak, including a named root, and own named children strongly."
  - "Resolve dynamic IDs by name at runtime and isolate compiler registrations on the calling thread."
requirements-completed: [XAML-05]
actuals:
  tokens: 29580
  tasks: 2
  commits: 3
plan_head_before: 27df3a61441d2e90d1e011cd94a83f62d0654ee8
plan_head_after: b1e6d7a863b2fc146b2d67140c407e88d867791f
duration: 22min
completed: 2026-12-20
status: complete
---

# Phase 09 Plan 02 — Compiled XAML pages

**Frame navigation now activates generated Rust page components with live named fields. The checked-in Values page produced the same properties and identical headless Skia pixels as the runtime loader.**

## Accomplishments and task commits

1. `393ce29` added the construction hook, component storage, Hello page tracer, compiler library and CLI, xtask jobs and CI drift check. Both initial and repeat tracer gates passed.
2. `3c92118` added failing identifier, directive and cycle checks plus loader diagnostics and drift tests.
3. `b1e6d7a` completed typed emission, collection and child attachment, namescopes, localization, app metadata, dependency ordering and fixture verification. Five XAML files produce seven checked-in Rust modules including the index and helpers. The realized implementation diff spans 33 files and 118,317 characters.

## TDD evidence

The Rust integration test `invalid_and_duplicate_names_fail_before_writing_rust` executed and failed at the expected assertion. Generation returned success for the Rust keyword `match`. The test executable produced JUnit output with one failure and exit 101. The GSD classifier returned `RED_EVIDENCE_OK`. The test and both other initial failures passed after implementation.

## Verification

- `cargo test -p uno-xamlc` passed 17 generated-page and CLI tests and 8 IR equivalence tests. The CLI test exercises the WebAssembly profile, success, drift, malformed input and preservation of existing output after an error.
- `cargo test -p uno-element --test frame_navigation` passed 41 tests including class-data availability, theme changes and cached return navigation. `cargo test -p uno-meta` passed 13 tests. Total across the three runs was 79.
- `cargo xtask xaml-gen`, `cargo xtask xaml-check`, `cargo xtask stub-gate`, `cargo xtask core-purity` and `git diff --check` passed. No generated page overrides `on_created`, embeds XAML or imports the compiler or loader. There is no compiler build script.
- Strict all-target Clippy with `--no-deps` passed for both `uno-xamlc` and `uno-meta`. The dependency-inclusive compiler command failed on the existing `clippy::type_complexity` findings in `uno-styling/src/framework_theming.rs` at lines 490 and 595. The existing unused `pane_title_element` warning also remains. Both are recorded in the phase deferred items.

## Deviations from Plan

- **Rule 3 — schema isolation.** The registry is append-only and the core purity gate rejected a worker thread. Added a scoped registry helper in `uno-meta` that restores the original registry on scope exit. An integration test checks isolation after successful and failed compilation. No gate changed.
- **Rule 2 — runtime dependencies.** The generated helpers use workspace core APIs for structured values, resources, binding conversions and imaging. Rendering tests use existing workspace graphics and composition crates. Only the existing workspace JSON reader and local path crates were used. No external package was added.
- **Rule 2 — ownership and validation.** A named root uses a weak field to prevent a page ownership cycle. Rust keywords are rejected with positions. App types use bases supported by the runtime foreign allocator. Children and dependency properties use runtime name lookups for dynamic IDs.

## Next Phase Readiness

The parent owns workspace-wide checks and shared planning state. Native tests exercise both parser profiles. Browser execution was outside this run. Dictionaries, templates, markup extensions, deferred loading and binding remain with their designated subsequent plans. The seven upstream class tracker rows remain assigned to 09-14.

## Self-Check: PASSED

Verified all 24 added files and all three task commits in this worktree. The final focused gates passed with the dependency lint exception recorded above.
