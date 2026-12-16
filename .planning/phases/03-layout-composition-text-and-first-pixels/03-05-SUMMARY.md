---
phase: 03-layout-composition-text-and-first-pixels
plan: 05
subsystem: drawing-seam
tags: [uno-gfx, uno-gfx-skia, fonts, glyph-runs, sk_codec, images, nine-slice, filters, drop-shadow, sksl, layt-09, rend-02, rend-03, t-03-09, t-03-10, t-03-11]

requires:
  - phase: 03
    provides: 03-03 uno-gfx drawing seam (DrawingSession, CommandRecorder, DrawingFactory, SoftwareRenderTarget, SkiaDrawingFactory/SkiaDrawingSession over uno-skia-sys)
  - phase: 03
    provides: 03-01 skia-gate/core-purity/stub-gate gates, uno-skia-sys in workspace, fetch-skia.ps1
  - phase: 01
    provides: SPIKE-01 libSkiaSharp C-API scene and coverage.md (pre-m88 SkSL finding 4, nine-slice finding), SPIKE-05 shaping scale 512

provides:
  - uno-gfx Font/FontFace/FontFile/ByteArrayFontFile/FontProvider ports and DrawingSession::draw_glyph_run/stroke_glyph_run
  - uno-gfx Image/ImageFrames/ImageEncoderDecoder, MAX_IMAGE_PIXELS (64 Mpx), MAX_GIF_FRAMES (1024), GfxError::{Decode,TooLarge}, check_image_caps
  - uno-gfx ColorFilter/EffectFilter/EffectNode and DrawingSession::draw_shadow, draw_image, draw_image_tiled, draw_image_nine_slice, save_layer_color_filter, save_layer_effect, save_layer_mask
  - uno-gfx-skia SkiaFont/SkiaFontFace/SkiaFontProvider, SkiaImage/SkiaImageDecoder, SkiaColorFilter/SkiaEffectFilter/SkiaEffectFuser
  - tests/assets/images fixtures (Uno SamplesApp at 2644c82a6f, Apache-2.0, sha256) and tests fonts.rs/images.rs/effects.rs

affects: [03-06, 03-10, 03-11, 03-12, 03-13, 03-14, 03-16, 03-19, 03-20, 03-22]

actuals:
  tokens: 37500
  tasks: 3
  commits: 5
  plan_head_before: ecd11be50682a1a7e66667f11b7f097bb7a803a3
  plan_head_after: d79bec042c8568e1ba9747245383d4cbba05bdae

tech-stack:
  added: []
  patterns:
    - "Font metrics come from sk_font_get_metrics and glyph runs draw through sk_textblob_builder_alloc_run_pos + sk_canvas_draw_text_blob, as Uno's SkiaFont/SkiaDrawingSession do"
    - "Typefaces are created via sk_fontmgr_create_default + sk_fontmgr_create_from_data (SkiaSharp's SKTypeface.FromData path)"
    - "Image decode uses sk_codec_new_from_data; header size/frame count checked against caps before any pixel allocation"
    - "Decoded images are BGRA8888 premultiplied (Uno IImage.CopyPixels); software targets read back RGBA8888 unpremultiplied"
    - "Every Skia handle is an RAII wrapper with one Drop and a // SAFETY: comment on every unsafe block"
    - "SkiaEffectFuser fuses EffectNode trees and compiles Uno's pre-m88 SkSL verbatim; rejection returns None (Uno null effect)"

