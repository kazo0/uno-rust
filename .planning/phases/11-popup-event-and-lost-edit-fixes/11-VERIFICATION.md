---
phase: 11-popup-event-and-lost-edit-fixes
verified: 2026-12-27T13:33:30Z
revision: 96aaa14d
status: human_needed
score: 6/6 roadmap success criteria verified
covered_files: [".planning/phases/11-popup-event-and-lost-edit-fixes/11-01-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-01-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-02-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-02-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-03-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-03-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-04-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-04-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-05-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-05-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-06-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-06-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-07-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-07-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-08-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-08-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-09-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-09-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-10-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-10-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-11-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-11-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-12-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-12-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-13-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-13-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-14-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-14-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-15-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-15-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-16-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-16-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-17-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-17-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-18-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-18-SUMMARY.md","apps/catalog/src/generated/mod.rs","apps/catalog/tests/catalog_pages.rs","apps/catalog/tests/compiled_popups.rs","apps/catalog/tests/popup_lifecycle.rs","crates/uno-binding/src/binding_expression.rs","crates/uno-binding/tests/binding_expression.rs","crates/uno-capi/tests/capi.rs","crates/uno-element/src/automation/framework_element_automation_peer.rs","crates/uno-element/src/composition_target.rs","crates/uno-element/src/content_control.rs","crates/uno-element/src/content_presenter.rs","crates/uno-element/src/content_root.rs","crates/uno-element/src/context_menu_processor.rs","crates/uno-element/src/control.rs","crates/uno-element/src/direct_manipulation.rs","crates/uno-element/src/dropdowns/combo_box.rs","crates/uno-element/src/dropdowns/combo_box_event_args.rs","crates/uno-element/src/dropdowns/mod.rs","crates/uno-element/src/event_manager.rs","crates/uno-element/src/flyout_base.rs","crates/uno-element/src/flyout_presenter.rs","crates/uno-element/src/flyout_presenter_automation_peer.rs","crates/uno-element/src/focus_manager.rs","crates/uno-element/src/framework_element.rs","crates/uno-element/src/gesture_events.rs","crates/uno-element/src/gesture_input.rs","crates/uno-element/src/grid.rs","crates/uno-element/src/input_manager.rs","crates/uno-element/src/items_control.rs","crates/uno-element/src/keyboard.rs","crates/uno-element/src/lib.rs","crates/uno-element/src/live_tree.rs","crates/uno-element/src/menu_flyout_presenter.rs","crates/uno-element/src/menu_flyout_presenter_automation_peer.rs","crates/uno-element/src/menu_flyout_sub_item.rs","crates/uno-element/src/navigation/navigation_view.rs","crates/uno-element/src/navigation/navigation_view_item.rs","crates/uno-element/src/pointer_input.rs","crates/uno-element/src/popup.rs","crates/uno-element/src/popup_root.rs","crates/uno-element/src/repeater/items_repeater.rs","crates/uno-element/src/scrolling/scroll_bar.rs","crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs","crates/uno-element/src/scrolling/scroll_viewer.rs","crates/uno-element/src/selectors/selector.rs","crates/uno-element/src/selectors/selector_automation_peer.rs","crates/uno-element/src/selectors/selector_item.rs","crates/uno-element/src/tabs/tab_view.rs","crates/uno-element/src/text_block.rs","crates/uno-element/src/text_editing/mod.rs","crates/uno-element/src/text_editing/number_box.rs","crates/uno-element/src/text_editing/password_box.rs","crates/uno-element/src/text_editing/text_box.rs","crates/uno-element/src/text_editing/text_event_args.rs","crates/uno-element/src/text_editing/text_selection.rs","crates/uno-element/src/text_input.rs","crates/uno-element/src/tool_tip.rs","crates/uno-element/src/tool_tip_service.rs","crates/uno-element/src/ui_element.rs","crates/uno-element/src/ui_element_collection.rs","crates/uno-element/src/virtualization/item_container_generator.rs","crates/uno-element/src/visual_state_manager.rs","crates/uno-element/tests/automation_popups.rs","crates/uno-element/tests/button.rs","crates/uno-element/tests/combo_box_editable.rs","crates/uno-element/tests/content_controls.rs","crates/uno-element/tests/context_requested.rs","crates/uno-element/tests/context_requested_input.rs","crates/uno-element/tests/context_requested_rows.rs","crates/uno-element/tests/dropdowns.rs","crates/uno-element/tests/event_inventory.rs","crates/uno-element/tests/flyout.rs","crates/uno-element/tests/flyouts.rs","crates/uno-element/tests/gestures.rs","crates/uno-element/tests/items_repeater.rs","crates/uno-element/tests/lost_edits.rs","crates/uno-element/tests/navigation_tooltips.rs","crates/uno-element/tests/navigation_view.rs","crates/uno-element/tests/panels_grid.rs","crates/uno-element/tests/popup_theme.rs","crates/uno-element/tests/property_events.rs","crates/uno-element/tests/scroll_viewer.rs","crates/uno-element/tests/tab_view.rs","crates/uno-element/tests/text_events.rs","crates/uno-element/tests/text_input.rs","crates/uno-element/tests/tool_tip.rs","crates/uno-host-win32/src/host.rs","crates/uno-host-win32/src/key_map.rs","crates/uno-input/src/gesture.rs","crates/uno-input/tests/gesture_recognizer.rs","crates/uno-props/src/inherited_properties.rs","crates/uno-props/src/namescope/mod.rs","crates/uno-props/src/namescope/name_scope_root.rs","crates/uno-props/src/namescope/name_scope_table.rs","crates/uno-props/src/namescope/standard_name_scope_table.rs","crates/uno-props/src/namescope/template_name_scope_table.rs","crates/uno-props/src/property_system.rs","crates/uno-props/src/theming.rs","crates/uno-styling/src/application.rs","crates/uno-styling/src/framework_theming.rs","crates/uno-styling/src/lib.rs","crates/uno-styling/src/theme_resource.rs","crates/uno-styling/tests/theme_resource.rs","crates/uno-theme-fluent/src/lib.rs","crates/uno-theme-fluent/tests/contract/ScrollViewer.json","crates/uno-theme-fluent/tests/control_release.rs","crates/uno-theme-fluent/tests/flyout_mouse.rs","crates/uno-theme-fluent/tests/flyout_pages.rs","crates/uno-theme-fluent/tests/keyboard_accelerator_pages.rs","crates/uno-theme-fluent/tests/navigation_fluent.rs","crates/uno-theme-fluent/tests/popup_theme_pages.rs","crates/uno-theme-fluent/tests/scroll_indicators.rs","crates/uno-theme-fluent/tests/template_contract.rs","crates/uno-theme-fluent/tests/text_input_fluent.rs","crates/uno-theme-fluent/tests/theme_resource_strings.rs","crates/uno-xaml/src/loader.rs","crates/uno-xaml/tests/loader.rs","crates/uno-xaml/tests/loader_events.rs","crates/uno-xaml/tests/resources.rs","crates/uno-xamlc/src/emit/mod.rs","crates/uno-xamlc/src/theme/created.rs","crates/uno-xamlc/tests/created_controls.rs","crates/uno-xamlc/tests/emit_pages.rs","crates/uno-xamlc/tests/events.rs","crates/uno-xamlc/tests/fixtures/events/TypedEvents.xaml","crates/uno-xamlc/tests/fixtures/events/TypedEvents.xaml.rs","crates/uno-xamlc/tests/fixtures/events/mod.rs","crates/uno-xamlc/tests/fixtures/parity/ToolTips.xaml","crates/uno-xamlc/tests/fixtures/xbind/NumberPage.xaml","crates/uno-xamlc/tests/fixtures/xbind/NumberPage.xaml.rs","crates/uno-xamlc/tests/generated/build_modes/mod.rs","crates/uno-xamlc/tests/generated/byuse/mod.rs","crates/uno-xamlc/tests/generated/byuse_combo/mod.rs","crates/uno-xamlc/tests/generated/byuse_keys/mod.rs","crates/uno-xamlc/tests/generated/catalog_regressions/mod.rs","crates/uno-xamlc/tests/generated/events/helpers.rs","crates/uno-xamlc/tests/generated/events/mod.rs","crates/uno-xamlc/tests/generated/events/typed_events.rs","crates/uno-xamlc/tests/generated/events/xamlc-coverage.json","crates/uno-xamlc/tests/generated/markup/mod.rs","crates/uno-xamlc/tests/generated/pages/mod.rs","crates/uno-xamlc/tests/generated/parity/helpers.rs","crates/uno-xamlc/tests/generated/parity/mod.rs","crates/uno-xamlc/tests/generated/parity/theme.rs","crates/uno-xamlc/tests/generated/parity/tool_tips.rs","crates/uno-xamlc/tests/generated/parity/xamlc-coverage.json","crates/uno-xamlc/tests/generated/ported/mod.rs","crates/uno-xamlc/tests/generated/ported_resources/mod.rs","crates/uno-xamlc/tests/generated/templates/mod.rs","crates/uno-xamlc/tests/generated/xbind/helpers.rs","crates/uno-xamlc/tests/generated/xbind/mod.rs","crates/uno-xamlc/tests/generated/xbind/number_page.rs","crates/uno-xamlc/tests/generated/xbind/xamlc-coverage.json","crates/uno-xamlc/tests/generated/xbind_templates/mod.rs","crates/uno-xamlc/tests/parity.rs","crates/uno-xamlc/tests/theme_units.rs","crates/uno-xamlc/tests/xbind.rs","docs/porting/control-module.md","tools/wasm/scenarios/measure.mjs","tracking/deviations/05-03-gesture-recognition-follows-uno.md","tracking/deviations/05-10-gesture-order-adaptations.md","tracking/deviations/07-01-automation-context-requested.md","tracking/deviations/08-02-button-is-enabled-coercion.md","tracking/deviations/08-09-combo-box-deviations.md","tracking/deviations/08-11-menu-flyout.md","tracking/deviations/08-36-theme-walk.md","tracking/deviations/09-26-binding-lost-focus.md","tracking/deviations/11-07-data-context-changed.md","tracking/deviations/11-10-text-composition-events.md","tracking/deviations/11-16-navigation-view-title-bar.md","tracking/deviations/11-17-reopen-limit.md","tracking/deviations/11-18-scroll-indicators.md","tracking/deviations/11-wrap-grid-deferred.md","tracking/events-not-raised.txt","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Button.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ComboBox.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentControl.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.skia.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/Given_ItemsRepeater.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_ThemeResources.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.ContextFlyoutParentChain.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.ContextRequested.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.GamepadContextMenu.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_ContextRequested.Injection.Bubbling.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_ContextRequested.Injection.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_ContextRequested.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/FrameworkElementTests/Given_FindName.cs.json"]
covered_digest: "v4:sha256:a2c4ad4f1ca5846e608d55206bffe3abe3e19094ace0e9dedb5025722e950b2e"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: 4/6
  previous_revision: 181e11af
  gaps_closed:
    - "SC4: the mouse reaches the content of Fluent flyouts, menus and sub-menus, and a right-click inside a flyout opens the ContextFlyout (11-15)"
    - "SC4: a touch hold opens the ContextFlyout at any pressure (11-17)"
    - "SC3: the NavigationView back, close and toggle buttons do not overlap, and each shows its own tooltip (11-16)"
    - "Plan 11-09: the last row excluded for a missing Fluent corpus, When_CB_Fluent_And_Theme_Changed, is ported (11-17)"
  gaps_remaining: []
  regressions: []
