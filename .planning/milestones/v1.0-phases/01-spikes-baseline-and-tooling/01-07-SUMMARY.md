---
phase: 01-spikes-baseline-and-tooling
plan: 07
subsystem: object-model
tags: [rust, slotmap, re-entrancy, miri, unsafe, cell, unsafeCell, dependency-object, storage-design]

requires:
  - phase: 01-spikes-baseline-and-tooling
    provides: "code repo X:\\src\\uno-rust with pinned Rust 1.100.1 and nightly-2026-11-07 (miri component); standalone-spike workspace rule (D-03)"
provides:
  - "spikes/s06-reentrancy: one storage-agnostic torture script (Store trait, run_torture, EXPECTED_ORDER)"
  - "ArenaStore (slotmap arena, generational u64 handles) and RcStore (intrusive refcount, Cell/UnsafeCell)"
  - "SPIKE-06 evidence: both designs match the hand-written callback order, zero borrow panics, Miri clean"
  - "Storage recommendation for ADR 0003: intrusive refcount + ABI generational handle table"
affects: [01-08, 01-09, 01-11, phase-2-object-model]

actuals:
  tokens: 8050
  tasks: 2
  commits: 2
plan_head_before: 1117d6c178466afcce3c28f85699e2a923c9114a
plan_head_after: 214cf9962fd48a040e4c5f84f9109fb7e829e86d

tech-stack:
  added: [slotmap =1.1.1, miri (nightly-2026-11-07)]
  patterns:
    - "Callbacks are extern \"C\" fn pointers with a *mut c_void context (the store), never boxed closures"
    - "Store trait: raw_* primitives per design + shared set/add_child/run_layout defaults that fix callback order"
    - "Borrow rule enforced structurally: every raw_* takes and releases its node borrow before any callout"

key-files:
  created:
    - X:/src/uno-rust-wt/01-07/spikes/s06-reentrancy/Cargo.toml
    - X:/src/uno-rust-wt/01-07/spikes/s06-reentrancy/src/lib.rs
    - X:/src/uno-rust-wt/01-07/spikes/s06-reentrancy/src/script.rs
    - X:/src/uno-rust-wt/01-07/spikes/s06-reentrancy/src/arena.rs
    - X:/src/uno-rust-wt/01-07/spikes/s06-reentrancy/src/rc.rs
    - X:/src/uno-rust-wt/01-07/spikes/s06-reentrancy/tests/torture.rs
    - X:/src/uno-rust-wt/01-07/spikes/s06-reentrancy/README.md
    - X:/src/uno-rust-wt/01-07/spikes/s06-reentrancy/evidence/torture.log
  modified: []

key-decisions:
  - "Recommend design (b) intrusive refcount for ADR 0003, plus a generational u64->(slot,generation) table at the ABI seam: it carries the SPIKE-07 header (strong/weak, external-root, tracker) directly and matches ARCHITECTURE §1's object-identity decision"
  - "Arena design (a) is the documented fallback: safer (no unsafe, generational handles free) but needs the refcount layer and a lookup per access"
  - "Miri runs on Windows for this pure-Rust crate, so no ubuntu miri.yml fallback workflow was added"
  - "RcStore handles are allocation addresses (exposed provenance); a stale handle dangles by design, which is the recorded reason the ABI needs the side table"
  - "The 'invalidate measure' step is a real per-node dirty flag consumed by run_layout, not just a log string"

patterns-established:
  - "Both storage designs run the identical script and log, so the only variable is the borrow discipline"
  - "evidence/torture.log is written by cargo test; the Miri section is appended after the Miri run"

requirements-completed: [SPIKE-06]

coverage:
  - id: D1
    description: "One torture script (P1 sets P2/P3/P4, P3 invalidates measure, MeasureOverride sets parent P5 and adds a child whose Loaded reads the parent) runs against the arena and refcount designs and reproduces the hand-written callback order with zero borrow panics"
    requirement: SPIKE-06
    verification:
      - kind: unit
        ref: "spikes/s06-reentrancy/tests/torture.rs#arena_matches_expected_order"
        status: pass
      - kind: unit
        ref: "spikes/s06-reentrancy/tests/torture.rs#rc_matches_expected_order"
        status: pass
      - kind: unit
        ref: "spikes/s06-reentrancy/tests/torture.rs#both_designs_produce_identical_logs"
        status: pass
      - kind: unit
        ref: "spikes/s06-reentrancy/tests/torture.rs#arena_handle_taken_before_the_run_survives"
        status: pass
      - kind: unit
        ref: "spikes/s06-reentrancy/tests/torture.rs#rc_handle_taken_before_the_run_survives"
        status: pass
      - kind: unit
        ref: "spikes/s06-reentrancy/tests/torture.rs#stale_arena_handle_returns_none"
        status: pass
    human_judgment: false
  - id: D2
    description: "The refcount design runs clean under cargo miri test (no undefined behaviour), recorded in evidence/torture.log"
    requirement: SPIKE-06
    verification:
      - kind: other
        ref: "cargo +nightly-2026-11-07 miri test --manifest-path spikes/s06-reentrancy/Cargo.toml (6/6 pass, exit 0)"
        status: pass
    human_judgment: false
  - id: D3
    description: "README verdict and storage recommendation ready for ADR 0003 (Verdict: PROVEN; recommends intrusive refcount + ABI handle table)"
    requirement: SPIKE-06
    verification:
      - kind: other
        ref: "grep -Eq '^Verdict: (PROVEN|REFUTED)' spikes/s06-reentrancy/README.md (exits 0)"
        status: pass
    human_judgment: false

