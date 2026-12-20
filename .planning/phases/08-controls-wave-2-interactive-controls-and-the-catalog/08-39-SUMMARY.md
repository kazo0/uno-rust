---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 39
subsystem: ui
tags: [textbox, text-wrapping, disabled-state, delete-button, autosuggestbox, query-icon, numberbox, golden, theme]
gap_closure: true
status: complete

requires:
  - phase: 08-35
    provides: per-element BrushTransition and the headless idle wait (Fluent chrome renders at its resource colour)
  - phase: 08-36
    provides: the theme walk into control templates (the NumberBox placeholder re-resolves under a Dark root)
provides:
  - TextBox TextWrapping reaches the text view (ContentElement horizontal scrolling disabled while wrapping, display block takes TextWrapping as is)
  - Disabled TextBox text is dimmed (object key frames turn a Color into a SolidColorBrush for Brush targets)
  - TextBox delete button follows Uno CanShowButton (focused, single-line, non-empty, wider than 5em)
  - AutoSuggestBox QueryIcon reaches the QueryButton (SetTextBoxQueryButtonIcon, OnTextBoxLoaded, SymbolIcon SetFontSize)
  - crates/uno-theme-fluent/tests/text_input_fluent.rs (Fluent text-input rendering tests and the Given_NumberBox theme row)
  - 08-39-golden-handoff.md (every textinput/dropdowns pair diagnosed, with root-cause files owned by 08-49)
affects: [08-49]

actuals:
  tokens: 14800
  tasks: 3
  commits: 5
plan_head_before: 46c364329084112281841eae87542436ee8055c6
plan_head_after: aecc4f7

tech-stack:
  added: []
  patterns:
    - "A Color written to a Brush property by an object key frame becomes a SolidColorBrush (WinUI CBrush::Create from valueColor)"
    - "Template-part visibility owned by a VisualStateGroup is never also written locally by the control"

key-files:
  created:
    - crates/uno-theme-fluent/tests/text_input_fluent.rs
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-39-golden-handoff.md
    - tracking/deviations/08-39-text-input-chrome.md
  modified:
    - crates/uno-element/src/text_editing/text_box.rs
    - crates/uno-element/src/dropdowns/auto_suggest_box.rs
    - crates/uno-element/src/icons/symbol_icon.rs
    - crates/uno-anim/src/key_frame_collection.rs
    - crates/uno-element/tests/text_input.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NumberBox.cs.json

key-decisions:
  - "Disabled dimming was not a text-view problem. TextControlForegroundDisabled is a Color resource, and the object key frame's write to ContentElement.Foreground failed validation silently. The fix converts Color to SolidColorBrush at the key-frame write (WinUI CBrush::Create), next to the existing string-to-enum coercion."
  - "TextWrapping follows Uno TextBoxCore.OnTextWrappingChangedPartial (ContentElement HorizontalScrollBarVisibility Disabled/Hidden) and TextBoxView.SetWrapping. The old mapping wrote NoWrap (1) for every value."
  - "The delete button needs focus (Uno CanShowButton). The 08-04 visual-state test now focuses before it expects ButtonVisible."
  - "SymbolIcon::set_font_size ports CSymbolIcon::SetFontSize, which symbol_icon.rs had explicitly deferred to Phase 8 for AutoSuggestBox."
  - "Task 2 hand-off: every remaining textinput/dropdowns residual traces to a file 08-39 does not own: focus_manager initial focus, ScrollContentPresenter hit test, the state-sheet harness, text_block headings, style ThemeResource scope, AnimatedIcon visuals, Double-to-GridLength ThemeResource, and generic.xaml HelperButtonThemePadding. All are listed in 08-39-golden-handoff.md for 08-49."

patterns-established:
  - "Fluent text-input pixel tests render on an opaque white panel and measure the darkest ink inside the control"

requirements-completed: [CTRL-02, A11Y-02]

