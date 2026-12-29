---
phase: 02-object-model-and-api-model
plan: "04"
subsystem: core
tags: [refcount, intrusive-pointer, weak-refs, miri, object-header, foreign-slot, rust]

requires:
  - phase: 02-object-model-and-api-model
    plan: "01"
    provides: folded workspace, uno-base crate on the D-12 graph, clippy deny lints, stub-gate and port-status gates
provides:
  - ADR 0003 object storage in uno-base: ObjHeader (strong/weak counts, ObjFlags, ForeignSlot), RcBox, Strong/Weak, Owner::drain_owned
  - iterative release worklist for 10k-wide and 10k-deep trees on a 256 KiB stack
  - thread-local tracker hook fired on root-flag transitions for objects with a foreign slot
  - ForeignRef/ForeignSlot take-once release, re-entrant callback safe
  - Miri CI job on ubuntu-latest with nightly-2026-11-07
affects: [02-09, 02-12, 02-13, 02-14]

actuals:
  tokens: 6729   # chars/4 over the realized diff (26915 diff chars)
  tasks: 3
  commits: 3     # measured: git rev-list --count 806a35dea74858d9fc72602fcf8d4c9042fea24f..HEAD

tech-stack:
  added: []
  patterns:
    - "Intrusive single-thread refcount: RcBox<T> { ObjHeader, ManuallyDrop<T> } with Strong/Weak as NonNull pointers"
    - "Iterative release: Owner::drain_owned fills a Vec<Strong<T>>, the worklist forgets each Strong and decrements manually (no recursive Drop)"
    - "Callouts after mutation: root flags update first, then the tracker hook runs with no borrow held"
    - "Foreign release after take, after the box is freed if no weak refs remain, outside every borrow"

key-files:
  created:
    - crates/uno-base/src/refcount.rs
    - crates/uno-base/src/foreign.rs
    - crates/uno-base/tests/lifetime.rs
  modified:
    - crates/uno-base/src/lib.rs
    - .github/workflows/ci.yml

key-decisions:
  - "live_objects() decrements when the value drops (strong reaches 0), matching SPIKE-07's live count (strong > 0); a dead header kept alive by a Weak does not count as live"
  - "ObjHeader carries a private value_dropped flag so Weak::drop frees the allocation after a self-weak field drops mid-drop_in_place without use-after-free"
  - "ForeignRef releases in its own Drop; the release loop takes the slot out, frees the box if weak == 0, then drops the ForeignRef last so a re-entrant callback may drop the last Weak safely"
  - "Tracker hook is thread-local (single-threaded core) and fires only when the rooted state actually changes"
  - "10k tree tests scale to N = 200 under cfg(miri) for both wide and deep cases to stay inside the Miri budget"

patterns-established:
  - "Only crates/uno-base/src/refcount.rs uses raw pointers in uno-base; every unsafe block carries a SAFETY comment and the module is Miri-checked"
  - "Strong<T>/Weak<T> are !Send/!Sync via PhantomData<*const ()>; ForeignRef is !Send by raw-pointer field"

requirements-completed: [OBJM-09]

