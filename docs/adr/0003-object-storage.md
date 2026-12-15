# ADR 0003: Object storage — intrusive refcount with a generational handle table at the ABI

## Status

Accepted, 2026-12-15 (Phase 1 gate, plan 01-11). Evidence: SPIKE-06 (PROVEN) and SPIKE-07 (PROVEN).

## Context

WinUI's object model is re-entrant: a property-changed callback sets more properties, invalidates layout,
and `MeasureOverride` mutates its parent and attaches children whose `Loaded` reads the parent. A Rust store
that holds a borrow across such a callout panics ("already borrowed", PITFALLS Pitfall 6). Plan 01-07 judged
the storage design on **two axes** (its assumption_delta_decision), so that the choice does not need a redo
when foreign holders arrive in milestone two:

1. **Re-entrancy** (SPIKE-06): zero borrow panics and the hand-checked callback order.
2. **Foreign-holder fit**: the SPIKE-07 object header (strong/weak counts, `EXTERNALLY_ROOTED`/`PEGGED`/
   `IN_LIVE_TREE` flags, one `foreign` slot, a tracker hook) plus generational `u64` handles at the ABI
   (SPIKE-08's ID-addressed ABI).

Candidates: (a) a `slotmap` arena with generational handles, (b) an intrusive refcount with per-field
`Cell`/`UnsafeCell` and no `&mut` across a callout.

## Decision

Use **design (b)**: objects are single-thread intrusive-refcounted allocations whose fields use
`Cell`/`UnsafeCell`, the parent link is non-owning (weak), and every callout runs after the mutation, never
inside a borrow. The SPIKE-07 header lives on the allocation. Foreign holders (C#, the WASM host, the C ABI)
never see pointers: a **generational handle table at the ABI seam** maps a `u64` (`slotmap`
`KeyData::as_ffi()`) to a strong reference, so a stale handle is a checked `STALE_HANDLE` error, not UB.
Cross-collector cycles are broken by the tracker hook (unrooted objects let the managed side downgrade its
`GCHandle` to weak); finalizers only post releases, and the UI thread frees.

`unsafe` stays confined to the refcount module, and the Miri job stays in CI for it.

## Consequences

- Both axes are met: (b) passed the re-entrancy script (and Miri, 6/6), and the SPIKE-07 header is the (b)
  header, with the handle table giving the ABI its generational guarantee.
- Shared objects (brushes, transforms, DataContext, animations outliving the tree) just clone a strong ref.
- Price: an `unsafe` surface policed by Miri, and a side table lookup at every ABI entry.
- Fallback if the `unsafe` surface proves hard to police across a full control set: design (a), which also
  passed re-entrancy and holds the same header per slot, at the cost of layering "alive" on slot occupancy and a
  lookup per access.
- Not yet covered (milestone two): Mono and NativeAOT GCs, many wrappers referencing each other through native
  children, and a full peg/unpeg protocol for objects re-rooted after their wrapper was collected.
- Single-threaded UI model only; `uno_post_release` is the one thread-safe entry.

## Evidence

- [`spikes/s06-reentrancy/README.md`](../../spikes/s06-reentrancy/README.md) (comparison on both axes,
  recommendation) and [`spikes/s06-reentrancy/evidence/torture.log`](../../spikes/s06-reentrancy/evidence/torture.log)
  (both designs: 0 panics, identical order, Miri pass).
- [`spikes/s07-lifetime/README.md`](../../spikes/s07-lifetime/README.md) (header, protocol, results) and
  [`spikes/s07-lifetime/evidence/gc-host.log`](../../spikes/s07-lifetime/evidence/gc-host.log) (positive run
  frees both sides; `--no-hook` control leaks as predicted; live-tree flag holds both until cleared).
- [`spikes/s08-api-model/README.md`](../../spikes/s08-api-model/README.md) (ID-addressed ABI the handle table serves).
- [`SPIKE-REPORT.md`](../../SPIKE-REPORT.md), rows SPIKE-06 and SPIKE-07.
