---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 38
subsystem: ui
tags: [slider, progress-bar, progress-ring, golden, g2, rend-05]
gap_closure: true
status: complete

requires:
  - phase: 08
    provides: 08-31 RangeProgress ring exclude rects and diagnostics; 08-35 shared chrome draw; 08-36 theme walk
provides:
  - range_fluent pixel tests for the Fluent Slider (value fill, thumb, track) and ProgressBar (determinate indicator, Indeterminate parts)
  - fluent_progress_ring_template_contract_without_player (LayoutRoot, LottiePlayer slot, CommonStates)
  - apps/catalog/tests/progress_ring_bounds.rs (Rust rings match the excluded oracle rects on every RangeProgress sheet)
  - 08-38-golden-handoff.md: all 7 RangeProgress pairs handed to 08-49 with root-cause files (A1-A5)
affects: [08-49]

actuals:
  tokens: 7100
  tasks: 2
  commits: 3
plan_head_before: 46c364329084112281841eae87542436ee8055c6
plan_head_after: d91de6e7da94ba108ffd9b5e8ef8cdf4f389bb1f

tech-stack:
  added: []
  patterns:
    - "Golden ring-exclusion check: lay out the catalog page in Rust at the sidecar's theme/text scale/dpi and compare element bounds with the oracle diagnostics"

key-files:
  created:
    - apps/catalog/tests/progress_ring_bounds.rs
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-38-golden-handoff.md
  modified:
    - crates/uno-theme-fluent/tests/range_fluent.rs
    - tracking/deviations/08-03-progress-ring-lottie.md

key-decisions:
  - "G2 range invisibility no longer had a root in slider.rs or progress_bar.rs on the 08-35/08-36 base: thumb, value fill and determinate indicator already draw, so Task 1 locks them with pixel tests and changes no production code"
  - "ProgressRing follows the ruling: no AVP port and no fallback drawing; the loader's content-less LottiePlayer placeholder keeps the Fluent template applying, and the ring rects are excluded via the 08-31 sidecar bounds, which the Rust layout matches within 1 px"
  - "All 7 RangeProgress pairs are handed off to 08-49: the remaining deltas come from the oracle's unpinned accent (A1), missing ValueBuffer Double->GridLength (A2) and Color->Brush (A3) repackaging in property_system.rs, the missing KeySpline string converter (A4) and heading TextBlocks (A5). None of those files is in this plan"

requirements-completed: []

coverage:
  - id: D1
    description: "Enabled Fluent Slider draws thumb and value fill; both ProgressBars draw their indicator"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/range_fluent.rs#fluent_slider_draws_thumb_and_value_fill"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/range_fluent.rs#fluent_progress_bar_draws_indicator"
        status: pass
    human_judgment: false
  - id: D2
    description: "ProgressRing applies its Fluent template, contract-correct, without AnimatedVisualPlayer; the ring exclusion rects cover the Rust rings"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/range_fluent.rs#fluent_progress_ring_template_contract_without_player"
        status: pass
      - kind: integration
        ref: "apps/catalog/tests/progress_ring_bounds.rs#catalog_progress_ring_bounds_match_rust_layout"
        status: pass
    human_judgment: false
  - id: D3
    description: "Every catalog-rangeprogress-* golden passes, or is handed off with its root-cause file"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "Task 2 verify loop: all 7 pairs listed in 08-38-golden-handoff.md (owned by 08-49); references/policy unchanged"
        status: partial
    human_judgment: true
    rationale: "No pair reaches the threshold in this plan; closure depends on 08-49 fixing A1-A5 and re-capturing"

duration: ~40min
completed: 2026-12-20
---

# Phase 8 Plan 38: RangeProgress (Slider, ProgressBar, ProgressRing) Summary

**On the current base the Fluent Slider thumb, value fill and track, and the determinate ProgressBar indicator, all draw. New pixel tests now lock that in. The ProgressRing applies its contract-correct Fluent template with no player, and its excluded golden rects match the Rust rings on all 7 sheets. Every RangeProgress golden residual was traced to a root cause outside this plan's files, and all 7 pairs are handed off to 08-49.**

