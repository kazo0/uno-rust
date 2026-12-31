kind: behaviour
files: crates/uno-host-win32/src/surfaces.rs, crates/uno-host-win32/src/render_thread.rs, crates/uno-host-win32/src/wndproc_hook.rs, crates/uno-host-win32/src/host.rs
upstream: uno@2644c82a6f src/Uno.UI.Runtime.Win32/Rendering/Win32GraphicsContext.cs:131
reason: Uno makes its GL context with `wglCreateContext`, without options. Such a context never tells about a reset of the graphics driver, and Uno does not ask. The port makes a robust context, asks the driver before and after each frame, and treats a reset as a lost surface (D-05).
evidence: apps/catalog/tests/surface_loss_win32.rs (reset_reported); crates/uno-host-win32/tests/render_thread.rs (a_reset_before_the_frame_draws_nothing, a_reset_after_the_frame_is_a_failure); crates/uno-host-win32/src/wndproc_hook.rs (a_display_change_asks_for_one_frame)

What the port does:

1. **The context** is made with "lose the context on a reset" (`WGL_ARB_create_context_robustness`). Where the driver refuses that, the host prints `no robust GL context (...)`, makes the plain context of Uno and asks nothing.
2. **The question** is `glGetGraphicsResetStatus`, or the first of its names with `ARB`, `KHR` and `EXT` that the driver has. 0 is good; every other value is a loss, also one without a name.
3. **After a loss** Skia's context is given up first, then the window goes the way of [12-06-lost-surface.md](12-06-lost-surface.md): a new GL surface, or software. The host does not wait until the driver is ready again, so software for the rest of the run is a possible end.
4. **A page at rest** draws nothing, so nobody asks. `WM_DISPLAYCHANGE` therefore asks for one frame, as in Uno (Win32WindowWrapper.cs:330-335).

What is not known:

- Whether each driver reports a restart. The scenario puts the status in and needs no GPU. The try of the owner with a real restart comes with plan 15-09 (D-08). A robust context without any of the four names is not reported, so silence has two meanings.
- Whether a restart always sends `WM_DISPLAYCHANGE`. Without it a page at rest is asked only with its next frame.
- Whether a robust context, which checks each access to a buffer, changes a pixel or the speed on a real card.
