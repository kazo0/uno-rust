---
phase: 11-popup-event-and-lost-edit-fixes
plan: 04
subsystem: ui
tags: [theming, popup, flyout, menu-flyout, tooltip, high-contrast, textblock]

requires:
  - phase: 11-popup-event-and-lost-edit-fixes
    provides: "11-01: flyouts placed at open and on SizeChanged; popup_lifecycle.rs. 11-03: tooltips registered from the property"
  - phase: 08-control-catalog
    provides: the theme walk (08-36)
provides:
  - A theme or system-settings change reaches the open popups that have no parent
  - A popup that opens after any theme change is refreshed once with the current theme
  - Flyouts, menus, sub-menus and tooltips take the nearest RequestedTheme above their target or owner, and follow it while open
  - An open tooltip that changes size is placed again, at the pointer position it opened with
  - A TextBlock with a default Foreground is drawn again on a live theme change
affects: [11-07, 11-09, 11-14, popups, theming]

actuals:
  tokens: 21157
  tasks: 3
  commits: 7
  plan_head_before: 73649c37d809805e214ce4ccb3c1bf8227767ac6
  plan_head_after: b918cec877732f50a1dab92314f91ade6ac2c9e2

tech-stack:
  added: []
  patterns:
    - "uno-styling gets parentless popups through an installed function pointer (install_theme_popups), like the text-scale handler"
    - "popup::forward_requested_theme is the one place that gives a popup's child the theme of its owner"

key-files:
  created:
    - crates/uno-element/tests/popup_theme.rs
  modified:
    - crates/uno-styling/src/framework_theming.rs
    - crates/uno-props/src/theming.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/popup.rs
    - crates/uno-element/src/popup_root.rs
    - crates/uno-element/src/text_block.rs
    - crates/uno-element/src/flyout_base.rs
    - crates/uno-element/src/menu_flyout_sub_item.rs
    - crates/uno-element/src/tool_tip.rs
    - crates/uno-element/tests/tool_tip.rs
    - apps/catalog/tests/popup_lifecycle.rs

key-decisions:
  - "The refresh of an opening popup runs before its child enters the tree, so that the content does not go through the old theme with extra events"
  - "When the owner has no requested theme any more, the forwarded value is cleared instead of set to Default, so a style value set since then applies"
  - "Open tooltips and sub-menus follow a theme change of their owner (Uno for tooltips); WinUI forwards to them only at open"

patterns-established:
  - "The handler on a target or owner exists only while the popup is open"

requirements-completed: [TREE-08, RES-05, A11Y-02]

coverage:
  - id: D1
    description: "Open popups of FlyoutsDialogs have the pixels of a fresh host after light, dark, high contrast, light; so do reopened ones for each pair of themes"
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: "apps/catalog/tests/popup_lifecycle.rs#an_open_popup_follows_the_theme (loader and --features compiled)"
        status: pass
      - kind: integration
        ref: "apps/catalog/tests/popup_lifecycle.rs#a_reopened_popup_matches_a_fresh_one (loader and --features compiled)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Parentless popups hear ActualThemeChanged once, also when opened after the change, and a handler may open and close popups during the walk"
    requirement: RES-05
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/popup_theme.rs"
        status: pass
    human_judgment: false
  - id: D3
    description: "Flyout, MenuFlyout and ToolTip take the nearest RequestedTheme above their owner, follow it while open, keep a theme the app set, and leave no handler behind"
    requirement: RES-05
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/popup_theme.rs"
        status: pass
    human_judgment: false
  - id: D4
    description: "An open tooltip that grows stays in the window and off its owner"
    requirement: TREE-08
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/tool_tip.rs#size_changes"
        status: pass
    human_judgment: false

duration: 45min
completed: 2026-12-27
status: complete
---

# Phase 11 Plan 04: Popup Themes Summary

**Theme and high-contrast changes reach every popup, open or closed; flyouts, menus and tooltips take the theme of their owner and follow it while open; and an open tooltip is placed again when it changes size.**

## Performance

- **Duration:** about 45 min
- **Started:** 2026-12-27T05:48Z
- **Completed:** 2026-12-27T06:33Z
- **Tasks:** 3
- **Files:** 12 (1 created, 11 modified)

## Accomplishments

- `notify_system_settings_changed` and `notify_theme_changed_roots` refresh the open popups without a parent, by force and before the roots. The list is collected first, and no borrow is held while handlers run (T-11-09).
- A flag records that the theme or the settings ever changed. If it is set, a parentless popup that opens is refreshed once.
- The walk no longer goes from a property into an element that is live elsewhere (WinUI `Theming.cpp:215-226, 246-252`). Before, the page overwrote the theme of open flyout content.
- `popup::forward_requested_theme` ports `ForwardThemeToPresenter` and `ForwardOwnerThemePropertyToToolTip`. It is called when a flyout or tooltip opens and on the owner's `ActualThemeChanged` while it is open. The handler is removed at close (T-11-10).
- A tooltip is placed again on its SizeChanged. It uses the size of the event and measures nothing, so it cannot loop.

