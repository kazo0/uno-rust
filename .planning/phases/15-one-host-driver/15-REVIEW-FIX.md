---
phase: 15-one-host-driver
fixed_at: 2027-01-01
review_path: .planning/phases/15-one-host-driver/15-REVIEW.md
iteration: 1
findings_in_scope: 11
fixed: 10
skipped: 1
status: partial
---

# Phase 15: Code Review Fix Report

**Source review:** 15-REVIEW.md (WR-01 to WR-03, IN-01 to IN-03) and 15-SECURITY.md (T-15-09, T-15-35, T-15-36, T-15-37), and the time limit of `pump` in the
browser job.
**Summary:** 11 points in scope, 10 done. IN-03 needs a new rule in the C contract and was not changed. T-15-18 was not in scope; phase 28 takes it.
**Where it was checked:** in the isolated worktree of the fix, on Windows, on `5c43c180`. `2520c035` is the last commit that changes the program; `5c43c180`
after it changes a README and a list. The base is `bac3c466`.

| Finding | Commit | Status |
|---|---|---|
| WR-01 | `8f110834` | fixed |
| WR-02 | `9f2de40c` | fixed: requires human verification (a window that goes between two real screens) |
| WR-03 | `46e87894` | fixed |
| IN-01 | `f4d1af31` | fixed |
| IN-02 | `a51ccfeb` | fixed |
| IN-03 | none | not fixed, see below |
| T-15-09 | `2520c035` | fixed: the app is leaked when its thread ends without `end` |
| T-15-37 | `30f4c72b` | fixed |
| T-15-36 | `c1f8dc7f` | fixed: requires human verification (a driver that answers like that) |
| T-15-35 | `d33b7fb8` | fixed |
| CI limit of `pump` | `2dfa5804` | done, 900 s |

## Fixed issues

### WR-01: A shape that was out of the tree keeps the line width of the old display scale

`set_render` (`crates/uno-element/src/shapes/shape.rs`) is the one place where all shapes come through. It keeps the rounded line width of the last drawing and
draws again when that alone has changed.

**Red before the change.** `a_shape_out_of_the_tree_comes_back_with_the_line_of_now` (`tests/display_scale.rs`, a line and a rectangle in pixels): "pixels that
differ from a fresh page", left 337, right 0.

### WR-02: The browser page misses each second change of the scale

`watchDpr` in `surface.js` made its query for the scale of the surface, which an idle page has not taken over yet. It takes `window.devicePixelRatio` now.

**Red before the change.** `unit.each_change_of_the_scale_is_heard` in `pump --case unit`: `heard=2,1`; it is `heard=2,1.5,1` now.

### WR-03: After a failed start, a good start draws into canvases that are not in the page

The message of a failed start has a place of its own (`#uno-failure`), and the canvases stay in the page. The next good start takes the message away.
`unitStartAgain` gives one object for each id now, so it sees a canvas that is not in the page, and `restart` has the same check with the real page and both
backends.

**Red before the change.** `unit.a_failed_start_shows_the_message asked=1 role=alert message hidden=true canvas on the page=false`.

### IN-01: Empty frames that the app asks for itself do not count as faults in a row

`begin_frame` clears `owed`, so a frame that is owed at the end was asked for in this one: `finished(Empty)` counts it. The Windows host asked the same question
a second time and has only one line for it now.

**Red before the change.** `empty_frames_that_ask_for_the_next_are_faults_in_a_row` (`tests/host_driver.rs`): left `Next { draw: true, wake_at_ns: None }`, right
`Next { draw: false, wake_at_ns: Some(1016000000) }`. `empty_frames_that_the_app_asks_for_end_a_bounded_run` (`host.rs`): left 1 failure, right 2.

### IN-02: Without the pointer hook, the display information is the one of the system

The window is made known before the hook is installed.

**Red before the change.** `the_display_service_knows_the_window_without_the_hook` opens a window and refuses the hook: left 0, right the number of the window.

### T-15-09: Code of the app while the thread-locals of a thread are destroyed

The application, its window, the driver of a run, the time manager and the tables that can have the last reference to an object have no destructor now
(`ManuallyDrop`, as `PENDING` in `event_manager.rs`). So nothing of an app that was never ended is freed at the end of its thread. `HostDriver::end` and
`Application::exit` take everything out of these places as before, and the leak tests pass.

**Red before the change.** The new ends in `tests/ends.rs` run in child processes, with the thread-locals of the app made first and last. The process ended with
`0xc0000409` in `handlers_of_an_app_that_never_ended_end_well` (an element, the window and the root), `a_storyboard_that_still_runs_ends_well` and
`a_table_with_the_last_reference_ends_well`. `a_thread_that_ends_with_a_driver_releases_nothing` (`host.rs`): left 1, right 0.

### T-15-37: An image at the end of a thread can abort the process

`pending_image_releases::add` asks its table with `try_with`. When the table is gone nothing waits; the start of the timer comes after it and is not reached.

**Red before the change.** `0xc0000409` in `an_image_of_an_app_that_never_ended_ends_well` and `an_image_that_goes_after_its_table_ends_well`.

### T-15-36: A graphics driver that keeps reporting a lost context can hang the window

Skia gets a `glGetError` that answers "no error" for `GL_CONTEXT_LOST` (0x0507). All other answers and all other functions are as the driver gives them. The loss
still comes from the reset status, which asks a function of its own. The library of Skia has one name for the question, `glGetError`, and a test lets it ask.