coverage:
  - id: D1
    description: "Strong<T>/Weak<T> over ObjHeader; parent-child pair frees, weak upgrade fails after strong drop, weak parent link never keeps parent alive"
    requirement: OBJM-09
    verification:
      - kind: unit
        ref: "crates/uno-base/tests/lifetime.rs#parent_child_pair_frees_to_baseline"
        status: pass
      - kind: unit
        ref: "crates/uno-base/tests/lifetime.rs#weak_upgrade_tracks_strong_lifetime"
        status: pass
      - kind: unit
        ref: "crates/uno-base/tests/lifetime.rs#parent_link_does_not_keep_parent_alive"
        status: pass
      - kind: other
        ref: "cargo test -p uno-base (9 passed)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Iterative release for 10k-wide and 10k-deep trees, self-weak handler context, root flags driving the tracker hook, ForeignRef take-once re-entrant release"
    requirement: OBJM-09
    verification:
      - kind: unit
        ref: "crates/uno-base/tests/lifetime.rs#wide_tree_drops_iteratively_to_baseline"
        status: pass
      - kind: unit
        ref: "crates/uno-base/tests/lifetime.rs#deep_chain_drops_on_small_stack"
        status: pass
      - kind: unit
        ref: "crates/uno-base/tests/lifetime.rs#self_weak_handler_context_does_not_leak"
        status: pass
      - kind: unit
        ref: "crates/uno-base/tests/lifetime.rs#tracker_hook_reports_root_flag_transitions"
        status: pass
      - kind: unit
        ref: "crates/uno-base/tests/lifetime.rs#foreign_release_runs_once_and_may_reenter"
        status: pass
      - kind: unit
        ref: "crates/uno-base/tests/lifetime.rs#foreign_slot_replace_and_take_once"
        status: pass
      - kind: integration
        ref: "cargo +nightly-2026-11-07 miri test -p uno-base (9 passed)"
        status: pass
    human_judgment: false
  - id: D3
    description: "CI miri job on ubuntu-latest with pinned nightly-2026-11-07, checkout SHA reused from existing jobs"
    requirement: OBJM-09
    verification:
      - kind: other
        ref: ".github/workflows/ci.yml job miri: contains nightly-2026-11-07 and miri test -p uno-base; YAML parses; all uses: pins reused 40-hex SHAs"
        status: pass
      - kind: integration
        ref: "cargo +nightly-2026-11-07 miri test -p uno-base (local run of the job command)"
        status: pass
    human_judgment: false

duration: 2 min
started: 2026-12-16T04:21:54Z
completed: 2026-12-16T04:23:44Z
plan_head_before: 806a35dea74858d9fc72602fcf8d4c9042fea24f
plan_head_after: 29dc05f347486df026d55051bdcef1c19796701a
commits: 3
status: complete
---

# Phase 2 Plan 4: Object storage (ADR 0003) Summary

**Intrusive single-thread `Strong`/`Weak` over `ObjHeader` with iterative release, root-flag tracker hook, take-once foreign release, and a Miri CI job — all 9 lifetime tests pass under Miri.**

## Performance

- **Duration:** 2 min
- **Started:** 2026-12-16T04:21:54Z
- **Completed:** 2026-12-16T04:23:44Z
- **Tasks:** 3/3
- **Files modified:** 5

## Accomplishments
- `crates/uno-base/src/refcount.rs` (the only raw-pointer module in uno-base): `ObjHeader` with strong/weak counts, `ObjFlags` (`EXTERNALLY_ROOTED`, `PEGGED`, `IN_LIVE_TREE`), `ForeignSlot`, `RcBox<T> { header, value }`, `Strong<T: Owner>` (`new`, `clone`, `Drop`, `Deref`, `ptr_eq`, `header`, `downgrade`), `Weak<T>` (`upgrade`, `clone`, `Drop`), `Owner::drain_owned`, thread-local `live_objects()`.
- Iterative release worklist: the last `Strong` drains owned children into a local vec, `mem::forget`s each child `Strong` and decrements its count manually, so 10,000-wide and 10,000-deep trees free on a 256 KiB thread stack; `live_objects()` returns to baseline.
- Self-weak handler context is freed when the last external `Strong` drops; a private `value_dropped` flag keeps `Weak::drop` from freeing the allocation while `drop_in_place` is still unwinding the value's own fields.
- Root-flag transitions (`set_flag`/`clear_flag`) compute rooted-before/rooted-after, mutate, then call the thread-local tracker hook with `rooted = 1/0` only for objects with a foreign slot.
- `ForeignRef`/`ForeignSlot` release exactly once (take-once via `Cell<Option<..>>`), outside every borrow, after the box is freed if no weak refs remain; a re-entrant callback creating/dropping `Strong`s works.
- `.github/workflows/ci.yml` gains a `miri` job on `ubuntu-latest` installing `nightly-2026-11-07` with `miri,rust-src`, running `miri setup` and `cargo +nightly-2026-11-07 miri test -p uno-base`; checkout SHA reused from the existing jobs.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer - Strong/Weak over ObjHeader** - `2a360a4` (feat)
2. **Task 2: Iterative release, flags, tracker hook, ForeignRef** - `f0dd265` (feat)
3. **Task 3: Miri job in CI** - `29dc05f` (ci)

