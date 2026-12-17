---
phase: 03-layout-composition-text-and-first-pixels
reviewed: 2026-12-17T02:16:05Z
depth: standard
files_reviewed: 177
files_reviewed_list:
  - apps/hello/src/main.rs
  - apps/hello/src/scene.rs
  - crates/uno-capi/src/composition_exports.rs
  - crates/uno-capi/src/exports.rs
  - crates/uno-capi/src/handles.rs
  - crates/uno-capi/src/lib.rs
  - crates/uno-capi/src/status.rs
  - crates/uno-composition/src/composition_brush.rs
  - crates/uno-composition/src/composition_clip.rs
  - crates/uno-composition/src/composition_color_brush.rs
  - crates/uno-composition/src/composition_gradient_brush.rs
  - crates/uno-composition/src/composition_object.rs
  - crates/uno-composition/src/composition_shape.rs
  - crates/uno-composition/src/compositor.rs
  - crates/uno-composition/src/container_visual.rs
  - crates/uno-composition/src/damage_region.rs
  - crates/uno-composition/src/frame_snapshot.rs
  - crates/uno-composition/src/lib.rs
  - crates/uno-composition/src/shape_visual.rs
  - crates/uno-composition/src/sprite_visual.rs
  - crates/uno-composition/src/visual.rs
  - crates/uno-composition/src/visual_collection.rs
  - crates/uno-dispatch/src/dispatcher_queue.rs
  - crates/uno-element/src/activation.rs
  - crates/uno-element/src/border.rs
  - crates/uno-element/src/brush_paint.rs
  - crates/uno-element/src/canvas.rs
  - crates/uno-element/src/composite_transform.rs
  - crates/uno-element/src/composition_target.rs
  - crates/uno-element/src/content_control.rs
  - crates/uno-element/src/content_presenter.rs
  - crates/uno-element/src/content_root.rs
  - crates/uno-element/src/control.rs
  - crates/uno-element/src/dependency_object_collection.rs
  - crates/uno-element/src/double_collection.rs
  - crates/uno-element/src/element_composition_preview.rs
  - crates/uno-element/src/ellipse_geometry.rs
  - crates/uno-element/src/event_manager.rs
  - crates/uno-element/src/font_family.rs
  - crates/uno-element/src/framework_element.rs
  - crates/uno-element/src/geometry.rs
  - crates/uno-element/src/geometry_group.rs
  - crates/uno-element/src/gradient_brush.rs
  - crates/uno-element/src/gradient_stop.rs
  - crates/uno-element/src/gradient_stop_collection.rs
  - crates/uno-element/src/grid.rs
  - crates/uno-element/src/grid_definitions.rs
  - crates/uno-element/src/image.rs
  - crates/uno-element/src/image_brush.rs
  - crates/uno-element/src/inline.rs
  - crates/uno-element/src/inline_collection.rs
  - crates/uno-element/src/item_collection.rs
  - crates/uno-element/src/items_presenter.rs
  - crates/uno-element/src/layout_manager.rs
  - crates/uno-element/src/layout_storage.rs
  - crates/uno-element/src/lib.rs
  - crates/uno-element/src/line_break.rs
  - crates/uno-element/src/line_geometry.rs
  - crates/uno-element/src/linear_gradient_brush.rs
  - crates/uno-element/src/live_tree.rs
  - crates/uno-element/src/matrix_transform.rs
  - crates/uno-element/src/panel.rs
  - crates/uno-element/src/path_figure.rs
  - crates/uno-element/src/path_geometry.rs
  - crates/uno-element/src/path_segments.rs
  - crates/uno-element/src/point_collection.rs
  - crates/uno-element/src/radial_gradient_brush.rs
  - crates/uno-element/src/rectangle_geometry.rs
  - crates/uno-element/src/relative_panel.rs
  - crates/uno-element/src/routed_event_args.rs
  - crates/uno-element/src/rp_graph.rs
  - crates/uno-element/src/rp_node.rs
  - crates/uno-element/src/run.rs
  - crates/uno-element/src/scroll_content_presenter.rs
  - crates/uno-element/src/shapes/ellipse.rs
  - crates/uno-element/src/shapes/line.rs
  - crates/uno-element/src/shapes/mod.rs
  - crates/uno-element/src/shapes/path.rs
  - crates/uno-element/src/shapes/polygon.rs
  - crates/uno-element/src/shapes/polyline.rs
  - crates/uno-element/src/shapes/rectangle.rs
  - crates/uno-element/src/shapes/shape.rs
  - crates/uno-element/src/span.rs
  - crates/uno-element/src/stack_panel.rs
  - crates/uno-element/src/text_block.rs
  - crates/uno-element/src/transform.rs
  - crates/uno-element/src/transform_group.rs
  - crates/uno-element/src/ui_element.rs
  - crates/uno-element/src/ui_element_collection.rs
  - crates/uno-element/src/user_control.rs
  - crates/uno-element/src/variable_sized_wrap_grid.rs
  - crates/uno-element/src/variable_sized_wrap_grid_occupancy_map.rs
  - crates/uno-element/src/viewbox.rs
  - crates/uno-element/src/wrap_grid.rs
  - crates/uno-element/src/xaml_composition_brush_base.rs
  - crates/uno-element/src/xaml_root.rs
  - crates/uno-gfx-skia/src/lib.rs
  - crates/uno-gfx-skia/src/skia_color_filter.rs
  - crates/uno-gfx-skia/src/skia_command_recorder.rs
  - crates/uno-gfx-skia/src/skia_drawing_factory.rs
  - crates/uno-gfx-skia/src/skia_drawing_session.rs
  - crates/uno-gfx-skia/src/skia_effect_filter.rs
  - crates/uno-gfx-skia/src/skia_font.rs
  - crates/uno-gfx-skia/src/skia_font_face.rs
  - crates/uno-gfx-skia/src/skia_font_provider.rs
  - crates/uno-gfx-skia/src/skia_geometry_factory.rs
  - crates/uno-gfx-skia/src/skia_gl_target.rs
  - crates/uno-gfx-skia/src/skia_handles.rs
  - crates/uno-gfx-skia/src/skia_image.rs
  - crates/uno-gfx-skia/src/skia_image_decoder.rs
  - crates/uno-gfx-skia/src/skia_path_builder.rs
  - crates/uno-gfx-skia/src/skia_render_record.rs
  - crates/uno-gfx-skia/src/skia_shader.rs
  - crates/uno-gfx-skia/src/skia_software_target.rs
  - crates/uno-gfx/src/color_filter.rs
  - crates/uno-gfx/src/command_recorder.rs
  - crates/uno-gfx/src/drawing_enums.rs
  - crates/uno-gfx/src/drawing_factory.rs
  - crates/uno-gfx/src/drawing_session.rs
  - crates/uno-gfx/src/effect_filter.rs
  - crates/uno-gfx/src/font.rs
  - crates/uno-gfx/src/font_file.rs
  - crates/uno-gfx/src/font_provider.rs
  - crates/uno-gfx/src/geometry.rs
  - crates/uno-gfx/src/graphics_context.rs
  - crates/uno-gfx/src/image.rs
  - crates/uno-gfx/src/image_encoder_decoder.rs
  - crates/uno-gfx/src/image_frames.rs
  - crates/uno-gfx/src/lib.rs
  - crates/uno-gfx/src/path_builder.rs
  - crates/uno-gfx/src/path_data.rs
  - crates/uno-gfx/src/render_record.rs
  - crates/uno-gfx/src/round_rectangle.rs
  - crates/uno-gfx/src/shader.rs
  - crates/uno-gfx/src/software_render_target.rs
  - crates/uno-gfx/src/stroke_style.rs
  - crates/uno-host-headless/src/golden.rs
  - crates/uno-host-headless/src/headless_host.rs
  - crates/uno-host-headless/src/lib.rs
  - crates/uno-host-win32/examples/scene.rs
  - crates/uno-host-win32/src/element_host.rs
  - crates/uno-host-win32/src/host.rs
  - crates/uno-host-win32/src/lib.rs
  - crates/uno-host-win32/src/render_pacer.rs
  - crates/uno-host-win32/src/render_thread.rs
  - crates/uno-host-win32/src/surfaces.rs
  - crates/uno-host/src/lib.rs
  - crates/uno-imaging/src/animated_frames.rs
  - crates/uno-imaging/src/asset_loader.rs
  - crates/uno-imaging/src/bitmap_image.rs
  - crates/uno-imaging/src/image_source.rs
  - crates/uno-imaging/src/lib.rs
  - crates/uno-imaging/src/ms_appx.rs
  - crates/uno-meta/src/generated.rs
  - crates/uno-props/src/class_vtable.rs
  - crates/uno-props/src/dependency_object.rs
  - crates/uno-props/src/dependency_property.rs
  - crates/uno-props/src/lib.rs
  - crates/uno-props/src/property_system.rs
  - crates/uno-props/src/solid_color_brush.rs
  - crates/uno-props/src/text_formatting.rs
  - crates/uno-skia-sys/src/lib.rs
  - crates/uno-text/src/font_details.rs
  - crates/uno-text/src/font_details_cache.rs
  - crates/uno-text/src/font_fallback.rs
  - crates/uno-text/src/font_source.rs
  - crates/uno-text/src/lib.rs
  - crates/uno-text/src/text_run_properties.rs
  - crates/uno-text/src/unicode_text.rs
  - crates/uno-text/src/unicode_text_icu.rs
  - crates/uno-text/src/unicode_text_shaped_text.rs
  - crates/uno-types/src/float_types.rs
  - crates/uno-types/src/lib.rs
  - tools/xtask/src/core_purity.rs
  - tools/xtask/src/image_diff.rs
  - tools/xtask/src/main.rs
  - tools/xtask/src/skia_gate.rs
findings:
  critical: 8
  warning: 38
  info: 28
  total: 74
  necessity: 2
status: issues_found
---

# Phase 03 Code Review

The phase changed 465 files. This review covers the 177 non-test Rust source files, split across four parallel reviewers (partitions A-D) and merged here. Excluded from scope: test files, oracle JSON, golden PNGs and image/font fixtures, the local-only C# oracle tools, and planning artifacts. Finding IDs carry their partition prefix (A-, B-, C-, D-).

| Partition | Scope | Files | Critical | Warning | Info |
|-----------|-------|-------|----------|---------|------|
| A | uno-gfx, uno-gfx-skia, uno-skia-sys (Skia FFI seam) | 41 | 2 | 9 | 9 |
| B | uno-element (layout engine, panels, shapes, Image, TextBlock) | 73 | 1 | 12 | 4 |
| C | uno-composition, uno-text, uno-imaging, uno-props, uno-types, uno-dispatch, uno-meta | 41 | 2 | 6 | 5 |
| D | uno-host-win32, uno-host-headless, uno-host, uno-capi, apps/hello, tools/xtask | 22 | 3 | 11 | 10 |
| **Total** | | **177** | **8** | **38** | **28** |

## Critical findings at a glance

