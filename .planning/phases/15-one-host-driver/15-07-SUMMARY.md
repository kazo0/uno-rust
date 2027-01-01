---
phase: 15-one-host-driver
plan: 07
subsystem: hosting
tags: [host-driver, windows, idle, timer, display-scale, window, catalog]

requires:
  - phase: 15-01
    provides: "HostDriver with next, begin_frame, frame and finished"
  - phase: 15-03
    provides: "The question to the graphics driver about a reset, and HostConfig::activate"
  - phase: 15-05
    provides: "HostDriver::set_metrics, DpiChanged once and last"
provides:
  - "The Windows host on HostDriver: one function, Core::apply, turns Next into a redraw, a control flow and a timer (HOST-01)"
  - "A window at rest and a minimised window draw nothing and do not wake (HOST-02, CO-73)"
  - "One call for size and scale on Windows; display_information(0) answers for the window of the host (HOST-03)"
  - "The live scenarios first_frame_fails, delayed_animation, idle and idle_minimised"
  - "apps/catalog/tests/missed_frames.rs: each page shows each change without continuous drawing"
  - "With log_presents and GL the host names the function that tells about a reset"
affects: [15-08, 15-09, 16]

actuals:
  tokens: 32229
  tasks: 3
  commits: 10
  plan_head_before: 7e0ca8b09787fceb7a8dfe867deb0462f0c228f2
  plan_head_after: 034a1119c0a469f8ab4e0beb33c624b4a3ddd624

tech-stack:
  added: []
  patterns:
    - "A frame that is drawn because it was due is compared with a frame that is drawn anyway. Where they differ, a change did not ask for its frame"
    - "The host counts its own wakes, so that a test can say that it sleeps"

key-files:
  created:
    - apps/catalog/tests/missed_frames.rs
  modified:
    - apps/catalog/Cargo.toml
    - apps/catalog/src/main.rs
    - apps/catalog/tests/surface_loss_win32.rs
    - apps/hello/src/main.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-host-win32/README.md
    - crates/uno-host-win32/src/element_host.rs
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/src/host_services.rs
    - crates/uno-host-win32/src/key_map.rs
    - crates/uno-host-win32/src/lib.rs
    - crates/uno-host-win32/src/surfaces.rs

key-decisions:
  - "The driver lives in a slot of the thread, outside of the core, so a request that comes while the core is borrowed is kept"
  - "No request shortens a pause, neither after a failure nor after an empty frame"
  - "idle_minimised draws into a target with a pace of its own, because Windows shows only four pictures in a second in a session that nobody is connected to"

requirements-completed: []

duration: 150 min
completed: 2027-01-01
status: complete
---

# Phase 15 Plan 07: The Windows window sleeps when nothing happens, Summary

**The Windows host asks the shared driver when to draw and when to wake. An open catalog that nobody uses draws no frame and wakes itself not once in five seconds; before, it drew without pause and had a timer each second. No page of the catalog misses a change.**

No expectation of an upstream test changed. No golden, limit or budget changed, and no mark was missing in the core, so nothing had to be repaired there.

## Commits

| Step | Commit | What |
| --- | --- | --- |
| a | e02b2fe9 | test: a failed first frame and a delayed animation without continuous drawing (red) |
| b | a3aaef51 | feat: the host draws through the shared driver |
| c | 60655c96 | feat: a new size and scale reach the app together |
| d | 1d0a2793 | test: an idle window and a minimised one wake themselves not once (red) |
| e | af063e7e | feat: the catalog and hello draw only when something changes |
| f | 717ee1c6 | feat: the timer runs only when something is due |
| | 22429b8f | feat: the log of the presents names the function that reports a reset (note of 15-03) |
| | d7847e00 | test: the four scenarios that wait run at the same time |
| | 034a1119 | test: the access key, the tooltip and the theme are really there |

The tenth commit is the first version of this summary.

The scenarios of the lost surface ran after each of b, c, e and f. Those that were there before kept their entry and what they expect.

## Red runs

