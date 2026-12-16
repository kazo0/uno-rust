---
phase: 03-layout-composition-text-and-first-pixels
plan: 11
subsystem: win32-host
tags: [uno-host-win32, winit, render-thread, softbuffer, glutin, dwmflush, frame-snapshot, app-03, d-04, d-05, d-06, t-03-24, t-03-25, t-03-26]

requires:
  - phase: 03
    provides: 03-05 uno-gfx drawing seam, uno-gfx-skia software target, 03-07 FrameSnapshot/replay and Compositor::commit
  - phase: 01
    provides: SPIKE-04 winit pump host with the SetTimer modal-loop deviation

provides:
  - uno-host-win32 Win32Host (run, HostConfig, FrameInfo, FrameCallback) on winit 0.30 with pump integration and the SPIKE-04 SetTimer workaround
  - RenderThread with Mutex/Condvar slot, RenderJob/RenderEvent::{Presented, Failed}, one-frame-in-flight holding, per-frame catch_unwind and fn-pointer notifier
  - SoftwareSurface (softbuffer UI-thread present) + RasterTarget (render-thread Skia raster replay, DwmFlush pacing)
  - GlSurface (glutin-winit DisplayBuilder config on the UI thread, WGL context made current on the render thread, swap interval 1) and RenderPacer (DWM_FLUSH_FAILURE_THRESHOLD = 3)
  - uno-gfx graphics_context.rs (GetProcAddressFn, GraphicsContext/GlDeviceContext/GlRenderTarget) and uno-gfx-skia SkiaGlTarget
  - example scene with --frames, --capture, --gl and README (threading, pacing, A4, Vulkan deferred)
  - tests snapshot_is_send, render_thread_replays_off_thread, resize_applies_on_render_thread, replay_panic_is_reported, one_frame_in_flight

affects: [03-12 element visuals and frame pipeline, 03-23 headless-vs-Win32 comparison, later WASM host]

actuals:
  tokens: 19961
  tasks: 3
  commits: 3
  plan_head_before: 1e1a755326e9d31e215fcea5ae8788807da419f7
  plan_head_after: b50bd9da7c6b5b656c5983d104f087dd5f55cd9b

tech-stack:
  added: []
  patterns:
    - "Render thread owns the surface and Skia context for its lifetime; only Send FrameSnapshot crosses via Mutex<Slot> + Condvar"
    - "One frame in flight: Presented returns through the EventLoopProxy; submits during flight are held newest-wins; redraw requests during flight are coalesced"
    - "Per-frame catch_unwind on the render thread reports RenderEvent::Failed and keeps the thread alive"
    - "softbuffer Surface/Buffer are !Send: the UI thread presents 0RGB u32 pixels handed over by the render thread (A4 outcome)"
    - "RenderTarget trait (resize, replay, present, after_present, encode_png, take_pixels) implemented by RasterTarget, GlSurface and test targets"
    - "GL version gate: OpenGL < 2.0 is declined and the host falls back to software (Uno Win32OpenGLGraphicsContext)"
    - "DwmFlush pacing with failure threshold 3, degrading to a 16.67 ms timer; swap interval 1 for GL with DwmFlush fallback when unsupported"

key-files:
  created:
    - crates/uno-host-win32/src/render_thread.rs
    - crates/uno-host-win32/src/render_pacer.rs
    - crates/uno-host-win32/src/surfaces.rs
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/tests/render_thread.rs
    - crates/uno-host-win32/examples/scene.rs
    - crates/uno-host-win32/README.md
    - crates/uno-gfx/src/graphics_context.rs
    - crates/uno-gfx-skia/src/skia_gl_target.rs
  modified:
    - crates/uno-host-win32/src/lib.rs
    - crates/uno-gfx/src/lib.rs
    - crates/uno-gfx-skia/src/lib.rs
    - crates/uno-gfx-skia/src/skia_drawing_factory.rs
    - crates/uno-gfx-skia/src/skia_handles.rs

