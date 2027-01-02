# uno-host-winit

Desktop hosts share the winit event loop, clock, window creation and render thread.
A platform crate supplies a `DesktopPlatform` table of functions to configure the
loop and window and to give the core an opaque window number. Each platform
depends on this crate. This crate has no dependency on a platform host.
