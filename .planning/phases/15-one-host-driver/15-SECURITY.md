---
phase: "15"
slug: "one-host-driver"
status: open
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 1
asvs_level: 1
created: "2027-01-01"
---

# Phase 15 — Security

> Threat register, accepted risks and audit trail for the shared host driver, the reset of the graphics driver and the second start of an app in the same process.

The gsd-security-auditor wrote this register on 2027-01-01 and found 29 threats closed and 5 open. Fixes of the same day were for four of these: T-15-09 (high, it blocks), T-15-36 (medium), T-15-35 and T-15-37 (low). This paper then called all four closed. **That was too early for two of them:** an independent audit at `1542eb7c` found that T-15-09 and T-15-37 were only partly fixed, and one new point, N2, which belongs to T-15-35.

A second round of fixes came (`60e764ee`, `48ad1857`, `07dfa733`, `e6e1b50b`, `6dd0a267`). The independent auditor read it at `b5b273ef` and ran tests. **T-15-37 and N2 are closed. T-15-09 stays open and blocks, for one way that is left:** an app that keeps a button with a command in a thread-local of its own aborts the process, also after a normal end. All else of T-15-09 is fixed. 15-REVIEW-FIX.md has the red runs of the fixers and a table of all thread-locals that can hold something of an app.

It holds 38 threats now: 32 closed, 1 accepted by its plan (T-15-11, low), 3 open until the paper of plan 15-09 is written (T-15-31, T-15-32, T-15-33), 1 open that blocks (T-15-09, high), and 1 open below the blocking severity (T-15-18, low), which phase 28 takes.

## Scope and method

- The register covers all eleven plans: T-15-01 to T-15-35, and T-15-SC, which repeats in every plan. The audit added T-15-36 and T-15-37.
- The audit read `dbe4e1d3`. The base of the phase is `18665065` (origin/main and the merge base). The phase has 100 commits and changes 142 files.
- **Plan 15-09 is not built.** Its three threats of its own are open until its paper is written. They are not counted as blocking.
- **The first audit checked by reading only.** It ran no build and no test. A named test exists and checks the named thing; that it passes is a claim of the summaries. No log was read. A claim in a summary was not taken as evidence.
- **The audit at `b5b273ef`** covers T-15-09, T-15-11, T-15-35 with N2, and T-15-37 only. It ran on Windows, and all passed: `ends`, `ends_main` and `host_driver` of `uno-element`, the two tests `a_thread_that_ends_*` of `uno-host-win32`, `thread_end` of `uno-theme-fluent`, and the tests of the new check in `xtask`. It also ran the check itself on the sources of `1542eb7c` and `b5b273ef`, and a small program of its own against the crates, which is not in the repository. It did not run the whole test suite, and not the browser.
- The line numbers are those of `dbe4e1d3`, but in the rows that name `2520c035`, `6dd0a267` or `b5b273ef` they are those of that commit.
- A row is closed when the threat is stopped at the right place; the evidence names any missing clause. **A row is open when a way that the row itself names is not stopped,** also when the planned mitigation was built. This is the rule of phase 14.
- No summary has a `## Threat Flags` section. New surface without a threat ID is listed below.

**Paths:** `el` = `crates/uno-element`, `hd` = `crates/uno-element/src/host_driver.rs`, `hdt` = `crates/uno-element/tests/host_driver.rs`, `win32` = `crates/uno-host-win32`, `wasm` = `crates/uno-host-wasm`, `img` = `crates/uno-imaging/src`, `dispatch.rs` = `crates/uno-dispatch/tests/dispatch.rs`, `loss.rs` = `apps/catalog/tests/surface_loss_win32.rs`, `pump.mjs` = `tools/wasm/scenarios/pump.mjs`. All are relative to the repository.

## Trust Boundaries