**Plan metadata:** `docs(02-04): complete object-storage plan` (this SUMMARY)

## Files Created/Modified
- `crates/uno-base/src/refcount.rs` - object header, `Strong`/`Weak`, `Owner`, iterative release, flags, tracker hook, live counters
- `crates/uno-base/src/foreign.rs` - `ForeignRef`, `ForeignSlot`, `ReleaseFn`
- `crates/uno-base/tests/lifetime.rs` - 9 lifetime/flag/foreign tests
- `crates/uno-base/src/lib.rs` - `#![deny(unsafe_op_in_unsafe_fn)]`, module declarations and re-exports
- `.github/workflows/ci.yml` - new `miri` job

## Verification Evidence (run locally 2026-12-16, all exit 0)

| Command | Result |
|---|---|
| `cargo test -p uno-base` | 9 passed, 0 failed |
| `cargo +nightly-2026-11-07 miri test -p uno-base` | 9 passed, no UB reported |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo xtask stub-gate` | exit 0, no findings |
| `cargo xtask port-status --check` | exit 0, empty table |
| `git grep -n 'unsafe' -- crates/uno-base/src ':!crates/uno-base/src/refcount.rs'` | only `lib.rs:1:#![deny(unsafe_op_in_unsafe_fn)]` |
| `cargo test -p uno-base -- --list \| grep -E 'wide\|deep\|self_weak\|tracker\|foreign'` | 6 matching tests listed |

## Decisions Made
- `live_objects()` decrements when the value drops (strong reaches 0), matching SPIKE-07's live count (`strong > 0`); a dead header kept alive by a `Weak` does not count as live.
- `ObjHeader` carries a private `value_dropped` flag so `Weak::drop` can free the allocation after a self-weak field drops mid-`drop_in_place` without a use-after-free.
- `ForeignRef` releases in its own `Drop`; the release loop takes the slot out, frees the box if `weak == 0`, then drops the `ForeignRef` last so a re-entrant callback may drop the last `Weak` safely.
- Tracker hook is thread-local (single-threaded core) and fires only on rooted-state transitions; `foreign.ud()` reads without removing via take/restore.
- Both 10k tree tests scale to `N = 200` under `cfg(miri)` to keep the Miri run within budget (the plan noted N = 200 for the deep case; applied to the wide case too).
- `Weak<T>` implements `Clone` (as `std::rc::Weak` does), used by the tests.

## Deviations from Plan

None - plan executed as written (Task 2 tests were written first and observed failing to compile at RED before implementation; committed once with the plan's named message).

## Issues Encountered
None. No new dependencies added (only the existing workspace `bitflags` pin is used).

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- `uno-base` now provides the storage API plans 02-09 (`DependencyObject`), 02-12, 02-13 and 02-14 consume: `Strong<T: Owner>`, `Weak<T>`, `ObjHeader`, `ObjFlags`, `Owner::drain_owned`, `live_objects`, `set_tracker_hook`, `ForeignRef`, `ForeignSlot`.
- The generation-checked ABI handle table stays in `uno-capi` (plan 02-14) per ADR 0003.
- `cargo xtask port-status --check` remains green (uno-base files carry no `Port of:` header, by design: ADR 0003 design, not a single-file port).

---
*Phase: 02-object-model-and-api-model*
*Completed: 2026-12-16*

## Self-Check: PASSED

All created files exist on disk (`crates/uno-base/src/refcount.rs`, `crates/uno-base/src/foreign.rs`, `crates/uno-base/tests/lifetime.rs`); all three task commits (`2a360a4`, `f0dd265`, `29dc05f`) are ancestors of HEAD.
