# Deferred items (out of scope for 05-03)

## `cargo xtask port-status --capture` fails on pre-existing files

- `crates/uno-binding/src/property_path_listener.rs` cites `winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPathListener.cpp`, which does not exist at that commit in `X:/src/microsoft-ui-xaml`; `--capture` validates every cited path first and exits 3, so it cannot run repo-wide.
- `tools/xtask/src/port_status.rs::extract_csharp_tests` stops at the first non-`[`/`//` line after `[TestMethod]`, so a `#if RUNTIME_NATIVE_AOT` guard before the method signature hides the test (16 of 71 rows in `Given_GestureRecognizer.cs` were missed when replaying the parser).
- 05-03 generated `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Input/Given_GestureRecognizer.cs.json` with the capture schema and all 71 rows (30 `ported`, 41 `awaiting:05-05:manipulation`); `port-status --check` passes against it. Fixing the parser and the stale citation belongs to a tracker-hygiene task.
