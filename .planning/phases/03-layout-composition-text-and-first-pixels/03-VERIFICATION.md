---
phase: 03-layout-composition-text-and-first-pixels
verified: 2026-12-16T00:00:00Z
status: gaps_found
score: 5/9 must-haves verified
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
  - apps/hello/src/main.rs
  - apps/hello/src/scene.rs
  - crates/uno-composition/src/shape_visual.rs
  - crates/uno-element/src/grid.rs
  - crates/uno-element/src/layout_manager.rs
  - crates/uno-host-win32/src/host.rs
  - crates/uno-host-win32/src/render_thread.rs
  - crates/uno-text/src/unicode_text.rs
  - crates/uno-text/src/unicode_text_icu.rs
  - tests/golden/combined-basic-100.json
  - tests/golden/combined-basic-150.json
  - tests/golden/images-basic-100.json
  - tests/golden/images-basic-150.json
  - tools/xtask/src/core_purity.rs
  - tools/xtask/src/image_diff.rs
  - tools/xtask/src/skia_gate.rs
covered_digest: "v4:sha256:b82b41a58f1c7417887531129e4b0e12301e9351bb4092061fc1dfb4b8d66a2b"
behavior_unverified: 1
overrides_applied: 0
gaps:
  - truth: "Real text lays out and paints: a TextBlock whose text contains non-ASCII characters and a line break (Text with \\n, or a LineBreak inline) measures without panicking"
    status: failed
    reason: "C-CR-01 reproduced on HEAD. bidi_paragraph_with_base reads only info.paragraphs[0], so bidi runs stop at the first paragraph separator and the shaping walker indexes past bidi_breaks. A TextBlock with Text \"café\\nbar\" panics in layout (unicode_text.rs:1648:42). TextBlock joins LineBreak inlines with \\n, so Run + LineBreak + Run with any accented character hits the same path. The SPIKE-05 corpus and the text goldens contain no multi-paragraph non-ASCII case, which is why 1023 tests pass."
    artifacts:
      - path: "crates/uno-text/src/unicode_text_icu.rs"
        issue: "bidi_paragraph_with_base (lines ~167-197) builds runs and the visual string from paragraphs[0] only"
      - path: "crates/uno-text/src/unicode_text.rs"
        issue: "itemize/shaping walker (~1640-1648) indexes bidi_breaks[bidi_break_index] without a bound"
    missing:
      - "Build bidi runs and visual text from every paragraph in BidiInfo"
      - "Make the shaping walker fail safe when bidi_breaks is exhausted"
      - "Regression test: TextBlock with \"café\\nbar\" and with Run+LineBreak+Run containing non-ASCII and RTL text measures and paints (and ideally an oracle row from Uno)"
  - truth: "A Grid keeps measuring and arranging its children after its Row/ColumnDefinitions are cleared and re-added (LAYT-02)"
    status: failed
    reason: "B-CR-01 confirmed in code. invalidate_definitions (grid.rs:193-203) invalidates measure only when DEFINITIONS_CHANGED is newly set; the flag is cleared only in ensure_definition_structure, which the no-definitions branch of grid_measure (grid.rs:998) never calls. After clear-then-add, measure is not invalidated, and grid_arrange (grid.rs:1273) returns 0x0 without arranging children while the flag stays set. No test covers this sequence."
    artifacts:
      - path: "crates/uno-element/src/grid.rs"
        issue: "DEFINITIONS_CHANGED can stay set forever; arrange then returns SizeF::default() and never arranges children"
    missing:
      - "Clear the flag in the no-definitions measure branch, or always invalidate measure in invalidate_definitions"
      - "Test: add definition, clear definitions, layout, add definition back, layout; children get non-empty slots"
  - truth: "Composition ShapeVisual re-records and reports damage when a contained shape, its geometry or its brush changes (REND-01 damage tracking)"
    status: failed
    reason: "C-CR-02 confirmed in code. ShapeCollection::add (shape_visual.rs:70) calls self.owner.add_dependent(&shape), registering the shape as a dependent of the visual. Changes notify the shape's own dependents (composition_shape.rs:554, composition_object.rs:133-153), which never include the visual, so dirty_content stays false and commit reuses cached_record. Element-level shapes (Rectangle, Ellipse, Path) are not affected because they record through their own hooks, so the element-tree goal and goldens still hold; the defect is in the REND-01 composition layer exposed through the C ABI."
    artifacts:
      - path: "crates/uno-composition/src/shape_visual.rs"
        issue: "dependency registered backwards (owner.add_dependent(shape) instead of shape.add_dependent(owner))"
    missing:
      - "Register the visual as a dependent of the shape"
      - "Test: commit, change a sprite shape's fill colour or geometry, commit again, assert re-record and damage"
