---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 50
subsystem: theming
tags: [element-theme, theme-resource, xaml-reader, animation]
requires:
  - phase: 08-46
    provides: First 20 Given_ElementTheme XAML tests and Fluent page helpers
provides:
  - 17 additional passing Given_ElementTheme XAML tests
  - Brush literal conversion for discrete object keyframes
affects: [A11Y-02, APP-11]
actuals:
  tokens: 8726
  tasks: 1
  commits: 1
plan_head_before: 913038cfc18c63bad272c6dd6ae336fbc63d89ea
plan_head_after: 809fda1f8074a283a3ea20baf2178487a46c9f18
commits: 1
tech-stack:
  added: []
  patterns: [support::load_page, support::load_page_wrapped, support::load]
key-files:
  created: []
  modified:
    - crates/uno-anim/src/key_frame_collection.rs
    - crates/uno-theme-fluent/tests/element_theme_pages.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json
key-decisions:
  - Exercise the animated Fill before and after the theme change to verify TemplateBinding restoration.
  - Defer only the RichTextBlock owner scenario to APP-11 after reproducing the activation failure.
requirements-completed: [A11Y-02]
coverage:
  - id: D1
    description: All 18 remaining ElementTheme rows are accounted for and the file has no Phase 6 tokens.
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: cargo test -p uno-theme-fluent --test element_theme_pages
        status: pass
      - kind: other
        ref: cargo xtask port-status --check --test-log target/08-50-combined.log
        status: pass
    human_judgment: false
duration: 20min
completed: 2026-12-20
status: complete
---

# Phase 08 Plan 50: Given_ElementTheme XAML pages, part 2

**The tracker now has 97 passing ports across 112 rows. Of the 38 original XAML rows, 37 run on the Fluent page harness and one requires APP-11.**

## Task Commit

- `809fda1` ports 17 tests, fixes brush conversion and updates the 18 remaining dispositions. No other tracker rows changed.

## Accomplishments

- Checked the XAML against Uno at `2644c82a6f`. The tests cover nested themes, text and button foregrounds, styles applied after loading, visual state setters, TemplateBinding and a non-FrameworkElement in a DataTemplate.
- Registered the upstream Issue475ThemedDO and its ForegroundBrush dependency property using dynamic metadata. Its Tag resolves the Light subtree's green brush under a Dark application.

## Deviations from Plan

- **Rule 1, animation bug.** The initial run left the original background on the Rectangle during SomeState. A final equality check alone would miss this. In `uno-anim/src/key_frame_collection.rs`, object keyframes targeting Brush or SolidColorBrush now parse color literals and reuse the existing animated brush conversion path. See WinUI at `14364e6c`, `src/dxaml/xcp/components/DependencyObject/ValueBuffer.cpp`, RepackageValue_String, lines 1110–1178. The regression test checks Orange through the theme switch and the updated template brush after returning to Default.
- **Only v2 disposition.** `When_ToolTip_Owner_Is_TextElement_Theme_Forwards` requires APP-11 RichTextBlock depth. XamlReader rejected the upstream RichTextBlock as non-activatable before loading its Paragraph, Hyperlink and Run. The tracker preserves the original scenario for APP-11.

## Verification

- Baseline 20/20. First expansion 36/38 exposed the two issues above. Final page suite 37/37. A serial run of element_theme, element_theme_pages and theme_resource_pages passed 62/62.
- All 90 uno-anim tests passed. The theme_flip, text_fluent and range_fluent targets passed 74/74. Six focused tests in dropdowns, flyout, popup and text_input passed. Matching these fresh runs and the serial results to the tracker covered all 97 ported names.
- `cargo xtask port-status --check --test-log target/08-50-combined.log` passed with 97/97 for ElementTheme. This log combines the prior workspace run at `X:/src/uno-rust/target/test.log` with the fresh focused results. The initial log lacked four unrelated names. Running common_styles and text_block_whitespace supplied them, with 5/5 passing. The parent owns full post-merge testing.
- The separate `--closed-phase phase6` scan used the initial log. It reported the four missing names across 11 citations and one closed-phase row in Given_Popup, `When_Window_Deactivated_Then_Earlier_Handler_Sees_LightDismiss_Popup_Open`. No ElementTheme violations. A direct inventory check found zero Phase 6 tokens in Given_ElementTheme. The popup row remains outside this plan.
- Stub-gate, core-purity, Clippy with warnings denied for the page test and uno-anim library, rustfmt on the page file and `git diff --check` passed. Cargo reported the existing unused uno-xamlc workspace dependency.

## Self-Check: PASSED

Verified the task commit, all three modified files, the summary, 97/97 passing ports and zero Phase 6 tokens in the ElementTheme tracker.
