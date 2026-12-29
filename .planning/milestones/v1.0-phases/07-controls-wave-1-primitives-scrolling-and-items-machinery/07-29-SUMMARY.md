---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 29
subsystem: uno-element items machinery / virtualization
tags: [virtualizing-stack-panel, oriented-virtualizing-panel, IScrollInfo, item-container-generator, recycling, LAYT-03]
status: complete
requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-07 ItemContainerGenerator, VirtualizingPanel base and IGeneratorHost; 07-18/07-19 ScrollViewer/ScrollContentPresenter; 07-28 ItemsWrapGrid
provides:
  - crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs (OrientedVirtualizingPanel, TypeIndex 390, registered)
  - crates/uno-element/src/virtualization/virtualizing_stack_panel.rs (VirtualizingStackPanel, TypeIndex 474, registered)
  - ScrollContentPresenter/ScrollViewer IScrollInfo provider hosting (logical extent/viewport/offsets in items)
  - crates/uno-element/tests/virtualizing_stack_panel.rs (10 tests)
affects: [08-04]

estimate:
  tokens: 150000
  raw_tokens: 150000
  tasks: 3
  confidence: low

actuals:
  tokens: 50483
  tasks: 3
  commits: 3
plan_head_before: 5e26989e30dc02d2508a6a390c40d821a8bb669c
plan_head_after: 2f64f4229ba34ff8e75e15e4602ed76c33a33cec

tech-stack:
  added: []
  patterns:
    - "Legacy ICG-driven virtualizing panels (OrientedVirtualizingPanel/VirtualizingStackPanel) implement IScrollInfo in logical item units, distinct from ModernCollectionBasePanel (D-09)"
    - "ScrollContentPresenter/ScrollViewer host an IScrollInfo provider (OrientedVirtualizingPanel reached directly or through an ItemsPresenter/ItemsControl): the presenter measures the content with the real available size, arranges at the origin, and ScrollViewer reads extent/viewport/offsets from the provider"
    - "Panel subclass state lives in VirtualizingPanelData.subclass so OrientedVirtualizingPanel shares PanelData::extra with the base VirtualizingPanel fields"
    - "Provider offsets are published to ScrollViewer on every scroll-data change (OnScrollChange -> publish_provider_offsets), since only the panel is measure-dirty after a logical scroll"

key-files:
  created:
    - crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs
    - crates/uno-element/src/virtualization/virtualizing_stack_panel.rs
    - crates/uno-element/tests/virtualizing_stack_panel.rs
  modified:
    - crates/uno-element/src/virtualization/virtualizing_panel.rs
    - crates/uno-element/src/virtualization/mod.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/scroll_content_presenter.rs
    - crates/uno-element/src/content_presenter.rs
    - crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs
    - crates/uno-element/src/scrolling/scroll_viewer.rs

key-decisions:
  - "OrientedVirtualizingPanel and VirtualizingStackPanel are the legacy ItemContainerGenerator path (D-09); they are not routed through ModernCollectionBasePanel"
  - "The presenter's IScrollInfo hookup materializes the ItemsControl's template child (ItemsPresenter) via Control::apply_template before deciding the provider, mirroring WinUI HookupScrollingComponents' InvokeApplyTemplate; without it the first measure passes infinity and the panel realizes every item"
  - "ScrollOwner is the hosting ScrollContentPresenter; the panel reads the ScrollViewer through the presenter's templated parent and publishes logical offsets with ScrollViewer::publish_provider_offsets"
  - "Recycled containers are reused through ItemContainerGenerator::Recycle/GenerateNext; Children keeps the recycled pool at the end (CollectRecycledContainers) and realized_children is the generator-mapped list"
  - "ComputeLayoutBoundary matches Uno's VirtualizingStackPanel.mux.partial.cs exactly, so no deviation record was needed"
  - "AddContainerFromGenerator inserts a realized container that is not yet a child: WinUI's !newlyRealized Standard-mode branch assumes the container is already in the tree, which is not true after OnItemsReplace's RemoveChildRange"