key-files:
  created:
    - crates/uno-gfx/src/font.rs
    - crates/uno-gfx/src/font_file.rs
    - crates/uno-gfx/src/font_provider.rs
    - crates/uno-gfx/src/image.rs
    - crates/uno-gfx/src/image_frames.rs
    - crates/uno-gfx/src/image_encoder_decoder.rs
    - crates/uno-gfx/src/color_filter.rs
    - crates/uno-gfx/src/effect_filter.rs
    - crates/uno-gfx-skia/src/skia_font.rs
    - crates/uno-gfx-skia/src/skia_font_face.rs
    - crates/uno-gfx-skia/src/skia_font_provider.rs
    - crates/uno-gfx-skia/src/skia_image.rs
    - crates/uno-gfx-skia/src/skia_image_decoder.rs
    - crates/uno-gfx-skia/src/skia_color_filter.rs
    - crates/uno-gfx-skia/src/skia_effect_filter.rs
    - crates/uno-gfx-skia/tests/fonts.rs
    - crates/uno-gfx-skia/tests/images.rs
    - crates/uno-gfx-skia/tests/effects.rs
    - tests/assets/images/README.md
    - tests/assets/images/uno-overalls.jpg
    - tests/assets/images/uno-overalls.webp
    - tests/assets/images/uno-overalls.gif
    - tests/assets/images/animated.gif
    - tests/assets/images/InvalidImage.jpg
  modified:
    - crates/uno-gfx/src/drawing_session.rs
    - crates/uno-gfx/src/drawing_factory.rs
    - crates/uno-gfx/src/lib.rs
    - crates/uno-gfx-skia/src/skia_drawing_session.rs
    - crates/uno-gfx-skia/src/skia_command_recorder.rs
    - crates/uno-gfx-skia/src/skia_drawing_factory.rs
    - crates/uno-gfx-skia/src/skia_handles.rs
    - crates/uno-gfx-skia/src/lib.rs

key-decisions:
  - "Image decode caps are Claude's-discretion constants in uno-gfx: MAX_IMAGE_PIXELS = 64*1024*1024, MAX_GIF_FRAMES = 1024; check_image_caps is backend-neutral and called from decode and decode_header before any allocation (T-03-09)"
  - "Zero-byte and zero-dimension images return GfxError::Decode (edge-probe assumption for LAYT-09); zero-frame headers also return Decode"
  - "Image::copy_pixels is BGRA8888 premultiplied per Uno IImage; ImageSampling and EdgeExtend are neutral enums in uno-gfx"
  - "DrawingFactory gained create_image_decoder so hosts/tests obtain an ImageEncoderDecoder bound to the factory's loaded libSkiaSharp"
  - "EffectNode is an enum subset of Uno's EffectNode.cs covering the effects this phase's scope needs; every declared variant is handled by SkiaEffectFuser (no unimplemented variant)"
  - "The four pre-m88 SkSL effects (Contrast, LinearTransfer, GammaTransfer, CrossFade) compile Uno's SkSL verbatim through sk_runtimeeffect_make_for_shader; on Skia m159 compilation fails so create_effect_filter returns None, matching Uno (SPIKE-01 finding 4)"
  - "Nine-slice center_hollow clips the center slice rect in canvas space as Uno does (Phase 1 Uno-as-written finding, SCENE.md cells 11/40/30); the test uses a 1:1 origin destination so the center slice and destination centre coincide"
  - "Drop shadow filter is offset(compose(blur, modulate tint)) with no merge of the source, exactly Uno SkiaDrawingFactory.CreateDropShadowFilter"
  - "Fixtures are Apache-2.0 (Uno License.md at 2644c82a6f), not MIT as the plan text stated; recorded truthfully in tests/assets/images/README.md"

patterns-established:
  - "Font tests compare trait metrics against a direct sk_font_get_metrics call on the same typeface and sanity-check against hhea values scaled to the size"
  - "TDD RED commits add fixtures/tests before the API surface exists (compile-failing RED), GREEN commits implement the seam"
  - "Skia fuser ownership: each sk_imagefilter_new_* / sk_colorfilter_new_* returns an owned ref; parents ref inputs, so the fuser unrefs its own child refs after handing them on"

requirements-completed: [REND-02, LAYT-09]

