---
spike: 003
idea: android-host
name: gpu-gles-on-android
type: standard
validates: "Given an EGL/GLES 3 window surface, when Skia draws the same frame on the GPU path, then it presents correctly"
verdict: VALIDATED
related: [001, 002]
tags: [android, gles, egl, skia]
---

# Spike 003: The GPU path (EGL + GLES 3)

## How to Run
Apply `gles.patch` from the repository root, then `002-fluent-screen-on-android/run.ps1 -Install`. Code:
`002-fluent-screen-on-android/src/android/gl.rs`. Without the patch, logcat shows the probe and the app falls back to raster.

## Investigation Trail
1. Probed libSkiaSharp's GL interface constructors on a live GLES 3.0 context:

   | Constructor | Result |
   |---|---|
   | `create_native_interface` | works |
   | `assemble_gles_interface` | works |
   | `assemble_interface` (detects GL or GLES) | works |
   | `assemble_gl_interface` (what `SkiaGlTarget` calls today) | fails validation |

2. `gles.patch` switches that call to `assemble_interface`. Phase 10 is working in this area, so it was tested on
   a copy and **not applied**; `git apply --check` passed at 6537ae98.
3. The first GPU run left the accent button mid-fade: the spike's GL loop bypasses `BrowserHost::frame`, which
   normally asks for the next animation frame. A spike bug, fixed; raster and GPU accent colours are now equal.

## Results
**VALIDATED on the emulator.** `evidence/gles.png`: launch, menu, page change, after HOME and return (the EGL
surface and Skia context are rebuilt). `evidence/run.log` has no GL error or panic.

The emulator's GLES is SwiftShader (software), so this proves correctness, not speed. On a real PowerVR GPU it also ran without GL errors (`../004-phone-performance`).
Not checked: the patch on desktop GL (run the desktop GL image tests when applying it), and Vulkan
(the library exports `gr_direct_context_make_vulkan`).
