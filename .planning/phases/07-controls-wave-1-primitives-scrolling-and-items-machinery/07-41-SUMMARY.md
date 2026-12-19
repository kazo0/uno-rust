---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 41
subsystem: uno-element items machinery / virtualization
tags: [items-stack-panel, modern-collection-base-panel, virtualization, scrolling, LAYT-03]
status: complete
requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-26 ItemsStackPanel on the MCBP core (initial realization window, IICG2, container manager); 07-18 effective viewport through ScrollViewer
provides:
  - Scroll-driven realization window movement (EnsureRecycleContainerCandidate in Generate, unlink + reuse through the recycle queue)
  - CorrectForEstimationErrors (non-grouped) with WindowState::ApplyAdjustment, the KeepVisibleWindow no-op command, and the coerced-window hand-back to the ScrollViewer (SetScrollViewerOffsetsTo)
  - CanIncreaseCacheLength's high-priority-frame check as "measure requested by a scroll"
  - modern_collection_base_panel_items_lookup.rs (GetLastItemIndexInViewport, GetItemsPerPage, IndexFromContainer)
  - modern_collection_base_panel_collection_iterator.rs (non-grouped CollectionIterator driving Generate/RunGenerate)
  - ItemsControl::index_from_container routed to an MCBP host
affects: [07-27, 07-28, 08-04]

estimate:
  tokens: 95000
  raw_tokens: 95000
  tasks: 2
  confidence: low

actuals:
  tokens: 15300
  tasks: 2
  commits: 2
plan_head_before: d89dd218c208c1f98616a4b753494569ed02916f
plan_head_after: 7756ce8c160dd132793b8a0b0df66089b657fc12

tech-stack:
  added: []
  patterns:
    - "SetScrollViewerOffsetsTo moves the nearest ScrollViewer by (target - scroll-state window) in the virtualizing direction: the effective viewport already includes m_originFromItemsPresenter"
    - "WinUI's high-priority-frame cache gate is a WindowState flag set when EffectiveViewportChanged invalidates measure and cleared when measure completes"

key-files:
  created:
    - crates/uno-element/src/virtualization/modern_collection_base_panel_items_lookup.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_collection_iterator.rs
  modified:
    - crates/uno-element/src/virtualization/modern_collection_base_panel.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_window_management.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_container_mapper.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_iicg2.rs
    - crates/uno-element/src/virtualization/mod.rs
    - crates/uno-element/src/virtualization/stacking_layout_strategy.rs
    - crates/uno-element/src/virtualization/stacking_layout_strategy_impl.rs
    - crates/uno-element/src/items_control.rs
    - crates/uno-element/tests/virtualizing_panels.rs

key-decisions:
  - "Window movement needed EnsureRecycleContainerCandidate (ModernCollectionBasePanel_Partial.cpp), which 07-26 had deferred to 07-27: without it Generate never drops leading containers. Ported here without grouping, recycling context, focus or CanRecycleContainer (those stay 07-27/08-04)"
  - "CanIncreaseCacheLength returning true unconditionally let CorrectForEstimationErrors coerce the window off the start after a jump back to the top; WinUI declines cache growth in an input-driven (high-priority) frame, so the port declines it in a scroll-requested measure"
  - "The plan's 'IndexFromContainer/ContainerFromIndex' items lookup is Interface_IndexFromElement in the container mapper; the _IItemsLookupAndIPaginatedPanel file itself holds GetLastItemIndexInViewport and GetItemsPerPage. Both are ported"
  - "With CacheLength 0 WinUI realizes the container touching each window edge: after a scroll step the realized set is first-1..first+10 (12), the visible set first..first+9"

patterns-established:
  - "Upstream methods with no caller until ListViewBase (bring-into-view commands, CoerceWindowToExtent, strategy EstimateIndexFromPoint/navigation) are recorded in headers as 08-04 instead of being ported speculatively"

requirements-completed: [LAYT-03]

