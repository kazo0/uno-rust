---
phase: "20"
slug: "linux-window-drawing-and-input"
status: draft
nyquist_compliant: true
wave_0_complete: false
created: "2027-01-01"
---

# Phase 20 — Validation Strategy

> The source is 20-RESEARCH.md, "Validation Architecture". It was written before phase 16 was planned; where the two differ, the plans of phase 16 count.

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `cargo test`, Rust 1.100.1; live tests in a window with `harness = false`; lanes in shell |
| **Config file** | none; set `UNO_SKIA_LIB` or run `tools/fetch-skia.ps1` |
| **Quick run command** | `cargo test -p uno-element --test input_rows`; `cargo test -p uno-host-winit`; `cargo test -p uno-host-linux` |
| **Full suite command** | `cargo test --workspace --no-fail-fast` |
| **On this PC** | pure functions, the core without a window, and `cargo clippy --workspace --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`. It cannot link or run Linux code, and no tool is installed here or in WSL for that |
| **In CI** | `linux-window.yml`, started by a push to `phase-20/**`; `ci.yml` by hand with `gh workflow run ci.yml --ref "$(git branch --show-current)"` |
| **Live tests** | need `UNO_LINUX_WINDOW` (x11, sway, mutter); without it they say "skipped" and end green, and a lane that reads "skipped" is red. Their lines are "scenario LANE NAME ... ok", and each display is checked by its own lane |
| **Pictures of a window** | the time counts in frames (`HostConfig::capture_clock()`, 20-04), 90 frames with a window and without one (20-03), so pages that always move can be compared |

**Displays of CI:** Xvfb with openbox, sway and mutter, each without a screen, on `ubuntu-26.04` (D-14). x11 and sway block, mutter reports (D-11).

## Sampling Rate

