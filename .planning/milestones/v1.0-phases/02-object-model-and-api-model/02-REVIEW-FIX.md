---
phase: 02-object-model-and-api-model
fixed_at: 2026-12-16T00:00:00Z
review_path: .planning/phases/02-object-model-and-api-model/02-REVIEW.md
iteration: 1
findings_in_scope: 2
fixed: 2
skipped: 0
status: all_fixed
---

# Phase 02: Code Review Fix Report (incremental, plan 02-21)

**Fixed at:** 2026-12-16
**Source review:** .planning/phases/02-object-model-and-api-model/02-REVIEW.md
**Iteration:** 1

**Summary:**
- Findings in scope: 2 (CR-01, WR-01; IN-01 is out of scope for `critical_warning`)
- Fixed: 2
- Skipped: 0

## Fixed Issues

### CR-01: Re-entrant release delivers its VectorChanged before the outer mutation's event

**Files modified:** `crates/uno-element/src/observable_vector.rs`
**Commit:** 0b2ab13
**Status:** fixed: requires human verification (ordering logic)
**Applied fix:** Added `raise_after_drop(change, index, displaced)`. It pushes the outer notification onto `pending`, drops the displaced value with no `items` borrow held, then calls `drain_pending`. `set_at`, `remove_at`, `remove_at_end`, `clear` and `replace_all` now use it. A mutation made by the release callback queues behind the outer event, so observers receive events in mutation order. The WR-03 "already borrowed" fix still holds because the release runs after the borrow ends. The module doc now describes this ordering and no longer cites `property_system::update`. The existing `displaced_foreign_release_runs_before_vector_changed_dispatch` test (`["release", "observer"]`) passes unchanged, because the release still runs before the queue is drained.

### WR-01: Tests pin the buggy ordering and never observe a re-entrant mutation

**Files modified:** `crates/uno-element/tests/collections.rs`
**Commit:** 21985f8
**Applied fix:** Added a `replay_len` mirror helper. It replays events against a mirror length and panics on an out-of-range index. Added four tests that attach `record_observer_order` and set `RELEASE_REMOVES_LAST`:
- `set_at_reentrant_release_events_arrive_in_mutation_order`: `[a, foreign]`, `set_at(1)` gives `[(ItemChanged,1), (ItemRemoved,1)]`
- `remove_at_reentrant_release_events_arrive_in_mutation_order`: `[foreign, a, sentinel]`, `remove_at(0)` gives `[(ItemRemoved,0), (ItemRemoved,1)]`
- `remove_at_end_reentrant_release_events_arrive_in_mutation_order`: `[sentinel, foreign]` gives `[(ItemRemoved,1), (ItemRemoved,0)]`
- `replace_all_reentrant_release_reset_arrives_first`: gives `[(Reset,0), (ItemRemoved,1)]`

TDD: the tests were written first, and all four failed against the pre-fix code with the inverted order (for example, `left: [(ItemRemoved, 1), (ItemChanged, 1)]`). After CR-01 they pass. They are committed after the fix so that no commit has red tests.

## Verification

The gates ran in the isolated worktree (`.claude/worktrees/rf-02-*`, on the shared `X:/src/uno-rust/target` dir) at commit 21985f8. `main` was then fast-forwarded to that commit, so the tree is identical and the results can be reproduced from the main checkout.

- `cargo test --workspace`: 378 passed, 0 failed (`uno-element --test collections`: 39 passed, previously 35)
- `cargo clippy --workspace --all-targets -- -D warnings`: clean
- `cargo xtask stub-gate`: exit 0
- `cargo xtask port-status --check`: exit 0

---

_Fixed: 2026-12-16_
_Fixer: Claude (gsd-code-fixer)_
_Iteration: 1_
