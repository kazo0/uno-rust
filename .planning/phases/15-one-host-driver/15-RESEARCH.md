# Phase 15: One Host Driver - Research

**Researched:** 2026-12-31, code at `0f1d2973` (branch `phase-15/planning`; plan 14-01 is in it)
**Domain:** host loops, frame scheduling, start and end of the app, display scale, GL context loss
**Confidence:** HIGH for how the code works today and for the causes of the items; MEDIUM for the driver shape and the Windows restart; LOW for what a real GL reset does on a real driver

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### From the roadmap
- **D-01:** The three hosts use one driver and one scheduler, with the same pictures, limits and tests as before.
- **D-02:** The app can be started, hidden, resumed and ended several times in one process.
- **D-03:** A hidden or idle app draws no frame and does not wake up.
- **D-04:** A change of the display scale lays out every element again, and the app gets `DisplayInformation.DpiChanged`.
- **D-05:** The Windows host asks the graphics driver whether the GL context was reset (owner, 2026-12-30).

#### Standing
- **D-90:** No golden, reference, tolerance, policy or size budget changes. Only the owner may approve one. A plan whose fix changes a picture says so before the work starts and stops for the owner.
- **D-91:** No new crate. A plan that needs one stops and asks.
- **D-92:** WinUI's C++ is the reference for behaviour, Uno's C# the guide for hosts and edge cases. Upstream tests come with the code. Each deviation is written down in `tracking/deviations/`.
- **D-93:** A check by a person is done only by the owner, with date, device and commit.
- **D-94:** Fix the cause where all callers pass, not the one path that the item names. A bug gets a test that is red before the fix.
- **D-95:** The host contract in `.claude/CLAUDE.md` ("Hosting inside a .NET-owned loop") holds: the core never owns the loop, so a host of .NET can drive it.

### Claude's Discretion
- How the work is cut into plans, and the inner shape of the code.

### Deferred Ideas (OUT OF SCOPE)
- any host for macOS, Linux, Android or iOS, and the C# projection. The driver must fit them, and it is tested on the three hosts of today.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| HOST-01 | Windows, browser and headless run on one host driver with one frame scheduler, with the same pictures, limits and tests as before. | "The three hosts today", "Pattern 1", "Pattern 2", plans 01, 06, 07 |
| HOST-02 | A host can pause, resume, hide and end the app and start it again in the same process; a hidden or idle app draws no frames and does not wake up. (CO-63, CO-65, CO-66, CO-73, CO-161) | "Causes of the items", "What survives an end", "Pattern 3", "Idle", plans 02, 04, 06, 07, 08 |
| HOST-03 | When the display scale changes, all elements are laid out again, and the app gets `DisplayInformation.DpiChanged`. (CO-54, CO-71) | "Display scale", "Pattern 4", plan 05 |

Success criterion 6 (the GL reset) has no requirement ID. It is D-05, see "GL context reset" and plan 03.
</phase_requirements>

## How to read the labels

- **[VERIFIED: path:lines]** the file was opened for this research. Where a value matters, the quote stands beside it.
- **[READ: path:lines]** opened during this research, but only a pointer, with no quote. For names and values it counts as [ASSUMED]: open the file again before you use it.
- **[CITED: source]** documentation, or the source of a crate or upstream repo at a fixed version. WinUI is `microsoft-ui-xaml@14364e6c`, Uno is `uno@2644c82a6f`.
- **[ASSUMED]** not checked; also in the Assumptions Log.
- **(proposed)** a name that does not exist yet.

Nothing was built or run for this research. No test result here is new. Every "red test" below is a plan, not a result.

## Project Constraints (from CLAUDE.md)

- WinUI fidelity comes first. WinUI C++ is the source, Uno C# the guide. One upstream file to one Rust file. No `todo!()`.
- No new dependency and no new crate without asking (also D-91).
- Host contract: the host calls `uno_tick(now)`, `uno_render`, `uno_dispatcher_drain`; the core calls `wake` and `request_frame`. The core never owns the loop. "Never unwind across the boundary".
- Do not use `pump_app_events` or `run_app_on_demand` **as a hosting strategy**. This research uses `run_app_on_demand` only inside the Windows host, to run the one winit loop a second time. The driver does not know it. See Pitfall 6.
- Binary size is a design input: no per-type startup work, function pointers instead of stored closures, thin generics. So the driver is one plain struct and no trait.
- Conventional Commits. No push and no PR without asking. "Done" means that it builds and the tests pass.
- Work goes through GSD plans, one executor and one worktree per plan.
- `core-purity`: no crate except three may use threads or a clock. The driver lives in a core crate, so every time comes in as an argument. `[VERIFIED: tools/xtask/src/core_purity.rs:13]`: `const EXCLUDED_CRATES: [&str; 3] = ["uno-host-headless", "uno-host-win32", "uno-skia-sys"];`

## Summary

The three hosts already share the hard part: `composition_target::frame`, `frame_status` and `window_input`. What they do not share is the small layer around it: when to pump, when to draw, when to wake, how to take a size and a scale, and how to stop. Each host wrote that layer alone. So the browser asks `frame_status` and Windows does not. Windows settles up to eight times in a frame and the others do not. Nobody can end an app and start it again.

The driver is therefore small. It is one struct, `HostDriver` (proposed), in a new module of `uno-element`. It owns the dispatcher queue and the content root. It answers one question after each call: draw now, and wake me at which time. It has no thread, no clock, no trait and no surface. A loop of .NET, `Choreographer`, `CADisplayLink`, `requestAnimationFrame` and the winit loop can all call it, because all of them can bring a time and take a "next".

Most of the listed items are faults of the core, not of a host. They must be fixed in the core, because a host that uses the C interface does not pass through the driver (D-94, D-95). The repair of CO-73 has a trap: today the needless wake each second also keeps the dispatcher clock fresh. Without it, a timer that starts after a long idle time counts from an old time and fires at once. So the clock must be moved forward before input is delivered.

**Primary recommendation:** Put the causes right in the core first (dispatcher, event manager, content root). Add one struct `HostDriver` in `uno-element/src/host_driver.rs`. Move the headless host first, then the browser, then Windows, each in its own plan so that each can be reverted alone. Do the GL reset check in its own plan at the start; it touches nothing that the driver touches.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| When to draw and when to wake | Driver (`uno-element`) | Host | One rule for all hosts. The host only carries it out |
| Loop, OS timers, windows, threads | Host crate | - | The core never owns the loop (D-95) |
| Clock | Host crate | - | `core-purity`; the driver gets `now_ns` |
| Surface, present, GPU loss | Host crate | Driver knows only "ready" or "lost" | Each platform has its own surface |
| New layout after a scale change | Core (`content_root.rs`) | - | The C interface and the tests also change the scale (D-94) |
| `DpiChanged` | Core, at the same place | Host gives the values through `HostServices` | Same reason |
| Order of the end | Driver (`end`) | Core crates give small reset functions | Only the driver has both the queue and the root |
| Drops that are safe without a queue | Core | - | A host can drop things in the wrong order |
| GL reset status | Windows host, render thread | - | The question needs the current GL context |
| Rules for a hidden page | Browser script and driver | - | The browser throttles timers itself |

## Standard Stack

No new package. All parts are here already.

| Part | Version | Purpose | Source |
|------|---------|---------|--------|
| `winit` | 0.30.13 | Windows loop; `run_app_on_demand` for a second run | [CITED: winit-0.30.13/src/platform/run_on_demand.rs:70] |
| `glutin` | 0.32.3 | `with_robustness` when the context is made | [CITED: glutin-0.32.3/src/context.rs:178] |
| `windows-sys` | as in the lock file | `SetTimer`, `KillTimer` | in use in `host.rs` |

**Installation:** none.

## Package Legitimacy Audit

This phase installs no package. Removed: none. Flagged: none.

## The three hosts today

### Step by step

| Step | Headless | Windows | Browser |
|------|----------|---------|---------|
| Start | `new`: fonts, settings, factory, queue, root, size, scale, services `[VERIFIED: headless_host.rs:408-454]` | `run_with_input`: loop, queue, settings, services, app, window, render thread `[VERIFIED: host.rs:1180-1257]` | `BrowserHost::new`, content, `browser::retain` `[VERIFIED: uno-host-wasm/src/lib.rs:238-281, 822-824]` |
| Loop | the test calls it | winit | JS: `requestAnimationFrame`, `setTimeout`, message channel `[VERIFIED: apps/catalog/web/pump.js:84-138]` |
| Clock | fake, 16,666,667 ns per round | `Instant` made in each run | `performance.now()`, never backward (`advance`) |
| Drain | pump at the start of each round | `Core::pump` in `about_to_wait`, on a wake, on the thread timer `[VERIFIED: host.rs:363-379, 681-685, 836-838]` | `drain` `[VERIFIED: lib.rs:308-322]` |
| Next wake | dispatcher only | dispatcher and the retry pause | dispatcher **and** `frame_status` |
| Input | straight to `window_input` | straight to `window_input`; lost when the core is borrowed | clock forward, pump, then `window_input` `[VERIFIED: uno-host-wasm/src/input.rs:339-359]` |
| Frame | pump, one commit | commit, then up to eight rounds of pump and commit `[VERIFIED: element_host.rs:155-170]` | pump, one commit |
| Ask for the next frame | `next_wake`, layout, brush transitions | only `redraw_pending` or `continuous` `[VERIFIED: host.rs:647-649]` | `frame_status(...).again` |
| Draw | raster, clear 0 (transparent) | render thread; GL or raster; root background | same thread; WebGL or raster; root background |
| Lost surface | none | GL, GL once more, software, software after a pause (`next_step`) | WebGL, then raster in the same frame; back on `webglcontextrestored` |
| Size and scale | fixed | event `Resize` or `ScaleChanged`, and again at each frame | `ScaleChanged`, then `Resize`, then the image scale |
| Hidden | none | size 0 x 0: no commit, `window_hidden()`; goes on to wake each second | no call at all from JS; `window_hidden()` is not called |
| End | drop, queue first | render thread, hook, services, then drop of the core, queue first; the thread timer is **not** killed | `uno_teardown` drops the host, queue first |
| Start again | not possible in a clean way | second `EventLoop` is refused by winit | no export |

