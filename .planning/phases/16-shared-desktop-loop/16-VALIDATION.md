---
phase: "16"
slug: "shared-desktop-loop"
status: draft
nyquist_compliant: true
wave_0_complete: false
created: "2027-01-01"
---

# Phase 16 — Validation Strategy

> There is no 16-RESEARCH.md. The contract is section 5 of `20-RESEARCH.md` (items 1 to 18) and section 9 of `22-RESEARCH.md` (items 19 to 29, and
> changes to 3, 4, 6, 9, 11 and 13). Where they differ, phase 22 counts (D-06).

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `cargo test`, Rust 1.100.1 |
| **Config file** | none; set `UNO_SKIA_LIB` or run `tools/fetch-skia.ps1` |
| **Quick run command** | `cargo test -p uno-host-winit && cargo test -p uno-host-win32 --lib` |
| **Full suite command** | `cargo test --workspace --no-fail-fast` |
| **Real window** | `cargo test -p catalog --test surface_loss_win32` (about 140 s); one scenario: `-- --scenario NAME`. From 16-04 on also `cargo test -p uno-host-win32 --lib live_tests` |
| **Test platform** | A second `DesktopPlatform` in the unit tests of uno-host-winit: it writes down its calls, gives the answers of the test, and runs on Windows, Linux and macOS without a window: the rows `window_metrics`, `ask_redraw` and `gpu` (16-12) give size, redraw and surface. A software surface needs a real window, so its tests are live. Live tests on Windows use a table around the one of Windows |
| **Other systems** | `cargo clippy --workspace --all-targets --target x86_64-unknown-linux-gnu -- -D warnings` on this PC; the rest in CI: `gh workflow run ci.yml --ref "$(git branch --show-current)"` on the branch that has the commits of the plan |

**The base of all comparisons** is the commit in 16-BASE.txt, which 16-01 writes after the review fixes of phase 15 are in. Counts marked "@c30ae8ea" are of the day of planning.

**Order:** 01, 02, 03, 04, 12, 05, 06, 07, 08, 09, 13, 10, 11; each plan is a wave of its own, because host.rs is in nearly all.

## What only CI can prove

- macOS: compile, link and run anything at all. This PC has no target for it.
- Linux x64 and arm64: linking, and running the tests.
- The size of `hello` on Linux, without and with the window code.

Planned runs: after 16-01, 16-05, 16-06, and for 16-11. In the one after 16-05 the tests of host.rs and `committed_fonts_ignore_the_windows_settings` run on Linux and macOS for the first time. Each takes about 75 to 90 minutes; 16-05 needs the `tests` jobs, and 16-11 waits for all of it.

## Sampling Rate

