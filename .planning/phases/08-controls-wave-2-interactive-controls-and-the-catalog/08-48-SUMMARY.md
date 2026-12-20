---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 48
subsystem: ui
tags: [imaging, skia, list-view, fluent, checkbox]
gap_closure: true
status: complete
requires:
  - phase: 08-26
    provides: IsEnabled coercion
  - phase: 08-45
    provides: Fluent ListViewItemPresenter and selection chrome
provides:
  - RenderTargetBitmap subtree capture and dispatcher completion
  - ListViewItem disabled content opacity and three Given_CheckBox pixel comparisons
affects: [CTRL-02, G5]
actuals:
  tokens: 8745
  tasks: 2
  commits: 3
plan_head_before: 802c3b68d9dff61f297a6968896140b3b64c664b
plan_head_after: 62334a432048c36c1cacda9d4ff091a904ac19ec
tech-stack:
  added: []
  patterns: [software target readback, dispatcher completion, subtree snapshot]
key-files:
  created:
    - crates/uno-element/src/render_target_bitmap.rs
  modified:
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-composition/src/compositor.rs
    - crates/uno-gfx/src/software_render_target.rs
    - crates/uno-gfx-skia/src/skia_software_target.rs
    - crates/uno-host-headless/src/headless_host.rs
    - crates/uno-element/tests/image.rs
    - crates/uno-element/src/selectors/list_view_item.rs
    - crates/uno-theme-fluent/tests/lists_fluent.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_CheckBox.cs.json
key-decisions:
  - "Read premultiplied BGRA directly from Skia and preserve the host's existing straight RGBA readback."
  - "Limit natural captures proportionally to 4096 pixels per axis and reject invalid explicit dimensions before allocating."
  - "Apply DisabledOpacity on an effective IsEnabled change only if the presenter already has content."
requirements-completed: []
coverage:
  - id: D1
    description: Subtree capture at natural and explicit sizes, alpha, dispatcher completion and window damage
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: crates/uno-element/tests/image.rs
        status: pass
    human_judgment: false
  - id: D2
    description: Three disabled CheckBox comparisons from Given_CheckBox.cs
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: crates/uno-theme-fluent/tests/lists_fluent.rs
        status: pass
    human_judgment: false
duration: 23min
completed: 2026-12-20
---

# Phase 08 Plan 48: RenderTargetBitmap and disabled ListViewItem chrome

**RenderTargetBitmap captures an attached element's subtree as premultiplied BGRA8. Fluent list items dim existing content on disable and restore it on re-enable.**

## Task commits

1. `ca6b2ba` added capture, direct raster readback, and tests for scaling, alpha, isolation, invalid sizes and preservation of window damage. The tracer passed before and after commit.
2. `a4f0d3a` ported all three upstream tests. The two pre-disabled cases passed. The post-load case failed at the intended fill assertion at (26, 13). The measured channels stayed at 40 instead of dropping to 12. GSD classified the isolated libtest JUnit run as `RED_EVIDENCE_OK`.
3. `62334a4` applied the presenter's DisabledOpacity to the existing child, restored opacity to 1 on enable, and marked the three rows ported. It also identified the bitmap's API members for the tracker and named the completion handler type after Clippy review.

## Verification

- Windows desktop build passed for uno-element, uno-theme-fluent and uno-host-headless. Focused runs passed 37 image, 8 Fluent list, 56 selector, 37 composition, 18 Skia and 1 headless determinism tests.
- The stub, core-purity and Skia gates passed. Windows temporarily prevented Cargo from replacing the running tracker executable. All three Cargo commands passed again after it exited.
- The tracker reported 5/5 bitmap members and 3/3 CheckBox tests passing. The final command was `cargo xtask port-status --check --test-log target/08-48-verified.log`.
- Focused Clippy passed with two existing documentation indentation warnings in list_view_item_presenter.rs. Cargo also reported the existing unused uno-xamlc workspace dependency.

## Deviations and integration

- The capture required small changes outside the listed files. Composition now supports an offscreen snapshot without consuming window damage. The software target exposes native premultiplied readback, and the headless host exposes its factory. No new packages, thresholds or shared planning state changed.
- The default tracker command started a second full workspace run, which was stopped because the parent owns that verification. The first combined log lacked 24 unrelated test results. The common_styles, element_theme_pages and text_block_whitespace suites supplied all of them with 25 passing tests. The successful tracker run used the existing workspace test.log plus fresh results from those suites, image, selectors, composition and lists_fluent.
- Capture uses a host-supplied drawing factory and a laid-out element. CPU readback is synchronous and operations complete on the dispatcher. Full post-merge and WebAssembly verification remain with integration. CTRL-02 remains shared with other plans.

## Self-Check: PASSED

Both created files exist. All three task commits are ancestors of the verified head.
