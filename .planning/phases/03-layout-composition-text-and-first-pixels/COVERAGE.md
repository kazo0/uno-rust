# API Coverage — libSkiaSharp C API (mono/skia `include/c`, SkiaSharp 4.159.0) behind `uno-gfx`

> Full coverage by default. Opt-outs are explicit, reasoned decisions. Capability surface = the drawing operations Uno's backend-neutral seam (`Uno.UI.Composition.Drawing`) issues, which SPIKE-01 proved drawable through the C API.

| capability | decision | reason |
|---|---|---|
| raster surface + read pixels + PNG encode | INTEGRATE | 03-03 |
| picture recording / replay (`sk_picture_recorder`, `sk_canvas_draw_picture`) | INTEGRATE | 03-03 |
| canvas matrix, save/restore, save layer | INTEGRATE | 03-03 |
| clip rect / round rect / path | INTEGRATE | 03-03 |
| rect, rounded rect, rounded border, path fill and stroke, line | INTEGRATE | 03-03 |
| stroke styles (caps, joins, miter, dash) | INTEGRATE | 03-03 |
| linear and radial gradient shaders | INTEGRATE | 03-03 |
| path builder and geometry ops | INTEGRATE | 03-03 |
| typeface from data, sk_font metrics, text blob glyph runs | INTEGRATE | 03-05 |
| sk_codec decode (PNG, JPEG, WebP, GIF frames) | INTEGRATE | 03-05 |
| draw image, tiled image, nine-slice | INTEGRATE | 03-05 |
| drop shadow, tint and color-matrix color filters, image filters, runtime effects | INTEGRATE | 03-05 (m159-failing SkSL effects keep Uno's null-effect behaviour) |
| Ganesh GL direct context + framebuffer surface | INTEGRATE | 03-11 |
| Vulkan context | OPT-OUT | deferred by D-05; APP-03 remainder for a later host plan |
| Metal, Direct3D and WebGPU contexts | OPT-OUT | not this phase's platform (Skia Desktop on Win32 first; other GPUs follow the platform order) |
| backdrop effects (`DrawEffectBackdrop`) | OPT-OUT | no Phase 3 requirement uses acrylic/backdrop; lands with the control that needs it |
| Skottie (Lottie) and SVG renderers | OPT-OUT | not in Phase 3 requirements; STACK.md "What NOT to use" for size |
| SkParagraph / textlayout, PDF | OPT-OUT | explicitly excluded by STACK.md; text is the UnicodeText port (D-17) |
