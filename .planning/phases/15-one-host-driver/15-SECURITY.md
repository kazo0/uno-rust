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

The gsd-security-auditor wrote this register on 2027-01-01. It holds 38 threats: 29 closed, 1 accepted by its plan (T-15-11, low), 3 open until the paper of plan 15-09 is written (T-15-31, T-15-32, T-15-33), 1 open at the blocking severity (T-15-09, high), and 4 open below it (T-15-36 medium; T-15-18, T-15-35 and T-15-37 low).

**T-15-09 blocks:** its planned mitigation is built, but code of the app can still run while the thread-locals of a thread are destroyed. "Open threats" says when, and what would close it.

## Scope and method

- The register covers all eleven plans: T-15-01 to T-15-35, and T-15-SC, which repeats in every plan. The audit added T-15-36 and T-15-37.
- The audit read `dbe4e1d3`. The base of the phase is `18665065` (origin/main and the merge base). The phase has 100 commits and changes 142 files.
- **Plan 15-09 is not built.** Its three threats of its own are open until its paper is written. They are not counted as blocking.
- **Checked by reading only.** The audit ran no build and no test. A named test exists and checks the named thing; that it passes is a claim of the summaries. No log was read. A claim in a summary was not taken as evidence.
- The line numbers are those of `dbe4e1d3`.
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
| T-15-09 | 15-10 | D | Code of the app while thread-locals are destroyed | high | mitigate | Built: `el/src/event_manager.rs` 95-99, `PENDING` is in `ManuallyDrop`, so it has no destructor; `el/src/live_tree.rs` 381, the walk of `Drop for ContentRoot` calls no code of the app; `el/tests/ends.rs` 243 and 248, and `ends_main.rs` for the main thread, in child processes. **Not stopped:** after the walk the elements are freed, and that calls the release functions of their handlers. See below | **open, blocking** |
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
| T-15-35 | 15-11 | D | The rounds over the tables | low | mitigate | `hd` 130-142 and the last line of `clear_lists`: a round goes on only when the one before removed something. **Not stopped:** a release function of the app that adds an entry each time. See below | **open** |
| T-15-36 | audit | D | A graphics driver that keeps reporting a lost context | medium | none planned | `gl_proc` in `win32/src/surfaces.rs` passes `glGetError` on unchanged. See "New threats" | **open** |
| T-15-37 | audit | D | An image at the end of a thread | low | none planned | `img/pending_image_releases.rs` 138 uses `STATE.with`. See "New threats" | **open** |
| T-15-SC | all eleven | T | Package installs | high | mitigate | `Cargo.lock`, `package.json`, `package-lock.json`, `.github` and `rust-toolchain.toml` are the same as at the base. New in `Cargo.toml` are only a crate of the workspace as dev-dependency, two features of `windows-sys` and a test target. To be looked at again after 15-09 | closed |

## Open threats

**Critical:** none.

**High (blocking):**

- **T-15-09: a release function of the app still runs while the thread ends.**
  - **What happens.** An app that was never ended is freed by the destructors of the thread-locals: `WINDOW` in `crates/uno-styling/src/application.rs` holds the window, and that holds the page. `Drop for ContentRoot` takes the silent way, which calls nothing of the app. But then the elements themselves go, and `Drop for EventList` (`crates/uno-props/src/events.rs` 234) calls the release function of each handler that is left. When that function uses a thread-local of the app that is already gone, it panics inside a destructor, and the process aborts.
  - **Why open.** This is the way that the row names. 15-10-SUMMARY says it too, under "A limit of the drop without a queue": "An element that is freed at the end of a thread can therefore still run such a function." 15-10 saw this abort for a release function on an event that waits, before the repair. The repair stops it for those events only, because they are leaked now.
  - **Why no test finds it.** In `ends.rs` only the element of the first scenario has a handler with a release function. The page of `an_app_that_never_ended_ends_well` has none.
  - **When, now.** Hardly ever with the hosts of this phase. The Windows host ends the app in a normal call before its run returns, also after an error (`win32/src/host.rs` 1306 and 1346), and so do the browser host and the `end` of the headless one. In the dist profile a panic aborts anyway. What is left is code that uses the core without a host that calls `end`, or a thread that unwinds after a panic.
  - **About the severity.** High is the severity of the plan. By what is left, the audit would rate it low: the process is at its end already. But the audit does not lower a planned severity to open the gate.
  - **What would close it,** one of these: (1) without a queue the drop of the root leaks the tree, as `PENDING` leaks its events, and the page of the second scenario gets a handler with a release function; (2) the plan's row is split or rated again with this reason; (3) the owner accepts what is left.

