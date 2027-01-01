# Phase 22: macOS Window with Metal - Research

**Researched:** 2027-01-01, code at `18665065`, WinUI at `14364e6c`, Uno at `2644c82a6f`
**Domain:** winit 0.30.13 on AppKit, `CAMetalLayer`, Skia Ganesh on Metal through libSkiaSharp's C interface, app menu, accelerator texts
**Confidence:** HIGH for what winit does, for the Skia functions and for the cause of CO-108 (source read, library files read); MEDIUM for the frame
order and the CI lanes (documentation and Uno's practice, nothing run); LOW for a resize without any blank edge (the sources disagree). No build and
no test was run for this research, and no Mac was used.

<user_constraints>
## User Constraints (there is no CONTEXT.md yet; from the roadmap, the brief and the standing decisions)

### Locked Decisions

#### Of the owner, for this phase
- The packages of `.planning/research/STACK.md` are approved as one set, with the `objc2` crates in it.
- macOS 12 is the oldest version. No Intel Macs.
- The app menu has Quit, Close and Hide with the app name. No Edit menu.
- The Mac gets pictures of its own. Each new picture waits for the owner. The Windows pictures and limits stay.
- Push, pull request and merge when green are allowed in this milestone. The owner is away until about 2027-01-22.

#### Standing
- **D-90:** No golden, reference, tolerance, policy or size budget changes. Only the owner may approve one. A plan whose fix changes a picture stops
  there.
- **D-91:** New crates only from the set in `.planning/research/STACK.md`. A plan that needs another one stops and asks.
- **D-92:** WinUI's C++ is the reference for behaviour, Uno's C# the guide for edge cases. Upstream tests come with the code. Each deviation is
  written down in `tracking/deviations/`.
- **D-93:** A check by a person is done only by the owner, with date, device and commit.
- **D-94:** Fix the cause where all callers pass, not the one path that the item names. A bug gets a test that is red before the fix.
- **D-95:** The core never owns the loop.
- From phase 15: a hidden or idle app draws no frame and does not wake (D-03). Timers of the app go on, wakes of the framework stop (D-06).
- From phase 17: no `cfg(target_os)` for a key rule. The host answers which key is the command key. An accelerator that the app has set is never
  changed.

### the agent's Discretion
- How the work is cut into plans, the inner shape of the code, and the choices in `## Open Choices` until the owner is back.

### Deferred Ideas (OUT OF SCOPE)
- Input methods, dead keys, clipboard, links, settings while running, VoiceOver, the `.app` bundle (all phase 23).
- Zoom and rotate by trackpad. More than one window. iOS (phase 31 takes the Metal part from here).
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description (REQUIREMENTS.md) | Research support |
|----|-------------------------------|------------------|
| APP-14 | The catalog runs on macOS with Metal, trackpad, full screen, an app menu and Cmd shortcuts. (CO-108, CO-152) | Sections 1 to 10; plans 22-01 to 22-09 |
</phase_requirements>

## How to read the labels

- `[VERIFIED: path:lines]`: the file was opened for this research. Repository paths are at `18665065`. `15@`, `17@` and `20@` mean the files of the
  open phases 15, 17 and 20 as they were on 2027-01-01. They are not on `main` yet, so their line numbers can move.
- `winit:`, `objc2-...:`, `softbuffer:` name files in the crate sources of the locked versions (0.30.13, 0.3.2, 0.4.8). `winit:` paths start in
  `src/platform_impl/macos/`. `winui@`, `uno@` name files of the two upstream repositories.
- `[MEASURED]`: a number from a run that exists, or read out of the package itself. `[CITED: url]`: documentation or source of another project.
- `[ASSUMED]`: a conclusion, a design, or something only a run can settle. See the Assumptions Log.

## Summary

**Nothing is missing in Skia.** Our checked-in bindings have the Metal functions, and the macOS library of package 4.159.0 exports them, for arm64 and
with macOS 12.0 as the oldest version. They only have to be added to the table of functions we call. The Windows library and both Linux libraries
export the same names, so the check at load does not need a case per system. The iOS trial on branch `origin/spike/ios` has a working target of about
80 lines, which can be taken over.

**winit is enough, with four traps.** (1) Every method of `Window` called off the main thread waits for the main thread, so the render thread must
not own or call the window. (2) Cmd+Q ends the process inside AppKit; `run_app` never returns and no `CloseRequested` comes. (3) A change of scale
waits until a live resize is over. (4) winit makes a menu of its own: it has Quit and Hide, but no Close, and the name is the name of the process.

**Frame pacing: a timer on our render thread, not a display link.** Both new display links need macOS 14, and we start at 12. `CVDisplayLink` has
been deprecated since macOS 15 and its crate is not in our set. Uno uses a timer too, and for a good reason: it also works in CI and behind other
windows. The rate comes from `NSScreen.maximumFramesPerSecond`, which exists since macOS 12.

**The drawable is taken last.** Skia draws into a texture of our own. Only then is `nextDrawable` called, the texture copied, and the drawable shown.
Uno came to this after long stalls: a layer has at most three drawables, and with none free `nextDrawable` waits for one second and gives nil. Nil is
"later", not a fault. The render thread of phase 15 has no such answer yet.

**A resize without a stretched frame is easy, one without a blank edge is not proven.** Pinning the picture to the top left stops all stretching. The
new strip at the edge is filled in time only when the frame is drawn inside the resize event. winit delivers that event at the right moment. Apple
documents a way to tie the frame to the window change, one report says it works, another says it breaks the output. So: pin and draw in the event
first, the tied way second, and the owner looks.

**CO-108 is half done without anybody having noticed.** The placement mode is in the tables, it is inherited, and the templates set it. One of its
tests is ported. What is missing is the text of a key, and the tooltip made from it. **CO-152 is settled** by APP-14 itself. Neither WinUI nor Uno
has names for the Mac keys, so "⌘C" is a deviation of ours.

**GitHub's Macs most likely have a Metal device**: code of other projects names it "Apple Paravirtual device". We have not seen it ourselves, and
whether Skia draws correctly on it is not known: there are open reports of faults. A probe must come first. Uno runs its whole Skia suite with Metal on such machines.

**Primary recommendation:** Start the probe of the CI Mac now; it needs no other phase. The accelerator texts and the Metal target of Skia, with a
test in the existing macOS job, can be written now as well, but are merged after phases 15 and 28, which change a few lines of the same files. Build `uno-host-macos` as a thin table on the loop of phase 16 when that is merged. Give the
planner of phase 16 the list in section 9 before its plans are written.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Loop, drawing order, fallback to software, render thread | `uno-host-winit` (phase 16) | - | the same on three desktops |
| Skia context and surface on a Metal texture | `uno-gfx-skia` | - | takes plain pointers, needs no Apple crate, compiles everywhere |
| Layer, drawable, command queue, pacing | `uno-host-macos`, in a file that iOS can take over | - | the only place with `objc2-metal` and `objc2-quartz-core` |
| Window, full screen, seen or hidden | winit | `uno-host-macos` table | |
| App menu, quit | `uno-host-macos` | winit's menu is turned off | |
| Mouse and trackpad to `InputEvent` | `uno-host-winit` (plan 20-04) | `uno-host-macos` maps Ctrl+click | one map for Linux and macOS |
| Which key is the command key | host answers, core applies (phase 17) | - | the browser on a Mac is no Mac build |
| Accelerator text and tooltip (CO-108) | core, `uno-element` | - | the fault is the same on every system |
| When a frame is due, pauses, timers | core, `HostDriver` (phase 15) | - | D-95 |

There is no server, browser or database tier in this phase.

## Project Constraints (from CLAUDE.md)

- Rust only. WinUI's C++ is the source of truth, Uno's C# the guide. One upstream file to one Rust file, tests ported with the code, no `todo!()`.
- `winit` stays inside one host crate. The core never owns the loop and has no async runtime.
- Every `unsafe` for Skia lives below `uno-gfx-skia`; the Skia gate checks that `uno-skia-sys` is used only there.
- Binary size is a design input: no registration at start, thin generics, function pointers instead of stored closures, optional parts behind
  features.
- Exact pins. No new dependency without asking. Conventional Commits.
- "Done" means: it builds and the relevant tests pass. Work runs through a GSD plan, with a worktree and a summary for each plan.
- FerroUI is reference only.

## 1. State of the requirement and the two items

| Item | Still true? | Cause in our code |
|---|---|---|
| APP-14 | Yes, nothing exists. The catalog on a Mac says `the window host is Windows-only; use --headless PATH` [VERIFIED: apps/catalog/src/main.rs:187-190]. `hello` has the same switch (apps/hello/src/main.rs:311-315) | `uno-host-win32` is the only window host. Phase 16 makes the shared loop |
| CO-108, placement mode "not ported" | **No longer true as written.** See section 7 | the property works, its effect is missing |
| CO-108, "five tests wait" | **True** for five rows that can be ported, listed in section 7. A sixth waits for the Pivot control | `GetStringRepresentation` and the accelerator tooltip are not ported |
| CO-152, no requirement for macOS | **Settled.** APP-14 exists in REQUIREMENTS.md:74 and covers it | none. The last plan writes "done by APP-14" into the carry-over list |

What works on a Mac today: all tests and the headless pictures. The jobs `tests (macos-26)` and `tests-compiled (macos-26)` are green and required.
In run [53135327910](https://github.com/kazo0/uno-rust/actions/runs/53135327910) they took 55 and 12 minutes [MEASURED]. `tools/fetch-skia.ps1`
and `uno_skia_sys::locate_library` already know the macOS package (`crates/uno-skia-sys/src/lib.rs:42-68`).

## 2. Skia on Metal through the C interface

### The functions exist [MEASURED, read from the symbol tables of the packages 4.159.0]

| Function | Bindings | macOS arm64 | Linux x64, arm64 | Windows |
|---|:---:|:---:|:---:|:---:|
| `gr_direct_context_make_metal` | yes | yes | yes | yes |
| `gr_backendrendertarget_new_metal` | yes | yes | yes | yes |
| `gr_backendtexture_new_metal`, `gr_direct_context_make_metal_with_options`, `gr_direct_context_is_abandoned` | yes | yes | not checked | not checked |
| `sk_surface_new_metal_layer` (would take the drawable itself) | yes | yes | not checked | not checked |

The macOS package has the SHA-256 `2d726cd3b7745f0d53ac7abd5c9013bac43292d7fde26b3683102b08c2006e8f`, the same as our pin. Its library holds x86_64
and arm64, platform macOS, oldest version 12.0, built with SDK 26.5. So the library itself forbids anything older than macOS 12.

The C types, verbatim [VERIFIED: crates/uno-skia-sys/src/bindings_dynamic.rs:637, 791-794, 1849-1855, 2095-2102]:

```rust
pub const gr_backend_t_METAL_GR_BACKEND: gr_backend_t = 2;

pub struct gr_mtl_textureinfo_t {
    pub fTexture: *const ::std::os::raw::c_void,
}

    pub gr_direct_context_make_metal: Result<
        unsafe extern "C" fn(
            device: *mut ::std::os::raw::c_void,
            queue: *mut ::std::os::raw::c_void,
        ) -> *mut gr_direct_context_t,

    pub gr_backendrendertarget_new_metal: Result<
        unsafe extern "C" fn(
            width: ::std::os::raw::c_int,
            height: ::std::os::raw::c_int,
            mtlInfo: *const gr_mtl_textureinfo_t,
        ) -> *mut gr_backendrendertarget_t,
```

### What has to change

1. Two rows in `skia_functions!` (`crates/uno-gfx-skia/src/skia_handles.rs:27-`): `gr_direct_context_make_metal` and
   `gr_backendrendertarget_new_metal`. Everything in that list is **required at load on every desktop** (`missing_functions`, :264-274). That is fine
   for these two, as the table shows. The browser forwards the same list to the linked archive. The names are in that archive [MEASURED, text search];
   that they are defined there and add no size is [ASSUMED]. If not, give the two rows `#[cfg(not(target_os = "emscripten"))]`, the macro passes
   attributes on.
2. A file `skia_metal_target.rs`. The trial has it: `git show origin/spike/ios:.planning/spikes/002-ios-uikit-host/uno-gfx-skia-metal.patch`.
   It has `new(device, queue)`, `begin(texture, width, height)`, `flush(sync)` and a `Drop`. Differences for the product: no `cfg(target_vendor)`,
   because it has no Apple type and then Clippy sees it on Windows; `abandon()` as in the GL target; `read_pixels` and `encode_png`.
3. `read_pixels` of the GL target (`skia_gl_target.rs:177-`) reads from any `sk_surface_t`. Move it to a function over the surface and use it twice.
4. `uno-gfx` gets no new trait. `GraphicsContextKind` is `Software, OpenGl, OpenGlEs, WebGl` today (`crates/uno-gfx/src/graphics_context.rs:18-25`);
   add `Metal` only if something reads it. `GlRenderTarget` has no second user either.

### Colour order

- The layer uses `MTLPixelFormatBGRA8Unorm`, Skia gets `sk_colortype_t_BGRA_8888_SK_COLORTYPE` and the origin top left. Apple lists the allowed
  formats of the layer: `bgra8Unorm` is the default, **RGBA8 is not in the list** [CITED:
  developer.apple.com/documentation/quartzcore/cametallayer/pixelformat]. Uno sets `MTLPixelFormatRGBA8Unorm` on its view
  (`uno@src/Uno.UI.Runtime.MacOS/UnoNativeMac/UnoNativeMac/UNOMetalViewDelegate.m:22`), do not copy that.
- **Trap for the software path.** On macOS the native order of Skia is RGBA (`crates/uno-gfx-skia/src/skia_software_target.rs:210`, proven by CI), and
  softbuffer wants `0RGB` in a `u32`, which is BGRA in memory. Use `read_pixels_bgra_premul`, as Windows does, and never the raw bytes.
- Drawing in BGRA on the GPU and in RGBA on the processor can round blends differently. That is inside what the GPU policy allows or it is not; only a
  run says [ASSUMED].
- `colorspace` of the layer: the default is nil, "the rendered content isn't color-matched" [CITED: .../cametallayer/colorspace]. See C-6.

## 3. The frame: who takes the drawable, and when

### Facts

- A layer has 3 drawables, 2 is the only other choice. With none free, `nextDrawable` "waits up to one second", then gives nil. It also gives nil when
  the format or "other properties are invalid" [CITED: developer.apple.com/documentation/quartzcore/cametallayer/nextdrawable(),
  .../maximumdrawablecount, .../allowsnextdrawabletimeout].
- Uno draws into a texture of its own and copies it: holding a drawable across the work of the frame "starves the pool and makes every later
  nextDrawable block for ~1s and then return nil" [VERIFIED:
  uno@src/Uno.UI.Runtime.MacOS/UI/Xaml/Window/MacOSGraphicsContext.cs:14-15].
- Uno tries again after nil: three times at the normal pace, then with a pause that doubles from 16 ms to at most 1 s (`MacOSWindowHost.cs` in the same folder, commits
  `3759cbf999`, `3d9731b874`).
- Uno puts an autorelease pool around every frame of the render thread (commit `6ee16f225c`). Without it drawables and command buffers pile up,
  because a plain thread has no pool.
- `framebufferOnly` must be false: with true one may not "sample, read from, or write to those textures" [CITED: .../framebufferonly], and the copy
  writes.
- The trial on the phone took the drawable at the start and drew into it. That worked at 58 to 60 pictures a second there, but the phone has no live
  resize and no covered windows.

### Recommended order of one frame

1. Main thread: the driver gives a snapshot and the size. If the size or the scale changed, the **main thread** sets `frame`, `contentsScale` and
   `drawableSize` of the layer, with implicit animations off.
2. Render thread, inside one autorelease pool: make the own texture if the size is new (BGRA8Unorm, private, render target and shader read); Skia
   draws and flushes without waiting; read back for a capture if asked.
3. `nextDrawable`. Nil: report "later". The picture is still in the texture, so the next try only copies.
4. Command buffer on **the same queue** as Skia: copy the smaller of both sizes from the texture to the drawable, `presentDrawable`, `commit`. The
   queue keeps the order, so no fence is needed.
5. Report `Presented`. The next frame starts only then: one frame in flight, as decided in SUMMARY.md:71.

The size always comes from the drawable's texture, never from a stored number. Apple's forum and Uno both have reports of a drawable that still has
the old size after `drawableSize` was set (`8ad470b894`, `576f22a095`).

### What the render thread of phase 15 lacks

`RenderTarget` today [VERIFIED: 15@crates/uno-host-win32/src/render_thread.rs:53-73]: `resize`, `replay`, `present`, `after_present`,
`reset_status`, `encode_png`, `take_pixels`. All results are `Result<_, String>`, and an error means: this surface is lost, try the next one. So nil
would throw Metal away and fall back to software. Needed are an answer "not now", a place for the pool, and a way to draw one frame and wait. They are
entries 19 to 21 in section 9.

Loss of the device: `reset_status` can stay 0. Macs with Apple silicon have one built-in GPU that is not removed. `gr_direct_context_is_abandoned` is
there if a check is wanted; the error state of the command buffer is the other source [ASSUMED]. Starting again after a fault goes the way of phase
15: detach, attach.

## 4. Pacing and the hidden window

| Way | Needs | Verdict |
|---|---|---|
| `NSView.displayLink(target:selector:)`, `CADisplayLink` | macOS 14 [CITED: developer.apple.com/documentation/appkit/nsview/displaylink(target:selector:)] | no, we start at 12. Calls come on the main thread, and none when the view is hidden |
| `CAMetalDisplayLink` | macOS 14 [CITED: .../quartzcore/cametaldisplaylink] | no, same reason. It also hands out the drawable itself, at the start of a frame |
| `CVDisplayLink` | macOS 10.4; the functions to make one are deprecated since 15.0 [CITED: .../corevideo/cvdisplaylinkcreatewithactivecgdisplays(_:)] | no. Crate `objc2-core-video` is outside our set |
| `displaySyncEnabled` and `nextDrawable` as the brake | always; the default is true | helps, but alone it blocks up to 1 s on a covered window or in CI |
| A timer on the render thread | `NSScreen.maximumFramesPerSecond`, macOS 12.0 [CITED: .../appkit/nsscreen/maximumframespersecond] | **yes**, as Uno does |

Uno's reason, in its own words: "A timer drives the pace rather than the display, so the render clock keeps ticking even when the display does not
(occluded window, headless CI agent)" (`MacOSWindowHost.cs:1053`). Before that change frames without a pace "dominated the run" on hosted machines
(`f0b23321f0`).

The pace fits `after_present`, which `DwmFlush` uses on Windows: wait until the start of this frame plus one interval. When the window moves to another
screen, the rate is read again; winit sends `Moved` and maybe `ScaleFactorChanged`, so read `NSWindow.screen` on the main thread in both. On a display
with changing rate (ProMotion) this is right at the top rate and never saves power by going lower [ASSUMED]. Idle apps draw nothing anyway.

**Hidden.** winit sends `Occluded(true)` when the window is covered, minimised, on another Space or the app is hidden. That is the one signal for
`HostDriver::set_visible`. `Focused(false)` comes directly after the window is made and means nothing. When the window is seen again, the texture still
holds the last picture.

## 5. Live resize, full screen and scale

### What winit gives [VERIFIED, winit 0.30.13]

- `Resized` is sent from `frameDidChange:` (`view.rs:181-200`), not from `windowDidResize:`. `maybe_queue_event` calls our handler **directly** when
  no other event is being handled (`app_state.rs:306-320`). So a frame drawn in that handler is drawn while AppKit is still changing the window.
- During the resize the run loop is in the tracking mode. Timers, `RedrawRequested`, `AboutToWait` and the loop proxy work there too, so no timer is
  needed as on Windows. **But `queue_closure` runs only in the default mode** (`observer.rs:186-211`). `windowDidChangeBackingProperties:` uses it
  (`window_delegate.rs:198-213`), so a change of scale during a drag to another screen arrives only after the mouse is let go.
- winit sends **no event for the start and the end** of a live resize; its two delegate methods only set the size steps (`window_delegate.rs:170-182`).
  `NSWindow.inLiveResize` can be asked on the main thread if it is ever needed.
- The green button makes a native full screen on a Space of its own. winit keeps the state, also when the user does it. `set_fullscreen(Some(
  Borderless(None)))` does the same from code. Requests during the change are put off.

### The disagreement about the blank edge

| Source | Says |
|---|---|
| Apple, `presentsWithTransaction` [CITED: .../cametallayer/presentswithtransaction] | with true, commit, `waitUntilScheduled()`, then `present()` on the drawable: the picture arrives with the transaction that is current at that moment. Do not use `present(_:)` of the command buffer |
| A test program from 2019 [CITED: thume.ca/2019/06/19/glitchless-metal-window-resizing] | top left pin alone: glitches stay as thin slices at the edge. With the transaction: none. Also reports of a lower frame rate |
| Crate `metal-live-resize` 0.1.2, tested with winit 0.30 [CITED: docs.rs/crate/metal-live-resize] | pinning and the right `contentsScale` are enough; the transaction way "breaks frame delivery", nothing is shown |
| Uno [VERIFIED: UNOWindow.m:1926-1946] | pins to the top left during the resize, for [uno issue 22159](https://github.com/unoplatform/uno/issues/22159). No transaction, no waiting |

A likely reason for the report "nothing is shown": the transaction belongs to a thread. `present()` on a render thread has none that is ever
committed, unless the thread commits one itself [ASSUMED].

### Recommendation in two steps

1. **Base, always on.** `contentsGravity` is top left for the whole life of the layer, so nothing can ever be stretched. In the `Resized` handler the
   main thread sets the layer, asks the driver for a frame, gives it to the render thread and waits for the answer, **at most 100 ms** [ASSUMED
   value]. Late is allowed: then a strip shows the background of the window. Set that background to the page colour, so the strip is hardly seen.
2. **Second step, behind one constant.** During such a waited frame `presentsWithTransaction` is true. The render thread commits and waits until
   scheduled, and **the main thread** calls `present()` on the drawable before it leaves the handler. Plan 22-06 tries it on the CI Mac and leaves it
   on only when the pictures arrive. The owner decides by eye.

The same handler runs for each step of the full-screen animation that changes the frame, for zoom and for `setFrame`. No second path is needed.

**Scale.** The window is made with the real scale. If it is not 1.0, a `ScaleFactorChanged` and a `Resized` with the same numbers follow. Item 13 of
phase 20's list (one `set_metrics` per round) covers it. Set `contentsScale` from `NSWindow.backingScaleFactor` in the `Resized` handler too, so a late
event does no harm.

**Full screen from the keyboard.** Nothing in our menu would do it. macOS users know Ctrl+Cmd+F and the globe key with F. The criterion needs only
the way in and out, and the green button does both. See C-5.

## 6. App menu, Close and Quit

### What exists

- winit makes a menu by itself (`menu.rs:13-76`): About, Services, Hide (Cmd+H), Hide Others (Opt+Cmd+H), Show All, Quit (Cmd+Q, `terminate:`), each
  with the **process name**. Nothing for Close. `EventLoopBuilderExtMacOS::with_default_menu(false)` turns it off. That is a step on the event loop
  builder, before anything else.
- Uno has "Quit" and, in a menu "File", "Close Window" with `performClose:` and Cmd+W. No Hide, no Edit (UNOApplication.m:192-219).
- AppKit tries the keys of the menu before the view gets the key. So an app cannot take Cmd+Q, Cmd+W or Cmd+H for itself. That is normal on a Mac.
- Apple's guideline: Hide, Hide Others, Show All and Quit in the app menu, with the app name; Close in the File menu [CITED:
  developer.apple.com/design/human-interface-guidelines/the-menu-bar].

### Close

The red button and `performClose:` both end in `windowShouldClose:`, and winit answers with `CloseRequested` and "no" (`window_delegate.rs:145-150`).
So Cmd+W needs only a menu item with the action `performClose:` and no target. The app then closes as on Windows.

### Quit is the trap

`terminate:` asks the delegate, closes the windows, then **ends the process**. Apple: "Don't bother to put final cleanup code in your app's `main()`
function; it will never be executed" [CITED: developer.apple.com/documentation/appkit/nsapplication/terminate(_:)]. In winit this gives `Destroyed`
for the window and then `LoopExiting`, and no `CloseRequested` (`app_state.rs`, `will_terminate`). winit has no `applicationShouldTerminate:`, so
nobody can refuse. The Dock menu, a logout and a shutdown come the same way.

What follows: the end of the driver, the report of the run and the writing of a capture must happen in `exiting`, not after `run_app`. Then Cmd+Q, the
Dock and a logout all end cleanly. Uno asks every window first, because its apps can cancel in `AppWindow.Closing` (commits `b399fefe69`,
`ee4dfd53a6`, `5b1165ea57`). We have no `AppWindow.Closing` (a search of `crates/*/src` finds none), so there is nothing to ask yet.

### Recommendation

A menu of our own, about 60 lines over `objc2-app-kit`, winit's turned off:

| Menu | Item | Key | Action |
|---|---|---|---|
| app name | Hide *name* | Cmd+H | `hide:` |
| | Hide Others | Opt+Cmd+H | `hideOtherApplications:` |
| | Show All | | `unhideAllApplications:` |
| | Quit *name* | Cmd+Q | `terminate:` |
| File | Close Window | Cmd+W | `performClose:` |

The name is the title that the app gives in its options. macOS shows the **bundle** name in bold for the first menu whatever we write; without a
bundle that is the name of the program file, so "catalog" until phase 23 [ASSUMED]. The criterion asks for the three items, and these show the right
name.

## 7. Key names and accelerator tooltips (CO-108)

### How it stands

| Part | State |
|---|---|
| `UIElement.KeyboardAcceleratorPlacementMode` | In the tables: `PropInfo { id: 4250, name: "KeyboardAcceleratorPlacementMode", value_kind: 9, value_type: 620, flags: 12, target_type: 0, default: DefaultValue::Enum(0) }` [VERIFIED: crates/uno-meta/src/generated.rs:6699]. 12 is `PROP_FLAG_INHERITS: u32 = 4` with `PROP_FLAG_DP_HANDLE_PUBLIC: u32 = 8` (:97-98), so it is inherited |
| Values | `ENUM_KEYBOARDACCELERATORPLACEMENTMODE_AUTO: u32 = 3359`, `..._HIDDEN: u32 = 3360` (:4290-4291). These are ids in the table; the stored value of a property is the number of the enum |
| Templates | set `Hidden` on MenuFlyoutItem, AppBarButton, AppBarToggleButton, the items of CommandBarFlyout, and TabView (corpus of `uno-theme-fluent`) |
| Use in code | **none.** No line in `crates/uno-element/src` reads it |
| Text of an accelerator | **missing.** `menu_flyout_item.rs:433-440` and `commands/app_bar_button_helpers.rs:168-173` only return what the app wrote |
| Tooltip from an accelerator | **missing.** `keyboard_accelerator.rs:28-30` says so itself. WinUI's second attached property `KeyboardAcceleratorToolTip` is not in our tables either |

### What WinUI does [VERIFIED]

- `KeyboardAccelerator::GetStringRepresentation` (`winui@src/dxaml/xcp/dxaml/lib/KeyboardAccelerator_Partial.cpp:91-158`): Control, Menu, Windows,
  Shift in this order, then the key. Names come from resources, joined by `KEYBOARD_ACCELERATOR_TEXT_JOIN`, `%s+%s`. Only the **first** accelerator of
  an element counts.
- `CKeyboardAccelerator::EnterImpl` (`winui@src/dxaml/xcp/core/input/CKeyboardAccelerator.cpp:11-73`): when an accelerator enters the live tree, it
  sets a tooltip on its element, or on `KeyboardAcceleratorPlacementTarget`. Not when the mode is `Hidden`, not when it is disabled or has no key, and
  only for the first enabled one.
- The tooltip of the app wins. Uno: `GetActualToolTipObject` takes the public one and only then the one from the accelerator
  (`uno@.../ToolTip/ToolTipService.mux.cs:73-85`).
- MenuFlyoutItem and the two app bar buttons use the same text when the app gives none.
- English names are 163 texts `TEXT_VK_*` and two patterns in `uno@src/Uno.UI/UI/Xaml/Controls/WinUIResources/en-us/Resources.resw`, for example
  `CONTROL=Ctrl`, `MENU=Alt`, `SHIFT=Shift`, `WINDOWS=Windows`, `DELETE=Delete`, `ESCAPE=Esc`, `PAGEUP=PageUp`, `NUMBERPAD0=Num 0`.

### The rows in the tracker

| Row | State | After the plan |
|---|---|---|
| `KeyboardAcceleratorTests.ValidateKeyboardAcceleratorPlacementMode` | already `ported` | - |
| 1. `...PlacementModeInheritedByChildren` | waits | port; most likely green without new code, since the property is inherited |
| 2. `...PlacementModeInheritedProperty` | waits | port the value checks. Its last line compares a dump of the whole tree with a file we do not have; leave that line out and say so in the row |
| 3. `ValidateKeyboardAcceleratorToolTips` | waits | port |
| 4. `ValidateToolTipForAcceleratorDefinedInCode` | waits | port |
| 5. `Given_ToolTip.When_KeyboardAccelerator_ToolTip_Changes_Then_Wrapper_Reused_And_Public_ToolTip_Untouched` | waits | port the part that the public tooltip stays; the reuse of the wrapper is Uno only, as the neighbour row says |
| `VerifyAllVirtualKeysAccountedForInKeyboardAcceleratorStringRepresentations` | `n/a:KeyboardAccelerator::GetStringRepresentation is not ported...` | **the reason is no longer true then.** Port it |
| `ValidateKeyboardAcceleratorToolTipsOnPivot` | waits for Pivot | stays |

Two comments in the code and `tracking/deviations/08-11-menu-flyout.md` name the gap and have to be corrected.

### Recommended shape

- One function in `keyboard_accelerator.rs`: text of (key, modifiers), and one for an element. A flat `match` with the English names. Languages are not
  in this milestone; the other texts of our controls are English constants too.
- The hook: `on_enter_tree` of the class exists (`crates/uno-props/src/class_vtable.rs:205`), but an accelerator is in a collection, not in the tree.
  `EnterImpl` of the accelerator runs in two cases: the element with its accelerators enters the live tree, or an accelerator is added to an element
  that is live already. So there are two places: the enter of the element, and `KeyboardAcceleratorCollection::add`. A later change of key, modifier or
  `IsEnabled` keeps the old tooltip in WinUI, so it does here.
- No new property. `ToolTipService` already keeps the real tooltip in a table by owner (`tool_tip_service.rs`, module text "Lifetime"). A second slot
  there is enough, and the lookup takes the public one first.
- The catalog's pages have no accelerator (a search finds only `apps/catalog/tests/compiled_popups.rs`), so **no picture changes** [VERIFIED by
  search]. The plan runs the comparison all the same.