coverage:
  - id: D1
    description: "Font metrics come from sk_font_get_metrics and glyph runs draw as Skia text blobs through uno-gfx Font/FontFace/FontFile/FontProvider"
    requirement: REND-02
    verification:
      - kind: integration
        ref: "crates/uno-gfx-skia/tests/fonts.rs#font_metrics_match_sk_font_get_metrics"
        status: pass
      - kind: integration
        ref: "crates/uno-gfx-skia/tests/fonts.rs#glyph_run_draws_ink_inside_the_glyph_box"
        status: pass
      - kind: other
        ref: "cargo test -p uno-gfx-skia --test fonts && cargo xtask skia-gate (exit 0)"
        status: pass
    human_judgment: false
  - id: D2
    description: "PNG/JPEG/WebP/GIF decode through sk_codec with header size and frame caps enforced before allocation; corrupt input returns GfxError::Decode"
    requirement: LAYT-09
    verification:
      - kind: integration
        ref: "crates/uno-gfx-skia/tests/images.rs#jpeg_decodes_to_sk_codec_info_size, #webp_decodes_to_sk_codec_info_size, #gif_decodes_to_sk_codec_info_size, #animated_frames_decode_with_sk_codec_durations, #invalid_image_returns_decode_error, #too_large_header_is_rejected_before_allocation"
        status: pass
      - kind: other
        ref: "cargo test -p uno-gfx-skia --test images (9 passed)"
        status: pass
    human_judgment: false
  - id: D3
    description: "PNG encode round-trip, draw_image, draw_image_tiled and nine-slice center_hollow match Uno's Skia session semantics"
    requirement: REND-02
    verification:
      - kind: integration
        ref: "crates/uno-gfx-skia/tests/images.rs#png_roundtrip_matches_pixels, #nine_slice_hollow_leaves_center_transparent, #draw_image_and_tiled_blit_pixels"
        status: pass
    human_judgment: false
  - id: D4
    description: "Tint and color-matrix filters, draw_shadow, save_layer_effect/mask and drop-shadow filter draw like Uno's Skia session"
    requirement: REND-02
    verification:
      - kind: integration
        ref: "crates/uno-gfx-skia/tests/effects.rs#tint_filter_paints_the_tint_color, #color_matrix_filter_grayscales_red, #shadow_puts_alpha_outside_source_rect_on_offset_side, #save_layer_effect_applies_a_color_matrix_effect, #save_layer_mask_composites_destination_in, #drop_shadow_filter_offsets_the_layer_content"
        status: pass
      - kind: other
        ref: "cargo test -p uno-gfx -p uno-gfx-skia; cargo clippy --workspace --all-targets -- -D warnings; cargo xtask skia-gate; cargo xtask stub-gate; cargo xtask core-purity; cargo xtask port-status --check (all exit 0)"
        status: pass
    human_judgment: false
  - id: D5
    description: "Pre-m88 SkSL effects (Contrast/LinearTransfer/GammaTransfer/CrossFade) reproduce Uno's null-effect behaviour on m159 and are documented as a known fidelity residual"
    requirement: REND-02
    verification:
      - kind: integration
        ref: "crates/uno-gfx-skia/tests/effects.rs#null_effect_pre_m88_sksl_effects_return_none"
        status: pass
    human_judgment: false

duration: 8 min
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [05]: Fonts, Glyph Runs, Images and Filters Summary

**Skia-backed font metrics and text-blob glyph runs, sk_codec image decoding for PNG/JPEG/WebP/GIF with decompression-bomb caps, image/nine-slice draw ops, shadows and tint/color-matrix/effect filters behind the uno-gfx trait**

## Performance

- **Duration:** 8 min
- **Started:** 2026-12-16T16:23:18Z (worktree base commit time)
- **Completed:** 2026-12-16T16:31:23Z
- **Tasks:** 3 (5 commits: 3 task implementations, 2 TDD RED test commits)
- **Files modified:** 32 files (3720 insertions, 9 deletions)

## Accomplishments

