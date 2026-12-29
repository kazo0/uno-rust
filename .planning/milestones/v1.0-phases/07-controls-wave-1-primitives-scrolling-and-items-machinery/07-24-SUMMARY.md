---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 24
subsystem: text
tags: [textblock, texthighlighter, inlineuicontainer, bidi, text-trimming, ctrl-01]

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: documents family vtable registry (07-10) and the TextBlock row queue (07-12)
provides:
  - TextHighlighter, TextHighlighterCollection and InlineUIContainer in documents::vtables()
  - TextBlock.TextHighlighters painting and the six text-highlighter rows
  - ICU-exact bidi with per-run embedding levels, paragraph direction and baseline offset
  - IsTextTrimmed / queued IsTextTrimmedChanged and Run.Segments
  - Inline.XamlRoot, InlineUIContainer rejection in TextBlock and the custom-layout shaping reset
affects: [07-22, RichTextBlock, text-editing]

actuals:
  tokens: 35394
  tasks: 3
  commits: 4
  plan_head_before: dafbc3e511523767f4ad7b8007906838a7addd27
  plan_head_after: 58e8de0a86b6f55b2be103832908fcda679022ad

tech-stack:
  added: []
  patterns:
    - "RangeSlicer-style highlight overlays in UnicodeText::draw_with_highlighters"
    - "UAX #9 explicit embedding controls to mirror ICU ubidi_setPara embeddingLevels"
    - "Queued non-routed event raise via DispatcherQueue (IsTextTrimmedChanged)"

key-files:
  created:
    - crates/uno-element/src/documents/text_highlighter.rs
    - crates/uno-element/src/documents/text_highlighter_collection.rs
    - crates/uno-element/src/documents/inline_ui_container.rs
  modified:
    - crates/uno-element/src/text_block.rs
    - crates/uno-element/src/documents/mod.rs
    - crates/uno-element/src/inline.rs
    - crates/uno-element/src/inline_collection.rs
    - crates/uno-element/src/run.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/observable_vector.rs
    - crates/uno-element/src/xaml_root.rs
    - crates/uno-text/src/unicode_text.rs
    - crates/uno-text/src/unicode_text_icu.rs
    - crates/uno-element/tests/text_block.rs
    - api/sources/overrides.json
    - api/model/uno-api.json
    - api/model/ids.lock
    - crates/uno-meta/src/generated.rs
    - bindings/c/uno.h
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock_ShapingCache.skia.cs.json

key-decisions:
  - "Added TextRangeCollection and TextHighlighterCollection via overrides.json add_type so the model resolves the types and activation-by-name works"
  - "UnicodeText resolves bidi with ICU's preset embedding levels per run (encoded as UAX #9 RLE/LRE/PDF) and P2-P3 paragraph level, verified against ICU directly"
  - "Run.FlowDirection inherits the owning TextBlock's FlowDirection when unset (Uno matches inherited properties by name)"
  - "TextBlock never mirrors its Visual for FlowDirection; it cancels any ancestor mirror (uno#21264 layered FlowDirection row)"
  - "IsTextTrimmed compares the parsed content against the layout slot, not the expanded arrange size"

patterns-established:
  - "TextHighlighters resolve brushes through the application resource lookup with WinUI yellow/black defaults"
  - "Non-routed post-layout events queue a dispatcher work item like Loaded/Unloaded"

requirements-completed: [CTRL-01]

