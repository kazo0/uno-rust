---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 39
subsystem: repeater/item-transitions
tags: [repeater, transitions, item-collection-transition, lined-flow-layout, rendering, upstream-tests]
requires:
  - "07-38 LinedFlowLayout complete (CreateDefaultItemTransitionProvider seam)"
  - "07-11 composition_target::add_rendering_handler"
  - "07-08/07-33/07-34 ItemsRepeater, ViewManager, VirtualizationInfo"
provides:
  - "ItemCollectionTransition, ItemCollectionTransitionProgress, ItemCollectionTransitionCompletedEventArgs"
  - "ItemCollectionTransitionProvider (QueueTransition batching, ShouldAnimateCore/StartTransitions overrides, TransitionCompleted on Rendering, 5 s keep-alive timers)"
  - "TransitionManager wired into ItemsRepeater and ViewManager (Add/Remove/Move, ClearElementToAnimator, Layout default provider)"
  - "LinedFlowLayoutItemCollectionTransitionProvider and LinedFlowLayout.CreateDefaultItemTransitionProvider"
  - "Five transition types in repeater::vtables() (32 entries)"
  - "tracking/deviations/07-39-lined-flow-transition-animation.md (D-24 option B)"
  - "Given_ItemCollectionTransitionProvider.cs inventory (2 rows ported)"
affects:
  - crates/uno-element/src/repeater/mod.rs
  - crates/uno-element/tests/items_repeater.rs
  - crates/uno-element/src/repeater/layout.rs
tech-stack:
  added: []
  patterns:
    - "ItemCollectionTransitionProvider keeps batch maps in class data, clones transitions out before overrides/Rendering/event callouts (ADR 0003, T-07-53)"
    - "Provider keeps transitions alive 5 s through DispatcherTimer so progress.Complete() can reach the provider; drain_class_data unsubscribes Rendering and releases batches (T-07-52)"
    - "Layout CreateDefaultItemTransitionProvider dispatches through the layout kind's overrides table (VirtualizingLayoutOverrides/NonVirtualizingLayoutOverrides) before LayoutOverrides"
    - "D-24 option B: LinedFlowLayout provider completes started transitions immediately; partition/skip rules kept verbatim"
key-files:
  created:
    - crates/uno-element/src/repeater/item_collection_transition.rs
    - crates/uno-element/src/repeater/item_collection_transition_progress.rs
    - crates/uno-element/src/repeater/item_collection_transition_completed_event_args.rs
    - crates/uno-element/src/repeater/item_collection_transition_provider.rs
    - crates/uno-element/src/repeater/transition_manager.rs
    - crates/uno-element/src/repeater/lined_flow_layout_item_collection_transition_provider.rs
    - crates/uno-element/tests/item_transitions.rs
    - tracking/deviations/07-39-lined-flow-transition-animation.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemCollectionTransitionProvider.cs.json
  modified:
    - crates/uno-element/src/repeater/items_repeater.rs
    - crates/uno-element/src/repeater/view_manager.rs
    - crates/uno-element/src/repeater/lined_flow_layout.rs
    - crates/uno-element/src/repeater/layout.rs
    - crates/uno-element/src/repeater/virtualizing_layout.rs
    - crates/uno-element/src/repeater/non_virtualizing_layout.rs
    - crates/uno-element/src/repeater/flow_layout.rs
    - crates/uno-element/src/repeater/stack_layout.rs
    - crates/uno-element/src/repeater/uniform_grid_layout.rs
    - crates/uno-element/src/repeater/mod.rs
    - crates/uno-element/src/scrolling/scroll_bar.rs
    - crates/uno-element/tests/items_repeater.rs
key-decisions:
  - "D-24 option B: LinedFlowLayout transitions complete immediately through ItemCollectionTransitionProgress::Complete; Composition key-frame animation body deferred to ANIM-05 and recorded in the deviation file"
  - "Layout.CreateDefaultItemTransitionProvider looks in VirtualizingLayoutOverrides/NonVirtualizingLayoutOverrides first, then LayoutOverrides, because a ClassVTable carries one overrides table type (matches Layout.cpp's virtual dispatch)"
  - "SharedHelpers::IsAnimationsEnabled reads the host setting via scroll_bar::animations_enabled() (DXamlCore::IsAnimationEnabled)"
  - "The default provider installed from a Layout stays out of the ItemTransitionProvider dependency property, as in ItemsRepeater.cpp:728-730"
metrics:
  duration: "~1h 20m"
  completed: 2026-12-19
status: complete
actuals:
  tokens: 33048   # chars/4 over the realized diff (plan estimate: 100000)
  tasks: 2
  commits: 2
  plan_head_before: d89dd218c208c1f98616a4b753494569ed02916f
  plan_head_after: 5df19e1619e9d3d32aa153b613744069c196870c
