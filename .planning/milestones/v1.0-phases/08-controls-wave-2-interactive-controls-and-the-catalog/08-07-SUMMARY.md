---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 07
subsystem: uno-element selectors
tags: [selector, listbox, listview, gridview, selection, virtualization, automation-peer, template-contract, upstream-tests, CTRL-02, CTRL-04]
status: complete

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: ItemsControl IGeneratorHost (07-07), ItemContainerGenerator/VirtualizingPanel, ItemsStackPanel/ItemsWrapGrid (07-26/07-28), automation peer base and UIA pattern dispatch (07-01/07-15)
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: 08-01 selectors family registry and Phase 8 API model
provides:
  - Selector selection model (SelectedIndex/SelectedItem/SelectedValue/SelectedValuePath, SelectionChanged args, re-entrancy queue)
  - ListBox/ListBoxItem, ListViewBase, ListView/ListViewItem, GridView/GridViewItem, ListViewItemPresenter
  - Selector/ItemsControl/ListBox/ListViewBase/ListView/GridView and item automation peers with Selection, SelectionItem and ItemContainer patterns
  - Fluent template contracts for ListBoxItem, ListViewItem and GridViewItem
  - 33 tests in crates/uno-element/tests/selectors.rs; 8 captured inventories and 15 ported rows (all awaiting:08-07 rows resolved)
affects: [08-08, 08-09, 08-17, 08-19]

actuals:
  tokens: 132000
  tasks: 3
  commits: 3
plan_head_before: 9612b0a9978748f1b854ffae36ea07f251b027b2
plan_head_after: d43a7220dde9106327c10de92911b31ea3015156

tech-stack:
  added: []
  patterns:
    - "Selector selection state lives in a thread-local registry keyed by control identity (ItemsControlData owns ControlData::extra); no RefCell borrow is held across callbacks and re-entrant requests are queued"
    - "SelectorItem base holds pointer/focus handlers and the CommonStates/Selection/Focus/MultiSelect visual-state walk; item controls only add class, TemplateSettings and automation peer"
    - "ItemsControlOverrides tables on each selector vtable: get_container/is_own_container/prepare/clear; Selector's prepare matches selection by item value because the container is not yet in the control's entries"
    - "Automation peers implement Selection, SelectionItem and ItemContainer through PatternProviders tables; each vtable's table carries only its own pattern so lookup falls through the base chain"

key-files:
  created:
    - crates/uno-element/src/selectors/selector.rs
    - crates/uno-element/src/selectors/selector_item.rs
    - crates/uno-element/src/selectors/list_box.rs
    - crates/uno-element/src/selectors/list_box_item.rs
    - crates/uno-element/src/selectors/list_view_base.rs
    - crates/uno-element/src/selectors/list_view.rs
    - crates/uno-element/src/selectors/list_view_item.rs
    - crates/uno-element/src/selectors/grid_view.rs
    - crates/uno-element/src/selectors/grid_view_item.rs
    - crates/uno-element/src/selectors/list_view_item_presenter.rs
    - crates/uno-element/src/selectors/selector_automation_peer.rs
    - crates/uno-element/src/selectors/list_box_automation_peer.rs
    - crates/uno-element/src/selectors/list_view_base_automation_peer.rs
    - crates/uno-element/src/selectors/list_view_automation_peer.rs
    - crates/uno-element/src/selectors/grid_view_automation_peer.rs
    - crates/uno-element/tests/selectors.rs
    - crates/uno-theme-fluent/tests/contract/ListBoxItem.json
    - crates/uno-theme-fluent/tests/contract/ListViewItem.json
    - crates/uno-theme-fluent/tests/contract/GridViewItem.json
    - tracking/deviations/08-07-list-view-item-presenter-chrome.md
    - tracking/deviations/08-07-mcbp-container-mapping.md
  modified:
    - crates/uno-element/src/selector.rs
    - crates/uno-element/src/selectors/mod.rs
    - crates/uno-element/src/automation/uia_pattern_provider.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListBox.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListViewBase.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListViewBase_Items.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListViewBase.Measure.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListViewBaseItem.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_GridView_Items.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleListView.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_ListViewBaseAutomationPeer.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_VisualCollection.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentPresenter.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemsPresenter.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.TransformToVisual.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml_Automation/Given_AutomationPeerProviderTargets.cs.json

