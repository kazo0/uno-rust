---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 63
status: complete
subsystem: ui
tags: [text-input, caret, accessibility, fluent, skia]
requires:
  - phase: 08-49
    provides: Catalog accessibility coverage and approved image comparisons
provides:
  - Shared effective-foreground caret brush for TextBox and PasswordBox
  - Eight measured blink pairs on live Fluent editors
affects: [08-64, phase-08-verification]
actuals:
  tokens: 5045
  tasks: 2
  commits: 4
  plan_head_before: 14abd6cd54587f9391b890371ea83f426356819b
  plan_head_after: dfcfbe975828fc48399f843635e0bda2f086decc
tech-stack:
  added: []
  patterns: [opaque caret brush reuse, paired dispatcher frames]
key-files:
  created:
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-63-SUMMARY.md
  modified:
    - crates/uno-element/src/text_editing/mod.rs
    - crates/uno-element/src/text_editing/text_box.rs
    - crates/uno-element/src/text_editing/password_box.rs
    - apps/catalog/tests/catalog_a11y.rs
key-decisions:
  - Use the caret Border background as the cached opaque copy of the effective foreground.
  - Measure the stroke at the same transformed field coordinates in both blink phases.
requirements-completed: [CTRL-02, A11Y-02]
coverage:
  - id: D1
    description: TextBox blink contrast and local foreground changes
    requirement: A11Y-02
    verification:
      - kind: automated_ui
        ref: apps/catalog/tests/catalog_a11y.rs#text_box_live_caret_contrast
        status: pass
    human_judgment: false
  - id: D2
    description: Masked PasswordBox blink contrast and local foreground changes
    requirement: CTRL-02
    verification:
      - kind: automated_ui
        ref: apps/catalog/tests/catalog_a11y.rs#password_box_live_caret_contrast
        status: pass
    human_judgment: false
duration: 20min
completed: 2026-12-20
---

# Phase 8 Plan 63 — Live editor caret contrast

Both focused editors now blink at **17.40:1 in Dark and 21:1 in HighContrast**. The same instances return to Light with selection, content and password masking intact. This closes G12 in the scoped Windows headless catalog checks.

## Implementation and task commits

WinUI `14364e6c` delegates to windowless RichEdit in `TextBoxView.h` line 62. Uno `2644c82a6f` uses `TextBoxCore.Input.cs` lines 442 and 845–923 for both editors. The shared Rust helper copies the effective solid foreground RGB at full alpha. It falls back to the framework text foreground for missing or non-solid brushes, then black without theme resources. Both editors call it at template creation, after base foreground propagation and on visible synchronization. The latter catches an in-place color change. The code releases control data borrows before property writes and reuses the Border brush while the color matches.

| Task | RED | GREEN |
| --- | --- | --- |
| TextBox | `f9de7f83` | `d90771c9` |
| PasswordBox and shared override checks | `5301b697` | `dfcfbe97` |

## RED and GREEN evidence

Each exact test ran before its editor changed. Both exited 101 on the intended insufficient-contrast assertion for Dark and HighContrast. The timer changed visibility, focus stayed on the field, and End produced the expected collapsed selection. Each JUnit rerun yielded one target assertion failure and GSD `RED_EVIDENCE_OK`. The two records are under the ignored `.gsd/tdd-evidence/08-63/` directory. The TextBox tracer and existing dispatcher-clock test each passed twice before PasswordBox work began.

Each test opens TextInput in the shell, taps the transformed field center once, routes End once and applies settings on the same host. After six frames it pairs the current image with one 32 frames later using the actual caret Border visibility. The off column matches the blank column beside it. RGBA samples are composited over the active window background before relative luminance comparison. A continuous run of at least half the stroke must reach 3:1. Only masked captures are written under `target/tmp`.

| Theme in order | RED changed pixels, Text / Password | RED peak | GREEN consecutive pixels ≥ 3:1, Text / Password | GREEN peak |
| --- | --- | --- | --- | --- |
| Light | 19 / 20 | 21.00:1 | 19 / 20 | 21.00:1 |
| Dark | 19 / 20 | 1.21:1 | 19 / 20 | 17.40:1 |
| HighContrast | 0 / 0 | 1.00:1 | 19 / 20 | 21.00:1 |
| Light again | 19 / 20 | 21.00:1 | 19 / 20 | 21.00:1 |

Independent PNG reads found only the caret column changed in each pair. TextFilled spans x=424, y=247–265 with selection (10, 0). PasswordFilled spans x=440, y=609–628 with selection (6, 0) and six masks. Dark off pixels were RGBA (33, 33, 33, 201) over black. Both tests also cover gradient fallback, translucent local foreground, unchanged source alpha, in-place RGB changes, brush reuse, clearing to the effective theme and Tab blur across blink phases.

## Scoped verification

All Cargo commands used `--locked` with the private worktree target, two build jobs, incremental compilation disabled, no dev or test debug info, test optimization level 1 and the supplied SkiaSharp 4.159.0 Windows library.

| Check | Result |
| --- | --- |
| `cargo test -p catalog --test catalog_a11y --test goldens_catalog` | 10 and 11 passed, 65 candidates generated |
| `cargo test -p uno-element --test text_input` | 171 passed |
| `cargo test -p uno-styling --test high_contrast` | 9 passed |
| `cargo build -p uno-element -p catalog` | Passed |
| `cargo clippy -p uno-element -p catalog --all-targets -- -D warnings` | Passed |
| `cargo run -p xtask -- image-diff` on each focused TextInput pair | All three passed with 58 / 737280 differing pixels each |

## Residuals and handoff

The focused sheets use a page-only tap without End. In each theme the candidate draws 19 pixels at x=35, y=163–181. The approved reference draws 20 at x=103 and 19 at x=104, starting at y=163. Those three columns account for every pixel over T=4. In HighContrast the visible candidate caret now also contributes its 19 pixels at the start, raising the prior 39 to 58. **08-64 owns the pointer hit and drag path**. Keep the End-based contrast checks and rerun the tap-only comparisons after placement changes.

## Deviations and limits

No change to the plan's product scope, dependencies, references, guard, exclusions or thresholds. The reference tree and policy match `ae843e74` with T=4 and F=0.0001. The assigned T3 worktree holds the task commits and this summary. Shared planning updates, the full merged workspace and CI gates, and a fresh 84/84 image run remain with the parent. These checks cover headless Windows Skia at scale 1. They do not establish native window, GPU or WebAssembly behavior.

## Self-Check: PASSED

All four task commits are ancestors of the verified implementation revision. The scoped diff passes `git diff --check` and contains no new stubs.
