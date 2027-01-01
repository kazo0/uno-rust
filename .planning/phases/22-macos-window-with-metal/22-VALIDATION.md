---
phase: "22"
slug: "macos-window-with-metal"
status: draft
nyquist_compliant: true
wave_0_complete: false
created: "2027-01-01"
---

# Phase 22 — Validation Strategy

> From the section "Validation Architecture" of `22-RESEARCH.md`, corrected to the names of the phase 16 plans.

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `cargo test`, Rust 1.100.1; two test programs of the Mac with a main of their own |
| **Config file** | none; set `UNO_SKIA_LIB` or run `tools/fetch-skia.ps1` |
| **Quick run command** | `cargo test -p uno-element --test keyboard_accelerators --test tool_tip` (22-01, 22-05); `cargo test -p uno-host-macos --lib` (pure parts, on each system) |
| **Full suite command** | `cargo test --workspace --no-fail-fast` on this PC; `macos-window.yml` and ci.yml on the pull request |
| **Live on a Mac** | `cargo test -p uno-host-macos --test window_macos -- --live`, the same with `input_macos`; `tools/macos/lane.sh FOLDER` |
| **How a run is found** | `gh run list --workflow macos-window.yml --commit "$(git rev-parse HEAD)"` |

**Order:** wave 1: 01, 02, 03, 10; wave 2: 04, 05; wave 3: 06, 07; wave 4: 08; wave 5: 09.

## What only a Mac can prove

This PC has the target `aarch64-apple-darwin` since 2027-01-01. `cargo check` and `cargo clippy` read the Mac code with it, without linking and without running anything. That is a check of the form before a push, and never a result of a Mac. A hosted Mac links and runs it.

| Only on a hosted Mac | Only by the owner |
|---|---|
| linking, every live scenario, the 26 pictures, Metal against software, frame times there | fingers on a trackpad, a hand on the edge, colours and sharpness on a real screen, 120 Hz, the Dock, a second screen, approval of pictures |

No summary names a result of a Mac without the number of the run or the date of the run on the Mac.

**Live windows never open in a required job.** Without `--live` both programs only say so. Exception without a window: the texture test of 22-02 in `tests (macos-26)`, with the rule in that plan for taking it out.

## Sampling Rate