coverage:
  - id: D1
    description: "A TextWrapping=Wrap TextBox wraps across lines inside its Fluent template"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/text_input_fluent.rs#wrapped_text_box_renders_multiple_lines"
        status: pass
    human_judgment: false
  - id: D2
    description: "An IsEnabled=False TextBox draws dimmed text (TextControlForegroundDisabled)"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/text_input_fluent.rs#disabled_text_box_text_is_dimmed"
        status: pass
    human_judgment: false
  - id: D3
    description: "The TextBox delete button shows only on a focused, single-line TextBox with text"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/text_input_fluent.rs#delete_button_shows_only_on_a_focused_single_line_text_box"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#text_box_visual_states_follow_focus_and_pointer"
        status: pass
    human_judgment: false
  - id: D4
    description: "AutoSuggestBox QueryIcon is shown in the query button"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/text_input_fluent.rs#auto_suggest_box_query_button_shows_the_query_icon"
        status: pass
    human_judgment: false
  - id: D5
    description: "Given_NumberBox When_NB_Fluent_And_Theme_Changed is ported and passes"
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/text_input_fluent.rs#when_nb_fluent_and_theme_changed"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check (0 violations)"
        status: pass
    human_judgment: false
  - id: D6
    description: "Every catalog-textinput-* and catalog-dropdowns-* golden passes image-diff or is handed off with a root-cause file outside this plan"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "Task 2 verify line (goldens_catalog + image-diff loop with the hand-off file + policy/references untouched + dropdowns tests)"
        status: pass
    human_judgment: true
    rationale: "No pair passes image-diff yet. All 15 pairs are handed off to 08-49 with diagnosed root causes, and 08-49 must close them. The must-have 'every golden passes' is not met by 08-39 alone."

duration: 83min
completed: 2026-12-20
---

# Phase 8 Plan 39: TextBox wrapping, disabled dimming and text-input chrome Summary

**The Fluent TextBox now wraps (ContentElement horizontal scrolling is disabled and the display block keeps TextWrapping) and dims disabled text (object key frames turn the `TextControlForegroundDisabled` Color into a brush). The delete button and the AutoSuggestBox query icon now follow WinUI/Uno, and the Given_NumberBox theme row is ported. Light TextInput went from 18.48% to 1.86% differing pixels. Every remaining textinput/dropdowns residual is diagnosed and handed to 08-49.**

## Performance

