---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 27
subsystem: uno-element items machinery / virtualization
tags: [items-stack-panel, modern-collection-base-panel, virtualization, recycling, viewport-management, snap-points, LAYT-03]
status: complete
requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-26 MCBP core and IICG2; 07-41 window movement, EnsureRecycleContainerCandidate, collection iterator; 07-19 IScrollSnapPointsInfo shape (StackPanel, ItemsPresenter)
provides:
  - modern_collection_base_panel_cache_manager.rs (items host, children, GetIndex, per-pass focused child)
  - modern_collection_base_panel_iicm.rs (ItemFromContainer, ContainerFromItem, IndexFromContainer, ContainerFromIndex), routed from ItemsControl
  - Focused-container slot, VerifyStoredFocusedContainer/ReleaseStoredFocusedContainer, EnsureRecycleContainerCandidate focus and CanRecycleContainer branches
  - Collection changes while virtualized (OnItemAdded/OnItemRemoved/OnDataElementReplaced/OnCollectionReset, container mapper index shifts, ContainerManager::Reset), re-entrant changes queued
  - modern_collection_base_panel_viewport_management.rs (ItemsUpdatingScrollMode tracking, orientation and viewport-size tracking, TrackLastElement)
  - Non-animated ScrollItemIntoView/DoScrollItemIntoView/GenerateAnchorForItem/PlaceWindowAroundElementRect
  - modern_collection_base_panel_snap_points.rs and modern_collection_base_panel_layout_data_info_provider.rs; ItemsPresenter forwards ItemsStackPanel snap points
affects: [07-28, 08-04]

estimate:
  tokens: 150000
  raw_tokens: 150000
  tasks: 3
  confidence: low

actuals:
  tokens: 39400
  tasks: 3
  commits: 3
plan_head_before: f1ebebd6b26fd663382973ef943f26f74e5e40b2
plan_head_after: e41b722ec885593534ed7049d233f27355e4cf86

tech-stack:
  added: []
  patterns:
    - "Collection changes raised while the panel processes one are queued on the panel state and drained in order (WinUI fails fast with E_UNEXPECTED)"
    - "A coerced window that lands short because the managed ScrollViewer's scrollable size lags the measure is handed back once more after the next dispatcher turn"
    - "Viewport-size tracking ignores the first effective viewport (the 0-length window primed before it is not a size change)"

key-files:
  created:
    - crates/uno-element/src/virtualization/modern_collection_base_panel_cache_manager.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_iicm.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_viewport_management.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_snap_points.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_layout_data_info_provider.rs
  modified:
    - crates/uno-element/src/virtualization/modern_collection_base_panel.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_container_mapper.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_iicg2.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_window_management.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_items_lookup.rs
    - crates/uno-element/src/virtualization/items_stack_panel.rs
    - crates/uno-element/src/virtualization/mod.rs
    - crates/uno-element/src/items_control.rs
    - crates/uno-element/src/items_presenter.rs
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/tests/virtualizing_panels.rs

key-decisions:
  - "Re-entrant collection changes (app code mutating Items from PrepareContainerForItemOverride while the panel handles a replace or reset) are queued and applied after the current one instead of WinUI's fail-fast (T-07-33)"
  - "OnCollectionReset needs ScrollItemIntoView, which 07-41 left for 08-04: the non-animated, non-grouped ScrollItemIntoView/DoScrollItemIntoView/GenerateAnchorForItem/PlaceWindowAroundElementRect are ported now; the animated path, ScrollRectIntoView and group-header variants stay 08-04"
  - "m_refreshPendingLayout stays set until a pass has a viewport, and BeginTrackingOnRefresh waits for a valid window: the effective viewport arrives after the first arrange, so the first pass has nothing to scroll"
  - "The coerced window's hand-back is retried once after the next dispatcher turn when it lands short: the managed ScrollViewer refreshes ScrollableHeight after its own arrange, and its content's desired size can lag a pass, unlike WinUI's ScrollContentPresenter which clamps against the extent its measure stored"
  - "OnDataItemReplaced moves the old element to the last visual slot (garbage start minus one) before inserting the new one: move_internal treats the destination as a final index"
  - "ItemsPresenter's physical orientation reads an ItemsStackPanel's direction (it answered Horizontal for any non-StackPanel/VSWG panel)"

patterns-established:
  - "MCBP free functions that call into app code (generate, prepare, recycle, ElementUnpinned) live outside ContainerManager methods; ContainerManager methods only touch state"

requirements-completed: [LAYT-03]

