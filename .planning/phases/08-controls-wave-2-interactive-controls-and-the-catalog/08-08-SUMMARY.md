---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 08
subsystem: uno-element selectors / virtualization
tags: [flipview, selector, grouping, collectionviewsource, modern-collection-base-panel, sticky-headers, reorder, container-content-changing, automation-peer, template-contract, CTRL-02, CTRL-04]
status: complete

requires:
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: 08-07 Selector/SelectorItem/ListViewBase/ListView/GridView and selector peers
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: ModernCollectionBasePanel/ItemsStackPanel (07-26/07-41), ScrollViewer direct-manipulation seam (07-40), contract suite (07-02), D-23 deferral
provides:
  - FlipView/FlipViewItem with buttons, wheel, keyboard, touch swipe, fix-offset timer and FlipView/FlipViewItem automation peers
  - FlipView Fluent template contract
  - MCBP ListViewBase carry-over modules (interaction/reorder, sticky headers, ContainerContentChanging)
  - CollectionViewSource with grouped View and ListViewBase grouping data/GroupStyle APIs
affects: [08-09, 08-17, 08-19, 08-20]

actuals:
  tokens: 43000
  tasks: 3
  commits: 3
plan_head_before: 4f5f956218c321ef454fdf6f549a0743fa4605be
plan_head_after: 261e75cc9c7e5bbf3bc27b3740f60809a505b321

tech-stack:
  added: []
  patterns:
    - "FlipView state in a thread-local registry keyed by control identity with a link id as handler/timer ctx (Selector pattern); state copied out before any ScrollViewer call or SelectedIndex write"
    - "FlipView OnItemsChanged split around the base: the ItemsControlOverrides.on_items_changed slot records the index before Selector revalidates, a later-registered Items observer applies WinUI's post-base logic"
    - "Swipe = ScrollingHost touch manipulation + final ViewChanged -> SelectedIndex from offset/viewport -> SetOffsetToSelectedIndex snap"
    - "Sticky header offsets applied as a module-owned TranslateTransform after each MCBP arrange"
    - "ContainerContentChanging phases queued and run on a Low-priority run_async tick in ContainerContentChangingIterator order"

key-files:
  created:
    - crates/uno-element/src/selectors/flip_view.rs
    - crates/uno-element/src/selectors/flip_view_item.rs
    - crates/uno-element/src/selectors/flip_view_automation_peer.rs
    - crates/uno-element/src/selectors/collection_view_source.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_interaction.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_sticky_headers.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_container_content_changing.rs
    - crates/uno-theme-fluent/tests/contract/FlipView.json
    - tracking/deviations/08-08-mcbp-listview-only-files.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_FlipView.cs.json
  modified:
    - crates/uno-element/src/selectors/mod.rs
    - crates/uno-element/src/selectors/list_view_base.rs
    - crates/uno-element/src/virtualization/mod.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel.rs
    - crates/uno-element/tests/selectors.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/ItemsControlTests/Given_ItemsControl.cs.json
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/deferred-items.md

key-decisions:
  - "FlipView follows WinUI's OnItemsChanged (removing the selected last item keeps the previous index clamped) rather than Uno's (resets to 0); Given_FlipView When_Flipview_Items_Modified is n/a (excluded on NativeWinUI) and the WinUI behaviour has its own test"
  - "MCBP Interaction module carries Interaction_Partial keyboard targets plus ListViewBase ReorderItemsTo/OnKeyboardReorder and ICTCP NotifyOfItemsReordered; pointer drag-and-drop reorder needs a DnD service (v2 TREE-10)"
  - "Arrow navigation targets come from realised container bounds (the port's layout strategies have no GetTargetIndexFromNavigationAction)"
  - "CollectionViewSource registered in the selectors family slice (484, sorted last) and accepted directly as ItemsSource (Uno form); ItemsPath set as a string because PropertyPath is not ported"
  - "Grouped header container realisation inside MCBP is deferred (group cache / grouped GenerateElements not ported); grouping data, GroupStyle and sticky headers are in place"

requirements-completed: [CTRL-02, CTRL-04]

estimate:
  tokens: 130000

