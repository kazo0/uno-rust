---
phase: 03-layout-composition-text-and-first-pixels
plan: 24
subsystem: uno-text
tags: [bidi, text, gap-closure, REND-03, C-CR-01]
status: complete
requires: []
provides:
  - bidi_paragraph_with_base covering every BidiInfo paragraph
  - fail-safe bidi_breaks lookup in the shaping walker
  - textblock-multiparagraph Uno oracle scene (1.00, 1.50)
affects: [uno-text, uno-element]
tech-stack:
  added: []
  patterns: ["bidi runs per paragraph, paragraphs in logical order"]
key-files:
  created:
    - tracking/deviations/03-24-bidi-breaks-fallback.md
    - tests/oracle/layout/textblock-multiparagraph@1.00.json
    - tests/oracle/layout/textblock-multiparagraph@1.50.json
  modified:
    - crates/uno-text/src/unicode_text_icu.rs
    - crates/uno-text/src/unicode_text.rs
    - crates/uno-text/tests/layout_rules.rs
    - crates/uno-element/tests/text_block.rs
    - tools/oracles/layout-oracle/Scenes/TextBlockScenes.cs
decisions:
  - "bidi_paragraph_with_base concatenates visual text and visual runs of every paragraph in logical paragraph order; para_level stays the first paragraph's level"
  - "Shaping walker reads bidi_breaks via .get() with a terminal fallback (text end, last direction); logged as deviation 03-24-bidi-breaks-fallback"
metrics:
  duration: ~25min
  completed: 2026-12-17
actuals:
  tokens: 4500
  tasks: 2
  commits: 3
plan_head_before: a82954a88ed727fe5ca6bb479c5b30f2f2fca23e
plan_head_after: 10a0279166a493c45a6981a9e81513d855d50e3b
---

# Phase 03 Plan 24: Multi-paragraph bidi (C-CR-01) Summary

The bidi wrapper now builds its runs and visual text from every `BidiInfo` paragraph, not only `paragraphs[0]`. The shaping walker now uses a checked lookup into `bidi_breaks`. Before this plan, a TextBlock such as "café\nbar", or Run + LineBreak + Run with accented or Arabic text, panicked during measure. These now measure to Uno's oracle numbers exactly at scales 1.00 and 1.50.

## Tasks

| Task | Name | Commit | Files |
|------|------|--------|-------|
| 1 (RED) | Failing multi-paragraph bidi tests | cb9f338 | crates/uno-text/tests/layout_rules.rs |
| 1 (GREEN) | Cover every paragraph + guarded walker + deviation | 95cc529 | unicode_text_icu.rs, unicode_text.rs, tracking/deviations/03-24-bidi-breaks-fallback.md |
| 2 | Uno oracle scene + TextBlock regression | 10a0279 | TextBlockScenes.cs, textblock-multiparagraph@{1.00,1.50}.json, crates/uno-element/tests/text_block.rs |

## TDD Gate Compliance

- RED (cb9f338): `bidi_runs_cover_every_paragraph` failed with runs `[BidiRun { logical_start: 0, length: 5, level: 0 }]` (5 != 8). `multi_paragraph_non_ascii_measures_and_draws` panicked at `unicode_text.rs:1648:42` (index out of bounds). The other 15 tests passed.
- GREEN (95cc529): `cargo test -p uno-text --no-fail-fast` passed every target: layout_rules 17/17, corpus_metrics 2, fonts 12, segmentation_corpus 14, shaping_corpus 2.
- REFACTOR: none needed.

## Verification

- `cargo test -p uno-element -p uno-text -p uno-composition --no-fail-fast`: 663 passed, 0 failed.
- `cargo test -p uno-element --test text_block`: 50 passed, including `textblock_multiparagraph_matches_uno`. All 6 comparisons equal the oracle (3 blocks x 2 scales).
- `cargo xtask stub-gate`, `cargo xtask port-status --check`, `cargo xtask skia-gate`: all exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0.
- Acceptance greps: `info.paragraphs[0]` appears 0 times in non-comment code, `bidi_breaks[bidi_break_index]` appears 0 times, and the deviation file has 5 keys.
- Oracle produced headlessly with `tools/oracles/layout-oracle/run.ps1` against uno@2644c82a6f. Uno's numbers are: text_newline 32x44, inlines_accented 57x44, inlines_rtl 78x56 at 1.00; 31.333x44, 57.333x44, 77.333x56 at 1.50.

## Assumptions

- ASSUMPTION: ubidi_getVisualRun yields paragraphs in logical order, runs visual within each paragraph (unverified against ICU). No ICU C sources or headers were available offline to cite. The Uno oracle match for the `inlines_rtl` block (RTL flow, Latin paragraph then Arabic paragraph) is consistent with this assumption. It does not prove the assumption, because only width and height are compared.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `run.ps1 -Scales 1.00,1.50` does not split under `pwsh -File`**
- **Found during:** Task 2
- **Issue:** `pwsh -File` passed "1.00,1.50" to the tool as a single scale, and the tool exited with code 3 (`invalid --scale '1.00,1.50'`).
- **Fix:** Ran the script once per scale (`-Scales 1.00`, then `-Scales 1.50`). The script itself was not changed.

**2. [Environment] libSkiaSharp is not in the worktree `.cache`**
- Tests need `libSkiaSharp`. They ran with `UNO_SKIA_LIB` pointing at the main checkout's cached `skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` (read-only use). No repository change.

Planned deviation (D-19), logged in `tracking/deviations/03-24-bidi-breaks-fallback.md`: when `bidi_breaks` runs out, the walker falls back to a terminal break, where Uno indexes the list unchecked (UnicodeText.cs:1180,1184).

## Known Stubs

None.

## Notes

- The touched files were not rustfmt-clean before this plan (for example the existing `use` ordering in layout_rules.rs). No formatting churn was added.

## Self-Check: PASSED

- FOUND: crates/uno-text/src/unicode_text_icu.rs, crates/uno-text/src/unicode_text.rs, tracking/deviations/03-24-bidi-breaks-fallback.md, tests/oracle/layout/textblock-multiparagraph@1.00.json, tests/oracle/layout/textblock-multiparagraph@1.50.json
- FOUND commits: cb9f338, 95cc529, 10a0279