## Performance

- **Duration:** about 40 min (2026-12-20T15:33Z to 16:12Z)
- **Tasks:** 2 of 2
- **Files:** 4 (2 created, 2 modified)

## Accomplishments

- **G2 parts draw.** The 08-VERIFICATION symptoms (enabled thumbs and value fill missing, ProgressBars invisible) are already gone on the 08-35/08-36 base. `fluent_slider_draws_thumb_and_value_fill` checks the value fill pixel against `SliderTrackValueFill`, the thumb centre against the `SliderInnerThumb` fill, and the track against `SliderTrackFill`. It also checks the decrease rect against WinUI's `Value × (width − thumb)` length. `fluent_progress_bar_draws_indicator` checks the 160 px determinate indicator's pixels and the Indeterminate state's parts (both indicators at Opacity 1 and 40%/60% width, the track hidden, the determinate indicator at 0 width).
- **ProgressRing, per the ruling.** The theme loader turns the unknown `AnimatedVisualPlayer` into a content-less placeholder that keeps `x:Name="LottiePlayer"`, so the implicit Fluent template applies. `fluent_progress_ring_template_contract_without_player` asserts the following:
  - `LayoutRoot` is a Grid, and the slot holds no player.
  - The style's 32×32 size applies.
  - `CommonStates` contains exactly Inactive, DeterminateActive and Active, and `UpdateStates` moves through them. Inactive hides `LayoutRoot`.
- **Ring exclusion verified.** `catalog_progress_ring_bounds_match_rust_layout` lays out RangeProgress for each of the 7 sidecars (Light, Dark, HC, pointer-over, text scale 150%). Both Rust rings are within 1 px × dpi/96 of the oracle's `RingDeterminateBounds`/`RingIndeterminateBounds`, which include the HC sheets' 368 px top.
- **Golden diagnosis** (image-diff, policy unchanged; the numbers are the same as the 08-43 base):

| Pair | Differing | Causes |
|---|---|---|
| catalog-rangeprogress-dark-ts100-100 | 1.3826% | A1 A2 A3 A4 A5 |
| catalog-rangeprogress-dark-ts100-pointerover-100 | 1.3836% | A1 A2 A3 A4 A5 |
| catalog-rangeprogress-highcontrast-ts100-100 | 1.7186% | A2 A3 A4 |
| catalog-rangeprogress-highcontrast-ts100-pointerover-100 | 1.7267% | A2 A3 A4 |
| catalog-rangeprogress-light-ts100-100 | 1.3560% | A1 A2 A3 A4 A5 |
| catalog-rangeprogress-light-ts100-pointerover-100 | 1.3564% | A1 A2 A3 A4 A5 |
| catalog-rangeprogress-light-ts150-100 | 1.4327% | A1 A2 A3 A4 A5 |

  - **A1:** the oracle's accent is not pinned. The same `AccentFillColorDefaultBrush` is #2E4F80, (49,78,125) or (50,78,125) depending on the sheet, against #005A9E on Buttons. Root files: `CatalogScene.cs` and `framework_theming.rs`.
  - **A2:** no `RepackageValue_Double`. The Slider rows' `{ThemeResource SliderPreContentMargin}` x:Double is rejected for GridLength, which gives a 9 px value fill. Root file: `property_system.rs`.
  - **A3:** no Color → SolidColorBrush repackaging. `ProgressBarBackground` is a Color, so there is no track line, and the HC ProgressBars are invisible. Root file: `property_system.rs`.
  - **A4:** no KeySpline string converter, so the Indeterminate storyboard is empty. Root file: `uno-xaml/src/type_registry.rs`.
  - **A5:** headings are drawn opaque. Root file: `text_block.rs`, the same cause as 08-35 R1.

## Task Commits