behavior_unverified_items:
  - truth: "The Win32 host paces frames from the display (DwmFlush after present; GL swap interval)"
    test: "Run `cargo run -p hello` on a normal desktop session (and with `--gl` on an OpenGL 2.0+ driver); observe present interval with a frame counter"
    expected: "Frames present at the display refresh (about 16.7 ms at 60 Hz) while continuous, and stop when idle"
    why_human: "render_pacer.rs calls DwmFlush, but no test measures pacing; the executor saw about 250 ms intervals on this throttled session and could not attribute them"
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
**Verified:** 2026-12-16
**Status:** gaps_found
**Re-verification:** No (initial verification)

## Goal Achievement

The pipeline is real and works: I regenerated every golden candidate from scratch, captured the combined scene from a live Win32 window, and both match Uno's renders. But three code-review critical findings are real defects against phase requirements, and one of them (C-CR-01) is a crash on ordinary text input, which goes to the heart of "paints real text".

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC1: Grid, StackPanel, Canvas, Border, RelativePanel and WrapGrid trees match the ported layout oracle at 100/125/150/175% with layout rounding; a handler that re-dirties layout every pass is stopped by the cycle guard | VERIFIED | `tests/oracle/layout/*@{1.00,1.25,1.50,1.75}.json` exist for every panel; `cargo test -p uno-element` ran `grid_*`, `stackpanel_*`, `canvas_*`, `border_*`, `relativepanel_*`, `vswg_*_matches_oracle` (all pass), and `layout_cycle_stops_at_250_iterations` and `layout_cycle_layout_updated_stops_at_250_iterations` pass (`MAX_LAYOUT_ITERATIONS = 250`, layout_manager.rs:41) |
| 2 | SC2: A TextBlock scene (wrapping, trimming, MaxLines, line height, inlines, RTL, fallback) measures to Uno's widths and heights on the SPIKE-05 corpus at two DPIs | VERIFIED | `textblock_corpus_matches_uno` compares the 40 corpus cases for exact equality against `text-corpus@{1.00,1.50}.json`; `textblock_inlines_matches_uno` and `textblock_wrap_trim_matches_uno` pass. The scope is limited to that corpus (see truth 6) |
| 3 | SC3: The combined scene (shapes, solid/gradient/image brushes, PNG/JPEG/WebP/GIF, clips, transforms, CornerRadius clip, opacity) renders within tolerance identically headless and in a live Win32 window; recoloring a brush repaints its owners without a rebuild | VERIFIED (software context) | I ran it: `hello --frames 3 --committed-fonts --capture` gave 1/70236 px vs the Uno golden and 0/76800 px vs the headless candidate; `--recolor-at 2` exited 0; `recolor_no_rebuild` passes. The GL context is unexercised (human item) |
| 4 | SC4a: The headless host runs on a fake clock and produces deterministic frames for golden tests; the core creates no thread, never blocks and never reads the clock | VERIFIED | headless_host.rs advances `clock_ns` by FRAME_STEP_NS; `border_basic_renders_byte_identical_pngs_in_fresh_hosts` passes in the orchestrator run. My own grep (not core-purity, which has the D-WR-07 blind spot) found no `thread::spawn/Builder/sleep`, `Instant::now`, `SystemTime`, `Condvar`, `recv()` or `block_on` in non-host crates except one `#[test]` in uno-host |
| 5 | SC4b: The Win32 host paces frames from the display | PRESENT_BEHAVIOR_UNVERIFIED | `render_pacer.rs` calls `DwmFlush` with a timer fallback after 3 failures; no test measures pacing |
| 6 | SC5: The build links one Skia and one shaper; no Skia type appears above the `uno-skia` seam | VERIFIED | `cargo xtask skia-gate` exits 0. I checked by hand: every non-gfx crate (uno-composition, uno-element, uno-imaging, uno-text) lists `uno-gfx-skia`/`uno-skia-sys` only under `[dev-dependencies]`; the lockfile has no skia-safe, harfbuzz-sys, rustybuzz or swash |
| 7 | Derived (goal "real text"): A TextBlock containing non-ASCII text and a line break lays out without panicking | FAILED | Reproduced C-CR-01 with a temporary test (reverted): `"plain\nascii"` OK, `"café\nbar"` PANIC at unicode_text.rs:1648:42 |
| 8 | Derived (LAYT-02): A Grid re-lays out after its definitions are cleared and re-added | FAILED | B-CR-01 confirmed by reading grid.rs:193-203, 998, 1273: the flag stays set, measure is not invalidated, and arrange returns 0x0 |
| 9 | Derived (REND-01): ShapeVisual re-records and reports damage when its shapes or brushes change | FAILED | C-CR-02 confirmed: shape_visual.rs:70 registers the dependency backwards; notify_dependents never reaches the visual |

