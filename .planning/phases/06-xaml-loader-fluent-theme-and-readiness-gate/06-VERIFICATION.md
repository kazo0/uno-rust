---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
verified: 2026-12-29T14:19:22Z
revision: 7945ad94
status: passed
score: 5/5 success criteria verified (SC2 via owner override); 12/12 requirement IDs accounted for; all project CI gates green
covered_files: [".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-01-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-01-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-02-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-02-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-03-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-03-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-04-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-04-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-05-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-05-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-06-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-06-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-07-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-07-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-08-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-08-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-09-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-09-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-10-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-10-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-11-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-11-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-12-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-12-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-13-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-13-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-14-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-14-SUMMARY.md", "TOOLCHAIN.md", "size-budget.toml", "tools/xtask/src/corpus_unknowns.rs", "tracking/deviations/06-11-sc2-scope-override.md", "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionary.cs.json", "tracking/xaml-unknowns-baseline.txt"]
covered_digest: "v4:sha256:d50a410a25c487ac4f4227be7a4aed723e291d3ade0764bd997dd08995ccc840"
behavior_unverified: 0
overrides_applied: 1
overrides:
  - must_have: "Themes (127) and Toolkit (49) corpus parse into the IR; platform prefixes and mc:Ignorable resolve per platform id; every unknown is in a ranked report that contains only deferred v2 controls"
    reason: "Narrowed by owner decision (G-06-01): the parsed corpus is the Fluent corpus as landed (114 Uno.UI.FluentTheme files, the generated merged themeresources.xaml and Material AppBarButton.xaml); the Uno.Themes and Toolkit corpora are not vendored; the unknowns report is fully attributed (deferred-v2 / phase-7..phase-10) and ratcheting, enforced by `cargo xtask corpus-unknowns --check`; see tracking/deviations/06-11-sc2-scope-override.md."
    accepted_by: "Steve Bilogan"
    accepted_at: "2026-12-18T00:00:00Z"
re_verification:
  previous_status: passed
  previous_score: "5/5 success criteria verified (SC2 via owner override)"
  previous_verified: 2026-12-19T06:00:00Z
  what_changed: "Eight covered files changed after c21edd5: toolset notes, size budget, five test inventories and the unknowns baseline (142 to 89 names). Phases 7 to 9 and quick tasks also extended the loader. Of the 2,653 tests of that time, 10 are gone by name, each replaced or obsolete because the feature was finished"
  gaps_closed: []
  gaps_remaining: []
  regressions: []
human_verification_resolved:
  - "06-UAT.md, 2026-12-19: 4 of 4 answered pass by the owner (APP-05 member table; the reading of the SC5 counters; WR-08; WR-05). STATE.md records WR-05 and WR-08 as accepted limitations"
advisory:
  - finding: "The loader drops the theme animations inside the storyboards of the Fluent templates (error 'Children: InvalidArgument'), so the templates load without them"
    category: other
    reason: "Counted as a gap of Phase 4 SC3, see 04-VERIFICATION.md. No criterion of this phase names theme animations, and the Fluent Button and the Material AppBarButton have none"
    evidence_status: "code inspection: object_writer.rs line 1124 and parallel_timeline.rs line 27"
  - finding: "XAML-01 has known leftovers: TransitionCollection, TextHighlighterCollection, TextRangeCollection and ItemsControl.GroupStyle take no children in XAML, and an attribute and a property element for the same member are both accepted"
    category: other
    reason: "Recorded in 11 deferred-items.md. The defects of the milestone audit in this area (N3, N4, N5, W9) are fixed by quick tasks 261227-vgf and 261228-g48"
    evidence_status: "recorded defects"
  - finding: "Nine of the 89 baseline names point to Phase 7 or Phase 8, which are complete"
    category: documentation
    reason: "Every name still has one of the five allowed classes, so the override and the gate hold. The labels no longer tell who will do the work"
    evidence_status: "tracking/xaml-unknowns-baseline.txt: deferred-v2 80, phase-7 5, phase-8 4"
  - finding: "Errors of deferred XAML content are only read by tests (W11 of the milestone audit)"
    category: other
    reason: "Known and open in the audit. SC3 is about parse errors and the strict gate, and both work"
    evidence_status: "recorded defect"
  - finding: "No host calls DisplayInformation::notify_dpi_changed, so the DpiChanged event never comes in an app (N12 of the milestone audit)"
    category: other
    reason: "Known; the audit moves it to the next milestone. SC4 asks that the service is callable, and it is. The window itself follows a change of scale through its own input event"
    evidence_status: "recorded defect; grep finds callers only in tests"
---

# Phase 6: XAML Loader, Fluent Theme and Readiness Gate Verification Report