### Mac names, a deviation of ours

Neither WinUI nor Uno has them. Plan 17-09 writes "⌘C" in the context menu of a text box. The same function must give both.

- When the host answers that the command key is Windows (8), the text has Mac signs and no plus: ⌃ Control, ⌥ Option, ⇧ Shift, ⌘ Command, then the key.
  Apple: "always list them in this order: Control, Option, Shift, Command" [CITED: developer.apple.com/design/human-interface-guidelines/keyboards].
- Keys with a sign on a Mac keyboard: ⌫ Back, ⌦ Delete, ⎋ Esc, ↩ Enter, ⇥ Tab, arrows ←↑→↓, ↖ Home, ↘ End, ⇞ ⇟ for the page keys. Others keep the
  name [ASSUMED list].
- **An accelerator that the app set with Control shows "⌃1" on a Mac**, because that is the key that works: phase 17 never turns an accelerator of the
  app. An app that wants Cmd sets `Windows`, which shows "⌘1". Write this in the deviation file, app authors will meet it.
- The rule asks `get_command_modifier`, not the system, so the ported tests go on expecting "Ctrl+1" on the CI Mac, where nobody answers.
- Our text fonts must have these signs. With the committed fonts they can be missing, then the fallback draws them [ASSUMED]; 17-09 meets this first.

