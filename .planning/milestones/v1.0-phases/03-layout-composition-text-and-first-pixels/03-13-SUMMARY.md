---
phase: 03-layout-composition-text-and-first-pixels
plan: 13
subsystem: text
tags: [uno-text, harfrust, icu4x, unicode-bidi, fontique, font-fallback, ms-appx, shaping, bidi, segmentation, rend-03, d-08, d-09, d-10, t-03-29, t-03-30, t-03-31]

requires:
  - phase: 03
    provides: 03-05 uno-gfx Font/FontFace/FontProvider/FontFile and SkiaFont/SkiaFontFace/SkiaFontProvider over sk_font_get_metrics
  - phase: 03
    provides: 03-10 uno-imaging ms_appx::resolve and the host AssetLoader/complete_load contract
  - phase: 01
    provides: SPIKE-05 text corpus, HarfBuzz/ICU oracle.json and residual classification, ADR 0004 bidi source

provides:
  - uno-text unicode_text_shaped_text::shape (SHAPE_SCALE 512, UTF-16 clusters, advances/offsets scaled to font size) with ShapeRequest
  - uno-text unicode_text_icu: UTF-16 line/word/grapheme breaks, bidi_paragraph/bidi_paragraph_with_base levels+runs+visual, is_right_to_left_paragraph, visual_order (L2)
  - uno-text font_fallback: Uno FontFallback maps (coverage ranges, symbol ordering, CJK variant selection, candidate families)
  - uno-text font_source: FontSource::{committed, system} over fontique 0.14 with per-script fallback lists, DEFAULT_FONT_FAMILY "Segoe UI"
  - uno-text font_details/font_details_cache: FontDetails, TextLineBounds metrics, FontDetailsCache get_face/get_font/get_font_for_codepoint with caching, default chain and ms-appx fonts
  - uno-imaging asset_loader request_asset/take_asset_result generic byte requests on the one AssetLoader
  - tests/assets/package/Fonts/OpenSans-Regular.ttf

affects: [03-14, 03-16, 03-23]

actuals:
  tokens: 60503
  tasks: 3
  commits: 5
  plan_head_before: a6c8f8c53768ba2e2c229b26c2f12fc8bd5f2483
  plan_head_after: 8a810f7b2a8820a88a16c8a7cbd2e634ba88227c

tech-stack:
  added: []
  patterns:
    - "Shaping mirrors Uno's SkiaFont.Shape/ReadGlyphRun: push_utf16 -> set language/script -> guess_segment_properties -> explicit direction -> harfrust at SHAPE_SCALE 512 -> scale advances/offsets by font_size/512"
    - "Every uno-text index is a UTF-16 code-unit offset; unicode-bidi's UTF-8 char levels/runs are expanded or mapped back to UTF-16 units at the module boundary"
    - "FontSource derives per-script fontique fallback lists from Uno's codepoint coverage ranges at construction and fontique selects among the registered families"
    - "FontDetailsCache is thread-local like Uno's static class; the ms-appx request id is stored in a pending map and its completed bytes are taken on the next lookup (no core file I/O)"
    - "Generic host asset requests share the image AssetLoader: request_asset issues a Bytes pending entry, complete_load stores the result, take_asset_result collects it"

key-files:
  created:
    - crates/uno-text/src/unicode_text_shaped_text.rs
    - crates/uno-text/src/unicode_text_icu.rs
    - crates/uno-text/src/font_details.rs
    - crates/uno-text/src/font_details_cache.rs
    - crates/uno-text/src/font_fallback.rs
    - crates/uno-text/src/font_source.rs
    - crates/uno-text/tests/shaping_corpus.rs
    - crates/uno-text/tests/segmentation_corpus.rs
    - crates/uno-text/tests/fonts.rs
    - tests/assets/package/Fonts/OpenSans-Regular.ttf
  modified:
    - crates/uno-text/src/lib.rs
    - crates/uno-text/Cargo.toml
    - crates/uno-imaging/src/asset_loader.rs
    - crates/uno-imaging/src/lib.rs
    - tests/assets/package/README.md
    - Cargo.lock

