---
phase: 04-styling-templating-animation-and-binding
plan: 13
subsystem: ui-core
tags: [rust, uno-element, uno-props, items-control, data-template, data-template-selector, content-presenter, items-presenter, group-style]
status: complete
requires:
  - phase: 04-styling-templating-animation-and-binding
    provides: DataTemplate/ItemsPanelTemplate recipes + LoadContent + template namescope (04-10), Binding/DataContext inheritance (04-07), Style/StyleSelector foundation (04-08), ResourceResolver lookup/find_by_type (04-02), ItemCollection/ObservableVector/ItemsPresenter (Phase 2/3), VisualStateManager triggers (04-11)
provides:
  - uno_element::items_control::ItemsControl (Items/ItemsSource, container sync, four container overridables, ItemTemplate/Selector, ItemContainerStyle/Selector, ItemsPanel, DisplayMemberPath, GroupStyle storage, ContainerFromIndex/Item/IndexFromContainer/ItemFromContainer)
  - uno_element::items_control::{ItemsControlOverrides}
  - uno_element::data_template_selector::{DataTemplateSelector, DataTemplateSelectorOverrides}
  - uno_element::style_selector::{StyleSelector, StyleSelectorOverrides}
  - uno_element::group_style::GroupStyle
  - uno_props::ClassVTable::overrides + overrides_chain (per-class override tables)
  - ContentPresenter content-template order (ContentTemplate > selector > implicit DataTemplateKey), DataContext = content, OnApplyTemplate once
  - ItemsPresenter header/footer templates + ItemsControl coupling
  - crates/uno-element/tests/data_templates.rs (53 tests)
affects: [04-14, phase5, phase7]

estimate:
  tokens: 80000
  tasks: 3
actuals:
  tokens: 76373
  tasks: 3
  commits: 3
plan_head_before: a6a34b54b156804a4e9159d3fdf04a77fd0d6a64
plan_head_after: fddef0b6bf9c7025fa7f7b4e637777e890c04e0b

tech-stack:
  added: []
  patterns:
    - per-class override tables on ClassVTable::overrides (Any+Send+Sync), read through overrides_chain::<T>() most-derived-first; one generic vtable slot for all class overridables
    - ItemsControl container sync takes entries out of class data, reconciles against an Items snapshot with no borrow held, queues a re-entrant sync (T-04-36)
    - ContentPresenter re-chooses its template once at first apply so items containers see ancestor resources (implicit DataTemplateKey)
    - items host = first ItemsPresenter templated by the control (RegisterItemsPresenter); default presenter created when a template-less control applies

key-files:
  created:
    - crates/uno-element/src/items_control.rs
    - crates/uno-element/src/data_template_selector.rs
    - crates/uno-element/src/style_selector.rs
    - crates/uno-element/src/group_style.rs
    - crates/uno-element/tests/data_templates.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_DataTemplateSelector.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemsControl.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/ItemsControlTests/Given_ItemsControl.cs.json
  modified:
    - crates/uno-props/src/class_vtable.rs
    - crates/uno-element/src/{control,content_presenter,items_presenter,framework_element,visual_state_manager,activation,lib}.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentPresenter.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemsPresenter.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.TransformToVisual.cs.json

key-decisions:
  - "ItemsControl overridables live in an ItemsControlOverrides table on ClassVTable::overrides (one new slot + overrides_chain::<T>), not five new ClassVTable slots; same mechanism for DataTemplateSelector and StyleSelector"
  - "ContentPresenter chooses its template at its first apply (MeasureCore) so an items container sees the ancestors' implicit DataTemplateKey; a content change that keeps the same template keeps the realised tree and only moves the DataContext"
  - "A control with no template gets a default ItemsPresenter (CItemsControl::ApplyTemplate); the first ItemsPresenter templated by the control registers and receives ItemsPanel via ItemsPresenter::set_items_panel"
  - "DisplayMemberPath uses a shared TextBlock {Binding path} DataTemplate only when no ItemTemplate/selector is set; otherwise the presenter's implicit-key lookup keeps its place in the precedence order (explicit > selector > implicit)"
  - "Implicit DataTemplateKey shares ResourceKey::Type with implicit styles; only a DataTemplate value counts (documented ponytail ceiling)"
  - "IsGrouping stays false in Phase 4: GroupStyle members and the collection are stored and looked up by level, but no group header is generated until Phase 7 grouping data"
  - "No template pooling: a replaced item or a reset realises new containers (Uno's FrameworkTemplatePool rows assert the non-pooled count)"

