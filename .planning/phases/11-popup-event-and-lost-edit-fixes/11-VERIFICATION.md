---
phase: 11-popup-event-and-lost-edit-fixes
verified: 2026-12-29T14:17:18Z
revision: 7945ad94
status: human_needed
score: 6/6 roadmap success criteria verified
covered_files: [".planning/phases/11-popup-event-and-lost-edit-fixes/11-01-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-01-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-02-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-02-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-03-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-03-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-04-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-04-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-05-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-05-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-06-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-06-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-07-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-07-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-08-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-08-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-09-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-09-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-10-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-10-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-11-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-11-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-12-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-12-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-13-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-13-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-14-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-14-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-15-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-15-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-16-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-16-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-17-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-17-SUMMARY.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-18-PLAN.md",".planning/phases/11-popup-event-and-lost-edit-fixes/11-18-SUMMARY.md","apps/catalog/src/generated/mod.rs","apps/catalog/tests/catalog_pages.rs","apps/catalog/tests/compiled_popups.rs","apps/catalog/tests/popup_lifecycle.rs","crates/uno-binding/src/binding_expression.rs","crates/uno-binding/tests/binding_expression.rs","crates/uno-capi/tests/capi.rs","crates/uno-element/src/automation/framework_element_automation_peer.rs","crates/uno-element/src/composition_target.rs","crates/uno-element/src/content_control.rs","crates/uno-element/src/content_presenter.rs","crates/uno-element/src/content_root.rs","crates/uno-element/src/context_menu_processor.rs","crates/uno-element/src/control.rs","crates/uno-element/src/direct_manipulation.rs","crates/uno-element/src/dropdowns/combo_box.rs","crates/uno-element/src/dropdowns/combo_box_event_args.rs","crates/uno-element/src/dropdowns/mod.rs","crates/uno-element/src/event_manager.rs","crates/uno-element/src/flyout_base.rs","crates/uno-element/src/flyout_presenter.rs","crates/uno-element/src/flyout_presenter_automation_peer.rs","crates/uno-element/src/focus_manager.rs","crates/uno-element/src/framework_element.rs","crates/uno-element/src/gesture_events.rs","crates/uno-element/src/gesture_input.rs","crates/uno-element/src/grid.rs","crates/uno-element/src/input_manager.rs","crates/uno-element/src/items_control.rs","crates/uno-element/src/keyboard.rs","crates/uno-element/src/lib.rs","crates/uno-element/src/live_tree.rs","crates/uno-element/src/menu_flyout_presenter.rs","crates/uno-element/src/menu_flyout_presenter_automation_peer.rs","crates/uno-element/src/menu_flyout_sub_item.rs","crates/uno-element/src/navigation/navigation_view.rs","crates/uno-element/src/navigation/navigation_view_item.rs","crates/uno-element/src/pointer_input.rs","crates/uno-element/src/popup.rs","crates/uno-element/src/popup_root.rs","crates/uno-element/src/repeater/items_repeater.rs","crates/uno-element/src/scrolling/scroll_bar.rs","crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs","crates/uno-element/src/scrolling/scroll_viewer.rs","crates/uno-element/src/selectors/selector.rs","crates/uno-element/src/selectors/selector_automation_peer.rs","crates/uno-element/src/selectors/selector_item.rs","crates/uno-element/src/tabs/tab_view.rs","crates/uno-element/src/text_block.rs","crates/uno-element/src/text_editing/mod.rs","crates/uno-element/src/text_editing/number_box.rs","crates/uno-element/src/text_editing/password_box.rs","crates/uno-element/src/text_editing/text_box.rs","crates/uno-element/src/text_editing/text_event_args.rs","crates/uno-element/src/text_editing/text_selection.rs","crates/uno-element/src/text_input.rs","crates/uno-element/src/tool_tip.rs","crates/uno-element/src/tool_tip_service.rs","crates/uno-element/src/ui_element.rs","crates/uno-element/src/ui_element_collection.rs","crates/uno-element/src/virtualization/item_container_generator.rs","crates/uno-element/src/visual_state_manager.rs","crates/uno-element/tests/automation_popups.rs","crates/uno-element/tests/button.rs","crates/uno-element/tests/combo_box_editable.rs","crates/uno-element/tests/content_controls.rs","crates/uno-element/tests/context_requested.rs","crates/uno-element/tests/context_requested_input.rs","crates/uno-element/tests/context_requested_rows.rs","crates/uno-element/tests/dropdowns.rs","crates/uno-element/tests/event_inventory.rs","crates/uno-element/tests/flyout.rs","crates/uno-element/tests/flyouts.rs","crates/uno-element/tests/gestures.rs","crates/uno-element/tests/items_repeater.rs","crates/uno-element/tests/lost_edits.rs","crates/uno-element/tests/navigation_tooltips.rs","crates/uno-element/tests/navigation_view.rs","crates/uno-element/tests/panels_grid.rs","crates/uno-element/tests/popup_theme.rs","crates/uno-element/tests/property_events.rs","crates/uno-element/tests/scroll_viewer.rs","crates/uno-element/tests/tab_view.rs","crates/uno-element/tests/text_events.rs","crates/uno-element/tests/text_input.rs","crates/uno-element/tests/tool_tip.rs","crates/uno-host-win32/src/host.rs","crates/uno-host-win32/src/key_map.rs","crates/uno-input/src/gesture.rs","crates/uno-input/tests/gesture_recognizer.rs","crates/uno-props/src/inherited_properties.rs","crates/uno-props/src/namescope/mod.rs","crates/uno-props/src/namescope/name_scope_root.rs","crates/uno-props/src/namescope/name_scope_table.rs","crates/uno-props/src/namescope/standard_name_scope_table.rs","crates/uno-props/src/namescope/template_name_scope_table.rs","crates/uno-props/src/property_system.rs","crates/uno-props/src/theming.rs","crates/uno-styling/src/application.rs","crates/uno-styling/src/framework_theming.rs","crates/uno-styling/src/lib.rs","crates/uno-styling/src/theme_resource.rs","crates/uno-styling/tests/theme_resource.rs","crates/uno-theme-fluent/src/lib.rs","crates/uno-theme-fluent/tests/contract/ScrollViewer.json","crates/uno-theme-fluent/tests/control_release.rs","crates/uno-theme-fluent/tests/flyout_mouse.rs","crates/uno-theme-fluent/tests/flyout_pages.rs","crates/uno-theme-fluent/tests/keyboard_accelerator_pages.rs","crates/uno-theme-fluent/tests/navigation_fluent.rs","crates/uno-theme-fluent/tests/popup_theme_pages.rs","crates/uno-theme-fluent/tests/scroll_indicators.rs","crates/uno-theme-fluent/tests/template_contract.rs","crates/uno-theme-fluent/tests/text_input_fluent.rs","crates/uno-theme-fluent/tests/theme_resource_strings.rs","crates/uno-xaml/src/loader.rs","crates/uno-xaml/tests/loader.rs","crates/uno-xaml/tests/loader_events.rs","crates/uno-xaml/tests/resources.rs","crates/uno-xamlc/src/emit/mod.rs","crates/uno-xamlc/src/theme/created.rs","crates/uno-xamlc/tests/created_controls.rs","crates/uno-xamlc/tests/emit_pages.rs","crates/uno-xamlc/tests/events.rs","crates/uno-xamlc/tests/fixtures/events/TypedEvents.xaml","crates/uno-xamlc/tests/fixtures/events/TypedEvents.xaml.rs","crates/uno-xamlc/tests/fixtures/events/mod.rs","crates/uno-xamlc/tests/fixtures/parity/ToolTips.xaml","crates/uno-xamlc/tests/fixtures/xbind/NumberPage.xaml","crates/uno-xamlc/tests/fixtures/xbind/NumberPage.xaml.rs","crates/uno-xamlc/tests/generated/build_modes/mod.rs","crates/uno-xamlc/tests/generated/byuse/mod.rs","crates/uno-xamlc/tests/generated/byuse_combo/mod.rs","crates/uno-xamlc/tests/generated/byuse_keys/mod.rs","crates/uno-xamlc/tests/generated/catalog_regressions/mod.rs","crates/uno-xamlc/tests/generated/events/helpers.rs","crates/uno-xamlc/tests/generated/events/mod.rs","crates/uno-xamlc/tests/generated/events/typed_events.rs","crates/uno-xamlc/tests/generated/events/xamlc-coverage.json","crates/uno-xamlc/tests/generated/markup/mod.rs","crates/uno-xamlc/tests/generated/pages/mod.rs","crates/uno-xamlc/tests/generated/parity/helpers.rs","crates/uno-xamlc/tests/generated/parity/mod.rs","crates/uno-xamlc/tests/generated/parity/theme.rs","crates/uno-xamlc/tests/generated/parity/tool_tips.rs","crates/uno-xamlc/tests/generated/parity/xamlc-coverage.json","crates/uno-xamlc/tests/generated/ported/mod.rs","crates/uno-xamlc/tests/generated/ported_resources/mod.rs","crates/uno-xamlc/tests/generated/templates/mod.rs","crates/uno-xamlc/tests/generated/xbind/helpers.rs","crates/uno-xamlc/tests/generated/xbind/mod.rs","crates/uno-xamlc/tests/generated/xbind/number_page.rs","crates/uno-xamlc/tests/generated/xbind/xamlc-coverage.json","crates/uno-xamlc/tests/generated/xbind_templates/mod.rs","crates/uno-xamlc/tests/parity.rs","crates/uno-xamlc/tests/theme_units.rs","crates/uno-xamlc/tests/xbind.rs","docs/porting/control-module.md","tools/wasm/scenarios/measure.mjs","tracking/deviations/05-03-gesture-recognition-follows-uno.md","tracking/deviations/05-10-gesture-order-adaptations.md","tracking/deviations/07-01-automation-context-requested.md","tracking/deviations/08-02-button-is-enabled-coercion.md","tracking/deviations/08-09-combo-box-deviations.md","tracking/deviations/08-11-menu-flyout.md","tracking/deviations/08-36-theme-walk.md","tracking/deviations/09-26-binding-lost-focus.md","tracking/deviations/11-07-data-context-changed.md","tracking/deviations/11-10-text-composition-events.md","tracking/deviations/11-16-navigation-view-title-bar.md","tracking/deviations/11-17-reopen-limit.md","tracking/deviations/11-18-scroll-indicators.md","tracking/deviations/11-wrap-grid-deferred.md","tracking/events-not-raised.txt","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Button.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ComboBox.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentControl.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.skia.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/Given_ItemsRepeater.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_ThemeResources.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.ContextFlyoutParentChain.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.ContextRequested.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.GamepadContextMenu.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_ContextRequested.Injection.Bubbling.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_ContextRequested.Injection.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_ContextRequested.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/FrameworkElementTests/Given_FindName.cs.json"]
covered_digest: "v4:sha256:40d6f654b546bfe51f7b9c75dbae76f83b050a68193813b3f87b97dd22e3f9c7"
behavior_unverified: 0
overrides_applied: 0
owner_decisions:
  - "2026-12-29, reported by the orchestrator: v1.0 is closed with the five checks under human_verification recorded as not done. They move to v2. They are not passed."
