---
phase: 02-object-model-and-api-model
plan: "18"
subsystem: object-model
tags: [uno-capi, abi-01, handles, slotmap, thread-safety, gap-closure]

requires:
  - phase: 02-object-model-and-api-model
    plan: "02-14"
    provides: C ABI exports, status codes, post-release queue, C harness
  - phase: 02-object-model-and-api-model
    plan: "02-17"
    provides: gap-closure plan sequence

provides:
  - crates/uno-capi/src/handles.rs — process-wide OWNERS slotmap issuing handles and recording the owning UI thread
  - crates/uno-capi/src/handles.rs — per-thread HANDLES SecondaryMap of strong entries
  - crates/uno-capi/src/handles.rs — POST_RELEASE queue tagged by owning ThreadId, drained only by the owner
  - crates/uno-capi/tests/threads.rs — four two-UI-thread regression tests

affects: [02-19, phase-4]

actuals:
  tokens: 3152    # chars/4 over the realized diff (12,607 chars)
  tasks: 2
  commits: 2      # measured: git rev-list --count e1b53d1f36cd66838c0f72d53a9b6410f6a2a73d..bca4ed2f5e5738c54f84b3d2ca22a330afaa2a0b
plan_head_before: e1b53d1f36cd66838c0f72d53a9b6410f6a2a73d
plan_head_after: bca4ed2f5e5738c54f84b3d2ca22a330afaa2a0b

tech-stack:
  added: []
  patterns:
    - "Process-wide slotmap (OWNERS) mints all handle keys and records the owning ThreadId; strong references stay in a per-thread SecondaryMap"
    - "Cross-thread post-release queue entries carry the owner ThreadId and are drained only by that thread's pump"
    - "OWNERS and POST_RELEASE mutexes are never held at the same time; slotmap remains the ABI handle table per D-06"

key-files:
  created:
    - crates/uno-capi/tests/threads.rs
  modified:
    - crates/uno-capi/src/handles.rs

key-decisions:
  - "Handles are issued from one process-wide SlotMap (OWNERS) keyed by owning ThreadId, so two UI threads never mint the same handle value"
  - "OWNERS is Mutex<Option<SlotMap<DefaultKey, ThreadId>>> filled on first insert because slotmap 1.1.1 has no const fn SlotMap constructor and Phase 2 forbids OnceLock/lazy_static"
  - "Posted releases are tagged with the owning ThreadId and only the owning thread's uno_pump drains them; posting an unknown or released handle is a no-op returning UNO_OK"
  - "Exported signatures, status codes and bindings/c headers are unchanged"

requirements-completed: [ABI-01]

coverage:
  - id: D1
    description: "Handles are unique across UI threads and a handle from another UI thread reports UNO_ERR_STALE_HANDLE"
    requirement: "ABI-01"
    verification:
      - kind: unit
        ref: "crates/uno-capi/tests/threads.rs#handles_are_unique_across_ui_threads"
        status: pass
      - kind: unit
        ref: "crates/uno-capi/tests/threads.rs#a_handle_from_another_ui_thread_is_stale"
        status: pass
    human_judgment: false
  - id: D2
    description: "A posted release is applied only by the owning UI thread's pump; posting an already-released handle is a no-op"
    requirement: "ABI-01"
    verification:
      - kind: unit
        ref: "crates/uno-capi/tests/threads.rs#posted_release_is_applied_only_by_the_owning_thread"
        status: pass
      - kind: unit
        ref: "crates/uno-capi/tests/threads.rs#posting_a_released_handle_is_a_no_op"
        status: pass
      - kind: unit
        ref: "crates/uno-capi/tests/capi.rs#post_release_from_other_thread_frees_at_next_pump"
        status: pass
    human_judgment: false
  - id: D3
    description: "C ABI header, harness and existing single-thread behaviour are unchanged"
    requirement: "ABI-01"
    verification:
      - kind: integration
        ref: "cargo xtask capi-harness (20/20 ok)"
        status: pass
      - kind: integration
        ref: "cargo xtask capi-header-check"
        status: pass
    human_judgment: false

# Metrics
duration: 1 min
completed: 2026-12-16
status: complete
---

# Phase 02 Plan 18: Owner-keyed ABI handles and post-release routing Summary

**Handles are minted from one process-wide slotmap tagged with their owning UI thread, so foreign handles are stale and posted releases only free the owner's object**

## Performance

- **Duration:** 1 min
- **Started:** 2026-12-16T15:37:31Z
- **Completed:** 2026-12-16T15:38:24Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments
- Replaced the per-thread `SlotMap` with a process-wide `OWNERS: Mutex<Option<SlotMap<DefaultKey, ThreadId>>>` that issues every handle key and records the owning UI thread; entries now live in a per-thread `SecondaryMap<DefaultKey, HandleEntry>`.
- Tagged `POST_RELEASE` entries with the owning `ThreadId`; `post_release` looks up the owner and drops unknown/stale handles, and `drain_post_release` returns only the calling thread's handles in posting order while leaving other threads' entries queued.
- Added `crates/uno-capi/tests/threads.rs` with four two-UI-thread regression tests; both Task 1 tests failed at HEAD (identical handles, foreign handle resolved to B's object) and the Task 2 test failed before the queue fix (A's handle was drained by B and never applied by A).
- Kept every exported signature, status code and C header unchanged; the 20-check C harness and existing single-thread post-release test still pass.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer - two UI threads get distinct handles and a foreign handle is stale** - `f8dfe55` (fix)
2. **Task 2: Posted releases are applied only by the owning thread's pump** - `bca4ed2` (fix)

**Plan metadata:** (docs commit follows)

## Files Created/Modified
- `crates/uno-capi/src/handles.rs` - `OWNERS` process-wide issuer, per-thread `SecondaryMap`, owner-routed `POST_RELEASE`
- `crates/uno-capi/tests/threads.rs` - four two-UI-thread regression tests

## Decisions Made
- Handles are issued from one process-wide `SlotMap` keyed by owning `ThreadId`; `OWNERS` is `Mutex<Option<...>>` filled on first insert because slotmap 1.1.1 has no `const fn` constructor and Phase 2 forbids `OnceLock`/`lazy_static`.
- Posted releases carry the owner `ThreadId`; `drain_post_release` partitions under one lock, preserving posting order, and `OWNERS`/`POST_RELEASE` are never held simultaneously.
- Unknown or already-released handles posted to `uno_post_release` are dropped (still returning `UNO_OK`).

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
- Task 2's new test failed before the queue fix at the final assertion (`a_after` was `UNO_OK` rather than `UNO_ERR_STALE_HANDLE`) because B's pump drained A's entry from the shared queue without touching B's own object (global handle uniqueness from Task 1 already prevented wrong-object removal); the owner-routed queue fixed it.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- ABI-01 gap (REVIEW CR-02) is closed: handles are unique process-wide, foreign handles report `UNO_ERR_STALE_HANDLE`, and a posted release frees only the owning thread's object on its own pump.
- Workspace gates verified: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask capi-header-check`, `cargo xtask capi-harness` (20/20 ok) all exit 0.

## Self-Check: PASSED

- crates/uno-capi/src/handles.rs and crates/uno-capi/tests/threads.rs exist
- Commits f8dfe55 and bca4ed2 are ancestors of HEAD
- All plan acceptance criteria and verification commands passed
