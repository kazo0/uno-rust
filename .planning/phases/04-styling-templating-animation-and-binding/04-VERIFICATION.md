---
phase: 04-styling-templating-animation-and-binding
verified: 2026-12-29T14:14:24Z
revision: 7945ad94
status: gaps_found
score: 5/6 must-haves verified
covered_files:
    - ".planning/phases/04-styling-templating-animation-and-binding/04-01-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-01-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-02-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-02-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-03-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-03-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-04-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-04-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-05-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-05-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-06-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-06-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-07-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-07-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-08-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-08-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-09-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-09-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-10-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-10-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-11-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-11-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-12-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-12-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-13-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-13-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-14-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-14-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-15-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-15-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-16-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-16-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-17-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-17-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-18-PLAN.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-18-SUMMARY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-CONTEXT.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-REVIEW-DISPOSITION.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-REVIEW-GAP-DISPOSITION.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-SECURITY.md"
    - ".planning/phases/04-styling-templating-animation-and-binding/04-VALIDATION.md"
    - ".planning/quick/261217-vot-fix-two-warnings-from-the-phase-4-increm/261217-vot-SUMMARY.md"
    - "Cargo.toml"
    - "api/model/ids.lock"
    - "api/model/uno-api.json"
    - "api/sources/overrides.json"
    - "bindings/c/uno.h"
    - "bindings/c/uno_generic.h"
    - "crates/uno-anim/Cargo.toml"
    - "crates/uno-anim/src/animation.rs"
    - "crates/uno-anim/src/color_animation.rs"
    - "crates/uno-anim/src/double_animation.rs"
    - "crates/uno-anim/src/easing_functions.rs"
    - "crates/uno-anim/src/key_frame.rs"
    - "crates/uno-anim/src/key_frame_collection.rs"
    - "crates/uno-anim/src/key_spline.rs"
    - "crates/uno-anim/src/lib.rs"
    - "crates/uno-anim/src/object_animation_using_key_frames.rs"
    - "crates/uno-anim/src/parallel_timeline.rs"
    - "crates/uno-anim/src/point_animation.rs"
    - "crates/uno-anim/src/storyboard.rs"
    - "crates/uno-anim/src/time_manager.rs"
    - "crates/uno-anim/src/timeline.rs"
    - "crates/uno-anim/tests/dependent_seam.rs"
    - "crates/uno-anim/tests/easing.rs"
    - "crates/uno-anim/tests/key_frames.rs"
    - "crates/uno-anim/tests/storyboard.rs"
    - "crates/uno-binding/Cargo.toml"
    - "crates/uno-binding/src/bindable_object.rs"
    - "crates/uno-binding/src/binding.rs"
    - "crates/uno-binding/src/binding_expression.rs"
    - "crates/uno-binding/src/binding_operations.rs"
    - "crates/uno-binding/src/default_value_converter.rs"
    - "crates/uno-binding/src/dynamic_value_converter.rs"
    - "crates/uno-binding/src/external_object_reference.rs"
    - "crates/uno-binding/src/lib.rs"
    - "crates/uno-binding/src/property_path_listener.rs"
    - "crates/uno-binding/src/property_path_parser.rs"
    - "crates/uno-binding/src/property_path_step.rs"
    - "crates/uno-binding/src/relative_source.rs"
    - "crates/uno-binding/tests/bindable_object.rs"
    - "crates/uno-binding/tests/binding_expression.rs"
    - "crates/uno-binding/tests/diagnostics.rs"
    - "crates/uno-binding/tests/property_path.rs"
    - "crates/uno-element/Cargo.toml"
    - "crates/uno-element/src/activation.rs"
    - "crates/uno-element/src/adaptive_trigger.rs"
    - "crates/uno-element/src/composition_target.rs"
    - "crates/uno-element/src/content_control.rs"
    - "crates/uno-element/src/content_presenter.rs"
    - "crates/uno-element/src/control.rs"
    - "crates/uno-element/src/control_template.rs"
    - "crates/uno-element/src/data_template.rs"
    - "crates/uno-element/src/event_manager.rs"
    - "crates/uno-element/src/framework_element.rs"
    - "crates/uno-element/src/framework_template.rs"
    - "crates/uno-element/src/group_style.rs"
    - "crates/uno-element/src/items_control.rs"
    - "crates/uno-element/src/items_panel_template.rs"
    - "crates/uno-element/src/items_presenter.rs"
    - "crates/uno-element/src/layout_manager.rs"
    - "crates/uno-element/src/layout_transition.rs"
    - "crates/uno-element/src/lib.rs"
    - "crates/uno-element/src/live_tree.rs"
    - "crates/uno-element/src/namescope/mod.rs"
    - "crates/uno-element/src/simple_transitions.rs"
    - "crates/uno-element/src/state_trigger.rs"
    - "crates/uno-element/src/state_trigger_base.rs"
    - "crates/uno-element/src/template_binding_expression.rs"
    - "crates/uno-element/src/theme_animation_base.rs"
    - "crates/uno-element/src/theme_animations.rs"
    - "crates/uno-element/src/theme_generator.rs"
    - "crates/uno-element/src/transition.rs"
    - "crates/uno-element/src/transition_collection.rs"
    - "crates/uno-element/src/transition_target.rs"
    - "crates/uno-element/src/ui_element_collection.rs"
    - "crates/uno-element/src/visual_state.rs"
    - "crates/uno-element/src/visual_state_group.rs"
    - "crates/uno-element/src/visual_state_manager.rs"
    - "crates/uno-element/src/visual_transition.rs"
    - "crates/uno-element/tests/data_templates.rs"
    - "crates/uno-element/tests/default_style.rs"
    - "crates/uno-element/tests/layout_transitions.rs"
    - "crates/uno-element/tests/namescope.rs"
    - "crates/uno-element/tests/state_change.rs"
    - "crates/uno-element/tests/strict_diagnostics.rs"
    - "crates/uno-element/tests/templates.rs"
    - "crates/uno-element/tests/theme_animations.rs"
    - "crates/uno-element/tests/theme_flip.rs"
    - "crates/uno-element/tests/visual_state_manager.rs"
    - "crates/uno-host-headless/Cargo.toml"
    - "crates/uno-host-headless/src/headless_host.rs"
    - "crates/uno-host-win32/Cargo.toml"
    - "crates/uno-host-win32/src/host.rs"
    - "crates/uno-meta/src/generated.rs"
    - "crates/uno-props/src/class_vtable.rs"
    - "crates/uno-props/src/dependency_object.rs"
    - "crates/uno-props/src/diagnostics.rs"
    - "crates/uno-props/src/events.rs"
    - "crates/uno-props/src/expression.rs"
    - "crates/uno-props/src/lib.rs"
    - "crates/uno-props/src/namescope/mod.rs"
    - "crates/uno-props/src/namescope/name_scope_root.rs"
    - "crates/uno-props/src/namescope/name_scope_table.rs"
    - "crates/uno-props/src/namescope/name_scope_table_entry.rs"
    - "crates/uno-props/src/namescope/standard_name_scope_table.rs"
    - "crates/uno-props/src/namescope/template_name_scope_table.rs"
    - "crates/uno-props/src/namescope/template_namescope.rs"
    - "crates/uno-props/src/property_system.rs"
    - "crates/uno-props/src/theming.rs"
    - "crates/uno-props/src/value.rs"
    - "crates/uno-props/tests/diagnostics.rs"
    - "crates/uno-props/tests/expression_map.rs"
    - "crates/uno-props/tests/theming_walk.rs"
    - "crates/uno-styling/Cargo.toml"
    - "crates/uno-styling/src/application.rs"
    - "crates/uno-styling/src/debug_settings.rs"
    - "crates/uno-styling/src/default_styles.rs"
    - "crates/uno-styling/src/framework_theming.rs"
    - "crates/uno-styling/src/lib.rs"
    - "crates/uno-styling/src/resource_dictionary.rs"
    - "crates/uno-styling/src/resource_resolver.rs"
    - "crates/uno-styling/src/scoped_resources.rs"
    - "crates/uno-styling/src/setter.rs"
    - "crates/uno-styling/src/setter_base_collection.rs"
    - "crates/uno-styling/src/style.rs"
    - "crates/uno-styling/src/theme_resource.rs"
    - "crates/uno-styling/tests/model_surface.rs"
    - "crates/uno-styling/tests/resource_dictionary.rs"
    - "crates/uno-styling/tests/resource_resolver.rs"
    - "crates/uno-styling/tests/style.rs"
    - "crates/uno-styling/tests/theme_resource.rs"
    - "crates/uno-types/src/lib.rs"
    - "crates/uno-types/src/repeat_behavior.rs"
    - "crates/uno-types/tests/repeat_behavior.rs"
    - "size-budget.toml"
    - "tracking/deviations/04-05-application-requested-theme-runtime-set.md"
    - "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_Compositor.cs.json"
    - "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Border.cs.json"
    - "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentPresenter.cs.json"
    - "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Image.cs.json"
    - "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemsPresenter.cs.json"
    - "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs.json"
    - "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock_ShapingCache.skia.cs.json"
    - "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock_TextScaling.cs.json"
    - "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DependencyProperty.cs.json"
    - "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_LayoutSlot.cs.json"
    - "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_Transform.cs.json"
    - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.DataContext.cs.json"
    - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.ManualPropagation.cs.json"
    - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Propagation.cs.json"
    - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.TypeDefaultValue.cs.json"
    - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Weak.cs.json"
    - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs.json"
    - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_VisualTreeHelper_GetChild.cs.json"