## 8. Trackpad, mouse and keys

| Event of winit on macOS [VERIFIED, `view.rs`] | Use |
|---|---|
| `MouseWheel` with `PixelDelta` when the device is precise; phases also during the coasting | the precise wheel of phase 17 (`UNO_INPUT_FLAG_PRECISE_WHEEL`, distance in DIPs). Divide by the scale: winit gives physical pixels. **The system does the coasting**, so our own fling must not start |
| `LineDelta` for a mouse wheel: fractions of lines, already accelerated | the normal wheel. Uno multiplies by 10 (`UNOWindow.m:1871`) |
| `CursorMoved` comes before each click and wheel; outside the window only while a button is down | capture works without more |
| Ctrl with a click arrives as a **left** click with Control | on a Mac this is the right click. Neither winit nor Uno turns it. See C-7 |
| `PinchGesture`, `RotationGesture`, `DoubleTapGesture` | not used (deferred). No `Touch` from a trackpad |
| Keys with Cmd come with `text` | must not become characters; `types_text` of phase 17 filters them |
| Key up with Cmd held | winit passes it on by itself (`sendEvent:`), which AppKit alone does not |
| No beep for keys | winit handles `keyDown:` and with `ime_allowed(false)` never calls `interpretKeyEvents`. Uno had that fault (`7aeffeb529`) |
| Option with a letter | types a character of the layout. winit's `option_as_alt` stays off. Access keys by Alt are then not reachable as on Windows; phase 17 has the rule |
| Dead keys | give `Key::Dead` and no letter. Composed text is phase 23 |

