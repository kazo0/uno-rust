---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 56
subsystem: ui
tags: [expander, animated-icon, ellipse, skia, golden]
gap_closure: true
status: complete
requires:
  - phase: 08-40
    provides: CommandsLayout Expander hand-off
  - phase: 08-42
    provides: Settings Dark RadioButton hand-off T6
provides:
  - Regression tests for initial expansion, the checked header and the rendered static fallback
  - Per-pixel stroke isolation and a count of the remaining Settings Dark differences
affects: [08-57, 08-59, 08-60, 08-49]
actuals:
  tokens: 2501
  tasks: 2
  commits: 4
plan_head_before: 5e8ffa43fcd1cc826463c01b2e93ddb6d5b724ca
plan_head_after: 97262b3a9c7fd361331c7153feada13d0ce99929
tech-stack:
  added: []
  patterns:
    - Compare the rendered fallback with the attached AnimatedIcon state
    - Render the same ellipse with transparent fill to isolate stroke coverage
key-files:
  created: []
  modified:
    - crates/uno-element/tests/layout_controls.rs
    - crates/uno-theme-fluent/tests/commands_fluent.rs
    - crates/uno-element/tests/shapes.rs
key-decisions:
  - "Keep the Fluent static fallback per the 08-57 oracle ruling. Initial state and header binding already work."
  - "Leave stroke rasterization to the Skia backend. The black fill contributes no RGB to the disputed pixels."
requirements-completed: []
coverage:
  - id: D1
    description: Pre-template expansion opens content and selects the checked header and NormalOn state
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/layout_controls.rs#expander_created_expanded_goes_to_expanded_state"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/commands_fluent.rs#expanded_expander_shows_up_chevron"
        status: pass
    human_judgment: false
  - id: D2
    description: Settings Dark stroke contribution and catalog parity
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/shapes.rs#ellipse_stroke_edge_does_not_bleed_fill"
        status: pass
      - kind: automated_ui
        ref: "cargo xtask image-diff target/golden-candidates/catalog-settings-dark-ts100-100.png tests/golden/catalog-settings-dark-ts100-100.png"
        status: fail
    human_judgment: false
duration: 99min
completed: 2026-12-20
---

# Phase 08 Plan 56: Expander and Ellipse rendering summary

The expanded header requests `NormalOn` and draws the static down glyph. All 78 Settings Dark differences occur on six radio rings. Both investigations produced regression tests. Neither golden hand-off qualifies for a closure stamp.

## Hand-off lines closed

| Hand-off | Result | Evidence and owner |
| --- | --- | --- |
| 08-40 CommandsLayout Expander, all four pairs | Open. Initial state, binding and content layout verified. The old reference draws an up chevron and clips the open content. | `7b43787`, `1937565`. 08-57 handles fallback and settling, 08-59 recaptures, 08-60 rechecks the pairs including the separate CommandBar and text-scale causes. |
| 08-42 T6 Settings Dark ts100 | Open. 78 of 737,280 before and after (0.0106%). Each group of three radios accounts for 39. | `46cb6d8`, `97262b3`. 08-60 should compare Skia stroke coverage on matched builds after 08-59. |

## Task 1 — Initial expansion and actual drawing

- `7b43787` sets IsExpanded before applying the template. The actual group/state pairs are `ExpandStates/ExpandDown` and `ExpandDirectionStates/Down`. The content is visible and arranged to its full 100 DIP fixture height. With Fluent XAML the header is checked, the common state is `Checked`, and the content draws.
- `1937565` checks the live fallback child and ink. Despite the plan's test name, `expanded_expander_shows_up_chevron` verifies the **request** for the up chevron. The two attached states are `NormalOn` and `NormalOff`. Both children are FontIcons with U+E70D and identical, nonblank crops.
- In CommandsLayout light ts100 the 12×12 crops centered at (184,336) and (141,449) both point down in the candidate. The reference points up and down respectively. The full pair differs at 13,339 pixels, including unrelated content and CommandBar differences.
- `layout_controls/expander.rs` already updates both state groups on template apply. Fluent `Expander.xaml` binds IsChecked two ways. `Expander_themeresources.xaml` selects NormalOn at line 205 and supplies ExpanderChevronDownGlyph at line 285. Static v1 `crates/uno-element/src/icons/animated_icon.rs` creates the fallback child. Playing AnimatedChevronUpDownSmallVisualSource belongs to REND-05. Changing Expander to swap glyphs would diverge from 08-57's explicit fallback capture contract.

