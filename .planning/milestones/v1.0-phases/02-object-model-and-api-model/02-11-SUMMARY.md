---
phase: 02-object-model-and-api-model
plan: "11"
subsystem: object-model
tags: [uno-element, observable-vector, dependency-object-collection, item-collection, collections, objm-07]

requires:
  - phase: 02-object-model-and-api-model
    plan: "02-09"
    provides: DependencyObject with class_data slot, ClassVTable (create, drain_class_data), Value (Object), SolidColorBrush

provides:
  - crates/uno-element/src/observable_vector.rs — non-generic ObservableVector over Value, CollectionChange, CollectionError, VectorChangedFn, class_data helpers
  - crates/uno-element/src/dependency_object_collection.rs — activatable DependencyObjectCollection (DO-only values, drain_class_data)
  - crates/uno-element/src/item_collection.rs — activatable ItemCollection over any Value
  - crates/uno-element/tests/collections.rs — 24 tests (tracer, 6 ported Uno tests, edge cases, re-entrancy, lifetime)
  - tracking/upstream-tests/uno/.../Given_ObservableVector.cs.json and Given_DependencyObjectCollection.cs.json — triaged inventories
  - tracking/deviations/02-11-reentrant-notification-queued.md — ordering deviation record

affects: [02-12, 02-13, 02-15, 02-16]

actuals:
  tokens: 11852   # chars/4 over the realized diff (47,409 chars)
  tasks: 2
  commits: 2      # measured: git rev-list --count af6b1636b962a9991732f3b3846553892ecfae10..bb9c1fd5deff03ab13c8f9bbc3ca924917e3dec5
  plan_head_before: af6b1636b962a9991732f3b3846553892ecfae10
  plan_head_after: bb9c1fd5deff03ab13c8f9bbc3ca924917e3dec5

tech-stack:
  added: []
  patterns:
    - "One non-generic ObservableVector over Value stored in collection class_data as Rc<ObservableVector>; cloning the Rc releases the class_data borrow before any mutation/callout so re-entrant observers never hit a borrow panic"
    - "VectorChanged observers are extern \"C\" fn(ctx, CollectionChange, u32) with u64 tokens, dispatched over a snapshot and skipping observers removed mid-dispatch"
    - "Nested notifications from observers are queued on a per-vector pending VecDeque and drained after the outer observer loop finishes (no recursive observer entry)"
    - "Collection ClassVTables chain to a shared pub(crate) DEPENDENCY_OBJECT_VTABLE; drain_class_data moves Value::Object items into the iterative release worklist via drain_vector_class_data"
    - "Collection accessors are associated functions on unit structs taking &DependencyObject (same shape as SolidColorBrush::color)"

key-files:
  created:
    - crates/uno-element/src/observable_vector.rs
    - crates/uno-element/src/dependency_object_collection.rs
    - crates/uno-element/src/item_collection.rs
    - crates/uno-element/tests/collections.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_Foundation_Collections/Given_ObservableVector.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObjectCollection.cs.json
    - tracking/deviations/02-11-reentrant-notification-queued.md
  modified:
    - crates/uno-element/src/lib.rs

key-decisions:
  - "Collections live in uno-element (crate boundary discretion per plan) so plan 02-12 can build UIElementCollection on top without crossing crates"
  - "ObservableVector::clear always raises Reset(0), including on an empty vector, matching Uno's ObservableVector.Clear and DependencyObjectCollection.Clear (tested)"
  - "set_at raises ItemChanged even when the same value is set again, matching WinUI Vector<T>::SetAt and Uno's indexer"
  - "Nested notifications are queued rather than raised synchronously re-entrant (deviation from Uno/WinUI synchronous raise logged in tracking/deviations/02-11-reentrant-notification-queued.md); required by the plan's re-entrancy truth"
  - "DependencyObjectCollection validates Value::Object on insert/set/replace_all and returns CollectionError::TypeMismatch before mutating or raising; ItemCollection accepts any Value"
  - "ItemCollection is an activatable DependencyObject per the API model (base DependencyObject); its ItemsSource projection belongs to ItemsControl (plan 02-12/phase 7)"
  - "class_data holds Rc<ObservableVector> so no class_data borrow is held across a VectorChanged callback"

patterns-established:
  - "Ported upstream tests carry //! Tests: headers and captured inventories; this plan's dispositions include two n/a:uno-only-* entries and one n/a:non-generic-value-vector-has-no-element-type entry"
  - "Re-entrant observer tests stash the Rc<ObservableVector> or Strong<DependencyObject> in a thread-local, clone it out before mutating inside the callback"

