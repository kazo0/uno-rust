---
phase: 11-popup-event-and-lost-edit-fixes
verified: 2026-12-27T10:32:49Z
revision: 181e11af
status: gaps_found
score: 4/6 roadmap success criteria verified
covered_files: [".planning/phases/11-popup-event-and-lost-edit-fixes/11-01-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-01-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-02-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-02-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-03-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-03-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-04-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-04-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-05-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-05-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-06-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-06-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-07-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-07-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-08-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-08-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-09-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-09-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-10-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-10-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-11-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-11-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-12-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-12-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-13-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-13-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-14-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-14-SUMMARY.md","apps/catalog/tests/compiled_popups.rs","apps/catalog/tests/popup_lifecycle.rs","crates/uno-binding/src/binding_expression.rs","crates/uno-binding/tests/binding_expression.rs","crates/uno-capi/tests/capi.rs","crates/uno-element/src/automation/framework_element_automation_peer.rs","crates/uno-element/src/composition_target.rs","crates/uno-element/src/content_control.rs","crates/uno-element/src/content_presenter.rs","crates/uno-element/src/content_root.rs","crates/uno-element/src/context_menu_processor.rs","crates/uno-element/src/control.rs","crates/uno-element/src/direct_manipulation.rs","crates/uno-element/src/dropdowns/combo_box.rs","crates/uno-element/src/dropdowns/combo_box_event_args.rs","crates/uno-element/src/dropdowns/mod.rs","crates/uno-element/src/event_manager.rs","crates/uno-element/src/flyout_base.rs","crates/uno-element/src/flyout_presenter.rs","crates/uno-element/src/flyout_presenter_automation_peer.rs","crates/uno-element/src/focus_manager.rs","crates/uno-element/src/framework_element.rs","crates/uno-element/src/gesture_events.rs","crates/uno-element/src/gesture_input.rs","crates/uno-element/src/grid.rs","crates/uno-element/src/items_control.rs","crates/uno-element/src/keyboard.rs","crates/uno-element/src/lib.rs","crates/uno-element/src/live_tree.rs","crates/uno-element/src/menu_flyout_presenter.rs","crates/uno-element/src/menu_flyout_presenter_automation_peer.rs","crates/uno-element/src/menu_flyout_sub_item.rs","crates/uno-element/src/navigation/navigation_view.rs","crates/uno-element/src/navigation/navigation_view_item.rs","crates/uno-element/src/pointer_input.rs","crates/uno-element/src/popup.rs","crates/uno-element/src/popup_root.rs","crates/uno-element/src/repeater/items_repeater.rs","crates/uno-element/src/selectors/selector.rs","crates/uno-element/src/selectors/selector_automation_peer.rs","crates/uno-element/src/selectors/selector_item.rs","crates/uno-element/src/tabs/tab_view.rs","crates/uno-element/src/text_block.rs","crates/uno-element/src/text_editing/mod.rs","crates/uno-element/src/text_editing/number_box.rs","crates/uno-element/src/text_editing/password_box.rs","crates/uno-element/src/text_editing/text_box.rs","crates/uno-element/src/text_editing/text_event_args.rs","crates/uno-element/src/text_editing/text_selection.rs","crates/uno-element/src/text_input.rs","crates/uno-element/src/tool_tip.rs","crates/uno-element/src/tool_tip_service.rs","crates/uno-element/src/ui_element.rs","crates/uno-element/src/ui_element_collection.rs","crates/uno-element/src/virtualization/item_container_generator.rs","crates/uno-element/src/visual_state_manager.rs","crates/uno-element/tests/automation_popups.rs","crates/uno-element/tests/button.rs","crates/uno-element/tests/combo_box_editable.rs","crates/uno-element/tests/content_controls.rs","crates/uno-element/tests/context_requested.rs","crates/uno-element/tests/context_requested_input.rs","crates/uno-element/tests/context_requested_rows.rs","crates/uno-element/tests/dropdowns.rs","crates/uno-element/tests/event_inventory.rs","crates/uno-element/tests/flyout.rs","crates/uno-element/tests/flyouts.rs","crates/uno-element/tests/gestures.rs","crates/uno-element/tests/items_repeater.rs","crates/uno-element/tests/lost_edits.rs","crates/uno-element/tests/navigation_tooltips.rs","crates/uno-element/tests/popup_theme.rs","crates/uno-element/tests/property_events.rs","crates/uno-element/tests/tab_view.rs","crates/uno-element/tests/text_events.rs","crates/uno-element/tests/text_input.rs","crates/uno-element/tests/tool_tip.rs","crates/uno-host-win32/src/host.rs","crates/uno-host-win32/src/key_map.rs","crates/uno-input/src/gesture.rs","crates/uno-props/src/inherited_properties.rs","crates/uno-props/src/namescope/mod.rs","crates/uno-props/src/namescope/name_scope_root.rs","crates/uno-props/src/namescope/name_scope_table.rs","crates/uno-props/src/namescope/standard_name_scope_table.rs","crates/uno-props/src/namescope/template_name_scope_table.rs","crates/uno-props/src/property_system.rs","crates/uno-props/src/theming.rs","crates/uno-styling/src/application.rs","crates/uno-styling/src/framework_theming.rs","crates/uno-styling/src/theme_resource.rs","crates/uno-theme-fluent/tests/control_release.rs","crates/uno-theme-fluent/tests/flyout_pages.rs","crates/uno-theme-fluent/tests/keyboard_accelerator_pages.rs","crates/uno-theme-fluent/tests/popup_theme_pages.rs","crates/uno-theme-fluent/tests/text_input_fluent.rs","crates/uno-xaml/tests/loader.rs","crates/uno-xaml/tests/loader_events.rs","crates/uno-xaml/tests/resources.rs","crates/uno-xamlc/src/theme/created.rs","crates/uno-xamlc/tests/created_controls.rs","crates/uno-xamlc/tests/events.rs","crates/uno-xamlc/tests/fixtures/events/TypedEvents.xaml","crates/uno-xamlc/tests/fixtures/events/TypedEvents.xaml.rs","crates/uno-xamlc/tests/fixtures/events/mod.rs","crates/uno-xamlc/tests/fixtures/parity/ToolTips.xaml","crates/uno-xamlc/tests/fixtures/xbind/NumberPage.xaml","crates/uno-xamlc/tests/fixtures/xbind/NumberPage.xaml.rs","crates/uno-xamlc/tests/generated/events/helpers.rs","crates/uno-xamlc/tests/generated/events/mod.rs","crates/uno-xamlc/tests/generated/events/typed_events.rs","crates/uno-xamlc/tests/generated/parity/helpers.rs","crates/uno-xamlc/tests/generated/parity/mod.rs","crates/uno-xamlc/tests/generated/parity/theme.rs","crates/uno-xamlc/tests/generated/parity/tool_tips.rs","crates/uno-xamlc/tests/generated/xbind/helpers.rs","crates/uno-xamlc/tests/generated/xbind/mod.rs","crates/uno-xamlc/tests/generated/xbind/number_page.rs","crates/uno-xamlc/tests/parity.rs","crates/uno-xamlc/tests/theme_units.rs","crates/uno-xamlc/tests/xbind.rs","docs/porting/control-module.md","tracking/deviations/05-10-gesture-order-adaptations.md","tracking/deviations/07-01-automation-context-requested.md","tracking/deviations/08-02-button-is-enabled-coercion.md","tracking/deviations/08-09-combo-box-deviations.md","tracking/deviations/08-11-menu-flyout.md","tracking/deviations/08-36-theme-walk.md","tracking/deviations/09-26-binding-lost-focus.md","tracking/deviations/11-07-data-context-changed.md","tracking/deviations/11-10-text-composition-events.md","tracking/deviations/11-wrap-grid-deferred.md","tracking/events-not-raised.txt"]
covered_digest: "v4:sha256:3a54bb37a4f7bfe569442efacefdb20c24610fceb93fec7af1a80186416aa6b4"
behavior_unverified: 0
overrides_applied: 0
gaps:
  - truth: "SC4: ContextRequested is raised for a right-click, a touch hold, Shift+F10 and the menu key, and opens the ContextFlyout of any element"
    status: partial
    reason: "Under the Fluent theme the mouse does not reach the content of an open Flyout or MenuFlyout. A right-click on an element inside a flyout opens nothing. A left click on a Button in a flyout or on a MenuFlyoutItem raises no Click, and a sub-menu does not open by mouse. An invisible Border (ScrollBarSeparator, Opacity 0) of the Fluent ScrollViewer template covers the content. The cause below comes from reading the code against upstream and fits the measured sizes; the fix was not tried. The defect is older than the phase: the base commit 5875c8bc fails the same way."
    artifacts:
      - path: "crates/uno-element/src/grid.rs"
        issue: "Lines 640-642 (sort_definitions_for_span_max_size_distribution). An Auto definition that meets a non-Auto one keeps moving to the front. Upstream stops there (Grid.cpp:1527-1540, the else branch with break). The Auto row and column then take the size that belongs to the star ones, and the corner cell covers the content."
    missing:
      - "Stop the sort when an Auto definition meets a non-Auto one, as Grid.cpp:1536-1539 does"
      - "A Grid test with star and Auto tracks, a spanning child and an infinite measure"
      - "Fluent tests, loader and compiled, that click a Button in a Flyout, click a MenuFlyoutItem, open a sub-menu by mouse, and right-click an element inside a flyout"
  - truth: "SC4: a touch hold raises ContextRequested and opens the ContextFlyout"
    status: failed
    reason: "A hold starts only when the touch reports a pressure of 0.75 or more. Uno computes that flag but never reads it, so a hold there does not depend on pressure. A browser reports 0.5 for hardware without pressure, and the Windows host passes 0 when the digitizer reports none. On such devices a hold opens nothing. The phase tests pass because they send a pressure of 1.0 by hand. The condition is older than the phase (e17a0b40)."
    artifacts:
      - path: "crates/uno-input/src/gesture.rs"
        issue: "Line 360 requires meets_hold_pressure() (412-418, HOLD_MIN_PRESSURE at 33). Uno's TryUpdateHolding has no such condition (GestureRecognizer.Gesture.cs:225-228); HasExceedMinHoldPressure is only written (:50, :89)."
      - path: "crates/uno-input/tests/gesture_recognizer.rs"
        issue: "Line 272 (gesture_holding_requires_min_pressure) asserts the wrong behaviour. Uno's Given_GestureRecognizer.cs has no pressure test."
    missing:
      - "Remove the pressure condition and the test that asserts it"
      - "A test that holds a finger with the pressures 0 and 0.5 and sees the ContextFlyout open"
  - truth: "SC3: The NavigationView pane buttons open their tooltip on hover and keyboard focus, as other elements do"
    status: partial
    reason: "Under the Fluent theme, in the Left and LeftCompact modes, the pane toggle button lies on the back button. The pointer at the centre of the back button shows 'Close Navigation' or 'Open Navigation', never 'Back', and a click there toggles the pane and raises no BackRequested. Top mode works. The layout defect is older than the phase, but the tooltip test of the phase uses a hand-made template with the buttons in a StackPanel and cannot see it."
    artifacts:
      - path: "crates/uno-element/src/navigation/navigation_view.rs"
        issue: "Line 2054 (update_back_and_close_buttons_visibility) ends without UpdateTitleBarPadding, which is not ported. Upstream moves the toggle button below the back button there, or beside it in the overlay modes (NavigationView.cpp:4818-4854). The height of the back button row (4625-4648) is missing too."
      - path: "crates/uno-element/tests/navigation_tooltips.rs"
        issue: "Line 84: the parts are in a StackPanel, so they never overlap"
    missing:
      - "Port the margin of the toggle button and of the pane title holder, and the back button row height"
      - "A Fluent test that hovers and clicks the back button and the toggle button in the Left, LeftCompact and Top modes"
  - truth: "Plan 11-09: No upstream row is excluded any more for missing theme forwarding, a missing ContextFlyout or a missing Fluent corpus"
    status: partial
    reason: "One row is still excluded for a missing Fluent corpus, although uno-theme-fluent has a test file for such rows. This is a small gap and does not affect a success criterion."
    artifacts:
      - path: "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ComboBox.cs.json"
        issue: "Line 24: When_CB_Fluent_And_Theme_Changed is n/a"
    missing:
      - "Port the row (placeholder colour after a theme change) to crates/uno-theme-fluent/tests/popup_theme_pages.rs"
