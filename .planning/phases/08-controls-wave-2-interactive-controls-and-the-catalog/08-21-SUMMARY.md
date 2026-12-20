---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 21
subsystem: testing
tags: [accessibility, a11y, keyboard, focus-visual, high-contrast, text-scale, automation-peers, ci, port-status]

requires:
  - phase: 08-19
    provides: catalog shell, pages and the settings apply() path
  - phase: 08-20
    provides: catalog golden pipeline (goldens_catalog.rs, image-diff --all)
  - phase: 08-18
    provides: HighContrast and text-scale foundation, A11Y scope decision
provides:
  - apps/catalog/tests/catalog_a11y.rs (keyboard-only, focus-visual, theme and text-scale pass with a gap ratchet)
  - crates/uno-element/tests/automation_tier2.rs (cross-family peer pattern suite)
  - CI gates for the catalog, its a11y suite, catalog golden candidates, automation_tier2 and high_contrast
  - Phase 8 tracker queue closed (no awaiting:08-NN / awaiting:phase8 rows)
  - RepeatButton keyboard click fix
affects: [phase-9, v2-a11y-03, theme-re-resolution, navigation-view-focus]

actuals:
  tokens: 31000
  tasks: 3
  commits: 3
plan_head_before: b1f9194cca881317c7732ed834481efde588bc50
plan_head_after: 602170a85aa1cd600a68f2a14c5ca5382e470872

tech-stack:
  added: []
  patterns:
    - "A11y gap ratchet: known failures listed with reasons; a new failure fails, a fixed gap fails until its entry is removed"
    - "Keyboard walks bounded by MAX_TAB_STOPS; fixed frame pumping after keys (caret blink never idles)"

