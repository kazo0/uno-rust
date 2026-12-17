---
phase: 03-layout-composition-text-and-first-pixels
reviewed: 2026-12-17T00:00:00Z
depth: standard
files_reviewed: 7
files_reviewed_list:
  - Cargo.toml
  - apps/hello/src/main.rs
  - apps/hello/src/scene.rs
  - apps/hello/tests/combined.rs
  - crates/uno-gfx-skia/src/skia_gl_target.rs
  - crates/uno-host-win32/README.md
  - crates/uno-host-win32/src/surfaces.rs
findings:
  critical: 0
  warning: 2
  info: 4
  total: 6
  necessity: 0
status: issues_found
---

# Phase 03: Code Review Report

**Reviewed:** 2026-12-17T00:00:00Z
**Depth:** standard
**Files Reviewed:** 7
**Status:** issues_found

## Summary

This is an incremental review of the gap-closure plans 03-27 (GL sample clamp and non-MSAA WGL config), 03-28 (live animated GIF) and 03-29 (dev-profile opt-level for `uno-host-win32`, RDP pacing notes), covering `git diff 6116b1ea..HEAD` over the seven listed files.

The changes are small and mostly correct:
- `clamp_sample_count` matches Uno's `SkiaDrawingFactory` clamp.
- The GIF placement (0..56 x 200..240) does not overlap any golden element. The nearest one, the clipped opacity panel, ends at y=190.
- The `live` gate in `main.rs` keeps every deterministic run on the golden scene.
- The README example (`--example scene -- --frames 300`) exists and accepts that flag.

There are two problems:
1. The new WGL config picker claims Uno parity, but it can choose a framebuffer with no stencil buffer.
2. The new animated-GIF test does not check that the GIF animates, even though its name says it does.

No necessity findings. The sample clamp is not an impossible-state guard: the config picker now prefers 0 samples, but a driver that only offers MSAA formats still reaches the clamp. It also mirrors Uno.

## Warnings

### WR-01: The non-MSAA config picker can choose a format with no stencil buffer, unlike Uno

**File:** `crates/uno-host-win32/src/surfaces.rs:180-190`
**Issue:** The comment presents `min_by_key(num_samples)` as matching Uno's `ChoosePixelFormat`. Uno's descriptor (`Win32GraphicsContext.cs:91-104`) asks for `cStencilBits = 1`, `cDepthBits = 16` and double buffering. The glutin template here asks only for `with_alpha_size(8)`, so stencil 0 is acceptable. `min_by_key` returns the first config among those with equal sample counts, and `wglChoosePixelFormatARB` sorts `WGL_STENCIL_BITS_ARB` smallest first. The first 0-sample config can therefore have 0 stencil bits. `query_gl_state` (line 390) would then pass `stencil_bits = 0` to `gr_backendrendertarget_new_gl`. Skia's Ganesh GL path then cannot use stencil-based clipping and path rendering, so complex clips and paths draw differently from Uno's GL output. That is a fidelity defect on the `--gl` path. The old `reduce` had the same blind spot, but this change is the one that claims parity with Uno.
**Fix:** Request a stencil buffer in the template and rank configs on more than the sample count:
```rust
let template = ConfigTemplateBuilder::new().with_alpha_size(8).with_stencil_size(8);
// ...
configs
    .min_by_key(|c| (c.num_samples(), c.stencil_size() == 0, !c.hardware_accelerated()))
    .expect("a GL config exists")
```

### WR-02: The animated-GIF test passes even when the GIF never animates

**File:** `apps/hello/tests/combined.rs:72-116`
**Issue:** The test is named `animated_gif_animates_outside_the_golden_scene` and its doc says the frame timer loops. It checks three things:
- `run_until_idle()` returns `NotIdle`.
- The decoder produced more than one frame.
- Some pixels in the corner differ from the golden render.

All three still pass if frame advancing is broken. A static first frame would change the corner pixels. `NotIdle` only means that something stayed busy for 600 frames: any timer or layout loop that never settles gives the same result, a stuck GIF timer included. Nothing compares two rendered frames, so a regression that freezes the GIF on frame 0 would not fail this test. That regression is the user-visible defect G-03-2 was opened for.
**Fix:** Compare the corner across two clock points. For example, add `HeadlessHost::run_frames(n)` (pump and render `n` frames) and assert that the 56x40 corner region differs between two captures separated by at least one GIF frame delay. Alternatively, assert that the Image's current frame index advances. Also match `NotIdle` only after checking that layout is clean, so a layout loop cannot pass as animation.

## Info

### IN-01: Corner bounds in the test are magic numbers tied to `scene::image`'s size

**File:** `apps/hello/tests/combined.rs:110`, `apps/hello/src/scene.rs:135`
**Issue:** `x < 56 && y >= 200` duplicates the 56x40 size hard-coded in `image()` and the 240 window height. If either changes, the test silently checks the wrong region.
**Fix:** Export `pub const GIF_SIZE: (f64, f64) = (56.0, 40.0);` from `scene.rs`, use it in `image()`, and derive the bounds as `y >= WINDOW.1 - GIF_SIZE.1`.

### IN-02: The max sample count is queried through FFI on every frame

**File:** `crates/uno-gfx-skia/src/skia_gl_target.rs:141-150`
**Issue:** `gr_recording_context_get_max_surface_sample_count_for_color_type` returns a constant for the lifetime of the context, but `begin` calls it every frame.
**Fix:** Query it once in `SkiaGlTarget::new` and store it as `max_samples: i32`.

### IN-03: The test name `unrenderable_format_wraps_without_msaa` overstates what it checks

**File:** `crates/uno-gfx-skia/src/skia_gl_target.rs:231-234`
**Issue:** When Skia reports a max of 0 (RGBA8 not renderable), `sk_surface_new_backend_render_target` returns null whatever the sample count, so `begin` still fails with a generic `NullHandle`. The test only checks the arithmetic; nothing wraps.
**Fix:** Rename it (for example `zero_max_clamps_to_zero`). Optionally, return a specific `GfxError` from `begin` when `max_samples == 0`.

### IN-04: The `hello` size subject now carries app-only code

**File:** `apps/hello/src/main.rs:205-212`, `apps/hello/src/scene.rs:252-258`
**Issue:** The `main.rs` header says `hello` "grows only when the framework it links grows" (TOOL-05). The `live` branch and `add_animated_gif` are app code, and they are always compiled in. The growth is negligible, but the size baseline moves for a reason other than framework growth.
**Fix:** Record the change at the next TOOL-05 measurement, or gate the GIF behind a non-default Cargo feature if the baseline must stay strict.

---

_Reviewed: 2026-12-17T00:00:00Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_