- **A-CR-01** gradient shaders read past the positions slice when it is shorter than colors (out-of-bounds read across the FFI).
- **A-CR-02** image decode caps bound pixels and frame count separately, not their product; a small animated GIF can demand up to 256 GiB.
- **B-CR-01** Grid stops laying out after all definitions are removed and one is re-added (stale flag, 0x0 arrange, children never arranged).
- **C-CR-01** text layout panics on non-ASCII text containing a line break (bidi keeps only the first paragraph's runs). Reproduced.
- **C-CR-02** ShapeVisual registers its dependency backwards; shape/geometry/brush changes never mark it dirty after the first commit.
- **D-CR-01** a render-thread GL/raster target failure leaves in_flight stuck; the window stays blank with no software fallback.
- **D-CR-02** image-diff passes when nothing is compared, and exclusion rects are unbounded, so one rect can turn any golden into a PASS.
- **D-CR-03** the C ABI allows visual-tree cycles; commit then loops forever.


# Partition A: uno-gfx, uno-gfx-skia, uno-skia-sys (Skia FFI seam)

# Phase 3: Code Review Report (Partition A: drawing seam and libSkiaSharp FFI)

**Reviewed:** 2026-12-17T02:11:39Z
**Depth:** standard
**Files Reviewed:** 41
**Status:** issues_found

## Summary

I reviewed the backend-neutral drawing seam (`uno-gfx`), the libSkiaSharp C-API backend (`uno-gfx-skia`) and the hand-written part of `uno-skia-sys` (`lib.rs`; the generated `bindings_*.rs` were only spot-checked for signatures). I focused on the FFI seam: every `unsafe` block, refcount ownership, `unsafe impl Send/Sync`, null checks, integer and size conversions, decode caps, and panics that could cross FFI.

The RAII handle layer in `skia_handles.rs` is mostly sound. Each wrapper releases exactly once. Ref-taking C calls (`sk_paint_set_shader`, `sk_fontmgr_create_from_data`, `sk_codec_new_from_data`, `gr_direct_context_make_gl`, the image-filter constructors) are paired correctly with the caller's own unref. I found no double-unref or use-after-free on the paths I traced. The `gl_get_proc_trampoline` callback cannot unwind into Skia, because `GetProcAddressFn` is `extern "C"`, so a panic aborts.

The two blockers sit where caller data reaches Skia without the checks SkiaSharp's managed wrappers used to make:

1. The gradient factory methods pass a caller-supplied positions slice to Skia with the colour count. A safe trait call with mismatched lengths therefore reads past the end of the slice (out-of-bounds heap read).
2. The decompression-bomb cap (T-03-09) limits pixels per frame and frames per image separately, never their product. A few-KB animated GIF can therefore demand hundreds of GB.

Beyond the blockers, the main warnings are:

- The runtime-effect uniform packing does not match Skia, and the compile-error message is lost.
- Library loading is unchecked: no check that required symbols exist and no version check, so a missing symbol panics in the middle of a draw.
- Each public type loads its own library instance.
- `create_gl_target` is safe but unsound.
- Several `pub(crate)` safe helpers rely on their callers for soundness.

## Critical Issues

### A-CR-01: Gradient shaders read `colors.len()` positions from a possibly shorter `color_positions` slice (OOB heap read from safe code)

**File:** `crates/uno-gfx-skia/src/skia_drawing_factory.rs:95-110`, `:270-291`, `:297-326`
**Issue:** `create_linear_gradient_shader` and `create_radial_gradient_shader` are safe methods on the public `DrawingFactory` trait. Both pass `color_positions.as_ptr()` (when the slice is non-empty) together with `count = colors.len() as i32` to `sk_shader_new_linear_gradient`, `sk_shader_new_radial_gradient` and `sk_shader_new_two_point_conical_gradient`. Skia reads `count` floats from the positions pointer, so any call with `0 < color_positions.len() < colors.len()` reads past the end of the Rust allocation. That is undefined behaviour reachable from safe code. SkiaSharp's `SKShader.CreateLinearGradient` and `CreateTwoPointConicalGradient`, which Uno calls, throw `ArgumentException` when the lengths differ, so the port dropped a check the reference had. The current callers in `uno-composition` and `uno-element` happen to build matched arrays, but the trait contract says nothing about it.
**Fix:** Validate at the seam, before any `unsafe` call, in both methods. Then `radial_gradient` and the conical path inherit the check, because `reversed_positions.len() == color_positions.len()`.
```rust
if colors.is_empty() || (!color_positions.is_empty() && color_positions.len() != colors.len()) {
    return Err(GfxError::NullHandle("gradient stops")); // or a dedicated GfxError::InvalidArgument
}
let count = i32::try_from(colors.len()).map_err(|_| GfxError::NullHandle("gradient stops"))?;
```
Also document the equal-length requirement on `DrawingFactory::create_*_gradient_shader` in `crates/uno-gfx/src/drawing_factory.rs:32-55`.

### A-CR-02: Decompression-bomb caps never bound the total memory of animated images

**File:** `crates/uno-gfx/src/image_encoder_decoder.rs:21-32`; `crates/uno-gfx-skia/src/skia_image_decoder.rs:40-49`, `:91-137`
**Issue:** `check_image_caps` checks `width*height <= MAX_IMAGE_PIXELS` (64 Mpx = 256 MiB of BGRA) and `frames <= MAX_GIF_FRAMES` (1024) independently. `decode` then keeps one full-canvas `SkiaImage` copy per frame (`sk_image_new_raster_copy` at `:131`), so the worst case allowed by the caps is 1024 x 256 MiB = 256 GiB. A GIF's logical screen size is a header field independent of the actual frame data. A file of a few KB can declare an 8192x8192 canvas with 1024 tiny frames, pass both caps, and drive the decoder into multi-hundred-GB allocation. The result is an OOM abort or the OOM killer, not `GfxError::TooLarge`. The T-03-09 mitigation the module claims ("before the backend allocates any pixel buffer") is therefore not effective for exactly the multi-frame case it names.
**Fix:** Cap the aggregate in `check_image_caps`, which is shared by every backend:
```rust
/// Total decoded pixels across all frames.
pub const MAX_DECODED_PIXELS: u64 = MAX_IMAGE_PIXELS; // or an explicit budget, e.g. 256 Mpx
if u64::from(width) * u64::from(height) * u64::from(frames) > MAX_DECODED_PIXELS {
    return Err(GfxError::TooLarge);
}
```
Add a regression test that feeds a header-only GIF declaring a large canvas and many frames and expects `TooLarge` from both `decode_header` and `decode`.

## Warnings

### A-WR-01: Runtime-effect uniforms are packed as 16-bit halves, but Skia's uniform block stores `half` as 32-bit float

**File:** `crates/uno-gfx-skia/src/skia_effect_filter.rs:290-292`, `:324-328`, `:362-367`, `:433-434`, `:531-557`
**Issue:** `push_half` writes 2 bytes per `uniform half`. Skia's `SkRuntimeEffect` lays out `half` uniforms as `float`; the half-precision flag is only a hint. `makeColorFilter` rejects uniform data whose size is not `uniformSize()`, so even after the SkSL compiles (Uno's pre-m88 `sample()` SkSL currently fails on m159, per the module doc), `make_runtime_color_filter` would always return null. Uno writes the same uniforms through `SKRuntimeEffectUniforms`, which stores 4-byte floats, so this is a divergence from the reference, not Uno-as-written. It is masked today only because compilation fails first.
**Fix:** Pack `f32` little-endian (`buffer.extend_from_slice(&value.to_le_bytes())`) and delete `f32_to_f16_bits`. Better, query `sk_runtimeeffect_get_uniform_byte_size` and compare it before building the filter, so a mismatch reports a failure reason instead of silently returning null.

### A-WR-02: `compile_runtime_effect` only reads the compiler error when compilation succeeded

**File:** `crates/uno-gfx-skia/src/skia_effect_filter.rs:485-503`
**Issue:** The condition is `if !effect.is_null() && !error.is_null()`, which is inverted. The error string is read only on success, when it is empty. On failure the message is always `""`, so `failure_reason` becomes `"an effect shader failed to compile: "`. Uno includes `{errors}` (SkiaEffectFuser.cs:193-196). This is the path that fires today on m159, so the one diagnostic this phase relies on is blank.
**Fix:** `let message = if effect.is_null() && !error.is_null() { ... } else { String::new() };`. Also read the string with `take_sk_string`, or at least `sk_string_get_size` with `from_raw_parts`, rather than assuming NUL termination through `CStr::from_ptr`.

### A-WR-03: Library load checks neither the version nor the required symbols; a missing symbol panics mid-draw, a wrong version is ABI UB

**File:** `crates/uno-skia-sys/src/lib.rs:30-36`; `crates/uno-gfx-skia/src/skia_handles.rs:25-32`
**Issue:** `SkiaSharp::from_library` stores every symbol as a `Result`, and each wrapper calls `.expect("Expected function, got error.")`. `SkiaLibrary::load` succeeds against any DLL that loads. A libSkiaSharp lacking, for example, the `sk_pathbuilder_*` family (older SkiaSharp) loads fine and then panics the first time a path is built. That can be inside a host callback or a C-ABI entry point, where the panic becomes an abort. A different SkiaSharp version that exports the same names but uses different struct layouts (`sk_pngencoder_options_t`, `sk_codec_options_t`, `sk_imageinfo_t`) is silent memory corruption. `load` is also a safe `pub fn` wrapping `libloading::Library::new` on an arbitrary path, and its SAFETY comment ("libSkiaSharp has no unsound initialisers") cannot hold for a path the caller chooses.
**Fix:** In `SkiaLibrary::load`:
- call `sk_version_get_milestone()` and reject anything other than the milestone the bindings were generated for (159);
- verify that every symbol this crate calls resolved, for example with a `const REQUIRED: &[&str]` list checked against the table, and return `GfxError::LibraryLoad` otherwise.

Make `uno_skia_sys::load` an `unsafe fn`, or document that the path must point at a trusted libSkiaSharp of the pinned version.

### A-WR-04: Each public entry point loads its own `SkiaLibrary`; handles from different loads are mixed through `downcast_ref`

**File:** `crates/uno-gfx-skia/src/skia_drawing_factory.rs:39-43`, `skia_font_provider.rs:30-41`, `skia_image_decoder.rs:29-33`; consumers at `skia_drawing_session.rs:585`, `:620`, `skia_render_record.rs:36-40`
**Issue:** `SkiaDrawingFactory::load`, `SkiaFontProvider::load` and `SkiaImageDecoder::load` each create an independent `Arc<SkiaLibrary>`. A `SkiaFont` made by the provider, or a `SkiaImage` from a standalone decoder, is accepted by a factory session through `downcast_ref::<SkiaFont>()`. Its raw `sk_font_t*` is then passed to the session's function table. With the same path the OS returns the same module, so this works by accident. If two different paths are used (for example `UNO_SKIA_LIB` for one and the cache path for the other through `load_default`), two Skia copies are loaded and objects from one heap are drawn and freed by the other. Nothing detects the mismatch.
**Fix:** Have one `SkiaLibrary` per process. Either take a shared library handle, for example `SkiaFontProvider::from_factory(&SkiaDrawingFactory)` (`create_image_decoder` already does this), or keep a `OnceLock<Arc<SkiaLibrary>>` and reject a second load with a different path. In `downcast_ref` consumers, optionally `debug_assert!(Arc::ptr_eq(&font.lib, &self.lib))`.

### A-WR-05: `create_gl_target` is a safe fn, but Skia calls whatever addresses the loader returns