human_verification:
  - test: "After the gaps are closed, start the catalog on Windows and open FlyoutsDialogs. With a real mouse open the Flyout and the MenuFlyout twice near a window edge and choose a menu item. Leave one open, switch Windows between Light, Dark and a contrast theme, then do the same with a tooltip open."
    expected: "Both opens are at the same place and inside the window. The item runs. The open popup takes each theme and does not flash the old one."
    why_human: "The tests use an offscreen host with a fake clock and injected settings, not the real window and the real Windows theme message"
  - test: "On a touch screen, hold a finger for about a second on an element with a ContextFlyout, once on a plain page and once inside a ScrollViewer. Lift the finger."
    expected: "The menu opens during the hold and stays open after the finger lifts"
    why_human: "The tests inject the touch. A real digitizer decides which pressure and which small movements the app gets"
  - test: "With a Japanese IME, compose a word in a TextBox of the catalog and commit it, then compose another and cancel it with Escape"
    expected: "The first word appears once, the second leaves no text"
    why_human: "The composition events are tested with injected IME input. A real IME can send another order"
  - test: "With Narrator on, open a Flyout and a MenuFlyout and move through them with Tab and the arrow keys"
    expected: "Narrator announces the flyout and the menu, then each item"
    why_human: "The automation peers are tested through the tree, not through a screen reader"
