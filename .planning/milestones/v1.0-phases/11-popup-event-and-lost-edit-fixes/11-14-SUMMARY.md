---
phase: 11-popup-event-and-lost-edit-fixes
plan: 14
status: complete
subsystem: testing
tags: [popups, parity, theming, tooltips, c-abi, records]
requires: [11-01, 11-02, 11-03, 11-04, 11-05, 11-06, 11-07, 11-08, 11-09, 11-10, 11-11, 11-12, 11-13]
provides:
  - a test that opens, reopens and recolours the catalog's three popups in the loader build and the compiled build and compares each step
  - catalog tests for a ContextFlyout on the page and for a tooltip set as a property
  - a C host test for a tooltip that comes from a loaded page and is then replaced
  - corrected records, and seven requirements set to Complete
affects: []
actuals:
  tokens: 14557
  tasks: 2
  commits: 3
  plan_head_before: b8017c8ef4977328a56415b93336bf14b2749c4a
  plan_head_after: 0e523da265b68c4ea5d69e3ec21ed46bbab1f3d9
tech-stack:
  added: []
  patterns: ["one test drives both builds through the same steps and compares bounds, tree and pixels at each step"]
key-files:
  created: []
  modified:
    - apps/catalog/tests/compiled_popups.rs
    - apps/catalog/tests/popup_lifecycle.rs
    - crates/uno-capi/tests/capi.rs
    - docs/porting/control-module.md
    - tracking/deviations/08-36-theme-walk.md
    - tracking/deviations/08-11-menu-flyout.md
    - .planning/REQUIREMENTS.md
    - .planning/phases/07-controls-wave-1-primitives-scrolling-and-items-machinery/deferred-items.md
    - .planning/phases/09-xaml-compiler-and-theme-trimming/deferred-items.md
    - crates/uno-element/src/flyout_base.rs (comment only)
    - crates/uno-styling/src/framework_theming.rs (comment only)
    - crates/uno-styling/src/application.rs (comment only)
key-decisions:
  - Popup bounds under high contrast are compared between the two builds, not with those of the light theme, because the sizes differ by 1 to 2 px there.
requirements-completed: [TREE-03, TREE-08, RES-05, CTRL-01, CTRL-02, CTRL-04, A11Y-02]
completed: 2026-12-27
---

# Phase 11 Plan 14: Parity, records and traceability Summary

**The catalog's Flyout, MenuFlyout with sub-menu and ContentDialog now go through open, close, reopen, dark and high contrast in one host per build, and the loader and the compiled build agree at every step. The records match the code, and the seven reopened requirements are Complete.**

## Commits

| Commit | What |
| --- | --- |
| `c18870a8` | test: Task 1, the catalog and C host tests |
| `f03350e7` | docs: Task 2, comments in three source files |
| `0e523da2` | docs: Task 2, records and requirements |

## New tests

| Test | What it proves |
| --- | --- |
| `compiled_popups.rs` popups_reopen_and_recolour_like_the_loader | Seven steps per popup. A light reopen has the bounds of the first open. A theme change recolours the popup, open or closed. Both builds have the same bounds and tree, and pixels within the image policy. |
| `popup_lifecycle.rs` a_context_flyout_on_the_page_opens_from_a_label_in_it | A right-click and Shift+F10 on a label open the ContextFlyout of the panel around it, at the pointer or centred on the panel. |
| `popup_lifecycle.rs` a_tool_tip_set_as_a_property_does_not_stop_the_click | Hover opens the tooltip, the press closes it, and the click opens the flyout. |
| `capi.rs` tool_tip_of_a_loaded_page_is_replaced_by_the_host | A tooltip from markup opens on hover, `uno_set_string` replaces it, and shutdown with it open leaves no handle. |

## Red proof

With `flyout_base.rs` from before 11-01 (`5875c8bc`), `popups_reopen_and_recolour_like_the_loader` failed: "Flyout, loader: first open and reopen left: [[1, 0, 149, 54]] right: [[18, 32, 166, 86]]". The other four tests of the file passed, including `every_catalog_popup_matches_the_loader`: it could not see the fault, because both builds had it. The old file needed two compile fixes (one function made `pub(crate)`, one helper appended). It was then restored.

| Temporary break | Test that failed |
| --- | --- |
| theme walk over popups off | popups_reopen_and_recolour_like_the_loader (186 of 7992 pixels changed to dark) |
| showing the ContextFlyout off | a_context_flyout_on_the_page_opens_from_a_label_in_it |
| registration on the property change off | a_tool_tip_set_as_a_property_does_not_stop_the_click, tool_tip_of_a_loaded_page_is_replaced_by_the_host, tool_tip_property_set_by_the_host_opens_the_tool_tip |