requirements-completed: [OBJM-07]

coverage:
  - id: D1
    description: "Non-generic ObservableVector over Value raises VectorChanged (ItemInserted/ItemRemoved/ItemChanged/Reset) to registered observers in order after the mutation, with insert_at(len) appending, out-of-range Result errors raising nothing, and clear/replace_all raising Reset"
    requirement: OBJM-07
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/collections.rs#when_item_added_vector_changed, #when_item_added_through_ilist, #when_item_removed_vector_changed, #when_item_set_vector_changed, #when_same_item_set_vector_changed, #insert_at_out_of_range_raises_nothing, #clear_raises_reset_including_on_empty, #replace_all_raises_reset"
        status: pass
    human_judgment: false
  - id: D2
    description: "DependencyObjectCollection is an activatable DependencyObject holding DependencyObjects, raising VectorChanged, rejecting non-DO values with TypeMismatch, and releasing contained objects iteratively on drop"
    requirement: OBJM-07
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/collections.rs#tracer_dependency_object_collection_insert_raises_vector_changed, #when_add_collection_changed, #dependency_object_collection_rejects_non_do, #dependency_object_collection_drain_releases_all_items"
        status: pass
    human_judgment: false
  - id: D3
    description: "ItemCollection activatable DependencyObject holding strings, numbers and DependencyObjects, notifying like the vector and draining contained objects on release"
    requirement: OBJM-07
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/collections.rs#item_collection_holds_any_value_and_notifies, #item_collection_drain_releases_items"
        status: pass
    human_judgment: false
  - id: D4
    description: "Re-entrant observers mutating or unregistering during notification do not panic; the nested notification is delivered after the outer dispatch and a removed observer does not receive it"
    requirement: OBJM-07
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/collections.rs#reentrant_observer_removes_self_and_appends, #reentrant_mutation_notification_waits_for_outer_dispatch, #reentrant_observer_on_dependency_object_collection_does_not_borrow_panic"
        status: pass
    human_judgment: false
  - id: D5
    description: "Uno Given_ObservableVector and Given_DependencyObjectCollection inventories captured and triaged; port-status, stub-gate and clippy gates green"
    requirement: OBJM-07
    verification:
      - kind: other
        ref: "cargo test -p uno-element (24 passed); cargo xtask port-status --check (exit 0; observable_vector 5/7 ported passing, dependency_object_collection 1/2 ported passing); cargo xtask stub-gate; cargo clippy -p uno-element --all-targets -- -D warnings"
        status: pass
    human_judgment: false

duration: 1 min
started: 2026-12-16T04:57:54Z
completed: 2026-12-16T04:59:11Z
status: complete
---

# Phase 2 Plan 11: Observable collections, DependencyObjectCollection and ItemCollection Summary

**One non-generic `ObservableVector` over `Value` with `VectorChanged` observers and queued re-entrant notifications, wrapped as activatable `DependencyObjectCollection` (DO-only) and `ItemCollection` (any value), backed by 24 passing tests and two triaged Uno inventories.**

## Performance

- **Duration:** 1 min
- **Started:** 2026-12-16T04:57:54Z
- **Completed:** 2026-12-16T04:59:11Z
- **Tasks:** 2/2
- **Files modified:** 8 (7 created, 1 modified)
- **Tests:** `cargo test -p uno-element` 24 passed; `cargo xtask port-status --check`, `cargo xtask stub-gate`, `cargo clippy -p uno-element --all-targets -- -D warnings` all exit 0

## Accomplishments
- `ObservableVector` over `Value` with `size`, `get_at`, `set_at`, `insert_at`, `append`, `remove_at`, `remove_at_end`, `remove`, `clear`, `index_of`, `replace_all`, `add_vector_changed`, `remove_vector_changed`; `CollectionChange` numbered as WinRT (Reset 0, ItemInserted 1, ItemRemoved 2, ItemChanged 3); `CollectionError::{OutOfRange, TypeMismatch}`.
- Mutations update the list, release the borrow, then notify a snapshot of observers in registration order; `insert_at(size)` appends, out-of-range operations return `OutOfRange` with no notification, `clear` raises `Reset(0)` even when empty (Uno upstream behaviour), `set_at` raises `ItemChanged` even for the same value.
- Nested notifications from re-entrant observers are queued on a per-vector pending list and drained after the outer observer loop finishes; removed observers are skipped; no borrow is held across any callback.
- `DependencyObjectCollection` and `ItemCollection` are activatable `DependencyObject`s whose `class_data` holds `Rc<ObservableVector>`; `DependencyObjectCollection` rejects non-`Value::Object` values with `TypeMismatch`; both drain owned items into the iterative release worklist so `live_objects()` returns to baseline.
- Six Uno tests ported (`when_item_added_vector_changed`, `when_item_added_through_ilist`, `when_item_removed_vector_changed`, `when_item_set_vector_changed`, `when_same_item_set_vector_changed`, `when_add_collection_changed`); the remaining captured tests carry `n/a:` dispositions (Uno-only IList override, non-generic vector element type, Uno-only `ReplaceRange` versioned walk).

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — DependencyObjectCollection insert raises VectorChanged** - `4e70851` (feat)
2. **Task 2: Full vector semantics, ItemCollection, re-entrancy, ported Uno tests** - `bb9c1fd` (feat)

