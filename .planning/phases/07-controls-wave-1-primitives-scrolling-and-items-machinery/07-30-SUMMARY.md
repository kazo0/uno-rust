---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 30
subsystem: uno-element repeater / scrolling / automation
tags: [repeater, items-repeater, scroll-viewer, anchoring, phasing, automation-peer, tab-order, upstream-tests, LAYT-04, A11Y-01, CTRL-04]
status: complete

requires:
  - phase: 07-31
    provides: ViewportManagerWithPlatformFeatures, StackLayout/UniformGridLayout/FlowLayout
  - phase: 07-25
    provides: ScrollViewer IScrollAnchorProvider (register/unregister candidate, CurrentAnchor, AnchorRequested)
  - phase: 07-15
    provides: automation peer base, FrameworkElementAutomationPeer
  - phase: 07-11
    provides: composition_target::register_phased_work
  - phase: 07-39
    provides: TransitionManager
provides:
  - ItemsRepeater scroll anchoring path (SuggestedAnchor -> CurrentAnchor, CanBeScrollAnchor registration with the nearest provider, live-tree enter/leave registration, Loaded/Unloaded scroller resets)
  - ItemsRepeaterScrollHost (public), Phaser + BuildTreeScheduler on pump time, RepeaterAutomationPeer (public), ChildrenInTabFocusOrderIterable + GetChildrenInTabFocusOrder vtable slot
  - tracking/deviations/07-30-build-tree-budget-on-pump-time.md
  - 10 new repeater upstream test inventories and 57 tests in tests/items_repeater_scroll.rs
affects: [07-33, 07-34, 07-35, 07-38, 07-39]

tech-stack:
  added: []
  patterns:
    - "CanBeScrollAnchor property changes and live-tree enter/leave register/unregister candidates with the nearest IScrollAnchorProvider (CUIElement::UpdateAnchorCandidateOnParentScrollProvider)"
    - "GetChildrenInTabFocusOrder is a ClassVTable slot (children_in_tab_focus_order) read by focus_properties::children_in_tab_order for every tab-order walk"
    - "Phaser state lives in ItemsRepeaterData; DataTemplateComponent is a Rust trait attached to an element through a weak-keyed side table (XamlBindingHelper.DataTemplateComponent)"
    - "BuildTreeScheduler queues work items on composition_target::register_phased_work; the 40 ms budget is charged as fixed 1 ms pump-time quanta per should_yield check"
    - "Thread-local registries holding Strong elements (DataTemplate pools, RecyclePool attached table, phasing components) are ManuallyDrop so TLS teardown never drops bound elements after the binding engine's TLS"

key-files:
  created:
    - crates/uno-element/src/repeater/items_repeater_scroll_host.rs
    - crates/uno-element/src/repeater/phaser.rs
    - crates/uno-element/src/repeater/build_tree_scheduler.rs
    - crates/uno-element/src/repeater/repeater_automation_peer.rs
    - crates/uno-element/src/repeater/children_in_tab_focus_order_iterable.rs
    - crates/uno-element/tests/items_repeater_scroll.rs
    - tracking/deviations/07-30-build-tree-budget-on-pump-time.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/Given_ItemsRepeater.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/Given_ItemsRepeater_FastScroll.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/Given_ItemsRepeater_Leak.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/RepeaterTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/RepeaterFocusTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/EffectiveViewportScrollViewerTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/EffectiveViewportScrollPresenterTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/PhasingTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ViewportTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/AccessibilityTests.mux.cs.json
  modified:
    - crates/uno-element/src/repeater/viewport_manager_with_platform_features.rs
    - crates/uno-element/src/repeater/items_repeater.rs
    - crates/uno-element/src/repeater/view_manager.rs
    - crates/uno-element/src/repeater/virtualization_info.rs
    - crates/uno-element/src/repeater/mod.rs
    - crates/uno-element/src/repeater/recycle_pool_factory.rs
    - crates/uno-element/src/data_template.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/focus_properties.rs
    - crates/uno-element/src/scrolling/scroll_viewer_anchoring.rs
    - crates/uno-props/src/class_vtable.rs
    - crates/uno-element/tests/items_repeater.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/FlowLayoutCollectionChangeTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/FlowLayoutTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/InspectingDataSourceTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ItemTemplateTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/LayoutTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/RecyclePoolTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ViewManagerTests.mux.cs.json

