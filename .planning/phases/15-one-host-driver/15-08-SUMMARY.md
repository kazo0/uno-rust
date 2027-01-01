---
phase: 15-one-host-driver
plan: 08
subsystem: hosting
tags: [host-driver, windows, winit, restart, event-loop, window, catalog]

requires:
  - phase: 15-04
    provides: "HostDriver::end: Window.Closed, Unloaded, the last posted work, the queue"
  - phase: 15-07
    provides: "The Windows host on HostDriver, the slot of the driver, the live scenarios with a helper thread"
  - phase: 15-11
    provides: "shell::shutdown of the catalog, and the state that one start leaves for the next"
provides:
  - "The run functions of the Windows host can be called again in the same process, on the same thread (D-02, criterion 2 on Windows)"
  - "end_run: one function takes everything of a run away, also after an error"
  - "One clock over all runs of the process"
  - "The live scenarios ten_empty_runs and ten_starts"
affects: [15-09, 16]

actuals:
  tokens: 18413
  tasks: 2
  commits: 6
  plan_head_before: 88f7dccea2af23b0504cc9d8f26e1c9e2f0dd4f8
  plan_head_after: 53707267da67dd76e65b8a6d3e118cc18e377ddf

tech-stack:
  added: []
  patterns:
    - "One thread of the unit tests owns the event loop, and each test that opens a window runs there"
    - "A scenario may have several runs, and each has its own look at what the run left"

key-files:
  created: []
  modified:
    - apps/catalog/Cargo.toml
    - apps/catalog/tests/surface_loss_win32.rs
    - crates/uno-host-win32/README.md
    - crates/uno-host-win32/src/element_host.rs
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/src/ime.rs

key-decisions:
  - "The loop and its proxy are leaked once and wait in a slot of the thread; a run has them for itself, so a run inside a run is an error and no second user"
  - "The host calls DestroyWindow after the last Rc of the window has gone"
  - "An event of the render thread counts only while the core waits for a job"

requirements-completed: []

duration: 130 min
completed: 2027-01-01
status: complete
---

# Phase 15 Plan 08: The Windows host runs again in the same process, Summary

**A program can show its window, close it and show the next one. The catalog starts ten times in one process, and each start shows the same first page, pixel for pixel. Before, the second start ended with "EventLoop can't be recreated".**

No expectation of an upstream test changed. No golden, limit or budget changed.

**First, two numbers that do not fit the plan:**

- **The two sizes that waited are 8,192 bytes, not "at most 6,000 together".** 15-04 has 4,608 and 15-11 has 3,584 (decided there). So the limit, written down before the first change, was 3,000 + 8,192 = 11,192. `hello` grew by 8,192, which is the size of those two alone; the file grows in steps of 512 bytes, so this plan itself adds less than one step.
- **`ten_starts` takes 21 to 32 s here, not 20 s.** See "The time of ten_starts".

## Commits

| Task | Commit | What |
| --- | --- | --- |
| 1 | 25946ea0 | feat: the Windows host runs again in the same process |
| 2 | 35804519 | feat: nothing of an old run reaches the next one |
| 2 | af427630 | test: a run without a picture leaves nothing either |
| 2 | 92122887 | test: a scenario names what its helper thread found first |
| 2 | 53707267 | test: a thread left by each run is found for sure |

The sixth commit is the first version of this summary.

## How a run ends

`end_run` does it, in this order: the render thread; `HostDriver::end`; the bound window; the app; the thread timer and the slot of the driver; the driver; the last `Rc` of the window; the hook; the capture; `DestroyWindow`; the flags; the services. The same function runs after an app that could not be made and after a window without a surface. No borrow is open while code of the app runs.

**Why no window is destroyed twice and nothing is freed twice** (read in winit 0.30.13, and looked at in the test):

- The drop of a winit window does not destroy it. It posts `Winit::DestroyMsg` to the window, and only a loop would read that. So with the old host the window stayed after the run.
- `end_run` drops the last `Rc` first. Then it calls `DestroyWindow`. This runs `WM_NCDESTROY` at once. There winit takes its pointer out of the window (`GWL_USERDATA` is 0 then) and frees its data, once.
- The message that waits goes with the window. `ten_empty_runs` looks for it after each run with `PeekMessageW` and finds none. So no later window with the same handle can get it.

## What one run left for the next

