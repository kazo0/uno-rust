---
phase: 04-styling-templating-animation-and-binding
plan: 10
subsystem: ui-core
tags: [rust, uno-element, uno-props, uno-styling, templates, control-template, template-binding, data-template, template-settings, content-control]
status: complete
requires:
  - phase: 04-styling-templating-animation-and-binding
    provides: namescope in uno-props + diagnostics sink + set_value_internal + expression map (04-01), ResourceScope/lookup_with_scope (04-02), Binding/RelativeSource TemplatedParent (04-07), Style/default-style registry + Control built-in style enter hook (04-08)
provides:
  - uno_element::framework_template::{FrameworkTemplate, TemplateFactory, TemplateContext} (D-05 recipe seam)
  - uno_element::control_template::ControlTemplate (TargetType validation, create_with_scope)
  - uno_element::data_template::DataTemplate (load_content) and items_panel_template::{ItemsPanelTemplate, ItemsPanelTemplateError}
  - uno_element::template_binding_expression::TemplateBinding (+ subscription wiring on ControlData)
  - uno_element::control::{ControlData, apply_template, Control::{apply_template, get_template_child, template_root, create_derived, set_template}}
  - framework_element::invoke_apply_template (MeasureCore) and ClassVTable::on_apply_template hook
  - ContentControl code-built default style (generic.xaml:7145-7166) in the framework dictionary
  - ContentPresenter implicit Content/ContentTemplate template bindings inside a ContentControl template
  - uno_element::tool_tip_template_settings::ToolTipTemplateSettings (TemplateSettings vehicle)
  - crates/uno-element/tests/templates.rs (24 tests)
affects: [04-11, 04-12, 04-13, 04-14]

estimate:
  tokens: 110000
  tasks: 3
actuals:
  tokens: 38800
  tasks: 3
  commits: 3
plan_head_before: 5666260e912149f1acf45b15d9afea75a536100f
plan_head_after: e6efc80150c5bd2185ab592b3aaaf7aa62b93bed

tech-stack:
  added: []
  patterns:
    - template recipe = fn pointer + Option<Rc<dyn Any>> context (no stored closure); TemplateContext records TemplateBindings and attaches them only after the tree is wired
    - ControlData class data (template child + template-binding subscriptions) shared by Control/ContentControl/UserControl; content hosts resolve self through Weak::from_ref instead of a stored self_weak
    - live_tree::children_of returns a templated control's template root as its only tree child (live tree, layout, render, VisualTreeHelper all follow)
    - TemplateBinding = subscription on the templated parent's ControlData + a marker PropertyExpression on the target whose on_detach stops it

key-files:
  created:
    - crates/uno-element/src/framework_template.rs
    - crates/uno-element/src/control_template.rs
    - crates/uno-element/src/template_binding_expression.rs
    - crates/uno-element/src/data_template.rs
    - crates/uno-element/src/items_panel_template.rs
    - crates/uno-element/src/tool_tip_template_settings.rs
    - crates/uno-element/tests/templates.rs
  modified:
    - crates/uno-element/src/{control,content_control,content_presenter,user_control,border,viewbox,framework_element,live_tree,visual_tree_helper,activation,lib}.rs
    - crates/uno-element/tests/render_parity.rs
    - crates/uno-props/src/{class_vtable,dependency_object,lib}.rs, crates/uno-props/src/namescope/mod.rs
    - crates/uno-styling/src/style.rs, crates/uno-styling/tests/style.rs
    - api/sources/overrides.json, api/model/uno-api.json, crates/uno-meta/src/generated.rs, bindings/c/uno.h
    - 8 tracking/upstream-tests inventories (the awaiting:04-10 rows)

key-decisions:
  - "Template state lives in a ControlData class data on Control/ContentControl/UserControl; Border/Viewbox dropped their unused ContentHostData (validate/sync use Weak::from_ref)"
  - "OnApplyTemplate is a new ClassVTable slot (on_apply_template) found through the base chain; Control::create_derived installs ControlData for subclass vtables"
  - "TemplateBindings attach after AddTemplateChild and before OnApplyTemplate (WinUI RefreshTemplateBindings(All) order, T-04-28)"
  - "A circular templated-parent template returns PropertyError::InvalidValue (WinUI E_INVALIDARG); TargetType mismatch returns TypeMismatch; a recipe root parented elsewhere returns AlreadyParented (T-04-29)"
  - "The ContentControl default style goes into the framework generic dictionary (lazily, once per thread, from the Control enter hook) rather than register_library_generic: generic.xaml is the framework dictionary"
  - "ContentPresenter's implicit Content/ContentTemplate bindings (CContentPresenter::ApplyTemplate) run from the presenter's MeasureCore; a UIElement content moves from the templated parent to the presenter"
  - "ToolTip.TemplateSettings and ToolTipTemplateSettings.From*Offset patched read_only in the API model (IDL get-only; the extractor drops the flag on all 64 *TemplateSettings members)"