- **After every task commit:** the quick run, and clippy of the crate
- **After every push:** `macos-window.yml` of that commit
- **After every plan:** the full suite, clippy for Windows, Linux and `aarch64-apple-darwin`, `port-status` with the test log, `stub-gate`, `core-purity`, `skia-gate`, `image-diff --all`, `size`; ci.yml green on the pull request. `macos-window.yml` green too; from 22-08 on the one job `metal-pictures` may be red, and only when "criterion 1 open" is written down
- **Live scenarios:** three runs in a row; the lane five times (22-08), with the clock of 20-04 and 90 frames for window and headless alike
- **Before `/gsd:verify-work`:** all of it on one commit (22-09 Task 1), then the owner

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 22-01-01 | 01 | 1 | APP-14 | T-22-01 | A key without a name does not stop the app | unit, ported | `cargo test -p uno-element --test keyboard_accelerators validate_tool_tip_for_accelerator_defined_in_code` | files yes, test no | pending |
| 22-01-02 | 01 | 1 | APP-14 | T-22-02, T-22-03 | A registration ends with its owner | unit, ported | the five ported tests by name; `tool_tip`, `flyouts`, `commands`; `keyboard_accelerator_pages` | files yes, tests no | pending |
| 22-01-03 | 01 | 1 | APP-14 | T-22-SC | No package is added | workspace, wasm build | the full suite and the gates; `tools/wasm/build.ps1 -Mode Adapter` | yes | pending |
| 22-02-01 | 02 | 1 | APP-14 | T-22-04, T-22-05, T-22-06 | A size of 0 is refused; a run without a device says so | unit, device in CI, wasm build | `cargo test -p uno-gfx-skia`; the lines `metal: device` and `red_square` in the log of `tests (macos-26)` | no, Task 1 makes it | pending |
| 22-02-02 | 02 | 1 | APP-14 | T-22-SC | Only approved crates | workspace, CI | the full suite and the gates; ci.yml, three attempts of the Mac job | yes | pending |
| 22-03-01 | 03 | 1 | APP-14 | T-22-09, T-22-10 | The workflow has no secret and no right to write | form, CI | grep for rights and pins; the lines `probe:` of a run | no, Task 1 makes it | pending |
| 22-03-02 | 03 | 1 | APP-14 | T-22-11, T-22-12 | Only sizes, rates and the device are printed | CI | 20 lines for each way of the resize; eight parts, none for the wheel | no, Task 1 makes it | pending |
| 22-10-01 | 10 | 1 | APP-14 | T-22-13, T-22-14 | Only one letter or digit of the layout counts; no key stays held | unit | `cargo test -p uno-host-winit` (`layout_key`, 4 or more); `cargo test -p uno-host-win32 --lib` | no, Task 1 makes it | pending |
| 22-10-02 | 10 | 1 | APP-14 | T-22-15, T-22-40, T-22-SC | The new row never waits; a host is told when nobody waits | unit, real window | `resize_done` (6 or more, with the three cases without a wait); `surface_loss_win32` | no, Task 2 makes it | pending |
| 22-10-03 | 10 | 1 | APP-14 | T-22-41 | The line has no text of the app | unit, workspace | `host::tests::report` (5 or more); the full suite and the gates | no, Task 3 makes it | pending |
| 22-04-01 | 04 | 2 | APP-14 | T-22-16, T-22-17, T-22-18, T-22-21, T-22-SC | Sizes are bounded; objects outlive their use; the render thread has no window | unit, program in CI | `cargo test -p uno-host-macos --lib`, and `layer_size` in it; the lines `surface: Metal, ...` and `surface: software` of a green run | no, Task 1 makes it | pending |
| 22-04-02 | 04 | 2 | APP-14 | T-22-19, T-22-42 | A program without a scenario is red; no dead layer covers the picture | live in CI | both programs without `--live` here, `live scenarios: N passed, 0 failed` twice in CI, `falls_back_later` | no, Task 2 makes them | pending |
| 22-04-03 | 04 | 2 | APP-14 | T-22-20 | Rights stay `contents: read` | workspace, CI | the full suite and the gates; both workflows green | yes | pending |
| 22-05-01 | 05 | 2 | APP-14 | T-22-22, T-22-23 | The name is made from the keys that work | unit | `cargo test -p uno-element --test keyboard_accelerators mac_`; no `target_os` in the file | files yes, tests no | pending |
| 22-05-02 | 05 | 2 | APP-14 | T-22-SC | No package is added | unit, workspace, wasm build | `text_context_menu`; no name of a key in text_command_bar_flyout.rs; the full suite and the gates | yes | pending |
| 22-06-01 | 06 | 3 | APP-14 | T-22-25, T-22-26 | The copy stays inside of both textures | unit, live in CI | `copy_size` in pacing.rs; scenarios `resize`, `no_drawable`, `same_numbers`, `first_look` | no, Task 1 makes them | pending |
| 22-06-02 | 06 | 3 | APP-14 | T-22-24, T-22-27, T-22-43 | No wait without a limit; no old picture after a new one; a frame that nobody waits for is shown | unit, live in CI | `cargo test -p uno-host-macos --lib slot` (5 or more, pacing.rs); scenarios `resize_transaction`, `not_waited` | no, Task 2 makes them | pending |
| 22-06-03 | 06 | 3 | APP-14 | T-22-25, T-22-SC | A hidden window draws nothing | live in CI, workspace | scenarios `pace`, `fullscreen`, `hidden`, `scale`; the full suite and the gates | no, Task 3 makes them | pending |
| 22-07-01 | 07 | 3 | APP-14 | T-22-28, T-22-29 | Quit ends in time and leaves its report | live in CI | scenarios `menu`, `quit`, `quit_twice`, `close`, `hide` | no, Task 1 makes them | pending |
| 22-07-02 | 07 | 3 | APP-14 | T-22-30, T-22-32 | A wheel value that is not a number is dropped | unit, live in CI | `cargo test -p uno-host-macos --lib input` (5 or more); scenarios `click`, `cursor`; no live wheel | no, Task 2 makes them | pending |
| 22-07-03 | 07 | 3 | APP-14 | T-22-31, T-22-SC | Nothing is copied from a password box | live in CI, workspace | scenarios `text_box`, `list`, `accelerator`, `held`; the full suite and the gates | no, Task 3 makes them | pending |
| 22-08-01 | 08 | 4 | APP-14 | T-22-33 | Window and headless stop at the same time | real window here, pictures in CI | two runs of RangeProgress with 90 frames are the same byte for byte, in the window and headless; the page is compared in `metal-pictures` | no, Task 1 makes it | pending |
| 22-08-02 | 08 | 4 | APP-14 | T-22-33, T-22-35, T-22-36, T-22-44 | Software, a missing page or one colour is red; a red comparison is written down | pictures in CI | `bash -n tools/macos/lane.sh`; 26, 15 and 15 pictures in the artifact; all jobs green apart from `metal-pictures`, which needs "criterion 1 open" to be red | no, Task 2 makes it | pending |
| 22-08-03 | 08 | 4 | APP-14 | T-22-34, T-22-SC | No policy changes | CI | `minos 12.0`, `max=none`; no change against main in tests, policies and budget | yes | pending |
| 22-09-01 | 09 | 5 | APP-14 | T-22-37, T-22-39, T-22-44, T-22-45 | No name or folder in the paper, no installation | everything on one commit, CI | the check of the paper and of its row in OWNER-RETURN.md; the full suite and the gates; both workflows; the job `downloaded` without a checkout, with the commands of the paper | no, Task 1 makes the paper | pending |
| 22-09-02 | 09 | 5 | APP-14 | T-22-38 | Only the owner's own answer is recorded | person | none: `checkpoint:human-verify`, gate `blocking-human` | no, Task 1 makes the paper | pending |
| 22-09-03 | 09 | 5 | APP-14 | T-22-38, T-22-SC | Only approved pictures are references | pictures in CI | manifest with "approved", pictures in LFS; both workflows; no other reference changed | no, Task 3 makes it | pending |

