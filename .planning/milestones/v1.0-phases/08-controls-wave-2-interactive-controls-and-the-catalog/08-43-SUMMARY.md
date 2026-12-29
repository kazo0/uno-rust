---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 43
subsystem: theming
tags: [theme-walk, element-theme, fluent, tooltip, acrylic, high-contrast, backplate, a11y]

requires:
  - phase: 08-25
    provides: AcrylicBrush (ToolTip Fluent background)
  - phase: 08-32
    provides: Fluent test harness pattern (headless window + merged XamlControlsResources)
  - phase: 08-36
    provides: theme walk into templates, VSM re-application, default text brush refreeze
provides:
  - 16 G4 upstream rows ported and passing (13 Given_ElementTheme, 2 Given_FrameworkElement_ThemeResources, 1 Given_ToolTip)
  - HighContrast TextBlock backplate + high-contrast text foreground (added scope)
affects: [08-44, 08-46, HighContrast page plans 08-38..08-49]

actuals:
  tokens: 14600
  tasks: 4
  commits: 4
plan_head_before: 2a2cc4a50279b0e8422ec98b4ebd564c9d18bdb3
plan_head_after: a87833b
commits: 4

tech-stack:
  added: []
  patterns:
    - "Runtime-test harness root: a Border standing in for XamlRoot.Content, on which ThemeHelper.UseDarkTheme sets RequestedTheme"

key-files:
  created:
    - crates/uno-theme-fluent/tests/element_theme.rs
    - crates/uno-host-headless/tests/high_contrast_backplate.rs
  modified:
    - crates/uno-text/src/unicode_text.rs
    - crates/uno-element/src/text_block.rs
    - crates/uno-theme-fluent/tests/text_fluent.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_ThemeResources.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs.json
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/deferred-items.md

key-decisions:
  - "All 16 G4 rows passed against the 08-36 theme walk: no engine change was needed in framework_theming.rs / framework_element.rs"
  - "The two Given_FrameworkElement_ThemeResources rows live in uno-theme-fluent/tests/element_theme.rs, not uno-element/tests/theme_flip.rs: they assert Fluent colours and uno-element tests cannot load the Fluent corpus"
  - "HighContrast backplate ported with its high-contrast text foreground (Uno GetHighContrastTextColors): the backplate alone made 5 catalog texts invisible (black HighlightText on the black window colour)"
  - "SystemColorDisabledTextColor falls back to SystemColorGrayTextColor (WinUI FrameworkTheming.cpp publishes it from COLOR_GRAYTEXT; no provider supplies the key)"

patterns-established:
  - "Backplate decision (RenderBackplateIfRequired condition) in the TextBlock record; drawing (merged cluster rects) in UnicodeText::draw_with_highlighters"

requirements-completed: [A11Y-02]

coverage:
  - id: D1
    description: "13 Given_ElementTheme Fluent rows (Button Normal/PointerOver brushes after RequestedTheme and root-cycle changes, CheckBox Dark storyboards and checked fill, NumberBox focused Dark text)"
    requirement: A11Y-02
    verification:
      - kind: unit
        ref: "cargo test -p uno-theme-fluent --test element_theme (16 passed)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Detached / not-yet-loaded elements take the new theme when they (re)enter the tree"
    requirement: A11Y-02
    verification:
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/element_theme.rs#when_detached_from_window_while_theme_changed"
        status: pass
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/element_theme.rs#when_styled_and_not_loaded_while_theme_changed"
        status: pass
    human_judgment: false
  - id: D3
    description: "Open ToolTip acrylic tint follows a Dark switch"
    requirement: A11Y-02
    verification:
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/element_theme.rs#when_switch_theme_fluent"
        status: pass
    human_judgment: false
  - id: D4
    description: "HighContrast TextBlock backplate (SystemColorWindowColor) and SystemColorWindowTextColor text; none under Light/Dark or HighContrastAdjustment=None"
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: "crates/uno-host-headless/tests/high_contrast_backplate.rs (3 passed)"
        status: pass
      - kind: integration
        ref: "apps/catalog/tests/catalog_a11y.rs#themes_leave_no_invisible_text_on_any_page"
        status: pass
    human_judgment: false

duration: 89min
completed: 2026-12-20
status: complete
---

# Phase 08 Plan 43: Code-built and Fluent theme rows (G4) Summary

**16 G4 theme rows (Fluent Button/CheckBox/NumberBox re-resolution, detached/unloaded theme, ToolTip acrylic) ported and passing on the 08-36 walk with no engine change, plus the added-scope HighContrast TextBlock backplate that cuts every HighContrast catalog golden's difference and makes two of them pass.**

## Performance

- **Duration:** about 89 min (13:45Z to 15:14Z)
- **Tasks:** 3 planned + 1 added scope
- **Files modified:** 8 code/tracker files (+874 / -34), plus deferred-items.md