`physical_key` is the place on the keyboard, `key_without_modifiers()` gives the letter of the layout. Accelerators follow the letter (17's deviation
"letter keys follow the layout"), so the Mac's key map asks the second for letters and the first for the rest. No live layout query is needed
[ASSUMED]. The Mac host answers `get_command_modifier` with 8. Plan 17-01 calls it "the Mac host in phase 20"; it is this phase.

## 9. What the shared loop of phase 16 must offer for the Mac

For the planner of phase 16. It continues the list in section 5 of `20-RESEARCH.md`, which has the numbers 1 to 18. Without one of these, phase 22 has
to change the loop again.

**Changes to items of that list**
- **To 3.** The option `--gl` is the wrong name for three desktops. Keep it for Windows and Linux, and read it as "the GPU surface of this platform". On
  the Mac the GPU is the normal case, so a way to ask for software is needed: `--software`.
- **To 4.** `run_app_on_demand` works on macOS, and a second run in one process works. But after `terminate:` nothing returns. So the "end of a run"
  may not depend on the return of the loop (see 25).
- **To 6.** The hook "directly before the commit" is **optional and gets no `Window`** on the Mac. Every method of winit's `Window` off the main thread
  waits for the main thread (`winit: window.rs:40-51`), also `pre_present_notify`, which is empty there, and also dropping the last `Arc`. If the main
  thread waits for the render thread at that moment, both wait for ever. So: **the render thread owns no `Arc<Window>`**. Where Linux needs it, it is
  in the Linux surface.
- **To 9.** Also the refresh interval of the screen the window is on, asked again after a move.
- **To 11.** `next_step` of phase 15 has a parameter `gl_attempt`. The order of surfaces should be a list of the platform: Mac = Metal, software. The
  report names the surface and the **device** ("Apple M2", "Apple Paravirtual device").
- **To 13.** On the Mac the event of the scale can come late, after a whole live resize, and once more with the same numbers right after the start. Equal
  numbers must cost no frame.

**Drawing**

19. `present` has a third answer, **"no drawable now"**. It is no fault and no frame: the surface stays, the same picture is shown later without drawing
    it again, and the waits grow (16 ms to 1 s). `FrameOutcome::Later` of phase 15 is the right word for the driver.
20. **One wrapper around every job of the render thread**, also around attach and detach: a plain function that gets the job. The Mac opens an
    autorelease pool there. Others have none.
21. **Draw one frame now and wait for it, with a time limit**, called from `Resized` on the UI thread. The result says presented or late. A late frame is
    shown when it is ready.
22. The surface is made in two parts: on the **main thread** the layer is made and put into the view, on the render thread device objects and Skia. A
    plain value goes from the first to the second. `raw_window_handle` is refused off the main thread.