key-decisions:
  - "Frame callback receives FrameInfo { now_ns, size_px, scale } instead of only now_ns, so the embedder commits at the window's current physical size and DPI scale"
  - "The render thread hands RGBA pixels to the UI thread for softbuffer presentation because softbuffer::Surface and Buffer are !Send; replay and all Skia work stay on the render thread"
  - "GL below 2.0 (Microsoft GDI Generic 1.1) is declined and the host falls back to software; swap interval failure degrades to DwmFlush pacing instead of failing the context"
  - "RenderTarget::after_present hosts pacing after pixel hand-off so DwmFlush does not delay the softbuffer copy"
  - "A held submit replaces any older waiting job (newest wins); redraw requests during an in-flight frame are remembered and re-requested on Presented"

patterns-established:
  - "Render thread hand-off: Mutex<Slot> + Condvar, pending newest-wins, Presented/Failed via fn-pointer notifier + leaked EventLoopProxy ctx"
  - "Surface abstraction: RenderTarget trait; GPU objects created and dropped on the render thread (SkiaGlTarget !Send)"
  - "Host pacing: RenderPacer (DwmFlush, threshold 3, timer fallback) for software; SwapInterval::Wait(1) for GL with pacer fallback"

requirements-completed: [APP-03]

coverage:
  - id: D1
    description: "Win32 host runs a winit window whose event loop drives the Dispatcher from next_wake with the SetTimer modal-loop workaround; UI commits a Send FrameSnapshot and the host-owned render thread replays it; one frame in flight"
    requirement: APP-03
    verification:
      - kind: integration
        ref: "crates/uno-host-win32/tests/render_thread.rs#snapshot_is_send, #render_thread_replays_off_thread, #one_frame_in_flight"
        status: pass
      - kind: other
        ref: "cargo run -p uno-host-win32 --example scene -- --frames 5 --capture target/win32-scene.png (exit 0, PNG written, present log ~30.5 ms matching the 32 Hz remote display)"
        status: pass
      - kind: other
        ref: "cargo xtask core-purity && cargo xtask skia-gate (exit 0)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Software context paced by DwmFlush after present (threshold 3 timer fallback) and GL context on the render thread with swap interval 1; resize applied on the render thread; replay panic reported"
    requirement: APP-03
    verification:
      - kind: integration
        ref: "crates/uno-host-win32/tests/render_thread.rs#resize_applies_on_render_thread, #replay_panic_is_reported; render_pacer unit test degrades_after_three_consecutive_failures_and_resets_on_success"
        status: pass
      - kind: other
        ref: "cargo build -p uno-host-win32 --examples && cargo test -p uno-host-win32 && cargo run -p uno-host-win32 --example scene -- --gl --frames 5 --capture target/win32-scene-gl.png (exit 0; on this machine GL 1.1 GDI Generic was declined and fell back to software)"
        status: pass
      - kind: manual_procedural
        ref: "human-check: run --gl and software on a machine with a GPU OpenGL 2.0+ driver, drag-resize the window, confirm frames present during the modal move/size loop, intervals near refresh, no tearing or crash"
        status: unknown
    human_judgment: true
    rationale: "This machine's session exposes only the Microsoft GDI Generic OpenGL 1.1 software rasterizer, so the real GL path cannot run here; drag/resize and live GL pacing need a GPU driver and a human watching the window."
  - id: D3
    description: "Vulkan recorded as the open APP-03 remainder; README documents threading model, pacing, A4 outcome and minimized-window behaviour"
    requirement: APP-03
    verification:
      - kind: other
        ref: "grep -n 'Vulkan' crates/uno-host-win32/README.md; grep -n 'D-05' crates/uno-host-win32/README.md"
        status: pass
    human_judgment: false

duration: 8 min
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [11]: Live Win32 Host, Render Thread and Frame Pacing Summary

**winit 0.30 Win32 host that commits a Send FrameSnapshot on the UI thread, replays it on a host-owned render thread over softbuffer or GL, and paces frames from the display with DwmFlush or swap interval 1**

## Performance