- **After every task commit:** the command of the task, and clippy of the crate
- **After every plan:** the full suite, both clippy runs, `port-status` with the test log, `stub-gate`, `core-purity`, `skia-gate`, `image-diff --all`, `size`, the sums of the 84 pictures, and from 16-05 on the renames from the base to the tip (new tests go into files below src/host/tests/, or git loses the rename)
- **Before `/gsd:verify-work`:** all of it on one commit (16-11), CI green on all systems

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 16-01-01 | 01 | 1 | HOST-04 | T-16-01, T-16-02, T-16-SC | The loop stays for the process; no font package for titles | unit, real window, picture | `cargo test -p uno-host-winit`; `cargo test -p uno-host-win32`; `hello --frames 3 --capture` with `image-diff`; scenario `ten_starts` | no, Task 1 makes the crate | pending |
| 16-01-02 | 01 | 1 | HOST-04 | T-16-03 | No folder of a user is pushed | workspace, CI | both clippy runs; the full suite and the gates; the run of CI | yes | pending |
| 16-02-01 | 02 | 2 | HOST-04 | T-16-04, T-16-SC | A path outside of the package root is refused | dependency tree, unit | `cargo tree -p uno-host-win32 -e normal`; `cargo test -p uno-host-common -p uno-host-headless` | no, Task 1 makes the crate | pending |
| 16-02-02 | 02 | 2 | HOST-04 | T-16-04 | The same, at the place where the code is now | unit, workspace | `cargo test -p uno-host-common` (3 or more); the full suite and the gates | no, Task 2 makes them | pending |
| 16-03-01 | 03 | 3 | HOST-04 | T-16-05, T-16-06 | A pace that fails three times is not asked again | unit, real window | `cargo test -p uno-host-winit`; `cargo test -p uno-host-win32 --test render_thread`; `surface_loss_win32` | no, Task 1 makes them | pending |
| 16-03-02 | 03 | 3 | HOST-04 | T-16-SC | No package is added | renames, workspace | renames from the base to HEAD; the full suite and the gates | yes | pending |
| 16-04-01 | 04 | 4 | HOST-04 | T-16-07, T-16-09 | The window is destroyed once; text size stays in its limits | real window | `cargo test -p uno-host-win32 --lib live_tests` (6); `surface_loss_win32` | yes, moved | pending |
| 16-04-02 | 04 | 4 | HOST-04 | T-16-08, T-16-SC | No timer after a run | unit, real window | `a_nested_message_loop_pumps`; the four tests of the timer; `idle`, `idle_minimised`; the full suite and the gates | no, Task 2 makes the first | pending |
| 16-12-01 | 12 | 5 | HOST-04 | T-16-28, T-16-SC | The second surface has the pixel format of the first | unit, real window, workspace | `cargo test -p uno-host-win32 --lib host::tests::table` (3); `surface_loss_win32`; names of all tests against the base; the full suite and the gates | no, Task 1 makes them | pending |
| 16-05-01 | 05 | 6 | HOST-04 | T-16-10 | Other branches can merge over the rename | renames, real window | rename of 60 % or more; `cargo test -p uno-host-winit`; `surface_loss_win32`; `catalog_live_win32` | yes, moved | pending |
| 16-05-02 | 05 | 6 | HOST-04 | T-16-11, T-16-SC | fontconfig is not linked | workspace, CI | no old path in documents; the full suite and the gates; the run of CI | yes | pending |
| 16-06-01 | 06 | 7 | HOST-04 | T-16-13 | A system without a host makes nothing and says so | unit, program | `cargo test -p uno-host-winit no_window`; `cargo test -p hello`; `cargo tree` for Linux and macOS | no, Task 1 makes them | pending |
| 16-06-02 | 06 | 7 | HOST-04 | T-16-13 | The same for the catalog; the browser gets no window code | program, real window, wasm build | `cargo test -p catalog --test entry`; `tools/wasm/build.ps1 -Mode Adapter` | no, Task 2 makes it | pending |
| 16-06-03 | 06 | 7 | HOST-04 | T-16-12, T-16-14, T-16-SC | A failed build is red, also with `--report` | unit, workspace, CI | `cargo test -p xtask size_verdict` (4 or more); winit, softbuffer and glutin by name in the binary (CI); `cargo xtask size --features window --report`; the full suite and the gates; the run of CI | no, Task 3 makes them | pending |
| 16-07-01 | 07 | 8 | HOST-04 | T-16-15, T-16-16 | The end runs once | unit, real window | `cargo test -p uno-host-winit tests::end`; `live_tests`; `surface_loss_win32` | no, Task 1 makes them | pending |
| 16-07-02 | 07 | 8 | HOST-04 | T-16-SC | No package is added | real window, workspace | `the_rows_come_in_order`; the full suite and the gates | no, Task 2 makes it | pending |
| 16-08-01 | 08 | 9 | HOST-04 | T-16-18, T-16-29 | A wake time is used once; an idle window is never taken for hidden | unit, real window | `cargo test -p uno-host-winit tests::sight` (10 or more); one caller of `set_visible`; `surface_loss_win32` | no, Task 1 makes them | pending |
| 16-08-02 | 08 | 9 | HOST-04 | T-16-19 | A scale that never comes ends the run | unit, real window | `cargo test -p uno-host-winit tests::scale`; `live_tests` | no, Task 2 makes them | pending |
| 16-08-03 | 08 | 9 | HOST-04 | T-16-17, T-16-SC | A key that nobody pressed reaches nobody | unit, workspace | `cargo test -p uno-host-winit tests::input`; the full suite and the gates | no, Task 3 makes them | pending |
| 16-09-01 | 09 | 10 | HOST-04 | T-16-20, T-16-21 | The render thread owns no window | unit, real window | `cargo test -p uno-host-winit tests::hooks` and `render_thread::tests`; `the_render_thread_owns_no_window` | no, Task 1 makes them | pending |
| 16-09-02 | 09 | 10 | HOST-04 | - | - | unit, real window | the tests `opengl_es` and `refresh_interval`; `surface_loss_win32` | no, Task 2 makes them | pending |
| 16-13-01 | 13 | 11 | HOST-04 | T-16-22, T-16-SC | No control character of a driver reaches the terminal | program, unit, workspace | `entry` of both programs; `hello --gl`, `hello --software`; `next_step`; the full suite and the gates | no, Task 1 makes them | pending |
| 16-10-01 | 10 | 12 | HOST-04 | T-16-25, T-16-30 | The waits grow; one present is out at a time | unit, real window | `cargo test -p uno-element --test host_driver` (`second_present`); `cargo test -p uno-host-winit no_place`; `live_tests`; `surface_loss_win32` | no, Task 1 makes them | pending |
| 16-10-02 | 10 | 12 | HOST-04 | T-16-23, T-16-24, T-16-SC | The UI thread never waits longer than the limit; no frame is counted twice | unit, workspace | `cargo test -p uno-host-winit wait_on_resize`; the full suite and the gates | no, Task 2 makes them | pending |
| 16-11-01 | 11 | 13 | HOST-04 | T-16-26, T-16-SC | No folder or name of a person in the paper | everything on one commit, CI | the full suite and the gates; the run of CI | no, Task 1 makes the paper | pending |
| 16-11-02 | 11 | 13 | HOST-04 | T-16-27 | Only the owner's own answer is recorded | person | none: `checkpoint:human-verify`, gate `blocking-human` | no, Task 1 makes the paper | pending |

