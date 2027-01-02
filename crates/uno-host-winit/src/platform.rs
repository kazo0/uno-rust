//! The part of the desktop host that varies by system.

use winit::event_loop::EventLoopBuilder;
use winit::window::{Window, WindowAttributes};

use crate::HostEvent;

/// A platform supplies the functions it needs and inherits the rest from [`Self::EMPTY`].
#[derive(Clone, Copy)]
pub struct DesktopPlatform {
    /// Configure the event loop before its first run.
    pub event_loop: fn(&mut EventLoopBuilder<HostEvent>),
    /// Apply platform attributes and the application id before creating the window.
    pub window_attributes: fn(WindowAttributes, &str) -> WindowAttributes,
    /// Opaque window token for the core, or zero when unavailable.
    pub window_number: fn(&Window) -> u64,
    /// Wait for the display on the render thread, or return false for timer pacing.
    pub vsync: fn() -> bool,
}

impl DesktopPlatform {
    /// Use winit defaults and expose no native window token.
    pub const EMPTY: Self = Self {
        event_loop: |_| {},
        window_attributes: |attributes, _| attributes,
        window_number: |_| 0,
        vsync: || false,
    };
}