- **Duration:** 8 min
- **Started:** 2026-12-16T16:39:00-05:00
- **Completed:** 2026-12-16T16:47:00-05:00
- **Tasks:** 3 (3 task commits)
- **Files modified:** 14 files (2099 insertions, 17 deletions)

## Accomplishments

- `uno-host-win32` is a reusable winit 0.30 host: `run(app, frame, HostConfig)` drives `uno-host`'s `Dispatcher` from `next_wake` (`ControlFlow::WaitUntil`) and keeps pumping inside the Windows modal move/size loop with SPIKE-04's `SetTimer(NULL, ...)` deviation (D-04).
- `RenderThread` owns the surface and Skia context for its lifetime; only a `Send` `FrameSnapshot` crosses through `Mutex<Slot>` + `Condvar`. Each frame is wrapped in `catch_unwind` and reported through a `fn`-pointer notifier (`RenderEvent::Presented` / `Failed`) backed by the winit `EventLoopProxy`. One frame is in flight: the UI thread does not commit before `Presented`; a submit during flight is held newest-wins and redraw requests are coalesced.
- Software context: `RasterTarget` replays into a Skia raster target on the render thread, paced by `DwmFlush` through `RenderPacer` (`DWM_FLUSH_FAILURE_THRESHOLD = 3`, timer fallback). `SoftwareSurface` copies the RGBA8 pixels into softbuffer as 0RGB `u32` and presents on the UI thread.
- GL context: `uno-gfx` gained the backend-neutral `GetProcAddressFn` / `GlDeviceContext` / `GlRenderTarget` seam; `uno-gfx-skia` gained `SkiaGlTarget` (Ganesh GL direct context from the proc-address callback, per-frame default-framebuffer surface, flush/submit, PNG readback). `GlSurface` uses glutin-winit `DisplayBuilder` on the UI thread, makes the WGL context current on the render thread and sets swap interval 1.
- Example `scene` draws a moving `SpriteVisual`, supports `--frames N`, `--capture PATH` and `--gl`, and logs per-frame present timestamps. Measured intervals were ~30.5 ms, matching this session's 32 Hz remote display refresh.
- README records the threading model, pacing choices, A4 outcome, minimized-window behaviour and the deferred Vulkan context.

## Task Commits

Each task was committed atomically:

1. **Task 1 (tracer): winit window, UI-thread commit, render-thread software replay, captured frame** - `6547b64` (feat)
2. **Task 2: GL context on the render thread and display pacing** - `08b4b0d` (feat)
3. **Task 3: resize, failure reporting and the APP-03 record** - `b50bd9d` (test)

## Files Created/Modified

- `crates/uno-host-win32/src/render_thread.rs` - `RenderThread`, `RenderJob`, `RenderEvent`, `SubmitOutcome`, `RenderTarget`, `FramePixels`, per-frame catch_unwind
- `crates/uno-host-win32/src/render_pacer.rs` - `RenderPacer`, `DWM_FLUSH_FAILURE_THRESHOLD = 3`, timer fallback
- `crates/uno-host-win32/src/surfaces.rs` - `SoftwareSurface`, `RasterTarget`, `GlWindowParts`, `create_gl_window`, `GlSurface`, GL version gate
- `crates/uno-host-win32/src/host.rs` - `run`, `HostConfig`, `FrameInfo`, `FrameCallback`, winit `ApplicationHandler`, pump + SetTimer workaround, one-frame-in-flight commit
- `crates/uno-host-win32/src/lib.rs` - crate exports
- `crates/uno-host-win32/tests/render_thread.rs` - 5 render-thread contract tests
- `crates/uno-host-win32/examples/scene.rs` - composition scene window with `--frames`, `--capture`, `--gl`
- `crates/uno-host-win32/README.md` - threading model, pacing, A4 outcome, Vulkan deferral
- `crates/uno-gfx/src/graphics_context.rs` - `GetProcAddressFn`, `GraphicsContext`, `GlDeviceContext`, `GlRenderTarget`
- `crates/uno-gfx/src/lib.rs` - graphics context exports
- `crates/uno-gfx-skia/src/skia_gl_target.rs` - `SkiaGlTarget` (Ganesh GL context + framebuffer surface + readback)
- `crates/uno-gfx-skia/src/skia_handles.rs` - `SkSurface::from_raw`, `SkPixmap::from_pixels`, `encode_png_rgba`
- `crates/uno-gfx-skia/src/skia_drawing_factory.rs` - `create_gl_target`
- `crates/uno-gfx-skia/src/lib.rs` - `SkiaGlTarget` export, `SkiaDrawingFactory::load_default`