coverage:
  - id: D1
    description: "Scrolling 1,000 items top to bottom in 50 steps (CacheLength 4) reuses a window of at most 52 containers; distinct containers <= window + 1; children = window + recycle queue + special item; live objects grow only by the 2 containers the larger window needs"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_panels.rs#tracer_scrolling_recycles_containers_with_a_flat_live_count"
        status: pass
    human_judgment: false
  - id: D2
    description: "The focused container is kept out of recycling while scrolled away (still mapped to its item and index) and released into the recycle queue once focus leaves"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_panels.rs#focused_container_survives_scrolling_out_until_focus_leaves"
        status: pass
    human_judgment: false
  - id: D3
    description: "Inserts/removes/replaces/resets before, inside and after the realized range keep containers, indices and layout consistent; KeepItemsInView, KeepScrollOffset and KeepLastItemInView keep the viewport as WinUI does; orientation changes keep the first visible item; a change raised during preparation is queued"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_panels.rs (insert_before_the_realized_range_keeps_items_in_view, insert_before_the_realized_range_keeps_the_scroll_offset, remove_before_the_realized_range_keeps_items_in_view, insert_and_remove_inside_the_realized_range_shift_the_containers, changes_after_the_realized_range_only_change_the_extent, replacing_a_realized_item_regenerates_its_container, reset_keeps_the_first_visible_item_in_view, keep_last_item_in_view_follows_appended_items, a_change_raised_while_handling_a_change_is_queued, orientation_change_keeps_the_first_visible_item, removing_the_first_visible_item_tracks_the_next_one)"
        status: pass
    human_judgment: false
  - id: D4
    description: "ItemsStackPanel snap points are the arranged realized containers' edges (Near/Center/Far), move with the realized range after scrolling, raise VerticalSnapPointsChanged, and reach the ScrollViewer through ItemsPresenter; the layout-data provider answers item and group counts"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_panels.rs#snap_points_follow_the_realized_containers"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_panels.rs#horizontal_snap_points_follow_the_columns"
        status: pass
    human_judgment: false

duration: 100 min
completed: 2026-12-19
---

# Phase 07 Plan 27: ItemsStackPanel recycling, collection changes, viewport maintenance and snap points Summary

**ItemsStackPanel now recycles containers with a flat live count, keeps realized containers and the scroll position correct through inserts, removals, replacements and resets per `ItemsUpdatingScrollMode`, keeps a focused container out of recycling, and exposes WinUI's `IScrollSnapPointsInfo` and layout-data provider, ported from the remaining ModernCollectionBasePanel files at 14364e6c.**

## Performance

- **Duration:** about 100 min
- **Completed:** 2026-12-19T14:14Z
- **Tasks:** 3
- **Files modified:** 16 (5 created)

## Accomplishments

