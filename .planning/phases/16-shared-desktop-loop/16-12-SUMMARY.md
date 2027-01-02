---
phase: 16-shared-desktop-loop
plan: 12
subsystem: hosting
tags: [desktop, winit, win32, gpu, dpi]
requires:
  - phase: 16-04
    provides: "Per-run desktop platform and isolated window fixtures"
provides:
  - "Platform callbacks for initial scale, GPU creation, window metrics and redraw"
  - "Windowless GPU tests and Linux compile evidence for the host"
affects: [16-05, 16-06, 16-08, 16-09, 20, 22]
actuals:
  tasks: 1
  commits: 2
  plan_head_before: aaf02ecf0c5f373497f566f4681c35306591caa7
  plan_head_after: f9462f81db80fc82e95b3bb786eef093780a96a2
tech-stack:
  added: []
key-files:
  created:
    - crates/uno-host-win32/src/host/tests/table.rs
  modified:
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/src/element_host.rs
    - crates/uno-host-win32/src/live_tests.rs
    - crates/uno-host-win32/src/platform.rs
    - crates/uno-host-winit/src/lib.rs
    - crates/uno-host-winit/src/platform.rs
    - crates/uno-host-winit/src/surfaces.rs
requirements-completed: []
duration: 22 min
status: checkpoint
---

# Phase 16 plan 12 — Scale, GPU surfaces and window queries

Commit `2105c7ce` moved the initial monitor query into the Windows platform. Commit `f9462f81` routed the host through `first_scale`, `gpu`, `window_metrics` and `ask_redraw` and added six tests. The core keeps a u64 window number. The only direct redraw request left in the host uses the slot outside the core so a borrowed core cannot lose a frame request.

The UI thread tries GPU makers in order. Its two-field `GpuRequest` borrows the optional window and a per-window `GpuConfig`. This record keeps the maker's pixel format as a type-erased value and indicates whether to log the reset function on this attempt. The GL maker reuses the first glutin configuration and passes detached parts to the render thread, where Skia starts. Only the first attempt can log the reset function. The injection hook sees the result on that thread even when making the parts failed. The GL loader and its context-loss filter are unchanged.

Two small edits outside the file list were needed. The shared crate root exports the GPU records from its private platform module. A documentation line in `element_host.rs` now describes the opaque token without naming a Windows type, as the source check requires. The existing event loop needed no change.

## Regression evidence

- Before the rows existed, the new tests failed to compile. With the declarations and old host, all five table tests failed at runtime. The host requested zero redraws, delivered no resize events and returned the missing-window error for the other three cases. See `target/16-12-table-red.log` and `target/16-12-table-red-runtime.log`. The latter also reports the existing missing Fluent symbol font in the fixture package.
- The final focused run passed five tests with 93 other tests filtered by name. An unavailable maker gave way to a raster target on the real render thread. The test read back a 1050 × 750 picture with a 1.5 snapshot scale. The replacement maker saw format 42 and logging was disabled on retry. The other cases checked a stale 9 × 9 resize, the empty GPU list and an injected creation error delivered on a different thread.
- A forced initial scale of 1 failed the new app-factory test at 1.75 in `target/16-12-scale-red.log` (one failure, 97 filtered). The final test passed with both a supplied scale and the fallback of 1. It stops before a native window opens. The original startup DPI and stale-window tests passed unchanged.
- All 137 phase-base test names remain. The only duplicate names are the four splits documented in 16-04. Comparing the 39 existing host tests with the plan start found identical test bodies after accounting for the two fixture fields. The source check found one test module and no Windows API references in the two host files. See `target/16-12-checks.log`.

## Build and verification

| Check | Result |
| --- | --- |
| Locked Windows workspace build | Passed |
| Locked library tests | 98 Win32 and 32 shared passed, none ignored or filtered |
| Locked all-target workspace Clippy with warnings denied | Passed on Windows and for x86_64-unknown-linux-gnu |
| Additional Linux compile | A rustc metadata-only test crate imported the actual host, element host and table tests without a Windows dependency. It passed. No Linux executable was linked or run. |
| Gates | Plan gate against main, stub gate, core purity, Skia gate and port status for closed phases 1 through 9 passed. Port status used the workspace test log. |
| Images | All 84 fresh PNG hashes matched `16-PICTURES.sha256` during the run and after it ended. Image diff passed 83 current comparisons and the stored scene. The previous outputs are under `target/*-before-16-12`. |
| Protected paths | The golden trees, budget, Windows integration tests and examples and catalog surface harness match the phase base. The lockfile matches the plan start. |

For the separate Linux compile, system fonts alone needed cross-configured pkg-config. Enabling dynamic loading only for the low-level fontconfig binding left fontique expecting static imports. Passing both `uno-text/system-fonts` and `fontique/fontconfig-dlopen` to the locked dependency check worked without any manifest edit. The final probe used the containing source directory so rustc resolved the host's child test module. See `target/16-12-linux-deps.log`, `target/16-12-linux.rsp` and `target/16-12-linux-host.log`.

Windows `cargo xtask size` measured **7,023,104 → 7,024,128 bytes** twice at the final revision. The GPU maker dispatch, saved format and window callbacks added 1,024 bytes together. That is 524 bytes over this plan's allowance. D-02 applies with **95,846 bytes remaining** under the unchanged 7,119,974-byte maximum.

## Workspace and outstanding checks

`cargo test --locked --workspace --no-fail-fast -- --skip synthetic_touch_and_pen_streams_arrive_as_input_events` exited 101. The log contains **6,713 passes** (6,709 libtest and four custom), **11 failures**, one ignored `control_template` doctest and one filtered pointer-injection test. Comparing names and outcomes with 16-04 found six new passes and no other changes.

The only failing target was `surface_loss_win32`. Both the standalone run (exit 1) and workspace run passed `no_picture`, `nothing_changed`, `bad_capture` and `ten_empty_runs`. Both failed each of these cases with zero of 100 window points readable on the disconnected desktop.

- `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`
- `ten_starts` (first run), `first_frame_fails`, `delayed_animation`, `idle`, `idle_minimised`

The workspace idle counts held at (2, 2) for five seconds and the minimised counts held at (26, 3). Five ticks produced no frames while minimised. These observations do not establish correct screen pixels.

The ignored local logs use the prefix `target/16-12-`. See `results.txt`, `test.log`, `counts.log`, `surface.log`, `lib-final.log`, `table-final.log`, `build.log`, `clippy-final.log`, `clippy-linux-final.log`, `image.log`, `candidates.sha256`, `port-status.log`, `size-before.log` and `size-final.log`.

## Self-Check: CHECKPOINT

HOST-04 remains open. CI needs a readable isolated Windows desktop for the eleven screen checks and the filtered input test. The owner's display timing check remains open. No physical input, system injection, machine changes, native Linux or macOS runs, manual checks, pushes or PR operations were performed.
