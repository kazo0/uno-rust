---
phase: 11-popup-event-and-lost-edit-fixes
plan: 08
subsystem: ui
tags: [navigation-view, tooltip, accessibility, xaml-compiler, theme-trimming, x-uid]

requires:
  - phase: 11-popup-event-and-lost-edit-fixes
    provides: "11-03: a tooltip is registered from the property. 11-04: an open tooltip follows its owner's theme"
  - phase: 09-xaml-compiler-and-theme-trimming
    provides: created.rs, the trimmed theme and created_controls.rs
provides:
  - The menu, back, close, search and overflow buttons and the settings item of a NavigationView have WinUI's tooltips and automation names
  - An item in a closed left pane shows its text as a tooltip, and leaves an app's tooltip alone
  - The trimmed theme has the ToolTip style for accelerator texts, NavigationView, NavigationViewItem and x:Uid
  - A parity test that opens tooltips by mouse in both builds
affects: [11-09, 11-14, navigation, accessibility, xaml-compiler]

actuals:
  tokens: 16580
  tasks: 3
  commits: 4
  plan_head_before: a3a057aac2cd6f4a041fb6e6d34d0f61b0280833
  plan_head_after: 22135a331253e1aff5e872c265dee14a0613f26e

tech-stack:
  added: []
  patterns:
    - "A suggested text is recognised by identity (Rc::ptr_eq), as WinUI compares objects, so an app text that is equal stays the app's"
    - "created_controls.rs also counts set_value(..PROP_TOOLTIPSERVICE_TOOLTIP..) as a creation site"

key-files:
  created:
    - crates/uno-element/tests/navigation_tooltips.rs
    - crates/uno-xamlc/tests/fixtures/parity/ToolTips.xaml
    - crates/uno-xamlc/tests/generated/parity/tool_tips.rs
  modified:
    - crates/uno-element/src/navigation/navigation_view.rs
    - crates/uno-element/src/navigation/navigation_view_item.rs
    - crates/uno-xamlc/src/theme/created.rs
    - crates/uno-xamlc/tests/created_controls.rs
    - crates/uno-xamlc/tests/theme_units.rs
    - crates/uno-xamlc/tests/parity.rs
    - crates/uno-xamlc/tests/generated/parity
    - apps/catalog/tests/compiled_popups.rs

key-decisions:
  - "Any x:Uid on a FrameworkElement links the ToolTip style, because the compiler does not read the .resw files. An app that localizes no tooltip pays about 6.5 KB"
  - "KeyboardAccelerators does not link the style: its text is not ported, so it leads to no tooltip"
  - "The automation names of the buttons are set together with the tooltips, because WinUI sets both in the same functions"

patterns-established:
  - "A tooltip property is written only when it changes, because a write closes an open tooltip"

requirements-completed: [CTRL-02, CTRL-04]

coverage:
  - id: D1
    description: "Mouse hover and keyboard focus open the upstream tooltip on the NavigationView buttons and the settings item; the menu button's text follows the pane"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/navigation_tooltips.rs"
        status: pass
    human_judgment: false
  - id: D2
    description: "An item in a closed pane shows its text, and a tooltip of the app stays"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/navigation_tooltips.rs#an_item_in_a_closed_pane_shows_its_text, #a_tool_tip_that_the_app_gave_an_item_stays"
        status: pass
    human_judgment: false
  - id: D3
    description: "The compiled catalog shows the NavigationView and AppBarButton tooltips with the loader's pixels"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "apps/catalog/tests/compiled_popups.rs#every_catalog_popup_matches_the_loader (--features compiled)"
        status: pass
    human_judgment: false
  - id: D4
    description: "A page with an accelerator text or an x:Uid links the ToolTip style; a page without does not"
    requirement: CTRL-04
    verification:
      - kind: unit
        ref: "crates/uno-xamlc/tests/theme_units.rs#accelerator_texts_and_uids_link_the_tool_tip_units"
        status: pass
    human_judgment: false
  - id: D5
    description: "Tooltips from an attribute, an element and x:Uid open and close the same in a compiled page and in the loader"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/parity.rs#tool_tips_from_markup_and_uid_open_as_in_the_loader"
        status: pass
    human_judgment: false

