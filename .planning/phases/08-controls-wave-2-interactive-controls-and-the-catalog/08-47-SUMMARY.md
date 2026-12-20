---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 47
subsystem: ui
tags: [list-view, grid-view, grouping, sticky-headers, catalog, G10]
gap_closure: true
status: complete
requires:
  - phase: "08"
    provides: 08-33 header controls, 08-45 Fluent list layouts, 08-51 group cache and extent strategies
provides:
  - Grouped generation, arrangement, header mapping and sticky transforms
  - Grouped Lists sample with matching Uno source data and five oracle captures
  - Five open image comparison rows for the residual gate
affects: [08-49, 08-58, 08-60]
actuals:
  tokens: 18235
  tasks: 3
  commits: 5
plan_head_before: 802c3b68d9dff61f297a6968896140b3b64c664b
plan_head_after: fd0e2a4e00b3a32d0455ec8bc2e28ee46cb2bb4c
tech-stack:
  added: []
  patterns: [grouped layout indices, CollectionViewSource, Uno headless oracle]
key-files:
  created:
    - tracking/deviations/08-47-catalog-grouped-data.md
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-47-golden-handoff.md
  modified:
    - crates/uno-element/src/virtualization/modern_collection_base_panel.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_window_management.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_container_mapper.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_iicm.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_sticky_headers.rs
    - crates/uno-element/src/selectors/list_view_base.rs
    - crates/uno-element/tests/collections.rs
    - crates/uno-element/tests/virtualizing_panels.rs
    - apps/catalog/pages/Lists.xaml
    - apps/catalog/src/pages.rs
    - tools/oracles/uno-capture/Scenes/CatalogScene.cs
    - tracking/deviations/08-08-mcbp-listview-only-files.md
    - tests/golden/catalog-lists-*.png
    - tests/golden/catalog-lists-*.json
key-decisions:
  - "Store headers by layout index and translate to source indices through GroupCache. Items retain flat view indices."
  - "Use the group style resource and typed Name and Items properties in both page initialization hooks."
  - "Keep genuine Uno captures with zero headers and hand off all five image differences under the plan exception."
requirements-completed: []
coverage:
  - id: D1
    description: Header type, content, index mapping, stacked and wrapped item positions, hidden and trailing empty groups, reset and header-only views
    requirement: CTRL-02
    verification:
      - type: test
        ref: crates/uno-element/tests/collections.rs#grouped_list_view_realizes_a_header_per_group
  - id: D2
    description: Scroll, push off, release and return through a ScrollViewer with zero cache
    requirement: CTRL-02
    verification:
      - type: test
        ref: crates/uno-element/tests/virtualizing_panels.rs#group_header_sticks_while_scrolling
duration: 33min
completed: 2026-12-20
---

# Phase 08 Plan 47: Grouped Lists Summary

**ListView and GridView realize and map group headers. Scrolling pins the active header and the next group pushes it away. The Rust catalog shows Fruits, Vegetables and Grains. Five Uno image comparisons remain open.**

## Task commits

1. `d48585b` implements grouped generation, arrangement, mappings and the first collection test.
2. `874b401` records the failing scroll test. The header stayed at offset zero after a 50-pixel scroll.
3. `a51e77a` registers headers at arrange, clears transforms on removal and resolves the 08-08 grouping entry.
4. `e1dfb84` strengthens the tracer with nonzero rows, wrap positions, a source reset and an all-empty view.
5. `fd0e2a4` adds the grouped page, matching data hooks, genuine references and hand-off.

## Verification

- Windows desktop build passed with `cargo build --locked -p catalog`. Cargo reported the existing unused workspace dependency uno-xamlc.
- All 89 collection and virtualization tests passed (42 collections, 28 virtualizing panels, 9 wrap grid, 10 virtualizing stack panel). Both named acceptance tests were listed once. All 56 selector tests and all 5 Fluent Lists tests passed.
- `cargo xtask stub-gate`, `cargo xtask core-purity` and the repeated tracer checks passed.
- The final catalog suites passed with 17 page tests, 8 accessibility tests, 2 sidecar tests and 6 golden tests. The unfiltered matrix wrote 65 candidates. The final runs used test opt-level 1 for workspace code, external packages at 0, two build jobs and no debug info or incremental builds.
- The Release oracle built with zero warnings and errors against the existing pinned Uno project outputs. Five captures succeeded with Uno 2644c82a6f, SkiaSharp 4.158.1 and no exclusions. The five PNGs are tracked through LFS.
- Every direct Lists image comparison failed at the unchanged T=4 and F=0.0001. The hand-off and provenance check passed. See [the hand-off](08-47-golden-handoff.md) for per-pair counts, locations and causes. The shared CTRL-02 requirement remains open.
- The parent owns workspace testing and shared planning state. No WASM or manual GUI run was performed in this plan.

## Deviations from Plan

- The grouped path walks visible layout groups using average stacking sizes or group-local grid cells to estimate the window. It releases detached headers independently of the item recycle queue. Variable-sized long-distance scroll estimates and focused-header retention do not have dedicated coverage.
- The first two-column page put the inactive FlipView slide within the shell's window coordinates. The theme visibility test flagged its clipped text. Moving the FlipView to the wider right column resolved this. Superseded debug runs were stopped, all five references were captured again, and the final complete suites passed without accessibility exceptions.
- The pinned Uno managed layout does not generate group headers. The oracle verifies the grouped source and records three groups, six items and zero header containers on all five renders. The Rust candidate displays the headers, shifting item labels and high-contrast backplates. 08-60 owns the open rows before 08-49. No reference was produced from Rust, no shared renderer changed and no policy was relaxed.
- Used an executor branch in the assigned T3 checkout for the GSD branch guard. The T3 branch will be fast-forwarded to these commits. No shared planning files, lockfiles or package dependencies changed.

## Self-Check: PASSED

All five task commits are ancestors of the summary. The summary, deviation and hand-off exist. The 08-47 hand-off exception covers all five image failures. The images still require follow-up.
