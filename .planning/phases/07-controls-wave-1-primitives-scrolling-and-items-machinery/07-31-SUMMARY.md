---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 31
subsystem: ui
tags: [rust, winui, items-repeater, virtualization, stack-layout, uniform-grid-layout, flow-layout, effective-viewport]

requires:
  - phase: 07-08
    provides: ItemsRepeater / Layout / VirtualizingLayoutContext spine
  - phase: 07-11
    provides: CompositionTarget.Rendering (add_rendering_handler)
  - phase: 07-14
    provides: FrameworkElement.EffectiveViewportChanged walk, bring-into-view override hook
  - phase: 07-33
    provides: ElementManager, VirtualizationInfo, InspectingDataSource
  - phase: 07-34
    provides: element factories, RecyclePool, DataTemplate as item template
provides:
  - ViewportManagerWithPlatformFeatures (effective viewport -> visible/realization windows, cache buffer, LayoutUpdated shift fallback, anchor-candidate pipeline, bring-into-view Rendering reset)
  - OrientationBasedMeasures, FlowLayoutAlgorithm (+ FlowLayoutAlgorithmDelegates, FlowLayoutAnchorInfo, LineAlignment)
  - StackLayout + StackLayoutState, UniformGridLayout + UniformGridLayoutState, FlowLayout + FlowLayoutState (+ FlowLayoutOverrides for IFlowLayoutOverrides)
  - ItemsRepeater default StackLayout for a null Layout and the StackLayout cycle shortcut
  - tests/repeater_layouts.rs (40 tests) and three upstream inventories
affects: [07-30, 07-35, 07-36, 07-37, 07-38, 07-39, 07-41]

actuals:
  tokens: 77000
  tasks: 3
  commits: 3
plan_head_before: c456ca5da3e7fc6ee6b43ee3befbcbf0933362a5
plan_head_after: bed194e83d343bdccb75a892f627ae0bfd7495c7

tech-stack:
  added: []
  patterns:
    - "Built-in layout state objects hold their Rust state behind an Rc in class data, cloned out before use, so the flow algorithm can call back into the layout while measuring (ADR 0003)"
    - "IFlowLayoutAlgorithmDelegates is a trait passed to each FlowLayoutAlgorithm call instead of a stored callbacks pointer"
    - "Layout gains a built-in fields slot (separate from the app subclass ctx) for WinUI fields that do not mirror their dependency property (UniformGridLayout's NaN m_minItemWidth/Height)"
    - "Test-local LayoutPanel: a Panel vtable that runs a layout through a NonVirtualizingLayoutContext over its children, for upstream LayoutPanel-based tests"

key-files:
  created:
    - crates/uno-element/src/repeater/viewport_manager_with_platform_features.rs
    - crates/uno-element/src/repeater/orientation_based_measures.rs
    - crates/uno-element/src/repeater/flow_layout_algorithm.rs
    - crates/uno-element/src/repeater/stack_layout.rs
    - crates/uno-element/src/repeater/stack_layout_state.rs
    - crates/uno-element/src/repeater/uniform_grid_layout.rs
    - crates/uno-element/src/repeater/uniform_grid_layout_state.rs
    - crates/uno-element/src/repeater/flow_layout.rs
    - crates/uno-element/src/repeater/flow_layout_state.rs
    - crates/uno-element/tests/repeater_layouts.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/FlowLayoutTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/FlowLayoutCollectionChangeTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/UniformGridLayout/Given_UniformGridLayout.cs.json
  modified:
    - crates/uno-element/src/repeater/items_repeater.rs
    - crates/uno-element/src/repeater/repeater_layout_context.rs
    - crates/uno-element/src/repeater/layout.rs
    - crates/uno-element/src/repeater/element_manager.rs
    - crates/uno-element/src/repeater/view_manager.rs
    - crates/uno-element/src/repeater/mod.rs
    - crates/uno-element/tests/items_repeater.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/LayoutTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ItemTemplateTests.mux.cs.json

key-decisions:
  - "The realization window is the effective viewport when no IScrollAnchorProvider ancestor exists (no cache buffer); the first measure sees an empty window and the EffectiveViewportChanged that follows re-measures, as in WinUI"
  - "The default layout of a null ItemsRepeater.Layout is one per-thread StackLayout kept in a ManuallyDrop thread-local (never dropped at thread exit)"
  - "Loaded/Unloaded scroller resets are left to 07-30 (no scroller exists yet); LayoutUpdated (cycle counter reset, EnsureDefaultLayoutState) is wired"
  - "Invalid cache lengths keep the previous maximum (WinUI throws hresult_invalid_argument); a foreign LayoutState leaves the layout uninitialised for that context (WinUI throws E_FAIL)"

patterns-established:
  - "Concrete layouts read their configuration from dependency properties at measure/arrange time; per-repeater state lives only in the context's LayoutState"

requirements-completed: [LAYT-04]

