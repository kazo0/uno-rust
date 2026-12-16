---
phase: 03-layout-composition-text-and-first-pixels
plan: 14
subsystem: text
tags: [uno-text, unicode-text, layout, line-breaking, wrapping, trimming, bidi, shaping-cache, text-scaling, variable-fonts, rend-03, d-02, d-08, t-03-32, t-03-33]

requires:
  - phase: 03
    provides: 03-13 uno-text shaping (harfrust at SHAPE_SCALE 512), ICU4X line/grapheme segmentation, unicode-bidi levels/visual_order, FontSource/FontDetailsCache
  - phase: 03
    provides: 03-02 layout oracle harness (tools/oracles/layout-oracle) and committed fonts (D-08)

provides:
  - uno-text unicode_text::UnicodeText (new/with_runs, measure, draw, lines, size) porting UnicodeText.cs
  - uno-text text_run_properties::{TextRunProperties, TextParagraphProperties, TextWrapping, TextTrimming, LineStackingStrategy, TextAlignment}
  - uno-text ShapingCache bounded at Uno's 512 entries / 64K glyphs with hit/shape-operation/rejected counters
  - uno-text scale_font_size (TextScaleHelper.GetScaledFontSize)
  - uno-gfx FontFace::variation_design_position and uno-gfx-skia variable-font axis positioning (weight/width/slant/italic)
  - oracle scenes text-corpus and text-wrap-trim at 1.00 and 1.50 (57 + 40 nodes), tracking/deviations/03-14-text-layout.md
  - tests corpus_metrics.rs (194 oracle comparisons) and layout_rules.rs (15 rule tests)

affects: [03-16, 03-23]

actuals:
  tokens: 53486
  tasks: 3
  commits: 3
  plan_head_before: 41fd39c9194374df4c3e4d24a4c39af12ca430e0
  plan_head_after: 78fda09

tech-stack:
  added: []
  patterns:
    - "UnicodeText is constructed from text+runs+paragraph properties and lays out in measure(source, available, cache); draw replays the last layout's glyph runs through DrawingSession::draw_glyph_run"
    - "Every UTF-16 offset in the layout (clusters, lines, ellipsis_start) is a code-unit index; text is stored as Vec<u16>"
    - "Itemization splits shaping runs by the intersection of run, script, bidi and font-fallback breaks; bidi breaks are taken from visual runs in visual order exactly as UnicodeText.ShapedText.cs does"
    - "Variable-font instances are positioned by weight/stretch/style in SkiaFontProvider (ApplyVariableFontAxes port) and the face's VariationDesignPosition is handed to harfrust through Font::instance_builder().variations"
    - "Oracle TextBlock numbers are reproduced by applying TextBlock.MeasureOverride's pixel-ceiling rounding and FrameworkElement's clip/layout-round in the test (tests/support/mod.rs)"

key-files:
  created:
    - crates/uno-text/src/unicode_text.rs
    - crates/uno-text/src/text_run_properties.rs
    - crates/uno-text/tests/support/mod.rs
    - crates/uno-text/tests/corpus_metrics.rs
    - crates/uno-text/tests/layout_rules.rs
    - tools/oracles/layout-oracle/Scenes/TextCorpusScenes.cs
    - tests/oracle/layout/text-corpus@1.00.json
    - tests/oracle/layout/text-corpus@1.50.json
    - tests/oracle/layout/text-wrap-trim@1.00.json
    - tests/oracle/layout/text-wrap-trim@1.50.json
    - tracking/deviations/03-14-text-layout.md
  modified:
    - crates/uno-text/src/lib.rs
    - crates/uno-text/src/unicode_text_shaped_text.rs
    - crates/uno-text/tests/shaping_corpus.rs
    - crates/uno-gfx/src/font.rs
    - crates/uno-gfx-skia/src/skia_font_face.rs
    - crates/uno-gfx-skia/src/skia_font_provider.rs
    - tools/oracles/layout-oracle/Program.cs
    - tools/oracles/layout-oracle/LayoutOracle.csproj