## Finding about the page itself

The plan asked to compare the page without a popup first. It differed: the first live switch to or from high contrast left text with a default Foreground in the old colour (4240 pixels on `FlyoutsDialogs`, light to high contrast). The snapshot of the default foreground already read the new high-contrast value as the old one, so no change was seen. `text_block.rs` now listens for the theme walk and draws the block again. The page test passes, so the popup tests compare whole frames and not only the popup's area.

## Task Commits

1. **Task 1: every popup** - `5afe3e62` (test), `cba11892` (fix)
2. **Task 2: the owner's theme** - `7daa632e` (test), `90593b3c` (fix)
3. **Task 3: tooltip size changes** - `6c94f0c0` (test), `ce58d812` (fix), `b918cec8` (test, a clippy error in the new test)

`ce58d812` alone does not pass clippy: its test file had one `type_complexity` error, fixed in the next commit.

## Red tests (D-04)

Run against the code before each fix:

| Test | How it failed |
|------|---------------|
| popup_lifecycle `an_open_popup_follows_the_theme` | Flyout, dark: 7944 pixels differ |
| popup_lifecycle `a_reopened_popup_matches_a_fresh_one` | Flyout, light to dark: 492 pixels |
| popup_lifecycle `a_reopened_popup_with_a_parent_matches_a_fresh_one` | dialog, light to high contrast: 4240 pixels |
| popup_lifecycle `a_page_without_a_popup_follows_the_theme` | light to high contrast: 4240 pixels (run with the walk in place, before the TextBlock change) |
| popup_theme `an_open_popup_without_a_parent_hears_theme_changes` | no event |
| popup_theme `a_closed_popup_without_a_parent_takes_the_theme_when_it_opens` | no event |
| popup_theme `a_child_set_while_the_popup_was_closed_takes_the_theme` | Light, expected Dark |
| popup_theme `a_handler_may_close_and_open_popups_during_the_walk` | the handler never ran |
| popup_theme `a_handler_may_close_the_popup_that_is_opening` | the handler never ran |
| popup_theme `the_page_does_not_overwrite_the_theme_of_open_flyout_content` | Light, expected Dark |
| popup_theme `text_in_a_reopened_popup_is_drawn_in_the_new_colour` | still the old red; it also failed with the walk in place and without the `text_block.rs` change |
| popup_theme `a_popup_takes_the_nearest_requested_theme_above_its_owner` | Flyout in a Dark region: Light |
| popup_theme `an_open_popup_follows_the_requested_theme_above_its_owner` | Flyout: Light, expected Dark |
| popup_theme `a_popup_shown_on_another_owner_drops_the_theme_of_the_first` | Flyout: Light on the first owner |
| popup_theme `a_popup_opened_from_a_flyout_takes_its_theme` | Flyout: Light, expected Dark |
| popup_theme `a_sub_menu_has_the_theme_of_its_menu` | menu and both sub-menus Light |
| popup_theme `a_closed_popup_leaves_no_handler_and_everything_can_be_dropped` | no handler while open |
| tool_tip `an_open_tool_tip_that_grows_stays_in_the_window_and_off_its_owner` | y 235 to 331 in a 300 px window |
| tool_tip `a_tool_tip_at_the_pointer_stays_where_it_opened` | not centred on the pointer after growing |

The tests that loop over Flyout, MenuFlyout and ToolTip stopped at the Flyout, so on the old code they do not show a failure of the other two.

These passed before the change and guard it:

- popup_lifecycle `an_open_popup_with_a_parent_follows_the_theme`
- popup_theme `a_popup_with_a_parent_is_notified_once`, `flyout_content_is_notified_once`, `a_theme_that_the_app_set_stays`, and `application_requested_theme_reaches_a_popup_without_a_parent`. The last one was made stricter afterwards, and the stricter form was not run on the old code.
- tool_tip `the_first_open_has_the_bounds_of_the_second`, `a_size_changed_handler_may_close_the_tool_tip`

`a_tool_tip_at_the_pointer_stays_where_it_opened` was also run with the live pointer in place of the stored one: it fails (x 129.5).

## Existing test that changed

`tool_tip.rs` `tool_tip_opens_again_after_its_page_left_the_tree_and_came_back` ended by counting the owner's handlers while the tooltip was still open. An open tooltip now has one more, because it follows its owner's theme. The test expects `HANDLERS + 1` while open and exactly `HANDLERS` after closing. The source is Uno (`ToolTip.cs:249-263`), as the plan asks tooltips to follow while open. WinUI has no such line for tooltips, only for flyouts (`FlyoutBase_partial.cpp:2992-2997`).