- **After every task commit:** the quick command of the crate and clippy for both targets
- **After every plan with Rust code:** the full suite, all clippy runs, `port-status` with the test log, `stub-gate`, `core-purity`, `skia-gate`, `image-diff --all`, `size`, and the comparison of the guarded files with the base of the plan
- **From 20-03 on:** the workflow with the real windows, for the last commit of each plan
- **Before `/gsd:verify-work`:** all of it on one commit (20-10)

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 20-01-01 | 01 | 1 | APP-09 | T-20-02 | A link can be told from text | element | `cargo test -p uno-element --test input_rows` (`element_cursor_*`, 3 or more) | yes, cases new | pending |
| 20-01-02 | 01 | 1 | APP-09 | T-20-01 | No borrow is held while the host is called | element, ported | the same (`when_hyperlink_hovered_*`, 2) | yes, cases new | pending |
| 20-01-03 | 01 | 1 | APP-09 | T-20-SC | No control writes the property of the app | element, workspace, wasm build | the grep over uno-element; the full suite and the gates; `build.ps1 -Mode Adapter` | yes | pending |
| 20-02-01 | 02 | 1 | APP-09 | T-20-10, T-20-11, T-20-13 | No right to write, no secret, pinned actions | lane | `bash -n`; the grep over the workflow; jobs `probe (x11)` and `probe (sway)` | no, Task 1 makes them | pending |
| 20-02-02 | 02 | 1 | APP-09 | T-20-12 | The remote desktop interface runs in a private bus only | lane | log of `probe (mutter)` with touch | no, Task 2 makes it | pending |
| 20-02-03 | 02 | 1 | APP-09 | T-20-SC | Nothing outside of the workflow and tools/linux changes | lane | 20 of 20 starts; six answers in tools/linux/README.md | no, Task 3 makes them | pending |
| 20-04-01 | 04 | 1 | APP-09 | T-20-30 | A number that is not finite gives no event | unit, loop | `cargo test -p uno-host-winit` (`pointer_map::`, 6 or more) | no, Task 1 makes them | pending |
| 20-04-02 | 04 | 1 | APP-09 | T-20-31, T-20-33 | 32 fingers at most, each one is cancelled | unit | the same (`pointer_map::` 12, `cursor::` 2) | no, Task 2 makes them | pending |
| 20-04-03 | 04 | 1 | APP-09 | T-20-32, T-20-SC | The line of a run has no text and no key | unit, workspace | the same (`layout_key`, 5; `capture_clock`, 5); the full suite and the gates | no, Task 3 makes them | pending |
| 20-03-01 | 03 | 2 | APP-09 | T-20-20, T-20-21, T-20-22, T-20-24 | A wrong scale variable and a wrong size are refused | unit, real window | `cargo test -p uno-host-linux`; job `window`: size and system at 1, 1.25, 1.5; RangeProgress and TextInput equal to the headless picture; the grep over the workflow | no, Task 1 makes them | pending |
| 20-03-02 | 03 | 2 | APP-09 | T-20-23 | A failure of GL ends in software, not in a crash | real window | job `window`: "surface: GL" on both systems, and "software" without drivers | no, Task 2 makes them | pending |
| 20-03-03 | 03 | 2 | APP-09 | T-20-SC | One new name in Cargo.lock, the new crate | workspace, CI | the full suite and the gates; run of ci.yml with both sizes | yes | pending |
| 20-05-01 | 05 | 3 | APP-09 | T-20-41 | Input is sent with fixed arguments | real window | job `window`: `click`, `cursor`, `wheel`, `capture`, `leave`, each in x11 and in sway; the grep over the workflow | no, Task 1 makes them | pending |
| 20-05-02 | 05 | 3 | APP-09 | T-20-40, T-20-42, T-20-SC | No typed text in a log; no key stays down | real window, workspace | `type`, `shortcut`, `shortcut_fr`, `dead_key`, `repeat`, `numpad`, `focus`; the full suite and the gates | no, Task 2 makes them | pending |
| 20-06-01 | 06 | 4 | APP-09 | T-20-51 | The window is not locked while winit is called | unit, real window | `cargo test -p uno-host-linux` (`sight::`, 8); `hidden`, `shown`, `timer`, `close_hidden` in both lanes, `covered` in x11; the files of the deviation | no, Task 1 makes them | pending |
| 20-06-02 | 06 | 4 | APP-09 | T-20-50, T-20-52, T-20-53, T-20-SC | No frozen window, and no hang without a compositor | real window, workspace | `failed_frame`, `scale`, `size`, `limits`, `gone` in both lanes; five runs; the full suite and the gates | no, Task 2 makes them | pending |
| 20-07-01 | 07 | 5 | APP-09 | T-20-60, T-20-63 | A lane in which nothing ran is red | picture, real window | job `linux-window`: 26 pages for each system, strict policy; screen equal to capture; input on each page | no, Task 1 makes them | pending |
| 20-07-02 | 07 | 5 | APP-09 | T-20-63 | A fall back to software is red in the GL part | real window, measured | the same job: 26 lines "page LANE gl NAME: surface: GL" for each lane, and the table | no, Task 2 makes them | pending |
| 20-07-03 | 07 | 5 | APP-09 | T-20-61, T-20-62, T-20-SC | No picture is committed | CI | the whole run of ci.yml; 26 pictures in the download; no job is gone | no, Task 3 makes it | pending |
| 20-08-01 | 08 | 5 | APP-09 | T-20-70, T-20-72 | mutter.sh refuses to run outside of CI | real window, reports | job `mutter`: `title_bar`, `click`, `cursor`, `wheel`, `type`, `hidden`, `close_hidden` | no, Task 1 makes them | pending |
| 20-08-02 | 08 | 5 | APP-09 | T-20-71, T-20-SC | No finger stays down after hiding | real window, reports | `tap`, `swipe`, `two_fingers`, `cancel`, `title_bar_touch`; the files of both deviations; the full suite and the gates | no, Task 2 makes them | pending |
| 20-09-01 | 09 | 6 | APP-09 | T-20-80, T-20-81, T-20-82, T-20-83 | The program to download is built and started by CI, with its sum | CI | `cargo test -p uno-host-common package_root`; download: 26 pictures with sums, a page, a program that starts while the package and the library of the checkout are out of reach | no, Task 1 makes them | pending |
| 20-09-02 | 09 | 6 | APP-09 | T-20-SC | Numbers only, nothing is decided | CI, measured | table of ten runs, with a time limit of its own; both sizes; guarded files unchanged; the full suite and the gates | no, Task 2 makes them | pending |
| 20-10-01 | 10 | 7 | APP-09 | T-20-90, T-20-SC | No folder or name of a person in the paper | everything on one commit with phase 18, CI | the full suite and the gates; run of ci.yml; the row in OWNER-RETURN.md | no, Task 1 makes the paper | pending |
| 20-10-02 | 10 | 7 | APP-09 | T-20-91 | Only the owner's own answer is recorded | person | none: `checkpoint:human-verify`, gate `blocking-human` | no, Task 1 makes the paper | pending |
| 20-10-03 | 10 | 7 | APP-09 | T-20-92 | What is committed is what the owner has seen | picture, CI | 26 sums against the paper; job `linux-window` with tests/golden-linux | no, Task 3 makes them after the yes | pending |