---

# Phase 11: Popup, Event and Lost-Edit Fixes Verification Report

**Phase goal:** The gaps that the milestone audit found between phases are closed, so flyouts, tooltips, context menus, events and edits behave as WinUI does in both the loader and the compiled build.
**Verified:** 2026-12-27T10:32:49Z at 181e11af
**Status:** gaps_found
**Re-verification:** No, initial verification

## Result

The phase built what its plans say, and the audit gaps G1, G2, G3, W1, W2, W8 and W10 are closed in the code. The goal is not fully reached. Three older defects stop flyouts, context menus and tooltips from behaving as in WinUI:

1. The mouse does not reach the content of an open Flyout or MenuFlyout. Menu items cannot be clicked.
2. The NavigationView back button lies under the pane toggle button in the left modes.
3. A touch hold opens no context menu on a device that reports a pressure below 0.75.

No plan or review of the phase names them. The summary of 11-06 notes only that a touch in a test needs a pressure of 1.0. The phase tests miss them because they open flyouts through the API, set the PointerOver state directly, use hand-made templates, or send that pressure.

There is also one small gap: an upstream ComboBox row that plan 11-09 should have ported.

Phase 11 is the last phase of the roadmap, so no gap can be deferred to a later phase.

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | First and second open agree, target not covered, inside the window at every edge, placed again on a size change | VERIFIED | `flyout.rs` 68, `flyouts.rs` 42, `flyout_pages.rs` 12 passed. Own test: 252 cases by mouse click, left-to-right and right-to-left, in both builds |
| 2 | Open popups recolour, reopened popups match fresh ones, the target's theme boundary is used, upstream rows ported | VERIFIED | `popup_theme.rs` 17, `popup_theme_pages.rs` 20 (loader and compiled theme), `compiled_popups.rs` 5 passed. Own test: menu with two open sub-menu levels, light to high contrast and back, 0 pixels different, in both builds |
| 3 | Tooltips from loaded XAML, compiled pages, `x:Uid` and C hosts open on hover and focus; NavigationView pane buttons and the AppBarButton accelerator tooltip too | FAILED (partial) | The four sources work: `tool_tip.rs` 75, `created_controls.rs` 4, `capi.rs` 28, `popup_lifecycle.rs` 11 passed. The AppBarButton tooltip opens on hover with its accelerator text (`tool_tip.rs:2545`, and a case in `compiled_popups.rs`), but only with `KeyboardAcceleratorTextOverride` (see the warnings). The back button does not work (gap 2) |
| 4 | ContextRequested from right-click, hold, Shift+F10 and menu key, and it opens the ContextFlyout of any element | FAILED (partial) | On a page a right-click, Shift+F10 and the menu key work: `context_requested.rs` 42, `context_requested_input.rs` 17, `context_requested_rows.rs` 39 passed. A right-click inside a flyout opens nothing (gap 1); the menu key works there. A touch hold works only from a pressure of 0.75 (gap 3) |
| 5 | The seven events are raised, and a test lists every unraised model event | VERIFIED | `property_events.rs` 27, `text_events.rs` 27, `combo_box_editable.rs` 61, `events.rs` (compiled) 17, `event_inventory.rs` 5 passed. The scanner checks both directions and tests itself |
| 6 | NumberBox commits when its page leaves; both presenters have peers | VERIFIED | `lost_edits.rs` 46, `automation_popups.rs` 10 passed. Own test: `{Binding}` on `NumberBox.Value` in a Frame that navigates |

