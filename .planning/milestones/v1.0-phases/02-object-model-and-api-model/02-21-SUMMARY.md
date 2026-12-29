---
phase: 02-object-model-and-api-model
plan: 21
subsystem: collections
tags: [observable-vector, refcell, reentrancy, foreign, gap-closure, wr-03]
status: complete

requires:
  - phase: 02-object-model-and-api-model
    provides: ObservableVector, DependencyObjectCollection, ItemCollection (02-09), ForeignRef/ForeignSlot (uno-base)
provides:
  - ObservableVector mutators that drop displaced values after the items borrow ends and before VectorChanged dispatch
  - Foreign release re-entrancy regression tests for every mutator and the collection wrappers
affects: [uno-element, uno-capi, milestone2-projection]

actuals:
  tokens: 3700
  tasks: 2
  commits: 2
  plan_head_before: a5e710e814d5dc1af6635e4077b264bda387a4a3
  plan_head_after: e79ce770996d4e9967423a6179e3cd2201b91628

tech-stack:
  added: []
  patterns:
    - "Move displaced values out of a RefCell borrow block (mem::replace / mem::take / returned remove/pop), drop them after the guard ends, then dispatch observers (same as property_system::update)"

key-files:
  created: []
  modified:
    - crates/uno-element/src/observable_vector.rs
    - crates/uno-element/tests/collections.rs

key-decisions:
  - "Displaced values drop after the items borrow is released and BEFORE VectorChanged dispatch, matching property_system::update; a release callback that re-enters the vector sees the post-mutation state, and any nested mutation it makes is notified before the outer raise (no dispatch in progress at that point)."

requirements-completed: [OBJM-07]

duration: 2min
completed: 2026-12-16
---

# Phase 2 Plan 21: ObservableVector deferred displaced-value drop (WR-03) Summary

**All five ObservableVector mutators now move displaced Values out of the `items` RefCell borrow and drop them before VectorChanged dispatch, so a re-entrant Foreign release callback no longer panics "already borrowed".**

## Performance

- **Duration:** about 2 min of edits plus test runs
- **Completed:** 2026-12-16
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments

- `set_at` (`std::mem::replace`), `remove_at` (returned `items.remove`), `remove_at_end` (returned `items.pop`), `clear` (`std::mem::take`) and `replace_all` (`std::mem::replace`) bind the displaced value outside the borrow block, `drop` it, then `raise`.
- The module doc records the drop-before-dispatch rule and why (ForeignRef::drop and release_box both run user code).
- 11 new regression tests; a re-entrant `extern "C"` release callback reads size, `get_at` and `remove_at` on the vector, a `DependencyObjectCollection` or an `ItemCollection`, catching any borrow panic so a failure shows up as an assertion, not an abort at the C boundary.
- Wrappers (`DependencyObjectCollection`, `ItemCollection`) needed no source change: they hold no `items` borrow.

## Task Commits

1. **Task 1: Defer displaced Value drops in all five mutators; Foreign re-entry tests** - `f5f0243` (fix)
2. **Task 2: Last-object Foreign release re-entrancy and wrapper coverage** - `e79ce77` (test)

## TDD evidence

- Task 1 RED at HEAD `a5e710e`: `cargo test -p uno-element --test collections` gave 25 passed, 6 failed. Each failure panicked at `observable_vector.rs:123` (`size()` borrow inside the release callback). GREEN after the fix: 31 passed.
- Task 2 RED: with `observable_vector.rs` temporarily restored from `HEAD~1` (before the fix), 25 passed and 10 failed, including all 4 Task 2 tests. The file was then restored with `git checkout -- <file>`. GREEN: 35 passed.

## Verification

| Command | Result |
|---------|--------|
| `cargo test --workspace` | 374 passed, 0 failed (baseline 363, +11) |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo xtask stub-gate` | exit 0 |
| `cargo xtask port-status --check` | exit 0 |
| `cargo xtask capi-harness` | exit 0, 20 ok checks |
| `grep -c "std::mem::replace"` / `"std::mem::take"` in observable_vector.rs | 2 / 2 |

## Deviations from Plan

**1. [Rule 1 - Test accuracy] `remove_displaced_foreign_does_not_borrow_panic` cannot drop the last reference inside `remove`**
- **Found during:** Task 1
- **Issue:** `Value` equality for `Foreign` is `Rc::ptr_eq` (and `ptr_eq` for objects), so the caller's comparand keeps the value alive through `remove`. The release always runs when the comparand drops, outside any borrow, so this test passes even at HEAD.
- **Fix:** The test asserts that no release happens during `remove`, then that exactly one non-panicking release happens when the comparand drops. `remove` delegates to `remove_at`, which the other tests cover for the last-reference drop.
- **Files modified:** crates/uno-element/tests/collections.rs
- **Commit:** f5f0243

## Issues Encountered

None.

## Next Phase Readiness

UAT gap G-02-1 (REVIEW WR-03) is closed. The 02-09 rule against holding a borrow across a callback now holds on the collection path.

## Self-Check: PASSED

- FOUND: crates/uno-element/src/observable_vector.rs, crates/uno-element/tests/collections.rs
- FOUND: f5f0243, e79ce77 (ancestors of HEAD)
- All 11 new test names present in `cargo test -p uno-element --test collections -- --list`
