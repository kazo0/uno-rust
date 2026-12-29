---
phase: 09-xaml-compiler-and-theme-trimming
plan: "09"
subsystem: xamlc
tags: [resources, theme, visual-states, compiler, skia]
requires:
  - phase: "09-16"
    provides: Integrated Fluent compilation and parity coverage
  - phase: "09-10"
    provides: Dictionary URI resolution, markup extensions and subclass activation
provides:
  - Compiled upstream resource pages and 32 executable tracker rows
  - Named dictionary fields on visual components and attached app property metadata
  - Live template theme refresh and dictionary scope for style setters
affects: ["09-07"]
actuals:
  tokens: 92164
  tasks: 3
  commits: 3
  plan_head_before: c3020c1fae0fd72c26a1699879ced0de18301486
  plan_head_after: fe357b52838b822c6d6f8961ce3da0d23dde6e73
tech-stack:
  added: []
  patterns: [compiled fixture job, foreign class vtables, weak dictionary references]
key-files:
  created:
    - crates/uno-xamlc/tests/ported_resources.rs
    - crates/uno-xamlc/tests/fixtures/ported_resources/
    - crates/uno-xamlc/tests/generated/ported_resources/
    - tracking/deviations/09-09-compiled-resource-tests.md
  modified:
    - tools/xtask/src/xaml_gen.rs
    - crates/uno-xamlc/src/emit/resources.rs
    - crates/uno-xamlc/src/emit/mod.rs
    - crates/uno-xamlc/src/types.rs
    - crates/uno-xamlc/src/coverage.rs
    - crates/uno-xaml/src/namespace.rs
    - crates/uno-xaml/src/lib.rs
    - crates/uno-styling/src/framework_theming.rs
    - crates/uno-styling/src/theme_resource.rs
    - crates/uno-styling/src/style.rs
    - crates/uno-styling/src/resource_dictionary.rs
key-decisions:
  - Apply the pinned project's extra conditional namespace only in the unit-test profile.
  - Preserve the declaration dictionary of each themed setter across BasedOn chains.
  - Use one object for a shared named field and its dictionary entry.
requirements-completed: [XAML-05]
coverage:
  - id: D1
    description: Compiled pages execute 13 ThemeResource, 3 VisualStateManager and 16 ResourceDictionary tests
    requirement: XAML-05
    verification:
      - kind: integration
        ref: cargo test -p uno-xamlc --test ported_resources
        status: pass
  - id: D2
    description: Checked-in output matches all 25 compiled XAML fixtures
    requirement: XAML-05
    verification:
      - kind: integration
        ref: cargo xtask xaml-check
        status: pass
status: complete
duration: 20 min
completed: 2026-12-20
---

# Phase 9 Plan 09 — Compiled resource tests

All 32 assigned upstream tests pass. Only their dispositions changed in the three inventories. No assigned row was deferred or excluded.

## Task commits

1. `f7170ce2` adds the fixture job, application dictionaries and first light-theme test. The pinned method instantiates Test_Control. Both Test_Control and Test_Page compile. The unit-test profile honors the upstream project’s unittests prefix. App metadata supports attached properties. The built-in foreground brush follows Uno’s Generic.xaml.
2. `4eb583f8` adds the 12 remaining ThemeResource tests and three UserControl cases. Template markup resolves in its declaration scope before loading and refreshes against the visual tree on load and theme changes. Styles retain weak links to their defining dictionaries for themed setters. Generated animation calls use the XAML runtime’s existing animation dependency.
3. `fe357b52` adds all 16 ResourceDictionary tests. Shared named entries use the same generated fields as ordinary named objects. The test supplies both converters and the alternating dictionary constructor. The checks include object identity, gradient stops, lexical forward references, implicit styles and distinct subclass instances.

## Verification

- The desktop build and all-target Clippy with warnings denied passed for uno-styling, uno-xaml, uno-xamlc and xtask. The standalone compiler Clippy gate passed as well.
- Package tests passed for uno-styling (113), uno-xaml (216), uno-xamlc (135 including 32 new tests) and xtask (79). The final compiler rerun passed all 135. Focused uno-element tests passed for theme_flip (51), visual_state_manager (38) and the text selection filter (17). Fluent with the compiled feature passed compiled_theme (4) and template_contract (13). These runs cover 666 tests excluding repeat runs, with zero failures or ignored tests.
- Generation, xaml-check, stub-gate and port-status --check passed. The tracker also passed with phase7 and phase8 closed. The file reports 108 passing out of 108 ported across its three cited inventories. Coverage combined the supplied merged-08-60-originals-tests.log with fresh local logs, including the newer TextBlock tests missing from the baseline. No capture was run.
- The supplied baseline records failures in text_scales_leave_no_clipped_text_on_any_page and text_block_menu_respects_focus_moved_by_selection_changed. Parent integration owns those and the workspace run. No browser or WebAssembly execution was performed.
- Fixture comparison against git show at uno@2644c82a6f passed for all 25 files after accounting for trailing provenance comments, BOMs and line endings. The generated coverage manifest reports compiled mode for all 25. The upstream space at the end of line 21 in ThemeResource_Named_ResourceDictionary_Override.xaml is deliberately preserved. It is the sole git diff --check finding. The Rust test passed rustfmt.
- The deviation note describes the test-side C# projections. No dependency, policy, reference checkout, unrelated inventory or shared planning state changed.

## Self-Check: PASSED

All three implementation commits are ancestors of this summary. All 70 implementation paths exist. The 32 Rust test names match the assigned upstream rows exactly under the tracker’s snake-case mapping. The implementation diff contains 368,655 characters.