key-decisions:
  - "Variable-font axis positioning (SkiaFontProvider.ApplyVariableFontAxes) and HarfBuzz SetVariations are applied: Noto Sans SC's fvar default is wght=100 (Thin) while Uno positions the Normal weight at wght=400, which changes Latin advances and is required to match the Uno TextBlock oracle on cjk-mixed"
  - "ShapingCache ports Uno's ShapingCache exactly: 512 entries / 64K glyphs, refuses new entries once full (no LRU eviction), and exposes hits, shape_operations, rejected, len and glyph_count for tests"
  - "UnicodeText::measure takes an optional &mut ShapingCache; itemization and shaping run per measure so a second measure at another width records cache hits and zero new shape operations"
  - "The oracle harness sets IsUnoHead (embedding icudt.dat) with a module initializer calling UnicodeText.ICU.SetDataAssembly, and CommittedFontProvider caches fallback fonts per (font, style, size) like SkiaFontProvider._matchedFamilyCache so Arabic joining is not broken per glyph"
  - "shaping_corpus.rs creates faces at FontWeight(100) to keep its 40/40 diff against the SPIKE-05 oracle, which was generated at the fvar default instance (wght=100)"

patterns-established:
  - "Oracle-backed text metrics: tests load tests/oracle/layout/<scene>@<scale>.json, lay out with UnicodeText, and apply textblock_desired(calculated, available, scale) from tests/support/mod.rs"
  - "Rule tests assert one behaviour each with explicit values (wrapping opportunities, ellipsis cuts, line stacking, bidi visual order, draw recording)"
  - "A RecordingSession test double captures draw_glyph_run(font, glyphs, positions, baseline_y, color) without any Skia type"

requirements-completed: [REND-03]

coverage:
  - id: D1
    description: "UnicodeText single-line layout matches Uno TextBlock DesiredSize for all 40 SPIKE-05 corpus strings at scales 1.00 and 1.50"
    requirement: REND-03
    verification:
      - kind: integration
        ref: "crates/uno-text/tests/corpus_metrics.rs#corpus_single_line_matches_uno"
        status: pass
      - kind: other
        ref: "cargo test -p uno-text --test corpus_metrics"
        status: pass
    human_judgment: false
  - id: D2
    description: "Wrapping, trimming, MaxLines, LineHeight/LineStackingStrategy, alignment, justification, FlowDirection and bidi line reordering match Uno TextBlock on the text-wrap-trim scene (57 nodes x 2 scales) and per-rule tests"
    requirement: REND-03
    verification:
      - kind: integration
        ref: "crates/uno-text/tests/corpus_metrics.rs#corpus_wrap_trim_matches_uno"
        status: pass
      - kind: integration
        ref: "crates/uno-text/tests/layout_rules.rs (12 rule tests: wrap, ellipsis, clip, MaxLines, line height, bidi reorder, empty, single char, draw)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Shaped-run cache reuses shaping on re-measure at a new width, re-shapes on font-size change, and stays bounded at Uno's capacity (T-03-32)"
    requirement: REND-03
    verification:
      - kind: integration
        ref: "crates/uno-text/tests/layout_rules.rs#cache_hit_on_remeasure_at_a_new_width, #cache_bounded_and_font_size_change_reshapes"
        status: pass
    human_judgment: false
  - id: D4
    description: "Text scale factor follows Uno's logarithmic formula when IsTextScaleFactorEnabled is true and leaves sizes unchanged when disabled"
    requirement: REND-03
    verification:
      - kind: integration
        ref: "crates/uno-text/tests/layout_rules.rs#text_scale_factor_scales_font_size_per_uno_formula"
        status: pass
    human_judgment: false

duration: 2h 05m
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [14]: UnicodeText Layout Summary

**Port of Uno's UnicodeText layout: itemization, shaping, ICU line breaking, wrapping, trimming, MaxLines, line height, alignment/justification, bidi reordering, bounded shaped-run cache and text scaling, matching Uno TextBlock metrics on 194 oracle measurements**

## Performance

- **Duration:** 2h 05m
- **Tasks:** 3 (3 commits)
- **Files modified:** 19 files (7957 insertions, 8 deletions)

## Accomplishments

