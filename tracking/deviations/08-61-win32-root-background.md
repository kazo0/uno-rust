kind: behaviour
files: crates/uno-host-win32/src/host.rs, crates/uno-host-win32/src/render_thread.rs, crates/uno-host-win32/src/surfaces.rs
upstream: winui@14364e6c src/dxaml/xcp/components/theming/FrameworkTheming.cpp:306-334
reason: The port has no CRootVisual element. Clearing the Win32 raster and GL surfaces before replay gives the same presented pixels as an opaque root and follows Uno's IXamlRootHost.BackgroundColor.
evidence: uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/CompositionTarget.Rendering.cs:583 and the replay_clears_to_the_job_background and live_win32_dark_selected_navigation_item_is_readable tests.

The UI thread reads the public framework theming queries each frame. High contrast uses
SystemColorWindowColor with an opaque black fallback. Light uses white and Dark uses
black. The render thread receives this color alongside the snapshot.

Headless captures model RenderTargetBitmap. They keep a transparent clear so golden
images retain the element tree's alpha without the window background.
