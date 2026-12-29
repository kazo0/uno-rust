---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 07
subsystem: uno-element items machinery / virtualization
tags: [items-control, item-container-generator, virtualizing-panel, IGeneratorHost, LAYT-03]
status: complete
requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-10 family vtable registries and API-model types (ItemContainerGenerator, VirtualizingPanel); 07-12 test queue ownership
provides:
  - ItemsControl IGeneratorHost surface (View/CollectionView, GetContainerForItem with recycled container, Prepare/ClearContainerForItem, IsHostForItemContainer, GetGroupStyle, SetIsGrouping, GetItemsOwner) and lazy ItemContainerGenerator
  - ItemContainerGenerator (StartAt/GenerateNext/Stop/PrepareItemContainer/Remove/Recycle/RemoveAll/Refresh, GeneratorPositionFromIndex/IndexFromGeneratorPosition, container/item/index maps, ItemsChanged event with WinUI args, re-entrant change queue)
  - VirtualizingPanel base (item_container_generator, internal child helpers, OnItemsChanged/OnClearChildren/BringIndexIntoView overridables) and generator-driven ItemsControl items host routing
  - tests/item_container_generator.rs (16 tests, tracer + map/collection/recycle/re-entrancy/VirtualizingPanel)
affects: [07-26, 07-27, 07-28, 07-29, 07-40]

estimate:
  tokens: 130000
  raw_tokens: 130000
  tasks: 3
  confidence: low

actuals:
  tokens: 29288
  tasks: 3
  commits: 3
plan_head_before: dafbc3e511523767f4ad7b8007906838a7addd27
plan_head_after: 764a48cde14fbbc51bb9c92ba1cd185d9a398af4

tech-stack:
  added: []
  patterns:
    - "Generator item map as a realized/unrealized slot vector preserving WinUI GeneratorPosition semantics"
    - "Generator re-entrancy: nesting depth + queued collection changes; map taken out of class data before host callouts and ItemsChanged raises"
    - "ItemsControl IsItemsHostVirtualizing: a VirtualizingPanel items host switches off the eager Phase 4 container sync and routes changes through the generator"

key-files:
  created:
    - crates/uno-element/src/virtualization/item_container_generator.rs
    - crates/uno-element/src/virtualization/virtualizing_panel.rs
    - crates/uno-element/tests/item_container_generator.rs
  modified:
    - crates/uno-element/src/items_control.rs
    - crates/uno-element/src/virtualization/mod.rs
    - crates/uno-element/src/lib.rs

key-decisions:
  - "GenerateNext links the container (DataContext) but does not prepare it; PrepareItemContainer runs PrepareContainerForItemOverride, matching WinUI (panels call it after adding the container)"
  - "GeneratorPosition mapping follows WinUI's GetBlockAndPosition/IndexFromGeneratorPosition: realized item -> (realized containers before it, 0); unrealized item -> (realized before its run - 1, offset in run + 1); index -1 is the boundary"
  - "Re-entrancy uses a nesting depth: collection changes raised during any generator operation queue and drain when the outermost operation ends; GenerateNext/RemoveAll remain callable from ItemsChanged handlers"
  - "ItemsControl creates its generator when a VirtualizingPanel items host is loaded; the Phase 4 eager path is untouched for non-virtualizing panels"
  - "get_group_style uses the GroupStyle list; the GroupStyleSelector path is deferred until GroupStyleSelector is ported"

requirements-completed: [LAYT-03]