key-decisions:
  - "ItemsRepeater's Loaded/Unloaded scroller resets are live-tree enter/leave hooks rather than Loaded/Unloaded event handlers: an unpumped Unloaded raise keeps the element strongly and broke the item-transition leak test"
  - "CanBeScrollAnchor registration is driven from UIElement's property-changed hook and live-tree enter/leave, tracking the last provider per element so unregistration works after the parent link is cleared"
  - "BuildTreeScheduler's 40 ms QPCTimer budget becomes fixed 1 ms pump-time quanta per should_yield check (deviation 07-30-build-tree-budget-on-pump-time.md); at most 40 work items per frame"
  - "DataTemplateComponent is a Rust trait attached through a weak side table until Phase 9 generates IDataTemplateComponent; VirtualizationInfo carries only the phase number"
  - "Non-virtualizing layout resets recycle elements without a Parent (ViewManager.RecycleWithoutOwner), matching the upstream test"
  - "DataTemplate pools, RecyclePool attached-property table and phasing components are ManuallyDrop TLS tables, fixing the 07-34 teardown-order TLS panic"

requirements-completed: [LAYT-04, A11Y-01, CTRL-04]

estimate:
  tokens: 150000
actuals:
  tokens: 65637
  tasks: 3
  commits: 3
plan_head_before: f1ebebd6b26fd663382973ef943f26f74e5e40b2
plan_head_after: 81068936b48121c507dc1469c6e40005e66974a9

coverage:
  - id: D1
    description: "ItemsRepeater inside a ScrollViewer virtualises and recycles on ChangeView and keeps its anchor while content grows above it"
    requirement: LAYT-04
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/items_repeater_scroll.rs#stack_layout_repeater_in_scroll_viewer_virtualises_and_recycles_on_change_view"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/items_repeater_scroll.rs#scrolling_keeps_the_anchor_element_in_place_when_content_grows_above_it"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/items_repeater_scroll.rs#verify_current_anchor"
        status: pass
    human_judgment: false
  - id: D2
    description: "ItemsRepeaterScrollHost hosts a ScrollViewer, measures/arranges it and provides IScrollAnchorProvider anchoring"
    requirement: LAYT-04
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/items_repeater_scroll.rs#scroll_host_hosts_scroll_viewer_and_provides_anchoring"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/items_repeater_scroll.rs#validate_items_repeater_scroll_host_scenario"
        status: pass
    human_judgment: false
  - id: D3
    description: "Phaser and BuildTreeScheduler run phased element preparation over several frames within the 40 ms pump-time budget"
    requirement: LAYT-04
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/items_repeater_scroll.rs#phased_elements_prepare_over_several_frames_within_the_budget"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/items_repeater_scroll.rs#validate_phase_invoke_and_ordering"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/items_repeater_scroll.rs#validate_xbind_without_phasing"
        status: pass
    human_judgment: false
  - id: D4
    description: "RepeaterAutomationPeer orders children by data index and ChildrenInTabFocusOrderIterable drives tab order by index"
    requirement: A11Y-01
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/items_repeater_scroll.rs#automation_peer_children_are_sorted_by_element_index"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/items_repeater_scroll.rs#validate_children_peers"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/items_repeater_scroll.rs#validate_tab_navigation"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/items_repeater_scroll.rs#tab_order_follows_data_index_when_children_are_realized_out_of_order"
        status: pass
    human_judgment: false
  - id: D5
    description: "Every repeater upstream test file is ported or dispositioned; port-status --check --closed-phase 07-30 exits 0"
    requirement: LAYT-04
    verification:
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 07-30 (exit 0)"
        status: pass
      - kind: other
        ref: "cargo test -p uno-element --test items_repeater_scroll (57 passed)"
        status: pass
    human_judgment: false