human_verification:
  - test: "Start the catalog on Windows and open FlyoutsDialogs. With a real mouse open the Flyout and the MenuFlyout twice near a window edge and choose a menu item. Leave one open and switch Windows between Light, Dark and a contrast theme, then do the same with a tooltip open. On a long page drag the scroll bar."
    expected: "Both opens are at the same place and inside the window. The item runs. The open popup takes each theme and does not flash the old one. The bar appears when the mouse moves, can be dragged, and goes away about 2 s after the last move."
    why_human: "The tests use an offscreen host with a fake clock and injected settings, not the real window and the real Windows theme message"
  - test: "On a touch screen, hold a finger for about a second on an element with a ContextFlyout, once on a plain page and once inside a ScrollViewer. Lift the finger, then tap an item."
    expected: "The menu opens during the hold, stays open after the finger lifts, and the item runs"
    why_human: "The tests inject the touch. A real digitizer decides which pressure and which small movements the app gets"
  - test: "With a Japanese IME, compose a word in a TextBox of the catalog and commit it, then compose another and cancel it with Escape"
    expected: "The first word appears once, the second leaves no text"
    why_human: "The composition events are tested with injected IME input. A real IME can send another order"
  - test: "With Narrator on, open a Flyout and a MenuFlyout and move through them with Tab and the arrow keys"
    expected: "Narrator announces the flyout and the menu, then each item"
    why_human: "The automation peers are tested through the tree, not through a screen reader"
  - test: "Look at the catalog shell in a wide and in a narrow window. The back arrow is now above the menu button (wide) or beside it (narrow), and the pane items start 40 px lower."
    expected: "It looks like a WinUI NavigationView. The arrow and the menu button are not drawn over each other"
    why_human: "Plan 11-16 changed the look of the shell, and no golden shows the shell"
  - test: "Decide what happens to the overflow menu of CommandBar (Defect 1 in this report): fix it before CTRL-02 is ticked, or defer it in writing"
    expected: "A plan, or a row in deferred-items.md and a note at CTRL-02"
    why_human: "The defect is older than the phase and no success criterion covers it, but CTRL-02 names CommandBar and Phase 11 is the last phase of the roadmap"