**Score:** 4/6 truths verified (0 present, behavior-unverified)

### Gap 1: the mouse does not reach the content of a Fluent flyout

- **Seen:** with a page under Fluent, `<Button><Button.Flyout><Flyout><Button x:Name="In"/></Flyout></Button.Flyout></Button>`, open the flyout and click the centre of `In`. Click is raised 0 times, on the first and on the second open. The same holds for a `MenuFlyoutItem`. The loader and the compiled theme agree. The base commit 5875c8bc gives the same result.
- **Hit test:** the topmost element at that point is `ScrollBarSeparator`, the last child of the Fluent ScrollViewer template (`ScrollViewer_themeresources.xaml:200-216`). It has Opacity 0 and belongs in the empty Auto/Auto corner cell, but it has the size of the whole content.
- **Cause:** the port sorts Auto definitions before the star ones when it shares out the size of a spanning child (`grid.rs:640-642`). Upstream does the opposite (`Grid.cpp:1527-1540`). In a separate Grid test the corner cell of 0x0 at (96,65) becomes 96x65 at (0,0) when the Grid is measured with infinite size. With a finite size it is right, which is why pages are fine.
- **How sure:** the sort differs from upstream, and the wrong order explains the measured sizes. The fix itself was not tried, because this verification changes no product source.
- **Origin:** commit 5c630f2b (2026-12-16), before this phase.
- **Not affected in the tests made:** ComboBox lists, ScrollViewers on a page, and the keyboard in menus.
- **After the fix:** Grid sizes can change elsewhere, so the goldens need a full run.