## Success criteria of the phase

| # | Tests | Still open |
| --- | --- | --- |
| 1 Placement | `popup_lifecycle.rs` first_open_matches_the_second, an_open_flyout_does_not_cover_its_button, first_sub_menu_open_matches_the_second; `flyout.rs` first_open_at_every_edge_and_corner_stays_inside_the_window, content_that_grows_while_open_places_the_flyout_again; `flyouts.rs` first_sub_menu_open_near_an_edge_lies_inside_the_window_beside_its_item | Sub-menu height limit and overlap, right-to-left placement, `AutoAdjustPlacement`. The owner has to decide on Full shown at a point. |
| 2 Themes | `popup_lifecycle.rs` an_open_popup_follows_the_theme, a_reopened_popup_matches_a_fresh_one (byte for byte, with ToolTip); `popup_theme.rs`; `popup_theme_pages.rs` (upstream rows); popups_reopen_and_recolour_like_the_loader | Shared with WinUI: a `RequestedTheme` change that leaves the actual theme alone is not heard by an open popup. |
| 3 Tooltips | `uno-xaml/tests/resources.rs` tool_tip_attribute_opens_a_tool_tip, tool_tip_from_xuid_opens_a_tool_tip; `parity.rs` tool_tips_from_markup_and_uid_open_as_in_the_loader; `tool_tip.rs` tool_tip_set_as_a_property_opens_on_hover_and_keyboard_focus, app_bar_button_with_accelerator_text_opens_its_own_tool_tip; `navigation_tooltips.rs`; both tooltip tests of `capi.rs` | The accelerator tooltip needs `KeyboardAcceleratorTextOverride`: the text of a `KeyboardAccelerator` is not ported. No tooltip on an inline Hyperlink. An outer owner stays silent when the pointer entered the inner one directly. NavigationView texts are English constants. |
| 4 Context menus | `context_requested.rs` context_menu_keys_open_the_flyout_of_the_element_or_its_nearest_ancestor, shift_f10_opens_the_menu_of_a_text_control_once, a_hold_opens_the_menu_of_a_text_control_once; `context_requested_input.rs`; `context_requested_rows.rs`; a_context_flyout_on_the_page_opens_from_a_label_in_it | A flyout whose target is removed before `Opened` stays open until the next click. A held pen asks at its release. |
| 5 Events | `property_events.rs`, `combo_box_editable.rs`, `text_events.rs`, `event_inventory.rs`; typed_event_attributes_run_their_handlers_with_their_arguments (loader) and typed_event_handlers_get_their_arguments (compiled) | 122 events are listed as not raised. An app can notice some: Hyperlink access keys, `BitmapImage.ImageOpened`/`ImageFailed` as attributes, `FocusEngaged`, `DpiChanged`. No real IME was tried. |
| 6 Lost edits, peers | `lost_edits.rs`; `xbind.rs` a_typed_number_reaches_its_source_when_the_page_leaves; `automation_popups.rs` | `ItemAutomationPeer` and `EventsSource` are not ported. |

Three points are larger than they read in the criteria:
- **Editable ComboBox** (11-05, 11-11). `TextSubmitted` needed the whole commit path: custom values, revert, and commit on leaving. A ComboBox with a Popup part is still never freed; that was so before.
- **Tooltips of the NavigationView** (11-08). They needed the control's texts and a ToolTip style in the trimmed theme.
- **Composition text** (11-10). It is not in `TextBox.Text` until it is committed.

## Requirements

All seven are Complete. None of this phase stays open.

| Requirement | What the audit missed | Test |
| --- | --- | --- |
| TREE-03 | W2: events that nothing raised | event_inventory.rs, property_events.rs, context_requested.rs |
| TREE-08 | G1 first placement, G2 theme, G3 tooltips | first_open_at_every_edge_and_corner_stays_inside_the_window, an_open_popup_follows_the_theme, tool_tip_attribute_opens_a_tool_tip |
| RES-05 | G2: theme change in popups | a_reopened_popup_matches_a_fresh_one, popup_theme_pages.rs |
| CTRL-01 | G3: tooltips from XAML | tool_tip_attribute_opens_a_tool_tip, tool_tip_set_as_a_property_opens_on_hover_and_keyboard_focus |
| CTRL-02 | W1 context flyouts, W2 events, W8 lost edits | context_requested.rs, combo_box_editable.rs, text_events.rs, lost_edits.rs |
| CTRL-04 | W10: peers of the two presenters | automation_popups.rs, navigation_tooltips.rs |
| A11Y-02 | G2 in high contrast | an_open_popup_follows_the_theme, popups_reopen_and_recolour_like_the_loader |

