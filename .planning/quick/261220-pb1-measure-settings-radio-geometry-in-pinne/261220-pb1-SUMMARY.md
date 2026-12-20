---
phase: quick-261220-pb1
plan: 01
status: complete
subsystem: catalog
tags: [uno-headless, radiobutton, skia, clipping]
---

# Settings radio measurements for 08-60

**The parent Grid's antialiased rounded clip accounts for the Settings indicator differences.** In a standalone SkiaSharp replay, drawing the measured paths without a clip reproduced the existing Rust indicator pixels on all four sheets. Adding one antialiased round-rect intersection at the radio bounds reproduced every Uno indicator pixel. Applying both enclosing clips also matched. A hard rounded clip produced the same differences as omitting the clip. This holds even though the circles sit clear of the rounded corners.

## Original sheets

All six buttons were Normal/Unchecked in every official capture. Neither the theme nor the text scale selects an option in the Settings page XAML. The scratch host regenerated all four 1024×720 PNGs byte for byte. All four JSON files matched after CRLF to LF normalization, including the seven font hashes, empty exclusions and seven settled storyboards.

| Sheet | Raw differences per circle without AA clip | Existing candidate vs reference, whole image, exact RGBA | Whole image with max channel delta > 4 | Replay with AA clip vs Uno, all six indicators |
| --- | ---: | ---: | ---: | ---: |
| Dark 100% | 23 | 138 | 78 | 0 |
| High Contrast 100% | 48 | 288 | 48 | 0 |
| Light 100% | 22 | 132 | 0 | 0 |
| Light 150% | 22 | 132 | 0 | 0 |

Candidate SHA-256 prefixes in table order were `8e7544e6acb1`, `c42c03a62f61`, `28c4003c2a67`, `db4391764224` from the existing `X:/src/uno-rust/target/golden-candidates` files. The policy column uses the unchanged `image-diff-policy.toml` rule. For example, at Dark (29,62) the candidate had straight RGBA (255,255,255,2) and Uno had (0,0,0,0). At (30,64) the candidate had (10,10,10,25) and Uno had (0,0,0,25). All raw differences are accounted for by the six indicator regions.

## Geometry and calls

- Scale 1 at 96 DPI in all cases. In page order the radio origins have x=24 and y=56,92,128,204,240,276 at 100%. Each is 120×32. Light 150% has y=63,100,137,221,258,295 and height 33. ThemeHighContrast grows to width 148, the others stay 120.
- The zero-thickness RootGrid has radius 4 on all corners. Two enclosing `ClipRoundRect` intersections use its full bounds. The 20-wide first column has a top-aligned 32-high Grid. OuterEllipse and CheckOuterEllipse are 20×20 at radio offset (0,6). CheckGlyph is 12×12 at (4,10). All three report Stretch/Stretch, zero margin, layout rounding off, no RenderTransform, unit scale, identity visual, shape and geometry matrices, zero sprite offset. Total matrices on the draws are translations only. At 100% outer origins are (24,62), (24,98), (24,134), (24,210), (24,246), (24,282). Light 150% outer y values are 69,106,143,227,264,301.
- For side length s, `SKPathBuilder.AddOval` takes LTRB (0.5,0.5,s−0.5,s−0.5), clockwise from the right, winding. Outer center (10,10), radius 9.5. Glyph center (6,6), radius 5.5. The backend reported NativeStroking=false. Uno gets a fill path from the original oval, then a widened stroke path from the same original with width 1, flat caps, Miter join, miter limit 10, no dash or trim, resolution scale 1. Solid paints use two antialiased Fill-style DrawPath calls in that order. The traced fill has 9 points and the stroke 34, winding with bounds (0,0,s,s). No StrokePath calls.
- Unchecked opacities in OuterEllipse, CheckOuterEllipse, CheckGlyph order were 1,0,0. Checked gave 0,1,1. Brush opacity was 1 throughout. Values below are ARGB.

| Theme | Unchecked fill / stroke | Checked outer fill / stroke | Checked glyph fill / stroke |
| --- | --- | --- | --- |
| Dark | #19000000 / #8BFFFFFF | #FF76B9ED / #FF76B9ED | #FF000000 / gradient |
| Light both | #06000000 / #72000000 | #FF005A9E / #FF005A9E | #FFFFFFFF / gradient |
| High Contrast | #FF000000 / #FFFFFFFF | #FF000000 / #FF1AEBFF | #FF1AEBFF / transparent |