- `uno-gfx` now has backend-neutral `Font`, `FontFace`, `FontFile`, `ByteArrayFontFile` and `FontProvider` ports of Uno's `Uno.UI.Composition.Drawing` interfaces, plus `DrawingSession::draw_glyph_run` and `stroke_glyph_run`.
- `uno-gfx-skia` implements `SkiaFont`, `SkiaFontFace` and `SkiaFontProvider` over `sk_font_get_metrics`, `sk_font_get_widths_bounds`, `sk_font_unichar_to_glyph`, `sk_typeface_*` and `sk_textblob_builder_alloc_run_pos`/`sk_canvas_draw_text_blob`. Typefaces are created through `sk_fontmgr_create_default` + `sk_fontmgr_create_from_data` (SkiaSharp's `SKTypeface.FromData` path) with family-hint collection probing.
- `uno-gfx` adds `Image`, `ImageFrames` (frames, durations, loop count), `ImageEncoderDecoder` (`decode`, `decode_header`, `encode_png`), the caps `MAX_IMAGE_PIXELS = 64 * 1024 * 1024` and `MAX_GIF_FRAMES = 1024`, `check_image_caps`, and `GfxError::{Decode, TooLarge}`.
- `uno-gfx-skia` adds `SkiaImage` and `SkiaImageDecoder` over `sk_codec`: `sk_codec_new_from_data`, `sk_codec_get_info`, `sk_codec_get_frame_count`/`get_frame_info_for_index`, per-frame `sk_codec_get_pixels` with reference-frame restore for animated GIFs, repetition count, and PNG encode through `sk_image_peek_pixels` + `sk_pngencoder_encode`. Caps are checked immediately after `get_info` and `get_frame_count`, before any pixel allocation (T-03-09).
- `DrawingSession` gains `draw_image`, `draw_image_tiled` and `draw_image_nine_slice`; `SkiaDrawingSession` ports Uno's `DrawImage`/`DrawImageTiled`/`DrawImageNineSlice` (including `center_hollow`'s canvas-space clip of the center slice rect).
- Five Uno SamplesApp fixtures copied at `2644c82a6f` with sha256 provenance in `tests/assets/images/README.md` (Apache-2.0; the plan text said MIT — see Deviations).
- `uno-gfx` adds `ColorFilter`, `EffectFilter` and a neutral `EffectNode` enum; `DrawingSession` gains `draw_shadow`, `save_layer_color_filter`, `save_layer_effect`, `save_layer_mask`; `DrawingFactory` gains `create_tint_color_filter`, `create_color_matrix_color_filter`, `create_effect_filter`, `create_drop_shadow_filter`.
- `uno-gfx-skia` adds `SkiaColorFilter`, `SkiaEffectFilter` and `SkiaEffectFuser` (Uno's fuse logic and SkSL verbatim). Contrast, LinearTransfer, GammaTransfer and CrossFade return `None` on Skia m159, reproducing Uno's null-effect behaviour (SPIKE-01 finding 4).
- Tests: `fonts.rs` (2), `images.rs` (9), `effects.rs` (8) all pass; workspace clippy, skia-gate, stub-gate, core-purity and port-status --check exit 0.

## Task Commits

1. **Task 1 (tracer): Skia-backed fonts and glyph runs behind the trait** - `9946af2` (feat)
2. **Task 2 RED: image decode fixtures and failing decode/draw tests** - `45db4ec` (test)
3. **Task 2 GREEN: sk_codec image decoding with size caps and image draw ops** - `8104be2` (feat)
4. **Task 3 RED: failing shadow and color/effect filter behavior tests** - `cf30d28` (test)
5. **Task 3 GREEN: shadows and color/effect filters through the Skia C API** - `d79bec0` (feat)

**Plan metadata:** committed separately as `docs(03-05): complete ... plan`

## Files Created/Modified

- `crates/uno-gfx/src/{font,font_file,font_provider}.rs` - Font/FontFace/FontFile/ByteArrayFontFile/FontProvider ports
- `crates/uno-gfx/src/{image,image_frames,image_encoder_decoder}.rs` - Image, ImageFrames, ImageEncoderDecoder, caps and check_image_caps
- `crates/uno-gfx/src/{color_filter,effect_filter}.rs` - ColorFilter, EffectFilter, EffectNode
- `crates/uno-gfx/src/{drawing_session,drawing_factory,lib}.rs` - glyph, image, shadow and layer verbs; factory methods; GfxError::{Decode,TooLarge}; exports
- `crates/uno-gfx-skia/src/{skia_font,skia_font_face,skia_font_provider}.rs` - Skia font implementation
- `crates/uno-gfx-skia/src/{skia_image,skia_image_decoder}.rs` - Skia image and sk_codec decoder
- `crates/uno-gfx-skia/src/{skia_color_filter,skia_effect_filter}.rs` - color filter and effect fuser
- `crates/uno-gfx-skia/src/{skia_drawing_session,skia_command_recorder,skia_drawing_factory,skia_handles,lib}.rs` - session/factory/recorder ops, RAII handles (SkCodec, SkTypeface, SkFontMgr, SkFont, SkTextBlobBuilder), paint helpers
- `crates/uno-gfx-skia/tests/{fonts,images,effects}.rs` - behavior tests
- `tests/assets/images/{README.md,uno-overalls.jpg,uno-overalls.webp,uno-overalls.gif,animated.gif,InvalidImage.jpg}` - decode fixtures and provenance

## Decisions Made

- Image decode caps are Claude's-discretion constants (`MAX_IMAGE_PIXELS = 64 * 1024 * 1024`, `MAX_GIF_FRAMES = 1024`), recorded here per the plan.
- Zero-byte, zero-dimension and zero-frame headers return `GfxError::Decode` (LAYT-09 edge-probe assumption).
- `DrawingFactory::create_image_decoder` is the discovery path for the backend's `ImageEncoderDecoder` (bound to the factory's loaded libSkiaSharp); `SkiaImageDecoder::load` also exists for standalone hosts.
- `EffectNode` is a subset of Uno's `EffectNode.cs` covering this plan's scope; every declared variant is handled by the Skia fuser. Texture/blend/composite/alpha-mask/arithmetic/lighting/noise nodes are not declared yet (no LAYT/REND item in this phase needs them).
- The fuser compiles Uno's pre-m88 SkSL verbatim and returns `None` on compile failure (m159), matching Uno's null-effect behaviour; this is the known fidelity residual listed below.
- Nine-slice `center_hollow` keeps Uno's as-written canvas-space clip of the center slice rect (Phase 1 Uno-as-written finding); the test places a 1:1 destination at the origin so the clip hollows the visible centre.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Factual correction] Fixture license is Apache-2.0, not MIT**
- **Found during:** Task 2 (copying fixtures)
- **Issue:** The plan context said the Uno SamplesApp fixtures are MIT; Uno's `License.md` at `2644c82a6f` is Apache License 2.0.
- **Fix:** `tests/assets/images/README.md` records Apache-2.0 with the upstream path and sha256 of each file, and notes the plan-text discrepancy.
- **Files modified:** `tests/assets/images/README.md`
- **Committed in:** `45db4ec`