coverage:
  - id: D1
    description: "FlipView selection, buttons, keyboard, wheel, touch swipe/flick and Selection peer (CTRL-02, SC4)"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#flip_view::tracer_flip_view_navigates_by_buttons_keyboard_swipe_and_reports_selection"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#flip_view::when_scroll_wheel"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#flip_view::when_touch_flick_then_flip_one_item"
        status: pass
    human_judgment: false
  - id: D2
    description: "MCBP D-23 carry-over: reorder, navigation targets, sticky headers, ContainerContentChanging"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#mcbp_list_view_base::keyboard_reorder_moves_the_item_and_raises_the_reorder_notification"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#mcbp_list_view_base::grouped_headers_stick_and_unstick"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#mcbp_list_view_base::container_content_changing_fires_with_phase_and_index"
        status: pass
    human_judgment: false
  - id: D3
    description: "Grouping over CollectionViewSource with GroupStyle and group-aware selection/keyboard"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#grouping::list_view_groups_from_a_grouped_collection_view_source"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#grouping::when_grouped_collection_view_source"
        status: pass
    human_judgment: false
  - id: D4
    description: "FlipView template contract and ported rows; awaiting:08-08 rows resolved"
    requirement: CTRL-04
    verification:
      - kind: other
        ref: "cargo test -p uno-theme-fluent --test template_contract && cargo xtask template-contract --check"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 08-08 --test-log target/p8-08-08/test.log"
        status: pass
    human_judgment: false
---

# Phase 8 Plan 08: FlipView, grouping and the MCBP ListViewBase carry-over Summary

**FlipView/FlipViewItem with button, keyboard, wheel and touch-swipe navigation through the ScrollingHost and a Selection peer; the Phase 7 D-23 ModernCollectionBasePanel modules (keyboard reorder, navigation targets, sticky headers, ContainerContentChanging); and CollectionViewSource-based grouping for ListViewBase. Panel-side group header realisation is deferred.**

## Accomplishments

- **FlipView (Task 1, tracer).** `selectors/flip_view.rs` ports FlipView_Partial.cpp. It selects the first item when items arrive and implements MoveNext/MovePrevious. The four navigation button parts get Click and pointer-enter/exit handlers and default automation names, and their visibility follows the index, count and orientation. Mouse movement shows them, a 3 s fade timer hides them, and touch hides them at once. The wheel flips once per direction change or per pause longer than 200 ms. `OnScrollViewerViewChanged` turns a final view change into a SelectedIndex, so a touch swipe on the ScrollViewer flips one item and snaps. `SetOffsetToSelectedIndex` uses item offsets on a virtualizing host and pixel offsets otherwise; it also handles the fix-offset timer, `UseTouchAnimationsForAllNavigation` (adjacent changes animate) and `OnItemsChanged`. `flip_view_item.rs` adds `OnKeyDown`, which handles Left/Right/Up/Down/Home/End/PageUp/PageDown, swaps Left/Right for right-to-left flow and clamps the index. `flip_view_automation_peer.rs` reports class `FlipView`, control type 41, and children made of the prev/next buttons plus the selected item. FlipViewItem's peer reports SelectionItem. `contract/FlipView.json` covers ScrollingHost and the four buttons, and it passes against the real Fluent template.
- **MCBP carry-over (Task 2).** `modern_collection_base_panel_interaction.rs` ports `SupportsKeyNavigationAction` and `GetTargetIndexFromNavigationAction` (First/Last, page navigation, and arrows with a no-wrap check). It also ports `ReorderItemsTo`, which works on ItemsSource or Items, keeps the selection, tracks an index and rejects indices outside the collection with a typed `ReorderError`. `OnKeyboardReorder` is gated on `CanReorderItems`. `NotifyOfItemsReordered` feeds the Single/MultipleReorderList transition context. `modern_collection_base_panel_sticky_headers.rs` ports `ConfigureStickyHeader`, `UpdateStickyHeaders`, `GetStickyHeaderPositionY`, `CoerceStickyHeaderOffsets` and `RemoveStickyHeader(s)`, and runs after every MCBP arrange. `modern_collection_base_panel_container_content_changing.rs` ports the iterator order and raises ContainerContentChanging: phase 0 on prepare, `InRecycleQueue` on clear, and `RegisterUpdateCallback` phases on the next dispatcher tick. These modules are wired into the ListViewBase prepare/clear overrides.
- **Grouping (Task 3).** `selectors/collection_view_source.rs` adds Source, IsSourceGrouped, ItemsPath and View. The View flattens the groups, and `groups` exposes CollectionGroups. The view tracks the source and every group collection. In ListViewBase, `IsGrouping` follows a grouped source (a CVS or its View). Group APIs cover `groups`, `group_index_from_item_index`, `group_style_for_group`, `is_group_header_visible` (HidesIfEmpty) and `configure_group_header` (sticky headers). Selection and keyboard work across groups.
- **Tracker.** Created `Given_FlipView.cs.json`: 8 rows ported and 4 n/a with reasons taken from the test bodies. The 2 `awaiting:08-08` rows in Given_ItemsControl are now ported. `port-status --check --closed-phase 08-08` passes.

