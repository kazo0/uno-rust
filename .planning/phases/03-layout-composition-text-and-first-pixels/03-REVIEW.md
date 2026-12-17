---
phase: 03-layout-composition-text-and-first-pixels
reviewed: 2026-12-17T04:10:16Z
depth: standard
review_kind: incremental
diff_base: eab8bb30240d00a99a38c2d5ba49558725fffb42
files_reviewed: 12
files_reviewed_list:
  - crates/uno-composition/src/composition_object.rs
  - crates/uno-composition/src/shape_visual.rs
  - crates/uno-composition/tests/damage.rs
  - crates/uno-element/src/grid.rs
  - crates/uno-element/tests/panels_grid.rs
  - crates/uno-element/tests/text_block.rs
  - crates/uno-text/src/unicode_text.rs
  - crates/uno-text/src/unicode_text_icu.rs
  - crates/uno-text/tests/layout_rules.rs
  - tools/oracles/layout-oracle/Scenes/TextBlockScenes.cs
  - tracking/deviations/03-24-bidi-breaks-fallback.md
  - tracking/deviations/03-25-grid-invalidate-definitions.md
findings:
  critical: 0
  warning: 1
  info: 5
  total: 6
  necessity: 1
status: issues_found
---

# Phase 03: Code Review Report (incremental)

**Reviewed:** 2026-12-17T04:10:16Z
**Depth:** standard
**Files Reviewed:** 12
**Status:** issues_found