coverage:
  - id: D1
    description: "ItemsControl IGeneratorHost surface and lazily created ItemContainerGenerator; StartAt/GenerateNext returns a prepared ContentPresenter for item 0"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/item_container_generator.rs#tracer_generator_realizes_first_item_through_generator_host"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test panels_presenters"
        status: pass
    human_judgment: false
  - id: D2
    description: "ItemContainerGenerator removal, recycling, GeneratorPosition/index/item/container maps, ItemsChanged args and queued re-entrant collection changes"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "cargo test -p uno-element --test item_container_generator"
        status: pass
      - kind: integration
        ref: "cargo clippy -p uno-element --all-targets -- -D warnings"
        status: pass
    human_judgment: false
  - id: D3
    description: "VirtualizingPanel base and generator-driven ItemsControl items host; Phase 4 eager path unchanged for non-virtualizing panels"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/item_container_generator.rs#virtualizing_panel_realises_first_n_items_through_generator"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/item_container_generator.rs#non_virtualizing_items_control_keeps_eager_phase4_sync"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test data_templates"
        status: pass
    human_judgment: false

duration: 7 min
completed: 2026-12-19
---

# Phase 07 Plan 07: IGeneratorHost, ItemContainerGenerator and VirtualizingPanel Summary

**WinUI's ItemsControl `IGeneratorHost` surface, a full `ItemContainerGenerator` (generation, recycling, GeneratorPosition maps, `ItemsChanged`, re-entrancy queue) and the `VirtualizingPanel` base, with a test-defined panel realizing only its visible window through the generator.**

## Performance

- **Duration:** 7 min
- **Started:** 2026-12-19T07:03:25Z
- **Completed:** 2026-12-19T07:10:07Z
- **Tasks:** 3
- **Files modified:** 6

## Accomplishments
- `ItemsControl` implements `IGeneratorHost` (`View`, `CollectionView`, `GetContainerForItem` with recycled container, `PrepareItemContainer`, `ClearContainerForItem`, `IsHostForItemContainer`, `GetGroupStyle`, `SetIsGrouping`, `GetItemsOwner`), the five model `On*Changed` overridables and `ItemsControl::item_container_generator`; container mapping methods delegate to the generator when present.
- `virtualization/item_container_generator.rs` ports `ItemContainerGenerator_Partial.cpp`: `GeneratorPosition`/`GeneratorDirection`/`ItemsChangedEventArgs`, `StartAt`/`GenerateNext`/`Stop`/`PrepareItemContainer`, `Remove`/`Recycle`/`RemoveAll`/`Refresh`, `GeneratorPositionFromIndex`/`IndexFromGeneratorPosition`, `ContainerFromIndex`/`ContainerFromItem`/`ItemFromContainer`/`IndexFromContainer`, collection-change handling with `ItemsChanged`, and the queued re-entrant change path (T-07-10).
- `virtualization/virtualizing_panel.rs` ports `VirtualizingPanel_Partial.cpp`: `ItemContainerGenerator` (hooks `ItemsChanged`, calls `RemoveAll`), `AddInternalChild`/`InsertInternalChild`/`RemoveInternalChildRange`, and the `OnItemsChanged`/`OnClearChildren`/`BringIndexIntoView` overridables. Both vtables are registered in `virtualization::vtables()` sorted by `TypeIndex` (320, 473).
- `ItemsControl` detects a `VirtualizingPanel` items host (`IsItemsHostVirtualizing`), creates the generator, and stops the eager Phase 4 container sync; the non-virtualizing path is unchanged.
- 16 tests in `tests/item_container_generator.rs`: tracer, GeneratorPosition documented cases, forward/backward generation, maps across insert/remove before/inside/after realized blocks, remove/recycle/remove_all, ItemsChanged args for insert/remove/replace/reset, re-entrant append from `PrepareContainerForItemOverride`, and VirtualizingPanel realization/change routing/Phase 4 preservation.

## Task Commits

Each task was committed atomically:

1. **Task 1 (tracer): IGeneratorHost and ItemContainerGenerator generation** - `0c1dbe4` (feat)
2. **Task 2: ItemContainerGenerator removal, recycling and change tracking** - `eb8cf27` (feat)
3. **Task 3: VirtualizingPanel base and generator-driven items host** - `764a48c` (feat)

