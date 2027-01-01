# Phase 20: Linux Window, Drawing and Input - Research

**Researched:** 2027-01-01, code at `18665065`, WinUI at `14364e6c`, Uno at `2644c82a6f`
**Domain:** winit 0.30.13 on X11 and Wayland, EGL and GLX through glutin, software frames, pointer and key maps, compositors for CI
**Confidence:** HIGH for what winit does and for the cause of CO-109 (source read); HIGH for the picture difference between Linux and Windows
(measured by CI); MEDIUM for the design of the hidden window and for the CI lanes (sources read, nothing run). No build and no test was run for this
research, and nothing was installed or changed in WSL.

<user_constraints>
## User Constraints (there is no CONTEXT.md yet; from the roadmap, the brief and the standing decisions)

### Locked Decisions

#### Of the owner, for this phase
- The packages of `.planning/research/STACK.md` are approved as one set.
- GNOME and KDE are the desktops.
- Linux gets pictures of its own. The owner reviews them in the way the browser ones were reviewed. The Windows pictures and limits stay.
- A Wayland title bar without text is accepted.
- Size budgets: measure first. The owner decides after that.

#### Standing
- **D-90:** No golden, reference, tolerance, policy or size budget changes. Only the owner may approve one. A plan whose fix changes a picture stops
  there.
- **D-91:** New crates only from the set in `.planning/research/STACK.md`. A plan that needs another one stops and asks.
- **D-92:** WinUI's C++ is the reference for behaviour, Uno's C# the guide for edge cases. Upstream tests come with the code. Each deviation is
  written down in `tracking/deviations/`.
- **D-93:** A check by a person is done only by the owner, with date, device and commit.
- **D-94:** Fix the cause where all callers pass, not the one path that the item names. A bug gets a test that is red before the fix.
- **D-95:** The core never owns the loop.
- From phase 15: a hidden or idle app draws no frame and does not wake (D-03). Timers of the app go on while the window is hidden, all wakes of the
  framework stop (D-06).

### the agent's Discretion
- How the work is cut into plans, the inner shape of the code, and the choices in `## Open Choices` until the owner is back.

### Deferred Ideas (OUT OF SCOPE)
- Text input by an input method, clipboard, system settings while running, the screen reader bridge (all phase 21).
- Vulkan. Pen and tablet on Linux. Drag and drop. More than one window.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description (REQUIREMENTS.md) | Research support |
|----|-------------------------------|------------------|
| APP-09 | The catalog runs on Linux under X11 and Wayland with mouse, touch and keyboard, sharp at 125 % and 150 %, on the GPU and in software. (CO-109, CO-136) | Sections 1 to 11; plans 20-01 to 20-10 |
</phase_requirements>

## How to read the labels

- `[VERIFIED: path:lines]`: the file was opened for this research. Repository paths are at `18665065`. `15@` means the worktree of phase 15 at
  `88f7dcce`, `17@` the plans of phase 17 at `574aff0e`: both are not on main yet.
- `winit:`, `glutin:`, `softbuffer:`, `sctk:` name files in the crate sources of the locked versions (0.30.13, 0.32.3, 0.4.8, 0.19.2). `wayland/` and
  `x11/` stand for `src/platform_impl/linux/wayland/` and `.../x11/`. `winui@`, `uno@` name files of the two upstream repositories.
- `[MEASURED]`: a number from a run that exists. `[CITED: url]`: documentation or source of another project.
- `[ASSUMED]`: a conclusion, a design, or something only a run can settle. See the Assumptions Log.

## Summary

**winit is enough for this phase.** It opens, scales, resizes and closes a window on both systems, and it reports mouse, touch and keys. No direct use
of `wayland-client` or `x11rb` is needed. Four things are lost: a Wayland window does not say that it is hidden, a trackpad on X11 gives lines instead
of pixels, a cancelled touch on X11 is not reported, and a finger does nothing on the title bar that winit draws on GNOME.

**The hidden Wayland window has one trap that decides the design.** When `pre_present_notify` was called, winit holds back `RedrawRequested` until the
compositor sends the frame callback. A hidden window gets none, so it sleeps by itself, which is what D-03 wants. But if the frame then fails and
nothing is committed, the callback never comes and the window stays frozen for good. So the call belongs directly before the commit, and a retry must
not wait for `RedrawRequested`. Phase 15's `HostDriver` fits without a change: a missing callback for one second means `set_visible(false)`, and the
next `RedrawRequested` means `set_visible(true)`.

**CO-109 is described wrong, and it is wider.** `ProtectedCursor` is ported and tested. What is missing is that no control sets a cursor at all: no
hand over a link in text, none over a `HyperlinkButton`, no I-beam over a text box. The catalog has no link in text, only `HyperlinkButton`s. So with
the item as it is worded, criterion 1 would still fail. The fault is in the core and is the same on Windows and in the browser.

**CO-136 is right and was measured by accident.** CI renders the same pages on Ubuntu today and compares them for information: 71 of 83 pictures fail
against the Windows ones, with 0.16 % to 7.1 % different pixels, where 0.01 % is allowed. Glyphs are drawn by FreeType and not by DirectWrite. So
Linux needs pictures of its own, as the owner has decided, and no tolerance has to change for software frames.

**No compositor can do everything in CI.** Sway is the one for the blocking lane (fractional scale, input, hide, pictures). GNOME's mutter runs
without a screen too and can even send touch. It covers the title bar that winit draws. Weston 14 is out: only whole scales, and no way found to give
it a seat.

**The size budget of Linux will most likely break**, not the one of Windows. It has 362,934 bytes left, measured without any window code. The nightly
size job goes red when `hello` links the loop, and that can happen in phase 16 already. The owner has to decide.

**Primary recommendation:** Fix the cursor in the core and try the compositors in CI at once; both need no other phase. Build `uno-host-linux` as a
thin table on the loop of phase 16 when that is merged, with one rule for hidden windows. Every CI lane must prove which renderer drew and which scale
it had.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Loop, drawing order, fallback from GL to software, render thread | `uno-host-winit` (phase 16) | - | the same on three desktops |
| Window on Wayland or X11, GL display, pacing, seen or hidden | `uno-host-linux` | winit | the only place that knows which of the two systems runs |
| winit event to `InputEvent` (mouse, wheel, touch), cursor shape to winit | `uno-host-winit` | `uno-host-linux` chooses constants | macOS in phase 22 needs the same map |
| Key to virtual key by layout | `uno-host-linux` | `key_map` for the fallback | the keysym rule is Linux only |
| Which cursor an element shows | core, `uno-element` | host draws it | all hosts have the same fault today |
| When a frame is due, pauses, timers | core, `HostDriver` (phase 15) | - | D-95 |
| Fonts, settings at the start | phase 18 | - | this phase uses the committed fonts for pictures |
| Compositors, injected input, pictures | CI scripts in `tools/linux` | `cargo xtask image-diff` | no test code in the host |

There is no server, browser or database tier in this phase.

## Project Constraints (from CLAUDE.md)

- Rust only. WinUI's C++ is the source of truth, Uno's C# the guide. One upstream file to one Rust file, tests ported with the code, no `todo!()`.
- `winit` stays inside one host crate. The core never owns the loop and has no async runtime.
- Binary size is a design input: no registration at start, thin generics, function pointers instead of stored closures, optional parts behind
  features.
- Exact pins. No new dependency without asking. Conventional Commits. No push or pull request without approval.
- "Done" means: it builds and the relevant tests pass.
- Work runs through a GSD plan. Each plan gets its own worktree and a summary.
- FerroUI is reference only.

## 1. The hidden Wayland window and the first frame

### What winit does [VERIFIED, winit 0.30.13]

| Moment | Wayland | X11 |
|---|---|---|
| Create | commits once without a picture and waits until the compositor has configured the window (`wayland/window/mod.rs`, `Window::new`) | maps the window at once (`x11/window.rs:506-514`) |
| Seen first | when the first buffer is committed. The first `RedrawRequested` comes at once, so nothing special is needed | after the map, with `Expose` |
| Scale at the first frame | `scale_factor` starts at 1.0. The real one comes with an event | known before the window exists |
| `set_visible` | does nothing (`wayland/window/mod.rs:253`) | works |
| `is_minimized` | always `None` (`:368`) | reads `_NET_WM_STATE` (`x11/window.rs:864`) |
| `set_minimized` | `true` works, `false` only warns (`:436`) | works |
| "Hidden" | **no event.** The state `SUSPENDED` arrives and is filtered out (`wayland/window/state.rs:388`) | `Occluded`, only when completely covered (`x11/event_processor.rs:863-876`). A search of that file finds no `UnmapNotify`, so an unmapped window most likely gives no event [ASSUMED] |
| "Shown again" | the waiting `RedrawRequested` | `MapNotify` sends `Focused` again (`:806-822`), `Expose` sends `RedrawRequested` (`:883-898`) |

`request_redraw` on Wayland only sets a mark. After `pre_present_notify`, `RedrawRequested` is held back until the frame callback arrives
(`wayland/event_loop/mod.rs:486`, `wayland/window/state.rs:238-262`). Without `pre_present_notify` nothing holds the app back at all. On X11
`pre_present_notify` is empty (`x11/window.rs:1849-1851`).

### What the compositors do

