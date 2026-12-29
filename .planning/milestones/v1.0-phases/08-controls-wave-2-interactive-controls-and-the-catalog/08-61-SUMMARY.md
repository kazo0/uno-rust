---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 61
subsystem: win32
tags: [catalog, fonts, fluent, rendering, contrast, win32]
requires:
  - phase: 08-31
    provides: "Uno.Fonts.Fluent assets and synchronous package font provider"
provides:
  - "Win32 catalog package fonts and bounded live capture"
  - "Opaque per-frame root background for raster and GL"
  - "Windows CI coverage for live symbols, opacity and selected-label contrast"
affects: [08-58, 08-49]
actuals:
  tokens: 7008
  tasks: 2
  commits: 3
plan_head_before: 425c52adc00494b1d864c8b1683fc1c3b233e2ec
plan_head_after: fb013e6535a5cac5138a0b4b650f583431132a6c
tech-stack:
  added: []
  patterns: ["Pass the UI thread's root background together with the snapshot", "Use headless layout to inspect live Win32 PNGs"]
key-files:
  created:
    - apps/catalog/tests/catalog_live_win32.rs
    - tracking/deviations/08-61-win32-root-background.md
  modified:
    - apps/catalog/src/main.rs
    - apps/catalog/Cargo.toml
    - Cargo.lock
    - crates/uno-host-headless/src/headless_host.rs
    - crates/uno-host-headless/src/lib.rs
    - crates/uno-host-win32/src/element_host.rs
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/src/render_thread.rs
    - crates/uno-host-win32/src/surfaces.rs
    - crates/uno-host-win32/tests/element_host.rs
    - crates/uno-host-win32/tests/render_thread.rs
    - .github/workflows/ci.yml
key-decisions:
  - "The in-repo catalog uses the same package directory as the headless host."
  - "Only window surfaces clear to a theme-dependent opaque background. Headless captures retain alpha."
requirements-completed: [CTRL-03, A11Y-02]
coverage:
  - id: D1
    description: "Win32 loads the packaged symbol font for shell and sample navigation icons"
    requirement: CTRL-03
    verification:
      - {kind: automated_ui, ref: "apps/catalog/tests/catalog_live_win32.rs#live_win32_shell_pane_draws_symbol_glyphs", status: pass}
    human_judgment: false
  - id: D2
    description: "The selected NavigationView label meets 4.5:1 contrast on an opaque dark frame"
    requirement: A11Y-02
    verification:
      - {kind: automated_ui, ref: "apps/catalog/tests/catalog_live_win32.rs#live_win32_dark_selected_navigation_item_is_readable", status: pass}
      - {kind: integration, ref: "crates/uno-host-win32/tests/render_thread.rs#replay_clears_to_the_job_background", status: pass}
    human_judgment: false
duration: 10min
completed: 2026-12-20
status: complete
---

# Phase 08 Plan 61: Win32 catalog fonts and root background

The Win32 catalog draws Fluent symbols and the selected Dark navigation label now measures 19.17:1 contrast. The raster capture is fully opaque.

![NavigationView in Dark on Win32 at 150% DPI](08-61-win32-dark.png)

## Accomplishments

- `72eb4dc` shares the existing package root, reports a missing symbol font once at host creation, and adds `--capture PATH` and `--max-frames N` for the live window.
- `704d393` resolves the theme on the UI thread and clears both window surfaces before replay. Headless rendering keeps its transparent clear.
- `fb013e6` adds the bounded real-process smoke test, checks for hollow boxes and missing ink, and runs it in the catalog CI step. The two decoder dependencies already belong to this workspace.

## Verification

| Measurement | Original Win32 behavior | Fixed Win32 behavior |
|---|---|---|
| Selected background RGBA | 255, 255, 255, 15 | 15, 15, 15, 255 |
| Selected text contrast | 1.00:1 | 19.17:1 |
| Settings gear | No ink | Visible glyph |
| Empty render job | Transparent | Opaque black |

- `cargo build -p catalog` passed. A 30-frame Dark run produced the 1536 × 1080 capture above. Light and HighContrast three-frame captures gave opaque white and opaque black at the window origin, respectively.
- `cargo test -p uno-host-win32 -p uno-host-headless` passed all 87 tests. `cargo test -p catalog --test catalog_live_win32` passed all three tests and passed again after the 08-46 integration and Clippy cleanup.
- Strict all-target Clippy with dependencies passed for the three affected packages after 08-46 addressed two type complexity warnings. The standalone Cargo manifest warning about unused workspace dependency `uno-xamlc` remains. `cargo xtask stub-gate` passed.
- The CLI rejected missing capture or frame-count values, zero, negative counts and mixing the new flags with headless mode. The repository contains one copy of the font. This plan changed no theme implementation or golden files.
- The orchestrator owns the combined `goldens_catalog` and `catalog_a11y` run. Those suites were not repeated in this focused verification.

## Deviations from Plan

- The orchestrator scheduled the Win32 work before 08-58 and committed the production changes first for a physical Windows demo. The measured commit range covers the two fixes and the CI test through `fb013e6`, before unrelated integration commits.
- [Rule 3 - Blocking] The outer shell has only two icons because its family items are text-only. The smoke test explicitly requires the shell hamburger and gear and checks all visible sample NavigationView icons as well. It retains the three-glyph minimum and all pixel thresholds.
- The shared host clears to the themed background because this port lacks a separate root visual. See [the deviation record](../../../tracking/deviations/08-61-win32-root-background.md).

## TDD Gate Compliance

The empty-snapshot test failed with alpha zero before implementation. The live tests ran against a saved executable built with the new CLI flags before the production fixes. Both failed on the intended behavior. The gear had no ink and the selected label was white on translucent white. The synthetic box detector passed. The live tests were authored after the production build, and there was no separate failing-test commit.

## Remaining verification

This machine exposed OpenGL 1.1. The GL path compiled, but `--gl` fell back to software because the renderer needs OpenGL 2.0. GPU presentation remains unverified.

## Self-Check: PASSED

The live test, deviation record, capture and summary exist. Git confirmed all three listed commits as ancestors of the current branch.