## The 29 items of the contract (D-06)

"Built" means: here, with a test of the named plan. All names are in crates/uno-host-winit unless another crate is named.

| # | Item | Here | Filled by |
|---|---|---|---|
| 1 | Loop, drawing order, render thread and surfaces without a type of Windows; the window is a `u64` | built: 16-01, 16-03, 16-12, 16-05; row `window_number` | 20-03, 22: their number |
| 2 | Features of winit and softbuffer, shorter Cargo.lock | built: 16-01 | - |
| 3 | One entry point with a table, all options on each system | built: 16-06, `--software` in 16-13 | 20-03, 22: their table instead of `NO_WINDOW` |
| 4 | The loop serves more runs; the end does not wait for its return | built: 16-07 | - |
| 5 | Window attributes before the window is made | built: row `window_attributes` (16-01), `app_id` (16-07), set in 16-13 | 20-03: class, no fixed place, theme |
| 6 | `Arc<Window>`, a hook before the commit, no handle on the render thread | built: 16-04, 16-09; row `before_commit` | 20: a call from its own surface |
| 7 | A retry without `RedrawRequested` | built: 16-08; row `retry_without_redraw` | 20, 22: turn it on |
| 8 | The platform decides what is seen, one caller of `set_visible` | built: 16-08; row `sight` with `View`: time of the redraw that was asked, job in flight, focus, window. The rule of Wayland runs as a test | 20, 22: their rule |
| 9 | Display of GL, alpha, swap interval, pace, order of surfaces, refresh interval | built: `GlChoices`, `vsync` (16-03), `gpu` (16-12), `refresh_interval` (16-09) | 20, 22: their values |
| 10 | GL surface resizes; the version of OpenGL ES | built: 16-09 | - |
| 11 | `next_step` unchanged, the order is a list, surface and device are reported | built: 16-12, 16-13; `RunReport` | 22: name of the Metal device |
| 12 | No question about monitors before the window | built: 16-12, 16-08; row `first_scale` | - |
| 13 | Scale and size together once, equal numbers cost nothing, a capture can wait for a scale | built: 16-08 | - |
| 14 | One map for pointer events of winit | place and names: row `pointer` (16-08), files `pointer_map.rs`, `cursor.rs` | 20-04 |
| 15 | Virtual key and scan code from the platform; no synthetic keys | built: row `key_codes` (16-04), 16-08 | 20, 22: scan codes |
| 16 | The cursor ends at the platform | built: services of the platform (16-04), test in 16-08 | 20-04, 22 |
| 17 | Services for each platform; empty entries do not fail | built: row `install_services` (16-04), test in 16-08 | 21 |
| 18 | Size of hello on Linux with the loop | measured and reported: 16-06 | 20: what it means |
| 19 | "No drawable now" | built: 16-10; `try_present`, `RenderEvent::NoPlace`, `HostDriver::begin_present` | 22: its surface gives the answer |
| 20 | A wrapper around each job of the render thread | built: 16-09; row `around_job` | 22: autorelease pool |
| 21 | One frame now, with a limit | built: 16-10; row `wait_on_resize` | 22: turns it on |
| 22 | A surface in two parts | built: `GpuSurface::make` (16-12), threads in 16-09 | 22: layer and Metal |
| 23 | A call on the main thread before a job with a new size | built: 16-09; row `before_resize` | 22: size of the layer |
| 24 | A step before the loop and one after the start | built: rows `event_loop` (16-01), `started` (16-07) | 22: menu, focus |
| 25 | The run ends in `exiting`, in one function | built: 16-07 | - |
| 26 | No timer of the modal loop in shared code | built: 16-04; row `arm_wake`, `modal_timer.rs` in uno-host-win32 | - |
| 27 | `get_command_modifier` | place: the services that `install_services` installs | 17-01 adds it, 17-08 for Windows, 22 for the Mac |
| 28 | The number is the `NSView` on the Mac, main thread only | name and comment: row `window_number` (16-01) | 22 |
| 29 | A name for menus, the title by default | built: 16-07; `HostConfig::app_name` | 22: uses it |

