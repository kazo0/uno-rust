---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 08
subsystem: uno-element repeater / layout
tags: [itemsrepeater, layout, virtualizinglayout, nonvirtualizinglayout, viewmanager, items-source-view, LAYT-04]
status: complete

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-10 Repeater API-model surface and repeater::vtables() registry; 07-11 phased-work/Rendering hook; 07-12 port-status --closed-phase; 07-14 EffectiveViewport/BringIntoView base hooks
provides:
  - ItemsRepeater (measure/arrange through a RepeaterLayoutContext, layout invalidation wiring, GetOrCreateElement/TryGetElement/GetElementIndex, pinning)
  - ViewManager realisation path over UIElement items with auto-recycle, pinned pool and clearing
  - Layout/LayoutContext/VirtualizingLayout/VirtualizingLayoutContext/NonVirtualizingLayout/NonVirtualizingLayoutContext/ItemsSourceView public types and overrides tables
  - VirtualLayoutContextAdapter (non-virtualizing layout over a virtualizing context)
  - eight public repeater types registered in repeater::vtables()
  - tracking/upstream-tests/.../Repeater/LayoutTests.mux.cs.json inventory
affects: [07-33, 07-34, 07-31, 07-30, 07-35..07-41]

actuals:
  tokens: 35524
  tasks: 2
  commits: 2
plan_head_before: dafbc3e511523767f4ad7b8007906838a7addd27
plan_head_after: 0d1c70f2795b6d9da9a4a1bd4a0aa1606a192c0d

tech-stack:
  added: []
  patterns:
    - "Layout family dispatch: one overrides table per family (LayoutOverrides / VirtualizingLayoutOverrides / NonVirtualizingLayoutOverrides), read with overrides_chain; context kind conversion in layout.rs"
    - "Internal context/adapter types borrow a public base TypeIndex and are never registered in vtables()"
    - "Layout MeasureInvalidated/ArrangeInvalidated handlers as fn pointer + ctx; invalidation raised during MeasureOverride deferred to ArrangeOverride"
    - "ViewManager state lives in the repeater's class data; short with_repeater_data borrows only, never across layout/context/children callouts"

key-files:
  created:
    - crates/uno-element/src/repeater/items_repeater.rs
    - crates/uno-element/src/repeater/view_manager.rs
    - crates/uno-element/src/repeater/layout.rs
    - crates/uno-element/src/repeater/layout_context.rs
    - crates/uno-element/src/repeater/virtualizing_layout.rs
    - crates/uno-element/src/repeater/virtualizing_layout_context.rs
    - crates/uno-element/src/repeater/repeater_layout_context.rs
    - crates/uno-element/src/repeater/items_source_view.rs
    - crates/uno-element/src/repeater/non_virtualizing_layout.rs
    - crates/uno-element/src/repeater/non_virtualizing_layout_context.rs
    - crates/uno-element/src/repeater/virtual_layout_context_adapter.rs
    - crates/uno-element/tests/items_repeater.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/LayoutTests.mux.cs.json
  modified:
    - crates/uno-element/src/repeater/mod.rs

key-decisions:
  - "LayoutState is stored on the LayoutContext object's class data and cleared on layout change; the adapter forwards it to its wrapped context through state_owner"
  - "A layout that calls InvalidateMeasure during MeasureOverride is deferred to ArrangeOverride because UIElement::invalidate_measure is a no-op while the element is on the measure stack"
  - "WinUI E_NOTIMPL/E_FAIL throws become inert defaults (0/null/None/previous desired size) since the core has no exception channel"
  - "RepeaterLayoutContext is an internal vtable typed as VirtualizingLayoutContext; virtual_layout_context_adapter.rs is the internal NonVirtualizingLayoutContext adapter (LayoutContextAdapter.cpp stays with 07-33)"
  - "Until 07-31 the realisation window is the owner's measure size (WinUI's no-viewport window); a null Layout measures to 0x0 until StackLayout lands"
  - "LayoutTests rows are all parked on later plans: 07-34 (DataTemplate/factory), 07-31 (StackLayout/UniformGridLayout), 07-30 (ScrollViewer)"

patterns-established:
  - "Context adapters cache on the wrapped context's class data (non_virtualizing_adapter) and forward LayoutState via state_owner"
  - "Per-layout invalidation handlers use the LINKS weak registry id as ctx pointer"

requirements-completed: [LAYT-04]

