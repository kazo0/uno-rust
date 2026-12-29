---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 26
subsystem: uno-element items machinery / virtualization
tags: [items-stack-panel, modern-collection-base-panel, stacking-layout-strategy, virtualization, LAYT-03]
status: complete
requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-07 IGeneratorHost on ItemsControl; 07-14/07-18 EffectiveViewportChanged through ScrollViewer; 07-10 virtualization vtable registry
provides:
  - ModernCollectionBasePanel core (measure/arrange, RunVirtualization, Generate, special item, garbage section)
  - MCBP window management (visible window from EffectiveViewportChanged, CacheLength buffer, disconnected-view anchoring, extent estimate, orientation change, BuildTree via DispatcherQueue)
  - ContainerManager (valid block, visual sections, pinned elements) and IICG2 generation/recycling through IGeneratorHost
  - LayoutStrategyBase, StackingLayoutStrategyImpl (container paths), StackingLayoutStrategy adapter and the LayoutStrategy trait
  - ItemsStackPanel with stored Orientation, CacheLength, ItemsUpdatingScrollMode, index, group and sticky properties, registered in virtualization::vtables()
  - ItemsControl registers an MCBP items host and maps ContainerFromIndex to it; UIElementCollection::move_internal
affects: [07-27, 07-28, 07-32, 07-41, 08-04]

estimate:
  tokens: 110000
  raw_tokens: 110000
  tasks: 2
  confidence: low

actuals:
  tokens: 44179
  tasks: 2
  commits: 2
plan_head_before: 0ffb5a6398d56588e63e96e14e4b09c525a6735c
plan_head_after: 7e56d634d38ffd497c4af5dbc79c3fce8519e542

tech-stack:
  added: []
  patterns:
    - "C++ pointers-to-member for the virtualizing axis become free accessors returning &mut f32 (rect_point_v and friends)"
    - "MCBP state in PanelData::extra; every callout (host, measure, arrange, children mutation) runs outside the state borrow (ADR 0003)"
    - "VirtualizationInformation lives in the panel's map keyed by element address, not on UIElement"
    - "Scroll state from EffectiveViewportChanged replaces ScrollViewer ViewChanging/ViewChanged subscriptions"

key-files:
  created:
    - crates/uno-element/src/virtualization/modern_collection_base_panel.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_window_management.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_container_mapper.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_iicg2.rs
    - crates/uno-element/src/virtualization/layout_strategy_base.rs
    - crates/uno-element/src/virtualization/stacking_layout_strategy_impl.rs
    - crates/uno-element/src/virtualization/stacking_layout_strategy.rs
    - crates/uno-element/src/virtualization/items_stack_panel.rs
    - crates/uno-element/tests/virtualizing_panels.rs
    - tracking/deviations/07-26-mcbp-listview-only-files.md
  modified:
    - crates/uno-element/src/virtualization/mod.rs
    - crates/uno-element/src/items_control.rs
    - crates/uno-element/src/ui_element_collection.rs
    - crates/uno-element/src/observable_vector.rs
    - crates/uno-element/src/lib.rs

key-decisions:
  - "The visible window comes from EffectiveViewportChanged (the plan's key link): the effective viewport equals CalculateVisibleWindowFromScrollData's window, including the ItemsPresenter origin; zoom is 1"
  - "WinUI's ModernCollectionBasePanel is internal, so ItemsStackPanel (base Panel in the model) carries the core state; ItemsControl detects it via is_modern_collection_base_panel and registers itself as items host (RegisterItemsHostImpl)"
  - "IICG2 generation lives in its own file (modern_collection_base_panel_iicg2.rs), one upstream file per Rust file"
  - "Non-grouped iteration replaces CollectionIterator (07-41) inside Generate; the strategy API is container-only until grouping (08-04)"
  - "BuildTreeService is a DispatcherQueue work item (the ItemsRepeater precedent); CanIncreaseCacheLength's manipulation/budget/frame-priority checks have no source here and pass"
  - "UIElementCollection::move_internal reorders children without leave/enter or VectorChanged, matching CDOCollection::MoveInternal, so recycled containers stay in the tree"

requirements-completed: [LAYT-03]

