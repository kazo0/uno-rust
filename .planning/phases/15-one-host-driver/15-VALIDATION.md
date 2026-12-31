---
phase: "15"
slug: "one-host-driver"
status: draft
nyquist_compliant: true
wave_0_complete: false
created: "2026-12-31"
---

# Phase 15 — Validation Strategy

> From `15-RESEARCH.md`, "Validation Architecture", with the cut of the plans.

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `cargo test`, Rust 1.100.1; Node with Chromium for the browser |
| **Config file** | none; set `UNO_SKIA_LIB` or run `tools/fetch-skia.ps1` |
| **Quick run command** | `cargo test -p uno-element --test host_driver && cargo test -p uno-host-headless --test idle` |
| **Full suite command** | `cargo test --workspace --no-fail-fast` |
| **Real window** | `cargo test -p catalog --test surface_loss_win32`; one scenario: `-- --scenario NAME`. The windows do not take the focus (15-03) |
| **Browser** | `node tools/wasm/test.mjs pump --timeout-ms 900000`, also `surface`, `input-fonts`, `catalog --case pairs`, and for the release package `measure --case catalog --package target/wasm/release` |

## Sampling Rate

- **After every task commit:** the command of the task, and `cargo clippy -p <crate> --all-targets -- -D warnings`
- **After every plan:** the full suite, `port-status` with the test log, `stub-gate`, `core-purity`, `skia-gate`, `image-diff --all`, `size`
- **After 15-06:** also `pump`, `surface`, `input-fonts`, `catalog --case pairs`, `measure --case catalog`
- **Before `/gsd:verify-work`:** all of it on one commit (15-09), CI green on all systems
- A window of five seconds is waited for once for each host: idle and hidden run at the same time

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 15-01-01 | 01 | 1 | HOST-01, HOST-02 | T-15-02 | A hidden page draws nothing; no borrow is open while the app runs; a frame with an error does not stop the next | unit, integration, pictures | `cargo test -p uno-host-headless --no-fail-fast`; `cargo test -p uno-element --lib host_driver` (not 0 tests); `cargo test -p catalog --test goldens_catalog --test catalog_pages`; `cargo test -p hello --test combined` | no, Task 1 makes it | pending |
| 15-01-02 | 01 | 1 | HOST-01 | T-15-01, T-15-02, T-15-03, T-15-SC | A frame that always fails pauses, 16 ms to 1 s; key tips without a key give a draw | unit, workspace | `cargo test -p uno-element --test host_driver --test rendering --test storyboard_frame`; the full suite and the gates | no, Task 2 makes it | pending |
| 15-02-01 | 02 | 1 | HOST-02 | T-15-04, T-15-05 | The longest interval never fires; an old timer stops no new one | unit | `cargo test -p uno-host -p uno-dispatch --no-fail-fast`; `cargo test -p uno-capi --test host_contract --test host_contract_preinit --test threads` | yes, cases new | pending |
| 15-02-02 | 02 | 1 | HOST-02 | T-15-SC | No package is added | upstream, workspace | `cargo test -p uno-dispatch --test upstream_timers --test dispatch`; the full suite and the gates | no, Task 2 makes it | pending |
| 15-03-01 | 03 | 1 | HOST-01 | T-15-06, T-15-07, T-15-08 | A refused robust context starts as today; a null function is never called; software after the second loss | unit, real window | `cargo test -p uno-host-win32 --no-fail-fast`; `cargo test -p catalog --test surface_loss_win32` | yes, cases new | pending |
| 15-03-02 | 03 | 1 | HOST-01 | T-15-SC | No package is added | unit, workspace | `cargo test -p uno-host-win32 --lib`; the five lines of the record; the full suite and the gates | yes, cases new | pending |
| 15-10-01 | 10 | 2 | HOST-02 | T-15-09, T-15-11 | A thread may end while events wait | integration, child processes | `cargo test -p uno-element --test ends --test loaded_order --test lost_edits` | no, Task 1 makes it | pending |
| 15-10-02 | 10 | 2 | HOST-02 | T-15-10, T-15-SC | A root that goes without a queue calls no code of the app and no foreign class | integration, workspace | `cargo test -p uno-element --no-fail-fast`; `cargo test -p uno-capi --no-fail-fast`; the full suite and the gates | no, Task 1 makes it | pending |
| 15-04-01 | 04 | 3 | HOST-02 | T-15-13 | Work that posts itself does not hang the end | integration | `cargo test -p uno-element --test host_driver --test application --test ends`; `cargo test -p uno-host-headless --no-fail-fast` | yes, from 15-01 | pending |
| 15-04-02 | 04 | 3 | HOST-02 | T-15-12, T-15-15, T-15-SC | No context pointer of the ended app is used, also none of `FocusManager` and `AccessKeyManager` | unit, integration, workspace | `cargo test -p uno-anim -p uno-appmodel -p uno-styling --no-fail-fast`; `cargo test -p uno-element --test host_driver --test storyboard_frame --test image --test animated_image --test access_keys --test focus --test items_repeater`; the full suite and the gates | yes, cases new | pending |
| 15-11-01 | 11 | 4 | HOST-02 | T-15-14, T-15-34, T-15-35 | No element and no image of the old app stays; the next app gets its images | unit, integration | `cargo test -p uno-imaging --no-fail-fast`; `cargo test -p uno-element --test host_driver --test image --test animated_image --test image_release --test items_repeater --test ends`; `cargo test -p uno-host-headless --test text_input --test idle` | yes, cases new | pending |
| 15-11-02 | 11 | 4 | HOST-02 | T-15-14, T-15-SC | Nothing of the old app is alive or seen in the next, over ten starts | integration, workspace, wasm build | `cargo test -p catalog --test restart --test catalog_pages --test goldens_catalog`; the full suite and the gates; `tools/wasm/build.ps1 -Mode Adapter` | no, Task 2 makes it | pending |
| 15-05-01 | 05 | 5 | HOST-03 | T-15-17 | The walk over a deep tree needs no stack | integration, pictures | `cargo test -p uno-element --test display_scale --test xaml_root --test text_scale`; `cargo test -p uno-host-headless --test display_scale` | no, Task 1 makes it | pending |
| 15-05-02 | 05 | 5 | HOST-03, HOST-01 | T-15-16, T-15-18, T-15-SC | A scale that is not finite, 0 or negative is dropped; the events come once and in the order of Uno | integration, workspace | `cargo test -p uno-element --no-fail-fast`; the tests of the three hosts and of uno-capi; the lines of the record; the full suite and the gates | no, Task 1 makes it | pending |
| 15-06-01 | 06 | 6 | HOST-01, HOST-03 | T-15-19, T-15-22 | Bad times and sizes are refused before anything is made | integration, browser | `cargo test -p uno-host-wasm --no-fail-fast`; `node tools/wasm/test.mjs pump`; `node tools/wasm/test.mjs surface` | no, Task 1 makes it | pending |
| 15-06-02 | 06 | 6 | HOST-02 | T-15-20, T-15-21 | No call meets an open borrow; listeners do not pile up; ten starts with each renderer, at the right size | integration, browser | `cargo test -p uno-host-wasm --test driver`; `node tools/wasm/test.mjs pump --case restart` | no, Task 2 makes it | pending |
| 15-06-03 | 06 | 6 | HOST-02, HOST-01 | T-15-SC | No package is added | browser, workspace | `node tools/wasm/test.mjs pump`, `measure --case catalog`, `input-fonts`, `catalog --case pairs`; the full suite and the gates | no, Task 3 makes it | pending |
| 15-07-01 | 07 | 6 | HOST-01 | T-15-23, T-15-25 | Every way out of a redraw rests; no request is lost | unit, real window | `cargo test -p uno-host-win32 --no-fail-fast`; `cargo test -p catalog --test surface_loss_win32` with `first_frame_fails` and `delayed_animation`; `cargo test -p catalog --test catalog_live_win32` | no, Task 1 makes the two scenarios | pending |
| 15-07-02 | 07 | 6 | HOST-03 | T-15-16 | Size 0 changes neither size nor scale; one `SizeChanged`, before `XamlRoot.Changed` | unit, integration | `cargo test -p uno-host-win32 --no-fail-fast`; `cargo test -p uno-element --test display_scale --test xaml_root --test application` | yes, cases new | pending |
| 15-07-03 | 07 | 6 | HOST-02, HOST-01 | T-15-23, T-15-24, T-15-26, T-15-SC | No wake and no frame in 5 s, of a window that was seen to draw; every change still draws, on all pages | real window, pictures, workspace | `cargo test -p catalog --test surface_loss_win32` with `idle` and `idle_minimised`; `cargo test -p catalog --test missed_frames`; the full suite and the gates | no, Task 3 makes them | pending |
| 15-08-01 | 08 | 7 | HOST-02 | T-15-30 | A window is destroyed once | real window | `cargo test -p catalog --test surface_loss_win32` with `ten_empty_runs` and `ten_starts` | no, Task 1 makes them | pending |
| 15-08-02 | 08 | 7 | HOST-02 | T-15-27, T-15-28, T-15-29, T-15-SC | Old messages change nothing; nothing piles up; the first page of all ten runs is the same | unit, real window, workspace | `cargo test -p uno-host-win32 --no-fail-fast`; `ten_starts`; the full suite and the gates | no, Task 1 makes them | pending |
| 15-09-01 | 09 | 8 | HOST-01, HOST-02, HOST-03 | T-15-31, T-15-33, T-15-SC | No folder or name of a person in the paper | everything on one commit | the full suite and the gates; the browser scenarios; `tools/wasm/build.ps1 -Mode Release` | no, Task 1 makes the paper | pending |
| 15-09-02 | 09 | 8 | HOST-01, HOST-03 | T-15-32 | Only the owner's own answer is recorded | person | none: `checkpoint:human-verify`, gate `blocking-human` | no, Task 1 makes the paper | pending |

