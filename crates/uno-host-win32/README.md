# uno-host-win32

Live Win32 host on winit 0.30 for APP-03 (D-04..D-06): pump integration, a host-owned render
thread replaying committed `FrameSnapshot`s, software (softbuffer) and GL (glutin) surfaces, and
display-driven frame pacing. The core creates no thread and reads no clock; only this host does
(D-18).

## Threading model

- **UI thread.** Owns the winit event loop, the `Dispatcher` pump, the window and the embedder
  state. `next_wake` maps to `ControlFlow::Poll` / `WaitUntil` / `Wait`. The SPIKE-04 deviation
  (D-04) arms a Win32 thread timer (`SetTimer(NULL, ...)`) from `next_wake` after every pump, so
  the core keeps pumping during the Windows modal move/size loop (winit #3272). On
  `RedrawRequested` the host calls the embedder's frame callback, commits a `FrameSnapshot` and
  submits it to the render thread.
- **Render thread.** Owns the surface and the Skia context for its lifetime and replays the
  snapshot there (`frame_snapshot::replay`). It is created with `RenderThread::spawn`; the target
  is constructed on the render thread so GPU state never crosses threads (PITFALLS 11, T-03-25).
- **Hand-off.** `RenderThread` holds `Mutex<Slot>` + `Condvar`. Only `FrameSnapshot` (plain data
  plus `Arc<dyn RenderRecord>`) crosses threads; `snapshot_is_send` pins that at compile time.
- **One frame in flight.** The UI thread does not commit the next snapshot before
  `RenderEvent::Presented` arrives through the `EventLoopProxy`. A submit that arrives while a
  frame is in flight is held (newest wins) and rendered after `Presented`, matching Uno's
  re-enqueue flag; a redraw requested meanwhile is remembered and re-requested on `Presented`.
- **Failure reporting.** Each frame runs inside `catch_unwind` on the render thread. A replay
  panic or error is reported as `RenderEvent::Failed { message }` and the thread stays alive for
  the next job (T-03-24). Nothing unwinds across FFI.
- **Resize.** The size travels in the snapshot (`size_px`); only the render thread resizes its
  target before replay (T-03-26). The UI thread never resizes the GL surface.

## Pacing choices

- **Software (softbuffer + Skia raster):** `DwmFlush` after each presented frame, ported from
  Uno's `Win32RenderPacer` (`DWM_FLUSH_FAILURE_THRESHOLD = 3`). After three consecutive
  `DwmFlush` failures the pacer degrades permanently to a 16.67 ms timer wait; a success resets
  the consecutive count.
- **GL (glutin WGL):** swap interval 1 (`SwapInterval::Wait(1)`), so `swap_buffers` blocks at the
  display refresh. Drivers without `WGL_EXT_swap_control` cannot set it; the host logs the
  failure and falls back to the same `DwmFlush` pacer instead of failing the context.
- **GL version gate:** OpenGL below 2.0 (the Microsoft GDI Generic 1.1 software rasterizer) is
  declined, as Uno does, and the host falls back to the software context. The GL context is only
  used when the driver reports OpenGL 2.0 or newer.

## RESEARCH assumption A4 outcome

- **glutin:** the WGL context is created on the UI thread (where the window lives, using
  `glutin-winit`'s `DisplayBuilder` to pick the config), checked for OpenGL >= 2.0, detached, and
  made current on the render thread. glutin's WGL `NotCurrentContext` and `Surface` are `Send`,
  so only they move; the `Display` stays alive inside `GlSurface` for the proc-address loader.
- **softbuffer:** `softbuffer::Surface` and `Buffer` are `!Send` (the public types carry a
  `PhantomData<Cell<()>>`), so they stay on the UI thread. The render thread owns only the Skia
  raster target, reads the RGBA8 pixels and hands them to the UI thread, which copies them into
  the softbuffer buffer as 0RGB `u32` and presents. The render thread still does all replay and
  Skia work; only the window-buffer copy and present stay on the UI thread.

## Window states

- **Minimized:** while the window client size has a zero dimension the host skips commits (no
  snapshot is submitted) and resumes on restore. No upstream test pins this behaviour.

## Example

```bash
cargo run -p uno-host-win32 --example scene -- --frames 5 --capture target/win32-scene.png
cargo run -p uno-host-win32 --example scene -- --gl --frames 5 --capture target/win32-scene-gl.png
```

`--frames N` exits after N presented frames, `--capture PATH` makes the render thread write the
last replayed frame as PNG, and `--gl` selects the GL context (falling back to software when the
driver cannot provide OpenGL 2.0). Per-frame present timestamps are logged to stdout.

## Deferred

- **Vulkan: not implemented in Phase 3 (D-05); APP-03 remainder.** Surface contexts in Phase 3
  are software and GL only; the Vulkan context is recorded as the open remainder of APP-03.