## Verification

| Command | Result |
|---------|--------|
| `cargo test -p uno-element -p uno-styling -p uno-props` | 3341 passed, 0 failed, 1 ignored |
| of these, `popup_theme` and `tool_tip` | 17 and 74 passed |
| `cargo test -p catalog --features compiled --test compiled_popups --test compiled_theme_flip --test popup_lifecycle` | 4, 2 and 9 passed, with `every_catalog_popup_matches_the_loader` and `compiled_pages_follow_loader_through_live_theme_changes` |
| `cargo test -p catalog --test goldens_catalog --test catalog_pages --test catalog_a11y --test catalog_focus` | 14, 26, 11 and 7 passed; no image changed |
| `cargo test -p catalog --test popup_lifecycle` (loader) | 9 passed |
| `cargo test -p uno-theme-fluent --test element_theme --test element_theme_pages --test range_fluent --test navigation_fluent` | 80 passed |
| `cargo test -p uno-xaml -p uno-capi` | 299 passed |
| `cargo clippy -p uno-element -p uno-styling -p uno-props -p catalog --all-targets -- -D warnings` | clean |
| `cargo xtask core-purity`, `stub-gate`, `xaml-check` | exit 0 |

`Cargo.lock` is unchanged. Not run: the workspace suite, workspace clippy and `port-status` (the orchestrator's).

## Deviations from Plan

**1. An opening popup is refreshed before its child enters the tree**
- **Issue:** WinUI refreshes it afterwards. Here that raised three events (`[1, 2, 1]`) on content that a page had already notified.
- **Fix:** refresh first. If a handler closes the popup, the open stops there.

**2. [Rule 1 - Bug] The walk skips live elements in properties** (`uno-props/theming.rs`)
- See Accomplishments. The plan names the file, not this rule.

**3. [Rule 1 - Bug] TextBlocks listen for the theme walk** (`text_block.rs`)
- See the finding about the page. The plan expected only the missing redraw after a measure, which is fixed too.

**4. [Rule 1 - Bug] An open sub-menu is placed again after its menu**
- **Issue:** after a switch to high contrast an open sub-menu was 1 px off, because its SizeChanged comes before its menu is placed.
- **Fix:** `perform_placement` places the open sub-menu after the menu.

**5. The forwarded theme is cleared, not set to Default,** when the owner has none any more. WinUI sets Default, which would hide a style value set since then.

**6. Open sub-menus and tooltips follow the owner's theme.** WinUI forwards to both only when they open; Uno does it for tooltips. The plan asks for it.

**7. An existing test changed without a WinUI line.** See "Existing test that changed"; the source is Uno.

**8. No separate loop guard for the tooltip's SizeChanged.** The plan asks for one. The handler only writes the popup's offsets, and `popup_root` measures a popup's child without them, so a placement cannot change the size.

**9. Clippy ran per crate**, as the orchestrator asked.

## Differences from WinUI that remain

- A popup that was never notified and opens in a themed tree raises `ActualThemeChanged` on its content once (from no theme to Light). WinUI raises nothing. Elements that enter a themed tree already do this; the cause is in `framework_element.rs`, which this plan may not edit.
- A tooltip on an inline Hyperlink has no owner element here, so WinUI's `TextElement` branch is not ported.

## A gap shared with WinUI

The owner's `ActualThemeChanged` drives the following, as in WinUI and as the plan asks. When a region's RequestedTheme changes but its actual theme does not, an open popup hears nothing. Example, run once with a temporary test for Flyout, MenuFlyout and ToolTip: in a light app the region goes from Default to Light, then the app goes dark. The owner stays Light and its open popup turns Dark, until it opens again.

## Issues Encountered

`cargo fmt -p uno-element` rewrote 446 files, because the repository is not in rustfmt's layout. Each file was compared with the formatted copy of its committed version (all equal), then restored by name. Nothing of it was committed; only the new `popup_theme.rs` is in rustfmt's layout.

## User Setup Required

None.

## Next Phase Readiness

- 11-07 (`framework_element.rs`): the first difference above can be fixed there. Its handlers see `ActualThemeChanged` on popup content now, which they did not before.
- 11-09: `ForwardThemeToPresenter` and `ForwardOwnerThemePropertyToToolTip` are in place for the upstream rows.
- 11-14: `popup_lifecycle.rs` has a `Kind` table of all popups of `FlyoutsDialogs`.
- A test that counts handlers on a flyout target or tooltip owner sees one more while the popup is open.

## Self-Check: PASSED

The twelve files exist, and the seven task commits are ancestors of HEAD.