key-decisions:
  - "shape() takes a ShapeRequest struct instead of seven positional arguments (clippy too_many_arguments); the fields still mirror the planned range/direction/script/language/features plus font_size"
  - "The 303 unique family lists and 3253 codepoint ranges of FontFallback.Maps.cs are ported verbatim into font_fallback.rs; FontWeightsToRawUrls is browser-only and left to Phase 10 (WASM)"
  - "Per-script fontique fallbacks are derived at FontSource construction by looking up each coverage range's script with ICU4X; Noto Sans CJK resolves to the regional family (Noto Sans SC by default) and Noto Color Emoji is appended to the Common list (Uno's maps carry no emoji range)"
  - "bidi_paragraph implements Uno's UBIDI_DEFAULT_LTR/RTL (P2-P3 with the flow direction as default); bidi_paragraph_with_base exposes explicit UBIDI_LTR/RTL levels for the UCD comparison and later line work"
  - "uno-imaging::asset_loader gained request_asset/take_asset_result so ms-appx fonts use the one installed AssetLoader without a raw-pointer callback in forbid(unsafe_code) uno-text"
  - "FontDetailsCache does not cache an ms-appx FontDetails until the font has loaded, so a lookup after completion returns the loaded font instead of the loading fallback"
  - "Font fallback for a codepoint shares one Font per resolved face family+style+size, so shaping runs do not split at every glyph (Uno _matchedFamilyCache)"
  - "uno-text added uno-skia-sys (test-only) and icu_properties (test-only; already a normal dependency) to dev-dependencies"

patterns-established:
  - "Oracle hand-scene tests compare UTF-16 offsets by converting the SPIKE-05 scalar-index oracle values through the scene text; UCD residual line lists are asserted exactly"
  - "Font tests build FontSource::committed from include_bytes! fixtures and install a recording thread-local AssetLoader for ms-appx completion tests"

requirements-completed: [REND-03]

coverage:
  - id: D1
    description: "harfrust shaping at Uno's 512 scale with UTF-16 clusters reproduces the SPIKE-05 HarfBuzz oracle 40/40 exactly and scales advances/offsets to the font size"
    requirement: REND-03
    verification:
      - kind: integration
        ref: "crates/uno-text/tests/shaping_corpus.rs#shaping_corpus_matches_harfbuzz_oracle, #shaping_scales_advances_to_font_size"
        status: pass
      - kind: other
        ref: "cargo test -p uno-text --test shaping_corpus && cargo xtask skia-gate (exit 0)"
        status: pass
    human_judgment: false
  - id: D2
    description: "ICU4X line/word/grapheme segmentation and unicode-bidi levels/visual order match the SPIKE-05 oracle and UCD 16.0 data modulo the classified Unicode-version residuals; all offsets are UTF-16 and on grapheme boundaries including unpaired surrogates"
    requirement: REND-03
    verification:
      - kind: integration
        ref: "crates/uno-text/tests/segmentation_corpus.rs (14 tests: line_breaks_match_oracle_scenes, bidi_levels_match_oracle_scenes, visual_order_matches_uno_reordering, grapheme_breaks_never_split_clusters, empty_input_returns_no_breaks_or_runs, utf16_offsets_lie_on_grapheme_boundaries, UCD residual tests)"
        status: pass
      - kind: other
        ref: "cargo test -p uno-text --test segmentation_corpus (14 passed)"
        status: pass
    human_judgment: false
  - id: D3
    description: "fontique FontSource resolves committed families, falls through the default-family chain to the first committed fallback, and picks the Noto fallback faces per script (Arabic, Devanagari, Thai, CJK, emoji) from Uno's maps"
    requirement: REND-03
    verification:
      - kind: integration
        ref: "crates/uno-text/tests/fonts.rs#committed_family_resolves_to_committed_bytes, #missing_family_falls_back_to_default_chain, #default_family_is_segoe_ui, #arabic_fallback_picks_noto_sans_arabic, #devanagari_fallback_picks_noto_sans_devanagari, #thai_fallback_picks_noto_sans_thai, #cjk_fallback_picks_noto_sans_sc, #emoji_fallback_picks_noto_color_emoji"
        status: pass
      - kind: other
        ref: "cargo build -p uno-text --features system-fonts (exit 0); cargo tree -p uno-text -e normal | grep -c 'windows v0' == 0"
        status: pass
    human_judgment: false
  - id: D4
    description: "ms-appx:///Fonts/X.ttf#Name issues one loader request for the normalized path, resolves to the loaded face after completion, caches it, and rejects traversal through the shared resolver without any load"
    requirement: REND-03
    verification:
      - kind: integration
        ref: "crates/uno-text/tests/fonts.rs#ms_appx_font_issues_one_loader_request_and_resolves, #ms_appx_font_resolves_after_completion, #ms_appx_font_traversal_is_rejected"
        status: pass
    human_judgment: false
  - id: D5
    description: "FontDetailsCache returns the same face object for repeated (family, weight, style, stretch) queries and keeps separate entries per weight"
    requirement: REND-03
    verification:
      - kind: integration
        ref: "crates/uno-text/tests/fonts.rs#cache_returns_same_face_for_repeated_queries"
        status: pass
    human_judgment: false