coverage:
  - id: D1
    description: "ItemsRepeater measures and arranges through a test VirtualizingLayout via RepeaterLayoutContext, realises UIElement items through ViewManager, auto-recycles unrequested elements, pins and recycles into the pinned pool, and realises an unrealised index through GetOrCreateElement"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#virtualizing_layout_realises_items_in_index_order"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#layout_not_requesting_an_index_auto_recycles_it"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#pinned_element_survives_auto_recycle_until_unpinned"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#get_or_create_element_realises_an_unrealised_index"
        status: pass
    human_judgment: false
  - id: D2
    description: "Layout invalidate_measure during MeasureOverride is deferred, does not re-enter and triggers a second measure pass; a layout raising MeasureInvalidated externally re-invalidates the repeater"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#layout_invalidation_during_measure_remeasures_without_reentrancy"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#repeater_remeasures_when_its_layout_invalidates"
        status: pass
    human_judgment: false
  - id: D3
    description: "A test NonVirtualizingLayout realises every item through VirtualLayoutContextAdapter, with LayoutState forwarding through the adapter"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#non_virtualizing_layout_realises_items_through_the_adapter"
        status: pass
    human_judgment: false
  - id: D4
    description: "Eight public repeater types activate by name and repeater::vtables() is a sorted eight-entry slice"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#public_repeater_types_activate_by_name"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/activation.rs#family_vtable_slices_are_sorted_and_disjoint"
        status: pass
    human_judgment: false
  - id: D5
    description: "Layout exposes IndexBasedLayoutOrientation, SetIndexBasedLayoutOrientation, CreateDefaultItemTransitionProvider (none) and MeasureInvalidated/ArrangeInvalidated handler registration"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#layout_orientation_and_invalidation_events"
        status: pass
    human_judgment: false
  - id: D6
    description: "LayoutTests.mux.cs inventory exists and port-status --check --closed-phase 07-08 passes with every row owned by a later plan"
    requirement: "LAYT-04"
    verification:
      - kind: integration
        ref: "cargo xtask port-status --check --closed-phase 07-08"
        status: pass
    human_judgment: false

duration: ~10 min
completed: 2026-12-19
---

# Phase 07 Plan 08: ItemsRepeater and Layout spine Summary

**ItemsRepeater and the Layout abstraction drive app-defined virtualizing and non-virtualizing layouts end to end: eight public repeater types activate by name, the LayoutTests inventory is captured, and LayoutContextAdapter stays parked for 07-33.**

## Performance

- **Duration:** ~10 min
- **Started:** 2026-12-19T07:01:08Z
- **Completed:** 2026-12-19T07:11:16Z
- **Tasks:** 2
- **Files modified:** 14 (12 new, 1 modified, 1 inventory)

## Accomplishments

- `ItemsRepeater` (FrameworkElement) stores its DPs (cache lengths defaulting to 2.0), mirrors `ItemsSource` into the read-only `ItemsSourceView`, delegates measure/arrange to its `Layout` through a cached `RepeaterLayoutContext`, sweeps auto-recycle candidates after measure, resets keep-alive and arranges pinned-pool elements off-screen after arrange, and subscribes to `Layout::MeasureInvalidated`/`ArrangeInvalidated`.
- `ViewManager` realises `UIElement` items as their own element (no `ItemTemplate`), keeps pinned elements across the sweep, moves explicitly recycled pinned elements to the pinned pool, and removes cleared elements from the children collection.
- `Layout`, `LayoutContext`, `VirtualizingLayout`, `VirtualizingLayoutContext`, `NonVirtualizingLayout`, `NonVirtualizingLayoutContext` and `ItemsSourceView` expose overrides tables read through `overrides_chain`; internal `RepeaterLayoutContext` and `VirtualLayoutContextAdapter` borrow the public base TypeIndex and are not registered.
- `VirtualLayoutContextAdapter` realises every index through the wrapped virtualizing context and forwards `LayoutState` through `state_owner`.
- Eight public repeater vtables registered in `repeater::vtables()`, sorted by TypeIndex.
- `LayoutTests.mux.cs` inventory created with all 9 rows parked on 07-30 / 07-31 / 07-34.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — ItemsRepeater with a test VirtualizingLayout realises UIElement items through ViewManager** - `850ef98` (feat)
2. **Task 2: NonVirtualizingLayout through VirtualLayoutContextAdapter, registration, and the LayoutTests rows** - `0d1c70f` (feat)

**Plan metadata:** (this SUMMARY commit)