coverage:
  - id: D1
    description: "TextBlock.TextHighlighters paints range backgrounds behind glyphs and overrides range foregrounds"
    requirement: CTRL-01
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#when_text_highlighter_default_brushes_are_overridden"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#when_text_highlighter_has_no_brushes"
        status: pass
    human_judgment: false
  - id: D2
    description: "All six text-highlighter rows (default brushes, overrides, foreground-only, background-only, transparent)"
    requirement: CTRL-01
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#when_text_highlighter_has_only_background"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#when_text_highlighter_has_only_foreground"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#when_text_highlighter_has_transparent_background"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#when_text_highlighter_has_no_brushes_dark_theme"
        status: pass
    human_judgment: false
  - id: D3
    description: "Paragraph direction, per-run FlowDirection, layered FlowDirection and justified last-line direction rows"
    requirement: CTRL-01
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#when_flow_direction_then_text_alignment_is_relative_to_it"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#when_justify_then_last_line_follows_text_direction"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#when_individual_run_has_flow_direction_set"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#when_layered_flow_direction"
        status: pass
    human_judgment: false
  - id: D4
    description: "BaselineOffset, IsTextTrimmed/IsTextTrimmedChanged (queued after layout) and Run.Segments rows"
    requirement: CTRL-01
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#when_baseline_offset_reflects_first_line"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#when_text_trimming"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#when_text_trimming_none"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#when_is_text_trimmed_changed_not_raised_during_layout"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#when_new_line_after_tab"
        status: pass
    human_judgment: false
  - id: D5
    description: "Inline.XamlRoot, InlineUIContainer rejection in TextBlock and custom-layout shaping reset"
    requirement: CTRL-01
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#when_inlines_xaml_root"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#when_inline_uicontainer_added_to_text_block_throws"
        status: pass
      - kind: unit
        ref: "crates/uno-element/src/text_block.rs#text_block::tests::when_a_custom_layout_was_set_text_is_shaped_again"
        status: pass
    human_judgment: false
  - id: D6
    description: "Highlighter ranges clamped to text length; negative/empty/out-of-range ignored (T-07-30)"
    requirement: CTRL-01
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#text_highlighter_ranges_are_clamped_and_out_of_range_ignored"
        status: pass
    human_judgment: false

duration: 18min
completed: 2026-12-19
status: complete
---

# Phase 07 Plan 24: TextBlock Feature Rows Summary

**TextBlock highlighters, ICU-exact bidi with per-run direction, baseline/trimming state, segments, inline XamlRoot and InlineUIContainer, closing all 18 Phase 7 TextBlock rows**

## Performance

- **Duration:** 18 min
- **Started:** 2026-12-19T07:06:00Z
- **Completed:** 2026-12-19T07:24:16Z
- **Tasks:** 3
- **Files modified:** 21 (3 created)

## Accomplishments
- `TextHighlighter`, `TextHighlighterCollection` and `InlineUIContainer` each have their own upstream-mapped file under `documents/` and register in `documents::vtables()` sorted by `TypeIndex` (522, 530, 1050).
- `TextBlock.TextHighlighters` paints range backgrounds behind glyphs and overrides range foregrounds; default brushes resolve from application resources with WinUI's yellow/black fallback.
- `UnicodeText` now resolves bidi exactly as ICU's `ubidi_setPara` with preset embedding levels: per-run `FlowDirection` levels, P2-P3 paragraph level, and implicit resolution (verified against ICU 77 via a direct probe and a unit test).
- `TextBlock.BaselineOffset`, `IsTextTrimmed`/queued `IsTextTrimmedChanged`, `Run.Segments`, `Inline.XamlRoot`, `InlineUIContainer` rejection in `TextBlock`, and the `CustomTextLayout` shaping-cache reset are implemented.
- All 18 rows owned by 07-24 are `ported`; `cargo xtask port-status --check --closed-phase 07-24` exits 0.

## Task Commits

1. **Task 1: Tracer — TextBlock TextHighlighters** - `bb6c008` (feat)
2. **Task 2: Remaining highlighters, direction, baseline, trimmed state and segments** - `8bb9e70` (feat)
3. **Task 3: Inline XamlRoot, InlineUIContainer and custom text layout** - `58da46a` (feat)
4. **T-07-30 range clamping test** - `58e8de0` (test)

**Plan metadata:** (docs commit below)

## Files Created/Modified
- `crates/uno-element/src/documents/text_highlighter.rs` - TextHighlighter, TextRange, internal TextRangeCollection
- `crates/uno-element/src/documents/text_highlighter_collection.rs` - TextHighlighterCollection with owner render invalidation
- `crates/uno-element/src/documents/inline_ui_container.rs` - InlineUIContainer Child hosting and measure/arrange helpers
- `crates/uno-element/src/documents/mod.rs` - family vtables (522, 530, 1050)
- `crates/uno-element/src/text_block.rs` - TextHighlighters, bidi direction plumbing, BaselineOffset, IsTextTrimmed, custom-layout seam
- `crates/uno-element/src/inline.rs` / `inline_collection.rs` - TextElement XamlRoot and InlineUIContainer validation
- `crates/uno-element/src/run.rs` - Run.FlowDirection invalidation and Run.Segments
- `crates/uno-element/src/ui_element.rs` - TextBlock FlowDirection visual-matrix cancellation
- `crates/uno-element/src/observable_vector.rs` - CollectionError::ArgumentException
- `crates/uno-element/src/xaml_root.rs` - XamlRoot PartialEq (identity)
- `crates/uno-text/src/unicode_text.rs` - TextHighlight slices, draw_with_highlighters, baseline_offset, directed runs
- `crates/uno-text/src/unicode_text_icu.rs` - bidi_paragraph_with_initial_levels
- `crates/uno-element/tests/text_block.rs` - 18 ported rows plus the range-clamping test
- `api/sources/overrides.json` + regenerated `api/model/*`, `crates/uno-meta/src/generated.rs`, `bindings/c/uno.h` - TextRangeCollection/TextHighlighterCollection add_type patches
- `tracking/upstream-tests/.../Given_TextBlock.cs.json` and `Given_TextBlock_ShapingCache.skia.cs.json` - 18 rows flipped to ported