23. A call on the main thread **before** a job with a new size or scale, for the layer. Today `resize` runs only on the render thread.

**Structure**

24. A step of the platform on the event loop builder, before the loop is made: menu off, activation policy, and no focus stealing in automated runs
    (`with_activate_ignoring_other_apps`). And a step after the start, when the app object exists, for the menu.
25. **The run ends in `exiting`, in one function.** Driver end, capture, report. The close button, Cmd+W, `--frames`, a fault and `terminate:` all end
    there. It must be safe to be called once from each way, and it must finish before it returns, because on the Mac the process may be gone after it.
26. No timer of Windows' modal loop in shared code. On the Mac the normal events go on during a resize.
27. The table of services has `get_command_modifier`: 8 on the Mac, 1 elsewhere (as 17-08 expects).
28. The opaque window number of item 1 is the `NSView` pointer on the Mac. Phase 23 puts its text view on top of that view and attaches
    VoiceOver to it; both must be able to reach it on the main thread only.
29. The app gives a name for menus beside the title of the window. The title is the default.

## 10. Testing, CI and pictures

### GitHub's Macs

- `macos-26` is arm64, 3 cores, 7 GB. The image of 2026-12-15 has macOS 26.7.3 [CITED: github.com/actions/runner-images, macos-26-arm64-Readme.md].
- They show a Metal device "Apple Paravirtual device". Homebrew's formula `ratty` expects exactly this name in its test on arm64, and the test script
  of `handy-computer/transcribe.cpp` says that GitHub's runners "expose an 'Apple Paravirtual device' whose Metal **compute** is broken" [CITED: both
  repositories]. Open reports exist: [runner-images 14840](https://github.com/actions/runner-images/issues/14840) (drawing in the browser stalls on
  paravirtual Metal). [runner-images 15600](https://github.com/actions/runner-images/issues/15600) (pipelines leave memory behind) is closed.
- Uno runs its whole Skia suite with Metal on hosted `macOS-26` machines of Azure (`uno@build/ci/tests/.azure-devops-tests-desktop-macos.yml`,
  `build/test-scripts/macos-skia-runtime-tests.sh`). It met nil drawables and slow presents there, but not wrong pictures as far as its history shows
  [ASSUMED]. Uno's own documentation still says Metal "might not be available" there and that the host falls back to software [CITED:
  platform.uno/docs/articles/features/using-skia-macos.html]. **So a green run proves nothing unless the lane checks which surface drew.**
- The image gives `/bin/bash` the rights for screenshots and for sending input [CITED: runner-images, `configure-tccdb-macos.sh`]. So `screencapture`
  and injected events should work from a step. Which rows apply to macOS 26 was not settled [ASSUMED].
- At most five Mac jobs run at once. Two are used by each run today.

### What can be tested where

| Without a person | Only the owner on the Mac |
|---|---|
| Skia on Metal in a texture without a window; read back; the device name | that colours look right on the real screen |
| The window opens, draws with Metal, in the right size and scale; nil drawable through a fake layer | real frame times at 60 and 120 Hz, with the presented times |
| `setFrame`, zoom, full screen in and out by code; no fault, last frame has the last size | dragging the edge: nothing stretched, no blank strip |
| Menu items exist, with names, keys and actions; Quit ends the run with its report | the menu bar in use, Hide, Dock, Cmd+Tab |
| Recorded wheel and key events through the maps; injected mouse and keys if the probe says they arrive | trackpad: one to one, coasting, no second fling |
| Accelerator texts and tooltips, both kinds, on every system | the signs are readable in the tooltip |

### Pictures