---

# Phase 11: Popup, Event and Lost-Edit Fixes Verification Report

**Phase goal:** The gaps that the milestone audit found between phases are closed, so flyouts, tooltips, context menus, events and edits behave as WinUI does in both the loader and the compiled build.
**Verified:** 2026-12-27T13:33:30Z at 96aaa14d
**Status:** human_needed
**Re-verification:** Yes, after the gap plans 11-15 to 11-18

## Result

All six success criteria are met in the code and in the tests. The four gaps of the previous report are closed, and nothing that passed before has broken. The status is `human_needed` because six points need a person: four checks on real devices, one look at the catalog shell, and one decision.

**The decision is about a defect that my own test found: under the Fluent theme, the overflow menu of a CommandBar is invisible and takes no clicks.** It is older than the phase, and no criterion of the phase covers it. But CTRL-02 names CommandBar, so I advise not to tick CTRL-02 yet. CTRL-01 may be ticked.

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | First and second open agree, target not covered, inside the window at every edge, placed again on a size change | VERIFIED | `flyout.rs` 68, `flyouts.rs` 42, `flyout_pages.rs` 12, `popup_lifecycle.rs` 13. The functions that compute the place have not changed since the previous report, so its own test (252 cases) was not repeated. 11-17 changed how a flyout shows and hides, and the tests named here cover that |
| 2 | Open popups recolour, reopened popups match fresh ones, the target's theme boundary is used, upstream rows ported | VERIFIED | `popup_theme.rs` 17, `popup_theme_pages.rs` 21, `compiled_popups.rs` 5, `compiled_theme_flip.rs` 2 |
| 3 | Tooltips from loaded XAML, compiled pages, `x:Uid` and C hosts open on hover and focus; NavigationView pane buttons and the AppBarButton accelerator tooltip too | VERIFIED | `tool_tip.rs` 75, `created_controls.rs` 4, `capi.rs` 28, `navigation_tooltips.rs` 11. The pane buttons: `navigation_fluent.rs`, `pane_buttons_show_their_own_tool_tips`. The accelerator tooltip works only with `KeyboardAcceleratorTextOverride` (deviation 08-13) |
| 4 | ContextRequested from right-click, hold, Shift+F10 and menu key, and it opens the ContextFlyout of any element; TextBox and PasswordBox keep their menus | VERIFIED | `context_requested.rs` 42, `context_requested_input.rs` 19, `context_requested_rows.rs` 39, `flyout_mouse.rs` 12. Own tests: right-click and touch hold inside a ScrollViewer |
| 5 | The seven events are raised, and a test lists every unraised model event | VERIFIED | `property_events.rs` 27, `text_events.rs` 27, `combo_box_editable.rs` 63, `events.rs` (compiled) 17, `loader_events.rs` 13, `event_inventory.rs` 5 |
| 6 | NumberBox commits when its page leaves; both presenters have peers | VERIFIED | `lost_edits.rs` 53, `automation_popups.rs` 10 |

