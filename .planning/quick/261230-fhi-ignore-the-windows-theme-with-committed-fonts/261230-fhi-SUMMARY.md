---
phase: quick-261230-fhi
plan: 01
subsystem: uno-host-win32
tags: [win32, theme, high-contrast, accent-colour, captures, A11Y-02]
key-files:
  modified:
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/src/element_host.rs
    - crates/uno-host-win32/README.md
    - .planning/quick/261230-euz-ignore-the-windows-text-size-with-commit/261230-euz-SUMMARY.md
status: complete
completed: 2026-12-30
---

# Quick task 261230-fhi: Ignore the Windows theme, accent colour and contrast with committed fonts

With `--committed-fonts` the Win32 host no longer applies any Windows setting for theme, high contrast, accent colour or text
size. `ElementHost::new` installs `FixedSystemSettings::light()` and 100 % text, as the headless host does, and the flag of
261230-euz now covers all of them: while it is set, `apply_settings` returns early. So `--theme` and `--text-scale` also stay
after a `WM_SETTINGCHANGE`. Runs without the flag follow Windows as before, also live. When a host with system fonts follows one
with committed fonts on the same thread, the Windows values come back with the next settings change, not before.

**Test:** `committed_fonts_ignore_the_windows_settings` in `host.rs` replaces the test of 261230-euz. It gives a dark,
high-contrast Windows with a pink accent and 114 % text itself and does not use the registry. Before the fix it failed with "a new
host with committed fonts", left `(Dark, true, pink, ...)`, right `(Light, false, default accent, ...)`. It also covers a later
settings change, values that the app set, and a host with system fonts after the committed one.

**Catalog captures with `--committed-fonts`** on a PC in dark mode, pixels that differ of 737,280:

| Compared | Before | After |
|---|---|---|
| no `--theme` against `--theme light` | 737,171, FAIL | 0, byte-identical |
| `--theme light` with a `WM_SETTINGCHANGE` during the run, against the same without | 737,172, FAIL | 0 |
| `--theme dark` with a `WM_SETTINGCHANGE` during the run, against the same without | not measured | 0 |
| no `--theme` with a `WM_SETTINGCHANGE` during the run, against `--theme light` | not measured | 0 |

A script sent the message only to the window of the capture; no Windows setting changed. Without `--committed-fonts` the capture
before and after the change is byte-identical, and it is dark, as Windows is.

| Check | Result |
|---|---|
| `cargo test -p uno-host-win32 --no-fail-fast` | 96 passed, 0 failed |
| `cargo test -p hello` | 5 passed, 0 failed |
| `cargo test -p catalog --no-fail-fast` | 95 passed, 0 failed, and all 8 cases of `surface_loss_win32` ok |
| clippy for the three crates, `-D warnings` | no warnings |
| plan gate | 0 findings |
| `hello --committed-fonts` against `combined-basic-100.png` | 1 of 70,236 pixels differs, PASS |

**Not measured:** a real window on a PC with high contrast on. The test covers it with given values.

**Other Windows values that a run with committed fonts still reads** (reported only, nothing changed):

- **Display scale:** it sets the size of the picture. `DisplayInformation` also gives the app the size of the screen and the DPI.
- **Mouse hover time** (`SPI_GETMOUSEHOVERTIME`): the delay before a tooltip opens. It matters only when the pointer is over the
  window during a capture.
- **Pointer and keyboard:** a real pointer over the window gives hover states, and the keyboard layout and Caps Lock change what
  is typed.
- **Not read from Windows:** animations on or off and hiding of scroll bars (fixed defaults that no host changes), the blink of
  the caret (fixed at 530 ms) and `UISettings.AnimationsEnabled` (always true). The colours and the text scale of `UISettings`
  come from the same settings as the drawing, so they are fixed too.
- **Not checked:** whether Skia's own text code uses the gamma or contrast of the ClearType settings. The kind of smoothing is
  fixed in `skia_font.rs`.

Commits: `b26b83b3` (plan), `9d00eb91` (fix and test).

## Self-Check: PASSED

- The new test failed before the fix and passes after it.
- All checks in the table ran on the committed code.
- The usage text of `hello` and `catalog` names the flag without saying what it does, so it did not change.
- No golden, policy, threshold or size budget changed.