requirements-completed: [TMPL-05]

coverage:
  - id: D1
    description: "Minimal non-virtualizing ItemsControl: Items/ItemsSource mirror, containers through the four overridables, ItemTemplate with per-item DataContext, live ItemsSource add/remove"
    requirement: TMPL-05
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/data_templates.rs#item_template_realises_each_item_with_its_data_context"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/data_templates.rs#items_source_add_creates_one_container_and_keeps_the_others"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/data_templates.rs#when_items_changed"
        status: pass
    human_judgment: false
  - id: D2
    description: "DataTemplateSelector per-item choice, implicit DataTemplateKey fallback and explicit > selector > implicit precedence; ContentPresenter content path"
    requirement: TMPL-05
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/data_templates.rs#selector_chooses_per_type_in_one_items_control"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/data_templates.rs#implicit_key_fallback_realises_content_by_its_type"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/data_templates.rs#precedence_order_explicit_then_selector_then_implicit_key"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/data_templates.rs#when_inside_content_control_template"
        status: pass
    human_judgment: false
  - id: D3
    description: "ItemsPanel through ItemsPresenter::set_items_panel, ItemContainerStyle at Style precedence, GroupStyle storage, header/footer templates and bindings"
    requirement: TMPL-05
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/data_templates.rs#items_panel_template_hosts_the_containers"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/data_templates.rs#item_container_style_applies_at_style_precedence"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/data_templates.rs#group_style_is_stored_and_unused_while_not_grouping"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/data_templates.rs#when_header_template"
        status: pass
    human_judgment: false

duration: ~3 h
completed: 2026-12-17
---

# Phase 4 Plan 13: DataTemplate Realisation and the Minimal ItemsControl Summary

**TMPL-05 delivered: a minimal non-virtualizing `ItemsControl` (Items/ItemsSource, containers through the four overridables, ItemTemplate/ItemTemplateSelector/ItemContainerStyle/ItemsPanel/DisplayMemberPath, GroupStyle storage), `DataTemplateSelector` and `StyleSelector`, the `ContentTemplate > selector > implicit DataTemplateKey` order in `ContentPresenter` with DataContext = content, and `ItemsPresenter` header/footer templates — 53 tests, 39 of them ported Uno rows.**

## Performance

- **Duration:** about 3 h
- **Tasks:** 3
- **Files modified:** 20 (8 created, 12 modified)
- **Commits:** 3

## Accomplishments

- `items_control.rs`: `ItemsControl` with the `Items` `ItemCollection` and `ItemsSource` mirroring (null or a `CollectionSource`, else `InvalidValue`); container sync reconciles against an `Items` snapshot with no class-data borrow held and queues re-entrant syncs (T-04-36); `IsItemItsOwnContainerOverride`/`GetContainerForItemOverride`/`PrepareContainerForItemOverride`/`ClearContainerForItemOverride`/`OnItemsChanged` through an `ItemsControlOverrides` table; default presenter when the control has no template; panel from `ItemsPanel` (`StackPanel` default); `DisplayMemberPath` shared `{Binding path}` TextBlock template; `ItemContainerStyle`/`ItemContainerStyleSelector` (`isStyleSetFromItemsControl` tracking, selector ignored while the style is set); `ItemsPanel`/`ItemTemplate`/`ItemContainerStyle` changes regenerate; `ContainerFromIndex`/`ContainerFromItem`/`IndexFromContainer`/`ItemFromContainer`.
- `class_vtable.rs`: one new `ClassVTable::overrides` slot (`&'static (dyn Any + Send + Sync)`) and `overrides_chain::<T>()` (most-derived first) — every class overridable table in this plan uses it.
- `content_presenter.rs`: content-template selection order, implicit `DataTemplateKey` via the 04-02 resolver, `SetDataContext` semantics, `OnApplyTemplate` once on first realised visuals, re-choose at first apply so items containers see ancestor resources, `ContentTemplateSelector` implicit template binding inside a ContentControl template.
- `data_template_selector.rs`, `style_selector.rs`, `group_style.rs`: the three types with their members; `GroupStyle` is stored in the ItemsControl's collection with `GetGroupStyle`'s level rule (last entry for deeper levels).
- `items_presenter.rs`: `HeaderTemplate`/`FooterTemplate` drive the hosts' `ContentTemplate`; `apply_template` registers the presenter with its templated `ItemsControl`.
- `visual_state_manager.rs`: state triggers on a ContentPresenter's realised DataTemplate root (`When_StateTriggers_Evaluated_Before_First_Layout`).