duration: ~3h
completed: 2026-12-19
---

# Phase 7 Plan 30: ItemsRepeater ScrollViewer integration, ScrollHost, phasing, peer and tab order Summary

**ItemsRepeater now virtualises, recycles and anchors inside a ScrollViewer, with a public ItemsRepeaterScrollHost and RepeaterAutomationPeer, x:Phase work on the pump-time budget, tab order by data index, and 57 tests covering 40 ported upstream rows.**

## Accomplishments

- **Scroll anchoring (Task 1).** `ViewportManagerWithPlatformFeatures` reads `IScrollAnchorProvider.CurrentAnchor` from the nearest `ScrollViewer` and maps it to the repeater's direct child (`SuggestedAnchor`). `CanBeScrollAnchor` changes and live-tree enter/leave register/unregister candidates with the nearest provider (`CUIElement::UpdateAnchorCandidateOnParentScrollViewProvider`), tracking the last provider per element so unregistration still works after the parent link is cleared. `Loaded`/`Unloaded` scroller resets run from live-tree enter/leave hooks (an Unloaded event subscription kept the repeater alive in an unpumped queue).
- **ScrollHost, phasing, peer, tab order (Task 2).**
  - `ItemsRepeaterScrollHost`: single-child FrameworkElement hosting a `ScrollViewer`, `IScrollAnchorProvider` (candidate list, anchor ratios, `CurrentAnchor`), `StartBringIntoView`/`ApplyPendingChangeView`/`TrackElement`/`GetRelativeViewport`, and the `ViewChanged`/`SizeChanged` subscriptions.
  - `Phaser` + `BuildTreeScheduler` over 07-11's `register_phased_work`: phase 0 in the factory path, later phases drained visible-window-first on the scheduler, 40 ms budget charged as 1 ms pump-time quanta (deviation recorded).
  - `RepeaterAutomationPeer` (children filtered to realized elements, sorted by data index, `AutomationControlType.Group`) wired through `ItemsRepeater::on_create_automation_peer`.
  - `ChildrenInTabFocusOrderIterable` exposed through a new `ClassVTable::children_in_tab_focus_order` slot; `focus_properties::children_in_tab_order` uses it in every tab-order walk. `ItemsRepeater` sets `AccessibilityView=Raw`, `TabFocusNavigation=Once`, `XYFocusKeyboardNavigation=Enabled` as in its constructor.
- **Upstream tests (Task 3).** 10 new repeater inventories, 40 upstream rows ported as asserting tests in `tests/items_repeater_scroll.rs` (57 tests total), all 58 `awaiting:07-30` rows in the existing repeater inventories re-dispositioned (ported, `awaiting:phase9` for XamlReader templates, `awaiting:08-02` for Tier 2 controls/ItemsView, `n/a` with grounded reasons for scrollpresenter-deferred, ignored, or unported features). `ViewManager` gained Uno's `RecycleWithoutOwner` for non-virtualizing resets.

## Task Commits

