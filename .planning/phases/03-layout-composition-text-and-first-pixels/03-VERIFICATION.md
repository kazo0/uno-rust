---
phase: 03-layout-composition-text-and-first-pixels
verified: 2026-12-17T05:00:00Z
status: human_needed
score: 8/9 must-haves verified
covered_files:
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-01-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-01-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-02-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-02-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-03-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-03-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-04-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-04-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-05-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-05-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-06-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-06-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-07-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-07-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-08-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-08-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-09-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-09-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-10-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-10-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-11-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-11-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-12-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-12-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-13-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-13-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-14-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-14-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-15-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-15-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-16-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-16-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-17-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-17-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-18-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-18-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-19-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-19-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-20-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-20-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-21-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-21-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-22-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-22-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-23-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-23-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-24-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-24-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-25-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-25-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-26-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-26-SUMMARY.md
  - apps/hello/src/main.rs
  - apps/hello/src/scene.rs
  - crates/uno-composition/src/composition_object.rs
  - crates/uno-composition/src/shape_visual.rs
  - crates/uno-composition/tests/damage.rs
  - crates/uno-element/src/grid.rs
  - crates/uno-element/src/layout_manager.rs
  - crates/uno-element/tests/panels_grid.rs
  - crates/uno-element/tests/text_block.rs
  - crates/uno-host-win32/src/host.rs
  - crates/uno-host-win32/src/render_thread.rs
  - crates/uno-text/src/unicode_text.rs
  - crates/uno-text/src/unicode_text_icu.rs
  - crates/uno-text/tests/layout_rules.rs
  - tests/oracle/layout/textblock-multiparagraph@1.00.json
  - tests/oracle/layout/textblock-multiparagraph@1.50.json
  - tools/oracles/layout-oracle/Scenes/TextBlockScenes.cs
  - tracking/deviations/03-24-bidi-breaks-fallback.md
  - tracking/deviations/03-25-grid-invalidate-definitions.md
covered_digest: "v4:sha256:9d6a31e4742e262c35cf2b7f685283417f410e78fc850ac4b9e586f003f964fb"
behavior_unverified: 1
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: 5/9
  gaps_closed:
    - "Real text lays out and paints: a TextBlock whose text contains non-ASCII characters and a line break measures without panicking (C-CR-01, plan 03-24)"
    - "A Grid keeps measuring and arranging its children after its Row/ColumnDefinitions are cleared and re-added (B-CR-01, plan 03-25)"
    - "Composition ShapeVisual re-records and reports damage when a contained shape, its geometry or its brush changes (C-CR-02, plan 03-26)"
  gaps_remaining: []
  regressions: []
advisory:
  - finding: "WR-01: multi-paragraph bidi runs are ordered per paragraph (paragraphs in logical order), whereas ICU without orderParagraphsLTR reorders the whole text as one line"
    category: other
    reason: "From the 03-26 incremental review. It rests on ICU's documented semantics and has not been checked against ICU or Uno glyph output. My probe found no visible effect: in an RTL TextBlock, Latin glyphs in 'ab\\ncd' and 'Hello\\nمرحبا' draw in the same left-to-right order as in the single-paragraph text. The size oracle matches Uno exactly. To settle it, add a direction-sensitive oracle check (glyph x positions for an RTL multi-paragraph scene). Until then, either fix it or record it as a deviation."
    evidence_status: "none provided (no red test; probe output consistent with correct rendering)"
behavior_unverified_items:
  - truth: "The Win32 host paces frames from the display (DwmFlush after present; GL swap interval)"
    test: "Run `cargo run -p hello` on a normal desktop session (and with `--gl` on an OpenGL 2.0+ driver); observe present interval with a frame counter"
    expected: "Frames present at the display refresh (about 16.7 ms at 60 Hz) while continuous, and stop when idle"
    why_human: "render_pacer.rs calls DwmFlush, but no test measures pacing; earlier runs on this throttled session saw about 250 ms intervals"
