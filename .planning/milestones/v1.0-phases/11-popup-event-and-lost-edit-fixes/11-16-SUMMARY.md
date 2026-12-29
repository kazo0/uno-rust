---
phase: 11-popup-event-and-lost-edit-fixes
plan: 16
subsystem: ui
tags: [navigation-view, back-button, pane-toggle-button, tooltip, title-bar-padding, fluent]

requires:
  - phase: 11-popup-event-and-lost-edit-fixes
    provides: "11-08: the tooltips and automation names of the NavigationView buttons"
provides:
  - The back, close and toggle buttons of a NavigationView lie side by side or below each other, and each takes its own clicks and shows its own tooltip
  - The pane and the header of a minimal pane leave room for the buttons
  - Pointer and key tests of the pane buttons with the Fluent theme, in both builds
  - Two upstream rows ported and one deviation record
affects: [navigation, catalog shell, browser live scenario, browser measurements]

actuals:
  tokens: 14160
  tasks: 2
  commits: 5  # includes aaf239aa, the first version of this summary
  plan_head_before: b188626eb4bd01e5bc8db18e936cf879d6bc3484
  plan_head_after: 188c18768df126d4c189f8a2b8f32defac0e547b

tech-stack:
  added: []
  patterns:
    - "Row and column definitions of a template are looked up with template_part and their own type"
    - "A test of buttons that can cover each other clicks through the host and reads which button raised Click"

key-files:
  created:
    - tracking/deviations/11-16-navigation-view-title-bar.md
  modified:
    - crates/uno-element/src/navigation/navigation_view.rs
    - crates/uno-element/tests/navigation_view.rs
    - crates/uno-element/tests/navigation_tooltips.rs
    - crates/uno-theme-fluent/tests/navigation_fluent.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.cs.json

key-decisions:
  - "The layout of the pane buttons is computed again after the display mode of the SplitView changes, because the port has no callback for SplitView changes"
  - "The pane title moves to its holder before the margins are computed, in WinUI's order, because the visible holder decides who gets the margin"
  - "An open LeftMinimal pane that is switched to Left shows no back button until the next pane or size change. WinUI's code reads the same way, so the port keeps it"

patterns-established:
  - "The tests compare the drawn template roots of the buttons. In WinUI, too, the slot of the toggle button reaches 4 px into that of the back button"

requirements-completed: []

coverage:
  - id: D1
    description: "A click on the back button raises BackRequested once and leaves the pane alone; the toggle and close buttons move the pane"
    requirement: CTRL-01
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/navigation_fluent.rs (loader and --features compiled)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Each pane button shows its own tooltip on hover and on Tab focus"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/navigation_fluent.rs#pane_buttons_show_their_own_tool_tips"
        status: pass
    human_judgment: false
  - id: D3
    description: "The catalog shell shows the back button above the menu button"
    verification:
      - kind: integration
        ref: "apps/catalog tests catalog_live_win32, catalog_a11y, catalog_focus, catalog_pages"
        status: pass
    human_judgment: true
    rationale: "The shell looks different, and no golden shows it"

duration: about 50min
completed: 2026-12-27
status: complete
---

# Phase 11 Plan 16: The Back, Close and Toggle Buttons of NavigationView Summary

**`UpdateTitleBarPadding` and the rest of `UpdateBackAndCloseButtonsVisibility` are ported, so each pane button can be clicked and shows its own tooltip in Left, LeftCompact, LeftMinimal and Top.**

## Result per pane mode

The same with the loader's theme and with the compiled one.

| Mode | Click on back | Click on toggle | Tooltip, hover and Tab focus |
|------|---------------|-----------------|------------------------------|
| Left, open | BackRequested once, pane unchanged | closes the pane | "Back", "Close Navigation" |
| LeftCompact, closed | BackRequested once, pane unchanged | opens the pane | "Back", "Open Navigation" |
| LeftMinimal, closed | BackRequested once, pane unchanged | opens the pane | "Back", "Open Navigation" |
| LeftMinimal, open | hidden; a click on the close button closes the pane, no BackRequested | not clicked | close and toggle: "Close Navigation", each its own tooltip |
| Top | BackRequested once | hidden | "Back" |

**Why the verification found no size in LeftMinimal:** the back button is hidden while the pane is open, and the close button stands in its place. With a closed pane it had a size also before the fix, and the toggle button covered it there too. So the verification most likely looked at an open pane; its test was deleted, so this last step is not proven.

## Task Commits

1. **Task 1: the layout** - `e5f9a0c6` (test), `aff8e352` (fix)
2. **Task 2: tooltips and records** - `7591865a`, `188c1876` (docs). Its tooltip test is in `e5f9a0c6`, because it fails for Task 1's reason.

## Red tests (D-04)

13 of the 15 new tests in `navigation_fluent.rs` failed on the code before the fix, the same 13 in both builds:

| Test | How it failed |
|------|---------------|
| `left_buttons...`, `left_compact_buttons...`, `left_minimal_buttons...`, `buttons_of_a_default_navigation_view_take_their_own_clicks` | the click on the back button went to TogglePaneButton, no BackRequested |
| `left_minimal_close_button_closes_the_pane` | the click went to TogglePaneButton |
| `pane_buttons_do_not_overlap_and_the_items_start_below_them`, `when_back_button_visible_matches_win_ui_metrics` | the back button at 4..44 lies inside the toggle button at 4..48 |
| `pane_buttons_have_the_margins_and_sizes_of_winui`, `pane_buttons_follow_a_change_of_the_pane_display_mode`, `pane_title_without_a_toggle_button_has_the_margin` | margin 0 |
| `left_minimal_header_starts_beside_the_buttons` | 0, expected 80 |
| `when_back_button_visible_pane_toggle_button_not_clipped` | toggle button at 0, expected 40 |
| `pane_buttons_show_their_own_tool_tips` | "Close Navigation" over the back button |

