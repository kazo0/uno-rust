---
phase: 01-spikes-baseline-and-tooling
plan: 08
subsystem: object-lifetime
status: complete
tags: [spike, lifetime, gc, c-abi, refcount, SPIKE-07]
requires: ["01-01"]
provides:
  - "spikes/s07-lifetime: ObjHeader (strong/weak, EXTERNALLY_ROOTED/PEGGED/IN_LIVE_TREE, foreign slot) + tracker hook behind a u64 generational-handle C ABI"
  - "tools/oracles/gc-host: C# net11.0 GC side (positive, --no-hook, --live-tree)"
  - "SPIKE-07 verdict for ADR 0003: PROVEN"
affects: ["01-10 (SPIKE-REPORT, ADR 0003)", "Phase 2 object model", "milestone-two C# projection"]
tech-stack:
  added: ["slotmap =1.1.1 (pre-approved, STACK.md)"]
  patterns:
    - "catch_unwind at every export, status 0/1/2"
    - "no RefCell borrow across a callout"
    - "finalizer posts to a Mutex queue; UI-thread pump frees"
key-files:
  created:
    - spikes/s07-lifetime/Cargo.toml
    - spikes/s07-lifetime/Cargo.lock
    - spikes/s07-lifetime/src/lib.rs
    - spikes/s07-lifetime/tests/header.rs
    - spikes/s07-lifetime/run.ps1
    - spikes/s07-lifetime/README.md
    - spikes/s07-lifetime/evidence/gc-host.log
    - tools/oracles/gc-host/GcHost.csproj
    - tools/oracles/gc-host/Program.cs
  modified: []
decisions:
  - "SPIKE-07 PROVEN: the tracker hook breaks a Rust-refcount / .NET-GC cycle; the negative control leaks without it"
  - "Sweep reports every foreign-slotted live object (rooted 0 or 1) so the managed side can re-strengthen, rather than skipping rooted ones"
  - "ud is an id into a C#-side dictionary of GCHandles, not the GCHandle value itself, so the handle can be swapped Normal<->Weak without changing ud"
metrics:
  duration: "~10 min"
  completed: 2026-12-15
actuals:
  tokens: 9000
  tasks: 2
  commits: 2
plan_head_before: f575f7c88321d811012ada39ec126be48b1d6214
plan_head_after: 72ed4d4e444bff93464244ad9f407fdfd2661a20
---

# Phase 1 Plan 08: Cross-collector lifetime (SPIKE-07) Summary

Refcounted `ObjHeader` with root flags, a `(ud, release_fn)` foreign slot and a process-wide tracker hook, exposed as a panic-safe C ABI over 64-bit `slotmap` handles. A real CoreCLR GC and the Rust refcount jointly free a C#-wrapper/native-object cycle. The negative control leaks as expected.

## Results

| Run | Got |
|-----|-----|
| positive | `NATIVE_LIVE=0 MANAGED_ALIVE=false` (finalizer thread 1, UI thread 2) |
| `--no-hook` | `NATIVE_LIVE=1 MANAGED_ALIVE=true` (finalizer never ran) |
| `--live-tree` | rooted `1/true`, after clearing the flag `0/false` |
| `cargo test` | 6 passed (weak slot, upgrade, root flags in sweep, stale handle from every export, panic -> 2, cross-thread post + pump) |

Verify commands run: `pwsh -File spikes/s07-lifetime/run.ps1` exit 0, with every mode `RESULT=PASS` and the log containing all three sections. `cargo test --manifest-path spikes/s07-lifetime/Cargo.toml` passed 6 of 6. `cargo build` exit 0. `grep -Eq "^Verdict: (PROVEN|REFUTED)"` matches. The finalizer body calls only `uno_post_release`; it also records the thread id in a managed static, which is not a native call.

README: the header is SPIKE-06 design (b)'s header. In the spike the headers sit in the slotmap. In (b) proper they live on the allocation, and the slotmap becomes the ABI side table.

## Commits (branch `phase1/01-08`)

- `79c69b8` feat(s07): cross-collector cycle freed through the tracker hook
- `72ed4d4` test(s07): negative control, live-tree and stale-handle guarantees

## Deviations from Plan

- Executed in parallel lane: code-repo worktree X:\src\uno-rust-wt\01-08 on branch phase1/01-08; merged to main by the orchestrator.
- **[Rule 2] Added weak exports** `uno_obj_add_weak`, `uno_obj_upgrade` and `uno_obj_release_weak`. Task 2's weak-slot test needs a way to take, upgrade and drop a weak ref, and the plan's export list had none.
- **[Rule 1/3] `slotmap::Key` import** was missing on the first build; fixed before the Task 1 commit.
- **Sweep semantics.** Rooted objects get a hook call with `rooted = 1` instead of being skipped. Unrooted objects still get `rooted = 0`. This lets the C# side re-strengthen a handle after a re-peg. The tests assert that rooted objects never get `rooted = 0`.
- **`ud` is a dictionary id** rather than the `GCHandle` IntPtr. Swapping Normal for Weak would otherwise invalidate `ud`.
- **The `--no-hook` and `--live-tree` modes went into Program.cs in Task 1** rather than Task 2: they are a dozen lines, and run.ps1 already exercised them. Task 2 added tests, README and evidence.
- **`[lib] test = false, doctest = false`** in Cargo.toml. This avoids empty "0 passed" harness lines, which the verify's `fails_when` grep would otherwise trip on.
- **Stale handles and `uno_post_release`.** It always returns OK, because it only queues. The pump drops stale entries. This is documented in the README.
- Nothing outside `files_modified` was touched, apart from `spikes/s07-lifetime/Cargo.lock`, the spike's own lockfile, which follows the s06 convention.

## Known Stubs

None.

## Threat Flags

None beyond the plan's register. T-01-17, T-01-18 and T-01-19 are mitigated and tested. T-01-SC: slotmap is pinned exactly.

## Self-Check: PASSED

All 9 created files exist in the worktree. Commits 79c69b8 and 72ed4d4 are ancestors of HEAD on phase1/01-08.
