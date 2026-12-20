---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 44
subsystem: theming
tags: [theme-resource, visual-state-manager, default-text-brush, resource-dictionary, a11y]

requires:
  - phase: 08-32
    provides: XAML-page harness (support::load_page_wrapped)
  - phase: 08-43
    provides: theme walk and VSM re-application on theme change (no change needed here)
provides:
  - 7 Given_ThemeResource XAML-page rows ported and passing
  - 2 stale Phase 4 Given_ResourceDictionary rows ported (no awaiting:phase4 left)
  - Control.Foreground default = default text brush; built-in generic.xaml DefaultTextForegroundThemeBrush
  - VisualState setter ThemeResource resolves through the full visual tree; dotted setter Target paths
affects: [08-46, 08-52, 08-53]

actuals:
  tokens: 5600
  tasks: 2
  commits: 2
plan_head_before: ea0a738289dd88879f5102690aebe6e649292c80
plan_head_after: ef43b5447db3f78ded39c3d2dc85fc8dc45768a0
commits: 2

tech-stack:
  added: []
  patterns:
    - "XAML-page rows without XamlControlsResources mount a HeadlessHost directly (UnitTestsApp has no Fluent theme)"

key-files:
  created:
    - crates/uno-theme-fluent/tests/theme_resource_pages.rs
  modified:
    - crates/uno-element/src/control.rs
    - crates/uno-element/src/visual_state_manager.rs
    - crates/uno-element/tests/inheritance.rs
    - crates/uno-styling/src/framework_theming.rs
    - crates/uno-styling/src/resource_resolver.rs
    - crates/uno-styling/src/theme_resource.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ThemeResource.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionary.cs.json

key-decisions:
  - "Control.Foreground falls back to DefaultTextForegroundThemeBrush (xcpcore.cpp GetDefaultInheritedPropertyValue lists Control_Foreground with TextBlock/IconElement)"
  - "generic.xaml DefaultTextForegroundThemeBrush (SystemBaseHighColor; SystemColorWindowTextColor in HighContrast) is a built-in system brush, so an app without XamlControlsResources still has a default text brush"
  - "A VisualState setter {ThemeResource} resolves through the target's whole visual tree, past the templated parent (Uno ApplyVisualStateSetter/TryVisualTreeRetrieval); other template-member lookups keep stopping at the templated parent"
  - "A VisualState setter Target with a dotted chain ((Shape.Stroke).(SolidColorBrush.Color)) resolves with the storyboard ParsePropertyPath resolver (TargetPropertyPath.cpp:419-452)"
  - "When_Theme_Changed_From_Setter asserts the Fluent ButtonForeground values (#E4000000 Light, White Dark): the port's only default Button style is Fluent; UnitTestsApp's pre-Fluent generic.xaml resolves Black"

patterns-established:
  - "resource_resolver::lookup_visual_state_setter for VSM setter ThemeResources"

requirements-completed: [A11Y-02]

coverage:
  - id: D1
    description: "7 Given_ThemeResource XAML-page rows (ContentControl default text brush, From_Setter, Default_Style_Overridden, 4 ToggleButton VisualState-setter rows)"
    requirement: A11Y-02
    verification:
      - kind: unit
        ref: "cargo test -p uno-theme-fluent --test theme_resource_pages (9 passed)"
        status: pass
    human_judgment: false
  - id: D2
    description: "2 stale Phase 4 Given_ResourceDictionary rows; no awaiting:phase4 token left"
    requirement: A11Y-02
    verification:
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/theme_resource_pages.rs#when_app_requested_theme_matches_default_internal_requested_theme_themes_active_syncs"
        status: pass
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/theme_resource_pages.rs#when_implicit_style_from_code"
        status: pass
    human_judgment: false
  - id: D3
    description: "Tracker gate: flipped rows pass with an asserting test"
    requirement: A11Y-02
    verification:
      - kind: command
        ref: "cargo xtask port-status --check --test-log <workspace log> (exit 0)"
        status: pass
    human_judgment: false

duration: 107min
completed: 2026-12-20
status: complete
---

# Phase 08 Plan 44: Given_ThemeResource XAML-page rows and stale ResourceDictionary rows Summary

**Nine G4 rows ported. Fixing them took four engine changes: Control.Foreground now defaults to the default text brush, generic.xaml's DefaultTextForegroundThemeBrush is built in, VisualState-setter ThemeResources resolve through the visual tree past the templated parent, and setter Targets accept dotted property chains.**

## Performance

- **Duration:** about 107 min (16:55Z to 18:42Z)
- **Tasks:** 2
- **Files modified:** 9 (+493 / -20)

## Accomplishments

- `crates/uno-theme-fluent/tests/theme_resource_pages.rs`: 7 Given_ThemeResource rows on the upstream XAML pages (without `x:Class`; `ThemeResource_Themed_Color.xaml` inlined as the page resources), mounted in a `HostView` Grid as `UnitTestsApp` does, with `ThemeHelper.SwapSystemTheme` as `apply_system_settings(FixedSystemSettings::dark/light)`.
- 2 Given_ResourceDictionary rows in the same file (it cites both upstream files).
- Tracker: Given_ThemeResource has 0 `not ported at the Phase 8 close` rows (was 7). Given_ResourceDictionary has 0 `"awaiting:phase4` rows (was 2).