| State | Now |
| --- | --- |
| The event loop, its proxy | kept on purpose; one for the process |
| The clock | kept on purpose; it goes on |
| `BOUND_WINDOW`, `REDRAW_WINDOW`, `CORE`, `DRIVER`, `DRIVER_IS_FREE`, `TIMER_ID` | empty after each run, also after an error |
| `IGNORE_SETTINGS`, the flags for settings and display | back to the start |
| `HOST_WINDOW`, `CHANGED_CAPTURE`, the services | `uninstall`; it was complete already |
| `HOOKS` and the placements of the input method | go with the window |
| **`COMPOSITION_OPEN` of ime.rs** | **was left open when a window went in the middle of a composition; then no key of the next window gave a character. Repaired.** |
| events of the old window in winit | dropped by the `WindowId` |
| the last event of the old render thread | dropped, because the new run waits for no job |
| `WAKES`, a count for tests; `ENABLE_MOUSE`, done once for a process; `touch_page::STATE` of the catalog, a weak pointer; `DM_RECORDS` of uno-element, which go with their content root | stay; they do no harm |

`host_services.rs`, `wndproc_hook.rs` and `surfaces.rs` are in the list of the plan and needed no change.

## Red runs

| Task | Test | Message on the old code |
| --- | --- | --- |
| 1 | `ten_empty_runs`, `ten_starts` | `run 1: (no window, it still exists, it will be destroyed again): (false, 1, 1)` |
| 1 | the same, without that look | `run 2: event loop: EventLoop can't be recreated` |
| 2 | `an_event_of_another_window_is_dropped` | `CloseRequested, WindowId(2) left: true right: false` |
| 2 | `a_late_event_of_the_render_thread_is_dropped` | `Presented { frame_id: 7 } left: (true, 2, 0, None) right: (false, 1, 0, None)`: a run of two frames ended after one |
| 2 | `a_run_that_fails_leaves_nothing` | `no app`: left `["services", "ignored settings"]` |
| 2 | `closed_comes_once` | left `["ignored settings"]`; the count of `Closed` was right already |
| 2 | `the_settings_of_windows_come_back` | the accent colour of the first app was still there |
| 2 | `a_window_that_goes_ends_its_open_composition` | `assertion failed: !composition_open()` |

Never red against the old code: `a_run_ends_in_order` and `a_run_on_another_thread_or_inside_of_a_run_is_an_error` (written after Task 1), ten starts in place of two (right with Task 1), and the case "no picture".

**Then one thing at a time was made wrong in `host.rs`.** 16 of 17 were found:

| Wrong | Found by |
| --- | --- |
| no `DestroyWindow` | `a_run_ends_in_order`, `a_run_that_fails_leaves_nothing`, `ten_empty_runs` |
| no `end` of the driver | the same two unit tests |
| bound window, window of the redraw, slot of the driver, loop: not put back | `a_run_that_fails_leaves_nothing` and others |
| "ignore the settings" stays | `the_settings_of_windows_come_back` and others |
| services stay; flag of the display stays; render thread last | `a_run_ends_in_order` |
| a new clock for each run; first time 0 | only `ten_empty_runs`: `run 2: the clock went back from 69350300 to 119600` |
| no look at the window; no look at the job | the two tests with that name |
| the render thread is not stopped at all | `ten_starts`, 10 of 10: `the window does not show the captured page`, in run 4 or 5 |
| a thread more stays after each run | `ten_starts`: `(threads, windows, objects of the GDI) (11, 3, 10) became (18, 3, 10)` |
| the hook is not taken off by hand | **nothing**: it takes itself off in `WM_NCDESTROY`, so the call is only the order of the plan |

The case with the render thread is probably its late event, taken for the answer to a job of the next run. I did not follow it to the end. The host waits for the thread, so it does not happen there.

## ten_starts

After each of ten starts: the page Toggles, the window compared with its capture, minimised, no frame for 100 ms, back, a frame, closed by a posted `WM_CLOSE`. The ten captures are the same file, byte for byte. Run 2 draws with an injected GL target. Run 5 opens TextInput and gives a text box the focus; run 6 begins with the first page again.

| | threads | windows of the thread | objects of the GDI |
| --- | --- | --- | --- |
| after run 3 | 7 or 8 | 3 | 10 |
| after run 10 | the same | 3 | 10 |

It ran 14 times one after the other, and 18 times with six at the same time: 32 of 32 green. With the lower limit for the threads it ran 11 times more, all green.