`headless_host.rs` is in `crates/uno-host-headless/src/`, `host.rs` and `element_host.rs` in `crates/uno-host-win32/src/`.

### What is the same, what differs by accident, what differs for a reason

| Point | Kind | What to do |
|-------|------|------------|
| Pump, `composition_target::frame`, replay | same in all | into the driver, except the replay |
| `frame_status` used only in the browser | accident | the driver asks it for all |
| Clock moved forward before input only in the browser | accident, hidden on Windows by the wake each second | the driver does it, see Pitfall 1 |
| Image scale set after the event, not before | accident | set it first |
| One event (Windows) or two (browser) for size and scale | accident | one call, `set_metrics` |
| `window_hidden()` missing in the browser | accident | `set_visible(false)` calls it |
| Nobody raises `DpiChanged` | accident | core, see "Display scale" |
| `display_information(0)` gives the scale of the system on Windows and nothing in the browser | accident | see "Display scale" |
| Queue is dropped before the root | accident | field order and `end` |
| Failed first frame is not asked for again | accident | the driver remembers an owed frame |
| Eight settle rounds on Windows only | history; pictures of captures depend on it | keep: the host gives the number (8, 0, 0) |
| Fake clock and frame counts of headless | reason: fixed pictures | keep, unchanged |
| Transparent clear in headless | reason: goldens | keep in the host |
| Render thread on Windows, none elsewhere | reason | keep in the host |
| Thread timer on Windows beside the winit loop | reason: Windows runs its own loop while a window is moved `[VERIFIED: host.rs:667-668]` | keep, but only when something is due |
| WebGL loss by event, WGL loss by error | reason | keep in the host |

### Details that a plan must know

- Windows apps are not always an `ElementHost`. `run_with_input` takes any state and a frame function that may give `None` ("nothing changed"). The examples and `surface_loss_win32.rs` use that. So the driver must also work with an empty root, and the host must go on to accept "no picture".
- `ElementHost::new` is called by tests with a queue that the test made. Its signature must stay `[VERIFIED: crates/uno-host-win32/tests/element_host.rs:81-90]`.
- Two tests fix what the events do. A `Resize` event with scale 1.5 leaves `rasterization_scale()` at 1.0 but sets the image scale to 1.5 `[VERIFIED: tests/element_host.rs:100-106]`. `apply_window_metrics` with a new scale and the same logical size raises `Changed` once `[VERIFIED: tests/element_host.rs:54-55]`. Keep both routes as they are, and add `set_metrics` beside them.
- `catalog` and `hello` run with `continuous: true` `[VERIFIED: apps/catalog/src/main.rs:153-155, apps/hello/src/main.rs:216]`. The comment in the catalog says: "redraws every presented frame, as apps/hello does; switch to dirty-driven frame requests when the core reports render invalidation to the host." The core reports it now. As long as this stays, criterion 3 cannot be true on Windows.

## Causes of the items

The item texts are quoted from `.planning/research/v1.0-CARRYOVER.md`.

### CO-63

> "A timer with a huge interval, often used for "never", fires at once in a release build and panics in a debug build."

Cause: three additions without a check in `crates/uno-host/src/lib.rs`.

```rust
self.timers.push(Timer { id, interval_ns, due_ns: self.now_ns + interval_ns, f, ctx }); // 223
t.due_ns += t.interval_ns;          // 261
t.due_ns = now + t.interval_ns;     // 263
```
`[VERIFIED: crates/uno-host/src/lib.rs:219-268]`

`DispatcherTimer::reschedule` already saturates the interval to `u64::MAX` ns `[VERIFIED: crates/uno-dispatch/src/dispatcher_timer.rs:167]`. The addition to `now_ns` then wraps. Fix: `saturating_add` at the three places.

The same value then goes on to the hosts. Check these too:
- Windows `control_flow`: `start + Duration::from_nanos(due)` `[VERIFIED: host.rs:687-693]`. 584 years after the start may be out of range for `Instant` [ASSUMED]. Use `checked_add` and `Wait` when it fails.
- Windows `arm_timer`: capped at 1000 ms today. The new cap is `i32::MAX` ms.
- Browser: safe already. `arm` in `pump.js` cuts the delay (`Math.min(Math.ceil(delay), MAX_DELAY_MS)`) and a timer that fires early arms the rest again `[VERIFIED: apps/catalog/web/pump.js:52-61, 129-138]`.
- `uno_next_wake` gives `u64::MAX` for "none" `[VERIFIED: crates/uno-capi/src/host_contract.rs:593]`. A timer that is never due now gives the same value. That is right.

### CO-65

> "Dropping an old dispatcher queue also takes away the newer one of the thread. After a second `uno_init`, `Loaded` can stop and a wrong timer can be stopped."

These are three faults.

**1. The drop does not look at whose queue it is.**
```rust
let _ = CURRENT.try_with(|c| *c.borrow_mut() = None);
```
`[VERIFIED: crates/uno-dispatch/src/dispatcher_queue.rs:89-98]`. `ThreadState` has an `id` and `Inner` has the same `id` (28, 83), but the drop does not compare them. `uno_init` works around it by dropping the old queue first `[VERIFIED: crates/uno-capi/src/exports.rs:407-409]`. The browser does not:

1. a second `start` calls `BrowserHost::new`, which makes queue B;
2. `browser::retain` puts the new host in the slot: `*slot.borrow_mut() = Some(host)`, "Replaces (and drops) a previous host" `[VERIFIED: uno-host-wasm/src/lib.rs:821-824]`;
3. the drop of host A drops queue A, and that clears `CURRENT`, which holds B;
4. each call on B now gives `DispatchError::WrongThread`, and `uno_drain` gives -2.

`host = HeadlessHost::new(...)?` on an existing variable does the same: the new value is made first, the old one is dropped after.

Fix: clear `CURRENT` only when the stored id is the own id.

**2. "A work item is queued" stays true.** `event_manager.rs` has the flag `work_queued` (91). The code says it itself: "goes stale if the thread's queue is dropped or replaced before it pumps (the item is lost with it)". `Dispatcher::drop` throws the posted work away: "Dropping the dispatcher discards pending posted work without running it." `[VERIFIED: crates/uno-host/src/lib.rs:286-291]`. After that, `schedule` returns at once (276-279) and nothing is posted again.

Fix: keep the id of the queue the item was posted to, not a `bool`. It counts as queued only when it is the id of the queue of today. That needs a small `DispatcherQueue::id()` (proposed).

**3. Timer numbers start again at 0.** `next_timer_id: 0` for each `Dispatcher` `[VERIFIED: crates/uno-host/src/lib.rs:205-212]`. A `DispatcherTimer` that lives longer than its queue still holds number 0. Its `stop` asks for the queue of today and removes number 0 there `[VERIFIED: crates/uno-dispatch/src/dispatcher_timer.rs:130-139]`. That timer belongs to someone else.

Fix: take the number from a process-wide counter, as `NEXT_QUEUE_ID` does. An old number then matches nothing.

### CO-66

> "Routed events that wait when a thread ends can make the process abort on exit. If a content root goes away after its queue, its elements stay alive."

**First sentence.** The note from phase 7 gives the chain that was seen:

1. a thread ends while the event list `PENDING` still holds a bound `TextBlock` (`queued`, `event_manager.rs:87`);
2. the destructor of the thread-local `PENDING` drops the last reference to the element;
3. the element drops its `BindingExpression`, and `BindingExpression::drop` (`binding_expression.rs:789`) removes itself from the thread-local `EXPRESSIONS`;
4. `EXPRESSIONS` was destroyed earlier, so the access panics (`AccessError`) inside a destructor, and the process aborts.

Step 4 changed later on the same day: commit `8419d46b` made the two places use `try_with` ("At thread exit the registry may already be destroyed", 712-715, 793-796). So by reading, **this exact chain no longer aborts**. That is not tested [ASSUMED]. The class of the fault stays, by two ways:
- any other `Drop` or handler release function under an element that touches a dead thread-local. `EventList::drop` calls the release function of each handler `[VERIFIED: crates/uno-props/src/events.rs:234-242]`, and that code can be anything;
- `PENDING.with(...)` itself, when a content root in another thread-local is dropped after `PENDING` (`queue_event` 250, `append_to_loaded_list` 107). The way there: the thread-local `WINDOW` of `Application` `[VERIFIED: crates/uno-styling/src/application.rs:102]` holds the window, the window holds the content root (`window.rs:180`), and `ContentRoot::drop` runs `leave`. Its guard asks only `ROOT_REGISTRY` `[VERIFIED: content_root.rs:456-464]`.

Fix: wrap `PENDING` in `ManuallyDrop`. Then std registers no destructor for it. It never drops elements at the end of a thread, and `with` can never fail. The C interface does this already, for the same reason `[VERIFIED: crates/uno-capi/src/handles.rs:59-66]`: "Wrapped in `ManuallyDrop` so std registers no destructor". What still waits is leaked when the thread ends. A clean `end` leaves nothing there.

**The first task is the red test.** A child process puts an element into the queued list whose handler release function touches a thread-local that is destroyed first, then lets the thread end. If no such test can be made red, the plan says so and does not claim a fix.

A second red test: an `Application` with a window and a page is started, the thread ends without `end`, and the exit code is 0. It guards the step for the drop in CO-161.

**Second sentence** ("its elements stay alive"). This is CO-161, part 1.

### CO-161

> "`ContentRoot::drop` does nothing when the dispatcher queue is gone, and runs handlers of the app while it is destroyed (WR-02, WR-03)."

**Part 1.** `ContentRoot::drop` calls `set_root_visual(None)` and throws the error away: `let _ = self.set_root_visual(None);`. That function gives up at once without a queue: `if !has_dispatcher() { return Err(LiveTreeError::NoDispatcherQueue); }` `[VERIFIED: content_root.rs:386-389, 456-464]`. All three hosts, and the test helper `TestRoot`, name the queue before the root in their struct `[VERIFIED: headless_host.rs:395-402, uno-host-wasm/src/lib.rs:215-218, host.rs:213-215, crates/uno-element/tests/support/mod.rs:109-112]`. Rust drops fields in that order. So the queue is always gone first, and the elements stay marked as live. They cannot enter another root later (`AlreadyLive`).