- **Duration:** about 83 min
- **Started:** 2026-12-20T15:33:26Z
- **Completed:** 2026-12-20T16:56:15Z
- **Tasks:** 3 of 3
- **Files modified:** 9 (including this SUMMARY's deviations note)

## Accomplishments

- **Wrapping (G2).** There were two bugs. The display TextBlock mapped every `TextWrapping` value to `1`, which is `NoWrap`, so it never wrapped. And the template's `ContentElement` ScrollViewer kept `HorizontalScrollBarVisibility=Hidden`, which measures the text view at infinite width. The port now follows Uno `TextBoxView.SetWrapping` and `TextBoxCore.OnTextWrappingChangedPartial`: `Disabled` while wrapping, `Hidden` for NoWrap.
- **Disabled dimming (G2).** The Disabled state did run, and BorderElement got the disabled fill. But `TextControlForegroundDisabled` is a `<Color>` resource, so the `ObjectAnimationUsingKeyFrames` write of a Color to `ContentElement.Foreground` (a Brush) failed validation, and the error was dropped. Object key frames now convert Color to `SolidColorBrush`, as WinUI's `CBrush::Create` does. The text view already inherited the change correctly.
- **Delete button.** It now follows Uno `CanShowButton`: text, focus, editable, no AcceptsReturn, NoWrap, and `ActualWidth > 5em`. It is re-evaluated on SizeChanged. The local Visibility write that showed it on every unfocused box with text is gone.
- **AutoSuggestBox QueryIcon.** Ported `SetTextBoxQueryButtonIcon`, `OnTextBoxLoaded` and `CSymbolIcon::SetFontSize(0)`, so `QueryIcon="Find"` reaches the QueryButton.
- **Given_NumberBox `When_NB_Fluent_And_Theme_Changed`** is ported. It passes on 08-36's theme walk. No further text-input change was needed, because the template part's ThemeResources already resolve against the Dark root.
- **Golden effect** (`cargo xtask image-diff`, policy unchanged; "was" is the 08-31 baseline, or 08-43 for HighContrast):

| Pair | Was | Now |
|---|---|---|
| catalog-textinput-light-ts100-100 | 18.4847% | 1.8606% |
| catalog-textinput-light-ts100-focused-100 | 24.9307% | 3.5872% |
| catalog-textinput-light-ts150-100 | 18.1714% | 3.0253% |
| catalog-textinput-dark-ts100-100 | 18.2676% | 1.8934% |
| catalog-textinput-dark-ts100-focused-100 | 18.3432% | 3.6125% |
| catalog-textinput-dark-ts200-100 | 16.9809% | 2.7135% |
| catalog-textinput-highcontrast-ts100-100 | 19.1284% | 0.2341% |
| catalog-textinput-highcontrast-ts100-focused-100 | 19.3625% | 0.4682% |
| catalog-dropdowns-light-ts100-100 | 2.5376% | 0.1124% |
| catalog-dropdowns-light-ts100-pointerover-100 | 2.5376% | 1.7362% |
| catalog-dropdowns-light-ts150-100 | 3.1685% | 0.1794% |
| catalog-dropdowns-dark-ts100-100 | 2.5073% | 0.1409% |
| catalog-dropdowns-dark-ts100-pointerover-100 | 2.5003% | 1.7011% |
| catalog-dropdowns-highcontrast-ts100-100 | 0.0180% | 0.0209% |
| catalog-dropdowns-highcontrast-ts100-pointerover-100 | 0.8472% | 0.8430% |

  The HighContrast dropdowns default sheet is 21 px worse. The Find glyph is now drawn, but it is clipped by H6 (below). The remaining causes are all in files 08-39 does not own (details in `08-39-golden-handoff.md`):
  - H1: no initial focus on window activation.
  - H2: `scroll_content_presenter_hit_test_local` returns true outside the presenter's bounds, so taps and hovers land on the last text control.
  - H3: the oracle uses `GoToState` while the candidate uses a real click or hover.
  - R1: heading TextBlocks drawn opaque.
  - H4: Style-setter ThemeResources ignore the NumberBox template's `Grid.Resources`.
  - H5: no `AnimatedChevronDownSmallVisualSource`.
  - H6: a Double ThemeResource into `ColumnDefinition.Width`, and a missing `HelperButtonThemePadding`.
  - H7: the Uno PasswordBox mask is unscaled at 150%.

## Task Commits

1. **Task 1, tracer: wrapped Fluent TextBox and disabled dimming.** `4cb2a01` (fix)
2. **Task 2: TextInput and Dropdowns goldens.** `fb2a708` (fix, delete button), `4b0e29e` (fix, AutoSuggestBox query icon), `d587ae4` (docs, golden hand-off)
3. **Task 3: Port When_NB_Fluent_And_Theme_Changed.** `aecc4f7` (test)

## Verification (exact results)

- **Task 1 verify:**
  - `cargo test -p uno-element --test text_input`: 153 passed.
  - `cargo test -p uno-theme-fluent --test text_input_fluent`: 2 passed (at that commit).
  - `cargo xtask stub-gate`: exit 0. `cargo xtask core-purity`: exit 0.
  - Acceptance: `--list | grep -c 'wrapped_text_box_renders_multiple_lines\|disabled_text_box_text_is_dimmed'` = 2.
  - Tracer gate: verify re-run passed before expansion.
  - Red check: before the fix, both tests failed ("33 vs one line 33"; "disabled text is dimmed: 27 (enabled 27)").
- **Task 2 verify line:**
  - `cargo test -p catalog --test goldens_catalog`: 5 passed.
  - The hand-off file exists and lists all 15 pairs, so the image-diff loop skips them.
  - `git diff --quiet HEAD -- image-diff-policy.toml tests/golden`: rc 0.
  - `cargo test -p uno-element --test dropdowns`: 74 passed.
  - Whole line: rc=0.
- **Task 3 verify:**
  - `cargo test -p uno-theme-fluent --test text_input_fluent`: 5 passed.
  - `cargo xtask port-status --check`, run with `UNO_SKIA_LIB` set: rc 0, 0 violations. It runs the whole workspace test suite.
  - Acceptance: `grep -c 'not ported at the Phase 8 close' Given_NumberBox.cs.json` = 0.
  - Without `UNO_SKIA_LIB`, port-status reports Skia-dependent tests as not passing. That is an environment issue, not a code failure.
- **Regression:**
  - `cargo test -p uno-anim`: all pass.
  - `cargo test -p uno-element --test icons`: 47 passed.
  - The whole workspace suite passes inside the port-status run.
- **Plan-level checks:** text_input, text_input_fluent and dropdowns pass. stub-gate and core-purity: exit 0. `tests/golden` and `image-diff-policy.toml` are untouched.

## Decisions Made

See `key-decisions` above. Upstream line references are in `tracking/deviations/08-39-text-input-chrome.md`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3, blocking] Color-to-Brush conversion in `crates/uno-anim/src/key_frame_collection.rs`, a file the plan does not list**
- **Found during:** Task 1.
- **Issue:** The plan guessed that the text view ignored the templated Foreground. The real cause was that the Disabled state's object key frame carried a `Color` (`TextControlForegroundDisabled` → `TemporaryTextFillColorDisabled`), and it was dropped when written to a Brush property.
- **Fix:** `color_to_brush` in the key-frame write path (WinUI `CBrush::Create` from `valueColor`). The plan's hand-off rule applies to Task 2 residuals. This fix was needed for Task 1's must-have truth, and no other plan lists the file.
- **Files modified:** `crates/uno-anim/src/key_frame_collection.rs`
- **Verification:** `disabled_text_box_text_is_dimmed`; the `uno-anim` and `uno-element` suites stay green.
- **Committed in:** `4cb2a01`

