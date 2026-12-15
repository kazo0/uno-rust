# SPIKE-07: cross-collector lifetime

## Question

Can a refcounted object header with an external-root bit, a weak slot and a
tracker hook break a reference cycle that spans the Rust refcount and the .NET
GC? The cycle: a C# `Wrapper` holds a native handle (one strong ref), and the
native object holds a `GCHandle` to that `Wrapper`. Neither collector can free
it alone. Milestone two's C# projection needs the answer, and it feeds ADR 0003
together with SPIKE-06.

## Reproduce

```powershell
pwsh -File spikes/s07-lifetime/run.ps1            # all runs + tests -> evidence/gc-host.log
cargo test --manifest-path spikes/s07-lifetime/Cargo.toml
```

`run.ps1` builds the `s07_lifetime.dll` cdylib (release), builds
`tools/oracles/gc-host` (Release, into `bin/run`), copies the DLL next to it,
runs the positive, `--no-hook` and `--live-tree` modes, then `cargo test`.

## Versions

| Tool | Version |
|------|---------|
| Rust | 1.100.1 (repo pin) |
| `slotmap` | `=1.1.1` |
| .NET SDK / runtime | 11.0.101 / 11.0.1, CoreCLR, workstation GC |
| host | Windows 11 Pro, x86_64-pc-windows-msvc |

## The header and the ABI

```rust
pub struct ObjHeader {
    strong: Cell<u32>,
    weak: Cell<u32>,
    flags: Cell<u8>,                          // EXTERNALLY_ROOTED=1, PEGGED=2, IN_LIVE_TREE=4
    foreign: Cell<Option<(usize, extern "C" fn(usize))>>, // (ud, release_fn)
}
static TRACKER_HOOK: extern "C" fn(ud: usize, rooted: i32)  // process-wide, optional
```

Objects live in a UI-thread-local `SlotMap`; the ABI handle is the `u64` from
`KeyData::as_ffi()`. Every export runs in `catch_unwind` and returns `0 OK`,
`1 STALE_HANDLE` or `2 PANIC`; nothing unwinds into C. No borrow of the table is
held across a callout (`release_fn`, tracker hook), so callouts may re-enter.

Exports: `uno_obj_new`, `uno_obj_add_ref`, `uno_obj_release`,
`uno_obj_add_weak`, `uno_obj_upgrade`, `uno_obj_release_weak`,
`uno_obj_set_foreign`, `uno_obj_set_flags`, `uno_set_tracker_hook`,
`uno_tracker_sweep`, `uno_post_release` (the only thread-safe one),
`uno_pump`, `uno_live_count`.

## Protocol

1. **Create.** C# calls `uno_obj_new` (strong = 1, owned by the `Wrapper`) and
   builds the `Wrapper` around the handle.
2. **Foreign slot.** C# allocates a `Normal` `GCHandle` to the `Wrapper`, keeps
   it in a dictionary under an id `ud`, and calls
   `uno_obj_set_foreign(h, ud, release_fn)`. The cycle now exists.
3. **Sweep.** `uno_tracker_sweep` (also run by every `uno_pump`) calls the hook
   for each live object that has a foreign slot: `rooted = 0` when none of
   `EXTERNALLY_ROOTED`, `PEGGED`, `IN_LIVE_TREE` is set, else `rooted = 1`.
4. **Downgrade.** On `rooted = 0` the C# hook swaps the `Normal` handle for a
   `Weak` one. On `rooted = 1` it swaps back to `Normal` if the target still
   exists. Now only the native side's strong count is a real root, and it is
   owned by a `Wrapper` that nothing managed roots.
5. **Collect.** `GC.Collect()` finds the `Wrapper` unreachable; the weak handle
   and the test's `WeakReference` clear.
6. **Finalize.** The `Wrapper` finalizer runs on the .NET finalizer thread and
   calls only `uno_post_release(handle)`.
7. **Post.** `uno_post_release` pushes the handle onto a `Mutex` queue. It never
   touches the object table (which is thread-local to the UI thread).
8. **Pump.** `uno_pump` on the UI thread drains the queue and calls release.
   A stale entry is a no-op.