**Score:** 6/6 truths verified (0 present, behavior-unverified)

"Compiled" has two meanings in this report. The tests in `uno-theme-fluent` use the compiled theme, but load their pages from XAML text. The tests in `apps/catalog` and `uno-xamlc` use compiled pages too.

### The gaps of the previous report

| Gap | Now | Evidence |
|-----|-----|----------|
| 1. The mouse does not reach the content of Fluent flyouts, menus and sub-menus | **Closed** | `grid.rs:642` now stops at a non-Auto definition, as `Grid.cpp:1527-1540` does. `flyout_mouse.rs` clicks a Button and a menu item on both opens, opens a sub-menu by hover, click and tap, and right-clicks inside a flyout. `popup_lifecycle.rs` does the same with a real catalog page in both builds. `panels_grid.rs` 113 passed |
| 2. The NavigationView back button lies under the toggle button | **Closed** | `UpdateTitleBarPadding` is ported (`navigation_view.rs:2224`). `navigation_fluent.rs` 24 passed: clicks and tooltips in Left, LeftCompact, LeftMinimal and Top, no overlap of the drawn buttons, and a change of the mode |
| 3. A touch hold needs a pressure of 0.75 | **Closed** | The condition is gone from `gesture.rs`. `gesture_recognizer.rs` 49 and `context_requested_input.rs` 19 passed, at pressures 0 and 0.5. Own test: the same inside a ScrollViewer |
| 4. One upstream ComboBox row still excluded | **Closed** | `when_cb_fluent_and_theme_changed` in `popup_theme_pages.rs`. No row is excluded for theme forwarding or a missing ContextFlyout any more. Two rows in `Given_TextBox` still name the Fluent corpus: they need a Material style that is not part of Fluent. Four other rows have a doubtful reason, see "Tracker rows" |