**Score:** 5/9 truths verified (1 present, behavior-unverified; 3 failed)

### Required Artifacts (spot-checked)

| Artifact | Status | Details |
|----------|--------|---------|
| `crates/uno-element/src/layout_manager.rs` | VERIFIED | 250-iteration guard, wired to tests |
| `crates/uno-element/src/grid.rs` | PARTIAL | Correct on oracle scenes; broken on clear/re-add of definitions |
| `crates/uno-text/src/unicode_text*.rs` | PARTIAL | Matches Uno on the corpus; panics on multi-paragraph non-ASCII |
| `crates/uno-composition/src/shape_visual.rs` | PARTIAL | First commit renders; never re-dirtied afterwards |
| `crates/uno-host-headless` | VERIFIED | Fake clock, deterministic, drives 16 golden candidates |
| `crates/uno-host-win32` (ElementHost, render thread, pacer) | VERIFIED (software) | Live capture matches; GL path and D-CR-01 failure path not exercised |
| `apps/hello` | VERIFIED | Headless and windowed modes, recolor check |
| `tests/golden/*` (17) | VERIFIED | Uno-captured (uno_sha recorded); see D-CR-02 assessment below |

### Key Link Verification

| From | To | Via | Status |
|------|----|-----|--------|
| hello scene | headless host | `golden_combined_basic` writes `target/golden-candidates/combined-basic-*.png` | WIRED |
| hello scene | Win32 window | ElementHost -> composition_target::frame -> RenderThread -> software surface; `capture_next` reads back the presented target | WIRED |
| element tree | Skia | uno-element -> uno-gfx (trait) -> uno-gfx-skia -> uno-skia-sys (only edge) | WIRED |
| TextBlock | uno-text shaping/bidi | measure -> UnicodeText layout | WIRED (panics on truth 7 input) |
| CompositionSpriteShape change | ShapeVisual dirty | dependents list | NOT_WIRED (C-CR-02) |

### D-CR-02 assessment (is image-diff evidence vacuous?)

No. I deleted `target/golden-candidates`, re-rendered all candidates, and re-ran `cargo xtask image-diff --all`: 17 PASS, and each comparison counted most of the image (for example 70236/76800 px for combined-100). The exclusions are bounded and documented with an upstream citation:

| Golden | Excluded area |
|--------|---------------|
| border, brushes, panels, text (x2 each) | 0% |
| shapes | 0.6-0.7% |
| transforms-clips | 0.8% |
| s01-scene | 1.6% |
| combined | 8.5-8.6% (rotated rounded card edges; opacity overlap) |
| images | 9.3% (NineGrid, where the port follows WinUI and not Uno; layout-clip strip awaiting phase 7) |

The tool defect itself (passes when `compared == 0`, saturating rect parsing) is real, but it does not invalidate this phase's evidence. It is a warning.

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Fresh golden candidates match Uno | `rm -rf target/golden-candidates; cargo test -p uno-host-headless --tests -- golden; cargo test -p hello --test combined; cargo xtask image-diff --all` | 17 golden(s), 0 failed | PASS |
| Live Win32 capture matches the golden and headless | `cargo run -p hello -- --frames 3 --committed-fonts --capture target/w32-combined-100.png` plus two image-diffs | 1/70236 and 0/76800 | PASS |
| Recolor without rebuild in a live window | `cargo run -p hello -- --frames 4 --recolor-at 2 ...` | exit 0 | PASS |
| Layout, text and composition crates | `cargo test -p uno-element -p uno-text -p uno-composition --no-fail-fast` | 660 passed, 0 failed | PASS |
| Gates | `cargo xtask skia-gate / core-purity / stub-gate` | all exit 0 | PASS |
| Non-ASCII text with a newline | temporary test in uno-element/tests/text_block.rs (reverted) | `"café\nbar"` panics | FAIL |

### Probe Execution

Step 7c: not applicable. The phase declares no `probe-*.sh` scripts; its runnable checks are the xtask gates above.

### Requirements Coverage

All 12 phase IDs are claimed by at least one plan. No requirement is orphaned.

