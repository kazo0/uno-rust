---
phase: 09-xaml-compiler-and-theme-trimming
plan: "03"
subsystem: xaml
tags: [rust, xaml, compiler, templates, resources, theming]
requires:
  - phase: "09-02"
    provides: Page activation, object graph emission and generator drift checks
provides:
  - ControlTemplate, DataTemplate and ItemsPanelTemplate factory emission
  - Styles, typed setters, visual states, template bindings and live theme resources
  - Lazy resources, dictionary builders, inline merges and theme dictionaries
affects: [09-10, 09-11, 09-13, 09-14, 09-16]
actuals:
  tokens: 23281
  tasks: 2
  commits: 3
plan_head_before: 19c7e693bb664fb74c9554fb8b537688067a6938
plan_head_after: 31b6d3193b1c373c897edbeba304c6513f6317a4
tech-stack:
  added: []
  patterns: [TemplateFactory, weak outer dictionary references, lazy function pointers]
key-files:
  created:
    - crates/uno-xamlc/src/emit/templates.rs
    - crates/uno-xamlc/src/emit/resources.rs
    - crates/uno-xamlc/tests/templates.rs
    - crates/uno-xamlc/tests/fixtures/templates/StyledPage.xaml
    - crates/uno-xamlc/tests/fixtures/templates/Dictionaries.xaml
    - crates/uno-xamlc/tests/fixtures/templates/DataTemplates.xaml
    - crates/uno-xamlc/tests/generated/templates/mod.rs
  modified:
    - crates/uno-xamlc/src/emit/mod.rs
    - crates/uno-xamlc/src/emit/object.rs
    - crates/uno-xamlc/src/emit/page.rs
    - tools/xtask/src/xaml_gen.rs
key-decisions:
  - "Standalone dictionaries expose build() and need no component registration."
  - "A lazy entry recovers its owner from LazyContext and holds weak references to outer dictionaries."
  - "Setter.Value keeps ThemeResource as a live markup object for style or animation precedence."
requirements-completed: [XAML-05]
coverage:
  - id: D1
    description: Template parts, state changes, bindings and theme changes match the loader
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "cargo test -p uno-xamlc --test templates tracer_styled_page_template_and_theme_flip"
        status: pass
    human_judgment: false
  - id: D2
    description: Resource sharing, theme dictionaries, data template namescopes and panel factories match the loader
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "cargo test -p uno-xamlc --test templates"
        status: pass
    human_judgment: false
duration: 13min
completed: 2026-12-20
status: complete
---

# Phase 09 Plan 03 — Compiled templates and resources

**The compiled button and loader-built button showed the same named parts, visual states and brush colors through a Light to Dark settings change.** Generated template recipes use the existing `TemplateFactory` and register names within each instance.

## Accomplishments and task commits

1. `490e66a` added scoped template factories, styles, typed setters, live resource references, the styled page and a second generator job. The tracer gate passed twice.
2. `d39889b` added loader-valid dictionary and data template fixtures and captured the failing compiler assertion.
3. `31b6d31` added standalone and nested dictionaries, lazy sharing and aliases, data and items panel factories, and runtime comparisons. A grid distinguishes the declared panel from the default stack panel.

## TDD evidence

The test `dictionary_and_data_recipes_compile` ran against the initial tracer and failed at its success assertion. The loader accepted the dictionary and the compiler rejected `x:Shared` at line 26, column 41. The test executable returned 101 with one JUnit assertion failure. GSD classified the report as `RED_EVIDENCE_OK`. The same test passed after implementation. The pre-existing page directive test still rejects `x:Shared` outside a dictionary entry.

## Verification

- `cargo build -p uno-xamlc --locked` passed. `cargo test -p uno-xamlc` passed all 31 tests, comprising 17 page and CLI tests, 8 IR tests and 6 template tests. The focused template suite also passed independently.
- `cargo xtask xaml-gen` regenerated the fixtures. `cargo xtask xaml-check` reported no drift. The existing page fixture output remained unchanged.
- `cargo clippy -p uno-xamlc --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask core-purity` and `git diff --check` passed. Generated files contain no stored closure types.
- A separate local smoke test compiled generated Rust against the workspace's built libraries and confirmed that a visual state's storyboard contained its DoubleAnimation child. The checked-in tracer exercises a storyboard and state trigger. The smoke test remained under the ignored build directory.

## Deviations and scope

- **Rule 2** — The page emitter forwards the source filename so generated template origins preserve the XAML filename and position. This required a small change to `emit/page.rs` alongside the planned emitter files.
- Used the assigned T3 worktree branch for the requested local commits. No shared planning state, lockfile, thresholds or package dependencies changed.
- Native tests covered the desktop output and WebAssembly compiler profile. Browser execution and the workspace gate were outside this worktree's assignment. Dictionary Source URIs remain a positioned error for 09-10. Fluent corpus compilation and template contract parity remain with 09-16.

## Self-Check: PASSED

Verified all three implementation and test commits, the 15 changed files and the generated modules. No tracked files were deleted.