covered_digest: "v4:sha256:e17a97b3493debcff6165487720b37bc4a1c10a1c7fab1750aceba7c5d00fe81"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: passed
  previous_score: 6/6
  previous_verified: 2026-12-18T06:30:00Z
  what_changed: "Later phases changed 91 of the covered files between 329a58d and 7945ad94. Every phase test of that time still exists and passes, or has a named replacement"
  gaps_closed: []
  gaps_remaining: []
  regressions: []
  missed_before: "SC3, last clause: the theme animations of the Fluent templates do not run. The code is the same as on 2026-12-18 (theme_animation_base.rs was last changed by c8df8e1f), so this is not a regression. The earlier reports passed the clause on tests that start the animations from Rust"
gaps:
  - truth: "SC3: the theme animations and transitions used by the Fluent templates run"
    status: partial
    reason: "A Storyboard refuses a theme animation as its child, so in both builds the templates load without it. No product code starts a theme animation; only tests do. The timing half of SC3 and the four layout transitions work"
    artifacts:
      - path: "crates/uno-element/src/theme_animation_base.rs"
        issue: "A theme animation carries ThemeAnimationState and no TimelineState; begin and begin_by_name have no caller outside the tests"
      - path: "crates/uno-anim/src/parallel_timeline.rs"
        issue: "add_child (line 27) returns InvalidArgument for an object without TimelineState"
      - path: "crates/uno-xaml/src/object_writer.rs"
        issue: "Line 1124: the loader adds storyboard children through that function, so the child is reported and dropped"
      - path: "crates/uno-theme-fluent/src/compiled/helpers.rs"
        issue: "timeline() skips such a child without a report (written by crates/uno-xamlc/src/emit/resources.rs)"
      - path: "crates/uno-element/src/simple_transitions.rs"
        issue: "ContentThemeTransition::storyboards has no caller outside the tests; TabView and TreeView use this transition"
    missing:
      - "A storyboard that takes a theme animation as a child and asks it for its timelines at Begin, as WinUI does with GetDynamicTimelines"
      - "ContentThemeTransition played when content changes, or a recorded decision that it stays out"
      - "A test that loads a Fluent template and sees its theme animation change a value, for example ToolTip Opened and Closed"
      - "Or an owner decision that accepts the clause as it is (see the override text in the report)"
