//! Live Win32 host on winit 0.30 with softbuffer and glutin surfaces, render thread and frame
//! pacing (APP-03, D-04..D-06).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Rendering/Win32WindowWrapper.RenderThread.cs
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Rendering/Win32RenderPacer.cs

#![cfg(windows)]

use uno_host_winit::surfaces;

mod element_host;
mod host;
pub mod host_services;
pub mod ime;
mod platform;
pub mod pointer_map;
mod system_settings;
pub mod wndproc_hook;

pub use element_host::{ElementHost, ElementHostOptions};
pub use host::{
    ApplicationHost, FrameCallback, FrameInfo, GlTargetHook, HostConfig, InputCallback, run,
    run_application, run_with_input,
};
#[doc(hidden)]
pub use host::wakes;
pub use uno_host::input_event::InputEvent;
pub use platform::PLATFORM;
pub use uno_host_winit::{DWM_FLUSH_FAILURE_THRESHOLD, RenderPacer, key_map};
pub use uno_host_winit::render_thread::{
    CreateTarget, FramePixels, NotifyFn, RenderEvent, RenderJob, RenderTarget, RenderThread,
    SubmitOutcome,
};
pub use surfaces::{GlSurface, RasterTarget, SoftwareSurface};