| Step | Test | Message |
| --- | --- | --- |
| a | `first_frame_fails` | `the frame after the empty one: not within 10 s, after 1 frames` |
| a | `delayed_animation` | `five frames of the animation: not within 10 s, after 1 frames` |
| c | `the_handler_of_dpi_changed_reads_the_window` | `["XamlRoot.Changed 2.75 640x400", "DpiChanged 96 640x400", "Resize 640x400"]`: the handler reads the scale of the system |
| c | the case with 790 pixels | with the old calculation `SizeChanged` and `XamlRoot.Changed` came three times, with the widths 715.4717407226563, 715.4716796875 and 715.4717407226563 |
| c | `event_and_metrics_have_the_same_size` | differs at a width of 202 pixels first |
| d | `idle` | `(frames, wakes) (2, 2) became (2, 7)` |
| d | `idle_minimised` | `(frames, wakes) (24, 3) became (24, 8)` |
| e | all four page tests of `missed_frames`, with the `request_frame` of `visual_sync::set` taken out | `Toggles, after a change of its opacity: a change did not ask for its frame: 8832 pixels differ`; TextInput 24039, Lists 49567, Settings 2282 |

The red runs of step c and of the timer were made by putting the old code back. Each time one thing was made wrong in the host and the tests had to find it: 10 of 10 for step b, 7 of 7 for c, 8 of 8 for f. Among them: one second at rest, no `KillTimer`, 0 as the time of now, rounded down, at most one second, a sum that does not fit the clock. Two of step f need a word. A timer that stays after the run was found only after `the_modal_loop_keeps_drawing` got one more assertion. A timer that does not pump ends the whole test program with a panic about a thread-local value, because the failed assertion leaves the core in its slot; so the run is red, but it names no test.

## The idle scenarios now

| Scenario | (frames, wakes) | 5 s later |
| --- | --- | --- |
| `idle`, software, page Toggles | (2, 2) | (2, 2) |
| `idle_minimised`, endless animation | (19, 3) | (19, 3) |

Before it was minimised, the second one drew 14 to 16 frames in a second. While it was minimised, a timer of the app ticked 4 or 5 times in 500 ms without a frame. Then the window came back with the page. `delayed_animation`: frames at 0 (the clock starts), 500, 776 ms and on.

## missed_frames

- All 11 pages of `all_pages()`, at 1, 3 and 10 s, after a click, with the caret off, in the dark theme and after a change that only marks a visual.
- Only RangeProgress never rests, for its ProgressRing and ProgressBar without an end.
- The four tests side by side take 23 to 35 s in a debug build; alone they take 8, 11, 11 and 31 s.
- `each_kind_of_change_is_drawn` goes through the list on a page of its own: pointer over, a tooltip after its delay, a press that closes it, wheel, key, caret, text, focus, an image that has loaded, key tips by Alt, an access key. It also asserts that the tooltip opened and closed and that the access key ended the key tips, and each page that the theme changed it. Posted work, a timer of the app and key tips by both have tests from 15-01. The theme is in the page tests.

This test does not say which of several ways asked for a frame: nearly all of these changes ask twice, by input or layout and by their mark. So it stays green when one of them is taken away. The change of the opacity has only its mark, and is the step that fails then.

## Checks

On `22429b8f`. After it only two test files of the catalog changed. `surface_loss_win32.rs` has its scenarios in another order (`d7847e00`) and ran twice again with all 13 green. `missed_frames.rs` has more assertions (`034a1119`) and ran again with all 6 green. Clippy of the catalog is clean on both, for Windows and Linux.

| Check | Result |
| --- | --- |
| `cargo test --workspace --no-fail-fast` without the injection test | 6384 passed, 0 failed, 1 ignored (BASE: 6362, 0, 1) |
| `surface_loss_win32` | 13 of 13; BASE had 9 |
| `catalog_live_win32` | 4 passed |
| the injection test alone, file not edited | passes, but prints `SKIPPED: touch: InjectSyntheticPointerInput failed: Access is denied.` |
| `cargo clippy --workspace --all-targets -- -D warnings`, and for x86_64-unknown-linux-gnu | clean, exit 0 |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0 |
| stub-gate, core-purity, skia-gate | exit 0 |
| `image-diff --all` | `83 golden(s), 0 failed; 1 more not rendered in this run, 0 failed` |
| Candidates against those of BASE | 84 of 84 byte for byte the same |
| `cargo xtask size` | BASE 6,973,952, now 6,976,000: **+2,048**, limit 3,000. `max_bytes` is 7,119,974 |
| uno-theme-fluent and catalog with `--features compiled` | 544 and 119 passed, 0 failed |
| `continuous: true` in the two programs, `None => 1000` in host.rs | 0 and 0 |
| `git diff --stat BASE` over the golden folders, Cargo.lock, size-budget.toml, tests of uno-host-win32 | empty |