### Gap 2: the NavigationView back button is covered

| Mode | Tooltip at the centre of the back button | Click there |
|------|------------------------------------------|-------------|
| Left | "Close Navigation" | the pane closes, no BackRequested |
| LeftCompact | "Open Navigation" | the pane opens, no BackRequested |
| Top | "Back" | BackRequested once |

LeftMinimal gave no answer: the back button had no size there. This happens with the default `IsBackButtonVisible` too, with the loader and the compiled theme. The keyboard focus tooltip of the back button under Fluent was not tested. The phase changed only the tooltips in this file, so the layout defect is older.

### Gap 3: a touch hold needs a pressure that many devices do not report

| Pressure of the touch | 0 | 0.5 | 0.74 | 0.75 | 1.0 |
|---|---|---|---|---|---|
| ContextFlyout after a long hold | closed | closed | closed | open | open |

- **Browser:** the page passes the DOM pressure through (`apps/catalog/web/input.js:251`). The Pointer Events specification sets 0.5 for an active contact on hardware without pressure.
- **Windows:** `pointer_map.rs:196` sets a pressure only when the device marks the field as valid. Otherwise it stays 0.
- **Upstream:** Uno starts the hold without looking at the pressure (`GestureRecognizer.Gesture.cs:225-228`).
- **Effect:** the holding gesture itself does not start, so a tooltip on touch hold depends on the same condition.

### Required Artifacts and Key Links

`verify.artifacts` passes 25 of 25 and `verify.key-links` 21 of 21 over the 14 plans. The code behind them was read: placement (`flyout_base.rs`), theme walk (`popup_root.rs`, `framework_theming.rs`), tooltip service, context menu processor, number box and live tree. All of it is real code that is in use.

### Own Tests

Temporary tests under Fluent, deleted afterwards. All ran with the loader's theme and with the compiled theme (`--features compiled`), except the Grid test, which ran with the first only. The pages themselves were always loaded from XAML text. Compiled pages are covered by the existing catalog and uno-xamlc tests.

| Test | Result |
|------|--------|
| Flyout and MenuFlyout at 9 positions, 7 placements, left-to-right | PASS |
| The same, right-to-left | PASS |
| Tooltip with `{Binding}` on an element of an ItemTemplate, two items | PASS |
| Two open sub-menu levels (opened by key), light to high contrast and back | PASS |
| `{Binding}` on `NumberBox.Value`, page navigates away; with and without an edit | PASS |
| Editable ComboBox with its list open, page navigates away: TextSubmitted once, no popup left | PASS |
| Touch hold on a Border and a Button, in a Grid and in a ScrollViewer, pressure 1.0 | PASS |
| The same hold with the pressures 0, 0.5 and 0.74 | **FAIL** (gap 3) |
| Menu key on a Button inside a Flyout | PASS |
| Click on a ComboBox item | PASS |
| Right-click on an element inside a Flyout | **FAIL** (gap 1) |
| Click on a Button in a Flyout and on a MenuFlyoutItem | **FAIL** (gap 1) |
| Hover and click on the NavigationView back button, 4 modes | **FAIL** in Left and LeftCompact (gap 2) |
| Grid with star and Auto tracks and a spanning child, infinite measure | **FAIL** (cause of gap 1) |

