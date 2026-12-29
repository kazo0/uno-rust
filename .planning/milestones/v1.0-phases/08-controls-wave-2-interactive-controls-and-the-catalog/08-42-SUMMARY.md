---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 42
subsystem: ui
tags: [toggle-button, check-box, radio-button, toggle-switch, golden, high-contrast, hand-off]
gap_closure: true
status: complete

requires:
  - phase: 08
    provides: 08-35 per-element BrushTransition (Button-family chrome), 08-36 theme walk, a87833b HighContrast TextBlock backplate
provides:
  - button_chrome.rs rows checked_toggle_button_is_visible and unchecked_check_box_box_is_empty
  - 08-42-golden-handoff.md diagnosing every failing Toggles/Settings/Buttons/FlyoutsDialogs pair, with root-cause files
  - tracking/deviations/08-42-toggles-oracle-mid-storyboard.md
affects: [08-49]

actuals:
  tokens: 4800
  tasks: 2
  commits: 2
plan_head_before: 46c364329084112281841eae87542436ee8055c6
plan_head_after: c497cee

tech-stack:
  added: []
  patterns:
    - "Chrome tests compare rendered pixels with the Fluent resource the visual state selects (lookup by key), so they do not depend on the computed accent shades"

key-files:
  created:
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-42-golden-handoff.md
    - tracking/deviations/08-42-toggles-oracle-mid-storyboard.md
  modified:
    - crates/uno-theme-fluent/tests/button_chrome.rs

key-decisions:
  - "Both G2 Toggles symptoms are already fixed at base. 08-35's per-element BrushTransition fixed the checked ToggleButton. The 'unchecked CheckBox filled accent' report came from the -checked sheet, whose state target is that CheckBox. The tests lock both in, and no button-family code changes."
  - "The ToggleSwitch On state, the On/Off content and the 0.947 shape alpha in the Toggles references are oracle capture timing (one frame after load, part-way through the 83 ms storyboards). The port keeps WinUI/Uno behaviour (settle before capture, content defaults to TEXT_TOGGLESWITCH_ON/OFF). 08-49 rules on the oracle."
  - "Every residual is rooted in files this plan does not list (text_block.rs, framework_theming.rs, default_styles.rs, theme_resource.rs, animated_icon.rs, shapes, the missing CornerRadiusFilterConverter, the oracle). 23 pairs are handed off to 08-49."

requirements-completed: []

coverage:
  - id: D1
    description: "A checked Fluent ToggleButton draws ToggleButtonBackgroundChecked with a readable label; an unchecked CheckBox box is the Unchecked fill and ring with no accent ink, while a checked one is accent"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/button_chrome.rs#checked_toggle_button_is_visible"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/button_chrome.rs#unchecked_check_box_box_is_empty"
        status: pass
    human_judgment: false
  - id: D2
    description: "Toggles, Settings, Buttons and FlyoutsDialogs goldens pass image-diff or are handed off with root-cause files"
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: "cargo xtask image-diff (3 pairs pass; 23 listed in 08-42-golden-handoff.md, owned by 08-49)"
        status: partial
    human_judgment: true
    rationale: "Only 3 of 26 pairs reach the policy. The rest depend on fixes in 08-49 and on its ruling about the oracle."

duration: 45min
completed: 2026-12-20
---

# Phase 8 Plan 42: Toggle-family chrome and Toggles/Settings/Button HC goldens Summary

**The Fluent checked ToggleButton and the unchecked CheckBox are now covered by two pixel tests, both of which fail when their state selection is broken. Every Toggles, Settings and Buttons/FlyoutsDialogs pair was diagnosed. 3 pass, and 23 are handed off to 08-49 with root-cause files. Six new causes were found, none of them in the button-family files.**

## Performance

- **Duration:** about 45 min
- **Started:** 2026-12-20T15:33:36Z
- **Completed:** 2026-12-20T16:18:08Z
- **Tasks:** 2 of 2
- **Files:** 3 (1 modified, 2 created)

## Accomplishments

- **Tracer diagnosis.** Diffs on catalog-toggles-light-ts100 (normal and `-checked`) show that the G2 symptoms are gone at base. The checked "On" ToggleButton has its accent chrome and a white label. The unchecked CheckBox draws CheckBoxCheckBackgroundFillUnchecked with the ControlStrongStroke ring. The "filled accent" box in the `-checked` sheet is the oracle's state target (`CheckUnchecked` driven to CheckedNormal), so it is meant to be checked.
- **Tests.** `checked_toggle_button_is_visible` and `unchecked_check_box_box_is_empty`. A mutation check broke `ChangeVisualState` (checked to "Normal" in toggle_button.rs, unchecked to "Checked" in check_box.rs), and both tests failed. The mutation was reverted.
- **Golden sweep** (policy unchanged; the before figures are the 08-31 baseline):

