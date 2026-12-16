//! Live Win32 host on winit 0.30 with softbuffer and glutin surfaces, render thread and frame
//! pacing (APP-03, D-04..D-06).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Rendering/Win32WindowWrapper.RenderThread.cs
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Rendering/Win32RenderPacer.cs

#![cfg(windows)]