coverage:
  - id: D1
    description: "Scrolling 1,000 x 30 px items in a 300 px ScrollViewer by 300 px steps to 3,000 px keeps the realized set on the window (first-1..first+10), first/last visible and cache indices on it, containers reused (13 live children: window + pinned special item)"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_panels.rs#tracer_scrolling_moves_the_realisation_window"
        status: pass
    human_judgment: false
  - id: D2
    description: "Estimation errors (60 px then 30 px items) are corrected: after a far jump and a jump back to 0, item 0 is at y = 0, visible indices 0..4, ScrollViewer offset 0"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_panels.rs#estimation_errors_are_corrected_so_item_zero_starts_the_panel"
        status: pass
    human_judgment: false
  - id: D3
    description: "IndexFromContainer/ContainerFromIndex agree for realized containers after scrolling; unrealized indices have no container; GetLastItemIndexInViewport and GetItemsPerPage read the window"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_panels.rs#index_from_container_and_container_from_index_agree"
        status: pass
      - kind: unit
        ref: "crates/uno-element/src/virtualization/modern_collection_base_panel_collection_iterator.rs#walks_a_non_grouped_collection_between_its_ends"
        status: pass
    human_judgment: false
  - id: D4
    description: "Orientation Horizontal realizes the visible 40 px columns of a 300 px horizontal ScrollViewer and moves the window over five 400 px scroll steps"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_panels.rs#horizontal_orientation_realises_and_scrolls_the_visible_columns"
        status: pass
    human_judgment: false

duration: 18 min
completed: 2026-12-19
---

# Phase 07 Plan 41: ItemsStackPanel window movement, items lookup and collection iterator Summary

**Scrolling an ItemsStackPanel now moves WinUI's realization window: Generate recycles containers that left the window through `EnsureRecycleContainerCandidate` and reuses them, `CorrectForEstimationErrors` pulls item 0 back to the start, and the panel answers IndexFromContainer, last-item-in-viewport and items-per-page in either orientation.**

## Performance

- **Duration:** 18 min
- **Started:** 2026-12-19T13:09:49Z
- **Completed:** 2026-12-19T13:27:21Z
- **Tasks:** 2
- **Files modified:** 11 (2 created)

## Accomplishments

- `modern_collection_base_panel.rs`: `EnsureRecycleContainerCandidate` (non-grouped) and its two calls in `Generate`; `Generate`/`RunGenerate` walk a `CollectionIterator`; `RunVirtualization` runs `CorrectForEstimationErrors`; `ArrangeOverride` hands a coerced window to the ScrollViewer and clears it once issued.
- `modern_collection_base_panel_window_management.rs`: `WindowState::ApplyAdjustment`/`GetCoercedVisibleWindow`, `CorrectForEstimationErrors`, `SetScrollViewerOffsetsTo` (no animation), the `KeepVisibleWindow` command, and the scroll-requested-measure gate in `CanIncreaseCacheLength`.
- `modern_collection_base_panel_iicg2.rs`: `FindRecyclingCandidateImpl` without a recycling context.
- `modern_collection_base_panel_items_lookup.rs` (new): `GetLastItemIndexInViewport`, `GetItemsPerPage`/`GetItemsPerPageImpl`, and `IndexFromContainer` over the container manager's new `Interface_IndexFromElement` port (fanning-out search, then pinned elements).
- `modern_collection_base_panel_collection_iterator.rs` (new): `CollectionIterator` `Init`/`MoveNext`/`MovePrevious` for non-grouped collections.
- `items_control.rs`: `IndexFromContainer` asks a ModernCollectionBasePanel host, like `ContainerFromIndex`.

## Task Commits

1. **Task 1 (tracer): ItemsStackPanel window movement and visible indices** - `3b7c759` (feat). Tracer gate: `<verify>` (virtualizing_panels, stub-gate, core-purity) re-run after the commit and passed before Task 2.
2. **Task 2: MCBP items lookup and collection iterator** - `7756ce8` (feat)

## Verification