| Pair | Before | After | Status |
|---|---|---|---|
| toggles light / light-checked / ts150 | 2.75 / 2.75 / 3.86% | 1.0890 / 1.0906 / 1.0956% | hand-off |
| toggles dark / dark-checked | 2.76 / 2.76% | 1.1564 / 1.1590% | hand-off |
| toggles HC / HC-checked | 5.37 / 5.40% | 0.6166 / 0.6590% | hand-off |
| settings light / ts150 / dark | 0.68 / 1.01 / 0.69% | 0.0494 / 0.0846 / 0.0713% | hand-off (R1 headings; T6 on dark) |
| settings HC | 1.3470% | 0.0065% | **PASS** |
| buttons HC / HC-pointerover | - | 0.7366 / 0.7366% | hand-off (R2 only) |
| flyoutsdialogs HC / HC-pointerover | - | 0.0000 / 0.0000% | **PASS** |
| buttons and flyoutsdialogs non-HC (re-run after 08-36) | 08-35 figures | identical to 08-35 | hand-off (unchanged) |

- **Causes found** (details in the hand-off file):
  - T1: `CornerRadiusFilterConverter` is not ported, so the CheckBox box is square.
  - T2: the static AnimatedIcon fallback glyph shows in UncheckedNormal (REND-05).
  - T3: an `x:Double` ThemeResource is never converted to `RowDefinition.Height`, which puts the ToggleSwitch track 10 px too high.
  - T4: the oracle captures mid-storyboard.
  - T5: the `-checked` target state differs between the oracle and the candidate.
  - T6: Ellipse edge compositing differs in Dark.
  - R1, R2 and R3 from 08-35 still apply.

## Task Commits

1. **Task 1, tracer: Fluent ToggleButton/CheckBox check states render.** `c074638` (test)
2. **Task 2: golden sweep and hand-off.** `c497cee` (docs)

## Verification (exact results)

- Task 1:
  - `cargo test -p uno-element --test buttons`: 68 passed.
  - `cargo test -p uno-theme-fluent --test button_chrome`: 6 passed.
  - `cargo xtask stub-gate`: exit 0. `cargo xtask core-purity`: exit 0.
  - Acceptance: `button_chrome -- --list | grep -c 'checked_toggle_button_is_visible\|unchecked_check_box_box_is_empty'` = 2 (PASS).
  - Tracer gate: verify re-run passed before Task 2 started.
- Task 2 verify line:
  - `cargo test -p catalog --test goldens_catalog`: 5 passed (423 s).
  - The hand-off file exists. The unlisted pairs are catalog-settings-highcontrast-ts100-100 (0.0065%, PASS), catalog-flyoutsdialogs-highcontrast-ts100-100 (0.0000%, PASS) and catalog-flyoutsdialogs-highcontrast-ts100-pointerover-100 (0.0000%, PASS).
  - `git diff --quiet HEAD -- image-diff-policy.toml tests/golden`: rc 0. The script printed `VERIFY_OK`.
- Acceptance (Task 2): every pair either exits 0 from image-diff or is listed in 08-42-golden-handoff.md with a root-cause file outside this plan. PASS.
- `cargo xtask port-status --check` (not in this plan's verify) reports 662 violations, all of the form "ported X is not passing". It needs the results of a full workspace test run, which this worktree does not have, so this is an environment issue and not caused by this plan.

## Decisions Made

See `key-decisions`. The oracle-timing note is recorded in `tracking/deviations/08-42-toggles-oracle-mid-storyboard.md`.

## Deviations from Plan

**1. [Scope] No fix in the button-family files; Task 1's commit is `test(...)`, not `fix(...)`**
- **Found during:** Task 1
- **Issue:** The plan expected a root fix in toggle_button.rs or check_box.rs. At base, both files already select the WinUI states, and the reported symptoms were fixed by 08-35 or were misread. Nothing in the plan's files was wrong.
- **Action:** Added the two tests (checked with a mutation) and committed them as `test(toggles): ...`. Made no code change, because inventing one would break fidelity.
- **Commit:** c074638

**2. [Hand-off] 23 of 26 pairs are handed off to 08-49**
- Every residual is in a shared file or the oracle (see the hand-off file). The "goldens pass" must-have is therefore met only through the hand-off. No regression tests were added in Task 2, because no button-family root cause was fixed.

**3. [Decision, owner away] The oracle's mid-storyboard capture is not imitated**
- The port keeps WinUI/Uno settle-before-capture and the On/Off default content. This is recorded in tracking/deviations and left for 08-49 to rule on.

**Total deviations:** 1 scope note, 1 hand-off, 1 recorded decision. **Impact:** no production-code change. The G2 Toggles truths are now locked by tests, and 08-49 has a complete diagnosis per pair.

## Issues Encountered

- A probe showed that the ToggleSwitch template's ThemeResource RowDefinition heights stay at 1* (T3). This is a generic value-conversion gap in shared files and probably affects other Fluent templates that use `x:Double` row or column sizes.

## Known Stubs

None.

## Threat Flags

None. References and policy are unchanged (T-08-57), and no package was installed (T-08-SC).

## Next Phase Readiness

- 08-49 owns 23 pairs. Fixing R1 alone clears the Settings light pairs, the FlyoutsDialogs pairs and most of Settings dark. Fixing R2 clears Buttons HC. The Toggles pairs need T1 through T4 and a ruling on the oracle.

## Self-Check: PASSED

- FOUND: crates/uno-theme-fluent/tests/button_chrome.rs, 08-42-golden-handoff.md, tracking/deviations/08-42-toggles-oracle-mid-storyboard.md
- FOUND commits: c074638, c497cee
