---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 53
subsystem: text
status: complete
tags: [text-block, foreground, text-scale, golden, gap-closure]
requires: [08-35, 08-39, 08-40, 08-42]
provides:
  - default-foreground TextBlocks draw DefaultTextForegroundThemeBrush (TextFillColorPrimary)
  - record-time re-bake when the block's resolved Foreground differs from the baked one
  - recorded Uno text-scale divergences (fallback runs, LabelOnRight CommandBar) for 08-57
affects: [08-49, 08-57]
tech-stack:
  added: []
  patterns:
    - "Inline with no inherited Foreground falls back to the owning TextBlock's effective Foreground (WinUI TextFormatting root = GetDefaultTextBrush)"
key-files:
  created:
    - tracking/deviations/08-53-text-scale-fallback-runs.md
  modified:
    - crates/uno-element/src/text_block.rs
    - crates/uno-element/tests/text_block.rs
    - crates/uno-element/tests/text_scale.rs
    - crates/uno-theme-fluent/tests/text_fluent.rs
key-decisions:
  - "R1 root cause: the Run's TextElement.Foreground resolved to nothing (no ancestor sets it and TextElement has no default hook), so foreground_color fell back to 0xFF000000. The run now takes the TextBlock's effective Foreground. Black was drawn in Dark too, not opaque white as the hand-off guessed."
  - "H7 (PasswordBox mask at 150%): the port follows WinUI (fallback runs are shaped at the scaled size). Uno passes the unscaled size to GetFallbackFont. Recorded as a deviation; Uno's behaviour is not copied."
  - "08-40 ts150 LabelOnRight: not a uno-text residual. The text measure matches Uno's formula (24 px line). The 2 px comes from WinUI AppBar::MeasureOverride growing the compact height, which the port follows and Uno does not (it pins 48). Recorded as a deviation."
requirements-completed: [CTRL-02, A11Y-02]
duration: 45 min
completed: 2026-12-20
actuals:
  tokens: 4900
  tasks: 2
  commits: 2
plan_head_before: ea0a738289dd88879f5102690aebe6e649292c80
plan_head_after: 4b89aeffca4d1fa19290e704f8ceecec06d2562c
coverage:
  - deliverable: "A default-foreground TextBlock draws TextFillColorPrimary"
    human_judgment: false
    verification:
      - kind: test
        ref: crates/uno-theme-fluent/tests/text_fluent.rs#heading_without_foreground_draws_text_fill_color_primary
        status: pass
      - kind: test
        ref: crates/uno-element/tests/text_block.rs#default_foreground_change_rebakes_runs
        status: pass
  - deliverable: "The four R1-only catalog pairs pass image-diff with the policy unchanged"
    human_judgment: false
    verification:
      - kind: command
        ref: "cargo xtask image-diff (flyoutsdialogs light/dark ts100, settings light ts100/ts150) && git diff --quiet 238bbb3 -- image-diff-policy.toml"
        status: pass
  - deliverable: "Text-scale 150% residuals recorded with WinUI and Uno citations"
    human_judgment: false
    verification:
      - kind: test
        ref: crates/uno-element/tests/text_scale.rs#fallback_font_run_scales_like_primary_run
        status: pass
      - kind: command
        ref: "test -f tracking/deviations/08-53-text-scale-fallback-runs.md"
        status: pass
---

# Phase 08 Plan 53: Text Cluster C (Default Foreground, Text Scale 150%) Summary

