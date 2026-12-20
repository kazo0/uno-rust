---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 35
subsystem: ui
tags: [brush-transition, content-presenter, border-visual, button-chrome, golden, headless-idle]
gap_closure: true
status: complete

requires:
  - phase: 08
    provides: 08-24 ContentPresenter chrome record hook; 08-31 re-captured catalog references and baseline table
provides:
  - BrushTransition is per element (no shared theme brush is animated); paint_border_box renders the transition colour
  - Headless run_until_idle waits for in-flight brush transitions (WinUI brushTransitionsCompleteEvent)
  - crates/uno-theme-fluent/tests/button_chrome.rs (Fluent Button chrome pixels, When_BorderThickness_Zero)
  - 08-35-golden-handoff.md: residuals of every non-HC Buttons/FlyoutsDialogs pair, diagnosed with root-cause files
affects: [08-38, 08-39, 08-40, 08-41, 08-42, 08-45, 08-49]

actuals:
  tokens: 31000
  tasks: 3
  commits: 4
plan_head_before: a3770ef165133b3134f39745c4cec306b50716fa
plan_head_after: 4139a14f93c77043631d810c0896b778707381e8

tech-stack:
  added: []
  patterns:
    - "Element-owned composition effects (brush transitions) live in a thread-local registry keyed by Weak element refs, ticked in prepare_frame, read at record time"
    - "Headless wait-for-idle includes finite composition effects (brush transitions), never infinite storyboards"

key-files:
  created:
    - crates/uno-theme-fluent/tests/button_chrome.rs
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-35-golden-handoff.md
    - tracking/deviations/08-35-brush-transition-per-element.md
  modified:
    - crates/uno-element/src/simple_transitions.rs
    - crates/uno-element/src/border.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-host-headless/src/headless_host.rs
    - crates/uno-element/tests/theme_animations.rs
    - crates/uno-element/tests/panels_presenters.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Button.cs.json
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/deferred-items.md

key-decisions:
  - "BrushTransition follows Uno Compositor.RegisterBackgroundTransition / WinUI WUCBrushManager: per-element state, render-time colour; the shared SolidColorBrush is never animated"
  - "A transition starts on the first frame after registration (WinUI starts the WUC animation at render); a null old brush fades in from the new colour at alpha 0 (WinUI); completed transitions are dropped (WinUI OnBrushTransitionCompleted)"
  - "Headless run_until_idle waits for brush transitions (WinUI m_brushTransitionsCompleteEvent), so captures never land mid-fade"
  - "Every non-HC Buttons/FlyoutsDialogs pair is handed off to 08-49: the remaining residuals are rooted in text_block.rs (heading foreground baking), default_styles.rs or the oracle (Accent padding), and framework_theming.rs (accent shades), none of them files this plan owns"

requirements-completed: []

coverage:
  - id: D1
    description: "Fluent Standard Button draws ButtonBackground, the BorderBrush ring and rounded corners; Accent fill is at its resource colour once idle"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/button_chrome.rs#fluent_standard_button_draws_background_border_and_corners"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/panels_presenters.rs#content_presenter_draws_background_and_border"
        status: pass
  - id: D2
    description: "Buttons and FlyoutsDialogs non-HC goldens pass image-diff"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "cargo xtask image-diff per pair (all 11 pairs listed in 08-35-golden-handoff.md, owned by 08-49)"
        status: partial
    human_judgment: false
  - id: D3
    description: "Given_Button When_BorderThickness_Zero ported (Button, ToggleButton, RepeatButton)"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/button_chrome.rs#when_border_thickness_zero"
        status: pass

duration: ~70min
completed: 2026-12-20
---

# Phase 8 Plan 35: Fluent Button chrome and per-element BrushTransition Summary

**Fluent Button chrome now matches Uno pixel for pixel in Light, Dark, pointer-over and text scale. The fix makes the template's BrushTransition a per-element render effect: it no longer animates the shared theme brush, and headless wait-for-idle now waits for it. The remaining Buttons/FlyoutsDialogs golden residuals were diagnosed and handed off to 08-49. When_BorderThickness_Zero is ported.**

## Performance

- **Duration:** about 70 min
- **Started:** 2026-12-20T10:33:04Z
- **Completed:** 2026-12-20T11:45Z
- **Tasks:** 3 of 3
- **Files modified:** 10