**File:** `crates/uno-gfx-skia/src/skia_drawing_factory.rs:47-53`; `crates/uno-gfx-skia/src/skia_gl_target.rs:22-38`, `:51-84`
**Issue:** `GetProcAddressFn` is a safe `extern "C" fn` type, and `ctx` is an arbitrary raw pointer. Safe code can pass a loader that returns any non-null pointer, and `gr_glinterface_assemble_gl_interface` and later draws call it as a GL entry point. Construction and `Drop` (`release_resources_and_abandon_context`) also require the matching GL context to be current on the calling thread, which is a precondition the type system does not enforce. Undefined behaviour is reachable from safe code.
**Fix:** Mark `SkiaDrawingFactory::create_gl_target` `unsafe fn` with a `# Safety` section: the loader returns valid GL function pointers for a context that is current on this thread for the target's whole lifetime, including drop.

### A-WR-06: `pub(crate)` safe helpers trust their slice arguments; soundness depends on every caller

**File:** `crates/uno-gfx-skia/src/skia_handles.rs:505-522`, `:530-543`, `:806-838`; `crates/uno-gfx-skia/src/skia_image.rs:33-48`
**Issue:**
- `SkPixmap::from_pixels(&[u8]) -> SkPixmap` keeps a pointer to `pixels` without a lifetime, so the pixmap can outlive the buffer. It also does not check `pixels.len() >= row_bytes * height`.
- `encode_png_rgba` and `SkiaImage::from_pixels` let Skia read `width*4*height` bytes from a slice of any length.
- `SkTextBlobBuilder::build_positioned_run` allocates a run of `glyphs.len()` but writes `positions.len()` points. With more positions than glyphs it overflows Skia's heap buffer.

Today's callers pass matched sizes (`draw_text_blob` checks `glyphs.len() == positions.len()`, and the decoder sizes buffers from the header), but each of these is a safe function whose memory safety depends on undocumented caller rules.
**Fix:**
- Give `SkPixmap` a lifetime, `SkPixmap<'a> { _buf: PhantomData<&'a [u8]>, .. }`.
- Add `debug_assert!`/early-return length checks: `pixels.len() >= row_bytes * height as usize` in `from_pixels`/`encode_png_rgba`, and `positions.len() == glyphs.len()` in `build_positioned_run`.
- Use `i32::try_from` instead of `as i32` for `width`/`height`/`glyphs.len()`.

### A-WR-07: `endpoint_dash_state` can spin forever when a dash is below the f32 ulp of the running position

**File:** `crates/uno-gfx-skia/src/skia_geometry_factory.rs:568-601`
**Issue:** The loop advances `position = position + length` while `position < path_length`. The `length <= 0` guard does not cover a positive length smaller than half an ulp of `position`. For example, dash 0.01 on a path longer than about 262144 units: `position + 0.01 == position` in f32, so the loop never terminates, which hangs the UI thread inside `get_stroke_fill_geometry`. Even without stalling, the iteration count is `path_length / min_dash`, which is unbounded. This is ported as written from Uno (SkiaGeometrySource2D.Stroke.cs:502-542), but it is a hang, not a pixel difference.
**Fix:** Compute the endpoint state arithmetically: reduce `(path_length + offset) mod total` once, then walk at most one pattern period (`dashes.len()` steps). If you keep the loop, add a guard such as `if end <= position { return EndpointDashState::InRenderedDash; }` and do the accumulation in `f64`.

### A-WR-08: `SkiaGlTarget::encode_png` sizes its buffer with unchecked `usize` arithmetic and `as i32` casts

**File:** `crates/uno-gfx-skia/src/skia_gl_target.rs:92-110`, `:141-148`
**Issue:** Unlike `create_software_target`, which caps at 16384, `begin` accepts any non-zero `u32` and casts it with `as i32`. `encode_png` computes `width as usize * height as usize * 4`. On the wasm32 target the project ships second, `usize` is 32 bits, and that product wraps for large sizes, which would leave `sk_surface_read_pixels` writing past the buffer. Skia most likely rejects such framebuffers in `begin`, so this is defence in depth, but the software target already has the check and this one does not.
**Fix:** Apply the same `MAX_TARGET_DIMENSION` check in `begin`, and use `checked_mul` for the buffer size in `encode_png`. The same applies to `SkiaSoftwareTarget::read_pixels` (`skia_software_target.rs:64`) if that type ever becomes constructible outside the factory.

### A-WR-09: Duplicate null checks on handles that are already checked (necessity)

**File:** `crates/uno-gfx-skia/src/skia_shader.rs:20-21`; `crates/uno-gfx-skia/src/skia_handles.rs:563-564`, `:941-942`; `crates/uno-gfx-skia/src/skia_software_target.rs:118-119`
**Category:** necessity
**Issue:** Each site runs `nn(raw, ..)?`, which returns `Err` on null, and then passes the now non-null pointer to `X::from_raw`, which tests `is_null()` again and maps `None` to a second error. The second branch cannot run: `nn` (skia_handles.rs:34-40) already returned. This is already defended elsewhere, and the unreachable error variants (`GfxError::PngEncode` from `ok_or`) make the failure surface look larger than it is.
**Fix:** Keep one check, either `SkData::from_raw(lib, raw).ok_or(GfxError::NullHandle("..."))` or `nn` plus a non-checking constructor.

## Info

### A-IN-01: Offset-origin radial gradients reverse the colours but not the order of the positions (Uno-as-written)

**File:** `crates/uno-gfx-skia/src/skia_drawing_factory.rs:296-300`
**Issue:** `reversed_colors` is reversed, but `reversed_positions` maps `p -> 1-p` in the original order. For stops `[0, 0.2, 0.5, 1]` this yields `[0, 0.8, 0.5, 1]`, which is non-monotonic, and Skia clamps it, so the gradient is wrong. This is faithful to Uno (SkiaDrawingFactory.cs:353-358), so it is a fidelity-preserving upstream bug. Record it in the parity notes rather than fixing it silently.

### A-IN-02: CrossFade's `is_source` flag leaks from `source_b` into the `source_a` check (Uno-as-written)

**File:** `crates/uno-gfx-skia/src/skia_effect_filter.rs:388-397`
**Issue:** When `source_b` is `SourceInput`, `is_source` stays `true` while `source_a` is fused. A failed `source_a` subtree then passes the `filter.is_null() && !self.is_source` checks inside it, and a partial filter is returned with `failure_reason` set. Same logic as Uno's `_isSource`. Note it for parity.

### A-IN-03: `create_effect_filter` discards the fuser's failure reason

**File:** `crates/uno-gfx-skia/src/skia_drawing_factory.rs:185-186`
**Issue:** `let _reason = fuser.failure_reason();` is dead code. Uno logs the reason. Route it through `tracing` (behind the feature) or remove the binding.

### A-IN-04: Dead parameters and bindings in the effect and font code

**File:** `crates/uno-gfx-skia/src/skia_effect_filter.rs:559-570`, `:733-737`; `crates/uno-gfx-skia/src/skia_font_provider.rs:131`, `:185`
**Issue:**
- `channel_sk_sl` takes `_disable` and never uses it; the closures capture `disable` directly.
- `CROSSFADE_TEMPLATE` is aliased to `CROSSFADE_SKSL` for no reason.
- `parameters` is returned from the `unsafe` block only to be dropped by `let _ = parameters;`.

### A-IN-05: Three copies of the PNG-encode sequence

**File:** `crates/uno-gfx-skia/src/skia_handles.rs:530-566`, `:916-944`; `crates/uno-gfx-skia/src/skia_software_target.rs:86-121`
**Issue:** The stream, options, encode and detach steps are duplicated. `SkiaSoftwareTarget::encode_png` should call `encode_pixmap_to_png`, and `encode_png_rgba` should build its pixmap and then call the same helper.

### A-IN-06: `draw_shadow` does not null-check `sk_path_new()`

**File:** `crates/uno-gfx-skia/src/skia_drawing_session.rs:562-566`
**Issue:** If `scaled` is null, it is passed to `sk_path_transform_to_dest` and `sk_canvas_draw_path`, which dereference it. Use the `SkPath` RAII wrapper and return early on null, as `SkiaGeometry::transform` does.

### A-IN-07: `read_pixels` turns a readback failure into an empty `Vec`

**File:** `crates/uno-gfx-skia/src/skia_software_target.rs:83`; `crates/uno-gfx/src/software_render_target.rs:15`
**Issue:** Callers cannot tell a failed readback from a zero-size target, and pixel tests that compare lengths get a confusing mismatch. Consider `Result<Vec<u8>, GfxError>` on the trait.

### A-IN-08: `locate_library` hard-codes a version and has no macOS branch

**File:** `crates/uno-skia-sys/src/lib.rs:49-57`
**Issue:** Every non-Windows OS resolves to the linux `.so` cache path, including macOS (`libSkiaSharp.dylib`), and `4.159.0` is duplicated from the fetch script. Derive both from one constant and add a `target_os = "macos"` branch, or document the function as Windows/Linux only.

### A-IN-09: The SAFETY comment on `SkiaRenderRecord`'s `Send`/`Sync` points to a test this crate does not contain

**File:** `crates/uno-gfx-skia/src/skia_render_record.rs:23-28`
**Issue:** The justification itself is sound: `SkPicture` is immutable and atomically refcounted, playback is documented thread-safe, and `Arc<SkiaLibrary>` is `Send + Sync`. But it says the cross-thread replay test "lives in plan 03-11", and `uno-gfx-skia` has no `thread::spawn` test. Cite the actual test path, or add a small test that replays one record on two threads into two software targets and compares the pixels.

---

_Reviewed: 2026-12-17T02:11:39Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_


# Partition B: uno-element (layout engine, panels, shapes, Image, TextBlock)

# Phase 3 (partition B: crates/uno-element): Code Review Report

**Reviewed:** 2026-12-16
**Depth:** standard
**Files Reviewed:** 73
**Status:** issues_found

## Summary

This partition covers the layout engine and element tree in `crates/uno-element`. I read the core layout files in full: `ui_element.rs`, `framework_element.rs`, `layout_manager.rs`, `layout_storage.rs`, `composition_target.rs`, `content_root.rs`, the panels (Grid, StackPanel, Canvas, RelativePanel with `rp_graph`, VariableSizedWrapGrid), Viewbox, the presenters, `shapes/shape.rs`, `image.rs`, `text_block.rs` and `border.rs`. I checked the brush, transform and geometry observer lists for leaks and cycles. Other files in the list were only skimmed where these call into them. I compared code against the local WinUI checkout (`X:/src/microsoft-ui-xaml`) and the Uno checkout (`X:/src/uno`) wherever a fidelity question came up. Behaviour already recorded under `tracking/deviations/` is not reported.

Most of the panel math matches upstream line for line. That includes Grid's `SetFinalSize` and the cell-group order, StackPanel's arrange (which carries the cross-axis width forward from child to child, exactly as WinUI does), VariableSizedWrapGrid's arrange, and ScrollContentPresenter's `ValidateInputOffset`. The layout manager's cycle budget, the SizeChanged batch drain and the LayoutUpdated snapshot are sound, and no RefCell borrow is held across a measure, arrange or event callout in the paths I traced.

The defects are in state that outlives a single pass:
- Grid's `DefinitionsChanged` flag can get stuck, after which the Grid stops arranging its children.
- The measure-stack counters and flags are not panic-safe, so one caught panic disables `update_layout` for good.
- A Viewbox leaves its scale behind on a removed child.
- An Image leaks handler records on a shared BitmapImage.
- Shapes keep drawing an outdated outline after their geometry becomes infinite.
- Two host-facing setters accept NaN or infinite sizes.