## Decisions Made

- The frame callback takes `FrameInfo { now_ns, size_px, scale }` rather than only `now_ns`: the embedder needs the window's current physical size and DPI scale to commit at the right `size_px` (and the host skips commits at zero size when minimized).
- softbuffer's `Surface`/`Buffer` are `!Send`, so the UI thread presents and the render thread hands over RGBA pixels (`RenderThread::take_pixels`); replay and all Skia work remain on the render thread (A4 outcome, documented in the README).
- GL below OpenGL 2.0 is declined and the host falls back to the software context, as Uno's `Win32OpenGLGraphicsContext` does; a driver without `WGL_EXT_swap_control` degrades to `DwmFlush` pacing instead of failing.
- `RenderTarget::after_present` runs pacing after the pixel hand-off so the softbuffer copy is not delayed by `DwmFlush`.
- A submit during flight replaces any older waiting job (newest wins); a redraw requested during flight is remembered and re-requested on `Presented`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Added `SkiaDrawingFactory::load_default()` in uno-gfx-skia**
- **Found during:** Task 1 (host needs to locate libSkiaSharp)
- **Issue:** `uno-skia-sys` is the only crate that locates libSkiaSharp, and `skia-gate` forbids a host normal dependency on it.
- **Fix:** Added an inherent `load_default()` on `SkiaDrawingFactory` that calls `uno_skia_sys::locate_library()` and loads the factory.
- **Files modified:** `crates/uno-gfx-skia/src/lib.rs`
- **Verification:** `cargo xtask skia-gate` exits 0; tests load the library through it.
- **Committed in:** `6547b64` (Task 1)

**2. [Rule 3 - Blocking] Frame callback takes `FrameInfo` instead of only `now_ns`**
- **Found during:** Task 1 (host frame callback)
- **Issue:** The embedder commits with `size_px` and `scale`, which the host owns; without them the snapshot size would not follow window resize or DPI.
- **Fix:** `FrameCallback<A> = fn(&mut A, FrameInfo) -> Option<FrameSnapshot>` with `FrameInfo { now_ns, size_px, scale }`.
- **Files modified:** `crates/uno-host-win32/src/host.rs`, `crates/uno-host-win32/examples/scene.rs`
- **Verification:** scene example commits at the window size; resize test passes.
- **Committed in:** `6547b64` (Task 1)

**3. [Rule 2 - Missing critical functionality] Held submits and coalesced redraw requests**
- **Found during:** Task 1/2 (one-frame-in-flight behaviour)
- **Issue:** A redraw requested while a frame was in flight was lost until the next 16 ms timer tick; a second submit had no defined holding behaviour.
- **Fix:** `RenderThread::submit` holds the newest job while in flight (`SubmitOutcome::Held`) and renders it after `Presented`; the host remembers a redraw requested during flight and re-requests it on `Presented`.
- **Files modified:** `crates/uno-host-win32/src/render_thread.rs`, `crates/uno-host-win32/src/host.rs`
- **Verification:** `one_frame_in_flight` test passes.
- **Committed in:** `6547b64` (Task 1), tests in `b50bd9d` (Task 3)

