kind: behaviour
files: crates/uno-host-wasm/src/input.rs
upstream: uno@2644c82a6f src/Uno.WinRT/Graphics/Display/DisplayInformation.wasm.cs:90-116
reason: Uno reads `window.screen` for `ScreenWidthInRawPixels`, `ScreenHeightInRawPixels` and the orientation. The browser host of the port does not ask the page for its screen yet. It answers with the canvas in device pixels, and the orientation follows from the two sides. Scale and DPI are those of Uno (`devicePixelRatio`, and 96 times it). The size of the real screen comes with phase 24 (APP-13).
evidence: crates/uno-host-wasm/tests/driver.rs (the_display_service_has_the_new_scale, a_refused_size_changes_nothing)