There are 11 pages (10 families and Settings). Following phase 20: light at 100 % and at 200 % (the Mac's normal scale), and Buttons and TextInput in
dark and high contrast: **26 pictures**, in `tests/golden-macos/`. macOS draws glyphs with CoreText, so the Windows pictures cannot fit; on Linux 71 of
83 failed for the same reason (20-RESEARCH.md).

The pictures are made by CI from the headless run in software on `macos-26`, as on Linux. The window with Metal is compared with them under the GPU
policy that exists: `channel_threshold = 6`, `max_diff_fraction = 0.0007` [VERIFIED: image-diff-policy-gl.toml:34-35]. At 200 % edges have a smaller
share of the pixels, so it should fit better than at 100 % [ASSUMED]. If it does not fit, the number goes to the owner; no policy changes by itself.
Criterion 1 asks that the Metal window matches, so this comparison must become blocking in the end.

**The scale of the window in CI is not known** (A15). The headless run can draw both scales anywhere, so the 26 pictures do not depend on it. A
window has the scale of its screen, and macOS offers no way to ask for another one. So the lane can compare the Metal window only with the half that
fits the screen, most likely the 100 % pictures. For the other half a Metal texture without a window is drawn at that scale (the target of 22-02 needs
no screen), and the real 200 % window is seen by the owner.

### Nothing else changes

No Windows, browser or Linux picture, no tolerance and no Windows budget changes by this phase. `size-budget.toml` has **no entry for macOS** and the
`size` job does not run there. See C-4.

## 11. Upstream tests

| Test | What to do |
|---|---|
| The rows of section 7 | plan 22-01 |
| `uno@src/Uno.UI.UnitTests/Windows_UI_Input/Given_MacOSTitleBarMath.cs` | a title bar drawn by the app; we have the one of the system. Not in the tracker: a search finds no row. Add `n/a` with this reason |
| `Given_MacOSNativeView.cs` (native views in the tree) | `n/a`, we host none |
| `Given_MacOSAccessibilityOnDemand.cs` | waits for phase 23 |
| WinUI | has nothing for macOS |

The behaviour of Uno's host has no tests of its own to port beyond these. Its fault history is the better source; section "Common Pitfalls" has it.

## 12. Files shared with other phases

| File | Phase | Rule |
|---|---|---|
| `keyboard_accelerator.rs`, `menu_flyout_item.rs`, `commands/app_bar_button_helpers.rs`, `tool_tip_service.rs` | the branches of **15 and 28** have changed `tool_tip_service.rs`, and 15-11 and 28-03 name it. The other three are untouched in all open branches. 17-06 changes only `keyboard_accelerator_utility.rs` | 22-01 is merged after 15 and 28 |
| `text_editing/text_command_bar_flyout.rs` | 17-09 | 22-05 comes after it |
| `skia_handles.rs`, `skia_drawing_factory.rs`, `skia_gl_target.rs` | the branch of **28** has changed `skia_handles.rs` and `skia_drawing_factory.rs` (28-02). Nobody changes `skia_gl_target.rs` | 22-02 is merged after 28. If a later plan of 20 moves the GL version parser, merge by hand |
| `Cargo.lock` | 19-03, 19-06, 19-07, 19-11 name it or `Cargo.toml` | 22-02 and 22-04 add crates; the second to merge lets Cargo write the file again |
| `ci.yml` | 20-07, and 23, 24 | this phase uses a file of its own, `macos-window.yml` |
| `apps/*/src/main.rs`, `Cargo.toml`, `Cargo.lock` | 16, 20-03 | 22-04 after 16; if 20-03 runs at the same time, one of both merges second |
| `uno-host-winit` | 16, 20-04 | 22 should not touch it. If it must, the list in section 9 was not followed |

## Standard Stack

### Core

| Library | Version | Purpose | Why |
|---------|---------|---------|-----|
| `winit` | `=0.30.13` | window, loop, input | in the workspace |
| `objc2` | `=0.6.5` | messages, classes, autorelease pool | approved; already locked through softbuffer |
| `objc2-foundation`, `objc2-app-kit`, `objc2-quartz-core` | `=0.3.2` | strings, menu, screen, layer | approved; already locked |
| `objc2-metal` | `=0.3.2` | device, queue, texture, command buffer | approved; **new in `Cargo.lock`** beside winit's 0.2.2 |
| `softbuffer` | 0.4.8 | fallback in software | in the workspace. Main thread only on macOS, no pace of its own |
| libSkiaSharp | 4.159.0 | Skia | in use |

### Supporting

| Library | Version | When |
|---------|---------|------|
| `block2` | `=0.6.2` | only for `addPresentedHandler`, to measure real frame times. Approved, new in the lock. Leave it out of the product if the measuring is a test |
| `swift` of the runner | - | the probe of 22-03, so that it needs no crate |

### Alternatives considered

| Instead of | Could use | Why not |
|------------|-----------|---------|
| `objc2-metal` directly | `metal` crate, `wgpu` | not in the set; `metal` is the old line |
| our ten lines for the resize | crate `metal-live-resize` | not in the set, and it is two setters |
| Skia Ganesh | Graphite | the symbols exist, but all other hosts use Ganesh |

Turn default features off for the `objc2-*` crates and list the classes. Features that were seen in the sources: `CAMetalLayer` needs the feature
`objc2-metal` of `objc2-quartz-core` for `setDevice`, `setPixelFormat` and `nextDrawable`.

No installation is needed on a developer machine. Nothing outside STACK.md is needed.

## Package Legitimacy Audit

Checked with `gsd-tools query package-legitimacy check --ecosystem crates` on 2027-01-01.

| Package | Registry | First published | Downloads a week | Source | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| objc2 | crates.io | 2021-11 | 7.4 M | github.com/madsmtm/objc2 | OK | approved by the owner |
| objc2-foundation | crates.io | 2021-11 | 6.5 M | same | OK | approved by the owner |
| objc2-app-kit | crates.io | 2024-04 | 4.9 M | same | OK | approved by the owner |
| objc2-quartz-core | crates.io | 2024-04 | 4.6 M | same | OK | approved by the owner |
| objc2-metal | crates.io | 2024-04 | 2.8 M | same | OK | approved by the owner |
| block2 | crates.io | 2021-11 | 6.7 M | same | OK | approved by the owner |

**Removed [SLOP]:** none. **Suspicious [SUS]:** none.

## Architecture Patterns

### System Architecture Diagram

```
 mouse, trackpad, keys          AppKit: resize, full screen, menu, Cmd+Q
        |                                   |
        v                                   v
  winit events (main thread) ------> uno-host-winit loop (phase 16) <---- table of uno-host-macos
        |                                   |                             (menu, keys, rate, services)
        | pointer_map, key map              | HostDriver: is a frame due?
        v                                   v
  core: input, layout, animation ---> FrameSnapshot + size
                                            |
                  new size or scale? -- yes --> set layer: frame, scale, drawableSize (main thread)
                                            |
                                            v
                         render thread, one autorelease pool per job
                         Skia (Ganesh) -> own BGRA8 texture -> [capture: read back, PNG]
                                            |
                                            v
                                      nextDrawable
                          nil |                       | drawable
                              v                       v
                   "later": wait 16 ms..1 s    copy, present, commit (same queue)
                   texture is kept                    |
                                                      v
                                  pace: start + 1 / maximumFramesPerSecond
                                                      |
                                    Presented --> main thread --> next frame

  Resized: the main thread waits for "Presented", with a limit
  Metal cannot be made -> softbuffer on the main thread, and the report says so
  Cmd+Q, Dock, logout -> terminate: -> exiting -> end of the run -> process is gone
```

### Recommended Project Structure

```
crates/uno-gfx-skia/src/skia_metal_target.rs   # Skia on a texture, plain pointers, every system compiles it
crates/uno-host-macos/src/
    lib.rs             # the table for uno-host-winit, services, report
    metal_surface.rs   # layer part (main) and RenderTarget part (render thread); no AppKit, so iOS can take it
    pacing.rs          # interval, next start, waits after nil: pure functions with tests on every system
    menu.rs            # the menu
    input.rs           # key map, Ctrl+click
crates/uno-host-macos/tests/window_macos.rs    # main thread, harness = false
.github/workflows/macos-window.yml
tools/macos/                                   # probe, lane script
tests/golden-macos/
```

`pacing.rs` and the tables of `input.rs` must compile and be tested on Windows, because most work is done there. The rest is under
`cfg(target_os = "macos")`. `tools/xtask/src/port_status.rs:649-675` knows only the line `#![cfg(windows)]` as "not for this machine". If a ported test
is in the new crate under `#![cfg(target_os = "macos")]`, that function must learn the line. With the plan above no ported test is there.

### Pattern 1: the main thread owns the layer, the render thread owns the picture

The render thread gets the device, the queue and a retained layer. It only calls `nextDrawable` and reads the texture. Everything else of the layer is
set on the main thread, before the job is handed over.

### Pattern 2: nil is an answer

Three answers of `present`: shown, later, broken. Only "broken" leads to the next surface. That keeps Metal when a window is covered.

### Anti-Patterns to Avoid

- `Arc<Window>` on the render thread. It can hang, also when it is only dropped.
- Taking the drawable first. It works on a phone and stalls in a covered window.
- `present(_:)` of the command buffer together with `presentsWithTransaction`.
- Cleaning up after `run_app`. It never runs after Cmd+Q.
- `contentsGravity` resize, the default. It is what stretches.
- `cfg(target_os = "macos")` for a key or its name.
- A silent fall back to software in a test lane.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Full screen | own window over the screen | the green button, `set_fullscreen` | Spaces, notch, menu bar |
| Coasting of the trackpad | our fling | the wheel events of the system | otherwise it coasts twice |
| Waiting for the GPU | fences, semaphores | one queue | commands of one queue keep their order |
| Window in the back | own checks | `Occluded` | covers minimise, Spaces, hide |
| Menu keys | own key handling for Cmd+Q, W, H | menu items | AppKit handles all layouts |
| Skia on Metal | new wrapper | the target of the trial | it ran on a phone |

## Common Pitfalls

### 1: The window freezes after a nil drawable
**What goes wrong:** the frame that failed is never asked for again. **Why:** the app is idle, nothing else wakes it (Uno `3759cbf999`).
**How to avoid:** "later" gives the driver a wake time. **Warning sign:** the window is right again when the mouse moves.

### 2: The render thread sleeps one second per frame
**Why:** `nextDrawable` with no free drawable. **How to avoid:** take it last, pace by timer, one frame in flight.
**Warning sign:** a frame time of about 1,000 ms in the log of CI.

### 3: Memory grows slowly
**Why:** no autorelease pool on the render thread. **How to avoid:** entry 20 of section 9. **Warning sign:** the memory of an animated page after ten
minutes.

### 4: Blurred or quarter-size picture after a change of screen
**Why:** `contentsScale` and `drawableSize` are not set together (`8ad470b894`, `576f22a095`). **How to avoid:** one function sets frame, scale and
size. **Warning sign:** the capture is right and the screen is not. So the lane also takes a real screenshot.

### 5: Cmd+Q loses the capture or hangs
**Why:** the end runs after the loop, or `exiting` waits for the render thread while that calls the window. **How to avoid:** entries 6 and 25.

### 6: Red and blue are swapped in software only
**Why:** the native order on macOS is RGBA. **How to avoid:** section 2. **Warning sign:** only in the fall back. Test a red square.

### 7: A test lane is green and drew in software
**How to avoid:** the lane fails when the report does not say Metal and name the device.

### 8: The window takes the focus of the owner in automated runs
**How to avoid:** entry 24.

### 9: The first menu has the wrong name
**Why:** no bundle. Accepted until phase 23.

## Code Examples

### Skia on a texture (from the trial, it ran on an iPhone 14)

```rust
// Source: origin/spike/ios, .planning/spikes/002-ios-uikit-host/uno-gfx-skia-metal.patch
let info = sys::gr_mtl_textureinfo_t { fTexture: texture };
// SAFETY: the caller's contract; the C API copies and retains the texture.
let backend = unsafe { self.lib.sk.gr_backendrendertarget_new_metal(width as i32, height as i32, &info) };
let backend = nn(backend, "gr_backendrendertarget_new_metal")?;
// SAFETY: context and backend are live; the surface copies the backend description.
let raw = unsafe {
    self.lib.sk.sk_surface_new_backend_render_target(
        self.context as *mut sys::gr_recording_context_t,
        backend,
        sys::gr_surfaceorigin_t_TOP_LEFT_GR_SURFACE_ORIGIN,
        sys::sk_colortype_t_BGRA_8888_SK_COLORTYPE,
        null_mut(),
        null(),
    )
};
```

### Showing it (a sketch, [ASSUMED]; not compiled)

```rust
// Signatures read in objc2-quartz-core 0.3.2 and objc2-metal 0.3.2:
//   pub fn nextDrawable(&self) -> Option<Retained<ProtocolObject<dyn CAMetalDrawable>>>;
//   fn presentDrawable(&self, drawable: &ProtocolObject<dyn MTLDrawable>);
//   fn waitUntilScheduled(&self);
//   fn commit(&self);
let Some(drawable) = layer.nextDrawable() else { return Ok(Shown::Later) };
// copy min(size of our texture, size of drawable.texture()) with a blit encoder on Skia's queue
if wait_for_transaction {
    commands.commit();
    commands.waitUntilScheduled();
    // hand the drawable to the main thread, which calls present() inside the Resized handler
} else {
    commands.presentDrawable(ProtocolObject::from_ref(&*drawable));
    commands.commit();
}
```

## State of the Art

| Old | Current | When | Impact |
|-----|---------|------|--------|
| `CVDisplayLink` | `NSView.displayLink`, `CAMetalDisplayLink` | macOS 14, old one deprecated in 15 | none of them from macOS 12 on; revisit when 14 is the oldest version |
| `metal` crate | `objc2-metal` | 2024 | use the second |
| OpenGL on macOS | Metal | deprecated since 10.14 [ASSUMED] | no GL path on the Mac |
| `macos-15` images | `macos-26` | the 15 images begin to go in August 2027 [CITED: runner-images 15456] | fixed label `macos-26`, as today |

## Suggested plans

Limits are bytes of the Windows program (`hello`, `max_bytes = 7119974`, about 7,012,000 used, other phases need about 55,000). Code under macOS costs
nothing there.

| Plan | Wave | Needs | Content | Limit |
|------|:---:|---|---------|:---:|
| **22-01** Texts and tooltips of accelerators | 1 | merge after 15, 28 | CO-108: red tests first, the text of a key, the second tooltip, menu items and app bar buttons. Five waiting rows and the `n/a` row; comments, `08-11` deviation. Files: `keyboard_accelerator.rs`, `tool_tip_service.rs`, `menu_flyout_item.rs`, `toggle_menu_flyout_item.rs` and `radio_menu_flyout_item.rs` if they need it, `commands/app_bar_button_helpers.rs`, `tests/keyboard_accelerators.rs`, `tests/tool_tip.rs`, two tracker files | 8,000 |
| **22-02** Skia on Metal | 1 | merge after 28 | `skia_metal_target.rs`, `skia_handles.rs`, `skia_drawing_factory.rs`, `skia_gl_target.rs`, `lib.rs`; shared `read_pixels`. A test under macOS with a device and a texture, no window: red square, one scene, read back, prints the device. `objc2-metal` as a dev-dependency there. Runs in the existing job `tests (macos-26)`. Files also: `crates/uno-gfx-skia/Cargo.toml`, `Cargo.lock` | 500 |
| **22-03** Probe of the CI Mac | 1 | nothing | `.github/workflows/macos-window.yml`, `tools/macos/probe.swift`: device, a layer with 120 frames and their presented times, number of nil, `backingScaleFactor` and the sizes of the screen, `setFrame`, full screen, covered window, screenshot, injected mouse, wheel and keys, the pin and the transaction way side by side. 20 runs. Settles A2 to A5 and A15 | 0 |
| **22-04** The crate `uno-host-macos` | 2 | 16, 17, 22-02, 22-03 | Table, layer, order of one frame, software fallback, report with device. `menu.rs`, `input.rs` and `pacing.rs` in a first working form, with their calls in `lib.rs` already wired, and **both test programs declared** in `Cargo.toml` with one small test each. `hello` and `catalog` open. Files: the new crate, `Cargo.toml`, `Cargo.lock`, the two `main.rs` | 0 |
| **22-05** Names of the Mac keys | 2 | 17-05, 17-09, 22-01 | One function for both kinds, the context menu uses it too, deviation file. Files: `keyboard_accelerator.rs`, `text_command_bar_flyout.rs`, their tests | 1,000 |
| **22-06** Pace, nil, resize, screens, full screen | 3 | 22-04 | `metal_surface.rs`, `pacing.rs`, `tests/window_macos.rs`. Section 5 in both steps, the second behind a constant. Hidden window | 0 |
| **22-07** Menu, quit, mouse and keys | 3 | 20-04, 22-04 | `menu.rs`, `input.rs`, `tests/input_macos.rs`. Cmd shortcuts in a text box and a list, Ctrl+click, precise wheel, Quit with a capture | 0 |
| **22-08** The blocking lane | 4 | 22-06, 22-07 | `macos-window.yml`, `tools/macos/lane.sh`: all pages with Metal against headless, device and scale checked, screenshot, makes the 26 pictures as an artifact, measures the program size | 0 |
| **22-09** Pictures and the owner's check | 5 | 22-05, 22-08 | `tests/golden-macos/`, page for the review, program to download, list below, CO-108 and CO-152 closed. **Waits for the owner** | 0 |

Together at most 9,500 bytes. **22-03 can start today** and meets no open branch. 22-01 and 22-02 need nothing
of 15 and 28 in content. They can be written today too, but are merged after those phases. The overlap is small: about ten lines in
`tool_tip_service.rs`, four added rows in `skia_handles.rs` and about twenty lines in `skia_drawing_factory.rs` [MEASURED, diff of the branches]. The
three plans of wave 1 share no file. 22-06 and 22-07 share none either, because 22-04 declares both test programs and all wiring; if one of them must
change `lib.rs` or the `Cargo.toml` of the crate, they run one after the other. 22-05 can run as soon as phase 17 is merged, also before 16. If
20-04 is not merged yet, 22-07 takes it over and phase 20 uses the result. Phase 18 is needed only for system fonts and settings at the start; the
pictures use the committed fonts.

**The first proof of A1 is 22-02 itself.** Its device test joins `tests (macos-26)`, which is a required check. So it runs on its own pull request
first, three times. Red or not steady: the test moves into `macos-window.yml`, which blocks nobody, the finding is written down, and the target is
merged with the tests that need no device. No skip without a word: a run without a device says so in the log.

**Where it is built and run.** Nobody can build for macOS on the Windows PC. The loop is: change, push the branch of the plan, read the workflow. So keep
logic in pure functions that run on Windows, and plan few, larger steps. The owner's Mac may be used in a folder of its own, without installing
anything, but not by this research.

## Assumptions Log

| # | Claim | How sure | Risk if wrong |
|---|-------|:---:|---------------|
| A1 | Skia Ganesh draws correctly on the "Apple Paravirtual device" | 75 % | Metal pictures only on the owner's Mac; the lane checks opening and errors only |
| A2 | A window on the CI Mac gets drawables regularly | 80 % | tests of the order with a fake layer; waits grow |
| A3 | Injected input and screenshots work from a step on macOS 26 | 70 % | recorded events only, more for the owner |
| A4 | Drawing inside `Resized` with the pin leaves no strip that one sees | 55 % | the transaction way, or the strip in page colour is accepted |
| A5 | The transaction way works when the main thread calls `present()` | 65 % | stay with the pin |
| A6 | Metal fits the GPU policy against the headless pictures | 65 % | the owner gets numbers and decides on pictures drawn by Metal |
| A7 | The two rows of `skia_functions!` cost nothing in the browser build | 85 % | `cfg` on the rows |
| A8 | 100 ms is a good limit for the wait in a resize | 60 % | one constant |
| A9 | Without a bundle the first menu shows the name of the program file | 85 % | nothing |
| A10 | Loss of the GPU does not happen on Apple silicon in a way we must handle | 80 % | the error of the command buffer becomes "broken" |
| A11 | The names of 22-01 cost at most 8,000 bytes | 75 % | the plan measures, and shortens rare keys |
| A12 | Rows 1 and 2 of CO-108 are green without new code | 85 % | a small fault in the inherited path |
| A13 | The signs of the Mac keys are in the font or the fallback | 75 % | words instead of signs for keys |
| A15 | The screen of the CI Mac has the scale 1.0 | 60 % | the other scale, then the other half of the pictures |
| A14 | Phase 16 takes over the list of section 9 | - | this phase changes the shared loop, after agreement with phase 20 |

## Open Choices

For the owner. Each has one recommendation, so that planning can go on.

**C-1. What paces the frames.**
- a) A timer on the render thread at the rate of the screen, as Uno.
- b) The display links of macOS 14, and the timer for 12 and 13.
- c) `CVDisplayLink`, with a new crate.

