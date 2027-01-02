---
phase: 15-one-host-driver
fixed_at: 2027-01-01
review_path: .planning/phases/15-one-host-driver/15-REVIEW.md
iteration: 2
findings_in_scope: 12
fixed: 11
skipped: 1
status: partial
---

# Phase 15: Code Review Fix Report

**Source review:** 15-REVIEW.md (WR-01 to WR-03, IN-01 to IN-03) and 15-SECURITY.md (T-15-09, T-15-35, T-15-36, T-15-37), and the time limit of `pump` in the
browser job.
**Summary of the first round:** 11 points in scope, 10 done. IN-03 needs a new rule in the C contract and was not changed. T-15-18 was not in scope; phase 28 takes it.
**Second round:** an independent audit at `1542eb7c` found that T-15-09 and T-15-37 were not closed, and a new point, N2. They are fixed in the section "Second round" below.
The auditor has not read these fixes yet. All above that section is the first round.
**Where it was checked (first round):** in the isolated worktree of the fix, on Windows, on `5c43c180`. `2520c035` is the last commit that changes the program; `5c43c180`
after it changes a README and a list. The base is `bac3c466`.

| Finding | Commit | Status |
|---|---|---|
| WR-01 | `8f110834` | fixed |
| WR-02 | `9f2de40c` | fixed: requires human verification (a window that goes between two real screens) |
| WR-03 | `46e87894` | fixed |
| IN-01 | `f4d1af31` | fixed |
| IN-02 | `a51ccfeb` | fixed |
| IN-03 | none | not fixed, see below |
| T-15-09 | `2520c035` | only a part: the app is leaked when its thread ends without `end`, but not all tables; see the second round |
| T-15-37 | `30f4c72b` | only a part: not when the table of the timers went first; see the second round |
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

## Second round: what an independent audit found at `1542eb7c`

An independent audit read `1542eb7c` and found that the first round had missed tables, so T-15-09 and T-15-37 were called closed too early. Each claim was checked at
the code and with a test that is red at `1542eb7c`. All of them are right. **The fixes below were checked by the one who made them. The auditor has not read them yet.**

| Finding | Commit | Status |
|---|---|---|
| T-15-09, the tables that were missed | `60e764ee` | fixed, waits for the auditor |
| T-15-09, `CORE` of the Windows host | `48ad1857` | fixed, waits for the auditor |
| T-15-37, a timer that starts when the table of the timers is gone | `07dfa733` | fixed, waits for the auditor |
| N2, `drop_dead` inside of `drop_dead` | `e6e1b50b` | fixed, waits for the auditor |
| a check, so that no new table is missed | `6dd0a267`, `51b90488` | done, part of `stub-gate` |

The first four commits were split from one state that was tested as a whole. The full run is on `6dd0a267`, and no run was made on the commits between.

### T-15-09: the tables that were missed

The audit named ten: `PENDING` (images that load), `CORE`, `REGISTRY`, `COMPILED`, `INSTALLED`, `METADATA`, `EDITS`, `SYSTEM_BRUSHES`, `SYMBOL_FONT_FALLBACK` and
`FROZEN_FOREGROUND`. A search over all thread-locals found four more of the same kind: `DECODER`, `PROVIDER`, the `CACHE` of the fonts, and `SHELL` of the catalog.
`FORCE_LOADS` was changed with them, but it did not need it: its subscriptions have only weak references to their images. All fifteen have no destructor now
(`ManuallyDrop`).

**The normal end** empties all that it emptied before. New: `HostDriver::end` also lets go of the frozen foregrounds of elements that are
gone. The one of an element that lives on stays, because its text still needs the color.

**`CORE` and the render thread.** A panic in the frame callback, in the input callback or in a Rust function of a class leaves `run_with_input` before the line that
takes the core, so the destructor of `CORE` dropped the state of the app. (A panic inside an `extern "C"` function, like a handler or a tick of a timer, never comes
so far: it ends the process at once.) The drop of the core also joined the render thread. Now nobody joins it in this case: it waits for work until the process
ends. The window stays as well. The thread has pictures of the app and no object of it, and Windows ends the other threads of a process before the destructors of the last one run. The normal end
still takes the core and joins the thread.

**Red before the change.**

- `an_image_that_still_loads_ends_well` (`tests/ends.rs`, and on the main thread in `ends_main`): the process ended with `0xc0000409`.
- `a_thread_that_ends_keeps_the_default_styles`: releases [1, 1], wanted [0, 0]. `a_thread_that_ends_keeps_what_was_installed` (settings, decoder, fonts): [1, 1, 1],
  wanted [0, 0, 0].
- `a_thread_that_ends_keeps_` `the_default_of_a_property`, `the_system_brushes`, `the_symbol_font`, `a_frozen_foreground`, `the_sample_edits`: 1, wanted 0.
- `a_thread_that_ends_keeps_the_theme` and `_the_compiled_theme` (`uno-theme-fluent/tests/thread_end.rs`, the second with the feature `compiled`): 1, wanted 0.
- `a_thread_that_ends_with_a_core_drops_nothing` (`host.rs`, with a render thread that has nothing to do): 1, wanted 0.
- `a_frozen_foreground_ends_with_its_element` (`tests/host_driver.rs`): the brush still lived.
- `SHELL` and `FORCE_LOADS` have no test of their own. The gate below finds both.