**2. [Rule 3 - Blocking] Added `DrawingFactory::create_image_decoder`**
- **Found during:** Task 2
- **Issue:** Tests and hosts need an `ImageEncoderDecoder` handle; the plan named the trait and Skia type but no discovery path from the factory.
- **Fix:** Added `create_image_decoder(&self) -> Box<dyn ImageEncoderDecoder>` to the trait, implemented by `SkiaDrawingFactory` over its loaded library; also exposed `SkiaImageDecoder::load`.
- **Files modified:** `crates/uno-gfx/src/drawing_factory.rs`, `crates/uno-gfx-skia/src/skia_drawing_factory.rs`, `crates/uno-gfx-skia/src/skia_image_decoder.rs`
- **Verification:** `cargo test -p uno-gfx-skia --test images` (9 passed).
- **Committed in:** `8104be2`

**3. [Rule 3 - Blocking] Private Skia handles and paint helpers extended in `skia_handles.rs`**
- **Found during:** Tasks 1-3
- **Issue:** New RAII wrappers (SkData::new_with_copy, SkTypeface, SkFontMgr, SkFont, SkTextBlobBuilder, SkCodec) and paint/encode helpers are shared across the new Skia modules; `skia_handles.rs` is the existing private home for them.
- **Fix:** Added the wrappers and helpers there so every `unsafe` stays inside `uno-gfx-skia` with one Drop per handle.
- **Files modified:** `crates/uno-gfx-skia/src/skia_handles.rs`
- **Verification:** `cargo clippy -p uno-gfx -p uno-gfx-skia --all-targets -- -D warnings` and all crate tests pass.
- **Committed in:** `9946af2`, `8104be2`, `d79bec0`

