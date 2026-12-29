---
phase: 03-layout-composition-text-and-first-pixels
plan: 26
subsystem: uno-composition
tags: [composition, damage, shape-visual, gap-closure, REND-01]
gap_closure: true
requires: []
provides:
  - "ShapeCollection registers shape -> visual dependency (add) and unregisters it (remove/clear)"
  - "CompositionObject::remove_dependent"
affects: [REND-01 damage tracking, ShapeVisual re-record]
tech-stack:
  added: []
  patterns: ["uno AddContext/RemoveContext mirrored as add_dependent/remove_dependent on the shape"]
key-files:
  created: []
  modified:
    - crates/uno-composition/src/shape_visual.rs
    - crates/uno-composition/src/composition_object.rs
    - crates/uno-composition/tests/damage.rs
decisions:
  - "ShapeCollection::add calls shape.add_dependent(owner), mirroring uno CompositionShapeCollection item.AddContext(collection) (C-CR-02)"
  - "remove_dependent sweeps dead weak entries while removing, so add/remove cycles do not grow the list (T-03-57)"
metrics:
  duration: ~20m
  completed: 2026-12-16
status: complete
actuals:
  tokens: 1500
  tasks: 2
  commits: 4
plan_head_before: a82954a88ed727fe5ca6bb479c5b30f2f2fca23e
plan_head_after: 15ec8922dc74e6e9fb0dabe5f89a0c3dc0d76c57
---

# Phase 03 Plan 26: ShapeVisual shape-change damage (C-CR-02) Summary

ShapeCollection now registers its ShapeVisual as a dependent of each shape (the reverse of before), so brush and geometry changes re-record the visual and report damage; remove/clear unregister it via a new `CompositionObject::remove_dependent`.

## Tasks

| Task | Name | Commits |
|------|------|---------|
| 1 (tracer, TDD) | Repro fill/geometry change not repainting, reverse the dependency | 097ee61 (RED test), 0ab97ab (fix) |
| 2 (TDD) | Unregister the visual on remove/clear | 1021d98 (RED test), 15ec892 (fix) |

## TDD Gate Compliance

- Task 1 RED: both new tests failed on HEAD with `recorded_visual_count 0 != 1` (commit 097ee61); GREEN after 0ab97ab.
- Task 2 RED: `when_shape_is_removed_then_its_changes_do_not_dirty_the_visual` failed with `nothing re-records (clear: false) left: 1 right: 0` (commit 1021d98); GREEN after 15ec892.
- Tracer gate: `cargo test -p uno-composition --test damage` re-run after the Task 1 fix, 16/16 passed before expanding.

## Verification

- `cargo test -p uno-element -p uno-text -p uno-composition --no-fail-fast`: all test binaries `ok`, 0 failed (damage.rs 17/17).
- `cargo xtask stub-gate`: exit 0. `cargo xtask port-status --check`: exit 0. `cargo xtask skia-gate`: exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0.
- Acceptance greps: `self.owner.add_dependent` 0, `add_dependent(&self.owner)` 1, `remove_dependent(&self.owner)` 2, `fn remove_dependent` 1.

Environment note: the worktree has no `.cache/nuget` Skia DLL, so the tests and `port-status` were run with `UNO_SKIA_LIB` pointing at the main checkout's already-fetched `libSkiaSharp.dll` (read only). Without it, every Skia-backed test panics in `factory()` and `port-status --check` reports 107 violations. That is an environment issue, not a code failure.

## Deviations from Plan

**1. [Rule 1 - Test strength] Removal test adds a "keeper" shape**
- **Found during:** Task 2 RED
- **Issue:** As written in the plan, the removal test passed on HEAD. With no shapes left, an empty ShapeVisual records nothing and reports no damage, so a stray `dirty_content` flag is invisible.
- **Fix:** After the remove/clear, the test adds a second shape to the visual and commits. A stray dirty flag now forces a re-record, and the test fails on HEAD as intended.
- **Commit:** 1021d98

Also: the new tests share a `shape_scene()` helper rather than repeating the scene setup three times.

## Known Stubs

None.

## Self-Check: PASSED

- Files modified exist; commits 097ee61, 0ab97ab, 1021d98, 15ec892 are ancestors of HEAD.
