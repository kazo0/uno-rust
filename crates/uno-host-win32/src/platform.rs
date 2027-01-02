//! Windows configuration of the shared desktop loop.

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use uno_host_winit::DesktopPlatform;
use windows_sys::Win32::Foundation::POINT;
use winit::dpi::PhysicalPosition;
use winit::window::{Window, WindowAttributes};

/// Where the window opens, in pixels. The initial display scale uses the same point.
pub(crate) const POSITION: POINT = POINT { x: 120, y: 120 };

pub static PLATFORM: DesktopPlatform = DesktopPlatform {
    window_attributes,
    window_number,
    ..DesktopPlatform::EMPTY
};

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