- `modern_collection_base_panel_cache_manager.rs` (new): items host, children, item/count/index lookups, and the per-pass focused-child cache (`GuaranteeCache`, `IsFocusedChild`).
- `modern_collection_base_panel_iicm.rs` (new): the four `IItemContainerMapping` entry points; `ItemsControl` routes `ItemFromContainer`/`ContainerFromItem` to an MCBP host as it already did for the index lookups.
- Focus: the container manager's focused slot counts as pinned; `EnsureRecycleContainerCandidate` moves a focused container there instead of recycling it, `RunVirtualization` verifies it each pass, `RecycleAllContainersAndHeaders` protects it; `CanRecycleContainer` (true for ItemsControl) pins refused containers and `PrunePinnedContainers` unpins them.
- Collection changes: `NotifyOfItemsChanging`/`Changed` from `ItemsControl`, `OnItemAdded` (sentinels, first-container shift), `OnItemRemoved` (`FinishUnlinkingContainer`), `OnDataElementReplaced`, `OnCollectionReset` (re-indexing pins and focus via `ContainerManager::Reset`, then `ScrollItemIntoView` Leading at the old offset or back to 0).
- `modern_collection_base_panel_viewport_management.rs` (new): tracking the first visible element (or the extent's end) across collection, size, viewport and orientation changes; `RunGenerate` regenerates from the tracked element and arrange moves the viewport.
- `modern_collection_base_panel_snap_points.rs` and `modern_collection_base_panel_layout_data_info_provider.rs` (new); `ItemsPresenter` forwards an ItemsStackPanel's snap points.

## Task Commits

1. **Task 1 (tracer): ItemsStackPanel container recycling** - `58daac6` (feat). Tracer gate: `<verify>` (virtualizing_panels, stub-gate, core-purity) passed after the commit, before Task 2.
2. **Task 2: Collection changes and viewport maintenance** - `82f36b4` (feat)
3. **Task 3: Snap points and layout data** - `e41b722` (feat)

## Verification

- `cargo test -p uno-element --test virtualizing_panels`: 25 passed (`--list` 25; acceptance needs 12)
- `cargo test -p uno-element --test item_container_generator`: 16 passed
- `cargo test -p uno-element`: every test binary passes
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0
- Acceptance greps: `ModernCollectionBasePanel_CacheManager_Partial.cpp` in the cache manager header, `live_objects` in the tests, `get_irregular_snap_points` in the snap points file, the viewport management file exists

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Files outside `files_modified`**
- `items_control.rs` (panel notifications, `ItemFromContainer`/`ContainerFromItem` routing, `CanRecycleContainer`), `focus_manager.rs` (`focused_element_for`), `items_presenter.rs` (snap-point delegation, ISP orientation), `modern_collection_base_panel_window_management.rs` and `_items_lookup.rs` (moved lookups, tracking hooks). Each is the call site WinUI's code needs.
- **Commits:** 58daac6, 82f36b4, e41b722

**2. [Rule 3 - Blocking] Non-animated ScrollItemIntoView ported early**
- **Issue:** `OnCollectionReset` keeps the first visible item through `ScrollItemIntoView`, which 07-41 recorded for 08-04; `BeginTrackingOnRefresh` needs `DoScrollItemIntoView`.
- **Fix:** ported the non-animated, non-grouped path with `GenerateAnchorForItem`, `PlaceWindowAroundElementRect` and `m_estimationCorrectionPending`; the rest stays 08-04 (header).
- **Commit:** 82f36b4

**3. [Rule 1 - Bug] Coerced window lost when the ScrollViewer extent lags**
- **Found during:** Task 2 (`KeepLastItemInView` after appends)
- **Issue:** the managed ScrollViewer clamps `ChangeView` against `ScrollableHeight`, refreshed after its own arrange; the panel handed the grown window over in its arrange, the offset was clamped, and the coerced window was cleared.
- **Fix:** `SetScrollViewerOffsetsTo` reports whether it landed; a short landing inside the panel's extent keeps the coerced window and retries once after the next dispatcher turn (a same-pass `InvalidateArrange` retry looped and was dropped).
- **Commit:** 82f36b4

**4. [Rule 1 - Bug] No viewport on the first pass**
- **Issue:** the 0-length window primed before the first effective viewport read as a viewport size change (`KeepLastItemInView` tracked item 0 and shifted to -300), and `m_refreshPendingLayout` was consumed by a pass with no viewport.
- **Fix:** viewport-size tracking ignores the first effective viewport; the refresh stays pending, and `BeginTrackingOnRefresh` waits, until a pass has a valid window.
- **Commit:** 82f36b4

**5. [Rule 1 - Bug] Replaced element moved to an out-of-range child index**
- **Issue:** `move_internal` no-ops on destination == length, so the old element stayed in the visual section and pushed the last realized container into garbage (arranged at -15,000).
- **Fix:** move it to `StartOfGarbageSection() - 1` before inserting the new element.
- **Commit:** 82f36b4

**6. [Rule 1 - Bug] ItemsPresenter treated ItemsStackPanel as horizontal**
- **Issue:** `is_horizontal` knew only StackPanel and VariableSizedWrapGrid, so a vertical ISP's snap-point query was refused as the wrong orientation.
- **Fix:** read the ISP's physical orientation.
- **Commit:** e41b722

**7. Test expectations follow WinUI rather than the first guess**
- After an insert inside the realized range, `Generate` keeps measuring existing containers past the window, so 0..=11 stay realized (not 0..=10).
- Removing the tracked first visible item keeps the items after it in place on screen: item 19 comes down into the top slot (offset 570, not 600).
- After an orientation change the new position is an estimate; the test asserts the window starts on item 20's column within a pixel.

**Total deviations:** 6 auto-fixed (2 blocking, 4 bugs), 1 test-expectation note.
**Impact on plan:** all three tasks delivered; no scope beyond what the ported code needed.

## Known Limitations (recorded in file headers)

- Grouping (header recycling, group handlers, group snap points, sticky headers) and the ListViewBase paths (`ChoosingItemContainer`, `RefreshImpl` callers, animated/rect/group scroll-into-view, serialization) stay 08-04.
- Layout transitions are not shifted with the viewport (`AdjustLayoutTransitions`): no transition plumbing yet.
- `ItemsControl::CanRecycleContainer` is always true; ListViewBase's drag override comes with 08-04.

## Threat Flags

None. T-07-33 is mitigated: the recycle queue holds only live containers (dead entries are dropped on push), the pool is bounded by the realization window (tracer asserts children = window + queue + special item and the live-object growth), and re-entrant collection changes are queued with no state borrow across `Clear`/`Prepare` callouts. T-07-SC: no packages installed.

## Self-Check: PASSED

- Created files exist: the five new `modern_collection_base_panel_*.rs` files
- Commits 58daac6, 82f36b4 and e41b722 are ancestors of HEAD; `git rev-list --count f1ebebd..HEAD` = 3