| Boundary | Description | Data crossing |
|---|---|---|
| App to driver | Handlers, animations and layout of the app decide how often a frame is asked for, and they run while the driver works | Calls, posted work, timers |
| Host to driver | Times, sizes, scales and events come from the system | Numbers, events |
| Graphics driver to Windows host | The driver gives a context, function pointers and the answer about a reset | Pointers, status |
| Page to browser module | Exports that any script of the page can call | Times, scales |
| Ended app to next app | Lists, tables, messages and events of one run can live on in the next | Pointers, content, work |
| End of a thread to the core | Thread-locals are destroyed in an order that nobody sets | Handlers, images |
| Test server to network | The scenarios serve the package on the PC | Files |
| Person to public repository | The notes of the owner's checks are public | Results, names |

## Threat Register

Category: S spoofing, T tampering, R repudiation, I information disclosure, D denial of service, E elevation of privilege.

| ID | Plan | Cat. | Component | Severity | Disposition | Evidence | Status |
|---|---|---|---|---|---|---|---|
| T-15-01 | 15-01 | D | A frame that always fails | high | mitigate | `hd` 114: a pause of 16 ms that doubles up to 1 s, used by `finished` for `Later` and `Empty`. `hdt`: `a_layout_that_fails_pauses`; unit tests in `hd` check the numbers | closed |
| T-15-02 | 15-01 | D | A handler that calls the driver | medium | mitigate | All methods of `HostDriver` take `&self`, its state is in `Cell`s, and no borrow is held while the app runs. `hdt`: `a_call_from_a_handler_finds_the_driver` (click, posted work and a frame) | closed |
| T-15-03 | 15-01 | T | A time that goes back | low | mitigate | `hd` `time()` takes the later one of the queue's time and the given one; the sum of the pause saturates. Tested in `hdt` | closed |
| T-15-04 | 15-02 | D | Very long or very short timer intervals | high | mitigate | `crates/uno-host/src/lib.rs` 226, 271 and 273 use `saturating_add`; `hd` 120 leaves out `u64::MAX` as a wake; `crates/uno-dispatch/src/dispatcher_timer.rs` 77, 94 and 119 saturate and keep 1 ms between ticks. `the_longest_interval_never_fires` | closed |
| T-15-05 | 15-02 | T | A timer of the old app | medium | mitigate | `crates/uno-host/src/lib.rs` 75 and 225: one counter for the process, so no number comes twice. A queue that ends clears the current queue only when it is its own (`dispatcher_queue.rs` 99). `dispatch.rs`: `an_old_timer_stops_no_new_one` | closed |
| T-15-06 | 15-03 | D | A driver that refuses the robust context | high | mitigate | `win32/src/surfaces.rs` 259 tries the robust context and then the plain one; the version check (234) and the fall back to software stay. Unit tested. Missing clause: the session of 15-03 had OpenGL 1.1, so no real driver has answered yet | closed |
| T-15-07 | 15-03 | T | The pointer of the reset function | high | mitigate | `surfaces.rs` 283 leaves out null and the values 1, 2, 3 and -1; the four names (274) have one signature (271). It is looked up with the context current (354, 372), only for a robust context, and kept with that context. Unit tested | closed |
| T-15-08 | 15-03 | D | A driver that reports a reset for good | medium | mitigate | `win32/src/host.rs`, `next_step`: GL, GL once more, then software, with unit tests. `win32/src/render_thread.rs` 326 and 339 ask before and after the frame; `win32/tests/render_thread.rs` 560 and 572. `loss.rs`, scenario `reset_reported`, checks the attempts. Missing clause: when each reset comes after 60 good frames or more, GL is made again each time. That is a driver that works in between, not one that reports a reset for good, and the old surface goes before the new one is made, so nothing piles up | closed |
| T-15-09 | 15-10 | D | Code of the app while thread-locals are destroyed | high | mitigate | **First round,** at `2520c035`: `CURRENT` and `WINDOW` in `crates/uno-styling/src/application.rs` 100 and 105, `DRIVER` and `BOUND_WINDOW` in `win32/src/host.rs` 231 and 238, the time manager, and the tables of `el` that can have the last reference to an object are in `ManuallyDrop`, as `PENDING` in `el/src/event_manager.rs`. `el/src/live_tree.rs`: the walk of `Drop for ContentRoot` calls no code of the app. `el/tests/ends.rs` 190: seven ends in child processes, on a second thread and with `ends_main.rs` on the main thread, each with the thread-locals of the app made first and last; `a_thread_that_ends_with_a_driver_releases_nothing` (`win32/src/host.rs` 2018). **The independent audit at `1542eb7c`** found ten thread-locals that this had missed, among them the images that load, where the process aborted, and `CORE`, which a panic in a callback leaves full. **Second round,** at `6dd0a267`: these ten and five more are in `ManuallyDrop` too. All 61 thread-locals that can hold something of an app or a type with a drop are in a table in 15-REVIEW-FIX.md: 43 have no destructor, 18 keep it with a reason, and `stub-gate` (`tools/xtask/src/thread_locals.rs`) reports a new one without either. `el/tests/ends.rs`: nine ends in child processes, and a test for each other table; `crates/uno-theme-fluent/tests/thread_end.rs`; `a_thread_that_ends_with_a_core_drops_nothing` (`win32/src/host.rs` 2042). **The audit at `b5b273ef`** confirms this for all tables of the framework. **Not stopped:** an element that the app keeps in a thread-local of its own. `el/src/button.rs` 376 asks `COMMAND_SUBSCRIBERS` with `with` when a button is freed, and the process aborts. See "Open threats" | **open** |
| T-15-10 | 15-10 | E | A foreign class after its host has gone | high | mitigate | `live_tree.rs` 390 asks the nearest class with a number below `DYNAMIC_BASE`. `ends.rs` 500: `the_silent_walk_runs_no_code_of_the_app` | closed |
| T-15-11 | 15-10 | D | Memory that stays when a thread ends with events that wait | low | accept | See "Accepted risks" | accepted |
| T-15-12 | 15-04 | E | The context pointer of a handler of the ended app | high | mitigate | `hd` `clear_lists` empties every list that holds such a pointer: transitions, time manager, `Application`, `DisplayInformation`, `Clipboard`, `FocusManager`, `AccessKeyManager`, `Rendering`, live tree and `XamlRoot.Changed`. It runs twice, because a release function can add a handler. `hdt` 1092: `handlers_of_the_old_app_get_nothing` (12 kinds, and it counts the releases). The audit searched `crates/uno-*/src` for thread-locals and found none that the tables of 15-04, 15-08 and 15-11 leave out | closed |
| T-15-13 | 15-04 | D | Work that posts itself | medium | mitigate | `hd` 125 and `leave`: eight rounds at most, and a pump takes only what is due when it begins. `work_that_posts_itself_does_not_hang_the_end` | closed |
| T-15-14 | 15-11 | I | Content of the ended app in the next one | medium | mitigate | `hd` `clear_lists` and `drop_dead_owners`. `hdt`: `tables_with_dead_owners_are_empty`; `apps/catalog/tests/restart.rs` checks weak pointers and pictures over ten cycles. What stays on purpose: the clipboard buffer, the bytes of fonts, finished images in the cache. In the browser the canvas shows the last picture of the ended app until the next start | closed |
| T-15-15 | 15-04 | D | A release function that comes back into its list | medium | mitigate | Each list with release functions is taken out before it is dropped (for example `el/src/focus_manager.rs` 1046 and `drop_dead` in `hd` 130). Tested in `hdt` after line 1092 | closed |
| T-15-16 | 15-05 | D | A scale that is not finite, 0 or negative | high | mitigate | One entry, `el/src/content_root.rs` 310-317: finite, and the scale above 0. `el/tests/display_scale.rs`: `no_dpi_changed_without_a_new_scale` | closed |
| T-15-17 | 15-05 | D | The walk over a deep tree | medium | mitigate | `el/src/ui_element.rs` 681 uses a stack on the heap. `display_scale.rs` 154: 2,000 levels on 1 MiB. Missing clause: the layout itself at that depth is not covered, and the test says so | closed |
| T-15-18 | 15-05 | D | A handler that changes the scale each time | low | mitigate | The same value does nothing (`content_root.rs` 317), and each event is told once (350-363). **Not stopped:** a handler that sets another value each time. See below | **open** |
| T-15-19 | 15-06 | T | Times and scales from the page | medium | mitigate | `wasm/src/lib.rs` 82: `ms_to_ns` refuses what is not finite, negative or too large; `next` uses it (326). `backing_size` (103) is checked before anything is made (250), also for `uno_start`. Tests in `wasm/src/lib.rs` 1063-1089 and `wasm/tests/driver.rs`. Missing clause: a finite but very late time can move the clock on for good, as `uno_frame` could before the phase; a script of the page can stop the app anyway | closed |
| T-15-20 | 15-06 | D | A call of the module from inside the module | high | mitigate | `wasm/src/lib.rs` 855: the host leaves the slot before its end runs, and the end function of the app runs after that. 840: a new host is made outside the borrow. `wasm/tests/driver.rs` covers the order. Missing clauses: no test has a handler that calls back during the end; an end from inside a frame would still meet the open borrow. The audit saw no way to one: the host's services only set signals, and the exports that end the app are called by the scripts of the page between frames | closed |
| T-15-21 | 15-06 | D | Listeners and WebGL contexts over the starts | medium | mitigate | The teardown in `apps/catalog/web` takes every listener off; `wasm/src/lib.rs` 819 destroys the context. `pump.mjs`, case `restart`: the count of listeners is the same after each end (771) and the memory after start 10 is that of start 5 (796), with software and WebGL2. Missing clause: WebGL contexts are not counted directly | closed |
| T-15-22 | 15-06 | I | The test server | low | mitigate | `tools/wasm/test.mjs` 237 listens on 127.0.0.1 and 214 checks the host header; the debugging port of the browser is on 127.0.0.1 too (332) | closed |
| T-15-23 | 15-07 | D | `next` says draw and nothing is drawn | high | mitigate | `win32/src/host.rs`: each way out of `redraw` reports its result to the driver, or rests. 1860: `every_way_out_of_redraw_rests` has nine ways. `loss.rs`, `idle` and `idle_minimised`, count the wakes | closed |
| T-15-24 | 15-07 | D | A change that misses its frame | high | mitigate | Input owes a frame (`hd` `owe_frame`), and the Windows host asks `next` after each drain, input and frame. `apps/catalog/tests/missed_frames.rs` goes over all pages. Missing clause: the owner's check, which the plan also names, waits for 15-09 | closed |
| T-15-25 | 15-07 | D | A request while the core is borrowed | medium | mitigate | `win32/src/host.rs` 232-234: the driver and the window for redraws are outside the borrowed core. `a_request_from_inside_the_core_is_kept` | closed |
| T-15-26 | 15-07 | D | A wait that is too long for the system | medium | mitigate | `win32/src/host.rs`: `timer_ms` gives 1 to `i32::MAX` ms, `control_flow` uses `checked_add` and otherwise waits for an event. Unit tests 2219 and 2237 | closed |
| T-15-27 | 15-08 | E | A window procedure or timer and a core that is gone | high | mitigate | `win32/src/host.rs`, `end_run`: the render thread is joined, the driver ended, the timer killed, the hook taken off and the window destroyed before the run returns. The core is taken out first, and each entry goes through `with_core`. Unit tests in the same file. Missing clauses: no test notices when the hook is not taken off by hand (the window takes it along anyway); after a panic in a run, the next run only gives an error | closed |
| T-15-28 | 15-08 | T | An old `CloseRequested` | medium | mitigate | `win32/src/host.rs` 815 compares the `WindowId` before every window event, and late events of an old render thread are dropped. Two unit tests | closed |
| T-15-29 | 15-08 | D | Windows, threads and handles over the starts | medium | mitigate | `loss.rs` 1027 and 1052, scenarios `ten_starts` and `ten_empty_runs`: threads, windows and GDI objects after run 3 and run 10. Missing clause: other kernel handles are not counted | closed |
| T-15-30 | 15-08 | T | A window that is destroyed twice | medium | mitigate | winit 0.30.13 only posts a message to the handle when its window drops (`platform_impl/windows/window.rs` 1107-1113). `end_run` drops the last owner first and destroys the window in the same call after that, so the message goes with the window. `loss.rs` 1078 checks that no window and no such message is left | closed |
| T-15-31 | 15-09 | I | Names, folders or PC names in the owner's answers | medium | mitigate | Not built. There is no 15-OWNER-CHECKS.md | open until the paper is written, not counted |
| T-15-32 | 15-09 | R | An answer that nobody gave | medium | mitigate | Not built, as above | open until the paper is written, not counted |
| T-15-33 | 15-09 | I | The small server of the checks | low | mitigate | Not built, as above. The plan asks for 127.0.0.1 | open until the paper is written, not counted |
| T-15-34 | 15-11 | D | Images of the old app that the next one waits for | medium | mitigate | `img/asset_loader.rs` 151 (`drop_image_requests`), `img/pending_image_releases.rs` 275 (`release_waiting`) and 376: the timer counts only for its own queue. Tests in `hdt`, and `an_unfinished_load_does_not_stop_the_next_host` in `wasm/tests/driver.rs` | closed |
| T-15-35 | 15-11 | D | The rounds over the tables | low | mitigate | At `2520c035`: one pass over a table takes no more entries than it has when it begins (`hd` 132-148), and there are at most eight passes (`END_ROUNDS`, 433). What a release function still adds stays until the next use of its table. `hdt` 1643: `a_release_that_leaves_a_dead_entry_does_not_hang_the_end`. The independent audit found N2 (low): a release function that leaves two dead entries could begin the next `drop_dead` inside of the first one until the stack was used up. At `6dd0a267` the inner one does nothing (`hd` 139); `hdt` 1655: `releases_that_leave_two_dead_entries_are_not_nested`. Read and run at `b5b273ef`: the flag covers all tables. Missing clause: when a drop panics there and the panic is caught, the dead entries of this thread stay; that is a leak only | closed, with N2 |
| T-15-36 | audit | D | A graphics driver that keeps reporting a lost context | medium | mitigate | At `2520c035`: `proc_for_skia` and `get_error` in `win32/src/surfaces.rs` 325-340 give Skia a `glGetError` that answers "no error" for 0x0507; all else is as the driver gives it, and the reset status asks its own function. Tests there: `a_lost_context_is_no_error_for_skia`, and `skia_asks_for_the_errors_by_one_name`, which lets the Skia of the package ask for its functions. Missing clause: no real driver has answered like that | closed |
| T-15-37 | audit | D | An image at the end of a thread | low | mitigate | At `2520c035`: `add` in `img/pending_image_releases.rs` 138 asks with `try_with`, and nothing waits when the table is gone; the image of an app that never ended is leaked with it (T-15-09). `el/tests/ends.rs` 280 and 285. **The independent audit at `1542eb7c`** found the other order: the table of the images lives and the one of the timers is gone. Then `DispatcherTimer::new` panicked in the destructor. At `6dd0a267` it asks with `try_with` (`crates/uno-dispatch/src/dispatcher_timer.rs` 182), for all its callers. `el/tests/ends.rs` 300: `an_image_that_goes_after_the_timers_ends_well`. Read and run at `b5b273ef`: the rest of the start of a timer asks no table that can be gone | closed |
| T-15-SC | all eleven | T | Package installs | high | mitigate | `Cargo.lock`, `package.json`, `package-lock.json`, `.github` and `rust-toolchain.toml` are the same as at the base. New in `Cargo.toml` are only a crate of the workspace as dev-dependency, two features of `windows-sys` and a test target. To be looked at again after 15-09 | closed |