re_verification:
  previous_status: human_needed
  previous_score: 6/6
  previous_revision: 96aaa14d
  reason: "Regression re-check before v1.0 is closed. 41 of the 193 covered source files changed after the last report."
  gaps_closed:
    - "Human item 6, the decision about the overflow menu of CommandBar (Defect 1): fixed by quick task 261227-f73; CTRL-02 is ticked"
    - "Defect 2, the overflow menu of a Top NavigationView on load: fixed by quick task 261227-f74"
    - "Defect 3, color animations of a brush in a visual state: fixed by quick task 261227-f75"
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
    why_human: "The automation peers are tested through the tree, not through a screen reader. It cannot pass before A11Y-03 (v2) is done, because no host has an accessibility bridge yet"
  - test: "Look at the catalog shell in a wide and in a narrow window. The back arrow is above the menu button (wide) or beside it (narrow), and the pane items start 40 px lower than before Phase 11."
    expected: "It looks like a WinUI NavigationView. The arrow and the menu button are not drawn over each other"
    why_human: "Plan 11-16 changed the look of the shell, and no golden shows the shell"
audit_acknowledged:
  milestone: v1.0
  at: 2026-12-29
  status: human_needed
---

# Phase 11: Popup, Event and Lost-Edit Fixes Verification Report

