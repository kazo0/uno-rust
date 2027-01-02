# uno-host-winit

Desktop hosts share the winit event loop, clock, window creation and render thread.
A platform crate supplies a `DesktopPlatform` table of functions to configure the
loop and window and to give the core an opaque window number. Each platform
depends on this crate. This crate has no dependency on a platform host.

[uno-host-win32](../uno-host-win32/README.md) supplies the Windows table, including
the modal timer, window hook and display pacing. Its entry points pass that table
to `run`, `run_with_input` and `run_application` here.

## Platform callbacks in run order

1. `check` can reject a run before setup. `event_loop` configures the builder once per
   process. Later runs on the same thread reuse the loop.
2. The host reads `system_settings`, calls `install_services` and asks for `first_scale`
   before the app factory runs.
3. On first resume, `started` receives the active loop and `HostConfig::app_name` or
   the window title. Then `window_attributes` receives `app_id` or an empty string.
4. After window creation, `window_number` supplies the native token. The host attaches
   the first surface and calls `opened` for a nonzero token.
5. In `exiting`, `finish_run` joins the render thread, ends the driver, drops the app,
   cancels its timer and publishes the frame count and error through `last_run()`.
   A failed app factory or loop startup also goes through `finish_run`.
6. After the loop returns, the host releases the last window handle and calls `closed`
   for a nonzero token, even if surface setup failed. It drains `changed`, calls
   `uninstall_services` and puts the loop back for the next run.

## Threading model

- **UI thread.** Owns the winit event loop, the `Dispatcher` pump, the window and the embedder
  state. The shared `HostDriver` (`uno-element`) decides when a frame is due and when to wake; the
  host asks it after each event, input and frame. Its wake time maps to `ControlFlow::Poll` /
  `WaitUntil` / `Wait`. On `RedrawRequested` the host calls the embedder's frame callback, commits
  a `FrameSnapshot` and submits it to the render thread.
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
- **Closing and the next run.** macOS can terminate the process immediately after `exiting`.
  By then the render thread has finished writing its capture. Windows still needs its window
  while winit reads messages. The Windows `closed` callback calls `DestroyWindow` after the
  loop returns because winit would wait for the next run. The host discards stale window events
  by `WindowId` and ignores render events when no job is pending. The clock continues across
  runs. See `ten_empty_runs` and `ten_starts`.
- **Resize.** The size travels in the snapshot (`size_px`); only the render thread resizes its
  target before replay (T-03-26). The UI thread never resizes the GL surface.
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
the loader in `uno-host-common` (canonical-root containment, T-03-50). `HostConfig::continuous` asks for
the next frame on every present (the render target paces it); only a run with a number of frames
needs it. `apps/hello` is the embedder:

```bash
cargo run -p hello -- --frames 3 --committed-fonts --capture target/w32-combined-100.png
cargo run -p hello -- --frames 4 --recolor-at 2 --committed-fonts --capture-before target/w32-before.png --capture target/w32-after.png
```
