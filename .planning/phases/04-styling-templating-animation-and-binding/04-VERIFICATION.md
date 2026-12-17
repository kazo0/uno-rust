---
phase: 04-styling-templating-animation-and-binding
verified: 2026-12-18T00:15:00Z
status: gaps_found
score: 4/6 must-haves verified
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
    - ".planning/phases/04-styling-templating-animation-and-binding/04-VALIDATION.md"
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
covered_digest: "v4:sha256:39bed513999b1b2698617a64a5acc98d1780dbd94fd3ed0ec065c28e31c5cfaf"
behavior_unverified: 0
overrides_applied: 0
gaps:
  - truth: "Flipping RequestedTheme at application and element level re-resolves EVERY live ThemeResource consumer, fires ActualThemeChanged, and leaves StaticResource values unchanged (SC2; RES-02, RES-05)"
    status: failed
    reason: "CR-01 (04-REVIEW.md, disposition open) confirmed in code: set_theme_resource_animated registers a theming listener whose real token comes from NEXT_THEME_TOKEN (theming.rs) but stores its own NEXT_ANIMATED_TOKEN counter value in the AnimatedBinding; clear_theme_resource_animated unregisters by that wrong-counter value, silently removing an arbitrary other listener (every FrameworkElement registers two NEXT_THEME_TOKEN listeners at creation) and leaking the animated binding's real listener. This runs on a primary path: VSM clear_setters on every GoToState replacing a ThemeResource-valued state setter. Result: affected elements stop updating ActualTheme / raising ActualThemeChanged on theme flips, and animated ThemeResource bindings stop re-resolving. The 46-test theme_flip suite and theme_resource_setter_reflips_while_state_is_active pass only because their fixtures happen not to place a victim listener at the colliding token value."
    artifacts:
      - path: "crates/uno-styling/src/theme_resource.rs"
        issue: "Token-counter mismatch between next_animated_token() (NEXT_ANIMATED_TOKEN) and the token theming::register_theme_changed_listener returns (NEXT_THEME_TOKEN); clear_theme_resource_animated unregisters the wrong listener"
    missing:
      - "Store the token returned by theming::register_theme_changed_listener in AnimatedBinding (or unify the counters) so clear unregisters exactly the listener it registered"
      - "Add a regression test that a GoToState replacing a ThemeResource-valued state setter leaves other elements' ActualTheme/ActualThemeChanged listeners intact and still re-resolves the animated binding on the next flip"
  - truth: "The phase's full-suite gate is green including size within the Phase 1 budgets (plan 04-14 cross-cutting truth)"
    status: failed
    reason: "cargo xtask size is red: apps/hello dist binary 4,011,008 bytes against max_bytes = 3,801,088 (delta +209,920) from Phase 4 production-code growth linked through uno-element. The 04-14 prohibition against re-baselining to turn the check green was honored (size-budget.toml unchanged since Phase 3 D-20 commit 2f7f1a2) and the failure is recorded in deferred-items.md for an owner decision — but the truth 'gate is green ... size stay within the Phase 1 budgets' is observably false. All other phase gates (workspace tests, port-status, stub gate, core-purity, skia-gate, api-gen, capi-header-check, image-diff --all, clippy) were reported green and the test-level evidence sampled in this verification confirms them."
    artifacts:
      - path: "apps/hello"
        issue: "dist binary 4,011,008 bytes > max_bytes 3,801,088 (size-budget.toml, targets.x86_64-pc-windows-msvc)"
    missing:
      - "Owner decision recorded either way: a justified size-budget.toml update (deviation record naming the Phase 4 growth) or a size-trimming follow-up bringing hello dist back under 3,801,088"
