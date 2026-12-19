---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 33
subsystem: uno-element repeater
tags: [itemsrepeater, elementmanager, virtualizationinfo, inspectingdatasource, uniqueid-reset, layoutcontextadapter, LAYT-04]
status: complete

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-08 ItemsRepeater/Layout spine (ViewManager, RepeaterLayoutContext, ItemsSourceView, VirtualLayoutContextAdapter); 07-12 port-status --closed-phase
provides:
  - ElementManager (layout-side realised range, sentinels, data/realised index mapping, collection-change handling, window discard)
  - VirtualizationInfo per repeater child (ElementOwner state machine, pins, unique id, arrange bounds) exposed via ItemsRepeater::virtualization_info
  - ItemsRepeater ElementPrepared / ElementClearing / ElementIndexChanged with three public event-args types (registered)
  - ItemsSourceView CollectionChanged + OnItemsSourceChanged; NotifyCollectionChangedArgs; OnItemsChangedCore now carries the full args
  - InspectingDataSource over any collection object, with KeyIndexMapping (IKeyIndexMapping)
  - UniqueIdElementPool and ViewManager unique-id reset (reuse by key, clear leftovers after arrange)
  - LayoutContextAdapter (virtualizing layout over a non-virtualizing context)
  - InspectingDataSourceTests and ViewManagerTests inventories
affects: [07-31, 07-34, 07-30, 07-35, 07-39]

actuals:
  tokens: 36000
  tasks: 2
  commits: 2
plan_head_before: 5539108288ea416a731e710dccb312a7002a69cc
plan_head_after: d827c0f6791709f7258029e32024d3a7ebf7ea21

tech-stack:
  added: []
  patterns:
    - "ElementManager is a plain struct the layout owns in its state; it holds its context weakly (it usually lives in that context's LayoutState)"
    - "VirtualizationInfo lives beside each child in ViewManagerState.records (children order) instead of an attached property"
    - "Repeater element events: one reused args object per event, raised with raise_direct_event and the args object as RoutedEventArgs payload, only when a handler is attached"
    - "Collection changes during layout or during another change are queued and replayed in order when the pass/change ends"
    - "Event-args types expose class-data fields to get_value through the default_value hook"

key-files:
  created:
    - crates/uno-element/src/repeater/element_manager.rs
    - crates/uno-element/src/repeater/virtualization_info.rs
    - crates/uno-element/src/repeater/items_repeater_element_prepared_event_args.rs
    - crates/uno-element/src/repeater/items_repeater_element_clearing_event_args.rs
    - crates/uno-element/src/repeater/items_repeater_element_index_changed_event_args.rs
    - crates/uno-element/src/repeater/inspecting_data_source.rs
    - crates/uno-element/src/repeater/unique_id_element_pool.rs
    - crates/uno-element/src/repeater/layout_context_adapter.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/InspectingDataSourceTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ViewManagerTests.mux.cs.json
    - .planning/phases/07-controls-wave-1-primitives-scrolling-and-items-machinery/deferred-items.md
  modified:
    - crates/uno-element/src/repeater/view_manager.rs
    - crates/uno-element/src/repeater/items_repeater.rs
    - crates/uno-element/src/repeater/items_source_view.rs
    - crates/uno-element/src/repeater/virtualizing_layout.rs
    - crates/uno-element/src/repeater/layout.rs
    - crates/uno-element/src/repeater/layout_context.rs
    - crates/uno-element/src/repeater/non_virtualizing_layout_context.rs
    - crates/uno-element/src/repeater/mod.rs
    - crates/uno-element/tests/items_repeater.rs

key-decisions:
  - "ElementManager is layout-side (as in WinUI, owned by FlowLayoutAlgorithm/layout state), not part of ViewManager; ViewManager realises/clears through VirtualizationInfo and the layout's ElementManager recycles through the context"
  - "VirtualizingLayoutOnItemsChangedFn now takes &NotifyCollectionChangedArgs (action, start indices, item counts) instead of (CollectionChange, index)"
  - "Collection changes raised during layout or during another change are deferred and replayed in order (WinUI throws E_FAIL); the data itself has already changed, so the rest of the pass sees the new count"
  - "TryGetElement returns pinned-pool elements (WinUI IsRealized), and a pinned element swept by auto-recycle moves to the pinned pool instead of surviving in place"
  - "KeyIndexMapping is a fn-pointer table found on the source class's overrides chain or passed to InspectingDataSource::create_with_key_mapping"
  - "Focus pinning (UpdateFocusedElement/MoveFocusFromClearedIndex) stays deferred; its upstream rows need element factories and are parked on 07-34"

