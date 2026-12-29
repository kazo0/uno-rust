---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 36
subsystem: theming
tags: [theme-walk, high-contrast, themeresource, visual-state-manager, text-formatting, a11y]

requires:
  - phase: 08-22
    provides: TextFormatting family (text_formatting.rs) the default text brush freezes into
  - phase: 08-25
    provides: catalog settings path / HighContrast palette
  - phase: 08-31
    provides: catalog golden baseline (HC rows) and symbol font
provides:
  - default text brush refreeze at the theme root and RequestedTheme roots (NotifyThemeChangedForInheritedProperties)
  - theme walk into control templates (for_each_child through the base chain)
  - filling state storyboards re-write re-resolved key frames after a walk (RequestTickForPendingThemeChange)
  - RefreshAllAppliedPropertySetters after a walk
  - ThemeResource lookup-miss fallback (stale value cleared)
  - chained ThemeResource references per base level (Style over BuiltInStyle)
  - generic.xaml SystemControl*Brush table + control aliases as the system-dictionary fallback
  - live Binding TargetNullValue/FallbackValue ThemeResources
affects: [08-38, 08-43, 08-44, 08-46, 08-49, HighContrast page plans]

actuals:
  tokens: 23800
  tasks: 3
  commits: 3
plan_head_before: a3770ef165133b3134f39745c4cec306b50716fa
plan_head_after: 2ace3db
commits: 3

tech-stack:
  added: []
  patterns:
    - "Frozen inherited slot: per-object frozen Foreground (weak-keyed thread-local) that stops the inherited walk"
    - "Class-data children forwarded to the theme walk explicitly (VSM groups -> storyboards -> animations -> key frames)"
    - "PropertyExpression::as_any for owner-crate expression chaining"

key-files:
  created:
    - tracking/deviations/08-36-theme-walk.md
  modified:
    - crates/uno-props/src/text_formatting.rs
    - crates/uno-props/src/inherited_properties.rs
    - crates/uno-props/src/theming.rs
    - crates/uno-props/src/class_vtable.rs
    - crates/uno-props/src/expression.rs
    - crates/uno-styling/src/framework_theming.rs
    - crates/uno-styling/src/theme_resource.rs
    - crates/uno-styling/src/style.rs
    - crates/uno-anim/src/storyboard.rs
    - crates/uno-anim/src/timeline.rs
    - crates/uno-anim/src/parallel_timeline.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/visual_state_manager.rs
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-xaml/src/markup_extensions.rs
    - crates/uno-binding/src/binding_expression.rs
    - crates/uno-element/tests/theme_flip.rs
    - crates/uno-styling/tests/high_contrast.rs
    - crates/uno-styling/tests/theme_resource.rs
    - crates/uno-theme-fluent/tests/contract/SplitView.json
    - apps/catalog/tests/catalog_a11y.rs
    - apps/catalog/tests/catalog_pages.rs

key-decisions:
  - "Default text brush: frozen TextFormatting Foreground per level (root + RequestedTheme elements), not a global default, so RequestedTheme subtrees keep their theme's brush"
  - "Visual states after a walk follow WinUI's two mechanisms (animation pending-theme tick + RefreshAllAppliedPropertySetters), not a property-system change to local-newer precedence"
  - "A ThemeResource miss during a walk clears the value it wrote at its base level and keeps the reference"
  - "The HC page background premise (08-20) was wrong: Uno HC references leave the page transparent; their black pixels are TextBlock backplates. No engine change for the page; the test pins ApplicationPageBackgroundThemeBrush = SystemColorWindowColor"
  - "generic.xaml SystemControl*Brush (62) and control aliases (27) ported as data, only for keys the Fluent corpus refers to"

patterns-established:
  - "Theme-walk reach: any object kept in class data that holds ThemeResources must be forwarded to the walk by its owner"

requirements-completed: [A11Y-02]