**2. [Rule 3, blocking] `SymbolIcon::set_font_size` in `crates/uno-element/src/icons/symbol_icon.rs`, a file the plan does not list**
- **Found during:** Task 2 (AutoSuggestBox query icon).
- **Issue:** WinUI's `SetTextBoxQueryButtonIcon` calls `SymbolIcon::SetFontSize(0)`, and symbol_icon.rs had deferred that API to Phase 8 for exactly this caller.
- **Fix:** A small additive port of `CSymbolIcon::SetFontSize` / `m_fontSize`.
- **Files modified:** `crates/uno-element/src/icons/symbol_icon.rs`
- **Verification:** `auto_suggest_box_query_button_shows_the_query_icon`; the icons suite passes (47).
- **Committed in:** `4b0e29e`

**3. [Rule 1, bug] The 08-04 visual-state test expected ButtonVisible without focus**
- **Found during:** Task 2.
- **Issue:** `text_box_visual_states_follow_focus_and_pointer` set text on an unfocused TextBox and expected `ButtonVisible`. Uno requires focus (`CanShowButton`).
- **Fix:** The test focuses the box before it expects `ButtonVisible`.
- **Files modified:** `crates/uno-element/tests/text_input.rs`
- **Committed in:** `fb2a708`

---

**Total deviations:** 3 auto-fixed (2 blocking, 1 bug).
**Impact on plan:** Each one is needed for a must-have or for fidelity. No scope creep. Every Task 2 residual whose root cause is outside the plan's files was handed off, not edited.

## Issues Encountered

- **The goldens must-have is not met.** "Every catalog-textinput-* and catalog-dropdowns-* golden passes image-diff" does not hold: all 15 pairs still differ. Each one is listed, with root-cause files, in `08-39-golden-handoff.md`, as the plan's hand-off rule requires. 08-49 owns closing them. The most impactful cause is H2, the ScrollContentPresenter hit test. It makes a tap on one TextBox focus a later one, which is a real input bug and not only a golden issue. The fix is to limit the hook to the presenter's render bounds in `scroll_content_presenter.rs`.

## Known Stubs

None. No stub patterns were added in the changed files.

## User Setup Required

None. No external service configuration is required.

## Next Phase Readiness

08-49 can close the textinput and dropdowns pairs from the hand-off file. H1, H2 and H6 are the largest remaining contributors.

---
*Phase: 08-controls-wave-2-interactive-controls-and-the-catalog*
*Completed: 2026-12-20*

## Self-Check: PASSED