**Phase Goal:** Real WinUI XAML (the Fluent `generic.xaml` and the Themes templates) loads at runtime into the Rust object model, a templated Button reacts to input, an application launches, and the C ABI proves it can host a foreign subclass before the control wave starts.
**Verified:** 2026-12-29T14:19:22Z at 7945ad94
**Status:** passed
**Re-verification:** Yes. Covered files changed after the report of 2026-12-19, so it was stale.

## Result

All five success criteria still hold, SC2 through the override that the owner accepted on 2026-12-18. No truth changed state and nothing got worse. The four questions for the owner in the last report were answered in `06-UAT.md` on 2026-12-19, so no check by a person is open.

One thing to know when reading "the Fluent theme loads": the loader drops the theme animations inside the templates' storyboards. That is reported as a gap of Phase 4 (SC3), not here.

No build or test was run for this report. The test results come from the full gate on 25829921 (5,914 passed, 0 failed, 1 ignored), and HEAD has the same code (`git diff 25829921 HEAD` is empty outside `.planning`). CI is green on 7945ad94.

## Goal Achievement

### Success criteria

| # | Criterion | Status | Evidence |
|---|-----------|--------|----------|
| 1 | Material `AppBarButton.xaml` and the Fluent Button section load through `XamlReader.Load`, `LoadComponent` and dictionary-from-URI; the templated Button changes state with WinUI's part and state names | ✓ VERIFIED | `material_app_bar_button_loads_through_xaml_reader_and_load_component`, `fluent_button_section_loads_from_uri_and_from_the_registered_dictionary` and `button_pointer_input_drives_the_fluent_visual_states` passed. Suites: `corpus` 10, `template_contract` 13, `loader` 40, `dictionary` 32. Focus shows through the focus visual, because the pinned template has no Focused state (deviation 06-09) |
| 2 | The corpus parses; prefixes and `mc:Ignorable` resolve; the report of unknown names is ranked | ✓ PASSED (override) | Accepted by Steve Bilogan on 2026-12-18. Against the narrowed wording: `every_vendored_file_parses_under_the_default_profile` still checks 114 files, `conditional` 16 and `conditional_namespace_files_keep_the_expected_branch` passed, and all 89 unknown names have a class |
| 3 | A parse error has file, line and column; strict mode turns unresolved names into a failing CI check | ✓ VERIFIED | `diagnostics` 16 passed; the four `xaml_strict` fixtures fail as they should; `ci.yml:72` runs `cargo xtask xaml-strict`. The owner accepted that the gate does not build every lazy Fluent entry (WR-08) |
| 4 | An `Application` launches a Window; `ms-appx`, `x:Uid`, `x:Load`; the platform services are callable or return `NotSupported` | ✓ VERIFIED | `application` 4 and 8, `resources` 18, `deferred` 10, `appmodel` 15, `resource_loader` 10, `element_stub` 18 passed, with `every_unsupported_member_returns_not_supported_naming_type_member` |
| 5 | A C program subclasses `Control`, loads a template, binds to its view-model, handles `Click`, and ends with the counters at zero | ✓ VERIFIED | `capi-readiness-gate`: every check ok, among them `measure_callback_invoked`, `binding_follows_host_change`, `click_handled`, `live_handles_zero`, `live_objects_back_to_start` and `stale_handle_after_teardown`. The owner accepted the reading of "at zero" |

**Score:** 5/5 (1 by override), 0 present but behavior-unverified.

## What changed since 2026-12-19

| Area | Then | Now |
|---|---|---|
| Unknown names in the Fluent corpus | 142 | 89: deferred-v2 80, phase-7 5, phase-8 4 |
| Size gate | 4,289,536 of 4,290,048 bytes | 6,931,456 of 7,119,974 bytes. The budget is the measured size plus 5 %, an owner decision of 2026-12-22 |
| Loader | Runtime only | Shares one front end with the compiler of Phase 9, and takes event attributes, mixed text and more string forms |
| Whitespace in mixed text | Every run trimmed (deferred from 06-09) | Fixed by f545662a; `text_block_whitespace` 3 passed |
| APP-05 | Named the browser too | Amended by the owner on 2026-12-26: the browser services are APP-13 |
| ABI-02 | Named input callbacks | Amended by the owner on 2026-12-26: input callbacks are ABI-06. The C program of SC5 does not need them |

### Tests that no longer exist