### Plan 11-18

| Claim | Verdict | Evidence |
|-------|---------|----------|
| The scroll bar works with the mouse in the default setting, on a page and in a long menu | VERIFIED | `scroll_indicators.rs` 23 and `flyout_mouse.rs` 12, loader theme and compiled theme. Own test on six catalog pages, loaded and compiled |
| It hides after 2 s, stays under the pointer, and the app is idle afterwards | VERIFIED | `scroll_indicators.rs`, among them `a_move_shows_the_bar_for_two_seconds` and `the_wait_before_the_hide_is_one_deadline` |
| A string behind `{ThemeResource}` becomes the type of the property in both builds | VERIFIED | `theme_resource_strings.rs` 7 (loader) and 8 (compiled), `theme_resource.rs` 15 in uno-styling, `emit_pages.rs` 21 for a compiled page without the loader and without a theme |

### Tracker rows

I read all 27 rows that are not ported and name a theme, Fluent or a ContextFlyout. Four have a reason that no longer holds. None is about popups or was named by plan 11-09, so gap 4 stays closed. I ran what they test:

| Row | Reason in the tracker | What the port does |
|-----|-----------------------|--------------------|
| `Given_TextBox.When_TB_Fluent_And_Theme_Changed` | covered by other rows | Right: the placeholder follows the theme. It can be ported |
| `Given_ObjectAnimationUsingKeyFrames.When_Theme_Changed_Animated_Value` | needs live theme and controls | Right: the disabled CheckBox follows the theme. It can be ported |
| `Given_ColorAnimationUsingKeyFrames.When_ThemeChanged_WithColorBinding` and `..._WithBrushBinding_AndColorPath` | needs live theme and controls | **Wrong**, see Defect 3 |

### Own Tests

