---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 28
subsystem: uno-element items machinery / virtualization
tags: [items-wrap-grid, wrapping-layout-strategy, modern-collection-base-panel, virtualization, recycling, LAYT-03]
status: complete
requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-26 MCBP core, LayoutStrategy trait, stacking strategy adapter; 07-27 recycling, collection changes, viewport management, snap points
provides:
  - wrapping_layout_strategy_impl.rs (WrappingLayoutStrategyImpl, non-grouped container path)
  - wrapping_layout_strategy.rs (WrappingLayoutStrategy dxaml adapter)
  - items_wrap_grid.rs (ItemsWrapGrid, TypeIndex 325, registered in virtualization::vtables())
  - ItemsWrapGrid tests (geometry, virtualisation, recycling, orientation, MaximumRowsOrColumns, item sizing, collection changes, snap points)
affects: [08-04]

estimate:
  tokens: 110000
  raw_tokens: 110000
  tasks: 2
  confidence: low

actuals:
  tokens: 22400
  tasks: 2
  commits: 2
plan_head_before: 7b8958cfab047f6fa6528ef668c448eb22ee69ad
plan_head_after: f2c8fb2e8ac139b8fae082f7651650cc753b7815

tech-stack:
  added: []
  patterns:
    - "LayoutStrategy gains as_any_mut so a panel's property handler can configure its concrete strategy (ItemsWrapGrid's ItemWidth/ItemHeight/MaximumRowsOrColumns)"
    - "ModernCollectionBasePanel's base GetItemsUpdatingScrollMode is KeepScrollOffset; only ItemsStackPanel overrides it (KeepItemsInView)"

key-files:
  created:
    - crates/uno-element/src/virtualization/wrapping_layout_strategy_impl.rs
    - crates/uno-element/src/virtualization/wrapping_layout_strategy.rs
    - crates/uno-element/src/virtualization/items_wrap_grid.rs
    - crates/uno-element/tests/items_wrap_grid.rs
  modified:
    - crates/uno-element/src/virtualization/mod.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel.rs
    - crates/uno-element/src/virtualization/stacking_layout_strategy.rs
    - crates/uno-element/src/virtualization/items_stack_panel.rs

key-decisions:
  - "Orientation is the stacking direction, as WinUI: Vertical (the default) stacks top-to-bottom into columns with horizontal scrolling (virtualization direction Horizontal); Horizontal stacks left-to-right into rows with vertical scrolling"
  - "Non-finite ItemWidth/ItemHeight (infinity) is treated as unset so it falls back to the first container's measured size (T-07-34); WinUI only checks !isnan && > 0"
  - "The grouping paths of WrappingLayoutStrategyImpl (headers, grouped extent/estimation, group cache) and the IItemLookupPanel surface land with grouping in 08-04, matching the stacking strategy's 07-26 scope"

requirements-completed: [LAYT-03]

coverage:
  - id: D1
    description: "1,000 100x100 items in a 400 px ItemsWrapGrid (Orientation Horizontal) inside a 300 px ScrollViewer with CacheLength 0 realise only the three visible rows (12 containers on the 100 px grid); extent 400 x 25,000"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/items_wrap_grid.rs#tracer_items_wrap_grid_realises_only_the_visible_rows"
        status: pass
    human_judgment: false
  - id: D2
    description: "Scrolling moves the realization window down the grid (visible rows plus the touching row), recycles containers with a flat live count (CacheLength 0 and 4), and wraps columns with horizontal scrolling for Orientation Vertical"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/items_wrap_grid.rs (scrolling_moves_the_realisation_window_and_recycles_containers, default_cache_length_recycles_containers_with_a_flat_live_count, vertical_orientation_wraps_columns_and_scrolls_horizontally)"
        status: pass
    human_judgment: false
  - id: D3
    description: "MaximumRowsOrColumns caps the stacking lines; NaN ItemWidth/ItemHeight take the first container's desired size; explicit ItemWidth/ItemHeight override it; zero/negative/NaN/infinite sizes and 0x0 items fall back to a bounded layout (T-07-34)"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/items_wrap_grid.rs (maximum_rows_or_columns_limits_the_stacking_lines, first_item_size_seeds_the_cell_when_item_size_is_nan, zero_and_non_finite_item_sizes_fall_back_to_the_first_item_size)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Collection changes while virtualised keep the scroll offset (KeepScrollOffset), shift containers for in-range changes, only move the extent for far changes, and reset scrolls the first visible item back into view; defaults, regular snap points and items-per-page match WinUI"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/items_wrap_grid.rs (collection_changes_while_virtualised, defaults_snap_points_and_items_per_page)"
        status: pass
    human_judgment: false

