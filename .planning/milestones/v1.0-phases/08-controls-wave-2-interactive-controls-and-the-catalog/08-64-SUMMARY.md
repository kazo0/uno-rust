---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 64
status: complete
subsystem: ui
tags: [text-input, pointer, selection, utf16, fluent]
requires:
  - phase: 08-63
    provides: Effective foreground caret contrast and paired blink measurements
provides:
  - Shared routed pointer placement and captured drag selection for both editor types
  - Four mapped Given_TextBox.skia.cs tests and Fluent owner propagation checks
affects: [phase-08-verification]
actuals:
  tasks: 3
  commits: 6
  plan_head_before: 2cf7579b486704717b3b62f5d0c52c7700d9e499
  plan_head_after: d57007e20918a74222936eafd61769d859c5c45d
tech-stack:
  added: []
  patterns: [transformed display hit testing, per-editor pointer capture, dispatcher focus ordering]
key-files:
  created:
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-64-SUMMARY.md
  modified:
    - crates/uno-element/src/text_editing/mod.rs
    - crates/uno-element/src/text_editing/text_box.rs
    - crates/uno-element/src/text_editing/password_box.rs
    - crates/uno-element/tests/text_input.rs
    - apps/catalog/tests/catalog_focus.rs
    - tracking/deviations/08-04-text-input-uno-source.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.skia.cs.json
key-decisions:
  - Use the inverse live display transform on every sample and scroll the moving endpoint in viewport space.
  - Preserve an accepted pointer range across queued focus events only for a press gaining focus.
requirements-completed: [CTRL-02, CTRL-04]
duration: 26min
completed: 2026-12-20
---

# Phase 8 Plan 64 — Routed editor placement and selection

G13 passes in the scoped Windows headless checks. A real center tap on TextFilled places the insertion point at UTF-16 offset 10. Typing X appends it. A second tap on the same editor can collapse a selection at the start or move inside unequal-width glyphs. Dragging over the first three characters and typing Y yields `Ylo, UnoX`.

## RED and GREEN evidence

| Task | RED | GREEN |
| --- | --- | --- |
| Fluent tap | `0cb99b92` produced `(0, 0)` and `XHello, Uno` | `6f30f40a` passed the one tracer and all 173 existing text_input tests |
| Capture and scroll | `a8b06aa9` failed six drag cases. The first stayed at `(10, 0)` instead of `(1, 9)`. The multiline tap already passed after task 1. | `7712d06d` passed all 181 text_input tests including the four upstream cases and disable/detach cleanup |
| Password and hosted fields | `8968bca4` left a masked surrogate hit at 0 instead of 1 and PasswordFilled at 0 instead of 6. NumberInline selected both digits on focus. SuggestFilled already passed. | `d57007e2` passed both mask modes and all four Fluent pointer tests |

WinUI `14364e6c` delegates editing to windowless RichEdit in TextBoxView.h line 62. Uno `2644c82a6f` TextBoxCore.pointers.cs and TextBoxCore.Input.cs supply the portable behavior. Tests derive points from the transformed field and IME caret rectangles with committed fonts. Owning tests restore selections used to measure stops before routing input. The shell tests use only mouse and keyboard input for editing.

The original anchor and pointer identity survive exit and crossing. The shared path floors both endpoints on the current model and honors cancellation. The ScrollViewer already arranges its content at a negative offset. Visible hits use that transform once, and a drag beyond either horizontal edge extends to the line boundary even after the previous sample scrolled the line. Tests cover nonzero horizontal and vertical offsets, soft wrapping, hard breaks, captured scrolling, reverse replacement, cancellation, unrelated pointers, release, capture loss, disabling and detaching. Four tracker rows changed to ported after their tests passed. The first tracker run required assertions directly in the two out-of-bounds test bodies, so both also check the selected substring after release.

Masked selection uses one mask per UTF-16 unit and floors an interior surrogate hit against the underlying model. Both directions in masked and revealed modes select exactly two units, then replacement leaves three masks. Tests use dummy inputs, boolean password checks and no revealed images. Keyboard and programmatic focus keep their existing behavior. An intermediate attempt to restore selection from GotFocus ran too late for a subsequent drag and affected programmatic focus. The final code queues restoration only after an accepted pointer press that gains focus. The shell verifies insertion and Enter commit to 432, drag replacement and commit to 452, and `Button` to `Cotton` in both AutoSuggestBox and its editor.

## Integration finding and deviation

The first accessibility run passed 9 of 10. With the caret correctly at the end after a tap, the existing End key became a no-op and bubbled to the page ScrollViewer. The unchanged `text_box_live_caret_contrast` check failed its on-screen bounds assertion, including on an isolated rerun. A new owning test reproduced the unhandled key at an unchanged edge. Both editors now consume Home and End even when the selection is unchanged, without raising a spurious change event. This differs from Uno TextViewEditor.cs lines 276–345 and is recorded in the existing 08-04 deviation. The original End-based checks, live foreground refresh and redacted diagnostics remain intact. No NumberBox validation code changed.

Raw RED logs were captured before each fix. After the task runs, a local adapter converted the complete libtest case statuses and assertion bodies to JUnit. GSD returned `RED_EVIDENCE_OK` for the TextFilled, hold-drag, masked surrogate and NumberInline failures. This format check was retrospective. Records and raw logs are in the ignored worktree evidence directory.

## Scoped verification

All Cargo runs used `--locked`, the private exec-08-64 target, three jobs, incremental compilation off, dev and test debug info off, test optimization level 1 and the supplied Windows SkiaSharp library.

| Check | Result |
| --- | --- |
| Build uno-element and catalog | Passed |
| Clippy for both packages, all targets with warnings denied | Passed |
| uno-element text_input and dropdowns | 183 and 74 passed |
| catalog_focus, catalog_a11y and goldens_catalog | 6, 10 and 11 passed. Rendered 65 catalog candidates |
| port-status through phase9 | Passed with merged-s6a-tests.log plus the final scoped logs |
| Focused TextInput comparisons | Light, Dark and HighContrast each passed with 39 / 737280 pixels over T=4 |

A separate rerun of both live caret tests measured 19 consecutive TextBox pixels and 20 PasswordBox pixels above 3:1. Both reached 17.40:1 in Dark and 21:1 in Light and HighContrast.

Each focused sheet previously had 58 pixels over threshold. The 19 differences at x=35 are gone. All remaining differences lie at x=103 (20 pixels) and x=104 (19 pixels), y=163–182. At y=172 the candidate has an opaque foreground stroke at x=103 and background at x=104. The reference has partial coverage in both columns. This residual is below F=0.0001. The reference tree, sidecar guard and policy match `ae843e74`. No exclusion, mask, threshold, dependency or project structure changed.

The parent owns shared planning updates, merged workspace and CI checks, and the fresh 84-image gate. These scoped headless checks do not validate a physical IME, native window, GPU or WebAssembly.

## Self-Check: PASSED

The six task commits are ancestors of the summary commit. The scoped diff passes `git diff --check`, includes only the planned files and adds no stubs.