deferred: []
advisory:
  - finding: "PopupThemeTransition is still not played by any popup. The report of 2026-12-18 deferred it to Phase 5, and no phase did it. No Fluent template in the corpus uses it"
    category: other
    reason: "Plan 04-09 kept the trigger out of this phase on purpose, so no must-have of Phase 4 fails"
    evidence_status: "code search: only activation.rs and simple_transitions.rs name it"
  - finding: "N9 of the milestone audit: a control that is out of the tree during a switch to high contrast keeps old colours when it returns, and window content that is removed and set again after a theme change keeps the old theme"
    category: other
    reason: "Known and recorded. SC2 speaks of live consumers, and these are not live when the theme changes"
    evidence_status: "probe of the audit"
  - finding: "An animated brush colour is lost when RequestedTheme changes on the animated element itself, or between it and the element with the state groups"
    category: other
    reason: "Known and recorded in 11 deferred-items.md (261227-f75). It comes back when the state is entered again"
    evidence_status: "temporary test of 261227-f75"
audit_acknowledged:
  milestone: v1.0
  at: 2026-12-29
  status: gaps_found
---

# Phase 4: Styling, Templating, Animation and Binding Verification Report

**Phase Goal:** Controls can be styled, themed, templated, animated and bound the WinUI way: a ControlTemplate built from code changes visual state through the VisualStateManager, and a theme flip re-resolves every live `ThemeResource`.
**Verified:** 2026-12-29T14:14:24Z at 7945ad94
**Status:** gaps_found
**Re-verification:** Yes. The covered files changed after the report of 2026-12-18, so it was stale.

