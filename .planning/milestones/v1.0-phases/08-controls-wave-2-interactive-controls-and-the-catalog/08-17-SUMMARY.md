---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 17
subsystem: controls
tags: [tabview, tabs, automation-peers, template-contracts, uno-floating]
status: complete

requires:
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: 08-01 TabView/TabViewItem/TabViewListView/TabViewItemTemplateSettings API-model types and the tabs family registry
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: ItemsControl container generation, ItemContainerGenerator, automation peer base and patterns
provides:
  - TabView, TabViewItem, TabViewItemTemplateSettings and TabViewListView (tabs family, CTRL-03)
  - TabViewAutomationPeer (Selection) and TabViewItemAutomationPeer (SelectionItem + Invoke) (CTRL-04, SC4)
  - Fluent TabView/TabViewItem template contracts and 24 tab_view tests including 6 ported Given_TabView rows
affects: [08-18, 08-19, 08-20, 08-21]

actuals:
  tokens: 47310
  tasks: 3
  commits: 3
plan_head_before: 9612b0a9978748f1b854ffae36ea07f251b027b2
plan_head_after: 5222d36e147be1be05244291c64740d64d5ca4a3

tech-stack:
  added: []
  patterns:
    - "Wave-2 controls chain vtables to the nearest implemented model base (ContentControl/ItemsControl/FrameworkElementAutomationPeer) until the ListView/ListViewItem wave lands"
    - "Drag reorder driven from TabViewListView pointer handlers with pointer capture; tear-out events raised as typed args only"
    - "SelectionItem pattern provider added to automation/uia_pattern_provider.rs"

key-files:
  created:
    - crates/uno-element/src/tabs/tab_view.rs
    - crates/uno-element/src/tabs/tab_view_item.rs
    - crates/uno-element/src/tabs/tab_view_item_template_settings.rs
    - crates/uno-element/src/tabs/tab_view_list_view.rs
    - crates/uno-element/src/tabs/tab_view_automation_peer.rs
    - crates/uno-element/src/tabs/tab_view_item_automation_peer.rs
    - crates/uno-element/tests/tab_view.rs
    - crates/uno-theme-fluent/tests/contract/TabView.json
    - crates/uno-theme-fluent/tests/contract/TabViewItem.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TabView.cs.json
  modified:
    - crates/uno-element/src/tabs/mod.rs
    - crates/uno-element/src/automation/uia_pattern_provider.rs

key-decisions:
  - "TabViewItem/TabViewListView chain to ContentControl/ItemsControl and both peers to FrameworkElementAutomationPeer because ListViewItem/ListView/ListViewItemAutomationPeer land in 08-07 (wave 5)"
  - "TabViewItemTemplateSettings implements the model's IconElement/TabGeometry (TabView.idl), not the plan's stale IconOpacity/IconBrush wording"
  - "TabViewItemAutomationPeer exposes SelectionItem and Invoke per the plan truth (WinUI 1.6 reports SelectionItem/Drag); Invoke selects the tab"
  - "Keyboard Left/Right select tabs per plan Task 2 truth; WinUI's focus-order MoveFocus through close buttons is not ported (tracker row n/a)"
  - "TabViewTabDragStartingEventArgs.Data stays Null until a DataPackage type exists; drag/reorder works and tear-out args are typed only (no OS window)"

patterns-established:
  - "Family module <family>/<control>_automation_peer.rs with on_create_automation_peer returning FrameworkElementAutomationPeer::create_with_vtable"
  - "TabViewListView mirrors TabItems into the list view's Items when TabItemsSource is null and binds ItemsSource otherwise"

requirements-completed: [CTRL-03, CTRL-04]

