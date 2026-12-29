---
phase: 11-popup-event-and-lost-edit-fixes
plan: 15
status: complete
subsystem: layout
tags: [grid, flyouts, menus, mouse, hit-test, scrollbar]
requires: [11-01, 11-13]
provides:
  - a Grid that gives the size of a spanning child to the star tracks before the Auto ones, as WinUI does
  - mouse tests inside open flyouts and menus, with the Fluent theme from the loader and compiled
affects: [every Grid with star and Auto tracks, a spanning child and an infinite measure]
actuals:
  tokens: 6084
  tasks: 2
  commits: 3
  plan_head_before: b188626eb4bd01e5bc8db18e936cf879d6bc3484
  plan_head_after: 88a5eb520242dd4f2ad4487f7bb9f783ea1ba468
tech-stack:
  added: []
  patterns: ["flyout tests send pointer events through the host and its hit test, and never call the control for the step they check"]
key-files:
  created:
    - crates/uno-theme-fluent/tests/flyout_mouse.rs
  modified:
    - crates/uno-element/src/grid.rs
    - crates/uno-element/tests/panels_grid.rs
    - apps/catalog/tests/popup_lifecycle.rs
key-decisions:
  - The scroll bar tests use the system setting "Always show scrollbars", because the bar of an auto-hiding ScrollViewer cannot be reached with the mouse on any page. That defect is reported here and not fixed.
requirements-completed: []
completed: 2026-12-27
---

# Phase 11 Plan 15: Grid sort and the mouse inside flyouts Summary

**A Grid now gives the size of a spanning child to its star tracks before its Auto ones. The invisible corner separator of the Fluent ScrollViewer no longer covers a flyout, so clicks, sub-menus and context menus work inside flyouts and menus. One defect remains outside this plan: with the default setting, no ScrollViewer has a scroll bar that the mouse can use.**

## Commits

| Commit | What |
| --- | --- |
| `c394af80` | test: the failing tests |
| `cb45c010` | fix: the sort in `grid.rs`, one condition and the comment above it |
| `88a5eb52` | test: the scroll tests of a long menu, rewritten (see Open points, 1) |

## The fix

In `sort_definitions_for_span_max_size_distribution`, an Auto definition stopped only behind another Auto one, so it moved in front of the star ones. It now stops behind any non-Auto definition too, as in `Grid.cpp` 1527-1540 and Uno's `Grid.cs` 1627-1640.

## Comparison with Grid.cpp

Read line by line at `14364e6c`. The Rust lines are those after the fix.

| Sort | Grid.cpp | grid.rs | Result |
| --- | --- | --- | --- |
| Span, preferred size | 1463-1504 | 597-625 | Same |
| Span, maximum size | 1515-1556 | 629-654 | **Auto branch was wrong, fixed.** The non-Auto branch was right |
| Overflow | 1568-1590 | 658-679 | Same |
| Star | 1601-1625 | 683-700 | Same, `>=` keeps it stable |

| Caller | Grid.cpp | grid.rs | Result |
| --- | --- | --- | --- |
| `EnsureMinSizeInDefinitionRange`, preferred sort | 513-709, call at 593 | 497-593, call at 539 | Same: Auto minimum sizes taken off first, then equal shares up to the preferred size |
| `EnsureMinSizeInDefinitionRange`, maximum sort | call at 637 | call at 555 | Same: the count of non-Auto definitions assumes that they come first, which the old order broke |
| Calls from `MeasureCellsGroup` | 402, 411 | 950, 959 | Same |
| `ResolveStar` and its six calls | 812-885; 1177, 1185, 1199, 1207, 1218, 1226 | 705-749; 1038, 1051, 1070, 1088, 1102, 1120 | Same, in the same order |
| `DistributeStarSpace`, star sort | 894-946, call at 906 | 752-791, call at 761 | Same |
| `SetFinalSize`, overflow sort | 1342-1452, call at 1427 | 1157-1246, call at 1226 | Same, including the reversed order of the non-star definitions |

`GetPreferredSize` and `UpdateEffectiveMinSize` (`GridDefinitions.h` 87-99) match as well. No other difference was found that a test could show.

`LockDefinitions`/`UnlockDefinitions` (`Grid.cpp` 84-109) are not ported, and **no file in `tracking/deviations` records that**.

## Red tests

Before the fix, with the sizes that failed:

| Test in `panels_grid.rs` | Before | After |
| --- | --- | --- |
| corner cell, rows and columns `*`, Auto | 96x65 at (0,0) | 0x0 at (96,65) |
| rows only | 96x65 at (0,0) | 96x0 at (0,65) |
| columns only | 96x65 at (0,0) | 0x65 at (96,0) |
| star (at most 50) and two Auto tracks (at most 40 and 20) | 38, 38, 20 | 50, 26, 20 |
| Auto before `*` | passed | passes |
| finite measure | passed | passes |