requirements-completed: [TMPL-01, TMPL-02, TMPL-03]

coverage:
  - id: D1
    description: "TemplateFactory/TemplateContext recipe seam; ControlTemplate applied lazily on first MeasureCore and by explicit ApplyTemplate, at most once, OnApplyTemplate once, circular-chain and TargetType refusal"
    requirement: TMPL-01
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/templates.rs#on_apply_template_once_on_first_measure"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/templates.rs#circular_template_chain_is_refused"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/templates.rs#template_change_reapplies_on_next_measure"
        status: pass
    human_judgment: false
  - id: D2
    description: "GetTemplateChild by ordinal case-sensitive part name; None for empty/unknown names, strict TemplatePartMissing record"
    requirement: TMPL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/templates.rs#get_template_child_returns_named_parts"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/templates.rs#get_template_child_missing_records_strict_diagnostic"
        status: pass
    human_judgment: false
  - id: D3
    description: "TemplateBinding flow and stop, TemplateBinding style setters, ContentControl default template, definition-scope resources"
    requirement: TMPL-01
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/templates.rs#template_binding_flow_follows_the_templated_parent"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/templates.rs#template_binding_local_set_stops_the_binding"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/templates.rs#content_shows_through_default_template"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/templates.rs#definition_scope_resources_resolve_for_template_parts"
        status: pass
      - kind: automated_ui
        ref: "crates/uno-element/tests/render_parity.rs#when_foreground_changes_to_an_equal_brush_the_old_brush_is_not_drawn"
        status: pass
    human_judgment: false
  - id: D4
    description: "TemplateSettings read-only values set internally and bound through RelativeSource TemplatedParent; DataTemplate/ItemsPanelTemplate objects"
    requirement: TMPL-03
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/templates.rs#template_settings_bind_through_templated_parent"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/templates.rs#data_template_load_content_builds_a_fresh_tree_each_call"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/templates.rs#items_panel_template_loads_a_childless_panel"
        status: pass
    human_judgment: false

duration: 75 min
completed: 2026-12-17
---

# Phase 4 Plan 10: Templates Summary

**Code-built `ControlTemplate`s on the D-05 `TemplateFactory` seam, applied lazily on the first measure with exactly-once `OnApplyTemplate`, WinUI `GetTemplateChild`, `TemplateBinding` flow/stop, the ContentControl default template from generic.xaml, and `ToolTipTemplateSettings` bound through `RelativeSource TemplatedParent` — 24 new template tests plus 3 ported upstream rows.**

## Performance

- **Duration:** about 75 min
- **Tasks:** 3
- **Files modified:** 37 (7 created, 30 modified)
- **Commits:** 3

## Accomplishments

- `framework_template.rs`: `TemplateFactory { instantiate: fn(&mut TemplateContext) -> Strong<DependencyObject>, ctx: Option<Rc<dyn Any>> }` and `TemplateContext` (templated parent, template namescope, definition `ResourceScope`, `register_name`, `template_bind`, `set_visual_state_groups`, `lookup_resource`). Instantiation marks every member with its templated parent; without a templated parent (`DataTemplate.LoadContent`) names go into a namescope owned by the root.
- `control_template.rs`: `ControlTemplate` with `TargetType` (class data, like `Style.TargetType`) and `create_with_scope`.
- `control.rs`: `ControlData`, `apply_template` (Local > Style > BuiltInStyle through the store; circular check framework.cpp:1322-1347; `ValidateTargetType`; fresh template namescope; `AddTemplateChild` with live-tree enter; TemplateBindings attached; then `on_apply_template`), `Template` change removes the template child, default `MeasureOverride`/`ArrangeOverride` on the template root, `Control::get_template_child` with strict `TemplatePartMissing`.
- `framework_element.rs`: `invoke_apply_template` at the top of `measure_core` (presenters get their implicit bindings there; the layout-transition skip point is documented for 04-12).
- `template_binding_expression.rs`: `TemplateBinding` markup object and the subscription/expression wiring; strict `TemplateBindingUnresolved` for an off-type source; `TemplateBinding`-valued style setters attach through `StyleApplication.template_bindings`.
- `content_control.rs`: code-built ContentControl default style (HorizontalContentAlignment/VerticalContentAlignment=Left/Top + ControlTemplate with one ContentPresenter template-bound for Content/ContentTemplate/Margin=Padding/ContentTransitions/alignments) registered in the framework generic dictionary.
- `data_template.rs`, `items_panel_template.rs`, `tool_tip_template_settings.rs`: the recipe objects plan 04-13 realises and the TemplateSettings vehicle.