requirements-completed: [LAYT-04]
coverage:
  - id: D1
    description: "Repeater collection adds, removes and element moves produce Add/Remove/Move transitions through the provider, and TransitionCompleted is raised on the next CompositionTarget.Rendering frame"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/item_transitions.rs#inserting_an_item_queues_add_transition_and_completes_on_rendering"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/item_transitions.rs#moving_an_element_queues_move_transition_with_old_and_new_bounds"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/item_transitions.rs#when_items_changed_transition_provider_receives_correct_calls"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/item_transitions.rs#when_progress_complete_transition_completed_is_raised"
        status: pass
    human_judgment: false
  - id: D2
    description: "A removed element stays realised under the animator until its Remove transition completes, then returns to the element factory"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/item_transitions.rs#removing_an_item_keeps_element_until_remove_transition_completes"
        status: pass
    human_judgment: false
  - id: D3
    description: "A provider that never completes does not leak the retained element or its Rendering subscription after the repeater unloads (T-07-52)"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/item_transitions.rs#provider_never_completing_is_released_after_unload"
        status: pass
    human_judgment: false
  - id: D4
    description: "LinedFlowLayout installs its default LinedFlowLayoutItemCollectionTransitionProvider; StartTransitions partitions Add/Remove/Move in order, keeps the skip rules and completes immediately per D-24 option B"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/item_transitions.rs#lined_flow_layout_installs_its_default_transition_provider"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/item_transitions.rs#lined_flow_layout_provider_partitions_add_remove_move_and_completes_immediately"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/item_transitions.rs#lined_flow_layout_provider_skips_reset_remove_with_adds_and_layout_move"
        status: pass
    human_judgment: false
  - id: D5
    description: "D-24 option B deviation recorded with the upstream animation lines replaced and the ANIM-05 revisit condition"
    verification:
      - kind: other
        ref: "tracking/deviations/07-39-lined-flow-transition-animation.md"
        status: pass
    human_judgment: false
---

# Phase 07 Plan 39: Item transitions and LinedFlowLayout transition provider Summary

ItemsRepeater now runs item transitions through WinUI's provider model: the
`ItemCollectionTransition` family, `ItemCollectionTransitionProvider` batching on
`CompositionTarget.Rendering` and `TransitionManager` produce Add/Remove/Move transitions and keep
removed elements realised until completion. `LinedFlowLayout` returns its
`LinedFlowLayoutItemCollectionTransitionProvider`, which keeps WinUI's partition/skip rules and
completes transitions immediately per owner decision D-24 (option B).

## What was built

- `item_collection_transition.rs`: Operation/Triggers constants, old/new bounds, `HasStarted`,
  `Start()` returning the cached `ItemCollectionTransitionProgress`; properties exposed through
  `default_value` (`PROP_ITEMCOLLECTIONTRANSITION_*`).
- `item_collection_transition_progress.rs`: `Transition`, `Element`, `Complete()` ->
  `NotifyTransitionCompleted`.
- `item_collection_transition_completed_event_args.rs`: `Transition`/`Element` payload of
  `TransitionCompleted`.
- `item_collection_transition_provider.rs`: `ItemCollectionTransitionProviderOverrides`
  (`ShouldAnimateCore`, `StartTransitions`) read via `overrides_chain`; `QueueTransition` batch
  maps; `Rendering` handler raising `StartTransitions` then `TransitionCompleted` for unstarted
  transitions; 5 s keep-alive `DispatcherTimer`s; `TransitionCompleted` handler registration;
  `drain_class_data` unsubscribes and releases batches.
- `transition_manager.rs`: provider subscription, collection/layout context flags,
  `OnElementPrepared` (Add), `ClearElement` (Remove + `ShouldAnimate`), `OnElementBoundsChanged`
  (Move), `OnOwnerArranged`, `OnTransitionProviderTransitionCompleted` (Remove returns the
  element to the factory and invalidates arrange).
- `items_repeater.rs`: `ItemTransitionProvider` property handler (`owns_transition_provider`),
  Layout change installing `CreateDefaultItemTransitionProvider` while no provider is set,
  collection-change context, arrange flags reset, drain detaches the provider; public
  `item_transition_provider`/`set_item_transition_provider`.
- `view_manager.rs`: `OnElementPrepared` hook, `ClearElementToAnimator` between the reset pool
  and pinned pool, arrange bounds-change Move transitions.
- `lined_flow_layout_item_collection_transition_provider.rs` and `lined_flow_layout.rs`:
  `ShouldAnimateCore` true; `StartTransitions` partitions Add/Remove/Move and keeps the
  reset-remove and layout-move skip rules; D-24 option B immediate completion;
  `CreateDefaultItemTransitionProvider` returns the provider.
- `mod.rs`: five transition vtables registered sorted (32 entries); `items_repeater.rs` count
  updated.
