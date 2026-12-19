---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
plan: 12
subsystem: testing
tags: [tracking, port-status, resource-dictionary, gap-closure]
requires:
  - phase: 06-xaml-loader-fluent-theme-and-readiness-gate
    provides: 06-07 / 06-09 SUMMARYs that made the 6 awaiting rows stale
provides:
  - 6 Given_ResourceDictionary rows re-dispositioned (4 awaiting:phase9, 1 awaiting:08-02, 1 n/a)
affects: [06-14, 08-02, phase9]
actuals:
  tokens: 1000
  tasks: 2
  commits: 2
plan_head_before: cf058e8c0ee79045f9cc835caae84986ee42b0c5
plan_head_after: 2714e0e
tech-stack:
  added: []
  patterns: []
key-files:
  created: []
  modified:
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionary.cs.json
key-decisions:
  - "ms-resource Source, generator-emitted Source URI and case-insensitive Source lookup re-pointed to phase9 (no Phase 7/8 plan covers them)"
  - "When_Enumerated_With_StaticResource_Alias is n/a:no-keys-enumerator, matching the existing When_Enumerated precedent"
requirements-completed: [XAML-04, RES-06, RES-07]
duration: 11min
completed: 2026-12-19
status: complete
---

# Phase 6 Plan 12: Given_ResourceDictionary stale-row closure Summary

**The 6 stale Given_ResourceDictionary rows now record their real state. None could be ported without production code, so 4 move to phase9, 1 moves to 08-02 and 1 becomes n/a. port-status reports no Given_ResourceDictionary violation.**

## Performance

- **Started:** 2026-12-19T04:31:39Z
- **Completed:** 2026-12-19T04:42:18Z
- **Tasks:** 2
- **Files modified:** 1

## Re-dispositions

| Row | New disposition | Target | Evidence |
|-----|-----------------|--------|----------|
| When_Created_From_Local_Source_In_Codebehind | awaiting:phase9 | Phase 9 (XAML compiler / dictionary registry) | Upstream sets `Source = ms-resource:///Files/App/Xaml/Test_Dictionary.xaml`. `ResourceDictionary::set_source` (uno-styling resource_dictionary.rs:547) rejects anything except `ms-appx:///`. Uno resolves this URI through ResourceResolver's dictionary table, which its generator fills. |
| When_Created_From_Local_Source_In_Codebehind_Ensure_Lazy | awaiting:phase9 | Phase 9 | Uses the same ms-resource Source (Test_Dictionary_Lazy.xaml). It also needs the test-app types `views:MustNeverBeCreated` / `MustNeverBeCreatedResourceDictionary`, whose constructors throw. |
| When_Resource_In_Merged_Source_Xaml_Check_Source | awaiting:phase9 | Phase 9 | Asserts `AbsoluteUri == ms-resource:///Files/App/Xaml/Test_Dictionary.xaml`, the URI Uno's generator emits for App.xaml's relative Source. The loader stores `ms-appx:///App/Xaml/Test_Dictionary.xaml`. |
| When_External_Source_Miscased | awaiting:phase9 | Phase 9 | Test_Page_Other loads a miscased `ms-appx:///UnO.uI.TESTs...` Source. Uno finds it through `_registeredDictionariesByUri` (OrdinalIgnoreCase, ResourceResolver.cs:49). The package-provider lookup here matches exactly. |
| When_Enumerated_With_StaticResource_Alias | n/a:no-keys-enumerator | none | The body runs `foreach` over XamlControlsResources' Light theme dictionary. The uno-styling ResourceDictionary has no enumerator, and the same file already marks When_Enumerated `n/a:no-keys-enumerator`. |
| When_XamlControlsResources | awaiting:08-02 | 08-02 (Button), PLAN exists, no SUMMARY | Asserts `xcr.ContainsKey(typeof(Button))` and that the value is a Style, i.e. the implicit Fluent Button style. uno-xaml tests cannot build XamlControlsResources because uno-theme-fluent depends on uno-xaml (a dev-dep would form a cycle and is out of scope). |

## Task Commits

1. **Task 1: four ms-resource / ms-appx rows** - `203c2c9` (chore)
2. **Task 2: two XamlControlsResources rows** - `2714e0e` (chore)

## Verification

- `cargo test -p uno-xaml --test dictionary`: 32 passed, 0 failed.
- `cargo xtask port-status --check`: rc=1, which is expected. It reports **no** Given_ResourceDictionary violation. The remaining violations are 06-14's Flyout/MenuFlyout/ToolTip/ElementTheme rows.
- `cargo xtask stub-gate`: 0. `cargo xtask core-purity`: 0.
- `git diff --name-only -- crates/*/src crates/*/Cargo.toml`: empty.
- `cargo test -p uno-xaml`: **5 failures in tests/resources.rs** (`when_absolute_main`, `when_absolute_local`, `when_relative_rooted`, `when_relative_non_rooted`, `when_explicit_bitmap_image_relative_non_rooted`). All 5 panic at resources.rs:212 with `SkiaDrawingFactory::load_default().expect("libSkiaSharp loads")`: the native libSkiaSharp is missing from this fresh worktree. This plan changes no code, so these failures are environmental. They are not a regression, but the plan's "cargo test -p uno-xaml 0 failed" criterion was not met here. Re-run on a checkout that has libSkiaSharp.

## Deviations from Plan

**1. [Rule 4-adjacent, tracker-only] Re-pointed to `phase9` instead of a Phase 7/8 plan ID (4 rows)**
- The plan allows only a Phase 7/8 PLAN whose objective covers the gap. None of the 62 Phase 7/8 plan objectives mention ms-resource Source, Source URI normalisation or case-insensitive Source lookup. Naming one would be false. In Uno, all three come from ResourceResolver's dictionary registry, which the generator fills, so they sit closest to Phase 9's compiler and shared front end. `awaiting:phase9:` is an existing valid token, already used by 53 rows. Phase 9 has no plans yet, so the owner may prefer to add this gap to a Phase 6/7 gap plan instead.

**2. When_Enumerated_With_StaticResource_Alias set to `n/a`, not ported/awaiting**
- The test exists to check enumeration, and the port has no enumerator by design, as When_Enumerated's n/a already records. Pointing it at 08-02 would claim that 08-02 adds an enumerator, which it does not. If the milestone-two projection adds an enumerator (IIterable), this row should be reopened.

No production code, test code or dependency was changed.

## Known Stubs

None.

## Self-Check: PASSED

- Commits 203c2c9 and 2714e0e present on HEAD; 08-02-PLAN.md exists and 08-02-SUMMARY.md does not; `grep -c '"awaiting:06-0'` on the inventory = 0.