Necessity rubric (`necessity-review.md`) was read. No necessity finding met the evidence bar.

## Narrative Findings (AI reviewer)

## Critical Issues

### B-CR-01: Grid `DefinitionsChanged` flag can stay set, so the Grid stops re-measuring and arranges nothing

**File:** `crates/uno-element/src/grid.rs:193-203, 998-1006, 1273-1275`
**Issue:** `invalidate_definitions` calls `invalidate_measure` only when the flag is newly set (`newly_set`). The flag is cleared only in `ensure_definition_structure`, and that runs only on the "has definitions" branch of `grid_measure`. If every Row/ColumnDefinition is removed, the clear sets the flag and invalidates measure. The next measure then takes the `is_without_row_and_column_definitions` branch and never clears the flag. When a definition is added again, `invalidate_owner` → `invalidate_definitions` finds the flag already set and does not invalidate measure, so the Grid does not re-lay out. Worse, the next time a parent arranges the Grid, `grid_arrange` reaches `if definitions_changed(grid) { return SizeF::default(); }`: it returns 0x0, never arranges its children, and the arrange dirty flags are cleared, so nothing retries. Changes to a definition's Height or Width hit the same newly-set gate and are also dropped while the flag is stuck. (Uno's `InvalidateDefinitions` has the same gate. WinUI's `InvalidateDefinitions` only sets the flag, so WinUI does not depend on this gate to schedule a re-measure.)
**Fix:** Clear the flag whenever the definition structure is consulted, including the no-definitions branch. Alternatively, always invalidate measure:
```rust
// grid_measure, no-definitions branch
if is_without_row_and_column_definitions(grid) {
    panel_extra_mut::<GridData, _>(grid, |data| data.flags &= !DEFINITIONS_CHANGED);
    ...
}
// or, in invalidate_definitions:
panel_extra_mut::<GridData, _>(grid, |data| data.flags |= DEFINITIONS_CHANGED);
UIElement::invalidate_measure(grid);
```
Add a test: add a definition, clear the definitions, add a definition back, then check that layout re-runs and the children receive non-empty slots.

## Warnings

### B-WR-01: A panic in a measure or arrange override permanently disables layout

**File:** `crates/uno-element/src/ui_element.rs:305-323, 413-449`; `crates/uno-element/src/layout_manager.rs:139-162, 311-317`
**Issue:** `enter_measure()`/`exit_measure()` and `enter_arrange()`/`exit_arrange()` bracket the override callouts by hand, and so do the per-element `on_measure_stack`/`on_arrange_stack` flags. A panic inside the override skips the `exit_*` calls and the flag reset. Several overrides can panic: `.expect("Grid owns its RowDefinitions collection")` in `grid.rs`, `.expect("ScrollContentPresenter has scroll state")` in `scroll_content_presenter.rs`, `panic!` in `text_block.rs:301`, and any RefCell double borrow. The project rule is to catch panics at every C ABI entry point, so the process keeps running, but afterwards:
- `measures_on_stack != 0` forever, so every later `update_layout` returns `Ok(())` without doing any layout (line 313).
- The element keeps `on_measure_stack = true`, so `invalidate_measure` on it is a silent no-op (line 494).

`UpdateLayoutGuard` already shows the RAII pattern, but it covers only `in_update_layout`.
**Fix:** Replace the manual bracketing with drop guards that run on unwind:
```rust
struct MeasureScope<'a>(&'a DependencyObject);
impl Drop for MeasureScope<'_> {
    fn drop(&mut self) {
        crate::layout_manager::exit_measure();
        self.0.with_layout_storage::<LayoutStorage, _>(|s| s.on_measure_stack = false);
    }
}
```
Use the same shape for arrange.

### B-WR-02: A NaN available size is accepted and re-measures on every call (WinUI and Uno reject it)

**File:** `crates/uno-element/src/ui_element.rs:286-296`
**Issue:** `is_dirty = dirty || previous != Some(available)` is always true for a NaN component, because `NaN != NaN`, so an element measured with NaN never early-outs and its whole subtree re-runs MeasureOverride on every pass. Upstream rejects NaN here: Uno's `DoMeasure` throws "Cannot measure with NaN" and WinUI's `CUIElement::Measure` fails. The same NaN comparison makes `arrange` re-run on every call for a NaN slot (lines 386 and 412). Neither case is recorded as a deviation.
**Fix:** Reject or sanitize the input at the top of `measure`/`arrange`. For example, treat a NaN measure as an error recorded through `record_layout_error`, or map NaN to 0 and record that choice under `tracking/deviations/`.

### B-WR-03: `ContentRoot::set_size` accepts NaN, negative and infinite window sizes

**File:** `crates/uno-element/src/content_root.rs:158-167`; `crates/uno-element/src/composition_target.rs:62-65`
**Issue:** `set_rasterization_scale` rejects non-finite or non-positive values (T-03-14), but `set_size` validates nothing, and the window size comes from the host across the trust boundary. With NaN, `self.state.size.get() == size` is always false, `previous_layout_size() != Some(size)` is always true, and the root is fully re-measured every frame. With infinity, the root is arranged into an infinite rect, its render size becomes infinite, and `frame()` computes `size_px` as `(inf * scale).round() as u32`, which saturates to `u32::MAX`. A surface of roughly 4 billion pixels per side then reaches `compositor.commit`.
**Fix:** Validate like the scale setter does: drop the call for non-finite or negative components (or clamp negatives to 0), and record that decision against T-03-14.

### B-WR-04: `set_rasterization_scale` invalidates only the root, so descendants keep old-scale rounding

**File:** `crates/uno-element/src/content_root.rs:137-149`
**Issue:** The doc comment says rounding changes for the whole tree, but only `invalidate_measure(&root)` is called. The root's MeasureOverride re-measures its children, but `UIElement::measure` early-outs any child whose constraint is unchanged (`!is_dirty && !dirty_path`, `ui_element.rs:295`). With integer window sizes, `layout_round_floor` produces the same constraint at the new scale, so every descendant keeps the desired size, rounded border thickness and TextBlock ceiling it computed at the old scale, and the result differs from a fresh layout at the new scale. The arrange early-out (line 386) does the same for unchanged slots. This affects Skia Desktop whenever a window moves to a monitor with a different DPI.
**Fix:** On a scale change, walk the live tree and mark every element measure- and arrange-dirty (an iterative walk, like `collect_elements`), or add a layout generation counter to the early-out key.

### B-WR-05: Viewbox leaves its scale transform on a child it no longer hosts

**File:** `crates/uno-element/src/viewbox.rs:84-92, 243-247`
**Issue:** `viewbox_arrange` writes `UIElement::set_layout_transform(&child, Some(scale))`, and nothing clears it. When `Child` is replaced or cleared, `sync_content_parent` detaches the old child but leaves its `ElementRenderState.layout_transform` in place. If that element is re-parented anywhere else, it renders scaled, and `transform_to_visual` reports the wrong mapping, because `element_transform_matrix` multiplies in `layout_transform`. `set_layout_transform` has no other caller (grep), so nothing else resets it.
**Fix:** In `viewbox_property_changed`, when `change.property == PROP_VIEWBOX_CHILD` and the old value is a UIElement, call `UIElement::set_layout_transform(&old, None)` before or after `sync_content_parent`.

### B-WR-06: An Image leaks handler records and link entries on a shared BitmapImage

**File:** `crates/uno-element/src/image.rs:206-254`, `IMAGE_VTABLE` at `70-80`
**Issue:** `on_source_changed` adds two handlers (opened and failed) to the BitmapImage and pushes two `LINKS` entries. They are removed only when `Source` is set again, or when the BitmapImage itself is dropped (`BitmapImageEventList::drop`, `uno-imaging/src/bitmap_image.rs:100-112`). `IMAGE_VTABLE` has no `drain_class_data` and `ImageData` has no `Drop`, so an Image freed while its source is still set leaves both records on the source, plus the matching `LINKS` entries. A long-lived shared source collects two dead records per Image ever created: a BitmapImage held in resources, or one reused across virtualized list items. Every `source_opened` and `source_failed` call then scans an ever-growing `LINKS` vector.
**Fix:** Add a release path that removes the handlers, for example a `drain_class_data` hook or a `Drop` on `SourceLink`:
```rust
impl Drop for SourceLink {
    fn drop(&mut self) {
        if let Some(source) = self.source.upgrade() {
            BitmapImage::remove_image_handler(&source, self.opened);
            BitmapImage::remove_image_handler(&source, self.failed);
        }
    }
}
```
`on_source_changed` can then simply drop the old `SourceLink`.

### B-WR-07: `arrange_absolute` keeps drawing a stale outline for infinite bounds, and NaN bounds get through

**File:** `crates/uno-element/src/shapes/shape.rs:376-378` (also `301-303`)
**Issue:** The `None`-path branch clears the stored render (`set_render(shape, None)`), but the infinite-bounds branch only returns `SizeF::default()`. The previous `ShapeRender` therefore stays in `ShapeData.render`, and `shape_record` keeps painting the old geometry on a shape whose layout is now 0x0. Both guards also test `is_infinite()` only. NaN bounds (from NaN path coordinates that reach `tight_bounds`) get through. `path_width > 0.0` is false for NaN, so the scale becomes 1.0, the offset becomes `margin - NaN` = NaN, and `layout_round` passes NaN through (`ui_element.rs:1155`). That NaN reaches `session.translate`.
**Fix:**
```rust
if !(left + path_width).is_finite() || !(top + path_height).is_finite() {
    set_render(shape, None);
    return SizeF::default();
}
```
Make the same `is_finite` change in `measure_absolute`.

### B-WR-08: The StrokeDashArray guard (T-03-47) lets NaN and infinite intervals through

**File:** `crates/uno-element/src/shapes/shape.rs:490-500`
**Issue:** The guard rejects negative values (`*v < 0.0`) and all-zero arrays. NaN fails both comparisons, and `+inf` is neither negative nor zero, so both reach Skia unchanged. Multiplying by `thickness` (also unchecked) then produces non-finite intervals. The comment says the guard exists because "Skia would loop on such patterns", and non-finite intervals are the same class of input. The `dash_offset` on line 517 is not checked for finiteness either.
**Fix:**
```rust
if values.iter().any(|v| !v.is_finite() || *v < 0.0) || values.iter().all(|v| *v == 0.0) {
    return Vec::new();
}
let scaled: Vec<f32> = values.iter().map(|v| (v * thickness) as f32).collect();
if scaled.iter().any(|v| !v.is_finite()) || scaled.iter().all(|v| *v == 0.0) {
    return Vec::new();
}
```

### B-WR-09: The generated TextBlock copies presenter properties once and never updates them; TextAlignment is not copied despite the doc

