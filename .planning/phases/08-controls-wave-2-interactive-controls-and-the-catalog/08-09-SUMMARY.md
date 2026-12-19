---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 09
subsystem: uno-element dropdowns
tags: [combobox, comboboxitem, dropdown, popup, light-dismiss, selection, type-ahead, automation-peer, template-contract, upstream-tests, CTRL-02, CTRL-04]
status: complete

requires:
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: 08-07 Selector selection model and SelectorItem base
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: ItemsControl/ItemsPresenter item generation and the automation peer base and pattern providers
  - phase: 05-input-focus-gestures-and-popups
    provides: the in-window Popup layer with light dismiss and focus restore
provides:
  - ComboBox over Selector with an in-window dropdown (placement, width, MaxDropDownHeight, light dismiss, focus)
  - ComboBoxItem with its own visual-state walk (CommonStates/InputModeStates)
  - ComboBoxAutomationPeer (Selection, ExpandCollapse, Value when editable) and ComboBoxItemAutomationPeer (SelectionItem)
  - Fluent template contracts for ComboBox and ComboBoxItem
  - 38 tests in crates/uno-element/tests/dropdowns.rs; Given_ComboBox and Given_AccessibleComboBox inventories; all awaiting:08-09 rows resolved
affects: [08-10, 08-11, 08-21]

actuals:
  tokens: 45241
  tasks: 3
  commits: 3
plan_head_before: 4f5f956218c321ef454fdf6f549a0743fa4605be
plan_head_after: 921b988cda11d590a392616b7f3eebbb1a7cd8c4

tech-stack:
  added: []
  patterns:
    - "ComboBox state lives in a thread-local registry keyed by control identity (ControlData::extra belongs to the ItemsControl base)"
    - "The dropdown is the Fluent template's Popup opened in-window with PlacementTarget/DesiredPlacement (BottomEdgeAlignedLeft, flips above), light dismiss, PopupBorder width = ComboBox width and MaxHeight = MaxDropDownHeight; measuring the popup child on open realises the items before focus moves"
    - "Embedded-corpus loader replaces an unknown template element (controls:AnimatedIcon) with a placeholder ContentControl that keeps its x:Name, so template storyboards still resolve; VSM prunes storyboard timelines whose target does not resolve"
    - "ComboBoxItem reuses SelectorItem's pointer/focus handlers and delegates change_visual_state to its own state walk"

key-files:
  created:
    - crates/uno-element/src/dropdowns/combo_box.rs
    - crates/uno-element/src/dropdowns/combo_box_item.rs
    - crates/uno-element/src/dropdowns/combo_box_automation_peer.rs
    - crates/uno-element/tests/dropdowns.rs
    - crates/uno-theme-fluent/tests/contract/ComboBox.json
    - crates/uno-theme-fluent/tests/contract/ComboBoxItem.json
    - tracking/deviations/08-09-combo-box-deviations.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ComboBox.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleComboBox.cs.json
  modified:
    - crates/uno-element/src/dropdowns/mod.rs
    - crates/uno-element/src/selectors/selector.rs
    - crates/uno-element/src/selectors/selector_item.rs
    - crates/uno-element/src/selectors/selector_automation_peer.rs
    - crates/uno-element/src/visual_state_manager.rs
    - crates/uno-element/src/framework_template.rs
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-xaml/src/deferred.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Popup_LightDismiss_UITest.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_ThemeResources.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Core/Given_InputManager.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentControl.cs.json

key-decisions:
  - "ComboBox keeps its state in a thread-local registry because ControlData::extra holds the ItemsControl base's state"
  - "Unknown elements in embedded-corpus templates become named placeholder ContentControls under drop_unresolved_entries, and the VSM prunes storyboards whose targets do not resolve, so the real Fluent ComboBox template loads without controls:AnimatedIcon (deferred-v2 REND-05)"
  - "The Fluent template's CarouselPanel ItemsPanel is deferred-v2 and falls back to a StackPanel; MaxDropDownHeight bounds PopupBorder"
  - "Selector pending index/item now survives until items make it valid and is cancelled by an explicit -1 or by setting the other selection property"
  - "Given_ComboBox editable-mode rows are dispositioned n/a: EditableText is a TextBox, ported by 08-04 in parallel (no TextBox in this worktree)"

requirements-completed: [CTRL-02, CTRL-04]