## Success criteria → proof

| Criterion | Headless | Browser | Windows |
|---|---|---|---|
| 1 same pictures, limits, tests | 15-01 | 15-06 | 15-07 |
| 2 ten starts in one process | 15-11, on the end of 15-04 | 15-06 | 15-08 |
| 3 idle and hidden for five seconds | 15-01 (clock of the test) | 15-06 | 15-07 |
| 4 display scale and DpiChanged | 15-05 | 15-06 | 15-07 |
| 5 a person | - | 15-09 | 15-09 |
| 6 reset of the GL context | - | - | 15-03, the owner's try in 15-09 (D-08) |

## Wave 0 Requirements

Each is made by the task that needs it, before the code:

- [ ] crates/uno-element/tests/host_driver.rs and crates/uno-host-headless/tests/idle.rs (15-01)
- [ ] crates/uno-dispatch/tests/upstream_timers.rs and four inventories below tracking/upstream-tests (15-01, 15-02)
- [ ] Test windows that do not take the focus, `HostConfig::activate` (15-03)
- [ ] crates/uno-element/tests/ends.rs with child processes (15-10)
- [ ] apps/catalog/tests/restart.rs (15-11)
- [ ] crates/uno-element/tests/display_scale.rs and crates/uno-host-headless/tests/display_scale.rs (15-05)
- [ ] crates/uno-host-wasm/tests/driver.rs, the cases `idle` and `restart` of `pump` (15-06)
- [ ] The scenarios `first_frame_fails` and `delayed_animation`, before the Windows host moves (15-07, step a)
- [ ] apps/catalog/tests/missed_frames.rs over all pages, before `continuous` goes; about one minute in four tests (15-07, step e)
- [ ] The count of the own wakes of the Windows host (15-07)

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Drag, minimise, restore and a real change of the display scale on Windows and in the browser | HOST-01, HOST-03 | Needs a person at the machine | 15-09, points 1, 2 and 4 |
| The page after a restart of the graphics driver | HOST-01 | Only a real driver can do it; an agent must not press the keys | 15-09, point 3 |

**Approval:** pending