duration: 45 min
completed: 2026-12-19
---

# Phase 07 Plan 28: ItemsWrapGrid on the wrapping layout strategy Summary

**ItemsWrapGrid virtualises on WinUI's ModernCollectionBasePanel with a port of WrappingLayoutStrategyImpl and WrappingLayoutStrategy: fixed cells wrap into stacking lines, only the visible rows/columns plus the touching edge are realised, scrolling recycles containers with a flat live count, and ItemWidth/ItemHeight, MaximumRowsOrColumns, Orientation and CacheLength behave as WinUI.**

## Performance

- **Duration:** about 45 min
- **Completed:** 2026-12-19T14:27Z
- **Tasks:** 2
- **Files modified:** 9 (4 created)

## Accomplishments

- `wrapping_layout_strategy_impl.rs` (new): `WrappingLayoutStrategyImpl` container path — `GetElementMeasureSize` (ItemWidth/ItemHeight overrides, special-item cell size), `GetContainerBounds` (non-grouped exact grid cell), `GetElementArrangeBounds`, `ShouldContinueFillingUpSpace` (stacking-line fill rules), `EstimateItemIndexFromWindow`/`EstimateContainerLocation`/`EstimateNonGroupedExtent` (exact), `DetermineMaxStackingLine` (MaximumRowsOrColumns, 50,000 cap), regular snap points, transitions bounds and `GetItemsPerPage`.
- `wrapping_layout_strategy.rs` (new): `WrappingLayoutStrategy` adapter implementing `LayoutStrategy` with the configuration setters (`SetMaximumRowsOrColumns`, `SetItemWidth`, `SetItemHeight`) and `GetItemsPerPage`.
- `items_wrap_grid.rs` (new): `ItemsWrapGrid` (TypeIndex 325, registered in `virtualization::vtables()`), property handlers (Orientation swaps the virtualization direction, ItemWidth/ItemHeight/MaximumRowsOrColumns reset cache buffers, GroupPadding, GroupHeaderPlacement, CacheLength, AreStickyGroupHeadersEnabled), `LogicalOrientation`/`PhysicalOrientation`, `GetItemsPerPage`, the special-element overrides and the read-only index getters.
- `tests/items_wrap_grid.rs` (new): 9 tests — the tracer, scrolling/recycling, CacheLength 4 recycling, Orientation Vertical, MaximumRowsOrColumns, first-item sizing, zero/non-finite sizes (T-07-34), collection changes, defaults/snap points/items-per-page.

## Task Commits

1. **Task 1 (tracer): ItemsWrapGrid on the wrapping layout strategy** - `f475952` (feat). Tracer gate: `<verify>` (items_wrap_grid, stub-gate, core-purity) re-run after the commit and passed before Task 2.
2. **Task 2: Scrolling, recycling, orientation, MaximumRowsOrColumns and collection changes** - `f2c8fb2` (test)

## Verification