coverage:
  - id: D1
    description: "ComboBox extends Selector with IsDropDownOpen, PlaceholderText, MaxDropDownHeight, IsEditable, IsTextSearchEnabled, SelectionChangedTrigger and the read-only SelectionBoxItem/Text/TemplateSettings"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#combo_box_opens_and_closes_its_in_window_dropdown_and_raises_events"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#combo_box_selection_updates_content_presenter_and_text"
        status: pass
    human_judgment: false
  - id: D2
    description: "In-window dropdown placement (below, flipping above), width matching the ComboBox, MaxDropDownHeight bound, focus into the dropdown and return on close, light dismiss without click-through"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#combo_box_placement_below_above_width_and_max_height"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#combo_box_dropdown_flips_above_when_space_is_insufficient"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#when_combo_box_outside_tap_closes_dropdown_without_click_through"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#when_combo_box_popup_dismissed"
        status: pass
    human_judgment: false
  - id: D3
    description: "Keyboard (Alt+Down/Space/Enter/F4 open, Up/Down/Home/End navigate, Enter/Space commit, Escape restores, Tab closes) and type-ahead selection with the 1 s timeout"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#combo_box_keyboard_opens_navigates_commits_and_escapes"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#when_combo_box_is_text_search_enabled_drop_down_closed"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#when_combo_box_is_text_search_enabled_drop_down_opened"
        status: pass
    human_judgment: false
  - id: D4
    description: "ComboBoxItem visual states (CommonStates, InputModeStates) and the ComboBox/ComboBoxItem automation peers (Selection, ExpandCollapse, Value, SelectionItem)"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#combo_box_automation_peer_reports_selection_and_expand_collapse"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#when_item_selected_through_peer_then_combo_box_collapses"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#when_re_opened_remains_selected_visual_state"
        status: pass
    human_judgment: false
  - id: D5
    description: "Fluent template contracts for ComboBox and ComboBoxItem hold against the embedded corpus"
    requirement: CTRL-04
    verification:
      - kind: other
        ref: "cargo test -p uno-theme-fluent --test template_contract && cargo xtask template-contract --check"
        status: pass
    human_judgment: false
  - id: D6
    description: "Ported Given_ComboBox, Given_AccessibleComboBox, Given_Popup_LightDismiss_UITest, Given_ElementTheme, Given_FrameworkElement_ThemeResources and Given_InputManager rows; all awaiting:08-09 rows resolved; inventories captured"
    requirement: CTRL-04
    verification:
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 08-09 --test-log test.log"
        status: pass
    human_judgment: false
---

# Phase 8 Plan 09: ComboBox and ComboBoxItem Summary

**ComboBox over 08-07's Selector with an in-window Popup dropdown (placement, width, MaxDropDownHeight, light dismiss, focus), keyboard and type-ahead selection, ComboBoxItem states, Selection/ExpandCollapse/SelectionItem automation peers, two Fluent template contracts and 38 tests with the ported Uno ComboBox rows.**

## Performance

- **Duration:** ~1h 30m
- **Completed:** 2026-12-19
- **Tasks:** 3
- **Files modified:** 20 (13 source/contract/tracker, 7 new)

## Accomplishments

- **ComboBox (Task 1).** `dropdowns/combo_box.rs` ports `ComboBox` on `Selector`: `IsDropDownOpen`, `PlaceholderText`, `MaxDropDownHeight`, `IsEditable`, `IsTextSearchEnabled` (default true), `SelectionChangedTrigger`, `Header`/`HeaderTemplate`/`Description`, `SelectionBoxItem`/`Text`/`TemplateSettings` (`ComboBoxTemplateSettings`), the `ContentPresenter`/`PlaceholderTextBlock` faceplate, deferred `EditableText`/`DropDownOverlay`/`HeaderContentPresenter` parts, the `ChangeVisualState` walk (CommonStates, FocusStates, EditableModeStates, PresenterStates `Full`, DropDownStates) and the dropdown over the template `Popup` with light dismiss and popup-close sync (`When_ComboBox_Popup_Dismissed`). `dropdowns/combo_box_item.rs` gives `ComboBoxItem` its own state walk (`CommonStates`, `InputModeStates`) over `SelectorItem`'s pointer/focus handlers and the `m_appearSelected` override.
- **Placement, focus, keyboard and type-ahead (Task 2).** Opening sets `PlacementTarget`, `DesiredPlacement` (bottom, edge-aligned left; flips above when it does not fit), `PopupBorder` width = ComboBox width (content width `TemplateSettings.DropDownContentMinWidth`), `MaxHeight` = `MaxDropDownHeight`, opens the popup in-window, measures the popup child to realise the items and focuses the selected or first item; closing restores the cancelled index and raises `DropDownClosed`. Keyboard: Alt+Down/Up, F4, Space/Enter open; Up/Down/Home/End/PageUp/PageDown move focus in the open dropdown; Enter/Space commit; Escape restores; Tab closes and lets focus leave; pointer wheel changes the selection when closed; losing focus closes the dropdown. Type-ahead searches items on `CharacterReceived` with a 1 s timeout on the dispatcher clock (D-18) and the `IsTextSearchEnabled` toggle.
- **Peers and contracts (Task 1/3).** `ComboBoxAutomationPeer` reports Selection (via `SelectorAutomationPeer`), ExpandCollapse (`Expand`/`Collapse`/`ExpandCollapseState`, raising the `ExpandCollapseState` property change), Value when editable, class name `"ComboBox"`, control type ComboBox, Header name and PlaceholderText help text; `ComboBoxItemAutomationPeer` reports SelectionItem (its `Select` selects and collapses). `tests/contract/ComboBox.json` and `ComboBoxItem.json` hold against the embedded Fluent corpus (the corpus loader now loads the real ComboBox template; see deviations).
- **Ported tests and tracker (Tasks 1-3).** `tests/dropdowns.rs` has 38 tests, including 19 ported `Given_ComboBox` rows, 1 `Given_Popup_LightDismiss_UITest`, 1 `Given_ElementTheme`, 1 `Given_InputManager` and 6 `Given_AccessibleComboBox` peer rows. Captured the `Given_ComboBox` (42 rows: 19 ported, 23 n/a) and `Given_AccessibleComboBox` (18 rows: 6 ported, 12 n/a) inventories and flipped every `awaiting:08-09` row in the popup, element-theme, theme-resource, input-manager and content-control files.

