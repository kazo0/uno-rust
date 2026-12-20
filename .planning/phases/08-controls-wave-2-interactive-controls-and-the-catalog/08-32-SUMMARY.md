---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 32
subsystem: testing
tags: [xaml-loader, fluent-theme, headless-host, split-view, adaptive-trigger, resource-dictionary]
gap_closure: true
status: complete

requires:
  - phase: 08
    provides: 08-28 (wave dependency); uno-theme-fluent install(); XamlReader (06); HeadlessHost (03)
provides:
  - crates/uno-theme-fluent/tests/support/mod.rs — load_page / load_page_wrapped / load / install_fluent: XAML markup through XamlReader under XamlControlsResources, mounted in a headless window and run until idle
  - crates/uno-theme-fluent/tests/xaml_pages.rs — home for XAML-page upstream rows
  - Given_SplitView When_AdaptiveTrigger_Inline_Deactivates_Content_Spans_Full_Width ported (both DataRows)
  - Given_ResourceDictionary When_XamlControlsResources ported
  - tracking/README.md note on where XAML-page / Fluent tests live
affects: [08-37, 08-44, 08-46, G4, G9]

actuals:
  tokens: 3000
  tasks: 2
  commits: 2
plan_head_before: a1186ebc035329bf8944e218e5c70b948a368f66
plan_head_after: 4beb67b

tech-stack:
  added: []
  patterns:
    - "Upstream rows that need XAML pages or the Fluent theme go in crates/uno-theme-fluent/tests/*.rs with `mod support;` and support::load_page(xaml, size)"
    - "UITestHelper.WaitFor(cond, timeoutMS) on a storyboard-driven event = host.pump_frames(timeout/16.67ms); run_until_idle does not wait for running storyboards"

key-files:
  created:
    - crates/uno-theme-fluent/tests/support/mod.rs
    - crates/uno-theme-fluent/tests/xaml_pages.rs
  modified:
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_SplitView.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionary.cs.json
    - tracking/README.md

key-decisions:
  - "No Cargo.toml change: uno-host-headless was already a uno-theme-fluent dev-dependency (08-23), so G8's harness needs no new edge at all"
  - "The harness loads markup with XamlReader::load (the string entry point of the same Phase 6 loader the catalog's LoadComponent uses) and installs Fluent exactly as the catalog shell's install_fluent does"

requirements-completed: [CTRL-02]

coverage:
  - id: D1
    description: "XAML-page harness under the Fluent theme in a headless window"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/xaml_pages.rs#when_adaptive_trigger_inline_deactivates_content_spans_full_width"
        status: pass
    human_judgment: false
  - id: D2
    description: "Given_SplitView When_AdaptiveTrigger_Inline_Deactivates_Content_Spans_Full_Width ported and passing"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "cargo test -p uno-theme-fluent --test xaml_pages"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check"
        status: pass
    human_judgment: false
  - id: D3
    description: "Given_ResourceDictionary When_XamlControlsResources ported and passing; README documents the location"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/xaml_pages.rs#when_xaml_controls_resources"
        status: pass
      - kind: other
        ref: "grep -q load_page tracking/README.md"
        status: pass
    human_judgment: false

duration: 64min
completed: 2026-12-20
---

# Phase 8 Plan 32: XAML-page test harness (G8) Summary

**`support::load_page` in crates/uno-theme-fluent/tests loads XAML through XamlReader under XamlControlsResources into a HeadlessHost window; the SplitView AdaptiveTrigger row and When_XamlControlsResources are ported there and pass.**

## Performance

- **Duration:** 64 min
- **Started:** 2026-12-20T08:50:50Z
- **Completed:** 2026-12-20T09:54:34Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments
- XAML-page harness: `install_fluent`, `load`, `load_page(xaml, size)`, `load_page_wrapped(xaml, size, wrap)` (the wrapper hosts the root in a UserControl, as the upstream SplitView row does).
- `when_adaptive_trigger_inline_deactivates_content_spans_full_width`: both DataRows (start closed / start open). XAML VSM with an AdaptiveTrigger setter `SplitView.DisplayMode=Inline` applies through the Fluent SplitView template; content sits at x=150 inline, then raising MinWindowWidth to 100000 drops the setter, DisplayMode returns to Overlay, the pane stays open and the content spans the full 300 px.
- `when_xaml_controls_resources`: `ResourceKey::type_key(Button)` is in XamlControlsResources and resolves to a Style.
- tracking/README.md "Where XAML-page tests live" section names `support::load_page`.

## Task Commits

1. **Task 1 (tracer): XAML page harness + SplitView AdaptiveTrigger row** - `287f85a` (test)
2. **Task 2: When_XamlControlsResources + README** - `4beb67b` (test)

## Verification

- `cargo test -p uno-theme-fluent --test xaml_pages`: `test result: ok. 2 passed; 0 failed`
- `cargo xtask port-status --check`: exit 0, 0 violations (after each task)
- `cargo xtask stub-gate`: exit 0; `cargo xtask core-purity`: exit 0
- Given_SplitView.cs.json `awaiting:v2` count: 1 -> 0. Given_ResourceDictionary.cs.json `not ported at the Phase 8 close`: 1 -> 0.
- Tracer gate (end-of-phase, automated-only verify): re-ran green before Task 2.

## Files Created/Modified
- `crates/uno-theme-fluent/tests/support/mod.rs` - load_page harness
- `crates/uno-theme-fluent/tests/xaml_pages.rs` - the 2 ported rows
- `tracking/upstream-tests/.../Given_SplitView.cs.json`, `.../Given_ResourceDictionary.cs.json` - rows flipped to `ported`
- `tracking/README.md` - XAML test location note

## Decisions Made
- `crates/uno-theme-fluent/Cargo.toml` listed in files_modified was not changed: `uno-host-headless` was already a dev-dependency (added by 08-23). No new dependency edge of any kind.
- `UITestHelper.WaitFor(() => opened, 5000)` is mapped to `pump_frames(300)` (5 s on the 16.67 ms fake clock): PaneOpened is raised when the DisplayModeStates transition storyboard completes, and `HeadlessHost::run_until_idle` reports idle while a storyboard is still running. `Task.Delay(500)` maps to `pump_frames(30)`.

## Deviations from Plan

**1. [Rule 3 - Blocking] port-status "asserts nothing" for a delegating test**
- **Found during:** Task 1
- **Issue:** The first version ran each DataRow through a helper fn; port-status checks that the mapped test fn's own body contains `assert`, so it reported the row as asserting nothing.
- **Fix:** The DataRows are a `for start_open in [false, true]` loop inside the test fn body.
- **Committed in:** 287f85a

**Total deviations:** 1 auto-fixed (blocking). **Impact:** none on behaviour; plan scope unchanged.

## Issues Encountered
- `HeadlessHost::run_until_idle` does not wait for running storyboards (noted above). Not changed here: the upstream test waits with an explicit timeout, which pump_frames reproduces. Later XAML-page rows that wait on storyboard completion should pump frames the same way.

## Next Phase Readiness
- 08-37, 08-44, 08-46 (G4/G9 XAML-page rows) can add `mod support;` test files in crates/uno-theme-fluent/tests.

## Self-Check: PASSED
- FOUND: crates/uno-theme-fluent/tests/support/mod.rs, crates/uno-theme-fluent/tests/xaml_pages.rs
- FOUND commits: 287f85a, 4beb67b

---
*Phase: 08-controls-wave-2-interactive-controls-and-the-catalog*
*Completed: 2026-12-20*