`surface_loss_win32` takes 138 s here; the four new scenarios are about 11 s of it.

**Unit tests whose set-up changed, with the same assertions** (the fields are in the driver now): `retry_delay_grows_when_the_pixels_do_not_reach_the_window`, `empty_frames_in_a_row_end_only_a_bounded_run`, `a_presented_frame_starts_the_count_of_empty_frames_again`, `next_step_is_the_same_for_a_failed_copy_and_a_failed_job`, `a_capture_that_fails_is_no_fault_of_the_surface`, `next_step_ends_in_a_pause_when_no_surface_can_be_made`, `an_event_of_the_render_thread_waits_while_the_core_is_borrowed`, and the helper `core_without_window`. The three `retry_delay_*` tests of the function that is gone live in host_driver.rs.

## Deviations from Plan

**1. `uno-dispatch` is a dev-dependency of the catalog on Windows.** The live test posts work to the thread of the window. It is a crate of the workspace, and Cargo.lock did not change.

**2. `uno-element` gives `DisplayInformation` on** (`pub use`), so that the tests of the host can listen to `DpiChanged` without a new dependency.

**3. hello draws without pause with `--recolor-at` too**, not only with `--frames`. That run must reach its frame.

**4. `idle_minimised` has a target of its own** through `HostConfig::gl_target`, see the decision above. The limit of five frames in a second was not lowered. With the pace of Windows the scenario cannot reach five here. Run by hand like that, with a limit of three that is not in the repo, it is right as well: (6, 3), and 5 s later (6, 3). `idle` and the other two draw as the programs do.

**5. Steps more than planned in `missed_frames`:** the caret, the opacity, and the test for the kinds of change. Without the opacity the page tests stayed green when a mark asked for no frame.

**6. Two more files:** surfaces.rs for the name of the reset function, README.md for what the host does now.

**7. All four new scenarios run at the same time**, not only the two idle ones. One after the other they made the target 20 s longer, and the plan allows 12.

**8. `tests/element_host.rs` was not edited.** Its cases hold as they are; the new cases are unit tests in host.rs.

No record in `tracking/deviations/` was needed: the pauses, the timer and the order of `ScaleChanged` and `Resize` for a callback are matters of this host, and no API of WinUI behaves otherwise because of them.

## Findings

- **For the owner, before 15-09: the command there cannot show the name of the reset function.** It runs the catalog, and the catalog never sets `log_presents`. Either 15-09 uses `cargo run --release -p uno-host-win32 --example scene -- --gl --frames 5`, which prints it, or the catalog gets an option for it. This plan chose nothing.
- **In a session that nobody is connected to**, `DwmFlush` takes 250 to 264 ms, so a window drawn in software shows four frames in a second. Measured with the example `scene` and the host of BASE, and the same with the host of now. Measure nothing about speed there.
- **winit ends its wait for a message that Windows sends**, also for a change of the settings or of the display. So both are still seen at once without the timer of each second (read in winit 0.30.13).

## For later plans

- **15-08:** the driver is an `Rc<HostDriver>` in `Core`; the first `ElementHost` of the run has it too. `release_driver` at the end of the run stops the timer and empties the slot of the thread. `end` belongs before it, while the queue lives.
- **15-09:** by hand, with a person at the PC: drag and resize a window with an animation, a real change of the scale, a real GPU. And the choice under "Findings".
- **Apps that make their own snapshot** without `ElementHost` no longer get a frame after input by itself. They ask with `request_frame` or run with `continuous`; the comment of `run_with_input` says so.

## Not checked

- The modal loop of Windows with a real drag. `the_modal_loop_keeps_drawing` calls the function of the timer directly.
- `idle_minimised` as a scenario of the repo with the pace of Windows; see deviation 4 for the run by hand.
- A real change of the display scale, a real GPU, and so the line with the name of the reset function: this session has OpenGL 1.1, and the host goes to software before it.
- Injected touch and pen input (SKIPPED, as on BASE).

## Self-Check: PASSED

The new file and the nine commits named above exist, and each check of the plan was run with the result above.
