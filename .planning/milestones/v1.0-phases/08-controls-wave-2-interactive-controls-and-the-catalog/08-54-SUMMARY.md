---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 54
subsystem: input
tags: [hit-test, scroll-content-presenter, focus, window-activation, golden]

requires:
  - phase: 08-29
    provides: empty-viewport press on a ScrollViewer still focuses (kept green)
  - phase: 08-39
    provides: hand-off H1 (no initial focus) and H2 (presenter hit outside bounds)
provides:
  - ScrollContentPresenter hit test limited to its render bounds
  - Initial-focus behaviour tests (Page.OnLoaded / SetWindowFocus)
  - Golden driver activates the window after loading content, like the oracle
affects: [08-49, 08-57, catalog goldens]

actuals:
  tokens: 4015
  tasks: 2
  commits: 2
plan_head_before: ea0a738289dd88879f5102690aebe6e649292c80
plan_head_after: afa0e44

tech-stack:
  added: []
  patterns:
    - "Golden driver: set content, run until idle, then InputEvent::Activated, then pump 30 frames (a focused TextBox caret never idles)"

key-files:
  created: []
  modified:
    - crates/uno-element/src/scroll_content_presenter.rs
    - crates/uno-element/tests/hit_test.rs
    - crates/uno-element/tests/focus.rs
    - crates/uno-theme-fluent/tests/xaml_pages.rs
    - apps/catalog/tests/goldens_catalog.rs
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/deferred-items.md

key-decisions:
  - "The golden driver activates after set_content + idle, the oracle's order (new Window { Content = root }; window.Activate()), not before set_content as the plan said. Both reach the first focusable element; this order goes through SetWindowFocus, as the key_link says"
  - "page.rs and focus_manager.rs needed no change: the three behaviour tests pass on HEAD. H1 was the golden driver never activating the window"

requirements-completed: [CTRL-02, A11Y-02]

coverage:
  - id: D1
    description: "A pointer outside a ScrollContentPresenter's bounds never hits it; tapping the first of two TextBoxes focuses the first"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/hit_test.rs#scroll_content_presenter_not_hit_outside_bounds"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/xaml_pages.rs#tap_first_of_two_text_boxes_focuses_first"
        status: pass
    human_judgment: false
  - id: D2
    description: "Hovering ComboSelected on the Dropdowns page puts ComboSelected, not the AutoSuggestBox, in PointerOver"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "apps/catalog/tests/goldens_catalog.rs#dropdowns_hover_puts_combo_selected_in_pointer_over"
        status: pass
    human_judgment: false
  - id: D3
    description: "An activated window gives the first focusable element Programmatic focus; re-activation keeps the focused element"
    requirement: A11Y-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/focus.rs#page_loaded_into_activated_window_focuses_first_focusable"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/focus.rs#window_activated_after_page_load_focuses_first_focusable"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/focus.rs#window_reactivated_keeps_focused_element"
        status: pass
    human_judgment: false
  - id: D4
    description: "catalog-textinput-highcontrast-ts100-100 passes image-diff with the policy unchanged"
    requirement: A11Y-02
    verification:
      - kind: automated_ui
        ref: "cargo xtask image-diff target/golden-candidates/catalog-textinput-highcontrast-ts100-100.png tests/golden/catalog-textinput-highcontrast-ts100-100.png"
        status: pass
    human_judgment: false

duration: 75min
completed: 2026-12-20
status: complete
---

# Phase 08 Plan 54: Input hit test and initial focus (hand-off H1, H2) Summary

**ScrollContentPresenter now takes hits only inside its render bounds, so taps and hovers reach the control under the pointer. The catalog golden driver activates its window like the Uno oracle, which focuses TextEmpty and makes the HighContrast TextInput pair pass (0.2341% -> 0.0000%).**

## Performance

- **Duration:** about 75 min
- **Completed:** 2026-12-20T18:32Z
- **Tasks:** 2
- **Files modified:** 6

## Accomplishments