requirements-completed: [LAYT-03]

coverage:
  - id: D1
    description: "VirtualizingStackPanel (Standard) in a 300 px ScrollViewer generates only the visible window plus the 200 px precache trail for 1,000 items"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_stack_panel.rs#tracer_virtualizing_stack_panel_realises_only_the_visible_window"
        status: pass
    human_judgment: false
  - id: D2
    description: "OVP logical scrolling (Line/Page/MouseWheel, SetHorizontal/VerticalOffset, MakeVisible, extent/viewport) hosted by ScrollContentPresenter/ScrollViewer"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_stack_panel.rs (logical_scrolling_methods_move_the_item_offset, scrolling_moves_the_window_in_standard_mode, horizontal_orientation_scrolls_logically_along_x)"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test scroll_viewer"
        status: pass
    human_judgment: false
  - id: D3
    description: "Recycling mode reuses containers with a bounded pool; CleanUpVirtualizedItemEvent can cancel discarding"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_stack_panel.rs (recycling_mode_scrolls_and_reuses_containers, cancelling_cleanup_keeps_the_container)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Collection changes while virtualised (insert/remove/replace/reset), ComputeLayoutBoundary cross-check against Uno, BringIndexIntoView and insertion index; all four LAYT-03 test targets pass together"
    requirement: "LAYT-03"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/virtualizing_stack_panel.rs (collection_changes_while_virtualised_keep_the_window_consistent, compute_layout_boundary_matches_uno, bring_index_into_view_scrolls_the_index_into_view, insertion_index_follows_the_logical_offset)"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test virtualizing_stack_panel --test virtualizing_panels --test items_wrap_grid --test item_container_generator --test scroll_viewer"
        status: pass
      - kind: integration
        ref: "cargo clippy -p uno-element --all-targets -- -D warnings"
        status: pass
      - kind: integration
        ref: "cargo xtask stub-gate && cargo xtask core-purity"
        status: pass
    human_judgment: false

duration: 50 min
completed: 2026-12-19
---

# Phase 07 Plan 29: VirtualizingStackPanel on OrientedVirtualizingPanel Summary

**WinUI's legacy ItemContainerGenerator-driven VirtualizingStackPanel and OrientedVirtualizingPanel base: logical IScrollInfo scrolling hosted by ScrollContentPresenter/ScrollViewer, Standard/Recycling container generation with a 200 px precache window, collection changes, BringIndexIntoView and CleanUpVirtualizedItemEvent.**

## Performance

- **Duration:** about 50 min
- **Completed:** 2026-12-19T14:42Z
- **Tasks:** 3
- **Files modified:** 10 (3 created)

## Accomplishments