human_verification:
  - test: "cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png on a machine with an OpenGL 2.0+ driver, then cargo xtask image-diff target/w32-gl-100.png tests/golden/combined-basic-100.png"
    expected: "GL context is used (not the software fallback) and the capture passes against the Uno golden"
    why_human: "This machine exposes only GDI Generic OpenGL 1.1, so the GL path of APP-03 has never run"
  - test: "Run hello in a window, drag/resize it, watch the GIF animate, and move the window between monitors with different DPI"
    expected: "No blank or frozen window during the modal loop; GIF frames advance; XamlRoot scale changes and the scene relayouts sharply"
    why_human: "Real-window interaction and multi-monitor DPI cannot be exercised headlessly"
  - test: "Display frame pacing (see behavior_unverified_items)"
    expected: "Present interval tracks the display refresh"
    why_human: "No test measures pacing"
---

# Phase 3: Layout, Composition, Text and First Pixels Verification Report

**Phase Goal:** A tree of elements measures, arranges, records and paints real text and graphics through Skia into a headless raster target and a live Win32 window, driven only by the pump.
**Verified:** 2026-12-17
**Status:** human_needed
**Re-verification:** Yes, after gap closure (plans 03-24, 03-25, 03-26)

## Goal Achievement

All three blocking gaps from the previous report are closed in code. Each fix has a regression test that I ran by name, and the full workspace suite, the gates and all 17 goldens pass on merged main. The remaining open items are the same three human checks as before (GL context, window interaction, display pacing). No gap closure was needed for them, and none of them is a code defect found by this verification.

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC1: panels match the layout oracle at 100/125/150/175% with rounding; the cycle guard stops re-dirtying handlers | VERIFIED (regression) | Full suite green; `MAX_LAYOUT_ITERATIONS = 250` unchanged |
| 2 | SC2: TextBlock scene measures to Uno's widths and heights on the SPIKE-05 corpus at two DPIs | VERIFIED (regression) | `textblock_corpus_matches_uno` and the other text_block tests pass in the full run |
| 3 | SC3: combined scene renders within tolerance headless and in a live Win32 window; recolor repaints without a rebuild | VERIFIED (software context) | `cargo xtask image-diff --all`: 17 goldens, 0 failed, against candidates rewritten by this run's test suite. Live-window capture from the previous verification still stands: no host or app code changed since then (the diff eab8bb3..HEAD touches only uno-text, the Grid, ShapeVisual and tests). GL is a human item |
| 4 | SC4a: deterministic headless host on a fake clock; the core spawns no threads, never blocks and never reads the clock | VERIFIED (regression) | `cargo xtask core-purity` exit 0; the gap-closure diff adds no clock, thread or blocking calls |
| 5 | SC4b: Win32 host paces frames from the display | PRESENT_BEHAVIOR_UNVERIFIED | Unchanged; DwmFlush present, no pacing test |
| 6 | SC5: one Skia, one shaper, no Skia type above the seam | VERIFIED (regression) | `cargo xtask skia-gate` exit 0 |
| 7 | A TextBlock containing non-ASCII text and a line break lays out and paints without panicking (REND-03) | VERIFIED | `unicode_text_icu.rs:182-198` loops over every `info.paragraphs` entry (no `paragraphs[0]`-only path). `unicode_text.rs:1645-1662` reads `bidi_breaks.get(i)` with a terminal fallback. Tests `multi_paragraph_non_ascii_measures_and_draws` ("café\nbar", "naïve\nمرحبا" LTR and RTL; asserts 2 lines and glyphs for both paragraphs), `bidi_runs_cover_every_paragraph` and `textblock_multiparagraph_matches_uno` (Run+LineBreak+Run, accented and Arabic, equal to the Uno oracle at 1.00 and 1.50) all pass |
| 8 | A Grid re-lays out after its definitions are cleared and re-added (LAYT-02) | VERIFIED | `grid.rs:196-199` always sets `DEFINITIONS_CHANGED` and always calls `invalidate_measure`. `grid_relayouts_after_definitions_cleared_and_readded` and `grid_relayouts_on_height_change_after_readd` pass. The summary reports both failed before the fix |
| 9 | ShapeVisual re-records and reports damage when a contained shape, its geometry or its brush changes (REND-01) | VERIFIED | `shape_visual.rs:72` is `shape.shape.object.add_dependent(&self.owner)`, and remove/clear call `remove_dependent` (lines 94, 108). `mark_dirty_from_dependency` sends sprite-shape changes on to the visual (composition_object.rs:158-160). The fill, geometry and removal tests in `damage.rs` pass |