coverage:
  - id: D1
    description: "TabView tabs list, selection (SelectedIndex/SelectedItem/SelectionChanged/click), content presenter, add button and close-request flow"
    requirement: CTRL-03
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#when_first_item_unselected"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#selected_index_selects_and_updates_the_content_presenter"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#add_button_click_raises_add_tab_button_click"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#close_button_raises_tab_close_requested_and_item_close_requested"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#when_tab_removed"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#tab_items_source_mirrors_into_tab_items_and_generates_containers"
        status: pass
    human_judgment: false
  - id: D2
    description: "TabViewItem Header/IconSource/IsClosable/IsSelected, TabViewItemTemplateSettings (IconElement, TabGeometry), close button states"
    requirement: CTRL-03
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#when_items_should_show_header"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#close_button_overlay_mode_controls_the_close_button_state"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#item_template_settings_exposes_icon_element_and_geometry"
        status: pass
    human_judgment: false
  - id: D3
    description: "Drag reorder with TabDragStarting/TabDragCompleted/TabDroppedOutside, tear-out typed args, keyboard Left/Right/Home/End/Ctrl+Tab/Delete, TabWidthMode sizing"
    requirement: CTRL-03
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#when_tab_dragged_then_item_tracks_drag"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#cancelled_tab_drag_does_not_reorder_or_track"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#drag_released_outside_raises_tab_dropped_outside"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#keyboard_left_right_home_end_select_tabs"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#ctrl_tab_cycles_and_delete_closes_selected_tab"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#tab_width_mode_equal_sizes_tabs_and_other_modes_clear_the_width"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#tear_out_events_raise_typed_args_without_opening_a_window"
        status: pass
    human_judgment: false
  - id: D4
    description: "TabViewAutomationPeer Selection and TabViewItemAutomationPeer SelectionItem + Invoke patterns"
    requirement: CTRL-04
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#tab_view_and_item_peers_report_their_patterns"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#tab_view_peer_selection_and_item_peer_invoke_and_selection_item"
        status: pass
    human_judgment: false
  - id: D5
    description: "TabView and TabViewItem Fluent template contracts"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "cargo test -p uno-theme-fluent --test template_contract"
        status: pass
      - kind: other
        ref: "cargo xtask template-contract --check"
        status: pass
    human_judgment: false
  - id: D6
    description: "Ported Given_TabView rows, peer assertions and captured inventory"
    requirement: CTRL-04
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#when_leading_item_removed"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check"
        status: pass
    human_judgment: false

duration: ~50 min
completed: 2026-12-19
status: complete
---

# Phase 8 Plan 17: TabView and TabViewItem Summary

**TabView, TabViewItem, TabViewItemTemplateSettings and TabViewListView with tabs list, selection, add/close, drag reorder, keyboard, Selection/SelectionItem/Invoke peers, Fluent template contracts and 6 ported Given_TabView rows.**

## Performance

- **Duration:** ~50 min
- **Started:** 2026-12-19T17:18:00Z (approx.)
- **Completed:** 2026-12-19T18:07:42Z
- **Tasks:** 3
- **Files modified:** 12 (10 created, 2 modified)

## Accomplishments

- `tabs/` family: `TabView`, `TabViewItem`, `TabViewItemTemplateSettings`, `TabViewListView`, both automation peers and the sorted family vtable registry; TabView/TabViewItem contracts pass the data-driven Fluent template-contract suite.
- Selection, content presenter, add button, close-request events, TabItemsSource mirroring and container generation through the Phase 7 ItemsControl generator.
- Drag reorder from the tab strip (`TabDragStarting` cancellable, `TabDragCompleted`, `TabDroppedOutside`, typed tear-out args only), keyboard Left/Right/Home/End/Ctrl+Tab/Ctrl+Shift+Tab/Delete/Ctrl+F4, close-button overlay states and TabWidthMode sizing.
- 24 tests in `crates/uno-element/tests/tab_view.rs`, including 6 ported `Given_TabView` rows; `tracking/upstream-tests/.../Given_TabView.cs.json` captured with 6 ported and 7 grounded `n/a` dispositions.

## Task Commits

1. **Task 1: TabView and TabViewItem tracer** - `7b2649a` (feat)
2. **Task 2: Drag reorder, tear-out args, keyboard, sizing** - `f695cbc` (feat)
3. **Task 3: Remaining ported rows, peers and inventory** - `5222d36` (test)

**Plan metadata:** committed with this SUMMARY (docs: complete TabView plan)

## Files Created/Modified