| Requirement | Source Plans | Status | Evidence |
|-------------|--------------|--------|----------|
| LAYT-01 | 03-02, 04, 06 | SATISFIED | Oracle tests at four scales, cycle guard, LayoutUpdated |
| LAYT-02 | 03-09, 12, 15, 17, 18 | BLOCKED (partial) | Panels match the oracle; Grid definition clear/re-add breaks layout (B-CR-01) |
| LAYT-06 | 03-19 | SATISFIED | transforms-clips goldens, transforms.rs tests |
| LAYT-07 | 03-21 | SATISFIED | shapes oracle and golden (stroke post-processing gaps noted in deferred-items) |
| LAYT-08 | 03-20, 22 | SATISFIED | brushes golden, live invalidation, recolor test |
| LAYT-09 | 03-05, 10, 22 | SATISFIED | images golden with PNG/JPEG/WebP/GIF, ms-appx, DPI qualifiers |
| LAYT-10 | 03-04, 06, 19 | SATISFIED | Four-scale oracle; ElementHost scale-change test (B-WR-04, descendant rounding, is a warning) |
| REND-01 | 03-07, 08, 12 | BLOCKED (partial) | Visual tree, brushes and damage work for element visuals; ShapeVisual is never re-dirtied (C-CR-02) |
| REND-02 | 03-01, 03, 05 | SATISFIED | skia-gate; single seam |
| REND-03 | 03-02, 13, 14, 16 | BLOCKED (partial) | Corpus matches Uno exactly; multi-paragraph non-ASCII panics (C-CR-01) |
| APP-03 | 03-11, 23 | SATISFIED (software) / NEEDS HUMAN (GL) | Live software capture verified; GL never ran here; D-CR-01 failure path open |
| APP-04 | 03-12, 23 | SATISFIED | Deterministic headless host drives all goldens |

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| crates/uno-text/src/unicode_text.rs | 1648 | Unbounded index into bidi_breaks | Blocker | Crash on real text (truth 7) |
| crates/uno-element/src/grid.rs | 193-203, 1273 | Sticky flag gates invalidation | Blocker | Grid silently stops arranging (truth 8) |
| crates/uno-composition/src/shape_visual.rs | 70 | Reversed dependency edge | Blocker | ShapeVisual stale after first commit (truth 9) |
| crates/uno-host-win32/src/host.rs, render_thread.rs | review D-CR-01 | Render-thread target failure leaves in_flight set | Warning | Blank window instead of software fallback when GL target creation fails on the render thread; not hit by the verified software path |
| tools/xtask/src/image_diff.rs | 211 | `compared == 0` passes | Warning | Gate could pass vacuously; current goldens checked and are not affected |
| crates/uno-capi/src/composition_exports.rs | review D-CR-03 | No cycle/double-parent check on insert | Warning | Host misuse hangs commit; ABI hardening, outside the element-tree goal |
| tools/xtask/src/core_purity.rs | review D-WR-07 | Stops scanning at first `#[cfg(test)]` | Warning | Gate weaker than claimed; my independent grep found no violations |
| (none) | - | TBD/FIXME/XXX/todo!/unimplemented! | - | None found in crates, apps or xtask |

Not verified here: the CI ubuntu `size` job is expected to fail until the Linux budget is re-measured, and the new CI window step has not run on GitHub runners. Neither is a phase-goal truth, but both will show up red or unknown on the first CI run.

### Human Verification Required

1. **GL context capture.** Run `cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png` on an OpenGL 2.0+ machine, then image-diff it against `combined-basic-100.png`. Expected: GL is used and the diff passes. Why human: this machine only has GDI OpenGL 1.1.
2. **Window interaction.** Drag and resize the window, watch the GIF, and move it between monitors with different DPI. Expected: no blank or frozen frames, the GIF animates, and the layout re-runs at the new scale. Why human: needs a real desktop.
3. **Display pacing.** Measure the present interval of a continuous `hello` run. Expected: about the display refresh. Why human: no test measures it.

### Gaps Summary

The phase delivers the pipeline end to end, and the main evidence holds up when re-run from scratch: oracle-exact layout at four scales, corpus-exact text metrics, 17 Uno goldens with bounded exclusions, and a live Win32 capture that matches both Uno and the headless render.

Three defects found by code review are real and fall inside phase requirements:

- **C-CR-01 (REND-03, the "real text" goal): a blocker by any reading.** Any TextBlock with an accented character and a line break crashes layout. This is ordinary input, not an edge case. The corpus missed it because it has no multi-paragraph non-ASCII case.
- **B-CR-01 (LAYT-02): Grid silently stops arranging** after a supported API sequence (clear the definitions, then add them back).
- **C-CR-02 (REND-01): composition ShapeVisual damage tracking is broken.** Element shapes are unaffected, so the goldens and the element-tree goal still hold. It is a narrower gap, but REND-01 names ShapeVisual and damage tracking explicitly.

Each fix is small and local, and each review entry already names the fix and the test to add. A single gap-closure plan can cover all three, plus a corpus or oracle row for multi-line non-ASCII text.

The other critical findings are warnings against this goal:

- D-CR-01: the GL failure path, which is unexercised here.
- D-CR-02: the tool can pass vacuously, but the current goldens are measured and not vacuous.
- D-CR-03: C ABI misuse hardening.

None of these gaps is covered by a later phase in the roadmap, so none is deferred.

---

_Verified: 2026-12-16_
_Verifier: Claude (gsd-verifier)_