## Accomplishments

- `crates/uno-theme-fluent/tests/element_theme.rs`: 13 Given_ElementTheme rows, 2 Given_FrameworkElement_ThemeResources rows, Given_ToolTip `When_Switch_Theme_Fluent`. All passed on first run against the 08-36 theme walk.
- Tracker: Given_ElementTheme has 0 `not ported at the Phase 8 close` rows (was 13) and 0 `awaiting:08-` tags; Given_FrameworkElement_ThemeResources 0 (was 2); Given_ToolTip 1 (was 2, the accelerator-tooltip row keeps `awaiting:v2`).
- Added scope: HighContrast TextBlock backplate (WinUI `CTextBlock::RenderBackplateIfRequired`, Uno `UnicodeText.Draw`), with Uno's high-contrast text foreground.

## Task Commits

1. **Task 1: tracer, first Given_ElementTheme Button row** - `635c53f` (test)
2. **Task 2: remaining 12 Given_ElementTheme rows** - `447e9a5` (test)
3. **Task 3: detached/unloaded and ToolTip Fluent rows** - `8e8e53d` (test)
4. **Added scope: HighContrast TextBlock backplate** - `a87833b` (feat)

## Verification (exact results)

- `cargo test -p uno-theme-fluent --test element_theme`: 16 passed (Task 1: 1, Task 2: 13)
- `cargo test -p uno-element --test theme_flip`: 51 passed
- `cargo test -p uno-host-headless --test high_contrast_backplate`: 3 passed
- `cargo test -p catalog --test catalog_a11y themes_leave_no_invisible_text_on_any_page`: passed (411 s)
- `cargo test --workspace --no-fail-fast` (final tree): 248 result lines, all ok, 0 FAILED
- `cargo xtask port-status --check --test-log <that log>`: exit 0, 0 violations. Run once at the end from the workspace log instead of after each task: port-status runs the whole workspace, about 25 min a run here.
- `cargo xtask stub-gate`: exit 0 (after each task); `cargo xtask core-purity`: exit 0 (Tasks 3 and 4)
- Acceptance: Given_ElementTheme `not ported at the Phase 8 close` = 0, `"awaiting:08-` = 0; Given_FrameworkElement_ThemeResources = 0; Given_ToolTip = 1

## HighContrast catalog goldens: backplate before/after

`cargo xtask image-diff <candidate> tests/golden/<name>.png` for each pair. The policy is unchanged (T=4, F=0.0001), and so are the references and policy files. "Before" is the final tree with `unicode_text.rs`/`text_block.rs` at their pre-backplate versions (`8e8e53d`); "after" is `a87833b`.

| Golden | Before | After | Result after |
|--------|--------|-------|--------------|
| catalog-buttons-highcontrast-ts100-100 | 11175/737280 (1.5157%) | 5431/737280 (0.7366%) | FAIL |
| catalog-buttons-highcontrast-ts100-pointerover-100 | 11475/737280 (1.5564%) | 5431/737280 (0.7366%) | FAIL |
| catalog-commandslayout-highcontrast-ts100-100 | 141350/737280 (19.1718%) | 138269/737280 (18.7539%) | FAIL |
| catalog-dropdowns-highcontrast-ts100-100 | 7965/737280 (1.0803%) | 133/737280 (0.0180%) | FAIL |
| catalog-dropdowns-highcontrast-ts100-pointerover-100 | 14932/737280 (2.0253%) | 6246/737280 (0.8472%) | FAIL |
| catalog-flyoutsdialogs-highcontrast-ts100-100 | 4240/737280 (0.5751%) | 0/737280 (0.0000%) | PASS |
| catalog-flyoutsdialogs-highcontrast-ts100-pointerover-100 | 4596/737280 (0.6234%) | 0/737280 (0.0000%) | PASS |
| catalog-lists-highcontrast-ts100-100 | 65483/737280 (8.8817%) | 59321/737280 (8.0459%) | FAIL |
| catalog-navigationview-highcontrast-ts100-100 | 9724/737280 (1.3189%) | 7119/737280 (0.9656%) | FAIL |
| catalog-rangeprogress-highcontrast-ts100-100 | 18943/735232 (2.5765%) | 12636/735232 (1.7186%) | FAIL |
| catalog-rangeprogress-highcontrast-ts100-pointerover-100 | 19002/735232 (2.5845%) | 12695/735232 (1.7267%) | FAIL |
| catalog-settings-highcontrast-ts100-100 | 7187/737280 (0.9748%) | 48/737280 (0.0065%) | PASS |
| catalog-tabview-highcontrast-ts100-100 | 3640/737280 (0.4937%) | 2540/737280 (0.3445%) | FAIL |
| catalog-textinput-highcontrast-ts100-100 | 148682/737280 (20.1663%) | 141030/737280 (19.1284%) | FAIL |
| catalog-textinput-highcontrast-ts100-focused-100 | 150408/737280 (20.4004%) | 142756/737280 (19.3625%) | FAIL |
| catalog-toggles-highcontrast-ts100-100 | 14851/737280 (2.0143%) | 4546/737280 (0.6166%) | FAIL |
| catalog-toggles-highcontrast-ts100-checked-100 | 15164/737280 (2.0567%) | 4859/737280 (0.6590%) | FAIL |