**4. [Rule 1 - Test expectation] hhea sign convention and synthetic bomb header**
- **Found during:** Tasks 1-2
- **Issue:** hhea stores the ascender positive and descender negative while Skia's ascent is negative and descent positive, so the sanity comparison negates the scaled hhea values. A synthetic PNG with only an IHDR/IEND chunk is rejected by Skia at codec creation (`Decode`), so the end-to-end header-cap test uses a minimal GIF89a header claiming a 30000x30000 screen (900 Mpx, over `MAX_IMAGE_PIXELS`); `check_image_caps(70000, 70000, 1)` is also asserted directly as the behavior line specifies.
- **Fix:** Negated hhea values in `font_metrics_match_sk_font_get_metrics`; replaced `synthetic_png_header` with `synthetic_gif_header(30_000, 30_000)`.
- **Files modified:** `crates/uno-gfx-skia/tests/fonts.rs`, `crates/uno-gfx-skia/tests/images.rs`
- **Verification:** Both tests pass.
- **Committed in:** `9946af2`, `8104be2`

**5. [Rule 1 - Test expectation] DstIn semantics for `save_layer_mask` and blur fringe in the drop-shadow test**
- **Found during:** Task 3
- **Issue:** `SaveLayerMask` composites the layer with `DstIn`, so the destination keeps its own colour where the layer's alpha is present (not the layer's colour); the drop-shadow test's original-corner check saw a 2/255 blur fringe at sigma 1.
- **Fix:** Asserted DstIn's actual behaviour (`save_layer_mask_composites_destination_in`) and used an outside-the-blur transparent pixel plus an alpha threshold at the original corner.
- **Files modified:** `crates/uno-gfx-skia/tests/effects.rs`
- **Verification:** `cargo test -p uno-gfx-skia --test effects` (8 passed).
- **Committed in:** `d79bec0`

---

**Total deviations:** 5 auto-fixed (3 blocking/correction, 2 test-expectation corrections)
**Impact on plan:** No scope creep; the seam matches the planned API and every required behavior is covered by a passing test.

## TDD Gate Compliance

Plan type is `execute` (`workflow.tdd_mode` false), so the plan-level TDD gate is not active.

- **Task 1 (tracer):** tests and implementation landed together in `9946af2` (the tests referenced the new seam types, so a separate compiling RED was not possible; the tracer verification gate ran the automated `<verify>` — `cargo test -p uno-gfx-skia --test fonts && cargo xtask skia-gate` — which passed, so no human checkpoint was raised).
- **Task 2 (`tdd="true"`):** RED `45db4ec` committed the fixtures, README and `tests/images.rs` before the API existed (compile-failing RED); GREEN `8104be2` implemented the seam and all 9 tests pass.
- **Task 3 (`tdd="true"`):** RED `cf30d28` committed `tests/effects.rs` before the API existed (compile-failing RED); GREEN `d79bec0` implemented filters/shadows and all 8 tests pass.