1. **Task 1 (tracer): Fluent Slider thumb/fill and ProgressBar indicator render.** `9f5605d` (the plan-mandated `fix(range)` message; the change is tests only)
2. **Task 2: ProgressRing template contract without player, ring bounds, 08-03 deviation.** `d97e5e8` (test). Golden hand-off: `d91de6e` (docs)

## Verification (exact results)

- Task 1 verify:
  - `cargo test -p uno-element --test range`: 34 passed.
  - `cargo test -p uno-theme-fluent --test range_fluent`: 10 passed at that commit.
  - `cargo xtask stub-gate`: exit 0. `cargo xtask core-purity`: exit 0.
  - Tracer gate re-run: pass.
- Task 1 acceptance: `--list | grep -c 'fluent_slider_draws_thumb_and_value_fill\|fluent_progress_bar_draws_indicator'` = 2.
- Task 2 verify line, run in full: `VERIFY rc=0`.
  - `range_fluent` + `template_contract`: 11 and 12 passed.
  - `golden_sidecars` + `progress_ring_bounds`: 2 and 1 passed.
  - `goldens_catalog`: 5 passed (330 s).
  - All 7 RangeProgress pairs are listed in the hand-off file.
  - `git diff --quiet HEAD -- image-diff-policy.toml tests/golden`: 0.
- Task 2 acceptance:
  - `--list | grep -c fluent_progress_ring_template_contract_without_player` = 1.
  - `--list | grep -c catalog_progress_ring_bounds_match_rust_layout` = 1.
  - The 08-03 deviation now has the "Update 2026-12-20 (08-38)" section on the exclusion.
- `cargo xtask port-status --check` exits 1 with 662 violations, all "ported ... is not passing" in files this plan does not touch (for example `uno-xaml/src/xuid.rs`). The check needs a full captured test run. It is not part of this plan's verify.

## Decisions Made

See `key-decisions`.

## Deviations from Plan

**1. [Scope] No production change in slider.rs / progress_bar.rs / progress_ring.rs**
- **Found during:** Task 1 diagnosis.
- **Issue:** The parts the plan expected to fix already draw and lay out to WinUI's numbers. Every remaining pixel delta has its root in shared files (A1-A5).
- **Resolution:** Per the plan's hand-off rule, those files were not edited and all 7 pairs are named in `08-38-golden-handoff.md`. The Task 1 commit keeps the plan's `fix(range)` message even though it only adds tests.

**2. [Hand-off] No RangeProgress pair passes in this plan**
- The must-have "every catalog-rangeprogress-* golden passes" is met only through the hand-off. A1 alone (the oracle's accent changes between sheets) prevents any pair from passing until 08-49 re-captures.

**3. [Scope] No ProgressRing.json contract**
- The plan said to read one if present, and there is none. The suite requires each state to differ from the one before it, and DeterminateActive/Active are empty in the template. The contract is asserted in `range_fluent.rs` instead, and the 08-03 deviation records why.

**Total deviations:** 0 auto-fixed, 1 hand-off, 2 scope notes.

## Issues Encountered

- The VSM setter `LottiePlayer.(AutomationProperties.AccessibilityView)` does not reach the placeholder slot, which stays at Content. It has no visible effect, and it is recorded in the 08-03 deviation as open. Its root is the attached-property setter target path, not this plan's files.

## Known Stubs

None.

## Threat Flags

None. References, sidecars and `image-diff-policy.toml` are unchanged (T-08-52), and no package was installed (T-08-SC).

## Next Phase Readiness

- 08-49 owns all 7 RangeProgress pairs.
  - A2 and A3 are one port, `ValueBuffer::RepackageValue` into the property system. It should also help any other template that binds Color or Double resources into Brush or GridLength properties.
  - A4 is a one-type string converter.
  - A1 needs an oracle re-capture with the system accent pinned.

## Self-Check: PASSED

- FOUND: apps/catalog/tests/progress_ring_bounds.rs, 08-38-golden-handoff.md, range_fluent.rs, tracking/deviations/08-03-progress-ring-lottie.md
- FOUND commits: 9f5605d, d97e5e8, d91de6e