- `unicode_text.rs` ports `UnicodeText.cs` and `UnicodeText.ShapedText.cs`: itemization by script (`uscript_getScript` semantics via ICU4X Script), font fallback (symbols font first, then per-codepoint fallback, Common/Inherited continuation rule), bidi from 03-13 with Uno's visual-run break order, shaping through 03-13 `shape`, cluster construction with character spacing, the full line-breaking loop (Wrap mid-chunk fallback, WrapWholeWords, NoWrap), justification, trimming with U+2026 ellipsis (CharacterEllipsis on cluster boundaries, WordEllipsis on ICU opportunities, whitespace folded into the trimmed tail), MaxLines and available-height early termination, LineHeight with MaxHeight/BlockLineHeight/BaselineToBaseline, per-line bidi visual reordering with L1 trailing-whitespace reset, the prefix-summed line table, and `draw` emitting `DrawingSession::draw_glyph_run` per cluster with run foreground colors. No Skia type is named.
- `text_run_properties.rs` ports `TextRunProperties`, `TextParagraphProperties` and the layout enums (TextWrapping, TextTrimming, LineStackingStrategy, TextAlignment); `scale_font_size` ports `TextScaleHelper.GetScaledFontSize`.
- `ShapingCache` ports Uno's cache key (text, font face/size, direction, script, features, language) and bounds (512 entries / 64K glyphs, refuse when full) with hit/shape-operation/rejected counters (T-03-32).
- Oracle scenes `text-corpus` (40 TextBlocks, FontSize 16, NoWrap) and `text-wrap-trim` (57 TextBlocks at width 120: 3 strings x 3 wrapping x 4 trimming, MaxLines 2, LineHeight 24 x 2 strategies, Center/Right/Justify, RightToLeft flow) at scales 1.00 and 1.50. `corpus_metrics.rs` compares all 194 DesiredSize pairs: 0 mismatches, exact f32 after the TextBlock measure/rounding model.
- `layout_rules.rs` adds 15 tests covering every non-oracle behaviour line (wrap opportunities, WrapWholeWords, NoWrap, CharacterEllipsis grapheme cut + U+2026 in the same font, WordEllipsis word boundary, Clip, MaxLines, BlockLineHeight/MaxHeight, RTL reorder using 03-13 bidi levels, empty/single-char, draw colors, cache hit/bound, text scale).
- `tracking/deviations/03-14-text-layout.md` records that no text-metric disagreements were found and documents the two harness/provider fidelity fixes and the variable-font shaping note.
- Gates: `cargo test -p uno-text` (45 tests), `cargo clippy -p uno-text -p uno-gfx -p uno-gfx-skia --all-targets -- -D warnings`, `cargo xtask core-purity`, `cargo xtask stub-gate` all exit 0.

## Task Commits

1. **Task 1 (tracer): UnicodeText single-line layout matching Uno corpus metrics** - `33b7f65` (feat)
2. **Task 2: Wrapping, trimming, MaxLines and line height in UnicodeText** - `d0742a5` (feat)
3. **Task 3: Shaped-run cache and text scale factor** - `78fda09` (feat)

**Plan metadata:** committed separately as `docs(03-14): complete ... plan`

## Files Created/Modified

- `crates/uno-text/src/unicode_text.rs` - `UnicodeText`, `ShapingCache`, `TextLineInfo`, `scale_font_size`, layout engine
- `crates/uno-text/src/text_run_properties.rs` - run/paragraph inputs and layout enums
- `crates/uno-text/src/unicode_text_shaped_text.rs` - `shape()` applies the face's variable-font coordinates via `Font::instance_builder().variations`
- `crates/uno-text/src/lib.rs` - module wiring and re-exports
- `crates/uno-gfx/src/font.rs` - `FontFace::variation_design_position` (default empty)
- `crates/uno-gfx-skia/src/skia_font_face.rs`, `skia_font_provider.rs` - `ApplyVariableFontAxes` port (weight/width/slant/italic axes)
- `crates/uno-text/tests/support/mod.rs` - committed font source, oracle JSON loader, TextBlock measure/rounding model
- `crates/uno-text/tests/corpus_metrics.rs` - 194 oracle comparisons (`corpus_single_line_matches_uno`, `corpus_wrap_trim_matches_uno`)
- `crates/uno-text/tests/layout_rules.rs` - 15 rule tests + RecordingSession
- `crates/uno-text/tests/shaping_corpus.rs` - face weight set to the SPIKE oracle's default instance (wght=100)
- `tools/oracles/layout-oracle/Scenes/TextCorpusScenes.cs` - `text-corpus` and `text-wrap-trim` scenes, TextMeasurePanel, ICU module initializer
- `tools/oracles/layout-oracle/LayoutOracle.csproj`, `Program.cs` - IsUnoHead for icudt.dat; CommittedFontProvider fallback font cache
- `tests/oracle/layout/text-corpus@{1.00,1.50}.json`, `text-wrap-trim@{1.00,1.50}.json`
- `tracking/deviations/03-14-text-layout.md`

## Decisions Made