**Recommendation: a.** One way for all versions, it works in CI, and no crate is added. 22-06 measures on the CI Mac and 22-09 on the real one. b is a
later improvement if the owner sees uneven movement at 120 Hz.

**C-2. Resize.**
- a) Pin and draw in the event. Then try Apple's transaction way, and keep it only if it holds.
- b) Only the pin, as Uno.
- c) Transaction way for every frame.

**Recommendation: a.** b can leave a blank strip, which criterion 2 forbids. c costs time in every frame and has a report against it.

**C-3. Who draws the Mac pictures.**
- a) The headless run in software on `macos-26`; the Metal window is compared with them.
- b) The Metal window on the CI Mac.
- c) The Metal window on the owner's Mac.

**Recommendation: a.** It is the same on every run and is how Windows and Linux work. A virtual GPU should not define what is right. If A6 fails, c with
the owner.

**C-4. A size limit for macOS.**
- a) Measure and report in 22-08, no limit yet.
- b) A limit with 5 % room, as on the other systems.

**Recommendation: a**, and the owner sets b after the return, because a new entry in `size-budget.toml` is theirs. Until then `hello` links its window
code on macOS freely, as no job measures it.

**C-5. A menu item for full screen.**
- a) None. The green button and Escape or the button again.
- b) "View", "Enter Full Screen" with Ctrl+Cmd+F.

**Recommendation: a.** The owner approved a menu with Quit, Close and Hide. Escape leaves a native full screen only if the app does not use the key
[ASSUMED]; the button and Mission Control always do.

**C-6. Colours on wide-colour screens.**
- a) No colour space on the layer, as Uno.
- b) sRGB, so that colours are the ones of the browser.

**Recommendation: a.** It is like Uno and needs no more crates. On a modern Mac colours are then a little stronger than on Windows. The owner looks at
it in 22-09; b is one line later, with the crate `objc2-core-graphics`, which is locked but not in our direct set.

**C-7. Ctrl with a click.**
- a) The Mac host turns it into a right click.
- b) It stays a left click with Control, as in Uno.

**Recommendation: a.** Every Mac app opens the context menu by it, and with Cmd for "add to the selection" (17) nothing else needs Ctrl+click. Record the
deviation.

**C-8. Names of the keys.**
- a) Signs in Apple's order without plus: "⌘C", "⌃1".
- b) Words: "Cmd+C", "Ctrl+1".

**Recommendation: a.** 17-09 does it already and Apple's guideline wants it.

**C-9. How Quit ends the app.**
- a) `terminate:`, and the end of the run is in `exiting`.
- b) Our own target that closes the window the normal way first.

**Recommendation: a.** The Dock and a logout take this way anyway, so it must work. b is needed on the day an app can refuse to close.