## Decisions Made
- Encoded ICU's preset `embeddingLevels` as UAX #9 RLE/LRE/PDF controls and resolved with `unicode-bidi`, then verified the levels against ICU 77 directly.
- `Run.FlowDirection` falls back to the owning TextBlock's FlowDirection when no local value is set (Uno matches inherited properties by name).
- `IsTextTrimmed` compares parsed content against the layout slot, since an over-constrained TextBlock's ArrangeCore expands the arrange size to its unclipped desired size.
- `InlineUIContainer` exposes measure/arrange helpers; no `RichTextBlock` exists yet to consume them, so the observable TextBlock contract is the throw.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Added the two internal collection types to the API model**
- **Found during:** Task 1 (TextHighlighterCollection registration)
- **Issue:** `TextHighlighterCollection` and `TextRangeCollection` were referenced by the model but absent from `xamlom.json`, so `activate(name)` could not resolve `TextHighlighterCollection`.
- **Fix:** Appended two `add_type` patches to `api/sources/overrides.json` (citing the XamlOM declarations at 14364e6c) and regenerated `ids.lock`, `uno-api.json`, `generated.rs`, `uno.h`.
- **Files modified:** `api/sources/overrides.json`, `api/model/ids.lock`, `api/model/uno-api.json`, `crates/uno-meta/src/generated.rs`, `bindings/c/uno.h`
- **Committed in:** `bb6c008`

**2. [Rule 1 - Bug] TextBlock cancelled ancestor FlowDirection mirrors**
- **Found during:** Task 2 (`When_Layered_FlowDirection`)
- **Issue:** A `TextBlock` under a layer whose FlowDirection differs mirrored its visual matrix (M11 = -1), failing the row's `M11 == 1` assertion.
- **Fix:** `flow_direction_transform` returns identity for a TextBlock, or a compensating mirror when the ancestor chain accumulates one.
- **Files modified:** `crates/uno-element/src/ui_element.rs`
- **Committed in:** `8bb9e70`

**3. [Rule 2 - Missing Critical] IsTextTrimmed compared against the expanded arrange size**
- **Found during:** Task 2 (`When_TextTrimming`)
- **Issue:** An over-constrained TextBlock's ArrangeCore expands the arrange size to its unclipped desired width, so the trim check saw equal sizes.
- **Fix:** compare parsed content + padding against `UIElement::layout_slot`.
- **Files modified:** `crates/uno-element/src/text_block.rs`
- **Committed in:** `8bb9e70`

**4. [Rule 3 - Blocking] Iterative Span scan in InlineCollection validation**
- **Found during:** Task 3 (`deep_span_nesting_measures_iteratively`)
- **Issue:** Recursive `contains_inline_ui_container` overflowed the stack on 10,000 nested Spans.
- **Fix:** explicit stack traversal.
- **Files modified:** `crates/uno-element/src/inline_collection.rs`
- **Committed in:** `58da46a`

---

**Total deviations:** 4 auto-fixed (2 missing critical, 1 bug, 1 blocking)
**Impact on plan:** All fixes required for the queued rows and existing deep-nesting guarantees; no scope creep.

## Issues Encountered
- `textblock_inlines_matches_uno` briefly regressed until `Run.FlowDirection` was made to inherit the owning TextBlock's direction (matching Uno's name-based inheritance) rather than defaulting to LTR.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- All 07-24 rows are ported and green; `cargo test -p uno-element --test text_block`, `cargo test -p uno-text`, `cargo clippy -p uno-text -p uno-element --all-targets -- -D warnings`, `cargo xtask stub-gate` and `cargo xtask port-status --check --closed-phase 07-24` pass.
- `RichTextBlock` will consume `InlineUIContainer::measure_child`/`arrange_child` and the `CustomTextLayout` seam when ported.

## Self-Check: PASSED