patterns-established:
  - "Layout test harness: a VirtualizingLayout that drives an ElementManager window (tests/items_repeater.rs WindowState) for 07-31 to mirror"

requirements-completed: [LAYT-04]

coverage:
  - id: D1
    description: "Inserting an item before the realised window shifts every realised element's index with ElementIndexChanged(old,new), keeps their data, and the next pass realises the new index-10 item and clears the element pushed out of the window"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#insert_before_realized_window_shifts_indices_and_raises_element_index_changed"
        status: pass
    human_judgment: false
  - id: D2
    description: "Removing an item inside the window raises ElementClearing (index still readable) through ElementManager recycle and shifts later indices"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#remove_inside_window_clears_the_element_and_shifts_later_indices"
        status: pass
    human_judgment: false
  - id: D3
    description: "VirtualizationInfo tracks owner, index, pin count, keep-alive/auto-recycle flags and arrange bounds; ownership state machine unit test"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#virtualization_info_tracks_owner_index_and_arrange_bounds"
        status: pass
      - kind: unit
        ref: "crates/uno-element/src/repeater/virtualization_info.rs#ownership_state_machine_tracks_index_pins_and_bounds"
        status: pass
    human_judgment: false
  - id: D4
    description: "A collection change raised from an ElementPrepared handler during measure is deferred until the pass ends, then applied with correct indices (T-07-40)"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#collection_change_during_measure_is_deferred_until_the_pass_ends"
        status: pass
    human_judgment: false
  - id: D5
    description: "InspectingDataSource rows: creation over collections, CollectionChanged translation (Add/Remove/Replace/Reset), IKeyIndexMapping, IndexOf incl. null"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#can_create_from_ibindable_iterable"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#can_create_from_incc_ibindable_vector"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#can_create_from_iobservable_vector"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#verify_unique_id_mapping_interface"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#verify_index_of_behavior"
        status: pass
    human_judgment: false
  - id: D6
    description: "Unique-id reset: back-to-back resets clear once; elements are reused by key (only the new item is prepared, moved items raise ElementIndexChanged), the dropped item is cleared after arrange and the pool ends empty (T-07-41)"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#verify_calling_reset_multiple_times_on_unique_id_items_source"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#unique_id_reset_reuses_elements_by_key_and_empties_the_pool"
        status: pass
      - kind: unit
        ref: "crates/uno-element/src/repeater/unique_id_element_pool.rs#pool_reuses_by_key_refuses_duplicates_and_drains_in_key_order"
        status: pass
    human_judgment: false
  - id: D7
    description: "LayoutContextAdapter: a VirtualizingLayout measured against a NonVirtualizingLayoutContext sees the children as items, infinite windows, and forwards LayoutState"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#virtualizing_layout_runs_against_a_non_virtualizing_context"
        status: pass
    human_judgment: false
  - id: D8
    description: "Eleven public repeater types activate by name; repeater::vtables() sorted and disjoint"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#public_repeater_types_activate_by_name"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/activation.rs#family_vtable_slices_are_sorted_and_disjoint"
        status: pass
    human_judgment: false
  - id: D9
    description: "port-status --check --closed-phase 07-33 reports no violation in the 07-33 inventories (two pre-existing unrelated Given_ItemsControl rows still fail the check repo-wide)"
    requirement: "LAYT-04"
    verification:
      - kind: integration
        ref: "cargo xtask port-status --check --closed-phase 07-33"
        status: fail
    human_judgment: true

duration: ~80 min
completed: 2026-12-19
---

# Phase 07 Plan 33: ElementManager, element events and change-aware data source Summary

**Realised elements now keep the right data and indices when the app collection changes: ElementManager, per-element VirtualizationInfo, the three ItemsRepeater element events, InspectingDataSource with unique-id reset reuse, and LayoutContextAdapter, all ported from WinUI at 14364e6c.**

## Performance

- **Duration:** ~80 min
- **Completed:** 2026-12-19T08:21Z
- **Tasks:** 2
- **Files:** 21 (11 created, 9 modified, plus deferred-items.md)

## Accomplishments