Settings ends at 48 pixels, below F=0.0001 (73 px), so it passes. Every HighContrast golden improved, and Light/Dark rendering is unchanged because the code path is gated on `high_contrast()`.

## Decisions Made

- No engine fixes: the 08-36 walk (template reach, VSM re-application, pending-theme ticks, refreeze) already satisfied every row. The plan's `framework_theming.rs` / `framework_element.rs` were not touched.
- The backplate shipped together with the high-contrast text foreground. Uno and WinUI draw backplated text in `SystemColorWindowTextColor`, using `GetHighContrastTextColors` in Uno and the alternative foreground brush in WinUI. With the backplate alone, catalog_a11y found 5 invisible texts, such as the Accent button's black `HighlightText` drawn on the black window colour.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] FrameworkElement_ThemeResources rows placed in element_theme.rs**
- **Found during:** Task 3
- **Issue:** The plan targets `crates/uno-element/tests/theme_flip.rs`, but the rows assert Fluent colours (`#E4000000` / White ButtonForeground) and uno-element tests cannot load the Fluent corpus.
- **Fix:** Ported into `crates/uno-theme-fluent/tests/element_theme.rs`, which cites `Given_FrameworkElement_ThemeResources.cs`, so port-status maps the rows there.
- **Commit:** 8e8e53d

**2. [Doc] Stale awaiting:08-21 note in text_fluent.rs**
- The NumberBox test doc comment pointed at the old awaiting tag. It now points at element_theme.rs.
- **Commit:** 447e9a5

### Added scope (orchestrator ruling, owner away)

**3. [Added scope - G4 HighContrast] HighContrast TextBlock backplate**
- **Ruling:** Port `CTextBlock::RenderBackplateIfRequired` into the Rust TextBlock render path, add a headless pixel test, and measure the HighContrast goldens before and after.
- **Done:** `text_block.rs` `high_contrast_text_colors` implements the condition: `high_contrast()` plus `UseHighContrastAdjustment`, which is Auto, or Application with `Application.HighContrastAdjustment` Auto or unset. It resolves `SystemColorWindowColor` and `SystemColorWindowTextColor`, or `SystemColorDisabledTextColor`/`SystemColorGrayTextColor` in a disabled subtree. `UnicodeText::draw_with_highlighters` takes `Option<(foreground, backplate)>`. It draws merged backplate rects (`CanMergeHighContrastBackplates`, `FlushHighContrastBackplate`) behind rendered clusters outside highlighters, before decorations and glyphs, and colours glyphs and decorations with the high-contrast foreground. Pixel test: `crates/uno-host-headless/tests/high_contrast_backplate.rs`.
- **Fix inside the scope [Rule 1]:** The first version, backplate only, failed catalog_a11y with 5 HighContrast texts invisible. The commit was amended to add the high-contrast foreground, and catalog_a11y passes.
- **Not ported:** the HighContrast opacity override (`IsHighContrastOpacityOverrideActive`) and the HighContrast selection colours. Both are recorded in deferred-items.
- **Files:** crates/uno-text/src/unicode_text.rs, crates/uno-element/src/text_block.rs, crates/uno-host-headless/tests/high_contrast_backplate.rs
- **Commit:** a87833b. The deferred-items entry now points at it.

**Total deviations:** 2 auto-fixed (1 blocking placement, 1 doc) and 1 added-scope task. **Impact:** All 16 planned rows are ported. The added scope improves every HighContrast golden.

## v2 re-tags

None. No row was re-tagged `awaiting:v2`. The Given_ToolTip accelerator-tooltip row keeps its existing `awaiting:v2` disposition, as the plan requires.

## Issues Encountered

- The first `port-status --check` run had no `UNO_SKIA_LIB`, so 656 Skia-dependent tests reported "not passing". That was an environment problem, not a regression. The final check ran from a workspace log taken with the Skia library set.

## Known Stubs

None.

## Next Phase Readiness

08-44 and 08-46 own the XAML-page theme rows. The HighContrast table above is the new baseline for 08-38..08-49. Most of the remaining HighContrast difference is in commandslayout, textinput and lists.

## Self-Check: PASSED

- Files: crates/uno-theme-fluent/tests/element_theme.rs, crates/uno-host-headless/tests/high_contrast_backplate.rs present.
- Commits 635c53f, 447e9a5, 8e8e53d, a87833b are ancestors of HEAD.