**Medium (not blocking):**

- **T-15-36: a graphics driver that keeps reporting a lost context can hang the window.** Added by the audit, see the next section.

**Low (not blocking):**

- **T-15-18: a handler that sets another scale each time never ends.**
  - **What happens.** `set_metrics` raises its events in the same call. A handler of `XamlRoot.Changed` or `DpiChanged` that calls it with a new value starts the next call inside the first one. Nothing limits the depth, so the stack runs out and the process ends.
  - **Why open.** The row names this way and gives it to phase 28. The roadmap text of phase 28 does not name it. Only its point about handlers that call each other without end comes near, and there is no entry for it in the carry-over list.
  - **Why not more.** It needs code in the same process with a handler of that kind.
  - **Missing.** An entry for phase 28, or a limit with a test.
- **T-15-35: the end of an app does not finish when a release function adds a dead entry each time.**
  - **What happens.** The loops in `drop_dead` and at the end of `clear_lists` have no limit. Entries are dropped after the borrow, and that can run a release function of the app. One that makes a new entry with a dead owner each time keeps the loop going: the window does not close, or the page stands still.
  - **Why open.** The plan says "nothing is added while they run". The code does not make sure of that, and 15-11-SUMMARY says so itself. The summary calls it accepted, but the plan says mitigate, and no decision of the owner is recorded.
  - **Why not more.** It needs an app that does this on purpose or by a strange mistake. The work at the end has a limit for the same reason (T-15-13, eight rounds).
  - **Missing.** A limit like `END_ROUNDS`, or an accepted risk.
- **T-15-37: an image at the end of a thread can abort the process.** Added by the audit, see the next section.

**Open until the paper of 15-09 is written, not counted:** T-15-31, T-15-32 and T-15-33.

## New threats (added by the audit)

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

## Accepted risks

| ID | Severity | Risk | Reason | Accepted by |
|---|---|---|---|---|
| T-15-11 | low | Memory is leaked when a thread ends while events of its app still wait | It happens only at the end of a thread, and an app that is ended in the normal way (15-04) leaves nothing. The leak is the price of T-15-09: without it the process could abort in this case | Plan 15-10. No decision of the owner is recorded |

The audit accepts no risk for the owner.

## Doubtful

- **T-15-09 as it is left, T-15-18, T-15-35, T-15-36 and T-15-37** are from reading the code. None was run.
- **CI and the scenario `pump`.** 15-06-SUMMARY says that `pump` is not in CI. It is, and it was before the phase: `tools/wasm/scenarios/catalog.mjs` 1141 runs it in the case `ci`, without `--case`. The phase did not change that file, but it added the cases `restart` and `idle` to `pump`, so they run there too. The limit is still 300 s for the whole scenario (1146), and the summary gives about 3 minutes and 1 minute for the two new cases alone. 15-09 uses 900 s on the PC. So the browser job may run out of time and fail. That is no threat.
- **The clock of a later start in the browser.** `uno_start` carries no time, and a new host begins at 0, while the page's clock is far on. From reading, a timer that the app starts during a later start is due at the first drain. That is a fault of behaviour at most.
- **Two high rows are closed with a check still to come in 15-09:** T-15-06 (no real graphics driver has answered the question for a robust context yet) and T-15-24 (the owner's check that no window looks frozen).

## Security Audit Trail

| Audit date | Threats total | Closed | Accepted | Open until the paper of 15-09 | Open | Run by |
|---|---|---|---|---|---|---|
| 2027-01-01, at `dbe4e1d3` | 38 | 29 | 1 (T-15-11) | 3 (T-15-31, T-15-32, T-15-33) | 5 (T-15-09 high, blocking; T-15-36 medium; T-15-18, T-15-35 and T-15-37 low) | gsd-security-auditor |