coverage:
  - id: D1
    description: "Live Light -> HighContrast switch re-inherits the HC default text brush (refreeze at root and RequestedTheme roots)"
    requirement: A11Y-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/theme_flip.rs#live_high_contrast_switch_updates_default_text_foreground"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/theme_flip.rs#requested_theme_subtree_freezes_its_own_default_text_foreground"
        status: pass
    human_judgment: false
  - id: D2
    description: "Checked/indeterminate CheckBox survive Light -> Dark -> Light; VisualState ThemeResource setter re-resolves"
    requirement: A11Y-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/theme_flip.rs#checked_check_box_survives_light_dark_light"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/theme_flip.rs#visual_state_setter_theme_resource_reresolves"
        status: pass
    human_judgment: false
  - id: D3
    description: "ThemeResource miss clears the stale HighContrast value (NavigationViewDefaultPaneBackground)"
    requirement: A11Y-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/theme_flip.rs#theme_walk_lookup_miss_clears_stale_value"
        status: pass
      - kind: unit
        ref: "crates/uno-styling/tests/high_contrast.rs#navigation_view_pane_background_leaves_high_contrast_value"
        status: pass
    human_judgment: false
  - id: D4
    description: "No invisible text in Light/Dark/HighContrast on any catalog page, HC KnownGap removed"
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: "apps/catalog/tests/catalog_a11y.rs#themes_leave_no_invisible_text_on_any_page"
        status: pass
    human_judgment: false
  - id: D5
    description: "HighContrast page background brush is SystemColorWindowColor; HC golden baseline measured"
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: "apps/catalog/tests/catalog_pages.rs#high_contrast_page_background_is_window_color"
        status: pass
    human_judgment: false

duration: ~6h
completed: 2026-12-20
status: complete
---

# Phase 08 Plan 36: Theme walk (G4 engine half) Summary

**Live HighContrast/Light/Dark switches now leave no invisible catalog text: the default text brush refreezes per theme root, the walk reaches control templates, filling visual-state storyboards and setters are re-applied, ThemeResource misses clear stale values, and generic.xaml's HighContrast system brushes exist.**

## Performance

- **Duration:** about 6 h
- **Completed:** 2026-12-20T12:48Z
- **Tasks:** 3
- **Files modified:** 26 (+1225 / -38)

## Accomplishments

- `NotifyThemeChangedForInheritedProperties` ported: the theme's `DefaultTextForegroundThemeBrush` is frozen as the Foreground TextFormatting slot at the theme root before the walk and at every RequestedTheme element during it; clearing RequestedTheme unfreezes; descendants are notified, so TextBlocks re-lay out their baked colours.
- Theme walk reaches every control template: `children_of` resolves `for_each_child` through the base chain (ToggleSwitch, TextBox, ComboBox templates were never walked).
- Visual states survive a walk: storyboards forward the walk to animations and key frames, initialized animations request a pending-theme tick (filling storyboards re-write values), and `RefreshAllAppliedPropertySetters` re-applies applied setters.
- ThemeResource miss during a walk clears the stale value (base and animated); references of different base levels chain on one property; Binding TargetNullValue/FallbackValue ThemeResources stay live.
- generic.xaml `SystemControl*Brush` (62) and control aliases (27) as the system-dictionary fallback; XAML StaticResource aliases fall back to it.
- catalog_a11y passes 8/8 with no HighContrast KnownGap.

## Task Commits

1. **Task 1: default text brush refreeze (tracer)** - `3ccb88a` (feat)
2. **Task 2: re-resolution, VSM re-application, miss fallback** - `6c5eb23` (feat)
3. **Task 3: HighContrast page background** - `2ace3db` (test)

## Verification (exact results)

- `cargo test -p uno-element --test theme_flip`: 51 passed (Task 1 state: 48 passed)
- `cargo test -p catalog --test catalog_a11y`: 8 passed, 0 failed (405 s), no HighContrast gap
- `cargo test --no-fail-fast -p uno-props -p uno-anim -p uno-styling -p uno-element -p uno-theme-fluent -p uno-xaml -p uno-binding -p uno-text -p uno-host-headless -p uno-appmodel`: all test binaries ok (177 result lines, 0 failures), including visual_state_manager, theme_resource, high_contrast, template_contract
- `cargo test -p catalog --test catalog_pages`: 17 passed; `--test goldens_catalog`: 5 passed
- `cargo xtask stub-gate`: exit 0; `cargo xtask core-purity`: exit 0
- `cargo xtask image-diff --all --measure`: exits 3 in this worktree (non-catalog candidates such as `combined-basic-100.png` are not rendered here; the plan tolerates it with `|| true`); the HC rows below were measured pair by pair
- `git diff --quiet HEAD -- image-diff-policy.toml tests/golden`: references and policy untouched
- Acceptance: `grep -c 'Some("highcontrast")' apps/catalog/tests/catalog_a11y.rs` = 0; theme_flip `--list` live_high_contrast = 1, the three Task 2 names = 3; catalog_pages `--list` high_contrast_page_background_is_window_color = 1