## Open Questions

1. **Does phase 16 put the order of surfaces and the three answers of `present` into its first version?** Recommendation: yes, entries 11, 19 and 21
   are the ones that hurt most if they come later.
2. **Where does the file for the layer live so that iOS can use it?** ARCHITECTURE.md gives it a shared place. Recommendation: in `uno-host-macos`
   without any AppKit type. Phase 31 moves it in one step when a second user exists.
3. **Is the first picture blank for a moment?** The window is seen before the first frame. Windows solved this in phase 12. Recommendation: make the
   window hidden and show it after the first `Presented`, if the probe shows that a hidden window gets a drawable. Otherwise the page colour.

## Environment Availability

| Dependency | Required by | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| macOS with Xcode tools | every plan from 22-02 on | not on the PC; CI `macos-26` | 26.7.3 | - |
| Metal device in CI | 22-02, 22-08 | yes by other projects' reports, not proven here | "Apple Paravirtual device" | software lane |
| libSkiaSharp for macOS | all | yes, by `tools/fetch-skia.ps1` | 4.159.0 | - |
| PowerShell in CI | the fetch script | yes, used by the green job | - | - |
| The owner's Mac | 22-09 | yes, approved for running the catalog in a folder; the owner is away | Apple silicon | waits |

**Missing with no fallback:** nobody can see a real screen before the owner is back. All other steps go on.

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | `cargo test`, `cargo xtask` gates, `cargo xtask image-diff` |
| Config file | none beyond `Cargo.toml`; `image-diff-policy.toml`, `image-diff-policy-gl.toml` |
| Quick run | `cargo test -p uno-element --test keyboard_accelerators --test tool_tip` (22-01, 22-05); `cargo test -p uno-host-macos` (pure parts, on Windows) |
| Full suite | `cargo test --workspace` on Windows, the jobs `tests (macos-26)` and `macos-window` in CI |

### Phase Requirements to Tests

| Req | Behaviour | Type | Command | Exists? |
|-----|-----------|------|---------|---------|
| APP-14 / crit. 3 | Text of each key; first accelerator only; hidden mode gives no tooltip; the app's tooltip wins; menu items show the text | unit, ported | `cargo test -p uno-element --test keyboard_accelerators --test tool_tip` | files yes, tests no: 22-01 |
| APP-14 / crit. 3 | Mac names when the host answers 8, others when nobody answers, both in one run | unit | same, 22-05 | no |
| APP-14 / crit. 1 | Skia draws on a Metal texture; red is red; the device is named | integration | `cargo test -p uno-gfx-skia metal` on macOS | no: 22-02 |
| APP-14 / crit. 1 | Every page opens in the window with Metal and fits the headless picture | lane | `tools/macos/lane.sh` | no: 22-08 |
| APP-14 / crit. 2 | Nil is "later": the surface stays, the picture comes | unit with a fake | `cargo test -p uno-host-macos pacing` | no: 22-06 |
| APP-14 / crit. 2 | `setFrame` 50 times, full screen in and out: the last drawable has the last size, no fault, no second surface | live | `cargo test -p uno-host-macos --test window_macos` on macOS | no: 22-06 |
| APP-14 / crit. 2 | Precise wheel with recorded values moves one to one, no fling after it | unit | `cargo test -p uno-host-winit` (20-04), `--test input_macos` | no: 22-07 |
| APP-14 / crit. 3 | Menu has the items with name, key and action; Quit writes the capture and the report | live | `--test input_macos` on macOS | no: 22-07 |
| APP-14 / crit. 3 | Cmd+A, C, X, V, Z in a text box; Cmd+click in a list | live if A3 holds, else through the event map | `--test input_macos` | core part in 17 |
| APP-14 / crit. 4 | A person on a Mac | manual | list below | 22-09 |

Live tests need the main thread: `harness = false`, as `apps/catalog/tests/surface_loss_win32.rs` does.

### Sampling Rate

- **Per commit:** the quick run on Windows, Clippy for the changed crates.
- **Per plan:** push the branch; `tests (macos-26)` and `macos-window` green. A lane that drew in software is red.
- **Per wave:** all required checks and the Windows pictures.
- **Before the phase is verified:** the full suite, then the owner's list.

### Wave 0 Gaps

- [ ] `.github/workflows/macos-window.yml` and `tools/macos/probe.swift`, plan 22-03
- [ ] A test with a Metal device in `uno-gfx-skia`, plan 22-02
- [ ] A fake layer that gives nil in a given order, plan 22-06
- [ ] `tests/golden-macos/`, plan 22-09, **with the owner**

### The owner's list (22-09)

1. Look at the 26 pictures and say yes or no to each.
2. Open the catalog, go through all pages. Is the text sharp, are the colours right, in light and dark?
3. Scroll a long list with the trackpad, slowly and with a flick. It follows the fingers and coasts once.
4. Drag the edge and the corner, slowly and fast. Nothing stretches, no blank strip. Do it once with each setting of the switch.
5. Full screen by the green button and back, three times. Once while something is animated.
6. Cover the window, minimise it, change the Space, come back. The picture is there at once. Activity Monitor shows almost no load while it is hidden.
7. If there is a second screen with another scale: drag the window over and back.
8. Menu: Hide, Show All, Close, Quit, by mouse and by keys. Also Quit from the Dock.
9. In a text box: Cmd+A, C, X, V, Z, Shift+Cmd+Z, Cmd with arrows, Option with arrows. In a list: Cmd+click, Shift+click.
10. Right click with two fingers and with Ctrl+click. Hold the mouse over a button with an accelerator and read the tooltip.
11. Send back the report that the program prints: device, rate, frame times.

## Security Domain

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication, V3 Session, V4 Access Control | no | the app has no accounts |
| V5 Input Validation | yes | sizes, scales and deltas from the system are checked before use: finite, not negative, at most the largest texture |
| V6 Cryptography | no | only the SHA-256 pin of the Skia package |
| V10 / supply chain | yes | exact pins, `Cargo.lock`, actions by commit, hash of the package |

### Trust boundaries

AppKit to the host (events, sizes); host to Skia's C interface (raw pointers); the disk to the process (`libSkiaSharp.dylib`); CI (pull requests start
the workflow).

### Known Threat Patterns

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Wrong size or a dead texture given to Skia | Tampering, Elevation | the size comes from the texture itself; the target holds a reference; `unsafe` only in two files |
| Use of a layer or view after the window is gone | Elevation | the run ends the render thread before the window is dropped |
| A library of somebody else is loaded instead of Skia | Tampering | the path of `UNO_SKIA_LIB` or the cache, never the working folder; version and functions are checked at load. Signing and the bundle are phase 23 |
| The app hangs (two threads wait for each other, nil for ever) | Denial of service | entries 6, 19 and 21; every wait has a limit |
| A pull request runs code with rights | Elevation | the new workflow has `permissions: contents: read`, no secrets, `persist-credentials: false` |
| The report or a picture shows private data | Information disclosure | the report has device, rate and sizes, no user or path; screenshots only from CI machines |
| Cmd+C of a password | Information disclosure | rule of phase 17, no change here |

## Sources

### Primary (HIGH)
- winit 0.30.13, objc2-quartz-core, objc2-metal, objc2-app-kit 0.3.2, softbuffer 0.4.8: source in the local registry.
- Packages `SkiaSharp.NativeAssets.macOS`, `.Linux`, `.Win32` 4.159.0: symbol tables and version commands read from the files.
- WinUI `14364e6c`, Uno `2644c82a6f`: the files named in the text. This repository at `18665065`, branch `origin/spike/ios`.
- Apple: `CAMetalLayer` (`nextDrawable`, `allowsNextDrawableTimeout`, `maximumDrawableCount`, `pixelFormat`, `framebufferOnly`, `drawableSize`,
  `colorspace`, `displaySyncEnabled`, `presentsWithTransaction`), `CADisplayLink`, `CAMetalDisplayLink`, `CVDisplayLink`, `NSView.displayLink`,
  `NSScreen.maximumFramesPerSecond`, `NSApplication.terminate`, Human Interface Guidelines (keyboards, the menu bar), at developer.apple.com.

### Secondary (MEDIUM)
- github.com/actions/runner-images: readme of `macos-26-arm64`, `configure-tccdb-macos.sh`, the issues named in the text.
- thume.ca/2019/06/19/glitchless-metal-window-resizing; docs.rs/crate/metal-live-resize.
- platform.uno/docs/articles/features/using-skia-macos.html.

### Tertiary (LOW)
- Code of other projects that names the "Apple Paravirtual device" (Homebrew/homebrew-core `ratty.rb`, handy-computer/transcribe.cpp).
- Posts on Apple's developer forum, seen only as search results.

## Metadata

**Confidence breakdown:**
- Skia on Metal: HIGH. The functions were read from the libraries, and a trial ran on a phone.
- winit: HIGH. Source of the locked version.
- CO-108: HIGH for the cause, MEDIUM for the size.
- Resize: LOW for "no blank strip", HIGH for "no stretching".
- CI with Metal: MEDIUM. Others do it; nothing of ours ran.

**Research date:** 2027-01-01
**Valid until:** 2027-02-01, or until phase 16 is planned. Then check section 9 against its plans.