**4. [Rule 2 - Missing critical functionality] GL version gate, swap-interval fallback and software fallback**
- **Found during:** Task 2 (running `--gl` on this machine)
- **Issue:** This session exposes only the Microsoft GDI Generic OpenGL 1.1 software rasterizer: `WGL_EXT_swap_control` is absent and `gr_glinterface_assemble_gl_interface` returns null. Uno declines OpenGL < 2.0 and falls through to software.
- **Fix:** `create_gl_window` checks `GL_VERSION` (major >= 2) and returns an error below that; the host logs and falls back to the software context. A failed `set_swap_interval` logs and falls back to `DwmFlush` pacing.
- **Files modified:** `crates/uno-host-win32/src/surfaces.rs`, `crates/uno-host-win32/src/host.rs`
- **Verification:** `--gl --frames 5 --capture target/win32-scene-gl.png` exits 0 on this machine via the software fallback; the GL path compiles and the context/interface creation code is exercised up to the version check.
- **Committed in:** `08b4b0d` (Task 2)

**5. [Rule 1 - Bug] Clippy `chunks_exact_to_as_chunks` in the softbuffer pixel copy**
- **Found during:** Task 3 (workspace clippy `-D warnings`)
- **Issue:** Clippy denied `chunks_exact(4)` with a constant chunk size.
- **Fix:** Use `as_chunks::<4>().0`.
- **Files modified:** `crates/uno-host-win32/src/surfaces.rs`
- **Verification:** `cargo clippy --workspace --all-targets -- -D warnings` exits 0.
- **Committed in:** `b50bd9d` (Task 3)

---

**Total deviations:** 5 auto-fixed (2 blocking, 2 missing-critical, 1 bug)
**Impact on plan:** No scope creep; all changes serve APP-03 or the plan's verification commands.

## Issues Encountered

- **GL could not be exercised end-to-end on this machine.** The session's display adapter reports OpenGL 1.1 (GDI Generic), so `--gl` declines GL and uses the software fallback (the PNG is still written). The GL code path is complete and follows Uno's WGL flow, but live GL capture and the human drag/resize check require a machine with an OpenGL 2.0+ driver. The 32 Hz remote display also explains the ~30.5 ms present interval (matching its refresh rate).
- `libSkiaSharp` is not in a fresh worktree's gitignored `.cache/nuget`; `pwsh -NoProfile -File tools/fetch-skia.ps1` downloaded it before running tests.

## Known Stubs

None.

## Threat Flags

None - all three threat-register items are mitigated: T-03-24 (per-frame `catch_unwind`, `try_borrow_mut` in winit callbacks, `replay_panic_is_reported`), T-03-25 (GPU state is `!Send` and created on the render thread; only `FrameSnapshot` crosses, `snapshot_is_send`), T-03-26 (size travels in the snapshot, only the render thread resizes, `resize_applies_on_render_thread`).

## TDD Gate Compliance

Not applicable: plan `type: execute` with no `tdd="true"` tasks; the tracer task was authored test-first (`snapshot_is_send`, `render_thread_replays_off_thread`) before the host and render thread implementation.

## User Setup Required

None beyond `pwsh -NoProfile -File tools/fetch-skia.ps1` (already required by earlier Phase 3 plans and CI).

## Next Phase Readiness

- `cargo test -p uno-host-win32` (5 render-thread tests + 1 pacer unit test), `cargo run -p uno-host-win32 --example scene -- --frames 5 --capture target/win32-scene.png`, `cargo run ... -- --gl --frames 5 --capture target/win32-scene-gl.png`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask skia-gate`, `cargo xtask core-purity` and `cargo xtask stub-gate` all exit 0 on Windows; the crate builds empty on non-Windows.
- Plan 03-12 can build the element visual pipeline on `Compositor::commit` + `FrameSnapshot` and hand snapshots to `uno-host-win32`'s `run` callback; the render thread, pacing and resize contract are in place.
- Open APP-03 remainder: Vulkan surface context (deferred by D-05), recorded in `crates/uno-host-win32/README.md`.

## Self-Check: PASSED

- All created/modified files exist on disk.
- Commits `6547b64`, `08b4b0d`, `b50bd9d` are ancestors of HEAD (`git rev-list --count 1e1a755..HEAD == 3`).
- Verification commands exit 0; `render_thread` lists and passes 5 tests; `target/win32-scene.png` and `target/win32-scene-gl.png` written.