## Task 2 — Settings Dark ring measurements

- `46cb6d8` checks the 20×20 ellipse with fill #19000000 and 1 px stroke #8BFFFFFF. The first reference ring at (24,62) and candidate agree on row 72 at the outer band (245,245,245,130), inner blend (92,92,92,36) and interior (0,0,0,25).
- `97262b3` renders again with transparent fill. Across all 400 pixels, each filled pixel's premultiplied RGB channel equals the stroke-only alpha. At fixture (17,13), equivalent to catalog (30,64), the stroke alone is (255,255,255,1). One unit of premultiplied white at alpha 25 gives straight RGB 10. The candidate is (10,10,10,25) and the reference is (0,0,0,25). At (29,62) even the transparent exterior differs by two alpha units. This isolates a stroke coverage difference.
- At the repository policy T=4 and F=0.0001, each ring has 13 differing pixels among 23 unequal pixels. All six occupy x=24–43 with top rows 62, 98, 134, 210, 246 and 282. The initial test comment's 36 counted only deltas above 16. The policy count is 78, five over the 73-pixel limit. The before count applies to this plan's base because only tests changed. The earlier 08-42 percentage included heading differences.
- `shapes/ellipse.rs` uses the inset oval. `shapes/shape.rs` draws fill then stroke geometry. In `crates/uno-gfx-skia/src/`, inspect `skia_path_builder.rs` (clockwise oval), `skia_geometry_factory.rs` (stroke fill path), `skia_drawing_session.rs` and `skia_handles.rs` (antialiased path), then `skia_software_target.rs` (premultiplied BGRA to straight RGBA). The sidecar reports SkiaSharp 4.158.1 and the candidate uses 4.159.0. The exact reason for the coverage delta remains unproven. Compare identical oval draws on both builds before changing paint or readback.

## Verification

| Check | Result |
| --- | --- |
| Resumed build and unchanged suites, supplied by orchestrator | Build passed. layout_controls 29/29 and goldens_catalog 6/6 passed. |
| Changed suites rerun after strengthening assertions | commands_fluent 4/4 and shapes 54/54 passed. |
| `cargo xtask stub-gate` and `git diff --check` | Passed. No new stubs, packages or trust boundaries. |
| `target/resume-56-diffs.log` | 15 of 65 pairs passed, 50 failed. All four CommandsLayout pairs failed. Settings Dark independently rerun with `--out` returned 1, confirming 78 differences. |
| `cargo clippy -p uno-element --all-targets -- -D warnings` | Failed on pre-existing type complexity in `uno-styling/src/framework_theming.rs` lines 490 and 595. With `--no-deps`, unused `pane_title_element` in `navigation/navigation_view.rs` line 327 and type complexity in `keyboard_accelerator_utility.rs` line 242 also failed. |

## Deviations from Plan

Both task commits and both follow-ups are test-only. Initial state already works, and the static glyph follows the agreed v1 behavior. The ellipse probe isolates backend coverage outside the shape files, so the plan's stop condition applies. No production code, thresholds, references, hand-off files or shared planning state changed. CTRL-02 remains open. Duration includes the interruption from the original worktree ledger start.

## Self-Check: PASSED

Verified the summary and three test files exist. All four task commits are ancestors of the recorded head. The ledger range contains four commits and 10,004 diff characters. The image and lint failures above remain open.
