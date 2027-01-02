---
phase: 16-shared-desktop-loop
plan: 03
subsystem: hosting
tags: [desktop, winit, win32, pacing, glutin]
requires:
  - phase: 16-01
    provides: "Shared render thread, platform table and phase image hashes"
  - phase: 16-02
    provides: "Shared host setup and the Windows size baseline"
provides:
  - "Display pacing through DesktopPlatform.vsync and RenderHooks"
  - "Shared software and GL surfaces, frame pacer and key mapping"
affects: [16-05, 16-09, 16-12, 17-08, 20, 22]
actuals:
  tasks: 2
  commits: 2
  plan_head_before: 8b107f6a8d417c116df93542df2ac6e5bf080c3b
  plan_head_after: cddd1e98cc68bd0237cf5525e6a76d6c421a3f8d
tech-stack:
  added: []
key-files:
  created:
    - crates/uno-host-winit/src/render_thread/tests.rs
  modified:
    - crates/uno-host-winit/src/render_thread.rs
    - crates/uno-host-winit/src/platform.rs
    - crates/uno-host-winit/src/surfaces.rs
    - crates/uno-host-winit/src/render_pacer.rs
    - crates/uno-host-winit/src/key_map.rs
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/src/platform.rs
requirements-completed: []
duration: 39 min
status: checkpoint
---

# Phase 16 plan 03 — Shared desktop surfaces and frame pacing

The Windows host supplies the display wait, WGL then EGL with the window handle, eight alpha bits and a swap interval of one. The shared render thread installs the wait before creating any target. Each pacer falls back to a 60 Hz timer after a failed wait and stops asking the display after three consecutive failures. The original three-argument `RenderThread::spawn` uses the timer. The Win32 exports, including the `key_map` module, and the constructors of `RasterTarget` and `RenderPacer` remain available.

## Local commits

| Commit | Change |
| --- | --- |
| ca0b4cf4 | Introduce the platform callbacks and GL choices in place and add three windowless render-thread tests |
| cddd1e98 | Move three whole files, re-export their existing names, update the four assigned deviation records and optimise the pixel copy in development builds |

Git detected four renames against `548c324a` with `-M50%`. The key map retained 100% similarity, surfaces 94%, render thread 93% and render pacer 70%. In the move commit itself the key map and pacer were identical and surfaces retained 99% similarity. The lockfile adds only references to the existing workspace crates `uno-gfx`, `uno-gfx-skia` and `uno-host`.

## Focused verification

Before editing, 1 shared library test, 114 Windows library tests and 18 render-thread integration tests passed. The new tests first failed to compile because the hooks and timer path were absent and the pacer directly called Windows. They now check a successful wait per frame with no timer, three failed waits followed by timer-only pacing, and isolation from the caller's display wait. The tests observe the requested timer interval without depending on wall-clock timing.

The first task used the Windows pacer source directly in the shared test module until the move removed that temporary import. The original degradation test remained unchanged. The 18 key-map, 8 surface and 1 pacer tests passed under identical names before and after the move. The final run passed 31 shared library, 87 Windows library, 3 element-host and 18 render-thread integration tests. The only call to `DwmFlush()` is in the Windows platform module.

## Build and gates

| Check | Result |
| --- | --- |
| `cargo build --locked --workspace` | Passed on Windows x64 |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | Passed natively and with `--target x86_64-unknown-linux-gnu` |
| macOS ARM64 | Strict all-target Clippy passed for `uno-host-winit`. Linux and macOS were cross-checked without running native windows. |
| xtask | Passed `stub-gate`, `core-purity`, `skia-gate`, `xaml-strict`, `xaml-check`, `template-contract --check` and `corpus-unknowns --check` |
| Port tracker | `port-status --check --test-log target/16-03-test.log` passed with closed phases 1 through 9 |
| Plan gate | Passed against main with separate lines for plans 16-01, 16-02 and 16-03 |
| Images | Preserved previous candidates separately. All 84 regenerated PNGs matched `16-PICTURES.sha256` after the workspace run. `image-diff --all` passed 83 current comparisons and the stored scene. |
| Protected paths | All three golden trees, the size budget, Win32 tests and examples, and the catalog surface-loss test match the phase base. |

Windows `cargo xtask size` measured **7,022,080 → 7,021,568 bytes** for `hello`. The 512-byte decrease is within the 1,000-byte allowance. The unchanged 7,119,974-byte limit leaves **98,406 bytes**. No D-02 exception was needed.

## Workspace verification and limits

`cargo test --locked --workspace --no-fail-fast -- --skip synthetic_touch_and_pen_streams_arrive_as_input_events` exited 101. The saved log `target/16-03-test.log` has **6,701 passes** (6,697 libtest and 4 custom), **11 failures**, one ignored `control_template` doctest and one filtered pointer-injection test. Comparing names and outcomes with `target/16-02-test.log` showed only the three added passes.

All 15 scenarios of `surface_loss_win32` ran before edits, after the first task and in the final workspace run. The same four passed each time — `no_picture`, `nothing_changed`, `bad_capture` and `ten_empty_runs`. The disconnected desktop reported `only 0 of 100 points of the window were readable` for each remaining case.

- `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`
- `ten_starts` (run 1), `first_frame_fails`, `delayed_animation`, `idle`, `idle_minimised`

## Deviations from plan

- The execution brief excluded desktop interaction and pointer injection. The live 30-frame scene activates a window by default, so it was skipped. There are no before/after display timing samples. The unit tests establish callback and timer selection only.
- A fifth deviation record, `tracking/deviations/15-36-skia-hears-no-lost-context.md`, cites the old surface path in both its file list and evidence. The original move updated the four planned file lists. The integration follow-up corrected both paths in 15-36 and the key-map evidence in 05-11. All 31 shared-host tests passed again, including the two Skia tests named in 15-36. All 84 candidate hashes matched on recheck.

## Self-Check: CHECKPOINT

Both implementation tasks are committed. A readable Windows desktop is still needed for the eleven screen checks, the input test and real display timing. HOST-04 remains open.