The checked gradient uses an antialiased ClipPath on the widened glyph stroke followed by DrawRect over (0,0,12,12). Absolute start (0,0), end (0,3), relative ScaleY −1 about center Y 0.5 give local y′=12−y. Stop 0.33 is #23000000 in Dark and #66000000 in Light. Stop 1 is #14FFFFFF in both. In High Contrast the XAML stroke was #00FFFFFF, the composition brush and final DrawPath were #00000000.

## Checked control and verification

There are no checked Settings references. In separate disposable processes, set ThemeLight and TextScale100 IsChecked=true in OnLaidOut before existing settlement. These were the only two checked radios per sheet. Compared with the original images, 668 pixels changed per Dark or Light sheet and 472 in High Contrast. The sole parsed sidecar change was SettledStoryboards from 7 to 9. Without AA clipping each checked circle differed from its scratch Uno capture by 40 pixels in Dark, 46 in Light and 48 in High Contrast.

The standalone replay used transparent premultiplied BGRA8888, each live part's position and brush, and fresh oval paths. Compared x=[23,45) for the full height of each radio, including a one-pixel horizontal guard. One and two AA clips both gave zero differences in raw premultiplied bytes and decoded PNG RGBA for all 48 crops (24 official unchecked, 16 additional unchecked, 8 checked). The original full-sheet checks used no crops, exclusions or tolerance.

## Evidence and reproduction

1. Base `41272056`. Copied the 261220-ou5 scratch layout, global usings, fonts and response file into ignored `target/pb1`. Rebased the response paths and refreshed the capture sources and Settings.xaml from this checkout. Copied `X:/src/uno-rust/tools/oracles/uno-capture/bin/Release/net10.0/win-x64` into the scratch run directory. Verified Uno and Skia DLL hashes, Uno product revision `2644c82a6f5ab02a9693c756fb7183c38c9b3217`, SkiaSharp 4.158.1 and sidecar font hashes.
2. After existing BeforeSnapshot settlement, inspect each ellipse, Shape._shape, its transformed geometry and the underlying SKPath. After saving the untouched RenderTargetBitmap pixels, invalidate only ellipse paint for a second RenderRootVisual walk. Use Visual.ForceFallbackRetainedRendering to expose their retained commands to a forwarding IDrawingSession, then restore the switch. The wrapper sees the enclosing clips and ellipse commands. Native SKPicture records for other visuals require a SkiaDrawingSession (SkiaRenderRecord.cs), so compare only indicators on the wrapper pass. Replay the mixed records through the native session and compare the entire raw buffer. All eight native replays were exact.
3. From `target/pb1`, compile the disposable host with `dotnet 'C:/Program Files/dotnet/sdk/10.0.303/Roslyn/bincore/csc.dll' /noconfig '@args.rsp'` and run `python compare.py`. The local script launches a fresh `dotnet run/UnoCapture.dll --repo . --scene catalog --page Settings --theme dark --text-scale 1 --state normal` process per sidecar with its own theme and scale, then repeats with the checked control enabled. Compilation and all eight final comparisons passed. No Uno or Rust rebuild, WebAssembly run or implementation change.

The following source locations are relative to `X:/src/uno/src` at the pinned revision.

- `Uno.UI.FluentTheme/Resources/PriorityDefault/RadioButton_themeresources.xaml:198–202,348–377` and `Resources/Priority01/Common_themeresources_any.xaml:198–206,397–405` give the root binding, states, geometry and gradient.
- `Uno.UI/UI/Xaml/Controls/Panel/Panel.cs:40` creates a BorderVisual. `Uno.UI.Composition/Composition/Visual.skia.cs:604–615` and `BorderVisual.skia.cs:135–161,193–202,344–354` apply outer and child clips around the visual's own paint. A temporary background clip is scoped to the paint itself.
- `Uno.UI/UI/Xaml/Shapes/Shape.layout.crossruntime.cs:55–60`, `Ellipse.cs:18–34`, `Uno.UI.Composition/Composition/CompositionSpriteShape.skia.cs:92–171`, `Uno.UI.Composition.Skia/Composition/SkiaGeometrySource2D.Stroke.cs:27–64,113–149` and `Uno/Drawing/SkiaDrawingSession.cs:137–169` describe the inset, fill, widened stroke and antialiased operations.

At the Rust base, `crates/uno-element/src/ui_element.rs:1331–1339` clears the child clip for non-Border types, including Grid. `border.rs:219–220,425–426,586–596` reads Border-specific thickness and corner properties. These source observations and the isolated replay identify a shared clipping difference. This task did not test a Rust patch.
