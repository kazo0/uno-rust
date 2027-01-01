---
phase: 14-text-keys-and-theme-animations
plan: 06
subsystem: animation
tags: [theme-animation, storyboard, tooltip, combobox, template-contract, xaml-compiler]

requires:
  - phase: 14-03
    provides: "The hidden layer that the generators animate"
  - phase: 14-05
    provides: "Dynamic timelines, and a VisualStateManager that plays them or goes to their end"
  - phase: 14-10
    provides: "Bound offsets, and a tooltip that always closes"
provides:
  - "All 16 theme animations are timelines: every Storyboard takes them, from the XAML loader and from the compiler"
  - "The tooltip of the Fluent theme fades in and out; its popup closes when it has faded"
  - "An open ComboBox shows its own text at 50 % (D-08)"
  - "The contract of the ToolTip has its two states, and the contract suite reads the opacity of a visual"
affects: [14-08, 14-09]

actuals:
  tokens: 23494
  tasks: 3
  commits: 6
  plan_head_before: 2c261bd19751ed21df4052528a471e0dba9233f8
  plan_head_after: e545848f896d44aa9d356909779c5ea1977a9c5e

tech-stack:
  added: []
  patterns: []

key-files:
  created:
    - tracking/deviations/14-06-theme-animations-setting.md
    - tracking/deviations/14-06-theme-animations-winui.md
  modified:
    - crates/uno-element/src/theme_animation_base.rs
    - crates/uno-element/src/theme_animations.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/visual_state_manager.rs
    - crates/uno-anim/src/animation.rs
    - crates/uno-xamlc/src/emit/resources.rs
    - crates/uno-theme-fluent/src/compiled/helpers.rs
    - crates/uno-element/tests/theme_animations.rs
    - crates/uno-element/tests/tool_tip.rs
    - crates/uno-element/tests/templates.rs
    - crates/uno-element/tests/visual_state_manager.rs
    - crates/uno-xaml/tests/loader.rs
    - crates/uno-theme-fluent/tests/popup_theme_pages.rs
    - crates/uno-theme-fluent/tests/brush_animations.rs
    - crates/uno-theme-fluent/tests/template_contract.rs
    - crates/uno-theme-fluent/tests/contract/ToolTip.json
    - crates/uno-theme-fluent/tests/contract/ComboBox.json
    - apps/catalog/tests/goldens_catalog.rs
    - tracking/deviations/08-09-combo-box-deviations.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeGeneratedTimeline.cs.json
  deleted:
    - tracking/deviations/07-09-sc1-tooltip-override.md

key-decisions:
  - "ThemeAnimationBase has nothing left and is gone; theme_animation_base.rs keeps the lookup of the targets"
  - "Three tests got more time; the state of a control is reached at the end of its transition, as in WinUI"
  - "DropDownStates of the ComboBox stay out of the contract: the suite does not open the list, and without a length there is nothing to play"

patterns-established: []

requirements: [ANIM-03]
requirements-completed: []

duration: about 155min, with the checks run twice
completed: 2026-12-31
status: complete
---

# Phase 14 Plan 06: The Fluent Theme Animates Summary

**Every Storyboard takes the 16 theme animations now, loaded or compiled. The Fluent tooltip fades in and out in 167 ms, an open ComboBox shows its text at 50 %, and all pictures pass.**

ANIM-03 is not ticked; the orchestrator does that.

## Commits

| Commit | What |
|--------|------|
| edfb30dd | test: theme animations as children of a Storyboard (red) |
| 1fabcdb6 | feat: the switch in uno-element, the guard of the compiler and the generated file, in one commit |
| b2fd4522 | test: three tests wait for a transition that has a length now |
| e2cc8f0e | test: contracts, two deviations, the tracker, one more ported test |
| e545848f | fix: a transition keeps its color when the theme changes |

The count has the first version of this summary in it.

## How it works

`create_theme_animation` installs a `DynamicTimeline` with the generator of the type. That makes it a timeline, so `Storyboard::add_child` takes it, and with it the loader and the compiled helper `timeline`. The guard in `emit/resources.rs` is gone; `xaml-gen` changed `compiled/helpers.rs` only.

A split animation needs its names now. It no longer falls back to the target of the begin, because there is no such begin any more.

## Size

| State | Bytes | Difference |
|-------|-------|------------|
| Start of the phase | 6,950,912 | |
| Before the first change | 6,964,736 | |
| After the switch (1fabcdb6) | 6,964,736 | +0 |
| After the plan | 6,965,760 | +1,024 |