1. **Task 1 (tracer): ScrollViewer anchoring for ItemsRepeater** - `d29acf2` (feat). Tracer gate: verify re-run and passed before expanding.
2. **Task 2: ScrollHost, phasing on pump time, automation peer and tab order** - `1ccf3cb` (feat)
3. **Task 3: port scroll-dependent repeater tests** - `8106893` (test)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] TLS teardown panic when bound elements are left in thread-local registries**
- **Found during:** Task 1 (scroll_viewer_anchoring) and Task 3 (items_repeater_scroll)
- **Issue:** DataTemplate pools, the RecyclePool attached-property table and (new) the phasing component table held `Strong` elements in thread-locals; on thread exit they dropped bound elements after the binding engine's TLS was destroyed (the 07-34 teardown-order bug), aborting the test process.
- **Fix:** `ManuallyDrop` on those thread-local tables (entries are still pruned/dropped on every access during the thread's life); DataTemplate's tables were split into type aliases for clippy.
- **Files modified:** `crates/uno-element/src/data_template.rs`, `crates/uno-element/src/repeater/recycle_pool_factory.rs`, `crates/uno-element/src/repeater/phaser.rs`
- **Commit:** `d29acf2`, `8106893`

**2. [Rule 3 - Blocking] Loaded/Unloaded event subscriptions retained the repeater**
- **Found during:** Task 1
- **Issue:** Subscribing `Loaded`/`Unloaded` as event handlers put every loaded repeater into the event manager's pending Loaded list (TLS drop abort) and the queued Unloaded raise kept the repeater alive after an unpumped teardown, failing the item-transition leak test.
- **Fix:** implement `OnLoaded`/`OnUnloaded` as live-tree enter/leave hooks (`items_repeater::on_enter_live_tree` / `on_leave_live_tree`) with the same counter semantics.
- **Commit:** `d29acf2`

**3. [Rule 2 - Missing Critical] Tab-order fallback ignored the GetChildrenInTabFocusOrder override**
- **Found during:** Task 2
- **Issue:** `first_focusable_element`/`last_focusable_element` and `can_have_focusable_children` in `focus_properties.rs` iterated raw children, so wrapping tab navigation used children order instead of the repeater's index order.
- **Fix:** `focus_properties::children_in_tab_order` honours the vtable hook and is used by all tab-order walks.
- **Commit:** `1ccf3cb`

**4. [Rule 2 - Missing Critical] Non-virtualizing resets recycled with a Parent**
- **Found during:** Task 3
- **Issue:** upstream `When_NonVirtualizing_Layout_Resets_Then_Custom_ElementFactory_Recycles_Without_Parent` expects `Parent = null` on recycle; Uno's `ViewManager.RecycleWithoutOwner` was not ported.
- **Fix:** added `ViewManagerState.recycle_without_owner` set around the non-virtualizing data-source reset.
- **Commit:** `8106893`

### Deferred (not fixed; documented in SUMMARY and dispositions)

- **ViewManager focus pinning** (`UpdateFocusedElement`/`MoveFocusFromClearedIndex`/`FindFocusCandidate`) was parked on 07-30 by 07-34 but is not in this plan's scope; affected rows are `n/a`.
- **EffectiveViewport and ScrollViewer zoom:** the presenter applies zoom as a visual scale not in the layout transform chain, so the zoom assertions of `ValidateBasicScrollViewerScenario` / `ValidateOneScrollViewerScenarioAsync` are `awaiting:phase8` (non-zoom rects pass).
- **FrameworkElement.DataContextChanged** is not raised by the port; that row is `n/a`.
- **ItemsView** and **NumberBox** rows are `awaiting:08-02`; XamlReader-template harness rows are `awaiting:phase9`.
- `tracking/deviations/07-30-build-tree-budget-on-pump-time.md` records the QPCTimer → pump-time quantum deviation.

**Total deviations:** 4 auto-fixed, 5 documented deferrals. **Impact:** no scope creep; the deferred items are missing features outside this plan's file list.

## Known Stubs

None in production code. The `DataTemplateComponent` seam is intentionally a Rust trait until Phase 9 generates `IDataTemplateComponent`; the deviation file and phaser module header record it.

## Verification

- `cargo test -p uno-element --test items_repeater_scroll`: 57 passed
- `cargo test -p uno-element --test items_repeater`: 37 passed
- `cargo test -p uno-element --test repeater_layouts`: 40 passed
- `cargo test -p uno-element --test focus_tab`: 23 passed
- `cargo test -p uno-element --no-fail-fast`: all binaries passed
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean
- `cargo xtask port-status --check --closed-phase 07-30`: exit 0
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0

## Self-Check: PASSED

- Created files exist: items_repeater_scroll_host.rs, phaser.rs, build_tree_scheduler.rs, repeater_automation_peer.rs, children_in_tab_focus_order_iterable.rs, tests/items_repeater_scroll.rs, deviation file, 10 inventories.
- Commits `d29acf2`, `1ccf3cb`, `8106893` are ancestors of HEAD.
- Acceptance criteria greps: `register_anchor_candidate` in viewport_manager_with_platform_features.rs (≥1), `register_phased_work` in build_tree_scheduler.rs (4).
