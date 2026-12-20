---
phase: quick-261220-oiv
plan: 01
subsystem: catalog
tags: [rust, goldens, concurrency]
requires: []
provides: [single write for the shared Buttons PNG]
affects: [catalog golden tests]
plan_head_before: a5abbe9fca71b6c7e18b67473a24e1fa5434434c
plan_head_after: 168d3040bd568db20b6fde17df058ce6634d4587
actuals:
  tasks: 1
  commits: 1
  tokens: 462
tech-stack:
  added: []
  patterns: [std::sync::Once]
key-files:
  created: [261220-oiv-PLAN.md, 261220-oiv-SUMMARY.md]
  modified: [apps/catalog/tests/goldens_catalog.rs]
key-decisions:
  - Synchronize only the PNG write for the exact tracer case.
requirements-completed: []
duration: 8min
completed: 2026-12-20
status: complete
---

# Quick 261220-oiv — Isolate catalog PNG test outputs

Commit `168d304` uses `Once::call_once` to finish one Buttons Light 100% write before either test reads it. Both tests still render and assert independently. The other 64 cases write directly. This coordinates threads within one test process only.

## Verification

- The locked Windows test build passed. The standalone tracer created only `target/golden-candidates/catalog-buttons-light-ts100-100.png` in a fresh output directory.
- The matrix alone passed, the two tests together passed with two threads, and the default parallel `goldens_catalog` run passed all six tests with none ignored.
- Each matrix run freshly wrote exactly the 65 names expected from the sidecars. Every file passed signature, 1024×720 IHDR and IEND checks. The Buttons SHA-256 was identical across all four runs.
- `cargo clippy --locked -p catalog --all-targets -- -D warnings` and `git diff --check` passed.

No reference images, sidecars, thresholds, masks, CI or shared planning state changed. Workspace-wide tests and pixel comparisons were outside this concurrency check.

## Self-Check: PASSED

Verified the task commit, source diff and quick plan in the assigned worktree.