| Compositor | Hidden window | Source |
|---|---|---|
| mutter 50.1 (GNOME) | no callback for a surface that is on no view; after 3 s the state `suspended` | [CITED: gitlab.gnome.org/GNOME/mutter 50.1 `src/wayland/meta-wayland.c:183-222`, `src/core/window.c:111` `#define SUSPEND_HIDDEN_TIMEOUT_S 3`] |
| sway 1.11 (wlroots 0.19) | callback only for a buffer with a primary output | [CITED: wlroots 0.19.0 `types/scene/wlr_scene.c:2370-2390`, sway 1.11 `sway/desktop/output.c:144-152`] |
| KWin (KDE) | no callback when minimised, on another desktop or with a locked screen. A window that is only covered still gets them (answers of developers in KDE bugs 467032 and 464217, from search results, not read in the source) | [ASSUMED] |

### How Uno does it

Uno draws nothing while the compositor sends no callback (`uno@ src/Uno.UI.Runtime.Wayland/Rendering/WaylandFrameScheduler.cs`) and removes the
callback when the drawing failed. An earlier version drew about ten frames a second for a hidden window only so that animations could end. Uno took
that out again (commit `b82120685a`, 2026-10-21). Its documentation names the result: "Composition (`Visual`) animations of a hidden window finish
only once it is shown again" (`uno@ doc/articles/features/using-wayland.md`, Limitations). One more part of that commit: a storyboard that runs on the
CPU gets a one-shot timer for its end.

So `.planning/research/PITFALLS.md:227` ("one-shot timer while hidden") and `SUMMARY.md:234` ("a window that closes and animates also when hidden")
describe more than phase 15 has decided. See Open Choice C-1.

### How `HostDriver` fits

`HostDriver` has what is needed: `next()` says `Next { draw, wake_at_ns }`, `set_visible(false)` stops drawing and the wakes of the framework, and
`set_visible(true)` owes a frame [VERIFIED: 15@crates/uno-element/src/host_driver.rs:52-60, 257-272, 353-365]. It needs no change. The host needs one
rule:

1. A frame is due: call `request_redraw` and note the time, if no time is noted.
2. `RedrawRequested` comes: clear the time. If the driver was hidden, call `set_visible(true)`. Draw.
3. The time is 1 s old, no frame is in flight, and all waiting events were handled: call `set_visible(false)`. Leave the request in winit. That second
   is one more wake for the loop, and only one.
4. X11 does the same with other signs: `Occluded(true)`, or `is_minimized()` when the focus is lost and a frame is due. Any `RedrawRequested` ends it.

Without step 3 the window would still draw nothing, but the blinking caret and the animation clock would go on waking the process, against D-03.

Rules that follow [ASSUMED as a design, from the code above]:

- **Call `pre_present_notify` directly before the commit**: before `swap_buffers` on the render thread, and before `buffer.present()` for software.
  Not when the frame starts.
- **After a frame that failed, do not wait for `RedrawRequested`.** Draw from the timer. Else the trap of the summary closes: callback requested,
  nothing committed, no event ever again. With the driver's pauses (`FrameOutcome::Later`) the timer exists already.
- **The render thread calls it**, so the window has to be shared across threads. On Linux winit's `Window` is `Send + Sync`; the Windows host holds it
  in `Rc` today (`15@crates/uno-host-win32/src/host.rs`, `start`). Use `Arc`.
- **Swap interval 0 on Wayland.** With interval 1 Mesa waits for a callback of its own inside `eglSwapBuffers`, and a hidden window blocks the thread
  [CITED: lists.freedesktop.org/archives/mesa-commit/2013-December/046696.html, gitlab.gnome.org/GNOME/gtk/-/merge_requests/5884, both through search
  results]. Uno sets 0 for this reason (`uno@ .../Rendering/WaylandEglGraphicsContext.cs`, `MakeCurrent`) and takes only an EGL configuration whose
  smallest interval is 0 and that has no multisampling (`WaylandEglConfig.cs`).
- **Closing needs no frame.** `CloseRequested` comes also for a hidden window, and `HostDriver::end` draws nothing. A test must prove it.

### Configure and size

The toolkit acknowledges a configure before winit's handler runs (`sctk: shell/xdg/window/inner.rs:74-79`), and the picture in the new size comes
later from the render thread. Uno got the connection closed by Weston for that when a window was maximised (commit `85e72fc041`). winit gives no way
to delay the acknowledgement. Weston is no target of this phase, but sway, mutter and KWin must be tested: maximise, restore and full screen while an
animation runs. If one of them closes the connection, the smallest fix is to draw that one frame before returning to the loop.

`EventLoop` ends with an error when the compositor closes the connection. The host must print the reason and end with an exit code, not hang.

## 2. Window frames

| Desktop | Who draws the frame | What works |
|---|---|---|
| KDE, sway | the compositor: winit asks for the server side and gets it | mouse and finger |
| GNOME | winit through `sctk-adwaita` 0.10.1, because mutter offers no such protocol [ASSUMED for mutter 50, from PITFALLS.md:228; the lane with mutter proves it] | mouse: move, eight resize edges, double click, buttons, menu. **Finger: nothing** |
| X11 | the window manager | both |

- **The finger.** winit looks up the window of the surface that was touched. The frame is made of subsurfaces that are no window, so the touch is
  dropped (`wayland/seat/touch/mod.rs:30`). `drag_window`, `drag_resize_window` and `show_window_menu` take only the serial of the pointer. So on
  GNOME a user with a touch screen cannot move, resize or close the window by finger. See Open Choice C-2.
- **The feature.** The five features `rwh_06, x11, wayland, wayland-dlopen, wayland-csd-adwaita-notitle` leave out the title font. Today the workspace
  says `winit = "=0.30.13"` with default features [VERIFIED: Cargo.toml:24], so `ab_glyph`, `owned_ttf_parser` and `ttf-parser` 0.25.1 are in
  `Cargo.lock`. `ttf-parser` has the advisory RUSTSEC-2026-0192 (STACK.md). The switch removes them, but it changes `Cargo.toml` and `Cargo.lock`,
  which the plans of other phases check as unchanged. **One plan must own it; best phase 16.**
- **Scale of the frame.** It is drawn at the next whole scale. At 125 % and 150 % it is drawn at 200 % and made smaller by the compositor: smooth, not
  pixel sharp. The pictures of the app do not contain it. Accept it with the title bar without text.
- **Dark frame.** `sctk-adwaita` starts the program `dbus-send` once to read the dark setting. `Window::set_theme` sets it directly. Do that from the
  theme the app uses, as soon as phase 18 provides it.
- If the frame cannot be made, winit only warns and the window has none. It can still be closed with the keyboard.

## 3. Scale

| | Wayland | X11 |
|---|---|---|
| Source | `wp_fractional_scale_v1` with a viewport. Without it whole numbers | in this order: the variable `WINIT_X11_SCALE_FACTOR`, XSETTINGS `Xft/DPI`, `Xft.dpi` in the resources, else the size of the monitor from RandR (`x11/util/randr.rs:40-53, 104-140`) |
| Steps | 1/120, as the protocol says | `dpi / 96` from the settings, steps of 1/12 from RandR |
| While running | `ScaleFactorChanged`, then always `Resized` in the same round | the same, after a change of the resources or the settings (`event_processor.rs:844-861`) |
| At the start | 1.0, then an event | right from the start |

- **Apply size and scale together**, with one call of `HostDriver::set_metrics`, at the end of the event round. Otherwise one frame has the new scale
  and the old size.
- **Do not trust the first frame on Wayland.** It can be drawn at 1.0. A capture must wait until the scale is the expected one, and check the size in
  pixels: 1024 x 720 DIPs [VERIFIED: apps/catalog/src/shell.rs:30 `pub const WINDOW: (f32, f32) = (1024.0, 720.0);`] are 1280 x 900 at 125 % and 1536
  x 1080 at 150 %. Both are whole numbers, so the window size is a good one for the pictures.
- **A trap:** a wrong value in `WINIT_X11_SCALE_FACTOR` ends the process with a panic (`x11/util/randr.rs:104-112`). Check it before the loop starts
  and print a clear message.
- **What "sharp" means.** On Wayland: the buffer has as many pixels as the surface on the screen. The test is exact: a screenshot of the compositor,
  cut to the window, must be equal to the picture that the app captured. Any scaling in between changes pixels. On X11 with a real X server it means:
  drawn at the scale of `Xft.dpi`. Inside a Wayland session an X11 window runs through XWayland, and then the compositor may stretch it. That is not
  in our hands.
- **CO-54** (moving between monitors) is not part of this phase; 20-06 only needs the change of scale of one monitor.

## 4. GL, and the change to software

### What is there

The Windows host makes GL in `create_gl_parts` and draws in `GlSurface` on the render thread, and software in `RasterTarget` on the render thread and
`SoftwareSurface` on the UI thread [VERIFIED: 15@crates/uno-host-win32/src/surfaces.rs:53-129, 175-248, 406-410]. The order "GL, GL once more,
software" is `next_step` (`host.rs:301`). Nothing in this needs Windows except the points below. Skia is ready: on a desktop it uses
`gr_glinterface_assemble_interface` [VERIFIED: crates/uno-gfx-skia/src/skia_gl_target.rs:99-106], which is the function for both GL and GLES.