## Task Commits

1. **Task 1: Tracer — code-built ControlTemplate materialises on first Measure with OnApplyTemplate firing once** - `e2bbefa` (feat)
2. **Task 2: TemplateBinding flow, ContentControl default template, template-scoped resources** - `5cac5e0` (feat)
3. **Task 3: TemplateSettings mechanism + DataTemplate/ItemsPanelTemplate objects** - `e6efc80` (feat)

## Tracker (the 28 `awaiting:04-10:templates` rows)

| Inventory | Rows | New disposition |
|---|---|---|
| Given_ContentPresenter | When_Implicit_Content_Then_First_Measure_Includes_It, When_Implicit_Content_Binding_Presented_On_First_Measure | ported (`templates.rs`) |
| Given_ContentPresenter | 3 sentinel/CornerRadius-hook rows | `n/a:uno-internal-api` (Uno `UIElement.AddChild`, private protected `OnCornerRadiusChanged`) |
| Given_ContentPresenter | When_Inside_ContentControl_Template, When_OnApplyTemplate_Called_Once_Across_Measure_And_Load | `awaiting:04-13:*` (ContentTemplateSelector / CContentPresenter::ApplyTemplate content path) |
| Given_TextBlock_ShapingCache | When_Foreground_Changes_To_An_Equal_Brush_The_Old_Brush_Is_Not_Drawn | ported (`render_parity.rs`, both DataRows) |
| Given_DependencyProperty (RT) | When_IsTabStop | `awaiting:phase5:focus-is-tab-stop-default` |
| Given_FrameworkElement_LayoutSlot | 2 Button/Page rows | `awaiting:phase7:controls` |
| Given_FrameworkElement_ThemeResources | 2 Button + 2 ComboBox rows | `awaiting:phase7:controls` |
| Given_DependencyProperty.Propagation | When_ControlTemplate_And_Animation | `awaiting:04-14:template-host-uno-props-citation` |
| Given_ThemeResource | 3 Test_Control XAML rows | `awaiting:phase6:xaml` |
| Given_ThemeResource | When_Theme_Changed_ContentControl | `awaiting:phase6:fluent-theme-resources` |
| Given_ThemeResource | 2 Button setter rows | `awaiting:phase7:controls` |
| Given_VisualTreeHelper_GetChild | 3 ElementStub rows | `awaiting:phase6:xaml` (x:Load stub) |

Uno's `Given_DataTemplate` (IElementFactory recycling, ItemsRepeater) and `Given_FrameworkTemplate` (Uno factory-equality, leak and template-pool rows) test Uno-internal or Phase 7 behaviour; they are not cited, so no inventory was added.

## Decisions Made

See `key-decisions` above. In short: one `ControlData` for template state, `on_apply_template` as a vtable slot, bindings attach before `OnApplyTemplate`, the ContentControl default style lives in the framework dictionary, and the API model now marks the ToolTip TemplateSettings members read-only.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `ContentHostData` occupied ContentControl/UserControl class data**
- **Found during:** Task 1
- **Issue:** Template state needs per-control storage; the single class-data slot held `ContentHostData { self_weak }`, used only to upgrade `self`.
- **Fix:** `ControlData` became the class data of Control/ContentControl/UserControl; `validate_content`/`sync_content_parent` use `Weak::from_ref`; Border/Viewbox dropped the now-unused struct. Drain hooks release the template child.
- **Files modified:** `control.rs`, `content_control.rs`, `user_control.rs`, `border.rs`, `viewbox.rs`
- **Committed in:** `e2bbefa`

**2. [Rule 2 - Missing Critical] Template root had to be the control's visual/tree child**
- **Found during:** Task 1
- **Issue:** Live-tree enter/leave, layout, rendering and `VisualTreeHelper` would not see the template root.
- **Fix:** `live_tree::children_of` returns the template root for a templated control; `VisualTreeHelper` reports it as the one child; Control's default measure/arrange size it.
- **Committed in:** `e2bbefa`

**3. [Rule 2 - Missing Critical] uno-props helpers for templates**
- **Found during:** Task 1
- **Issue:** No way to remove a template namescope, look a part up without creating a scope, mark unnamed members with their templated parent, or test whether class data is present.
- **Fix:** `namescope::{set_templated_parent, remove_template_name_scope, find_template_name}`, `DependencyObject::has_class_data`, `ClassVTable::on_apply_template` + `find_on_apply_template`.
- **Committed in:** `e2bbefa`

