# uno-host-win32

The Windows entry points pass `PLATFORM` to [uno-host-winit](../uno-host-winit/README.md),
which owns the desktop loop, render thread, surfaces and element host (APP-03, D-04..D-06).
The Windows table supplies the initial display scale, system settings, WGL configuration,
window services and the `WM_POINTER` hook. It removes the hook and releases capture before
calling `DestroyWindow` at the end of a run.

## Modal move and resize

The shared driver gives the host its next wake time. Windows arms a thread timer
(`SetTimer(NULL, ...)`) for that time so the core keeps pumping during the modal
move/size loop (SPIKE-04, D-04, [winit issue 3272](https://github.com/rust-windowing/winit/issues/3272)).
When nothing is due, the host cancels the timer and waits for a Windows message.

The tests in `src/live_tests.rs` share one winit thread. They cover keyboard input, startup
scale, settings, hooks, repeated runs, cleanup and dispatcher ticks inside a nested loop.
The catalog checks the real window in `catalog_live_win32` and `surface_loss_win32`.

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
  and expect ~1000/refresh ms. Debug builds optimise `uno-host-winit` (root `Cargo.toml`
  dev-profile override) because the UI-thread RGBA->0RGB copy is too slow unoptimised under load.

## RESEARCH assumption A4 outcome

- **glutin:** the WGL context is created on the UI thread (where the window lives),
  checked for OpenGL >= 2.0, detached, and made current on the render thread. winit makes the
  window, and `create_gl_parts` makes the GL parts for it (`pick_config`: the fewest samples), so
  GL can be made again, and software draws in the same window when no configuration fits. glutin's WGL `NotCurrentContext` and `Surface` are `Send`,
  so only they move; the `Display` stays alive inside `GlSurface` for the proc-address loader.

## Example

```bash
cargo run -p uno-host-win32 --example scene -- --frames 5 --capture target/win32-scene.png
cargo run -p uno-host-win32 --example scene -- --gl --frames 5 --capture target/win32-scene-gl.png
```

`--frames N` exits after N presented frames, `--capture PATH` makes the render thread write the
last replayed frame as PNG, and `--gl` selects the GL context (falling back to software when the
driver cannot provide OpenGL 2.0). Per-frame present timestamps are logged to stdout.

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