## Verification

| Gate | Result |
|------|--------|
| `cargo test -p uno-element --test dropdowns` | 38 passed |
| `cargo test -p uno-theme-fluent --test template_contract` | 9 passed |
| `cargo xtask template-contract --check` | contracts valid |
| `cargo clippy -p uno-element -p uno-xaml -p uno-theme-fluent --all-targets -- -D warnings` | clean |
| `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask corpus-unknowns --check` | pass |
| `cargo xtask port-status --check --closed-phase 08-09 --test-log test.log` | pass |
| `cargo test --workspace --no-fail-fast` (UNO_SKIA_LIB set) | 227 suites pass |

## Task Commits

1. Task 1: `c5e82eb` feat(dropdowns): ComboBox and ComboBoxItem (CTRL-02)
2. Task 2: `3d80247` feat(dropdowns): ComboBox placement, focus and light dismiss (CTRL-02)
3. Task 3: `921b988` test(dropdowns): ComboBox peers and ported rows (CTRL-04)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The embedded corpus dropped the Fluent ComboBox template**
- **Found during:** Task 1
- **Issue:** `DefaultComboBoxStyle`'s `Template` setter contained `<controls:AnimatedIcon x:Name="DropDownGlyph">` (deferred-v2 REND-05, not in the API model); `uno-xaml`'s `drop_unresolved_entries` dropped the whole Template setter, and `DefaultComboBoxStyle` failed to apply (`SetterWithoutProperty` for `primitives:ComboBoxHelper.KeepInteriorCornersSquare`).
- **Fix:** Under `drop_unresolved_entries`, unknown template elements validate as skipped and replay as a placeholder `ContentControl` keeping their `x:Name`; a `<Setter>` with no resolvable Property/Target is skipped instead of failing the style. `tracking/xaml-unknowns-baseline.txt` and `corpus-unknowns --check` are unchanged.
- **Files modified:** `crates/uno-xaml/src/object_writer.rs`, `crates/uno-xaml/src/deferred.rs`
- **Committed in:** `c5e82eb`

**2. [Rule 3 - Blocking] ComboBox visual-state storyboards failed on unresolved targets**
- **Found during:** Task 1
- **Issue:** The `Disabled` storyboard targets `HeaderContentPresenter.Foreground` (a deferred `ElementStub` with no `Foreground`), which made `Storyboard::begin` fail the whole storyboard, so the ComboBox had no disabled visuals; `FocusStates` targeted `DropDownGlyph` (missing).
- **Fix:** `start_storyboard` prunes timelines whose `TargetName`/`TargetProperty` does not resolve in the template namescope and records the same `StoryboardTargetUnresolved` strict-mode diagnostic; `Storyboard::begin` keeps its `InvalidTarget`/`InvalidProperty` contract.
- **Files modified:** `crates/uno-element/src/visual_state_manager.rs`
- **Committed in:** `c5e82eb`