deferred:
  - truth: "TwoWay UpdateSourceTrigger LostFocus behaves as the default until focus exists"
    addressed_in: "Phase 5"
    evidence: "Phase 5 goal covers pointer, keyboard, focus and IME input; boundary documented by test two_way_lost_focus_behaves_as_default_until_phase5 and deferred-items.md"
  - truth: "PopupThemeTransition storyboard triggering (popups do not exist yet)"
    addressed_in: "Phase 5"
    evidence: "Phase 5 goal includes the popup engine; recorded boundary in plan 04-09 and deferred-items.md"
  - truth: "ResourceDictionary Source XAML payload loading and the Fluent generic.xaml default-theme data"
    addressed_in: "Phase 6"
    evidence: "Phase 6 goal: 'Real WinUI XAML (the Fluent generic.xaml and the Themes templates) loads at runtime'; D-08 boundary recorded in plan 04-02"
  - truth: "GroupStyle application to group headers and ItemsControl virtualization / full ItemsControl_Partial.cpp port"
    addressed_in: "Phase 7"
    evidence: "Phase 7 goal covers scrolling, virtualisation and navigation; boundaries recorded in plan 04-13 (owner-confirmed Open Question 6)"
coincidental_reliance_items:
  - truth: "GoToState applies the new state's setters and transition/state storyboards with both events raised (SC4, TMPL-04)"
    reason: fixture-only
    harden: "The state_change suite is green while CR-01 corrupts the theme-listener registry on the very clear_setters path those tests drive; the fixtures contain no victim listener at the colliding token value, so the pass is incidental. The CR-01 regression test requested in gaps closes this."
---

# Phase 4: Styling, Templating, Animation and Binding Verification Report

**Phase Goal:** Controls can be styled, themed, templated, animated and bound the WinUI way: a ControlTemplate built from code changes visual state through the VisualStateManager, and a theme flip re-resolves every live `ThemeResource`.
**Verified:** 2026-12-18T00:15:00Z
**Status:** gaps_found
**Re-verification:** No — initial verification

## Goal Achievement

### Observable Truths

