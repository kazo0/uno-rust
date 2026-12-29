---
status: complete
phase: 03-layout-composition-text-and-first-pixels
source: [03-VERIFICATION.md]
started: 2026-12-16T00:00:00Z
updated: 2026-12-17T17:25:42.584Z
---

## Current Test

[testing complete]

## Tests

### 1. GL context capture passes against the Uno golden
run: `cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png` on a machine with an OpenGL 2.0+ driver, then `cargo xtask image-diff target/w32-gl-100.png tests/golden/combined-basic-100.png`
expected: GL context is used (not the software fallback) and the capture passes against the Uno golden
result: issue
reported: "render failed: sk_surface_new_backend_render_target returned null / hello: sk_surface_new_backend_render_target returned null / error: process didn't exit successfully: `target\debug\hello.exe --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png` (exit code: 1)"
severity: blocker
context: "Separate physical Windows machine with a GPU driver; GL context was created (no software-fallback message), then Skia surface creation over the GL framebuffer failed"

### 2. Live window interaction and multi-monitor DPI
run: Run hello in a window, drag/resize it, watch the GIF animate, and move the window between monitors with different DPI
expected: No blank or frozen window during the modal loop; GIF frames advance; XamlRoot scale changes and the scene relayouts sharply
result: issue
reported: "no gif is animating"
severity: major
context: "Software context, `cargo run -p hello` (no --frames), dev machine"

### 3. Display frame pacing
expected: Present interval tracks the display refresh
result: issue
reported: "present intervals over frames 279-300 range 37.30-74.19 ms (mostly 42-57 ms, ~20 fps, jittery) — e.g. interval_ms=63.79, 42.49, 49.81, 50.06, 56.67, 44.59, 74.19, 60.74, 51.72, 45.27, 57.73, 54.84, 46.52, 48.41, 55.25, 52.47, 48.56, 44.88, 41.88, 37.30, 42.11, 42.72"
severity: major
context: "`cargo run -p uno-host-win32 --example scene -- --frames 300`, software context, debug build, dev machine (whose session exposes only GDI Generic GL 1.1, possibly a remote session — diagnosis should rule out debug-build render cost and remote-desktop compositor rate before blaming DwmFlush pacing)"

### 4. UAT test 1 re-run on the physical GPU machine: `cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png`, then `cargo xtask image-diff target/w32-gl-100.png tests/golden/combined-basic-100.png`
expected: No software-fallback message, exit 0, and the diff passes. The previous run failed with 'sk_surface_new_backend_render_target returned null'
result: issue
reported: "IMAGE-DIFF cand=X:\\src\\uno-rust\\target/w32-gl-150.png ref=X:\\src\\uno-rust\\tests/golden/combined-basic-150.png differing=64/157932 (0.0405%) T=4 F=0.0001 RESULT=FAIL"
severity: minor
context: "Physical GPU machine. No sk_surface_new_backend_render_target null error (G-03-1 symptom gone); GL path rendered. First run at the machine's 175% display scale gave SIZE MISMATCH 560x420 vs 320x240 (no 175 golden exists); re-run at 150% vs combined-basic-150.png gives 64 differing pixels (0.0405%), above the 0.01% tolerance. Software-fallback message not confirmed either way."

### 5. UAT test 3 re-run on a local console session: `cargo run --release -p uno-host-win32 --example scene -- --frames 300`
expected: Present intervals of about 1000/refresh ms (16.7 ms at 60 Hz)
result: pass

### 6. GL capture passes with the GL policy (UAT test 4 re-run)
run: On the GPU machine, at 100% and 150% display scale: `cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-<pct>.png`, then `cargo xtask image-diff target/w32-gl-<pct>.png tests/golden/combined-basic-<pct>.png --policy image-diff-policy-gl.toml`
expected: No software-fallback message, hello exits 0, and both diffs print T=6 F=0.0007 RESULT=PASS
result: pass
reported: "150%: differing=28/157932 (0.0177%) T=6 F=0.0007 RESULT=PASS; 100%: differing=24/70236 (0.0342%) T=6 F=0.0007 RESULT=PASS (both on the GPU machine, 2026-12-17)"

## Summary

total: 6
passed: 2
issues: 4
pending: 0
skipped: 0
blocked: 0

## Gaps

- gap_id: G-03-1
  truth: "GL context is used (not the software fallback) and the capture passes against the Uno golden"
  status: resolved
  reason: "User reported: render failed: sk_surface_new_backend_render_target returned null (hello --gl exits with code 1 on a real GPU machine)"
  severity: blocker
  test: 1
  root_cause: "create_gl_window picks the glutin config with the MOST MSAA samples (no num_samples requested, so a real WGL driver offers multisampled formats); SkiaGlTarget::begin passes GL_SAMPLES unclamped to gr_backendrendertarget_new_gl, and Skia rejects a sample count above its max for RGBA8, so sk_surface_new_backend_render_target returns null. Uno uses a non-MSAA pixel format and clamps samples to GetMaxSurfaceSampleCount (SkiaDrawingFactory.cs:211-214). Not reproducible on the dev box (GDI Generic 1.1 has no MSAA formats); diagnosed by code comparison."
  artifacts:
    - path: "crates/uno-host-win32/src/surfaces.rs"
      issue: "create_gl_window (~180-193) selects max num_samples config"
    - path: "crates/uno-gfx-skia/src/skia_gl_target.rs"
      issue: "begin() (~141-161) does not clamp sample count before wrapping the framebuffer"
  missing:
    - "Prefer the config with the fewest samples (0) in create_gl_window, matching Uno"
    - "Clamp samples to gr_recording_context_get_max_surface_sample_count_for_color_type(ctx, RGBA_8888) in SkiaGlTarget::begin (already bound in uno-skia-sys)"
    - "Optional: request a compatibility profile so GL_STENCIL_BITS is queryable as in Uno"
    - "Re-run UAT test 1 on a real-GPU machine"
  debug_session: ".planning/debug/gl-backend-render-target-null.md"
  resolved_by: 03-27-PLAN.md
  resolved_at: 2026-12-17