**File:** `crates/uno-element/src/content_presenter.rs:20-24, 207-229`
**Issue:** Uno's `SetContentTemplateRootToPlaceholder` (`ContentPresenter.cs:1050-1057`) binds the placeholder TextBlock's HorizontalAlignment, VerticalAlignment, TextWrapping, MaxLines and TextAlignment to the presenter, so later changes flow through. The port copies four of them once, at creation. A later `HorizontalContentAlignment`, `VerticalContentAlignment`, `TextWrapping` or `MaxLines` change on the presenter is invisible to the generated TextBlock. `HorizontalContentAlignment` only invalidates arrange (metadata flags 40), and the arrange path then uses the presenter's alignment while the child keeps its stale `HorizontalAlignment`. The module doc (line 23) says TextAlignment is copied, but `create_default_text_block` does not copy it. The deviation record `03-18-presenters-viewbox.md` lists four properties and says nothing about the missing live update.
**Fix:** In `content_presenter_property_changed`, when the hosted child is generated and one of these five properties changes, copy the new value to it. Copy `TextAlignment` as well, and fix the doc or the deviation record.

### B-WR-10: `ItemsPresenter::set_items_panel` skips the already-parented and cycle checks

**File:** `crates/uno-element/src/items_presenter.rs:304-336`
**Issue:** Every other place that attaches a child refuses an already-parented child or a cycle: `validate_content` and `UIElementCollection::check_child`. This public API instead calls `panel.set_parent(Some(&host))` unconditionally. A panel that is already in another panel's `Children` has its parent overwritten while it stays in that collection, so one element ends up in two trees. Passing the presenter itself or one of its ancestors creates a parent cycle. `is_self_or_ancestor` and `ancestor_chain` (used by `transform_to_visual`) then loop forever, and `root_state_for` (used by every `rasterization_scale_for`) never terminates.
**Fix:** Before mutating anything, reject `panel.parent().is_some_and(|p| !p.ptr_eq(&host))` and `is_self_or_ancestor(&host, &panel)`, and return a `Result` the way `set_content` does.

### B-WR-11: VariableSizedWrapGrid allocation is bounded only by `available / ItemWidth`

**File:** `crates/uno-element/src/variable_sized_wrap_grid.rs:356-370, 386-394`; `variable_sized_wrap_grid_occupancy_map.rs:43-52`
**Issue:** When the panel size is finite, `items_per_line = (maximum_size.direct() / item_size.direct()) as u32`, with no upper bound beyond the `u32` saturation. `create_occupancy_block` then allocates `max_row` vectors of up to 50 `u32`s. A small `ItemWidth`/`ItemHeight` (for example `1e-6` against a 1000 px panel) requests 1e9 rows, about 200 GB, and the allocation aborts the process. The infinite branch already bounds this by the tile count. The header's T-03-39 mitigation covers spans, not this. WinUI has the same arithmetic, but here an abort replaces a recoverable failure.
**Fix:** Clamp `items_per_line` to the tile count on the direct axis (`column_tile_count` or `row_tile_count`). More lines than tiles can never be used, and `find_used_grid_size` already reports what was used, so this leaves layout results unchanged.

### B-WR-12: ScrollContentPresenter and `UIElement.Clip` overwrite each other on one visual clip

**File:** `crates/uno-element/src/scroll_content_presenter.rs:168-181`; `crates/uno-element/src/ui_element.rs:815-861`
**Issue:** `update_clip` puts an inset clip on the presenter's visual whenever `visual.clip().is_none()`, while `apply_element_clip`/`clear_element_clip` write to the same `visual.set_clip`. If `UIElement.Clip` is set on a ScrollContentPresenter, the geometric clip replaces the inset clip. When `Clip` is cleared, `clear_element_clip` sets the clip to `None`, so the presenter shows unclipped overflow until its next arrange. Arrange does not re-run if nothing else invalidates it, because Clip is not a layout property.
**Fix:** Have `clear_element_clip` restore the class's own clip (for example through a `default_clip` hook that ScrollContentPresenter supplies), or put the bounds clip and the element clip on separate slots (`set_children_clip` versus `set_clip`).

## Info

### B-IN-01: A failed recording drops the render-dirty flag

**File:** `crates/uno-element/src/composition_target.rs:137-162`
**Issue:** `take_render_dirty` clears the flag before `create_recording` is tried. If `factory.create_recording(&bounds)` returns `Err`, the element `continue`s with the flag already cleared, so its content stays stale until something else invalidates it.
**Fix:** On `Err`, set the flag again with `UIElement::invalidate_render(element)`.

### B-IN-02: Re-subscribing to LayoutUpdated moves the element to the end of the raise order

**File:** `crates/uno-element/src/layout_manager.rs:182-191`
**Issue:** `add_layout_updated_subscriber` removes any existing entry for the element and pushes it at the end. Adding a second handler to an element that is already subscribed therefore moves it behind elements that subscribed later, so the order of LayoutUpdated across elements depends on when each element added its last handler. This is not upstream behaviour.
**Fix:** If the element is already present, leave it in place and only prune dead entries.

### B-IN-03: Dead binding in ItemsPresenter measure

**File:** `crates/uno-element/src/items_presenter.rs:210-213`
**Issue:** `is_panel` is computed and then thrown away with `let _ = is_panel;`. It is left over from the Phase 7 `PanelIsScrollSpInfo` branch and only adds noise.
**Fix:** Remove both lines, or replace them with a `// Phase 7: PanelIsScrollSpInfo` comment.

### B-IN-04: The ContentPresenter module doc claims properties the code does not copy

**File:** `crates/uno-element/src/content_presenter.rs:22-24`
**Issue:** The doc lists TextAlignment among the copied properties (see B-WR-09), but the code copies only four. Readers who trust the header will be misled.
**Fix:** Fix the code (B-WR-09) or correct the doc.

---

_Reviewed: 2026-12-16_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_


# Partition C: uno-composition, uno-text, uno-imaging, uno-props, uno-types, uno-dispatch, uno-meta

# Phase 03 (partition C): Code Review Report

**Reviewed:** 2026-12-16
**Depth:** standard
**Files Reviewed:** 41 (`uno-meta/src/generated.rs` is generated tables; it was scanned for shape only, not reviewed line by line)
**Status:** issues_found

## Summary

Scope: composition visuals and the `Send` frame snapshot, damage tracking, text itemization/shaping/bidi, font fallback, the `ms-appx:///` resolver and asset loader, `BitmapImage` decode and GIF frame stepping, and the property system's observer list.

Two blockers:

1. **Any non-ASCII text containing a hard line break panics in `UnicodeText::measure`.** I reproduced this with a scratch binary outside the repo: both `"café\nbar"` and `"a\nב"` panic at `unicode_text.rs:1648` with `index out of bounds: the len is 1 but the index is 1`. `TextBlock` puts `'\n'` into the text for `LineBreak` (`uno-element/src/text_block.rs:398`), so a normal multi-line TextBlock can hit this.
2. **`ShapeCollection::add` registers the dependency the wrong way round.** As a result, a change to a sprite shape, its geometry or its brush never marks the `ShapeVisual` dirty. The frame keeps the stale recording and gets no damage.

Warnings:

- The shaping cache is keyed on a raw `Arc` pointer address, so a reused address can return another font's glyphs.
- System fonts inside a TTC collection always load face index 0.
- Per-script fallback registration keeps only the first coverage range for each script, so Common-script CJK punctuation and fullwidth forms get no fallback.
- `DecodePixelWidth`/`DecodePixelHeight` have no upper bound and can cause an out-of-memory abort.
- A missing `ms-appx` font is requested again on every lookup, and completed raw-byte results can stay in the map forever.
- The composition dependents list is never pruned.

Areas that checked clean:

