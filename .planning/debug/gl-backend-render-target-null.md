---
status: diagnosed
trigger: "gl-backend-render-target-null: GL context is used (not the software fallback) and the capture passes against the Uno golden"
created: 2026-12-16T00:00:00Z
updated: 2026-12-16T00:00:00Z
audit_acknowledged:
  milestone: v1.0
  at: 2026-12-29
  status: diagnosed
---

## Current Focus

bug_class: Bohrbug (deterministic per GPU driver / pixel-format list; not reproducible on this dev box, which only has GDI Generic GL 1.1)
hypothesis: create_gl_window picks the glutin config with the MOST MSAA samples; GlSurface passes the raw GL_SAMPLES of that default framebuffer, unclamped, to gr_backendrendertarget_new_gl; Skia's validate_backend_render_target rejects a sample count above maxRenderTargetSampleCount(RGBA8) and sk_surface_new_backend_render_target returns null.
test: code comparison against Uno (Win32GraphicsContext.cs, SkiaDrawingFactory.cs) and glutin 0.32.3 WGL source; live repro impossible here.
expecting: n/a (diagnose-only)
next_action: hand back ROOT CAUSE FOUND; fix = pick a non-MSAA config (Uno parity) and clamp samples with gr_recording_context_get_max_surface_sample_count_for_color_type.

## Symptoms

expected: `cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png` uses the GL context and the capture passes `cargo xtask image-diff ... tests/golden/combined-basic-100.png`
actual: On a physical Windows machine with a real GPU (OpenGL 2.0+) the GL context was created (no software-fallback message), then rendering failed.
errors: "render failed: sk_surface_new_backend_render_target returned null" / "hello: sk_surface_new_backend_render_target returned null" / exit code 1
reproduction: UAT Test 1 on a GPU machine. Not reproducible on the dev box (GDI Generic 1.1 -> software fallback).
started: Discovered during UAT

## Eliminated

- hypothesis: GL context not current on the render thread when the interface/direct context is built or GL state is queried
  evidence: GlSurface::new (surfaces.rs:301) make_current()s before query_gl_state and create_gl_target, and runs inside the RenderThread::spawn closure (host.rs:217), the same thread that later calls begin(). gr_glinterface_validate and gr_direct_context_make_gl both succeeded (otherwise the error would name them).
  timestamp: 2026-12-16
- hypothesis: wrong framebuffer format / color type / origin
  evidence: skia_gl_target.rs uses fFormat GL_RGBA8 (0x8058), RGBA_8888, BOTTOM_LEFT, FBO from GL_FRAMEBUFFER_BINDING; identical to Uno SkiaDrawingFactory.cs:209-216 and Win32GraphicsContext.cs:193.
  timestamp: 2026-12-16
- hypothesis: zero size
  evidence: SkiaGlTarget::begin returns InvalidTargetSize before any Skia call when width/height is 0; the error seen is the later null surface.
  timestamp: 2026-12-16
- hypothesis: argument order / struct layout mismatch in the C API binding
  evidence: gr_backendrendertarget_new_gl(w,h,samples,stencils,info) and sk_surface_new_backend_render_target(ctx,target,origin,colorType,colorspace,props) match the bindgen output and mono/skia include/c; gr_backendrendertarget_new_gl itself returned non-null.
  timestamp: 2026-12-16

## Evidence

- timestamp: 2026-12-16
  checked: crates/uno-host-win32/src/surfaces.rs:180-193 (create_gl_window)
  found: ConfigTemplateBuilder::new().with_alpha_size(8) with no with_multisampling; the picker reduces to the config with the HIGHEST num_samples().
  implication: on a real GPU driver the window gets an MSAA pixel format (commonly 8x, 16x or more; NVIDIA also exposes coverage/CSAA formats).
- timestamp: 2026-12-16
  checked: glutin-0.32.3 src/api/wgl/config.rs:204-211
  found: SAMPLE_BUFFERS/SAMPLES attributes are only sent when template.num_samples is Some; otherwise wglChoosePixelFormatARB returns MSAA and non-MSAA formats alike.
  implication: the max-samples reducer really does see (and pick) high-sample formats on GPU drivers. On GDI Generic there are none, which is why this never showed up locally.
