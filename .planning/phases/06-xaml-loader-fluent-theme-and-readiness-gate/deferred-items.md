# Phase 06 deferred items

Out-of-scope findings logged during execution. These were not fixed in the plan that found them.

## From 06-04

- `cargo xtask port-status --capture --uno X:/src/uno --winui X:/src/microsoft-ui-xaml` fails before it writes anything.
  - The cause is `crates/uno-binding/src/property_path_listener.rs`, which cites `winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPathListener.cpp`. That path does not exist at the WinUI pin.
  - This was already broken and is unrelated to 06-04. The seven inventories 06-04 edited already existed, and only their `disposition` fields changed.
  - `port-status --check` passes.
- `uno_imaging::ms_appx::percent_decode` refuses a valid `%XX` escape at the very end of a path (`index + 2 >= len` should be `>`). Escapes in the middle of a path are not affected.