**3. [Rule 1 - Bug] Selector pending selection was lost on the first items change**
- **Found during:** Task 2 (`When_Index_Is_Out_Of_Range_And_Later_Becomes_Valid`, `When_SelectedItem_Set_Then_SelectedIndex_Then_ItemsSource`, `When_Index_Is_Explicitly_Set_To_Negative_After_Out_Of_Range_Value`)
- **Issue:** `revalidate` consumed the pending index/item even when it was not yet valid; setting the other selection property or an explicit `-1` did not clear the pending state.
- **Fix:** Pending index/item stays until items make it valid; setting `SelectedIndex` clears the pending item (and vice versa); an explicit `SelectedIndex = -1` cancels pending state.
- **Files modified:** `crates/uno-element/src/selectors/selector.rs`
- **Committed in:** `c5e82eb`

**4. [Rule 1 - Bug] ItemsPresenter inside the closed template Popup had no templated parent**
- **Found during:** Task 1
- **Issue:** `mark_template_members` walked only live children; a closed `Popup`'s child is not live, so the ComboBox's `ItemsPresenter` never attached to the ItemsControl and no containers were generated on open.
- **Fix:** `mark_template_members` also walks a `Popup`'s child while the popup is closed.
- **Files modified:** `crates/uno-element/src/framework_template.rs`
- **Committed in:** `c5e82eb`

**5. [Rule 2 - Missing critical functionality] Fluent contract states that cannot be distinguished**
- **Found during:** Task 1
- **Issue:** The contract suite requires every listed state to change a value: `DropDownStates` uses SplitOpen/CloseThemeAnimation (no snapshotable target), `PointerFocused` is empty, `FocusedDropDown` sets `PopupBorder.Visibility` to its default, the other `EditableModeStates` target the deferred `DropDownOverlay` stub or repeat the glyph foreground, and `ComboBoxItem` `GameControllerInputMode` sets the same Margin as `TouchInputMode`.
- **Fix:** Omitted those states from the contract state lists and recorded the reasons in each contract's `notes` (and the deviation doc); `ContentControlThemeFontFamily` is listed in `framework_keys` (not in the corpus).
- **Files modified:** `crates/uno-theme-fluent/tests/contract/ComboBox.json`, `ComboBoxItem.json`
- **Committed in:** `c5e82eb`

### Scope notes

- **CarouselPanel:** the Fluent `ItemsPanel` is `<CarouselPanel>` (deferred-v2, no vtable), so the dropdown items panel falls back to a `StackPanel`; `MaxDropDownHeight` bounds `PopupBorder`. Recorded in `tracking/deviations/08-09-combo-box-deviations.md`.
- **Editable mode:** implemented against the `EditableText` (`TextBox`) and `DropDownOverlay` parts; `TextBox` is ported by plan 08-04 in parallel, so the `Given_ComboBox` editable rows (`When_IsEditable_*`) and the editable theme rows are dispositioned `n/a` with that reason.
- **Tracker files beyond the plan's list:** `Given_ContentControl.cs.json` had two `awaiting:08-09` rows (required by `port-status --closed-phase 08-09`); both dispositioned `n/a`.
- **Commit grouping:** the shared loader/VSM/selector fixes, the single `tests/dropdowns.rs` and the contracts serve all three tasks; the three commits are split by artifact (source+contracts+deviations+Given_ComboBox inventory; tests+placement/theme/input tracker flips; Given_AccessibleComboBox inventory+content-control rows).

---
**Total deviations:** 5 auto-fixed (2 blocking, 2 bug, 1 missing critical) + scope notes
**Impact on plan:** All fixes were necessary for the real Fluent ComboBox template, its visual states and the Selector selection model; no scope creep. The deviation record is `tracking/deviations/08-09-combo-box-deviations.md`.

## Known Stubs

None. Editable mode is wired against the template's `TextBox` part and activates when plan 08-04 lands `TextBox`; the dropdown falls back to a `StackPanel` panel because `CarouselPanel` is deferred-v2 (recorded deviation, not a stub).

## Notes for downstream plans

- `dropdowns::vtables()` registers ComboBox (236), ComboBoxItem (237) and ComboBoxTemplateSettings (363); `dropdowns/mod.rs` is the place for AutoSuggestBox (08-10).
- `ComboBoxItem::change_visual_state` is dispatched from `selector_item::change_visual_state`; `selector_item::set_appear_selected` is the ComboBox forced-selected visual hook.
- The corpus loader's placeholder for unknown template elements and the VSM timeline pruning apply to every Fluent template with `controls:AnimatedIcon`; re-check the template contracts when REND-05 ports `AnimatedIcon`.

## Self-Check: PASSED