coverage:
  - id: D1
    description: "ItemsRepeater + StackLayout in a 300 px window realises only items 0..=10 of 1,000 (ElementPrepared for exactly those)"
    requirement: LAYT-04
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/repeater_layouts.rs#stack_layout_realises_only_the_visible_items_of_a_thousand"
        status: pass
    human_judgment: false
  - id: D2
    description: "UniformGridLayout and FlowLayout virtualise 1,000 items to the visible rows/lines"
    requirement: LAYT-04
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/repeater_layouts.rs#uniform_grid_layout_realises_only_the_visible_rows_of_a_thousand"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/repeater_layouts.rs#flow_layout_realises_only_the_visible_lines_of_a_thousand"
        status: pass
    human_judgment: false
  - id: D3
    description: "Layout geometry matches the ported FlowLayoutTests, FlowLayoutCollectionChangeTests and Given_UniformGridLayout rows"
    requirement: LAYT-04
    verification:
      - kind: unit
        ref: "cargo test -p uno-element --test repeater_layouts (40 passed)"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 07-31"
        status: pass
    human_judgment: false

duration: 2h 10min
completed: 2026-12-19
status: complete
---

# Phase 7 Plan 31: Concrete repeater layouts and viewport manager Summary

**ItemsRepeater now virtualises against its effective viewport: ViewportManagerWithPlatformFeatures, FlowLayoutAlgorithm and WinUI-faithful StackLayout, UniformGridLayout and FlowLayout, with 21 + 1 + 2 upstream layout tests and 4 parked rows ported.**

## Performance

- **Duration:** about 2 h 10 min
- **Completed:** 2026-12-19
- **Tasks:** 3
- **Files:** 13 created, 9 modified

## Accomplishments

- `ViewportManagerWithPlatformFeatures` (ViewportManagerWithPlatformFeatures.cpp): subscribes to
  `EffectiveViewportChanged` from `EnsureScroller` and `OnLayoutChanged` with or without an
  `IScrollAnchorProvider` ancestor (Pitfall 5), keeps the visible window, layout extent and
  expected/pending/unshiftable shifts, grows the cache buffer by 40 px per arrange through a
  dispatcher-queued re-measure when a scroller exists, falls back to `LayoutUpdated` for a shift
  that never comes, runs the prepared -> arranged -> `CanBeScrollAnchor` pipeline, and resets the
  bring-into-view anchor from `CompositionTarget.Rendering` (wired through the 07-14
  `on_bring_into_view_requested` hook).