**Phase goal:** The gaps that the milestone audit found between phases are closed, so flyouts, tooltips, context menus, events and edits behave as WinUI does in both the loader and the compiled build.
**Verified:** 2026-12-29T14:17:18Z at `7945ad94`
**Status:** human_needed
**Re-verification:** Yes, a regression re-check after 12 quick tasks

## Result

All six success criteria still hold, and nothing that passed before has broken. **Five checks need a person, and nobody has done them.** The owner decided on 2026-12-29 to close v1.0 with these five recorded as not done and to move them to v2. The orchestrator reported this decision; I found it in neither STATE.md nor ROADMAP.md. It does not make the checks passed, so the status stays `human_needed`.

**One of the five cannot pass today.** Narrator reads an app through UI Automation, and neither host has that bridge. It is requirement A11Y-03, which is planned for v2. Do that work before the check.

The sixth point of the previous report, the decision about CommandBar, is gone: the defect is fixed. The other two defects of that report are fixed too.

## How this was checked

Nothing was built or run for this report. I read the code that changed since `96aaa14d`, the tests that cover it, the logs of the orchestrator's gate, and CI on `7945ad94` (`ci` run 52421487658, all 10 jobs succeeded). The gate ran on `25829921`, which has the same code.

- Full suite: 5,914 passed, 0 failed, 1 ignored (a doc example).
- Compiled theme 496 passed, compiled catalog 110 passed.
- 84 goldens pass. All 65 compiled images match those of the loader, with 0 differing pixels.

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence at `7945ad94` |
|---|-------|--------|------------------------|
| 1 | First and second open agree, target not covered, inside the window at every edge, placed again on a size change | VERIFIED | The placement code changed, see below. `flyout.rs` 75, `flyouts.rs` 42, `flyout_pages.rs` 12, `popup_lifecycle.rs` 13 |
| 2 | Open popups recolour, reopened popups match fresh ones, the target's theme boundary is used, upstream rows ported | VERIFIED | `popup_theme.rs` 17, `popup_theme_pages.rs` 21, `popup_lifecycle.rs` 13, `compiled_popups.rs` 5, `compiled_theme_flip.rs` 2 |
| 3 | Tooltips from loaded XAML, compiled pages, `x:Uid` and C hosts open on hover and focus; NavigationView pane buttons and the AppBarButton accelerator tooltip too | VERIFIED | `tool_tip.rs` 75, `created_controls.rs` 4, `capi.rs` 28, `navigation_tooltips.rs` 11, `navigation_fluent.rs` 94. The accelerator tooltip works only with `KeyboardAcceleratorTextOverride` (deviation 08-13) |
| 4 | ContextRequested from right-click, hold, Shift+F10 and menu key, and it opens the ContextFlyout of any element; TextBox and PasswordBox keep their menus | VERIFIED | The text boxes changed, see below. `context_requested.rs` 42, `context_requested_input.rs` 19, `context_requested_rows.rs` 39, `flyout_mouse.rs` 12, `text_context_menu.rs` 45 |
| 5 | The seven events are raised, and a test lists every unraised model event | VERIFIED | `property_events.rs` 27, `text_events.rs` 27, `combo_box_editable.rs` 64, `events.rs` (compiled) 17, `loader_events.rs` 13, `event_inventory.rs` 5. The list of unraised events is unchanged |
| 6 | NumberBox commits when its page leaves; both presenters have peers | VERIFIED | `lost_edits.rs` 54, `automation_popups.rs` 10, and `a_typed_number_reaches_its_source_when_the_page_leaves` for a compiled page |

