---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 57
status: complete
subsystem: testing
tags: [catalog, uno, skia, golden, input-injection]
requires:
  - phase: 08-47
    provides: Grouped Lists page and diagnostics
  - phase: 08-53
    provides: Scaled fallback and compact command bar evidence
  - phase: 08-54
    provides: Activated candidate window and mouse state sheets
provides:
  - Pinned, settled headless Uno catalog capture and a Toggles LFS tracer
  - Documented exclusion allow-list with exact sidecar bounds and section checks
affects: [08-59, 08-60, 08-49]
tech-stack:
  added: []
  patterns: [InputInjector mouse input, Fluent resource registration, measured bounds]
key-files:
  created:
    - tracking/deviations/08-57-catalog-oracle-alignment.md
  modified:
    - tools/oracles/uno-capture/Scenes/CatalogScene.cs
    - tools/oracles/uno-capture/Scenes/ElementSceneBase.cs
    - apps/catalog/tests/golden_sidecars.rs
    - tests/golden/catalog-toggles-light-ts100-100.json
    - tests/golden/catalog-toggles-light-ts100-100.png
key-decisions:
  - Register the Fluent Button default provider in the oracle. The port already has the correct padding.
  - Keep only the two original ProgressRing exclusions and retain all grouped Lists pixels.
  - Sample Uno's bound repeating animation at the integrated candidate's actual capture time.
requirements-completed: [CTRL-02, CTRL-03, A11Y-02]
duration: 21min
completed: 2026-12-20
actuals:
  tokens: 9312
  tasks: 2
  commits: 2
  plan_head_before: 6af56189c7270cdbc2449acc07001ef917270542
  plan_head_after: 56776811a96e7f6a88f4038bf129d6982964695f
---

# Phase 08 Plan 57: Catalog oracle alignment summary

**The headless oracle now captures real mouse states and settled Fluent controls with a fixed accent palette. The only committed reference change is the Toggles light 100% tracer.**

## Task commits

1. `d5b4c55` added the snapshot hook, accent pin, localized switch defaults, animation settling, icon fallback and tracer.
2. `5677681` added injected input, WinUI layout and style alignment, the exclusion guard and deviation record. The final tracer also isolates the disabled switch's shared brushes.

## Hand-off lines closed

These are oracle fixes. 08-59 still owns regeneration and per-pair measurement. 08-60 owns final reconciliation.

| Hand-off | Oracle result and evidence |
| --- | --- |
| 08-35 R2 and 08-42 R2 | Fluent default registration made Accent 68×33 instead of 62×31. Standard and Accent both use 11,5,11,6. No Rust style change. |
| 08-38 A1 | All seven actual SystemAccentColor resources match the pinned defaults. 08-58 owns candidate colors. |
| 08-39 H3 | Injected clicks give TextFilled pointer focus. Both carets are visible. Their horizontal positions still differ. |
| 08-39 H5, 08-40 Expander, 08-41 R7, 08-42 T2 | Uno constructs its template fallback icons. Current and transitioning finite storyboards settle before capture. Remaining glyph or layout differences need the new comparisons. |
| 08-41 R5, R6 | The closed pane clips at 48 DIPs with content at x=72. Deferring the existing selection produces the 16×3 indicator at (67,339) in light 100%. |
| 08-42 T4 | Switch labels resolve, the On knob is white at (216,329), and disabled brush animations no longer change the other shapes. |
| 08-42 T5 | A mouse click checks CheckUnchecked and leaves it in CheckedPointerOver. |
| 08-53 | The scaled mask matches at 150%. The right-label bar uses its template's measured 50 DIP height at 150%. |

## Verification

- Built the Release capture tool with `dotnet build tools/oracles/uno-capture -c Release --no-dependencies --no-restore -m:1` against existing pinned Uno outputs. Zero warnings and errors. Initial restore used only the capture project.
- Ran the plan's `dotnet run --no-build` Toggles command. Two independent final PNGs had SHA-256 `080376033e09bd4198d30eb6f3d897b8ae00dbc80ff6adc85b3c265123de1518`, verified in the Git LFS pointer. Diagnostics record seven expected colors, 18 settled storyboards and four fallback icons.
- Temporary captures exercised all six input targets. Repeated RangeProgress normal, hover, 150% and high contrast hover images matched byte for byte after stopping the separate Lottie players at their intended progress. Repeated focused TextInput and NavigationView captures also matched.
- `cargo test --locked -p catalog --test goldens_catalog` passed 6 tests and rendered 65 candidates. This suite verifies rendering and provenance, not pixel parity.
- `cargo test --locked -p catalog --test golden_sidecars --test progress_ring_bounds` passed 4 + 1. The table and sections both contain exactly two entries. Lists checks now also require three groups, six items and a recorded header count.
- `cargo test --locked -p uno-styling` passed 111 tests. `cargo test --locked -p uno-theme-fluent --test template_contract` passed 12. Used two jobs, test optimization level 1, incremental off, debug info off and the requested Skia DLL.
- Policy unchanged against `238bbb3`. No other golden changed against `6af5618`. `git diff --check` passed. Standalone default rustfmt reports pre-existing wrapping differences in unchanged portions of golden_sidecars.rs. Kept unrelated formatting intact.

## Deviations from Plan

- The integrated golden driver pumps 30 frames after activation and another 30 after hover. The repeating progress bar has advanced at capture. The pinned CPU seek API read stale values, so the oracle samples the template's bound frames through Uno's own easing at the driver's last frame. The deviation record includes clock sources and evidence. No threshold or bounds changes.
- The disabled switch's color animations changed shared brushes after SkipToFill. Control-local copies of the resolved brushes reproduce WinUI's cloning and restore the expected unchecked stroke and Off track alpha. This required refreshing the same tracer in Task 2.
- The parent owns workspace gates and shared planning state. No shared state, roadmap, lock, dependency or hand-off edits.

## Open issues for 08-59 and 08-60

- **Grouped Lists remains open.** Default ItemsStackPanel, explicit sticky ItemsStackPanel, StackPanel and ItemsWrapGrid all reported three groups, six items and zero ListViewHeaderItems. The pin's managed Skia layout does not call the header factory. Preserve the three real Rust headers and all five unmasked pairs. See 08-47-golden-handoff.md and the 08-57 deviation record for source citations.
- The focused light TextFilled click leaves Uno's caret at x=103 and Rust's at x=35. Investigate candidate insertion-point hit testing. The device, focus and blink phase are aligned.
- The complete image-diff gate was outside this plan. Recompare all pairs after 08-58 and 08-59, including the remaining navigation glyphs and the progress bar's interpolated edge.

## Self-Check: PASSED

Verified both implementation commits are ancestors of HEAD, the six changed files and this summary exist, and the policy is unchanged.
