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

## 09-21 — a `<StaticResource/>` element in a collection member replaces the collection

The compiler treats `<StaticResource ResourceKey="K"/>` among the items of a collection property as a value for the property itself (`emit/object.rs`, the `TYPE_STATICRESOURCE` branch of the member loop). The loader adds the resource to the collection. Reading the code suggests that compiled pages did this before 09-21. No checked-in page uses the form, and it was not run. Since 09-21 the refused assignment is reported with its position instead of a panic.