**Score:** 6/6 truths verified (0 present, behavior-unverified)

### What changed under criterion 1

261227-vgp changed `perform_placement` in `flyout_base.rs` and the layout of `popup_root` for right-to-left content. These tests cover the criterion and pass:

| Part of the criterion | Test |
|---|---|
| Same position on both opens | `first_open_matches_the_second` |
| Inside the window at every edge and corner | `first_open_at_every_edge_and_corner_stays_inside_the_window`, `placement_flips_to_opposite_side_near_edge`, `presenter_larger_than_root_is_resized_and_clamped_inside` |
| Target not covered | `an_open_flyout_does_not_cover_its_button` |
| Placed again on a size change | `a_size_change_follows_a_target_that_moved_but_keeps_a_point` |

**Known difference:** WinUI swaps the sides of Placement Left and Right at a right-to-left target; the port does not (deviation 261227-vgp). The criterion does not ask for it.

### What was looked at again under criterion 2

`a_reopened_popup_matches_a_fresh_one` compares pixels for every pair of light, dark and high contrast, for Flyout, MenuFlyout, ToolTip and a ContentDialog made in code. `an_open_popup_follows_the_theme` does the same for open ones, and `popups_reopen_and_recolour_like_the_loader` for compiled pages.

The audit has an open warning, N9: elements that are out of the tree during a switch to high contrast keep their old colours. By reading, popups escape it, because a popup without a parent gets a full theme walk when it opens. No test has a checked CheckBox or a disabled Button inside a flyout.

### What changed under criterion 4

261227-vgp removed the text boxes' own handling of a right-click. They now use the same path as every other element. The menu is the same `TextCommandBarFlyout`; it now shows its commands, where it was an empty box before.

I count that as "keep their current menus": it is the same menu, still opened by a right-click, a hold and the keyboard. `right_click_opens_the_menu_of_a_text_control_once`, `a_hold_opens_the_menu_of_a_text_control_once` and `shift_f10_opens_the_menu_of_a_text_control_once` cover it (the menu key is tested on other elements and takes the same path), and `compiled_popups.rs` covers both boxes in the compiled build.

