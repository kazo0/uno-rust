---
phase: 11-popup-event-and-lost-edit-fixes
plan: 18
status: blocked
subsystem: scrolling
tags: [scrollviewer, scrollbar, mouse, visual-states, theme-resource, measure]
requires: [11-15, 11-16, 11-17]
provides:
  - replayed pointer moves that carry is_generated
  - a ScrollViewer that enters the indicator and separator states of its template; touch works
  - an idle measurement that opens TextInput again, with a test for its click point
affects: [every ScrollViewer with the default auto-hiding setting]
blocked-by: a ThemeResource string is not converted to KeyTime, Duration or TimeSpan (crates/uno-styling/src/theme_resource.rs, outside files_modified)
actuals:
  tokens: 14988
  tasks: 2
  commits: 7
  plan_head_before: 4acf3c1f0b2b5403c189f947a09691bdb8bb3d10
  plan_head_after: 7e251bfd0b5459c6a2f7b633635c4b4b3e3b5df2
tech-stack:
  added: []
  patterns: ["the hide delay is in the template; the control has no timer"]
key-files:
  created:
    - crates/uno-theme-fluent/tests/scroll_indicators.rs
    - tracking/deviations/11-18-scroll-indicators.md
    - .planning/phases/11-popup-event-and-lost-edit-fixes/deferred-items.md
  modified:
    - crates/uno-element/src/input_manager.rs
    - crates/uno-element/src/pointer_input.rs
    - crates/uno-element/src/scrolling/scroll_viewer.rs
    - crates/uno-element/src/scrolling/scroll_bar.rs
    - crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs
    - crates/uno-element/tests/scroll_viewer.rs
    - crates/uno-theme-fluent/tests/flyout_mouse.rs
    - apps/catalog/tests/catalog_pages.rs
    - tools/wasm/scenarios/measure.mjs
key-decisions:
  - The ScrollViewer code is committed although the mouse cases fail, because it breaks no existing test or golden and touch works with it.
requirements-completed: []
completed: 2026-12-27
---

# Phase 11 Plan 18: Scroll bars that the mouse can use Summary

**The goal is not reached: with the default setting the mouse still cannot use a scroll bar.** Tasks 1 and 3 are done. In Task 2 the ScrollViewer now enters the indicator states of its template, but the 2 s delay of the template is 0 s in the port, so the bar hides in the call that shows it. The cause is in `uno-styling`, a file that this plan may not change. **19 new tests fail in each build.** CTRL-01 and CTRL-02 stay open.

## The blocker

The transitions to `NoIndicator` are written as `<DiscreteObjectKeyFrame KeyTime="{ThemeResource ScrollViewerSeparatorContractDelay}">`, and the resource is an `x:String` with the value `00:00:02`.

- `set_theme_resource_with_scope` in `crates/uno-styling/src/theme_resource.rs` resolves the key and writes the string as it is (line 258). The property does not accept a string, and `let _ =` drops the error. The function reports success. `ThemeResourceRef::apply` (139) and the two animated paths (369, 405) do the same.
- A temporary probe, since deleted, read the storyboards in both builds. The key time was 0 with base source `Default`, and the transitions from the two mouse states lasted 0 s. `Duration` and `BeginTime` of the separator animations stayed `Automatic` and 0. A literal `KeyTime="0:0:0.5"` (touch) and `{StaticResource}` strings (ScrollBar template) were right.
- Smallest case, run as a temporary test in both builds: a `DoubleAnimation` in `Page.Resources` with `Duration` and `BeginTime` from an `x:String` `00:00:02`. With `{StaticResource}` both are 2 s. With `{ThemeResource}` they are `Automatic` and 0. In strict mode no diagnostic is recorded, and writing the string with `set_value_with_source` returns `Err(TypeMismatch)`.
- The plan has another way for a None right after a show: go to `NoIndicator` from `Completed` of the indicator storyboard. That does not help here. The hold is in the transition to `NoIndicator`, and that lasts 0 s, so the bar would still hide at once. A timer is forbidden.
- `uno-styling` cannot call the converter: `default_value_converter::convert` and `type_registry::convert_string` are in `uno-binding` and `uno-xaml`, which depend on it. The loader already installs one converter as a function pointer (`install_string_object_converter`), so the same way would fit here. The compiled build must install it too. **This is not tried**, because the plan forbids a change to that file.

**The ScrollViewer on a plain page needs nothing else; the menu path is not verified with a working delay.** In a temporary version of the test page the style came from a copy of the template file, with the 12 `{ThemeResource}` times replaced by their values as literals. All 23 tests of `scroll_indicators.rs` passed, loader and compiled. The two menu tests were not run that way.

The unchanged goldens below show that the committed code does no harm. They do not show that the goldens hold with a working bar, because the mouse bar never stays visible now. The conversion also changes the separator animation. So the goldens must be rendered again after that fix.

## Commits

| Commit | What |
| --- | --- |
| `28793f3e` | test: replayed moves must be marked |
| `f09d1d70` | fix: replayed moves are marked |
| `ec892875` | test: the mouse and the scroll bar |
| `69b3e0ad` | test: the click point of the idle measurement |
| `90f3ed72` | fix: the click point, y 200 to 224 |
| `d6a28e8d` | docs: `deferred-items.md` |
| `7e251bfd` | fix: the indicator states, and the deviation record |

## Red results