## HighContrast golden baseline (for 08-38..08-49)

Frozen policy T=4, F=0.0001; all still FAIL (no reference or policy changed). 08-31 value in brackets.

| Golden | Differing | % | 08-31 |
|--------|-----------|---|-------|
| catalog-buttons-highcontrast-ts100-100 | 38890/737280 | 5.2748% | 5.5177% |
| catalog-buttons-highcontrast-ts100-pointerover-100 | 29707/737280 | 4.0293% | 5.1899% |
| catalog-commandslayout-highcontrast-ts100-100 | 145312/737280 | 19.7092% | 20.9901% |
| catalog-dropdowns-highcontrast-ts100-100 | 13843/737280 | 1.8776% | 4.5738% |
| catalog-dropdowns-highcontrast-ts100-pointerover-100 | 20810/737280 | 2.8225% | 4.5738% |
| catalog-flyoutsdialogs-highcontrast-ts100-100 | 10268/737280 | 1.3927% | 1.4629% |
| catalog-flyoutsdialogs-highcontrast-ts100-pointerover-100 | 7629/737280 | 1.0347% | 1.0700% |
| catalog-lists-highcontrast-ts100-100 | 65483/737280 | 8.8817% | 15.3555% |
| catalog-navigationview-highcontrast-ts100-100 | 50527/737280 | 6.8532% | 6.8245% |
| catalog-rangeprogress-highcontrast-ts100-100 | 17920/735232 | 2.4373% | 2.1537% |
| catalog-rangeprogress-highcontrast-ts100-pointerover-100 | 19002/735232 | 2.5845% | 2.1437% |
| catalog-settings-highcontrast-ts100-100 | 7187/737280 | 0.9748% | 0.9748% |
| catalog-tabview-highcontrast-ts100-100 | 3640/737280 | 0.4937% | 0.4937% |
| catalog-textinput-highcontrast-ts100-100 | 138278/737280 | 18.7552% | 17.7262% |
| catalog-textinput-highcontrast-ts100-focused-100 | 151104/737280 | 20.4948% | 17.7260% |
| catalog-toggles-highcontrast-ts100-100 | 19832/737280 | 2.6899% | 2.7653% |
| catalog-toggles-highcontrast-ts100-checked-100 | 18866/737280 | 2.5589% | 2.7593% |

The goldens are rendered with HC applied before load (no walk), so they measure resource resolution, not the walk. The remaining difference is mostly the TextBlock backplates (see Decisions) plus per-control rendering gaps owned by the page plans. TextInput rose about 1-3 points: its controls now resolve the generic.xaml HighContrast brushes (text, borders, buttons) that were null before, which the page plan will reconcile against the reference.

## Decisions Made

