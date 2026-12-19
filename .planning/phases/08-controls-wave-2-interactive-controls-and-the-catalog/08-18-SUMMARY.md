---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 18
subsystem: a11y / styling / text
status: complete
tags: [A11Y-02, high-contrast, system-colors, text-scale, win32-host]
requires: [08-01, 08-04]
provides:
  - built-in system-color fallback (framework_theming::built_in_system_resource)
  - resource_resolver::update_system_color_and_brush_resources (in-place HighContrast update, lazy restore)
  - lazy ThemeDictionaries (ResourceDictionary::add_theme_dictionary_lazy)
  - uno_text text-scale change notification + uno-element re-measure walk
  - uno_host_headless::apply_system_settings (one settings path for hosts and the catalog, D-04)
  - Win32 WM_SETTINGCHANGE handling and OS TextScaleFactor read
affects: [08-19, 08-20, 08-21]
tech-stack:
  added: []
  patterns: [function-pointer handler installed from above (uno-text -> uno-element), host flag drained outside the wndproc]
key-files:
  created:
    - crates/uno-styling/tests/high_contrast.rs
    - crates/uno-element/tests/text_scale.rs
    - tracking/deviations/08-18-a11y-scope.md
  modified:
    - crates/uno-styling/src/framework_theming.rs
    - crates/uno-styling/src/resource_dictionary.rs
    - crates/uno-styling/src/resource_resolver.rs
    - crates/uno-element/src/focus_rect.rs
    - crates/uno-element/src/text_block.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/tests/focus_visuals.rs
    - crates/uno-text/src/text_run_properties.rs
    - crates/uno-text/src/lib.rs
    - crates/uno-host-headless/src/headless_host.rs
    - crates/uno-host-headless/src/lib.rs
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/src/wndproc_hook.rs
decisions:
  - "A11Y-02 = peer tree + keyboard-only catalog + high contrast + text scaling; OS UIA/Win32 bridge deferred to v2 A11Y-03 (checkpoint auto-selected peer-tree-scope; deviation 08-18-a11y-scope supersedes Phase 7 D-05 wording)"
  - "Built-in system colors come from WinUI generic.xaml (Default/HighContrast/Light), not FrameworkTheming.cpp, and resolve after every dictionary misses (Uno's system-dictionary fallback); a provider system_color overrides them"
  - "WM_SETTINGCHANGE only sets a flag in the wndproc; the host re-reads OS settings on its next pump outside any core borrow"
metrics:
  duration: ~2h
  completed: 2026-12-19
estimate:
  tokens: 130000
  tasks: 3
actuals:
  tokens: 19000
  tasks: 3
  commits: 2
plan_head_before: c36a9ff5b0fb965837d92d388ddc482e19808cb1
plan_head_after: d3146977c7b58b2eb0608472f07c77732f7a95ad
---

# Phase 08 Plan 18: High contrast and text scale runtime pipeline (A11Y-02) Summary

High contrast and text scale now change at runtime. The generic.xaml system colors resolve without a provider. Provider changes rewrite HighContrast dictionary entries in place and restore them lazily, a text-scale change re-measures live TextBlocks, and the Win32 host re-reads OS settings and text scale on `WM_SETTINGCHANGE`.

## Checkpoint

The `checkpoint:decision` ran in auto mode and `peer-tree-scope` was selected automatically, so the OS UIA bridge moves to v2 A11Y-03. `tracking/deviations/08-18-a11y-scope.md` records the decision and how it resolves the conflict with Phase 7 D-05.

## What was built

**Task 1 (ac346c7)**
- `framework_theming::built_in_system_resource`: the 25 `SystemAlt*`/`SystemBase*`/`SystemChrome*`/`SystemList*` colors from generic.xaml (:202-226 Default, :1978-2002 HighContrast, :4127-4151 Light). Lookup reaches them only after every dictionary misses. A provider's `system_color` takes precedence, and an empty palette leaves the defaults in place.
- `ResourceDictionary::lookup_with_system`, `lookup_own` and `add_theme_dictionary_lazy`. Lazy ThemeDictionaries are built the first time they are accessed.
- `resource_resolver::update_system_color_and_brush_resources` ports Uno's `UpdateSystemColorAndBrushResources` and `HighContrastResourceState`. It walks the dictionary iteratively, updates merged dictionaries, does not add missing keys, mutates existing brushes rather than replacing them, and on restore puts the recorded baseline values back. When nothing has been overridden, a restore skips the walk entirely.
- `notify_system_settings_changed` runs that pass on `Application.Resources`, then walks the theme roots. The pass applies provider colors when high contrast is on and restores every key when it is off.
- Focus visuals: unset focus brushes now go through `GetDefaultFocusVisualBrush` to the built-in colors, which have a HighContrast column (white outer, `#99000000` inner).
- Tests: the six `Given_ResourceDictionary` a11y rows; built-in colors per theme with provider override; an end-to-end provider flip on `Application.Resources`; focus brushes following high contrast; `When_Focused_Element_Scrolled`.

