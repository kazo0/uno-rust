---
phase: 03-layout-composition-text-and-first-pixels
plan: 16
subsystem: text
tags: [text, textblock, inlines, unicode-text, font-source, oracle, golden, image-diff, rend-03, d-02, d-08, d-14, d-18, t-03-36, t-03-37]

requires:
  - phase: 03
    provides: 03-14 UnicodeText layout (measure/draw/lines, ShapingCache, text scale) and text-corpus/text-wrap-trim oracles
  - phase: 03
    provides: 03-13 shaping, ICU4X segmentation/bidi, FontSource and FontDetailsCache
  - phase: 03
    provides: 03-12 element visuals, composition_target::frame and uno-host-headless golden rendering
  - phase: 02
    provides: TextBlock object model, text-formatting inheritance family (TextFamily)

provides:
  - uno_text::{install_font_source, with_font_source, has_font_source}, text_scale_factor/set_text_scale_factor
  - uno_element::FontFamily (Media/FontFamily.cs) and TextBlock measure/arrange/record through UnicodeText
  - Inline, InlineCollection, Run, Span, Bold, Italic, Underline, LineBreak (inherited text formatting, iterative flattening, Text<->Inlines sync)
  - textblock-inlines oracle scene + JSON at 1.00/1.50; textblock_corpus/textblock_inlines/textblock_wrap_trim tests through TextBlock (49 tests)
  - text-basic goldens at 100%/150% (0 differing pixels), TextScene.cs and goldens_text.rs
  - five Uno TextBlock test inventories dispositioned