Take care: "no queue" is today also the sign that the thread is ending. The comment of `drop` says it: "With no dispatcher queue, or once thread-local destruction has begun (`ROOT_REGISTRY` is already destroyed), the element stays live because the thread is ending." (451-455). A full `leave` touches many thread-locals beside `PENDING` (access keys, tool tips, gestures, styling; review WR-03). If the drop ran it without a queue, an app that never ended could abort when its thread ends: `Application` `WINDOW` holds the window, and the window holds the root. In the core that is the only thread-local that can hold a root; the C interface keeps its roots in `ManuallyDrop`.

Fix, three steps:
- **An explicit call** `set_root_visual(None)` must not need a queue. Only attaching needs one. The tests that fix `NoDispatcherQueue` all attach or change children `[VERIFIED: crates/uno-element/tests/loaded_order.rs:349-400]`, so they stay green. `Unloaded` then waits in `PENDING` for the next queue.
- **The drop** without a queue does a silent walk only: take `IN_LIVE_TREE` off the element and everything below it. No event, no code of the app, no thread-local. The elements can then enter another root. The walk reads the children through the class tables (`children_of`); check that no `for_each_child` uses a thread-local [ASSUMED].
- Root before queue in the driver, and in `TestRoot`. So the normal way has a queue.

**Part 2.** With a live queue, the drop runs `leave`. That can run code of the app at once: a pending edit is written (`on_leave`), captures are released, focus leaves. `Unloaded` itself is only queued.

Fix: the hosts call `end()`. It leaves the tree while everything is alive, in a normal call and not in a destructor. The drop stays as a safety net. Do not remove it: `loaded_order.rs:318-347` tests that a dropped root leaves the tree.

### CO-73

> "The Win32 host wakes up every second although nothing happens."

```rust
Some(due) => (due.saturating_sub(now) / 1_000_000).clamp(1, 1000) as u32,
None => 1000,
```
`[VERIFIED: host.rs:669-679]`

`None` arms a timer of one second. A timer that is due in ten minutes also wakes each second. Fix: with `None`, `KillTimer` and set `TIMER_ID` to 0. Else wait the real time, at most `i32::MAX` ms. Windows itself clamps to `USER_TIMER_MAXIMUM` (0x7FFFFFFF) [CITED: learn.microsoft.com/windows/win32/api/winuser/nf-winuser-settimer].

Read Pitfall 1 before this fix.

### The two points that phase 12 left

- **A failed first frame in a run that does not draw continuously.** `empty_frame` returns early: `if !(pending || self.config.continuous) || self.retry_at_ns.is_some() { return false; }` `[VERIFIED: host.rs:584-597]`. The app gave no picture because of an error, but the host reads it as "nothing changed". No picture was ever shown, so the window stays blank. Fix: the driver keeps "a frame is owed" until one was presented. The scenario `nothing_changed` in `surface_loss_win32.rs` must stay green: there the app gave a picture before.
- **`abandon` on a context that the driver lost.** See "GL context reset".

## What survives an end

The core keeps its state in thread-locals. An end that only drops the host leaves all of them. Most need no work.

**The final pump clears the "scheduled" flags.** Each of these flags is set back by its own work item, and the item sits in the queue. So `end` leaves the tree while the queue is alive and then pumps, at most eight times, as long as `next_wake() == Some(0)`. That runs all lanes (high, normal, low, idle) and clears: `event_manager` `work_queued`, `modern_collection_base_panel_container_content_changing.rs:120` `SCHEDULED`, `direct_manipulation.rs:199` `NOTIFY_QUEUED`, `text_block.rs:914` `PENDING_TRIMMED_CHANGED`, `uno-imaging/src/ms_appdata.rs:126` `COMPLETIONS`, `uno-host-wasm/src/assets.rs:221` `POSTED` `[READ]`. No reset function for them.

**Must be cleared by hand.** Two kinds only.

| Kind | State | Why |
|------|-------|-----|
| Holds a raw `ctx` of the old app | `DPI_CHANGED`, `ORIENTATION_CHANGED` `[VERIFIED: uno-appmodel/src/display_information.rs:31-34]`; `CONTENT_CHANGED` `[READ: uno-appmodel/src/clipboard.rs:23]`; `UNHANDLED_HANDLERS` `[VERIFIED: uno-styling/src/application.rs:104]`; `RENDERING_HANDLERS` `[READ: composition_target.rs:55]` | The next app raises the event and the handler of the dead app gets a pointer that may be freed |
| Same | `PHASED_WORK` `[READ: composition_target.rs:58]` | runs in the next frame |
| Holds elements or keeps frames coming | `TIMELINES`, `ANIMATIONS`, `NEXT_FRAME_NS` `[VERIFIED: uno-anim/src/time_manager.rs:38-47]`; `PENDING_COMPLETED` `[READ: uno-anim/src/timeline.rs:745]`; `BACKGROUND_TRANSITIONS` `[READ: simple_transitions.rs:474]`; `TARGETS` `[READ: transition_target.rs:49]`; `DATA_CONTEXT_WAITING` `[READ: live_tree.rs:81]` | An animation of the old app would ask the new one for frames |
| Same | `Application` `CURRENT` and `WINDOW` `[VERIFIED: uno-styling/src/application.rs:98-102]` | keep the window and so the tree. `Application::exit` takes only `WINDOW` (223-229) |
| Flags of the last frame | `FRAME_REQUESTED` `[VERIFIED: uno-props/src/visual_sync.rs:50-54]`; `WINDOW_HIDDEN` `[READ: image.rs:191]` | a new start must not begin with "hidden" |

So the crates need these functions (proposed), each one a few lines: `uno_anim::time_manager::reset()`, `uno_styling::Application::reset()`, `uno_appmodel::reset_handlers()`, and one private function in `uno-element` that calls them and clears its own four or five lists. No registry of reset functions: a few direct calls are enough.

**State of the app is the app's work.** The driver cannot reach the thread-locals of an app. The catalog has two: `SHELL` `[READ: apps/catalog/src/shell.rs:40]`, which holds elements, and the chosen settings `[READ: apps/catalog/src/settings.rs:90]`. Add `shell::shutdown()` (proposed) to the catalog. Plan 06 calls it from the teardown of the browser, plan 08 after `run_with_input` returns. The headless test of plan 04 uses a page of its own, not the catalog, so it needs nothing.

**Weak lists** (`THEME_ROOTS`, `LINKS`, `ANIMATED`, `DIALOGS`, `OPEN_DIALOGS` and others) clean themselves when the elements go. `PEERS` holds strong peers beside weak elements `[READ: framework_element_automation_peer.rs:133]`; look at it in plan 04.

**Must be kept.** Type tables, style registries and their `..._STYLE_REGISTERED` flags (the pair must stay together), the compiled theme dictionaries (`install()` of the Fluent theme gives the cached one, and the new `Application` merges it again), fonts, the image cache, the settings of the app data, and `pages.rs:62` `INSTALLED` of the catalog.

**The clock.** The Windows host makes a new `Instant` in each run. Times that are kept anywhere then lie in the future of the second run. Cheapest: take the start time once per process (`static OnceLock<Instant>`), so that the clock of the second run goes on. The browser clock does that already. The headless clock starts at 0 for each host; the goldens need that, and the reset above covers it.

**How to find what this list misses.** The ten-cycle test counts, after each `end`, the live elements that a weak pointer still reaches (root visual, a bound `TextBlock`, the window), and compares the picture of cycle 10 with cycle 1. A forgotten list shows up as a live weak pointer. A forgotten flag shows up as a picture or as a frame that never goes idle.

## Idle

What wakes a host without need today:

| Source | Host | Cause | Fix |
|--------|------|-------|-----|
| Thread timer each second | Windows | CO-73 | kill it when nothing is due |
| `continuous: true` | catalog and hello on Windows | the core could not report changes when it was written | `continuous: options.max_frames.is_some()` |
| `CADisplayLink`-style loop | none today | - | the driver never says "draw" without a reason |
| Endless animation off the tree | all | already suspended: "A paused, filling or suspended storyboard requests nothing, so an idle tree stays idle" `[VERIFIED: uno-anim/src/time_manager.rs:155-164]` | none |
| Animation on the tree while hidden | Windows | the pump goes on, and `frame_status().again` would now be true for good | hidden: `draw` is false |
| Caret of a focused text box | all | a real timer, 530 ms `[READ: text_box.rs:175]`; stops when the window loses the focus | keep. An app with a blinking caret is not idle |
| `host.recheck` with time 0 | browser | not a needless wake, but a late one; see below | ask with the real time |
| Endless `Rendering` handler | all | the app asked for it | keep |

**`frame_status` is not a callback.** A changed visual sets a flag in the thread and calls nobody: `pub fn request_frame() { FRAME_REQUESTED.set(true); }` `[VERIFIED: uno-props/src/visual_sync.rs:56-59]`. So a host that does not draw all the time must **ask** after each drain and each input. That is why the driver gives a `Next` after each call.

**`recheck`.** After a call that may have posted work, the page calls `Module._uno_drain(0)`. "Time 0 is clamped to the host's last clock, so nothing becomes due inside the foreign turn" `[VERIFIED: apps/catalog/web/pump.js:81-89]`. The returned delay is therefore measured from the last call that brought a time, not from now. Example: a timer is due in 10 minutes. After 9 minutes a resize or a finished download calls `recheck`. The page gets "10 minutes" and arms the timer again, so it comes 9 minutes late. Input is not hit, because it brings the time. By reading, not run. The driver has `next(now)`, which computes and runs nothing. The page can then pass the real time.

**Proof for each host** (criterion 3):