- `ElementManager` (ElementManager.cpp) as the layout-side realised-range helper: sentinels, `GetAt`/`EnsureElementRealized`, data↔realised index mapping, `DataSourceChanged` for Add/Remove/Replace/Move/Reset, window discard and `IsWindowConnected`. Ready for 07-31's flow layouts.
- `VirtualizationInfo` with the full `ElementOwner` state machine. `ViewManager` was rewritten around it, with corrected upstream line citations: the first/last realised index cache, the pinned pool, `UpdatePin` across ancestor repeaters, and the `OnItemsSourceChanged` index updates that raise `ElementIndexChanged`.
- `ElementPrepared` / `ElementClearing` / `ElementIndexChanged` are raised at WinUI's points. Each uses one reused args object, and each event-args type lives in its own upstream-mapped file and is registered in `repeater::vtables()` (now 11 entries).
- `ItemsSourceView` gained `CollectionChanged` and the protected `OnItemsSourceChanged`. `InspectingDataSource` wraps any collection object, translates `VectorChanged` exactly as `OnVectorChanged` does, and supports `IKeyIndexMapping`. A raw collection set as `ItemsSource` is wrapped automatically.
- `UniqueIdElementPool` plus the reset path in `ViewManager` (`ClearElementToUniqueIdResetPool`, `GetElementFromUniqueIdResetPool`, `OnOwnerArranged`, `OnLayoutChanging`).
- `LayoutContextAdapter`, cached on the non-virtualizing context. `Layout` now dispatches a virtualizing layout through it.
- Inventories: InspectingDataSourceTests (6 ported, 2 → 07-34, 2 n/a) and ViewManagerTests (13 → 07-34, 3 → 07-30).

## Task Commits

1. **Task 1: ElementManager, VirtualizationInfo and element events (tracer)** - `5df2d11` (feat)
2. **Task 2: InspectingDataSource rows, unique-id pool, context adapter, registration** - `d827c0f` (feat)

Tracer gate: auto mode is active (`workflow.auto_advance: true`). After Task 1, the `<verify>` command was re-run before expanding and passed: `items_repeater` 13/13, `stub-gate` 0, `core-purity` 0.

## Files Created/Modified

- `crates/uno-element/src/repeater/element_manager.rs`: ElementManager, ScrollOrientation
- `crates/uno-element/src/repeater/virtualization_info.rs`: VirtualizationInfo, ElementOwner, INVALID_RECT
- `crates/uno-element/src/repeater/items_repeater_element_{prepared,clearing,index_changed}_event_args.rs`: the three public args types
- `crates/uno-element/src/repeater/inspecting_data_source.rs`: InspectingDataSource, KeyIndexMapping
- `crates/uno-element/src/repeater/unique_id_element_pool.rs`: UniqueIdElementPool
- `crates/uno-element/src/repeater/layout_context_adapter.rs`: internal LayoutContextAdapter
- `crates/uno-element/src/repeater/view_manager.rs`: rewritten over VirtualizationInfo, with the reset pool
- `crates/uno-element/src/repeater/items_repeater.rs`: events, CollectionChanged subscription, deferred changes, ClearElementImpl collection-change flag, arrange bookkeeping
- `crates/uno-element/src/repeater/items_source_view.rs`: NotifyCollectionChangedAction/Args, CollectionChanged, OnItemsSourceChanged
- `crates/uno-element/src/repeater/virtualizing_layout.rs`: OnItemsChangedCore carries NotifyCollectionChangedArgs
- `crates/uno-element/src/repeater/layout.rs`, `layout_context.rs`, `non_virtualizing_layout_context.rs`: adapter dispatch and cache
- `crates/uno-element/src/repeater/mod.rs`: modules, re-exports, 11-entry vtables
- `crates/uno-element/tests/items_repeater.rs`: 12 new tests (21 total)

## Decisions Made

See `key-decisions` in the frontmatter. The most consequential:

- `ElementManager` belongs to the layout, as in WinUI. The plan's key_link ("ViewManager realise/clear through ElementManager") reads as the runtime flow: the layout's ElementManager calls `GetOrCreateElementAt`/`RecycleElement`, which reach ViewManager, which keeps the VirtualizationInfo. They are not a direct ViewManager→ElementManager call.
- The `OnItemsChangedCore` override signature changed. 07-31 and any app layout must take `&NotifyCollectionChangedArgs`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] InspectingDataSource moved into Task 1**
- **Found during:** Task 1
- **Issue:** The tracer inserts into an observable collection, so collection changes must reach the repeater. That needs `InspectingDataSource` and `ItemsSourceView.CollectionChanged`, which the plan put in Task 2.
- **Fix:** Ported InspectingDataSource and the CollectionChanged surface in Task 1. Task 2 added the `Tests:` rows and their tests.
- **Commit:** `5df2d11`

