//! Windows configuration of the shared desktop loop.

use std::num::NonZeroU32;

use glutin::display::DisplayApiPreference;
use glutin::surface::SwapInterval;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use uno_host_winit::DesktopPlatform;
use windows_sys::Win32::Foundation::POINT;
use winit::dpi::PhysicalPosition;
use winit::window::{Window, WindowAttributes};

use crate::surfaces::GlChoices;

pub(crate) const GL_CHOICES: GlChoices = GlChoices {
    display: |handle| DisplayApiPreference::WglThenEgl(Some(handle)),
    alpha_size: 8,
    swap_interval: SwapInterval::Wait(NonZeroU32::MIN),
};

/// Where the window opens, in pixels. The initial display scale uses the same point.
pub(crate) const POSITION: POINT = POINT { x: 120, y: 120 };

pub static PLATFORM: DesktopPlatform = DesktopPlatform {
    window_attributes,
    window_number,
    vsync,
    ..DesktopPlatform::EMPTY
};

fn vsync() -> bool {
    // SAFETY: DwmFlush takes no arguments and is safe to call from any thread.
    unsafe { windows_sys::Win32::Graphics::Dwm::DwmFlush() >= 0 }
}

fn window_attributes(attributes: WindowAttributes, _: &str) -> WindowAttributes {
    attributes.with_position(PhysicalPosition::new(POSITION.x, POSITION.y))
}

fn window_number(window: &Window) -> u64 {
    if let Ok(handle) = window.window_handle()
        && let RawWindowHandle::Win32(win32) = handle.as_raw()
    {
        return win32.hwnd.get() as usize as u64;
    }
    0
}
