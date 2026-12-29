---
phase: 09-xaml-compiler-and-theme-trimming
plan: "01"
subsystem: xaml
tags: [rust, xaml, compiler, fluent, textblock]
requires:
  - phase: "06"
    provides: Runtime XAML reader, object writer and embedded Fluent resources
provides:
  - Shared parser and folded object trees for the loader and compiler
  - Schema validation, name resolution and attribute conversion for the compiler
  - Mixed-content whitespace handling for inline collections
affects: [09-02, 09-16, uno-xaml, uno-xamlc, uno-theme-fluent]
actuals:
  tokens: 16687
  tasks: 3
  commits: 3
plan_head_before: 5e8ffa43fcd1cc826463c01b2e93ddb6d5b724ca
plan_head_after: f545662a0d75290acca8ec80313300d2478133ec
tech-stack:
  added: []
  patterns: [Shared parse_and_fold entry, backend-specific production options]
key-files:
  created:
    - crates/uno-xaml/src/front_end.rs
    - crates/uno-xamlc/src/front_end.rs
    - crates/uno-xamlc/tests/ir_equivalence.rs
    - crates/uno-xaml/tests/text_block_whitespace.rs
  modified:
    - crates/uno-xaml/src/parser.rs
    - crates/uno-xaml/src/loader.rs
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-theme-fluent/src/lib.rs
key-decisions:
  - "Keep runtime limits and compiler options independent while sharing the parser and object fold."
  - "Load the three upstream TextBlock pages in uno-xaml tests so uno-element needs no new dependency."
requirements-completed: [XAML-06]
coverage:
  - id: D1
    description: Equal loader and compiler IR on both profiles with production options
    requirement: XAML-06
    verification:
      - kind: integration
        ref: cargo test -p uno-xamlc --test ir_equivalence
        status: pass
    human_judgment: false
  - id: D2
    description: Mixed-content whitespace through the parser and the runtime loader
    requirement: XAML-06
    verification:
      - kind: integration
        ref: cargo test -p uno-xaml --test parse --test text_block_whitespace
        status: pass
    human_judgment: false
duration: 96min
completed: 2026-12-20
status: complete
---

# Phase 09 Plan 01: Shared XAML front end

**The runtime loader and compiler share a single parse and fold operation. Both produce equal positioned documents and object trees across the Fluent resource corpus under the Skia Desktop and WebAssembly profiles.**

## Performance

Three tasks changed 21 files. Elapsed time includes the interruption between the original work and recovery, starting from the plan ledger at 2026-12-20T19:20:37Z. The realized diff contains 66,747 characters.

## Accomplishments and task commits

1. `71b4aef` added the `uno-xamlc` workspace library and routed both backends through `parse_and_fold`. The runtime reader retains untrusted limits. Compiled pages keep unresolved entries visible.
2. `a80c4de` exposed `SchemaContext`, validation, deferred-root checks and conversion while keeping `DocumentInfo` and `Env` crate-private. Tests compare production options, conditional branches, unknowns, malformed input and the Fluent corpus.
3. `f545662` applied mixed-content whitespace rules, including inherited `xml:space`, significant spaces between inlines and trimming beside `LineBreak`. The three upstream TextBlock tracker entries are now ported.

## Verification

- The affected crates built. The combined `uno-xaml` and `uno-theme-fluent` run passed 280 tests. The `uno-element` TextBlock suite passed 70 tests.
- Recovery reran 23 parser tests, 3 upstream TextBlock page tests, 8 IR equivalence tests and 12 Fluent template contract tests. All passed. The parser, page and contract counts overlap the combined run.
- `port-status --check`, `stub-gate`, `core-purity` and `git diff --check` passed. No pending `awaiting:phase9:xaml-whitespace` row remains.
- Strict Clippy passed for the two XAML crates with `--no-deps`. The dependency-inclusive command failed in unchanged `uno-styling` code. See `deferred-items.md`. Cargo also reported the as-yet unused `uno-xamlc` workspace entry and the existing unused `pane_title_element` field.
- The profile comparison ran on the native host. Browser execution and compiler code generation are outside this plan.

## Deviations from Plan

- **Rule 3 — test placement.** The recovered tests live in `crates/uno-xaml/tests/text_block_whitespace.rs`. The planned `uno-element` test target lacks a loader dependency. Keeping the tests alongside the loader avoids adding one. The fixtures retain upstream names and the test helper omits the theme-dependent page background at load time. The Rust functions use repository snake case and cite the exact upstream methods.
- **TDD evidence.** The interrupted execution supplied a completed task 2 commit and a combined task 3 working tree with implementation and tests. No separate failing-test commits or RED evidence were available for those tasks. Recovery verified the existing work without rewriting history.

## Next Phase Readiness

The compiler can consume the shared object trees and schema helpers. The orchestrator owns shared roadmap, state and requirements updates.

## Self-Check: PASSED

Verified all eleven added implementation, fixture and test files, both planning documents and all three task commits in the recovery worktree.