## Result

Five of six truths hold on the current tree. **One part of SC3 does not: the theme animations written in the Fluent templates never run.** This is not a regression. It was already so on 2026-12-18, and the earlier reports missed it.

Nothing else got worse. No build or test was run for this report. The test results come from the full gate on 25829921, and HEAD has the same code (`git diff 25829921 HEAD` is empty outside `.planning`).

## The gap: theme animations in the Fluent templates

SC3 ends with "the theme animations and transitions used by the Fluent templates run".

- In a template, a theme animation is a child of a `Storyboard`. `add_child` accepts only objects that have a `TimelineState`. A theme animation has a `ThemeAnimationState` instead, so it is refused.
- The runtime loader reports "Children: InvalidArgument" and goes on without the child. A compiled theme skips the child without a report.
- The port starts a theme animation only through `ThemeAnimationBase::begin`, and only tests call that. The header of `theme_animation_base.rs` says that the hook in the storyboard is missing.
- The tests did not show it. `theme_animations.rs` starts each animation from Rust, and `state_change.rs` builds its fade with `ThemeGenerator`.

The default Fluent files (`PriorityDefault`) use 37 theme animations in nine files:

| Control | Animation that does not run |
|---|---|
| ToolTip | Fade in and fade out |
| ComboBox | Opening and closing of the drop-down |
| ToggleSwitch | Slide of the knob |
| ProgressBar | Move of the indicator and fade in |
| ListViewItem, TabView | Drag, drop and multi-select effects |
| TreeViewItem, SelectorBar, BreadcrumbBar | Not ported (later version) |

What this means on screen was not looked at. The other animations of these templates are ordinary ones and are not affected.

The two `ContentThemeTransition` entries (TabView, TreeView) do not play either: nothing outside the tests asks this transition for its storyboards. Entrance, AddDelete, Reposition and Reorder do run, from the layout pass.

The defect was known in part: `07-.../deferred-items.md` (07-09), `08-52-SUMMARY.md`, and `tracking/deviations/07-09-sc1-tooltip-override.md`. That override covers Phase 7 SC1 for ToolTip only, and says that the loader defect stays open. The milestone audit does not list it.

**To accept it instead of fixing it**, the owner can add this to the frontmatter:

