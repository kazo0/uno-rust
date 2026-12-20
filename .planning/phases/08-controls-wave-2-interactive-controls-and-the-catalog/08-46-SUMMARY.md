---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 46
subsystem: theming
tags: [element-theme, theme-resource, xaml-reader, a11y]
requires:
  - phase: 08-32
    provides: Fluent headless XAML page harness
  - phase: 08-43
    provides: Given_ElementTheme tracker and Fluent theme tests
  - phase: 08-44
    provides: Default text foreground and system brush resolution
provides:
  - 20 passing Given_ElementTheme XAML page tests
  - Private type aliases for the system brush definitions and cache
affects: [08-50]
actuals:
  tokens: 8620
  tasks: 2
  commits: 3
plan_head_before: f9d76e34ef7cdade02388a1de502d6cf5f90e3ea
plan_head_after: 44e6f9e65aa8968b8c731c648f739764c90fdd33
commits: 3
tech-stack:
  added: []
  patterns: [support::load_page, support::load]
key-files:
  created:
    - crates/uno-theme-fluent/tests/element_theme_pages.rs
  modified:
    - crates/uno-styling/src/framework_theming.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json
key-decisions:
  - Verify the dark application theme after creating the headless host in the light subtree tests.
  - Attach manually loaded template content before reading its inherited brush.
requirements-completed: [A11Y-02]
coverage:
  - id: D1
    description: The first 20 XAML rows in Given_ElementTheme pass with the Fluent theme.
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: cargo test -p uno-theme-fluent --test element_theme_pages
        status: pass
    human_judgment: false
duration: 18min
completed: 2026-12-20
status: complete
---

# Phase 08 Plan 46: Given_ElementTheme XAML pages, part 1

**The first 20 of 38 XAML rows pass. The tracker now reports 80 of 80 ported tests passing across the 112 upstream rows.**

## Accomplishments

- The tracer loads the pinned Uno markup through `support::load_page`. Child and grandchild backgrounds change from blue to orange when the application switches to Dark.
- The next 19 rows cover application and element theme changes, explicit boundaries, late attachment, local dictionaries, DataTemplate realization, style replacement and inherited TextBlock foregrounds.
- Compared the inventory with the base commit. Exactly the first 20 eligible rows changed to `ported`. No v2 re-tags, new dependencies, threshold changes or runtime behavior changes.

## Task Commits

1. `5a998d0` ports the nested theme-resource tracer and its tracker row.
2. `141b863` names the system brush tuples to clear the existing Clippy blocker.
3. `44e6f9e` ports the 19 additional rows and updates their dispositions.

## Verification

- `cargo test -p uno-theme-fluent --test element_theme_pages` passed 1/1 at the tracer and 20/20 after expansion. The tracer test and tracker check both passed again before expansion.
- `cargo test -p uno-theme-fluent --no-fail-fast` passed 131 tests. The element_theme, element_theme_pages and theme_resource_pages targets also passed 45/45 with one test thread.
- `cargo test -p uno-styling --quiet` passed 111 tests.
- `cargo xtask port-status --check --test-log target/08-46-tests.log` exited 0. The worktree log combines the existing full workspace run at `X:/src/uno-rust/target/test.log` with fresh element_theme_pages output. The parent handles the post-merge workspace run.
- `cargo xtask stub-gate` and `cargo xtask core-purity` exited 0.
- `cargo clippy -p uno-styling --lib -- -D warnings` and `cargo clippy -p uno-theme-fluent --test element_theme_pages --no-deps -- -D warnings` passed. The build still reports the unrelated unused `pane_title_element` field in uno-element.
- Rustfmt check on the new test file and `git diff --check` passed.

## Deviations from Plan

- **Rule 3, existing blocker.** Reproduced the two reported Clippy type-complexity errors in framework_theming.rs and added private aliases for the declaration and cache entry types.
- **Test translations.** The explicit Dark foreground row now performs the app switch described by its name. The late child under a Light parent explicitly starts the app in Dark. Shared XAML reference borders replace repeated construction of the temporary reference panel.
- Rust exposes parameterless `DataTemplate::load_content`. The manual template test sets the result as the live anchor's content and checks ActualTheme and the green brush after attachment, matching WinUI `CDependencyObject::EnterImpl` (winui@14364e6c, src/dxaml/xcp/core/core/elements/depends.cpp, lines 1023–1048).

## Next Phase Readiness

08-50 owns the remaining 18 `awaiting:phase6:xaml` rows, beginning with `When_Setter_VisualState_Entered_After_Element_Theme_Change`.

## Self-Check: PASSED

Both task commits and the separate lint fix are present. The tracker and test file agree on all 20 new tests.
