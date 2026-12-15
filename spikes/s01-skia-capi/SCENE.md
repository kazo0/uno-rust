# SPIKE-01 scene

The contract for `evidence/scene.png`. `src/main.rs` draws it through libSkiaSharp's C API;
plan 01-11 draws the same list through Uno's own `SkiaDrawingSession`/`SkiaDrawingFactory` for the
reference render. Each entry names the `IDrawingSession` (`Uno.UI.Composition.Drawing/IDrawingSession.cs`)
or `IDrawingFactory` (`IDrawingFactory.cs`) member it exercises and gives every parameter.

## Conventions

- Canvas: 1024x1024, raster, `RGBA_8888` premultiplied, no colour space. First op: `Clear(#FFFFFFFF)`.
- Grid: 8 columns x 6 rows, pitch 128. Cell `n` (1-based) has `col = (n-1) % 8`, `row = (n-1) / 8` and
  occupies the device rectangle `(col*128+8, row*128+8) - (col*128+120, row*128+120)` (112x112). The 16 px
  gap keeps antialiased and blurred edges of neighbouring cells apart (content stays at least 8 px inside).
- Harness per cell: `c = Save(); Translate(col*128+8, row*128+8); <entry>; RestoreToCount(c)`.
  All coordinates below are cell-local unless marked *device*.
- Colours are `#AARRGGBB`. Rects are `(left, top, right, bottom)`.
- Matrices: `Matrix4x4` is System.Numerics (row-vector convention, translation in `M41, M42`), written
  `[M11 M12 M13 M14; M21 ...; M41 M42 M43 M44]`. `Matrix3x2` is `[M11 M12; M21 M22; M31 M32]`.
- Paints follow `SkiaDrawingSession`: fills and strokes antialiased; strokes have butt caps and miter joins
  unless stated; images sample with `SKSamplingOptions(SKFilterMode.Linear)` (no mipmaps).
- Geometry (`IGeometry`) is built with `SKPathBuilder`, fill rule Winding unless stated. Path syntax below is SVG.

## Shared resources