## Open threats

**Critical:** none.

**High (blocking):**

- **T-15-09: a button with a command in a thread-local of the app aborts the process.**
  - **What is fixed.** No thread-local of the framework is left whose destructor frees an object of an app or aborts. The auditor traced all types again, and read the reasons of those that keep a destructor in the code. What a normal end emptied before, it still empties, and now also frozen foregrounds of elements that are gone.
  - **What happens.** When a `Button` (or a class based on it) with a `Command` is freed, `detach_can_execute_changed` in `el/src/button.rs` 376 uses `COMMAND_SUBSCRIBERS.with`. An app may keep that button in its own `thread_local!`. If the app used its thread-local before the first command was set, the table is destroyed first. Then `with` panics in a destructor, and the process aborts.
  - **Tested at `b5b273ef`.** A small program did this: "thread local panicked on drop, aborting". It happens on the main thread and on a second thread, for `Button` and for `RadioButton`. **It also happens after `HostDriver::end`.** With the other order, or without a command, the program ends well. All 305 types that can be created, in their first state and without a theme, end well too.
  - **Why it is open.** This row named the way as a missing clause, but only as "goes in the destructor of the app". In fact it is the framework that aborts, and no panic and no missing end is needed. T-15-37 is low because the hosts end the app before the thread ends; that reason does not help here. To keep elements in a thread-local is usual: the catalog does it (`SHELL`, which the second round had to put in `ManuallyDrop`).
  - **What speaks for less.** The line is older than the phase, and the process is at its end anyway when the thread is the main thread. Whoever wants to rate this way lower than the row has to decide that; the audit does not.
  - **Missing.** `try_with` in `button.rs` 376, as `el/src/menu_flyout_item.rs` 512 has it for the same case, and in `remove_rendering_handler` (`el/src/composition_target.rs` 82), which the drop of an `ItemCollectionTransitionProvider` calls (from reading, not run). And a case in `el/tests/ends.rs`: a button with a command in the thread-local of the test, made first and last. The search for more such places went by names, so it can have missed one.