The expected sizes come from the arithmetic in `Grid.cpp`, not from a run.

`flyout_mouse.rs`, with the loader's theme and with the compiled theme. Both gave the same results:

| Test | Before the fix |
| --- | --- |
| a Button in a Flyout, first and second open | FAILED: 0 clicks |
| a right-click in a Flyout opens the ContextFlyout, and its item can be clicked | FAILED |
| the content is the topmost element | FAILED: the separator was 96x65 |
| a MenuFlyoutItem, first and second open | FAILED: 0 clicks |
| a sub-menu by hover, by click, and by a tap | FAILED, all three |
| a long menu with the wheel, by dragging the bar, by holding the arrow | passed |

The three scroll tests are guards. A long menu is limited to the window, so its Grid was measured with a finite size and was right before.

`popup_lifecycle.rs` on the catalog page FlyoutsDialogs, both builds: a click on "Open", and "More" by hover followed by a click on "Settings". Both FAILED before the fix.

With a mouse, the sub-menu opens as soon as the pointer enters the item (deviation 08-11, 5). The click test therefore cannot show that the click opens it. The tap test shows that.

## Goldens

**No candidate changed by a single byte, in either build.** No image pair needs the owner's approval, and nothing under `tests/golden*` or in the image policies was changed.

| Suite | Before | After |
| --- | --- | --- |
| uno-host-headless, hello, catalog, catalog compiled | pass | pass |
| `image-diff --compare-dirs`, compiled against loader | 65 of 65 | 65 of 65 |
| `image-diff --all` | 84 of 84 | 84 of 84 |
| bytes, loader candidates | | 84 files, 0 differ |
| bytes, compiled candidates | | 65 files, 0 differ |

## Checks

| Check | Result |
| --- | --- |
| uno-element, all | 3367 passed, 0 failed, 1 ignored (a doc example in `control_template.rs`, not from this plan) |
| of these, `panels_grid` | 113 passed |
| uno-theme-fluent, loader / compiled | 228 / 233 passed |
| of these, `flyout_mouse` | 10 / 10 passed |
| catalog `popup_lifecycle`, loader / compiled | 13 / 13 passed |
| catalog compiled: `compiled_popups`, `compiled_theme_flip`, `compiled_reachability` | 5, 2, 5 passed |
| clippy with `-D warnings`, core-purity, stub-gate, xaml-check | pass |

No existing test or expectation was changed. `Cargo.lock` is unchanged.

Not run here, as the plan says: the full workspace suite, `port-status`, and the browser references.

## Deviations from Plan

1. **The scroll bar tests do not use the default setting.** The plan asked for a menu that scrolls by dragging its bar and by its arrow. This failed after the fix too, for the reason in Open points, 1. That cause is in a file this plan does not own, and the plan says to stop and report it. The two tests now turn auto-hiding off, and a wheel test covers the default setting.
2. **Two tests were added:** the wheel, and a tap on the sub-menu item.

## Open points

1. **The scroll bar of a ScrollViewer cannot be used with the mouse. This is not fixed.**
   - **Seen:** in a long MenuFlyout and also in a plain ScrollViewer on a page, a press on the thumb starts no drag and the arrow does nothing. The hit test finds the content behind the bar.
   - **Cause:** WinUI's `ScrollViewer::ShowIndicators` (`ScrollViewer_Partial.cpp` 14589) shows the bar when the mouse enters or moves (2639, 2678). `scroll_viewer.rs` never enters the indicator states of its template, which are what sets `ScrollBar.IndicatorMode`. The bar stays in its state `NoIndicator`, where its root is collapsed. No host turns auto-hiding off, so this affects every host.
   - **Correction to 11-VERIFICATION.md:** its remark that ScrollViewers on a page are not affected holds for the separator only.
   - **A fix** belongs in `crates/uno-element/src/scrolling/scroll_viewer.rs`: the pointer handlers, the indicator states and the timer that hides them again. It is probably not small, and it can change images that are taken while the mouse is over a ScrollViewer.
   - **Smallest failing test:** remove `ScrollBar::set_auto_hide_scroll_bars(false)` from `a_long_menu_scrolls_by_dragging_its_scroll_bar`.
   - No deviation or deferred item records it. The orchestrator should decide where it goes before CTRL-01 and CTRL-02 are ticked, because the success criterion "scroll a long menu" holds for the wheel but not for the bar.
2. `LockDefinitions` needs an entry in `tracking/deviations`, or a port.

## Known Stubs

None.

## Self-Check: PASSED

The four files exist, and the three commits are in the history of this branch.