## Task Commits

1. **Task 1: Tracer — ItemsControl realises items through an ItemTemplate with DataContext** - `385e2b6` (feat)
2. **Task 2: DataTemplateSelector, implicit DataTemplateKey and the content-template precedence order** - `c244465` (feat)
3. **Task 3: ItemsPanel, ItemContainerStyle and GroupStyle storage** - `fddef0b` (feat)

## Tracker

| Inventory | Rows | Disposition |
|---|---|---|
| Given_DataTemplateSelector (new) | 4 | 2 ported; 2 `awaiting:phase7:element-factory` (`IElementFactory.GetElement`/`RecycleElement`) |
| Given_ContentPresenter | 13 `awaiting:04-13` | 5 ported (`When_Binding_And_DataContext_Same_As_Content`, `When_Content_Unset_Release`, `When_Binding_DataContext_Set_After_First_Measure`, `When_Inside_ContentControl_Template`, `When_OnApplyTemplate_Called_Once_Across_Measure_And_Load`); 8 `awaiting:phase6:xaml` (ContentPresenter_Content_DataContext / ContentBindings XAML pages) |
| Given_ItemsControl (RuntimeTests, new) | 15 | 13 ported; 2 `awaiting:phase6:xaml` (TestsResources XAML dictionary for the CounterGrid rows) |
| Given_ItemsControl (UnitTests, new) | 19 | 17 ported; `When_EarlyItems` → `awaiting:phase6:xaml`; `When_CollectionViewSource`/`When_GroupedCollectionViewSource` → `awaiting:phase7` |
| Given_ItemsPresenter | 11 `awaiting:04-13` | 4 ported (`When_{Header,Footer}_{Binding,Template}`); 7 `awaiting:phase7:snap-points` (the Many_Margins rows assert `GetIrregularSnapPoints`) |
| Given_VisualStateManager | 1 `awaiting:04-13` | ported (`When_StateTriggers_Evaluated_Before_First_Layout`) |
| Given_UIElement.TransformToVisual | 1 `awaiting:04-13` | `awaiting:phase7:controls` (ListView items host) |

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Per-class override tables needed a generic vtable slot**
- **Found during:** Task 1
- **Issue:** The four ItemsControl overridables, the two selector `SelectTemplateCore` overloads and `SelectStyleCore` would have added seven `ClassVTable` slots.
- **Fix:** `ClassVTable::overrides` + `overrides_chain::<T>()`; the crate owning the class defines its override table (`ItemsControlOverrides`, `DataTemplateSelectorOverrides`, `StyleSelectorOverrides`).
- **Commit:** `385e2b6`

**2. [Rule 1 - Bug] Items containers could not see ancestor implicit templates**
- **Found during:** Task 2 (`implicit_key_fallback_realises_content_by_its_type`)
- **Issue:** The container's `Content` is set before it is parented, so the presenter's first choice ran without the ItemsControl's `Resources` and kept the text default.
- **Fix:** `ContentPresenter::apply_template` re-chooses the template once at first apply (WinUI chooses at ApplyTemplate), and only re-realises when the choice changed.
- **Commit:** `c244465`

**3. [Rule 2 - Missing Critical] Inherited DataContext did not reach ItemsPresenter header/footer hosts**
- **Found during:** Task 3 (`when_header_binding`/`when_footer_binding`)
- **Issue:** `ItemsControl` had no `for_each_child`, so the inherited-property walk stopped at the control.
- **Fix:** `items_control_for_each_child` enumerates the template child (the presenter).
- **Commit:** `fddef0b`

