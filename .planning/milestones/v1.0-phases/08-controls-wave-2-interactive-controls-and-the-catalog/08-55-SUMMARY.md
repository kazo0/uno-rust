---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 55
subsystem: ui
tags: [fluent, xaml, binding, corner-radius]
requires:
  - phase: 08-41
    provides: TabView and NavigationView golden analysis
  - phase: 08-42
    provides: CheckBox chrome analysis
provides:
  - CornerRadiusFilterConverter with all seven CornerRadiusFilterKind values
  - XAML integration and three Fluent template regression tests
affects: [08-49]
tech-stack:
  added: []
  patterns: [ValueConverter with weak dependency-object owner]
key-files:
  created:
    - crates/uno-element/src/corner_radius_filter_converter.rs
    - crates/uno-theme-fluent/tests/common_styles.rs
    - crates/uno-theme-fluent/tests/tab_view_fluent.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/CommonStyles/CommonStylesTests.mux.cs.json
  modified:
    - api/sources/overrides.json
    - api/model/ids.lock
    - api/model/uno-api.json
    - bindings/c/uno.h
    - crates/uno-meta/src/generated.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-theme-fluent/tests/button_chrome.rs
    - tracking/xaml-unknowns-baseline.txt
key-decisions:
  - "Use each control's template scope to distinguish NavigationView.ContentGrid from the nested item grids."
requirements-completed: [CTRL-02, CTRL-03]
actuals:
  tokens: 9386
  tasks: 2
  commits: 3
plan_head_before: 5e8ffa43fcd1cc826463c01b2e93ddb6d5b724ca
plan_head_after: e87e22b985ff5aeeb05e1742f0734a5cc28c5b48
duration: 9min
completed: 2026-12-20
status: complete
---

# Phase 8 Plan 55: CornerRadiusFilterConverter Summary

Fluent XAML bindings now scale a corner radius and retain a side or extract a single double. The converter reads Filter and Scale at conversion time, ignores a NaN scale and rejects reverse conversion as WinUI does.

## Hand-off lines closed

| Hand-off | Verified result |
| --- | --- |
| 08-41 R4 | The selected TabViewItem's TabContainer has corners (8,8,0,0). RootSplitView has (0,8,8,0). NavigationView.xaml gives its own ContentGrid a separate static (8,0,0,0) resource. |
| 08-42 T1 | NormalRectangle has RadiusX and RadiusY of 4. The other Toggles differences remain for 08-49. |

## Test evidence and commits

- `d8011ed` adds the three template tests. An isolated archive of 5e8ffa4 with the tests and committed fonts showed RadiusX 0 and both filtered corner tuples (0,0,0,0). The JUnit reports each passed RED_EVIDENCE_OK on the corresponding radius assertion. An initial archive lacked fonts and was excluded from this evidence.
- `6041be8` adds the model, generated bindings, activation, converter and the upstream CommonStyles test. All three regressions passed with the converter. The ID ledger gained 11 entries with no changes to existing IDs.
- `e87e22b` removes the three stale converter entries from the corpus baseline.
- The focused Fluent suites passed all 19 tests. The element run passed 2,867 tests with one ignored doctest. API generation, C header, stub, core purity, corpus (89 known names) and template contract checks passed. Focused Clippy passed with existing warnings in framework_theming.rs, navigation_view.rs and keyboard_accelerator_utility.rs.
- Full workspace, catalog matrix completion and port-status --check against the final log remain pending integration. The worktree workspace run compiled before the template lookup corrections.

## Catalog measurements

Before uses the 08-56 sibling's converter-free run. After uses candidates from this worktree, including checked states from the earlier render with the same converter. The references and policy are unchanged. Each pair contains 737,280 pixels.

| Catalog PNG stem | Before | After | Differing pixels | Result |
| --- | ---: | ---: | ---: | --- |
| catalog-tabview-dark-ts100-100 | 0.0080% | 0.0023% | 17 | Pass |
| catalog-tabview-highcontrast-ts100-100 | 0.0091% | 0.0003% | 2 | Pass |
| catalog-tabview-light-ts100-100 | 0.0091% | 0.0023% | 17 | Pass |
| catalog-tabview-light-ts150-100 | 0.0091% | 0.0023% | 17 | Pass |
| catalog-toggles-dark-ts100-100 | 0.7602% | 0.7505% | 5,533 | Fail |
| catalog-toggles-dark-ts100-checked-100 | 0.7654% | 0.7572% | 5,583 | Fail |
| catalog-toggles-highcontrast-ts100-100 | 0.3064% | 0.2889% | 2,130 | Fail |
| catalog-toggles-highcontrast-ts100-checked-100 | 0.3493% | 0.3324% | 2,451 | Fail |
| catalog-toggles-light-ts100-100 | 0.7366% | 0.7228% | 5,329 | Fail |
| catalog-toggles-light-ts100-checked-100 | 0.7397% | 0.7300% | 5,382 | Fail |
| catalog-toggles-light-ts150-100 | 0.7030% | 0.6885% | 5,076 | Fail |

## Deviations from Plan

- [Rule 2] Added the vtable lookup in activation.rs so XAML can instantiate the new type. The type and tests arrived together as recovered work. The three template tests were committed first after replaying them on the base commit.
- [Rule 1] Scoped template lookups to their owners and matched ContentGrid to its actual resource. Used std::slice::from_ref for both single-control renders in button_chrome.rs to resolve the Clippy finding.
- Duration covers resumed execution only. The orchestrator owns state updates and full integration verification.

## Self-Check: PASSED

Verified all 13 paths and the ancestry of all three commits.