duration: 45min
completed: 2026-12-27
status: complete
---

# Phase 11 Plan 08: NavigationView Tooltips and the Compiled ToolTip Style Summary

**The icon-only buttons and compact items of a NavigationView explain themselves with WinUI's tooltips and automation names, and a compiled app has the ToolTip style wherever an accelerator text, a NavigationView or an x:Uid can lead to one.**

## Performance

- **Duration:** about 45 min, ended 2026-12-27T07:26Z
- **Tasks:** 3
- **Files:** 14 (3 created, 11 modified)

## Accomplishments

- `navigation_view.rs` ports the tooltip parts of `OnApplyTemplate`, `SetPaneToggleButtonAutomationName` and `UpdateSettingsItemToolTip`. The back and close buttons fill the two empty ToolTips of the template instead of new ones.
- `navigation_view_item.rs` ports `SuggestedToolTipChanged`, `UpdateNavigationViewItemToolTip` and `UpdateVisualStateForToolTip`, with the optional `ToolTip` template part.
- `created.rs` has rows for `KeyboardAcceleratorTextOverride` (AppBarButton and AppBarToggleButton), NavigationView and NavigationViewItem, and a rule for `x:Uid`.
- `parity.rs` hovers four buttons in both builds and compares text, bounds, brush colours and the applied template.

## Task Commits

1. **Task 1: NavigationView tooltips** - `a021f97f` (test), `b0a1a0a6` (feat)
2. **Task 2: the ToolTip style in the compiled theme** - `1d5a612d` (fix, with its tests)
3. **Task 3: parity** - `22135a33` (test)

## Red tests (D-04)

Run against the code before each fix:

| Test | How it failed |
|------|---------------|
| `navigation_tooltips`, 9 of 11 tests | no tooltip, an empty automation name, or null content in the template's ToolTip |
| `compiled_popups`, row "NavigationView menu button tooltip" | the back button's ToolTip was Null, expected "Back" |
| `compiled_popups`, row "NavigationView compact item tooltip" | no popup opened |
| `theme_units` `accelerator_texts_and_uids_link_the_tool_tip_units` | all 8 pages that should link the unit did not |
| `created_controls`, 2 of 4 tests | app_bar_button_helpers.rs 1 against 0, tool_tip_service.rs 4 against 3 |

These passed before the change and guard it:

- `navigation_tooltips` `an_item_without_a_text_has_no_tool_tip` and `a_tool_tip_that_the_app_gave_an_item_stays`. With text equality in place of identity, the second one fails.
- `compiled_popups`, row "AppBarButton accelerator tooltip". The catalog already linked the style, and 11-03 registers the tooltip. The missing row in `created.rs` is shown by `theme_units`.
- `parity` `tool_tips_from_markup_and_uid_open_as_in_the_loader`. It was proven by two temporary changes, both restored:
  - without the 11-03 registration call in `framework_element.rs`, no tooltip opens;
  - without the ToolTip unit in the generated theme, the tooltip opens without a template.

## Existing tests that changed

No expectation changed. `created_controls.rs` got a wider scan (see Deviations), and `compiled_popups.rs` got three rows and a helper. No golden changed.

## Size

| Measurement | Before | After | Growth |
|-------------|--------|-------|--------|
| `cargo xtask size` (hello, dist; budget 7119974) | 6835712 | 6835712 | 0 |
| Compiled catalog, dist | 9943040 | 9945600 | 2560 |
| Whole-theme catalog, dist | 10292224 | 10294272 | 2048 |
| Theme units of the catalog | 59 | 59 | 0 |
| Theme units of the parity test job | 32 | 33 | ToolTip |