**The time of ten_starts.** 20.8, 24.5 and 26.1 s alone with other builds on the PC (55 to 100 % load); up to 32 s at 100 % load. Each start needs 1 to 1.5 s for its first frame in a debug build. `DwmFlush` takes about 250 ms in a session that nobody is connected to, so 100 ms of rest, as the plan has it, would end before the second frame. 350 ms is what this scenario waits. I took a second wait out of each run; a smaller window did not help. On a PC that only does this, with a person at it, it should be under 20 s, but I have not seen that.

## Checks

The checks of the workspace ran on `35804519`. After it only test code changed, and the last column of the table says what ran again on `53707267`.

| Check | Result | Again at the end |
| --- | --- | --- |
| `cargo test --workspace --no-fail-fast` without the injection test | 6640 passed, 0 failed, 1 ignored (BASE: 6632, 0, 1) | uno-host-win32: 131 of 131, with the injection test |
| `surface_loss_win32` | 15 of 15; BASE had 13 | 15 of 15 |
| the injection test alone | passes, but prints `SKIPPED: touch: InjectSyntheticPointerInput failed: Access is denied.` | |
| `cargo clippy --workspace --all-targets -- -D warnings` | one complaint about a type in a new test; repaired in af427630, then clean | clean |
| the same for x86_64-unknown-linux-gnu | clean | clean |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0 | |
| stub-gate, core-purity, skia-gate | exit 0 | |
| `image-diff --all` | `83 golden(s), 0 failed; 1 more not rendered in this run, 0 failed` | |
| Candidates against those of BASE | 84 of 84 byte for byte the same | |
| `cargo xtask size` | BASE 7,016,960, now 7,025,152: **+8,192**, limit 11,192. `max_bytes` is 7,119,974 | |
| uno-theme-fluent and catalog with `--features compiled` | 556 and 121 passed, 0 failed | |
| `run_app_on_demand` in code | only in host.rs of uno-host-win32 | |
| `git diff --stat BASE` over the golden folders, Cargo.lock, size-budget.toml, image-diff-policy.toml | empty | |

`a_real_window_types_no_letter_for_a_ctrl_key` has the same assertions and now runs on the thread that owns the loop. Two helpers of the unit tests got the new field of the core.

## Deviations from Plan

**1. `ime.rs` changed**, which is not in the list: the open composition in the table above. It is state that one run leaves for the next, so the goal asks for it.

**2. Three more files:** `README.md` of the host says how a run ends; one comment in `element_host.rs` was no longer true; `apps/catalog/Cargo.toml` turns on two more features of `windows-sys` for the test, to count threads and GDI objects. Cargo.lock did not change.

**3. The number of threads may grow by 2** between run 3 and run 10. The plan wants the same number. Windows starts and ends threads of its own, and one time a count went from 8 to 7 by itself. One thread left by each run is 7 more. Windows and GDI objects must be equal.

**4. Rest is 350 ms, not 100 ms**, and the time is over 20 s here; see above.

**5. The bound window goes before the app**, not in step 7. Its `Closed` has come by then, and nothing of the app may live longer than the app.

**6. `Resized` with the right id changes nothing in the unit test**, because the core there has no native window. So for this event the test cannot tell the two ids apart; the comparison is one line before all events.

**7. A late event is known by "no job is waiting", not by a number of the run.** That is enough, because the old thread has ended and its event is read before the first frame of the next run can start: Windows gives `WM_PAINT` only when no posted message waits.

No record in `tracking/deviations/` was needed: nothing here differs from WinUI for an app.

## For later plans

- **15-09 and 16:** call `run`, `run_with_input` or `run_application` as often as you like, always on the thread of the first call. From another thread, or from inside a run, the error is `event loop: a window runs only on the thread of the first run, and one at a time`.
- **The app drops its own state.** The catalog does it with `shell::shutdown` after each run.
- **`FrameInfo::now_ns` counts from the first run of the process**, no longer from the start of the host. An app that wants the time since its start takes the difference.
- **Unit tests of uno-host-win32 that open a window** go through `with_the_loop`.

## Not checked

- A panic inside of a run. Then the loop is not put back, and the next run gives the error above. The dist profile aborts on a panic.
- A real GPU: run 2 uses an injected target. A second run with a real OpenGL context has not run here.
- An open composition of a real input method while the window closes; the unit test sends the messages.
- The time of `ten_starts` on a PC without load and with a person at it.
- Injected touch and pen input (SKIPPED, as on BASE).

## Self-Check: PASSED

The commits exist, no process of a test is left, and each check of the plan ran with the result above. The one wish of the plan that is not met is the 20 s of `ten_starts`.