## Task Commits

1. **Task 1 (tracer): Given_ThemeResource XAML page rows**: `2eed342` (test)
2. **Task 2: stale Phase 4 ResourceDictionary rows**: `ef43b54` (test)

## Engine fixes (Task 1)

| Row | Failure | Fix |
|-----|---------|-----|
| When_Theme_Changed_ContentControl (tracer) | Foreground was `Null` without XamlControlsResources | `control.rs`: the `Control_Foreground` default is the default text brush (`GetDefaultInheritedPropertyValue`, xcpcore.cpp:1580-1590). `framework_theming.rs`: generic.xaml `DefaultTextForegroundThemeBrush` (:1101/:3066/:5027) added to the built-in system brushes |
| ThemeResource_When_Setter_Override_State_From_Visual_Parent | The Checked setter resolved the Fluent ButtonForegroundThemeBrush (Black), not the Grid's Orange | `resource_resolver::lookup_visual_state_setter` does not stop at the templated parent (Uno `ApplyVisualStateSetter` -> `TryVisualTreeRetrieval`). `theme_resource.rs` animated bindings use it on apply and on theme change |
| When_VisualState_Setter_Value_Complex_Path | Target `MarkEllipse.(Shape.Stroke).(SolidColorBrush.Color)` did not resolve, so the stroke stayed Gray | `visual_state_manager.rs::resolve_target_path` sends a dotted chain to `uno_anim::resolve_property_path` (`ParsePropertyPath`, TargetPropertyPath.cpp:419-452) |

The other 4 Task 1 rows and both Task 2 rows passed without an engine change.

## Verification (exact results)

- `cargo test -p uno-theme-fluent --test theme_resource_pages`: 9 passed (7 after Task 1)
- `cargo test -p uno-styling -p uno-element -p uno-theme-fluent --no-fail-fast` (after Task 1): every target passed except `inheritance.rs#foreground_inherits_across_control_and_textblock`, which was updated (see Deviations). It then passed (18/18).
- `cargo test --workspace --no-fail-fast` (final tree, `UNO_SKIA_LIB` set): 252 result lines, 0 FAILED
- `cargo xtask port-status --check --test-log <that log>`: exit 0, no violations
- `cargo xtask stub-gate`: exit 0. `cargo xtask core-purity`: exit 0.
- Acceptance: `grep -c 'not ported at the Phase 8 close' .../Given_ThemeResource.cs.json` = 0. `grep -c '"awaiting:phase4' .../Given_ResourceDictionary.cs.json` = 0.

## Decisions Made

See key-decisions. The default-text-brush rows (ContentControl) run with no XamlControlsResources, because the upstream `UnitTestsApp` has no Fluent theme. The ToggleButton rows run under the Fluent harness. There `ButtonForegroundThemeBrush` / `ButtonDisabledForegroundThemeBrush` have the same Black/White values as Uno's generic.xaml.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Test assumption] inheritance.rs asserted a Null default TextBlock.Foreground**
- **Found during:** Task 1 regression run
- **Issue:** `foreground_inherits_across_control_and_textblock` expected `Null` with no theme installed. It relied on the port having no framework default text brush. WinUI always has one (generic.xaml).
- **Fix:** The test now asserts that the default is a brush distinct from the ancestor's, then follows the ancestor value as before.
- **Files modified:** crates/uno-element/tests/inheritance.rs
- **Commit:** 2eed342

**2. [Translation] When_Theme_Changed_From_Setter asserts Fluent colours**
- The upstream test asserts Black/White from `UnitTestsApp`'s pre-Fluent Button style. The port's only default Button style is Fluent. Its `{ThemeResource ButtonForeground}` setter is the same as WinUI generic.xaml's, but it resolves `TextFillColorPrimaryBrush`. The test asserts #E4000000 (Light) and White (Dark). It still proves that the default-style setter re-resolves on the swap.
- **Commit:** 2eed342

**3. [Scope note] Task 2 rows in theme_resource_pages.rs and code-built**
- When_Implicit_Style_From_Code loads only the part of `Test_Control.xaml`'s `UserControl.Resources` that the row needs: the implicit RadioButton style plus some neighbours. It does not load the whole page, which has C#-declared test types.
- When_App_RequestedTheme...Syncs uses `Application::set_requested_theme(Dark)` for `SetExplicitRequestedTheme` + `InitializeSystemTheme`, and reads the active theme leaf through `uno_props::theming::base_theme()`.

**Total deviations:** 1 auto-fixed test assumption, 1 documented translation, 1 scope note. **Impact:** All 9 rows are ported. No tracker row was re-tagged.

## Issues Encountered

None.

## Known Stubs

None.

## Next Phase Readiness

The parallel plans 08-52 (ValueBuffer conversions) and 08-53 (TextBlock foreground) touch nearby code. This plan's `theme_resource.rs` change only swaps the two `lookup_with_scope` calls of the animated (VisualState) binding for `lookup_visual_state_setter`. `text_block.rs` was not touched.

## Self-Check: PASSED

- Files: crates/uno-theme-fluent/tests/theme_resource_pages.rs present.
- Commits 2eed342 and ef43b54 are ancestors of HEAD.
