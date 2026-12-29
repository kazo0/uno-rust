---
status: diagnosed
trigger: "Resolve the flagged 02-09 prohibition (REVIEW WR-03): confirm whether dropping a removed or replaced Value while ObservableVector's items RefCell borrow is held can run a Foreign release callback that re-enters the collection and panics"
created: 2026-12-16T16:22:50Z
updated: 2026-12-16T16:22:50Z
audit_acknowledged:
  milestone: v1.0
  at: 2026-12-29
  status: diagnosed
---

## Current Focus
<!-- OVERWRITE on each update - reflects NOW -->

hypothesis: ObservableVector's mutation methods drop displaced `Value`s while the `items: RefCell<Vec<Value>>` mutable borrow guard is still alive (remove_at, remove_at_end, set_at, clear, replace_all). Because `Value::Foreign(Rc<ForeignRef>)` runs its release callback in `ForeignRef::drop` (and dropping a last `Value::Object(Strong)` runs `release_box`, which drops the object's Foreign slot), that callback runs re-entrantly while the borrow is held; re-entering the collection (e.g. `size()`/`get_at`/`remove_at`) calls `items.borrow()`/`borrow_mut()` and panics with `already borrowed`.
test: Static read of all five mutation paths and the `Value` / `ForeignRef` / `Strong` drop chains; no runtime test needed for the find_root_cause_only diagnosis.
expecting: Each mutation path's displaced Value drop is lexically inside the `items` borrow guard; confirmed for all five.
next_action: Return ROOT CAUSE FOUND to caller (diagnose-only mode; no implementation edits).
reasoning_checkpoint:
  hypothesis: "Dropping a displaced Value (last Rc<ForeignRef>, or last Strong<DependencyObject> whose ForeignSlot releases on free) while ObservableVector.items is mutably borrowed runs the Foreign release callback under that borrow; a re-entrant collection call then panics with 'already borrowed'."
  confirming_evidence:
    - "observable_vector.rs:137-142 set_at: `items[i] = value;` drops the old Value inside the `let mut items = self.items.borrow_mut()` block."
    - "observable_vector.rs:173-181 remove_at: `items.remove(i);` returns the removed Value as a temporary dropped at the end of the statement, still inside the borrow guard."
    - "observable_vector.rs:184-195 remove_at_end: `items.pop();` discards the Option<Value> immediately, inside the borrow guard."
    - "observable_vector.rs:217-220 clear: `self.items.borrow_mut().clear();` — the temporary RefMut lives to the end of the statement and clear() drops every element while it is alive."
    - "observable_vector.rs:232-235 replace_all: `*self.items.borrow_mut() = items;` — the assignment drops the old Vec's Values while the temporary RefMut is alive."
    - "uno-base/src/foreign.rs:35-39 ForeignRef::drop calls `(self.release)(self.ud)` synchronously."
    - "uno-props/src/value.rs:184-196 Value::Foreign holds Rc<ForeignRef>, so dropping the last clone runs the release."
    - "uno-base/src/refcount.rs:309-347 release_box drops the object's value and its header.foreign ForeignSlot, running release callbacks synchronously, so dropping a last Value::Object(Strong) can also run arbitrary callbacks under the borrow."
    - "Contrast: uno-props/src/property_system.rs:311-327 (update) returns displaced values from with_entry and drops them after the store borrow ends; dependency_object.rs:231-240 does the same for drain_owned."
  falsification_test: "Would be refuted if any of the five mutation paths moved the displaced Value(s) out in a way whose Drop runs after the `items` borrow guard ends. Direct reading shows all five drop inside the guard (the guard is a lexical binding or a temporary alive through the full statement)."
  fix_rationale: "Not applied (diagnose-only). Fix must move displaced Values out of the borrow scope (e.g. `let removed = { let mut items = ...; items.remove(i) }; drop(removed);`, `std::mem::replace`/`mem::take` for set_at/clear/replace_all) and drop them only after the guard is released, matching the property_system.rs pattern. Fixing inside ObservableVector covers every caller (DependencyObjectCollection, ItemCollection, UIElementCollection)."
  blind_spots: "No runtime reproduction executed (no failing test exists; diagnose-only static confirmation). The ordering of the deferred drop relative to self.raise() (before vs after VectorChanged dispatch) is a semantic choice not resolved by this diagnosis; property_system.rs drops displaced values before dispatching change callbacks."
  candidate_causes:
    - "code: displaced Values dropped inside the RefCell borrow scope in ObservableVector's five mutators"
    - "code: ForeignRef::drop is synchronous (by design), so any Value drop can run re-entrant user code"
    - "config: none identified"
    - "environment: none identified (single-threaded UI thread; deterministic)"
    - "data: input is any Value stored in a collection; Foreign values are accepted by ObservableVector and ItemCollection, and any last-referenced Object can carry Foreign state"
  and_gate: "yes — the panic requires TWO co-occurring conditions: (1) a displaced Value whose drop triggers a callback (last Rc<ForeignRef>, or last Strong of an object whose free runs Foreign release), AND (2) that callback re-enters the same ObservableVector while the items borrow is still held. Both are present on the named paths; the fix (defer the drop) removes condition (1)'s timing and addresses the root cause."

## Symptoms
<!-- Written during gathering, then IMMUTABLE -->