**Task 2 (d314697)**
- `uno_text::set_text_scale_factor` calls `notify_text_scale_changed` when the value changes. That runs a handler installed by uno-element as a function pointer.
- `text_block::on_text_scale_changed` walks the live content roots iteratively. It invalidates measure and render on every TextBlock whose `IsTextScaleFactorEnabled` is true. The shaping cache needs no reset because it is keyed by scaled size.
- `uno_host_headless::apply_system_settings(provider, text_scale)` is the single path that installs the provider, sends the notification and sets the text scale (D-04).
- Win32 host:
  - `wndproc_hook` sets a flag on `WM_SETTINGCHANGE`.
  - `Handler::pump` drains the flag and calls `apply_platform_system_settings`, which re-reads theme, high contrast, palette and text scale, then requests a redraw.
  - `read_platform_text_scale` reads the `HKCU\Software\Microsoft\Accessibility\TextScaleFactor` DWORD (a percentage, 100-225).
- Tests: `text_scale.rs` has 3 tests: re-layout after 1.5 and back to 1.0, a disabled block does not scale, invalid or unchanged values are ignored. Two of them fail with the handler disabled. There is also a uno-text unit test for the notification.

## Verification

- `cargo test -p uno-styling` passes, including `--test high_contrast` (8 tests).
- `cargo test -p uno-element --no-fail-fast` passed every binary (93 test results, run after Task 1 with Task 2 partly in place). `--test focus_visuals` (19) and `--test text_scale` (3) pass after the final edits.
- `cargo test -p uno-text`, `-p uno-host-headless` and `-p uno-host-win32` pass.
- `cargo clippy -p uno-element -p uno-styling -p uno-text -p uno-host-headless -p uno-host-win32 --all-targets -- -D warnings` is clean.
- `cargo xtask port-status --check --closed-phase 08-18` exits 0 when run with `UNO_SKIA_LIB` set. The first run without it reported Skia-dependent "not passing" rows that are unrelated to this plan.
- `cargo xtask stub-gate` and `cargo xtask core-purity` exit 0.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] The plan's system-color source was wrong**
- **Found during:** Task 1
- **Issue:** The plan said to take the system-color table from `FrameworkTheming.cpp`. WinUI defines those keys only in the generic.xaml theme dictionaries, and their values differ by theme. A single theme-independent table placed ahead of dictionary lookup would override app dictionaries.
- **Fix:** Ported the three generic.xaml columns and resolved them as the last lookup step, which matches Uno's system-dictionary fallback.
- **Commit:** ac346c7

**2. [Rule 1 - Bug] Focus-visual tests hard-coded a white inner rectangle**
- **Found during:** Task 1
- **Issue:** Once the built-in colors existed, an unset `FocusVisualSecondaryBrush` resolved to `SystemAltMediumColor` (`#99FFFFFF` in Light), which is WinUI's `GetDefaultFocusVisualBrush` behaviour. Three tests in `focus_visuals.rs` still asserted the old white C++ fallback, which only applied when no resources existed.
- **Fix:** Changed those tests to expect `LIGHT_SECONDARY`. `default_options()` still returns the C++ defaults.
- **Commit:** ac346c7

**3. [Rule 1 - Bug] Restore missed keys the provider no longer reports**
- **Found during:** Task 1 (provider flip test)
- **Issue:** A Light provider supplies no `SystemColor*` values, so the rebuilt list left those keys out and the restore never reached them.
- **Fix:** A restore now lists every system key. The value is ignored because the restore writes back the recorded baselines.
- **Commit:** ac346c7

**4. Test placement**
- The plan put the focus-visual rows in `uno-styling/tests/high_contrast.rs`, but uno-styling cannot build elements. The HighContrast focus test and `When_Focused_Element_Scrolled` went into `uno-element/tests/focus_visuals.rs` instead, and the focus-visual HighContrast resolution is documented in `focus_rect.rs`.

**5. Tracker rows**
- `Given_FocusManager.When_ScrollViewer_TryMoveFocus` was already marked `ported`, so nothing changed there.
- `Given_ScrollViewer.When_ScrollViewer_Pressed` moved to `awaiting:08-21`. A port was tried, and the press left focus unset because the port does not move focus on pointer press. 08-21 owns pointer-focus handling.
- `Given_ThemeResource.When_Theme_Changed_ContentControl` moved to `awaiting:08-21`. It needs the framework `DefaultTextForegroundThemeBrush`. Adding it to the fallback would change every unthemed TextBlock, so it was left out of this plan.

**6. Registry check (flagged assumption A4)**
- On this machine `HKCU\Software\Microsoft\Accessibility` exists but has no `TextScaleFactor` value, because the text size is at the default 100%. A missing value is therefore read as 1.0, and the catalog path is complete regardless.

## Known Stubs

None. `on_text_scale_changed` has a `ponytail:` note: open popups are separate trees that the walk does not visit, so they re-measure on their next open.

## Threat Flags

None. Registry reads stay in the host crate. The core reads no OS state.

## Self-Check: PASSED
- FOUND: crates/uno-styling/tests/high_contrast.rs, crates/uno-element/tests/text_scale.rs, tracking/deviations/08-18-a11y-scope.md
- FOUND commits: ac346c7, d314697