## Success criteria → proof

| Criterion | On this PC | CI | Person |
|---|---|---|---|
| 1 one entry point; the same loop for Linux and macOS | 16-06 | 16-01 (compile), 16-05 (tests), 16-06 (link, run, `entry.rs`), 16-11 | - |
| 2 tests, pictures, limits and sizes unchanged; no headless host in the Windows host | each plan; 16-02 | 16-11 | - |
| 3 check 1 on a graphics card, two scales | - | - | 16-11 |

## Wave 0 Requirements

Each is made by the task that needs it, before the code:

- [ ] `16-PICTURES.sha256`, the sums of the 84 pictures, and `16-BASE.txt`, the commit that all comparisons use (16-01)
- [ ] A table for the live tests that allows any thread (16-01), and `a_nested_message_loop_pumps` on the old code (16-04)
- [ ] The recording table in the unit tests of host.rs (16-04), with surface, size and redraw (16-12)
- [ ] apps/hello/tests/entry.rs and apps/catalog/tests/entry.rs (16-06)

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Popups, theme, scroll bar and size on a real graphics card | HOST-04 | The runners have no card | 16-11, points 1 and 3 |
| The window moves between two monitors with different scales | HOST-04 | Needs two monitors and an eye | 16-11, point 2 |

**Approval:** pending
