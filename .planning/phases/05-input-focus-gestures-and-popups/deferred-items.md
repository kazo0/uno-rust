# Phase 5 deferred items (out-of-scope discoveries)

## 05-01 — hit testing

- `cargo xtask port-status --capture` fails on pre-existing bad upstream citations in unrelated files (`crates/uno-binding/src/property_path_listener.rs`, `crates/uno-binding/tests/property_path.rs`, `crates/uno-element/src/state_trigger.rs`, `crates/uno-element/src/viewbox.rs`, `crates/uno-props/src/expression.rs`, `crates/uno-element/src/control.rs`, plus header paths with trailing prose). Fix those headers, then re-run capture to refresh the existing inventories.
- Composition sync (`crates/uno-element/src/composition_target.rs` `reconcile_children`) inserts visuals in collection order and does not sort by `Canvas.ZIndex`, while the hit-test walk does (WinUI `GetChildrenInRenderOrder`). Recorded in `tracking/deviations/05-01-z-index-hit-test-vs-composition.md`; composition ordering is a pre-existing Phase 3 gap.
- `FindElementsInHostCoordinates` rect overload approximates WinUI's polygon intersection by sampling (`tracking/deviations/05-01-hit-test-rect-sampling.md`); make exact if a later plan or test needs polygon precision.
  status: acknowledged

## 05-03 — gesture recogniser

- `crates/uno-binding/src/property_path_listener.rs` cites `winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPathListener.cpp`, which does not exist at that commit in `X:/src/microsoft-ui-xaml`; `--capture` validates every cited path first and exits 3, so it cannot run repo-wide.
- `tools/xtask/src/port_status.rs::extract_csharp_tests` stops at the first non-`[`/`//` line after `[TestMethod]`, so a `#if RUNTIME_NATIVE_AOT` guard before the method signature hides the test (16 of 71 rows in `Given_GestureRecognizer.cs` were missed when replaying the parser).
- 05-03 generated `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Input/Given_GestureRecognizer.cs.json` with the capture schema and all 71 rows (30 `ported`, 41 `awaiting:05-05:manipulation`); `port-status --check` passes against it. Fixing the parser and the stale citation belongs to a tracker-hygiene task.
  status: acknowledged