- **`ms_appx::resolve`:** it percent-decodes before checking for `..`, `\`, `:`, UNC paths, control characters and the host. I confirmed on this Windows machine that `.. ` and `...` segments are not treated as traversal. The headless host canonicalizes the path and checks `starts_with(root)`, which also covers symlinks.
- **`AnimatedFrames::frame_at`:** loop count, half-open intervals and the 100 ms minimum frame duration are correct.
- **The observer snapshot plus still-registered check in `dispatch_change`:** it handles wildcard observers and observers removed during a callback correctly.
- **The Uno-fidelity choices I checked against Uno:** the clip transform uses only `TransformMatrix`, the radial gradient origin offset is relative to the bounds, and bidi breaks are consumed in visual order. These match Uno and are not reported.

## Critical Issues

### C-CR-01: Multi-paragraph bidi drops every run after the first paragraph, and the shaping walker then indexes past `bidi_breaks` (panic)

**File:** `crates/uno-text/src/unicode_text_icu.rs:167-197`, `crates/uno-text/src/unicode_text.rs:1598-1648`
**Issue:** `BidiInfo::new_with_data_source` splits the text into paragraphs at every paragraph separator, meaning bidi class B (LF, CR, U+0085, U+2029, U+001C-1E). `bidi_paragraph_with_base` reads only `info.paragraphs[0]`: `visual_runs` and `reorder_line` cover the first paragraph and nothing more. `levels` still covers the whole text.

`itemize_and_shape` turns those runs into `bidi_breaks`. For non-trivial text (any non-ASCII, or RTL), the walker reaches the end of the first paragraph, consumes the last bidi break, and then evaluates `bidi_breaks[bidi_break_index]` with the index equal to the length.

Measured repro (scratch crate, committed Open Sans + Noto Sans):

```
levels=[0, 0, 1] runs=[BidiRun { logical_start: 0, length: 2, level: 0 }]
panicked at crates\uno-text\src\unicode_text.rs:1648:42: index out of bounds: the len is 1 but the index is 1
"café\nbar" -> PANIC
"a\nב"      -> PANIC
```

Uno's `ubidi_countRuns` and `ubidi_getVisualRun` cover every paragraph of the text, so this is a porting bug, not an inherited one. `BidiParagraph::visual` is truncated in the same way.
**Fix:** Build the runs (and the visual string) from every paragraph:

```rust
let mut runs = Vec::new();
let mut visual = String::new();
for paragraph in &info.paragraphs {
    let (_, para_runs) = info.visual_runs(paragraph, paragraph.range.clone());
    runs.extend(para_runs.into_iter().map(|range| { /* existing BidiRun mapping */ }));
    visual.push_str(&info.reorder_line(paragraph, paragraph.range.clone()));
}
```

Also make the walker fail safe: `bidi_breaks.get(bidi_break_index).map_or((text.len(), last_direction), |b| *b)`. Add a layout test with non-ASCII text that contains `\n`.

### C-CR-02: `ShapeCollection::add` registers the dependency backwards, so ShapeVisual never re-records on shape, geometry or brush changes

**File:** `crates/uno-composition/src/shape_visual.rs:70`
**Issue:** `self.owner.add_dependent(&shape.shape.object)` makes the sprite shape a dependent of the visual. Change notification goes the other way:

- `CompositionShape::changed()` calls `self.object.notify_dependents()` (`composition_shape.rs:553-555`).
- A geometry change goes geometry → shape, and `mark_dirty_from_dependency` re-notifies the shape's dependents (`composition_object.rs:151-153`).
- A brush change goes brush → shape (`composition_shape.rs:755,786`).

The shape's own dependents list never contains the visual, so none of these reach it. The `ShapeVisual` keeps `dirty_content == false`. `Compositor::commit` reuses `cached_record` (`compositor.rs:256,274`) and reports no damage. After the first commit, any change to a `CompositionSpriteShape` (fill/stroke brush, thickness, geometry size or path, trim, transform) or to its brush colour is never painted. No test covers this: `tests/damage.rs:372` only moves the parent.
**Fix:**

```rust
// shape_visual.rs ShapeCollection::add
shape.shape.object.add_dependent(&self.owner);
```

Add a test that commits once, changes the shape's fill colour or geometry size, commits again, and asserts that the ShapeVisual was re-recorded (`recorded_visual_count`) and that the damage covers the shape.

## Warnings

### C-WR-01: Shaping cache keyed on a raw `Arc` pointer address (ABA): a reused address returns another font's glyphs

**File:** `crates/uno-text/src/unicode_text.rs:150-160,218-226,1429-1432`
**Issue:** `ShapingCacheKey.font_face` is `Arc::as_ptr(&font_handle) as usize`. The key does not keep the font alive, and fonts are freed in normal operation:

- `font_details_cached` swaps whole generations out (`font_details_cache.rs:344-346`).
- The `ms-appx` loading fallback builds a fresh, uncached `FontDetails` on every call (`font_details_cache.rs:153-154`).
- `install_font_provider` and `reset_font_cache` drop everything.

Once a font is freed, a new font allocated at the same address hits stale cache entries. Glyph IDs shaped for font A are then drawn with font B. The likely case is a fallback font whose address is reused by the `ms-appx` font that finishes loading later. Uno's key holds the `FontDetails` reference, so its key cannot alias.
**Fix:** Store the `Arc<dyn Font>` (or a `Weak` plus the pointer, checked on lookup) in `ShapingCacheKey` instead of a bare `usize`. Alternatively, give each `FontDetails` a monotonically increasing id when it is created.

### C-WR-02: TTC face index is dropped, so system fonts inside a collection always resolve to face 0

**File:** `crates/uno-text/src/font_source.rs:200-211,227-249,261-271`; `crates/uno-text/src/unicode_text_shaped_text.rs:175`
**Issue:** fontique's `QueryFont` carries `index` (the face inside a `.ttc`). `match_family` and `match_codepoint` keep only `font.blob`, and `ResolvedFont` has no index field. `create_face` therefore always builds face 0, and `shape` calls `Font::new(blob, 0)`.

The Win32 host installs `FontSource::system()` (`uno-host-win32/src/element_host.rs:62`), and Windows ships many TTCs (`cambria.ttc`, `msgothic.ttc`, `msyh.ttc`, `simsun.ttc`, ...). For example, a request for "Cambria Math" draws Cambria. In `match_codepoint` the codepoint coverage is checked on face N but face 0 is rendered, which can produce missing-glyph boxes (tofu).
**Fix:** Add `index: u32` to `ResolvedFont` and thread it through `FontProvider::create_face` and `FontFace`. Pass `face.index()` to `harfrust::Font::new(blob, index)`.

### C-WR-03: Per-script fallback keeps only the first coverage range's family list, so Common-script CJK punctuation and fullwidth forms get no fallback

**File:** `crates/uno-text/src/font_source.rs:129-171`
**Issue:** `register_fallbacks` registers fallbacks once per script (`if !seen.insert(fq_script) { continue; }`), using whichever coverage range comes first.

For Common that is `(0x0000, 0x0001, list 0)`, and list 0 has no `Noto Sans CJK`. In Uno's table, `U+3001-3002` (list 197), `U+FF02-FF07` and `U+FF0F-FF19` (list 116 = `["Noto Sans CJK"]`) are Common-script codepoints whose only family is CJK. `match_codepoint` queries the Common fallback key, gets no CJK family, and returns `None`, so 、。＂０ and similar characters render as tofu with the base font.

Uno's `CoverageTableFontFallbackService` looks up the codepoint's own range. The ported `candidate_families` and `families_for_codepoint` (`font_fallback.rs:32,82`) do exactly that, but nothing in production calls them.
**Fix:** In `match_codepoint`, query `candidate_families(codepoint, locale)` as explicit families (`query.set_families(...)`) before or instead of the per-script key. Or register a union of the families from every range of each script.

### C-WR-04: `DecodePixelWidth`/`DecodePixelHeight` are unbounded, so the scale buffer can abort with OOM or wrap to a wrong size

**File:** `crates/uno-imaging/src/bitmap_image.rs:529-541,553-573,606-610`
**Issue:** The decode caps (`MAX_IMAGE_PIXELS`, `MAX_GIF_FRAMES`) limit the source header only. The target size comes from app-set `i32` properties, and the derived dimension `native_h * width / native_w` can be far larger.

For example, a 1x64M-pixel image with `DecodePixelWidth = 100000` produces a height of about 6.7e12. That is then cast with `as u32` (silent truncation). `vec![0u8; w * h * 4]` is allocated once per frame (up to 1024 frames), which ends in a capacity-overflow panic or an OOM abort that the C ABI cannot catch. Uno's `ScaleToTargetIfNeeded` fails softly when Skia cannot allocate the bitmap.
**Fix:** Bound the target before allocating:

```rust
let pixels = (dst_width as u64).checked_mul(dst_height as u64);
if dst_width <= 0 || dst_height <= 0 || dst_width > u32::MAX as i64 || dst_height > u32::MAX as i64
    || pixels.is_none_or(|p| p * frames.len() as u64 > MAX_IMAGE_PIXELS) {
    return Err(GfxError::TooLarge);
}
```

### C-WR-05: Missing `ms-appx` font is requested again on every lookup, and raw-byte results can leak

**File:** `crates/uno-text/src/font_details_cache.rs:298-327`; `crates/uno-imaging/src/asset_loader.rs:209-222`
**Issue:**

- **No negative cache.** On `Some(Err(_))`, `resolve_uri_face` removes the pending entry and caches nothing. Every later `get_face`/`get_font` for that family (every measure of every TextBlock that uses it) issues a new host load: repeated file IO, and with the async headless and Win32 loaders, a dispatcher post per request.
- **Results that are never collected stay forever.** `COMPLETED` holds `Bytes` results until `take_asset_result` collects them. A request whose caller never asks again (the family is no longer used, or `install_font_provider` resets `pending_uris`) leaves its `Arc<[u8]>` (the whole font file) in `COMPLETED` for good.
- **No relayout when the font arrives.** Nothing triggers one when a pending font completes. I found no consumer of the completion other than a later poll, so text stays on the fallback font until something else invalidates measure.

**Fix:** Cache failures in `uri_faces` (for example `HashMap<UriFaceKey, Option<Arc<dyn FontFace>>>`), and drop `COMPLETED` entries whose ids are no longer in `pending_uris` when the cache resets. Add a font-loaded notification (Uno's `FontFamily` loaded callback, which invalidates TextBlock measure) or record the gap as a deviation.

### C-WR-06: Composition dependents list is never pruned: dead and replaced entries accumulate

**File:** `crates/uno-composition/src/composition_object.rs:121-130`; `crates/uno-composition/src/sprite_visual.rs:72-76`; `crates/uno-composition/src/visual.rs:321-325,356-360`; `crates/uno-composition/src/composition_shape.rs:722-725,753-756,784-787`
**Issue:**

- **Dead entries never go away.** `add_dependent` only appends. It upgrades every entry to deduplicate but never removes dead `Weak`s, and `set_brush`/`set_clip`/`set_geometry`/`set_fill_brush` never unregister from the object they replace.
- **The list grows without bound.** A brush shared by many short-lived visuals (a theme brush used by list items that are recycled) gains one dead entry per visual, forever. Each `add_dependent` becomes O(n).
- **Spurious dirty marks.** A replaced brush or clip that is still alive keeps marking its former visual dirty (extra re-record and damage).

**Fix:** In `add_dependent`, `list.retain(|w| w.upgrade().is_some())` before deduplicating. In each setter, remove `self` from the old object's dependents (add a `remove_dependent(&Strong<CompositionObject>)` helper).

## Info

### C-IN-01: Bidi rule L1 is approximated with Unicode White_Space rather than bidi class WS/isolates

**File:** `crates/uno-text/src/unicode_text.rs:1008-1013,1275-1277`
**Issue:** Line-trailing reset uses `char::is_whitespace`. NBSP (U+00A0) and U+202F are White_Space but bidi class CS, so they are wrongly reset to the paragraph level. Isolate and other format characters that L1 also covers are not reset. ICU's `ubidi_setLine` applies L1 by bidi class.
**Fix:** Reset based on `BidiClass` (WS, FSI/LRI/RLI/PDI, S, B) from `CodePointMapData::<BidiClass>`.

### C-IN-02: Damage misses content under a non-invertible or perspective clip transform

**File:** `crates/uno-composition/src/compositor.rs:214-217,229-232`
**Issue:** `transform_rect(&world, local).unwrap_or_default()` returns `None` both for a degenerate (truly empty) result and for non-finite corners (`w == 0` under perspective). In the second case the effective clip becomes an empty rect, so `own_bounds` is `None` and no damage is reported, while the snapshot still applies the clip in local space and draws. The result is stale pixels.
**Fix:** Separate the two cases. When the corners are non-finite, treat the clip as unbounded for damage (conservative) rather than empty.

### C-IN-03: `candidate_families` deduplicates only adjacent entries; it and `families_for_codepoint` have no production caller

**File:** `crates/uno-text/src/font_fallback.rs:82-95`
**Issue:** `Vec::dedup` after `insert(0, EMOJI)` and a stable `sort_by_key` leaves non-adjacent duplicates. `Noto Sans CJK` → `Noto Sans SC` can also duplicate an existing `Noto Sans SC`. Both functions are public, but only tests use them (see C-WR-03).
**Fix:** Deduplicate with a seen-set. Wire the function into `match_codepoint` (C-WR-03) or make it test-only.

### C-IN-04: `ms_appx::resolve` accepts Windows reserved device names

**File:** `crates/uno-imaging/src/ms_appx.rs:136-148`
**Issue:** Segments such as `NUL`, `CON`, `AUX`, `COM1`, `nul.png` are accepted. On a Windows host, a joined path ending in a device name refers to the device rather than a file under the root. The headless host's `canonicalize` plus `starts_with(root)` check rejects these in practice (it errors or leaves the root), but the resolver's doc claims full root confinement on its own.
**Fix:** Reject segments whose stem (before the first `.`, case-insensitive) is `CON|PRN|AUX|NUL|COM[0-9]|LPT[0-9]`, or document that host loaders must canonicalize.

### C-IN-05: `create_transform_matrix` takes `bounds` and discards it

**File:** `crates/uno-composition/src/composition_gradient_brush.rs:297,323`
**Issue:** `let _ = bounds;` silences an unused parameter. Uno's `CreateTransformMatrix(bounds)` is also bounds-independent for these brushes, so the parameter only misleads.
**Fix:** Drop the parameter, or add a comment that it is kept for signature parity with Uno.

---

_Reviewed: 2026-12-16_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_


# Partition D: uno-host-win32, uno-host-headless, uno-host, uno-capi, apps/hello, tools/xtask

# Phase 03 (partition D): Code Review Report

**Reviewed:** 2026-12-17T02:12:25Z
**Depth:** standard
**Files Reviewed:** 22
**Status:** issues_found

## Summary

Partition D covers the Win32/winit host (UI thread, render thread, surfaces, pacer), the headless host, the `uno-host` pump contract, the `uno-capi` C ABI, the `hello` app and the xtask gates.

What holds up:
- The C ABI wraps every non-trivial export in `guard` (`catch_unwind`), so nothing unwinds across `extern "C"`.
- Handles are validated against `as_ffi` round-trips and per-thread tables, which blocks generational aliasing and cross-thread use.
- The render thread catches panics per frame.
- The package loader canonicalizes paths and confines reads to the package root.

The main problems:
1. **GL fallback stops at the UI thread.** If the GL target fails on the render thread, the host is permanently wedged with a blank window.
2. **The image-diff gate can pass without comparing anything.** An exclusion rect can cover the whole image, and `compared == 0` is treated as a PASS.
3. **The C ABI does not stop visual-tree cycles.** It lets a host insert a visual into itself or its own descendant, which makes `commit` loop forever.

Other gates have quieter ways to pass silently:
- skia-gate when Cargo.lock is stale.
- core-purity after an early `#[cfg(test)]`.
- `size` when CARGO_TARGET_DIR is set.
- `image-diff --all` with stale candidates.
- `hello --recolor-at` when the run ends before frame N.

