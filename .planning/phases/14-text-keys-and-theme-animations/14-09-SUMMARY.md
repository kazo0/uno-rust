---
phase: 14-text-keys-and-theme-animations
plan: 09
subsystem: verification
tags: [owner-check, input-method, tooltip, catalog]

requires:
  - phase: 14-01
    provides: "The input method gets the caret after each edit"
  - phase: 14-08
    provides: "The Fluent controls move as in WinUI"
provides:
  - "14-OWNER-CHECKS.md: five points with steps, expected results and an open table"
affects: [14-verification, 10-verification]

actuals:
  tokens: 2150
  tasks: 1
  commits: 4
  plan_head_before: 9ec3c6fd7dfe1c4cd42b024d31fc3fdb3cfecaa8
  plan_head_after: e735203975fbfd56670b3ca453a92cbc93ae9e57

tech-stack:
  added: []
  patterns: []

key-files:
  created:
    - .planning/phases/14-text-keys-and-theme-animations/14-OWNER-CHECKS.md
  modified: []

key-decisions:
  - "The small server uses port 8124, always on 127.0.0.1"
  - "Two movements are not in the list, because the catalog cannot show them: a dragged tab and the bars that slide when RangeProgress opens"

requirements: [TREE-15, CTRL-02, TREE-06, ANIM-03, XAML-03]
requirements-completed: []

completed: 2027-01-01
status: checkpoint
---

# Phase 14 Plan 09: The Owner's Check Summary

**The list for the owner is written and each of its commands was tried on Windows. Task 2, the check itself, is open: every result says `TO FILL`.**

## Commits

| Commit | What |
| --- | --- |
| e1b29aa2 | docs: the list for the owner's check |
| 7b4eb72d | docs: the list cancels a word with Escape on Windows too |
| e7352039 | docs: the words in the list are examples |

## Commands of the list

All ran in PowerShell 7 in a fresh worktree at `9ec3c6fd`. `49dc3797` is the last commit that changes `crates`, `apps`, `tools` or `Cargo.toml`.

| Command | Result |
| --- | --- |
| `git lfs pull` | exit 0 |
| `git diff --stat 49dc3797 HEAD` with the paths of the list | exit 0, prints nothing |
| `tools/fetch-skia.ps1` | exit 0; the worktree had no `.cache` before, and the catalog finds the library without `UNO_SKIA_LIB` |
| `cargo build -p catalog --release`, in place of `cargo run` | exit 0, 2.5 minutes with other builds on the PC |
| `tools/wasm/build.ps1 -Mode Release -TimeoutSec 3600` | exit 0, `PACKAGE_OK`, 7 minutes with other builds on the PC |
| `python -m http.server 8124 --bind 127.0.0.1 --directory target/wasm/release` | status 200 for the page, `application/wasm` for the module; stopped, and the port is free |

The window of the catalog was not opened, so `cargo run` itself and the real window are untried. Its pages were drawn with `--headless`.

## What was seen

Headless Chrome opened the page from the small server: it starts, draws the catalog, and the console has no error. With mouse input sent to that Chrome and each picture kept:

| Step | Seen |
| --- | --- |
| Tooltip of the menu button | "Close Navigation" fades in over about 170 ms after 0.85 s, and fades out |
| Dropdowns, "Selected" | The list opens downward, "Medium" turns paler, Escape closes at once |
| Dropdowns, "Nothing selected" in a low window | The list opens upward |
| Toggles, knob dragged half way; middle switch clicked | The knob slides |
| RangeProgress | The second line moves, the others stand still |
| TabView, tab dragged | Nothing happens |

The steps of points 1, 2 and 4 that change text were run in the order of the list in the headless host, with its synthetic input method and its own clipboard. The texts that the list expects came out. The test for that stood in `apps/catalog/tests` for a while, with one more line in
`apps/catalog/Cargo.toml` for the first runs. Both are taken back and in no commit.

**Not tried:** a real input method, the steps in Windows Settings, and the small window with the spellings. They are written from general knowledge of Windows. Point 3 and point 5 were not seen in a window on Windows.

## Deviations from Plan

1. **Port 8124 in place of 8123,** which is taken on this PC.
2. **The dragged tab is not in the list.** The page TabView does not set `CanDragTabs`, and the default in the port is false. The plan and 14-08 took it for possible. The known fault of a dropped tab is out with it.
3. **The bars that slide when RangeProgress opens are not in the list.** The animation takes 200 ms and begins with the time of the first frame, but that frame needs 88 to 189 ms in the Windows host (release, without a window, four visits) and more in Chrome. At most 9 of 280 units of the way are left in the second picture; often nothing. The list asks for the lines at rest and the moving second line instead. That step checks nothing that this phase built.
4. **A click on a switch was added,** as a second movement in place of the two.
5. **The ComboBox "near the bottom" needs a lower window,** because all boxes of the page are in the upper half. The list says so.
6. **The tooltip says "Close Navigation"** with a capital N, not as in the plan.
7. **Point 1 cancels a word with Escape too,** and types the next one after it. The plan had this for the browser only, and success criterion 5 needs
   it; the orchestrator asked for it. Point 2 repeats the steps of point 1, so it has no Escape step of its own any more.

## For the orchestrator

- **Not checked:** whether WinUI lets a tab be reordered with `CanReorderTabs` alone, which is on by default. The port asks for `CanDragTabs`.
- **Follow-up, not repaired:** an animation that begins in an expensive frame loses the time of that frame (deviation 3). Whether WinUI does the same was not checked.
- **T-14-30 is still open.** 14-SECURITY.md says that this plan could ask the owner whether an access key may click a Button behind an open dialog. The plan does not have the question, so the list does not have it either.
- While a list of a ComboBox opens, the black focus frame around the chosen entry is there in full at once, and the list grows behind it. The owner may notice it. It was not examined.

## Known Stubs

None. The open fields `TO FILL` are for the owner (Task 2).

## Self-Check: PASSED

Both files are there, the commits are in the branch, and the verify command of Task 1 exits 0.