| Host | Proof |
|------|-------|
| Headless | After `run_until_idle`: `driver.next(now)` is empty. Move the fake clock on by 5 s: still empty, no call of the wake callback, frame count unchanged. The same after `set_visible(false)` with an endless animation on the page |
| Windows | Child process, as in `surface_loss_win32.rs`. Real window. When the first frames are done, a helper thread waits 5 s and then posts `WM_CLOSE`. Compare counters that the host keeps itself: frames, timer calls, `ResumeTimeReached` and `Poll` turns, own wake messages. Do **not** count all pumps: a mouse over the window makes messages that are no fault. The same with the window minimised |
| Browser | New case in `tools/wasm/scenarios/pump.mjs` or `catalog.mjs`: `unoHost.timer === 0`, and over 5 s no change of `turns`, `drains`, `frames`, and no `requestAnimationFrame`. The case `deadline.idle_500ms_no_work` is the model `[VERIFIED: pump.mjs:525-535]`. The same with a hidden page |

All three need the same two counters in the driver, `frames` and `drains`.

## Display scale

**Where a scale comes in.** Four ways, and all end in `ContentRoot::set_rasterization_scale`: the constructor of each host, `apply_window_metrics` on Windows, `window_input(ScaleChanged)` (`input_manager.rs:388-391`), and `uno-capi/src/host_contract.rs:671`.

**Cause of CO-54.** The function marks all visuals but measures only the root:

```rust
for root in self.root_visual().into_iter().chain(self.state.popup_root())
    .chain(crate::popup_root::open_popup_children(self)) {
    uno_props::visual_sync::mark_force(&root);
}
if let Some(root) = self.root_visual() {
    UIElement::invalidate_measure(&root);
}
self.xaml_root().raise_changed();
```
`[VERIFIED: content_root.rs:275-296, shortened]`

A child with the same available size and no dirty flag is not measured again. Its desired size and position keep the rounding of the old scale. Nothing in the popup layer is measured at all.

**What WinUI does.** "When zoom scaled is changed, we need to re-measure every elements in the visual tree because of layout rounding." It then calls `pVisualRoot->RecursiveInvalidateMeasure()`, but not for the first frame [CITED: microsoft-ui-xaml@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp:6070-6113]. The function invalidates the element and walks to all children [CITED: .../core/core/elements/uielement.cpp:3530-3547]. `TextBlock` and `RichTextBlock` override it and also drop their text layout [CITED: .../TextBlock/TextBlock.cpp:258]. The comment there tells what goes wrong without it: a clip that cuts six pixels off a text.

**What Uno does.** It raises the change and does not measure again. So WinUI is the guide here (D-92).

**Fix.** Port the walk as `UIElement::recursive_invalidate_measure` (proposed). Start at the root visual, the popup root and the children of open popups. Write it with a stack, not recursive, like `invalidate_text_scale_in` `[VERIFIED: text_block.rs:182-215]`; plan 28-05 cares about the depth of trees. A `TextBlock` also gets `invalidate_render`. The first frame needs no special case: before the content exists there is nothing to walk.

**Cost.** One visit per element and then one full measure, as in the first layout of the page. No measurement exists. Plan 05 measures it once with `stress_page` and writes the number down. Dragging a window between two monitors causes one change, not many.

**Kept on purpose.** `Border` stores its rounded thickness when the property is set, at the scale of that moment (`border.rs:219-227`), and Uno does the same. A new capture at a scale change would be a new rule. Default: leave it. Write a deviation if the test below shows a difference.

**The test that shows all of it.** Lay a page out at 1.0, change to 1.5, and compare it with the same page made at 1.5: sizes, offsets and pixels. The comparison needs no golden. Take a catalog page with texts, borders and a popup that is open.

**`DpiChanged` (CO-71).** `notify_dpi_changed` exists and only tests call it. Raise it in the core, last, after `XamlRoot.Changed`, once, and only when the value changed. Uno's order on Windows is: new scale, new window size, publish both, then `NotifyDpiChanged()` [CITED: uno@2644c82a6f src/Uno.UI.Runtime.Win32/UI/Xaml/Window/Win32WindowWrapper.cs:546-562].

**The value must be right when the handler runs.** `DisplayInformation::get_for_current_view` asks `display_information(0)` `[VERIFIED: uno-appmodel/src/display_information.rs:49-53]`.
- Windows: window 0 gives the DPI of the **system**, not of the window: `let dpi = if window_dpi == 0 { GetDpiForSystem() } else { window_dpi };` `[VERIFIED: host_services.rs:379-400]`. On a second monitor the app would read the wrong scale in its own `DpiChanged`. Fix: for window 0 use the window of the host, if there is one.
- Browser: the slot is empty, so the app always reads the default, `raw_pixels_per_view_pixel: 1.0` `[VERIFIED: display_information.rs:23-29]`. Phase 24 (APP-13) has the full service. Phase 15 needs only the scale to be right. Fill the slot with the scale and the DPI of the last `set_metrics`. For the screen size give the canvas size and say so in a comment.
- Headless: `FAKE_DISPLAY` is set once in `new`. `set_metrics` must update it.

**Order of a change** (one function, `ContentRoot::set_metrics(size, scale)`, proposed):

1. the host updates what `HostServices` answers, and the image scale;
2. both values are stored;
3. dirty marks (whole tree when the scale changed, root when only the size changed);
4. `XamlRoot.Changed`, once for both;
5. adaptive triggers and light-dismiss popups, only when the logical size changed;
6. `Window.SizeChanged` (Windows, as today);
7. `DpiChanged`, only when the scale changed.

`set_size` and `set_rasterization_scale` stay and share the same private code. The test "raises Changed exactly once" for each of them stays `[VERIFIED: crates/uno-element/tests/xaml_root.rs:149-157, 189-198]`. `DpiChanged` belongs to the shared code, so the C interface gets it too.

**Windows events.** winit sends `ScaleFactorChanged` first and then changes the window, which sends `Resized`. In between, the size and the scale do not fit. So: on `ScaleFactorChanged` only ask for a redraw. On `Resized` call `set_metrics` with the inner size and the scale factor. If no `Resized` follows, the frame brings both, as it does today.

**Browser zoom** changes `devicePixelRatio` and comes in through `uno_resize`. It then counts as a scale change and raises `DpiChanged`.

**Images.** WinUI reloads images at a scale change (`m_imageReloadManager.ReloadImages`) [CITED: .../components/scaling/RootScale.cpp:156-176]. Uno does not. The port changes only which file later loads take. Default: a written deviation, no code (open question 4).

## GL context reset

**Today.** `create_gl_parts` makes the context without options: `ContextAttributesBuilder::new().build(Some(raw_window_handle))` `[VERIFIED: surfaces.rs:204]`. Such a context does not tell about a reset: with `NO_RESET_NOTIFICATION`, `glGetGraphicsResetStatus` "will always return GL_NO_ERROR" [CITED: registry.khronos.org/OpenGL-Refpages/gl4/html/glGetGraphicsResetStatus.xhtml, through a search summary]. So asking alone is not enough. The host sees a loss only when Skia or `SwapBuffers` gives an error. In phase 12 the owner pressed the keys and the program saw no loss.

**Change, only in `surfaces.rs`:**

1. Make the context with `with_robustness(Robustness::RobustLoseContextOnReset)`. When that fails, make it as today. glutin gives an error without the extension: "WGL_ARB_create_context_robustness is not supported" [CITED: glutin-0.32.3/src/api/wgl/context.rs:167-172].
2. When the target is made on the render thread, find the function once: `glGetGraphicsResetStatus`, else the name with `ARB`, else `KHR`, else `EXT`. The four names are in the registry file that glutin's bindings come from. A null pointer means: no answer, behave as today. `gl_version_string` in the same file shows how to load one.
3. Ask at the start of `replay` and after `swap_buffers`. 0 is fine. Any other value is a loss: `GL_GUILTY_CONTEXT_RESET` 0x8253, `GL_INNOCENT_CONTEXT_RESET` 0x8254 [CITED: khronos_api-3.1.0 gl.xml], and `UNKNOWN` 0x8255. Compare with 0, not with the names.
4. On a loss: `self.gl.abandon()` and give an error that names the value. The way after that exists: `surface_failed`, `next_step`, a new GL surface, then software.

**Keep these in mind.**
- After a reset the driver may still be busy. The reference page says that a repeated value other than "no error" means that the reset goes on. A new context may then fail at once, and `next_step` goes to software for the rest of the run. The page comes back, so the criterion holds. Waiting for GL is not needed now.
- An idle window draws no frame, so nobody asks. The window keeps its last picture or goes blank; which one is not known [ASSUMED]. Give it a cheap trigger: on `WM_DISPLAYCHANGE` set a flag and ask for a redraw, as `WM_SETTINGCHANGE` does `[VERIFIED: wndproc_hook.rs:196-198]`. Uno asks for a frame on the same message [CITED: uno@2644c82a6f .../Win32WindowWrapper.cs:330-335].
- A robust context checks buffer access. That can cost time and could change a pixel on some driver [ASSUMED]. The GL picture on a real card is an owner check with a policy (28 of 157,932 pixels in phase 12). It must be done again.
- Uno has no such check: `git grep -i "GraphicsResetStatus\|ContextRobust"` finds nothing in `src` at `2644c82a6f`. So this is a deviation from Uno, asked for by the owner. Write it down.
- The browser is done: `webglcontextlost` and a check per frame.

**Test without a real reset.** The hook `gl_target` replaces the whole target, so it cannot show that the host asks. Put the answer in one function with a test door: `reset_status(&self) -> u32` (proposed), read through a function pointer that a test can set. The scenario then lets the real target answer 0x8254 at frame 4. That also runs `abandon` on a real Skia context while the GL context is still good. What stays for a person: a real reset on a real driver, for example by restarting the graphics driver from the Device Manager [ASSUMED that this resets a GL context]. In phase 12 the key combination gave no visible loss.

## Rules for the caret and the IME (from 14-01)

- The driver only has to call the frame. `set_ime_state` comes from inside `prepare_frame`, at most once per frame, and once more for a focus change. It asks for no extra frame.
- Browser: `placeIme` must run after each frame, not only after input. `input.js` wraps `host.frame`. A new start must not wrap it twice.
- Windows: a repeated "on" must not associate the input context again. "Off" always goes through. A destroyed window loses its record. A second run has a new window, so this must hold there.
- A test needs `prepare_frame`; `root.layout()` places no caret.

## Architecture Patterns

### System Architecture Diagram