Temporary tests with real pointer events under Fluent, deleted afterwards. All ran in both builds with the same results. As a control, the first set also ran on the base commit 5875c8bc: 11 of its 14 tests failed there. The touch events carry the left-button flag, as both hosts send it (`pointer_map.rs:248`, `uno-host-wasm/src/input.rs:209`). The headless helper `finger().tap()` leaves it out, and a tap from it does not run a menu item, so tests should not use it for that.

| Test | Result |
|------|--------|
| ComboBox with 60 items: drag the thumb to the end, click the last item, open again and choose again | PASS |
| The same with an editable ComboBox | PASS |
| ComboBox list by the arrow, by a click on the track, and by the wheel; the list stays open and nothing is chosen | PASS |
| ContextFlyout inside a ScrollViewer: scroll by the thumb, right-click, choose the item, twice, then scroll on | PASS |
| ContextFlyout on the ScrollViewer itself | PASS |
| Touch hold inside a ScrollViewer at the pressures 0, 0.5 and 1: opens during the hold, stays after the lift, shows no bar, a tap runs the item | PASS |
| Touch pan over the same element: scrolls, opens no menu | PASS |
| ScrollViewer inside a Flyout: drag its bar, click the button at the end, click outside to close | PASS |
| ListView, ListBox and GridView with 200 items: drag the bar, nothing is selected, then click the last item | PASS |
| TextBox with 80 lines: drag the bar, no text is selected | PASS |
| NavigationView pane with 40 items: drag the bar, click the last item | PASS |
| ContentDialog: drag the bar of its content, click the primary button | PASS |
| Top NavigationView: overflow menu, drag its bar, click the last item | PASS, but only after a change of the width (Defect 2) |
| Six catalog pages in a low window: drag the page's bar to the end | PASS |
| CommandBar: open the overflow menu, click a command | **FAIL** (Defect 1) |
| Color animation of a brush in a visual state | **FAIL** (Defect 3) |

### Defects found

None is within a criterion of the phase, and all are older: each gives the same result on the base commit 5875c8bc.

**Defect 1: the overflow menu of a CommandBar is invisible and takes no clicks under Fluent.** Affects CTRL-02.
- **Steps:** a page of 800x500 with `<CommandBar VerticalAlignment="Center"><AppBarButton Label="Primary"/><CommandBar.SecondaryCommands>` and three `AppBarButton`s. Click "...", wait 60 frames, click the first command.
- **Seen:** `IsOpen` is true. The content of the popup is 160x173 and starts at the top left corner of the bar, (0,226). The hit test at the centre of the command finds nothing in the popup, and Click is raised 0 times. With the CommandBar markup of the catalog page CommandsLayout, only pixels inside the bar change. Both builds agree.
- **Cause, by reading:** the template clips the menu to `CommandBarTemplateSettings.OverflowContentClipRect`. WinUI sets it in `CommandBar_Partial.cpp:2257`. The port never sets it, so the clip is empty. The other sizes set near there are missing too, and the menu would lie at the left end of the bar, on top of it. The fix was not tried.
- **Why no test saw it:** `commands.rs` uses a hand-made template, and invokes the command through automation or places the popup itself. No golden shows an open bar.
- **Record:** deviation 08-13 says that the horizontal offset is not ported. It does not say that the menu is invisible.

**Defect 2: a Top NavigationView does not move items to the overflow menu when it loads.** Belongs to CTRL-03.
- **Steps:** a page 800 wide with `<NavigationView PaneDisplayMode="Top">` and 14 items "Item 0" to "Item 13".
- **Seen:** the list of items is 1068 wide, and `TopNavOverflowButton` stays collapsed, also after 120 more frames. With 60 items and then `Width="700"`, the button appears, and its menu works with the mouse.
- **Cause, by reading:** `recompute_top_navigation_overflow` runs before the items have a width, and nothing runs it again. WinUI does this work in its measure pass (`NavigationView.cpp:1366`).