| Test | Before the fix | Now |
| --- | --- | --- |
| Task 1, both tests in `uno-element/tests/scroll_viewer.rs` | failed: `is_generated` was false for the replayed move | pass |
| Task 2, `scroll_indicators.rs`, 22 tests, both builds | 17 failed, 5 passed | 23 tests: **17 fail**, 6 pass |
| Task 2, `flyout_mouse.rs`, both builds | the 2 new ones failed: "scrolled to 0 of 910" | **the same 2 fail**, 10 pass |
| Task 3, `the_idle_measurement_opens_text_input_and_leaves_the_pane_at_rest` | failed: the click opened `catalog.RangeProgressPage` | passes |

The tests that fail now, the same in both builds:

- `scroll_indicators.rs`: `dragging_the_thumb_scrolls`, `pressing_the_arrow_scrolls`, `the_thumb_can_be_dragged_and_the_bar_hides_when_animations_are_off`, `a_move_shows_the_bar_for_two_seconds`, `the_bar_stays_without_a_gap_while_the_mouse_moves`, `the_bar_stays_under_the_pointer_and_hides_when_it_goes_to_the_content`, `the_bar_hides_when_the_pointer_leaves_the_scroll_viewer_across_it`, `the_bar_hides_when_the_pointer_leaves_the_window`, `the_bar_stays_while_its_thumb_is_held_outside_the_scroll_viewer`, `the_bar_stays_while_its_thumb_is_pressed_again_without_a_move`, `the_wheel_shows_the_mouse_indicator`, `a_hovering_pen_shows_the_mouse_indicator`, `disabling_a_scroll_viewer_hides_its_bar`, `the_separator_shows_while_the_pointer_is_on_one_of_two_bars`, `a_scroll_viewer_is_idle_while_the_pointer_rests_on_its_bar`, `the_wait_before_the_hide_is_one_deadline`, `an_unloaded_scroll_viewer_leaves_nothing_behind`
- `flyout_mouse.rs`: `a_long_menu_scrolls_by_dragging_its_scroll_bar_that_hides_itself`, `a_long_menu_scrolls_by_holding_the_arrow_of_its_scroll_bar_that_hides_itself`

`a_finger_pan_shows_the_touch_indicator_only` was red and passes now. No existing test changed its expectation.

## Checks

| Check | Passed | Failed | Ignored |
| --- | --- | --- | --- |
| uno-element, all | 3381 | 0 | 1 |
| uno-host-headless, all | 32 | 0 | 0 |
| uno-theme-fluent, all, loader | 250 | **19** | 0 |
| uno-theme-fluent, all, compiled | 255 | **19** | 0 |
| catalog: `catalog_pages`, `catalog_a11y`, `catalog_live_win32`, `popup_lifecycle` | 55 | 0 | 0 |
| catalog compiled: `popup_lifecycle`, `compiled_popups`, `compiled_theme_flip`, `compiled_reachability` | 25 | 0 | 0 |

- Goldens: all render tests pass, and `image-diff --all` gives 84 goldens, 0 failed. **No candidate changed**: all 84 of the loader and all 65 of the compiled build are byte-identical to the copies from before Task 1.
- clippy, core-purity, stub-gate and xaml-check pass. Size is 6,897,152 bytes, 222,822 under the budget. `Cargo.lock` did not change.
- Not run: the full workspace suite, `port-status` and the browser. The orchestrator or CI runs them.

## Fixed coordinates in the catalog shell

- `tools/wasm/scenarios/measure.mjs`, `idleWindow`: the one that 11-16 moved, fixed. The TextInput item is at y 204 to 244 at 1100x800.
- `tools/wasm/scenarios/input-fonts.mjs`: points in its own test scene.
- `playwright.mjs` and `catalog.mjs`: the 1024x720 clip of the screenshots, no click.

Idle figures measured between 11-16 and this plan are of the page RangeProgress and are not valid.

## Upstream tests (D-03)

No upstream test covers this. `Given_ScrollBar.When_Touch_Panned_Then_Thumb_Is_Still_Draggable` needs an option that only Uno has and stays `n/a`. WinUI's `ScrollViewTests` are for ScrollView, which is not in the port. No row in `tracking/` said that the indicator states are missing.

## Deviations from the plan

1. **Stopped at the blocker.** The done condition of Task 2 is not met.
2. **Order of the commits.** Task 3 was committed before the code of Task 2, because it does not depend on it.
3. **One more test and rule:** a second press on the thumb without a move keeps the bar, as `OnScrollBarThumbDragStarted` does (ScrollViewer_Partial.cpp 5473-5490). It needs a handler for `PointerPressed`.
4. **The handlers for Moved, Exited and Pressed also get handled events**, because they are virtual methods in WinUI.
5. **The unload test waits longer than first written.** It allowed 0.1 s. With the literal times, frames were still asked for until 0.2 s after the removal, and until 0.93 s after the page was replaced, when the ScrollViewer was already gone. From the times in the ScrollBar template these are its own storyboards; the owner was not identified directly. The longer waits passed only in the version with literal times. A delay of 2 s that stays behind would still fail the test.
6. **Two more points in the deviation record:** `m_showingMouseIndicators` is not ported, and a panel that scrolls in logical units shows no bar for the wheel without a move.

## Open points

- The conversion in `theme_resource.rs`. After that fix: both builds of `scroll_indicators` and `flyout_mouse`, all goldens, and the "Known defect" paragraph in `tracking/deviations/11-18-scroll-indicators.md` must go.
- The branch has 19 failing tests per build, so a merge now makes the suite red.
- Browser checks for CI: `node tools/wasm/test.mjs catalog --case references`, and in the live case `visit.Buttons.idle`, `edit.focus` and `after.focus`.
- `deferred-items.md` has the ToolTip and CommandBar/AppBar nesting from 11-17.

## Self-Check: PASSED

All seven commits are ancestors of HEAD and all files named above exist. The plan itself is blocked, see the top.