affects: [03-20 brushes (Foreground), 03-23 combined scene, phase 4 styles/theme, phase 5 input/selection, phase 7 TextBox/RichEditBox, milestone-two C# projection]

actuals:
  tokens: 46749
  tasks: 3
  commits: 4
  plan_head_before: 8f1609a57480a44d8e4f102339a4df0c30a45576
  plan_head_after: 825423b27fbd9de4dc8ad6c95c28952bf7bdf538

tech-stack:
  added: []
  patterns:
    - "Hosts install the font collection per UI thread (install_font_source) and the SkiaFontProvider; TextBlock layout runs inside with_font_source and the core never reads font files (D-18)"
    - "TextBlock keeps its UnicodeText and ShapingCache in class_data, re-parses on arrange only when the final available size differs from the measured size"
    - "Inlines are parented to the owning TextBlock/Span so Phase 2 text-formatting inheritance resolves lazily on read; the tree is flattened iteratively with an explicit stack (T-03-36)"
    - "Text and Inlines stay synchronized both ways behind a syncing_text guard: setting Text replaces Inlines with one Run; editing Inlines updates Text to the leaf concatenation"
    - "UnicodeText's paragraph base level follows the element FlowDirection (Uno hands ICU the run directions as embedding levels), and ellipsis glyphs use the element's default foreground"

key-files:
  created:
    - crates/uno-element/src/font_family.rs
    - crates/uno-element/src/inline.rs
    - crates/uno-element/src/inline_collection.rs
    - crates/uno-element/src/run.rs
    - crates/uno-element/src/span.rs
    - crates/uno-element/src/line_break.rs
    - crates/uno-element/tests/text_block.rs
    - crates/uno-host-headless/tests/goldens_text.rs
    - tools/oracles/layout-oracle/Scenes/TextBlockScenes.cs
    - tests/oracle/layout/textblock-inlines@1.00.json
    - tests/oracle/layout/textblock-inlines@1.50.json
    - tools/oracles/uno-capture/Scenes/TextScene.cs
    - tests/golden/text-basic-100.png
    - tests/golden/text-basic-100.json
    - tests/golden/text-basic-150.png
    - tests/golden/text-basic-150.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock_ICU.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock_TextScaling.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock_ShapingCache.skia.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/TextBlockTests/Given_TextBlock.cs.json
  modified:
    - crates/uno-element/src/text_block.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/border.rs
    - crates/uno-element/tests/support/mod.rs
    - crates/uno-text/src/font_source.rs
    - crates/uno-text/src/text_run_properties.rs
    - crates/uno-text/src/unicode_text.rs
    - crates/uno-text/src/lib.rs
    - crates/uno-gfx-skia/src/skia_font_provider.rs
    - crates/uno-host-headless/src/headless_host.rs
    - crates/uno-host-headless/tests/support/mod.rs
    - tools/oracles/uno-capture/UnoCapture.csproj
    - tools/oracles/uno-capture/CommittedFontProvider.cs

key-decisions:
  - "TextBlock reads the installed thread-local FontSource through with_font_source; with no source installed it lays out empty rather than opening fonts itself (D-18)"
  - "The headless host installs the committed font set (7 files, D-08) and the Skia font provider on every HeadlessHost::new (T-03-37); uno-gfx-skia gained SkiaFontProvider::load_default"
  - "UnicodeText's paragraph base level is the element's FlowDirection (LTR 0 / RTL 1) instead of P2-P3's first strong character: Uno passes the run directions to ICU as explicit embedding levels, and the oracle showed a 2 DIP width difference for RTL mixed text without it"
  - "Ellipsis clusters carry no run index and draw with UnicodeText's default foreground (TextParagraphProperties::default_foreground = the TextBlock Foreground), matching Uno's -1 run index and _defaultForeground"
  - "The uno-capture CommittedFontProvider caches fallback faces per (font, style, size) like 03-14's oracle provider fix, so Arabic/Devanagari/emoji shape as one run in the golden capture"
  - "Underline/strikethrough are drawn as merged filled rects at the font's decoration metrics before the glyphs (UnicodeText.Draw's textDecorationLines); the text-basic underline matches Uno pixel-for-pixel"
  - "TextBlock keeps the model default Null for Text (Phase 2 tree test) and treats Null as empty; setting Text always replaces Inlines with one Run"

patterns-established:
  - "Oracle text scenes through the public element use a measure_panel mirroring the oracle's TextMeasurePanel (for_each_child wired so dirty-path propagation re-measures children)"
  - "Ported upstream test names must match the tracker's CamelCase->snake_case mapping (acronyms stay whole: cjk, rtl, icu; mixed-case words split: bi_di, text_block, non_breaking)"

requirements-completed: [REND-03]

coverage:
  - id: D1
    description: "TextBlock measures through UnicodeText like Uno for the SPIKE-05 corpus, text-wrap-trim and textblock-inlines scenes at 1.00 and 1.50"
    requirement: REND-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/text_block.rs#textblock_corpus_matches_uno, #textblock_wrap_trim_matches_uno, #textblock_inlines_matches_uno"
        status: pass
      - kind: other
        ref: "cargo test -p uno-element --test text_block (49 passed)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Inline family (Run, Span, Bold, Italic, Underline, LineBreak) inherits text formatting, flattens iteratively (10,000-deep Span, T-03-36), synchronizes Text/Inlines both ways, and a Run Foreground change re-records without re-measuring"
    requirement: REND-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/text_block.rs#text_replaces_inlines, #empty_textblock_measures_zero_width_and_one_line, #run_foreground_change_records_without_remeasuring, #deep_span_nesting_measures_iteratively"
        status: pass
      - kind: other
        ref: "cargo test -p uno-element --test text_block -- --list; cargo xtask port-status --check --test-log target/test.log (exit 0)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Five Uno TextBlock test inventories (RuntimeTests Given_TextBlock, ICU, TextScaling, ShapingCache; UnitTests Given_TextBlock) captured and dispositioned with no undecided entries; code-buildable tests ported"
    requirement: REND-03
    verification:
      - kind: other
        ref: "tracking/upstream-tests/uno/.../Given_TextBlock*.json; cargo xtask port-status --check --test-log target/test.log (exit 0)"
        status: pass
    human_judgment: false
  - id: D4
    description: "text-basic golden (inlines, Span overrides, RTL, fallback, CharacterSpacing, wrapping, CharacterEllipsis, MaxLines 2, LineHeight 28, underline) matches Uno at 100% and 150% with 0 differing pixels using committed fonts only (T-03-37)"
    requirement: REND-03
    verification:
      - kind: integration
        ref: "cargo test -p uno-host-headless --test goldens_text#golden_text_basic; cargo xtask image-diff --all (text-basic-100 and -150 PASS, 0 differing)"
        status: pass
      - kind: other
        ref: "tests/golden/text-basic-{100,150}.json fonts all under spikes/ (7 committed fonts)"
        status: pass
    human_judgment: false

duration: 45 min
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [16]: TextBlock Inlines, Text Engine Wiring and Text Golden Summary

**TextBlock now measures and paints through `UnicodeText` with the full inline family, matching Uno's corpus/wrap-trim/inlines oracles at two DPIs, passing 49 element-level tests with five Uno TextBlock suites dispositioned, and rendering the `text-basic` golden at 100% and 150% with 0 differing pixels**

## Performance

- **Duration:** ~45 min
- **Completed:** 2026-12-16
- **Tasks:** 3 (4 commits: Task 2 TDD RED + GREEN)
- **Files modified:** 36 files (4626 insertions, 22 deletions; plus binary goldens)

## Accomplishments

- `TextBlock` (`text_block.rs`) parses its inline tree into `UnicodeText` runs, measures with padding and the rasterization-grid ceiling rounding, re-parses on arrange when the final size differs from the measured size, and records glyph runs translated by the padding. `Text` and `Inlines` stay synchronized both ways; property hooks invalidate measure (and render) or render only for `Foreground`. A per-element `ShapingCache` and layout are kept in class data.
- New inline types `Inline`, `InlineCollection`, `Run`, `Span`, `Bold`, `Italic`, `Underline`, `LineBreak` (plus `FontFamily`): items are parented to the owning `TextBlock`/`Span` so Phase 2's text-formatting family inherits lazily; flattening and text concatenation are iterative with an explicit stack (10,000-deep Span test, T-03-36); the collection validates inline types, rejects cycles, and invalidates the owner.
- `uno_text` gained `install_font_source`/`with_font_source`/`has_font_source`, `text_scale_factor`/`set_text_scale_factor`, `TextRunProperties::text_decorations`, decoration drawing (merged underline/strikethrough rects before glyphs), and `TextParagraphProperties::default_foreground` for ellipsis glyphs. The headless host installs the 7 committed fonts and `SkiaFontProvider` on every `HeadlessHost::new` (T-03-37); `SkiaFontProvider::load_default` was added.
- `textblock-inlines` oracle scene captured at 1.00/1.50; `tests/text_block.rs` compares the corpus (80), wrap/trim (114) and inline (10) oracle measurements through the public element, plus behaviour and translated Uno tests (49 tests total).
- `text-basic` goldens: `TextScene.cs` (inlines, Span overrides, RTL, Devanagari+emoji fallback, CharacterSpacing 50, wrapping, CharacterEllipsis, MaxLines 2, LineHeight 28, underline) captured at 100%/150%; `goldens_text.rs` renders the same tree and asserts the sidecar lists only committed fonts. Both goldens pass `image-diff --all` with 0 differing pixels (76800 and 172800 pixels).
- Five Uno TextBlock test inventories dispositioned (74 + 8 + 12 + 32 + 5 = 131 entries): 42 ported, the rest `awaiting:<later plan/phase>:<reason>` or `n/a:<reason>`.

## Task Commits

1. **Task 1 (tracer): TextBlock layout and rendering through UnicodeText** - `8b11e58` (feat)
2. **Task 2 RED: failing TextBlock inline and suite tests + textblock-inlines oracle** - `62b6b3e` (test)
3. **Task 2 GREEN: TextBlock inlines and Uno TextBlock suites** - `48e389f` (feat)
4. **Task 3: text-basic golden at 100% and 150%** - `825423b` (test)

**Plan metadata:** committed separately as `docs(03-16): complete ... plan`

## Files Created/Modified

- `crates/uno-element/src/text_block.rs` - TextBlock measure/arrange/record, Text/Inlines sync, iterative flattening, property hooks
- `crates/uno-element/src/{inline,inline_collection,run,span,line_break,font_family}.rs` - the inline family and FontFamily
- `crates/uno-element/src/{lib,activation,border}.rs` - exports, VTABLES entries, shared `brush_color`
- `crates/uno-element/tests/{text_block.rs,support/mod.rs}` - 49 tests, measure_panel and committed-font setup
- `crates/uno-text/src/{font_source,text_run_properties,unicode_text,lib}.rs` - font source install, text scale, decorations, ellipsis foreground, bidi base level
- `crates/uno-gfx-skia/src/skia_font_provider.rs` - `load_default`
- `crates/uno-host-headless/src/headless_host.rs`, `tests/{goldens_text.rs,support/mod.rs}` - committed fonts install, text-basic builder and golden test
- `tools/oracles/layout-oracle/Scenes/TextBlockScenes.cs`, `tests/oracle/layout/textblock-inlines@{1.00,1.50}.json` - inline oracle scene
- `tools/oracles/uno-capture/{Scenes/TextScene.cs,UnoCapture.csproj,CommittedFontProvider.cs}`, `tests/golden/text-basic-{100,150}.{png,json}` - golden scene, ICU data init, fallback font cache fix, goldens
- `tracking/upstream-tests/uno/.../Given_TextBlock*.json` (5 files) - TextBlock test inventories

## Decisions Made

- **Font source is thread-local and host-installed:** `with_font_source` gives TextBlock a `&mut FontSource`; with none installed the block lays out empty. The headless host installs the committed collection (D-08, T-03-37); tests install the same set.
- **RTL paragraph base level follows FlowDirection:** Uno passes run directions to ICU as explicit embedding levels, so a `FlowDirection=RightToLeft` paragraph has base level 1 even when it starts with Latin. Using P2-P3's first-strong character left the `rtl` oracle 2 DIP wide; the UnicodeText bidi call now uses `bidi_paragraph_with_base(Some(flow_level), flow_direction)`.
- **Ellipsis foreground:** Uno's ellipsis cluster has run index -1 and draws with `_defaultForeground`; `TextParagraphProperties::default_foreground` carries the TextBlock Foreground, fixing the 42/64 differing ellipsis pixels in the first golden run.
- **Capture font provider cache:** `tools/oracles/uno-capture/CommittedFontProvider.cs` now caches fallback faces like the 03-14 layout-oracle provider, so Arabic/Devanagari/emoji shape as one run in Uno's capture (without it Uno's golden split fallback glyphs and differed from the port by 2.3%).
- **Text default stays Null:** the Phase 2 `tree.rs` test pins the generated default; Null is treated as empty and setting Text always creates one Run.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Fidelity] UnicodeText paragraph base level ignored FlowDirection**
- **Found during:** Task 2 (`textblock_inlines_matches_uno` rtl case was 192 vs oracle 190)
- **Issue:** 03-14's `UnicodeText` used `bidi_paragraph` (P2-P3 first-strong) with the flow direction only as a fallback. Uno's `ParagraphBiDi.Create` passes the run directions (for a TextBlock, the element FlowDirection) as ICU embedding levels, so a RightToLeft paragraph has base level 1 even when the text starts with Latin.
- **Fix:** `unicode_text.rs` calls `bidi_paragraph_with_base(&text, Some(flow_level), paragraph.flow_direction)`.
- **Files modified:** `crates/uno-text/src/unicode_text.rs`
- **Verification:** `textblock_inlines_matches_uno`, `textblock_wrap_trim_matches_uno`, `textblock_corpus_matches_uno` and all `uno-text` tests pass; the `text-basic` RTL pixels match Uno exactly.
- **Committed in:** `48e389f`

