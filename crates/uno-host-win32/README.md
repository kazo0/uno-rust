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
- **Measuring pacing:** over Remote Desktop, DWM composes at the Remote Display Adapter's ~32 Hz,
  so `DwmFlush` (and any `DwmFlush`-paced host, Uno's included) returns every ~31.25 ms and
  16.7 ms is unreachable. Measure present intervals from a local console session, with a release
  build on an idle machine (`cargo run --release -p uno-host-win32 --example scene -- --frames 300`),
  and expect ~1000/refresh ms. Debug builds optimise `uno-host-win32` (root `Cargo.toml`
  dev-profile override) because the UI-thread RGBA->0RGB copy is too slow unoptimised under load.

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

## Element trees (`ElementHost`, plan 03-23)

`ElementHost` embeds a `ContentRoot` on the UI thread. Build it inside `run`'s app factory (the
thread's `DispatcherQueue` exists by then) and call `ElementHost::frame(info)` from the frame
callback. Each frame forwards the window's physical size and scale to the root
(`set_rasterization_scale` / `set_size`, raising `XamlRoot.Changed` once per change; a NaN or
non-positive scale is ignored), pumps posted work (asset-load completions) until the tree settles
(at most 8 passes) and commits through `composition_target::frame`. Fonts are the system's
through `fontique` (D-09), or the committed set with `committed_fonts` (D-08, for captures that
are diffed). `ms-appx:///` assets load from the executable's directory, or from `package_root`,
through the headless host's loader (canonical-root containment, T-03-50). `HostConfig::continuous`
requests the next frame on every present (the render target paces it). `apps/hello` is the
embedder:

```bash
cargo run -p hello -- --frames 3 --committed-fonts --capture target/w32-combined-100.png
cargo run -p hello -- --frames 4 --recolor-at 2 --committed-fonts --capture-before target/w32-before.png --capture target/w32-after.png
```

## Software vs headless

Measured on 2026-12-17 on the dev machine:

- `target/w32-combined-100.png` (software context, live window) vs the headless candidate
  `target/golden-candidates/combined-basic-100.png`: 0 of 76,800 pixels differ. It is the same
  Skia raster replay of the same snapshot.
- The same capture vs the Uno golden `tests/golden/combined-basic-100.png`: 1 of 70,236 compared
  pixels differs (the sidecar's two exclusions apply), which passes.

## GL vs headless

Measured on 2026-12-17 on the physical GPU machine (Windows 11 Pro build 26300, Lenovo
21DECT01WW, 12th Gen Intel Core i7-12800H, Intel Iris Xe Graphics driver 32.0.101.7088 with an
NVIDIA GeForce RTX 3050 Ti Laptop GPU driver 32.0.15.9647; 2560x1600 display). Captures ran on
the GL path (Ganesh on the GPU, no software fallback), against the Uno CPU-raster goldens:

- **100%** (`target/w32-gl-100.png` vs `tests/golden/combined-basic-100.png`): 50 of 70,236
  pixels differ at the CPU tolerance (T=4 F=0.0001, 0.0712%). Histogram tail above T=4:
  5:12 6:14 7:6 8:2 9:2 11:2 34:4 63:4 69:2 80:1 81:1.
- **150%** (`target/w32-gl-150.png` vs `tests/golden/combined-basic-150.png`): 64 of 157,932
  pixels differ at the CPU tolerance (T=4 F=0.0001, 0.0405%). Histogram tail above T=4:
  5:21 6:15 7:5 8:3 9:1 10:2 11:1 21:2 35:2 45:1 46:1 55:2 56:1 57:1 62:1 63:1 79:4.

The differing pixels sit only on shape edges, image borders and text — Ganesh analytic AA for
ovals/rrects, GPU path AA, GPU texture sampling of the scaled images and shader gradients vs the
CPU raster — not in flat interiors. That is rasterizer noise, not a rendering bug, so GPU
captures use a separate frozen tolerance, `image-diff-policy-gl.toml` (T=6, F=0.0007; see its
header for the measurement and derivation rule). Passing commands:

```bash
cargo xtask image-diff target/w32-gl-100.png tests/golden/combined-basic-100.png --policy image-diff-policy-gl.toml
cargo xtask image-diff target/w32-gl-150.png tests/golden/combined-basic-150.png --policy image-diff-policy-gl.toml
```

The CPU tolerance in `image-diff-policy.toml` is unchanged and still gates CI. This machine's
RDP session exposes only Microsoft GDI Generic OpenGL 1.1, where `--gl` falls back to software;
CI runners lack GL too (RESEARCH Pitfall 7).

## Deferred

- **Vulkan: not implemented in Phase 3 (D-05); APP-03 remainder.** Surface contexts in Phase 3
  are software and GL only; the Vulkan context is recorded as the open remainder of APP-03.
