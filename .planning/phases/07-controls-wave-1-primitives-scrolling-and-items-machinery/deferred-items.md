# Deferred items (out-of-scope discoveries)

## Pre-existing `port-status --check` violations owned by 07-07

- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemsControl.cs.json`
  rows `Check_Creation_Count_ItemsSource_After_Load` and
  `Check_Creation_Count_ItemsSource_Before_Load` are still `awaiting:07-07`, while
  `07-07-SUMMARY.md` already exists in the phase directory (present at base `5539108`).
  `cargo xtask port-status --check --closed-phase 07-05` therefore exits 1 on those two
  rows even though no row owned by 07-05 fails. Left untouched: not this plan's files.