**Medium:** none. T-15-36 was open and is closed, see "Closed on 2027-01-01".

**Low (not blocking):**

- **T-15-18: a handler that sets another scale each time never ends.**
  - **What happens.** `set_metrics` raises its events in the same call. A handler of `XamlRoot.Changed` or `DpiChanged` that calls it with a new value starts the next call inside the first one. Nothing limits the depth, so the stack runs out and the process ends.
  - **Why open.** The row names this way and gives it to phase 28. The roadmap text of phase 28 does not name it. Only its point about handlers that call each other without end comes near, and there is no entry for it in the carry-over list.
  - **Why not more.** It needs code in the same process with a handler of that kind.
  - **Missing.** An entry for phase 28, or a limit with a test.

**Open until the paper of 15-09 is written, not counted:** T-15-31, T-15-32 and T-15-33.

## Closed on 2027-01-01

T-15-09 was in this section. It is under "Open threats" again.

- **T-15-35: the end of an app did not finish when a release function adds a dead entry each time.** It has a limit now. Before the change the test ran until its own stop at 1,000 entries. N2, which the independent audit found beside it, is closed at `b5b273ef`: see the row.
- **T-15-36 and T-15-37** are in the next section. T-15-37 was closed too early at first and is closed at `b5b273ef`.

## New threats (added by the audit)