- `scroll_content_presenter_hit_test_local` returns true only for points in `(0, 0, RenderSize)`. Empty viewport space still takes the pointer, and the 08-29 scroll_viewer and focus suites stay green. Uno only calls `HitTest` inside the element's bounds.
- Named tests:
  - `scroll_content_presenter_not_hit_outside_bounds` (hit_test.rs)
  - `tap_first_of_two_text_boxes_focuses_first` (xaml_pages.rs)
  - `dropdowns_hover_puts_combo_selected_in_pointer_over` (goldens_catalog.rs, from the checker advisory).
  All three fail with the old always-true hook and pass with the fix.
- Three initial-focus behaviour tests in focus.rs, each citing WinUI Page_Partial.cpp / focusmgr.cpp SetWindowFocus and Uno Page.mux.cs / FocusManager.mux.cs.
- `goldens_catalog::render` sends `InputEvent::Activated` through `host.input` after loading the content, mirroring `ElementSceneBase.cs:57-58`.

## Task Commits

1. **Task 1: ScrollContentPresenter hit test limited to its bounds** - `e01d890` (fix)
2. **Task 2: Initial focus on activation; golden driver activates the window** - `afa0e44` (fix)

## Hand-off lines closed (for 08-49)

| Hand-off | Pair(s) | Status |
|----------|---------|--------|
| 08-39 H1 (no initial focus on window activation) | catalog-textinput-highcontrast-ts100-100 (H1 only) | **Closed: PASS** (0.2341% -> 0.0000%) |
| 08-39 H1 | textinput light/dark ts100, dark ts200, light ts150 | H1 part closed. They still fail for R1/H4/H7 (see table) |
| 08-39 H2 (ScrollContentPresenter hit outside bounds) | dropdowns pointerover sheets: the hover now lands on ComboSelected | **Closed** (test D2). The pairs still fail for H3/H5/H6 and the new H8 below |
| 08-39 H2 | textinput focused sheets: the tap now focuses TextFilled itself | **Closed** (test D1). The pairs still fail for H3 (owned by 08-57) |

## Golden percentages (policy unchanged; before = HEAD ea0a738, after = this plan)

| Pair | Before | After |
|------|--------|-------|
| catalog-textinput-light-ts100-100 | 1.8365% FAIL | 0.2523% FAIL |
| catalog-textinput-dark-ts100-100 | 1.8698% FAIL | 0.2903% FAIL |
| catalog-textinput-highcontrast-ts100-100 | 0.2341% FAIL | **0.0000% PASS** |
| catalog-textinput-light-ts150-100 | 3.0253% FAIL | 1.0940% FAIL |
| catalog-textinput-dark-ts200-100 | 2.7135% FAIL | 0.4405% FAIL |
| catalog-textinput-light-ts100-focused-100 | 1.9533% FAIL | 1.9533% FAIL |
| catalog-textinput-dark-ts100-focused-100 | 1.9866% FAIL | 1.9866% FAIL |
| catalog-textinput-highcontrast-ts100-focused-100 | 0.2406% FAIL | 0.2406% FAIL |
| catalog-buttons-light-ts100-100 | 1.0796% FAIL | 1.0796% FAIL (unchanged) |
| catalog-buttons-dark-ts100-100 | 1.1114% FAIL | 1.1114% FAIL (unchanged) |
| catalog-buttons-highcontrast-ts100-100 | 0.7366% FAIL | 0.7366% FAIL (unchanged) |
| catalog-buttons-light-ts150-100 | 1.6333% FAIL | 1.6333% FAIL (unchanged) |
| catalog-buttons-dark-ts200-100 | 2.1936% FAIL | 2.1936% FAIL (unchanged) |
| catalog-buttons-*-pointerover-100 (3 themes) | 1.0796 / 1.1114 / 0.7366% | unchanged |
| catalog-dropdowns-light-ts100-100 (+ pointerover) | 0.1124% FAIL | 1.2320% FAIL |
| catalog-dropdowns-dark-ts100-100 (+ pointerover) | 0.1409% FAIL | 1.2352% FAIL |
| catalog-dropdowns-highcontrast-ts100-100 (+ pointerover) | 0.0209% FAIL | 0.2897% FAIL |
| catalog-dropdowns-light-ts150-100 | 0.1794% FAIL | 1.4964% FAIL |

All other 40 pairs are unchanged. The four passing pairs still pass: flyoutsdialogs-highcontrast (normal and pointerover), settings-highcontrast and tabview-highcontrast.