### T-15-37: the timer

`DispatcherTimer::new` asks its table with `try_with`. That is the one place where all callers pass.

**Red before the change.** `an_image_that_goes_after_the_timers_ends_well`, where the table of the images lives and the one of the timers is gone: `0xc0000409`, on a
second thread and on the main thread.

### N2: `drop_dead` inside of `drop_dead`

While one `drop_dead` runs, another one on the same thread does nothing, for any table. What is dead then goes with the next call, and the end of an app makes up to
eight rounds (T-15-35). A reader never takes a dead entry for a live one.

**Red before the change.** `releases_that_leave_two_dead_entries_are_not_nested`: 50 calls deep, which is where the test stops itself; wanted 1.

### All thread-locals that can hold something of an app

350 thread-locals of `crates/*/src` and `apps/*/src` were read, without those of tests. 61 of them can hold a strong object, a boxed closure, the state of an app or a
type with a drop. 43 have no destructor, 18 keep it with a reason. The gate below finds 59 of them by itself; the other two, `REDRAW_WINDOW` and
`INSTALLED_FONT_SOURCE`, have a type of another package.

**No destructor: what is in them when the thread ends stays in memory, and no code of the app runs.**

| Crate | Thread-locals | What they can hold | Since |
|---|---|---|---|
| uno-anim | `TIMELINES`, `ANIMATIONS`, `PENDING_COMPLETED` | timelines and their targets | first round |
| uno-capi | `HANDLES` | the objects of the handles | first round or before |
| uno-element | `PENDING` (`event_manager.rs`), `DATA_CONTEXT_WAITING`, `PENDING_TRIMMED_CHANGED`, `PENDING` (phases of a list) | elements that wait for an event or for work | first round or before |
| uno-element | `LAYOUT`, `ENGINE`, `TARGETS`, `DEFAULT_LAYOUT` | elements in layout, in a transition, and the layout of a repeater | first round or before |
| uno-element | `PEERS`, `POOLS`, `SELECTED`, `ATTACHED`, `SOURCES`, `SELECTORS`, `AUTO_SUGGEST_BOXES`, `COMBO_BOXES`, `DEFAULT_FLYOUTS`, `MENUS`, `SERVICE`, `REGISTRATIONS` | peers, recycled elements, items, flyouts and tool tips of a control | first round or before |
| uno-element | `SYMBOL_FONT_FALLBACK`, `EDITS` | a font object; what the sample editor of a list keeps | this round |
| uno-host-win32 | `BOUND_WINDOW`, `DRIVER` | the window object, the driver of the run | first round |
| uno-host-win32 | `CORE` | the state and the closures of the app, its window and the render thread | this round |
| uno-imaging | `PENDING`, `FORCE_LOADS`, `DECODER` | images that load and who waits for them, subscriptions with weak references, the decoder that was installed | this round |
| uno-props | `METADATA`, `FROZEN_FOREGROUND` | defaults of properties, brushes of text | this round |
| uno-styling | `CURRENT`, `WINDOW` | the application and its window | first round |
| uno-styling | `REGISTRY`, `SYSTEM_BRUSHES`, `PROVIDER` | default styles, brushes, the settings that were installed | this round |
| uno-text | `CACHE` | the font provider that was installed | this round |
| uno-theme-fluent | `INSTALLED`, `COMPILED` | the dictionaries of the theme | this round |
| catalog | `SHELL` | the elements of the shell | this round |

**With a destructor, and safe. The reason is also in a comment at the code.**

| Thread-local | Why it is safe |
|---|---|
| `QUEUE` (`uno-capi/src/exports.rs`), `CURRENT` (`dispatcher_queue.rs`) | the queue closes for other threads. Work that waits is a function and its context, and it is not run or released |
| `SHARED_COMPOSITOR` | counts visuals and has none |
| `DELAYED` (`context_menu_processor.rs`), `FLIP_VIEWS` | timers and weak references; a timer asks for its table with `try_with` |
| `TIMER_CONTEXTS` (`item_collection_transition_provider.rs`) | only timers, as above |
| `REGISTRY` (`gesture_input.rs`), `RECOGNIZERS` (`gesture_recognizer.rs`) | recognizers, their timers and weak references, which ask with `try_with` |
| `CACHE` (`bitmap_image.rs`) | only pictures; the sources that wait are weak references |
| `STATE` (`pending_image_releases.rs`) | pictures, weak references and a timer. The waits go without their release |
| `ROOT` (`namescope/mod.rs`) | names and weak references |
| `REDRAW_WINDOW` (`uno-host-win32/src/host.rs`) | the native window. Each normal end empties it. After a panic `CORE` has the window too and is leaked, so the window stays |
| `INSTALLED_FONT_SOURCE` (`font_source.rs`) | the fonts of the system and nothing of an app |
| `HOST` (`uno-host-wasm`), `ROOT`, `PROBE`, `MARKER`, `ANIMATION` (`catalog/src/browser.rs`) | the thread of a page does not end: the package is built with `-sEXIT_RUNTIME=0` |