```
 OS or test loop (winit | thread timer | rAF + setTimeout | test code | later: .NET, Choreographer, CADisplayLink)
      |  brings: now_ns, events, size + scale, shown/hidden, "frame was shown"
      v
 +----------------------------- HostDriver (uno-element) ------------------------------+
 |  input  -> clock forward -> window_input                                            |
 |  drain  -> dispatcher pump                                                          |
 |  frame  -> pump/commit rounds -> composition_target::frame -> FrameSnapshot --------+--> host draws on its
 |  finished(shown | again | later)  <-------------------------------------------------+--- surface and presents
 |  set_metrics -> ContentRoot -> Changed -> DpiChanged                                |
 |  set_visible, end                                                                   |
 |                                                                                     |
 |  after each call:  Next { draw, wake_at_ns }                                        |
 +-------------------------------------------------------------------------------------+
      |                                             ^
      v                                             |
 host: draw == true  -> ask the OS for one frame    |  core calls wake / request_frame
       wake_at_ns    -> arm one timer               |  (thread-safe; the host only posts a message)
       both empty    -> arm nothing: idle ----------+
```

### Where the code goes

```
crates/uno-element/src/host_driver.rs     new: HostDriver, Next, FrameOutcome (all proposed)
crates/uno-element/tests/host_driver.rs   new: states, idle, owed frames, end, with a fake clock
crates/uno-element/src/content_root.rs    set_metrics, shared change of size and scale, drop without a queue
crates/uno-host*/ , uno-dispatch          the small repairs of CO-63 and CO-65
crates/uno-host-win32/src/surfaces.rs     robust context, reset status
```

**Why `uno-element` and not another crate.** The driver needs the content root and `composition_target`, so it must sit at or above `uno-element`. `uno-host` and `uno-dispatch` are below it. `uno-host-headless` is excluded from `core-purity`, and phase 16 wants Windows to stop using it. The planning notes named a new crate `uno-host-common`. D-91 forbids a new crate without asking, and a module does the job. All hosts and `uno-capi` depend on `uno-element` already.

### Pattern 1: one struct, no trait

```rust
/// What a host does next. Both empty: nothing, until an event or a wake comes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Next {
    pub draw: bool,
    pub wake_at_ns: Option<u64>,
}

/// What became of the last frame.
pub enum FrameOutcome {
    Shown,
    /// Not shown, the surface is good (again): draw now.
    Again,
    /// Not shown: draw after a pause (16 ms, doubled each time, at most 1 s).
    Later,
}

pub struct HostDriver {
    root: Rc<ContentRoot>,      // before `queue`: fields drop in this order
    queue: DispatcherQueue,
    visible: Cell<bool>,
    in_flight: Cell<bool>,
    owed: Cell<bool>,           // starts true: the first frame is owed
    failures: Cell<u32>,
    retry_at_ns: Cell<Option<u64>>,
    ended: Cell<bool>,
    frames: Cell<u64>,          // for the idle tests
    drains: Cell<u64>,
}

impl HostDriver {
    pub fn new(queue: DispatcherQueue) -> HostDriver;
    pub fn content_root(&self) -> &Rc<ContentRoot>;
    pub fn input(&self, event: &InputEvent<'_>, now_ns: u64) -> Result<InputResult, InputError>;
    pub fn drain(&self, now_ns: u64) -> Result<Next, DispatchError>;
    pub fn next(&self, now_ns: u64) -> Next;                    // reads only
    pub fn frame(&self, now_ns: u64, factory: &dyn DrawingFactory, settle: u32) -> Result<FrameSnapshot, DriverError>;
    pub fn finished(&self, outcome: FrameOutcome, now_ns: u64) -> Next;
    pub fn owe_frame(&self);                                    // the OS asks for a repaint
    pub fn set_metrics(&self, size: SizeF, scale: f32);
    pub fn set_visible(&self, visible: bool);
    pub fn end(&self, now_ns: u64);
}
```
All names are proposed. `RETRY_FIRST_NS = 16_000_000`, `RETRY_MAX_NS = 1_000_000_000` and `retry_delay` move here from Windows without a change `[VERIFIED: host.rs:283-290]`.

- **It takes the queue, it does not make it.** The Windows host makes the queue, reads the settings and only then lets the app make its `ElementHost`. Tests do the same.
- **All methods take `&self`.** The host keeps an `Rc<HostDriver>` outside its own `RefCell`. So a call from inside a call finds the driver.
- **On Windows** the host also runs apps without an `ElementHost`. It makes the driver itself, and `ElementHost::new` takes the driver of the running host, or makes one from the queue of the thread when a test calls it.

### Pattern 2: the scheduler is one function

```rust
pub fn next(&self, now_ns: u64) -> Next {
    if self.ended.get() { return Next::default(); }
    let mut wake = self.queue.next_wake();
    if !self.visible.get() || self.in_flight.get() {
        return Next { draw: false, wake_at_ns: wake };
    }
    if let Some(at) = self.retry_at_ns.get().filter(|&at| at > now_ns) {
        return Next { draw: false, wake_at_ns: earlier(wake, Some(at)) };
    }
    let status = frame_status(&self.root, now_ns);
    wake = earlier(wake, status.wake_at_ns);
    Next { draw: self.owed.get() || status.again, wake_at_ns: wake }
}
```

States and who may call what:

| State | How to get there | `draw` | `wake_at_ns` |
|-------|------------------|--------|--------------|
| not started | no `HostDriver` | - | - |
| visible | `new`, `set_visible(true)`; a frame is owed | when owed or `frame_status().again` | dispatcher, animation, pause |
| frame in flight | `frame` gave a picture | false | dispatcher |
| pause after a fault | `finished(Later)` | false until the time comes | plus the end of the pause |
| hidden or paused | `set_visible(false)` | false | dispatcher only; the browser host ignores it |
| ended | `end` | false | none; every other call gives an error or nothing |

"Surface lost" is no state of the driver. For the driver it only means "not shown". The host knows which surface comes next (`next_step`). A phone host that has no surface calls `set_visible(false)`. The table "Surface lifecycle" in `.planning/research/ARCHITECTURE.md` names two such times: Android `surfaceDestroyed` and "iOS enters background". In both the tree stays and no frame may be drawn, which is what hidden means to the driver. That the surface never goes while the app is in front is [ASSUMED]. If that turns out wrong, one more `Cell<bool>` does it.

### How it fits the loops

| Loop | `drain` | draw | wake |
|------|---------|------|------|
| winit (Windows today) | `about_to_wait`, `HostEvent::Wake` | `request_redraw`, `RedrawRequested` | `ControlFlow::WaitUntil` and the thread timer |
| Loop of .NET | a message posted to the UI thread | invalidate, then paint | a timer of the UI thread |
| `Choreographer` | looper message | `postFrameCallback`, only when `draw` | `Handler.postDelayed` |
| `CADisplayLink` | main queue | link runs only while `draw` | main queue after a time |
| Browser | message channel | `requestAnimationFrame` | `setTimeout` |
| Render thread | - | snapshot goes to it; `finished` when its event is back | - |
| C interface today | `uno_pump` | `uno_window_frame` | `uno_next_wake` |

**The C interface stays as it is.** Its functions call `window_input` and `prepare_frame`, not the driver. That is why the causes are repaired in the core. One weak point is known: `uno_window_frame` also says "another frame" while an animation only waits, and a test fixes that: "The host cannot learn the deadline from `uno_next_wake`, so a delay keeps frames coming." `[VERIFIED: crates/uno-capi/tests/host_contract.rs, near 949]`. Such a host draws without pause during a delay. See open question 5.

### Pattern 3: `end` is a call, not a drop

```rust
pub fn end(&self, now_ns: u64) {
    self.set_visible(false);
    Application::exit();                       // Closed, content out of the root
    let _ = self.root.set_root_visual(None);   // also when a handler kept the window open
    for _ in 0..8 {                            // Unloaded, and all work items that clear a flag
        let _ = self.queue.pump(now_ns);
        if self.queue.next_wake() != Some(0) { break; }
    }
    reset_thread_state();                      // the short list in "What survives an end"
    self.ended.set(true);
}
```

The host then drops its driver. The root goes before the queue. On Windows the render thread stops first, as today: it draws into the window.

`Window::close` asks the app first, and a handler may refuse. That question belongs to the click on the close button (`close_bound_window`). `end` does not ask again.

### Pattern 4: one entry for size and scale

See "Display scale", "Order of a change". `ElementHost::input` and `BrowserHost::resize` keep working for their tests; the hosts themselves call `set_metrics`.

### Pattern 5: one event loop, many runs (Windows)

```rust
thread_local! {
    // Never dropped: winit allows one event loop per process, and its drop would run at the end of the thread.
    static EVENT_LOOP: ManuallyDrop<RefCell<Option<(EventLoop<HostEvent>, &'static EventLoopProxy<HostEvent>)>>> = ...;
}
```

winit refuses a second loop: `if EVENT_LOOP_CREATED.swap(true, Ordering::Relaxed) { return Err(EventLoopError::RecreationAttempt); }` [CITED: winit-0.30.13/src/event_loop.rs:69,118-119]. `run_app` takes the loop away. `run_app_on_demand(&mut self, app)` gives it back, and on Windows `run_app` itself uses it. So: build once, keep, run on demand.

### Anti-patterns

- **A `Host` trait.** There is one driver and each host is a plain user of it.
- **A borrow of the host while the core runs.** The browser holds a mutable borrow for the whole call. A call back in from JavaScript would panic. Do not add more of that.
- **A flag "an animation runs" to keep a loop going.** Ask `next`.
- **Moving the settle rounds to all hosts** "to have one behaviour". It changes what is on the first frames of captures.
- **Repairing CO-54, CO-65 or CO-71 inside the driver.** The C interface would miss it.
- **A registry where each module adds a reset function.** That is start-up work per type and against the size rules.

### Do not build now