```yaml
overrides:
  - must_have: "SC3: the theme animations and transitions used by the Fluent templates run"
    reason: "Theme animations run when started from code; inside a Storyboard they move to a later version"
    accepted_by: "{name}"
    accepted_at: "{ISO timestamp}"
```

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC1: merged, theme, lazy and `x:Shared` dictionaries resolve in WinUI order, also from inside a template; implicit and `BasedOn` styles; `DefaultStyleKey` lookup | ✓ VERIFIED | `resource_dictionary` 33, `resource_resolver` 6, `style` 37, `default_style` 18, `high_contrast` 9 passed. `tracer_lookup_order_parent_chain_and_merged` and `definition_scope_resolves_template_member_and_not_unrelated_element` cover the order |
| 2 | SC2: a theme flip re-resolves every live `ThemeResource`, fires `ActualThemeChanged`, and leaves `StaticResource` unchanged | ✓ VERIFIED | `theme_flip` 53, `theme_resource` 15, `state_change` 6 passed. `brush_and_template_consumers_recolor_on_element_flip`, `template_internal_theme_resources_recolor_on_app_flip`, `static_resource_unchanged_on_element_and_app_flips` and `theme_resource_setter_cycles_keep_actual_theme_listeners` are among them. Later phases extended the walk to storyboards, key frames and state groups. N9 is in the advisory list |
| 3 | SC3: storyboard timing, animation precedence, revert on Stop; the theme animations and transitions of the Fluent templates run | ✗ FAILED (last clause) | The timing half holds: `storyboard` 39, `key_frames` 29, `easing` 21, `storyboard_frame` 10, `layout_transitions` 20 passed. The theme animations are dropped, see above |
| 4 | SC4: templated control, `OnApplyTemplate`, `GetTemplateChild`, `TemplateSettings`; `GoToState` with setters, storyboards, transitions and events; missing parts and states; `DataTemplateSelector` | ✓ VERIFIED | `templates` 25, `visual_state_manager` 45, `strict_diagnostics` 8, `data_templates` 53 passed. `missing_part_strict_only_records_template_part_missing` and `missing_state_strict_records_visual_state_missing` cover the strict mode |
| 5 | SC5: `{Binding}` paths, modes, converters, `RelativeSource`, `FallbackValue` and `TargetNullValue`, `UpdateSourceTrigger`, diagnostics | ✓ VERIFIED | `binding_expression` 26, `property_path` 44, `binder` 34, `bindable_object` 9, `diagnostics` 7 passed. `LostFocus` now waits for the focus |
| 6 | The gate of the phase is green, with `cargo xtask size` within the budget | ✓ VERIFIED | 6,931,456 of 7,119,974 bytes. The canary still fails (335,770 bytes over). The budget is the measured size plus 5 %, an owner decision of 2026-12-22 that replaces the exact values of G-01 |

**Score:** 5/6 truths verified (0 present, behavior-unverified)

### Tests that no longer exist

Of the 1,675 tests in the crates of this phase on 2026-12-18, four are gone. Each was replaced because a later phase finished the feature:

| Then | Now (passed) |
|---|---|
| `two_way_lost_focus_behaves_as_default_until_phase5` | `two_way_lost_focus_waits_while_the_target_has_focus`, `two_way_lost_focus_needs_a_ui_element` |
| `source_ms_appx_uri_is_validated_and_load_is_phase6` | `source_ms_appx_uri_is_validated_and_loads_through_the_xaml_loader` |
| `try_focus_async_completes_on_later_pump` | `try_focus_async_completes_synchronously` (deviation 08-27) |
| `release_on_unload_drops_the_image_frames` | `release_on_unload_keeps_the_drawn_surface_and_opens_once` (deviation 07-23) |

### Items deferred on 2026-12-18

| Item | State today |
|---|---|
| `UpdateSourceTrigger` LostFocus | Done (09-26) |
| `ResourceDictionary.Source` and the Fluent theme | Done (Phase 6) |
| Group headers of `GroupStyle`, virtualization | Done (Phases 7 and 8); `grouped_list_view_realizes_a_header_per_group` passed |
| A popup plays `PopupThemeTransition` | Not done, in no later phase. See the advisory list |

### Advisory (New Scope, Unevidenced)

| # | Finding | Category | Why Advisory |
|---|---------|----------|--------------|
| 1 | No popup plays `PopupThemeTransition` | other | Left out on purpose by plan 04-09; the Fluent corpus does not use it |
| 2 | N9: controls outside the tree keep old colours after a switch to high contrast, and removed window content keeps the old theme | other | Known; not live at the time of the switch |
| 3 | An animated brush colour is lost when `RequestedTheme` changes on the animated element | other | Known; recorded by 261227-f75 |

The two advisories of 2026-12-18 about the size budget no longer apply.

### Required Artifacts

All artifacts that the 18 plans name exist and are not stubs (checked with `verify.artifacts`; its one complaint is that `namescope/` is a directory).