coverage:
  - id: D1
    description: "1,000 items in an ItemsStackPanel inside a 300 px ScrollViewer with CacheLength 0 realize only the visible containers (11 = visible + the edge item) through the IGeneratorHost; container 0 shows item 0; extent 30,000"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_panels.rs#tracer_items_stack_panel_realises_only_visible_containers"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_panels.rs#container_touching_the_window_edge_is_realized_but_not_visible"
        status: pass
    human_judgment: false
  - id: D2
    description: "ItemsStackPanel property behaviour: defaults, Orientation switch relayout, CacheLength buffer formula (CacheLength * viewport / 2 per side), negative CacheLength rejected, group properties stored"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_panels.rs (items_stack_panel_defaults, orientation_switch_relays_out_the_containers, cache_length_grows_the_realised_range_by_the_winui_buffer_formula, group_properties_store_and_read_back)"
        status: pass
    human_judgment: false
  - id: D3
    description: "ListViewBase-only MCBP files (Interaction, StickyHeaders, ICTCP, ContainerContentChangingIterator) recorded as landing with 08-04"
    requirement: "LAYT-03"
    verification:
      - kind: other
        ref: "tracking/deviations/07-26-mcbp-listview-only-files.md"
        status: pass
    human_judgment: false

duration: 26 min
completed: 2026-12-19
---

# Phase 07 Plan 26: ItemsStackPanel on the ModernCollectionBasePanel core Summary

**ItemsStackPanel virtualizes on a port of WinUI's ModernCollectionBasePanel (measure/arrange, window management, container manager, IICG2 generation) with the moco stacking strategy: 1,000 items in a 300 px ScrollViewer realize 11 containers through the ItemsControl's generator host.**

## Performance

- **Duration:** 26 min
- **Started:** 2026-12-19T12:34:10Z
- **Completed:** 2026-12-19T13:00:32Z
- **Tasks:** 2
- **Files modified:** 15

## Accomplishments

- `modern_collection_base_panel.rs`: `MeasureOverride`/`RunVirtualization` (attach, prune pins, special item, window and anchors, generate, garbage measure), `Generate`/`RemoveMeasureLeftOvers`/`GetGenerationAnchorInformation` (non-grouped), `ArrangeOverride`/`ArrangeElements` publishing First/Last Cache/Visible indices, `CacheLength` base, garbage-section helpers, and the `LayoutStrategy` trait (WinUI `ILayoutStrategy`).
- `modern_collection_base_panel_window_management.rs`: `WindowState`, `SetRealizationWindowFromVisibleWindow` (40 px inflation up to `CacheLength * visible / 2` per side, clamped at 0 and at the extent once the last item is realized), `AttachPanelComponents`/`PrimeVisibleWindow` and the `EffectiveViewportChanged` handler (`OnScrollViewChanged`'s body), `DetectAndHandleDisconnectedView`/`GenerateAnchorsForWindow`, `IsLastElementRealized`, `EstimatePanelExtent`, `ProcessOrientationChange`/`DetermineWindowAndAnchors`, `RecycleAllContainersAndHeaders`, `BuildTreeImpl` on the DispatcherQueue.
- `modern_collection_base_panel_container_mapper.rs`: the valid block with sentinels, `[headers][containers][garbage]` children sections, `PlaceInValidElements`, `RemoveFromValidElements`, `RemoveAllValidElements`, `Add/RemoveFromVisualChildren`, pinned-element registry, `ContainerFromIndex`.
- `modern_collection_base_panel_iicg2.rs`: `GenerateContainerAtIndex` (pinned, own container, recycle queue, `IGeneratorHost::GetContainerForItem`), `PrepareContainerViaItemsHost`, `RecycleContainer`/`RecycleLinkedContainer`/`RecycleAllContainers`, link/unlink.
- `layout_strategy_base.rs`, `stacking_layout_strategy_impl.rs`, `stacking_layout_strategy.rs`: the moco base and stacking strategy container paths (measure size, bounds, arrange bounds, fill decision, index/location/extent estimation, size averaging) and the dxaml adapter.
- `items_stack_panel.rs`: `ItemsStackPanel` (TypeIndex 323) registered in `virtualization::vtables()`, `OnPropertyChanged2` for every property, `CacheLength` default 4 and validation, index defaults -1.
- `items_control.rs`: a ModernCollectionBasePanel host turns off the eager Phase 4 sync, registers the control as items host, and answers `ContainerFromIndex`.

## Task Commits

1. **Task 1 (tracer): ItemsStackPanel realisation on the ModernCollectionBasePanel core** - `8b35b78` (feat). Tracer gate: `<verify>` (virtualizing_panels, item_container_generator, stub-gate, core-purity) re-run after the commit and passed before Task 2.
2. **Task 2: Deviation for the ListViewBase-only MCBP files and property tests** - `7e56d63` (docs)

## Verification

- `cargo test -p uno-element --test virtualizing_panels`: 6 passed
- `cargo test -p uno-element --test item_container_generator`: 16 passed
- `cargo test -p uno-element`: all 80 test binaries pass (needs `.cache/` copied into the worktree for libSkiaSharp; before the copy, one unrelated `text_block` unit test failed on the missing DLL)
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0
- Acceptance greps: `ModernCollectionBasePanel_Partial.cpp` in modern_collection_base_panel.rs, `StackingLayoutStrategyImpl.cpp` in stacking_layout_strategy_impl.rs, `cache_length|items_updating_scroll_mode` in items_stack_panel.rs (8)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] ItemsControl integration (items_control.rs, not in files_modified)**
- **Issue:** ItemsStackPanel derives from Panel in the model, so ItemsControl ran its eager Phase 4 container sync into it and never handed it the generator host.
- **Fix:** `load_panel` treats a ModernCollectionBasePanel as a virtualizing host and calls `register_items_host` (WinUI `RegisterItemsHostImpl`); `ContainerFromIndex` asks the panel (`IItemContainerMapping`).
- **Commit:** 8b35b78