- Ported Uno's `UnicodeText` directly onto 03-13 primitives; Parley is not used (D-17).
- Applied variable-font axis positioning (weight/stretch/style) to Skia faces and harfrust shaping: Uno's TextBlock at Normal weight shapes Noto Sans SC at wght=400, while the font's fvar default is wght=100 (Thin). Without this, cjk-mixed measured 73 instead of the oracle's 75 at 1.00.
- Kept Uno's visual-order bidi-break list for the shaping-run walker even though it is not sorted by end; it is what Uno runs and it determines mixed-script run directions (e.g. the second Arabic run in a Latin paragraph).
- Bounded `ShapingCache` exactly as Uno does (refuse additions once 512 entries or 64K glyphs are reached) rather than inventing LRU eviction; `rejected` is the eviction-side counter.
- `TextTrimming.Clip` is enforced in `draw` by skipping clusters that start past the finite available width (the element-level clip does not exist in the engine yet).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Fidelity] Variable-font axes were not applied (03-13 residual)**
- **Found during:** Task 1 (cjk-mixed differed from the Uno oracle: 73 vs 75)
- **Issue:** Uno's `SkiaFontProvider.ApplyVariableFontAxes` positions variable faces on weight/width/slant/italic axes and `SkiaFontFace.SetVariations` hands those coordinates to HarfBuzz; the Rust `SkiaFontProvider::create_face` used the file's default instance (Noto Sans SC fvar default is wght=100), so Skia metrics/draw and shaping were Thin instead of Normal.
- **Fix:** Added `FontFace::variation_design_position`, applied axes in `SkiaFontProvider::create_face` (port of `ApplyVariableFontAxes`), and passed the face's coordinates to harfrust via `instance_builder().variations`. Updated `shaping_corpus.rs` to create faces at weight 100 so its 40/40 diff against the SPIKE-05 oracle (generated at the fvar default) still holds.
- **Files modified:** `crates/uno-gfx/src/font.rs`, `crates/uno-gfx-skia/src/skia_font_face.rs`, `crates/uno-gfx-skia/src/skia_font_provider.rs`, `crates/uno-text/src/unicode_text_shaped_text.rs`, `crates/uno-text/tests/shaping_corpus.rs`
- **Verification:** `corpus_single_line_matches_uno` 80/80, `shaping_corpus` 2/2.
- **Committed in:** `33b7f65`

**2. [Rule 3 - Blocking] Oracle headless host had no ICU data**
- **Found during:** Task 1 (first text-corpus oracle run threw `ArgumentNullException` in `UnicodeText.ICU.TryGetMethod`)
- **Issue:** Uno's UnicodeText needs `icudt.dat` embedded in the entry assembly (`IsUnoHead`); the oracle project did not set it and had no module initializer calling `UnicodeText.ICU.SetDataAssembly`.
- **Fix:** Set `<IsUnoHead>true</IsUnoHead>` in `LayoutOracle.csproj` (the `Uno.icu-win` buildTransitive target embeds `icudt.dat`) and added a module initializer in `TextCorpusScenes.cs`.
- **Files modified:** `tools/oracles/layout-oracle/LayoutOracle.csproj`, `tools/oracles/layout-oracle/Scenes/TextCorpusScenes.cs`
- **Verification:** oracle writes `text-corpus@1.00.json` and `text-wrap-trim@1.00.json`.
- **Committed in:** `33b7f65` (csproj/initializer), scene file

