---
phase: 16-shared-desktop-loop
plan: 07
subsystem: hosting
tags: [desktop, winit, win32, shutdown, restart]
requires:
  - phase: 16-06
    provides: "Common desktop entry and platform availability check"
provides:
  - "RunReport and last_run with app shutdown in ApplicationHandler::exiting"
  - "DesktopPlatform::started and optional HostConfig app_id and app_name"
affects: [16-08, 16-13, 19-07, 20, 22]
actuals:
  tasks: 2
  commits: 3
  plan_head_before: f5d0ec55b87348d4badb17db95afeb4bbdc97130
  plan_head_after: 09a6268356c59df8dba4b05b26ee8ebd5956b690
tech-stack:
  added: []
key-files:
  created:
    - crates/uno-host-winit/src/host/tests/end.rs
  modified:
    - crates/uno-host-winit/src/host.rs
    - crates/uno-host-winit/src/event_loop.rs
    - crates/uno-host-winit/src/lib.rs
    - crates/uno-host-winit/src/platform.rs
    - crates/uno-host-winit/README.md
    - crates/uno-host-win32/src/lib.rs
    - crates/uno-host-win32/src/live_tests.rs
requirements-completed: []
status: checkpoint
---

# Phase 16 plan 07 — End the app in exiting and pass its identity to the platform

Both implementation tasks are committed locally. **The Windows workspace run failed** in 11 surface scenarios on the disconnected desktop. HOST-04 and connected desktop validation remain open.

## Changes and tests

- `8ce0c3cf` introduces `RunReport { presented, error }` and `last_run()` in both host APIs. Before implementation, the three new windowless tests and the live report assertions failed to compile because the report and shutdown functions were missing. See `end-red.log` and `live-red.log`.
- `finish_run` takes the core out of its thread-local slot before joining the renderer and calling the driver. The driver drains the final posted work, then the bound window and app drop with no core borrow held. The host cancels the timer, releases the driver and publishes the report on the UI thread. The callback completes all this even when the process never returns from the event loop. A second call finds the slot empty. A factory error supplies the driver directly, before a core exists. A loop error still takes precedence over a frame error.
- `close_run` keeps the last native handle in the redraw slot until winit returns. Only then does it release that handle, call `closed` for the saved token, clear settings, uninstall services and return the loop for reuse. The existing Windows hook removal, capture release and `DestroyWindow` stay together. Phase 28 protections on abnormal thread exit and the listener inventory are unchanged.
- `2b68f7e0` adds `app_id`, `app_name` and the `started` callback. Windows inherits the empty callback from `DesktopPlatform::EMPTY`. The test wraps four callbacks in the shared Windows test table. It failed first on the missing API and then observed **two builder calls instead of one** when an app tried a nested run. The host now claims winit's single build attempt before invoking platform code. The first resume supplies the configured menu name or title, then window attributes receive the id or an empty string. The test passed with explicit values and again with defaults. See `rows-red.log`, `rows-builder-red.log` and `rows.log`.

## Mutation and lifecycle evidence

With the fallback `finish_run(None)` after `run_app_on_demand` removed, the Windows live test log reported `9 passed; 0 failed; 0 ignored; 0 measured; 45 filtered out`. All nine live tests in task 1 ran. This includes `a_run_ends_in_order`, `closed_comes_once` and `a_run_that_fails_leaves_nothing`. A failed factory still has its direct cleanup path. Restoring the fallback gave the same results. See `mutation.log` and `live-restored.log`.

The three tests in `end.rs` passed with 77 unrelated tests filtered. They check render-thread target destruction, final dispatcher work, an app destructor that borrows the empty core slot, timer cancellation once, report preservation and a real PNG from the raster target. The startup test passed alone with 54 filtered. The full host libraries include all four new tests. See `end-green.log`, `rows.log`, `winit.log` and `win32.log`.

## Windows size

| Measurement | Bytes | Change from baseline |
| --- | ---: | ---: |
| Before edits | 7,055,872 | 0 |
| First shutdown implementation | 7,057,408 | +1,536 |
| Task 1 after sharing the return path and taking the driver directly from the run | 7,056,384 | +512 |
| Task 2 with application identity and the builder guard | 7,056,896 | +1,024 |