- gap_id: G-03-2
  truth: "GIF frames advance in the live Win32 window"
  status: resolved
  reason: "User reported: no gif is animating"
  severity: major
  test: 2
  root_cause: "The hello scene only places uno-overalls.gif, which is a single-frame GIF (byte-identical to Uno's still asset); Image::set_frames only starts the frame timer for >1 frame, so nothing can animate. The animation path itself (codec frames, timer, Win32 timer pumping incl. modal loop, continuous redraw) traces correct and gif_advances_with_clock passes headlessly with the 33-frame animated.gif, but no live window ever shows a multi-frame GIF."
  artifacts:
    - path: "apps/hello/src/scene.rs"
      issue: "line ~191 uses the single-frame uno-overalls.gif; animated.gif (33 frames, looping) is packaged but unused"
  missing:
    - "Add an Image with ms-appx:///Assets/Formats/animated.gif to the hello scene without disturbing the golden-backed content (keep uno-overalls.gif)"
    - "Re-run UAT test 2 live to prove frames reach the window"
  debug_session: ".planning/debug/gif-not-animating-win32.md"
  resolved_by: 03-28-PLAN.md
  resolved_at: 2026-12-17

- gap_id: G-03-3
  truth: "Present interval tracks the display refresh"
  status: resolved
  reason: "User reported: present intervals ~37-74 ms (mostly 42-57 ms, ~20 fps, jittery) in the scene example"
  severity: major
  test: 3
  root_cause: "Environment, not pacing logic: the session is RDP (RDP-Tcp#0, Microsoft Remote Display Adapter at 32 Hz), so DwmFlush cadence is 31.25 ms; idle debug and release both measure median 31.2 ms. The 42-74 ms jitter additionally needs a debug build under CPU load, where the unoptimised per-pixel RGBA->0RGB loop in SoftwareSurface::present_rgba (~8 ms idle) balloons to 44-130 ms and misses vblanks; release under the same load holds 31.25 ms. Pacing matches Uno's Win32RenderPacer."
  artifacts:
    - path: "crates/uno-host-win32/src/surfaces.rs"
      issue: "SoftwareSurface::present_rgba per-pixel conversion is ~8 ms unoptimised at 1120x700 on the UI thread"
    - path: "crates/uno-host-win32/README.md"
      issue: "does not note that RDP caps DWM composition at ~32 Hz"
  missing:
    - "Document in README that RDP caps DWM at ~32 Hz and that pacing is measured on a local console"
    - "Make debug builds survive load: [profile.dev.package.uno-host-win32] opt-level or a cheaper conversion loop"
    - "Re-run UAT test 3 from a local console session (release, idle)"
  debug_session: ".planning/debug/win32-frame-pacing-slow.md"
  resolved_by: 03-29-PLAN.md
  resolved_at: 2026-12-17

- gap_id: G-03-4
  truth: "hello --gl capture on a real GPU passes image-diff against the Uno combined-basic golden"
  status: resolved
  reason: "User reported: IMAGE-DIFF cand=X:\\src\\uno-rust\\target/w32-gl-150.png ref=X:\\src\\uno-rust\\tests/golden/combined-basic-150.png differing=64/157932 (0.0405%) T=4 F=0.0001 RESULT=FAIL"
  severity: minor
  test: 4
  root_cause: "Not a rendering bug: the GL capture is drawn by Skia's GPU backend (Ganesh) and compared against a golden produced by Uno's CPU backend (backend: skia-software). image-diff-policy.toml's tolerance (T=4, F=0.01%) was frozen from a CPU-vs-CPU measurement (worst diff 2); GPU vs CPU anti-aliasing, texture sampling and gradient evaluation differ at edges, so 64/157932 pixels (0.04%) exceed T=4. CPU path at the same 1.5x scale differs by 4 pixels (0.0025%) and passes. The GPU-vs-CPU difference was never measured (README: 'GL vs headless: Not yet measured')."
  artifacts:
    - path: "image-diff-policy.toml"
      issue: "one tolerance calibrated for CPU vs CPU is applied to GPU captures"
    - path: "crates/uno-host-win32/README.md"
      issue: "GL vs headless difference is still unrecorded"
  missing:
    - "Measure the GL-vs-golden difference on the GPU machine at 100% and 150% with cargo xtask image-diff --measure"
    - "Add a separate GL tolerance (documented per the policy file's frozen-value rule) or compare the GL capture against the CPU capture with a GPU tolerance"
    - "Record the GL-vs-headless figure in the README's GL vs headless section"
  debug_session: ".planning/debug/gl-capture-diff-gpu.md"
  resolved_by: 03-30-PLAN.md
  resolved_at: 2026-12-17