**A TextBlock with no Foreground now draws `DefaultTextForegroundThemeBrush` (#E4000000 in Light, #FFFFFFFF in Dark), not opaque black. The run takes the block's effective Foreground when no ancestor sets one, and record re-bakes when that colour changes. The two remaining 150% text-scale residuals turned out to be Uno departures from WinUI. They are recorded for 08-57.**

## Performance

- **Duration:** 45 min
- **Started:** 2026-12-20T17:55:46Z
- **Completed:** 2026-12-20T18:41:45Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments

- Found the R1 root cause. Each leaf `Run` reads its own `TextElement.Foreground`. When nothing in the tree sets a Foreground, the inherited walk finds no value and `TextElement` has no default hook, so `foreground_color` fell back to `0xFF000000`. That is black in both themes: the Dark headings were black, not white. Only the TextBlock's own `Foreground` had the `DefaultTextForegroundThemeBrush` default.
- Fix in `text_block.rs`. `inline_run_properties` takes the block's effective Foreground when the inline resolves to no brush. That is the WinUI behaviour: the inline's `TextFormatting` inherits the block's, whose root is `GetDefaultTextBrush`. `TextBlockData.baked_foreground` stores the colour the runs were baked with. `text_block_record` re-bakes only when the current resolved colour differs (T-08-71), so a clean frame does no extra layout.
- All four R1-only pairs now differ by 0.0000%, and the policy is unchanged. FlyoutsDialogs pairs that were not in the plan, and Settings HC/TabView, also pass.
- Text scale 150%: measured both residuals, checked them against WinUI, and wrote `tracking/deviations/08-53-text-scale-fallback-runs.md` with element names, pixel bounds and an oracle-handling note for 08-57.

## Task Commits

1. **Task 1 (tracer): default-foreground heading draws TextFillColorPrimary** - `bd1296c` (fix)
2. **Task 2: text scale 150%, fallback runs and LabelOnRight height** - `4b89aef` (docs + test)

## Hand-off lines closed (for 08-49)

| Hand-off file | Line id | Disposition | Commit |
|---|---|---|---|
| 08-35-golden-handoff.md | R1 (heading TextBlocks drawn opaque) | fixed | bd1296c |
| 08-38-golden-handoff.md | A5 (heading TextBlocks drawn opaque) | fixed | bd1296c |
| 08-39-golden-handoff.md | R1 (heading TextBlocks drawn opaque) | fixed | bd1296c |
| 08-41-golden-handoff.md | R1 (headings and content TextBlocks drawn opaque) | fixed | bd1296c |
| 08-42-golden-handoff.md | R1 (heading TextBlocks) | fixed | bd1296c |
| 08-39-golden-handoff.md | H7 (PasswordBox mask at 150%) | Uno divergence recorded; the port follows WinUI | 4b89aef |
| 08-40-golden-handoff.md | catalog-commandslayout-light-ts150-100 uno-text line (LabelOnRight ~2 px taller) | Uno divergence recorded (AppBar compact height, not uno-text) | 4b89aef |

## Measurements

| Pair | Before (HEAD ea0a738) | After 08-53 |
|---|---|---|
| catalog-flyoutsdialogs-light-ts100-100 | 0.1038% FAIL | 0.0000% PASS |
| catalog-flyoutsdialogs-dark-ts100-100 | 0.1351% FAIL | 0.0000% PASS |
| catalog-settings-light-ts100-100 | 0.0494% FAIL | 0.0000% PASS |
| catalog-settings-light-ts150-100 | 0.0846% FAIL | 0.0000% PASS |
| catalog-textinput-light-ts150-100 | 3.0253% FAIL | 2.9001% FAIL (remaining: H1 focus + H7 recorded divergence) |
| catalog-commandslayout-light-ts150-100 | 5.4104% FAIL | 5.2687% FAIL (remaining: expand-button width, Expander, recorded AppBar height) |

Full candidate matrix after 08-53: 14 of 65 pairs pass. Every FlyoutsDialogs pair passes, along with settings light ts100/ts150 and highcontrast, and all four TabView pairs.

The H7 and LabelOnRight evidence (element bounds, pixel rows) is in the deviation file.

## Files Created/Modified

- `crates/uno-element/src/text_block.rs`: a run with no Foreground falls back to the block's Foreground, and `baked_foreground` triggers a re-bake at record.
- `crates/uno-element/tests/text_block.rs`: `default_foreground_change_rebakes_runs` checks an inherited parent Foreground and its change, and checks that the default brush's alpha is drawn.
- `crates/uno-theme-fluent/tests/text_fluent.rs`: `heading_without_foreground_draws_text_fill_color_primary` renders headless in Fluent Light and Dark.
- `crates/uno-element/tests/text_scale.rs`: `fallback_font_run_scales_like_primary_run` checks that a Devanagari fallback run widens by `scale_font_size(14,1.5)/14`.
- `tracking/deviations/08-53-text-scale-fallback-runs.md`: the Uno divergences for 08-57.

## Decisions Made

- The plan expected `foreground_stale` to be missing a notification. The actual cause was that the Run had nothing to resolve to. The record-time comparison the plan suggested was added as well, so a theme or default change without a property change on the block still re-bakes.
- I did not add `label_on_right_label_height_at_150`. The plan's "stays 48 px" is Uno's behaviour. WinUI's `AppBar::MeasureOverride` (AppBar_Partial.cpp:503-511) grows the compact height to the desired 50 px, and the port already does the same.

## Deviations from Plan

**1. [Rule 1 - Bug] The R1 root cause differs from the hand-off diagnosis**
- **Found during:** Task 1
- **Issue:** The hand-off said Dark headings were drawn opaque white. The pixels show black, alpha 255, in Dark too. The runs never resolved a brush; this was not a missed re-bake.
- **Fix:** Runs fall back to the block's effective Foreground. The record-time comparison was added as the plan described.
- **Files modified:** crates/uno-element/src/text_block.rs
- **Commit:** bd1296c

**2. Task 2 has no code fix; it ships a deviation record plus one WinUI-behaviour test.** The plan explicitly allows this outcome. `crates/uno-text/src/unicode_text.rs`, `font_fallback.rs` and `text_block.rs` (Task 2 scope) are unchanged.

**Total deviations:** 1 auto-fixed (diagnosis correction). **Impact:** none on scope. The fix is in the planned file.

## Issues Encountered

- `cargo xtask port-status --check` fails on the base commit as well (669 pre-existing violations, for example in `uno-xaml/src/xuid.rs`). It is not part of this plan's verify. The failure is the same with or without this plan's deviation file.
- I ran `git stash list` once, read-only, while checking port-status. Nothing was pushed or popped.

## Verification (exact results)

- `cargo test -p uno-element --test text_block`: 70 passed
- `cargo test -p uno-theme-fluent --test text_fluent`: 9 passed (includes `heading_without_foreground_draws_text_fill_color_primary`; `--list` count 1)
- `cargo test -p catalog --test goldens_catalog`: 5 passed
- image-diff of the four R1-only pairs: 0/737280 (0.0000%) RESULT=PASS each
- `git diff --quiet 238bbb3 -- image-diff-policy.toml`: exit 0
- `cargo test -p uno-text`: all suites ok
- `cargo test -p uno-element --test text_scale --test text_block`: 4 + 70 passed
- text_scale `--list` contains `fallback_font_run_scales_like_primary_run`, and the deviation file has 6 `upstream: winui@14364e6c` / `upstream: uno@2644c82a6f` lines
- `cargo xtask stub-gate`: exit 0
- RED evidence: with HEAD's text_block.rs, `default_foreground_change_rebakes_runs` failed (alpha 255 vs 0x80) and the Fluent test failed (`[0, 0, 0, 255]` vs #E4000000)

## Next Phase Readiness

08-49 can close the R1/A5 lines listed above. 08-57 should configure the oracle, or allow-list exactly the PasswordFilled mask and box (textinput ts150/ts200) and the SampleCommandBar +2 px height (commandslayout ts150/ts200), as the deviation file describes.

## Self-Check: PASSED

- FOUND: tracking/deviations/08-53-text-scale-fallback-runs.md
- FOUND: bd1296c, 4b89aef (ancestors of HEAD)