## Success criteria → proof

| Criterion | On this PC | CI | Person |
|---|---|---|---|
| 1 pages, mouse, touch, keyboard, hand over links | 20-01, 20-04 | 20-05 (input), 20-07 (all pages), 20-08 (touch) | 20-10, points 1 and 4 |
| 2 sharp at 125 % and 150 % | - | 20-06 (`scale`), 20-07 (picture equal to the one without a window; on sway the screen equal to the capture) | 20-10, point 2 |
| 3 GPU, and software without one | - | 20-03, 20-07; only Mesa's software renderer | 20-10, point 5, with a real card |
| 4 approved pictures, size measured | - | 20-03 and 20-09 (size), 20-07 (pictures made), 20-10 Task 3 (compared) | 20-10, A1 and A2 |
| 5 real GNOME and KDE, hide, show, close | - | 20-06, 20-08 | 20-10, point 3 |

## Decisions → plans

| Decision | Plan | Decision | Plan |
|---|---|---|---|
| D-01 packages | 20-03 | D-09 GL measured | 20-07, 20-09, 20-10 |
| D-02 GNOME and KDE | 20-08, 20-10 | D-10 size, feature of hello | 20-03, 20-09, 20-10 |
| D-03 own pictures | 20-07, 20-09, 20-10 | D-11 what blocks | 20-02, 20-07, 20-08, 20-10 |
| D-04 title bar without text | 20-08, 20-10 | D-12 26 pictures | 20-07; the same time for both sides: 20-04, 20-03 |
| D-05 measure first | 20-03, 20-09, 20-10 | D-13 X11 session of Plasma | 20-10 |
| D-06 hidden window | 20-06 | D-14 runner | 20-02, 20-03, 20-07 |
| D-07 finger on the title bar | 20-08 | D-15 CO-109 | 20-01 |
| D-08 cursor of a control | 20-01 | D-16 tests in CI, push of a branch | 20-03 and all after it |
| D-90 to D-95 | each plan | CO-136 | 20-07, 20-09 |

## Wave 0 Requirements

Each is made by the task that needs it, before the code:

- [ ] Displays that start in CI, with the numbers of 20 runs (20-02)
- [ ] The line with system, size and scale, and `RunReport` with the three values (20-04)
- [ ] live.sh and the job `window` (20-03)
- [ ] input_linux.rs (20-05) and window_linux.rs (20-06), with one frame that fails on order

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| The 26 Linux pictures are right | APP-09 | Only the owner approves a reference (D-03, D-90) | 20-10, A1 |
| Trackpad: way and direction | APP-09 | No display of CI sends one | 20-10, point 1 |
| The system shows the shape of the cursor | APP-09 | No program can read it from outside | 20-10, point 1 |
| GL on a real card | APP-09 | The machines of CI have none | 20-10, point 5 |
| Real GNOME and KDE, X11 session of Plasma | APP-09 | The displays of CI have no shell | 20-10, points 1 to 5 |

**Approval:** pending