- `oriented_virtualizing_panel.rs` (new): the `OrientedVirtualizingPanel` base (TypeIndex 390, registered in `virtualization::vtables()`): `IScrollInfo` (Line/Page/MouseWheel up/down/left/right, SetHorizontal/VerticalOffset, Can*Scroll, Extent/Viewport/Offsets/ScrollOwner, MakeVisible), the generator-driven container loop (`IndexToGeneratorPositionForStart`, `InsertContainer`, `AddContainerFromGenerator`, `GeneratePreviousChild`, `GeneratePreviousItems`/`FillRemainingSpace`), scroll data (`ComputeIndexOfFirstVisibleItem`, `ComputeLogicalExtent`, `UpdateLogicalScrollData`, `SetAndVerifyScrollingData`, pixel/logical translation), cleanup and recycling (`CleanupContainers`, `CleanupRange`, `NotifyCleanupItem`, `AdjustCacheWindow`, `CollectRecycledContainers`, `ArrangeExtraContainers`) and collection changes (`OnItemsChanged` add/remove/replace/reset, `RemoveChildRange`).
- `virtualizing_stack_panel.rs` (new): `VirtualizingStackPanel` (TypeIndex 474, registered): `MeasureOverride`/`ArrangeOverride` with WinUI's forward loop, 200 px precache trail, backward fill and post-first-arrange buffer fill (`SetFillBuffersTimer`), `SetVirtualizationState` (the attached `VirtualizationMode`, default Recycling), `OnPropertyChanged2` (Orientation, AreScrollSnapPointsRegular), `CleanUpVirtualizedItemEvent` (cancel keeps the container), `ScrollIntoView`/`CorrectOffsetForScrollIntoView`, `IsLayoutBoundary`/`ComputeLayoutBoundary`, `GetClosestElementInfo`/`GetInsertionIndex` and `BringIndexIntoView`.
- `ScrollContentPresenter`/`ScrollViewer` host an `IScrollInfo` provider: the presenter detects an `OrientedVirtualizingPanel` (directly, through an `ItemsPresenter`, or through an `ItemsControl` whose template child is materialized via `apply_template`), measures the content with the real available size and arranges at the origin, and the ScrollViewer reads extent/viewport/offsets in logical units and publishes the provider's computed offsets.
- `tests/virtualizing_stack_panel.rs` (new): 10 tests — tracer, logical scrolling methods, Standard scrolling, Recycling reuse with a bounded pool, cancelled cleanup, horizontal orientation, collection changes (insert/remove/replace/reset), `ComputeLayoutBoundary` vs Uno, `BringIndexIntoView`, insertion index.

## Task Commits

1. **Task 1 (tracer): VirtualizingStackPanel generation on OrientedVirtualizingPanel** - `efcf100` (feat). Tracer gate: `<verify>` (`virtualizing_stack_panel`, `stub-gate`, `core-purity`) re-run after the commit and passed before Task 2 (auto mode).
2. **Task 2: Logical scrolling and recycling** - `eb1ca4a` (feat)
3. **Task 3: Collection changes, ComputeLayoutBoundary cross-check** - `2f64f42` (feat)

## Verification

- `cargo test -p uno-element --test virtualizing_stack_panel`: 10 passed (`--list` 10; acceptance needed 9)
- `cargo test -p uno-element --test virtualizing_panels --test items_wrap_grid --test item_container_generator --test scroll_viewer`: 25 + 9 + 16 + 57 passed
- `cargo test -p uno-element`: every test binary passed
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0
- Acceptance greps: `OrientedVirtualizingPanel_Partial.cpp` (2) and `VirtualizingStackPanel_Partial.cpp` (1) in the module headers; `fn make_visible`/`fn line_down`/`fn page_down` (6 matches)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] AddContainerFromGenerator inserts a realized container not yet in the tree**
- **Found during:** Task 3 (collection changes)
- **Issue:** WinUI's `AddContainerFromGenerator` (`OrientedVirtualizingPanel_Partial.cpp:1488-1537`) assumes a `!newlyRealized` Standard-mode container already sits in the visual tree. After `OnItemsReplace`, the generator has created a new container for the replaced item and `RemoveChildRange` has removed the old child, so the new container was never added — the replaced item had no visual container.
- **Fix:** in Standard mode, if the realized container is not at `Children[childIndex]`, insert it there (`insert_new_container`) before preparing it.
- **Files modified:** `crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs`
- **Verification:** `collection_changes_while_virtualised_keep_the_window_consistent` (replace step) passes
- **Committed in:** `2f64f42` (Task 3 commit)

