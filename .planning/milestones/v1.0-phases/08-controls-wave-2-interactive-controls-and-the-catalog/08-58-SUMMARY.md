---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 58
status: complete
subsystem: styling
tags: [theme-resources, fluent, win32, catalog, accessibility]
requires:
  - phase: 08-52
    provides: Central property value conversion
  - phase: 08-57
    provides: Pinned Uno default accent palette
  - phase: 08-59
    provides: Refreshed reference images for comparison
provides:
  - Host accent variants and Fluent generic resources for catalog controls
  - Live style setter lookup through the target's visual ancestry
  - Catalog diagnostics and measured residuals for 08-60
affects: [08-60, 08-49]
tech-stack:
  added: []
  patterns: [SystemSettingsProvider, ThemeResourceRef, generic.xaml fallback]
key-files:
  created:
    - crates/uno-styling/tests/framework_theming.rs
    - crates/uno-theme-fluent/tests/generic_system_resources.rs
  modified:
    - crates/uno-styling/src/framework_theming.rs
    - crates/uno-styling/src/style.rs
    - crates/uno-styling/src/theme_resource.rs
    - crates/uno-host-win32/src/host.rs
    - apps/catalog/src/settings.rs
    - apps/catalog/tests/catalog_a11y.rs
    - crates/uno-theme-fluent/src/lib.rs
    - crates/uno-theme-fluent/tests/button_chrome.rs
    - crates/uno-theme-fluent/tests/commands_fluent.rs
    - crates/uno-theme-fluent/tests/text_input_fluent.rs
    - crates/uno-theme-fluent/tests/contract/*.json
    - tracking/deviations/08-33-header-items-generic-style.md
key-decisions:
  - Extend the fixed palette with high-contrast values when the catalog applies settings.
  - Install XamlAutoFontFamily alongside the symbol family where Fluent can construct a FontFamily.
  - Reuse the full visual-tree setter lookup for style sources and retain the ordinary markup boundary.
requirements-completed: [CTRL-02, A11Y-02]
duration: 25min
completed: 2026-12-20
actuals:
  tokens: 13466
  tasks: 3
  commits: 5
  plan_head_before: 6c3559b4d1bea180d685604d5866469f09891873
  plan_head_after: 5f43095714445a6d29eb3c3ec02143a78c582ded
---

# Phase 08 Plan 58 summary

**The catalog uses the seven pinned accent colors, and all 11 XAML pages resolve their theme resources in three themes. The refreshed comparison improved from 18 to 35 of 65 passing pairs. 30 remain open.**

## Task commits

1. `eca4688` supplies the default accent palette from Uno 2644c82a6f SystemResources.xaml lines 9–15. WinUI 14364e6c FrameworkTheming.cpp lines 235–244 requests the base and variants separately. Win32 accepts exactly eight four-byte entries from Explorer AccentPalette, uses the seven RGB values from Light3 through Dark3, and falls back to the pinned table on registry failure or invalid size. High-contrast colors are appended. The live host and WM_SETTINGCHANGE paths from 08-61 remain intact.
2. `5420987` supplies the 27 generic keys missing from strict catalog loads and removes the obsolete QueryIcon gap. `b76e40d` tightens 17 Fluent contracts after their only unresolved key became available. `5f43095` supplies the four additional ListViewHeaderItem keys used after group population.
3. `7d791a4` shares initial lookup and theme refresh through ThemeResourceRef. Style and built-in style setters use the existing visual-state setter walk across the templated parent. Local template markup retains its definition scope. Removed all four conversion calls and the helper in theme_resource.rs. The property system's value_buffer handles Color to Brush.

## Hand-off lines closed

| Hand-off | Evidence |
| --- | --- |
| 08-35, 08-41 and 08-42 R3 | Both fixed providers supply and resolve all seven values. The Light AccentFillColorDefaultBrush and a rendered Accent button pixel are #FF005A9E. The light 100% Buttons pair fell from 2,453 pixels (0.3327%) to zero. All six non-HC Buttons and all seven Toggles pairs pass. NavigationView retains a separate brush discrepancy. |
| 08-38 A1, port palette | The catalog no longer discards the variants or computes the shades. Rendered RangeProgress brushes still differ. See the sampled colors below. |
| 08-40 AppBar resources | The catalog MoreButton grew from 26 to 48 DIPs. ClosedDisplayMode Minimal measures 24. The remaining differences include checked command colors and the ellipsis. |
| 08-39 H6 padding | QueryButton padding changed from 11,5,11,6 to 0,0,-2,0. The old ratchet specifically reported the Dropdowns Find entry as stale. All eight accessibility tests passed after its removal. Horizontal placement remains open. |
| 08-39 H4 | The inline spin backgrounds were null when TextControlButtonBackground was missing. Both spin buttons now have transparent background and border brushes. A separate test reproduced an app brush winning across a template boundary, then verified the ancestor's red and blue Color resources as brushes before and after a theme flip. All eight TextInput pairs pass. |

## Deviations from Plan

- The catalog settings overlay previously replaced the provider palette. Extending it was necessary to exercise the fixed defaults in catalog runs. Fluent installs generic.xaml's ContentControlThemeFontFamily as XamlAutoFontFamily in all three dictionaries alongside SymbolThemeFontFamily, avoiding a dependency from styling to the element layer.
- The initial full suite failed only template_contracts_hold because 17 contracts required the font key to stay unresolved. With approval, verified each list contained just that key, changed those lists to empty and compared parsed JSON to ensure every other field was identical. The equality check and the other contracts are unchanged.
- The catalog creates groups in code after XAML load. The additional header test first measured a zero minimum. It now checks the pinned 44 DIP minimum, 20 DIP font, transparent background and theme-specific divider through a mounted header. The 08-33 resource note records this correction. Group construction, GridView header resources and the oracle remain unchanged.
- Used the assigned worktree and left shared planning state, lockfiles, workspace gates and hand-off edits to the parent. No package or policy changes. The registry read was length-checked and the Win32 crate built. No interactive OS theme-change session was run.

## Verification

- Final locked integration run passed 402 tests with zero failures or ignores. Ran every uno-styling test target (113) and uno-theme-fluent test target (170), plus uno-element application (4), collections (42), strict_diagnostics (8), theme_flip (51), catalog_a11y (8) and goldens_catalog (6). This includes navigation_fluent (8), template_contract (12), commands_fluent (6), text_input_fluent (9), button_chrome (8) and both generic resource tests. The full styling and Fluent package suites including doc tests passed before the additional header test. The isolated template_contracts_hold rerun passed.
- `cargo build --locked -p uno-host-win32`, `cargo clippy --locked -p uno-styling --all-targets -- -D warnings`, `cargo xtask stub-gate` and `cargo xtask template-contract --check` passed after the header changes. The two new test files passed rustfmt with child module traversal disabled. `git diff --check` passed.
- Two build jobs, incremental off, dev and test debug info off, test optimization 1 and the supplied SkiaSharp 4.159.0 DLL. The baseline agreed with all 65 pre-theme counts in 08-59. Rechecked the five changed candidates against the same references after the header fix.

## Per-pair measurements

The baseline and final headless candidates were compared to the same 08-59 references at `a5abbe9` in the parent worktree. Used the compiled cargo xtask image-diff in pair mode with the matching sidecars. An initial workspace-wide --all attempt lacked an unrelated acrylic candidate. Pair mode covered every catalog image. No reference, sidecar, mask or threshold changed here. T=4 and F=0.0001. Counts are differing pixels out of 737,280, except 735,232 on RangeProgress after the original two ring exclusions.

Pair | Before | After | Final difference | Result | Remaining cause or region
--- | ---: | ---: | ---: | --- | ---
catalog-buttons-dark-ts100-100.png | 2568 | 0 | 0.0000% | PASS | None
catalog-buttons-dark-ts100-pointerover-100.png | 2568 | 0 | 0.0000% | PASS | None
catalog-buttons-dark-ts200-100.png | 5519 | 0 | 0.0000% | PASS | None
catalog-buttons-highcontrast-ts100-100.png | 172 | 172 | 0.0233% | FAIL | HC hyperlink underlines
catalog-buttons-highcontrast-ts100-pointerover-100.png | 172 | 172 | 0.0233% | FAIL | HC hyperlink underlines
catalog-buttons-light-ts100-100.png | 2453 | 0 | 0.0000% | PASS | None
catalog-buttons-light-ts100-pointerover-100.png | 2453 | 0 | 0.0000% | PASS | None
catalog-buttons-light-ts150-100.png | 3782 | 0 | 0.0000% | PASS | None
catalog-commandslayout-dark-ts100-100.png | 4922 | 3249 | 0.4407% | FAIL | Checked command brush, ellipsis and Expander edge
catalog-commandslayout-highcontrast-ts100-100.png | 2726 | 86 | 0.0117% | FAIL | Ellipsis and Expander edge
catalog-commandslayout-light-ts100-100.png | 4718 | 3250 | 0.4408% | FAIL | Checked command brush, ellipsis and Expander edge
catalog-commandslayout-light-ts150-100.png | 6129 | 4171 | 0.5657% | FAIL | Checked command brush, ellipsis and Expander edge
catalog-dropdowns-dark-ts100-100.png | 8157 | 8194 | 1.1114% | FAIL | H8 selected ComboBox focus and H6 Find offset
catalog-dropdowns-dark-ts100-pointerover-100.png | 8157 | 8194 | 1.1114% | FAIL | H8 selected ComboBox focus and H6 Find offset
catalog-dropdowns-highcontrast-ts100-100.png | 2043 | 2080 | 0.2821% | FAIL | H8 selected ComboBox focus and H6 Find offset
catalog-dropdowns-highcontrast-ts100-pointerover-100.png | 2043 | 2080 | 0.2821% | FAIL | H8 selected ComboBox focus and H6 Find offset
catalog-dropdowns-light-ts100-100.png | 8342 | 8380 | 1.1366% | FAIL | H8 selected ComboBox focus and H6 Find offset
catalog-dropdowns-light-ts100-pointerover-100.png | 8342 | 8380 | 1.1366% | FAIL | H8 selected ComboBox focus and H6 Find offset
catalog-dropdowns-light-ts150-100.png | 9798 | 9836 | 1.3341% | FAIL | H8 selected ComboBox focus and H6 Find offset
catalog-flyoutsdialogs-dark-ts100-100.png | 0 | 0 | 0.0000% | PASS | None
catalog-flyoutsdialogs-dark-ts100-pointerover-100.png | 0 | 0 | 0.0000% | PASS | None
catalog-flyoutsdialogs-highcontrast-ts100-100.png | 0 | 0 | 0.0000% | PASS | None
catalog-flyoutsdialogs-highcontrast-ts100-pointerover-100.png | 0 | 0 | 0.0000% | PASS | None
catalog-flyoutsdialogs-light-ts100-100.png | 0 | 0 | 0.0000% | PASS | None
catalog-flyoutsdialogs-light-ts100-pointerover-100.png | 0 | 0 | 0.0000% | PASS | None
catalog-flyoutsdialogs-light-ts150-100.png | 0 | 0 | 0.0000% | PASS | None
catalog-lists-dark-ts100-100.png | 2595 | 7008 | 0.9505% | FAIL | Grouped header layout and selection colors
catalog-lists-dark-ts200-100.png | 6774 | 10096 | 1.3694% | FAIL | Grouped header layout and selection colors
catalog-lists-highcontrast-ts100-100.png | 64764 | 85730 | 11.6279% | FAIL | Missing Uno group headers
catalog-lists-light-ts100-100.png | 2596 | 6996 | 0.9489% | FAIL | Grouped header layout and selection colors
catalog-lists-light-ts150-100.png | 4602 | 8861 | 1.2019% | FAIL | Grouped header layout and selection colors
catalog-navigationview-dark-ts100-100.png | 389 | 389 | 0.0528% | FAIL | R7 toggle, pane edge and indicator color
catalog-navigationview-highcontrast-ts100-100.png | 240 | 240 | 0.0326% | FAIL | R7 toggle and pane edge
catalog-navigationview-light-ts100-100.png | 385 | 385 | 0.0522% | FAIL | R7 toggle, pane edge and indicator color
catalog-navigationview-light-ts150-100.png | 402 | 402 | 0.0545% | FAIL | R7 toggle, pane edge and indicator color
catalog-rangeprogress-dark-ts100-100.png | 4169 | 4169 | 0.5670% | FAIL | A1 shared slider and bar fills
catalog-rangeprogress-dark-ts100-pointerover-100.png | 3968 | 3424 | 0.4657% | FAIL | A1 shared slider and bar fills
catalog-rangeprogress-highcontrast-ts100-100.png | 844 | 844 | 0.1148% | FAIL | Paused bar and moving edge
catalog-rangeprogress-highcontrast-ts100-pointerover-100.png | 842 | 842 | 0.1145% | FAIL | Paused bar and moving edge
catalog-rangeprogress-light-ts100-100.png | 4153 | 4153 | 0.5649% | FAIL | A1 shared slider and bar fills
catalog-rangeprogress-light-ts100-pointerover-100.png | 3960 | 3416 | 0.4646% | FAIL | A1 shared slider and bar fills
catalog-rangeprogress-light-ts150-100.png | 4153 | 4153 | 0.5649% | FAIL | A1 shared slider and bar fills
catalog-settings-dark-ts100-100.png | 78 | 78 | 0.0106% | FAIL | T6 radio edges
catalog-settings-highcontrast-ts100-100.png | 48 | 48 | 0.0065% | PASS | T6 radio edges
catalog-settings-light-ts100-100.png | 0 | 0 | 0.0000% | PASS | None
catalog-settings-light-ts150-100.png | 0 | 0 | 0.0000% | PASS | None
catalog-tabview-dark-ts100-100.png | 17 | 17 | 0.0023% | PASS | Tab edges
catalog-tabview-highcontrast-ts100-100.png | 2 | 2 | 0.0003% | PASS | Tab edges
catalog-tabview-light-ts100-100.png | 17 | 17 | 0.0023% | PASS | Tab edges
catalog-tabview-light-ts150-100.png | 17 | 17 | 0.0023% | PASS | Tab edges
catalog-textinput-dark-ts100-100.png | 814 | 20 | 0.0027% | PASS | Caret or focus edge
catalog-textinput-dark-ts100-focused-100.png | 852 | 58 | 0.0079% | PASS | Caret or focus edge
catalog-textinput-dark-ts200-100.png | 828 | 34 | 0.0046% | PASS | Caret or focus edge
catalog-textinput-highcontrast-ts100-100.png | 0 | 0 | 0.0000% | PASS | None
catalog-textinput-highcontrast-ts100-focused-100.png | 39 | 39 | 0.0053% | PASS | Caret or focus edge
catalog-textinput-light-ts100-100.png | 798 | 4 | 0.0005% | PASS | Caret or focus edge
catalog-textinput-light-ts100-focused-100.png | 852 | 58 | 0.0079% | PASS | Caret or focus edge
catalog-textinput-light-ts150-100.png | 805 | 11 | 0.0015% | PASS | Caret or focus edge
catalog-toggles-dark-ts100-100.png | 3135 | 54 | 0.0073% | PASS | Shape edges
catalog-toggles-dark-ts100-checked-100.png | 3514 | 46 | 0.0062% | PASS | Shape edges
catalog-toggles-highcontrast-ts100-100.png | 64 | 64 | 0.0087% | PASS | Shape edges
catalog-toggles-highcontrast-ts100-checked-100.png | 57 | 57 | 0.0077% | PASS | Shape edges
catalog-toggles-light-ts100-100.png | 3021 | 15 | 0.0020% | PASS | Shape edges
catalog-toggles-light-ts100-checked-100.png | 3398 | 19 | 0.0026% | PASS | Shape edges
catalog-toggles-light-ts150-100.png | 3553 | 15 | 0.0020% | PASS | Shape edges

## Evidence for 08-60

- Light 100% RangeProgress at x=50 and y=72, 140, 269, 284, 299 and 314 is #C42B1C in the candidate and #9D5D00 in Uno. The checked command at (447,70) and the NavigationView indicator at (73,340) also read #C42B1C in the candidate against #005A9E in Uno. Investigate shared brush mutation during Error and Paused animations. The provider values and isolated Accent render match the pin.
- In Dropdowns light 100%, 8,282 differences lie in the selected ComboBox region and 98 in Find. The glyph's dark ink spans x=269–278 in Rust and 260–269 in Uno at y=316–325. Both have 25 dark pixels at alpha above 60 and red below 170. Before padding, only 10 such pixels survived. The whole glyph adds 37–38 differences per pair while its offset remains. H8 and placement need follow-up.
- The pinned Uno layout creates no group headers. The candidate retains all three and now lays them out with the pinned header resources. Only the five Lists PNG hashes changed on the header rerun. All five differences grew. At x ≥ 408 and y ≥ 225, the grouped region accounts for 6,573 dark, 10,010 dark 200%, 85,667 high contrast, 6,560 light and 8,381 light 150% differing pixels. No pixels were excluded.
- The high-contrast Buttons underline differs on 172 pixels at y=231. NavigationView still has 114 pixels in the toggle glyph. Settings dark has 78 radio-edge differences. Focused TextInput stays below the policy despite its caret discrepancy.

## Self-Check: PASSED

Verified the five commits on this branch, both new tests and this summary, the unchanged reference and policy paths, and all 65 unique rows. The image failures above remain visible.
