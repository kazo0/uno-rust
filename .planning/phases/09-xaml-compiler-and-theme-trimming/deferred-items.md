# Phase 09 deferred items

## 09-14 and 09-10 — upstream inventory differences

At `2bcf3bf`, a full capture on disposable copies of 248 inventories preserved all 3,357 existing rows and all upstream metadata. The four ViewManager methods with comments after their test attributes kept their `ported` dispositions. The capture also identified 42 additional methods in 13 inventories, including two annotated ViewportTests methods. None of the new methods were assigned a disposition in this check.

The [capture summary](../../quick/261220-o7r-retain-annotated-upstream-test-methods/261220-o7r-SUMMARY.md) records how to reproduce the comparison on copies. The [method audit](../../quick/261220-ovl-audit-the-42-newly-discovered-upstream-t/261220-ovl-SUMMARY.md) classified all 42 findings.

At `b80fd57e`, 33 rows have been imported across 13 inventories. [261220-p25](../../quick/261220-p25-port-missing-layout-input-and-image-cove/261220-p25-SUMMARY.md) added seven new ports, including the Skia monochrome case. [261220-p59](../../quick/261220-p59-restore-audited-passing-rows-in-upstream/261220-p59-SUMMARY.md) restored 17 passing equivalents and documented the two tests ignored at both pins. [261220-p26](../../quick/261220-p26-port-textblock-mouse-selection-and-conte/261220-p26-SUMMARY.md) added seven mouse and menu ports. The remaining nine Given_TextBlock rows cover seven single-finger selection cases and two cases under the accepted ProtectedCursor deferral.

## 09-01 — dependency lint failures

`cargo clippy -p uno-xaml -p uno-xamlc --all-targets -- -D warnings` fails on pre-existing `clippy::type_complexity` diagnostics in `crates/uno-styling/src/framework_theming.rs` at lines 490 and 595. The two XAML crates pass with `--no-deps`. The build also reports an unused `pane_title_element` in `crates/uno-element/src/navigation/navigation_view.rs` at line 327. These files were unchanged in 09-01.