### What fails on Linux, mostly without a message

Cause 1 is an error of the compiler. 2 and 3 end in a green run in software, because the fallback works. 4 to 6 give a wrong size or a wrong pace.

| # | Cause | Fix |
|---|---|---|
| 1 | `DisplayApiPreference::WglThenEgl` does not exist outside Windows (surfaces.rs:190) | the platform chooses: EGL first on both systems, GLX second on X11 |
| 2 | `with_alpha_size(8)` together with `compatible_with_native_window` (:194-197). winit gives an X11 window the visual of the screen, mostly 24 bits, unless a transparent one is asked for (`x11/window.rs:223-258`). No 8-bit-alpha configuration fits it (`glutin: api/egl/config.rs:198-203`) | alpha size 0 on X11, 8 on Wayland. Then the configuration need not exist before the window, and the order of phase 16 stays as on Windows |
| 3 | `parse_major` takes the text before the first dot (:310-312). "OpenGL ES 3.2 Mesa" gives no number, so 0, so "below 2.0" | take the first number in the text |
| 4 | `GlSurface::resize` stores the numbers only (:406-410). On Wayland the size of the buffer comes from `wl_egl_window_resize`, which glutin calls in `Surface::resize` (`glutin: api/egl/surface.rs:504-519`) | call it on every change |
| 5 | swap interval 1 | 0 on Wayland, 1 on X11; choose the configuration with `with_swap_interval(Some(0), None)` (`glutin: config.rs:256`) |
| 6 | the pacer of the software target calls `DwmFlush` | the platform gives the pace: the frame callback on Wayland, the refresh time of the monitor on X11 |

So **every GL lane must check that GL presented frames**, and with which renderer. Uno's script does the same: it searches its log for the chosen kind
of context (`uno@ build/test-scripts/linux-skia-runtime-tests.sh`).

**GL or GLES.** Uno uses only GLES 2 on Wayland. Our code makes a desktop GL context. Mesa offers both, and desktop GL is what the pictures of phase 3
were measured with. Use desktop GL and take GLES when it fails; glutin has both behind `ContextAttributesBuilder::with_context_api`.

**X errors.** winit has an own error handler, so an X error does not end the process (`winit: src/platform_impl/linux/mod.rs:653-702`). GLX needs
`register_xlib_error_hook` in `DisplayApiPreference::EglThenGlx` (`glutin: display.rs:473`).

**`glutin-winit` is not needed** and is not in `Cargo.lock`. STACK.md lists it. Its main use is the X11 visual, and point 2 avoids that.

### Software

`softbuffer` takes its buffers through `wl_shm` on Wayland and MIT-SHM on X11, in the format `Xrgb8888` (`softbuffer:
src/backends/wayland/buffer.rs:102, 142`). Two rules:

- `buffer_mut` on Wayland waits until the compositor has released the older buffer. With one frame in flight that is short. For a hidden window it
  could wait for long, which is one more reason to draw only on `RedrawRequested`.
- On the change from GL to software the EGL surface must be gone before softbuffer uses the same surface. The Windows host does that already (drop,
  then create).

WSLg here has no `/dev/dri`, so it is good for the software path only.

## 5. What the shared loop of phase 16 must offer

For the planner of phase 16. Without one of these, phase 20 has to change the loop again. Places are those of `15@crates/uno-host-win32/src/`.

**Structure**
1. Loop, drawing order, render thread and surfaces compile for Linux and macOS with no `windows-sys` type. The window is an opaque number (`u64`) for
   the core, as in `HostServices`.
2. The five winit features of section 2 with `default-features = false`, and no title font. `softbuffer` without `kms`. This changes `Cargo.lock`
   once.
3. One entry point `run_application` for every desktop, with a table of plain functions per platform (`DesktopPlatform` in SUMMARY.md). The options
   `--capture`, `--frames`, `--max-frames`, `--committed-fonts` and `--gl` work on each. `hello` and `catalog` have no `cfg(windows)` around their
   window code (`apps/catalog/src/main.rs:113, 186`).
4. The event loop is kept for more than one run (15-08 does that with `run_app_on_demand`; winit has it on both Linux systems).
5. Changes to window attributes before the window is made: app id and class name, no fixed position on Linux, theme of the frame.

**Drawing**
6. `Arc<Window>`, and a hook "directly before the commit" on the thread that commits: `swap_buffers` on the render thread, `present` on the UI thread.
   Linux calls `pre_present_notify` there.
7. A way to draw that does not go through `RedrawRequested`, for the retry after a failed frame.
8. `RedrawRequested` tells the platform "the system lets us draw". The platform decides seen or hidden, and can ask for one more wake time. Exactly
   one place calls `HostDriver::set_visible`. Windows: size 0. X11: `Occluded` and `is_minimized`. Wayland: the missing callback. macOS: `Occluded`.
9. The platform gives: the GL display preference, alpha size, swap interval, the pace of the software target, and the order of surfaces to try.
10. `GlSurface::resize` resizes the glutin surface. The version is parsed from "OpenGL ES" texts too.
11. `next_step` stays as it is, and the run **reports which surface presented**, in a form a test can read.

**Scale**
12. No monitor query before the window exists (`first_metrics`, host.rs:1353, asks Windows at a fixed point). Start with the scale of the window and
    take the first event.
13. `ScaleFactorChanged` and `Resized` of one round become one `set_metrics`. The capture can wait for a given scale.

**Input**
14. A shared function from winit's `CursorMoved`, `CursorEntered`, `CursorLeft`, `MouseInput`, `MouseWheel` and `Touch` to `InputEvent`, which takes
    plain numbers. Windows keeps its `WM_POINTER` path. Phase 16 only has to give the place and the names; 20-04 fills it.
15. The key path takes the virtual key and the scan code from the platform (`MapVirtualKeyW` in host.rs:394-398 is Windows only), and drops keys with
    `is_synthetic`. Nothing in the host looks at `is_synthetic` today.
16. `set_cursor` of `HostServices` ends at the platform, not at a window procedure.
17. The table of services is per platform. Entries that phase 21 fills (clipboard, launcher, input method) are empty and do not fail.

**Size**
18. When `hello` uses the loop on Linux, its Linux size grows by all window code at once. Phase 16 must measure it and report it. See section 9.

## 6. Input

### Mouse, wheel and trackpad

`InputEvent` has the kinds `UNO_INPUT_POINTER_ENTER: u32 = 1`, `UNO_INPUT_POINTER_LEAVE: u32 = 2`, `UNO_INPUT_POINTER_MOVE: u32 = 3`,
`UNO_INPUT_POINTER_DOWN: u32 = 4`, `UNO_INPUT_POINTER_UP: u32 = 5`, `UNO_INPUT_POINTER_WHEEL: u32 = 6`, `UNO_INPUT_POINTER_HWHEEL: u32 = 7`,
`UNO_INPUT_POINTER_CANCEL: u32 = 8` [VERIFIED: crates/uno-host/src/input_event.rs:18-32]. Phase 17 adds the flag `UNO_INPUT_FLAG_PRECISE_WHEEL` (bit
14) and the field `wheel_distance` in DIPs, and in 17-04 the rule `WheelRun` that tells a notch from a touchpad [planned in 17@17-01-PLAN.md,
17-04-PLAN.md; not in the code yet]. 20-04 depends on both.

| winit event | Meaning | To `InputEvent` |
|---|---|---|
| `LineDelta` with whole numbers | a notch of a wheel | wheel, 120 per line, no precise flag |
| `PixelDelta` (Wayland, when the event has no whole steps; `wayland/seat/pointer/mod.rs:200-206`) | trackpad | precise, `wheel_distance = pixels / scale` |
| `LineDelta` with a fraction (X11 trackpad; `x11/event_processor.rs:1162-1167`) | trackpad | precise. One line is a notch, so 100 DIPs with D-10 of phase 17 |

- **One rule for X11**: `delta = lines * 120`, then `WheelRun`. Uno computes the same delta from the raw value (`uno@
  src/Uno.UI.Runtime.X11/Devices/Input/X11PointerInputSource.XInput.cs:241-244`). On Wayland Uno counts 10 units per notch
  (`WaylandPointerInputSource.cs:185-186`); we do not need that, because we have real pixels.
- **Sign.** winit gives a positive y for "content moves down", which is a positive `MouseWheelDelta`. Horizontal is the other way round on Windows
  (positive is to the right). Write one test per direction; the real direction on a trackpad with "natural scrolling" is a check by the owner.
- **Keep the rest.** `wheel_delta` is a whole number; keep what rounding leaves over, as 17-01 asks.
- **What winit loses:** the end of a trackpad movement on X11 (the 150 ms rule of 17-04 covers it), the source of the scrolling, steps finer than a
  notch on Wayland with new wheels (SCTK binds `wl_seat` up to version 7, which has no `axis_value120`), pinch, pen and pressure. The last three are
  out of scope.
- **Ids.** All mouse events get one fixed pointer id. Uno used the id of the wrong device once and that broke NavigationView (`b6ba75ee3f`).
- **Capture.** Both systems send events outside the window while a button is held. `on_pointer_capture` needs no work.

### Touch