- timestamp: 2026-12-16
  checked: surfaces.rs:380-401 query_gl_state + skia_gl_target.rs:141-161
  found: GL_SAMPLES is read from the default framebuffer and passed straight to gr_backendrendertarget_new_gl with no clamp.
  implication: Skia gets the driver's raw sample count.
- timestamp: 2026-12-16
  checked: X:/src/uno/src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaDrawingFactory.cs:211-214
  found: Uno clamps: `samples = Math.Min(gl.SampleCount, _glContext.GetMaxSurfaceSampleCount(colorType))`, with the comment "an unclamped count makes SKSurface.Create return null instead of quietly downgrading MSAA".
  implication: Uno documents exactly this failure mode; the port dropped the clamp.
- timestamp: 2026-12-16
  checked: X:/src/uno/src/Uno.UI.Runtime.Win32/Rendering/Win32GraphicsContext.cs:91-131
  found: Uno uses the legacy ChoosePixelFormat (PFD 32-bit RGBA, 16 depth, stencil) + wglCreateContext. Legacy ChoosePixelFormat never returns a multisample format, so Uno's GL_SAMPLES is 0 in practice; it also gets a compatibility context.
  implication: the port differs twice from Uno: it maximizes MSAA (Uno has none) and it does not clamp (Uno does).
- timestamp: 2026-12-16
  checked: Skia SkSurface_Ganesh WrapBackendRenderTarget -> validate_backend_render_target -> caps->isFormatAsColorTypeRenderable(ct, format, sampleCnt) -> isFormatRenderable: sampleCount <= maxRenderTargetSampleCount(format)
  found: a sample count above Skia's supported max for GL_RGBA8 fails validation and WrapBackendRenderTarget returns nullptr.
  implication: mechanism for the observed null; matches the symptom that gr_backendrendertarget_new_gl succeeded but sk_surface_new_backend_render_target returned null.
- timestamp: 2026-12-16
  checked: crates/uno-skia-sys bindings
  found: gr_recording_context_get_max_surface_sample_count_for_color_type is bound (bindings_dynamic.rs:9930, bindings_static.rs:1433); gr_direct_context_reset_context is bound too.
  implication: the clamp needs no new binding.
- timestamp: 2026-12-16
  checked: glutin-0.32.3 src/context.rs:672-684 pick_profile
  found: ContextAttributesBuilder::new() with no version/profile resolves to Core 3.3 on WGL. In a core profile GL_STENCIL_BITS (0x0D57) is GL_INVALID_ENUM, so query_gl_state reports stencil 0.
  implication: secondary difference from Uno (compat context); not the cause of the null (stencil 0 is a valid wrap), but worth matching when fixing.

## Resolution

root_cause: create_gl_window (crates/uno-host-win32/src/surfaces.rs:183-193) selects the WGL pixel format with the most MSAA samples, and SkiaGlTarget::begin (crates/uno-gfx-skia/src/skia_gl_target.rs:141-161) passes that framebuffer's raw GL_SAMPLES unclamped into gr_backendrendertarget_new_gl. When the count exceeds Skia's maxRenderTargetSampleCount for RGBA8/GL_RGBA8, SkSurfaces::WrapBackendRenderTarget fails validation and sk_surface_new_backend_render_target returns null. Uno avoids this twice: legacy ChoosePixelFormat (no MSAA) and Math.Min(samples, GetMaxSurfaceSampleCount(colorType)).
fix: (not applied, diagnose-only) 1) pick the config with the FEWEST samples, preferring 0 (Uno parity). 2) in begin(), clamp samples to gr_recording_context_get_max_surface_sample_count_for_color_type(ctx, RGBA_8888) as Uno does. Optionally request a compatibility profile to match Uno's wglCreateContext.
verification: not run; the dev machine only has GDI Generic GL 1.1, so --gl falls back. Must be confirmed on the GPU machine.
files_changed: []