- `cargo test -p uno-element --test items_wrap_grid`: 9 passed (`--list` 9; acceptance needs 6)
- `cargo test -p uno-element --test virtualizing_panels`: 25 passed
- `cargo test -p uno-element`: every test binary passes
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0
- Acceptance greps: `WrappingLayoutStrategyImpl.cpp` in the impl header, `ItemsWrapGrid_Partial.cpp` in items_wrap_grid.rs

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] ModernCollectionBasePanel's default ItemsUpdatingScrollMode was KeepItemsInView**
- **Found during:** Task 2 (collection changes while scrolled)
- **Issue:** `McbpState::items_updating_scroll_mode` was initialised to 0 (`KeepItemsInView`), which 07-27 set because only `ItemsStackPanel` existed. WinUI's MCBP base `GetItemsUpdatingScrollMode()` answers `KeepScrollOffset` (`ModernCollectionBasePanel_Partial.h:261`); only `ItemsStackPanel` overrides it (`ItemsStackPanel_Partial.cpp:19`). With tracking wrongly enabled, inserting items before the realized range shifted the tracked bounds by one cell per item, producing a valid-range index out of bounds in `PlaceInValidElements`.
- **Fix:** the base state defaults to `KEEP_SCROLL_OFFSET`; `ItemsStackPanel`'s constructor sets `KEEP_ITEMS_IN_VIEW` as WinUI does. `ItemsWrapGrid` therefore keeps the scroll offset on collection changes.
- **Files modified:** `crates/uno-element/src/virtualization/modern_collection_base_panel.rs`, `crates/uno-element/src/virtualization/items_stack_panel.rs`
- **Verification:** `collection_changes_while_virtualised` and all 25 `virtualizing_panels` tests pass
- **Committed in:** `f2c8fb2` (Task 2 commit)

**2. [Rule 3 - Blocking] `LayoutStrategy::as_any_mut` and files outside `files_modified`**
- `modern_collection_base_panel.rs` (trait method `as_any_mut`), `stacking_layout_strategy.rs` (implements it), `mod.rs` (module + vtable registration), `lib.rs` (re-export `ItemsWrapGrid`).
- **Committed in:** `f475952`

**3. T-07-34 finite guard on ItemWidth/ItemHeight**
- WinUI's `IsItemWidthPropertySet` checks only `!isnan && > 0`; an infinite value would pass and poison the wrapping math. The port treats non-finite sizes as unset (falling back to the first container's size) and clamps the cell to at least 1x1, with divisions guarded by `positive_or`.
- **Committed in:** `f475952`

**Total deviations:** 2 auto-fixed (1 bug, 1 blocking), plus the T-07-34 guard.
**Impact on plan:** all tasks delivered; the scroll-mode fix corrects shared MCBP behavior for every subclass and leaves `ItemsStackPanel` unchanged.

## Known Limitations (recorded in file headers)

- Grouping: `WrappingLayoutStrategyImpl`'s header/grouped estimation and extent paths, group cache invalidation, `ReevaluateGroupHeaderStrategy`, sticky headers and `ItemsWrapGrid::OnCollectionChangeProcessed`'s group-cache invalidation land with 08-04.
- `IItemLookupPanel` (`EstimateIndexFromPoint`, `GetTargetIndexFromNavigationAction`, `IsIndexLayoutBoundary`) serves ListViewBase keyboard navigation and drag-and-drop and lands with it in 08-04.
- `ScrollingDirection` and `VisibleIndicesUpdated` need the layout tick, as for `ItemsStackPanel`.

## Threat Flags

None. T-07-34 is mitigated: zero, negative, NaN and infinite item sizes fall back to the first container's size, 0x0 items clamp to a 1x1 cell, and the stacking-line count is capped at 50,000 with guarded divisions; tested in `zero_and_non_finite_item_sizes_fall_back_to_the_first_item_size`. T-07-SC: no packages installed.

## Self-Check: PASSED

- Created files exist: the three new virtualization files and `tests/items_wrap_grid.rs`
- Commits f475952 and f2c8fb2 are ancestors of HEAD; `git rev-list --count 7b8958c..HEAD` = 2
- Acceptance greps: 1 match for `WrappingLayoutStrategyImpl.cpp`, 1 for `ItemsWrapGrid_Partial.cpp`