Several windows. A surface trait. New functions in the C interface. Safe areas, keyboard and back button. The order of `Suspending`, `Resuming`, `EnteredBackground` and `Window.VisibilityChanged` (phase 26; `set_visible` is the place where it will hook in). A loop for other desktops (16). Shared services and fonts (18). A queue for input that arrives while Windows runs a nested loop: today it is dropped on purpose (`with_core`, "then skip, never panic" `[VERIFIED: host.rs:203-211]`); keep that. Detection of a covered window. Waiting for GL after a reset.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| "Is another frame needed?" | flags in the host | `composition_target::frame_status` | It knows marks, `Rendering`, layout, animations and brush transitions |
| Second run of the Windows loop | your own message loop | `run_app_on_demand` | The modal loops of Windows are handled there |
| GL context options | own `wglCreateContextAttribsARB` | glutin `with_robustness` | Also covers EGL |
| Nested input | a second queue | `window_input`, it queues for the same root | It keeps the order (T-05-09) |
| Walk over the tree | recursion | the stack walk of `invalidate_text_scale_in` | Deep trees |
| Real window tests | a new harness | `surface_loss_win32.rs` (one child process per case) | winit and the "one loop" rule |
| Idle check in the browser | a new page | `pump.mjs`, `pumpStats` | Counters are there |

## Runtime State Inventory

| Category | Items Found | Action Required |
|----------|-------------|------------------|
| Stored data | None. App data and its keys do not change (`application_data.rs` stays) | none |
| Live service config | None. CI is in git (`.github/workflows/ci.yml`) | none |
| OS-registered state | A thread timer, the window class of winit, the window hook, the pointer capture. All belong to the process or the window; only the timer survives an end today | kill the timer at the end of a run |
| Secrets, env vars | None. Do not read or print any | none |
| Build artifacts | The browser packages have a list of exported functions in `tools/wasm/build.ps1`; a new export must be added there | plan 06 |

State inside the process is in "What survives an end".

## Common Pitfalls

### Pitfall 1: the repair of CO-73 makes timers fire at once
**What goes wrong:** After ten idle minutes the user clicks. The handler starts a timer of 100 ms. It fires at once.
**Why:** `add_timer` counts from the time of the last pump: `due_ns: self.now_ns + interval_ns`. Today the needless wake keeps that time at most one second old.
**How to avoid:** `driver.input` moves the clock of the dispatcher forward first, without running anything. Needs `DispatcherQueue::advance(now_ns)` (proposed, one line: the greater of both). `frame` gets the same.
**Test, red first:** idle for ten minutes on a fake clock, press, start a timer of 100 ms, `next().wake_at_ns` is now + 100 ms.
**Headless:** its input times go up by 1 ms per event. Moving the clock could shift a timer by one frame and change a golden. So the headless host passes the time of its last pump and nothing changes. The difference is an argument, not a flag.

### Pitfall 2: Windows turns into a busy loop
**What goes wrong:** `continuous` is off, and a core runs at 100 %.
**Why:** `about_to_wait` runs after each message. While a frame is with the render thread, `frame_status().again` can stay true, so each turn asks for a redraw, which is another message.
**How to avoid:** `next` gives `draw: false` while a frame is in flight and while hidden. The same for a due animation while hidden: `wake_at_ns` must not hold a time in the past.
**Test:** the idle test, and a minimised window with an endless animation.

### Pitfall 3: bounded runs never end
**What goes wrong:** `hello --frames 3` and the captures of the catalog wait for good, because an idle page draws one or two frames.
**How to avoid:** `continuous: options.max_frames.is_some()`. Leave the examples alone.

### Pitfall 4: the second run reads messages of the first
**What goes wrong:** A `HostEvent::Rendered`, a `Wake` or a `WM_TIMER` of the old run arrives in the new one. `finish_frame` then counts a frame that nobody drew.
**How to avoid:** Kill the timer and join the render thread before the loop ends. Drop a `Rendered` event when no frame is in flight. A late `Wake` does no harm. This follows from the code; it was not seen.

### Pitfall 5: old settings in a new start
`install_system_settings`, `BASE_THEME` and the text scale are set again by each host at its start. The catalog's own choice (`settings.rs`) is not. A second start must look like the first. Compare the pictures.

### Pitfall 6: the word "hosting" in CLAUDE.md
`run_app_on_demand` is on the list of things not to use "as a hosting strategy". The reason given is that it is not there on iOS and in the browser. Here it stays inside the Windows host and no contract depends on it. Say so in the plan, so that a checker does not stop it.

### Pitfall 7: a scale test at 1.0
At scale 1.0 most sizes are whole numbers, so CO-54 does not show. Use 1.25 and 1.5, and sizes like 33.3.

### Pitfall 8: `next_wake` in `run_until_idle`
The headless loop calls an app idle only when **no** timer is pending, also none in the far future. A page with a running timer never gets idle there (`NotIdle` after 600 frames). Do not replace this rule by `next()`: the frame count of every capture depends on it.

### Pitfall 9: a test window on a PC in use
The window opens at 120, 120. A mouse over it sends messages. Count only the wakes that the host made itself.

### Pitfall 10: size
`max_bytes = 7119974` `[VERIFIED: size-budget.toml]`. The last recorded size was 6,954,496, so about 165 KB are left [READ]. `hello` links the driver and the Windows host. Run `cargo xtask size` before the first change and after each plan. Do not raise the budget (D-90).

## Code Examples

### The queue id check (CO-65)
```rust
// crates/uno-dispatch/src/dispatcher_queue.rs, Inner::drop
let _ = CURRENT.try_with(|c| {
    let mut current = c.borrow_mut();
    if current.as_ref().is_some_and(|state| state.id == self.id) {
        *current = None;
    }
});
```
Check that dropping a `ThreadState` runs no code that comes back to `CURRENT` while it is borrowed. Today the same assignment is in place, so nothing gets worse.

### Clearing without a queue (CO-161)
```rust
// crates/uno-element/src/content_root.rs, set_root_visual: only attaching needs a queue
if root.is_some() && !has_dispatcher() {
    return Err(LiveTreeError::NoDispatcherQueue);
}

// ContentRoot::drop: must not take the full way while a thread may be ending
if ROOT_REGISTRY.try_with(|_| ()).is_err() || !has_dispatcher() {
    if let Some(root) = self.state.root_visual() {
        live_tree::clear_live_flags(&root); // proposed: flags only, no event, no thread-local
    }
    return;
}
let _ = self.set_root_visual(None);
```
At the end of `set_root_visual`, `request_raise_loaded_on_next_tick()` also needs a queue. For `None` ignore its error.

### The timer (CO-73)
```rust
fn arm_timer(now: u64, next_wake: Option<u64>) {
    TIMER_ID.with(|id| match next_wake {
        None => {
            let old = id.replace(0);
            if old != 0 {
                // SAFETY: a thread timer of this thread.
                unsafe { KillTimer(std::ptr::null_mut(), old) };
            }
        }
        Some(due) => {
            let ms = (due.saturating_sub(now) / 1_000_000).clamp(1, i32::MAX as u64) as u32;
            // SAFETY: null hwnd is a thread timer; the proc is a valid extern "system" fn.
            id.set(unsafe { SetTimer(std::ptr::null_mut(), id.get(), ms, Some(timer_proc)) });
        }
    });
}
```

## State of the Art

| Old Approach | Current Approach | Where | Impact |
|--------------|------------------|-------|--------|
| Draw all the time | Ask `frame_status` | in the browser host since phase 12 | Windows follows |
| Assume that the GL context lives | robust context, ask for the status | glutin 0.32 has it | only here; Uno has it not |
| Publish size and scale apart | stage both, publish once | Uno, `NativeWindowWrapperBase` | `set_metrics` |

## What guards the behaviour today

| Behaviour | Guard |
|-----------|-------|
| Pictures, headless | `crates/uno-host-headless/tests/goldens_*.rs`, `deterministic.rs`; `apps/catalog/tests/goldens_catalog.rs`; `cargo xtask image-diff --all`; hello `--test combined` |
| Order of Loaded, first frame | `loaded_after_layout.rs`, `loaded_order.rs`, and on Windows `a_pump_before_the_first_frame_raises_nothing_and_loaded_sees_the_window_size` |
| Input, times of hover and hold | headless `input_pointer.rs`, `text_input.rs`; browser `tests/input.rs`, `tests/editing.rs` |
| Size and scale | `uno-element/tests/xaml_root.rs`, `uno-host-win32/tests/element_host.rs`, unit tests of `uno-host-wasm` |
| Loss of the surface on Windows | `apps/catalog/tests/surface_loss_win32.rs` |
| Loss and return in the browser | `tools/wasm/scenarios/surface.mjs` |
| Pump of the browser | `pump.mjs`: `unit`, `post`, `deadline`, `visibility` |
| Pages in the browser | `catalog.mjs --case ci`, `--case references`; sizes and times in `measure.mjs` and `browser_metrics.rs` |
| C interface | `uno-capi/tests/host_contract.rs`, the header check, the C harness |

**No guard today. The test comes first:**

1. idle on Windows, visible and minimised;
2. start again in one process, on any host;
3. elements below the root after a scale change;
4. `DpiChanged`, and the value that its handler reads;
5. a first frame that fails in a run that does not draw all the time;
6. a timer that starts after a long idle time;
7. idle for 5 s with the catalog in the browser, and with a hidden page;
8. an animation with a delay on Windows, once `continuous` is off;
9. the reset status;
10. a thread that ends with events that wait.

**Steps that may change a picture or a time.** Each gets its own commit, with the goldens before and after:
- clock forward before input (Pitfall 1): headless passes its old time, so no change is expected;
- the walk of CO-54: pages laid out once are not touched. Only a page whose scale changes looks different, and no golden does that (a search for `set_rasterization_scale` and `ScaleChanged` in the headless and golden tests finds nothing);
- one `XamlRoot.Changed` in place of two: adaptive triggers run once;
- `continuous` off: pictures the same, the number of frames is not;
- the robust context: GL only.

If a golden changes, the plan stops for the owner (D-90).

## Upstream tests

There is an inventory only for `Given_XamlRoot.cs`: one test ported, the other marked n/a. For the dispatcher, the timers, `CompositionTarget` and `Window` nothing is recorded: a search in `tracking` and `crates` finds no mention of those test files. A file that a plan cites needs a full inventory, one disposition per test (`tracking/README.md`).

All below are `uno@2644c82a6f`.