**Red before the change.** `a_lost_context_is_no_error_for_skia`: `0x0507`, left 1287, right 0. `skia_asks_for_the_errors_by_one_name` was green at once: it guards
the next version of Skia.

### T-15-35: The rounds over the tables at the end of an app have no limit

One pass over a table takes no more entries than it has when it begins, and there are at most eight passes. What a release function still adds goes with the next
use of its table.

**Red before the change.** `a_release_that_leaves_a_dead_entry_does_not_hang_the_end`: "1000 rounds", which is where the test stops itself.

### CI: 300 s for the whole of `pump`

`pump` starts the catalog more than 20 times since this phase, so it has 900 s in the case `ci` of `tools/wasm/scenarios/catalog.mjs`. That is a guard against a
hang and not a limit of quality. The other limits are as before: `surface` took 28 s here and has 300 s. No red run: a limit has none.

## Not fixed

### IN-03: The C interface still lets a timer of an input handler count from the last pump

The change would be one line, `queue.advance(event.timestamp_ns)` before `window_input`. But the header says only "Host timestamp in nanoseconds". The queue never
goes back, so a host that gives its events another clock than `now_ns` of `uno_pump`, for example the one of the system, would have its timers run at once or its
clock far ahead. So the contract needs a new rule first, and the header is generated from it. That is a decision about the interface, and it belongs beside D-10 for
the C# milestone.

## Checks

All in the worktree of the fix. The tests, the gates and the pictures ran on `5c43c180`; clippy, the size and the browser on `2520c035`, and only a README and a
list changed after it. Tests, pictures and size of the base were measured with the same commands.

| Check | Result |
|---|---|
| `cargo clippy --workspace --all-targets -- -D warnings`, Windows and `--target x86_64-unknown-linux-gnu` | exit 0 |
| workspace tests, libtest programs | 6,664 passed, 0 failed, 1 ignored, 1 skipped; base 6,651 passed, 0 failed, 1 ignored, 1 skipped |
| workspace tests, `surface_loss_win32` (a harness of its own) | **4 passed, 11 failed, so the command ended with 101**; see below |
| skipped in both | `synthetic_touch_and_pen_streams_arrive_as_input_events`: it needs the desktop |
| `port-status --test-log`, `stub-gate`, `core-purity`, `skia-gate` | exit 0 |
| `cargo xtask image-diff --all` | exit 0; 83 references, 0 failed, 1 more not rendered, as on the base |
| the 84 pictures, byte for byte against those of the base | 0 differ |
| `cargo xtask size` | 7,020,544 bytes, base 7,025,152 (-4,608), limit 7,119,974 |
| `tools/wasm/build.ps1 -Mode Diagnostic` | exit 0, `PACKAGE_OK` |
| `pump` (headless Chrome, Diagnostic) | exit 0; 249 checks, 82 s |
| `surface` (headless Chrome, Diagnostic) | exit 0; 168 checks, 28 s |

**`surface_loss_win32` is not confirmed in full on the final commit.** Eleven scenarios failed with "only 0 of 100 points of the window were readable": the test reads
the pixels of its window from the screen. No program could read the screen then: a pixel of the screen itself gives "not valid" too. Why is not known. The session
of the desktop has been disconnected since the day before, and the test could read its window in that state in the morning.

- The code of the base, built from an export, fails now in the same 11 scenarios with the same message. It passed all 15 earlier on the same day.
- The final code passed all 15 in a scratch copy of the test that leaves out the comparison with the screen when no point is readable. `ten_starts` counted 8
  threads, 3 windows and 15 GDI objects after run 3 and after run 10. This copy is not in the repository.
- So what is open is only whether the window on the screen shows the captured page. `cargo test -p catalog --test surface_loss_win32` has to run once when
  the screen can be read.

An earlier run of `pump` failed at `post.heartbeat_responsive` (a gap of 1,938 ms) while two Rust builds ran on the same PC. An earlier build of the package stopped
because a document changed during it. Both were run again with nothing changed in the program. An earlier run of the workspace tests stopped with "memory allocation
of 1296 bytes failed" in `catalog_live_win32`. The cause was not found. It was about the time when the session was stopped, and the same program passed in the full
run above.

Not run here, because a full run follows on the merged state: the `compiled` suites, `catalog --case pairs`, and the other browser scenarios.

No golden, reference, tolerance or size budget changed, no expectation of a test from upstream changed, `Cargo.lock` is the same, and no crate was added.

**One expectation of an existing test of the port changed:** `unit.a_failed_start_shows_the_message` in `pump.mjs` wanted the message and `role=alert` on the canvas
itself. That was the fault of WR-03. It wants them beside the canvas now, and the canvas still in the page.

T-15-36 is a difference from Uno and has the record `tracking/deviations/15-36-skia-hears-no-lost-context.md`. The leak of T-15-09 has none, like the one of
`PENDING` from 15-10: no API of WinUI behaves otherwise because of it.

## What is left

- **`surface_loss_win32`** has to run once when the screen can be read, see the checks.
- **T-15-09:** a root or an element that the app keeps in a thread-local of its own goes with that, in the destructor of the app.
- **T-15-11** is the accepted leak. It is the whole app now, when nobody ended it, and not only its waiting events. No decision of the owner is recorded for it.
- **T-15-36:** whether a real driver answers 0x0507 for good is not known, and the loop in Skia was not run with it.
- **T-15-18** stays open for phase 28, and **IN-03** for the C# milestone.
