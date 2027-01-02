kind: behaviour
files: crates/uno-host-win32/src/surfaces.rs
upstream: uno@2644c82a6f src/Uno.UI.Runtime.Win32/Rendering/Win32GraphicsContext.cs:79
reason: Uno gives Skia the functions of the graphics driver as they are. The port puts its own function in the place of `glGetError`: it asks the driver and answers "no error" for `GL_CONTEXT_LOST` (0x0507). Only a robust context, which Uno does not make, can give that answer (15-03-asks-for-a-reset.md). Skia asks until there is no error, so a driver that gives it for good would hang the window (T-15-36).
evidence: crates/uno-host-win32/src/surfaces.rs (a_lost_context_is_no_error_for_skia, skia_asks_for_the_errors_by_one_name)

All other errors and all other functions reach Skia as the driver gives them. The loss is not hidden from the host: it asks `glGetGraphicsResetStatus` before and after each frame.

What is not known: whether a real driver gives this answer for good. The loop in Skia was not run with it.