T-15-36 and T-15-37 are closed since. The text is that of the first audit, about `dbe4e1d3`.

**T-15-36, D, medium: a graphics driver that keeps reporting a lost context can hang the window.**

- **What happens.** After a reset in the middle of a frame, a robust context may answer `glGetError` with `GL_CONTEXT_LOST` (0x0507) again and again. Skia reads the errors in a loop until there is none, so the render thread would never come back. The UI thread waits for the render thread without a limit when it detaches the surface or ends. The window then stands still and cannot be closed.
- **New in this phase.** 15-03 asks for the robust context.
- **Known, but in no threat model.** 15-03-SUMMARY (for 15-09, point 7) and 15-09-PLAN (point 3) name it. A search for `glGetError`, `0x0507` and `GL_CONTEXT_LOST` in `crates` and `apps` found nothing, and `gl_proc` in `win32/src/surfaces.rs` gives Skia the function of the driver unchanged.
- **Why medium.** It needs a real reset in the middle of a frame and a driver that answers like that. It is not known whether one does. The loop in Skia is taken from 15-03-SUMMARY; the audit did not read Skia.
- **Missing.** A `glGetError` of our own in `gl_proc` that turns 0x0507 into "no error" (the reset function still reports the loss), or a check on a real PC in 15-09 that shows it is not needed.

