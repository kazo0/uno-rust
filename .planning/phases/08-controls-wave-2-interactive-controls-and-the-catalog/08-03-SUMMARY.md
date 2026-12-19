---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 03
subsystem: uno-element range family (Slider, ProgressBar, ProgressRing, TickBar)
status: complete
tags: [CTRL-02, CTRL-04, range, slider, progress, automation, template-contract]
requires: [08-01, 07-16, 07-02, 07-15]
provides:
  - "range/progress_bar.rs + ProgressBarTemplateSettings + ProgressBarAutomationPeer"
  - "range/progress_ring.rs + ProgressRingTemplateSettings + ProgressRingAutomationPeer"
  - "range/slider.rs + SliderAutomationPeer + range/tick_bar.rs"
  - "contract/ProgressBar.json, contract/Slider.json"
affects: [tool_tip.rs (slider thumb docking, automatic-status release), scrolling/thumb.rs (Slider press branch), framework_element_automation_peer.rs (Slider Header plain text)]
tech-stack:
  added: []
  patterns:
    - "RangeBase subclass state through RangeBase::create_with_subclass_data + with_subclass_data"
    - "Fluent-backed control tests in crates/uno-theme-fluent/tests/range_fluent.rs (port-status maps ported rows across citing crates)"
key-files:
  created:
    - crates/uno-element/src/range/progress_bar_template_settings.rs
    - crates/uno-element/src/range/progress_bar_automation_peer.rs
    - crates/uno-element/src/range/progress_ring.rs
    - crates/uno-element/src/range/progress_ring_template_settings.rs
    - crates/uno-element/src/range/progress_ring_automation_peer.rs
    - crates/uno-element/src/range/slider.rs
    - crates/uno-element/src/range/slider_automation_peer.rs
    - crates/uno-element/src/range/tick_bar.rs
    - crates/uno-element/tests/range.rs
    - crates/uno-theme-fluent/tests/range_fluent.rs
    - crates/uno-theme-fluent/tests/contract/ProgressBar.json
    - crates/uno-theme-fluent/tests/contract/Slider.json
    - tracking/deviations/08-03-progress-ring-lottie.md
    - tracking/deviations/08-03-slider-thumb-tooltip.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/{Given_ProgressBar.cs,Given_ProgressBar.uno.cs,Given_ProgressRing.cs,Given_Slider.cs,Given_Slider.ThumbAtMaximum_12401.cs}.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleSlider.cs.json
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/deferred-items.md
  modified:
    - crates/uno-element/src/range/mod.rs
    - crates/uno-element/src/range/progress_bar.rs
    - crates/uno-element/src/scrolling/thumb.rs
    - crates/uno-element/src/tool_tip.rs
    - crates/uno-element/src/tool_tip_service.rs
    - crates/uno-element/src/automation/framework_element_automation_peer.rs
    - crates/uno-element/tests/activation.rs
    - crates/uno-capi/tests/capi.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json
decisions:
  - "ProgressRing follows WinUI's own Value/Minimum/Maximum coercion (NaN stored, out-of-range moved to a bound); only RangeBase controls reject non-finite values (T-08-04)"
  - "No contract/ProgressRing.json: the Fluent ProgressRing style is dropped at load because its template names AnimatedVisualPlayer (REND-05, v2); deviation 08-03-progress-ring-lottie"
  - "TickBar is ported in 08-03 (not in the plan's file list): the Fluent Slider template cannot load its thumbs without it"
  - "Slider handles no PageUp/PageDown: WinUI's SliderKeyProcess.h does not (the plan text listed them)"
  - "Table-only activation tests now use CalendarView (Tier 3) since Slider has a vtable"
metrics:
  duration: "about 3h"
  completed: 2026-12-19
  tasks: 3
  files: 30
estimate:
  tokens: 120000
  tasks: 3
actuals:
  tokens: 57510
  tasks: 3
  commits: 3
plan_head_before: 9612b0a9978748f1b854ffae36ea07f251b027b2
plan_head_after: 208228ebf21aa99ba9ccc27eb17e997c2c38d610
---

# Phase 8 Plan 03: Range Family (Slider, ProgressBar, ProgressRing) Summary

Slider, ProgressBar and ProgressRing are ported from the pinned WinUI C++ onto the Phase 7 `RangeBase`/`Thumb` seams, with their TemplateSettings, visual states, RangeValue peers, a Fluent `TickBar`, two Fluent contracts and the ported Uno rows. The ProgressRing's Lottie player is the one exception: it is REND-05 (v2).

## What was built

- **ProgressBar** (`ProgressBar.cpp`): typed template parts, `UpdateStates` with the transient `Updating`/`UpdatingError` bracket, indicator widths inside `Padding` plus layout-rounded `BorderThickness` (a zero range gives width 0 with no division), width-based `ProgressBarTemplateSettings` (all 11 members, `ClipRect` geometry), and `ProgressBarAutomationPeer`: RangeValue unless indeterminate, read-only, NaN changes, an "Error"/"Paused"/"Busy" name prefix.
- **ProgressRing** (`ProgressRing.cpp`): IsActive/IsIndeterminate states with AccessibilityView, the WinUI range coercion under its re-entrancy guard, `ProgressRingTemplateSettings` in single precision, and `ProgressRingAutomationPeer` with a fully qualified class name and the "ProgressRing" localized control type.
- **Slider** (`Slider_Partial.cpp`, `SliderKeyProcess.h`): all 13 parts, `UpdateTrackLayout` (column/row swap, decrease-rect length with the rounding-step guard), thumb drag with step/tick snapping, track press through the inverse root transform (render transforms work), capture, the keyboard through the focus manager (arrows honour FlowDirection and IsDirectionReversed, Home/End), focus-engagement handling, `ChangeVisualState`, tick-bar visibility, header visibility, and a default disambiguation ToolTip with a real OneWay binding and converter. Thumb's Slider press branch and the ToolTip `m_isSliderThumbToolTip` docking and `RemoveAutomaticStatusFromOpenToolTip` are ported too.
- **TickBar** (`TickBar_Partial.cpp`): tick creation and layout with the 20 px minimum gap and `Fill` propagation.
- **Contracts:** `ProgressBar.json` (4 parts, 6 states) and `Slider.json` (13 parts, framework keys). Both pass `template_contract` and `template-contract --check`.