**Plan metadata:** (this SUMMARY commit)

## Verification
- `cargo test -p uno-element --test item_container_generator --test panels_presenters --test collections --test data_templates`: 16 + 19 + 39 + 53 passed, 0 failed
- `cargo test -p uno-element`: all 63 test binaries passed
- `cargo test -p uno-element --test activation`: 8 passed (family vtable slices sorted/disjoint)
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0
- Tracer gate: after Task 1, `<verify>` was re-run before Task 2 and passed (auto mode).

## Deviations from Plan

**1. [Rule 1 - WinUI fidelity] `GenerateNext` does not call `PrepareItemContainer`.** The plan's tracer wording says `GenerateNext` returns a container "prepared for item 0". In WinUI `Generator::GenerateNext` only asks the host for the container and calls `LinkContainerToItem`; the panel calls `PrepareItemContainer` after adding the container to its children (`ItemContainerGenerator_Partial.cpp:276-297`, `:1347-1513`). The port follows WinUI; the tracer test calls `prepare_item_container` explicitly before asserting `Content`.

**2. [Rule 2 - Correctness] Re-entrancy uses a nesting depth, not a single busy flag.** A panel's `OnItemsChanged` handler legitimately calls `GenerateNext`/`RemoveAll` while the generator is raising `ItemsChanged`, so those calls are allowed during a raise; only collection changes raised during any generator operation are queued and drained when the outermost operation ends. The map is still taken out of class data before host callouts and raises (ADR 0003, T-07-10).

**3. [Rule 1 - Porting shape] Slot vector instead of WinUI's linked block list.** WinUI stores the item map as a linked list of realized/unrealized blocks (`ItemContainerGenerator_Partial.h:520-780`); the port keeps one slot per item while preserving the public `GeneratorPosition` semantics (`GetBlockAndPosition`, `IndexFromGeneratorPositionImpl`). Documented in the module header and covered by `generator_position_maps_realized_and_unrealized_items`.

**4. `items_presenter.rs` needed no change.** The plan listed it in `files_modified`; the presenter already lays out the panel from `ItemsPanel` and passes its children through, so generator-driven panels work without a presenter edit. `lib.rs` gained the module re-exports.

## Known Limitations
- `ItemsControl::get_group_style` uses the `GroupStyle` list only; the `GroupStyleSelector` path is deferred until `GroupStyleSelector` is ported (it is a model type only today).
- The two `tracking/upstream-tests` rows assigned to 07-07 (`Given_ItemsControl.Check_Creation_Count_ItemsSource_Before_Load` / `_After_Load`) remain `awaiting:07-07`: they load `TestsResources.xaml` templates and assert `DataContextChanged`-based `BindCount`, and the runtime does not raise `DataContextChanged` yet. They were left untouched (`files_modified` did not include tracking).

## Issues Encountered
None.

## Next Phase Readiness
- `ItemsStackPanel` (07-26), `ItemsWrapGrid` (07-28), `VirtualizingStackPanel` (07-29) and `ModernCollectionBasePanel` can drive container realization through `ItemsControl::item_container_generator`, `ItemContainerGenerator::{start_at, generate_next, prepare_item_container, remove, recycle, remove_all}` and `VirtualizingPanel::{item_container_generator, add_internal_child, insert_internal_child, remove_internal_child_range}`.
- `VirtualizingPanel` subclasses borrow `TypeIndex(TYPE_VIRTUALIZINGPANEL)` with a vtable chained to `VirtualizingPanel::class_vtable()` and are created via `VirtualizingPanel::create_derived`.

## Self-Check: PASSED

- Files exist: crates/uno-element/src/virtualization/item_container_generator.rs, crates/uno-element/src/virtualization/virtualizing_panel.rs, crates/uno-element/tests/item_container_generator.rs
- Commits 0c1dbe4, eb8cf27, b6d153e are ancestors of HEAD
