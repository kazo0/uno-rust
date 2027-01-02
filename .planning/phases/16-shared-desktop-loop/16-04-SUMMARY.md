---
phase: 16-shared-desktop-loop
plan: 04
subsystem: hosting
tags: [desktop, winit, win32, dispatcher, modal-loop]
requires:
  - phase: 16-03
    provides: "Shared surfaces, key mapping, render thread and display pacing"
provides:
  - "Per-run platform callbacks for services, hook lifetime, keys, settings, software and modal wakes"
  - "Isolated Windows window tests and nested message-loop coverage"
affects: [16-12, 16-05, 17-08, 19-07, 20, 22]
actuals:
  tasks: 2
  commits: 7
  plan_head_before: c1d9826ca4cc983e9e153be26353fea0d40d263c
  plan_head_after: fc8d6de01b6f04b5940ea6a146d64fd3da1576e0
tech-stack:
  added: []
key-files:
  created:
    - crates/uno-host-win32/src/live_tests.rs
    - crates/uno-host-win32/src/modal_timer.rs
    - crates/uno-host-win32/src/system_settings.rs
  modified:
    - crates/uno-host-winit/src/lib.rs
    - crates/uno-host-winit/src/platform.rs
    - crates/uno-host-winit/src/surfaces.rs
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/src/host_services.rs
    - crates/uno-host-win32/src/lib.rs
    - crates/uno-host-win32/src/platform.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.skia.cs.json
requirements-completed: []
duration: 33 min
status: checkpoint
---

# Phase 16 plan 04 — Windows services and modal message loops

The Win32 entry points retain their signatures. Each run selects a static `DesktopPlatform`. The window, redraw slot and software surface share an `Arc<Window>` on the UI thread. The Windows render thread receives no clone. The hook is installed after the surface attaches, outside the core borrow. The display service learns the window even when the hook fails. Teardown joins the render thread and drops the app, driver and last window reference before removing the hook, releasing capture and destroying the window. Settings keep the 100–225% range.

The driver sends the current host time and its next deadline through `arm_wake`. Only Windows installs a thread timer. The procedure calls `wake_from_system`, which counts and drains one wake when it can borrow a running core. The end of the run cancels the timer. The sole remaining `cfg(test)` in the host introduces its test module.

## Local commits

| Commit | Change |
| --- | --- |
| 6a31b9cb | Move the live tests and update the TextBox tracker path |
| f396fdef | Move the Windows settings readers |
| 1511fec8 | Share the window with Arc |
| 6d915541 | Route services, hooks, keys, settings, changes and software through the table and split the display test |
| ed1f7657 | Add the nested-loop test against the original timer |
| 5fe3c29b | Move the timer and interval cases |
| fc8d6de0 | Route modal deadlines, separate Windows timer tests from driver tests and handle reentrant wakes |

## Test locations and preserved assertions

The starting host has 47 tests. The plan counted 44 and listed six live tests. Seven actually use the real window thread. All seven moved to `live_tests.rs` with their names and assertions. The seventh exercises a failed hook and now also proves the hook is absent. The original 35 other windowless tests remain in `host.rs`, together with the four shared halves below. The Windows interval test moved intact. Comparing the two host crates against the phase base found all 137 original test declarations. A separate comparison against the plan start found all 47 original host names and all original assertion expressions. The local map is in `target/16-04-test-homes.txt`.

| Original test | Shared host | Windows |
| --- | --- | --- |
| `a_real_window_types_no_letter_for_a_ctrl_key` | | `live_tests.rs` retains all five key cases, selections, characters and modifier bits |
| `a_run_on_another_thread_or_inside_of_a_run_is_an_error` | | `live_tests.rs` checks the exact error and subsequent run |
| `a_run_that_fails_leaves_nothing` | | `live_tests.rs` checks each error, including `no surface (injected)`, cleanup and a good run |
| `the_display_service_knows_the_window_without_the_hook` | | `live_tests.rs` compares the queried number with the actual window and checks cleanup |
| `the_settings_of_windows_come_back` | | `live_tests.rs` checks the next run against the Windows provider and text size |
| `closed_comes_once` | | `live_tests.rs` checks one close with and without a button |
| `a_run_ends_in_order` | | `live_tests.rs` checks target, Unloaded, drop, return, remaining services, hook and display flag |
| `the_handler_of_dpi_changed_reads_the_window` | Test display starts without 264 DPI. Window 0x10 and resize to 1760×1100 at 2.75 produce `DpiChanged 264 640x400`. | `host_services.rs` retains the system DPI check and verifies that window zero queries the host window 0x10 and returns 264 DPI. |
| `the_timer_waits_as_long_as_nothing_is_due` | | `modal_timer.rs` keeps all eight rounding, saturation and cancellation cases. |
| `nothing_due_stops_the_timer` | The recording table receives cancellation, the 16 ms pause deadline and cancellation after frame 2. | `modal_timer.rs` checks the timer ID is zero, nonzero, then zero. |
| `the_timer_counts_from_the_clock_of_the_host` | The core starts ten seconds into the clock. The wake uses the same clock plus a 16 ms pause. One wake adds a drain. Borrowed and absent cores do no work. | `modal_timer.rs` dispatches the real timer within the original five-second limit and checks its ID and procedure. |
| `the_modal_loop_keeps_drawing` | First frame starts the animation. No draw until the 200 ms wake, then one more drain, redraw owed, another deadline for the 500 ms app timer and cancellation on release. | `modal_timer.rs` checks a nonzero ID before and after rearming, then zero after cancellation. |