**Defect 3: a color animation of a brush in a visual state has no effect.** Belongs to ANIM-02.
- **Steps:** a page with `<Rectangle x:Name="R" Fill="Red"/>` and a state whose storyboard has `<ColorAnimationUsingKeyFrames Storyboard.TargetName="R" Storyboard.TargetProperty="(Shape.Fill).(SolidColorBrush.Color)"><LinearColorKeyFrame KeyTime="0" Value="Blue"/>`. Call `GoToState`, wait 30 frames.
- **Seen:** `GoToState` returns true, but the brush and the pixels stay red. A literal color, `{ThemeResource}`, `{StaticResource}` and `{Binding}` all fail, with a local fill and with one from a style.
- **Cause:** not known. Fluent templates use the same path, for example in ToggleSwitch; whether they are affected was not checked.

**Known before, seen again:** the context menu of TextBox and PasswordBox is an empty box, because its buttons are not drawn (deviation 08-06). Criterion 4 asks only that these menus stay as they are. The record says that the buttons follow when the CommandBar family lands. That family has landed, so the record is out of date.

### Open items that no criterion covers

| Item | Where |
|------|-------|
| ToolTip and CommandBar/AppBar nest without a limit when handlers of Opened and Closed work against each other | `deferred-items.md`, T-11-39 |
| The same for PaneOpening/PaneClosing of NavigationView and for ShowAt in Flyout.Opening, by reading only | `deferred-items.md`, T-11-39 |
| An ItemsRepeater without a template ends the process when a handler sets the first ItemTemplate during a measure pass, by reading only | `deferred-items.md`, T-11-40 |
| A VisualState setter with `Target="Box.Padding"` does not resolve in a UserControl that is written inline in a Page | `deferred-items.md` |
| `UpdatePaneToggleSize` is not ported: a long PaneTitle runs over the content | deviation 11-16 |
| `Grid::LockDefinitions` is not ported, and no deviation record says so | 11-15-SUMMARY, open point 2 |
| A host that uses neither the loader, nor the compiled theme, nor a generated `register_all` has no string converter for `{ThemeResource}`. Strict mode records it | 11-18-SUMMARY |
| A popup opened without a child stays invisible when it gets one later | 11-REVIEW-FIX |
| The accelerator tooltip shows only `KeyboardAcceleratorTextOverride` | deviation 08-13 |

### Required Artifacts and Key Links

`verify.artifacts` passes 34 of 34 and `verify.key-links` 27 of 27 over the 18 plans. The changed code of the gap plans was read, and it is in use.

### Existing Tests Run

All passed, none ignored.

| Package | Tests |
|---------|-------|
| uno-element | 796 in 18 files: automation_popups 10, combo_box_editable 63, context_requested 42, context_requested_input 19, context_requested_rows 39, dropdowns 75, event_inventory 5, flyout 68, flyouts 42, lost_edits 53, navigation_tooltips 11, navigation_view 50, panels_grid 113, popup_theme 17, property_events 27, scroll_viewer 60, text_events 27, tool_tip 75 |
| uno-theme-fluent, loader / compiled | flyout_mouse 12, flyout_pages 12, keyboard_accelerator_pages 8, navigation_fluent 24, popup_theme_pages 21, scroll_indicators 23, template_contract 12 / 13, theme_resource_strings 7 / 8 |
| uno-input, uno-styling, uno-xaml | gesture_recognizer 49; theme_resource 15; loader_events 13, resources 18 |
| uno-xamlc | created_controls 4, emit_pages 21, events 17, parity 11, xbind 63 |
| uno-capi | capi 28 |
| catalog, loader | catalog_pages 27, popup_lifecycle 13 |
| catalog, compiled | catalog_pages 27, compiled_popups 5, compiled_theme_flip 2, popup_lifecycle 13 |

**From the logs of the orchestrator's gate, not run here** (no code has changed since the merge of 11-18):
- Full suite: 5563 passed, 0 failed, 1 ignored. Compiled theme: 282 passed. Compiled catalog: 99 passed.
- 84 of 84 goldens pass, and 65 of 65 compiled images match those of the loader.
- Size of `hello`: 220,774 bytes under the budget. `canary.log` ends with "OVER BUDGET", and it must: CI expects that build to fail (`ci.yml:124-132`).
- The `port-status` log lists no violation. It does not record the exit code.

That the new tests failed before their fixes, as the summaries say, was not checked test by test. The control run on the base commit shows it for the same behaviours.

