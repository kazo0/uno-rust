# 08-09 ComboBox deviations

Plan 08-09 (ComboBox, ComboBoxItem, ComboBoxAutomationPeer) keeps the pinned WinUI/Uno behaviour
with these recorded differences.

## Embedded corpus loader: unknown template elements become placeholders

A theme style whose template contains an element of a type the port does not have must still load.
`uno-xaml` (`object_writer.rs`) does this under `ParseOptions::drop_unresolved_entries`:

- it skips unknown-type elements (with their subtree) during template validation;
- it builds a placeholder `ContentControl` that keeps the element's `x:Name` during template
  replay, so the names that visual states target still resolve;
- it skips a `<Setter>` whose `Property` names an unported attached property
  (`primitives:ComboBoxHelper.KeepInteriorCornersSquare`) instead of failing the whole style
  (`Style::apply` returns `SetterWithoutProperty` for a property-less setter).

`DropDownGlyph` was the reason for the placeholder. It is a real `AnimatedIcon` now. The parser's
unknown-name report is unchanged, so `tracking/xaml-unknowns-baseline.txt` and
`cargo xtask corpus-unknowns --check` are unaffected.

## VisualStateManager: storyboard timelines with unresolved targets are pruned

A state's storyboard may target a deferred part, as `Disabled` does with
`HeaderContentPresenter.Foreground`. `visual_state_manager.rs` realizes the part when the
storyboard starts, as WinUI does on a name lookup. It removes a timeline whose
`TargetName`/`TargetProperty` still does not resolve (WinUI's storyboard ignores such a timeline)
and records the `StoryboardTargetUnresolved` strict-mode diagnostic. `Storyboard::begin` still
returns `InvalidTarget`/`InvalidProperty` for a direct caller.

## ComboBox template and items panel

- `CarouselPanel` is deferred-v2 and has no vtable; the Fluent `ItemsPanel` setter falls back to
  a `StackPanel` items panel. Items are therefore not virtualised; `MaxDropDownHeight` bounds the
  dropdown height on `PopupBorder`.
- `DropDownGlyph` is a static `AnimatedIcon` showing its `FontIconSource` fallback glyph (its
  `animatedvisuals:` source child is skipped as a deferred-v2 REND-05 unknown); it is listed as a
  contract part in `crates/uno-theme-fluent/tests/contract/ComboBox.json`.
- Inline mode (`IsInline`, the `PresenterStates` `InlineNormal`/`InlinePlaceholder` states) is
  not ported: the Fluent template has no inline parts and the control always goes to `Full`.
- `ComboBox`'s per-control state is kept in a thread-local registry: `ControlData::extra` belongs
  to the `ItemsControl` base.

## Editable mode

Plan 11-05 ported the commit of the typed text: `CommitRevertEditableSearch`, custom values and
`TextSubmitted`. Line numbers are those of WinUI's `ComboBox_Partial.cpp`. What still differs:

**The typed text**

- A second commit of the unchanged text of the selected item raises nothing. WinUI has reset its
  search result by then (`ProcessSearch`, :2473, :3985) and raises `TextSubmitted` for it.
- An edit without a character event (Delete, Cut, Paste, IME) is searched at the commit, for an
  exact match. WinUI commits the result of the last search, which may be another item.
- A press in the text box while the list is open closes the list and keeps the typed text. WinUI
  leaves the list open. The port's popup is light dismiss, and that press dismisses it.
- A click on the item that is selected already replaces the typed text with that item's text and
  raises nothing. WinUI's selection does not change then, so closing the list commits the typed
  text.
- After a commit, the text box and `Text` take the item's letter case ("tWO" becomes "Two").
  WinUI leaves a text that differs only in case (`UpdateEditableTextBox`, :1522).
- The selection of a ComboBox that is not editable also sets `Text`. WinUI does not. Setting
  `Text` there selects nothing, as in WinUI.
- A custom value is shown as plain text in the closed box.

**The mouse, touch and gamepad**

- With the list open, the press on the arrow (`DropDownOverlay`) closes it and commits the typed
  text, and the release does nothing more. WinUI does both at the release (:3524-3555), so a press
  that leaves the arrow before the release closes nothing there. The reason is again the light
  dismiss. Opening is at the release, as in WinUI.
- Any mouse button outside the open list dismisses it, and one on the arrow closes it. In WinUI
  only the left one does.
- A touch that focuses the text box does not open the list (`m_openPopupOnTouch`), and the next
  touch does not select the whole text (`m_selectAllOnTouch`).
- The gamepad does not treat a list that opened upwards differently (`m_openedUp`).

**Focus and templates**

- Shift+Tab from the text box stops once on the ComboBox itself before it leaves. WinUI skips
  that stop (`ProcessTabStopOverride`, :2255-2300).
- `IsDropDownOpen` stays true when a new template is applied to an open ComboBox. WinUI sets it to
  false.

These look like bugs but are WinUI's behaviour, so the port keeps them:

- A press outside the open list and a loss of focus with the list open revert the typed text
  (:3738-3742, :2192-2196). A list that the app or a window resize closes commits it (:3748-3764).
- The context menu of the text box takes the focus, so the typed text is committed when the menu
  opens (:2203, :2393-2396).
- A commit that leaves the text as it was does not select it (:1522).
- `SelectedItem = null` leaves the text in the box.
- Escape after a selection from code goes back to the index before it (:1474-1483).

## Upstream tests without an inventory

Uno's `src/Uno.UI.RuntimeTests/IntegrationTests/dxaml/controls/combobox/ComboBoxIntegrationTests.cs`
has no inventory in `tracking/upstream-tests`, so `cargo xtask port-status` does not count its
methods. `crates/uno-element/tests/combo_box_editable.rs` therefore has no `//! Tests:` line. It
has a test of the same name, in snake case, for these methods:

- `CanRaiseTextSubmittedEventComboBoxClosed`
- `CanRaiseTextSubmittedEventComboBoxOpened`
- `CanSetComboBoxTextOnNonEditableMode`
- `ValidateEditableModeGamePadInteraction`
- `ValidateEditableModeSearchAndSelectionComboBoxClosed`
- `ValidateEditableModeSearchAndSelectionComboBoxOpened`
- `ValidateEditableModeSelectedItemAndValueAreSetToNull`
- `ValidateItemAutoMatchOnTextSubmitted`
- `ValidateRestoreOnCancelIndexResetOnClose`
- `ValidateSelectionTriggerAlwaysCanSetCustomValueAgain`
- `ValidateSettingSelectedIndexUpdatesTextBoxText`
- `ValidateTextSubmittedHandledProperty`

`CanSetEditableMode` has none: it only reads back `IsEditable`. The editable tests that Uno itself
ignores have none either: `ValidateDropDownArrowClosesPopupOnEditableComboBox`,
`ValidateEditableModeComboBoxCanScrollToNewItems` and `ValidateEditableModePopupOpensUp`.

## Contract state omissions

- `DropDownStates` (`Opened`/`Closed`) animate with `SplitOpenThemeAnimation`/
  `SplitCloseThemeAnimation`, which play nothing while `OpenedLength` is 0.
  `TemplateSettings.DropDownOpenedHeight` is 0 until the list has been open, and the contract suite
  does not open it. `crates/uno-theme-fluent/tests/popup_theme_pages.rs`
  (`the_text_of_a_combo_box_is_at_half_while_its_list_is_open`) does.
- `PointerFocused` is empty; `FocusedDropDown` sets `PopupBorder.Visibility` to `Visible`, the
  template default. All six `EditableModeStates` are omitted: they target the deferred
  `DropDownOverlay` stub or repeat the glyph foreground value (`TextBoxFocused` sets
  `DropDownGlyph.Foreground` to the same Light brush the template already applies now that
  `DropDownGlyph` is a real `AnimatedIcon`).
- `ComboBoxItem` `GameControllerInputMode` sets the same `ContentPresenter.Margin` as
  `TouchInputMode` (`ComboBoxItemThemeGameControllerPadding` is `11,11,11,13`), so it is omitted
  from the contract's state list.
- `ContentControlThemeFontFamily` is not defined in the embedded corpus.

## Selector pending-selection fixes (Rule 1)

`selectors/selector.rs` now keeps a pending `SelectedIndex`/`SelectedItem` until the items make it
valid (previously a first items change consumed it), clears the pending selection when the other
is set explicitly, and clears pending state when `SelectedIndex` is explicitly set to `-1`
(`When_Index_Is_Out_Of_Range_And_Later_Becomes_Valid`,
`When_Index_Is_Explicitly_Set_To_Negative_After_Out_Of_Range_Value`,
`When_SelectedItem_Set_Then_SelectedIndex_Then_ItemsSource`).