**T-15-37, D, low: an image at the end of a thread can abort the process.**

- **What happens.** When the last subscription of an image goes, `img/image_source.rs` 317 and 359 add an entry to the table in `img/pending_image_releases.rs`. `add` (138) and the start of the timer use `STATE.with`. When the thread ends and that table is already destroyed, `with` panics inside a destructor, and the process aborts.
- **When.** A thread that ends after a panic while a page shows an image; `deferred-items.md` names this case. From reading, an app that shows an image and was never ended is a second way. The page of `el/tests/ends.rs` has no image.
- **Not the same as T-15-09:** here no code of the app runs, the core itself asks a table that is gone. The planned mitigation does not reach it, and the phase did not change these lines of `add`.
- **Why low.** The hosts end the app in a normal call before the thread ends, so it is left for programs that are ending anyway. That is the audit's own rating; by the same measure the rest of T-15-09 would be low too.
- **Missing.** `try_with` in both functions, and an image in the page of `ends.rs`. Leaking the tree, as under T-15-09, would stop this way as well.

## New surface without a threat ID (information, no open threat)

- **Exports of the browser module:** `uno_next(f64)` and `uno_start(f64)`. Both check their number, and `uno_start` answers 0 when there is a host already.
- **New public Rust functions** that empty lists or end things (`Application::reset`, `time_manager::reset`, `Clipboard::clear_handlers`, `DisplayInformation::clear_handlers`, `release_waiting`, `drop_image_requests`) and the setting `HostConfig::activate`: for code in the same process. `crates/uno-capi` does not change.
- **New `unsafe`:** the reset function of the graphics driver (T-15-07), the calls for the scale of the display, `SetTimer`, `KillTimer` and `DestroyWindow`. The event loop and its proxy are leaked on purpose, so the pointer that the system keeps is good for the whole process.
- **An open composition** of the input method is marked as closed again when its window goes, with a test in `win32/src/ime.rs`.
- **The log** names the reset function that was found, and nothing else about the PC.
- **Tables with weak pointers:** several tables that held elements strongly now hold them weakly (resource scopes, `Page.Frame`, scroll owners, steps of bindings). That is less content that can live on.
- **Personal data:** a search of the lines that the phase adds found no user folder, no PC name, no account name and no address of a person. The address in the commit line of the plans is that of the tool. The entries of the commits carry an author, as in the whole repository.