- **Font F**: `assets/OpenSans-Regular.ttf` from NuGet `Uno.Fonts.OpenSans` **2.9.4** (the version Uno pins in
  `src/Directory.Packages.props`), path `lib/net7.0/Uno.Fonts.OpenSans/Fonts/OpenSans-Regular.ttf`,
  SHA-256 `6530480277da62efde047eb26e78a7e532d1cfaeec91603e68d63876b9669f0d`.
  Typeface from data (face 0). `SKFont` size 14, edging Antialias (Uno's Windows setting), subpixel on.
- **Glyph run G**: "Uno Skia 123" shaped with HarfBuzz (here `harfrust` 0.16.2; Uno uses HarfBuzzSharp) on F at
  scale 512 (Uno's `SkiaFontFace.ShapeScale`), default features, direction and script guessed from the text.
  Pixel values = font units x 14/512. Positions: `x_i = 4 + sum(advance_0..i-1) + xOffset_i`, `y_i = -yOffset_i`.
- **Texture T** (`CreateTexture(int, int, ReadOnlySpan<byte>)`): 32x32 BGRA8888 premul, quadrants of 16x16:
  top-left #FFE81123, top-right #FF107C10, bottom-left #FF0078D4, bottom-right #FFFFB900.
- **Texture N** (nine-slice source, raw pixels as T): 24x24, an 8 px border #FF5C2D91 around an 8x8 centre #FFFFB900.
- **Image I** (`IImage` for `CreateTexture(IImage)`): 32x32 BGRA8888 premul, pixel (x, y) = B 0, G `x*8`, R `255-x*8`, A 255.
- **Shadow filter D** = `CreateDropShadowFilter(dx 4, dy 4, sigmaX 3, sigmaY 3, #99000000)`.
- **Star path S**: `M56,8 L68,42 L104,42 L75,63 L86,98 L56,77 L26,98 L37,63 L8,42 L44,42 Z`.
- **Circle path C12**: circle centre (0,0) radius 12, clockwise.

## Cells

1. **SetMatrix** — `SetMatrix([0.866 0.5 0 0; -0.5 0.866 0 0; 0 0 1 0; 64 64 0 1])` (*device*: 30 degree rotation about
   device (64,64), the centre of cell 1), then `DrawRect((-32,-32,32,32), #FF0078D4)`.
2. **Concat** — `Concat([1 0 0 0; 0.3 1 0 0; 0 0 1 0; 0 0 0 1])` (skew x by 0.3 y), then `DrawRect((16,16,72,96), #FFD83B01)`.
3. **Translate** — `Translate(24, 40)`, then `DrawRect((0,0,64,32), #FF107C10)`.
4. **Scale** — `Scale(2, 1.5)`, then `DrawRect((8,8,40,48), #FF5C2D91)`.
5. **Save** — `s = Save()` (returns the count before the push); `Translate(48, 0)`; `DrawRect((0,16,48,64), #FFE81123)`;
   `Restore()`; `DrawRect((16,64,64,96), #FF0078D4)`. The run logs `s` and `SaveCount` before and after.
6. **Restore** — `Save(); Scale(4, 4); Restore();` then `DrawRect((16,16,96,96), #FF008575)` (unscaled).
7. **RestoreToCount** — `n = Save(); Save(); Translate(100, 100); Save(); RestoreToCount(n);` then `DrawRect((16,16,96,96), #FFCA5010)`.
8. **SaveLayer()** — `SaveLayer()`; `DrawRect((16,16,72,72), #800078D4)`; `DrawRect((40,40,96,96), #80E81123)`; `Restore()`.
9. **SaveLayer(IColorFilter)** — `SaveLayer(CreateColorMatrixColorFilter(GRAY))` with GRAY =
   `[0.2126 0.7152 0.0722 0 0; 0.2126 0.7152 0.0722 0 0; 0.2126 0.7152 0.0722 0 0; 0 0 0 1 0]`;
   `DrawRect((16,16,72,72), #FFE81123)`; `DrawRect((40,40,96,96), #FF0078D4)`; `Restore()`.
10. **SaveLayerMask** — `ClipRect((0,0,112,112))`; `SaveLayer()`; `DrawRect((16,16,96,96), #FF0078D4)`; `SaveLayerMask()`;
    `DrawPath(circle centre (56,56) r 36, #FF000000)`; `Restore()`; `Restore()`.
11. **SaveLayer(IEffectFilter)** — `SaveLayer(D)`; `DrawRoundedRect(rect (16,16,88,88), all radii (12,12), #FF0078D4)`; `Restore()`.
12. **ClipRect** — `ClipRect((16,16,96,96), Intersect)`; `ClipRect((40,40,72,72), Difference)`; `DrawRect((0,0,112,112), #FF0078D4)`.
13. **ClipRoundRect** — `ClipRoundRect(rect (16,16,96,96), radii TL (32,16) TR (24,24) BR (24,24) BL (8,8), Intersect)`;
    `DrawRect((0,0,112,112), #FF107C10)`.
14. **ClipPath** — `ClipPath(S, Intersect)`; `DrawRect((0,0,112,112), #FF5C2D91)`.
15. **Clear** — `ClipRect((16,16,96,96))`; `Clear(#FFFFB900)` (Clear honours the clip).
16. **DrawRect (color)** — `DrawRect((16,16,96,96), #FF0078D4)`.
17. **DrawRect (shader)** — `DrawRect((16,16,96,96), CreateLinearGradientShader(start (16,16), end (96,16),
    colors [#FF0078D4, #FFFFFFFF], positions [0, 1], Clamp, identity))`.
18. **DrawRoundedRect** — `DrawRoundedRect(rect (16,24,96,88), radii TL (24,24) TR (8,8) BR (24,12) BL (0,0), #FFD83B01)`.
19. **DrawRoundedRectBorder** — outer `rect (16,16,96,96) all radii (16,16)`, inner `rect (24,24,88,88) all radii (8,8)`, #FF0078D4.
20. **DrawPath** — `DrawPath(M16,96 L56,16 L96,96 C76,72 36,72 16,96 Z, #FF008575)`.
21. **DrawPaths** — `DrawPaths([C12 at (28,56), C12 at (56,56), C12 at (84,56)], #FFE81123)` (three instances: merged
    with `SKPathBuilder.AddPath(path, translation, Append)`).
22. **DrawGlyphRun** — `DrawGlyphRun(F, G, baselineY 60, #FF000000)`.
23. **StrokeGlyphRun** — `StrokeGlyphRun(F, G, baselineY 60, #FF0078D4, strokeWidth 0.75)`.
24. **DrawShadow** — backdrop `DrawRect((8,56,104,104), #FF202020)` (a Plus shadow over white stays white), then
    three calls, one per branch of `SkiaDrawingSession.DrawShadow`:
    `DrawShadow(rect path (16,16,48,48), #99000000, 3, 3, false)` (mask blur);
    `DrawShadow(rect path (64,16,96,48), #99000000, 0, 4, false)` (image-filter blur);
    `DrawShadow(rect path (24,64,88,96), #990078D4, 2, 5, true)` (anisotropic CTM trick, Plus blend).
25. **StrokePath** — `StrokePath(M16,88 L40,24 L64,88 L88,24, #FF5C2D91, strokeWidth 6, Round)`.
26. **DrawLine** — `DrawLine((16,16), (96,96), #FFE81123, 4)`; `DrawLine((16,96), (96,16), #FF000000, 1)`.
27. **DrawImage (opacity)** — `DrawImage(T, 16, 16, 1)`; `DrawImage(T, 56, 56, 0.5)`.
28. **DrawImage (IColorFilter)** — `DrawImage(T, 40, 40, CreateTintColorFilter(#FF107C10))`.
29. **DrawImageTiled** — `DrawImageTiled(T, (8,8,104,104), extendX Wrap, extendY Mirror, opacity 1)`.
30. **DrawImageNineSlice** — `DrawImageNineSlice(N, centerSlice (8,8,16,16), (8,8,104,56), centerHollow false)`;
    `DrawImageNineSlice(N, centerSlice (8,8,16,16), (8,64,104,104), centerHollow true)`.
    Uno's hollow branch clips out `centerSlice` (image pixels) in canvas space, so with this destination the centre
    still shows; the scene reproduces Uno as written (`SkiaDrawingSession.cs:355-372`).
    Uno's drop shadow filter (cells 11, 40) is offset(compose(blur, Modulate tint)) with no merge of the source,
    so those cells show only the shadow; that is Uno's filter as written.
31. **DrawEffectBackdrop** — backdrop: `DrawRect((16,16,96,96), #FFFFFFFF)` then six 6 px bars `DrawRect((16+12k,16,22+12k,96), #FF000000)`
    for k = 0..5; `ClipRect((32,32,80,80))`; `DrawEffectBackdrop(blur filter = SKImageFilter.CreateBlur(3, 3), opacity 0.5)`.
32. **RenderOffscreen** — `t = RenderOffscreen(48, 48, s => { s.DrawRoundedRect(rect (0,0,48,48) radii (12,12), #FF0078D4);
    s.DrawLine((8,8), (40,40), #FFFFFFFF, 3); })`; `DrawImage(t, 32, 32, 1)`. Offscreen colour type is the platform
    type (BGRA on Windows), premultiplied, cleared transparent.
33. **CreateTexture(IImage)** — `DrawImage(CreateTexture(I), 40, 40, 1)`.
34. **CreateTexture(int, int, bytes)** — `DrawImage(T, 40, 40, 1)` (T is this overload's output).
35. **CreateLinearGradientShader** — `DrawRect((16,16,96,96), CreateLinearGradientShader(start (16,16), end (56,56),
    colors [#FFE81123, #FFFFB900, #FF0078D4], positions [0, 0.5, 1], Mirror, localMatrix [1 0; 0 1; 8 0]))`.
36. **CreateRadialGradientShader** — two rects, one per branch:
    `DrawRect((8,8,104,52), CreateRadialGradientShader(center (56,30), origin (56,30), rx 40, ry 20, [#FFFFFFFF, #FF0078D4], [0, 1], Clamp, identity))`;
    `DrawRect((8,60,104,104), CreateRadialGradientShader(center (56,82), origin (44,76), rx 24, ry 24, [#FFFFB900, #FFE81123], [0, 1], Clamp, identity))`
    (offset origin: two-point conical over a colour shader).
37. **CreateTintColorFilter** — `SaveLayer(CreateTintColorFilter(#FFCA5010))`; `DrawPath(S, #FF000000)`; `Restore()`.
38. **CreateColorMatrixColorFilter** — `DrawImage(T, 40, 40, CreateColorMatrixColorFilter(GRAY))` (GRAY as in cell 9).
39. **CreateEffectFilter** — backdrop as cell 31; `f = CreateEffectFilter(ContrastEffectNode(BlurEffectNode(SourceInput, sigma 2,
    clampEdge false), contrast 0.8, clamp true), bounds (16,16,96,96))`; `ClipRect((24,24,88,88))`; `DrawEffectBackdrop(f, 1)`.
    The contrast node is Uno's SkSL runtime effect (`SkiaEffectFuser`, `uniform shader input; uniform half contrastValue;`).
    **Result on Skia m159:** `sk_runtimeeffect_make_for_shader` rejects Uno's SkSL (`name 'input' is reserved`,
    `'main' parameter must be 'float2'`, `unknown identifier 'sample'`), so `CreateEffectFilter` returns null and Uno
    paints nothing; the cell shows the unfiltered bars. SkiaSharp calls the same `sk_runtimeeffect_make_for_shader`,
    so this is Uno's pre-m88 SkSL failing, not a C-API gap (it also affects Uno's LinearTransfer, GammaTransfer and
    CrossFade effects, which use the same syntax).
40. **CreateDropShadowFilter** — `SaveLayer(CreateDropShadowFilter(dx -3, dy 5, sigmaX 2, sigmaY 4, #CC107C10))`;
    `DrawPath(S, #FFFFB900)`; `Restore()`.
41. **CreateRecording** — `r = CreateRecording()` (cull rect +/-(2147483520/4 - 1)); into r: `DrawRect((0,0,40,40), #FF0078D4)`,
    `DrawPath(circle centre (20,20) r 12, #FFFFB900)`; `rec = r.Finish()`; `Translate(16, 16); rec.Replay(this);
    Translate(40, 40); rec.Replay(this)`.
42. **BeginPresent** — software target 96x96 BGRA8888 premul, row bytes 384, initially transparent;
    `p = BeginPresent(target, damage [(0,0,96,40), (0,56,96,96)])` (two rects, so the damage clip is a path);
    `rec.Replay(p)` (the recording from cell 41); `p.DrawLine((0,0), (96,96), #FFE81123, 4)`; `p.Dispose()`;
    then `DrawImage(CreateTexture(96, 96, target pixels), 8, 8, 1)`.
43. **empty path** — `DrawPath(empty geometry, #FF000000)`; `StrokePath(empty geometry, #FF000000, 4)`;
    `DrawPaths([], #FF000000)`; marker `DrawRect((40,40,72,72), #FF107C10)`.
44. **empty glyph run** — `DrawGlyphRun(F, zero glyphs, baselineY 60, #FF000000)` and the same through
    `StrokeGlyphRun`; Uno returns early on an empty run. The C-API run also probes `sk_textblob_builder_alloc_run_pos`
    with count 0 and draws the blob only if `sk_textblob_builder_make` returns one (the run logs which). Marker
    `DrawRect((40,40,72,72), #FF107C10)`.
45. **zero-area clip** — `Save(); ClipRect((56,16,56,96)); DrawRect((0,0,112,112), #FFE81123); Restore();` (nothing
    may appear); marker `DrawRect((40,40,72,72), #FF107C10)`.

46. **CreateEffectFilter, current SkSL (C-API probe, not Uno code)** — cell 39 with the contrast rewritten as a
    colour-filter effect (`uniform half contrastValue; ... half4 main(half4 color) { return Contrast(clamp(color, 0.0, 1.0), contrastValue); }`,
    `sk_runtimeeffect_make_for_color_filter`, no children). Proves the runtime-effect route through the C API.
    Uno's session cannot produce it, so 01-11 excludes this cell from the reference comparison.

Cells 47-48 are empty.

## Not drawable through the C API

None. Every member above has a C-API route (see `src/main.rs`, module `capi`). A member that has none would be
listed here with the marker NOT-DRAWABLE and a reason.

`IDrawingFactory.SnapshotAsync`, `IDrawingSession.TotalMatrix`, `SaveCount`, `NativeSurface` and `Factory` are
not drawing operations; `SaveCount` is logged by cell 5 and `TotalMatrix` reads back through `sk_canvas_get_matrix`
in the same cell's log.