## Success criteria → proof

| Criterion | On this PC | Hosted Mac | Person |
|---|---|---|---|
| 1 every page, Metal, own approved pictures | two equal runs (22-08 Task 1) | 22-02, 22-04, 22-08, 22-09 Task 3. Open as long as `metal-pictures` is red | 22-09, points 1 and 2 |
| 2 trackpad one to one; resize and full screen without a blank or stretched frame | recorded values of a trackpad (22-07), the slot (22-06), `waited` (22-10) | 22-06. No live trackpad | 22-09, points 3, 4, 5, 8 |
| 3 menu, Cmd shortcuts, names of the keys | 22-01, 22-05, 22-10 | 22-07, the screenshot of 22-08 | 22-09, points 6 and 7 |
| 4 a person | - | - | 22-09 |

## Decisions → plans

| Decision | Plan | Decision | Plan |
|---|---|---|---|
| D-01 | 02, 04 | D-09 | 08 |
| D-02 | 08 | D-10 | 08, 09 |
| D-03 | 07 | D-11 | 07 |
| D-04 | 08, 09 | D-12 | 04, 09 |
| D-05 | 08, 09 | D-13 | 07 |
| D-06 | 03, 04, 06, 08, 09 | D-14 | 05 |
| D-07 | 04, 06, 09, 10 | D-15 | 07 |
| D-08 | 03, 06, 09, 10 | D-90 to D-95 | 90, 91 in all; 92: 01, 05, 07, 09; 93: 09; 94: 01, 02, 04 to 07, 10; 95: 04, 06, 08, 10 |

CO-108: 22-01, 22-05, closed in 22-09. CO-152: APP-14 exists; closed in 22-09.

## Wave 0 Requirements

Each is made by the task that needs it, before the code:

- [ ] `.github/workflows/macos-window.yml` and `tools/macos/probe.swift` (22-03)
- [ ] `crates/uno-gfx-skia/tests/metal.rs` (22-02)
- [ ] `window_macos.rs` and `input_macos.rs` with `--live` (22-04)
- [ ] `tools/macos/lane.sh` (22-08)

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Approval of 26 pictures | APP-14 | Only the owner approves references (D-04) | 22-09, point 1 |
| Trackpad, edge by hand, full screen, colours | APP-14 | No hosted Mac has fingers, a hand or a real screen | 22-09, points 2 to 5, 8 |
| Menu bar, Dock, keys, tooltip | APP-14 | A person judges that it is as in other apps | 22-09, points 6 and 7 |

**Approval:** pending