The audit also names W5 for CTRL-02: Hyperlinks do nothing in the browser, because that host has no launcher. W5 to W7 are not fixed. The owner moved them to APP-13 on 2026-12-26 (`11-CONTEXT.md`), so they do not hold the tick back.

`NavigationViewItem.MenuItems` (CTRL-03) and `WrapGrid` (LAYT-11) are not in this phase and were not touched.

## Records corrected

| File | Correction |
| --- | --- |
| `docs/porting/control-module.md` | New notes on raising events, tooltips and typed text, each with an example file. |
| `08-36-theme-walk.md` | New section on the walk over popups. |
| `08-11-menu-flyout.md` item (10) | It said that a flyout opened in `GotFocus` cannot take the focus. It can, since 08-27. |
| Phase 07 `deferred-items.md` line 47 | It said that `DataContextChanged` is not raised. Resolved by 11-07. |
| Phase 09 `deferred-items.md` | The tooltip entry (09-27) is resolved by 11-03 and 11-08, the NumberBox entry (09-29) by 11-11. |
| `flyout_base.rs` header | The flyout is placed after its popup opened, not before. |
| `framework_theming.rs`, `application.rs` | A theme change walks the open popups too, not only the theme roots. |

The grep for the stale phrases already counted 0 before this plan; earlier plans had fixed them.

## Commands

All ended with exit code 0.

| Command | Result |
| --- | --- |
| `cargo test -p catalog --features compiled` (5 test files) | compiled_popups 5, compiled_reachability 5, compiled_theme_flip 2, goldens_catalog 14, popup_lifecycle 11 |
| `cargo test -p catalog` (4 test files, loader) | catalog_a11y 11, catalog_focus 7, catalog_pages 26, popup_lifecycle 11 |
| `cargo test -p uno-capi --test capi` | 28 |
| evidence tests of uno-element, 14 files | 463 |
| evidence tests of uno-xaml (2 files), uno-xamlc (5 files), uno-theme-fluent (2 files) | 31, 120, 32 |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `plan-gate`, `core-purity`, `stub-gate`, `xaml-check` | 0 findings |
| diff of goldens, policies, size budget, manifests against the merge base | empty |

The whole workspace suite was not run. That is the orchestrator's step after the merge.

## Deviations from Plan

- **The label of the keyboard test has `IsTabStop`.** Shift+F10 goes to the focused element, and a plain TextBlock takes no focus.
- **The dialog has a lower share of changed pixels** (a twentieth instead of half): its popups cover the window and the card is about a tenth of it.
- **The red proof ran in this worktree** with the old file, not in a second one.
- **Shared helpers in `capi.rs`.** The new test uses parts of the existing tooltip test, which moved into functions. No assertion changed.
- **Extra run.** The evidence tests of the other plans ran again here, because the requirements rest on them.

No production code changed, only comments.

## Open points

- CI runs the `compiled_*` tests with the feature, but not `popup_lifecycle` with compiled pages (`.github/workflows/ci.yml`).
- ContentDialog does not have the focus fault that 11-09 fixed for flyouts: after Hide and Escape the focus went back to the button. This was checked once with a temporary test; no permanent test covers it.
- The "Still open" column above.
- Left by earlier plans of this phase, each described in its summary:
  - Popup content that never had a theme raises `ActualThemeChanged` once when it enters a themed tree. The fix needs a flag in `framework_theming.rs` (11-04, 11-07).
  - A handler that sets yet another content while the old one leaves may leave two contents live. Seen in the code, not tested (11-11).
  - Code that sets `Text` during a composition does not make the IME drop its own (11-10).
  - Shift+Tab from an editable ComboBox stops once more than in WinUI, and touch does not open its list (11-05).
  - Automation peers of controls cannot be created by name; they have `create(owner)` (11-12).
  - `FindName` does not find a resource by its `x:Name` until something looked the resource up (11-09).
  - A removed element that has the pointer capture hears no `PointerCaptureLost`. Older than this phase (11-06).

## Self-Check: PASSED

The changed files exist, the three commits are ancestors of HEAD, and every test and file named here was found by search.