**The other 289** hold numbers, names, weak references, `&'static` tables or functions, and maps of these. The event loop of Windows (`LOOP`) is a `&'static`
reference too. Some hold a function with its context, like the subscriptions of `uno-capi`,
the clients of text input and the static handlers of focus. These types have no `Drop`, so nothing is called when such a table goes.

**The check.** `cargo xtask stub-gate`, which CI runs, looks at each `thread_local!` of `crates/*/src` and `apps/*/src`. When its type can reach a `Strong`, a `dyn` or
a type with a `Drop`, it has to be in a `ManuallyDrop`, or a comment above it has to say why not, after `Thread end:`. On the code of `1542eb7c` it reports 31, among
them all ten of the audit; the other 21 are the five above and 16 with a reason. A limit: it reads names and not types. It does not know the types of other
packages, and it cannot tell whether a reason is true.

### Seen and not changed

- An element that the app keeps in a thread-local of its own goes with that, in the destructor of the app. This was known from the first round.
- `register_library_generic` (`default_styles.rs`) drops the dictionary that it replaces, and `drop_cached_peer` (`framework_element_automation_peer.rs`) drops peers,
  while the table is borrowed. A release function that comes back to the same table there would panic. That is older than this phase and no case of a thread that ends.
- When a drop inside of `drop_dead` panics and the panic is caught, later calls on this thread do nothing, and dead entries stay in the tables until the process ends.

### Checks of the second round

On `6dd0a267`, in the isolated worktree of the fix, on Windows. After it only the name of a type in the gate (`51b90488`), two comments and papers changed; clippy, `stub-gate` and the tests
of the gate ran again on that.

| Check | Result |
|---|---|
| workspace tests, libtest programs | 6,683 passed, 0 failed, 1 ignored, 1 skipped (`synthetic_touch_and_pen_streams_arrive_as_input_events`, it needs the desktop). The first round had 6,664 passed |
| workspace tests, `surface_loss_win32` | **4 passed, 11 failed, so the command ended with 101.** All 11 with "only 0 of 100 points of the window were readable", the same as in the first round and as on its base: no program can read the screen in this session |
| `uno-theme-fluent` and `catalog` with the feature `compiled` | 679 passed, 0 failed, and the same 11 of `surface_loss_win32` |
| `port-status --test-log` with phases 1 to 9 closed, `stub-gate`, `core-purity`, `skia-gate` | exit 0 |
| clippy with `-D warnings`, workspace and all targets, Windows and `x86_64-unknown-linux-gnu` | failed on `6dd0a267` at one type in the new file of `xtask`; exit 0 on `51b90488` |
| clippy of the two crates with the feature `compiled` | exit 0 |
| `cargo xtask size` | 7,019,520 bytes; 7,020,544 after the first round (-1,024); limit 7,119,974 |

Not run, because a full run follows on the merged state: the pictures (`image-diff --all`), the browser package and its scenarios. In the crates that only the browser
uses, only comments changed. That no code which only the browser compiles uses a changed table in the old way was checked with a search and not with a build.

No golden, reference, tolerance or size budget changed, no expectation of a test from upstream changed, `Cargo.lock` is the same, and no crate was added. There is no
new difference from Uno: no API of WinUI behaves otherwise.

## App-owned roots and controls on 2027-01-02

The audit at `b5b273ef` closed T-15-37 and N2. For T-15-09 the executor reproduced three aborts in child processes before `5bd023ae`. The test kept a command button, a transition provider waiting for Rendering or a root with a popup alive after the corresponding thread-local tables had gone. Detaching subscriptions now tolerates a destroyed table.

The review at `a11f44b4` found two more aborts. Both the focused button and the XamlRoot.Changed release callback failed with exit code `0xc0000409` on Windows. Adding a Loaded release callback to the page exposed another abort in EventList even after the changed handler was protected. An experiment that always used the silent walk failed nine ordinary unload and edit tests and was discarded.

At `560e0c00`, a root whose leave tables are already being destroyed retains its tree. A XamlRoot that outlives the root also protects its changed handlers and popup content. Without a queue on a live thread, cleanup still releases the handlers once. The independent recheck closed T-15-09 for these paths. Apps remain responsible for the order of their own thread-local destructors when the framework is fully available.

The focused Windows run passed 163 tests in `ends` (30), `host_driver` (49), `item_transitions` (9), `loaded_order` (14), `lost_edits` (54) and `xaml_root` (7). The separate `ends_main` program passed all 16 scenarios in both initialization orders. No test was ignored in this run.

## What is left

- **`surface_loss_win32`** has to run once when the screen can be read, see the checks.
- **T-15-11** is the accepted leak. It is the whole app now, when nobody ended it, and not only its waiting events.
  After a panic in a callback of the Windows host, the window and a render thread that waits stay too, until the process ends. No decision of the owner is recorded for it.
- **T-15-36:** whether a real driver answers 0x0507 for good is not known, and the loop in Skia was not run with it.
- **T-15-18** stays open for phase 28, and **IN-03** for the C# milestone.