- Each finger has an id. The id of the mouse must not collide with it: shift the finger ids by a fixed number. `UNO_INPUT_FLAG_PRIMARY` belongs to the
  first finger only [VERIFIED: input_event.rs:62-64 `UNO_INPUT_FLAG_PRIMARY: u32 = 1 << 2`]; the map has to keep the list of fingers that are down,
  because "a press with this flag ends every older finger that the core still has" (same lines).
- Wayland sends `Cancelled`; X11 never does. So on X11 a finger that is down when the window loses the focus or is hidden must be cancelled by the
  host: one `PointerCancel` per finger.
- **X11 sends a `CursorMoved` with the first touch** (`x11/event_processor.rs:1385`). Without a filter every tap also hovers as a mouse. Drop a
  `CursorMoved` that comes with a `Touch` in the same round of events at the same place.
- After a touch the mouse pointer is hidden by the compositor. Nothing to do.

### Keyboard

- **The virtual key must come from the layout.** The shared `virtual_key` maps the place of the key [VERIFIED:
  15@crates/uno-host-win32/src/key_map.rs:37-201]. With a French layout Ctrl+A would then be Ctrl+Q. Uno maps the symbol (`uno@
  src/Uno.UI.Runtime.Linux/Input/LinuxKeyMap.cs`) and looks at the other levels when that gives nothing (`XkbKeyboard.cs:113-131`). With winit: first
  `key_without_modifiers()`, a letter or digit gives the key; if it is not in the Latin range (Cyrillic, Greek) or a digit is on the second level
  (French), use the place of the key. Test with US, French, German and Russian. The Windows host has the same fault on a French layout today; that is
  a finding for the owner, not work of this phase.
- **Numpad without NumLock:** the place says `Numpad1`, the symbol says `End`. Take the named key first.
- **Dead keys** work in winit: the dead key gives `Key::Dead` and no text, the next key gives the composed text, and a sequence that is broken gives
  none (`winit: src/platform_impl/linux/common/xkb/mod.rs:255-345`). `text_with_all_modifiers` gives the composed text first. Windows often gives two
  characters there; no special case is needed on Linux.
- **Repeat.** Wayland: winit makes the repeats with the rate of the compositor. X11: winit asks for detectable repeat (`x11/window.rs:516-527`), which
  is the fix of Uno's `ac564bba37`. Both set `repeat`.
- **Focus.** X11 sends made-up presses and releases when the focus changes (`is_synthetic`). Drop them; the host already releases held keys itself
  (`key_map::release_all`).
- **Scan code.** Give the evdev number (`PhysicalKeyExtScancode`), which equals the PC set 1 code for the keys of the main block.
- `libxkbcommon-x11.so.0` is loaded at the start on X11. If it is missing, the loop cannot be made; the message must name the library.

### Cursor and activation

- `set_cursor` maps the shapes `ARROW = 0`, `CROSS = 1`, `HAND = 3`, `HELP = 4`, `IBEAM = 5`, `SIZE_ALL = 6`, `SIZE_NORTHEAST_SOUTHWEST = 7`,
  `SIZE_NORTH_SOUTH = 8`, `SIZE_NORTHWEST_SOUTHEAST = 9`, `SIZE_WEST_EAST = 10`, `UNIVERSAL_NO = 11`, `UP_ARROW = 12`, `WAIT = 13`, `PIN = 14`,
  `PERSON = 15`, `APP_STARTING = 16` and `NO_CURSOR = u32::MAX` [VERIFIED: crates/uno-element/src/input_cursor.rs:30-65] to winit's `CursorIcon`;
  `NO_CURSOR` is `set_cursor_visible(false)`. `Pin` and `Person` have no match: use the hand, as Uno does for shapes it does not know [ASSUMED]. A
  missing theme leaves the arrow.
- `Activated` and `Deactivated` come from `Focused`. On Wayland that is the focus of the keyboard, so a compositor without a keyboard never activates
  the window.

### The border to phase 21

Phase 20 delivers keys, `Character` events and dead keys. It does **not** call `set_ime_allowed(true)`. With it, winit opens an input method and sends
`Ime` events, and on X11 key presses go through XIM first. Everything from `Ime` on, with the place of the candidate window and the contract of phase
17 (`TextEdit`, planned kind 21), is phase 21. winit ignores `DeleteSurroundingText` on Wayland (`wayland/seat/text_input/mod.rs:152`), which is phase
21's problem.

## 7. CO-109 and CO-136

### CO-109: the item is stale, the fault is real and wider

"`ProtectedCursor` is not ported, so there is no hand over a link in text" (v1.0-CARRYOVER.md:236).

- **Ported:** `resolve_cursor` walks the ancestors and `update_cursor` tells the host [VERIFIED: crates/uno-element/src/input_cursor.rs:213-231,
  pointer_input.rs:387-419]. Four of the six `When_ProtectedCursor_*` rows of `Given_InputManager` are "ported". Both hosts draw the shape.
- **The cause:** no control ever sets a cursor. A search for `PROTECTEDCURSOR` and `IBeam` outside of `input_cursor.rs` finds nothing in
  `crates/uno-element/src`.

| Where | WinUI | Uno | Here |
|---|---|---|---|
| Link in a TextBlock | hand, `winui@ src/dxaml/xcp/core/text/TextBlock/TextBlock.cpp:3488` | hand, `TextBlock.cs:683-688` | nothing. `on_pointer_moved` returns unless text is being selected (`text_selection.rs:371-388`) |
| TextBlock with selection | I-beam, `:2414, :3507` | I-beam | nothing |
| `HyperlinkButton` | hand, `HyperLinkButton_Partial.cpp:32` | nothing | nothing; the file says so (`buttons/hyperlink_button.rs:24`) |
| TextBox, PasswordBox | I-beam through the text view, `TextBoxView.cpp:1488` | I-beam on `ContentElement`, `TextBoxCore.cs:600` | nothing |
| Delete, reveal and query button in them | arrow, `TextBox_Partial.cpp:868`, `PasswordBox_Partial.cpp:571`, `AutoSuggestBox_Partial.cpp:807` | arrow by default | arrow, by luck |

**The catalog has no link in text.** Its only links are two `HyperlinkButton`s (`apps/catalog/pages/Buttons.xaml:22-23`). So criterion 1 rests on the
third row of this table, which the item does not name.

**How to fix it once.** WinUI does not write to `ProtectedCursor`. Each element has an own cursor beside it, and the walk takes the first of either
(`InputServices.cpp:1109-1130`). `SetCursor` then updates at once (`framework.cpp:3249`). Uno writes into `ProtectedCursor`, which overwrites a value
of the app. Take WinUI's way (Open Choice C-3): one sparse value per element, one more line in `resolve_cursor`, and setters in the five places. The
order is already right: `update_cursor` runs after the handlers of the move.

**Tests.** The two rows that wait in `Given_TextBlock` (`When_Hyperlink_Hovered_Then_HandCursor_Wins_Over_Selection`,
`When_Hyperlink_Hovered_Without_Selection_Then_Hand_Else_Null`) can be ported now. The two rows `When_ProtectedCursor_Scrolled` and
`..._Scrolled_PointerCaptured` are ignored in Uno itself (issue 15509) and stay as they are, with a corrected reason. Own tests: HyperlinkButton,
TextBox, PasswordBox, and a `ProtectedCursor` of the app over a link, which wins.

No picture changes: the cursor is not in any capture.

### CO-136: true, and the fix is not a new number

The values for GL are `channel_threshold = 6` and `max_diff_fraction = 0.0007` [VERIFIED: image-diff-policy-gl.toml:34-35]. They come from one capture
at 100 % and one at 150 %, on one Windows PC, against the software pictures of Uno (lines 12-33). They say nothing about Mesa. Section 8 shows how
Linux avoids new numbers for software. For GL there is no honest way around a measurement; see Open Choice C-4.

## 8. CI: compositors, input and pictures

### The runner

`ubuntu-latest` is `ubuntu-26.04` [CITED: github.com/actions/runner-images README]; CI ran on image 20261220.41.1 on 2027-01-01 [MEASURED: CI run
53135327910]. `xvfb` is on the image, no compositor and no Mesa GL package is listed [CITED: runner-images `Ubuntu2604-Readme.md`]. From apt of 26.04:
sway 1.11, mutter 50.1, weston 14.0.2, kwin 6.6.7, Mesa 26.2.4, grim 1.4.0, wtype 0.4, xdotool 3.2016, openbox or fluxbox [MEASURED: `apt-cache` in
WSL, same release]. Write the label `ubuntu-26.04` into the new jobs: a later move of `ubuntu-latest` would change Mesa, and with it the pictures.

Packages that winit, glutin and Skia load while running: `libwayland-client0 libwayland-egl1 libxkbcommon0 libxkbcommon-x11-0 libx11-xcb1 libxcursor1
libxi6 libegl1 libgl1 libgl1-mesa-dri libfontconfig1` [ASSUMED as a list; Uno installs a similar one].

### Which compositor