- `crates/uno-element/src/tabs/tab_view.rs` - TabView control, event args, selection, keyboard, sizing, tear-out event surface
- `crates/uno-element/src/tabs/tab_view_item.rs` - TabViewItem control, template parts, states, pointer selection
- `crates/uno-element/src/tabs/tab_view_item_template_settings.rs` - TabViewItemTemplateSettings
- `crates/uno-element/src/tabs/tab_view_list_view.rs` - TabViewListView, container overrides, drag reorder
- `crates/uno-element/src/tabs/tab_view_automation_peer.rs` - TabViewAutomationPeer (Selection)
- `crates/uno-element/src/tabs/tab_view_item_automation_peer.rs` - TabViewItemAutomationPeer (SelectionItem, Invoke)
- `crates/uno-element/src/tabs/mod.rs` - family module and sorted `vtables()`
- `crates/uno-element/src/automation/uia_pattern_provider.rs` - added SelectionItem pattern provider
- `crates/uno-element/tests/tab_view.rs` - 24 tests
- `crates/uno-theme-fluent/tests/contract/TabView.json`, `TabViewItem.json` - Fluent template contracts
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TabView.cs.json` - captured inventory

## Decisions Made

- Wave-2 base chaining: `TabViewItem -> ContentControl`, `TabViewListView -> ItemsControl`, both peers -> `FrameworkElementAutomationPeer`, because `ListView`/`ListViewItem`/`ListViewItemAutomationPeer` land in 08-07 (wave 5). Model assignability still reports the true WinUI bases.
- `TabViewItemTemplateSettings` implements `IconElement` and `TabGeometry` from `TabView.idl` (the plan's must-have text names `IconOpacity`/`IconBrush`, which are not in the pinned API model).
- `TabViewItemAutomationPeer` exposes SelectionItem and Invoke as the plan's CTRL-04 truth requires; WinUI 1.6 reports SelectionItem and Drag. Invoke selects the tab.
- Left/Right select tabs per plan Task 2 truth; WinUI's focus-order MoveFocus through close buttons is not ported (tracker row `n/a`).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Added the SelectionItem UIA pattern provider**
- **Found during:** Task 1
- **Issue:** `automation/uia_pattern_provider.rs` had no `ISelectionItemProvider` table, so `TabViewItemAutomationPeer` could not report SelectionItem as CTRL-04/SC4 requires.
- **Fix:** Added `SelectionItemProviderFns`, `PATTERN_SELECTION_ITEM`, the `selection_item` wrappers and the `PatternProviders.selection_item` slot.
- **Files modified:** `crates/uno-element/src/automation/uia_pattern_provider.rs`
- **Verification:** peer pattern tests in `tests/tab_view.rs`; clippy clean.
- **Committed in:** `7b2649a`

**2. [Rule 1 - Bug] `--extract` cannot read controls/dev blobs**
- **Found during:** Task 1
- **Issue:** `cargo xtask template-contract --extract TabView` only reads `src/dxaml/xcp/dxaml/lib/*_Partial.cpp`; these controls live under `src/controls/dev/TabView/`.
- **Fix:** Curated both contract JSONs by hand from the pinned `controls/dev` C++ and Uno's Fluent `TabView.xaml`, with a cite on every entry.
- **Verification:** `cargo test -p uno-theme-fluent --test template_contract` and `cargo xtask template-contract --check` pass.
- **Committed in:** `7b2649a`

**3. [Rule 1 - Bug] `x:Load="False"` parts are ElementStubs**
- **Found during:** Task 1 contract run
- **Issue:** `SelectedBackgroundPath` and `TabDragVisualContainer` are `ElementStub` placeholders in the pinned Fluent template, so they cannot be listed as contract parts until materialized (TMPL-06).
- **Fix:** Removed them from `TabViewItem.json` parts and noted why.
- **Committed in:** `7b2649a`

**4. [Rule 3 - Blocking] TabWidthMode.Equal needed a measure pass**
- **Found during:** Task 2
- **Issue:** Equal widths were computed in `OnApplyTemplate` before any available width existed, leaving the items' own widths.
- **Fix:** Added `TabView`'s `measure_override` to recompute widths on a changed available width (Uno `MeasureOverride`).
- **Committed in:** `f695cbc`

---

**Total deviations:** 4 auto-fixed (2 Rule 1, 1 Rule 2, 1 Rule 3)
**Impact on plan:** All needed for the CTRL-04 gate and faithful sizing; no scope creep.

## Known Stubs

- `TabViewTabDragStartingEventArgs.Data` is `Value::Null`: `Windows.ApplicationModel.DataTransfer.DataPackage` has no Rust implementation yet. Drag reorder and the typed args are complete; add the payload when `DataPackage` lands (Phase 6 APP-05 clipboard work).

## Issues Encountered

- `grep -c 'pub struct TabView\|pub struct TabViewItem'` counts every `TabView*` struct line (12 + 1), not 2; both required structs exist in their planned files.
- The full `cargo xtask port-status --check` (workspace tests) passed with exit 0.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- TabView family complete for the catalog's TabView page (08-19/08-20) and for `NavigationView` parity work.
- Note for 08-07 (selectors, wave 5): re-chain `TabViewItem`/`TabViewListView`/peers to `ListViewItem`/`ListView`/`ListViewItemAutomationPeer` when those vtables land.
- `automation/uia_pattern_provider.rs` gained the SelectionItem pattern provider; sibling plans adding SelectionItem peers (08-02, 08-09, 08-16) should reuse it rather than re-add it.

---
*Phase: 08-controls-wave-2-interactive-controls-and-the-catalog*
*Completed: 2026-12-19*

## Self-Check: PASSED

- All created files exist on disk; all three task commits are ancestors of HEAD (`7b2649a`, `f695cbc`, `5222d36`).