**2. [Rule 1 - Bug] Trimming ellipsis drew in black instead of the element Foreground**
- **Found during:** Task 3 (42/64 differing pixels in the first `text-basic` diff, all at the ellipsis dots)
- **Issue:** `UnicodeText::draw` used hard-coded `0xFF000000` for clusters with no run index; Uno draws the ellipsis with `_defaultForeground` (the TextBlock's Foreground).
- **Fix:** Added `TextParagraphProperties::default_foreground` and `Layout::default_foreground`; TextBlock passes its Foreground brush color; draw uses it for run-less clusters.
- **Files modified:** `crates/uno-text/src/{text_run_properties,unicode_text}.rs`, `crates/uno-element/src/text_block.rs`
- **Verification:** `image-diff --all` reports 0 differing pixels for text-basic-100 and -150.
- **Committed in:** `825423b`

**3. [Rule 2 - Fidelity] uno-capture CommittedFontProvider split fallback shaping per glyph**
- **Found during:** Task 3 (Uno's golden showed isolated/wide Arabic and Devanagari; 2.3% differing pixels)
- **Issue:** `tools/oracles/uno-capture/CommittedFontProvider.cs` created a new `IFont` per fallback codepoint, unlike Uno's `SkiaFontProvider._matchedFamilyCache` (the same defect 03-14 fixed in the layout oracle's provider).
- **Fix:** Cached fallback fonts per `(font, weight, stretch, style, size)` in the capture provider and regenerated the goldens.
- **Files modified:** `tools/oracles/uno-capture/CommittedFontProvider.cs`, `tests/golden/text-basic-{100,150}.{png,json}`
- **Verification:** `image-diff --all` 0 differing pixels at both scales.
- **Committed in:** `825423b`

**4. [Rule 3 - Blocking] uno-capture had no ICU data for UnicodeText**
- **Found during:** Task 3 (capture threw `ArgumentNullException` in `UnicodeText.ICU.TryGetMethod`)
- **Issue:** Text scenes need `icudt.dat` embedded in the entry assembly (`IsUnoHead`) and `UnicodeText.ICU.SetDataAssembly` called from a module initializer, as 03-14 did for the layout oracle.
- **Fix:** Set `<IsUnoHead>true</IsUnoHead>` in `UnoCapture.csproj` and added the module initializer in `TextScene.cs`.
- **Files modified:** `tools/oracles/uno-capture/{UnoCapture.csproj,Scenes/TextScene.cs}`
- **Verification:** capture writes both goldens.
- **Committed in:** `825423b`

**5. [Rule 3 - Blocking] Trackers and pre-existing port-status violations**
- **Found during:** Task 2 (`cargo xtask port-status --check`)
- **Issue:** Capturing the five TextBlock inventories required temporarily normalizing pre-existing header annotations (`TextUnitNavigation.cs (hard line break helpers)`, `TextBlock.cs:1680-1708`, `FontFallback*.cs`, `minxcptypes.h (...)`), and `Given_VisualCollection.cs.json` still had `awaiting:03-15` (a completed plan) from an earlier wave.
- **Fix:** Temporarily stripped the annotations for `--capture` and restored them; re-dispositioned `When_Panel_Children_Insert_Then_ZOrder_Follows_Index` to `awaiting:03-23:combined-scene`; renamed the ported Rust tests to the tracker's snake_case mapping (acronyms kept whole).
- **Files modified:** `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_VisualCollection.cs.json`, five TextBlock trackers, `crates/uno-element/tests/text_block.rs`
- **Verification:** `cargo xtask port-status --check --test-log target/test.log` exit 0.
- **Committed in:** `48e389f`

**6. [Rule 1 - Test adaptation] Test-support panel needed `for_each_child`**
- **Found during:** Task 2 (property changes on a child of the test `measure_panel` did not re-measure)
- **Issue:** The custom test Panel vtable did not set `for_each_child`, so `UIElement::measure`'s dirty-path walk saw no children.
- **Fix:** Wired `for_each_child` on the test panel vtable and read children from `Panel::Children`.
- **Files modified:** `crates/uno-element/tests/support/mod.rs`
- **Verification:** all 49 `text_block` tests pass.
- **Committed in:** `48e389f`

### Plan notes

- Task 2's RED commit (`62b6b3e`) includes the `textblock-inlines` oracle scene/JSON because the tests reference those fixture files; the test file failed to compile on the missing inline API until the GREEN commit.
- `uno-text` was touched beyond the plan's file list for the RTL base-level fix, text decorations, and ellipsis foreground (Deviations 1 and 2); all are ported Uno `UnicodeText` behaviour.
- `crates/uno-element/tests/support/mod.rs` `slot_panel` module was preserved while adding `measure_panel`.

## TDD Gate Compliance

Plan type is `execute` (`workflow.tdd_mode` false), so the plan-level TDD gate is not active.

- **Task 1 (tracer):** tests and implementation landed together in `8b11e58`; the tracer feedback gate re-ran `cargo test -p uno-element --test text_block textblock_corpus` (passed), so execution expanded without a human checkpoint.
- **Task 2 (`tdd="true"`):** RED `62b6b3e` added the failing tests (compile-failing: unresolved `Bold`/`InlineCollection`/`Italic`/`LineBreak`/`Run`/`Span` and missing `TextBlock::inlines`); GREEN `48e389f` implemented the inline family and made all 49 tests pass.
- **Task 3:** golden test and scene landed together in `825423b` after the capture and pixel diff were iterated to 0 differing pixels.

## Known Stubs

None.

## Threat Flags

None — T-03-36 is mitigated by iterative flattening (`deep_span_nesting_measures_iteratively`, 10,000 nested Spans) and T-03-37 by the headless host installing only the committed font collection and `golden_text_basic` asserting every sidecar font file is under `spikes/`. No new network, auth, file-access or schema surface.

## Issues Encountered

- `libSkiaSharp` was not present in the fresh worktree; copied the gitignored `.cache/nuget` payload from the main checkout.
- `cargo xtask port-status --capture` fails on pre-existing header annotations (recorded by 03-15); normalized temporarily and restored (Deviation 5).
- Golden capture requires the local Uno checkout at `X:\src\uno` (`2644c82a6f`) and .NET SDK 11; CI never runs the capture.
- A temporary `git checkout`/backup dance was used to restore `crates/uno-text/src/unicode_text.rs` after a bidi-order experiment; the final file keeps the flow-direction base level and decoration drawing.

## Next Phase Readiness

- **03-20 (brushes):** TextBlock `Foreground` accepts any `SolidColorBrush` with opacity; gradient foregrounds are not yet resolved in `UnicodeText` runs.
- **03-23 (combined scene):** `text-basic` provides the text portion; `TextBlock` records through the standard `record` slot and replays in the frame snapshot.
- **Phase 4/5/7:** the remaining TextBlock suites are dispositioned against styles/binding, input/selection/highlighters/hyperlinks, and TextBox/RichEditBox.
- All gates pass: `cargo test --workspace --no-fail-fast`, `cargo xtask image-diff --all` (7 goldens, 0 failed), `cargo xtask port-status --check --test-log target/test.log`, `cargo xtask core-purity`, `cargo xtask stub-gate`, `cargo xtask skia-gate`, `cargo clippy --workspace --all-targets -- -D warnings`.

## Self-Check: PASSED

- All created files exist on disk (`inline.rs`, `inline_collection.rs`, `run.rs`, `span.rs`, `line_break.rs`, `font_family.rs`, `text_block.rs`, `goldens_text.rs`, `TextBlockScenes.cs`, `TextScene.cs`, oracle and golden JSONs/PNGs, five tracker JSONs, SUMMARY).
- Commits `8b11e58`, `62b6b3e`, `48e389f`, `825423b` are ancestors of HEAD (`git rev-list --count 8f1609a..HEAD == 4`).
- Acceptance: `textblock_corpus_matches_uno` and `textblock_inlines_matches_uno` listed; `grep -c install_font_source crates/uno-host-headless/src/headless_host.rs` == 2; `text_block -- --list` lists inlines/wrap_trim/text_replaces_inlines/empty_textblock/run_foreground tests; five trackers have no `undecided`; `image-diff --all` lists `text-basic-100` and `text-basic-150` PASS with 0 differing pixels; both sidecars list 7 fonts under `spikes/`.