**Plan metadata:** this SUMMARY commit (docs: complete plan)

## Files Created/Modified
- `crates/uno-element/src/observable_vector.rs` - ObservableVector, CollectionChange, CollectionError, VectorChangedFn, class_data vector helpers
- `crates/uno-element/src/dependency_object_collection.rs` - DependencyObjectCollection ClassVTable and typed accessors
- `crates/uno-element/src/item_collection.rs` - ItemCollection ClassVTable and untyped accessors
- `crates/uno-element/src/lib.rs` - module wiring and re-exports
- `crates/uno-element/tests/collections.rs` - 24 tests (tracer, ported Uno tests, edge cases, re-entrancy, lifetime)
- `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_Foundation_Collections/Given_ObservableVector.cs.json` - 5 ported, 2 n/a
- `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObjectCollection.cs.json` - 1 ported, 1 n/a
- `tracking/deviations/02-11-reentrant-notification-queued.md` - ordering deviation record

## Decisions Made
- Collections live in `uno-element` so plan 02-12's `UIElementCollection` extends the vector without crossing crates (recorded crate-boundary discretion).
- `class_data` holds `Rc<ObservableVector>`; accessors clone the `Rc` so the `class_data` borrow is released before any mutation or callback.
- `ItemCollection` is an activatable `DependencyObject` per the API model; its `ItemsSource` projection is left to `ItemsControl` (plan 02-12/phase 7).
- Nested notification queueing deviates from Uno/WinUI's synchronous re-entrant raise; documented in `tracking/deviations/02-11-reentrant-notification-queued.md` and required by the plan's re-entrancy truth.

## Deviations from Plan

### Auto-fixed Issues

None - plan executed as written. One ordering deviation from upstream (queued nested notifications) is recorded in `tracking/deviations/02-11-reentrant-notification-queued.md` as the plan's re-entrancy truth requires.

## Issues Encountered
- `cargo xtask port-status --capture` captured 9 of the 10 upstream tests the plan expected: `Given_DependencyObjectCollection.When_ReplaceRange_Mutates_Then_Indexed_Walk_Is_Invalidated` has `[TestMethod]` followed by `[GitHubWorkItem]` plus five `[DataRow]` lines, and the tracker's C# test extractor scans only 6 lines after the attribute, so it stops before the method signature. The extractor is outside this plan's files (`tools/xtask/src/port_status.rs`); the inventory is generated and not hand-edited, so the missing test is recorded here for the tracker tooling owner.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- `ObservableVector` and its `VectorChanged` observer/token API are ready for plan 02-12's `UIElementCollection` (parent links and live-tree enter/leave on top of the vector).
- `DependencyObjectCollection::class_vtable()` and `ItemCollection::class_vtable()` are the activation hooks for plan 02-12.
- `cargo test -p uno-element`, `cargo clippy -p uno-element --all-targets -- -D warnings`, `cargo xtask stub-gate` and `cargo xtask port-status --check` all pass.

---
*Phase: 02-object-model-and-api-model*
*Completed: 2026-12-16*

## Self-Check: PASSED

- Files exist: `crates/uno-element/src/observable_vector.rs`, `crates/uno-element/src/dependency_object_collection.rs`, `crates/uno-element/src/item_collection.rs`, `crates/uno-element/tests/collections.rs`, both inventory JSONs, `tracking/deviations/02-11-reentrant-notification-queued.md`.
- Commits exist on this branch: `4e70851`, `bb9c1fd` (both ancestors of HEAD).
- `cargo test -p uno-element`: 24 passed; `cargo xtask port-status --check`: exit 0; `cargo xtask stub-gate`: exit 0; `cargo clippy -p uno-element --all-targets -- -D warnings`: clean.