## Verification

| Gate | Result |
|------|--------|
| `cargo test -p uno-element --test selectors` | 56 passed |
| `cargo test -p uno-theme-fluent --test template_contract` | 9 passed |
| `cargo xtask template-contract --check` | contracts valid |
| `cargo clippy -p uno-element --all-targets -- -D warnings` | clean |
| `cargo xtask stub-gate`, `cargo xtask core-purity` | pass |
| `cargo xtask port-status --check --closed-phase 08-08 --test-log target/p8-08-08/test.log` | pass |
| `cargo test --workspace --no-fail-fast` (UNO_SKIA_LIB set) | all pass (226 suites) |

## Task Commits

1. Task 1: `15e25f9` feat(selectors): FlipView with navigation and peer (CTRL-02)
2. Task 2: `bccb35d` feat(virtualization): MCBP ListViewBase carry-over (CTRL-02)
3. Task 3: `261e75c` feat(selectors): grouping and FlipView completion (CTRL-02)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `port-status --capture` still aborts on the pre-existing `PropertyPathListener.cpp` citation**
- **Found during:** Task 3
- **Fix:** Wrote `Given_FlipView.cs.json` directly from the pinned blob (`15d23762…`) using the tracker schema, as 08-03 and 08-07 did. No unrelated file was changed.

**2. [Rule 2 - Missing functionality] No CollectionViewSource type existed**
- **Found during:** Task 3
- **Issue:** Grouping and the `awaiting:08-08` CollectionViewSource rows need CVS. The plan's file list did not include it.
- **Fix:** Added `selectors/collection_view_source.rs` and registered it in the selectors vtable slice at 484.

**3. [Rule 1 - Plan text vs upstream] The "drag reorder" and "ICTCP = ContainerContentChanging" labels**
- **Issue:** As the Phase 7 D-23 deviation records, Interaction_Partial is keyboard navigation and ICTCP is the transition context. Drag reorder lives in ListViewBase_Partial_Reorder.cpp.
- **Fix:** Interaction holds the keyboard targets plus ReorderItemsTo/OnKeyboardReorder and the ICTCP reorder notification. The CCC module holds the iterator and the event. Pointer drag-and-drop is not ported (no DnD service, v2 TREE-10).

**4. [Scope] Grouped header containers inside the MCBP layout**
- **Issue:** The plan assumed the panel can realise group header containers. The port's MCBP has no group cache, no grouped GenerateElements/ArrangeElements and no ListViewHeaderItem types (the 07 cache-manager notes record these as not ported).
- **Fix:** Delivered grouping data, GroupStyle, group-aware selection and keyboard, and the sticky-header module with a ListViewBase hook. Panel-side header realisation and `GroupStyleSelector` are recorded in `tracking/deviations/08-08-mcbp-listview-only-files.md` and `deferred-items.md`.

**5. [Scope] FlipView arrow targets and the sticky-header translation**
- Arrow navigation targets come from realised container bounds, not from the layout strategy. Sticky offsets are applied with a TranslateTransform rather than a compositor secondary-content relationship. Both are recorded in the deviation file.

## Known Stubs

None. Every new API does real work. The deferred grouped-header realisation is recorded as a deviation, not a stub.

## Notes for downstream plans

- `FlipView` (273) and `FlipViewItem` (274) are in `selectors::vtables()`. `CollectionViewSource` (484) is in the same slice.
- A FlipView template needs a `ScrollingHost` ScrollViewer with `MandatorySingle` snap points (the Fluent template has one) for a flick to move exactly one item.
- ComboBox (08-09) can follow FlipViewItem's pattern of adding a class KeyDown handler on top of `SelectorItem`.

## Self-Check: PASSED
