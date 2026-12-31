---
phase: quick-261230-fhi
plan: 01
type: execute
wave: 1
depends_on: [261230-euz]
files_modified:
  - crates/uno-host-win32/src/host.rs
  - crates/uno-host-win32/src/element_host.rs
  - crates/uno-host-win32/README.md
  - .planning/quick/261230-euz-ignore-the-windows-text-size-with-commit/261230-euz-SUMMARY.md
autonomous: true
requirements: [A11Y-02]

must_haves:
  truths:
    - "With --committed-fonts the host starts with the light theme, the default accent colour, no high contrast and text scale 1.0, whatever Windows has"
    - "A later WM_SETTINGCHANGE changes none of them, also not a value that the app set itself (--theme, --text-scale)"
    - "Without --committed-fonts the host follows Windows as before, also live, also after a host with committed fonts on the same thread"
---

# Quick task 261230-fhi: Ignore the Windows theme, accent colour and contrast with committed fonts

**Why:** Captures with `--committed-fonts` are compared with goldens, so they must look the same on every PC. 261230-euz made
them ignore the Windows text size. On a PC in dark mode a catalog capture without `--theme` still differs from `--theme light`
in 737,171 of 737,280 pixels. The owner decided on 2026-12-30 that these runs also ignore the Windows theme, accent colour and
high contrast.

**Task 1:** Replace the test `committed_fonts_ignore_the_windows_text_size` by one that gives a dark, high-contrast Windows with
its own accent colour and text size. It checks a new host, a later settings change, values that the app set, and a host with
system fonts after it. See it fail.

**Task 2:** Let the flag of 261230-euz cover all settings: `ElementHost::new` with committed fonts installs
`FixedSystemSettings::light()` and scale 1.0 through the shared path, and then `apply_settings` returns early. Say so in the
doc comments and the README of the crate.

**Task 3:** Compare catalog captures before and after on this PC, which is in dark mode. Add the check on a second PC to the
summary of 261230-euz.

**Not in this task:** other Windows values that reach drawing. The summary lists them.

**Check:** the tests of `uno-host-win32`, `hello` and `catalog`, clippy for the three crates, and the plan gate.