- `cargo test -p uno-element --test virtualizing_panels`: 10 passed (`--list` shows 10, acceptance needs 7)
- `cargo test -p uno-element`: all 81 test binaries pass, including the new `collection_iterator` unit test
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0
- Acceptance greps: `first_visible_index|last_visible_index` in items_stack_panel.rs (2+); `ModernCollectionBasePanel_IItemsLookupAndIPaginatedPanel.cpp` and `ModernCollectionBasePanel_CollectionIterator_Partial.cpp` in the two new file headers

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `EnsureRecycleContainerCandidate` ported here, not in 07-27**
- **Found during:** Task 1 (tracer)
- **Issue:** After `ChangeView` the realized set grew to 0..20: `Generate` only adds containers, and upstream drops the ones leaving the window through `EnsureRecycleContainerCandidate`, which 07-26 deferred to 07-27.
- **Fix:** Ported without grouping, recycling context, focus or `CanRecycleContainer` (those branches remain 07-27/08-04, as the header says), plus `FindRecyclingCandidateImpl` in `modern_collection_base_panel_iicg2.rs` (not in `files_modified`).
- **Commit:** 3b7c759

**2. [Rule 1 - Bug] `CanIncreaseCacheLength` always true broke estimation correction**
- **Found during:** Task 1 (estimation test)
- **Issue:** Each measure inflated the cache and set `allowWindowShiftOnEstimationErrorCorrection`, so after jumping back to the top the correction coerced the window to -10,010 px and only item 0 stayed realized, outside the visible window.
- **Fix:** Port check 4 (no cache work in a high-priority frame) as "this measure was requested by a scroll". The cache grows only in BuildTree passes, as upstream.
- **Commit:** 3b7c759

**3. [Rule 3 - Blocking] `ItemsControl::index_from_container` routing (items_control.rs not in `files_modified`)**
- **Issue:** The Task 2 test asks the ItemsControl, which only knew its own generator.
- **Fix:** It asks an MCBP host first, as `container_from_index` already does.
- **Commit:** 7756ce8

**4. Test API: non-animated `ChangeView`**
- The plan says ChangeView. The default `change_view` animates over frames, so the tests call `change_view_with_animation(..., disable_animation: true)`, WinUI's `ChangeView(h, v, zoom, true)`.

**5. Realized-set expectation follows WinUI's edges**
- At `CacheLength` 0 the realized set after a step is first-1..first+10 (12 containers), not just the visible ten. Backward generation uses `<=` and `AreDisjoint` is inclusive, so the item ending at the window start is kept. The 07-26 edge test pins the forward case in the same way.

**6. Stale headers corrected**
- `stacking_layout_strategy*.rs` said `EstimateIndexFromPoint`/navigation land in 07-41. Their callers (`GetClosestElementInfo`, `GetInsertionIndex`, the Interaction file) belong to ListViewBase, so the headers now point to 08-04.

**Total deviations:** 3 auto-fixed (2 blocking, 1 bug), plus 3 documentation/test-shape notes.
**Impact on plan:** The window movement needed recycling. Everything else stayed inside the planned files.

## Known Limitations (recorded in file headers)

- Bring-into-view commands (`ScrollItemIntoView`, `GenerateAnchorForItem`, `DoScrollItemIntoView`, `PlaceWindowAroundElementRect`, `m_estimationCorrectionPending`) and `CoerceWindowToExtent`: no caller until ListViewBase (08-04).
- `EnsureRecycleContainerCandidate`: the focused-container, `CanRecycleContainer` and recycling-context fallback branches, plus `GetQueueLength`, remain with 07-27 (focus) and 08-04 (ChoosingItemContainer).
- `CollectionIterator` and the items lookup are non-grouped. Group headers come with 08-04.
- `CanIncreaseCacheLength`'s manipulation, tree-builder and budget checks still pass.

## Issues Encountered

None beyond the deviations above.

## Next Phase Readiness

- 07-27 can add focus pinning, `CanRecycleContainer` and collection changes on top of a recycling path that already runs while scrolling.
- 08-04 inherits the iterator's and lookup's non-grouped shape and adds the header branches.

## Self-Check: PASSED

- Files exist: both created files and all modified files listed above
- Commits 3b7c759 and 7756ce8 are ancestors of HEAD