| Needed | Xvfb + openbox | sway 1.11 | mutter 50.1 | weston 14.0.2 | kwin 6.6.7 |
|---|---|---|---|---|---|
| Runs without a screen | yes | `WLR_BACKENDS=headless` | `--headless --virtual-monitor` | `--backend=headless` | `--virtual` |
| 125 % and 150 %, also while running | `Xft.dpi` with `xrdb` | `swaymsg output ... scale 1.25` | `gdctl set --scale` | **no**, a whole number | `--scale`, at the start |
| A keyboard, so that `Focused` comes | yes | with a virtual keyboard (`wtype`) | with a remote desktop session | no option for a seat found | unknown |
| Mouse, wheel, keys | xdotool | `swaymsg seat - cursor`, `wtype` | `NotifyPointer*`, `NotifyKeyboard*` over D-Bus | needs a test plugin that is not in the package | fake input protocol, not checked |
| **Touch** | no | none found in its commands | **`NotifyTouchDown/Motion/Up`** | only the test plugin | not checked |
| Hide and show | `xdotool windowminimize` | `move scratchpad`, `scratchpad show` | the title bar or keys | no | scripts |
| Draws the frame | openbox | the compositor; `border csd` asks the app | **never, so the app does** | never | the compositor |
| Screenshot | `xwd` | `grim` | only through PipeWire | - | - |

Sources [CITED]: sway 1.11 `sway/sway.5.scd:106-111`, `sway-output.5.scd:73-78`, `sway/commands/seat/cursor.c:13`; mutter 50.1
`org.gnome.Mutter.RemoteDesktop.xml:87-209`, `src/core/meta-context-main.c:377-385`, `tools/gdctl`; weston 14.0.2 `frontend/main.c:746-762`
(`--scale`, and no option for a seat), `protocol/weston-test.xml`; kwin 6.6.7 `src/main_wayland.cpp:327-346`. GTK runs its own tests with `mutter
--headless --wayland --no-x11 --virtual-monitor 1024x768` (gtk `.gitlab-ci/run-tests.sh`), and Uno its Wayland tests on headless Weston with GLES on
Mesa's software driver, at scale 1 only. So both ways are in daily use elsewhere.

**Lanes**

| Lane | Blocks | What it proves |
|---|---|---|
| X11: Xvfb and openbox, software and GL | yes | every page, mouse, keys, hide and show, close, 125 % and 150 % |
| Wayland: sway, software and GL | yes | the same |
| Wayland: mutter, one page | no, at first | the title bar of the app, touch, the state "suspended" |
| Real GNOME and KDE | the owner | everything else |

### Pictures

CI draws all catalog pages without a window on Ubuntu today and compares them with the Windows ones for information [MEASURED: CI run 53135327910, job
`image-diff (ubuntu-latest, true)`]:

- 83 compared, 71 fail. Differing pixels of the failing ones: 0.16 % to 7.08 %; the 65 catalog pages 0.16 % to 1.07 %, half of them below 0.38 %.
  Allowed are `channel_threshold = 4` and `max_diff_fraction = 0.0001` [VERIFIED: image-diff-policy.toml:22-23], that is 0.01 %.
- Scenes without text pass. So it is the glyphs, as in the browser.
- The compiled and the loaded theme give exactly the same pictures on that runner (0 pixels). So drawing repeats exactly on one machine.

**Two layers, both with the unchanged strict policy:**

1. **Window against no window, in one run.** The software capture of the live window against the headless picture of the same job, as Windows does
   (`ci.yml:435-443`). Needs no committed file and no owner. X11 and Wayland must give the same file. This layer can block from the first day.
2. **Committed Linux pictures**, `tests/golden-linux/`, made by a dispatch that uploads an artifact, as for the browser (`ci.yml:587-618`). The owner
   reviews it; later runs must pass. This finds a change of drawing that layer 1 cannot see, because it changes both sides. Recommended set: the ten
   pages and Settings [VERIFIED: apps/catalog/src/pages.rs:32-50] in the light theme at 125 % and 150 %, and `Buttons` and `TextInput` in dark and
   high contrast: 26 pictures. Themes and states are covered by the Windows set.

**Third, GL:** the same pages on Mesa's software GL. Neither policy was measured for it. Run with `--measure`, upload, do not block, until the owner
has chosen (C-4). What blocks: GL presented, the picture has the right size and is not empty.

**Stability.** Software frames depend on libSkiaSharp (pinned) and the fonts (committed); they should not move. GL frames depend on Mesa from apt,
which is not pinned: an update can move them on any day. Start of a compositor, focus and time limits are the usual reason for flaky lanes: wait for
the socket, for "configured" and for the first frame, never for a fixed time. Put a limit around `apt-get`; Uno lost many hours there.

**Where the tests live.** The jobs `tests (ubuntu-*)` are required and have no display. Live tests must need a variable of the lane (for example
`UNO_LINUX_WINDOW=sway`) and say "skipped" without it, and the lane must fail when a test was skipped. The tests need the main thread, so `harness =
false`, as `surface_loss_win32`. One job for both systems, x64 only, saves a second build. The arm64 job took 39 minutes of 130, so a build of the
window code fits there too; no window runs there.

**A new job is not a required check by itself.** Making it one is a setting of the repository and a matter for the owner.

## 9. Skia, fonts and size

- **libSkiaSharp**: `tools/fetch-skia.ps1` already fetches and verifies the package `skiasharp.nativeassets.linux` for x64 and arm64, and CI uses it
  on both. 12.5 and 12.4 MB, glibc 2.27 or newer, and the system library `libfontconfig.so.1` [CITED: .planning/research/STACK.md:96]. One trap: both
  processors share one cache path, so a checkout used from x64 and arm64 fetches again.
- A system without fontconfig cannot load Skia at all. Say so in the error text; Ubuntu, GNOME and KDE have it.
- **glibc of our program** is that of the machine that builds it: 2.43 on 26.04. A program built there does not start on older systems. That matters
  for a release, not for this phase; note it for the phase that makes packages.
- **Fonts**: `uno-text/system-fonts` uses `fontique` with `fontconfig-dlopen` on Linux already (`crates/uno-host-win32/Cargo.toml:51-52`). Which fonts
  apps see is phase 18 (REND-06). All pictures of this phase use the committed fonts.

**Size.** The limits are `max_bytes = 7119974` for Windows and `max_bytes = 7621622` for Linux, measured `7258688` on 2026-12-22 [VERIFIED:
size-budget.toml:28-35].

- Windows: all Linux code is behind `cfg`, so only 20-01 and perhaps 20-04 count. Limit 3,500 bytes together, of about 107,000 that are free and
  55,000 that phases 15, 25 and 28 want.
- Linux: 362,934 bytes are free. The first link of winit, softbuffer, glutin, the Wayland and X11 crates and `tiny-skia` will most likely be more than
  that [ASSUMED]. STACK.md counts 79 crates. The `size` job runs at night and on dispatch only (`ci.yml:223-252`), so it does not block a merge, but
  it will be red. D-90 forbids to raise the number. See C-5.

## 10. Upstream tests

| Upstream (Uno) | Rows | State here | Plan |
|---|:---:|---|---|
| `Uno.UI.UnitTests/Windows_UI_Input/Given_X11PointerCoordinateMath.cs` | 4 | no tracker row at all. winit does this sum for us (`x11/` sends finished positions), so port them only if our map does sums of its own; else write a tracker row "done by winit" | 20-04 |
| `Uno.UI.UnitTests/Windows_UI_Input/Given_X11TitleBarDecorations.cs` | 5 | no tracker row. They test Uno's own window code, which winit replaces. Tracker row with that reason | 20-04 |
| `Given_TextBlock.cs`, two `When_Hyperlink_Hovered_*` rows | 2 | waiting | 20-01 |
| `Given_InputManager.cs`, `When_ProtectedCursor_Scrolled`, `..._Scrolled_PointerCaptured` | 2 | waiting; ignored in Uno itself | 20-01 corrects the reason |
| `Given_Wayland_ImeSession.skia.cs`, `Given_AtspiRoleMap.cs`, `Given_AtspiTextSegmentation.cs` | - | belong to phase 21 | none |

WinUI has no tests for this: it runs on Windows only. Uno runs its whole runtime suite in the Linux lanes. We cannot do that in a window; the same
suites already run without a window on Ubuntu.

## 11. Files shared with other open phases

| File | Who else | What to do |
|---|---|---|
| `Cargo.toml`, `Cargo.lock` | 16 (winit features), 20-03 (new crate) | one owner for the winit change: phase 16 |
| `crates/uno-host-winit/*`, desktop `host.rs`, `surfaces.rs`, `key_map.rs` | 15 (still open), 16, 17-08, 18, 22 | 20-03 to 20-06 start after 16 and 17 are merged |
| `crates/uno-host/src/input_event.rs`, `wheel.rs` | 17-01, 17-04 | only read here |
| `text_editing/text_box.rs`, `password_box.rs`, `text_selection.rs` | 17-03, 17-05, 17-06, 17-07, 19, 28 | 20-01 adds a line or two in each. The second one to merge takes both |
| `buttons/hyperlink_button.rs`, `dropdowns/auto_suggest_box.rs` | 19 | the same |
| `pointer_input.rs` | 17-01, 17-04 | not changed here |
| `.github/workflows/ci.yml` | 22, 23, 24 | only 20-07 changes it. 20-02 uses a file of its own |
| `size-budget.toml`, `image-diff-policy*.toml`, `tests/golden/` | nobody without the owner | not changed here |

## Standard Stack

No new version. All are in `Cargo.lock` today and in STACK.md.