## Nested loop evidence

The added `a_nested_message_loop_pumps` runs on the isolated winit thread with a nonactivating window. A thread timer enters a 500 ms message loop. The app requests 20 ms dispatcher ticks. The test requires at least three inside the loop. It observed 19 on the original code. Temporarily giving the test table the empty wake callback produced exit 101 in `target/16-04-nested-red.log`.

```text
only 0 dispatcher ticks inside the nested loop
test live_tests::a_nested_message_loop_pumps ... FAILED
```

Restoring the Windows callback produced 22 ticks and one pass in `target/16-04-nested.log`. This checks the nested pump. Manual checks and the owner's 30-frame display timing check remain open.

## Build and verification

| Check | Result |
| --- | --- |
| `cargo build --locked --workspace` | Passed on Windows x64 |
| Strict workspace Clippy, all targets | Passed on Windows and with `--target x86_64-unknown-linux-gnu`. Linux was a cross-check only. |
| Focused tests | All 87 Win32 tests passed after each initial move and the Arc change. The standalone live run passed all seven existing tests. Final libraries passed 92 Win32 and 32 shared tests, including the new nested-loop and empty-table tests. Uncaptured live logs reported a missing Fluent symbol font in the fixture package. |
| xtask | `stub-gate`, `core-purity`, `skia-gate` and `plan-gate --base main --head HEAD` passed. Plan lines covered 16-01 through 16-04. |
| Protected paths | All three golden trees, the size budget, Windows integration tests and examples and the catalog surface harness match the phase base. |
| Port tracker and rendering | `port-status --check` passed against `target/16-04-test.log` for closed phases 1 through 9. All 84 regenerated PNG hashes matched `16-PICTURES.sha256` before and after the workspace run finished. The previous set is preserved in `target/golden-candidates-before-16-04`. `image-diff --all` passed 83 current comparisons and the stored scene. |

Windows `cargo xtask size` measured **7,021,568 → 7,023,104 bytes**. The table, per-run dispatch and Windows adapters add 1,536 bytes in this build. The increase is 536 bytes above the individual allowance. D-02 permits it with **96,870 bytes remaining** under the unchanged 7,119,974-byte maximum. No package or budget changed.

## Workspace and owner follow-up

The Windows run of `cargo test --locked --workspace --no-fail-fast -- --skip synthetic_touch_and_pen_streams_arrive_as_input_events` exited 101. The log has **6,707 passes** (6,703 libtest plus four custom), **11 failures**, one ignored `control_template` doctest and one filtered pointer-injection test. Compared with the 16-03 log by test name and outcome, the only changes were four additional passing halves of split tests and the two new passes.

The only failing target was `surface_loss_win32`. Its standalone run after the platform change and its workspace run after the timer change both passed `no_picture`, `nothing_changed`, `bad_capture` and `ten_empty_runs`. Both reported `only 0 of 100 points of the window were readable` on the disconnected desktop in the following cases.

- `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`
- `ten_starts` (first run), `first_frame_fails`, `delayed_animation`, `idle`, `idle_minimised`

In the final workspace log, the idle frame and wake counts stayed at (2, 2) for five seconds. The minimised counts stayed at (25, 3) for five seconds, with five timer ticks and zero frames during the minimised tick check. The readbacks still failed. CI needs to rerun the eleven scenarios and the filtered input test on an isolated Windows runner with a readable desktop. No native Linux, macOS or manual checks were run here.

The local evidence is under `target/16-04-*`. The main logs are `16-04-test.log`, `16-04-task1-surface.log`, `16-04-live.log`, `16-04-modal.log`, `16-04-image.log`, `16-04-port-status.log`, `16-04-size-before.log` and `16-04-size-after.log`.

## Plan notes

The private platform module needed a one-line re-export in `uno-host-winit/src/lib.rs` so Windows could construct the new records. The table carries plain theme, contrast, accent, palette and text percentage values to avoid a new styling dependency. `system_settings::read` supplies the Windows provider and percentage. The host converts the values before applying its existing limits. No edit to `element_host.rs` was needed. Initial display scale, GPU creation and native window types remain for 16-12. The tracker change only corrects the live test path.

## Self-Check: CHECKPOINT

HOST-04 remains open for CI and the owner. No physical interaction, system input injection, settings changes, pushes or PR changes were made.