key-decisions:
  - "Selector's vtable stays in the shared activation::VTABLES at TypeIndex(401); crate::selector re-exports selectors::selector::Selector and the selection model lives in selectors/selector.rs"
  - "SelectorItem is a shared base (pointer/focus handlers + visual-state walk) rather than duplicating ListBoxItem/ListViewItem/GridViewItem behaviour"
  - "ListViewItemPresenter is implemented as a ContentPresenter subclass so the real Fluent ListViewItem/GridViewItem templates load and apply; its selection backplate chrome is not painted (deviation 08-07-list-view-item-presenter-chrome.md)"
  - "ListView/GridView install their ItemsStackPanel/ItemsWrapGrid default ItemsPanel at creation because the embedded corpus has no ListView/GridView style yet"
  - "ListViewBase container lookup uses the active host mapping (ModernCollectionBasePanel IItemContainerMapping for ItemsStackPanel/ItemsWrapGrid; ItemContainerGenerator for non-modern VirtualizingPanel hosts) (deviation 08-07-mcbp-container-mapping.md)"
  - "SelectionMode.None blocks selection changes; SingleSelectionFollowsFocus defaults false as in the API model"
  - "Auto-reverted out-of-range SelectedIndex writes through the internal setter and raises no SelectionChanged"

requirements-completed: [CTRL-02, CTRL-04]

estimate:
  tokens: 140000

coverage:
  - id: D1
    description: "Selector selection model: SelectedIndex/SelectedItem/SelectedValue/SelectedValuePath, SelectionChanged args, container IsSelected sync and out-of-range revert"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#tracer_list_box_selects_by_index_and_raises_selection_changed"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#when_selected_index_changed_then_container_is_selected_follows"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#list_box_selected_value_path_resolves_member"
        status: pass
    human_judgment: false
  - id: D2
    description: "ListBox/ListBoxItem pointer and keyboard selection, Single/Multiple/Extended modes and Fluent visual states"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#list_box_pointer_click_selects_item"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#list_box_keyboard_arrows_move_focus_and_space_selects"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#list_box_multiple_and_extended_selection_modes"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#list_box_item_visual_states_follow_pointer_and_selection"
        status: pass
    human_judgment: false
  - id: D3
    description: "ListViewBase virtualising container generation/recycling and ListView/GridView selection, ItemClick and keyboard"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#list_view_and_grid_view_default_panels"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#list_view_base_generates_containers_through_item_container_generator"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#list_view_base_recycles_containers_when_items_change"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#list_view_base_selection_modes_and_item_click"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#list_view_keyboard_space_and_ctrl_space"
        status: pass
    human_judgment: false
  - id: D4
    description: "Re-entrancy: SelectionChanged handlers mutating SelectedIndex/Items do not panic and leave a consistent selection"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#list_box_reentrant_selection_changed_queues_mutation"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#list_box_reentrant_items_mutation_in_handler_is_consistent"
        status: pass
    human_judgment: false
  - id: D5
    description: "Selector family automation peers report Selection, SelectionItem and ItemContainer patterns"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#list_box_automation_peer_reports_selection_pattern"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#list_view_peer_item_container_find_item_by_property"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/selectors.rs#when_list_view_children_are_resolved_then_provider_owners_are_distinct_containers"
        status: pass
    human_judgment: false
  - id: D6
    description: "ListBoxItem, ListViewItem and GridViewItem Fluent template contracts hold against the embedded corpus"
    requirement: CTRL-04
    verification:
      - kind: other
        ref: "cargo test -p uno-theme-fluent --test template_contract && cargo xtask template-contract --check"
        status: pass
    human_judgment: false
  - id: D7
    description: "All awaiting:08-07 tracker rows resolved; inventories captured; port-status --closed-phase 08-07 green"
    requirement: CTRL-04
    verification:
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 08-07 --test-log target/p8-08-07/test.log"
        status: pass
    human_judgment: false