| File | Tests | Use here | Plan |
|------|-------|----------|------|
| `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DispatcherTimer.cs` | 4 | port all: `When_No_Interval_Set`, `When_Sleep_In_Tick`, `When_Change_Interval_Higher`, `When_Exception_In_Tick` (the last may be n/a) | 02 |
| `src/Uno.UI.RuntimeTests/Windows/System/Given_DispatcherQueueTimer.cs` | 10 | the four above again, `When_ScheduleRepeatingWorkItem`, `When_ScheduleNonRepeatingWorkItem`, `When_SetNegativeInterval` | 02 |
| `src/Uno.UI.RuntimeTests/Windows/System/Given_DispatcherQueue.cs` | 3 | `When_GetForCurrentThreadFromDispatcher`, `When_GetForCurrentThreadFromBackgroundThread`; the third is about C# tasks, n/a | 02 |
| `src/Uno.UI.UnitTests/Uno_UI_Dispatching/Given_NativeDispatcher.cs` | 6 | about frames against normal work inside Uno's loop. Here the host owns the loop: probably n/a, except the order of priorities | 02 |
| `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_CompositionTarget.cs` | 18 | `When_Animation_Starts_After_Idle_Then_It_Starts_From_Now`, `When_Content_Changes_While_Minimized_Then_Restore_Presents_It`, `When_Window_Closed_Then_Its_Animations_Stop`, `When_Rendering_Then_Layout_Of_The_Tick_Is_Current`. The rest: WebGPU, frame drivers and several windows are n/a or awaiting | 01, 04, 07 |
| `src/Uno.UI.UnitTests/Windows_UI_Xaml_Media/Given_CompositionTargetFrameDispatcher.cs` | 5 | a list of handlers inside Uno; compare with `raise_rendering`, else n/a | 01 |
| `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_Window.cs` | 31 | mostly several windows. Do not cite it here; phases 16 and 26 need it | - |

No upstream test for `RootScale` or for `DpiChanged` was found by a search at the two pins.

## Recommended cut into plans

Each host moves in a plan of its own, so that a revert of that plan brings the old host back. The core repairs do not depend on the driver.

| Plan | Wave | Content | Main files | Red first |
|------|------|---------|-----------|-----------|
| **15-01** Thin slice: driver and headless | 1 | `HostDriver` with `input`, `drain`, `next`, `frame`, `finished`, `owe_frame`, `set_visible`. The headless host uses it; `run_until_idle` keeps its rule. Windows and browser unchanged. Idle proof on the fake clock | `host_driver.rs`, `headless_host.rs` | delayed animation gives a wake and no draw; hidden gives no draw; failed first frame is owed |
| **15-02** Dispatcher and timers | 1 | CO-63, CO-65 (parts 1 and 3), `DispatcherQueue::id` and `advance` with unit tests; upstream timer tests | `uno-host/src/lib.rs`, `uno-dispatch/src/*` | huge interval; old queue dropped after the new one; timer of the old queue stops no timer of the new one |
| **15-03** GL reset status | 1 | robust context with a way back, status question, test door, redraw on `WM_DISPLAYCHANGE`, deviation | `surfaces.rs`, `wndproc_hook.rs`, `surface_loss_win32.rs`, a few lines in `host.rs` | scenario `reset_reported` |
| **15-04** End and start again in the core | 2 | CO-65 part 2, CO-66, CO-161, `end`, the short reset list, clock before input, ten cycles headless | `event_manager.rs`, `content_root.rs`, `application.rs`, `time_manager.rs`, `host_driver.rs`, `tests/support` | two child processes for CO-66; element may enter a new root; timer after ten idle minutes; ten cycles |
| **15-05** Display scale | 3 | CO-54, CO-71, `set_metrics`, values for `DpiChanged` on headless; cost on `stress_page` | `content_root.rs`, `ui_element.rs`, `text_block.rs`, `input_manager.rs`, `host_driver.rs` | changed page equals fresh page at 1.25 and 1.5; `DpiChanged` once, last, right value |
| **15-06** Browser on the driver | 4 | `lib.rs`, `next` for `recheck`, hidden, scale in the display service, end and start again, named listener that `teardown` removes, 5 s idle | `uno-host-wasm/src/*`, `web/pump.js`, `web/index.html`, `catalog/src/browser.rs`, `tools/wasm/*` | timer after idle; ten cycles; 5 s idle |
| **15-07** Windows on the driver | 4 | `Core` uses `Next`; CO-73; `continuous` off in catalog and hello; clock before input; minimise; owed first frame; one `set_metrics`; `display_information(0)` | `host.rs`, `element_host.rs`, `host_services.rs`, both `main.rs` | idle and minimised for 5 s; failed first frame; delayed animation |
| **15-08** Windows: start again | 5 | first a probe: ten empty runs of `run_app_on_demand` in one process. Then one event loop, many runs; clock per process; late messages; ten cycles in one process | `host.rs`, a `harness = false` test | ten cycles, each with a picture that is read back |
| **15-09** Close | 6 | sizes, `port-status`, deviations, the paper for the owner's check | docs | - |

Notes:
- 15-01 and 15-02 share no file. Only 15-02 touches `uno-host/src/lib.rs` and `dispatcher_queue.rs`. The driver of 15-01 takes the time with each input but does not use it for the clock yet; headless would pass its old time anyway. **15-04 makes the call to `advance` in `HostDriver::input` and `frame`, with the test of Pitfall 1.** It must be there before 15-07 repairs CO-73.
- 15-04 and 15-05 both change `content_root.rs` and `host_driver.rs`. So they come one after the other.
- 15-06 and 15-07 share no file. They can run side by side.
- 15-05 changes what a scale change does on Windows and in the browser already, before 06 and 07, because the repair is in the core. That is wanted.
- 15-07 is the risky one. Its order inside: tests, then `Next` in place of the flags with `continuous` still on, then `continuous` off, then the timer.
- For the ten cycles of criterion 2, "hidden" and "resumed" are part of each cycle.

### Order with phases 13, 14 and 28

ROADMAP says that phase 15 depends on phase 14. `14-01-PLAN.md:118` says: "It can start as soon as 14-01 is merged and does not wait for the rest of phase 14." 14-01 is in this branch. So 15 can start; the ROADMAP line should say it.

| File | Other plan | Plan here | What to do |
|------|-----------|-----------|------------|
| `event_manager.rs` | 28-03 (handlers), 28-07 (`schedule`, `raise_loaded_events`) | 04 | **Real conflict.** 28-07 changes `raise_pending_events` and `schedule`. Let 28-07 merge first, or keep the change here to the type of `work_queued` and the wrapper of `PENDING` |
| `application.rs` | 28-01, 28-03 | 04 | small; one new function at the end |
| `content_root.rs` | 28-05 (state of a root) | 04, 05 | different places (28-05 near 34-100) |
| `ui_element.rs` | 28-03, 28-05, 14-03, phase 13 | 05 | one new function |
| `time_manager.rs` | 14-05 | 04 | one new function; 14-05 also adds timeline state, so check the reset after its merge |
| `layout_manager.rs`, `popup_root.rs` | 14-08, 28-05 | none | read only |
| `apps/catalog/src/browser.rs`, `tools/wasm/build.ps1` | 14-02, 28-10, phase 13 | 06 | all add to the same lists. Second one rebases. **06 waits for 14-02** if it is near its end |
| `tools/wasm/scenarios/input-fonts.mjs`, `catalog.mjs` | 13, 14-02 | 06 | put the new cases into `pump.mjs` |
| `uno-host-headless/src/input.rs` | 13-04 | 01 | leave the file alone; work in `headless_host.rs` |
| `uno-host-wasm/tests/input.rs`, `uno-host-win32/tests/pointer_injection.rs` | 13-02, 13-10 | none | new tests go into new files |
| `composition_target.rs`, hosts, `uno-dispatch`, `uno-host` | nobody. The plans of 28 forbid it: "phase 15 works there" | all | free |

Phase 13 measures touch times on all hosts. When 07 and 13 run together, the time of an event on Windows must not change: still the host clock at the arrival.

## Assumptions Log

| # | Claim | Section | How sure | Risk if Wrong |
|---|-------|---------|----------|---------------|
| A1 | The chain seen in phase 7 for CO-66 no longer aborts since `8419d46b`; the fault stays for other ways | CO-66 | medium, by reading | The red test looks different; the repair is the same |
| A2 | `run_app_on_demand` can run ten times on one thread on Windows, with a new window each time | Pattern 5 | high for the rule, not tried | 15-08 starts with a probe. If it fails: one run of the loop for the whole process, and only the window and the app are closed and made again inside it |
| A3 | The final pump clears all the "scheduled" flags that are listed | What survives an end | high for those listed; the list may miss some | A stale flag in the second run; the ten-cycle test should show it |
| A4 | A robust context changes neither the pictures nor the speed | GL context reset | medium | A red GL compare. Then the owner decides |
| A5 | After a reset, an idle window gets no message, or only `WM_DISPLAYCHANGE` | GL context reset | low | The page comes back only at the next input |
| A6 | A restart of the graphics driver makes the status non-zero on the owner's card | GL context reset | low | The owner's check gives no proof, as in phase 12. Then the test door is the only proof |
| A7 | No golden changes its scale after the first layout (searched, none found) | What guards | high | A golden changes with 15-05: stop for the owner |
| A8 | With `continuous` off, no change of the page misses its frame | Idle | medium; the browser works this way already | A page that does not update on Windows until the mouse moves |
| A9 | A phone host without a surface is always in the background | Pattern 2 | medium | One more state in the driver, later |
| A10 | `Instant + Duration` can fail for a huge time | CO-63 | medium | none; `checked_add` is right anyway |
| A11 | Late messages of an old run reach the next one | Pitfall 4 | medium | none; the check is cheap |

## Open Questions (RESOLVED)

At most these five are for the owner. Each has a default, and the plans can go on with it.

1. **Timers of the app while the window is hidden on Windows.** D-03 says that a hidden app does not wake up. WinUI goes on to run the app's own timers; only drawing stops. The planning notes say the same for a desktop: "zero size, hidden: no frames, keep timers" (`ARCHITECTURE.md`, "Surface lifecycle").
   - RESOLVED (owner, 2026-12-31): as recommended, D-06 in 15-CONTEXT.md.
   - Recommendation: Windows and headless keep the app's timers and stop every wake that the framework makes. The browser stops all, as today. The catalog has no such timer, so criterion 3 holds.
   - Otherwise: an app that counts or saves in the background stands still when minimised, unlike WinUI.