**Score:** 8/9 truths verified (1 present, behavior-unverified; 0 failed)

### Advisory (New Scope, Unevidenced)

| # | Finding | Category | Why Advisory |
|---|---------|----------|--------------|
| 1 | WR-01: per-paragraph bidi run order may differ from ICU's whole-text order for RTL multi-paragraph text | other | Introduced by the gap-closure diff, but there is no deterministic evidence that it is wrong. The reviewer did not run ICU. My temporary probe (reverted) drew Latin glyphs in an RTL TextBlock in the correct left-to-right order for "ab\ncd" and "Hello\nمرحبا", identical to the single-paragraph text. Sizes equal Uno's oracle. Treat it as a follow-up: add a direction-sensitive oracle check, then fix it or record a deviation. It does not block REND-03 or the phase goal |

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `crates/uno-text/src/unicode_text_icu.rs` | bidi over every paragraph | VERIFIED | Loop over `info.paragraphs`; wired into `unicode_text.rs:1598` |
| `crates/uno-text/src/unicode_text.rs` | fail-safe walker | VERIFIED | `.get()` plus fallback; `debug_assert` keeps the invariant visible |
| `crates/uno-element/src/grid.rs` | unconditional invalidation | VERIFIED | Lines 196-199 |
| `crates/uno-composition/src/shape_visual.rs` | shape to visual dependency | VERIFIED | add/remove/clear wired |
| `crates/uno-composition/src/composition_object.rs` | `remove_dependent` | VERIFIED | Identity-scoped `retain`, also prunes dead weak entries |
| `tests/oracle/layout/textblock-multiparagraph@{1.00,1.50}.json` | Uno oracle rows | VERIFIED | Present, consumed by `textblock_multiparagraph_matches_uno` |
| `tracking/deviations/03-24-*.md`, `03-25-*.md` | deviation records | VERIFIED | Present (IN-04 notes one evidence line in 03-24 overstates what panicked) |

### Key Link Verification

| From | To | Via | Status |
|------|----|-----|--------|
| unicode_text.rs walker | unicode_text_icu.rs | `bidi_paragraph_with_base(...).runs -> bidi_breaks` | WIRED |
| Grid definition change hooks | `UIElement::invalidate_measure` | `invalidate_definitions` | WIRED |
| CompositionSpriteShape change | ShapeVisual `dirty_content` | `shape.add_dependent(owner)` -> `notify_dependents` -> `mark_dirty_from_dependency` | WIRED (previously NOT_WIRED) |
| hello scene | headless host / Win32 window / Skia | unchanged since previous verification | WIRED |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Multi-paragraph bidi | `cargo test -p uno-text --test layout_rules -- multi_paragraph bidi_runs_cover` | 2 passed | PASS |
| TextBlock vs Uno oracle | `cargo test -p uno-element --test text_block -- multiparagraph` | 1 passed | PASS |
| Grid clear/re-add | `cargo test -p uno-element --test panels_grid -- grid_relayouts` | 2 passed | PASS |
| ShapeVisual damage | `cargo test -p uno-composition --test damage -- shape` | 5 passed | PASS |
| Full workspace (once) | `cargo test --workspace --no-fail-fast` | 102 suites, 1031 passed, 0 failed | PASS |
| Gates | `cargo xtask stub-gate / skia-gate / port-status --check / core-purity` | all exit 0 | PASS |
| Goldens | `cargo xtask image-diff --all` | 17 goldens, 0 failed | PASS |
| WR-01 probe | temporary test (reverted, `git status` clean) printing glyph ids and x positions for RTL "ab\ncd", "Hello\nمرحبا" | Latin glyphs in ascending x order, same as single-paragraph | INFO |

