//! The desktop event loop and render thread shared by the platform hosts.

#![cfg(any(windows, target_os = "linux", target_os = "macos"))]

// Compile both surface backends on every desktop before the surfaces move here (16-03).
use glutin as _;
use raw_window_handle as _;
use softbuffer as _;

mod event_loop;
mod platform;
pub mod render_thread;

pub use event_loop::{
    HostEvent, clock_start, control_flow, notify_render, now_ns, on_wake, open_window,
    put_loop_back, since, take_loop,
};
pub use platform::DesktopPlatform;
