---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 45
subsystem: ui
tags: [grid-view, list-view, list-box, fluent, accessibility, goldens]
gap_closure: true
status: complete
requires:
  - phase: 08
    provides: 08-35 and 08-36 Fluent rendering and theme resources, 08-40 catalog accessibility tests
provides:
  - Fluent list templates and selection chrome
  - Wrapped GridView rows at 100%, 150% and 200% text scales
  - Lists image comparison and four palette hand-offs
affects: [08-47, 08-49, 08-58]
actuals:
  tokens: 14808
  tasks: 2
  commits: 2
plan_head_before: 5e8ffa43fcd1cc826463c01b2e93ddb6d5b724ca
plan_head_after: ec482d1259fab04b1d7c243485538db76cf954f1
tech-stack:
  added: []
  patterns: [Fluent headless pixel tests, generic.xaml default styles]
key-files:
  created:
    - crates/uno-theme-fluent/tests/lists_fluent.rs
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-45-golden-handoff.md
  modified:
    - crates/uno-element/src/selectors/list_view_base.rs
    - crates/uno-element/src/selectors/list_view_item_presenter.rs
    - crates/uno-element/src/virtualization/items_wrap_grid.rs
    - crates/uno-element/src/virtualization/wrapping_layout_strategy.rs
    - apps/catalog/tests/catalog_a11y.rs
key-decisions:
  - "Use Uno WrapPanel sizing for fully realized, auto-sized default GridView rows. Preserve uniform WinUI cells for virtualized windows and explicit panels."
  - "Honor the hand-off rule for light and dark selection colors. 08-58 owns the shared accent palette."
requirements-completed: []
coverage:
  - id: D1
    description: Fluent ListBox background, ListView selection, GridView wrapping, scaled text and rounded corners
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: crates/uno-theme-fluent/tests/lists_fluent.rs
        status: pass
      - kind: integration
        ref: apps/catalog/tests/catalog_a11y.rs
        status: pass
    human_judgment: false
  - id: D2
    description: High contrast matches within policy and four light or dark pairs remain with 08-49
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: 08-45-golden-handoff.md
        status: partial
    human_judgment: false
duration: 25min
completed: 2026-12-20
---

# Phase 08 Plan 45: Fluent Lists Summary

**GridView wraps its items and fits the scaled labels. The ListView and GridView presenters draw selection, and the catalog no longer exempts clipped GridView text.**

## Task commits

1. `8ef21f0` adds the generic list templates, wrapping, automation walk and selection chrome. Five Fluent tests cover these changes and the existing ListBox background.
2. `ec482d1` records each failing Lists pair and its shared accent-color dependency.

## Verification

- Windows desktop build passed with `cargo build -p catalog`. The existing unused NavigationView field warning remains.
- `uno-element` passed 9 wrapping, 56 selector, 58 ScrollViewer and 153 text-input tests.
- All 5 Fluent list tests, 8 catalog accessibility tests and 6 catalog matrix tests passed. The final catalog runs used Cargo test opt-level 1 and debug info disabled. The tracer rerun passed, including stub-gate and core-purity.
- The diagnostic page filter was removed. The unfiltered matrix generated all five Lists images. High contrast passed with 49 differing pixels. Light at 100% and 150% failed with 422 and 466 pixels. Dark at 100% and 200% failed with 421 and 508 pixels. All four failures are listed in the hand-off, so the plan's exception-aware comparison passed.
- References, policy, golden runner and Cargo.lock have no diff from the worktree base. No packages were added.
- The orchestrator ran the workspace on an earlier snapshot. Two superseded local debug catalog runs were stopped after the final optimized runs passed. A final workspace-wide run is left to integration.

## Deviations from Plan

- [Rule 2] The GridView recipe, shared default templates and the two missing 44-pixel minimum resources were required for layout. Uno uses WrapPanel in the built-in GridView. The default ItemsWrapGrid adapts its fully realized rows to those measurements while preserving the regular virtualized strategy.
- [Rule 1] The new ScrollViewer layer hid the realized peers from a plain visual walk. ListViewBase now visits header, realized containers and footer in order. The custom peer test calls the ListView base override and retains its three-peer assertion.
- [Rule 1] The recovered fallback measured all template-less ScrollViewer content and broke keyboard focus. Restricting it to ItemsPresenter restored `when_scroll_viewer_try_move_focus`. The complete text-input suite passed.
- [Rule 2] The shared border helpers supply the item content margin and rounded chrome geometry. ListBox already paints its Fluent background at this base, so its regression test required no ListBox code change.

## Remaining work

08-49 should recompare the four light and dark pairs after 08-58 supplies the shared palette. No threshold or reference edits were made. The orchestrator owns the shared roadmap and state updates.

## Self-Check: PASSED
