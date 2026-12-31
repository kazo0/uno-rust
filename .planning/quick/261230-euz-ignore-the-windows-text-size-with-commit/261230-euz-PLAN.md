---
phase: quick-261230-euz
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - crates/uno-host-win32/src/host.rs
  - crates/uno-host-win32/src/element_host.rs
  - crates/uno-host-win32/README.md
autonomous: true
requirements: [A11Y-02]

must_haves:
  truths:
    - "With --committed-fonts the text scale is 1.0 after ElementHost::new, whatever text size Windows has"
    - "A later WM_SETTINGCHANGE does not bring the Windows text size back"
    - "--text-scale of the catalog works together with --committed-fonts, also after a WM_SETTINGCHANGE"
    - "Without --committed-fonts the host follows the Windows text size as before, also live"
---

# Quick task 261230-euz: Ignore the Windows text size with committed fonts

**Why:** Captures with `--committed-fonts` are compared with goldens, so they must look the same on every PC. The Win32 host
still applied the Windows text size: a PC with 114 % failed the comparison with 2,473 wrong pixels in one line of text. The
owner decided on 2026-12-30 that `--committed-fonts` ignores the Windows text size.

**Task 1:** In `host.rs`, split the step that applies the settings from the step that reads them, so a test can give the
percentage. Add a test that fails: the scale is 1.0 after `ElementHost::new` with committed fonts, stays so after a settings
change, and a scale that the app sets itself stays too.

**Task 2:** Add a flag for the UI thread. `ElementHost::new` sets it from `committed_fonts` and takes the scale back to 1.0.
While it is set, a settings change keeps the current scale. Say so in the doc comments and in the README of the crate.

**Not in this task:** theme, high contrast and accent colour. The summary reports whether they reach a capture.

**Check:** the tests of `uno-host-win32` and `hello`, `surface_loss_win32` of `catalog`, clippy for the three crates, and the
plan gate.