> **Incremental review.** Scope is `git diff eab8bb3..HEAD` for the 12 files above: gap-closure plans 03-24 (multi-paragraph bidi and the `bidi_breaks` fallback), 03-25 (Grid `invalidate_definitions` always invalidates measure), and 03-26 (ShapeCollection registers the visual as the shape's dependent; remove and clear unregister it). This report replaces the previous findings **only for these files**. The earlier full-phase review (177 files) is in git history at `eab8bb3`.

## Summary

- **03-25 (Grid):** correct. The flag is set and measure is invalidated on every call. The callers (`grid.rs:158`, `grid_definitions.rs:177`, `grid_definitions.rs:417`) are property and collection change hooks. None of them runs inside measure, because `ensure_definition_structure` builds its default collections without an owning Grid. So the change cannot cause a re-measure loop. Both regression tests cover the stuck-flag path. No findings.
- **03-26 (ShapeCollection):** correct. The dependency direction is now right (shape to visual). `remove_dependent` is identity-scoped, so a shape shared between two ShapeVisuals keeps its other registration. The removal test keeps `scene.shape` alive, so the weak-ref sweep cannot make it pass by accident. One related gap remains outside the diff (IN-01).
- **03-24 (bidi):** the out-of-bounds panic is gone, and the fallback cannot be reached: the visual-first run of the last paragraph always ends at `text.len()`, which ends the walker. However, the run order across paragraphs is not what ICU produces for RTL paragraphs (WR-01). The new oracle scene only compares desired sizes, which do not depend on shaping direction, so the tests cannot catch this.

## Warnings

### WR-01: Multi-paragraph visual runs keep paragraphs in logical order; ICU reorders the whole text as one line

**File:** `crates/uno-text/src/unicode_text_icu.rs:182-198` (consumed at `crates/uno-text/src/unicode_text.rs:1602-1618`)
**Issue:** The new loop reorders each paragraph separately and joins them in logical order ("paragraphs stay in logical order"). The doc comment says this ports `ubidi_countRuns`/`ubidi_getVisualRun`. ICU, however, reorders all paragraphs as a single line unless `ubidi_orderParagraphsLTR(true)` is set, and Uno does not set it (`UnicodeText.ShapedText.cs:620`, `UnicodeText.ICU.cs:294`). Rule L1 gives each paragraph separator its paragraph's level. For RTL paragraphs, L2 then reverses across the separators, so ICU's visual runs list the later paragraph first. ICU's documentation for `orderParagraphsLTR` describes this: without it, "successive paragraphs" do not progress left to right when the level is odd.

This matters because `unicode_text.rs:1602-1604` deliberately consumes `bidi_breaks` "in visual order exactly", to stay bug-compatible with Uno's `ShapingRunEnumerator`. The direction for each shaping segment comes from whichever bidi entry is current. Example: `"ab\ncd"` with an RTL TextBlock.
- ICU order: `[(5,L),(3,R),(2,L)]`. "ab" is shaped LTR.
- Port order: `[(3,R),(2,L),(5,L)]`. "ab" is shaped RTL, so its glyph order is reversed compared with Uno.

Advances still add up to the same width, so `textblock_multiparagraph_matches_uno` (desired sizes only) and `multi_paragraph_non_ascii_measures_and_draws` (glyph counts only) both pass either way. This is a fidelity defect against the project's core value, and no deviation file records it (03-24 covers only the fallback).

This rests on ICU's documented semantics. It has not been run against ICU here, so confirm it against the oracle before fixing.
**Fix:** Build the runs the way ICU does, from one line-level reorder over the whole text. The crate already has the helper:
```rust
// levels: per-UTF-16 unit, with L1 already applied by unicode-bidi (separators at para level)
let order = visual_order(&levels);               // unicode_text_icu.rs:214
// walk `order`, splitting where the level changes or the logical index stops being contiguous,
// and emit a BidiRun { logical_start, length, level } for each maximal run
```
Alternatively, keep the per-paragraph order but record it as a deviation, and add an oracle check that sees direction, such as glyph-run x positions for `inlines_rtl` or a `"ab\ncd"` RTL scene.

## Info

### IN-01: Replacing a shape's brush or geometry (and a visual's brush or clip) never unregisters the old dependency

**File:** `crates/uno-composition/src/composition_shape.rs:718-727, 749-757, 780-788`; `crates/uno-composition/src/sprite_visual.rs:75`; `crates/uno-composition/src/visual.rs:324, 359`
**Issue:** This code is outside the diff. 03-26 adds `remove_dependent` (uno `RemoveContext`) for shapes only. The setters still `drop(old)` without unregistering. If the replaced brush or geometry is shared and stays alive, each later change to it marks the shape and visual dirty again and re-records and damages them. That is the same class of over-invalidation that `when_shape_is_removed_then_its_changes_do_not_dirty_the_visual` now forbids for shapes. Uno's setters call `RemoveContext` on the old value.
**Fix:** Before `drop(old)`, if `old` is `Some(Some(obj))` and the value changed, call `obj.remove_dependent(&self.shape.object)`. Do the same in the sprite-visual brush and visual clip setters.

### IN-02: Comment on `para_level` is misleading, and `bidi_paragraph` (`None` base) forces the first-strong level onto every paragraph

**File:** `crates/uno-text/src/unicode_text_icu.rs:151-156, 201-202`
**Issue:** The comment says "With an explicit base level every paragraph shares the first one's level". But `level` is always passed explicitly as `Some(level)`, including the `None` path, which computes P2-P3 over the whole text. ICU's `UBIDI_DEFAULT_*` resolves each paragraph's level on its own. So `bidi_paragraph(["a\nب"], LTR)` gives paragraph 2 level 0 here and level 1 in ICU. Only tests call this API (`segmentation_corpus.rs`, `layout_rules.rs:645`), so production is not affected. The new `bidi_runs_cover_every_paragraph` test checks coverage only, not levels.
**Fix:** Pass `None` to `BidiInfo` when `base_level` is `None`, so each paragraph gets its own level. Or reword the comment to state that the whole-text level is forced.

### IN-03: Impossible-state guard — `paragraphs.first().map_or(level, …)`

**File:** `crates/uno-text/src/unicode_text_icu.rs:202`
**Category:** necessity
**Issue:** The empty-text case returns early at line 140, and unicode-bidi always produces at least one paragraph for non-empty input. So the `level` fallback never runs. This rests on a library invariant, so it is a judgment call.
**Fix:** Use `info.paragraphs[0].level.number()`, or keep it and drop the misleading comment (IN-02).

### IN-04: Deviation 03-24 evidence overstates what panicked

**File:** `tracking/deviations/03-24-bidi-breaks-fallback.md:5`
**Issue:** It says both `multi_paragraph_non_ascii_measures_and_draws` and `bidi_runs_cover_every_paragraph` "panicked at unicode_text.rs:1648". The second test calls only `bidi_paragraph`. It would have failed its coverage assertion, not panicked in `unicode_text.rs`.
**Fix:** Separate the two pieces of evidence: one test panicked in the walker, the other failed the run-coverage assertion.

### IN-05: Fourth copy of the oracle desired-size comparison loop

**File:** `crates/uno-element/tests/text_block.rs:429-458` (same as `:290-310`, `:377-397`, `:547-567`)
**Issue:** The new test copies the scale loop, the mismatch formatting and the final assertion verbatim. Changing the comparison, for example adding a tolerance or comparing arranged rects, now means editing four places.
**Fix:** Extract `fn compare_desired(scene: &str, build: impl Fn() -> Vec<(&str, Strong<DependencyObject>)>, width: f32)` and call it from each test.

---

_Reviewed: 2026-12-17T04:10:16Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard (incremental, diff base eab8bb3)_
