kind: behaviour
files: crates/uno-host-win32/src/host.rs, crates/uno-host-winit/src/surfaces.rs
upstream: uno@2644c82a6f src/Uno.UI.Runtime.Win32/Rendering/Win32GraphicsContext.cs:187-190, 228-230; uno@2644c82a6f src/Uno.UI.Runtime.Win32/Rendering/Win32WindowWrapper.RenderThread.cs:60-73
reason: Uno chooses the graphics context once, when the window is made. When `wglMakeCurrent` or `SwapBuffers` fails later, it logs the error and goes on with the same context, and the render loop does the same with an exception. So a context that is lost stays lost and the window stays blank. The port makes the surface again.
evidence: apps/catalog/tests/surface_loss_win32.rs (lost_then_software, lost_then_again, empty_frames, no_picture, nothing_changed); crates/uno-host-win32/src/host.rs (the unit tests next_step_* and retry_delay_*)

What the port does after a fault of the surface:

1. **GL that has presented** is made once more on the same window, with the same pixel format, because a window takes only one in its life.
2. **GL that has not presented**, or a second GL surface that fails before 60 presented frames, gives way to software drawing in the same window. The window does not go back to GL.
3. **Software that fails** is made again after a pause of 16 ms, which doubles up to 1 s; a presented frame ends the pauses. A run with a fixed number of frames ends with the error instead.

A new surface that the app has no new picture for shows the last picture again, with the size that the window has now.

An empty frame takes the same pause in a run that draws continuously. A run with a fixed number of frames ends with an error after 20 empty frames in a row. Uno has no such pause: its render loop waits for the next signal.

Software drawing after a real GL driver on the same window was not proven when this was written: CI and the development machine have OpenGL 1.1 only. The scenarios `driver` and `driver-again` of the window test are the check for a person.
