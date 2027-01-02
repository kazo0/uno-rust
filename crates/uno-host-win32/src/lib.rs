//! Live Win32 host on winit 0.30 with softbuffer and glutin surfaces, render thread and frame
//! pacing (APP-03, D-04..D-06).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Rendering/Win32WindowWrapper.RenderThread.cs
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Rendering/Win32RenderPacer.cs

#![cfg(windows)]

use uno_base::Strong;
use uno_host_winit as host;
use uno_host_winit::surfaces;
use uno_props::DependencyObject;

#[cfg(test)]
mod live_tests;
pub mod host_services;
pub mod ime;
mod modal_timer;
mod platform;
pub mod pointer_map;
mod system_settings;
pub mod wndproc_hook;

pub use host::{
    ApplicationHost, ElementHost, ElementHostOptions, FrameCallback, FrameInfo, GlTargetHook,
    HostConfig, InputCallback, RunReport, last_run,
};
#[doc(hidden)]
pub use host::{left_over, run_window};
pub use uno_host::input_event::InputEvent;
pub use platform::PLATFORM;
pub use uno_host_winit::{DWM_FLUSH_FAILURE_THRESHOLD, RenderPacer, key_map};
pub use uno_host_winit::render_thread::{
    CreateTarget, FramePixels, NotifyFn, RenderEvent, RenderJob, RenderTarget, RenderThread,
    SubmitOutcome,
};
pub use surfaces::{GlSurface, RasterTarget, SoftwareSurface};

/// Runs an `Application` subclass in the Win32 host (APP-01, D-05/D-06): see
/// [`ApplicationHost::launch`]. Returns when the window closes.
pub fn run_application(
    create: fn() -> Strong<DependencyObject>,
    options: ElementHostOptions,
    config: HostConfig,
) -> Result<(), String> {
    host::run_application(&PLATFORM, create, options, config)
}

/// Runs the Win32 host until the window closes or `config.max_frames` presented frames arrive.
/// `make_app` runs on the UI thread once the thread's `DispatcherQueue` exists, so the app may
/// build an element tree (which needs the queue) before the event loop starts.
///
/// When it returns, the app has heard `Window.Closed` and `Unloaded`, and its window is gone. Then it can
/// be called again, on the same thread; on another one, or from inside a run, it gives an error.
pub fn run<A: 'static>(
    make_app: impl FnOnce() -> Result<A, String>,
    frame: FrameCallback<A>,
    config: HostConfig,
) -> Result<(), String> {
    host::run(&PLATFORM, make_app, frame, config)
}

/// Like [`run`], with an input callback that receives every pointer event from the `WM_POINTER`
/// hook (D-01).
///
/// The host draws when its `HostDriver` says so, and the driver knows the changes of an
/// [`ElementHost`]. An app that makes its snapshot without one asks for each frame with
/// `HostServices::request_frame`, or runs with [`HostConfig::continuous`]: its input alone draws nothing.
pub fn run_with_input<A: 'static>(
    make_app: impl FnOnce() -> Result<A, String>,
    frame: FrameCallback<A>,
    input: Option<InputCallback<A>>,
    config: HostConfig,
) -> Result<(), String> {
    host::run_with_input(&PLATFORM, make_app, frame, input, config)
}

/// Number of wakes initiated by the host.
#[doc(hidden)]
pub fn wakes() -> u64 {
    host::wakes()
}
