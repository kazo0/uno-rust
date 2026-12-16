# Deferred items (phase 03)

Out-of-scope discoveries logged during plan execution; not fixed by the plan that found them.

## Found during 03-13

- **Pre-existing `port-status --check` violation from completed plan 03-11** (present in the
  wave-5 base `a6c8f8c`): `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_Compositor.cs.json`
  still marks `When_Skia_Backend_Then_IsSoftwareRenderer_Populated` as `awaiting:03-11:render-backend`
  after `03-11-SUMMARY.md` exists. Re-disposition it (port or `n/a`) in the plan that owns the
  Compositor tests. 03-13 does not touch that file and its own verification list does not run
  `port-status --check`.