The limit of this plan is +15 KB. The phase is at +14,848 bytes of its 90 KB. `max_bytes` is 7,119,974 and did not change; 154,214 bytes are free.

## Checks

All ran on e545848f, the last commit with code.

| Check | Result |
|-------|--------|
| `cargo test --workspace --no-fail-fast` | 6164 passed, 0 failed, 1 ignored. It has the theme with the loader, the catalog and uno-capi (71) in it |
| `cargo test -p uno-theme-fluent --features compiled` | 502 passed |
| `cargo test -p catalog --features compiled` | 110 passed, with the 5 tests of compiled_popups |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `port-status --check` with the log, phases 1 to 9 closed | exit 0 |
| `stub-gate`, `core-purity`, `skia-gate`, `xaml-check`, `template-contract --check` | exit 0 |
| `image-diff --all` | 83 pictures pass, 0 failed; one more was not rendered in this run |
| Browser: `build.ps1 -Mode Adapter`, `test.mjs surface` | ADAPTER_SMOKE_OK (the script prints it only after ADAPTER_OK), SURFACE_OK with 168 assertions |
| goldens, Cargo.lock, size-budget.toml against 967c93ac | no difference |
| `src/compiled` and `apps/catalog/src/generated` against 967c93ac | only helpers.rs |

The pictures of the range page differ in 26 of 735,232 pixels at most, the same number as in version 1.

## Acceptance criteria

| Criterion | Evidence |
|-----------|----------|
| Only helpers.rs is generated anew | last row above |
| One commit for uno-element, the guard and the generated file | 1fabcdb6 |
| The contract of the ToolTip fails with the guard back | **It does not.** See below |
| Both deviations name a test | the `evidence:` lines |
| Goldens and budget unchanged | empty diff |
| Tests with another wait | table below |
| Size after the plan and sum of the phase | table above |

**The guard.** It asks whether the child is a timeline. That is true for a theme animation now, so putting it back changes nothing: tried, both contract tests stay green. A second trial drops the theme animation in the loader and in the compiled helper. Both contract tests are red then: `tests/contract/ToolTip.json: group "OpenStates": no state has a setter or storyboard target`. Both trials were put back.

## Tests with another wait

What they expect did not change.

| Test | Old | New |
|------|-----|-----|
| `brush_animations.rs` `a_progress_bar_with_an_error_follows_the_theme` | 30 frames (0.5 s) before and after the theme change | 90 frames (1.5 s) |
| `goldens_catalog.rs` `progress_states_do_not_change_subsequent_captures` | looks at the page after 29 frames | 60 frames more |
| `template_contract.rs` `toggle_switch_tap_and_drag_drive_the_fluent_states` | none after the tap and after the drag | 20 frames (0.33 s) each |

The reason is the same in all three. The transition into the state holds a `RepositionThemeAnimation`. Its storyboard had no length before, so the state came at once. Now it takes 200 ms, and WinUI sets `CurrentState` only when a transition is over.

The ProgressBar takes longer: its transition has no `GeneratedDuration`, and WinUI gives the color animation that it generates the default length of one second (`DynamicTransitionStoryboardGenerator.cpp:31-41`, `NULL_DURATION_DEFAULT`). The port does the same.

The files that the plan calls likely (`popup_lifecycle.rs`, `compiled_popups.rs`, `flyout_pages.rs`) needed nothing. `compiled_popups.rs` runs only with the feature `compiled`; that run is in the table of checks.

## A fault that was found and fixed

**[Rule 1 - Bug] A ProgressBar with an error lost its red when the theme changed during its transition.** It showed the normal accent color for the rest of the second.

- **Cause 1:** the theme walk went through the storyboards of the states and transitions, but not through the generated one that runs. In WinUI that one is in the collection of the active storyboards, which belongs to the tree (`VisualStateManagerDataSource.cpp:366-376`), so the walk reaches it. `notify_groups_theme_changed` does the same now.
- **Cause 2:** an animation that goes on with the brush of the new theme took the new base color as its start, so the color jumped. It keeps its start now. WinUI does not replace the animated brush at all.
- **Test:** `a_progress_bar_with_an_error_never_loses_its_color`. Red before: "theme 0 to 1, frame 0: Color { a: 255, r: 118, g: 185, b: 237 } is not the red of an error". Red with the first cause fixed only: "theme 1 to 0, frame 0: Color { a: 254, r: 131, g: 121, b: 160 }".
- **Commit:** e545848f