- Frozen per-level Foreground (WinUI's TextFormatting freeze) rather than a global default brush, so RequestedTheme subtrees keep their own theme's default text brush.
- WinUI's two post-walk mechanisms for visual states were ported rather than changing local-over-animated precedence in the property system.
- Task 3 premise corrected with pixel evidence (see Deviations 7).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Theme walk never entered most control templates**
- **Found during:** Task 1 (catalog_a11y still failing after the refreeze)
- **Issue:** `children_of` read `for_each_child` from the object's own vtable only; ToggleSwitch/TextBox/ComboBox templates stayed in their load-time theme.
- **Fix:** `ClassVTable::find_for_each_child` (base chain), used by `children_of`.
- **Files modified:** crates/uno-props/src/class_vtable.rs, crates/uno-props/src/inherited_properties.rs
- **Commit:** 3ccb88a

**2. [Rule 2 - Missing critical] generic.xaml HighContrast system brushes missing**
- **Found during:** Task 1
- **Issue:** Fluent HighContrast aliases to `SystemControl*Brush` (and `TextControl*` control keys) resolved to null; control text had no brush in HC.
- **Fix:** 62 `SystemControl*Brush` + 27 alias rows from winui generic.xaml as the built-in system-dictionary fallback; XAML StaticResource aliases fall back to it. SplitView contract's expected-unresolved framework keys updated to `[]` (they resolve now).
- **Files modified:** crates/uno-styling/src/framework_theming.rs, crates/uno-xaml/src/object_writer.rs, crates/uno-theme-fluent/tests/contract/SplitView.json
- **Commit:** 3ccb88a

**3. [Rule 1 - Bug] One ThemeResource reference per property**
- **Found during:** Task 2
- **Issue:** A built-in style's `{ThemeResource}` setter replaced the implicit style's reference; the effective Style-level value never re-resolved (RadioButton foreground stayed Light).
- **Fix:** references of different base levels chain (`PropertyExpression::as_any`, `clear_theme_resource_at` for style unapply).
- **Files modified:** crates/uno-props/src/expression.rs, crates/uno-styling/src/theme_resource.rs, crates/uno-styling/src/style.rs, crates/uno-styling/src/lib.rs
- **Verification:** crates/uno-styling/tests/theme_resource.rs#style_and_built_in_style_theme_resources_both_reresolve
- **Commit:** 6c5eb23

**4. [Rule 3 - Blocking] Storyboards/key frames unreachable by the walk**
- **Found during:** Task 2
- **Issue:** state storyboards, animations and key frames live in class data, so key frames never re-resolved and filling storyboards never re-wrote.
- **Fix:** VSM forwards the walk to the groups' storyboards; storyboards forward to animations/key frames; `RequestTickForPendingThemeChange` + `HasPendingThemeChange` ported in uno-anim (not in the plan's file list).
- **Files modified:** crates/uno-anim/src/{storyboard,timeline,parallel_timeline}.rs, crates/uno-element/src/visual_state_manager.rs
- **Commit:** 6c5eb23

**5. [Rule 1 - Bug] Binding TargetNullValue {ThemeResource} was one-shot**
- **Found during:** Task 2 (ComboBox "Pick a size" placeholder invisible in HC)
- **Fix:** live reference on the Binding object; `BindingExpression::on_theme_changed` re-resolves and re-transfers (`RefreshExpressionsOnThemeChange`).
- **Files modified:** crates/uno-xaml/src/markup_extensions.rs, crates/uno-binding/src/binding_expression.rs
- **Commit:** 6c5eb23

**6. [Plan sequencing] HC KnownGap removal moved from Task 1 to Task 2 commit**
- Task 1 alone left 49 HC failures (control templates, states, aliases), so the gap was removed in the commit that makes catalog_a11y pass; every commit stays green.

**7. [Fidelity decision] Task 3 premise corrected**
- The Uno HC references keep the empty page area transparent (pixel analysis: 94-99% transparent on most pages); their opaque black pixels are per-text backplate rectangles starting at the StackPanel margin. No resource paints the page; no engine change. The test pins `ApplicationPageBackgroundThemeBrush` = `SystemColorWindowColor` in HC and its live re-resolution, and that the bare page sets no Background. The commit is `test(theme)` rather than `fix(theme)`. Backplate recorded in deferred-items.

**Total deviations:** 5 auto-fixed (Rules 1-3), 1 sequencing, 1 fidelity decision. **Impact:** all required for the plan's truth (no invisible HC text); recorded in tracking/deviations/08-36-theme-walk.md.

## Issues Encountered

- Task 1 verify with only the refreeze still failed the catalog (49 HC texts); root causes were found one by one with throwaway headless probes (not committed).

## Known Stubs

None.

## Next Phase Readiness

HighContrast baseline above is ready for 08-38..08-49. The TextBlock backplate (`CTextBlock::RenderBackplateIfRequired`) is the largest remaining HC golden item.

## Self-Check: PASSED

- Files: tracking/deviations/08-36-theme-walk.md, all modified files present.
- Commits 3ccb88a, 6c5eb23, 2ace3db are ancestors of HEAD.