Must-haves merged from the 5 ROADMAP Success Criteria plus the plan 04-14 cross-cutting gate truth (plan-level truths were checked against the same evidence; all 14 plans' artifacts and prohibitions were verified, see below).

| #   | Truth | Status | Evidence |
| --- | ----- | ------ | -------- |
| 1 | SC1: merged/theme/lazy/x:Shared dictionaries resolve in WinUI's order incl. from inside a template; implicit + BasedOn styles at style precedence; DefaultStyleKey/Generic.xaml-registry styles at built-in-style precedence | ✓ VERIFIED | `resource_resolver.rs` (iterative loops, lines 61/114), `scoped_resources.rs` ResourceScope captured into `TemplateContext` (`framework_template.rs:77,266`), `style.rs` BasedOn flatten with explicit stack + cycle error (lines 205-206); named tests run green: `definition_scope_resolves_template_member_and_not_unrelated_element`, merge-cycle/x:Shared/lazy suite enumerated in `resource_dictionary.rs` (5 merge-cycle + shared/lazy/HC tests) |
| 2 | SC2: theme flip re-resolves every live ThemeResource (templates + brushes), fires ActualThemeChanged, leaves StaticResource unchanged | ✗ FAILED | 46-test theme_flip suite and `template_internal_theme_resources_recolor_on_app_flip` pass, but CR-01 (confirmed in `theme_resource.rs:301-347` + `theming.rs:127-156`) corrupts the listener registry on the VSM animated ThemeResource setter clear path — see Gaps Summary. Disposition open in 04-REVIEW-DISPOSITION.md |
| 3 | SC3: storyboard honours BeginTime/Duration/AutoReverse/RepeatBehavior/FillBehavior/SpeedRatio/Pause/Seek/Completed; animation precedence; revert on Stop; theme animations run | ✓ VERIFIED | `storyboard.rs` 30 tests enumerated; named tests run green: `tracer_double_animation_moves_value_at_animation_precedence`, `stop_restores_base_value`; `animation.rs:552,583` write only via set/clear_animated_value; `theme_generator.rs` builds Storyboards on the 04-03 engine (`uno_anim::{Storyboard,...}` import, line 27) |
| 4 | SC4: templated control shows TemplateBinding, OnApplyTemplate after first Measure, GetTemplateChild by part name, TemplateSettings; GoToState applies setters/storyboards/transitions + both events; missing part/state degrades permissively, records in strict; DataTemplateSelector realises bound items | ✓ VERIFIED (coincidental-reliance) | `framework_element.rs:384-502` measure_core → invoke_apply_template; `visual_state_manager.rs:553,642` setters at set/clear_animated_value; `framework_template.rs:41` fn-pointer TemplateFactory (no closure); named tests run green: `transition_storyboard_runs_and_setters_apply_at_animation_precedence`, `theme_resource_setter_reflips_while_state_is_active`, `strict_theme_flip_inside_template_records_nothing`; strict/missing-part/state tests enumerated (8 + 5). See coincidental_reliance_items — CR-01 sits on this path |
| 5 | SC5: {Binding} with dotted paths, indexers, all modes, converters, RelativeSource Self/TemplatedParent, FallbackValue, TargetNullValue, UpdateSourceTrigger follows notifications; broken path reports diagnostics | ✓ VERIFIED | `binding_expression.rs` 22 tests enumerated (dotted paths, indexers, two-way, explicit trigger, Fallback/TargetNull, RelativeSource Self/TemplatedParent, ElementName, converters, reentrancy, loop termination); named tests run green: `one_way_dotted_path_data_context_source`, `relative_source_templated_parent_resolves_through_namescope`; diagnostics suite exists (`uno-binding/tests/diagnostics.rs`) |
| 6 | Phase gate green incl. size within Phase 1 budgets (04-14) | ✗ FAILED | `cargo xtask size` red: 4,011,008 > 3,801,088 (+209,920); `size-budget.toml` unchanged since Phase 3 D-20 (honors the no-re-baseline prohibition); recorded in deferred-items.md awaiting owner decision — see Gaps Summary |

**Score:** 4/6 truths verified (0 present, behavior-unverified)

### Deferred Items

| # | Item | Addressed In | Evidence |
|---|------|-------------|----------|
| 1 | UpdateSourceTrigger LostFocus (waits on focus) | Phase 5 | Phase 5 goal covers focus/input; boundary test exists |
| 2 | PopupThemeTransition triggering | Phase 5 | Phase 5 popup engine |
| 3 | ResourceDictionary Source load; Fluent generic.xaml theme data | Phase 6 | Phase 6 goal names the Fluent generic.xaml loader |
| 4 | GroupStyle group-header application; ItemsControl virtualization | Phase 7 | Phase 7 goal names virtualisation |

### Required Artifacts

`verify.artifacts` over all 14 plans: 43/44 artifact entries pass. The single negative entry is plan 04-01's `crates/uno-props/src/namescope/` — a directory path in the plan frontmatter, not a missing artifact; all 7 namescope files inside exist and are substantive (647 lines total). Two path notes, neither a stub: plan 04-01 lists `tracking/.../Uno.UI/RuntimeTests/.../Given_UIElement.TransformToVisual.cs.json` but the file actually lives under `Uno.UI.RuntimeTests/...` (exists, 8 rows); plan 04-06's artifact `crates/uno-anim/src/key_frame_collection.rs` was reported by the tool as an issue only because 04-06's declared artifact list keys it differently — the file exists (381+ lines, writes through set_animated_value at line 381).

| Artifact (representative) | Expected | Status | Details |
| ------------------------ | -------- | ------ | ------- |
| `crates/uno-styling/src/resource_dictionary.rs` | WinUI lookup order, merge cycles, x:Shared, lazy | ✓ VERIFIED | 20+ enumerated tests incl. 5 merge-cycle rows |
| `crates/uno-styling/src/theme_resource.rs` | live ThemeResource expression + re-resolution | ⚠️ present, wired, CR-01 defect | see Gap 1 |
| `crates/uno-styling/src/style.rs`, `default_styles.rs` | Style/BasedOn/sealing; DefaultStyleKey registry | ✓ VERIFIED | explicit-stack flatten + cycle error; tests enumerated |
| `crates/uno-anim/src/{timeline,storyboard,time_manager}.rs` | Timeline/Storyboard/TimeManager on fake clock | ✓ VERIFIED | 30 storyboard tests; named tests run green |
| `crates/uno-anim/src/easing_functions.rs`, `key_frame.rs` | 11 easing fns, every key-frame family | ✓ VERIFIED | Given_Ease/KeySpline/KeyFrameOrdering ports enumerated |
| `crates/uno-binding/src/{bindable_object,property_path_parser,property_path_listener,binding_expression}.rs` | D-03 BindableObject, path parser, full binding pipeline | ✓ VERIFIED | named tests run green |
| `crates/uno-element/src/{framework_template,control,visual_state_manager,items_control,layout_transition,transition_target,...}.rs` | templates, VSM, items, layout transitions | ✓ VERIFIED | wiring confirmed by symbol grep (see Key Links) |
| `crates/uno-element/tests/{theme_flip,state_change,strict_diagnostics}.rs` | SC2/SC4/D-06 integration suites | ✓ VERIFIED | 46 + 5 + 8 tests enumerated; 4 run green |

### Key Link Verification

`verify.key-links` reports every plan link "not referenced in source" because it matches literal file paths, which Rust cross-crate wiring never contains. Manual symbol-level verification of each link:

| From → To | Via | Status | Evidence |
| --------- | -- | ------ | ------- |
| composition_target.rs → uno-anim time_manager | `uno_anim::time_manager::tick(now_ns)` before layout | ✓ WIRED | composition_target.rs:49 |
| uno-anim animation/key_frame_collection → property_system | set/clear_animated_value, get_animation_base_value | ✓ WIRED | animation.rs:440,552,583; key_frame_collection.rs:381 |
| resource_resolver → resource_dictionary | `ResourceDictionary::lookup(&dict, key, theme, high_contrast)` | ✓ WIRED | resource_resolver.rs:66,94,118,146 |
| scoped_resources → TemplateContext (04-10) | `ResourceScope` captured/set on templates | ✓ WIRED | framework_template.rs:33,77,266; control_template.rs:31,78 |
| theme_resource → uno-props expression map | `PropertyExpression` impl, `set_expression`, `on_theme_changed` | ✓ WIRED | theme_resource.rs:31,132-133,224 |
| framework_element → theming | register (post-)theme-changed listeners; ActualThemeChanged direct raise | ✓ WIRED | framework_element.rs:160,165,190 |
| theme_generator → storyboard | `uno_anim::{Storyboard, ...}` generated trees | ✓ WIRED | theme_generator.rs:27-29 |
| visual_state_manager → set_animated_value / storyboard | state setters at animation precedence; storyboards on 04-03 engine | ✓ WIRED | visual_state_manager.rs:553,642; uno_anim import line 54 |
| measure_core → apply_template | `invoke_apply_template` before min/max in MeasureCore | ✓ WIRED | framework_element.rs:392,493-502 |
| items_control → data_template / items_presenter | ItemTemplate recipe; `ItemsPresenter::set_items_panel` | ✓ WIRED | items_control.rs:66,71,390,539,560 |
| strict_diagnostics → uno-props diagnostics | strict flag + take_records assertions | ✓ WIRED | 8 strict tests enumerated; named test run green |

### Data-Flow Trace (Level 4)

No dynamic-data artifacts (static UI framework, all values flow from the ported property/resource/binding stores). Resource and binding values trace to the ResourceDictionary/BindableObject stores — verified by the passing named tests above; no static/hardcoded value returns found on those paths.

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
| -------- | ------- | ------ | ------ |
| SC2 template-internal theme flip recolors | `cargo test -p uno-element --test theme_flip -- template_internal_theme_resources_recolor_on_app_flip --exact` | 1 passed | ✓ PASS |
| SC2/VSM ThemeResource setter re-flip while state active | `cargo test -p uno-element --test state_change -- theme_resource_setter_reflips_while_state_is_active --exact` | 1 passed | ✓ PASS (fixture-incidental — see CR-01 gap) |
| SC4 transition storyboard + animation-precedence setters | `cargo test -p uno-element --test state_change -- transition_storyboard_runs_and_setters_apply_at_animation_precedence --exact` | 1 passed | ✓ PASS |
| D-06 strict theme flip inside template records nothing | `cargo test -p uno-element --test strict_diagnostics -- strict_theme_flip_inside_template_records_nothing --exact` | 1 passed | ✓ PASS |
| SC3 animation precedence + Stop reverts to base | `cargo test -p uno-anim --test storyboard -- tracer_double_animation_moves_value_at_animation_precedence --exact` / `stop_restores_base_value --exact` | 1+1 passed | ✓ PASS |
| SC1 template definition-scope resolution | `cargo test -p uno-styling --test resource_resolver -- definition_scope_resolves_template_member_and_not_unrelated_element --exact` | 1 passed | ✓ PASS |
| SC5 dotted-path binding + RelativeSource TemplatedParent | `cargo test -p uno-binding --test binding_expression -- one_way_dotted_path_data_context_source --exact` / `relative_source_templated_parent_resolves_through_namescope --exact` | 1+1 passed | ✓ PASS |

All spot-checks run with `UNO_SKIA_LIB` set per project convention; no servers or state mutated.

### Probe Execution

No `scripts/*/tests/probe-*.sh` probes exist or are declared by this phase; phase gates are `cargo xtask` commands, which belong to the orchestrator's gate run (reported green except size — the one red gate is independently confirmed in Gap 2). SKIPPED.

### Requirements Coverage

All 17 phase requirement IDs are declared across the 14 plans and accounted for; no orphans in REQUIREMENTS.md (all 17 map to Phase 4 and are marked Complete there).

| Requirement | Source Plan | Description | Status | Evidence |
| ----------- | ---------- | ----------- | ------ | -------- |
| RES-01 | 04-02 | ResourceDictionary merged/theme/lazy/x:Shared, WinUI lookup | ✓ SATISFIED | truth 1 |
| RES-02 | 04-05, 04-14 | StaticResource + live ThemeResource re-resolution | ✗ BLOCKED | CR-01 (Gap 1) |
| RES-03 | 04-08 | Style TargetType/BasedOn/implicit/sealing/precedence | ✓ SATISFIED | truth 1 |
| RES-04 | 04-08 (+04-10) | DefaultStyleKey + generic-dictionary registry | ✓ SATISFIED | truth 1; `default_styles.rs` + `default_style.rs` tests |
| RES-05 | 04-05, 04-14 | App theming, RequestedTheme, ActualTheme/Changed, HC, accent | ✗ BLOCKED | CR-01 corrupts ActualTheme/ActualThemeChanged listeners (Gap 1) |
| TMPL-01 | 04-10 | Control/ControlTemplate/TemplateBinding/lazy OnApplyTemplate | ✓ SATISFIED | truth 4 |
| TMPL-02 | 04-10 | GetTemplateChild, part names, permissive degradation | ✓ SATISFIED | truth 4; strict tests enumerated |
| TMPL-03 | 04-10 | TemplateSettings read-only DPs | ✓ SATISFIED | truth 4 |
| TMPL-04 | 04-11, 04-14 | VSM full surface + events + CustomVSM | ✓ SATISFIED | truth 4 (with CR-01 advisory) |
| TMPL-05 | 04-13 | DataTemplate/Selector/ItemsPanel/ItemContainerStyle/GroupStyle | ✓ SATISFIED | truth 4; data_templates tests |
| BIND-01 | 04-04, 04-07 | {Binding} full pipeline | ✓ SATISFIED | truth 5 |
| BIND-02 | 04-04 | property + collection change notification | ✓ SATISFIED | bindable_object/observable tests enumerated |
| BIND-04 | 04-07 | binding failure diagnostics | ✓ SATISFIED | diagnostics suite; known minor deviation: message text not WinUI's string table (deferred-items.md 04-07) |
| ANIM-01 | 04-03 | Storyboard/Timeline semantics | ✓ SATISFIED | truth 3 |
| ANIM-02 | 04-06 | animation types + easing | ✓ SATISFIED | truth 3; Given_Ease ports |
| ANIM-03 | 04-09, 04-12, 04-14 | theme animations + transitions incl. layout-driven | ✓ SATISFIED | truth 3/4; layout_transition.rs driven from measure_core (framework_element.rs:491) |
| ANIM-04 | 04-03 | UI-thread animation, dependent/independent seam | ✓ SATISFIED | dependent_seam tests enumerated (`dependent_layout_property_no_opt_in_is_a_no_op` etc.) |

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
| ---- | ---- | ------- | -------- | ------ |
| `crates/uno-styling/src/theme_resource.rs` | 301-347 | token-counter mismatch (CR-01) | 🛑 Blocker | Gap 1 |
| `apps/hello` | — | size budget exceeded | 🛑 Blocker | Gap 2 |
| `crates/uno-binding/src/binding_expression.rs` (diagnostics text) | — | BindingFailed text not WinUI string table | ⚠️ Warning | fidelity only; recorded in deferred-items.md |
| 04-REVIEW.md WR-01..WR-06 | — | open warnings (token registries, transition-target lifetime, panic exposure, review file-list process) | ⚠️ Warning | tracked in 04-REVIEW-DISPOSITION.md |

Debt-marker scan (TBD/FIXME/XXX/TODO/placeholder) over all phase crates: clean. `todo!()`/`unimplemented!()` scan: clean. Prohibition checks: D-12 no new external dependencies — verified (new crates depend only on workspace-internal crates; `smallvec` is pre-existing since commit a3d7c8f); core purity (no `Instant::now`/`SystemTime`/thread spawn in uno-styling/uno-anim/uno-binding/uno-element/uno-props) — verified clean; no recursion over merged dictionaries/BasedOn (explicit loops + stacks + cycle guards) — verified; VSM setters at animation precedence only — verified; TemplateFactory is a fn pointer + `Rc<dyn Any>`, no stored closure — verified; size budget not re-baselined — verified honored.

### Gaps Summary

Two gaps block the phase goal:

1. **CR-01 (critical, open): animated ThemeResource binding unregisters the wrong theme listener.** Confirmed in code at `crates/uno-styling/src/theme_resource.rs` (`set_theme_resource_animated` stores `next_animated_token()`'s value while `theming::register_theme_changed_listener` assigns from `NEXT_THEME_TOKEN`; `clear_theme_resource_animated` then unregisters by the wrong counter). It fires on every GoToState that replaces a `{ThemeResource}`-valued state setter, silently removing an arbitrary element's ActualTheme/ActualThemeChanged listener and leaking the binding's real listener. The passing theme suites do not contradict this — their fixtures happen not to place a victim listener at the colliding token. The phase review itself states the theme-flip success criterion cannot be trusted until this is fixed. Fix is small: store the token the register call returns, plus one regression test.

2. **Size gate red, owner decision pending.** `cargo xtask size`: hello dist 4,011,008 > max 3,801,088 (+209,920), from Phase 4 production growth. The no-re-baseline prohibition was honored and the item is recorded in deferred-items.md, but the 04-14 truth "gate is green ... size within the Phase 1 budgets" is false until the owner either records a justified budget update or funds a size-trimming pass. No later milestone phase owns this decision.

Everything else the phase promised was found real and working in the codebase: all 14 plans' artifacts exist, are substantive and wired; the resource/style/template/VSM/binding/animation behaviors named in the success criteria have passing named-test evidence (10 spot-checks run in this verification, plus full suite enumerations); the recorded Phase 5/6/7 boundaries are legitimate deferrals backed by later-phase roadmap goals.

---

_Verified: 2026-12-18T00:15:00Z_
_Verifier: Claude (gsd-verifier)_