- `ItemsRepeater`: `RepeaterLayoutContext` reads the visible/realization windows and the
  suggested anchor from the viewport manager (replacing 07-08's measure-size window);
  `GetOrCreateElement` makes the anchor through `OnMakeAnchor`; element prepare/clear feed the
  candidate lists; a null `Layout` is the shared default `StackLayout` (`GetEffectiveLayout`,
  `EnsureDefaultLayoutState`, `OnLayoutChanged`'s null -> default swap); the StackLayout cycle
  shortcut returns the last extent after 60 measures; the cache buffer resets on a data-source
  change.
- `OrientationBasedMeasures`, `FlowLayoutAlgorithm` (anchor selection, forward/backward
  generation, line repositioning, reflow, extent estimation, line alignment, `OnLineArranged`),
  each loop bounded by the item count (T-07-37: zero-size items realise every item and stop).
- `StackLayout`/`StackLayoutState`, `UniformGridLayout`/`UniformGridLayoutState`,
  `FlowLayout`/`FlowLayoutState`, all registered in `repeater::vtables()` (21 vtables).
  `FlowLayout`'s eight `IFlowLayoutOverrides` are a `FlowLayoutOverrides` table with public base
  implementations.
- `tests/repeater_layouts.rs`: 40 tests (12 behaviour tests, 28 ported rows) including a
  test-local `LayoutPanel`.

## Task Commits

1. **Task 1: viewport manager, FlowLayoutAlgorithm and virtualising StackLayout** - `82b214e` (feat)
2. **Task 2: UniformGridLayout and FlowLayout** - `0aa3bf7` (feat)
3. **Task 3: port flow and uniform-grid layout tests** - `bed194e` (test)

## Upstream test dispositions

- **FlowLayoutTests.mux.cs** (36 rows, file is `#if false` in Uno): 21 ported; 15
  `awaiting:07-30` (ScrollViewer / ItemsRepeaterScrollHost / ChangeView: ValidateMakeAnchor, the
  six ValidateEstimations_*, ValidateLayoutSharing, ValidateLayoutWithInfiniteMeasureSize...,
  ValidateIntersectionWithRealizationWindow, ValidateUniformGridWithItemsRelyingOnAspectRatio,
  ValidateGridLayoutWithSameOrientationAsScrolling, VerifyUnconstrainedUniformGridLayout,
  ValidateStackLayoutArrangeWithStretch, ValidateStackLayoutArrangeWithInsertion).
- **FlowLayoutCollectionChangeTests.mux.cs** (15): 1 ported
  (CollectionChangeWithoutLayoutStateDoesNotThrow); ReplaceMultipleItems `n/a` (upstream
  `[Ignore]`, body throws NotImplementedException); 13 `awaiting:07-30` (every other row hosts the
  repeater in `SetupRepeater`'s ScrollViewer + ItemsRepeaterScrollHost).
- **Given_UniformGridLayout.cs** (2): both ported.
- **Rows parked on 07-31 by 07-08/07-34** (10): ported VerifyItemsRepeaterNullLayoutIsTreatedAsStackLayout,
  VerifyStackLayoutCycleShortcut, ValidateNoSizeWhenEmptyDataTemplate,
  ValidateCorrectSizeWhenEmptyDataTemplateInSelector; `awaiting:07-30`
  ValidateStackLayoutDisabledVirtualizationWithItemsRepeater and the two
  VerifyUniformGridLayoutDoesnt* rows (ScrollViewer); `n/a` VerifyStackLayoutAlignment (see
  deviations) and the two ElementName-binding rows (ignored upstream on Uno, uno#24477). No
  `awaiting:07-31` remains.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Existing spine tests asserted the pre-viewport measure counts**
- **Found during:** Task 1
- **Issue:** `tests/items_repeater.rs` asserted one measure per first layout pass and a
  measure-size visible rect. With the viewport manager the first pass measures twice: an empty
  window, then the effective viewport raised after arrange (WinUI behaviour).
- **Fix:** the four tests assert relative counts and the `[empty, (0,0,400,300)]` visible-rect
  sequence; the vtable count is 21.
- **Commits:** `82b214e`, `0aa3bf7`

**2. [Rule 3 - Blocking] Loaded handler on every repeater aborted tests at thread exit**
- **Found during:** Task 1
- **Issue:** subscribing every repeater to `Loaded` put it in the event manager's thread-local
  pending list; tests that never pump dropped it from a TLS destructor and aborted.
- **Fix:** `Loaded`/`Unloaded` (which only reset scrollers, none before 07-30) are not wired;
  `LayoutUpdated` is. Documented in `items_repeater.rs`.
- **Commit:** `82b214e`

**3. [Rule 2 - Correctness] UniformGridLayout items-per-line clamp**
- **Found during:** Task 2
- **Issue:** WinUI casts the unsigned items-per-line count to `int`; with zero-size items it
  wraps to -1.
- **Fix:** clamped to `i32::MAX` (T-07-37).
- **Commit:** `0aa3bf7`

### Test translation notes

- `LayoutPanel` is not in the API model: a test-local Panel runs the layout through a
  NonVirtualizingLayoutContext, as WinUI's LayoutPanel does. Template-sized Buttons are 64 x 32
  Borders; explicitly sized Buttons are Borders of that size. In ValidateFlowLayout the items are
  32 x 32 so no line is an exact fit, where the upstream helper's wrap check (which counts a
  trailing spacing) disagrees with the algorithm.
- The upstream `OrientationBasedMeasures` helper rounds with `Math.Round` (ties to even); `Om`
  rounds ties up like WinUI's layout rounding (`XcpRound`), which the layout slot holds. They
  differ only for ValidateGridLayoutJustificationAndStretch's 122.5 px Uniform item (slot 123).
- **VerifyStackLayoutAlignment is `n/a`:** it expects the post-pin WinUI StackLayout provisional
  arrange size (the desired size). At winui@14364e6c `Algorithm_GetProvisionalArrangeSize` is
  `max(available minor, desired minor)`, so a repeater in a 400 px border is 400 px wide and its
  origin stays 0 (the same failure Uno ignores, uno#8261). The port follows the pin.
- ValidateCorrectSizeWhenEmptyDataTemplateInSelector drops the upstream `ItemsSource = null`
  cleanup step (see Deferred Issues).

**Total deviations:** 3 auto-fixed, 4 test-translation notes. No scope creep.

## Deferred Issues

- `recycle_pool_factory.rs` (07-34): the thread-local RecyclePool registry is destroyed after the
  binding engine's thread-locals, so bound elements left in a template pool abort the test
  process at thread exit. Not added to the shared `deferred-items.md` to avoid wave-merge conflicts; the orchestrator can copy it there.

## Known Stubs

- `SuggestedAnchor` never reads `IScrollAnchorProvider.CurrentAnchor` and the ScrollPresenter
  `ScrollStarting`/`ZoomStarting` anticipation has nothing to subscribe to: no ScrollViewer or
  ScrollPresenter exists before 07-30. `EnsureScroller`'s parent walk is in place and matches
  ScrollViewer types once they exist.

## Next Phase Readiness

- 07-30 (ScrollViewer, ItemsRepeaterScrollHost, anchoring) plugs into `EnsureScroller`'s walk,
  `SuggestedAnchor`'s CurrentAnchor branch and the Loaded/Unloaded scroller resets, and owns the
  32 `awaiting:07-30` rows above.

## Self-Check: PASSED

- Created files present (viewport manager, flow algorithm, three layouts and states, tests, inventories).
- Commits 82b214e, 0aa3bf7, bed194e are ancestors of HEAD.
- `cargo test -p uno-element --test repeater_layouts --test items_repeater`: 40 + 37 passed; `cargo xtask port-status --check --closed-phase 07-31`, `stub-gate`, `core-purity`, `clippy -D warnings`: exit 0.