### Probe Execution

Not applicable: the phase declares no `probe-*.sh` scripts. Its runnable checks are the xtask gates above.

### Requirements Coverage

All 12 phase IDs map to Phase 3 in REQUIREMENTS.md and are claimed by plans. None is orphaned.

| Requirement | Source Plans | Status | Evidence |
|-------------|--------------|--------|----------|
| LAYT-01 | 03-02, 04, 06 | SATISFIED | Oracle at four scales, cycle guard |
| LAYT-02 | 03-09, 12, 15, 17, 18, 25 | SATISFIED | B-CR-01 closed (truth 8) |
| LAYT-06 | 03-19 | SATISFIED | transforms-clips goldens |
| LAYT-07 | 03-21 | SATISFIED | shapes oracle and golden |
| LAYT-08 | 03-20, 22 | SATISFIED | brushes golden, recolor test |
| LAYT-09 | 03-05, 10, 22 | SATISFIED | images golden |
| LAYT-10 | 03-04, 06, 19 | SATISFIED | Four-scale oracle (B-WR-04 remains a warning) |
| REND-01 | 03-07, 08, 12, 26 | SATISFIED | C-CR-02 closed (truth 9) |
| REND-02 | 03-01, 03, 05 | SATISFIED | skia-gate |
| REND-03 | 03-02, 13, 14, 16, 24 | SATISFIED | C-CR-01 closed (truth 7); WR-01 advisory |
| APP-03 | 03-11, 23 | SATISFIED (software) / NEEDS HUMAN (GL, pacing) | Unchanged |
| APP-04 | 03-12, 23 | SATISFIED | Headless host drives all goldens |

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| (gap-closure files) | - | TBD/FIXME/XXX | - | None found |
| crates/uno-composition/src/composition_shape.rs, sprite_visual.rs, visual.rs | review IN-01 | Replaced brush/geometry/clip not unregistered | Info | Over-invalidation only (extra re-record), not a missed repaint |
| Carried from the previous report: D-CR-01 (GL failure path), D-CR-02 (image-diff `compared == 0`), D-CR-03 (C ABI cycle), D-WR-07 (core-purity blind spot) | - | - | Warning | Unchanged; outside the gap-closure scope and not phase-goal blockers, as assessed previously |

### Human Verification Required

1. **GL context capture.** Run `cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png` on an OpenGL 2.0+ machine, then image-diff it against `combined-basic-100.png`. Expected: the GL context is used and the diff passes. Why human: this machine only has GDI OpenGL 1.1.
2. **Window interaction.** Drag and resize the window, watch the GIF, and move it between monitors with different DPI. Expected: no blank or frozen frames, the GIF animates, and the layout re-runs at the new scale. Why human: needs a real desktop.
3. **Display pacing.** Measure the present interval of a continuous `hello` run. Expected: about the display refresh. Why human: no test measures it.

### Gaps Summary

There are no gaps. C-CR-01, B-CR-01 and C-CR-02 are each fixed at the root:

- C-CR-01: bidi now covers every paragraph, with a bounded walker as a second guard.
- B-CR-01: Grid follows WinUI's unconditional invalidation.
- C-CR-02: the dependency edge points the right way, with matching unregistration.

Each fix has a regression test that fails without it, according to the TDD record in the summaries. I re-ran those tests by name. The full suite, the gates and the goldens show no regressions.

WR-01 is a fidelity question about RTL multi-paragraph shaping direction. There is no evidence of a visible defect, so it is recorded as advisory follow-up work. The phase is waiting only on the three human checks above, which were already open before gap closure.

---

_Verified: 2026-12-17_
_Verifier: Claude (gsd-verifier)_