duration: 18min
completed: 2026-12-15
status: complete
---

# Phase 1 Plan 07: SPIKE-06 Re-entrancy Storage Torture Summary

**One torture script proves both candidate object stores survive WinUI's re-entrant property and layout callbacks with zero borrow panics; the refcount design is recommended for ADR 0003 and passes Miri.**

## Performance

- **Duration:** ~18 min (started 2026-12-14T23:56Z, commits at 2026-12-15T05:13Z/05:14Z UTC)
- **Tasks:** 2
- **Files created:** 8 in the code repo (plus `Cargo.lock`, generated)

## Accomplishments

- `spikes/s06-reentrancy` holds a single storage-agnostic script over a `Store` trait: `run_torture::<S>()`, `EXPECTED_ORDER`, and the exact re-entrancy chain (P1 → P2/P3/P4, P3 invalidates measure, `MeasureOverride` sets parent P5 and attaches a child whose `Loaded` reads the parent).
- Design (a) `ArenaStore` over `slotmap` with generational `u64` handles: callouts run only after the node borrow ends; a removed handle resolves to `None` (T-01-16).
- Design (b) `RcStore`: intrusive refcount, per-field `Cell<f64>`, `UnsafeCell` children; no `&mut` to a node across a callout; pointer-shaped handles.
- Both designs produce the identical log, equal to the hand-written order. 6 tests pass natively; `cargo +nightly-2026-11-07 miri test` passes 6/6 on Windows with no UB.
- README `Verdict: PROVEN` with the comparison on re-entrancy, SPIKE-07 header fit and ABI handles, and the recommendation for ADR 0003.

## Task Commits (code repo X:\src\uno-rust-wt\01-07, branch phase1/01-07)

1. **Task 1: re-entrancy torture script on the arena design** - `df96083` (feat)
2. **Task 2: refcount design, Miri and storage recommendation** - `214cf99` (feat)

## Decisions Made

See key-decisions in the frontmatter. In short: both designs survive; recommend (b) refcount + an ABI generational handle table, with (a) arena as the fallback if the `unsafe` surface proves hard to police.

## Deviations from Plan

- **Executed in parallel lane:** code-repo worktree `X:\src\uno-rust-wt\01-07` on branch `phase1/01-07`; merged to main by the orchestrator.
- **`Cargo.lock` committed** with the crate (generated by `cargo`, not in `files_modified`), matching the `s05-text` spike convention so the spike is reproducible offline.
- **No `.github/workflows/miri.yml`:** the plan made it conditional on Miri not running on Windows. Miri ran on Windows (6/6, exit 0), so the fallback workflow was not created.
- **Miri section appended to `evidence/torture.log`** after the run; a native `cargo test` regenerates the log without it, documented in the README.

## Issues Encountered

- Miri emits one non-fatal warning: `ptr::with_exposed_provenance` integer-to-pointer cast in the refcount handle recovery. Inherent to pointer-shaped `u64` handles; no UB was reported. Recorded in `evidence/torture.log` and README.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- SPIKE-06 answered: the storage design for Phase 2 is (b) intrusive refcount with an ABI handle table (ADR 0003, written in 01-11).
- 01-08 (SPIKE-07 header) and 01-09 (SPIKE-08 handle shape) can proceed against the recommended design; the side table is the shared constraint.

## Self-Check: PASSED

- Files exist: Cargo.toml, src/{lib,script,arena,rc}.rs, tests/torture.rs, README.md, evidence/torture.log in `X:/src/uno-rust-wt/01-07/spikes/s06-reentrancy`
- Commits exist on phase1/01-07: df96083, 214cf99
- `cargo test`: 6 passed, 0 failed; `cargo +nightly-2026-11-07 miri test`: 6 passed, 0 failed
- `Verdict: PROVEN` present; `catch_unwind`/`try_borrow` absent
