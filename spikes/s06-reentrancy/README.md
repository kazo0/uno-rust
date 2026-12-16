# SPIKE-06: re-entrant property and layout callbacks

## Graduated

The torture script graduated into `crates/uno-props/tests/reentrancy.rs` and the chosen
refcount storage into `crates/uno-base/src/refcount.rs`. Plan 02-14 pruned the spike crate
(`Cargo.toml`, `Cargo.lock`, `src/`, `tests/`); this README and `evidence/` remain as the
record ADR 0003 links to.

## Question

Which object-storage design survives WinUI's re-entrancy — a property-changed
callback sets more properties, one invalidates layout, the layout pass calls
`MeasureOverride`, which sets a property on its parent and attaches a child,
whose `Loaded` callback reads the parent — with **zero "already borrowed"
panics**? (PITFALLS Pitfall 6.)

Two designs run the same script:

- **(a) arena + generational handles** — `slotmap` arena, `u64` handles from
  `KeyData::as_ffi()`. Every callout happens after the node borrow has ended.
- **(b) intrusive refcount + interior mutability** — per-field `Cell<f64>`,
  `UnsafeCell<Vec>` children, intrusive `strong` count. No `&mut` to a node is
  held across a callout; only the store registry is `&mut` during dispatch.

Both share `src/script.rs`: one `Store` trait, one callback order, one log.
Callbacks are `extern "C"` fn pointers with a context pointer, never boxed
closures (the binary-size rule).

## Reproduce

```sh
cargo test --manifest-path spikes/s06-reentrancy/Cargo.toml
cargo +nightly-2026-11-07 miri test --manifest-path spikes/s06-reentrancy/Cargo.toml
```

`cargo test` also writes `evidence/torture.log`. The Miri section of that file
is appended after the Miri run; a native `cargo test` regenerates the log
without it.

## Versions

| Tool | Version |
|------|---------|
| stable Rust | 1.100.1 (repo pin) |
| nightly for Miri | `nightly-2026-11-07` (rustc 1.101.0-nightly c980177d8, miri 0.1.0) |
| `slotmap` | `=1.1.1` |
| host | Windows 11 Pro, x86_64-pc-windows-msvc |

## Results

| | (a) arena | (b) refcount |
|---|---|---|
| panics / "already borrowed" | 0 | 0 |
| log equals `EXPECTED_ORDER` | yes | yes |
| (a) log == (b) log | yes | yes |
| handle taken before the run still resolves after | yes | yes |
| stale handle after removal | `None` (generational) | dangling — needs a side table |
| `cargo miri test` | pass (6/6) | pass (6/6) |

Miri on Windows: **works** for this pure-Rust crate, so the `ubuntu-latest`
fallback workflow (`.github/workflows/miri.yml`) was not needed. The one warning
is the refcount design's `with_exposed_provenance` int-to-pointer handle
recovery; it is inherent to pointer-shaped handles and does not hide aliasing
errors in the `UnsafeCell` path. Miri checks all six tests, including both
designs.

Callback order produced by both (hand-written expectation in
`script::EXPECTED_ORDER`):

```
P1.changed, P2.changed, P3.changed, invalidate_measure, P4.changed,
measure.enter, parent.P5.changed, child.add, child.loaded.read_parent, measure.exit
```

## Comparison for ADR 0003

| Axis | (a) arena | (b) refcount |
|------|-----------|--------------|
| Re-entrancy | Passes. Borrow ends before every callout; no `unsafe` in node access. | Passes. `Cell`/`UnsafeCell` makes node mutation legal under a shared ref; callouts run after mutation. |
| Safety surface | No `unsafe`; the compiler enforces the borrow discipline. | `unsafe` for `UnsafeCell` and handle recovery; Miri is the guard. |
| SPIKE-07 header (strong/weak, `EXTERNALLY_ROOTED`/`PEGGED`, `foreign` slot, tracker hook) | Can hold the header per slot, but the arena owns lifetime, so "external root keeps it alive" has to be layered on top of slot occupancy. | The header *is* the design: strong/weak counts, external-root flags and the tracker hook attach directly to the allocation. |
| Generational handles for the ABI (01-08, 01-09) | Free: a removed handle resolves to `None`. | Not free: a stale pointer handle dangles. Needs a `u64 -> (slot, generation)` table at the ABI seam, exactly what ARCHITECTURE §1 already specifies ("handle table maps `u64` to a strong ref only at the ABI"). |
| Object identity / sharing (brushes, transforms, DataContext, animations outliving the tree) | Every node access is a slotmap lookup; sharing means handles, and lifetime is the arena's. | Natural: `Rc`-style ownership, parent as non-owning `Weak`, shared objects just clone a strong ref. |

## Recommendation for ADR 0003

**Use design (b), intrusive refcount with per-field `Cell`/`UnsafeCell`, and put
the generational handle table at the ABI seam.**

Why not (a): it passes re-entrancy cleanly, but it is the weaker fit for the
other two axes. WinUI objects are shared and outlive tree removal (external
roots, animations, foreign C# holders), which the refcount header from SPIKE-07
expresses directly; bolting that onto an arena means re-implementing counts on
top of slot occupancy. And ARCHITECTURE §1 already chose "Rc-style single-thread
refcount with interior mutability ... handle table maps `u64` to a strong ref
only at the ABI", which is (b) plus the side table.

The side table is the price of (b) and the reason stale handles are safe at the
ABI: internals use the allocation directly, foreign holders get a validated
`u64`. Keep `unsafe` confined to `src/rc.rs` and keep the Miri job in CI for it.

If the `unsafe` surface turns out hard to police across a full control set,
design (a) is the fallback: it is the safer default and needs no Miri gate, at
the cost of the refcount layer and a lookup per access.

## Verdict

Verdict: PROVEN

Both storage designs survive the re-entrancy torture script with zero borrow
panics and an identical, hand-checked callback order, and the refcount design
runs clean under Miri. The question is answered; the recommendation is design
(b) with an ABI handle table.

## Limits

- Single-threaded UI-thread model only (the core is single-threaded per
  ARCHITECTURE). No `Send`/`Sync`, no locks.
- Recursion depth beyond the script's callback chain is not measured.
- `RcStore::destroy` frees immediately; a stale handle is dangling by design,
  which is why the ABI needs the side table.