## Known Fidelity Residuals

- **Pre-m88 SkSL effects on m159 (SPIKE-01 finding 4):** `Contrast`, `LinearTransfer`, `GammaTransfer` and `CrossFade` effects compile Uno's SkSL verbatim through `sk_runtimeeffect_make_for_shader`; Skia m158/m159 rejects it, so `create_effect_filter` returns `None` and the caller falls back to plain drawing — the same observable behaviour Uno has on the same Skia. Covered by `null_effect_pre_m88_sksl_effects_return_none`.
- **EffectNode subset:** texture/blend/composite/alpha-mask/arithmetic/lighting/white-noise nodes are not declared in this plan (no LAYT/REND requirement in this phase needs them); they arrive with the composition brush plans.
- **Non-Skia fonts:** `draw_glyph_run`/`stroke_glyph_run` draw only `SkiaFont` handles; Uno's `GlyphRunRenderer` outline fallback for foreign backends is not ported (this seam carries one Skia).

## Known Stubs

None.

## Threat Flags

None - the three threat-register items were mitigated: T-03-09 (header-first `check_image_caps` for pixels and frames before allocation, exercised by `too_large_header_is_rejected_before_allocation`), T-03-10 (null/err returns from `sk_codec_new_from_data` and `sk_fontmgr_create_from_data` become `GfxError::Decode`/`None`; `invalid_image_returns_decode_error`), T-03-11 (RAII handles with a single Drop and `// SAFETY:` comments; `unsafe` confined to `uno-gfx-skia`).

## Issues Encountered

- `libSkiaSharp` was not present in the fresh worktree; ran `pwsh -NoProfile -File tools/fetch-skia.ps1` (gitignored `.cache/nuget`), same as plan 03-03.
- Skia rejects a PNG containing only IHDR/IEND at codec creation, so the synthetic bomb-header test uses a minimal GIF89a header (see Deviation 4).

## User Setup Required

None - `tools/fetch-skia.ps1` downloads and verifies libSkiaSharp; tests locate it through `uno_skia_sys::locate_library()` (`UNO_SKIA_LIB` or `.cache/nuget`).

## Next Phase Readiness

- Plan 03-10 can install `&dyn ImageEncoderDecoder` (obtained from `SkiaDrawingFactory::create_image_decoder` or `SkiaImageDecoder::load`) and decode app-package assets into `Arc<dyn Image>` frames.
- Plan 03-13 has `FontFace::bytes()`, `FontFace::units_per_em()`, `FontFace::glyph_id()` and `Font` metrics (ascent/descent/leading/cap/x-height) for shaping and line metrics; `FontProvider::create_face` is the ms-appx font path.
- Plans 03-14/03-16 can emit `draw_glyph_run` and draw images via `draw_image`/`draw_image_nine_slice`.
- `cargo test -p uno-gfx -p uno-gfx-skia`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask skia-gate`, `cargo xtask stub-gate`, `cargo xtask core-purity` and `cargo xtask port-status --check` all exit 0.

## Self-Check: PASSED

- All created/modified files exist on disk.
- Commits `9946af2`, `45db4ec`, `8104be2`, `cf30d28`, `d79bec0` are ancestors of HEAD.
- Test listings: `fonts` lists 2 tests (`font_metrics_match_sk_font_get_metrics`, `glyph_run_draws_ink_inside_the_glyph_box`); `images` lists 9 (one per behavior plus `draw_image_and_tiled_blit_pixels`); `effects` lists 8 (including `tint_filter_paints_the_tint_color`, `color_matrix_filter_grayscales_red`, `shadow_puts_alpha_outside_source_rect_on_offset_side`, `null_effect_pre_m88_sksl_effects_return_none`).
- `ls tests/assets/images/*.{jpg,webp,gif}` (jpg/webp/gif) lists 5 fixtures; `grep -cE 'skrifa|read-fonts|ttf-parser'` over both manifests sums to 0.
