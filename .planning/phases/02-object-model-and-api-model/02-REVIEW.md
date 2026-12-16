---
phase: 02-object-model-and-api-model
reviewed: 2026-12-16T00:00:00Z
depth: standard
files_reviewed: 2
files_reviewed_list:
  - crates/uno-element/src/observable_vector.rs
  - crates/uno-element/tests/collections.rs
findings:
  critical: 1
  warning: 1
  info: 1
  total: 3
  necessity: 0
status: issues_found
---

# Phase 02: Code Review Report (incremental, plan 02-21)

**Reviewed:** 2026-12-16
**Depth:** standard
**Files Reviewed:** 2
**Status:** issues_found

## Summary

This is an **incremental review** covering only plan 02-21 (`git diff aa10cc7 -- crates/uno-element/src/observable_vector.rs crates/uno-element/tests/collections.rs`). It replaces the earlier full-phase review, whose WR-03 this plan addresses.

The five mutators (`set_at`, `remove_at`, `remove_at_end`, `clear`, `replace_all`) now move the displaced value out of the `items` borrow and drop it before `raise`. The "already borrowed" panic is gone: all 35 tests in `cargo test -p uno-element --test collections` pass.

**WR-03 status: only partly resolved.** The panic is fixed, but the fix adds a new correctness bug (CR-01). The displaced value is dropped *between* the mutation and the enqueue of its notification. A release callback that mutates the vector therefore has its `VectorChanged` delivered *before* the outer mutation's event. The outer event then carries an index computed against a list state that observers have not yet seen. A scratch probe confirmed this (see CR-01). Before this plan, the scenario panicked. Now any observer that mirrors the list goes out of sync without any error. The new tests don't catch this because none of the re-entrant-mutation tests attach an observer.

No necessity findings. `$HOME/.claude-personal/gsd-core/references/necessity-review.md` was not loaded. The diff adds no guards, so there was nothing to assess.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: Re-entrant release delivers its VectorChanged before the outer mutation's event, so observers get out-of-order and out-of-range indices

**File:** `crates/uno-element/src/observable_vector.rs:149-150, 186-187, 200-201` (also `227-228` and `243-244`, which are harmless because `Reset` forces a full resync)
**Issue:** Each mutator does mutate, then `drop(displaced)`, then `self.raise(change, index)`. If the drop runs a `ForeignRef` release, or frees the last `Strong<DependencyObject>`, that callback can call back into the vector. This is the case the plan exists to support. Any mutation it makes calls `raise` while `pending` is still empty. Its event is enqueued first, and (when not already dispatching) delivered immediately. Only after that is the outer event enqueued, with the `index` captured before the drop. Observers see the events in the opposite order to the mutations. An observer that applies events incrementally (a mirror, or a future ItemsControl generator) is sent an index that does not match its state.

This was reproduced with a scratch crate outside the repo. The list was `[Bool, Foreign]`, the Foreign's release removes the last item, and one observer applies `ItemRemoved` to a mirror. Then `remove_at_end()` ran:
```
OBSERVER: ItemRemoved(1) out of range for mirror len 1
events [(ItemRemoved, 0, 2), (ItemRemoved, 1, 1)]
actual size 0 mirror [1]
```
The real order is "remove index 1, then remove index 0". Observers see "remove 0, then remove 1", and the second index is out of range. The vector ends up empty while the observer's mirror still holds an item. `set_at` and `remove_at` fail the same way whenever the release callback changes an index at or below `index`. When the outer call is made from inside an observer (`dispatching == true`), the event queue has the same inversion.

The module doc (lines 21-25) justifies the order as "matching `property_system::update`". That comparison does not hold. `update` *re-reads* the effective value after the drop (`property_system.rs:328`), so its dispatch always describes the post-drop state. The vector instead dispatches an index captured before the drop.

**Fix:** Enqueue the outer notification before the drop, then drain. Any event raised during the release then queues behind the outer one, and observers receive events in mutation order:
```rust
pub fn set_at(&self, index: u32, value: Value) -> Result<(), CollectionError> {
    let displaced = {
        let mut items = self.items.borrow_mut();
        let i = checked_item_index(index, items.len())?;
        std::mem::replace(&mut items[i], value)
    };
    self.raise_after_drop(CollectionChange::ItemChanged, index, displaced);
    Ok(())
}

/// Queues the notification first so any mutation made by the displaced value's release
/// callback is delivered after it, then drops the displaced value, then dispatches.
fn raise_after_drop<T>(&self, change: CollectionChange, index: u32, displaced: T) {
    self.pending.borrow_mut().push_back((change, index));
    drop(displaced);
    self.drain_pending();
}
```
Use the same pattern in `remove_at`, `remove_at_end`, `clear` and `replace_all`. The release still runs with no `items` borrow held, so WR-03 stays fixed. One more thing changes: if the release runs while `dispatching` is false and itself mutates, its nested `raise` drains the queue, outer event first. So the release can run before the outer event is delivered, but delivery order always matches mutation order. Update the module doc to say this rather than citing `property_system::update`.

## Warnings

### WR-01: Tests pin the buggy ordering and never observe a re-entrant mutation

**File:** `crates/uno-element/tests/collections.rs:799-810` and `720-783`, `820-895`
**Issue:** `displaced_foreign_release_runs_before_vector_changed_dispatch` asserts `["release", "observer"]`. Its release callback does not mutate, so the test doesn't show whether events stay ordered. Every test whose release *does* mutate (`RELEASE_REMOVES_LAST = true`: `set_at_…`, `remove_at_…`, `remove_at_end_…`, `replace_all_…`, `removing_last_object_…`, `item_collection_replace_all_…`) attaches no observer. So nothing checks the `VectorChanged` sequence that the re-entrant path produces, which is how CR-01 slipped through.
**Fix:** Add one test per indexed mutator (`set_at`, `remove_at`, `remove_at_end`) with `RELEASE_REMOVES_LAST = true` and `record_observer_order` attached. Assert the event sequence matches mutation order, for example `remove_at_end` on `[sentinel, foreign]` → `[(ItemRemoved, 1), (ItemRemoved, 0)]`. If the fix lets the release run before dispatch, the `["release", "observer"]` order assertion can stay. Otherwise, relax it to check event order only.

## Info

### IN-01: `remove` comment stays true only because of an implicit invariant

**File:** `crates/uno-element/src/observable_vector.rs:213-214`
**Issue:** "The index was just read from the list and no callout ran in between" is correct, because `remove` holds no clone and `remove_at` is the first callout. The `let _ =` would hide an `OutOfRange` if a future edit added a callout between the lookup and the removal, for example by dropping something.
**Fix:** Use `debug_assert!(self.remove_at(index as u32).is_ok())`, or keep the result and return `self.remove_at(index as u32).is_ok()`.

---

_Reviewed: 2026-12-16_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_