### Requirements Coverage

| Requirement | Status | Evidence |
|-------------|--------|----------|
| TREE-03, TREE-08, RES-05, CTRL-04, A11Y-02 | SATISFIED | As before; the tests above passed again |
| CTRL-01 | SATISFIED, **may be ticked** | Scroll bars: `scroll_indicators.rs`, `scroll_viewer.rs`. Grid: `panels_grid.rs`. Context menus and holds: `context_requested*.rs`, `gesture_recognizer.rs`. Popups and tooltips: `flyout.rs`, `tool_tip.rs` |
| CTRL-02 | Phase part SATISFIED, **do not tick yet** | The two reasons of the previous report are gone: `flyout_mouse.rs`, `navigation_fluent.rs`, `popup_lifecycle.rs`, `combo_box_editable.rs`, `lost_edits.rs`. But the requirement names CommandBar, and Defect 1 stands. Tick it after a fix, or after the owner has deferred the defect in writing |

This verification did not change REQUIREMENTS.md, ROADMAP.md or STATE.md.

### Anti-Patterns

- No golden, browser reference, image policy, threshold, size budget, manifest or lock file changed since 5875c8bc.
- No TODO marker of the blocking kind, `todo!()` or new `#[ignore]` in the files that the gap plans changed.
- One existing expectation changed in 11-17 (the pressure test, against upstream) and one test method in 11-18 (`template_contract.rs` now lets animations run for up to 3 s). Both reasons hold: Uno reads no pressure there, and an animation with a BeginTime has not started at time zero.

### Advisory (New Scope, Unevidenced)

None. The three defects have a test result.

## What the CI browser job must show

The browser build was not checked here. In `wasm-browser`:

1. `catalog --case reports` and `--case artifacts` pass.
2. The `catalog_pages`, `catalog_a11y` and `browser_metrics` tests pass on the runners.
3. `catalog --case ci` passes with the unchanged Linux references. In its live part look at `visit.Buttons.idle` (no frames at rest, now that a bar can wait to hide), `edit.focus` and `after.focus` (the shell's items moved by 40 px).
4. `wasm-measure`: the idle window now clicks TextInput at y 224. Idle figures measured between 11-16 and 11-18 are not valid.

A browser reports a touch pressure of 0.5 on hardware without pressure, so the hold fix matters there. No browser test holds a finger, so human check 2 is worth doing in a browser too.

## Human Verification Required

1. **Real window.** Open a Flyout and a MenuFlyout twice near a window edge with a real mouse and choose an item. Switch Windows between Light, Dark and a contrast theme with a popup and a tooltip open. Drag the scroll bar of a long page. Expected: same place, inside the window, the item runs, colours follow without a flash, the bar can be used and hides after about 2 s.
2. **Touch screen.** Hold a finger on an element with a ContextFlyout, on a page and in a ScrollViewer. Expected: the menu opens during the hold, stays, and its item can be tapped.
3. **Japanese IME.** Compose and commit a word, then compose and cancel one. Expected: the first appears once, the second leaves nothing.
4. **Narrator.** Open a Flyout and a MenuFlyout and move through them. Expected: the flyout, the menu and each item are announced.
5. **Catalog shell.** Look at it in a wide and in a narrow window. Expected: the back arrow is above or beside the menu button, as in WinUI, and nothing overlaps.
6. **Decision.** Fix the overflow menu of CommandBar (Defect 1) before CTRL-02 is ticked, or defer it in writing.

Defects 2 and 3 need no decision for this phase, but they have no owner yet. Put them in the backlog or in `deferred-items.md`.

## Re-verification history

| Date | Revision | Status | Score | What was open |
|------|----------|--------|-------|---------------|
| 2026-12-27 | 181e11af | gaps_found | 4/6 | Mouse in Fluent flyouts, touch hold pressure, NavigationView back button, one ComboBox row |
| 2026-12-27 | 96aaa14d | human_needed | 6/6 | Four device checks, the look of the shell, the decision about CommandBar |

---

_Verified: 2026-12-27T13:33:30Z_
_Verifier: Claude (gsd-verifier)_
