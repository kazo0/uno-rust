# Architecture Research

**Domain:** one shared host layer, and new hosts for Linux, macOS, Android and iOS
**Researched:** 2026-12-29, code at `0ccc4219`, Uno at `2644c82a6f`
**Confidence:** HIGH for what the code does today, MEDIUM for the proposed layout, LOW where a row says so

Nothing was built or run for this document. "Trial" means the Android spikes 001 to 004 (`origin/spike/android`) and the iOS and macOS trials as the brief describes them. The iOS code is only on the Mac, so I could not read it.

Short paths: `win32/` = `crates/uno-host-win32/src/`, `wasm/` = `crates/uno-host-wasm/src/`, `headless/` = `crates/uno-host-headless/src/`, `capi/` = `crates/uno-capi/src/`, `element/` = `crates/uno-element/src/`.

## Main recommendation

1. Add **two crates**: `uno-host-common` (every host uses it) and `uno-host-winit` (Windows, Linux and macOS use it). Then add one thin crate per new platform.
2. The base of the shared layer is the platform-free half of `BrowserHost`, not `ElementHost`. `BrowserHost` already has the clock, the drain, resize, visibility and surface loss, and the Android trial ran on it. `ElementHost`'s settle loop and system fonts move into it.
3. **The core always runs on the platform's main thread.** Drawing runs on a render thread everywhere except the browser.
4. Text state and the accessibility tree are **read from the core after a frame**. They are not pushed through new `HostServices` entries. This fixes CO-01 at its root and keeps the C contract still until the C# milestone.
5. Fix the surface faults (CO-68, 69, 70, 72) in the Windows host **before** moving the code, so the move is a move and not a rewrite.

## System overview

```
 apps: catalog, hello            one shell, one window entry per platform
┌──────────────────────────────────────────────────────────────────────────┐
│ uno-host-win32  uno-host-linux  uno-host-macos │ uno-host-android  -ios  │ -wasm
│ (exists)        (new)           (new)          │ (new)             (new) │ (exists)
├────────────────────────────────────────────────┤                         │
│ uno-host-winit (new): loop, keys, pointer,     │ own loop: Looper,       │ rAF
│ softbuffer, GL surface                         │ UIApplication           │
├────────────────────────────────────────────────┴─────────────────────────┴──┐
│ uno-host-common (new): HostDriver, RenderThread, fonts and package files,   │
│ service helpers, key helpers, Metal surface (Apple only), a11y (feature)    │
├──────────────────────────────────────────────────────────────────────────────┤
│ core: uno-element, uno-dispatch, uno-styling, ...   uno-gfx-skia (+ Metal)  │
├──────────────────────────────────────────────────────────────────────────────┤
│ uno-host: contract only (std only, no dependencies)                         │
└──────────────────────────────────────────────────────────────────────────────┘
   uno-host-headless: also on uno-host-common; keeps fake clock and fake services
   uno-capi: stays beside the hosts, uses none of them
```

The platforms are crates, not modules, because each has its own dependencies and must compile to nothing elsewhere. `uno-host` cannot hold the shared code. It has no dependencies, and `uno-dispatch` sits on top of it. (HIGH)

## New and changed components

| Component | State | Users | Content |
|---|---|---|---|
| `crates/uno-host-common` | **new** | all Rust hosts and headless | see the file tables below |
| `crates/uno-host-winit` | **new** | win32, linux, macos | event loop, key map, pointer map, softbuffer and GL surfaces, desktop accessibility adapter |
| `crates/uno-host-linux` | **new** | apps | settings, clipboard, paths; X11 and Wayland both through winit |
| `crates/uno-host-macos` | **new** | apps | settings, clipboard, paths |
| `crates/uno-host-android` | **new** | apps | Activity glue, EGL surface, InputConnection, insets, TalkBack adapter |
| `crates/uno-host-ios` | **new** | apps | UIApplication and scene, UIView, UITextInput, insets, VoiceOver adapter |
| `uno-gfx-skia/src/skia_metal_target.rs` | **new** | macos, ios (through common) | Skia context on a Metal device and queue |
| `uno-host-win32` | changed, shrinks | apps | keeps `wndproc_hook`, `pointer_map`, `ime`, clipboard, registry settings |
| `uno-host-wasm` | changed, shrinks | catalog | keeps WebGL and raster backends, JS exports, packets |
| `uno-host-headless` | changed | tests, CLI | stops being a production dependency of win32 |
| `uno-element` | changed | all | frame status, caret after layout, text state and edits, new automation events |
| `uno-skia-sys` | changed | all | library lookup for macOS, Android and iOS (CO-74) |
| `uno-capi` | changed a little | C hosts | two size checks only; the rest waits (see "C host contract") |
| `uno-appmodel` | changed | phones | input pane, visible bounds, back request: nothing exists today (searched, HIGH) |