| Part | Version | Use | Notes |
|------|---------|-----|-------|
| `winit` | 0.30.13 | window, events, both systems | features `rwh_06, x11, wayland, wayland-dlopen, wayland-csd-adwaita-notitle`, no defaults |
| `glutin` | 0.32.3 | EGL and GLX | features for Wayland and X11 are on by default |
| `softbuffer` | 0.4.8 | software frames | without `kms`, which removes `drm` |
| `raw-window-handle` | 0.6.2 | handles between them | |
| `uno-host-linux` | new crate of this repository | the Linux table | member of the workspace only |

**Not used:** `glutin-winit` (section 4), `wayland-client` and `x11rb` directly, any D-Bus crate (phase 21).

**Test tools on the CI machine, from apt, not crates:** sway, grim, wtype, xdotool, openbox, xrdb, Mesa; mutter and a Python script for the GNOME
lane. In the GNOME lane `python3-gi` and `pipewire` may be needed too [ASSUMED].

## Package Legitimacy Audit

No new package is installed: each crate above is in `Cargo.lock` at `18665065` (winit, softbuffer, glutin, wayland-client 0.31.15, x11rb 0.13.2,
sctk-adwaita 0.10.1, tiny-skia 0.11.4, drm 0.14.1) and was approved with STACK.md. Two go away or can go away: `ttf-parser` (with the winit features)
and `drm` (with softbuffer's). Removed: none. Flagged: none.

## Architecture Patterns

### System Architecture Diagram

```
   compositor or X server
      |            ^                         ^
  events           | commit (buffer)         | commit (GL swap)
      v            |                         |
   winit loop (uno-host-winit) ---- "frame is due" ----> request_redraw
      |  \                                   |
      |   \-- mouse, wheel, touch, keys --> map to InputEvent --> HostDriver --> core
      |        (keys by layout: linux)                              |
      |                                                             v
      |   RedrawRequested ----------------------------------> Next { draw, wake_at }
      |        |                                                    |
      |   nothing for 1 s? --> set_visible(false)          wake timer, one deadline
      |   it came while hidden? --> set_visible(true)
      v
   next_step: GL (EGL, GLES, GLX on X11) -- fails twice --> software
      |                                                       |
   render thread                                          render thread draws,
   hook before the commit, swap                           UI thread: hook, present
```

### Pattern 1: A platform is a table of functions
**What:** plain function pointers and a few constants, as `HostServices` already is. **When:** everything of section 5 that says "the platform
decides". **Why:** no trait objects, no generics over the whole loop, small program.

### Pattern 2: Visibility has one owner
One small state (asked at, hidden) with pure functions: time in, decision out. It can be tested without a window. All events only feed it.

### Pattern 3: Map functions take numbers
winit's `KeyEvent` cannot be built outside winit, so a function that takes it cannot be tested. Pass the key, the text, the place and the state as
plain values.

### Pattern 4: A lane proves its own conditions
Each run prints system, renderer, scale and size in pixels. The script compares them with what the lane is for. Without this, a GL lane that fell back
to software stays green.

### Files

```
crates/uno-host-linux/
  src/lib.rs          the table, run_application, choice of Wayland or X11
  src/surfaces.rs     GL display, configuration, order to try
  src/visibility.rs   the rule of section 1, pure
  src/key_map.rs      symbol to virtual key
  tests/window_linux.rs   live, harness = false, asks for UNO_LINUX_WINDOW
crates/uno-host-winit/src/   pointer_map.rs, cursor.rs: shared with macOS
tools/linux/          lane-x11.sh, lane-sway.sh, lane-mutter.sh, mutter_input.py
tests/golden-linux/   only after the owner's review
```

### Anti-Patterns to Avoid
- **Drawing for a hidden window** so that something "finishes". Uno did and took it out.
- **A timer that polls every frame** on Wayland instead of the frame callback.
- **Raising a tolerance** until Linux passes against the Windows pictures.
- **A fixed sleep** in a lane.
- **Linux code in shared files behind `cfg`** where a row of the table does it.

## Don't Hand-Roll

| Problem | Don't build | Use | Why |
|---------|-------------|-----|-----|
| Wayland and X11 protocols | own clients | winit | five lost details do not pay for two window systems |
| Title bar on GNOME | own drawing | `sctk-adwaita` | accepted by the owner |
| Dead keys, compose, repeat | tables and timers | winit with xkbcommon | done and correct |
| EGL and GLX loading | `dlopen` and tables | glutin | four traps are listed, all small |
| Scale on X11 | reading XSETTINGS | winit | it follows changes too |
| Trackpad or wheel | own guess | `WheelRun` of 17-04 | one rule on all systems |
| Picture comparison | new tool | `cargo xtask image-diff` | policies are fixed there |
| Screenshot in a lane | own protocol client | `grim`, `xwd` | |

## Common Pitfalls

### Pitfall 1: The frozen window
**What goes wrong:** the window never draws again after one failed frame. **Why:** the callback was requested, nothing was committed. **Avoid:** hook
directly before the commit; retry by timer. **Sign:** it only happens after losing the GPU or hiding at the wrong moment. Test: make one present fail
in the live test, then wait for the next frame.

### Pitfall 2: Green GL lane, software frames
See section 4. **Avoid:** the run reports its surface and the lane checks it.

### Pitfall 3: The first picture at 100 %
**Why:** Wayland tells the scale after the window exists. **Avoid:** wait for the expected scale, check pixels.

### Pitfall 4: A busy UI thread looks like a hidden window
**Why:** if the app computes for two seconds, `RedrawRequested` waits in the queue and the time limit has passed. **Avoid:** judge only after all
waiting events were handled. If it still happens, the next `RedrawRequested` repairs it; only one frame is late.

### Pitfall 5: A tap hovers
X11 sends `CursorMoved` with the first touch. See section 6.

### Pitfall 6: Shortcuts on a French keyboard
See section 6. Tests with the US layout do not show it.

### Pitfall 7: Buffer with the old size after a resize
**Why:** Mesa keeps the back buffer while the context is current, so a new size counts only after the next swap (glutin, docs of `Surface::resize`).
**Avoid:** resize before drawing, release and bind the context again when the sizes differ. Uno draws into a texture of its own and copies it.
**Sign:** one stretched frame while resizing. The lane compares the size of the captured buffer after each step.

### Pitfall 8: Variables that leak into a lane
`WAYLAND_DISPLAY` of the shell makes an "X11" run a Wayland run. Each lane removes the other variable, and the run prints the system it uses.

### Pitfall 9: A new lane that only runs on main
`workflow_dispatch` works only for a workflow that is on the default branch. The first runs of 20-02 need a `pull_request` trigger with a path filter.

## Code Examples

These are sketches for the planner, not checked by a compiler. Names that do not exist yet are [ASSUMED].

### The visibility rule

```rust
/// Pure. `asked_at`: when a frame was asked for and has not been let through.
pub struct Visibility { asked_at: Option<u64>, hidden: bool }

const LIMIT_NS: u64 = 1_000_000_000;

impl Visibility {
    pub fn asked(&mut self, now: u64) { self.asked_at.get_or_insert(now); }
    /// RedrawRequested. True when the driver has to be told "seen".
    pub fn let_through(&mut self) -> bool { self.asked_at = None; std::mem::take(&mut self.hidden) }
    /// After all waiting events. True when the driver has to be told "hidden".
    pub fn judge(&mut self, now: u64, in_flight: bool) -> bool {
        let late = self.asked_at.is_some_and(|t| now.saturating_sub(t) >= LIMIT_NS);
        if self.hidden || in_flight || !late { return false; }
        self.hidden = true;
        true
    }
    /// One more wake for the loop.
    pub fn deadline(&self) -> Option<u64> { self.asked_at.filter(|_| !self.hidden).map(|t| t + LIMIT_NS) }
}
```

### The version of GL and GLES

```rust
/// "4.6 (Core Profile) Mesa ..." and "OpenGL ES 3.2 Mesa ..."
fn parse_major(version: &str) -> Option<i32> {
    version.split(|c: char| !c.is_ascii_digit()).find(|s| !s.is_empty())?.parse().ok()
}
```

### The cursor of an element, beside the one of the app

```rust
// In the walk of resolve_cursor, for each element from the hit one upwards:
if let Value::Object(cursor) = node.get_value(PropertyIndex(PROP_UIELEMENT_PROTECTEDCURSOR)) { return protected_shape(&cursor); }
if let Some(shape) = element_cursor(&node) { return shape; }   // set by the control, sparse
```

### A lane with sway

```sh
export WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman
env -u DISPLAY sway -c tools/linux/sway.conf &        # the config names the output size and scale
# wait for the socket, then for the line of the app that names system, renderer, scale and size
swaymsg output HEADLESS-1 scale 1.25
swaymsg '[app_id="catalog"]' move scratchpad          # hide
```

## State of the Art

| Old | Now | Effect here |
|-----|-----|-------------|
| GNOME with an X11 session | GNOME 50 has none [CITED through search results: gnome 50 release coverage] | "X11 on GNOME" means XWayland |
| KDE with both | Plasma 6.6 on Kubuntu 26.04 starts Wayland; the X11 session is an extra package. Plasma 6.8 is to be Wayland only [CITED: blogs.kde.org/2025/11/26, through search results] | the real X11 session for the owner is Plasma with that package |
| Drawing for hidden windows | frames stop, the state `suspended` tells | section 1 |
| Whole scales | `wp_fractional_scale_v1` | 125 % and 150 % are exact |

## Suggested plans

Limits are bytes of the Windows program. "Needs" are other phases or plans; the roadmap says 20 depends on 17 and 18, but two plans need neither.

| Plan | Wave | Needs | Content | Limit |
|------|:---:|---|---------|:---:|
| **20-01** The hand over links | 1 | nothing | Red tests first. The cursor of an element, HyperlinkButton, link and selection in TextBlock, TextBox, PasswordBox, the small buttons. Two rows of `Given_TextBlock`. Tracker, carry-over text. Files: `input_cursor.rs`, `hyperlink_button.rs`, `text_selection.rs`, `text_box.rs`, `password_box.rs`, `auto_suggest_box.rs`, `tests/input_rows.rs` | 2,500 |
| **20-02** Compositors on the CI machine | 1 | nothing | `.github/workflows/linux-window.yml` and `tools/linux/`: install, start, scale, input, screenshot for X11, sway and mutter with a small program from apt. Measures time and how often it fails in 20 runs. Settles A1 to A4, and A5 and A6 as far as a small program can. The workflow has a step "build and run the tests of `uno-host-linux` in this compositor" that is skipped until the crate exists | 0 |
| **20-03** The crate `uno-host-linux` | 2 | 16, 17, 20-02 | Table, choice of system, GL order, software, report line. `hello` and `catalog` open on both. Size measured. Files: the new crate, `Cargo.toml`, `Cargo.lock`, the two `main.rs` | 0 |
| **20-04** Mouse, wheel, touch and cursor for winit | 2 | 16, 17 | `uno-host-winit/src/pointer_map.rs`, `cursor.rs` with tests from recorded values. Tracker rows of section 10. Used by macOS too | 1,000 |
| **20-05** Input on Linux | 3 | 20-02, 20-03, 20-04 | Wires the map, `key_map.rs` with four layouts, focus, cancel, live tests with injected input. Files: `uno-host-linux/src/lib.rs`, `key_map.rs`, `tests/input_linux.rs` | 0 |
| **20-06** Scale and the hidden window | 4 | 20-02, 20-05 | `visibility.rs`, `surfaces.rs`, `lib.rs`; hide, show, close hidden, a failed frame, change of scale, maximise. `tests/window_linux.rs` | 0 |
| **20-07** The blocking lanes | 5 | 20-02, 20-06 | `ci.yml`, `tools/linux/lane-x11.sh`, `lane-sway.sh`: all pages on X11 and sway, software against the headless pictures, GL measured and uploaded, renderer and scale checked; the dispatch that makes the Linux pictures | 0 |
| **20-08** The GNOME lane | 5 | 20-02, 20-06 | `tools/linux/lane-mutter.sh`, `mutter_input.py`, `linux-window.yml`: title bar, touch, suspended. Deviation for touch on the title bar | 0 |
| **20-09** Pictures and size for the owner | 6 | 20-07 | `tests/golden-linux/` from the artifact, a page to review them, the size numbers. **Waits for the owner** | 0 |
| **20-10** Real GNOME and KDE | 6 | 20-07, 20-08 | The list below with a program to download. **Waits for the owner** | 0 |

20-05 and 20-06 both change `lib.rs`, so they are in two waves. 20-07 and 20-08 share no file. Plans 20-01 and 20-02 can start today; merging 20-01
after the text plans of phase 17 costs the least. Phase 18 is needed only for fonts and settings at the start; if it is late, 20-03 can start without
it and use the values the headless host has [ASSUMED]. Together 3,500 bytes.

**Where Linux code is built and run.** Not on the Windows PC, and WSL here has no Rust and may not get one. So from 20-03 on the loop of the one who
carries out a plan is: change, push the branch of the plan, read the workflow `linux-window` of 20-02. That needs the permission to push, which the
owner gave for this milestone, and it is slow: plan few, larger steps and keep the logic in pure functions that run on Windows. A pull request starts
the workflow, because a dispatch needs the file on `main`.

## Assumptions Log

| # | Claim | How sure | Risk if wrong |
|---|-------|:---:|---------------|
| A1 | sway runs without a screen on the GitHub machine and gives 125 % and 150 % to winit | 85 % | labwc or mutter for the blocking lane |
| A2 | mutter sends touch through the remote desktop interface without a user session | 65 % | touch on Wayland is only checked by the owner |
| A3 | mutter offers fractional scales in the headless mode without a setting | 50 % | one `gsettings` line |
| A4 | winit draws the title bar under mutter 50, because mutter has no protocol for it | 90 % | less work |
| A5 | Mesa's software GL gives desktop GL 3.3 or more through EGL on both systems | 90 % | GLES |
| A6 | Mesa's pictures stay the same between runs on one image | 75 % | the GL lane stays informational |
| A7 | One second without `RedrawRequested` is never a normal pause of a visible window | 85 % | one more wake; the next event repairs it |
| A8 | KWin sends no callback for minimised windows and sends them for covered ones | 75 % | a covered window keeps drawing, or the rule fires more often |
| A9 | Live X11 and Wayland windows give exactly the headless picture in software | 85 %; Windows does | layer 1 needs another check; no policy may change |
| A10 | The early acknowledgement of a configure closes no connection on sway, mutter and KWin | 80 % | one frame drawn before returning |
| A11 | The Linux size breaks its limit | 85 % | no question for the owner |
| A12 | Pen and pressure on Linux are not needed in this milestone | 90 % | winit 0.30 cannot give them; the phase after 21 |
| A13 | `hello` links the loop on Linux in phase 16 already | 60 % | the red size job comes with 20-03 |
| A14 | 20-01 costs at most 2,500 bytes | 70 % | the plan measures and reports |
| A15 | The ten plans fit the wave order without more shared files | 70 % | phase 16 decides the real file names |

## Open Choices

For the owner. Each has one recommendation, so that planning can go on.

**C-1. Animations while the window is hidden.** SUMMARY.md says they go on; phase 15 (D-03, D-06) says the framework sleeps.

- a) They stop, and the first frame after showing puts them at the right place; closing works.
- b) One timer for the end of the animation, as Uno has for some.

