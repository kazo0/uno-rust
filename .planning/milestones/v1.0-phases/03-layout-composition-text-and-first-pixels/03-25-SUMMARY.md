---
phase: 03-layout-composition-text-and-first-pixels
plan: 25
subsystem: layout
tags: [grid, layout, gap-closure, B-CR-01, LAYT-02]
status: complete
gap_closure: true
requires: []
provides:
  - "Grid invalidate_definitions with WinUI semantics (always sets DEFINITIONS_CHANGED, always invalidates measure)"
affects: [uno-element Grid layout]
tech-stack:
  added: []
  patterns: []
key-files:
  created:
    - tracking/deviations/03-25-grid-invalidate-definitions.md
  modified:
    - crates/uno-element/src/grid.rs
    - crates/uno-element/tests/panels_grid.rs
decisions:
  - "Grid definition invalidation follows WinUI (Grid.h:215-218): unconditional measure invalidation; Uno's newly-set gate (Grid.h.cs:278-284) not ported, recorded as deviation 03-25"
metrics:
  duration: ~25min
  completed: 2026-12-16
actuals:
  tokens: 2500
  tasks: 2
  commits: 3
plan_head_before: a82954a88ed727fe5ca6bb479c5b30f2f2fca23e
plan_head_after: c85f432ff1bfdfd3db0992554903c63fe9c3e4ca
---

# Phase 03 Plan 25: Grid invalidate_definitions always invalidates measure Summary

`invalidate_definitions` now sets `DEFINITIONS_CHANGED` and invalidates the Grid's measure every time, as WinUI does. Before this, clearing every definition and adding one back left the flag stuck. The Grid was not re-measured and arranged nothing (B-CR-01).

## Tasks

| Task | Name | Commit | Files |
|------|------|--------|-------|
| 1 (RED) | Repro clear-then-re-add | a3538ff | crates/uno-element/tests/panels_grid.rs |
| 1 (GREEN) | Drop the newly-set gate in invalidate_definitions | 88b416b | crates/uno-element/src/grid.rs |
| 2 | Height change after re-add; deviation record | c85f432 | crates/uno-element/tests/panels_grid.rs, tracking/deviations/03-25-grid-invalidate-definitions.md |

## Verification

- RED: `grid_relayouts_after_definitions_cleared_and_readded` failed on HEAD (row-0 child slot 100x100 instead of 100x30).
- `grid_relayouts_on_height_change_after_readd` fails with the fix reverted locally (row-1 slot y 0, height 100). It passes with the fix. The revert was not committed.
- `cargo test -p uno-element --test panels_grid --no-fail-fast`: 107 passed, 0 failed.
- `cargo test -p uno-element -p uno-text -p uno-composition --no-fail-fast`: all targets ok, 0 failures.
- `cargo xtask stub-gate`: exit 0. `cargo xtask port-status --check`: exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0.
- `grep -v '^\s*//' crates/uno-element/src/grid.rs | grep -c 'if newly_set'` = 0. The deviation record has all 5 keys.

**Environment note:** this worktree has no `.cache/nuget` Skia DLL. Without `UNO_SKIA_LIB`, the font-dependent tests fail at library load. Two are affected: `when_definitions_cleared_and_empty` and port-status' `when_image_failed`. Neither is a code failure. Every run above used `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll`, which reads the main checkout's cached DLL without changing it.

## Deviations from Plan

None. The plan was executed as written. The local `build_cleared_and_readded_grid` helper is shared by both tests, as Task 2 allowed.

## Known Stubs

None.

## Self-Check: PASSED

- FOUND: crates/uno-element/src/grid.rs, crates/uno-element/tests/panels_grid.rs, tracking/deviations/03-25-grid-invalidate-definitions.md
- FOUND commits: a3538ff, 88b416b, c85f432