expected: Displaced Values from remove_at, remove_at_end, set_at, clear and replace_all are dropped only after the items RefCell borrow is released (or the release is otherwise deferred), so a re-entrant release callback cannot panic with "already borrowed"
actual: User chose to fix REVIEW WR-03: ObservableVector drops removed/replaced Values (which may run Foreign release callbacks) while the items RefCell borrow is held (crates/uno-element/src/observable_vector.rs remove_at/set_at/clear/replace_all)
errors: None reported (no failing test; judgment-tier prohibition flag)
reproduction: Test 1 in UAT (.planning/phases/02-object-model-and-api-model/02-UAT.md)
started: Discovered during UAT

## Eliminated
<!-- APPEND only - prevents re-investigating -->

- hypothesis: The borrow panic comes from the VectorChanged observer dispatch path (`raise`/`drain_pending`).
  evidence: `raise` is called only after each mutation's borrow block ends; `drain_pending` clones the observer snapshot and only takes short `observers`/`pending` borrows, never holding them across callbacks. Existing tests `reentrant_observer_removes_self_and_appends`, `reentrant_mutation_notification_waits_for_outer_dispatch`, and `reentrant_observer_on_dependency_object_collection_does_not_borrow_panic` (collections.rs:450-502) already cover and pass this path.
  timestamp: 2026-12-16T16:22:50Z

- hypothesis: The problem is specific to one wrapper (UIElementCollection/DependencyObjectCollection/ItemCollection) adding its own borrow.
  evidence: Those wrappers call `ObservableVector` methods with no `items` borrow of their own; the offending borrow is entirely inside `ObservableVector`. Fixing the five methods in observable_vector.rs covers all wrappers.
  timestamp: 2026-12-16T16:22:50Z

## Evidence
<!-- APPEND only - facts discovered -->

- timestamp: 2026-12-16T16:22:50Z
  checked: crates/uno-element/src/observable_vector.rs:137-235
  found: All five mutators drop displaced Values while the `items` RefCell borrow guard is alive — set_at (`items[i] = value`), remove_at (`items.remove(i)` temporary), remove_at_end (`items.pop()` temporary), clear (temporary `borrow_mut().clear()`), replace_all (temporary `borrow_mut()` assignment drops old Vec).
  implication: A Value drop that runs user code re-enters with the RefCell already mutably borrowed, so any `items.borrow()`/`borrow_mut()` in the callback panics "already borrowed".

- timestamp: 2026-12-16T16:22:50Z
  checked: crates/uno-props/src/value.rs:182-196 and crates/uno-base/src/foreign.rs:14-39
  found: `Value::Foreign(Rc<ForeignRef>)`; `ForeignRef::drop` invokes `(self.release)(self.ud)` synchronously when the last Rc drops.
  implication: Direct Foreign values in a collection trigger the re-entrant callback during the in-borrow drop.

- timestamp: 2026-12-16T16:22:50Z
  checked: crates/uno-base/src/refcount.rs:233-244, 305-347
  found: Dropping the last `Strong<DependencyObject>` calls `release_box`, which drops the object's value and takes/drops `header.foreign` (ForeignSlot), invoking its release callback synchronously.
  implication: The hazard is broader than direct `Value::Foreign`: removing/replacing the last reference to an object that owns Foreign state also runs user callbacks under the `items` borrow.

- timestamp: 2026-12-16T16:22:50Z
  checked: crates/uno-props/src/property_system.rs:311-327 and crates/uno-props/src/dependency_object.rs:227-249
  found: Established codebase pattern is to return displaced values from the borrow scope and `drop(displaced)` after the borrow ends, with comments noting a Foreign release callback may re-enter the core.
  implication: ObservableVector is the outlier; the same deferred-drop pattern is the intended fix shape.

- timestamp: 2026-12-16T16:22:50Z
  checked: crates/uno-element/tests/collections.rs:450-502
  found: Existing re-entrancy tests cover VectorChanged observers only; none exercise a Foreign release callback (or object release) during remove_at/remove_at_end/set_at/clear/replace_all.
  implication: No regression test currently guards this path; a test that stores a Value::Foreign with a release callback that calls vector.size()/remove_at and performs each mutator would reproduce the panic pre-fix.

- timestamp: 2026-12-16T16:22:50Z
  checked: crates/uno-element/src/dependency_object_collection.rs, item_collection.rs, ui_element_collection.rs
  found: Wrappers delegate to ObservableVector methods without holding an `items` borrow of their own (UIElementCollection pre-reads old via get_at but the actual displaced drop still happens inside vector.set_at/remove_at/clear/replace_all).
  implication: Root cause and fix location are both in ObservableVector.

## Resolution
<!-- OVERWRITE as understanding evolves -->

root_cause: "ObservableVector's five mutating methods (remove_at, remove_at_end, set_at, clear, replace_all in crates/uno-element/src/observable_vector.rs) drop displaced Values while the `items: RefCell<Vec<Value>>` mutable borrow is still held. Dropping a Value can synchronously run user code — `ForeignRef::drop` invokes its release callback, and dropping a last `Strong<DependencyObject>` runs `release_box`, which drops the object's ForeignSlot and invokes its release callback. A release callback that re-enters the collection calls `items.borrow()`/`borrow_mut()` and panics with 'already borrowed'. Both a callback-bearing displaced Value and a re-entrant callback are required simultaneously (AND-gate)."
fix: ""
verification: ""
files_changed: []
