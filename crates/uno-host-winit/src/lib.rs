//! The desktop event loop and render thread shared by the platform hosts.

#![cfg(any(windows, target_os = "linux", target_os = "macos"))]

mod event_loop;
pub mod key_map;
mod platform;
mod render_pacer;
pub mod render_thread;
pub mod surfaces;

pub use event_loop::{
    HostEvent, clock_start, control_flow, notify_render, now_ns, on_wake, open_window,
    put_loop_back, since, take_loop,
};
pub use platform::{Changed, DesktopPlatform, GpuConfig, GpuRequest, GpuSurface, KeyCodes, SystemSettings};
pub use render_pacer::{DWM_FLUSH_FAILURE_THRESHOLD, RenderPacer};
pub use surfaces::{GlSurface, RasterTarget, SoftwareSurface};
