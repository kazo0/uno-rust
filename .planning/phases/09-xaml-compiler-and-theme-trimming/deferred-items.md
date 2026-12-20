# Phase 09 deferred items

## 09-14 and 09-10 — upstream inventory differences

At `2bcf3bf`, a full capture on disposable copies of 248 inventories preserved all 3,357 existing rows and all upstream metadata. The four ViewManager methods with comments after their test attributes kept their `ported` dispositions. The capture also identified 42 additional methods in 13 inventories, including two annotated ViewportTests methods. None of the new methods were assigned a disposition in this check.

The checked-in tracker passes with the workspace and focused test logs. A wholesale refresh would add 42 `undecided` rows and fail the tracker gate. Review the fresh rows against the pinned tests and actual Rust coverage before importing them. The [capture summary](../../quick/261220-o7r-retain-annotated-upstream-test-methods/261220-o7r-SUMMARY.md) records how to reproduce the comparison on copies.

## 09-01 — dependency lint failures

`cargo clippy -p uno-xaml -p uno-xamlc --all-targets -- -D warnings` fails on pre-existing `clippy::type_complexity` diagnostics in `crates/uno-styling/src/framework_theming.rs` at lines 490 and 595. The two XAML crates pass with `--no-deps`. The build also reports an unused `pane_title_element` in `crates/uno-element/src/navigation/navigation_view.rs` at line 327. These files were unchanged in 09-01.
