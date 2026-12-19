# Phase 07 deferred items

Out-of-scope findings logged by executors (not fixed by the plan that found them).

## Found during 07-33

- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemsControl.cs.json`:
  `Check_Creation_Count_ItemsSource_After_Load` and `Check_Creation_Count_ItemsSource_Before_Load`
  are `awaiting:07-07`, but `07-07-SUMMARY.md` exists. `cargo xtask port-status --check` reports
  both as violations repo-wide, so `--check --closed-phase <any>` exits 1 until they are ported or
  re-dispositioned. Present at base `5539108`; not touched by 07-33.