## Notes of the audit at `b5b273ef` (information, not counted)

- **The check in `stub-gate`** (`tools/xtask/src/thread_locals.rs`) reports 31 thread-locals at `1542eb7c`, among them all ten of the independent audit, and none at `b5b273ef`. It is a good net and no proof. It reads names, so these pass by accident: a `ManuallyDrop` anywhere in the type beside a `Strong`; `Strong` under another name (`use ... as`); a struct with a bracket in its generics; `impl Drop` for a type with a path; a type of another crate with the same name; a reason that is not true. None of these is in the code today. It also does not look for the way that is left in T-15-09: framework code in a drop that uses `with` on a table with a destructor.
- **Drops while a table is borrowed** (low, older than the phase, no case of a thread that ends): `register_library_generic` (`default_styles.rs`) and `drop_cached_peer` (`framework_element_automation_peer.rs`). A release function that comes back to the same table there would panic. They need an entry in the list of carried work.

## Accepted risks

| ID | Severity | Risk | Reason | Accepted by |
|---|---|---|---|---|
| T-15-11 | low | Memory is leaked when a thread ends while events of its app still wait. Since the fix of T-15-09 that is the whole app, when nobody ended it. Since `48ad1857` also the window and a render thread that waits for work, after a panic in a callback of the Windows host; both go with the process | It happens only at the end of a thread, and an app that is ended in the normal way (15-04) leaves nothing. The leak is the price of T-15-09: without it the process could abort in this case | Plan 15-10. No decision of the owner is recorded. The audit at `b5b273ef` read the addition of `48ad1857`: it is the same risk, only wider, and no new one. It is a leak; the hosts run on the main thread, so the process ends with it |

