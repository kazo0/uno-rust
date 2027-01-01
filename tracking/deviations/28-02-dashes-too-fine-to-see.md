kind: behaviour
files: crates/uno-gfx-skia/src/skia_geometry_factory.rs
upstream: uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/SkiaGeometrySource2D.Stroke.cs
reason: Uno gives every dash pattern to Skia. Filling dashes that are much finer than a pixel takes Skia many seconds for each frame when the line is thick, and above 1,000,000 dashes Skia makes none, so a line with flat dash caps is gone. The port draws a solid line, as if there were no dash array, when the dashes and gaps of the pattern are on average shorter than a thousandth of the thickness. With flat dash caps such a line was half transparent before.
evidence: crates/uno-gfx-skia/tests/dashes.rs dashes_too_fine_to_see_give_a_solid_line
