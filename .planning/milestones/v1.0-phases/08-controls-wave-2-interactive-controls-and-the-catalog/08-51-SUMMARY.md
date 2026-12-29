---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 51
subsystem: virtualization
tags: [mcbp, grouping, group-cache, layout-strategy, gap-closure, G10]

requires:
  - phase: 08-33
    provides: header containers and GroupStyleSelector (ItemsControl::get_group_style(group, level))
provides:
  - MCBP CacheManager group cache (GroupCache, GuaranteeCache grouping half, ResetGroupCache*, RenewCacheAfterMutation, GetGroupInformationFrom*, Data/LayoutIndex mapping, GetTotalLayoutGroupCount, GetLayoutGroupSizes, GetGroup, GetLastElementInLayout)
  - LayoutDataInfo layout groups and the provider's group answers
  - Stacking and wrapping EstimateGroupedExtent; wrapping EnsureGroupCache/InvalidateGroupCache
  - public ModernCollectionBasePanel::is_grouping / get_group_information_from_item_index / get_group_information_from_group_index / get_group / get_last_element_in_layout
affects: [08-47]

actuals:
  tokens: 19000
  tasks: 1
  commits: 1
plan_head_before: a3770ef165133b3134f39745c4cec306b50716fa
plan_head_after: aa0f5ade679b46adabc25d8bcfe015f3d6c107fe

tech-stack:
  added: []
  patterns:
    - "Group cache as plain state (GroupCacheState) in McbpState; host reads (group style selector, CVS groups) happen before the state borrow (ADR 0003)"
    - "Strategy reads groups from the LayoutDataInfo snapshot (layout indices already mapped through LayoutIndexToDataIndex)"

key-files:
  created: []
  modified:
    - crates/uno-element/src/virtualization/modern_collection_base_panel_cache_manager.rs
    - crates/uno-element/src/virtualization/wrapping_layout_strategy_impl.rs
    - crates/uno-element/src/virtualization/stacking_layout_strategy_impl.rs
    - crates/uno-element/tests/virtualizing_panels.rs
    - crates/uno-element/src/virtualization/layout_strategy_base.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_layout_data_info_provider.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_iicg2.rs
    - crates/uno-element/src/virtualization/stacking_layout_strategy.rs
    - crates/uno-element/src/virtualization/wrapping_layout_strategy.rs
    - crates/uno-element/src/virtualization/items_wrap_grid.rs
    - tracking/deviations/08-08-mcbp-listview-only-files.md

key-decisions:
  - "Grouped layout requires a GroupStyle, as in WinUI's GuaranteeCache: a grouped CVS without a GroupStyle is laid out non-grouped by the panel"
  - "GuaranteeCache's SetIsGrouping write stays with ListViewBase::update_grouping (08-08), which already follows the grouped source; writing it from the panel would flip IsGrouping off for grouped sources without a GroupStyle"
  - "LayoutStrategy::estimate_panel_extent takes &mut self (wrapping EnsureGroupCache fills its cache there); InvalidateGroupCache is a default-no-op trait method called after each processed collection change (ItemsWrapGrid::OnCollectionChangeProcessed)"
  - "T-08-43: invalid header references and out-of-range indices answer -1/fallback values where WinUI asserts"

requirements-completed: [CTRL-02]

coverage:
  - id: D1
    description: "Group cache: groups [2, 0, 3] give group count 3, starts [0, 2, 2], item->group mapping skipping the empty group, -1 out of range, HidesIfEmpty layout count 2, renewal after a group gains an item"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/virtualizing_panels.rs#mcbp_group_cache_maps_items_to_groups"
        status: pass
    human_judgment: false
  - id: D2
    description: "Grouped extent estimation in both strategies includes header extents (stacking 270 vs 190 non-grouped; wrapping 210 vs 90 non-grouped, realized-header correction, invalid reference fallback)"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/virtualizing_panels.rs#grouped_extent_includes_headers"
        status: pass
    human_judgment: false

duration: 35min
completed: 2026-12-20
status: complete
---

# Phase 08 Plan 51: MCBP group cache and grouped extent estimation Summary

**ModernCollectionBasePanel's CacheManager group cache ported from WinUI (item/group mapping, empty-group and HidesIfEmpty layout indices, mutation renewal), fed to both layout strategies through the data snapshot, with EstimateGroupedExtent in stacking and wrapping (plus the wrapping group-location cache) so grouped extents include headers (gap G10, second part).**

## Performance

- **Duration:** ~35 min
- **Completed:** 2026-12-20
- **Tasks:** 1 of 1 (tracer)
- **Files:** 12 modified

## Accomplishments