duration: 5 min
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [13]: Text Engine Foundations — Shaping, Segmentation/Bidi, Font Resolution Summary

**harfrust shaping at Uno's 512 scale (40/40 exact on the SPIKE-05 corpus), ICU4X/unicode-bidi segmentation and bidi with UTF-16 offsets, and a fontique font source with Uno's fallback maps and ms-appx custom fonts**

## Performance

- **Duration:** 5 min
- **Started:** 2026-12-16T22:00:00Z
- **Completed:** 2026-12-16T22:05:14Z
- **Tasks:** 3 (5 commits: 3 implementations, 2 TDD RED test commits)
- **Files modified:** 16 files (6148 insertions, 4 deletions)

## Accomplishments

- `unicode_text_shaped_text.rs` ports Uno's `UnicodeText.ShapedText.cs` shaping onto harfrust 0.16.2: UTF-16 input via `push_utf16` (clusters stay UTF-16), `guess_segment_properties` then explicit direction, `SHAPE_SCALE = 512`, and advances/offsets scaled by `font_size / SHAPE_SCALE` as `SkiaFont.ReadGlyphRun` does. `shaping_corpus.rs` diffs all 40 SPIKE-05 cases (Latin, Arabic, Devanagari, Thai, CJK, emoji including unpaired surrogates) against the HarfBuzz oracle exactly — 40/40, no tolerance.
- `unicode_text_icu.rs` ports the ICU-facing functions of `UnicodeText.ICU.cs` onto ICU4X 2.4 (line/word/grapheme segmenters in UTF-16 mode) and unicode-bidi 0.3.18 with ICU4X BidiClass data (ADR 0004): UTF-16 break offsets, `bidi_paragraph` (P2-P3 default levels, per-unit levels, visual runs, visual text), `bidi_paragraph_with_base` for explicit levels, `is_right_to_left_paragraph`, and UAX #9 L2 `visual_order`. `segmentation_corpus.rs` (14 tests) matches all 31 non-empty hand scenes for line breaks and bidi, and reproduces the SPIKE-05 residual lists exactly (90 line-break, 1 grapheme, 1 bidi Unicode-version lines).
- `font_fallback.rs` ports all four Uno `FontFallback*.cs` files: the verbatim 3253-range / 303-list coverage map, symbol-family ordering for letters and marks, `candidate_families`, and Noto CJK variant selection (`Noto Sans CJK` -> regional family, default Noto Sans SC).
- `font_source.rs` is the D-09 adapter over fontique 0.14: `FontSource::committed` (no system fonts, bytes supplied by caller), `FontSource::system` behind `system-fonts`, per-script fallback lists registered from Uno's maps, family matching and codepoint fallback, `DEFAULT_FONT_FAMILY = "Segoe UI"`.
- `font_details.rs` / `font_details_cache.rs` port `FontDetails` and `FontDetailsCache`: line height and `TextLineBounds` metrics from the backend `Font`, face/font caching (two-generation 512-entry size cache), default-family chain to the first committed fallback, per-codepoint fallback sharing one `Font` per resolved face, and `ms-appx:///Fonts/X.ttf#Name` resolution through `uno_imaging::ms_appx::resolve` and the installed `AssetLoader` (one request, completion via `complete_load`, traversal refused before any load).
- `uno-imaging`'s `asset_loader` gained `request_asset` / `take_asset_result` generic byte requests on the one host loader (completed through `complete_load`), so fonts share the image asset contract without core file I/O.
- `tests/assets/package/Fonts/OpenSans-Regular.ttf` added (byte-identical to the SPIKE-01 committed Open Sans, SHA-256 in the package README).
- All gates green: `cargo test --workspace --no-fail-fast`, `cargo build -p uno-text --features system-fonts`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask skia-gate`, `cargo xtask core-purity`, `cargo xtask stub-gate`.

## Task Commits

1. **Task 1 (tracer): harfrust shaping at Uno's 512 scale with UTF-16 clusters** - `471ad33` (feat)
2. **Task 2 RED: failing segmentation and bidi corpus diff against the SPIKE-05 oracle** - `4c82056` (test)
3. **Task 2 GREEN: ICU4X segmentation and unicode-bidi levels behind UnicodeText.ICU** - `47cdfbc` (feat)
4. **Task 3 RED: failing font resolution, fallback and ms-appx font tests** - `f1bfee2` (test)
5. **Task 3 GREEN: fontique font source with Uno fallback maps and ms-appx fonts** - `8a810f7` (feat)

**Plan metadata:** committed separately as `docs(03-13): complete ... plan`

## Files Created/Modified

- `crates/uno-text/src/unicode_text_shaped_text.rs` - `SHAPE_SCALE`, `ShapeRequest`, `ShapedRun`, `ShapingFeature`, `TextDirection`, `shape`
- `crates/uno-text/src/unicode_text_icu.rs` - `line_breaks`, `word_breaks`, `grapheme_breaks`, `is_right_to_left_paragraph`, `bidi_paragraph`, `bidi_paragraph_with_base`, `BidiParagraph`, `BidiRun`, `FlowDirection`, `visual_order`
- `crates/uno-text/src/font_fallback.rs` - `families_for_codepoint`, `candidate_families`, `is_emoji`, `select_cjk_variant`, `cjk_family`, `local_family_name`, verbatim coverage table
- `crates/uno-text/src/font_source.rs` - `DEFAULT_FONT_FAMILY`, `ResolvedFont`, `FontSource::{committed, system, match_family, match_codepoint, default_family}`
- `crates/uno-text/src/font_details.rs` - `FontDetails`, `TextLineBounds`, `line_height`, `get_text_line_bounds_metrics`
- `crates/uno-text/src/font_details_cache.rs` - `install_font_provider`, `reset_font_cache`, `get_face`, `get_font`, `get_font_for_codepoint`, thread-local cache and ms-appx pending map
- `crates/uno-text/src/lib.rs` - module wiring and re-exports
- `crates/uno-text/Cargo.toml` - `uno-skia-sys` and `icu_properties` test-only dev-dependencies
- `crates/uno-imaging/src/asset_loader.rs`, `crates/uno-imaging/src/lib.rs` - `request_asset`, `take_asset_result`, `PendingAsset::{Image, Bytes}`
- `crates/uno-text/tests/{shaping_corpus,segmentation_corpus,fonts}.rs` - 28 integration tests
- `tests/assets/package/Fonts/OpenSans-Regular.ttf`, `tests/assets/package/README.md` - test package font and provenance

## Decisions Made

- `shape()` takes a `ShapeRequest` struct (clippy `too_many_arguments`); the fields are the planned inputs plus `font_size` for the Uno `font_size / SHAPE_SCALE` scaling.
- The full Uno coverage map is ported verbatim (generated from `FontFallback.Maps.cs`) rather than a subset; `FontWeightsToRawUrls` is browser-only and deferred to Phase 10.
- Per-script fallback lists are registered with fontique at `FontSource` construction from Uno's ranges; `Noto Sans CJK` maps to the regional family (`Noto Sans SC` by default) and `Noto Color Emoji` is added to Common because Uno's maps have no emoji range.
- Bidi default paragraph level follows Uno's `UBIDI_DEFAULT_LTR/RTL` (P2-P3 with flow direction as default); explicit base levels are available for UCD conformance and line work.
- `FontDetailsCache` is thread-local like Uno's static class; `uno-imaging` gained a small generic raw-byte request path on the existing `AssetLoader` so fonts never use a raw-pointer callback inside `forbid(unsafe_code)` `uno-text`.
- `ms-appx` font faces are cached only after the bytes arrive; the loading fallback is never cached under the URI.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `uno-imaging` AssetLoader had no public request path for fonts**
- **Found during:** Task 3
- **Issue:** `AssetLoader` exposed only `install_asset_loader`/`complete_load`; `request_loader`/`issue_load` are `pub(crate)`, so `uno-text` could not issue the planned `ms-appx` font request without unsafe or file I/O.
- **Fix:** Added `request_asset(&PackagePath) -> Option<u64>` and `take_asset_result(u64)` with a `PendingAsset::{Image, Bytes}` dispatch in `complete_load`; exports updated. Existing image behaviour unchanged (39 uno-imaging tests pass).
- **Files modified:** `crates/uno-imaging/src/asset_loader.rs`, `crates/uno-imaging/src/lib.rs`
- **Verification:** `cargo test --workspace --no-fail-fast`, `cargo clippy --workspace --all-targets -- -D warnings`
- **Committed in:** `8a810f7`

**2. [Rule 1 - Lint] `shape()` argument count exceeded clippy's limit**
- **Found during:** Task 2 clippy
- **Issue:** The 8-parameter `shape(...)` failed `clippy::too_many_arguments` with `-D warnings`.
- **Fix:** Replaced the positional parameters with `ShapeRequest { range, direction, script, language, features, font_size }`; tests updated.
- **Files modified:** `crates/uno-text/src/unicode_text_shaped_text.rs`, `crates/uno-text/src/lib.rs`, `crates/uno-text/tests/shaping_corpus.rs`
- **Verification:** `cargo clippy -p uno-text --all-targets -- -D warnings` exit 0; shaping corpus still 40/40.
- **Committed in:** `47cdfbc`

**3. [Rule 1 - Test adaptation] UCD bidi comparison needs an explicit paragraph base level**
- **Found during:** Task 2
- **Issue:** `BidiCharacterTest.txt` field 1 encodes explicit LTR/RTL (`0`/`1`) as well as auto (`2`); computing P2-P3 unconditionally produced hundreds of mismatches on explicit-LTR lines starting with Arabic.
- **Fix:** Added `bidi_paragraph_with_base(text, Option<u8>, flow)` (explicit `UBIDI_LTR`/`UBIDI_RTL` vs default) and used it in the UCD test; mismatches collapsed to the single SPIKE-05 version residual (line 255).
- **Files modified:** `crates/uno-text/src/unicode_text_icu.rs`, `crates/uno-text/src/lib.rs`, `crates/uno-text/tests/segmentation_corpus.rs`
- **Verification:** `cargo test -p uno-text --test segmentation_corpus` (14 passed).
- **Committed in:** `47cdfbc`

**4. [Rule 1 - Test adaptation] Oracle indices are per Unicode scalar; the port exposes UTF-16**
- **Found during:** Task 2
- **Issue:** The SPIKE-05 oracle stores segmentation breaks and bidi levels per scalar, while the plan requires UTF-16 offsets; empty scenes report `[0]` in the oracle whereas the plan behaviour is "no breaks for empty input".
- **Fix:** Tests convert oracle scalar values to UTF-16 offsets via the scene text, skip the 6 empty scenes from the oracle comparison (asserting 31 non-empty scenes) and assert the empty-input behaviour separately; UCD expected breaks are converted the same way.
- **Files modified:** `crates/uno-text/tests/segmentation_corpus.rs`
- **Verification:** 14 passed.
- **Committed in:** `47cdfbc`

**5. [Rule 3 - Blocking] Test-only dependencies for the corpus and font tests**
- **Found during:** Tasks 1 and 2
- **Issue:** Integration tests need `uno_skia_sys::locate_library()` and ICU4X `GeneralCategory` data (for UCD unassigned filtering).
- **Fix:** Added `uno-skia-sys` and `icu_properties` under `[dev-dependencies]` of `uno-text` (both already workspace dependencies; `skia-gate` allows dev-only edges).
- **Files modified:** `crates/uno-text/Cargo.toml`
- **Verification:** `cargo xtask skia-gate` exit 0; `cargo tree -p uno-text -e normal | grep -c 'windows v0'` == 0.
- **Committed in:** `471ad33`, `4c82056`

---

**Total deviations:** 5 auto-fixed (3 blocking/test-adaptation, 1 lint, 1 dependency)
**Impact on plan:** No scope creep. The `uno-imaging` extension is additive and reuses the existing loader contract; every planned behaviour has a passing test.

## TDD Gate Compliance

Plan type is `execute` (`workflow.tdd_mode` false), so the plan-level TDD gate is not active.

- **Task 1 (tracer):** tests and implementation landed together in `471ad33` (the test referenced the new API). The tracer feedback gate re-ran the automated `<verify>` (`cargo test -p uno-text --test shaping_corpus && cargo xtask skia-gate`) — passed, so no human checkpoint was raised and execution expanded.
- **Task 2 (`tdd="true"`):** RED `4c82056` added `tests/segmentation_corpus.rs` before the module existed (compile-failing RED: unresolved `uno_text::line_breaks` etc.); GREEN `47cdfbc` implemented the ICU4X/unicode-bidi module; 14 tests pass.
- **Task 3 (`tdd="true"`):** RED `f1bfee2` added `tests/fonts.rs`, the package font and README row before the font modules existed (compile-failing RED: unresolved `uno_text::font_details_cache`, `FontSource`, `DEFAULT_FONT_FAMILY`); GREEN `8a810f7` implemented the font stack and the imaging loader extension; 12 tests pass.

## Known Fidelity Residuals

- **`.manifest` sidecar probe not ported:** `FontDetailsCache.ResolveManifestUriAsync` probes a `.manifest` package file to pick a weight/style-specific font file. The `AssetLoader` contract has no existence check and the plan's behaviours do not require it; a `ms-appx:///` family loads the named file directly.
- **`FontWeightsToRawUrls` not ported:** it is the browser Noto fetcher's URL dictionary (`FontFallback.Noto.cs`); desktop uses committed/system fonts (D-09) and WASM's fetch path is Phase 10.
- **Desktop system-font fallback selection** is fontique's, which may pick different fallback faces than Skia/DWrite `MatchCharacter` on a real desktop (RESEARCH assumption A7); golden and test runs use committed fonts only (D-08).
- **Variable-font axis positioning** remains as in 03-05 (`SkiaFontProvider::create_face` uses the file's default instance). The committed Noto Sans SC variable font shapes at its default instance, matching Uno's default typeface (SPIKE-05 `FONTS.md`); the CJK fallback test resolves it by family and bytes.

## Known Stubs

None.

## Threat Flags

None - the three threat-register items were mitigated: T-03-29 (malformed font bytes return an empty `ShapedRun` or `None` from face creation, never panic; `shape` guards out-of-range requests), T-03-30 (UTF-16 index contract tested on ZWJ, flag, combining-mark and unpaired-surrogate inputs with every break on a grapheme boundary), T-03-31 (`ms_appx_font_traversal_is_rejected` exercises raw and percent-encoded `..` and backslashes through `uno_imaging::ms_appx::resolve` with zero loader requests).

## Issues Encountered

- `libSkiaSharp` was not present in the fresh worktree; ran `pwsh -NoProfile -File tools/fetch-skia.ps1` (gitignored `.cache/nuget`), as prior plans did.
- `cargo xtask port-status --check` reports one pre-existing violation from completed plan 03-11 (`Given_Compositor.cs.json` still `awaiting:03-11`); it is unrelated to this plan and logged in `deferred-items.md`. 03-13's verification list does not include `port-status --check`; the new files pass its pin/header checks with no violations of their own.

## Next Phase Readiness

- **03-14 (UnicodeText layout):** `shape(face, text_utf16, &ShapeRequest)` produces scaled `ShapedRun`s; `line_breaks`/`word_breaks`/`grapheme_breaks`, `bidi_paragraph` (+ `bidi_paragraph_with_base`), `visual_order` and `is_right_to_left_paragraph` give UTF-16-indexed break/bidi data; `font_details_cache::{get_font, get_font_for_codepoint, get_face}` + `FontSource::committed` resolve faces/fonts with `FontDetails` metrics.
- **03-16 (TextBlock):** `install_font_source`/`with_font_source` can wrap `FontSource::committed`; `FontDetailsCache` is thread-local with `install_font_provider`/`reset_font_cache`.
- **03-23 (Win32 host):** install `FontSource::system()` (feature `system-fonts`) and an `AssetLoader` rooted at the package dir; `ms-appx` font requests use the same loader and complete through `complete_load`.
- `cargo test --workspace --no-fail-fast`, `cargo build -p uno-text --features system-fonts`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask skia-gate`, `cargo xtask core-purity`, `cargo xtask stub-gate` all exit 0.

## Self-Check: PASSED

- All created/modified files exist on disk (`crates/uno-text/src/{unicode_text_shaped_text,unicode_text_icu,font_details,font_details_cache,font_fallback,font_source}.rs`, `crates/uno-text/tests/{shaping_corpus,segmentation_corpus,fonts}.rs`, `tests/assets/package/Fonts/OpenSans-Regular.ttf`).
- Commits `471ad33`, `4c82056`, `47cdfbc`, `f1bfee2`, `8a810f7` are ancestors of HEAD (`git rev-list --count a6c8f8c..HEAD` = 5).
- Acceptance: `grep -n 'const SHAPE_SCALE'` prints one line (`512`); `shaping_corpus` asserts 40 cases and passes 2/2; `segmentation_corpus -- --list` lists `line_breaks`, `grapheme`, `bidi_levels`, `empty`, `utf16_offsets` tests (14 passed); `fonts -- --list` lists `committed`, `missing_family`, `arabic_fallback`, `ms_appx_font`, `cache`, `default_family` tests (12 passed); `cargo tree -p uno-text -e normal | grep -c 'windows v0'` == 0.