| Then | Now |
|---|---|
| Five tests of `template_contract.rs`: `styles_are_registered_and_target_their_control`, `template_parts_exist_with_their_types`, `every_requested_state_exists_and_groups_are_exact`, `setters_target_real_properties_and_set_values`, `focus_visual_setters_are_the_focus_contract` | One data-driven suite for every control (d24bcf14, CTRL-04); 13 passed |
| `create_by_name_slider_is_not_activatable` | None needed: Slider can be created since it was ported (1af73624) |
| `two_way_lost_focus_behaves_as_default_until_phase5` | `two_way_lost_focus_waits_while_the_target_has_focus`, `two_way_lost_focus_needs_a_ui_element` |
| `try_focus_async_completes_on_later_pump` | `try_focus_async_completes_synchronously` (deviation 08-27) |
| `release_on_unload_drops_the_image_frames` | `release_on_unload_keeps_the_drawn_surface_and_opens_once` (deviation 07-23) |
| `gesture_holding_requires_min_pressure` | `gesture_holding_starts_at_any_pressure` (11-17) |

## Gates

| Gate | Result |
|---------|--------|
| Workspace tests | 5,914 passed, 0 failed, 1 ignored |
| `port-status --check` | No violation; no `awaiting:06-` row is left |
| `corpus-unknowns --check` | 89 names, all in the baseline |
| `size` | Within the budget; the canary fails as intended |
| `stub-gate`, `core-purity`, `xaml-strict`, `skia-gate` | No violation |
| `capi-header-check`, `api-gen check` | ok |
| `capi-readiness-gate` | All checks ok |

## Closed gaps, checked again

| Gap | Status | Evidence today |
|-----|--------|---------------------------|
| G-06-01 (SC2 scope) | Closed (override) | The override is in the frontmatter and in `tracking/deviations/06-11-sc2-scope-override.md`. `check_fails_on_an_unattributed_baseline_entry` passed |
| G-06-02 (port-status) | Closed | See the gates |
| G-06-03 (size budget) | Closed | See the gates |

## Artifacts and links

`verify.artifacts` found every file that the 14 plans name. Its only complaints are a directory (`namescope/`) and a path with braces in 06-08. The modules of the plans are used from other modules. No TBD, FIXME or XXX marker is in the loader, the platform services or the covered files.

The covered files of this report are plans, summaries, tracking and budget files, as before. They include no source of the loader, so a later change there alone does not mark this report as stale.

## Requirements coverage

All 12 IDs are claimed by plans, and none is orphaned. REQUIREMENTS.md marks all 12 as Complete.

| ID | Status |
|----|--------|
| XAML-02, XAML-03, XAML-04, XAML-07, TMPL-06, RES-07, APP-01, ABI-04 | ✓ SATISFIED |
| XAML-01 | ✓ SATISFIED, with known leftovers (see the advisory list) |
| RES-06 | ✓ SATISFIED (SC2 via override) |
| APP-05, ABI-02 | ✓ SATISFIED as amended by the owner on 2026-12-26 |

## Advisory (New Scope, Unevidenced)

| # | Finding | Category | Why Advisory |
|---|---------|----------|--------------|
| 1 | The loader drops theme animations in storyboards | other | Gap of Phase 4 SC3 |
| 2 | Some collections cannot be filled in XAML; an attribute and a property element for the same member are both accepted | other | Known, 11 deferred items |
| 3 | Nine baseline names point to the finished Phases 7 and 8: `CornerRadiusToThicknessConverter` with `ConversionKind` and `Multiplier`, `ItemsSource` and `ItemTemplate` of ItemsRepeater, `Visibility` of ProgressBar, `Padding` and `Content` of NavigationViewItemPresenter, `ItemTemplateSelector` of TabViewListView | documentation | The gate checks the class, not whether the phase is over. They need a new owner |
| 4 | Errors of deferred XAML content reach only tests | other | Known, W11 of the milestone audit |
| 5 | The DpiChanged event of `DisplayInformation` never comes in an app, because no host reports the change | other | Known, N12 of the milestone audit |

## Human Verification Required

None. The four items of the last report were answered in `06-UAT.md`:

| Item | Answer |
|---|---|
| APP-05 member table | pass |
| Reading of the live-object counters in SC5 | pass |
| WR-08: the strict gate does not build the lazy Fluent entries | pass; accepted as a limitation |
| WR-05: prefixes in attribute values use the first declaration in the document | pass; accepted as a limitation |

## Gaps Summary

None.

## History

| Date | Tree | Status | Score | Why |
|---|---|---|---|---|
| 2026-12-18 | before 06-11 | gaps_found | 4/5 | G-06-01 scope of SC2, G-06-02 port-status, G-06-03 size |
| 2026-12-19 | c21edd5 | passed | 5/5 | Gaps closed by 06-11 to 06-14; the owner answered four questions |
| 2026-12-29 | 7945ad94 | passed | 5/5 | This report |

---

_Verified: 2026-12-29T14:19:22Z_
_Verifier: Claude (gsd-verifier)_
