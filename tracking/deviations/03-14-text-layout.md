kind: behaviour
files: crates/uno-text/src/unicode_text.rs, crates/uno-text/tests/layout_rules.rs
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.cs:682-790, :1408-1855; winui@14364e6c src/dxaml/xcp/core/text/TextBlock/TextBlock.cpp (TextTrimming.Clip is the element clip, not a layout trim)
reason: TextTrimming.Clip has no trimming step in Uno's UnicodeText; the element's visual clip hides the overflow. The layout engine has no visual tree yet, so `UnicodeText::draw` leaves a cluster undrawn when its origin is past the finite available width, which is the observable rule the plan asks for ("Clip leaves glyphs past the edge undrawn").
evidence: crates/uno-text/tests/layout_rules.rs#clip_leaves_glyphs_past_the_edge_undrawn asserts every drawn glyph starts before x=80 and that fewer glyphs are drawn than with TextTrimming.None.

---

kind: behaviour
files: crates/uno-text/src/unicode_text_shaped_text.rs, crates/uno-gfx-skia/src/skia_font_provider.rs, crates/uno-gfx-skia/src/skia_font_face.rs, crates/uno-text/tests/corpus_metrics.rs
upstream: uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaFontProvider.cs:307-374, src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaFontFace.cs:70-84; uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.ShapedText.cs:378-398
reason: Noto Sans SC is a variable font whose fvar default instance is wght=100 (Thin); Uno positions the face on the requested weight axis (Normal = 400) before Skia draws and before HarfBuzz shapes. harfrust 0.16 and HarfBuzzSharp agree at the default instance, but at wght=400 harfrust's advances differ by 2 units at HarfBuzz's 512 shaping scale (0.0625 px at FontSize 16) on Latin glyphs. The difference does not move any committed oracle metric after TextBlock rounding; the Rust port keeps harfrust for shaping (D-17) and applies the face's VariationDesignPosition through read-fonts' instance builder.
evidence: text-corpus@1.00 and @1.50: cjk-mixed (the only case with Latin + CJK in the variable font) measures 75 / 75.333336 in both Uno and the port (crates/uno-text/tests/corpus_metrics.rs#corpus_single_line_matches_uno, 40 cases x 2 scales, 0 mismatches). Direct HarfBuzzSharp at wght=400 gives "Hello 世界" = 74.875, harfrust = 74.90625; both round to 75 and 75.333336. SPIKE-05's oracle was generated at the fvar default (wght=100), so shaping_corpus.rs now creates faces at FontWeight(100) to keep its 40/40 comparison against that evidence file.

---

kind: test
files: tools/oracles/layout-oracle/Program.cs, tools/oracles/layout-oracle/LayoutOracle.csproj, tools/oracles/layout-oracle/Scenes/TextCorpusScenes.cs
upstream: uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaFontProvider.cs:144-192, :212-226
reason: The oracle harness needed two fidelity fixes before its TextBlock numbers were usable. (1) Uno's UnicodeText calls ICU, which needs icudt.dat in the entry assembly; the oracle project now sets IsUnoHead (the Uno.icu-win buildTransitive target embeds icudt.dat) and calls UnicodeText.ICU.SetDataAssembly from a module initializer, as Uno's source-generated initializer does. (2) CommittedFontProvider.MatchCharacterAsync created a fresh IFont per codepoint while Uno's SkiaFontProvider shares one font per matched family (_matchedFamilyCache). Without sharing, every fallback character produced a distinct FontDetails and split the shaping run at each glyph, breaking Arabic joining in mixed strings (e.g. "Hello مرحبا world ..." wrapped onto three lines instead of two). The harness now caches per (font, style, size) like the real provider.
evidence: text-wrap-trim@1.00/1.50 regenerated: wrap-Wrap-None-mixed is [111, 68] (two lines) in both Uno and the port; all 57 nodes x 2 scales match in crates/uno-text/tests/corpus_metrics.rs#corpus_wrap_trim_matches_uno.

---

kind: note
files: crates/uno-text/src/unicode_text.rs, crates/uno-text/tests/corpus_metrics.rs, crates/uno-text/tests/layout_rules.rs
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.cs; src/Uno.UI/UI/Xaml/Documents/UnicodeText.ShapedText.cs
reason: Text-metric disagreements between the UnicodeText port and the Uno TextBlock oracle: none found. Every measured width and height matches exactly as f32 after applying TextBlock's measure/rounding model (MeasureOverride ceiling + FrameworkElement layout rounding/clipping).
evidence: scenes text-corpus@1.00, text-corpus@1.50 (40 cases each), text-wrap-trim@1.00, text-wrap-trim@1.50 (57 nodes each): 194 comparisons, 0 mismatches, in crates/uno-text/tests/corpus_metrics.rs#corpus_single_line_matches_uno and #corpus_wrap_trim_matches_uno. Non-oracle rules (wrapping modes, character/word ellipsis, clip, MaxLines, line stacking, bidi reorder, empty/single-char, draw) in crates/uno-text/tests/layout_rules.rs (12 tests).
