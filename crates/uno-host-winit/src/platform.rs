//! The part of the desktop host that varies by system.

use std::any::Any;
use std::ffi::c_void;
use std::sync::Arc;

use uno_host::input_event::InputEvent;
use uno_host::services::ServicesError;
use uno_types::Color;
use winit::event_loop::{ActiveEventLoop, EventLoopBuilder};
use winit::keyboard::PhysicalKey;
use winit::window::{Window, WindowAttributes};

use crate::render_thread::CreateTarget;
use crate::{HostEvent, SoftwareSurface};

/// Native codes for a physical key. An unknown key has all fields zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyCodes {
    pub key: u32,
    pub scan_code: u32,
    pub extended: bool,
}

/// Pending notifications consumed together on the UI thread.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changed {
    pub settings: bool,
    pub display: bool,
}

/// Values supplied by the system before the host applies its text size limits.
pub struct SystemSettings {
    pub dark: bool,
    pub high_contrast: bool,
    pub accent_color: Color,
    pub palette: Vec<(&'static str, Color)>,
    pub text_percent: Option<u32>,
}

/// Window-local state for GPU creation. Only the maker knows the pixel format type.
#[derive(Default)]
pub struct GpuConfig {
    pub format: Option<Box<dyn Any>>,
    /// Report the reset function on the first attempt when logging presents.
    pub log_reset: bool,
}

/// Borrowed on the UI thread. The factory returned by the maker owns its render state.
pub struct GpuRequest<'a> {
    pub window: Option<&'a Arc<Window>>,
    pub config: &'a mut GpuConfig,
}

/// Try these in order until the UI thread can prepare a target for the render thread.
pub struct GpuSurface {
    pub name: &'static str,
    pub make: fn(GpuRequest<'_>) -> Result<CreateTarget, String>,
}

type WindowMetrics = ((u32, u32), f64);
type RequestFrame = extern "C" fn(*mut c_void, u64);
type InputSink = extern "C" fn(*mut c_void, &InputEvent<'_>);

/// A platform supplies the functions it needs and inherits the rest from [`Self::EMPTY`].
#[derive(Clone, Copy)]
pub struct DesktopPlatform {
    /// Reject an unsupported run before taking the event loop or installing services.
    pub check: fn() -> Result<(), String>,
    /// Configure the event loop before its first run.
    pub event_loop: fn(&mut EventLoopBuilder<HostEvent>),
    /// Called once on first resume with the application name, before creating the window.
    pub started: fn(&ActiveEventLoop, &str),
    /// Apply platform attributes and the application id before creating the window.
    pub window_attributes: fn(WindowAttributes, &str) -> WindowAttributes,
    /// Opaque window token for the core, or zero when unavailable.
    pub window_number: fn(&Window) -> u64,
    /// Expected scale at the initial position, if known before window creation.
    pub first_scale: fn() -> Option<f64>,
    /// Current client size in pixels and scale, including a zero size when minimised.
    pub window_metrics: fn(Option<&Window>) -> Option<WindowMetrics>,
    pub ask_redraw: fn(Option<&Window>),
    pub key_codes: fn(PhysicalKey) -> KeyCodes,
    pub composing: fn() -> bool,
    pub install_services: fn(RequestFrame) -> Result<(), ServicesError>,
    pub uninstall_services: fn(),
    /// Called after the first surface is attached. The number must identify
    /// a live window of this UI thread.
    pub opened: unsafe fn(u64, InputSink) -> Result<(), String>,
    /// Called on the same thread after releasing all references to the
    /// window, even when surface creation or hook installation failed.
    pub closed: unsafe fn(u64),
    pub changed: fn() -> Changed,
    pub system_settings: fn() -> Option<SystemSettings>,
    pub gpu: &'static [GpuSurface],
    pub software_surface: fn(Option<&Arc<Window>>) -> Result<SoftwareSurface, String>,
    /// Mirror the driver deadline in a system modal loop. None cancels the wake.
    pub arm_wake: fn(u64, Option<u64>),
    /// Wait for the display on the render thread, or return false for timer pacing.
    pub vsync: fn() -> bool,
}

impl DesktopPlatform {
    /// Use winit defaults and expose no native window token.
    pub const EMPTY: Self = Self {
        check: || Ok(()),
        event_loop: |_| {},
        started: |_, _| {},
        window_attributes: |attributes, _| attributes,
        window_number: |_| 0,
        first_scale: || None,
        window_metrics: |window| window.map(|w| (w.inner_size().into(), w.scale_factor())),
        ask_redraw: |window| {
            if let Some(window) = window {
                window.request_redraw();
            }
        },
        key_codes: |_| KeyCodes::default(),
        composing: || false,
        install_services: |_| Ok(()),
        uninstall_services: || {},
        opened: |_, _| Ok(()),
        closed: |_| {},
        changed: Changed::default,
        system_settings: || None,
        gpu: &[],
        software_surface: |_| Err("the host has no window".to_string()),
        arm_wake: |_, _| {},
        vsync: || false,
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::keyboard::KeyCode;

    #[test]
    fn an_empty_platform_has_no_native_services_or_surface() {
        extern "C" fn unused(_: *mut c_void, _: u64) {}
        let table = DesktopPlatform::EMPTY;
        assert_eq!((table.check)(), Ok(()));
        assert_eq!((table.key_codes)(PhysicalKey::Code(KeyCode::KeyA)), KeyCodes::default());
        assert!(!(table.composing)());
        assert_eq!((table.changed)(), Changed::default());
        assert!((table.system_settings)().is_none());
        assert_eq!((table.first_scale)(), None);
        assert!(table.gpu.is_empty());
        assert_eq!((table.window_metrics)(None), None);
        (table.ask_redraw)(None);
        assert!((table.software_surface)(None).is_err());
        assert_eq!((table.install_services)(unused), Ok(()));
        assert!(uno_host::services::display_information(0).is_none());
        (table.uninstall_services)();
    }
}