## File by file: what is shared, Windows only, or duplicated

### `uno-host-win32`

| Where | Verdict | Goes to |
|---|---|---|
| `element_host.rs:49-168` `ElementHost` | shared, no Windows code | merged into `HostDriver` in common |
| `element_host.rs:36,149-164` settle loop (8 passes) | shared; wasm lacks it | `HostDriver::frame` |
| `element_host.rs:171-183` package root | shared | common |
| `host.rs:50-88` `FrameInfo`, `FrameApp`, callbacks; `:92` `HostConfig` | shared by winit hosts | winit crate |
| `host.rs:128-190` `HostEvent`, wake, frame request, thread-locals | shared by winit hosts | winit crate |
| `host.rs:194` `with_core` | shared, **fault**: skips silently when re-entered, so input can be lost | queue the event instead of dropping it |
| `host.rs:242` keyboard input | shared, except `MapVirtualKeyW` at `:259` | winit crate, with a platform hook |
| `host.rs:283` `pump`; `:379` `redraw`; `:423` `on_presented`; `:488` `control_flow`; `:496-618` `Handler` | shared by winit hosts | winit crate |
| `host.rs:299` `start` | GL then software, only at window creation | winit crate, with an ordered list of surfaces |
| `host.rs:457` `on_failed` | **fault** CO-68: prints only | surface fallback |
| `host.rs:470-486` `arm_timer`, `timer_proc` | Windows only (modal loop workaround); wakes every second when idle (CO-73) | stays |
| `host.rs:625-830` system settings | reading is Windows only; applying is shared | split |
| `host.rs:852-905` `ApplicationHost`; `:909-985` run functions | shared by winit hosts | winit crate |
| `render_pacer.rs:18-64` | failure counting is shared, `DwmFlush` (`:43`) is Windows only | common, with a `fn` for the wait |
| `render_thread.rs` (whole file) | shared, no platform code | common, plus attach and detach |
| `surfaces.rs:35-160` softbuffer, `RasterTarget` | shared by win32 and linux; macOS only as fallback | winit crate |
| `surfaces.rs:166-420` GL through glutin | shared by win32 and linux | winit crate; CO-69 at `:189` |
| `host_services.rs:54-101,130,230,311-317,352-377,403` | shared: cursor requests, capture rule, string reading, URI guard, safe file read, table | common |
| `host_services.rs:60,163,189,215,244-304,306,336,379` | Windows only | stays |
| `ime.rs:82,479,538,562` | small shared helpers | common only when a second user appears |
| `ime.rs:107-271,591` | Windows only (IMM32) | stays |
| `key_map.rs:38,205,275` | winit types, any desktop | winit crate |
| `key_map.rs:231,287-460` | pure: modifiers, key and character events, pressed keys, release all, resize | common (Android and iOS need them too) |
| `pointer_map.rs`, `wndproc_hook.rs` | Windows only (WM_POINTER) | stay |

winit's own pointer and touch events are not used anywhere today. Linux and macOS need a **new** winit-to-`InputEvent` pointer map in the winit crate. (HIGH)

### `uno-host-wasm`

| Where | Verdict |
|---|---|
| `lib.rs:80-101` time conversion and delays | shared, to the driver |
| `lib.rs:215-330` clock, `drain`, content, factory | shared, **this becomes `HostDriver`** |
| `lib.rs:317` joins the next animation time into the wake time | shared; win32 `pump` (`host.rs:283`) and `uno_next_wake` (`capi/host_contract.rs:573`) miss it |
| `lib.rs:337-357` frame, with raster in the same frame after a GPU failure | rule is shared, code stays (one thread, no render thread) |
| `lib.rs:370,389` resize and visibility | shared |
| `lib.rs:429-478` context lost and restored, abandon first, generation | code stays; the order is the model for Android and iOS |
| `lib.rs:571` `needs_another_frame` | replaced by a core result (Pattern 2) |
| `input.rs:76-148` `PointerPacket`, `pointer_event` | shared with Android (the trial used it) and iOS: to common, without the DOM names |
| `input.rs:273-304` cursor and capture queue; `:609-747` `ImeState`, clipboard; `browser` and `webgl` modules | browser only |
| `input.rs:339` pumps before it dispatches input | shared rule; win32 does not do it, so its timers can start late |
| `assets.rs` faces, hashes, async loader | browser only; Android asset reading is similar, but the trial needed only `install` |