**4. [Rule 3 - Port boundary] Test adaptations**
- `When_Base_Container_Is_Null`: Uno's base selector throws for a null container; WinUI's returns null and WinUI wins (D-02), asserted with a comment.
- `When_ContainerSet_Then_ContentShouldBeSet` etc.: Uno's `new[] {..}` arrays become `ItemCollection` sources; `ItemsPanelRoot = panel` becomes a measure; `FindFirstDescendant` becomes `ContentPresenter::child`.
- `When_SpecifyingDisplayMemberPath_Then_ContentShouldBeSet`: Uno's `cp.Content == DisplayName` assertion is excluded on WinUI; the port asserts the TextBlock text (and the container keeps the item).
- `When_ContentControl_ContainerRecycled_And_Explicit_Item`: the recycled containers are the items themselves (own containers), so `ContainerFromItem` returns the item; the assertion checks item identity.
- `When_ContentPresenter_ContainerRecycled_And_ContentControl_Template`: `VisualTreeHelper.GetChild(cp, 0)` is `ContentPresenter::child` here (the presenter's visual children are its hosted child).
- `When_OnItemsSourceChanged_AfterMove`: the vector has no `Move`; remove+insert.
- No template pooling: replaced items and resets realise new templates (`template_count` asserts the non-pooled count).

**Total deviations:** 3 auto-fixed (1 bug, 2 missing critical) + port-boundary adaptations
**Impact on plan:** Within TMPL-05; no new dependencies (D-12).

## Known Limitations (flagged for verify-work)

- **Grouping boundary:** `IsGrouping` stays false; `GroupStyle` members are stored and looked up but never applied to group headers. Grouped data (`CollectionViewSource`, `ICollectionViewGroup`, `GroupStyleSelector`) is Phase 7.
- **Virtualization:** none (Phase 7, IVIC-*); every item gets a container, no recycling or `ItemContainerGenerator`.
- **DisplayMemberPath semantics:** implemented per the WinUI partial (a shared `TextBlock` with a `{Binding path}` DataTemplate when no ItemTemplate/selector is set); no ported Uno row pins the binding-vs-property-read question (edge-probe flag kept).
- **Implicit DataTemplateKey vs implicit style:** both use `ResourceKey::Type`; a type-keyed resource is treated as a DataTemplate only when the value is a DataTemplate (`ponytail:` comment in `content_presenter.rs`).
- **`ItemsControl` static helpers** (`GetItemsOwner`, `ItemsControlFromItemContainer`, `GroupHeaderContainerFromItemContainer`) are not ported yet (Phase 7 with the generator).

## Known Stubs

None.

## Threat Flags

None — no new network, auth, file or schema surface. Threat register: T-04-36 (re-entrant ItemsSource mutation) — `sync_containers` takes entries out and queues re-entrant syncs; T-04-37 (recipe/selector panics) — generation runs before panel measure and recipes are plain functions; T-04-38 (container leaks on reset) — `clear_container` + `drain_class_data` release entries, covered by `when_content_unset_release`-style ownership and the workspace `lifetime` suite.

## Verification

With `UNO_SKIA_LIB` set: `cargo test -p uno-element --test data_templates` (53 passed), `cargo test -p uno-element --test panels_presenters` (19 passed), `cargo test --workspace --no-fail-fast` (1575 passed, 0 failed), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask port-status --check --test-log target/test.log` — all exit 0.

## Next Phase Readiness

- 04-14: `ItemsControl` and the selectors are available as host types; `ClassVTable::overrides` is the seam for any further overridables.
- Phase 7: the container sync in `items_control.rs` is the replacement point for the `ItemContainerGenerator`/virtualizing panel; `GroupStyle` is ready for the grouped generator.

---
*Phase: 04-styling-templating-animation-and-binding*
*Completed: 2026-12-17*

## Self-Check: PASSED

- Created files exist: `items_control.rs`, `data_template_selector.rs`, `style_selector.rs`, `group_style.rs`, `tests/data_templates.rs`, three new inventories.
- Task commits `385e2b6`, `c244465`, `fddef0b` are ancestors of HEAD (`git rev-list --count a6a34b5..HEAD == 3`).