---

# Phase 8 Plan 07: Selectors family (Selector, ListBox, ListViewBase, ListView, GridView) Summary

**Selector's selection model, ListBox/ListBoxItem, ListViewBase, ListView/ListViewItem and GridView/GridViewItem over the Phase 7 item generator and virtualising panels, with Selection/SelectionItem/ItemContainer automation peers, three Fluent template contracts and 15 ported Uno rows.**

## Accomplishments

- **Selector selection model (Task 1).** `selectors/selector.rs` ports `SelectedIndex`/`SelectedItem`/`SelectedValue`/`SelectedValuePath`/`IsSynchronizedWithCurrentItem` (true refused), `SelectionChanged` with `SelectionChangedEventArgs` (`AddedItems`/`RemovedItems`), out-of-range revert, pending item/index while items are empty, container `IsSelected` sync, `GetIsSelectionActive`, and a re-entrancy queue: a selection request made while `SelectionChanged` is raising is applied after the raise, with no borrow held across callbacks. The `Selector` vtable stays registered at `TypeIndex(401)` in the shared `VTABLES` through `crate::selector` re-exporting `selectors::selector::Selector`.
- **ListBox/ListBoxItem (Task 1).** `selectors/list_box.rs` implements `SelectionMode` Single/Multiple/Extended, `SelectedItems`, `SingleSelectionFollowsFocus`, `SelectAll`, pointer click selection, keyboard Enter/Space/Ctrl+A and navigation keys, and the `Disabled`/`Normal`/`Focused`/`Unfocused` states. `SelectorItem` (`selector_item.rs`) is the shared pointer/focus/right-tap base with the Fluent `ListBoxItem`/`ListViewItem` visual-state walks; `ListBoxItem` adds its class and peer. `ListBoxItem.json` contract holds against `DefaultListBoxItemStyle`.
- **ListViewBase, ListView, GridView (Task 2).** `selectors/list_view_base.rs` extends `Selector` with `ListViewSelectionMode` None/Single/Multiple/Extended, `SelectedItems`, `IsItemClickEnabled`/`ItemClick` (`ItemClickEventArgs`), `IsSwipeEnabled`/`CanDragItems`/`CanReorderItems`, `IsMultiSelectCheckBoxEnabled`, `SingleSelectionFollowsFocus`, `SelectAll`/`DeselectAll`, keyboard Space/Ctrl+Space/Shift+arrows/Ctrl+A and container overrides (`ListViewItem`/`GridViewItem`, `SelectorItem` own containers, prepare/clear). `ListView` and `GridView` install `ItemsStackPanel`/`ItemsWrapGrid` default panels and their peers; `ListViewItem`/`GridViewItem` carry `TemplateSettings` and peers. `ListViewItemPresenter` (a `ContentPresenter` subclass) lets the real Fluent `ListViewItem`/`GridViewItem` templates load and apply; both contracts pass.
- **Automation peers and re-entrancy tests (Task 3).** `ItemsControlAutomationPeer`/`SelectorAutomationPeer` implement Selection and ItemContainer; `ListBoxAutomationPeer`, `ListViewBaseAutomationPeer`, `ListViewAutomationPeer`, `GridViewAutomationPeer` and the four item peers implement SelectionItem. `uia_pattern_provider` gained `SelectionItem` (11) and `ItemContainer` (18) pattern tables. `tests/selectors.rs` has 33 tests: selection model, pointer/keyboard, modes, SelectedValuePath, pending selection, visual states, container generation/recycling, TransformToVisual, peers/patterns, re-entrancy and 15 ported Uno rows (including the 13 `awaiting:08-07` rows: 6 ported, 7 dispositioned `n/a` with body-grounded reasons).
- **Tracker.** Captured 8 new inventories (216 rows) and flipped all `awaiting:08-07` rows (0 remain); `port-status --check --closed-phase 08-07` is green against the full workspace test log.