The focused-sheet pairs did not move. The tap on TextFilled now focuses TextFilled (H2 closed), but its percentage is dominated by H3: the oracle calls `GoToState` without real focus, so TextEmpty keeps its caret in the reference.

## Decisions Made

- **Activation order.** The plan said to activate before `set_content`. I activate after content plus idle, which is the oracle's exact order. Both orders reach the first focusable element. Activating after loading goes through `SetWindowFocus`, which is the plan's key_link.
- **Pumping after activation.** A focused TextBox's caret blink timer keeps the headless host from idling. So after activation the driver pumps 30 frames (0.5 s), as `drive_state` does. That stays inside the caret's first 530 ms visible phase, and the reference shows the caret.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The golden render could no longer reach idle after activation**
- **Found during:** Task 2
- **Issue:** With TextEmpty focused, the caret `DispatcherTimer` is always pending, so `run_until_idle` returned NotIdle and `tiered_matrix_candidates_render` panicked.
- **Fix:** Run until idle before activating, then pump 30 frames after `InputEvent::Activated`.
- **Files modified:** apps/catalog/tests/goldens_catalog.rs
- **Committed in:** afa0e44

**2. [Plan note] TDD: the behaviour tests were green on HEAD**
- The three focus.rs behaviour tests passed without production changes. `page_on_loaded` and `set_window_focus` already implement Page.OnLoaded and SetWindowFocus. The plan says to fix page.rs and focus_manager.rs "only where they fail", so neither was edited. H1's root cause was the golden driver never activating the window.

**3. [Checker advisory] Added `dropdowns_hover_puts_combo_selected_in_pointer_over`**
- Committed with Task 1 (e01d890). It asserts ComboSelected's CommonStates is PointerOver and that the AutoSuggestBox's TextBox part is not.

**Total deviations:** 1 auto-fixed (blocking), plus 2 plan notes.
**Impact on plan:** None on scope. One new divergence is recorded below.

## Issues Encountered

- **New hand-off cause H8: Dropdowns initial focus.** With activation, the port gives ComboSelected Programmatic focus and shows the Fluent `Focused` state (pill, highlight) and the focus rect. The Uno reference shows ComboSelected unfocused, even though the same activation focuses TextEmpty on the TextInput page. As a result, the Dropdowns pairs rose by about 1.1 points. They already failed for H5/H6.
  - I read Uno's `ComboBox.ChangeVisualState`, `Page.OnLoaded` and `SetWindowFocus` and found no explanation.
  - This needs an oracle probe and is logged in `deferred-items.md` for 08-49.
  - Candidate root-cause files: `crates/uno-element/src/dropdowns/combo_box.rs` and `focus_manager.rs`.

## Verify results

- Task 1: `cargo test -p uno-element --test hit_test --test scroll_viewer --test focus` (24 / 58 / 41 passed at the time), `cargo test -p uno-theme-fluent --test xaml_pages` (3 passed), `cargo xtask stub-gate` and `cargo xtask core-purity` (exit 0).
- Task 2: `cargo test -p uno-element --test focus --test focus_tab` (44 / 23 passed), `cargo test -p catalog --test goldens_catalog` (6 passed) `--test catalog_focus` (8 passed) `--test catalog_a11y` (2 passed). The H1-only image-diff gives `differing=0/737280 (0.0000%) RESULT=PASS`, and `git diff --quiet 238bbb3 -- image-diff-policy.toml` exits 0.
- Acceptance: `tap_first_of_two_text_boxes_focuses_first` 1, `scroll_content_presenter_not_hit_outside_bounds` 1, `Activated` in goldens_catalog.rs 1, image-diff exit 0.

## Threat Flags

None. T-08-72 (input routed to the element under the pointer) is covered by `tap_first_of_two_text_boxes_focuses_first`. No packages were installed (T-08-SC).

## Next Phase Readiness

H1 and H2 are closed. 08-57 owns H3 (state-sheet device mismatch). 08-49 owns the new H8 (ComboBox initial-focus visual).

## Self-Check: PASSED

- Commits e01d890 and afa0e44 are ancestors of HEAD.
- All modified files exist.

---
*Phase: 08-controls-wave-2-interactive-controls-and-the-catalog*
*Completed: 2026-12-20*
