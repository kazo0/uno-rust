---
phase: 16-shared-desktop-loop
plan: 01
subsystem: hosting
tags: [desktop, winit, win32, render-thread]
requires:
  - phase: 15-one-host-driver
    provides: "Restartable Windows host and reviewed thread teardown through 560e0c00"
provides:
  - "uno-host-winit owns the process loop, clock, window creation and render thread"
  - "DesktopPlatform and the Win32 PLATFORM table"
  - "Phase base revision and 84 pre-change candidate hashes"
affects: [16-02, 16-03, 16-04, 16-05]
actuals:
  tasks: 2
  commits: 7
  plan_head_before: 548c324ab053d2fd7d13f27c5e18ce18a9d33327
  plan_head_after: d2aac04574a3fca8e00f7dcbc632e1a232a5d24f
tech-stack:
  added: []
  patterns:
    - "Platform crates supply plain functions to the shared host"
key-files:
  created:
    - crates/uno-host-winit/src/event_loop.rs
    - crates/uno-host-winit/src/platform.rs
    - crates/uno-host-win32/src/platform.rs
    - .planning/phases/16-shared-desktop-loop/16-BASE.txt
    - .planning/phases/16-shared-desktop-loop/16-PICTURES.sha256
  modified:
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/Cargo.toml
    - Cargo.toml
    - Cargo.lock
requirements-completed: []
duration: 87 min
status: complete
completed: 2027-01-02
---

# Phase 16 plan 01 — Shared desktop event loop

Windows opens the window through `uno-host-winit`. The Win32 table supplies the initial position and HWND. Only the unit-test table allows winit to start on a worker thread. The process keeps one leaked event loop and proxy and returns the loop to the same thread on ordinary exit and failed app creation. The dispatcher and render notifications use the same proxy. The public callbacks check the context against its process-lifetime reference in a `OnceLock`, avoiding an unchecked dereference of a caller-provided address.

## Local commits

| Commit | Change |
| --- | --- |
| d1bfeeb5 | Record the base and candidate hashes before any source change |
| 2e318855 | Select X11 and Wayland without title fonts or KMS |
| bcdcea6e | Add the desktop crate, its dependencies and the host exemption from core purity |
| b3cc29f5 | Move the render thread unchanged (100% rename), keep the Win32 exports and update both deviations |
| 84750a2d | Extract the loop, clock and scheduling test and connect Windows through the platform table |
| 11cd9c24 | Update the crate diagram |
| d2aac045 | Scope the Win32 manifest to the targets that use it |

## Local verification

| Check | Result |
| --- | --- |
| `cargo check --workspace --offline` and `cargo build --workspace --locked` | Passed on Windows |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed without warnings on Windows x64, and with explicit targets `x86_64-unknown-linux-gnu` and `aarch64-apple-darwin` |
| Shared library, Win32 library, element host, render thread | 1 + 114 + 3 + 18 passed, including the moved deadline test and the nested and cross-thread run check |
| `hello --frames 3 --committed-fonts --capture` | The 100% comparison passed with 1 differing pixel of 70,236 under the unchanged policy |
| `cargo xtask image-diff --all` | 83 current comparisons and the stored Skia scene passed. All 84 newly generated candidate PNGs matched the pre-change SHA-256 values. The baseline folder was set aside before regeneration. |
| `stub-gate`, `core-purity`, `skia-gate`, `plan-gate --base 548c324a --head HEAD` | Passed |
| Port tracker | `cargo xtask port-status --check --test-log target/test.log` with closed phases 1 through 9 passed |
| Protected paths and dependency direction | No change to golden trees, budgets, Win32 integration tests and examples or the four catalog tests in the plan. `uno-host-win32` depends on `uno-host-winit`, with no reverse dependency. No Windows API imports in the shared crate. |

## Local workspace tests

