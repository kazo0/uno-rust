//! The desktop event loop and render thread shared by the platform hosts.

#![cfg(any(windows, target_os = "linux", target_os = "macos"))]

// Compile both surface backends on every desktop before the surfaces move here (16-03).
use glutin as _;
use raw_window_handle as _;
use softbuffer as _;

pub mod render_thread;