**4. [Rule 1 - Bug] UIElement content parenting conflict with the template presenter**
- **Found during:** Task 2
- **Issue:** A ContentControl's UIElement content is parented to the control; the template-bound ContentPresenter's `validate_content` refused it (`AlreadyParented`), and the control's own content hook re-parented it after the presenter took it.
- **Fix:** a presenter may take content whose parent is its templated parent; the control's hook does not re-parent content the presenter already holds.
- **Committed in:** `5cac5e0`

**5. [Rule 2 - Missing Critical] `StyleApplication` dropped TemplateBinding setters**
- **Found during:** Task 2
- **Issue:** 04-08 skipped TemplateBinding-valued setters; the plan asks for them to attach.
- **Fix:** `StyleApplication.template_bindings` (+ `AppliedKind::TemplateBinding` unapply), `on_enter_tree`/`on_style_property_changed` now return `StyleApplication`; uno-element attaches them. The 04-08 test was renamed to `style_setter_template_binding_value_is_returned_for_attachment`.
- **Committed in:** `5cac5e0`

**6. [Rule 2 - Missing Critical] ToolTip TemplateSettings members were writable in the model**
- **Found during:** Task 3
- **Issue:** The IDL declares them get-only, but the model carried no `read_only` flag, so `set_value_internal` (F-6) would have been indistinguishable from an app write.
- **Fix:** three `set_member` patches in `overrides.json`; regenerated model, `generated.rs` and `uno.h` (fingerprint change only in the header). `api-gen check` and `capi-header-check` pass.
- **Committed in:** `e6efc80`

### Scope Notes

- Task 1's commit carried a temporary `#[expect(dead_code)]` on `PendingTemplateBinding::source_property`, removed in Task 2 when the bindings attach.
- The ContentPresenter implicit-binding step (WinUI `CContentPresenter::ApplyTemplate`) was needed to port the two `Given_ContentPresenter` implicit-content rows.

**Total deviations:** 6 auto-fixed (1 blocking, 4 missing critical, 1 bug)
**Impact on plan:** All needed for the plan's truths or its tests; no scope creep.

## Issues Encountered

- None blocking. `port-status --capture` remains broken on pre-existing citations (deferred-items 04-06), so no new inventories were captured; this plan re-dispositioned existing rows by hand.

## Known Limitations (flagged for verify-work)

- An **unnamed** template part whose `Style` (with a `TemplateBinding` setter) is set inside the recipe gets no templated parent until instantiation finishes, so the setter's binding does not attach; named parts (registered through `cx.register_name`) work. Phase 6's loader sets templated parents at creation.
- `Template` swap on a live control re-applies on the next measure (tested once, per the edge probe); the old template's members keep a stale templated-parent record until released.
- ContentControl's code-built default style is in the framework dictionary, so it wins over a library generic dictionary registered for `ContentControl` (WinUI order, framework first).

## Known Stubs

None.

## Threat Flags

None — no new network, auth, file-access or schema surface. Threat register: T-04-27 (circular templates) — `circular_template_chain_is_refused`; T-04-28 (re-entrant recipe/callbacks) — bindings attach after wiring and pushes run on a snapshot, `template_binding_reentrant_source_writes`; T-04-29 (root parented elsewhere) — `recipe_returning_parented_root_is_refused`.

## Next Phase Readiness

- 04-11: `TemplateContext::set_visual_state_groups` writes the attached property on the template root; `Control::template_root` is the VSM lookup root; `on_apply_template` is the hook for initial states.
- 04-12: `invoke_apply_template` documents the transitioning-element skip point.
- 04-13: `DataTemplate::load_content`, `ItemsPanelTemplate::load_content` and `content_presenter::apply_implicit_template_bindings` are the seams for item and content realisation; two Given_ContentPresenter rows now await it.

---
*Phase: 04-styling-templating-animation-and-binding*
*Completed: 2026-12-17*

## Self-Check: PASSED

- Created files exist: `framework_template.rs`, `control_template.rs`, `template_binding_expression.rs`, `data_template.rs`, `items_panel_template.rs`, `tool_tip_template_settings.rs`, `tests/templates.rs`.
- Task commits `e2bbefa`, `5cac5e0`, `e6efc80` are ancestors of HEAD (`git rev-list --count 5666260..HEAD == 3`).
- Verification exit 0 (with `UNO_SKIA_LIB`): `cargo test --workspace --no-fail-fast` (1470 passed, 0 failed), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask port-status --check --test-log target/test.log`, `cargo run -p api-gen -- check`, `cargo xtask capi-header-check`.