Both Windows runs of `cargo test --workspace --no-fail-fast -- --skip synthetic_touch_and_pen_streams_arrive_as_input_events` returned 101. Each log had 6,695 passes (6,691 from libtest and 4 from the custom harness), 11 failures and one ignored doctest. Comparing names and outcomes, the only difference was the deadline test moving from `host::tests` to `event_loop::tests`. The pointer injection test was filtered out on both runs to avoid desktop input. It passed on the Windows CI runner. The final manifest adjustment affects non-Windows targets. A locked Windows test build reused all 317 executables without recompiling, and the focused suites passed again.

The custom `surface_loss_win32` harness produced the same diagnostics before and after the change. `no_picture`, `nothing_changed`, `bad_capture` and `ten_empty_runs` passed. All eleven failures reported `only 0 of 100 points of the window were readable` in the disconnected session.

- `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`
- `ten_starts` (run 1), `first_frame_fails`, `delayed_animation`, `idle`, `idle_minimised`

The separate `--scenario ten_starts` check also stopped on run 1 before printing resource counts. The Windows CI runner supplied the readable desktop for the eleven screen checks and the ten-start resource comparison. No screen check was weakened.

## Cross-platform verification on 2027-01-02

Draft [#30](https://github.com/kazo0/uno-rust/pull/30) triggered [run 53300026046](https://github.com/kazo0/uno-rust/actions/runs/53300026046) at `6d0487ee`, the revision recorded in `target/ci-16-01.txt`. The pull request event supplied the planned CI run. The Clippy and Tests steps were checked individually in each job.

| Job | Clippy with warnings denied | Workspace tests |
| --- | --- | --- |
| [Windows](https://github.com/kazo0/uno-rust/actions/runs/53300026046/job/165063559472) | Passed | Passed |
| [Linux x64](https://github.com/kazo0/uno-rust/actions/runs/53300026046/job/165063559587) | Passed | Passed |
| [Linux ARM64](https://github.com/kazo0/uno-rust/actions/runs/53300026046/job/165063559462) | Passed | Passed |
| [macOS](https://github.com/kazo0/uno-rust/actions/runs/53300026046/job/165063559519) | Passed | Passed |

Windows passed all 15 `surface_loss_win32` scenarios and `synthetic_touch_and_pen_streams_arrive_as_input_events`. The `ten_starts` log showed 100 of 100 readable points and zero differences on each capture. Starts 3 and 10 each ended with 8 threads, 2 windows and 3 GDI objects. The compiled test jobs passed on all four systems. The CI size job was skipped, so the size measurement below comes from the local build.

## Size and dependencies

Windows `hello` grew from 7,019,520 to 7,021,568 bytes (+2,048). This first cut adds a cross-crate loop and window path, platform function dispatch and the checked proxy lookup. The combined increase is 548 bytes above the plan allowance. D-02 permits it under the unchanged 7,119,974-byte limit, with 98,406 bytes left.

The only new package is the workspace crate `uno-host-winit`. The lockfile lost `ab_glyph`, `ab_glyph_rasterizer`, `owned_ttf_parser`, `ttf-parser`, `drm`, `drm-ffi`, `drm-fourcc`, `drm-sys` and `linux-raw-sys` 0.9.4.

## Deviations and follow-up

The Linux check reproduced a pre-existing Cargo warning about unused dependencies in the Windows-only host. Scoping just the first package exposed others. The library, tests and examples only use these dependencies on Windows, so the manifest now selects them there. Linux and macOS no longer enable system fonts through an empty Win32 crate. **Plan 16-05 must pair `uno-text/system-fonts` with Linux `fontique/fontconfig-dlopen` when moving ElementHost.** The Windows manifest retains a note with the exact feature. No external package was added.

## Self-Check: PASSED

The four native jobs and all 14 required checks passed. The Windows CI results cover the local screen and input limitations. Plan 16-02 can proceed. HOST-04 and the remaining Phase 16 plans stay open.