Tracer gate: after Task 1 the `<verify>` command was re-run before Task 2 and passed (`items_repeater` 5/5, `stub-gate`, `core-purity`); auto mode was active (`workflow.auto_advance: true`).

## Files Created/Modified

- `crates/uno-element/src/repeater/items_repeater.rs` - ItemsRepeater, ItemsRepeaterData, layout invalidation handlers
- `crates/uno-element/src/repeater/view_manager.rs` - element realisation, pinning, pinned pool, auto-recycle, clearing
- `crates/uno-element/src/repeater/layout.rs` - Layout, LayoutOverrides, layout dispatch, invalidation events, orientation
- `crates/uno-element/src/repeater/layout_context.rs` - LayoutContext, LayoutContextOverrides, LayoutContextData
- `crates/uno-element/src/repeater/virtualizing_layout.rs` - VirtualizingLayout, VirtualizingLayoutOverrides, defaults
- `crates/uno-element/src/repeater/virtualizing_layout_context.rs` - VirtualizingLayoutContext, overrides, adapter cache helpers
- `crates/uno-element/src/repeater/repeater_layout_context.rs` - internal RepeaterLayoutContext overrides
- `crates/uno-element/src/repeater/items_source_view.rs` - ItemsSourceView over a vector with `*Core` overrides
- `crates/uno-element/src/repeater/non_virtualizing_layout.rs` - NonVirtualizingLayout, NonVirtualizingLayoutOverrides
- `crates/uno-element/src/repeater/non_virtualizing_layout_context.rs` - NonVirtualizingLayoutContext, Children overrides
- `crates/uno-element/src/repeater/virtual_layout_context_adapter.rs` - internal VirtualLayoutContextAdapter
- `crates/uno-element/src/repeater/mod.rs` - module declarations, re-exports, sorted eight-entry `vtables()`
- `crates/uno-element/tests/items_repeater.rs` - 9 tests covering the spine
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/LayoutTests.mux.cs.json` - 9 rows, all `awaiting:07-30/07-31/07-34`

## Decisions Made

- `LayoutState` lives on the context object's class data (cleared on layout change); the adapter forwards it via `state_owner`, matching `RepeaterLayoutContext` delegating to the repeater.
- `Layout` invalidation raised inside `MeasureOverride` is deferred to `ArrangeOverride` because `UIElement::invalidate_measure` ignores the call while the element is on the measure stack.
- WinUI's `E_NOTIMPL` / `E_FAIL` throws become inert defaults (0 / null / `None` / previous desired size), since the core has no exception channel.
- Realisation window is the owner's measure size until `ViewportManagerWithPlatformFeatures` (07-31); a null `Layout` measures 0x0 until `StackLayout` lands (07-31).
- `VirtualizingLayout` given a `NonVirtualizingLayoutContext` needs `LayoutContextAdapter.cpp` (07-33); it is skipped until then.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Correctness] Deferred layout measure invalidation to ArrangeOverride**
- **Found during:** Task 1 (tracer tests)
- **Issue:** `UIElement::invalidate_measure` is a no-op while the element is on the measure stack, so a layout calling `Layout::invalidate_measure` from `MeasureOverride` would never trigger another pass (T-07-11).
- **Fix:** The repeater records `pending_invalidate_measure` while `is_layout_in_progress` and applies it in `ArrangeOverride`; re-entrant measure/arrange return the previous desired size / `finalSize` instead of WinUI's `E_FAIL` throw.
- **Files modified:** `items_repeater.rs`
- **Verification:** `layout_invalidation_during_measure_remeasures_without_reentrancy` (measure count 2, no panic)
- **Committed in:** `850ef98` (Task 1)

**2. [Rule 2 - Missing Critical] Internal helpers for the spine's non-virtualizing clear and pinning**
- **Found during:** Task 1 / Task 2
- **Issue:** WinUI's non-virtualizing data-source change clears every realised element (`ItemsRepeater.cpp:572-585`) and the `IRepeater` surface has `PinElement`/`UnpinElement`, which are not in the API model.
- **Fix:** Added `ViewManager::clear_all` and `ItemsRepeater::pin_element` / `unpin_element` / `children` helpers; `LayoutContextData` carries the adapter cache and `state_owner` forwarding.
- **Files modified:** `view_manager.rs`, `items_repeater.rs`, `layout_context.rs`
- **Verification:** `pinned_element_survives_auto_recycle_until_unpinned`, `non_virtualizing_layout_realises_items_through_the_adapter`
- **Committed in:** `850ef98` / `0d1c70f`

**3. [Rule 3 - Blocking] `port-status --capture` is blocked repo-wide by pre-existing bad citations; inventory generated in the same format**
- **Found during:** Task 2
- **Issue:** `cargo xtask port-status --capture` validates every cited path first and aborts before writing anything on pre-existing files: `crates/uno-binding/src/property_path_listener.rs` and `crates/uno-binding/tests/property_path.rs` cite `src/dxaml/xcp/dxaml/lib/PropertyPathListener.cpp/.h` (absent at winui@14364e6c), and `crates/uno-element/src/access_keys/mode_container.rs` cites `src/dxaml/xcp/pal/inc/paltypes.h (KEY_MODIFIER_* :536-540)` whose annotation the capture parser rejects. Out of scope to fix.
- **Fix:** Generated `LayoutTests.mux.cs.json` with capture's exact format (`repo`, `sha`, `path`, `blob` from `git rev-parse`, sorted test names from the upstream blob, dispositions), then validated with `--check`. Future `--capture` runs will overwrite identically once the pre-existing citations are fixed.
- **Files modified:** `tracking/upstream-tests/.../LayoutTests.mux.cs.json`
- **Verification:** `cargo xtask port-status --check --closed-phase 07-08` exit 0
- **Committed in:** `0d1c70f` (Task 2)

**4. [Rule 1 - Port fidelity] WinUI throws become inert defaults**
- **Found during:** Task 1 / Task 2
- **Issue:** WinUI's base `*Core` overrides and re-entrancy guards throw `E_NOTIMPL`/`E_FAIL`.
- **Fix:** The port returns inert defaults documented in each file header (no exception channel in the core).
- **Files modified:** `layout.rs`, `virtualizing_layout.rs`, `non_virtualizing_layout.rs`, `virtualizing_layout_context.rs`, `non_virtualizing_layout_context.rs`, `items_repeater.rs`
- **Committed in:** `850ef98` / `0d1c70f`

---

**Total deviations:** 4 auto-fixed (1 correctness, 1 missing critical, 1 blocking workaround, 1 port fidelity)
**Impact on plan:** No scope creep. The deferred pieces (ElementManager/VirtualizationInfo, element factories, concrete layouts, viewport manager, ScrollViewer, transitions) are exactly the split plans 07-33/07-34/07-31/07-30/07-39.

## Issues Encountered

- Repo-wide `port-status --capture` fails on pre-existing unrelated citations (see deviation 3); the new inventory was generated in capture's exact format and validated by `--check`.
- `port-status --check` without `--test-log` runs the full workspace test suite; it passed with exit 0.

## Known Stubs

None (no `todo!`, `unimplemented!`, `TODO`/`FIXME`, or skipped tests). Deferred behaviour is listed in each module header with its owning plan.

## Threat Flags

None beyond the plan's threat register. T-07-11 mitigated: no class-data borrow is held across layout overrides or `ItemsSourceView` calls; re-entrant invalidation during measure is deferred and covered by `layout_invalidation_during_measure_remeasures_without_reentrancy`. T-07-SC: no package installed.

## Next Phase Readiness

- 07-33 can build `ElementManager`, `VirtualizationInfo`, `InspectingDataSource`, `LayoutContextAdapter` and the element events on `ViewManager`/`ItemsRepeater`/`ItemsSourceView` seams; 07-34 plugs `ItemTemplate`/`ElementFactory` into `ViewManager::get_element`; 07-31 adds `StackLayout`/`UniformGridLayout`/`FlowLayout` and `ViewportManagerWithPlatformFeatures`.
- All plan-level verification passed: `cargo test -p uno-element --test items_repeater` (9), `--test activation` (8), `cargo xtask port-status --check --closed-phase 07-08`, `cargo clippy -p uno-element --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask core-purity`.

## Self-Check: PASSED

- Files exist: crates/uno-element/src/repeater/items_repeater.rs, view_manager.rs, layout.rs, layout_context.rs, virtualizing_layout.rs, virtualizing_layout_context.rs, repeater_layout_context.rs, items_source_view.rs, non_virtualizing_layout.rs, non_virtualizing_layout_context.rs, virtual_layout_context_adapter.rs, mod.rs, crates/uno-element/tests/items_repeater.rs, tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/LayoutTests.mux.cs.json
- Commits 850ef98, 0d1c70f are ancestors of HEAD