The final executable exceeds the plan allowance by **24 bytes**. Its PE header records 512-byte file alignment. The two finished tasks each added one such increment. The cleanup simplification saved 1,024 bytes compared with the first shutdown implementation. D-02 allows this individual overage. The unchanged total cap is **7,119,974**, leaving **63,078 bytes**. See `size-before.log`, `size-shutdown.log`, `size-task1.log`, `size-after.log`, `size-final.log` and `alignment.log`.

## Local verification

Logs below and above use the prefix `target/16-07-`. The starting revision is in `target/base-16-07.txt`.

| Check | Result |
| --- | --- |
| Locked Windows workspace build | Passed, `build.log` |
| Locked strict all-target workspace Clippy | Passed on Windows and Linux x64, `clippy.log` and `clippy-linux.log` |
| Additional strict cross-target Clippy | Passed for ARM64 macOS shared host, hello and catalog, and Linux x64 hello with the window feature. See `clippy-mac.log` and `clippy-window.log`. |
| Focused locked tests | 80 shared host, 55 Win32 host including 10 live, and three Phase 28 listener tests passed. None ignored or filtered in these runs. See `winit.log`, `win32.log` and `listeners.log`. |
| Repository gates | Stub, core purity, Skia, strict XAML, template contract, corpus unknowns, XAML drift and API generator drift all passed. See `results.txt` and individual logs. |
| Change checks | Plan gate against main with 16-01, 02, 03, 04, 12, 05, 06 and 07 passed. Git detects all six renames, including host.rs at 63%. Golden trees, image policy, budget, Windows integration tests and examples, lockfile and listener guard are unchanged for this plan. See `plan.log` and `checks.log`. |
| Port status | Passed for closed phases 1 through 9 with the complete workspace log. See `port.log`. |
| Images | All 84 candidates were newer than the workspace start time and matched `16-PICTURES.sha256`. Image diff with freshness checks passed for 83 current comparisons and one stored scene. See `pictures.log`, `candidates.sha256` and `image.log`. Earlier generated outputs are preserved under `target/16-07-before-*`. |

## Workspace failures and open checks

`cargo test --locked --workspace --no-fail-fast -- --skip synthetic_touch_and_pen_streams_arrive_as_input_events` exited 101. **6,955 passed, 11 failed, one ignored and one filtered**. The 6,951 libtest passes include all four new tests. Comparing names and outcomes with `target/16-06-parent-test.log` found only those additions. The ignored doctest is in `control_template.rs` at line 13. Only the touch and pen injection test was filtered to avoid moving the desktop pointer. The invalid feature diagnostic comes from the passing test for a deliberately broken size build. See `test.log` and `counts.log`.

The standalone `surface_loss_win32` run exited 1 and the workspace reported that target as its only failure. Both runs passed `no_picture`, `nothing_changed`, `bad_capture` and `ten_empty_runs`. In both, the following scenarios failed because Windows returned zero readable points out of 100 on the disconnected desktop. See `surface.log` and `test.log`.

- `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`
- `ten_starts` (first run), `first_frame_fails`, `delayed_animation`, `idle`, `idle_minimised`

Workspace idle counts held at two frames and two wakes for five seconds. Minimised counts held at 24 frames and three wakes, with zero frames during four ticks. Both screen comparisons still failed.

Connected Windows surface validation and pointer injection remain open for this revision. The owner's 30-frame timing and mixed-scale monitor checks remain open. Cross-target checks do not exercise a native macOS termination or a Linux window. No CI or manual desktop checks were run here.

## Cleanup callback regression

A platform can attempt a nested launch while uninstalling services. On `2b68f7e0` the nested call was correctly rejected, but it overwrote the outer report and made a successful run return the busy-loop error. Commit `09a62683` saves the report across native cleanup and restores it before returning. The live regression test checks both a successful frame and an injected factory failure.

The locked Windows workspace build, strict Windows and Linux x64 workspace Clippy and all 139 focused tests passed after the fix. The suites ran 80 shared host tests, 56 Win32 host tests and three listener tests with no skips. Windows hello still measured 7,056,896 bytes. See `target/16-07-parent-` logs for `nested-red`, `nested-green`, `host`, `listeners`, `build`, `clippy`, `clippy-linux` and `size-fixed`. The workspace test counts and image comparison above describe `2b68f7e0`. CI still needs to run the unfiltered suite with the fix.

## Self-check pending connected Windows validation

All three code commits are present. The mutation was restored and the final build, host checks, static gates and picture comparisons passed. The workspace remains red on the 11 Windows failures listed above. T-16-16 remains an accepted risk because a hung graphics driver can prevent the render thread from joining.