**2. [Rule 3 - Blocking] `UIElementCollection::move_internal` / `ObservableVector::move_internal`**
- **Issue:** MCBP moves recycled containers into the garbage section and back with `CDOCollection::MoveInternal`, which keeps them in the tree; remove+insert would unload and reload them.
- **Fix:** a crate-internal move that raises nothing and invalidates the owner's arrange.
- **Commit:** 8b35b78

**3. [Rule 3 - Porting shape] IICG2 in its own file**
- `GenerateContainerAtIndex`, `PrepareContainerViaItemsHost` and recycling come from `ModernCollectionBasePanel_IICG2_Partial.cpp`, so they live in `modern_collection_base_panel_iicg2.rs` (one upstream file per Rust file) rather than in the container mapper.

**4. Plan description of two upstream files corrected in the deviation record**
- The plan called `_Interaction_Partial` "drag reorder" and `_ICTCP` "ContainerContentChanging". The files are ListViewBase keyboard navigation and `IChildTransitionContextProvider` transition contexts; the deviation file records what they are, with call-site line numbers. All four are still ListView-driven and still land with 08-04.

**5. `items_stack_panel.rs` needed no Task 2 change**
- Its property handling (`cache_length`, `items_updating_scroll_mode`, group properties) was complete in Task 1; Task 2 added the tests and the deviation.

## Known Limitations (ported later, recorded in each file header)

- Scroll-driven window movement, `CorrectForEstimationErrors`, `CoerceWindowToExtent`, the coerced-window hand-back to the ScrollViewer, `CollectionIterator`, items lookup and snap points: 07-41.
- Recycling candidates (`EnsureRecycleContainerCandidate`), viewport tracking (`BeginTracking*`, so Orientation change does not keep the first visible item in place), focus pinning, `CanRecycleContainer`, and collection-change handling (`ItemsUpdatingScrollMode` behaviour): 07-27. Until then, shrinking `CacheLength` does not drop already realized containers (WinUI drops them through `EnsureRecycleContainerCandidate`).
- Grouping, sticky headers, ContainerContentChanging, ChoosingItemContainer: 08-04.
- `ScrollingDirection` (panning direction) and `VisibleIndicesUpdated` need the layout tick: not updated yet.

## Issues Encountered

None beyond the deviations above.

## Next Phase Readiness

- 07-27 can add recycling, tracking and collection changes on `modern_collection_base_panel*.rs`; 07-28 can add a wrapping strategy behind the `LayoutStrategy` trait; 07-41 can add the scroll-driven window commands and `CollectionIterator`.

## Self-Check: PASSED

- Files exist: all 10 created files listed above
- Commits 8b35b78 and 7e56d63 are ancestors of HEAD
