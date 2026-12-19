---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 34
subsystem: uno-element repeater
tags: [itemsrepeater, itemtemplate, elementfactory, recyclepool, recyclingelementfactory, datatemplate, LAYT-04]
status: complete

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-08 ItemsRepeater/Layout spine; 07-33 ElementManager, VirtualizationInfo, InspectingDataSource
provides:
  - ItemsRepeater ItemTemplate (DataTemplate / DataTemplateSelector wrapped in ItemTemplateWrapper, any ElementFactory used as is) and ItemTemplateShim realise/recycle in ViewManager
  - Default item template (<TextBlock Text="{Binding}"/>) for non-UIElement items, DataContext propagation and MustClearDataContext
  - RecyclePool (keyed pools, owner affinity, detach from old owner, overrides) and the PoolInstance/ReuseKey/OriginTemplate attached storage (recycle_pool_factory.rs)
  - ElementFactory (GetElementCore/RecycleElementCore overrides) and IElementFactory dispatch over ElementFactory/DataTemplate/DataTemplateSelector
  - DataTemplate and DataTemplateSelector GetElement/RecycleElement
  - RecyclingElementFactory (Templates, RecyclePool, SelectTemplateKey/OnSelectTemplateKeyCore) and SelectTemplateEventArgs
  - ElementFactoryError (typed replacement for WinUI's hresult_error throws)
  - RecyclePoolTests and ItemTemplateTests inventories
affects: [07-31, 07-30, 07-35, 07-39]

actuals:
  tokens: 28060
  tasks: 2
  commits: 2
plan_head_before: 4e73e54d016deef15c358bd2a88cd0db75f82959
plan_head_after: f7fd414149a9a21ff78ea3301c4f84f274e012f1

tech-stack:
  added: []
  patterns:
    - "Attached state with no API-model property index (RecyclePool's PoolInstance/ReuseKey/OriginTemplate, DataTemplate's pool and selected template) lives in a thread-local side table keyed weakly by the target; back-references to templates are weak so pool -> element -> template never forms a strong cycle"
    - "WinUI hresult_error throws in factories/pools become Result<_, ElementFactoryError>; the view manager treats an error as 'no element for this index'"
    - "IElementFactory args objects (ElementFactoryGetArgs/RecycleArgs) are passed as plain arguments (data, parent / element, parent)"

key-files:
  created:
    - crates/uno-element/src/repeater/element_factory.rs
    - crates/uno-element/src/repeater/item_template_wrapper.rs
    - crates/uno-element/src/repeater/recycle_pool.rs
    - crates/uno-element/src/repeater/recycle_pool_factory.rs
    - crates/uno-element/src/repeater/recycling_element_factory.rs
    - crates/uno-element/src/repeater/select_template_event_args.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/RecyclePoolTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ItemTemplateTests.mux.cs.json
  modified:
    - crates/uno-element/src/repeater/items_repeater.rs
    - crates/uno-element/src/repeater/view_manager.rs
    - crates/uno-element/src/repeater/virtualization_info.rs
    - crates/uno-element/src/repeater/mod.rs
    - crates/uno-element/src/data_template.rs
    - crates/uno-element/src/data_template_selector.rs
    - crates/uno-element/tests/items_repeater.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_DataTemplateSelector.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ViewManagerTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/LayoutTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/InspectingDataSourceTests.mux.cs.json

key-decisions:
  - "A templated element recycled by ViewManager stays a child of the repeater, owned by the element factory (WinUI ClearElementToElementFactory with an ItemTemplateShim); only the no-template path removes it from the children"
  - "ItemsRepeater (not a Panel here) counts as a panel owner for RecyclePool/DataTemplate pools; a pool handing an element to another owner detaches it through view_manager::detach_recycled_element so the old repeater's record goes too"
  - "OriginTemplate and DataTemplate's selected template are held weakly (WinUI relies on its reference tracker for the same cycle)"
  - "Factory/pool errors are typed (ElementFactoryError); an unknown or empty SelectTemplateKey returns an error, never a panic (T-07-42)"
  - "ViewManager focus pinning (UpdateFocusedElement/MoveFocusFromClearedIndex) moves to 07-30: four of its six upstream rows need ScrollViewer/ItemsRepeaterScrollHost, and the other two (CanPinFocusedElements, CanReuseElementsDuringUniqueIdReset, both ignored upstream) are parked with them so focus pinning is ported once"
  - "No x:Bind data-template-component branch: every templated element takes the DataContext branch of GetElementFromElementFactory"

patterns-established:
  - "Mock IElementFactory in tests: an ElementFactory subclass with an ElementFactoryOverrides table and a RefCell state ctx recording GetElement/RecycleElement calls (tests/items_repeater.rs MockFactoryState)"

requirements-completed: [LAYT-04]

coverage:
  - id: D1
    description: "A repeater with a DataTemplate ItemTemplate (TextBlock bound to the item) over a non-virtualizing layout realises five strings through ItemTemplateWrapper, recycles them into the template's pool on clear (still parented, DataContext cleared, owner ElementFactory), and reuses the pooled elements when items return"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#data_template_item_template_realises_and_recycles_through_the_template_pool"
        status: pass
    human_judgment: false
  - id: D2
    description: "DataTemplateSelector as ItemTemplate realises per-item templates and recycles each element into the template that made it"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#data_template_selector_item_template_recycles_into_the_selected_templates"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#when_get_element_then_selected_template_is_used_and_element_is_recycled_into_it"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#when_only_container_overload_is_implemented_then_get_element_uses_it"
        status: pass
    human_judgment: false
  - id: D3
    description: "RecyclePool keyed put/get, owner affinity, non-panel owner rejected, detach from a different owner"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#validate_elements_have_correct_keys"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#validate_ownership_with_stack_panel"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#recycle_pool_detaches_an_element_handed_to_another_owner"
        status: pass
    human_judgment: false
  - id: D4
    description: "RecyclingElementFactory recycles by template key via SelectTemplateKey, and fails with typed errors for no templates and empty/unknown keys"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#validate_recycling"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#validate_reycling_element_factory_with_no_template"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#recycling_element_factory_rejects_an_unknown_or_missing_template_key"
        status: pass
    human_judgment: false
  - id: D5
    description: "ViewManager through an ElementFactory: GetElement/RecycleElement calls, DataContext propagation and non-overwrite, DataContext cleared before RecycleElement, GetOrCreateElementAt caching"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#can_query_element_factory"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#validate_data_context_does_not_get_overwritten"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#validate_data_context_gets_propagated"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#validate_element_clearing_clears_data_context"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#validate_get_element_at_caching_for_layout"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#validate_non_virtual_layout_with_items_repeater"
        status: pass
    human_judgment: false
  - id: D6
    description: "Fifteen public repeater types activate by name; repeater::vtables() sorted"
    requirement: "LAYT-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs#public_repeater_types_activate_by_name"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/activation.rs#family_vtable_slices_are_sorted_and_disjoint"
        status: pass
    human_judgment: false
  - id: D7
    description: "port-status --check --closed-phase 07-34: no row owned by 07-34, every ported row has an asserting Rust test, workspace tests pass"
    requirement: "LAYT-04"
    verification:
      - kind: integration
        ref: "cargo xtask port-status --check --closed-phase 07-34"
        status: pass
    human_judgment: false

duration: ~75 min
completed: 2026-12-19
---

# Phase 07 Plan 34: Element factories, templates and recycle pools Summary

**ItemsRepeater now realises and recycles templated items. DataTemplate and DataTemplateSelector work as IElementFactory and are wrapped by ItemTemplateWrapper. ElementFactory, RecyclePool (with RecyclePoolFactory's attached state in its own file) and RecyclingElementFactory recycle the way WinUI does. 11 upstream rows are ported.**

## Performance

- **Duration:** ~75 min
- **Completed:** 2026-12-19
- **Tasks:** 2
- **Files:** 19 (8 created, 11 modified)

## Accomplishments

- `ItemTemplate` on `ItemsRepeater` (`OnItemTemplateChanged`): it resets the realised elements through the layout while the old template is still current, so they recycle into it. A `DataTemplate` or `DataTemplateSelector` is then wrapped in `ItemTemplateWrapper`, and any other `ElementFactory` is used directly.
- `ViewManager` follows `GetElementFromElementFactory` / `ClearElementToElementFactory`:
  - Non-UIElement items fall back to a default `{Binding}` TextBlock template.
  - `DataContext` is propagated, and the item's own `DataContext` wins when the item is a FrameworkElement.
  - `MustClearDataContext` is respected.
  - A recycled templated element stays parented under the repeater.
- `RecyclePool`:
  - Keyed lists with owner affinity.
  - An element handed to a different owner is detached from the old one, and an old ItemsRepeater also drops its record.
  - `PutElementCore`/`TryGetElementCore` overrides.
  - The `PoolInstance`/`ReuseKey`/`OriginTemplate` statics are backed by `recycle_pool_factory.rs`.
- `ElementFactory` with `ElementFactoryOverrides`, plus one `IElementFactory` dispatch (`ElementFactory::get_element`/`recycle_element`) over factories, data templates and selectors.
- `DataTemplate::get_element`/`recycle_element` keep a pool owned by the template and record the selected template. `DataTemplateSelector::get_element`/`recycle_element` select a template and hand back to it.
- `RecyclingElementFactory` and `SelectTemplateEventArgs`:
  - `Templates` with map semantics.
  - `RecyclePool`.
  - The `SelectTemplateKey` event, with `OnSelectTemplateKeyCore` overridable.
  - The single-template shortcut.
- `repeater::vtables()` now has 15 entries: `ElementFactory`, `RecyclePool`, `RecyclingElementFactory` and `SelectTemplateEventArgs` were added.
- Inventories:
  - **RecyclePoolTests (new):** 2 ported, 1 to 07-30, 1 n/a.
  - **ItemTemplateTests (new):** 2 ported, 4 to 07-31, 11 to 07-30.
  - **Given_DataTemplateSelector:** 2 flipped to ported.
  - **ViewManagerTests:** 5 ported, 8 to 07-30.
  - **LayoutTests:** 1 ported, 1 to 07-30.
  - **InspectingDataSourceTests:** 2 to 07-30.

## Task Commits

1. **Task 1: ItemTemplateWrapper, RecyclePool and RecyclePoolFactory (tracer)**: `d9de254` (feat)
2. **Task 2: ElementFactory, DataTemplate/Selector as IElementFactory, RecyclingElementFactory, registration and the upstream rows**: `f7fd414` (feat)

Tracer gate: after Task 1, `<verify>` was re-run end to end before expanding, and it passed (`items_repeater` 22/22, `stub-gate` 0, `core-purity` 0).

## Decisions Made

See `key-decisions` in the frontmatter. The one with the widest effect: templated elements cleared by the view manager stay children of the repeater, owned by the element factory. Code that walks `Children` must use `VirtualizationInfo::is_realized` to skip pooled elements, as the existing `realized_elements` already does.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `ElementFactoryError` created in Task 1**
- **Found during:** Task 1
- **Issue:** RecyclePool and ItemTemplateWrapper need a typed error for WinUI's throws (T-07-42), but `element_factory.rs` was a Task 2 file.
- **Fix:** `element_factory.rs` was created in Task 1 holding only the error enum, and the `ElementFactory` class was added in Task 2.
- **Commit:** `d9de254`

**2. [Rule 1 - Port fidelity] WinUI throws become typed errors**
- Non-panel owner, child missing from its owner, null selected template, empty or no templates, empty or unknown template key, and a RecyclingElementFactory with no pool now return `ElementFactoryError`. They do not throw or panic. The base `ElementFactory` cores (`hresult_not_implemented`) return nothing.

**3. [Rule 1 - Port fidelity] ElementFactoryGetArgs/RecycleArgs not ported as objects**
- The data, parent and element are passed as arguments. The repeater clears its reused args after every call, so no caller could observe the objects. Types 547/548 stay unimplemented. They are not in this plan's files, and no later plan needs them yet.

**4. [Rule 3 - Blocking] Inventories written in capture format**
- As in 07-08 and 07-33, the two new inventories were generated with capture's rules: the blob comes from `git rev-parse`, test names are extracted the way `extract_csharp_tests` does it, and the list is sorted. They were validated with `--check --closed-phase 07-34`.

**5. [Scope] Upstream hosts substituted in four ported rows**
- `ValidateDataContextDoesNotGetOverwritten` and `ValidateDataContextGetsPropagated` leave `Layout` null, which is WinUI's default StackLayout (07-31). The test stack layout stands in for it.
- `ValidateElementClearingClearsDataContext` uses StackLayout. The windowed ElementManager test layout reproduces its synchronous reset clearing.
- `ValidateGetElementAtCachingForLayout` runs without its ScrollViewer host, because the caching it checks lives in the layout context.
- `CanQueryElementFactory` ports the element-factory call assertions. The `MockItemsSource` GetSize/GetAt call counts are not reproduced: the core has no mock data source.
- **Why this matters:** in these rows the upstream assertions run against a test stand-in, not the real WinUI layout or host. The behaviour each row targets (DataContext handling, factory calls, caching) is unchanged.

**6. [Scope] Focus pinning re-owned by 07-30**
- The environment note asked to pick up the parked focus rows. Four of the six need SetupRepeater, which means ScrollViewer and ItemsRepeaterScrollHost (07-30). The other two are ignored upstream and only need focus pinning.
- All six now point at 07-30, and `view_manager.rs`'s header names 07-30 as the plan that ports `UpdateFocusedElement`/`MoveFocusFromClearedIndex`. **No 07-34 row needed focus pinning to pass.**

---

**Total deviations:** 6 (2 blocking, 2 fidelity, 2 scope notes). **Impact:** every row the plan scoped to factories and pools is ported. Rows that need concrete layouts or a scroller are owned by 07-31 or 07-30.

## Deferred Issues

- ViewManager focus pinning: 07-30 (see deviation 6).
- `ValidateChildRemovedFromParentWhenOwnerIsDifferent` is n/a. It expects an element put with no owner to be detached, which `RecyclePool.cpp` does not do. The case with a recorded owner is covered by `recycle_pool_detaches_an_element_handed_to_another_owner`.
- The `m_isItemTemplateEmpty` measure shortcut (`ItemsRepeater.cpp:125`) and the bug-3057 `LoadContent` append/remove are not ported. The first changes nothing until a default StackLayout exists (07-31). The second is a workaround for a COM reference count.

## Known Stubs

None. No `todo!`, `unimplemented!`, TODO/FIXME or skipped tests; `stub-gate` exits 0.

## Threat Flags

None beyond the register:
- **T-07-12:** pools hold only recycled elements. Back-references to templates are weak, and side-table entries whose target has died are dropped on the next write.
- **T-07-42:** no class-data borrow is held across `SelectTemplateKey` handlers, selector overrides, `LoadContent` or factory overrides (values are cloned out first). An unknown or empty key returns a typed error (`recycling_element_factory_rejects_an_unknown_or_missing_template_key`).
- **T-07-SC:** no package installed.

## Verification

- `cargo test -p uno-element --test items_repeater`: 37 passed
- `cargo test -p uno-element --test data_templates`: 53 passed. `--test activation`: 8 passed.
- `cargo xtask port-status --check --closed-phase 07-34`: exit 0. It ran the full workspace test suite, and all of it passed.
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean
- `cargo xtask stub-gate`: 0. `cargo xtask core-purity`: 0.

## Self-Check: PASSED

- Files exist: element_factory.rs, item_template_wrapper.rs, recycle_pool.rs, recycle_pool_factory.rs, recycling_element_factory.rs, select_template_event_args.rs, RecyclePoolTests.mux.cs.json, ItemTemplateTests.mux.cs.json
- Commits d9de254 and f7fd414 are ancestors of HEAD