**3. [Rule 2 - Oracle fidelity] CommittedFontProvider split fallback shaping per glyph**
- **Found during:** Task 2 (mixed Arabic wrap-trim oracle had 3 lines where the port had 2; Uno's parsed clusters showed nominal Arabic glyphs per character)
- **Issue:** The oracle's `CommittedFontProvider.MatchCharacterAsync` created a new `IFont` per codepoint, while Uno's `SkiaFontProvider` shares one font per matched family (`_matchedFamilyCache`). Each new instance made `FontDetails` unequal and split the shaping run at every fallback glyph, breaking Arabic joining.
- **Fix:** Cached fallback fonts per `(font, weight, stretch, style, size)` in `CommittedFontProvider`, matching the real provider; regenerated the wrap-trim oracle JSONs (mixed now wraps to two lines like the port and like real Uno).
- **Files modified:** `tools/oracles/layout-oracle/Program.cs`, `tests/oracle/layout/text-wrap-trim@*.json`
- **Verification:** `corpus_wrap_trim_matches_uno` 114/114.
- **Committed in:** `d0742a5`

**4. [Rule 1 - Test adaptation] Task 2 tests were written after the layout port landed in Task 1**
- **Found during:** Task 2 (tdd="true")
- **Issue:** The single-line tracer ported the whole `UnicodeText` constructor, so Task 2's multi-line rules were already implemented when its tests were written; a compile-failing RED commit was not possible without reverting committed code.
- **Fix:** Added `corpus_wrap_trim_matches_uno` and `layout_rules.rs` first, then fixed the two real mismatches they exposed (visual-order bidi breaks, oracle fallback cache) and committed tests+fixes together.
- **Verification:** `cargo test -p uno-text --test corpus_metrics` (2 passed), `cargo test -p uno-text --test layout_rules` (12 passed at that commit).
- **Committed in:** `d0742a5`

---

**Total deviations:** 4 auto-fixed (2 fidelity/oracle, 1 blocking, 1 test adaptation)
**Impact on plan:** No scope creep; the variable-font and oracle-cache fixes correct real fidelity gaps discovered by the plan's own criterion-2 oracle comparison. `uno-gfx` and `uno-gfx-skia` gained one trait method and the axis positioning port.

## TDD Gate Compliance

Plan type is `execute` (`workflow.tdd_mode` false), so the plan-level TDD gate is not active.

- **Task 1 (tracer):** tests and implementation landed together in `33b7f65`; the tracer feedback gate re-ran `cargo test -p uno-text --test corpus_metrics corpus_single_line` (passed), so execution expanded without a human checkpoint.
- **Task 2 (`tdd="true"`):** no RED commit was possible because the layout constructor landed in Task 1; tests and the fixes they exposed landed in `d0742a5` (see Deviation 4).
- **Task 3 (`tdd="true"`):** the cache and text-scale implementation landed in Task 1; Task 3 added the cache/text-scale tests and clippy fixes in `78fda09` (15 layout_rules tests pass).

## Known Stubs

None.

## Threat Flags

None - T-03-32 is mitigated by the bounded cache (`cache_bounded_and_font_size_change_reshapes` asserts entries <= 512, glyphs <= 64K, rejected > 0). T-03-33 (quadratic re-shaping during trimming on long lines) is accepted per the plan: Uno's algorithm is ported as-is for fidelity.

## Issues Encountered

- `libSkiaSharp` was not present in the fresh worktree; ran `pwsh -NoProfile -File tools/fetch-skia.ps1` (gitignored `.cache/nuget`), as prior plans did.
- The oracle's `run.ps1 -Scales 1.00,1.50` passes a single comma-joined string to `--scale`; ran the oracle once per scale instead (the scene files required are 1.00 and 1.50).
- Uno's mixed-script shaping depends on `_bidiBreaks` being in visual-run order; verified against Uno's parsed `UnicodeText` clusters during debugging.

## Next Phase Readiness

- **03-16 (TextBlock):** `UnicodeText::new(text_utf16, TextRunProperties, TextParagraphProperties)` + `measure(source, available, cache)` + `draw(session, origin)` and `lines()`/`size()` are ready; TextBlock must resolve `FontFamily`/`FontSize`/`FontWeight` into `TextRunProperties` and apply the TextBlock measure/rounding model (mirrored in `tests/support/mod.rs#textblock_desired`).
- **03-23 (Win32 host):** install `FontSource::system()` (feature `system-fonts`) and an `AssetLoader`; text scaling is driven by `TextParagraphProperties::text_scale_factor`.
- `cargo test -p uno-text`, `cargo clippy -p uno-text -p uno-gfx -p uno-gfx-skia --all-targets -- -D warnings`, `cargo xtask core-purity`, `cargo xtask stub-gate` all exit 0.

## Self-Check: PASSED

- All created files exist on disk (`crates/uno-text/src/{unicode_text,text_run_properties}.rs`, `crates/uno-text/tests/{support/mod,corpus_metrics,layout_rules}.rs`, oracle scenes and JSONs, `tracking/deviations/03-14-text-layout.md`).
- Commits `33b7f65`, `d0742a5`, `78fda09` are ancestors of HEAD (`git rev-list --count 41fd39c..HEAD` = 3 before the metadata commit).
- Acceptance: `ls tests/oracle/layout/text-corpus@*.json | wc -l` == 2 and `text-wrap-trim@*.json` == 2; `corpus_single_line_matches_uno` compares 80 measurements; `layout_rules -- --list` lists `wrap_whole_words`, `character_ellipsis`, `word_ellipsis`, `clip`, `max_lines`, `block_line_height`, `rtl_reorder`, `empty_text`, `single_char`, `cache_hit`, `cache_bounded`, `text_scale_factor`; `tracking/deviations/03-14-text-layout.md` exists.