## Accomplishments

- **Root cause of the blank chrome.** 08-24 had already given ContentPresenter a `record` hook. What was left was the BrushTransition (`Duration=0:0:0.083`) on the Fluent Button template's ContentPresenter. On the first TemplateBinding of `Background`, `simple_transitions::on_background_changed` began a `ColorAnimation` on the new `SolidColorBrush`, and that brush is the shared `ButtonBackground` / `AccentButtonBackground` resource. The headless `run_until_idle` returned before the fade ran, so every Button was captured with a transparent background and the Accent label (white on white) disappeared.
- **Per-element transition.** The transition state is now held per element, as Uno's `Compositor._backgroundTransitions` and WinUI's `WUCBrushManager::m_wucColorBrushTransitions` do. It is ticked in `prepare_frame`, and `paint_border_box` draws its interpolated colour instead of the brush colour. Border, ContentPresenter and the Panels all paint through `paint_border_box`, so one change covers all three. The headless host waits for in-flight transitions before it reports idle.
- **Effect on the goldens** (`cargo xtask image-diff`, policy unchanged; the before figures are the 08-31 baseline):

| Pair | Before | After |
|---|---|---|
| catalog-buttons-dark-ts100-100 | 3.2773% | 1.1114% |
| catalog-buttons-dark-ts100-pointerover-100 | 2.9819% | 1.1114% |
| catalog-buttons-dark-ts200-100 | 6.2752% | 2.1936% |
| catalog-buttons-light-ts100-100 | 3.2987% | 1.0796% |
| catalog-buttons-light-ts100-pointerover-100 | 2.9949% | 1.0796% |
| catalog-buttons-light-ts150-100 | 5.3109% | 1.6333% |
| catalog-flyoutsdialogs-dark-ts100-100 | 0.9074% | 0.1351% |
| catalog-flyoutsdialogs-dark-ts100-pointerover-100 | 0.5237% | 0.1351% |
| catalog-flyoutsdialogs-light-ts100-100 | 0.9394% | 0.1038% |
| catalog-flyoutsdialogs-light-ts100-pointerover-100 | 0.5237% | 0.1038% |
| catalog-flyoutsdialogs-light-ts150-100 | 1.5119% | 0.1781% |

  The Standard, Disabled, RepeatButton, HyperlinkButton (disabled) and flyout buttons, including the hovered ones, now show no differing pixels. Three causes outside this plan's files explain everything that is left (see the hand-off file):
  - **R1, `text_block.rs`:** plain heading TextBlocks bake opaque run colours at measure. A probe showed alpha 145 drawn where 130 is expected, and setting an equal #E4000000 brush restored 130.
  - **R2, `default_styles.rs` or the uno-capture oracle:** the Accent Button is 62x31 in the reference and 68x33 here. Uno's own `When_AccentButtonStyle_Has_Same_Height_As_Default` asserts equal Padding, so the oracle setup may be the cause.
  - **R3, `framework_theming.rs`:** the accent shades are computed (Dark1 #0060AA) instead of taken from Uno's palette (#005A9E).

## Task Commits

1. **Task 1, tracer: Fluent Standard Button chrome renders end to end.** `f31de16` (fix)
2. **Task 2: Buttons/FlyoutsDialogs golden iteration and hand-off.** `6ab6b51` (docs), plus `0171f87` (docs, oracle note for the Accent residual)
3. **Task 3: Port When_BorderThickness_Zero.** `4139a14` (test)

## Verification (exact results)

- Task 1: `cargo test -p uno-element --test panels_presenters --test rendering --test panels_border`: 15, 20 and 4 passed. `cargo test -p uno-theme-fluent --test button_chrome`: 1 passed (at that commit). `cargo xtask stub-gate` and `cargo xtask core-purity`: exit 0.
- TDD red check: with the headless idle wait disabled, `fluent_standard_button_draws_background_border_and_corners` fails with `inside the Button is ButtonBackground: [0, 0, 0, 0] vs Color { a: 179, .. }`.
- Task 2 verify line: `cargo test -p catalog --test goldens_catalog`: 5 passed. The hand-off file exists, and all 11 non-HC pairs are listed in it (so the image-diff loop skips them). `git diff --quiet HEAD -- image-diff-policy.toml tests/golden`: rc=0.
- Task 3: `cargo test -p uno-theme-fluent --test button_chrome`: 2 passed. `cargo xtask port-status --check`: exit 0.
- Acceptance checks:
  - `--list | grep -c fluent_standard_button_draws_background_border_and_corners` = 1.
  - `--list | grep -c content_presenter_draws_background_and_border` = 1.
  - `grep -c 'not ported at the Phase 8 close' Given_Button.cs.json` = 0.
  - `git diff --stat a3770ef -- image-diff-policy.toml tests/golden` is empty.
- Regression:
  - `cargo test -p uno-element`: all suites pass, including the rewritten `theme_animations` BrushTransition rows (52 passed).
  - `cargo test -p uno-theme-fluent` and `cargo test -p uno-host-headless`: no failures.
  - `cargo test -p catalog --test catalog_a11y --test catalog_pages --test golden_sidecars --test catalog_focus`: 8, 1, 16 and 2 passed.

## Decisions Made

See `key-decisions` above. The upstream line references are in `tracking/deviations/08-35-brush-transition-per-element.md`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Files outside the plan's list for the tracer fix**
- **Found during:** Task 1
- **Issue:** The chrome draw path was already in place (08-24). The defect was the shared-brush BrushTransition combined with a headless idle check that ignored the fade. Fixing it touches `simple_transitions.rs` (where the transition lives), `composition_target.rs` (the frame tick) and `uno-host-headless/src/headless_host.rs` (the idle wait). None of these is in `files_modified`. `content_presenter.rs`, `brush_paint.rs` and `panel.rs` needed no change.
- **Fix:** Per-element transition registry, render-time colour in `border::paint_border_box`, a `prepare_frame` tick, and an idle wait.
- **Verification:** button_chrome, theme_animations and the full uno-element suite.
- **Commit:** f31de16

**2. [Rule 1 - Test correction] theme_animations BrushTransition rows asserted the wrong mechanism**
- `when_has_brush_transition` and `when_animation_with_brush_transition` read `SolidColorBrush.Color`, which only changes when the brush itself is animated, and that was the bug. They now read the element's rendered background colour (`simple_transitions::effective_background_color`, Uno `TryGetEffectiveBackgroundColor`) and assert that the brush is untouched. The timings and colours are unchanged.
- **Commit:** f31de16

**3. [Hand-off] No Buttons/FlyoutsDialogs pair reaches 0 differing pixels in this plan**
- The plan's hand-off rule applies. Every residual is rooted in `text_block.rs`, `default_styles.rs` (or the oracle) or `framework_theming.rs`. All 11 pairs are listed in `08-35-golden-handoff.md` for 08-49. The must-have "goldens pass" is therefore met only through the hand-off.

**4. [Scope] When_BorderThickness_Zero adds a control row**
- The upstream comparison is BorderThickness=0 against the collapsed button. The port also checks that BorderThickness=1 differs from collapsed, as the plan asked, so the comparison cannot pass without anything being drawn.

**Total deviations:** 2 auto-fixed, 1 hand-off, 1 scope note.

## Issues Encountered

- **Shared disk X: filled to 100%** while other worktrees were building. I removed this worktree's own `target/debug` and ran the last catalog suites with `CARGO_TARGET_DIR` on C:.
- **The uno-capture oracle and Uno's runtime test disagree on the Accent Button's padding** (R2). This needs a ruling in 08-49 before anything in the port changes.

## Known Stubs

None.

## Threat Flags

None. Thresholds and references are unchanged (T-08-47), and no package was installed (T-08-SC).

## Next Phase Readiness

- The G2 chrome plans (08-38 to 08-42, 08-45) start from Button chrome that matches Uno. Any template with a BrushTransition now renders its settled colours after wait-for-idle.
- 08-49 owns the 11 handed-off pairs. Fixing R1 alone should clear all 5 FlyoutsDialogs pairs.

## Self-Check: PASSED

- FOUND: crates/uno-theme-fluent/tests/button_chrome.rs, 08-35-golden-handoff.md, tracking/deviations/08-35-brush-transition-per-element.md
- FOUND commits: f31de16, 6ab6b51, 0171f87, 4139a14