- `the_parts_that_make_room_for_the_buttons_are_found` and `top_back_button_takes_its_click` passed before, as planned.
- The assertions of the upstream metrics test pass on the old code. It is red only through the overlap check that was added to it, and a comment there says so.
- `pane_button_layout_accepts_templates_without_the_parts` (uno-element, T-11-33) came with the fix and was not run on the old code.

## The two WinUI functions, statement by statement

`UpdateBackAndCloseButtonsVisibility` (NavigationView.cpp:4540-4656):

| Statement | State |
|-----------|-------|
| Return without a template; `BackButtonVisibility` of the template settings | was ported |
| Left padding only in a minimal left pane | ported |
| Toggle button: header row and column from `PaneToggleButtonHeight` (36) and `PaneToggleButtonWidth` (40), fallback 40 | ported; 36 is asserted in both builds |
| Back button: visibility only without a TopNavGrid; left padding | ported; the port wrote the visibility always and so removed the binding |
| Close button: visibility, row height, column, left padding | ported |
| `ContentLeftPadding.Width`, both column widths, `MinHeight` of the header row | ported |
| Row 1 of `PaneContentGrid`: 40, 56 without a back button, else 0 | ported; read only if the row exists |
| Back button states only with a TopNavGrid | ported; the port went there always |
| `UpdateTitleBarPadding` at the end | ported |

`UpdateTitleBarPadding` (4757-4866):

| Statement | State |
|-----------|-------|
| Title bar: `needsTopPadding`, the root check, `topPadding` | not ported: `m_coreTitleBar` is null in win32, so it stays 0 |
| Heights of `TogglePaneTopPadding` and `ContentPaneTopPadding` without a TopNavGrid | not ported: WinUI looks these parts up only when there is a title bar |
| Margin on the pane title holder if visible, else on the toggle button | ported |
| `TopPadding` written only when it changes by more than 0.1 | ported |

Both run again from the callers in the plan's table, including the size change of the pane title holder (1662).

## Verification

| Command | Result |
|---------|--------|
| `cargo test -p uno-theme-fluent` | 233 passed, 0 failed |
| `cargo test -p uno-theme-fluent --features compiled` | 238 passed, 0 failed |
| `cargo test -p uno-element` | 3362 passed, 0 failed, 1 ignored |
| catalog, loader: a11y, focus, pages, live_win32, popup_lifecycle | 59 passed, 0 failed |
| catalog, compiled: theme_flip, reachability, popups | 12 passed, 0 failed |
| Golden tests: headless, hello, catalog, compiled catalog | 9, 2, 14, 14 passed, 0 failed |
| `image-diff --compare-dirs` and `image-diff --all` | no FAIL; 84 goldens, 0 failed. The same before the fix |
| `cargo clippy --workspace --all-targets -- -D warnings`, `core-purity`, `stub-gate`, `xaml-check` | exit 0 |

- **Goldens:** no candidate changed by a byte, in the loader or the compiled build. No golden, reference, policy, threshold or budget was touched.
- **Existing tests:** no expectation changed.
- `Cargo.lock` is unchanged.
- **Not run:** the workspace suite, `cargo xtask size`, and the browser job. `port-status --check` ran only with the partial log of this plan, so it fails for all tests outside that log (1434 violations). None names the two new rows or the new record, and its line for `navigation_view.rs` has 28 of 28 ported tests passing.

## The catalog shell looks different

The shell has the default back button. In a wide window the (disabled) back arrow is now above the menu button, and all pane items start 40 px lower. In a narrow window the arrow and the menu button are side by side, and the page header is no longer cut off at the left edge. Before, the two icons were drawn over each other. No golden shows the shell.

## Deviations from Plan

**1. The overlap check uses the drawn part of each button.** The margin of WinUI is 40, and the back button ends at 44. So the slots of the two buttons overlap by 4 px in WinUI too, and the upstream test asserts exactly these positions. The toggle button draws and takes clicks from 44 on.

**2. One red commit for both tasks,** because the tooltip test fails for Task 1's reason.

**3. The port calls the two functions after a changed display mode of the SplitView, but not the whole `UpdateIsClosedCompact`,** as the plan says under "Watch the order".

## Issues Encountered

None that needed a change in a file of another plan.

## Next Phase Readiness

- **Browser measurement:** `idleWindow` in `tools/wasm/scenarios/measure.mjs:385` clicks the fixed point (120, 200) in the pane of the shell. That was "TextInput" and is now "RangeProgress", a page with endless progress animations, so the idle numbers would no longer be idle. Use y = 240. The file is not in this plan, so it is unchanged.
- **Browser job:** the references are the same page cases as the goldens, which did not change, and the live scenario asks the shell for its positions. Both are from reading; the CI run has to confirm them.
- **Left from an open LeftMinimal pane:** the back button stays hidden until the pane or the size changes. It was so before this plan. WinUI computes the button before it sets `DisplayMode` (2560-2583) and has no later call, so the port keeps it. This is from reading; it was not compared with a running WinUI app.
- **`UpdatePaneToggleSize`** is not ported (see the record). Without a `PaneTitle` the toggle button is 52 wide, and WinUI sets 48. With one, it is as wide as its title, and a long title runs over the content.

## Self-Check: PASSED

The created files exist, and the four task commits are ancestors of HEAD.