### `uno-host-headless` and the apps

| Where | Verdict |
|---|---|
| `headless_host.rs:119-130,177,222-295` strings, safe read, package files | to common; win32 uses them in production today |
| `headless_host.rs:269` `apply_system_settings`; `:280` `install_package_loader` | to common |
| `headless_host.rs:47-71` committed fonts; `:107-212` fake services; `:395-570` test host | stay; `HeadlessHost` holds a `HostDriver` and drives it with a fake clock |
| `apps/catalog/src/main.rs:113-175,183-190`, `apps/catalog/Cargo.toml:52` | `cfg(windows)` becomes "any desktop"; `continuous: true` at `:155` must go |
| `apps/hello/src/main.rs:93-252,263-270` | same |

**Duplicated today** (HIGH):

- Font install: `element_host.rs:60`, `headless_host.rs:60`, `wasm/lib.rs:121`.
- String reading from the core, three times. Safe file read, twice.
- Modifier bits: `key_map.rs:231`, `pointer_map.rs:99` and wasm.
- "Is another frame needed", three different answers.
- Pump, frame, replay loop, three times.
- Set-up of settings, window factory and image decoder, three times.
- GL framebuffer queries: `surfaces.rs:377` and the wasm `webgl` module.

## Data flow changes

1. Core to host: every frame returns what comes next (Pattern 2).
2. Core to host: the caret goes out after layout; phones also read text and selection ("Text input").
3. Host to core: range edits, visibility, insets and back, new.
4. Both ways: accessibility tree out, actions in ("Accessibility").
5. UI thread to render thread: attach and detach (Pattern 3).

## Seams

**Keep as a trait** (each has at least two implementers):

| Trait | Implementers |
|---|---|
| `RenderTarget` (`render_thread.rs:49`) | today: raster and GL. New: Metal (macOS and iOS), EGL (Android) |
| `HostServices` table (`uno-host/src/services.rs:77`) | every host already fills it |

**Use a struct of plain functions:** `DesktopPlatform` for the winit crate, filled by win32, linux and macos. Fields: read settings, services table, surfaces in order of preference, window created, window closing, arm timer. This follows the function-pointer rule for size.

**Plain functions or one concrete struct:** `HostDriver`, the Metal target, text state, text edits, accessibility tree. `GlRenderTarget` (`uno-gfx/src/graphics_context.rs:39`) has one implementer, so do not add a Metal sibling trait.

## Patterns

### Pattern 1: one driver, many loops

```rust
// uno-host-common. Owns the queue, the root, the factory and the clock. Never blocks, never sleeps.
impl HostDriver {
    pub fn new(options: &DriverOptions, callbacks: HostCallbacks) -> Result<Self, HostError>;
    pub fn input(&mut self, event: &InputEvent<'_>, now_ns: u64) -> Result<InputResult, HostError>; // pumps first
    pub fn frame(&mut self, now_ns: u64) -> Result<(FrameSnapshot, FrameStatus), HostError>;
    pub fn drain(&mut self, now_ns: u64) -> Result<FrameStatus, HostError>;
    pub fn set_metrics(&mut self, size_px: (u32, u32), scale: f64); // also DpiChanged, CO-71
    pub fn set_visible(&mut self, visible: bool);
}
```

`BrowserHost`, `HeadlessHost` and the winit loop each hold one, and so do Android and iOS. `set_metrics` is the single place for size and scale. Today win32 sends one event with a scale, wasm sends two, and nobody calls `notify_dpi_changed` (`uno-appmodel/src/display_information.rs`). CO-54 (elements keep old rounding) is a core fix that goes with it.

### Pattern 2: the core says what it needs next