**2. [Rule 1 - Port fidelity] Pinned-pool elements are realised**
- **Found during:** Task 1
- **Issue:** 07-08's `try_get_element` skipped pinned-pool elements, and its auto-recycle sweep skipped pinned elements. WinUI's `GetElementFromIndexImpl` returns any `IsRealized` element (layout or pinned pool), and the sweep sends a pinned element to the pinned pool.
- **Fix:** Followed WinUI. `pinned_element_survives_auto_recycle_until_unpinned` now asserts the owner through `virtualization_info` rather than `try_get_element(4).is_none()`.
- **Commit:** `5df2d11`

**3. [Rule 1 - Port fidelity] Collection changes during layout are deferred, not thrown**
- **Issue:** WinUI throws `E_FAIL` when the source changes during layout or during another change. The core has no exception channel.
- **Fix:** The repeater queues the change and replays it in order when the pass or change ends, then invalidates measure. The data itself changes immediately, so the rest of the pass sees the new count; WinUI forbids this case entirely. The test mutates from the last prepared element to check the bookkeeping deferral.
- **Commit:** `5df2d11`

**4. [Rule 1 - Port fidelity] WinUI throws become inert results**
- `AddPin`/`RemovePin` misuse, a duplicate unique id, a malformed Replace, a non-zero `LayoutOrigin` on the adapter and an unsupported `ItemsSource` are ignored or return `None` instead of throwing. Each case is documented in its file header.

**5. [Rule 3 - Blocking] Test names follow the port-status `snake_case`**
- `CanCreateFromIBindableIterable` maps to `can_create_from_ibindable_iterable`, not `..._i_bindable_...`. The row tests were renamed, and their assertions moved into the test bodies (the tool flags tests that only assert inside a helper).

**6. [Rule 3 - Blocking] Inventories written in capture format**
- `port-status --capture` still fails repo-wide on pre-existing bad citations (see 07-08). Both inventories were written in capture's exact format: blob from `git rev-parse`, names extracted with capture's rules, sorted.

---

**Total deviations:** 6 auto-fixed. **Impact:** no scope creep; deferred pieces are listed below with owners.

## Deferred Issues

- `cargo xtask port-status --check --closed-phase 07-33` **exits 1**. The only violations are two pre-existing rows in `Given_ItemsControl.cs.json` (`awaiting:07-07` on a completed plan). That file was not touched by this plan, and both rows were present at base `5539108`. They are logged in `deferred-items.md`. All 07-33 inventory rows pass, and every workspace test the check ran passed.
- Still in ViewManager.cpp but not ported: focus pinning (`UpdateFocusedElement`, `MoveFocusFromClearedIndex`, `FindFocusCandidate`), the made-anchor path (viewport manager, 07-31), `ClearElementToAnimator` (07-39), phasing (07-30) and template recycling / DataContext clearing (07-34). The upstream focus rows are parked on 07-34. Whoever unparks them must port focus pinning into `view_manager.rs`.

## Known Stubs

None. No `todo!`, `unimplemented!`, TODO/FIXME or skipped tests; stub-gate exits 0.

## Threat Flags

None beyond the register. T-07-40: no class-data borrow is held across events, `OnItemsChangedCore` or child mutations; loops walk record snapshots; re-entrant changes are deferred (`collection_change_during_measure_is_deferred_until_the_pass_ends`). T-07-41: the reset pool is drained in `OnOwnerArranged` (`unique_id_reset_reuses_elements_by_key_and_empties_the_pool`). T-07-SC: no package installed.

## Verification

- `cargo test -p uno-element --test items_repeater`: 21 passed
- `cargo test -p uno-element` (all targets): every suite passed. The native Skia cache was copied into the worktree's gitignored `.cache/`.
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean
- `cargo xtask stub-gate`: 0. `cargo xtask core-purity`: 0.
- `cargo xtask port-status --check --closed-phase 07-33`: exit 1 on the 2 pre-existing violations only (see Deferred Issues)

## Self-Check: PASSED

- Files exist: element_manager.rs, virtualization_info.rs, the three event-args files, inspecting_data_source.rs, unique_id_element_pool.rs, layout_context_adapter.rs, both inventories
- Commits 5df2d11, d827c0f are ancestors of HEAD