**Recommendation: a.** It is decided already, it costs nothing, and only an app that waits for `Completed` while hidden sees a difference. Record the
deviation.

**C-2. A finger on the title bar under GNOME.**

- a) Accept and record.
- b) Draw a title bar of our own.
- c) Patch winit.

**Recommendation: a.** Mouse works, the app itself works by finger, and the report goes to winit. b is a feature of its own.

**C-3. How a control sets its cursor.**

- a) As WinUI: a value beside `ProtectedCursor`.
- b) As Uno: write into `ProtectedCursor`.

**Recommendation: a.** The value of the app survives, and HyperlinkButton gets its hand, which Uno does not have.

**C-4. Pictures of GL on Linux.**

- a) Measure and upload, not blocking.
- b) A new policy file for Mesa now.
- c) Use the Windows GL policy.

**Recommendation: a**, and b after about ten runs, with the numbers, by the owner. c has no basis.

**C-5. The Linux size limit.** Window code will most likely not fit into 362,934 bytes.

- a) Measure, then the owner sets a new limit.
- b) Look for savings first.
- c) Measure `hello` without a window.

**Recommendation: a.** Ask before phase 16 merges, because the job can go red there. c hides the real size.

**C-6. Which compositor blocks a merge.**

- a) Xvfb and sway block, mutter reports.
- b) All three block.
- c) Weston, as Uno.

**Recommendation: a.** c cannot do 125 %. Mutter can block when 20 runs in a row were green.

**C-7. How many Linux pictures.**

- a) 26 in software, one set for X11 and Wayland.
- b) The full set of the Windows pictures.
- c) A set per window system.

**Recommendation: a.** Both systems must give the same pixels; that is a check by itself. 26 can be reviewed by a person in one sitting.

**C-8. What "X11" means for the owner's check.**

- a) Plasma with its X11 session.
- b) XWayland inside GNOME and KDE.
- c) Both.

**Recommendation: c**, a for criterion 1 and 2, b as a short look, because that is how most people will meet it.

**C-9. The fixed machine label.**

- a) `ubuntu-26.04` in the new jobs.
- b) `ubuntu-latest`.

**Recommendation: a.** Mesa and the compositors then change only when we want it, apart from apt updates.

## Open Questions

1. **What do the real files of phase 16 look like?** Not planned yet. Section 5 is the wish list. 20-03 to 20-06 need a second look at their file
   lists after phase 16 is planned.
2. **Does a small movement of a trackpad on X11 always have a fraction?** Some drivers give whole steps. Then it counts as a wheel, which is usable.
   20-05 records values; the owner's check shows the feel.
3. **Does XWayland on GNOME stretch a 125 % window?** It depends on a setting of the desktop. Only write down what is seen.

## Environment Availability

| Dependency | Needed for | Available | Fallback |
|------------|-----------|-----------|----------|
| Rust for Linux | 20-03 on | on GitHub's machines; not in WSL here, and it must not be installed | CI runs |
| PowerShell, .NET SDK on Ubuntu | `fetch-skia.ps1` | on the image, used today | none |
| Xvfb | X11 lane | on the image | none |
| sway, mutter, grim, wtype, xdotool, openbox, Mesa | lanes | apt of 26.04 | per row of section 8 |
| WSLg | a quick look in software | yes, without `/dev/dri` | not GNOME and not KDE; proves no criterion |
| A real GNOME and a real KDE session | criterion 5 | **no** | the owner |
| Touch screen on a Linux machine | touch by hand | **unknown** | mutter lane for the events |

