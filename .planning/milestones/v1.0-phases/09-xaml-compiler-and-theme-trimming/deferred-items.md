# Phase 09 deferred items

## 09-14 and 09-10 — upstream inventory differences

At `2bcf3bf`, a full capture on disposable copies of 248 inventories preserved all 3,357 existing rows and all upstream metadata. The four ViewManager methods with comments after their test attributes kept their `ported` dispositions. The capture also identified 42 additional methods in 13 inventories, including two annotated ViewportTests methods. None of the new methods were assigned a disposition in this check.

The [capture summary](../../quick/261220-o7r-retain-annotated-upstream-test-methods/261220-o7r-SUMMARY.md) records how to reproduce the comparison on copies. The [method audit](../../quick/261220-ovl-audit-the-42-newly-discovered-upstream-t/261220-ovl-SUMMARY.md) classified all 42 findings.

At `b80fd57e`, 33 rows have been imported across 13 inventories. [261220-p25](../../quick/261220-p25-port-missing-layout-input-and-image-cove/261220-p25-SUMMARY.md) added seven new ports, including the Skia monochrome case. [261220-p59](../../quick/261220-p59-restore-audited-passing-rows-in-upstream/261220-p59-SUMMARY.md) restored 17 passing equivalents and documented the two tests ignored at both pins. [261220-p26](../../quick/261220-p26-port-textblock-mouse-selection-and-conte/261220-p26-SUMMARY.md) added seven mouse and menu ports. [261220-pjf](../../quick/261220-pjf-port-textblock-touch-selection-and-gripp/261220-pjf-SUMMARY.md) added the final seven touch selection ports and recorded the two accepted ProtectedCursor deferrals.

The audit at `9bb8ca1a` matched all 42 additions against the isolated capture. Of those, 38 are ported, two are ignored by both upstream pins and two await v2. All 216 prior dispositions and the metadata in the 13 affected inventories matched `620cfef8`.

## 09-01 — dependency lint failures

`cargo clippy -p uno-xaml -p uno-xamlc --all-targets -- -D warnings` fails on pre-existing `clippy::type_complexity` diagnostics in `crates/uno-styling/src/framework_theming.rs` at lines 490 and 595. The two XAML crates pass with `--no-deps`. The build also reports an unused `pane_title_element` in `crates/uno-element/src/navigation/navigation_view.rs` at line 327. These files were unchanged in 09-01.

## 09-17 — a self-named alias inside a merged or theme dictionary has no value

`<StaticResource x:Key="K" ResourceKey="K"/>` finds the outer `K` when the entry is directly in an element's resources. Inside a merged or theme dictionary, the lookup goes through the parent dictionary, reaches the same entry again and stops at null. The runtime loader and the compiled build behave the same way: `resolve_alias` in `crates/uno-xaml/src/object_writer.rs` and `alias` in `crates/uno-xamlc/src/emit/resources.rs`. Reading the code suggests that an alias in `App.xaml` has the same problem, but this was not run. The compiler links the unit in all of these cases, so a later fix in the runtime needs no compiler change.

## 09-20 — a string resource behind `{ThemeResource}` does not convert

With `<x:String x:Key="PanelWidth">100</x:String>`, `Width="{StaticResource PanelWidth}"` gives 100, but `Width="{ThemeResource PanelWidth}"` leaves `Width` at NaN. The loader and the compiled page do the same, because both use the theme expression in `uno-styling`. What WinUI does here was not checked.

## 09-27 — `ToolTipService.ToolTip` as a property (resolved by 11-03 and 11-08)

Setting the property registers the owner since 11-03, whoever sets it (`crates/uno-xaml/tests/resources.rs`, `crates/uno-capi/tests/capi.rs`). 11-08 added the rows and the `x:Uid` rule to `created.rs` (`crates/uno-xamlc/tests/theme_units.rs`, `parity.rs`). An AppBarButton shows only the text of `KeyboardAcceleratorTextOverride`, because the text of a `KeyboardAccelerator` is not ported. The entry as it was:

Only a call of `tool_tip_service::set_tool_tip` registered an owner. Setting the property did not, in the loader and in the compiled build, so tooltips from XAML, from `x:Uid` and those that an AppBarButton sets on itself never opened. WinUI registers on the property change (`winui@14364e6c src/dxaml/xcp/dxaml/lib/DependencyObject.cpp` 2211-2215, `ToolTipService_Partial.cpp` 1608). Run while 09-27 was planned: `get_actual_tool_tip` returned nothing for `<Button ToolTipService.ToolTip="tip"/>` in a live tree. The `x:Uid` and AppBarButton cases were read and not run. When this is fixed, `crates/uno-xamlc/src/theme/created.rs` needs a row for the two `KeyboardAcceleratorTextOverride` properties and a rule for `x:Uid`, or the tooltip has no style (WR-01 and WR-02 of 09-REVIEW-GAPS.md).