**2. [Rule 3 - Blocking] ScrollContentPresenter had no IScrollInfo hookup and the ItemsPresenter was not materialized**
- **Found during:** Task 1 (tracer) and Task 2 (scrolling)
- **Issue:** The port's `ScrollContentPresenter` is always the scroll client, and the `ItemsControl`'s `ItemsPresenter` is only created during its first measure. Without a provider hookup, the first measure passed an infinite height and VSP realized all 1,000 items (and in Recycling mode those containers stayed in `Children`); after the provider was hooked, the ScrollViewer's offset properties did not follow the panel's logical offset because only the panel is measure-dirty.
- **Fix:** added `scroll_info_provider`/`hook_scroll_info_provider`/`sync_state_from_provider` to `scroll_content_presenter.rs` (materializing the control's template child via `Control::apply_template`, mirroring WinUI's `HookupScrollingComponents` `InvokeApplyTemplate`), provider branches in `scroll_content_presenter_managed.rs` (`apply_offsets`, `updated`, `update`, wheel forwarding) and `scroll_viewer.rs` (`update_dimension_properties` reads the provider's extent/viewport/offsets, `publish_provider_offsets`), and `on_scroll_change` publishes offsets on every scroll-data change.
- **Files modified:** `crates/uno-element/src/scroll_content_presenter.rs`, `crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs`, `crates/uno-element/src/scrolling/scroll_viewer.rs`, `crates/uno-element/src/content_presenter.rs` (measure/arrange made `pub(crate)`), `crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs`
- **Verification:** tracer, Standard/Recycling scrolling, horizontal scrolling and all 57 `scroll_viewer` tests pass
- **Committed in:** `efcf100` (Task 1) and `eb1ca4a` (Task 2)

**3. [Rule 3 - Blocking] Files outside `files_modified`**
- `virtualizing_panel.rs` (subclass state slot `set_vp_subclass`/`vp_subclass`/`vp_subclass_mut`/`take_vp_subclass`, `drain_virtualizing_panel_class_data` made `pub(crate)`), `content_presenter.rs` (measure/arrange made `pub(crate)`), `mod.rs` and `lib.rs` (modules, vtable registration, exports). Committed in `efcf100`.

**4. T-07-35 / T-07-SC mitigations.** Generation is bounded by the viewport fill plus the 200 px precache window and by `items_count`; `Translate*PixelDeltaToOffset` guards a zero item dimension (no infinite loop); no borrow is held across generator/child/app callouts (state snapshots in locals, ADR 0003); cancelled cleanups are bounded by WinUI's cleanup rules; no packages installed.

**Total deviations:** 3 auto-fixed (1 bug, 2 blocking) plus threat-model guards.
**Impact on plan:** all tasks delivered; the presenter hookup is the minimal WinUI-faithful path needed to host the legacy IScrollInfo panel and leaves ModernCollectionBasePanel/ItemsStackPanel behavior unchanged.

## Known Limitations (recorded in file headers)

- DirectManipulation zoom, layout transitions (`SetIsEntering`, `CancelTransition`, `IsLocationValid`) and the `OffsetMemento` translation cache are not ported; `Translate*PixelDeltaToOffset` computes the same result every time.
- Snap-point change notifications (`HorizontalSnapPointsChanged`/`VerticalSnapPointsChanged`) are not in the API model, so `NotifySnapPointsChanges` is a no-op; `AreScrollSnapPointsRegular` and the property exist, the snap-point getters are not exposed.
- `IsContainerDragDropOwner` (ListViewBase) has no caller until ListViewBase lands (08-04); grouping is 08-04.

## Threat Flags

None. T-07-35 (generation bounded by viewport fill and cancelled-cleanup rules; no borrow across callouts) and T-07-SC (no packages installed) are mitigated and tested.

## Self-Check: PASSED

- Created files exist: `crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs`, `crates/uno-element/src/virtualization/virtualizing_stack_panel.rs`, `crates/uno-element/tests/virtualizing_stack_panel.rs`
- Commits `efcf100`, `eb1ca4a`, `2f64f42` are ancestors of HEAD; `git rev-list --count 5e26989..HEAD` = 3
- Acceptance: `grep -c 'fn make_visible\|fn line_down\|fn page_down'` = 6; `cargo test -- --list` = 10 tests