## Red runs

**The Storyboard refuses**, 24 tests in theme_animations, 6 in tool_tip, 8 in visual_state_manager, 2 in templates and 2 in loader:

- "a Storyboard takes a theme animation: InvalidArgument"
- "child: InvalidArgument"
- loader: "FadeIn: <string>:1:134: Children: InvalidArgument"

**The Fluent tooltip**, loaded and compiled: "round 0, opening: 1". The visual was at its end at once.

**The contract**, with the two states listed and the old suite: `tests/contract/ToolTip.json: group "OpenStates": no state has a setter or storyboard target`, with both backends.

**The three waits**, before they were changed:

- ProgressBar: "from theme 0 to 1", left (118, 185, 237), right (254, 152, 164)
- catalog: "error", left [195, 42, 27, 254], right [196, 43, 28, 255]
- ToggleSwitch: left Some("Dragging"), right Some("On")

## What was looked for

- **A transition that cannot begin never ends.** A temporary message at every failed begin of a storyboard, over all tests of the theme (both backends) and of the catalog, gave none. The compiled theme reports no timeline that it could not add. So no real template meets this in the tests, and nothing was changed for it.
- **A list or tooltip without its shadow** (14-03). The open list was drawn with and without its split animation: only the text of the box differs. The clip of the list stays at its bounds, and nothing that is drawn today is cut by it.

## Threats

| Threat | Evidence |
|--------|----------|
| T-14-17, a popup that stays | `a_fade_does_not_hold_the_popup_when_animations_are_off`, `a_tool_tip_that_is_hidden_while_it_fades_closes`, the missing target in `a_close_that_nothing_would_end_ends_at_once` |
| T-14-18, loader and compiler differ | one commit, the same test with both backends, `xaml-check` |
| T-14-19, objects that stay | `a_tool_tip_that_opens_and_closes_leaves_no_object_behind` (50 times), `a_theme_animation_leaves_no_object_behind` |
| T-14-SC, packages | none added, Cargo.lock unchanged |

## Deviations from Plan

- **More files than the plan lists:** `tests/templates.rs` and `tests/visual_state_manager.rs` used functions that are gone; `brush_animations.rs` and `goldens_catalog.rs` needed more time; `08-09-combo-box-deviations.md` had the same wrong reason as the contract of the ComboBox.
- **A fix in the VisualStateManager and in uno-anim**, see "A fault that was found and fixed".
- **The trial with the guard** says nothing any more; another one took its place, see above.
- **`When_Not_Theme_Generated_Begin_Is_Dispatched` is ported.** The value of a key frame that is bound right after the begin counts. It passed at once. `When_Retargeted_Old_Registration_Is_Removed` stays out: WinUI and the port refuse a new target until the storyboard is stopped (Timeline.cpp:1116), Uno does not.

## Known Stubs

None.

## Doubtful

- **One thing moves when a page is loaded**, against the plan's "nothing fades when a page is loaded": the bar of a determinate ProgressBar slides in from the left for 200 ms. A bar of 200 units starts about 47 units to the left. WinUI goes through the same two states with transitions when the bar gets its size (`controls/dev/ProgressBar/ProgressBar.cpp:109-165`), so this follows its code; it was not compared with a running WinUI app. The pictures are taken after it, but the one-second color animation of the bar with an error still runs then; its red is one level off, inside the tolerance.
- **No fade was looked at in a window or in a browser.** The tests read the opacity of the visual frame by frame; the browser check covers build and surface.
- Everything ran on Windows x64 only.

## Notes for later plans

**14-08**
- The end of SplitOpen counts already: the text of the box is at 50 % while the list is open, and the list itself appears whole. Its movement is what 14-08 adds.
- `TemplateSettings.DropDownOpenedHeight` is 0 until the list has been open. With a length of 0 a split animation plays nothing.
- After a split animation the element keeps a clip at its bounds. A shadow that is drawn for the list one day would be cut.

**14-09, what the owner should see**
- A tooltip, for example on the menu button at the top left of the catalog: it fades in and out in 167 ms, on Windows and in the browser.
- A ComboBox: its own text is at 50 % while the list is open. The list does not move yet.
- A ToggleSwitch that is dragged and let go, and the bars on the page RangeProgress each time the page is opened: the knob and the bars slide to their place in 200 ms.
- With animations off nothing fades. No host reads the setting of the system yet (phase 18).

## Self-Check: PASSED

- The commits exist on the branch.
- Every test that this summary names exists.
