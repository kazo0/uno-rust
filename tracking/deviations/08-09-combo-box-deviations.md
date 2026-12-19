# 08-09 ComboBox deviations

Plan 08-09 (ComboBox, ComboBoxItem, ComboBoxAutomationPeer) keeps the pinned WinUI/Uno behaviour
with these recorded differences.

## Embedded corpus loader: unknown template elements become placeholders

The Fluent `DefaultComboBoxStyle` template contains `<controls:AnimatedIcon x:Name="DropDownGlyph">`
(static v1 since quick 261219-oaa; its `Source` / animated visuals stay deferred-v2 REND-05).
The merged corpus previously dropped the whole
`Template` setter of any style whose template contained an unknown element, so the real Fluent
ComboBox template could not load. `uno-xaml` (`object_writer.rs`) now, under
`ParseOptions::drop_unresolved_entries`:

- skips unknown-type elements (with their subtree) during template validation;
- builds a placeholder `ContentControl` that keeps the element's `x:Name` during template replay,
  so the template and its visual-state storyboards (which target `DropDownGlyph.Foreground`) still
  resolve;
- skips a `<Setter>` whose `Property` names an unported attached property
  (`primitives:ComboBoxHelper.KeepInteriorCornersSquare`) instead of failing the whole style
  (`Style::apply` returns `SetterWithoutProperty` for a property-less setter).

The parser's unknown-name report is unchanged, so `tracking/xaml-unknowns-baseline.txt` and
`cargo xtask corpus-unknowns --check` are unaffected.

## VisualStateManager: storyboard timelines with unresolved targets are pruned

The ComboBox `Disabled` storyboard targets `HeaderContentPresenter.Foreground`; the Fluent
template declares `HeaderContentPresenter` with `x:DeferLoadStrategy="Lazy"`, so it is an
`ElementStub` with no `Foreground`. `uno-element` (`visual_state_manager.rs`) now removes a
timeline whose `TargetName`/`TargetProperty` does not resolve in the template namescope before
starting the storyboard (WinUI's storyboard ignores such a timeline), recording the same
`StoryboardTargetUnresolved` strict-mode diagnostic. `Storyboard::begin` still returns
`InvalidTarget`/`InvalidProperty` for a direct caller.

## ComboBox template and items panel

- `CarouselPanel` is deferred-v2 and has no vtable; the Fluent `ItemsPanel` setter falls back to
  a `StackPanel` items panel. Items are therefore not virtualised; `MaxDropDownHeight` bounds the
  dropdown height on `PopupBorder`.
- `DropDownGlyph` is a static `AnimatedIcon` showing its `FontIconSource` fallback glyph (its
  `animatedvisuals:` source child is skipped as a deferred-v2 REND-05 unknown); it is listed as a
  contract part in `tests/contract/ComboBox.json`.
- Inline mode (`IsInline`, the `PresenterStates` `InlineNormal`/`InlinePlaceholder` states) is
  not ported: the Fluent template has no inline parts and the control always goes to `Full`.
- Editable mode is implemented against the `EditableText` (`TextBox`) and `DropDownOverlay`
  template parts; `TextBox` is ported by plan 08-04 in parallel, so the editable rows of the
  ported tests are dispositioned `n/a` in this worktree.
- `ComboBox`'s per-control state is kept in a thread-local registry: `ControlData::extra` belongs
  to the `ItemsControl` base.

## Contract state omissions

- `DropDownStates` (`Opened`/`Closed`) animate with `SplitOpenThemeAnimation`/
  `SplitCloseThemeAnimation`, which carry no Storyboard `TargetName`/`TargetProperty` the contract
  suite can snapshot.
- `PointerFocused` is empty; `FocusedDropDown` sets `PopupBorder.Visibility` to `Visible`, the
  template default. All six `EditableModeStates` are omitted: they target the deferred
  `DropDownOverlay` stub or repeat the glyph foreground value (`TextBoxFocused` sets
  `DropDownGlyph.Foreground` to the same Light brush the template already applies now that
  `DropDownGlyph` is a real `AnimatedIcon`).
- `ComboBoxItem` `GameControllerInputMode` sets the same `ContentPresenter.Margin` as
  `TouchInputMode` (`ComboBoxItemThemeGameControllerPadding` is `11,11,11,13`), so it is omitted
  from the contract's state list.
- `ContentControlThemeFontFamily` is not defined in the embedded corpus (`framework_keys`).

## Selector pending-selection fixes (Rule 1)

`selectors/selector.rs` now keeps a pending `SelectedIndex`/`SelectedItem` until the items make it
valid (previously a first items change consumed it), clears the pending selection when the other
is set explicitly, and clears pending state when `SelectedIndex` is explicitly set to `-1`
(`When_Index_Is_Out_Of_Range_And_Later_Becomes_Valid`,
`When_Index_Is_Explicitly_Set_To_Negative_After_Out_Of_Range_Value`,
`When_SelectedItem_Set_Then_SelectedIndex_Then_ItemsSource`).