| Artifact | Status | Details |
|---|---|---|
| `crates/uno-element/src/theme_animation_base.rs`, `theme_animations.rs` | ⚠️ ORPHANED | Complete and tested, but no product code starts them |
| `crates/uno-anim/src/*`, `crates/uno-styling/src/*`, `crates/uno-binding/src/*` | ✓ VERIFIED | In use, suites green |
| `crates/uno-element/src/visual_state_manager.rs`, `layout_transition.rs`, `data_template.rs` | ✓ VERIFIED | In use, suites green |
| `size-budget.toml` | ✓ VERIFIED | See truth 6 |

### Key Link Verification

`verify.key-links` reports 0 for nearly all links because it looks for file paths in Rust code. A search for the module names found 32 of 38, and I read the other six.

| Link | Status | Evidence |
|---|---|---|
| `control.rs` to the state triggers | ✓ WIRED | `initialize_state_triggers` at control.rs:276 and 410 |
| `property_path_listener.rs` to the observable vector | ✓ WIRED | Through `BindableObject`, as planned; `bindable_object` 9 passed |
| Easing functions to the animations | ✓ WIRED | `double_animation.rs:24, 150` |
| Template definition scope to the template | ✓ WIRED | `definition_scope_resolves_template_member_and_not_unrelated_element` passed |
| `theme_animations.rs` to `CompositeTransform` | ✓ WIRED | Through `theme_generator.rs:35-42` |
| `state_change.rs` to the VSM | ✓ WIRED | Through the re-export of `uno_element` |
| Theme animation to `Storyboard.Children` | ✗ NOT_WIRED | The gap above |

### Data-Flow Trace (Level 4)

Not applicable. This phase has no artifacts that render dynamic data.

### Behavioral Spot-Checks

From the logs of the full gate on 25829921.

| Behavior | Result | Status |
|---|---|---|
| Whole suite | 5,914 passed, 0 failed, 1 ignored (a doc example in `control_template.rs`) | ✓ PASS |
| The six crates of this phase | 4,001 passed, 0 failed | ✓ PASS |
| `port-status`, `stub-gate`, `core-purity`, `api-gen check`, `capi-header-check` | No violation | ✓ PASS |
| `image-diff --all` | 84 goldens, 0 failed | ✓ PASS |
| `cargo xtask size` and its canary | Within the budget; the canary fails as it should | ✓ PASS |

### Probe Execution

This phase has no `scripts/*/tests/probe-*.sh` probes. SKIPPED.

### Requirements Coverage

The plans declare 17 requirement IDs. RES-05 is now mapped to Phase 11, which finished it; the other 16 are mapped to this phase. No ID is orphaned.

| Requirement | Status | Evidence |
|---|---|---|
| RES-01, RES-03, RES-04 | ✓ SATISFIED | truth 1 |
| RES-02, RES-05 | ✓ SATISFIED | truth 2 |
| TMPL-01 to TMPL-05 | ✓ SATISFIED | truth 4 |
| BIND-01, BIND-02, BIND-04 | ✓ SATISFIED | truth 5 |
| ANIM-01, ANIM-02, ANIM-04 | ✓ SATISFIED | truth 3, timing half; `dependent_seam` 6 passed |
| ANIM-03 | ✗ BLOCKED | "Theme animations and transitions used by the Fluent templates": the transitions run from the layout pass, the theme animations do not. REQUIREMENTS.md still ticks it |

### Anti-Patterns Found

| File | Pattern | Severity | Impact |
|---|---|---|---|
| `crates/uno-theme-fluent/src/compiled/helpers.rs:439` | A child that cannot be added is skipped without a report | 🛑 Blocker (part of the gap) | A compiled app shows no sign that the animation is missing |

No `TBD`, `FIXME` or `XXX` marker in the covered source files.

### Human Verification Required

None. The owner can choose between a fix and an override for the gap.

### Gaps Summary

One gap: the theme animations of the Fluent templates (SC3, ANIM-03) exist, but a storyboard does not take them, so they never run in an app. The rest of the phase holds: 4,001 tests in its six crates pass, and all tests of 2026-12-18 are still there or have a replacement.

---

_Verified: 2026-12-29T14:14:24Z_
_Verifier: Claude (gsd-verifier)_