The audit accepts no risk for the owner.

## Doubtful

- **T-15-18** is from reading the code. It was not run. For T-15-36 the loop in Skia is taken from a summary; the tests show the answer that Skia gets, and not the loop.
- **CI and the scenario `pump`.** 15-06-SUMMARY says that `pump` is not in CI. It is, and it was before the phase: `tools/wasm/scenarios/catalog.mjs` 1141 runs it in the case `ci`, without `--case`. The phase did not change that file, but it added the cases `restart` and `idle` to `pump`, so they run there too. The limit was 300 s for the whole scenario, and the summary gives about 3 minutes and 1 minute for the two new cases alone. **Since `2dfa5804` `pump` has 900 s there,** as on the PC. It is a guard against a hang and not a limit of quality. That is no threat.
- **The clock of a later start in the browser.** `uno_start` carries no time, and a new host begins at 0, while the page's clock is far on. From reading, a timer that the app starts during a later start is due at the first drain. That is a fault of behaviour at most.
- **Two high rows are closed with a check still to come in 15-09:** T-15-06 (no real graphics driver has answered the question for a robust context yet) and T-15-24 (the owner's check that no window looks frozen).

## Security Audit Trail

| Audit date | Threats total | Closed | Accepted | Open until the paper of 15-09 | Open | Run by |
|---|---|---|---|---|---|---|
| 2027-01-01, at `dbe4e1d3` | 38 | 29 | 1 (T-15-11) | 3 (T-15-31, T-15-32, T-15-33) | 5 (T-15-09 high, blocking; T-15-36 medium; T-15-18, T-15-35 and T-15-37 low) | gsd-security-auditor |
| 2027-01-01, at `2520c035` | 38 | 33 | 1 (T-15-11) | 3 (T-15-31, T-15-32, T-15-33) | 1 (T-15-18 low) | the fixer of the review (T-15-09, T-15-35, T-15-36 and T-15-37 only) |
| 2027-01-01, at `1542eb7c` | 38 | 31 | 1 (T-15-11) | 3 (T-15-31, T-15-32, T-15-33) | 3 (T-15-09 high, blocking; T-15-18 and T-15-37 low), and N2 (low) | an independent audit; entered here by the fixer |
| 2027-01-01, at `6dd0a267` | 38 | 31 | 1 (T-15-11) | 3 (T-15-31, T-15-32, T-15-33) | 3 (T-15-09 high and T-15-37 low: fixed, the auditor has not read it; T-15-18 low) | the fixer (T-15-09, T-15-37 and N2 only); no audit |
| 2027-01-01, at `b5b273ef` | 38 | 32 | 1 (T-15-11) | 3 (T-15-31, T-15-32, T-15-33) | 2 (T-15-09 high, blocking: only the button with a command in a thread-local of the app; T-15-18 low) | the independent audit (T-15-09, T-15-11, T-15-35 with N2, and T-15-37 only) |