9. **Free.** Strong reaches 0: the slot is removed (or kept as a dead header
   while weak > 0), then `release_fn(ud)` runs outside the borrow and C# frees
   its `GCHandle`.

## Results

`evidence/gc-host.log`:

| Run | Expected | Got |
|-----|----------|-----|
| positive (hook set) | `NATIVE_LIVE=0 MANAGED_ALIVE=false` | `NATIVE_LIVE=0 MANAGED_ALIVE=false`; finalizer thread 1, UI thread 2 |
| `--no-hook` (negative control) | `NATIVE_LIVE=1 MANAGED_ALIVE=true` | `NATIVE_LIVE=1 MANAGED_ALIVE=true`; finalizer never ran |
| `--live-tree`, flag set | `1 / true` | `NATIVE_LIVE=1 MANAGED_ALIVE=true` |
| `--live-tree`, flag cleared | `0 / false` | `NATIVE_LIVE=0 MANAGED_ALIVE=false` |

`cargo test` (`tests/header.rs`), 6 passed:

- `weak_keeps_slot_not_object`: strong 1 -> 0 with weak 1 frees the object
  (live count 0, `release_fn` called once), `uno_obj_upgrade` fails, the weak
  release still finds the header, a second weak release is stale.
- `upgrade_succeeds_while_alive`.
- `sweep_reports_only_unrooted_objects_as_unrooted`: `EXTERNALLY_ROOTED`,
  `PEGGED` and `IN_LIVE_TREE` each report `rooted = 1`; unpegging flips to 0;
  the sweep frees nothing by itself.
- `stale_handle_from_every_export`: a released handle (with its slot reused by
  a new generation), a never-issued handle and `0` return `STALE_HANDLE` from
  every handle-taking export, and the object in the reused slot is untouched.
  `uno_post_release` is the exception by design: it always queues, and the
  pump drops the stale entry.
- `panic_in_export_returns_status_and_process_continues`: `uno_obj_new(NULL)`
  returns `PANIC`; the same thread keeps using the table.
- `post_release_from_other_thread_frees_on_pump`: posting from a second thread
  frees nothing until `uno_pump` runs on the owning thread.

## How the header fits SPIKE-06

SPIKE-06 recommends design **(b)**: intrusive refcount with per-field
`Cell`/`UnsafeCell`, plus a generational `u64` handle table at the ABI seam.

- **(b), the recommendation.** This header is the (b) header: the counts,
  flags and foreign slot are `Cell`s on the allocation, mutated through a
  shared reference, with no borrow across a callout. This spike keeps the
  headers *in* the slotmap for brevity; in (b) proper they sit on the `Rc`-style
  allocation and the slotmap becomes the ABI side table that maps `u64` to a
  strong ref. The tracker-hook protocol is unchanged by that move: the sweep
  walks objects that have a foreign slot, and the stale-handle guarantee comes
  from the side table's generations, exactly as tested here.
- **(a), the fallback.** The same header fits in an arena slot unchanged (that
  is literally what this spike does). The cost SPIKE-06 named shows up here:
  "alive" is strong > 0 layered on top of slot occupancy, and a weak ref keeps
  a dead header in its slot.

Either way the foreign-holder rules are the same: one `foreign` slot per
object, the hook decides strong vs weak on the managed side, and only the UI
thread frees.

## Verdict

Verdict: PROVEN

A real CoreCLR GC and the Rust refcount jointly free the cycle through the
tracker hook (native live count 0, managed `WeakReference` dead), the negative
control leaks exactly as predicted without the hook, a live-tree flag keeps both
sides alive until cleared, and the finalizer only posts while the UI thread
frees.

## Limits

- CoreCLR desktop, workstation GC only. Mono (WASM, Android, iOS) and NativeAOT
  are not exercised (milestone two).
- One object, one foreign holder. A graph of many wrappers referencing each
  other through native children is not tested; the sweep is O(objects with a
  foreign slot) per pump.
- Downgrade-then-reroot race: if an object becomes rooted after its wrapper was
  collected, the hook cannot resurrect it (target is null). A real projection
  must peg before handing a native object to managed code that could re-root
  it. The spike only re-strengthens if the target survives; a full peg/unpeg
  protocol is milestone-two work.
- `uno_post_release` cannot report a stale handle (it only queues).