### Existing Tests Run

All passed, none ignored.

| Package | Tests |
|---------|-------|
| uno-element | automation_popups 10, combo_box_editable 61, context_requested 42, context_requested_input 17, context_requested_rows 39, event_inventory 5, flyout 68, flyouts 42, lost_edits 46, navigation_tooltips 11, popup_theme 17, property_events 27, text_events 27, text_input 184, tool_tip 75 |
| uno-theme-fluent, loader and compiled | flyout_pages 12, keyboard_accelerator_pages 8, popup_theme_pages 20 |
| uno-xaml | loader_events 13, resources 18 |
| uno-xamlc | created_controls 4, events 17, parity 11, theme_units 25, xbind 63 |
| uno-capi | capi 28 |
| catalog, loader | popup_lifecycle 11 |
| catalog, compiled | popup_lifecycle 11, compiled_popups 5, compiled_theme_flip 2 |

The full suite and the gates were not run here. The orchestrator runs them. That the tests failed before their fixes, as the summaries say, was not checked.

### Requirements Coverage

All seven IDs are claimed by plans and none is orphaned.

| Requirement | Status | Evidence |
|-------------|--------|----------|
| TREE-03 | SATISFIED | IsEnabledChanged, DataContextChanged |
| TREE-08 | SATISFIED | placement and popup theme |
| RES-05 | SATISFIED | theme walk over open and reopened popups |
| CTRL-01 | BLOCKED | right-click inside a flyout (gap 1), touch hold (gap 3) |
| CTRL-02 | BLOCKED | clicks in flyouts and menus (gap 1), back button (gap 2) |
| CTRL-04 | SATISFIED | ToolTip style in the trimmed compiled theme |
| A11Y-02 | SATISFIED | peers, high contrast |

REQUIREMENTS.md already shows all seven as complete. CTRL-01 and CTRL-02 are too early. This verification did not change that file.

### Guards and Anti-Patterns

- No golden, browser reference, image policy, threshold, size budget, manifest or lock file changed since 5875c8bc.
- No TODO, FIXME, `todo!()` or `#[ignore]` in the changed files.
- Changed test expectations follow upstream lines: tooltip handlers after the owner leaves the tree (`ToolTipService_Partial.cpp:1608-1630`), DataContextChanged propagation (`FrameworkElement_partial.cpp:493-512`).

| File | Finding | Severity |
|------|---------|----------|
| `tracking/upstream-tests/.../Given_ToolTip.cs.json:64`, `KeyboardAcceleratorTests.cs.json:68,132` | The accelerator tooltip shows only `KeyboardAcceleratorTextOverride`. The text of a real `KeyboardAccelerator` is not ported (deviation 08-13, waiting for v2) | Warning |
| `items_repeater.rs`, `FlowLayoutAlgorithm` | A borrow is held while app code runs. Another way back in would panic (11-REVIEW-FIX, "Left open") | Warning |
| `popup.rs` | A popup opened without a child stays invisible when it gets one later. WinUI opens it (11-REVIEW-FIX, "Left open") | Warning |
| `popup.rs`, `ui_element_collection.rs`, `flyout_base.rs`, `tool_tip.rs` | Six review fixes chose an order of events and are marked for human confirmation. That is a review of code, not a check in the app | Info |

### Human Verification Required

Best done after the gaps are closed, in one sitting:

1. **Real window.** Open a Flyout and a MenuFlyout twice near a window edge with a real mouse and choose an item. Switch Windows between Light, Dark and a contrast theme with a popup and a tooltip open. Expected: same place, inside the window, the item runs, colours follow without a flash.
2. **Touch screen.** Hold a finger on an element with a ContextFlyout, on a page and in a ScrollViewer. Expected: the menu opens during the hold and stays.
3. **Japanese IME.** Compose and commit a word, then compose and cancel one. Expected: the first appears once, the second leaves nothing.
4. **Narrator.** Open a Flyout and a MenuFlyout and move through them. Expected: the flyout, the menu and each item are announced.

---

_Verified: 2026-12-27T10:32:49Z_
_Verifier: Claude (gsd-verifier)_