- `GroupCache`/`GroupCacheState` in `modern_collection_base_panel_cache_manager.rs`: `GuaranteeCache`'s grouping half (only with a GroupStyle and grouped `CollectionGroups`), `ResetGroupCache`, `ResetGroupCacheIfGroupCountsMismatch`, `RenewCacheAfterMutation`, `GetGroupInformationFromItemIndex` (upper_bound on the exclusive end, so empty groups never claim an item), the history variant, `GetGroupInformationFromGroupIndex`, `DataIndexToLayoutIndex`/`LayoutIndexToDataIndex`, `GetTotalLayoutGroupCount`, `GetLayoutGroupSizes`, `GetGroup`, `GetLastElementInLayout`, `Get/PutHidesIfEmpty`. The "Not ported: the group cache" note is gone; the header lists what is ported.
- `LayoutDataInfo.layout_groups` plus `get_total_group_count`/`get_group_information_from_group_index`/`get_group_information_from_item_index`; the provider's `GetTotalGroupCountImpl` answers `GetTotalLayoutGroupCount`.
- `StackingLayoutStrategyImpl::estimate_grouped_extent` and `WrappingLayoutStrategyImpl::estimate_grouped_extent`/`ensure_group_cache`/`invalidate_group_cache`/`get_virtualized_group_extent`/`get_distance_between_groups`/`get_average_header_extent`; `EstimatePanelExtent` branches on `IsGrouping`.
- IICG2 keeps the cache current: `OnItemAdded` (renew, or the regressed reset past the cached count), `OnItemRemoved` (renew), `OnCollectionReset` (reset), and `OnCollectionChangeProcessed`'s wrapping invalidation.

## Task Commits

1. **Task 1 (tracer): group cache and grouped extent estimation** - `aa0f5ad` (feat)

## Verification

- `cargo test -p uno-element --test virtualizing_panels --test items_wrap_grid --test virtualizing_stack_panel` -> 27 passed / 9 passed / 10 passed, 0 failed
- `cargo xtask stub-gate` -> exit 0; `cargo xtask core-purity` -> exit 0
- Regression: `--test selectors` 56 passed, `--test collections` 41 passed; `cargo clippy -p uno-element --all-targets` -> no warnings
- Tracer gate (end-of-phase, automated verify only): verify re-run end to end after the commit -> passed
- Acceptance: `grep -c 'Not ported: the group cache' .../modern_collection_base_panel_cache_manager.rs` -> 0; `cargo test ... --test virtualizing_panels -- --list | grep -c 'mcbp_group_cache_maps_items_to_groups\|grouped_extent_includes_headers'` -> 2

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Files beyond the plan's list**
- **Found during:** Task 1
- **Issue:** The strategies read groups through `LayoutDataInfo` (layout_strategy_base.rs) refreshed by the provider; the cache lives in `McbpState` (modern_collection_base_panel.rs); `EnsureGroupCache` mutates the strategy so the `LayoutStrategy` trait's `estimate_panel_extent` became `&mut self` (both wrappers); the cache must be renewed/reset on collection changes where WinUI does it (iicg2.rs).
- **Fix:** Edited those files; updated the stale grouping notes in items_wrap_grid.rs and tracking/deviations/08-08-mcbp-listview-only-files.md.
- **Commit:** aa0f5ad

**2. [Fidelity] Port-shape differences recorded in the cache manager header**
- `GetItem`/`CacheGroup`/`InitCollectionsCache`/`ClearCollectionsCache` collapse into the flat view lookup (the port's grouped view already holds every group's items in order, so the item at a flat index is the same object); `GetIndex`'s `ICollectionViewGroup` branch has no counterpart (groups are not objects in the view).
- `UpdateGroupStyle`'s `PutHidesIfEmpty` is read in `guarantee_cache`; the panel does not yet cache `m_tpGroupStyle` or reset on GroupStyle arrival (the test re-sets ItemsSource to force the reset WinUI's UpdateGroupStyle would do).
- `GuaranteeCache`'s `SetIsGrouping` is not written by the panel (see key decisions).
- **Commit:** aa0f5ad

**3. [Rule 2 - T-08-43] Asserts become bounded fallbacks**
- WinUI asserts a valid header reference / non-empty location cache in `EstimateGroupedExtent`; the port answers from the cache (wrapping) or estimates every group as remaining (stacking) instead of indexing out of range. Tested.

**Total deviations:** 3 (1 file-list correction, 1 documented port shape, 1 threat mitigation). **Impact:** must-have met; no API-model ids touched, no dependencies added.

## Known Stubs

None.

## Next Phase Readiness

08-47 can generate and arrange grouped headers on top of this: `ModernCollectionBasePanel::get_group`, `get_group_information_from_*`, `get_last_element_in_layout`, the layout/data index mapping, and grouped `estimate_panel_extent` once the panel passes its last realized header reference (the panel currently passes `EstimationReference::default()` for the header, which is non-grouped until a group header strategy is set).

## Self-Check: PASSED

- Commit aa0f5ad is an ancestor of HEAD; all modified files exist.