- "Before" is this branch with the two navigation files at their base version. It is not a build of the base commit, but the rest of the diff does not reach these binaries. Only the Windows budget was checked, not the Linux one.
- `cargo xtask xaml-gen` wrote nothing for the theme or the catalog. In the test jobs it changed only the parity job.
- An app that gains the ToolTip unit pays 968 bytes of data and 5519 of code (`baseline/theme-size-09.json`). The catalog had it already.

## Verification

| Command | Result |
|---------|--------|
| `cargo test -p uno-element` | 3225 passed, 0 failed, 1 ignored |
| `cargo test -p uno-xamlc` | 322 passed, 0 failed |
| `cargo test -p uno-theme-fluent` | 185 passed, 0 failed |
| `cargo test -p uno-theme-fluent --features compiled --test compiled_theme` (after Task 2) | 4 passed |
| `cargo test -p catalog` (loader) | 82 passed, 0 failed |
| `cargo test -p catalog --features compiled` | 93 passed, 0 failed |
| `cargo clippy -p <crate> --all-targets -- -D warnings` for uno-element, uno-xamlc and catalog (also `--features compiled`) | clean |
| `cargo xtask core-purity`, `stub-gate`, `xaml-check`, `size`, `size-report --check` | exit 0 |

All ran at `22135a33` or later, except where noted; Task 3 changed only tests of uno-xamlc.

`Cargo.lock` is unchanged. Not run: the workspace suite, workspace clippy and `port-status` (the orchestrator's).

## Deviations from Plan

**1. An accelerator alone does not link the style.** The plan's `theme_units` cases include an AppBarButton that "has an accelerator". `update_tool_tip` makes a tooltip only from `KeyboardAcceleratorTextOverride`, because `KeyboardAccelerator::GetStringRepresentation` is not ported. The rows use the two override properties, and a comment in `created.rs` says to add `KeyboardAccelerators` after that port.

**2. [Rule 1 - Bug] The count of `tool_tip_service.rs` was one too low.** `created_controls.rs` did not see a tooltip set with `set_value(PROP_TOOLTIPSERVICE_TOOLTIP)`. It counts that now, and the row says 4.

**3. Automation names.** WinUI sets the names of these buttons in the same functions, so they are ported too. The plan names only the tooltips.

**4. The popup rows of the catalog are in Task 1's test commit,** not in Task 2, because two of them fail for Task 1's reason.

**5. The parity job did not link the ToolTip style before.** The plan says another page of the job has a Slider. The unit came with `ToolTips.xaml`, so the test shows both the registration and the style.

**6. The bounds in the parity test are weak evidence.** `uno-text` is not a dependency of `uno-xamlc`, and none was added, so the test has no fonts and every tooltip is 20x16, its padding. Equal bounds prove the same position of an empty-sized tooltip. `compiled_popups.rs` compares tooltips with real text, but none that comes from markup or `x:Uid`.

**7. Task 2 has no separate red commit.** Its tests ran red first (see the table), but they are in `1d5a612d` together with the fix.

**8. Clippy ran per crate**, as the orchestrator asked.

## Issues Encountered

- The plan's corpus path is wrong. The template is `crates/uno-theme-fluent/corpus/Resources/PriorityDefault/NavigationView.xaml`.
- A tooltip closes when its fade-out ends, so a test must run frames (`composition_target::prepare_frame`), not only the dispatcher queue.

## User Setup Required

None.

## Next Phase Readiness

- The NavigationView strings are constants in `navigation_view.rs`, in English. WinUI reads them from its localized resources.
- Porting `GetStringRepresentation` needs `KeyboardAccelerators` in `created.rs`, or a compiled app shows that tooltip without a style.
- A new `ToolTip::create` or tooltip `set_value` in uno-element makes `created_controls` fail until it has a row.
- `UpdateSettingsItemToolTip` writes the settings item's tooltip on every pane change, as WinUI does. A tooltip that an app puts on the settings item is lost then.

## Self-Check: PASSED

The created files exist, and the four task commits are ancestors of HEAD.