## Critical Issues

### D-CR-01: GL/raster target failure on the render thread wedges the host forever (no fallback, one frame stuck in flight)

**File:** `crates/uno-host-win32/src/host.rs:215-236`, `host.rs:268-281`, `host.rs:318-326`; `crates/uno-host-win32/src/render_thread.rs:175-181`
**Issue:** The GL fallback only covers failures inside `create_gl_window` on the UI thread. Several things that can fail run later, on the render thread:
- `GlSurface::new`: `make_current` on the render thread, Skia `create_gl_target` (for example a GL 2.x driver without FBO support), or `SkiaDrawingFactory::load_default`.
- `RasterTarget::new`.

When one of them fails, `render_loop` sends `Failed` and the thread returns. For a normal app (`max_frames == None`), `on_failed` only logs the error. The next `RedrawRequested` calls `render.submit(job)`. `submit` sees `in_flight == false && pending == None`, stores the job and notifies a condvar nobody waits on. The host then sets `self.in_flight = true`. Nothing will ever clear it, so every later redraw is turned into `redraw_pending = true`. The window stays blank forever with one `eprintln`. No software fallback happens, even though `SurfaceState` already models one. Also, `submit`'s return value is ignored (`let _ = render.submit(job)`), so the host cannot notice.
**Fix:** Treat target-creation failure as terminal for that context, and fall back:
```rust
// render_thread.rs: report creation failure distinctly
pub enum RenderEvent { Presented { frame_id: u64 }, Failed { message: String }, TargetLost { message: String } }
// in render_loop:
Err(message) => { notify(notify_ctx, RenderEvent::TargetLost { message }); return; }

// host.rs on TargetLost: drop the dead RenderThread, create SoftwareSurface for the
// window, spawn a RasterTarget render thread, clear in_flight and request_redraw.
// If the raster target also fails, set `failed` and el.exit() instead of hanging.
```
Also make `RenderThread::submit` return an error when the thread has exited (for example a `dead: bool` in `Slot`), and do not set `in_flight` unless the submit succeeded.

### D-CR-02: image-diff passes when every pixel is excluded; exclusion rects are unbounded and saturate silently

**File:** `tools/xtask/src/image_diff.rs:211`, `image_diff.rs:381-399`
**Issue:** `pass = compared == 0 || differing/compared <= F`. A sidecar whose `exclude` rects cover the whole image therefore produces `RESULT=PASS` with `compared=0`. The rect parser makes this easy to do by accident:
- `*n as u32` saturates, so `1e12` becomes `u32::MAX` and `-5` becomes `0`.
- Non-numeric entries are dropped by `filter_map`, so `[0,"x",0,9999,9999]` is accepted.
- Nothing checks that `left < right`, that the rect lies inside the image, or how much of the image is excluded in total.

So `"rect": [0, 0, 1e9, 1e9]` with any `reason` turns a golden into a no-op that reports PASS. That is exactly the "gate silently passes" failure this gate exists to prevent.
**Fix:**
```rust
// compare(): never pass on an empty comparison
let pass = compared > 0 && (differing as f64 / compared as f64) <= policy.max_diff_fraction;
// check_sidecar(): strict rect parsing
let n: Vec<u32> = r.iter().map(|v| match v {
    Json::Num(n) if n.fract() == 0.0 && *n >= 0.0 && *n <= MAX_SIDE as f64 => Ok(*n as u32),
    _ => Err("`exclude.rect` values must be integers in 0..=8192"),
}).collect::<Result<_, _>>()?;
if !(left < right && top < bottom) { return Err("`exclude.rect` must be non-empty".into()); }
```
Then, in `compare`, reject rects outside the image, and fail (or require an explicit policy key) when the excluded area is more than a small fraction of the image.

### D-CR-03: C ABI lets a host build a visual-tree cycle or double-parent a visual, so `commit` never terminates

**File:** `crates/uno-capi/src/composition_exports.rs:1172-1209` (calls `crates/uno-composition/src/visual_collection.rs:116-123`)
**Issue:** `uno_visual_children_insert_at_top` and `insert_at_bottom` only check that both handles are a container and a visual. None of these are rejected:
- `insert(container, container)`, where the container is its own child.
- Inserting an ancestor into one of its descendants.
- Inserting a visual that already has a parent. It gets added a second time, and its parent pointer is silently overwritten.

`VisualCollection::insert_at` does no check either. `Compositor::commit` walks children with an explicit stack (`compositor.rs:324`), so a cycle is not a recoverable panic: it loops forever and grows memory until the process dies. It also creates a strong-reference cycle that is never freed. WinUI throws (`E_INVALIDARG`, "element is already the child of another element") in these cases. The ABI header promises "every export validates its arguments", and the project rule treats the ABI as the validation boundary.
**Fix:** Validate in the export, or better in `VisualCollection::insert_at` with a `Result`:
```rust
let (container, child) = container_and_child(container, child)?;
if child.parent().is_some() {
    return Err(fail(UNO_ERR_INVALID_ARGUMENT, "visual already has a parent"));
}
// walk container's parent chain; reject if it reaches `child` (includes container == child)
let mut cur = Some(container.as_visual());
while let Some(v) = cur {
    if v.same_object(&child) { return Err(fail(UNO_ERR_INVALID_ARGUMENT, "insert would create a cycle")); }
    cur = v.parent();
}
```

## Warnings

### D-WR-01: Continuous mode stops for good when the frame callback returns `None` or a frame fails, so bounded `--frames` runs hang

**File:** `crates/uno-host-win32/src/host.rs:261-266`, `host.rs:284-290`, `host.rs:318-326`; `apps/hello/src/main.rs:159-165`
**Issue:** `FrameCallback` is documented as "return `None` when nothing changed". In continuous mode, the only thing that requests the next redraw is `on_presented`. When `app.frame` returns `None`, or the snapshot has zero size, `redraw` returns without submitting, so no `Presented` event arrives and no one requests another redraw. The continuous loop dies until something else, such as a resize, happens. `on_failed` has the same gap: it clears `in_flight`, but neither re-requests a frame nor honours `redraw_pending`. In `hello`, `frame` returns `None` on any `ElementHost::frame` error. A `hello --frames N` CI run then hangs forever instead of exiting with the stored error. The comment at `host.rs:321` says a bounded run "must not hang on a render failure", and this path breaks that contract.
**Fix:** In `redraw`, when the callback returns `None` and `config.continuous` is set, call `window.request_redraw()` (or arm a frame timer). In `on_failed`, re-request the frame if `redraw_pending || continuous`. In `hello`, when `failure` is set, exit (for example `return None` together with a host-visible "stop" signal, or let `FrameCallback` return a `Result` so the host can `el.exit()` with the error).

### D-WR-02: `request_frame` callback is dropped whenever the core is borrowed, which is always the case when it can legally be called

**File:** `crates/uno-host-win32/src/host.rs:106-112`, `host.rs:131-137`, `host.rs:166-171`
**Issue:** `uno-host` says `request_frame` may only be called "from the pumping thread", meaning from work or timers run by `pump`. The Win32 host runs `disp.pump` inside `with_core` (`Core::pump`), and `ElementHost::frame` pumps inside `with_core` too (through `Core::redraw`). `on_request_frame` calls `with_core` again, `try_borrow_mut` fails, and the request is silently discarded ("skip, never panic"). So every legitimate frame request from posted work is lost. Only timer-driven `TimerCtx::request_frame` (returned as `needs_frame`) survives. The `continuous: true` workaround in `hello` hides this (see the `ponytail:` note at `apps/hello/src/main.rs:196-198`). It becomes a real missing-repaint bug as soon as dirty-driven rendering is switched on.
**Fix:** Record the request in a separate `thread_local! { static FRAME_REQUESTED: Cell<bool> }` (or keep a clone of `Rc<Window>` outside `CORE`) and handle it after the borrow is released:
```rust
extern "C" fn on_request_frame(_: *mut c_void) { FRAME_REQUESTED.with(|f| f.set(true)); }
// in Handler::pump / after redraw: if FRAME_REQUESTED.take() { window.request_redraw() }
```

### D-WR-03: Core drop order destroys the window before the render thread is joined

**File:** `crates/uno-host-win32/src/host.rs:139-154`, `host.rs:463-470`
**Issue:** `Core`'s fields drop in declaration order: `window` (the last `Rc<Window>` in GL mode), then `surface`, then `render`. `RenderThread::drop` joins the render thread. That thread may be in the middle of `swap_buffers` or `DwmFlush` on a GL surface/HDC tied to the window, and it then drops the WGL context and surface on that thread. Correctness currently depends on winit 0.30's Windows `Drop` posting a destroy message instead of calling `DestroyWindow` synchronously. That is an undocumented detail, and it changes in 0.31, which the stack notes plan to adopt. The GPU state should be released before its window.
**Fix:** In `run`, tear down explicitly after `run_app`: `let mut core = ...take(); drop(core.render.take()); drop(core.surface.take()); drop(core.window.take());`. Alternatively, reorder the fields so `render` is declared before `window`, and add a comment saying the order matters.

### D-WR-04: The GL config picker panics inside a winit callback instead of falling back to software

**File:** `crates/uno-host-win32/src/surfaces.rs:184-193`
**Issue:** `configs.reduce(...).expect("a GL config exists")` runs inside the `DisplayBuilder::build` closure on the UI thread during `resumed`. On a driver with no config that matches `with_alpha_size(8)`, which is plausible on the software GDI path the fallback is meant for, this panics inside a winit event handler instead of returning `Err` so `Core::start` can fall back to softbuffer.
**Fix:** Make the picker infallible, and turn "no config" into an error after `build`. For example, keep the first config, then check `config.num_samples()` and other properties afterwards. Or wrap the call in `catch_unwind` and map a panic to `Err("no GL config")`. Also retry without `with_alpha_size(8)` before giving up.

### D-WR-05: Releasing a handle leaks its property-change observers on live objects

**File:** `crates/uno-capi/src/exports.rs:181-187`, `exports.rs:88-94`
**Issue:** `release_entry` → `remove_subscription(token)` removes the `Subscription` and calls the host `release(ctx)`. It never calls `object.unregister_property_changed_callback(property, token)`. `uno_unsubscribe` does call it (line 1033). If the object outlives the handle (it is in the element tree, or another handle minted by `uno_get_object` still holds it), the `Observer` stays in `DependencyObject::observers` forever, and `property_changed_trampoline` keeps running a linear scan of `SUBSCRIPTIONS` on every change. Subscribe/release cycles on tree elements grow without limit. It is memory-safe, because the context is an id, but it is a leak.
**Fix:** Have `take_subscription` return the `property`, and unregister in `release_entry` before dropping the strong reference:
```rust
fn release_entry(entry: HandleEntry) {
    let HandleEntry { object, tokens } = entry;
    for token in tokens {
        if let Some(sub) = take_subscription(token) {
            if let HandleObject::DependencyObject(o) = &object {
                o.unregister_property_changed_callback(sub.property, token);
            }
            if let Some(release) = sub.release { release(sub.ctx); }
        }
    }
    drop(object);
}
```