## Verification

| Gate | Result |
|------|--------|
| `cargo test -p uno-element --test selectors` | 33 passed |
| `cargo test -p uno-theme-fluent --test template_contract` | 5 passed |
| `cargo xtask template-contract --check` | contracts valid |
| `cargo clippy -p uno-element --all-targets -- -D warnings` | clean |
| `cargo xtask stub-gate`, `cargo xtask core-purity` | pass |
| `cargo xtask port-status --check --closed-phase 08-07 --test-log target/p8-08-07/test.log` | pass |
| `cargo test --workspace --no-fail-fast` (UNO_SKIA_LIB set) | all pass (220 suites) |

## Task Commits

1. Task 1: `bfb3077` feat(selectors): Selector and ListBox with selection model (CTRL-02)
2. Task 2: `e5c2c77` feat(selectors): ListViewBase, ListView and GridView (CTRL-02)
3. Task 3: `d43a722` test(selectors): peers, re-entrancy and ported list rows (CTRL-04)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `port-status --capture` failed on a pre-existing citation**
- **Found during:** Task 3
- **Issue:** `cargo xtask port-status --capture` aborts on `crates/uno-binding/src/property_path_listener.rs` citing `winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPathListener.cpp`, which does not exist at the pinned commit — unrelated to this plan.
- **Fix:** Generated the 8 new inventories directly from the pinned Uno blobs (`git show 2644c82a6f:<path>`, blob id from `git rev-parse`) using the tracker's exact JSON schema and C# test-extraction rules, and dispositioned every row. No unrelated file touched.
- **Files modified:** 8 new `tracking/upstream-tests/.../*.json`.

**2. [Rule 1 - Bug] Plan's file list omitted the base vtable/peer files needed to compile**
- **Found during:** Task 1
- **Issue:** `Selector`'s vtable already lived in `crates/uno-element/src/selector.rs` (registered in the shared `VTABLES`); the plan listed `selectors/selector.rs` but not `selector.rs`. `SelectorItem` (the shared base), `ItemsControlAutomationPeer`/`SelectorAutomationPeer` and `ListViewItemPresenter` also had no file in the plan.
- **Fix:** `crate::selector` now re-exports `selectors::selector::Selector`; added `selectors/selector_item.rs`, `selectors/selector_automation_peer.rs` and `selectors/list_view_item_presenter.rs` (registered in `selectors/mod.rs`).
- **Files modified:** `crates/uno-element/src/selector.rs`, `crates/uno-element/src/selectors/{mod,selector_item,selector_automation_peer,list_view_item_presenter}.rs`.

**3. [Rule 1 - Bug] `template-contract --extract ListBoxItem` fails on the Uno corpus filename**
- **Found during:** Task 1
- **Issue:** The extractor expects `ListBoxItem_themeresources.xaml`; Uno's Fluent corpus has `ListBox_themeresources.xaml` (which defines `DefaultListBoxItemStyle`).
- **Fix:** Curated `ListBoxItem.json` from `ListBoxItem_Partial.cpp` literals and the actual Fluent template, citing both. `SelectedUnfocused` (duplicates `Selected`) and `SelectedPointerOver`/`SelectedPressed` (their `SystemControlHighlightListAccentMedium/HighBrush` resources are not defined in the corpus and resolve Null) are omitted from the contract states, with the reason recorded in the contract notes.

