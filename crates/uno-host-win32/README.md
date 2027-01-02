# uno-host-win32

Live Win32 host on winit 0.30 for APP-03 (D-04..D-06): pump integration, a host-owned render
thread replaying committed `FrameSnapshot`s, software (softbuffer) and GL (glutin) surfaces, and
display-driven frame pacing. The core creates no thread and reads no clock; only this host does
(D-18).

## Threading model

- **UI thread.** Owns the winit event loop, the `Dispatcher` pump, the window and the embedder
  state. The shared `HostDriver` (`uno-element`) decides when a frame is due and when to wake; the
  host asks it after each event, input and frame. Its wake time maps to `ControlFlow::Poll` /
  `WaitUntil` / `Wait`. The SPIKE-04 deviation (D-04) also arms a Win32 thread timer
  (`SetTimer(NULL, ...)`) for that time, so the core keeps pumping during the Windows modal
  move/size loop (winit #3272). Nothing due: no timer, and the thread sleeps until Windows has a
  message for it. On
  `RedrawRequested` the host calls the embedder's frame callback, commits a `FrameSnapshot` and
  submits it to the render thread.
- **Render thread.** Owns the target (surface and Skia context) and replays the snapshot there
  (`frame_snapshot::replay`). `RenderThread::spawn` starts it without a target, and it lives until
  the host drops it, longer than any target. `attach` hands over a function that makes the next
  target on the render thread, so GPU state never crosses threads (PITFALLS 11, T-03-25).
  `detach` returns once the target is dropped there; the host calls it when no job is in flight,
  before it gives the window to the next surface.
- **Hand-off.** `RenderThread` holds `Mutex<Slot>` + `Condvar`. Only `FrameSnapshot` (plain data
  plus `Arc<dyn RenderRecord>`) crosses threads; `snapshot_is_send` pins that at compile time.
- **One frame in flight.** The UI thread does not commit the next snapshot before
  `RenderEvent::Presented` arrives through the `EventLoopProxy`. A submit that arrives while a
  frame is in flight is held (newest wins) and rendered after `Presented`, matching Uno's
  re-enqueue flag; a frame asked for meanwhile stays owed in the driver until `Presented`.
- **Failure reporting.** Each job that the thread takes gives one event: `Presented`,
  `PresentedWithoutCapture { message }` or `Failed { message }`. The creation, the frame and the
  drop of a target run inside `catch_unwind`, so an error or a panic there does not end the
  thread (T-03-24, CO-68). A creation that failed sends no event of its own: its message is the `Failed` event of the jobs until the next
  `attach`. Nothing unwinds across FFI. (The `dist` profile aborts on a panic, so faults that can
  happen are errors, not panics.)
- **The walk over the surfaces.** One rule (`next_step`) serves the start and each fault. The host
  detaches the old target, makes the next surface for the same window and attaches it:

  | Surface now | Fault | Next |
  |---|---|---|
  | GL that has not presented | cannot be made, or a job fails | software |
  | GL that has presented | a job fails | GL once more, with the same configuration |
  | GL that was made again | cannot be made, or a job fails before 60 presented frames | software |
  | GL that was made again | a job fails after 60 presented frames | GL once more |
  | software | a job fails, or the copy to the window fails | software again after a pause; a run with `max_frames` ends with the error |

  A step to software prints `GL context unavailable (...); falling back to the software context`, so
  such a run is never taken for a GPU run. A GL surface that is made again prints
  `GL surface lost (...); making it again`. What Uno does:
  `tracking/deviations/12-06-lost-surface.md`.
- **A reset of the graphics driver** gives no error by itself, so the render thread asks the target
  before and after each frame (`RenderTarget::reset_status`). A display change asks for one frame,
  so that a page at rest asks too: `tracking/deviations/15-03-asks-for-a-reset.md`. Skia reads
  `glGetError` until there is no error, so it gets one that hides `GL_CONTEXT_LOST`, which a driver
  may answer for good (`get_error` in `surfaces.rs`).
- **A new surface is never blank because nothing changed.** The host shares the last snapshot with
  the job (`Arc`, no copy). When the frame callback gives `None` and the surface has presented
  nothing yet, the host draws that snapshot again, with the size and scale that the window has now.
  Its layout is the old one: where the window has grown it shows the background until the app draws.
- **Pause before a retry.** 16 ms, doubled after each fault in a row up to 1 s; a presented frame
  ends it. It holds for software that fails, and for a frame callback that gives no picture in a
  `continuous` run, before the first picture was shown, or when a frame was asked for in that same
  callback. `Core::pump` asks for the redraw when the time has come, so it also comes while Windows
  runs its own loop during a resize. No thread sleeps, and no other request shortens the pause.
- **The number of a frame** (`FrameInfo::frame`) counts presented frames, and `capture_at` uses the
  same number. After an empty frame or a lost one the next call has the same number again.
- **A capture file that cannot be written** is not a fault of the surface: the frame is presented,
  the surface stays, and the host prints `capture failed: ...` once.
- **Errors that end a run with `max_frames`.** Software that fails ends it at once, and so does a
  capture that fails. 20 empty frames in a row end it after 14 s, the sum of the pauses. `run`
  returns the error. A run that is not `continuous` rests after an empty frame instead, because
  there it means that nothing changed.
- **`HostConfig::gl_target`.** The injection point for tests and for the check on a real GPU: a
  plain `fn` that gets the attempt number (from 1) and the real result of the GL creation on the
  render thread, and returns what takes its place. It has an effect only with `gl`, and only the
  program itself can set it. `apps/catalog/tests/surface_loss_win32.rs` uses it and reads the
  pixels of the real window, because a capture is right even when the window stays blank.
- **`HostConfig::activate`.** `false` opens the window without the focus, for tests and other
  automatic runs.
- **Closing, and the next run.** `end_run` takes everything of a run along, also when the app or its
  surface could not be made: the render thread (it waits until the target is dropped), the app
  (`HostDriver::end`), the thread timer, the window hook and the capture, the window, the flags, the
  services. winit destroys a window with a message that only its next loop reads, so the host calls
  `DestroyWindow` itself. Then a run function can be called again, on the same thread: winit makes one
  event loop in a process, and the host keeps it. winit also keeps the last events of the old window
  and of the old render thread; the next run drops them, by the `WindowId` and because it waits for no
  job. The clock goes on over all runs. Scenarios `ten_empty_runs` and `ten_starts`.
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

- **glutin:** the WGL context is created on the UI thread (where the window lives),
  checked for OpenGL >= 2.0, detached, and made current on the render thread. winit makes the
  window, and `create_gl_parts` makes the GL parts for it (`pick_config`: the fewest samples), so
  GL can be made again, and software draws in the same window when no configuration fits. glutin's WGL `NotCurrentContext` and `Surface` are `Send`,
  so only they move; the `Display` stays alive inside `GlSurface` for the proc-address loader.
- **softbuffer:** `softbuffer::Surface` and `Buffer` are `!Send` (the public types carry a
  `PhantomData<Cell<()>>`), so they stay on the UI thread. The render thread owns only the Skia
  raster target, reads the RGBA8 pixels and hands them to the UI thread, which copies them into
  the softbuffer buffer as 0RGB `u32` and presents. The render thread still does all replay and
  Skia work; only the window-buffer copy and present stay on the UI thread.

## Window states

- **At rest:** nothing changes, so nothing is drawn and no timer runs. The scenario `idle` of
  `apps/catalog/tests/surface_loss_win32.rs` counts both for 5 s.
- **Minimized:** while the window client size has a zero dimension the driver holds the window for
  hidden: no snapshot is submitted, animations wake nobody, and a frame that is due comes on restore
  (scenario `idle_minimised`). No upstream test pins this behaviour.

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
callback. Before the content is bound the host gives the driver the size and scale that the window
will have, and later each new pair in one call (`HostDriver::set_metrics`): `XamlRoot.Changed`,
`DpiChanged` and `Window.SizeChanged` come once per change, and their handlers read values that fit
each other. Each frame pumps posted work (asset-load completions) until the tree settles (at most 8
passes) and commits through `composition_target::frame`. Fonts are the system's through `fontique`
(D-09), or the committed set with `committed_fonts` (D-08, for captures that are diffed; the Windows
theme, high contrast, accent colour and text size are then ignored, also when they change during the
run: the host starts light with the default accent and 100 % text, and what the app sets itself
stays). `ms-appx:///` assets load from the executable's directory, or from `package_root`, through
the headless host's loader (canonical-root containment, T-03-50). `HostConfig::continuous` asks for
the next frame on every present (the render target paces it); only a run with a number of frames
needs it. `apps/hello` is the embedder:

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

## A lost surface on a real GPU

The window test runs without a GPU and injects its faults. Two more scenarios are for a person at a
machine with a GPU. The driver draws the catalog, the surface is lost after 120 frames, and the
window stays open until you close it:

```bash
# Then software draws in the window that the driver has used.
cargo test -p catalog --test surface_loss_win32 -- --scenario driver
# Then the driver draws again.
cargo test -p catalog --test surface_loss_win32 -- --scenario driver-again
```

The page must stay in the window, also when its size changes. Without OpenGL 2.0 both scenarios end
at once with an error and prove nothing.

## Deferred

- **Vulkan: not implemented in Phase 3 (D-05); APP-03 remainder.** Surface contexts in Phase 3
  are software and GL only; the Vulkan context is recorded as the open remainder of APP-03.