`prepare_frame` already computes "another frame is needed" (`element/composition_target.rs:226-230`), but `frame` throws it away (`:243`). Return it, as `FrameStatus { again: bool, wake_at_ns: Option<u64> }`.

A plain bool is not enough. Today it is also true for an animation that only waits for a later start time, and a host would then draw without pause until that time. This replaces wasm `:571`, the win32 `redraw_pending` guess and the gap in `uno_next_wake`.

It also makes `continuous: true` unnecessary. On a phone that flag would empty the battery. (HIGH for the code, MEDIUM that no case is missed: keep the wasm idle tests as the check.)

### Pattern 3: the render thread can lose and regain its surface

```rust
impl RenderThread {
    pub fn attach(&self, create: CreateTarget); // the target is made on the render thread
    pub fn detach(&self);                       // returns only after the target is dropped
}
```

Users: Android (surface destroyed), iOS (background), and Windows and Linux (GPU failure, then software). Rules:

- If making the target fails, the thread must **stay alive** and report it. Today it ends (`render_thread.rs:177-183`), and the next submit leaves `in_flight` true for good (`host.rs:419-420`). That is the cause of CO-68.
- On failure the host attaches the next surface in its list and asks for a frame. Raster is always last.
- An empty frame must not end the loop (CO-72, `host.rs:399-404`).
- On close: detach, join, then destroy the window (CO-70).

## Thread model

| Platform | Core and input | Drawing | Frame start | Waking the core from another thread |
|---|---|---|---|---|
| Windows | main (winit) | render thread | redraw request, one frame in flight | winit event proxy |
| Linux | main (winit) | render thread | same; the GL swap waits, else timer pacing | winit event proxy |
| macOS | **main, required** by AppKit | render thread | same | winit event proxy |
| Android | main looper | render thread, holds the EGL context | Choreographer on main | looper wake (eventfd) or Handler |
| iOS | **main, required** by UIKit | render thread | CADisplayLink | main queue |
| Browser | the only thread | same thread | requestAnimationFrame | not needed |

- **Why the core is on main on phones:** Android's InputConnection and iOS's UITextInput ask for text and expect the answer in the same call. With the core on another thread each question would block. The Android trial ran everything on main.
- **Why a render thread:** Uno uses one on X11, Wayland, macOS, Android and iOS. `FrameSnapshot` is already `Send`. The trials drew on main and reached about 60 fps, so a phone host may start on main and move later, but attach and detach are needed either way.
- **macOS and iOS render thread:** make an autorelease pool per frame (Uno `MacOSWindowHost.cs`, `RenderLoop`). Pace it: Uno notes that asking for drawables too fast blocks for about a second.