## Verification

- `cargo test -p uno-element --test range`: 34 passed.
- `cargo test -p uno-theme-fluent --test range_fluent`: 7 passed. `--test template_contract`: 5 passed.
- `cargo test --workspace --no-fail-fast`: all 221 test binaries passed (fresh run after the last code change).
- `cargo clippy -p uno-element -p uno-theme-fluent -p uno-capi --all-targets -- -D warnings`: clean.
- `cargo xtask stub-gate`, `core-purity`, `template-contract --check`: exit 0.
- `cargo xtask port-status --check --test-log <workspace log> --closed-phase 08-03`: exit 0. Range rows: ProgressBar 9/9 ported, ProgressRing 3/9 ported plus 6 awaiting v2 Lottie, Slider 8/8 (with ThumbAtMaximum), AccessibleSlider 8/17 ported plus 9 awaiting v2 a11y bridge. The `Given_ElementTheme` Slider ToolTip row is ported.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] TickBar ported (not in the plan's file list).**
- **Found during:** Task 2
- **Issue:** the Fluent Slider template failed to load with "cannot create 'TickBar': type is not activatable", and every element after the TickBars, including both thumbs, was dropped.
- **Fix:** `range/tick_bar.rs`, a port of TickBar_Partial.cpp, registered in `range::vtables()`.
- **Commit:** 1af7362

**2. [Rule 3 - Blocking] Table-only activation tests retargeted.**
- **Issue:** `tests/activation.rs` and `uno-capi/tests/capi.rs` used Slider as the "no vtable yet" type.
- **Fix:** they use `CalendarView` (Tier 3, v2) instead.
- **Commit:** 1af7362

**3. [Rule 2 - Correctness] Slider name from `Header`.**
- **Issue:** WinUI's `Slider::GetPlainText` (:733-746) names the peer from `Header`.
- **Fix:** a Slider branch in the element peer's `plain_text`.
- **Commit:** 1af7362

**4. [Plan text] No PageUp/PageDown.** The plan listed PageUp/PageDown for Slider. WinUI's `SliderKeyProcess.h` handles neither, so the port does not, and a test asserts it.

**5. [Plan text] Fluent tests live in `crates/uno-theme-fluent/tests/range_fluent.rs`.** Rows that need the real Fluent template (`DefaultProgressBarStyle`, Slider at maximum, constrained sliders, #12401, the ElementTheme ToolTip row) are ported there. port-status accepts a ported row from any crate that cites the test file.

**6. [Tooling] Inventories written without `port-status --capture`.** `--capture` aborts on a pre-existing broken citation in `crates/uno-binding/src/property_path_listener.rs`. The six inventories were written with a script that replicates `run_capture`. Running it on `Given_ToolTip.cs.json` produced no diff, so its output is byte-identical. The issue is logged in `deferred-items.md`.

### Deferred Issues

- **No `contract/ProgressRing.json` (acceptance item not met).** The embedded Fluent ProgressRing style is dropped at load because its template names `AnimatedVisualPlayer` (REND-05, v2, listed in `tracking/xaml-unknowns-baseline.txt`), so no ProgressRing contract can pass until REND-05. This is recorded in `tracking/deviations/08-03-progress-ring-lottie.md`. The owner may prefer adding the player type earlier.
- **Slider contract has no states.** In the contract suite's environment (no system settings provider), the CommonStates storyboards differ only in accent brushes. Disabled targets an `x:DeferLoadStrategy` stub the port's storyboards do not realize, and FocusEngagement animates an attached property. The state names and order are asserted in `range.rs`, and the Fluent states (with accent colours) in `range_fluent.rs`. The loader and storyboard gaps are in `deferred-items.md`.
- **Fluent Slider thumbs use the generic Thumb style.** The loader cannot resolve `{StaticResource SliderThumbStyle}` from the template root's `Grid.Resources`. This is in `deferred-items.md` (uno-xaml).

## Known Stubs

None. Every new type is ported or documented as a v2 deviation; no `todo!()` or placeholder data.

## Threat Flags

None. No new network, file or auth surface. T-08-04 holds for the RangeBase controls: non-finite values are rejected by `validate_set`, values are clamped, and there are tests. ProgressRing follows WinUI: NaN is stored, out-of-range values go to a bound, nothing panics.

## Self-Check: PASSED

- Created files exist (range/*.rs, tests, contracts, deviations, inventories): verified with `git status` and `git show --stat` on 553c79a, 1af7362, 208228e.
- Commits 553c79a, 1af7362, 208228e are ancestors of HEAD.