2. **Is a focused text box with a blinking caret "idle"?** It wakes about twice a second.
   - RESOLVED (owner, 2026-12-31): as recommended, D-07 in 15-CONTEXT.md.
   - Recommendation: no, it is not idle; keep the blink as in WinUI and Uno. The test uses a page without focus in a text box.
   - Otherwise: the caret must stop after some seconds, which neither upstream does here.

3. **A real reset cannot be forced for sure.** What counts as proof for criterion 6?
   - RESOLVED (owner, 2026-12-31): as recommended, D-08 in 15-CONTEXT.md.
   - Recommendation: the test with an injected status, plus one try by the owner with a restart of the graphics driver. If the status stays 0, the record says so and the criterion counts as met by the test.
   - Otherwise: the phase stays open until some driver reports a reset.

4. **Images after a scale change.** WinUI loads them again for the new scale. Uno and the port do not.
   - RESOLVED (owner, 2026-12-31): as recommended, D-09 in 15-CONTEXT.md.
   - Recommendation: a written deviation now, and an item for phase 24, where the display services come.
   - Otherwise: plan 05 grows by the reload of images, and pictures of a changed page can differ.

5. **The C interface during a delayed animation.** `uno_window_frame` says "another frame" all the time, and a test fixes that.
   - RESOLVED (owner, 2026-12-31): as recommended, D-10 in 15-CONTEXT.md.
   - Recommendation: leave it now and write it down for the C# milestone, which is the first real user.
   - Otherwise: `uno_next_wake` also reports animations and `uno_window_frame` means only "now". One test and two comments in the header change.

Decided here, no question: the driver is a module of `uno-element` (D-91); the settle rounds stay on Windows only; the border thickness is not taken again.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| cargo | all | yes | 1.100.1 | - |
| node | browser scenarios | yes | 24.8.0 | - |
| Emscripten | 15-06 | not on the PATH; `tools/wasm/build.ps1` looks for it itself [ASSUMED] | - | CI job `wasm-browser` |
| Desktop session on Windows | 15-03, 15-07, 15-08 | yes | - | CI runs `surface_loss_win32` in the workspace tests |
| Two monitors with different scales, or a change in the settings | owner's check, criterion 5 | owner | - | change the scale in the Windows settings |
| A driver that reports a reset | criterion 6 | unknown | - | the test door |

Missing with no fallback: none that blocks planning.

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | `cargo test`; own runner for the browser (`node tools/wasm/test.mjs`) |
| Config file | `Cargo.toml` of each crate; no other |
| Quick run command | `cargo test -p uno-element --test host_driver` |
| Full suite command | `cargo test --workspace --no-fail-fast`, then `cargo xtask image-diff --all`, `cargo xtask size`, `cargo xtask core-purity` |

### Phase Requirements → Test Map

All names of new tests are proposed.

| Req / item | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| HOST-01 | same pictures, headless | golden | `cargo test -p uno-host-headless --tests -- golden` and `cargo test -p catalog --test goldens_catalog` | yes |
| HOST-01 | states and `Next` | unit | `cargo test -p uno-element --test host_driver` | no, Wave 0 |
| HOST-01 | same pages in the browser | e2e | `node tools/wasm/test.mjs catalog --case ci --timeout-ms 5400000` | yes |
| HOST-01 | same pages on Windows | integration | `cargo test -p catalog --test catalog_live_win32` | yes |
| CO-63 | a huge interval never fires; `next_wake` stays far | unit | `cargo test -p uno-host` , `cargo test -p uno-dispatch` | case is new |
| CO-65 | drop of queue A leaves B; timer numbers differ; Loaded comes after a change of queue | unit | `cargo test -p uno-dispatch --test dispatch`; `cargo test -p uno-element --test host_restart` | file `host_restart` is new |
| CO-66 | a thread ends with waiting events, and one with a running `Application`; exit code 0 | child process | `cargo test -p uno-element --test host_restart thread_exit` | new |
| CO-161 | queue first, root after: element is not live and may enter again | unit | `cargo test -p uno-element --test loaded_order` | case is new |
| HOST-02 | ten cycles, headless: picture 10 equals picture 1, no live element left | integration | `cargo test -p uno-host-headless --test restart` | new |
| HOST-02 | ten cycles on Windows, one process, one thread | child process | `cargo test -p catalog --test restart_win32` | new, `harness = false` |
| HOST-02 | ten cycles in the browser | e2e | `node tools/wasm/test.mjs pump --case restart --timeout-ms 120000` | new case |
| (pump.js) | a timer that is due in 10 minutes keeps its time after a `recheck` | unit | `node tools/wasm/test.mjs pump --case unit --timeout-ms 60000` | case is new |
| CO-73, D-03 | Windows: 5 s idle, 5 s minimised, 0 own wakes, 0 frames | child process | `cargo test -p catalog --test idle_win32` | new, `harness = false` |
| D-03 | headless and hidden | unit | `cargo test -p uno-element --test host_driver idle` | new |
| D-03 | browser 5 s idle, and hidden | e2e | `node tools/wasm/test.mjs pump --case idle --timeout-ms 60000` | new case |
| CO-54 | page changed to 1.25 and 1.5 equals a fresh page | integration | `cargo test -p uno-host-headless --test scale_change` | new |
| CO-71 | `DpiChanged` once, last, with the right value | unit | `cargo test -p uno-element --test xaml_root` | case is new |
| Phase 12, point 1 | failed first frame is asked for again | child process | `cargo test -p catalog --test surface_loss_win32` | scenario `first_frame_fails` is new |
| D-05 | a reported reset: `abandon`, new GL surface, right pixels | child process | `cargo test -p catalog --test surface_loss_win32` | scenario `reset_reported` is new |
| Pitfall 1 | a timer after ten idle minutes | unit | `cargo test -p uno-element --test host_driver` | new |

**Why child processes on Windows:** winit allows one event loop per process. `surface_loss_win32.rs` starts one process per case already. The ten cycles run in **one** such process, on its main thread.

**Only the owner (D-93), with date, device and commit:** use of the catalog on Windows and in the browser, minimise and restore, change of the display scale, move to a second monitor, GL picture on a real card, one try of a real reset.

### Sampling Rate
- **Per task commit:** the quick command and the tests of the changed crate
- **Per wave merge:** the full suite; after 06 also `pump`, `surface`, `input-fonts` and `catalog --case ci`
- **Each plan:** `cargo xtask size` before and after, both numbers in the summary
- **Phase gate:** all green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `crates/uno-element/tests/host_driver.rs`: states, idle, owed frames (15-01), clock (15-04)
- [ ] `crates/uno-element/tests/host_restart.rs`: queue change, thread end (15-04)
- [ ] `crates/uno-host-headless/tests/restart.rs`, `scale_change.rs` (15-04, 15-05)
- [ ] `apps/catalog/tests/idle_win32.rs`, `restart_win32.rs`; copy the runner of `surface_loss_win32.rs`, or add the cases there if that is shorter
- [ ] `pump.mjs`: cases `idle`, `restart`
- [ ] Framework install: none

## Security Domain

### Applicable ASVS Categories (level 1)

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | - |
| V3 Session Management | no | - |
| V4 Access Control | no | - |
| V5 Input Validation | yes | `InputEvent::validate`, `backing_size`, the check of non-finite and non-positive scales. `set_metrics` must have the same checks, not new ones |
| V6 Cryptography | no | - |

### Known Threat Patterns

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Handler of a dead app is called with a freed `ctx` | Elevation, tampering | `end` clears all lists that hold a raw pointer |
| Panic in a destructor aborts the process | Denial of service | `ManuallyDrop` for thread-locals that hold elements; `end` before the drop |
| A panic crosses a C callback (`timer_proc`, `wake`) | Denial of service | no new panic there; `try_borrow`, checked arithmetic |
| Huge size or scale from the page | Denial of service | `backing_size` before anything is allocated; keep it in front of `set_metrics` |
| Endless own wakes | Denial of service, battery | `next` never gives a time in the past; pause doubles to 1 s; final pump has a bound |
| GL calls on a lost context | Crash | `abandon` before any other call |

## Sources

### Primary (HIGH confidence)
- This repo at `0f1d2973`: the files named above.
- `microsoft-ui-xaml@14364e6c`: `xcpcore.cpp:6070-6113`, `uielement.cpp:3530-3547`, `RootScale.cpp:156-176`, `TextBlock.cpp:251-263`.
- `uno@2644c82a6f`: `Win32WindowWrapper.cs:330-335, 546-562`, `RootScale.mux.cs:133-155`, `NativeWindowWrapperBase.cs:245-282`, the test files listed.
- Crate sources: winit 0.30.13, glutin 0.32.3, khronos_api 3.1.0.
- The trials `spike/android` and `origin/spike/ios`: what a phone host needs from the driver (what comes next, the picture, and the drawing are three separate steps).
- Plans of phases 13, 14 and 28 in their branches; `14-01-SUMMARY.md`; `12-VERIFICATION.md`; `v1.0-CARRYOVER.md`.

### Secondary (MEDIUM confidence)
- [SetTimer](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-settimer), through a search summary.
- [glGetGraphicsResetStatus](https://registry.khronos.org/OpenGL-Refpages/gl4/html/glGetGraphicsResetStatus.xhtml), through a search summary. The page itself refused the download.

### Tertiary (LOW confidence)
- What Windows does with an idle window after a driver reset. No source found.

## Metadata

**Confidence breakdown:**
- Causes of the items: HIGH; read in the code. CO-66 is MEDIUM until its test is red.
- Driver: MEDIUM; the browser host works this way already, Windows does not yet.
- Start again on Windows: MEDIUM; documented by winit, not tried here.
- Scale: HIGH for cause and repair, the cost is not measured.
- GL reset: MEDIUM for the code, LOW for a real reset.

**Research date:** 2026-12-31
**Valid until:** the merge of 28-07 or 14-05, whichever is first; then check `event_manager.rs` and `time_manager.rs` again. Else 30 days.