### D-WR-06: The `hello --recolor-at N` criterion check passes silently if the run ends before frame N

**File:** `apps/hello/src/main.rs:146`, `main.rs:174-224`
**Issue:** The check only runs when `app.frame == recolor_at`. `--frames M` with `M < N`, or a user closing the window early, never reaches frame N. `failure` stays `None` and the process exits 0. This is the D-23 criterion-3 evidence path, and it can report success without ever running the check.
**Fix:** Have the check record that it ran, and fail otherwise. Also reject `--frames M` with `M < N` in `parse`:
```rust
if let (Some(f), Some(r)) = (options.frames, options.recolor_at) && f < r {
    return Err(format!("--frames {f} ends before --recolor-at {r}"));
}
// after run(...): if recolor_at.is_some() && !checked.get() { return Err("recolor frame never ran".into()) }
```

### D-WR-07: core-purity stops scanning at the first `#[cfg(test)]` line, so one gated item blinds the rest of the file

**File:** `tools/xtask/src/core_purity.rs:90-103`, `core_purity.rs:16-22`
**Issue:** `scan` stops at the first line starting with `#[cfg(test)]`, whatever item it applies to. A `#[cfg(test)] use ...;` or a `#[cfg(test)] fn helper()` near the top of a core file turns off the D-18 check for all production code below it. No current file does this (verified), so the weakness is latent, but the gate would pass silently. The token list also misses `thread::scope`, and it is bypassed by imports (`use std::thread::spawn; spawn(..)`, `use std::time::Instant as Clock; Clock::now()`).
**Fix:** Skip only the item that follows `#[cfg(test)]`: if the next non-attribute line starts with `mod … {`, skip to its matching brace, otherwise skip that one item. Add `"thread::scope"` and `"use std::thread"`/`"use std::time"` (or `"std::thread"`, `"std::time::"`) to `TOKENS`, so imports are flagged too.

### D-WR-08: skia-gate checks the on-disk Cargo.lock and `--no-deps` metadata, so a manifest-only dependency addition passes

**File:** `tools/xtask/src/skia_gate.rs:31-49`, `skia_gate.rs:58-75`
**Issue:** `check_lock` reads `Cargo.lock` before anything resolves, and `cargo metadata --no-deps` does not resolve or update the lock. A commit that adds `skia-safe = "…"` (or `rustybuzz`, `swash`) to a crate's `Cargo.toml` without an updated `Cargo.lock` passes both checks. The edge check only looks at edges into `uno-skia-sys`, and the lock check only sees the stale lock. Cargo then adds the forbidden crate at build time.
**Fix:** Also run the FORBIDDEN check over the manifest edges (`check_edges` should flag any `to` in `FORBIDDEN`). Better still, run `cargo metadata --format-version 1 --locked` without `--no-deps` and check the resolved `packages[].name`. With `--locked`, a stale lock is an error (exit 3), not a pass.

### D-WR-09: `image-diff --all` accepts whatever PNG sits at the candidate path, including stale or self-referencing ones

**File:** `tools/xtask/src/image_diff.rs:300-301`, `image_diff.rs:365-367`
**Issue:** Every Phase-3 sidecar names a candidate under `target/golden-candidates/`, and `target/` survives between runs and is commonly cached in CI. If a golden test stops writing its candidate (filtered, skipped, renamed scene, or `render_scene` no longer called), the old PNG from an earlier passing build is diffed and passes. Nothing checks that the candidate was produced by this run. `check_sidecar` also accepts a `candidate` that resolves to the reference itself (for example `tests/golden/x.png`), which makes that golden pass trivially.
**Fix:** Have the gate (or the test runner) delete `target/golden-candidates/` before candidate generation, or require each candidate's mtime to be newer than a run marker written at the start. In `check_sidecar`/`all`, reject a candidate path under `tests/golden/` or one equal to the reference.

### D-WR-10: `cargo xtask size` measures a hard-coded `target/` path, ignoring CARGO_TARGET_DIR and `build.target-dir`

**File:** `tools/xtask/src/main.rs:96-99`
**Issue:** The binary is built with `cargo build` (which honours `CARGO_TARGET_DIR` and `build.target-dir`), but the size is read from `root/target/<triple>/dist/hello.exe`. With a redirected target dir, which CI caching setups often use, the gate either errors (no file) or measures a stale binary left in `./target` by an earlier local build. The second case can pass silently while the real artefact is over budget.
**Fix:** Get the artefact path from cargo itself: run the build with `--message-format=json-render-diagnostics` and take the `executable` field of the `compiler-artifact` message for `hello`. At minimum, honour `CARGO_TARGET_DIR`.

### D-WR-11: The C ABI creates an abstract `CompositionBrush` and never checks compositor ownership (WinUI fidelity)

**File:** `crates/uno-capi/src/composition_exports.rs:814-815`, `composition_exports.rs:1172-1181`
**Issue:** `uno_composition_create(…, TYPE_COMPOSITIONBRUSH, …)` returns a base brush through `create_base_brush()`, which is described as a "helper for plan 03-08/03-12 callers". WinUI's `CompositionBrush` is abstract and `Compositor` has no factory for it. The `compositor` argument is ignored for this type, and objects from compositor A can be put into compositor B's tree or brushes. WinUI rejects that ("objects from different compositors"). Under the project's fidelity rule, the ABI should not accept states the platform forbids.
**Fix:** Map `TYPE_COMPOSITIONBRUSH` to `UNO_ERR_NOT_ACTIVATABLE` (add it to the `_ =>` arm). Optionally, compare `compositor()` identities in `set_object_member` and `container_and_child`, and return `UNO_ERR_INVALID_ARGUMENT` when they differ.

## Info

### D-IN-01: `FRAME_REQUESTED` is written but never read

**File:** `crates/uno-host-headless/src/headless_host.rs:62`, `headless_host.rs:132-134`
**Issue:** The headless host records frame requests, but `run_until_idle` never reads them. A frame request made with clean layout and no pending work is reported as idle. That is harmless today because every iteration renders, but the doc comment suggests the flag matters.
**Fix:** Either fold `FRAME_REQUESTED.take()` into the idle condition, or remove the cell and keep a no-op callback.

### D-IN-02: Struct components from C are cast with silent saturation or truncation

**File:** `crates/uno-capi/src/exports.rs:248-294`
**Issue:** These casts never fail:
- Color channels `c(i)? as u8`: 300 becomes 255, -1 becomes 0, NaN becomes 0.
- `FontWeight` `as u16`.
- `GridUnitType`/`Duration` discriminants `as i32` (1.7 is accepted as 1).
- Ticks `as i64` (NaN becomes 0).

Malformed input is accepted instead of returning `UNO_ERR_INVALID_ARGUMENT`.
**Fix:** Validate each component (`fract() == 0.0` and in range) before converting.

### D-IN-03: String length is returned as `i32` without an overflow check

**File:** `crates/uno-capi/src/exports.rs:149`, `exports.rs:162`
**Issue:** `text.len() as i32` wraps for strings of 2 GiB or more, and the result reads as a negative status code. This is mostly theoretical.
**Fix:** `i32::try_from(text.len()).map_err(|_| fail(UNO_ERR_INVALID_ARGUMENT, "string too long"))`.

### D-IN-04: Repository paths are baked into binaries at compile time

**File:** `crates/uno-host-headless/src/headless_host.rs:48`, `headless_host.rs:73`; `apps/hello/src/main.rs:179`
**Issue:** The committed fonts and the default package root use `env!("CARGO_MANIFEST_DIR")`. A `hello` binary (the size subject) copied off the build machine fails `--committed-fonts`, and the default package root fails unless `--package-root` is passed. This is acceptable for dev and test tools, but it is worth documenting.
**Fix:** Note it in `hello --help`/README, or resolve these paths relative to the executable or an env var.

### D-IN-05: The Win32 thread timer is never killed and keeps firing every second when idle

**File:** `crates/uno-host-win32/src/host.rs:331-341`
**Issue:** `arm_timer(…, None)` arms a 1000 ms timer, so the idle UI thread wakes once a second forever. The timer is never `KillTimer`'d, even after `run` returns.
**Fix:** `KillTimer(null, id)` when `next_wake` is `None` outside a modal loop, and on exit from `run`.

### D-IN-06: Software present drops alpha after unpremultiplying

**File:** `crates/uno-host-win32/src/surfaces.rs:83-89`; `render_thread.rs:15-16`
**Issue:** `read_pixels` returns unpremultiplied RGBA, and the softbuffer copy drops A. Semi-transparent pixels, such as anti-aliased edges over a transparent root, show at full colour intensity instead of composited over black. The output then differs from the GL path, where the backbuffer is premultiplied. This does not affect `hello` (opaque root), but it does affect any transparent window content.
**Fix:** Copy premultiplied pixels (`rgb * a / 255`) or read a premultiplied buffer for presentation.

### D-IN-07: `image-diff --all` aborts on the first missing candidate and hides the other results

**File:** `tools/xtask/src/image_diff.rs:301`
**Issue:** `decode(&cand)?` turns a missing candidate into a whole-run exit 3. The run is not silent (the exit code is non-zero), but the remaining goldens are not reported.
**Fix:** Report `IMAGE-DIFF ref=… MISSING CANDIDATE RESULT=FAIL`, increment `failed`, and `continue`.

### D-IN-08: `--capture` encodes and writes a PNG on every frame in continuous mode

**File:** `crates/uno-host-win32/src/render_thread.rs:232-235`
**Issue:** `capture_path` is "the last replayed frame", but it is written for every frame on the render thread. This adds encode and disk I/O to the paced loop, and a reader can see a partly written file while the app runs.
**Fix:** Keep the last frame's pixels and write the PNG once, when the thread stops (`stop`), or write to a temporary file and rename it.

### D-IN-09: `hello`'s frame counter and the host's `next_frame_id` can drift

**File:** `apps/hello/src/main.rs:145`; `crates/uno-host-win32/src/host.rs:261-272`
**Issue:** `app.frame` counts callback invocations. `capture_at` is matched against the host's `next_frame_id`, which only counts committed, non-zero-size snapshots. After a `None` return (error path) or a zero-size frame, `--capture-before` writes a different frame than the one before the recolor.
**Fix:** Pass the host's frame id in `FrameInfo` and use it in `hello`.

### D-IN-10: Already-defended-elsewhere: `RenderThread`'s "Held" submit path never runs from the host

**File:** `crates/uno-host-win32/src/render_thread.rs:127-138`
**Category:** necessity
**Issue:** `Core::redraw` never submits while a frame is in flight (`host.rs:244-247`), and `RenderThread::submit` has no other caller. The newest-wins `Held` branch and the `SubmitOutcome` it returns therefore never run in the shipped host, and the host discards the outcome (`host.rs:280`). It is kept as `pub` API, possibly as a test seam, so this is a judgment call.
**Fix:** Keep it if it is meant for future multi-frame pipelining, and document that the host gates on its own `in_flight`. Otherwise collapse `submit` to a single path.

---

_Reviewed: 2026-12-17T02:12:25Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_