**What the owner needs:** two USB sticks (or one, written twice): Ubuntu 26.04 Desktop (GNOME 50) and Kubuntu 26.04 (Plasma 6.6), started as live
systems on a PC with a real graphics chip. Nothing is installed on the disk. The program comes as a download from CI, with `libSkiaSharp` beside it.
For the X11 session of Plasma `plasma-session-x11` is installed in the live system. A virtual machine is the second choice: it shows frames, hide and
show, scale and keyboard, but not the real GPU and no trackpad. WSLg is neither GNOME nor KDE. An Apple silicon Mac can run the arm64 version in a
virtual machine. A laptop with a trackpad, and if there is one with a touch screen, is the best device. The Pixel and the iPhone are of no use here.

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | `cargo test`, Rust 1.100.1; live window tests with `harness = false`; lanes in shell |
| Config file | none; `tools/fetch-skia.ps1` or `UNO_SKIA_LIB` |
| Quick run command | `cargo test -p uno-element --test input_rows`, later `cargo test -p uno-host-linux --lib` |
| Full suite command | `cargo test --workspace --no-fail-fast`, and the workflow `linux-window` |

### How to test without a screen

1. **Pure functions:** visibility rule, pointer map, key map, GL version, scale text. They run on Windows too when the module is not behind
   `cfg(target_os)`.
2. **The core, without a window:** the cursor through the recorded `set_cursor` calls that `input_rows.rs` has already.
3. **A live window in a compositor of the lane:** hide, show, close, scale, size, each with a limit of ten seconds and with injected input.
4. **Pictures:** the capture of the app against the headless picture, and the screenshot of the compositor against the capture.

### Phase Requirements to Test Map

| Requirement | Behaviour | Type | Command | Exists? |
|-------------|-----------|------|---------|---------|
| APP-09 (CO-109) | Hand over HyperlinkButton and over a link in text; I-beam in text boxes; arrow on their buttons; the value of the app wins | element | `cargo test -p uno-element --test input_rows cursor` | file yes, cases new |
| APP-09 | Wheel, trackpad, touch with cancel, ids, no mouse from a tap | unit | `cargo test -p uno-host-winit pointer_map` | new |
| APP-09 | Keys on US, French, German, Russian; numpad; repeat; dead key | unit and lane | `cargo test -p uno-host-linux key_map` | new |
| APP-09 | Every page opens and reacts to mouse and keys on X11 and Wayland | lane | `tools/linux/lane-x11.sh`, `lane-sway.sh` | new |
| APP-09 | Touch: tap, swipe, cancel | lane | `tools/linux/lane-mutter.sh` | new |
| APP-09 | 125 % and 150 %: pixels of the buffer, screenshot equal to capture | lane | the same, with the scale as argument | new |
| APP-09 | Change of scale while running: one frame with size and scale together | lane | `cargo test -p uno-host-linux --test window_linux scale` | new |
| APP-09 | GL presents; without GL the same pages in software | lane | the same, with `--gl` | new |
| APP-09 (D-03) | Hidden: no frame and no wake in 5 s; shown: a frame within 1 s; close while hidden ends with 0 | lane | `... --test window_linux hidden` | new |
| APP-09 | A failed frame does not freeze the window | lane | `... --test window_linux failed_frame` | new |
| APP-09 (CO-136) | Software picture passes the strict policy, unchanged | picture | `cargo xtask image-diff` | tool yes |
| APP-09 | Size is measured on Linux | gate | `cargo xtask size` | yes |
| all | real GNOME and KDE | person | the list below | - |

### Sampling Rate

- **Per task commit:** the quick command and `cargo clippy -p <crate> --all-targets -- -D warnings`
- **Per wave merge:** the full suite, Windows pictures, the lanes from 20-05 on
- **Phase gate:** full suite, CI and lanes green, size reported, then the owner's check

### Wave 0 Gaps

- [ ] Lanes that start, and the numbers of 20 runs (20-02)
- [ ] A way to let one present fail in a live test (20-06; 15 has one for Windows in `apps/catalog/tests/surface_loss_win32.rs`)
- [ ] A count of wakes and frames that a test can read (20-06)
- [ ] The report line: system, renderer, scale, size (20-03)

### The owner's list (short)

In GNOME on Wayland, KDE on Wayland, and KDE on X11. Write down date, device, desktop and commit.

1. Open all eleven pages. Click, scroll with wheel and trackpad, type. The pointer is a hand over a link and an I-beam in a text box. Is the direction
   of scrolling that of the system?
2. Set the scale to 125 % and 150 %, also while the app runs. Is text sharp?
3. Move, resize at each edge, maximise, restore. Minimise for ten seconds, show. Go to another desktop and back. Close it while it is minimised.
4. With a touch screen: tap, swipe a list, press and slide off. On GNOME the title bar does not react to a finger; that is known.
5. Start once with GL and once with the software option. The start line names the renderer.

## Security Domain

### Trust boundaries

- **The compositor or X server** sends sizes, scales, keymaps and events. It belongs to the user, but the numbers must not break the process.
- **Other X11 programs** of the same user can read and send input. That is how X11 works. Nothing in the app may treat an input event as a proof that
  a person did it.
- **Variables and libraries of the system**: `UNO_SKIA_LIB`, `WINIT_X11_SCALE_FACTOR`, `PATH`, the libraries that are loaded by name.
- **CI** installs packages and runs them.

### Applicable ASVS Categories (level 1)

| Category | Applies | Control |
|----------|---------|---------|
| V2 Authentication, V3 Session, V4 Access Control | no | none in this phase |
| V5 Input Validation | yes | `InputEvent::validate`; limits for size and scale before a surface is made |
| V6 Cryptography | no | none |

### Known Threat Patterns

| Pattern | STRIDE | Mitigation | Plan |
|---------|--------|------------|------|
| Scale 0, endless or huge, size 0 or huge | Denial of service | refuse or limit before `set_metrics`; no surface for size 0 | 20-06 |
| Endless or NaN wheel distance, scale used as divisor | Denial of service | refuse numbers that are not finite | 20-04 |
| Many finger ids without an end | Denial of service | a limited list, emptied on focus loss and cancel | 20-04 |
| A wrong `WINIT_X11_SCALE_FACTOR` ends the program | Denial of service | check before the loop | 20-03 |
| Text that a user types in a log or a CI artifact | Information disclosure | no key text in the report line or in errors; lanes type fixed words | 20-05 |
| A planted `dbus-send` in `PATH` is started by the title bar | Elevation of privilege | the one who controls `PATH` controls the process already; accept and write down; `set_theme` avoids part of it | report |
| A library from an unsafe place | Elevation of privilege | only names of system libraries; the path of Skia stays as it is today | 20-03 |
| A CI job with more rights than it needs | Elevation of privilege | `permissions: contents: read`, actions pinned by commit, no secret in the job, no `pull_request_target` | 20-02 |
| The remote desktop interface of mutter | Spoofing | only in a private bus of the lane (`dbus-run-session`), never on a desktop | 20-02 |
| Panic across the render thread | Denial of service | as on Windows: caught, then software | 20-03 |

New unsafe code: the GL calls that exist on Windows today, moved and not extended. No network, no new file format.

## Sources

### Primary (HIGH confidence)
- The port at `18665065`, phase 15 at `88f7dcce`, the plans of phase 17 at `574aff0e`, with the lines named above.
- Sources of winit 0.30.13, glutin 0.32.3, softbuffer 0.4.8, smithay-client-toolkit 0.19.2, sctk-adwaita 0.10.1, as locked.
- `winui@14364e6c`: `InputServices.cpp`, `framework.cpp`, `TextBlock.cpp`, `TextBoxView.cpp`, `HyperLinkButton_Partial.cpp` and the files of section 7.
- `uno@2644c82a6f`: `Uno.UI.Runtime.Wayland`, `Uno.UI.Runtime.X11`, `Uno.UI.Runtime.Linux`, `TextBlock.cs`, `doc/articles/features/using-wayland.md`,
  `build/test-scripts/`.
- CI run 53135327910 of this repository (2027-01-01) for the picture differences.

### Secondary (MEDIUM confidence)
- Sources at their release tags: sway 1.11, wlroots 0.19.0, mutter 50.1, weston 14.0.2, kwin 6.6.7, gtk `.gitlab-ci/run-tests.sh`.
- github.com/actions/runner-images: README and `Ubuntu2604-Readme.md`.

### Tertiary (LOW confidence)
- Search results only: when KWin sends callbacks, the sessions of GNOME 50 and Plasma 6.8, the swap interval of Mesa and GTK.

## Metadata

**Confidence breakdown:**
- Behaviour of winit, glutin and softbuffer: HIGH, read in the locked source
- CO-109, CO-136: HIGH, source read and measured by CI
- Hidden window rule, lanes, plan cut: MEDIUM; nothing was run
- KWin: LOW until the owner's check

**Research date:** 2027-01-01
**Valid until:** 2027-01-31, or until phase 16 is planned: then read section 5 and the plan table again
