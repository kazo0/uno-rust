# Deferred items (phase 03)

Out-of-scope discoveries logged during plan execution; not fixed by the plan that found them.

## Found during 03-13

- **Pre-existing `port-status --check` violation from completed plan 03-11** (present in the
  wave-5 base `a6c8f8c`): `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_Compositor.cs.json`
  still marks `When_Skia_Backend_Then_IsSoftwareRenderer_Populated` as `awaiting:03-11:render-backend`
  after `03-11-SUMMARY.md` exists. Re-disposition it (port or `n/a`) in the plan that owns the
  Compositor tests. 03-13 does not touch that file and its own verification list does not run
  `port-status --check`.

## Found during 03-17

- **Pre-existing `port-status --check` violations from completed plan 03-16** (present in the
  wave-7 base `39c780d`): `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Grid.cs.json`
  still marks `When_Child_Added_Measure_And_Visible_Arrange` and
  `When_Definitions_Cleared_And_Empty` as `awaiting:03-16:text-measure` after `03-16-SUMMARY.md`
  exists. Both tests need TextBlock measure (now ported by 03-16) and belong to the Grid suite in
  `panels_grid.rs`; 03-17 does not touch that file. `port-status --check --test-log` otherwise
  reports zero violations for the 03-17 files.