## 09-27 — resource elements that are lost or refused as items

Both builds do the same here. `<ThemeResource ResourceKey="K"/>` among the items of a collection property is accepted and the item is lost; `parity.rs` runs this. A `<StaticResource/>` that names a string cannot be an item of a ComboBox or another ItemCollection, because the string is converted to the type of the property first; only the loader was run. What WinUI does was not checked.

## 09-27 — `NavigationViewItem.MenuItems` is not implemented

WinUI has the property as a collection (`winui@14364e6c src/controls/dev/NavigationView/NavigationView.idl` 355). In the port it has no collection, so the loader refuses children and the compiler stops the build. `parity.rs` runs both. Nested navigation items need the property.

## 09-27 — a failed `<StaticResource/>` item in a template

The loader records errors in a template per member (`apply_members` in `crates/uno-xaml/src/object_writer.rs`), so a `<StaticResource/>` item that fails makes it skip the items after it. The compiled template records the error and adds the others. Both report the failure. This was read in the code and not run in a template; `a_static_resource_item_that_fails_is_recorded` runs a page only.

## 09-28 — a cancelled BeforeTextChanging is an error for the setter

If a `BeforeTextChanging` handler cancels, `TextBox::set_text` and `set_value` on `Text` return an error. So the loader refuses markup such as `<TextBox BeforeTextChanging="H" Text="abc"/>`, and a compiled page records an error and goes on. WinUI keeps the old text and reports success (`src/dxaml/xcp/core/native/text/Controls/TextBox.cpp` 380-401 at winui@14364e6c). The change belongs in `crates/uno-element/src/text_editing/text_box.rs`.

## 09-29 — a loaded page does not find a named resource by its name

A resource with `x:Name` in `Page.Resources` is found by `ElementName` and `find_name` in a compiled page and not in a loaded one (case e of 09-VERIFICATION.md, which ran both). The compiled page is right: WinUI loads named resources early so that `FindName` can find them (`winui@14364e6c src/dxaml/xcp/core/core/elements/Resources.cpp` 1827-1830). The loader builds a resource when it is looked up, as the root of its own name scope, so the name never reaches the page. The fix belongs in `register_name` in `crates/uno-xaml/src/object_writer.rs` (482-500). The compiler needs no change.

## 09-29 — typed text of a NumberBox that leaves the tree (resolved by 11-11)

A NumberBox, and an editable ComboBox, commit their text while they leave the tree (`crates/uno-element/tests/lost_edits.rs`, and `a_typed_number_reaches_its_source_when_the_page_leaves` in `crates/uno-xamlc/tests/xbind.rs` for a compiled page). The entry as it was:

A NumberBox takes over its typed text on LostFocus, and the port drops that event for an element that has left the tree. 09-VERIFICATION.md ran it with `x:Bind`: 7 was written after a focus change, and 0 stayed when the page left. [09-26-binding-lost-focus.md](../../../tracking/deviations/09-26-binding-lost-focus.md) describes it in item (3).

## 09-29 — two extra template parts in a compiled left-pane NavigationView

The items of a left-pane `NavigationView` have the parts `ExpandCollapseChevron` and `InfoBadgePresenter` in the compiled build and not in the loader build (09-VERIFICATION.md). No pixel differs. The compiled build is right: for `x:Load` elements of the theme, `build_stub` in `crates/uno-xaml/src/deferred.rs` refuses a type that is not ported instead of skipping it, and the loader then drops the parts after it. Once `InfoBadge` is ported, loaded pages would not show it on these items. Fixed by quick task 261228-g48.

## 09-29 — a borrow that app code holds makes a generated getter panic

If app code holds `self.code.borrow_mut()` while it raises a change, the generated getter borrows the same cell and panics (T-9-74, low). Avoiding it needs a decision on the generated API.

## 09-23 — left out of the gap closure on purpose

- **IN-02, substring checks in the emitter:** the emitter finds the imports, parameters and helper sections it needs by searching the generated text. 09-REVIEW found only unused imports or parameters as effects, so this is a clean-up and not a fix.
- **IN-03, zero measured data in the whole-theme size report:** 09-19 rejected the proposed check. Ten of the 112 units correctly hold no data, so the check would fail on a correct build.
- **`x:Bind` inside an `x:Load` or `x:DeferLoadStrategy` subtree:** the build fails with a position and this reason. Moving the subtree into a UserControl avoids it. WinUI supports it.
- **`x:DefaultBindMode`:** the build fails with a position. Writing `Mode` on each `x:Bind` gives the same result.
- **Popup rows for DatePicker, TimePicker and CalendarDatePicker in `compiled_popups.rs`:** `uno-element` does not implement these controls yet. `picker_popups_need_rows_once_the_pickers_are_ported` fails as soon as it does.
  status: acknowledged