**4. [Rule 2 - Missing critical functionality] Automation pattern tables lacked SelectionItem and ItemContainer**
- **Found during:** Task 3
- **Issue:** `uia_pattern_provider` only had the ten Phase 7 patterns; selector item peers need SelectionItem (11) and the list peers need ItemContainer (18).
- **Fix:** Added `SelectionItemProviderFns` and `ItemContainerProviderFns`, their `PatternProviders` slots, `PATTERN_SELECTION_ITEM`/`PATTERN_ITEM_CONTAINER` constants, `provides` arms and dispatch modules.
- **Files modified:** `crates/uno-element/src/automation/uia_pattern_provider.rs`.

**5. [Rule 2 - Missing critical functionality] Fluent `ListViewItem`/`GridViewItem` templates root on an unimplemented `ListViewItemPresenter`**
- **Found during:** Task 2
- **Issue:** The embedded `DefaultListViewItemStyle`/`DefaultGridViewItemStyle` templates root on `ListViewItemPresenter` (API-model type 384, no vtable), so the templates could not apply and the contracts could not load.
- **Fix:** Added `selectors/list_view_item_presenter.rs` (a `ContentPresenter` subclass) and registered it. Its selection backplate chrome is not painted: recorded in `tracking/deviations/08-07-list-view-item-presenter-chrome.md` and the two contract notes.
- **Files modified:** `crates/uno-element/src/selectors/list_view_item_presenter.rs`, contracts.

**6. [Scope] Tracker files beyond the plan's list**
- **Found during:** Task 3
- **Issue:** The plan's `files_modified` listed 9 tracker files; the `awaiting:08-07` queue spanned 9 files / 13 rows, including `Given_ContentPresenter.cs.json`, `Given_ItemsPresenter.cs.json`, `Given_ScrollViewer.cs.json` and `Given_AutomationPeerProviderTargets.cs.json`, which were not listed. `port-status --closed-phase 08-07` fails on any remaining row.
- **Fix:** Flipped those rows too (`When_ListViewChildren_Are_Resolved_Then_ProviderOwners_Are_DistinctContainers` ported; the other three `n/a` with body-grounded reasons).
- **Files modified:** those four tracker files.

**7. [Scope] Commit grouping**
- **Found during:** Task 3
- **Issue:** All source files depend on each other at module level and `tests/selectors.rs` is one file covering all three tasks, so it could not be split per task without rewriting it three times.
- **Fix:** Commit 1 (Task 1) contains Selector/ListBox/ListBoxItem and their peers plus the `ListBoxItem` contract (with a task-1-only `mod.rs`); commit 2 (Task 2) contains ListViewBase/ListView/GridView/items, the ListView/GridView peers, `ListViewItemPresenter`, the `ListViewItem`/`GridViewItem` contracts and the two deviation files; commit 3 (Task 3) contains `tests/selectors.rs` and all tracker changes.

## Known Stubs

None. `ListViewItemPresenter` is a working `ContentPresenter` subclass that renders the item content and hosts the real Fluent template; its selection backplate chrome is a recorded behaviour deviation (`tracking/deviations/08-07-list-view-item-presenter-chrome.md`), not a stub. `ListViewBase.CanDragItems`/`CanReorderItems`/`IsSwipeEnabled` are stored properties (drag/drop and swipe are v2 TREE-10).

## Notes for downstream plans

- `Selector` remains in `activation::VTABLES` at 401; `ListBox` (329), `ListBoxItem` (330), `ListView` (331), `ListViewBase` (332, abstract), `ListViewItem` (335), `GridViewItemTemplateSettings` (379), `ListViewItemPresenter` (384), `ListViewItemTemplateSettings` (387) and `GridView` (282), `GridViewItem` (284) are registered in `selectors::vtables()`. `SelectorItem` (402) is base-only.
- `ComboBox` (08-09) and `FlipView` (08-08) can build on `Selector`/`SelectorItem`; `SelectorItem`'s `change_visual_state` branches on `ListViewItem`/`GridViewItem` for the list-item state names, so `ComboBoxItem` should override or add its own states.
- `ListView`/`GridView` have no Fluent control style in the embedded corpus yet; the default `ItemsPanel` is installed at creation. If a corpus style lands later, move the default there.

## Self-Check: PASSED