- `tests/item_transitions.rs`: 9 tests (tracer, move bounds, remove lifecycle, T-07-52 unload
  release, 2 ported `Given_ItemCollectionTransitionProvider` rows, 3 LinedFlowLayout provider
  rows).
- `tracking/deviations/07-39-lined-flow-transition-animation.md` and the upstream-test
  inventory JSON.

## Task Commits

1. **Task 1: ItemCollectionTransition family and TransitionManager** - `bfbf3f3` (feat)
2. **Task 2: LinedFlowLayout transition provider and ported provider tests** - `5df19e1` (feat)

## Verification

- `cargo test -p uno-element --test item_transitions`: 9 passed
- `cargo test -p uno-element --test items_repeater`: 37 passed
- `cargo test -p uno-element --test lined_flow_layout`: 38 passed
- `cargo xtask port-status --check --closed-phase 07-39`: exit 0
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0

## Deviations from Plan

### Implementation notes

**1. [Rule 2 - Completeness] `CreateDefaultItemTransitionProvider` slot on the layout-kind overrides tables**
- **Found during:** Task 2
- **Issue:** `ClassVTable` carries one `overrides` table, and `LinedFlowLayout` supplies a
  `VirtualizingLayoutOverrides`; `Layout::create_default_item_transition_provider` only searched
  `LayoutOverrides`, so the LinedFlowLayout override would never be found.
- **Fix:** Added `create_default_item_transition_provider` to `VirtualizingLayoutOverrides` and
  `NonVirtualizingLayoutOverrides` (default `None`) and dispatch through the layout kind's table
  before `LayoutOverrides`, mirroring `Layout.cpp`'s virtual dispatch. Updated the existing
  Flow/Stack/UniformGrid override tables with `None`.
- **Files modified:** layout.rs, virtualizing_layout.rs, non_virtualizing_layout.rs,
  flow_layout.rs, stack_layout.rs, uniform_grid_layout.rs
- **Verification:** `lined_flow_layout_installs_its_default_transition_provider` passes.
- **Committed in:** 5df19e1

**2. [Rule 3 - Blocking] Shared animations-enabled setting exposed crate-internally**
- **Found during:** Task 1
- **Issue:** `ItemCollectionTransitionProvider::QueueTransition` checks
  `SharedHelpers::IsAnimationsEnabled()`, whose port is the `ScrollBar` module's
  `ANIMATIONS_ENABLED` thread-local (`DXamlCore::IsAnimationEnabled`).
- **Fix:** Added `pub(crate) fn animations_enabled()` in `scroll_bar.rs` and read it from the
  provider.
- **Files modified:** crates/uno-element/src/scrolling/scroll_bar.rs
- **Verification:** clippy and tests green.
- **Committed in:** bfbf3f3

### Test calibration

- Repeater tests install the test provider after the initial layout pass: a layout change queues
  `LayoutTransition` Add transitions for the elements the layout realises (WinUI behaviour), so
  installing the provider afterwards gives a clean baseline for the tracer assertions.
- `ItemTransitionProvider` stays unset in the dependency property when a layout default provider
  is installed (matching ItemsRepeater.cpp:728-730), so the LinedFlowLayout test observes the
  installed provider through the removal lifecycle and the direct
  `Layout::create_default_item_transition_provider` call.

**Total deviations:** 2 auto-fixed (1 completeness, 1 blocking); 2 test-calibration notes.
**Impact:** No scope creep; the override-table extension was required by the existing
single-table `ClassVTable` design.

## Threat Model

- **T-07-52:** The provider keeps transitions alive only until completion or its 5 s keep-alive
  timer, and `drain_class_data` unsubscribes the `Rendering` handler, stops timers and releases
  batches when the repeater unloads. Verified by
  `provider_never_completing_is_released_after_unload` (weak element/transition released,
  `has_rendering_handlers()` false).
- **T-07-53:** Batch maps are cloned out before `ShouldAnimateCore`, `StartTransitions`,
  `Rendering` callbacks and `TransitionCompleted` handlers; no repeater or provider class-data
  borrow is held across callouts.
- **T-07-SC:** No packages installed.

## Known Stubs

None.

## Self-Check: PASSED

- FOUND: crates/uno-element/src/repeater/transition_manager.rs
- FOUND: crates/uno-element/src/repeater/item_collection_transition_provider.rs
- FOUND: crates/uno-element/src/repeater/lined_flow_layout_item_collection_transition_provider.rs
- FOUND: crates/uno-element/tests/item_transitions.rs
- FOUND: tracking/deviations/07-39-lined-flow-transition-animation.md
- FOUND: tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemCollectionTransitionProvider.cs.json
- FOUND: bfbf3f3 (ancestor of HEAD)
- FOUND: 5df19e1 (ancestor of HEAD)
