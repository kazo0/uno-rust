//! The desktop event loop and render thread shared by the platform hosts.

#![cfg(any(windows, target_os = "linux", target_os = "macos"))]

mod element_host;
mod event_loop;
mod host;
mod no_window;
pub mod key_map;
mod platform;
mod render_pacer;
pub mod render_thread;
pub mod surfaces;

pub use element_host::{ElementHost, ElementHostOptions};
pub use event_loop::{
    HostEvent, clock_start, control_flow, notify_render, now_ns, on_wake, open_window,
    put_loop_back, since, take_loop,
};
pub use host::{
    ApplicationHost, FrameCallback, FrameInfo, GlTargetHook, HostConfig, InputCallback, RunReport, last_run, run,
    run_application, run_with_input, wake_from_system,
};
#[doc(hidden)]
pub use host::{left_over, run_window, wakes};
pub use no_window::NO_WINDOW;
pub use uno_host::input_event::InputEvent;
pub use platform::{Changed, DesktopPlatform, GpuConfig, GpuRequest, GpuSurface, KeyCodes, SystemSettings};
pub use render_pacer::{DWM_FLUSH_FAILURE_THRESHOLD, RenderPacer};
pub use surfaces::{GlSurface, RasterTarget, SoftwareSurface};
