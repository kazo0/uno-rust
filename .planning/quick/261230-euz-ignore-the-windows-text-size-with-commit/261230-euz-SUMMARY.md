---
phase: quick-261230-euz
plan: 01
subsystem: uno-host-win32
tags: [win32, text-scale, captures, A11Y-02]
key-files:
  modified:
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/src/element_host.rs
    - crates/uno-host-win32/README.md
status: complete
completed: 2026-12-30
---

# Quick task 261230-euz: Ignore the Windows text size with committed fonts

With `--committed-fonts` the Win32 host no longer uses the Windows text size, so a PC with another text size gives the same
text in a capture. `ElementHost::new` sets the scale to 1.0 and a flag for the UI thread. While the flag is set, a
`WM_SETTINGCHANGE` keeps the current scale. It does not force 1.0, because the catalog sets `--text-scale` after the host is
made. Runs without `--committed-fonts` follow Windows as before, also live.

**Test:** `committed_fonts_ignore_the_windows_text_size` in `host.rs` gives the percentage itself and does not use the registry.
Before the fix it failed with "a new host with committed fonts", left 1.14, right 1.0. It also covers a later settings change,
an explicit scale that stays, and a host with system fonts that follows Windows.

| Check | Result |
|---|---|
| `cargo test -p uno-host-win32 --no-fail-fast` | 96 passed, 0 failed |
| `cargo test -p hello` | 5 passed, 0 failed |
| `cargo test -p catalog --test surface_loss_win32` | all 8 cases ok, exit code 0 |
| clippy for the three crates, `-D warnings` | no warnings |
| plan gate | 0 findings |
| `hello --committed-fonts` against `combined-basic-100.png` | 1 of 70,236 pixels differs, PASS |

**Not measured:** a real window on a PC with another Windows text size. The PC of this task has the default size, and the task
did not change a Windows setting.

**Other Windows settings in a `--committed-fonts` capture** (reported only, nothing changed). The PC had the dark theme:

- **Theme:** the catalog follows Windows when neither `--theme` nor `--text-scale` is given: 737,171 of 737,280 pixels differ
  from `--theme light`.
- **Accent colour:** the same capture differs from `--theme dark` in 2,624 pixels. In the
  code only the accent colours differ between the two, because `--theme` uses fixed ones; the pixels were not looked at.
- **High contrast and its colours:** they come in the same way, from the code; not measured.
- **`--theme` protects only until the next `WM_SETTINGCHANGE`:** then the host installs the settings of Windows again. Read in
  the code, not measured.
- **`hello`** is not affected by the dark theme: its scene sets its own colours, and the capture passed. High contrast was not
  measured.
- **Display scale:** it still sets the size of the picture, as `12-OWNER-CHECKS.md` says.

Commits: `0037820e` (plan), `8eae4294` (fix and test).

## Checked on a second PC (2026-12-30)

Windows text size 113 %, display scale 150 %, `hello --gl --committed-fonts` against `combined-basic-150.png`:

- Without the change 2,547 of 157,932 pixels differ (1.6127 %), FAIL.
- With the change 28 pixels differ (0.0177 %), PASS. The capture is byte-identical to one at 100 % text size.

## Self-Check: PASSED

- The new test failed before the fix and passes after it.
- All checks in the table ran on the committed code.
- The usage text of `hello` and `catalog` names the flag without saying what it does, so it did not change.
- No golden, policy, threshold or size budget changed.