(MEDIUM: Uno's code read, not measured here.)

## Surface lifecycle

| Event | What the host does |
|---|---|
| Android `surfaceCreated` | attach with the new window; the tree stays as it is |
| Android `surfaceDestroyed` | `detach()` and **wait**, because the window is invalid when the callback returns. Uno joins its render thread here, for at most 2 s |
| Android `surfaceChanged`, rotation | `set_metrics`; the target resizes at the next frame |
| Android context lost | abandon the Skia context **first**, then drop surfaces (`skia_gl_target.rs:153`), then attach again |
| Android activity made again in the same process | keep the driver for the life of the process and only attach the new surface. A second start hits CO-65 and CO-66 |
| iOS resigns active | nothing, or stop animations |
| iOS enters background | stop the display link, `detach()` and finish GPU work before returning. iOS does not allow GPU work in the background (MEDIUM, known rule, not looked up) |
| iOS enters foreground | attach, one frame, start the display link |
| Any desktop: zero size, hidden | no frames, keep timers |
| Any: GPU failure | next surface in the list, at last raster |

`set_visible` must reach the app. `Window.VisibilityChanged` exists, but `set_visible` is private and is called only from `Activate` and `Close` (`element/window.rs:214,249,295`). Add a host entry next to `on_host_size_changed` (`:268`).

Safe area and keyboard height have **no** home in the core. Put them in `uno-appmodel` as the visible bounds and the input pane, as Uno does, and let the driver pass them on. How pages react to them is a feature decision.

## Metal

- **`uno-gfx-skia/src/skia_metal_target.rs`** (new): device and queue pointers in, `gr_direct_context_make_metal`, one wrapped texture per frame, flush. The bindings already have the functions (`uno-skia-sys/src/bindings_dynamic.rs:1849,2095`). It takes `*mut c_void` and needs no Apple crate, so it compiles everywhere. Add `create_metal_target` beside `create_gl_target` (`skia_drawing_factory.rs:47`).
- Move `read_pixels` (`skia_gl_target.rs:177`) to a function over a surface, so both targets use it. Colour format is BGRA8, origin top left; GL is RGBA8, origin bottom left.
- **`uno-host-common/src/metal_surface.rs`** (new, `cfg(target_vendor = "apple")`): layer, queue, drawable, present. It implements `RenderTarget`. macOS and iOS both use it; only finding the layer differs (NSView or UIView).
- Draw into a texture the host owns, then copy it to the drawable. Uno does this because the layer hands out only two or three drawables (`AppleMetalGraphicsContext.cs`). It also makes captures simple.

The iOS trial needed about 101 lines in `uno-gfx-skia`. Whether its shape matches this is **LOW** until that branch can be read.

**Skia library lookup** (`uno-skia-sys/src/lib.rs:42-60`) and `tools/fetch-skia.ps1` know only Windows and Linux. I listed the 4.159.0 packages:

| Platform | File in the package | Loading |
|---|---|---|
| macOS | `runtimes/osx/native/libSkiaSharp.dylib` | next to the executable or in the bundle |
| Android | `runtimes/android-arm64/native/libSkiaSharp.so` (also x64, arm, x86) | by name, not by path |
| iOS | `runtimes/ios/native/libSkiaSharp.framework`, and one for the simulator | dynamic framework inside the app |

ADR 0001 expects a static link on iOS, but the package has a dynamic framework, so the `dynamic` feature can stay. The ADR needs a short note.

## Accessibility

**What exists** (HIGH):

- A full peer tree: `window_root_children` and `AutomationPeer::get_children`.
- Pattern tables in `element/automation/uia_pattern_provider.rs`.
- A sink for events: `automation_event_sink.rs:65,94`.

No host registers a sink, and `uno-capi` has no accessibility export.

**Gaps in the core** (HIGH, searched):

- No focus event reaches the sink (`automation_peer.rs:312` says it waits for the bridge).
- No notification or announcement event (`info_bar_automation_peer.rs:14`).
- No control raises a structure change.
- Only TextBlock gives the Text pattern; TextBox does not.

Not a gap: a peer that is off screen reports empty bounds, as in WinUI. Leave it.

**Attach point:** module `a11y` in `uno-host-common`, behind a Cargo feature. Two plain functions:

```rust
pub fn tree(root: &ContentRoot, ids: &mut NodeIds, scale: f64) -> TreeUpdate; // UI thread, after a frame
pub fn perform(root: &ContentRoot, ids: &NodeIds, request: ActionRequest);    // UI thread
```

| Direction | Data |
|---|---|
| core to platform | id, children, role, name, help text, value, range, toggle, expanded, selected, position in set, heading, landmark, live setting, enabled, focusable, focused, bounds in pixels, announcements |
| platform to core | "a screen reader is listening" (answers `listener_exists`), and actions: focus, invoke, toggle, expand, set value, step, select, scroll into view, open context menu |

- Because so few events exist, **rebuild the tree after a frame** and let the adapter compare it with the last one. Do this only while a client listens. Measure the cost on a long list; use the events later to rebuild less. This also covers focus and structure changes without new events. Announcements still need a new sink entry.
- Ids come from a counter with weak references to the peers. A memory address can be used again.
- **Threads:** peers live on the UI thread. AccessKit calls handlers from another thread on Linux, and its Android adapter wants `Send` handlers. macOS (actions) and iOS call on the main thread; on Windows actions may come from any thread. One rule for all: a handler never touches the core. It posts the request, wakes the core and returns; the first tree request returns "none yet", and the next frame sends the full tree.

**On the desktop** use `accesskit_winit`, one adapter for three hosts, with its event-loop-proxy constructor, which does what the rule above says. The window must be created hidden and shown after the adapter exists, or it panics. On Windows it subclasses the window, and `wndproc_hook.rs:106` replaces the window procedure too. That both work together is LOW: test it first.

**Recommended library:** AccessKit. It has adapters for Windows, macOS, Linux, Android and iOS, and `accesskit::TreeUpdate` can be the one neutral format. The browser has no adapter that I know of, so wasm writes ARIA from the same `TreeUpdate`. The alternative is to port Uno's bridges. Uno's Android helper alone is 4,446 lines and its iOS bridge 3,545. (MEDIUM: docs read, not tried with this tree.)

## Text input

**Today:** the core sends `set_ime_state(enabled, caret, scope)` (`uno-host/src/services.rs:93-104`, sent from `element/text_input.rs:344`). The host sends composition events back. Faults and limits, all HIGH:

| Finding | Where |
|---|---|
| CO-01: the caret is read right after the edit, before layout. An empty box has no line yet, so the fallback (0,0) is sent | `text_box.rs:1007,2131-2147`, `password_box.rs:1039` |
| A password box sends `enabled = false`. On a phone that means **no keyboard** | `text_input.rs:346-347` |
| A password box ignores committed text, so a phone keyboard's text would be lost | `password_box.rs:447-457` |
| The input scope is always "default", so no number or mail keyboard | `text_box.rs:2150` |
| No way to read text or selection, or to replace a range | `text_input.rs:53-76` |

**Fix for CO-01:** at the end of `prepare_frame`, after the last layout, send the caret of the focused client if it changed. The calls to `notify_caret_changed` then only ask for a frame. This also covers scrolling and scale changes, and it reaches C hosts, because `uno_window_frame` calls `prepare_frame` (`capi/host_contract.rs:788`).

**Addition for phones:** two groups of plain functions in `element/text_input.rs`:

- `state(root) -> Option<TextInputState>`: session number, text, selection, composing range, caret, scope, password, multi-line, read-only.
- `replace(root, range, text)`, `select(root, range)`, `set_composing(root, range)`.

```
focus or edit ─► frame (layout) ─► driver compares state(root) with the last one
      ├─ desktop, browser: set_ime_state, as today
      └─ phones: show or hide the keyboard, restart on a new session, update selection
keyboard ─► composition events (as today) or replace/select ─► core ─► frame
```

- Users: Android (`InputConnection`) and iOS (`UITextInput`). Linux and macOS use winit's `Ime` events first; these carry only preedit and commit. Full Wayland surrounding text, as Uno has, would need more than winit gives (MEDIUM).
- UIKit and `InputConnection` ask in the middle of other calls and need the answer at once. So `state(root)` must work while `HostDriver::input` or `frame` is on the stack: hosts hold no borrow of the driver across a call into the core, or they answer from the last copy.
- A password never leaves the core as text (T-05-33): report its length as mask characters. Commits to a password box must work on phones.
- `CompositionClause.attribute` carries raw IMM32 values (`uno-host/src/input_event.rs:198`). Give it neutral values before a second host fills it.

## C host contract: now or with C#

| Item | When | Why |
|---|---|---|
| `current_phase6()` compares with the **current** table size (`uno-host/src/services.rs:309`). Add a fixed Phase 6 size | **now**, S | the first appended entry would switch off clipboard and launcher for older hosts |
| `INPUT_EVENT_V1_SIZE` is the size of the **current** struct (`capi/host_contract.rs:174,372`). Make it a fixed number | **now**, S | the first added field would reject older hosts |
| `uno_next_wake` includes the next animation time | **now**, free with Pattern 2 | |
| Drawing into a host surface, surface lost, GPU context | C# milestone | the export today draws nothing (`:773`) |
| Theme, contrast, text scale, visibility, insets, back | C# milestone | the Rust hosts call these directly |
| Text state and edits; accessibility tree and actions | C# milestone | same; ABI-06 is also there |

To make the later export cheap, give the new shared functions simple arguments: numbers, strings and ids.

## Testing in CI

| Platform | Per pull request | Pictures | By hand on a device |
|---|---|---|---|
| Common code | driver, attach/detach with a fake target, text state, `a11y::tree` on Windows and Ubuntu, no window | headless, as now | |
| Windows | as today, plus "surface fails, raster shows" | today's set | Narrator |
| Linux | X11 under Xvfb, Wayland under a headless compositor, window smoke | own set | Orca, real GPU |
| macOS | **new job**: core tests (fix the 2 failures first), window smoke | own set | VoiceOver on the M2 |
| Android | cross-compile check, then emulator smoke on an Ubuntu runner | own set | Pixel: speed, TalkBack, keyboard |
| iOS | build and simulator smoke on a macOS runner | own set | iPhone: speed, VoiceOver, keyboard |

- Standard GitHub runners, macOS arm64 included, are free for public repositories (GitHub docs, HIGH). The docs do not say whether Metal works there, and I did not check emulator speed-up on Ubuntu: LOW, try both early.
- Never widen a tolerance. New platforms get their **own** reference pictures through the dispatch-and-review flow that the browser already has (`ci.yml:468-490`, CO-136).
- Uno has scripts to learn from: `build/test-scripts/android-run-skia-runtime-tests.sh` and `macos-skia-runtime-tests.sh`.

**Rules and tools that must change with the crates** (HIGH):

- `tools/xtask/src/core_purity.rs:13`: a list of crates that may use threads. Add common, winit and the new hosts. Text and accessibility logic that stays in the core remains checked.
- `tools/xtask/src/port_status.rs:649`: knows only `#![cfg(windows)]` as "not for this machine".
- `tools/xtask/src/skia_gate.rs`: hosts may not depend on `uno-skia-sys`; the Android trial did.
- Root `Cargo.toml`, `[profile.dev.package.uno-host-win32]`: the pixel copy moves to the winit crate, so the setting must move too.
- `size-budget.toml:7,30`: entries for two targets only. New targets need a measured first entry, approved by the owner.
- `crates/*` is a workspace glob. Each new host crate must compile to nothing on other systems.

## Dependencies this design assumes

All need the owner's approval, as one set. Versions from crates.io, 2026-12-29.

| Dependency | Licence, last release | For | Replaces |
|---|---|---|---|
| `accesskit` 0.25.2 | MIT or Apache-2.0, 2026-10-25 | all | own tree format |
| `accesskit_winit` 0.34.3 | Apache-2.0, 2026-12-06 | winit crate | three hand-ported desktop bridges |
| `accesskit_android` 0.10.0, `accesskit_ios` 0.3.0 | MIT or Apache-2.0, 2026-12-06 | phones | two hand-ported bridges |
| `objc2` 0.5.3 | MIT, 2026-10-05 | macOS, iOS | hand-written Objective-C calls |
| `objc2-foundation`, `-app-kit`, `-ui-kit`, `-metal`, `-quartz-core` 0.2.2 | MIT, 2024-05-21 | macOS, iOS | same |
| `jni` 0.22.5 | MIT or Apache-2.0, 2026-12-15 | Android | raw JNI calls |

- Use the **0.5 / 0.2 line of objc2**. winit 0.30.13, `accesskit_macos` and `accesskit_ios` need it. The newest line (0.6.5 / 0.3.2) would put two copies in the app.
- `accesskit_winit` pulls in `accesskit_windows` 0.35.3, `_macos` 0.27.3 and `_unix` 0.24.2. The Linux one brings `zbus` 5 and an async runtime, the Windows one `windows` 0.62 beside our `windows-sys`.
- `accesskit_android` needs a Java class, either from its own `.dex` file (feature `embedded-dex`) or built into the app.
- Linux clipboard: winit has none. The stack research should choose.
- Phones do not use winit. Keyboard, insets and accessibility need our own Activity and UIView, and a .NET app will own the loop later.

## Build order

| Step | Work | Needs | Can run beside |
|---|---|---|---|
| **A1** | Surface faults in win32: CO-68, 69, 70, 72; attach and detach; lost input at `host.rs:194` | - | A2, A3, A4 |
| **A2** | Core: `FrameStatus`, caret after layout (CO-01), scale (CO-54, 71), touch (CO-62) | - | A1, A3, A4 |
| **A3** | Skia: library lookup and start check (CO-74), `gles.patch` with the desktop GL tests | - | A1, A2, A4 |
| **A4** | The two fixed sizes in the C contract | - | all |
| **A5** | macOS CI job, two failing core tests; Android decision on thread-locals | A3 for macOS | B |
| **B** | `uno-host-common`: driver first with wasm and headless, then win32; shared helpers | A1, A2 | A5, D0 |
| **C** | `uno-host-winit` out of win32; no change in behaviour, all win32 tests green | B | D0, F |
| **D0** | `SkiaMetalTarget` | A3; a Mac | B, C |
| **D1** | Linux host: X11 and Wayland, pointer map, settings, clipboard | C | D2 |
| **D2** | macOS host: Metal surface, settings, clipboard | C, D0 | D1 |
| **F** | `a11y::tree` and `perform`, tested headless; focus and announcements in the core | B | C, D1, D2 |
| **F1** | Desktop adapter in the winit crate, tried on Windows first, then checked on Linux and macOS; browser ARIA apart. Phone adapters are part of H and I | C, F and that host | D1, D2 |
| **G** | Phone needs in the core: text state and edits, password commit, scopes, visible bounds, input pane, back, visibility | A2 | C, D1, D2 |
| **H** | Android host: a small Java or Kotlin part (Activity, View, InputConnection, insets, TalkBack) with its own build step; EGL and the rest in Rust | A3, A5, B, F, G | end of D |
| **I** | iOS host: scene, Metal surface, UITextInput, insets, VoiceOver, signing | D2, F, G | end of H |

**The owner's five steps:** 1 = A. 2 = B, C. 3 = D0 to D2, F, F1. 4 = G, H. 5 = I. F and G may start earlier.

**Why this order:**

- A before B: CO-68 is in the code that moves. Fixing it once is cheaper than in five hosts.
- B starts with wasm and headless because they have the most tests without a window. win32 follows with its three test files and the window pictures as the check.
- The pointer map is written once, in D1 or D2, whichever starts first. Agree its shape at the end of C.
- H does not need C. The owner's order (desktop first) still holds; if a desktop host is stuck, Android can start.
- iOS last: it takes Metal from macOS and text state and insets from Android.

**Android needs a decision before H.** The core has 234 `thread_local!` statics and Android allows 128 keys per process, so the stock build ends with "out of TLS keys" (spike 001). The trial had no Java at all, so it had no keyboard, insets or TalkBack. I recommend the pinned nightly with a rebuilt standard library: it worked in the trial, and the browser build already does it. The other ways are far fewer statics on stable (a large change in the core), or Android 10 as the minimum with native thread-locals (not tested).

## Anti-patterns

| Do not | Because | Instead |
|---|---|---|
| Put everything behind one `Host` trait | the loops differ too much; nothing would call it generically | a driver that each loop calls |
| Use winit on phones | no text, insets or accessibility control | own Activity and UIView |
| Move the core off the main thread | text and accessibility calls would block | only drawing moves |
| Grow `HostServices` for each phone feature | freezes C decisions before C# needs them | functions the Rust hosts call |

## Open points

- Cost of rebuilding the accessibility tree on long pages: not measured.
- winit's IME on Wayland and macOS: enough for a first version by its docs, not tried.
- Several windows: the driver holds one root. All hosts open one window today; do not design for more now.

## Sources

- Repository code at `0ccc4219`, read directly. HIGH.
- `.planning/research/v1.0-CARRYOVER.md`, ADR 0001 to 0004, `.github/workflows/ci.yml`. HIGH.
- Android spikes 001 to 004 on `origin/spike/android`. HIGH for the trial, one phone.
- Uno `2644c82a6f`: `Uno.UI.Runtime.{X11,Wayland,MacOS,Android,AppleUIKit}` (threads, surfaces, text, accessibility; read in parts). HIGH for what is quoted.
- crates.io API and NuGet packages 4.159.0, 2026-12-29. HIGH.
- docs.rs: [accesskit](https://docs.rs/accesskit/0.25.2/accesskit/), [accesskit_unix](https://docs.rs/accesskit_unix/0.24.2/accesskit_unix/struct.Adapter.html), [accesskit_macos](https://docs.rs/accesskit_macos/0.27.3/accesskit_macos/struct.SubclassingAdapter.html), [accesskit_ios](https://docs.rs/accesskit_ios/0.3.0/accesskit_ios/struct.Adapter.html), [accesskit_android](https://docs.rs/accesskit_android/0.10.0/accesskit_android/struct.InjectingAdapter.html), [accesskit_winit](https://docs.rs/accesskit_winit/0.34.3/accesskit_winit/struct.Adapter.html), [accesskit_windows](https://docs.rs/accesskit_windows/0.35.3/accesskit_windows/struct.SubclassingAdapter.html), [winit Ime](https://docs.rs/winit/0.30.13/winit/event/enum.Ime.html). MEDIUM.
- [GitHub-hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners). HIGH.