key-files:
  created:
    - apps/catalog/tests/catalog_a11y.rs
    - crates/uno-element/tests/automation_tier2.rs
    - tracking/deviations/08-21-a11y-scope.md
  modified:
    - .github/workflows/ci.yml
    - apps/catalog/Cargo.toml
    - crates/uno-element/src/button.rs
    - crates/uno-element/src/scrolling/repeat_button.rs
    - crates/uno-element/tests/dropdowns.rs
    - tracking/upstream-tests/** (32 inventories)
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/deferred-items.md

key-decisions:
  - "Theme/text-scale content checks use a ratchet of recorded gaps instead of weakening the check; image-diff thresholds untouched"
  - "102 remaining awaiting:08-NN rows re-dispositioned awaiting:v2 with their original engine blockers; 3 ComboBox IsEditable rows ported"
  - "Shift+Tab order compared exactly on page stops; the shell NavigationView entry is compared by count (OnRepeaterGettingFocus not ported, recorded)"

patterns-established:
  - "KnownGap ratchet in catalog_a11y.rs for A11Y regressions"

requirements-completed: [A11Y-02, CTRL-02, CTRL-03]

coverage:
  - id: D1
    description: "Tab reaches every interactive control on all 11 catalog pages; focus cycles (no trap); Shift+Tab reverses page order"
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: "apps/catalog/tests/catalog_a11y.rs#tab_reaches_every_interactive_control_on_every_page, shift_tab_walks_the_focus_order_backwards"
        status: pass
    human_judgment: false
  - id: D2
    description: "Enter/Space/arrows/Home/End activate buttons, toggles and Slider; keyboard focus shows the focus visual on every page"
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: "apps/catalog/tests/catalog_a11y.rs#enter_and_space_click_focused_buttons, space_toggles_focused_toggle_controls, arrows_home_and_end_drive_a_focused_slider, keyboard_focus_shows_a_visible_focus_visual_on_every_page"
        status: pass
    human_judgment: false
  - id: D3
    description: "Themes and text scales leave no invisible or clipped text beyond the recorded gaps (HighContrast text currently invisible on every page)"
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: "apps/catalog/tests/catalog_a11y.rs#themes_leave_no_invisible_text_on_any_page, text_scales_leave_no_clipped_text_on_any_page"
        status: pass
    human_judgment: true
    rationale: "The suite passes only by ratcheting known gaps; the live HighContrast switch leaves all page text black on black, which a human must accept as a Phase 8 gap or send to a gap-closure plan"
  - id: D4
    description: "Every Tier 2, NavigationView and TabView peer reports its control patterns"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/automation_tier2.rs#every_tier2_peer_reports_its_patterns"
        status: pass
    human_judgment: false
  - id: D5
    description: "CI wires catalog build, catalog_pages + catalog_a11y, automation_tier2, high_contrast, catalog golden candidates before image-diff --all, port-status --closed-phase phase8"
    verification:
      - kind: other
        ref: ".github/workflows/ci.yml (yaml.safe_load ok); cargo xtask image-diff --all locally: 82 goldens, 65 failed (catalog, pre-existing)"
        status: fail
    human_judgment: true
    rationale: "The image-diff job will stay red on the 65 catalog goldens (08-20 rendering gaps) until those gaps are fixed; thresholds were not weakened"
  - id: D6
    description: "Phase 8 tracker gate: no awaiting:08-NN / awaiting:phase8 rows; port-status --check and --closed-phase phase8, 08-01..08-21 pass"
    requirement: CTRL-03
    verification:
      - kind: other
        ref: "cargo test --workspace --no-fail-fast (4106 passed, 0 failed, 1 ignored) | tee target/test.log; cargo xtask port-status --check --test-log target/test.log; --closed-phase loop"
        status: pass
    human_judgment: true
    rationale: "102 rows were closed by re-dispositioning them to awaiting:v2 rather than porting; whether those engine gaps (theme walk, CoerceIsEnabled, TryFocusAsync harness, accelerators, ViewManager focus pinning) belong in v2 or a Phase 8 gap-closure plan is a scope call for the user"

duration: 80min
completed: 2026-12-20
status: complete
---

# Phase 8 Plan 21: Catalog Accessibility Pass, CI Wiring and Phase 8 Gate Summary

**Keyboard-only/focus-visual/theme/text-scale catalog suite with a gap ratchet, a cross-family automation peer pattern suite, a RepeatButton keyboard-click fix, CI catalog/golden/a11y gates, and the Phase 8 tracker queue closed (3 rows ported, 102 deferred to v2 with their blockers)**

## Performance

- **Duration:** about 80 min
- **Started:** 2026-12-20T00:23:10Z
- **Completed:** 2026-12-20T01:43Z
- **Tasks:** 3
- **Files modified:** 41

## Accomplishments

- `catalog_a11y.rs` (8 tests, all passing): Tab alone reaches every interactive control on all 11 pages with no focus trap. Shift+Tab reverses each page's order. Enter/Space click Button, RepeatButton and HyperlinkButton. Space toggles ToggleButton, CheckBox and ToggleSwitch and checks RadioButton. Arrows/Home/End drive Slider. Keyboard focus draws the system focus visual (outer and inner rectangles, with pixels changing) on every page. The Light/Dark/HighContrast and 100/150/200% passes check for invisible and clipped text against a ratchet of recorded gaps.
- `automation_tier2.rs` (4 tests): 26 control types report their WinUI patterns. ProgressRing reports RangeValue only while it is determinate, as in WinUI.
- Bug found by the pass and fixed: RepeatButton never clicked from the keyboard, because its KeyDown/KeyUp handlers replaced ButtonBase's instead of chaining to them.
- CI: added a catalog build, `catalog_pages` + `catalog_a11y`, `automation_tier2`, `uno-styling high_contrast`, `port-status --closed-phase phase8`, and a catalog golden render step before `image-diff --all`. All existing gates are kept.
- Tracker: ported the 3 `Given_ComboBox` IsEditable rows. Re-dispositioned 102 rows to `awaiting:v2:<original blocker>`. No `awaiting:08-NN` or `awaiting:phase8` row remains.

## Task Commits

1. **Task 1: catalog a11y + tier2 peer suites** - `2daf84e` (test, includes the RepeatButton fix)
2. **Task 2: CI catalog/golden/a11y jobs** - `b1720e8` (ci)
3. **Task 3: tracker reconciliation and phase gate** - `602170a` (chore)

## Verification (run locally, Windows, private target dir)

- `cargo test -p catalog --test catalog_a11y`: 8 passed.
- `cargo test -p catalog --test catalog_pages`: 15 passed.
- `cargo test -p uno-styling --test high_contrast`: 8 passed.
- `cargo test -p uno-element --test automation_tier2 --test dropdowns --test buttons --test scroll_primitives --test scroll_bar`: all passed.
- `cargo test --workspace --no-fail-fast`: 4106 passed, 0 failed, 1 ignored.
- `cargo xtask port-status --check --test-log target/test.log`: exit 0. `--closed-phase` for `phase8` and `08-01`..`08-21`: all exit 0.
- `cargo xtask stub-gate` and `core-purity`: exit 0. `cargo clippy -p catalog -p uno-element --all-targets -D warnings`: clean.
- **`cargo xtask image-diff --all`: FAILS.** 82 goldens, 65 failed. The 17 existing goldens pass; all 65 catalog goldens fail on the pre-existing 08-19/08-20 rendering gaps. Thresholds were not changed, so the CI image-diff job will be red until those gaps are fixed.

## Decisions Made

- The theme and text-scale content checks report pre-existing rendering gaps through a `KnownGap` ratchet instead of excluding pages or loosening the check. An unexpected failure fails the suite, and so does a listed gap that no longer reproduces.
- The keyboard order is compared exactly on page stops. The shell NavigationView entry is compared by stop count only, because WinUI's `OnRepeaterGettingFocus` is not ported.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] RepeatButton ignored Enter and Space**
- **Found during:** Task 1 (`enter_and_space_click_focused_buttons`)
- **Issue:** `repeat_button.rs` registered its own KeyDown/KeyUp handlers, which replaced ButtonBase's press/click logic instead of chaining to it (WinUI `RepeatButton::OnKeyDown`/`OnKeyUp` call `RepeatButtonGenerated::OnKeyDown`/`OnKeyUp`).
- **Fix:** chained to `button::on_key_down`/`on_key_up` in WinUI order and made those two functions `pub(crate)`.
- **Verification:** catalog_a11y Enter/Space test; the buttons, scroll_primitives and scroll_bar suites still pass.
- **Committed in:** 2daf84e

**2. [Rule 3 - Blocking] uno-host dev-dependency for catalog tests**
- Shift+Tab needs `InputEvent::with_modifiers`. Added `uno-host` (a workspace crate, D-10) to catalog's dev-dependencies.

### Scope deviations (recorded, not fixed)

- **Theme/text-scale ratchet entries.** These are listed in `tracking/deviations/08-21-a11y-scope.md` and `deferred-items.md`:
  - After a live switch to HighContrast, TextBlock text is black on black on every page.
  - Icon glyphs draw nothing because the headless font set has no Segoe Fluent Icons.
  - InfoBar and AppBarButton text is not drawn.
  - GridView items are clipped.
  - The AutoSuggestBox placeholder is clipped at 200%.
- **Tracker.** 102 rows went to `awaiting:v2` rather than being ported. Their blockers are engine features no Phase 8 plan implements: the theme re-resolution walk, `CoerceIsEnabled`, the TryFocusAsync/TryMoveFocusAsync harness, keyboard-accelerator tooltips and Button.Flyout accelerators, ViewManager focus pinning, effective viewport under transforms and clips, XAML-loaded pages in crates that cannot depend on uno-xaml, ProtectedCursor, and multi-contact manipulation. The plan allows this ("awaiting:v2 with a recorded reason"). Many of those rows had been parked for an "08-21 theme walk" that this plan's tasks never included, so the user may prefer a Phase 8 gap-closure plan over v2.
- `Given_FrameworkElement_FocusVisuals.cs.json` needed no change: all 10 rows were already `ported`.

## Issues Encountered

- `run_until_idle` never settles once a TextBox holds focus, because the caret blink timer keeps running. The keyboard helper pumps 12 fixed frames instead.

## Next Phase Readiness

- The Phase 8 tracker gate passes. CI enforces the catalog and a11y suites.
- Open: the catalog image-diff failures (08-20) and the live HighContrast text readability gap. Both block a fully green CI image-diff job and a meaningful HighContrast experience.

---
*Phase: 08-controls-wave-2-interactive-controls-and-the-catalog*
*Completed: 2026-12-20*

## Self-Check: PASSED

All created files exist; commits 2daf84e, b1720e8, 602170a, dc863e4 are on HEAD; 0 awaiting:08-NN/phase8 tokens remain.