**Known limit:** a plain `CommandBarFlyout` that an app makes opens, but shows none of its commands. It is in `deferred-items.md`. An app that uses one as a ContextFlyout gets an empty menu.

### What changed under criterion 5

261228-g44 added an undo history to the code that takes compositions, and 261228-k81 changed which Ctrl keys a TextBox and the Win32 host take. `text_events.rs` and `event_inventory.rs` pass. No real IME has been used with this code (deviation 11-10, point 8), so check 3 matters more than before.

### The defects of the previous report

| Defect | Now | Evidence |
|---|---|---|
| 1. The overflow menu of a CommandBar is invisible and takes no clicks | Fixed by 261227-f73 | `the_overflow_menu_works_by_mouse_in_both_builds` and the touch version, in `command_bar_overflow.rs` |
| 2. A Top NavigationView does not move items to the overflow menu on load | Fixed by 261227-f74 | `a_narrow_top_navigation_view_has_its_overflow_menu_after_the_load` |
| 3. A color animation of a brush in a visual state has no effect | Fixed by 261227-f75 | `a_state_animates_the_fill_by_a_color_animation` in `brush_animations.rs` |

The four tracker rows that the previous report doubted are now ported.

### What the CI browser job had to show

The previous report left four points to CI. All are met on `7945ad94`: the catalog reports and artifacts pass, `browser_metrics` passes, the live run passes with the unchanged references (the idle Buttons page draws 0 frames, `edit.focus` and `after.focus` pass), and `wasm-measure` passes.

### Required Artifacts and Key Links

`verify.artifacts` and `verify.key-links` pass for all 18 plans.

### Requirements Coverage

| Requirement | Status | Evidence |
|-------------|--------|----------|
| TREE-03, TREE-08, RES-05, CTRL-01, CTRL-04, A11Y-02 | SATISFIED | The tests above. REQUIREMENTS.md marks them Complete |
| CTRL-02 | SATISFIED | The reason not to tick it was Defect 1, which is fixed. REQUIREMENTS.md marks it Complete |

No orphaned requirements.

### Anti-Patterns

No unresolved debt marker in the covered files.

### Open items that no criterion covers

`deferred-items.md` has the full list. The ones closest to this phase:

| Item | Where |
|------|-------|
| ToolTip, CommandBar, NavigationView panes and `Flyout.Opening` can nest without a limit when handlers work against each other | T-11-39 |
| An ItemsRepeater without a template ends the process when a handler sets the first ItemTemplate during a measure pass, by reading only | T-11-40 |
| A plain CommandBarFlyout shows none of its commands | deviation 261227-vgp |
| A VisualState setter with `Target="Box.Padding"` does not resolve in a UserControl that is written inline in a Page | 11-18-SUMMARY |

### Advisory (New Scope, Unevidenced)

None.

## Human Verification Required

Not one of these has been done. The owner moved them to v2 on 2026-12-29, as the orchestrator reported.

1. **Real window.** Open a Flyout and a MenuFlyout twice near a window edge with a real mouse and choose an item. Switch Windows between Light, Dark and a contrast theme with a popup and a tooltip open. Drag the scroll bar of a long page. Expected: same place, inside the window, the item runs, colours follow without a flash, the bar can be used and hides after about 2 s.
2. **Touch screen.** Hold a finger on an element with a ContextFlyout, on a page and in a ScrollViewer. Expected: the menu opens during the hold, stays, and its item can be tapped. Worth doing in a browser too, because no browser test holds a finger.
3. **Japanese IME.** Compose and commit a word, then compose and cancel one. Expected: the first appears once, the second leaves nothing. Phase 10 has the same check open for the browser.
4. **Narrator.** Open a Flyout and a MenuFlyout and move through them. Expected: the flyout, the menu and each item are announced. Needs A11Y-03 first.
5. **Catalog shell.** Look at it in a wide and in a narrow window. Expected: the back arrow is above or beside the menu button, as in WinUI, and nothing overlaps.

## Gaps Summary

No gaps.

## Re-verification history

| Date | Revision | Status | Score | What was open |
|------|----------|--------|-------|---------------|
| 2026-12-27 | 181e11af | gaps_found | 4/6 | Mouse in Fluent flyouts, touch hold pressure, NavigationView back button, one ComboBox row |
| 2026-12-27 | 96aaa14d | human_needed | 6/6 | Four device checks, the look of the shell, the decision about CommandBar |
| 2026-12-29 | 7945ad94 | human_needed | 6/6 | Four device checks and the look of the shell |

---

_Verified: 2026-12-29T14:17:18Z_
_Verifier: Claude (gsd-verifier)_
