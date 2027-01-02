//! Windows configuration of the shared desktop loop.

use std::num::NonZeroU32;

use glutin::display::DisplayApiPreference;
use glutin::surface::SwapInterval;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use uno_host_winit::{Changed, DesktopPlatform, GpuSurface, KeyCodes, SoftwareSurface, SystemSettings};
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VK_TO_VSC, MapVirtualKeyW};
use windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow;
use winit::dpi::PhysicalPosition;
use winit::keyboard::PhysicalKey;
use winit::window::{Window, WindowAttributes};

use crate::surfaces::{GlChoices, gl_target};
use crate::{host_services, ime, key_map, system_settings, wndproc_hook};

const GL_CHOICES: GlChoices = GlChoices {
    display: |handle| DisplayApiPreference::WglThenEgl(Some(handle)),
    alpha_size: 8,
    swap_interval: SwapInterval::Wait(NonZeroU32::MIN),
};

/// Where the window opens, in pixels. The initial display scale uses the same point.
const POSITION: POINT = POINT { x: 120, y: 120 };

pub static PLATFORM: DesktopPlatform = DesktopPlatform {
    window_attributes,
    window_number,
    first_scale: || Some(display_scale_at(POSITION)),
    gpu: &[GpuSurface { name: "GL", make: |request| gl_target(request, GL_CHOICES) }],
    key_codes,
    composing: ime::composition_open,
    install_services: host_services::install,
    uninstall_services: host_services::uninstall,
    opened,
    closed,
    changed: || Changed {
        settings: wndproc_hook::take_settings_changed(),
        display: wndproc_hook::take_display_changed(),
    },
    system_settings: || {
        let (settings, text_percent) = system_settings::read();
        Some(SystemSettings {
            dark: settings.base_theme == uno_props::Theme::Dark,
            high_contrast: settings.high_contrast,
            accent_color: settings.accent_color,
            palette: settings.palette,
            text_percent,
        })
    },
    software_surface: |window| {
        let window = window.ok_or_else(|| "the host has no window".to_string())?;
        SoftwareSurface::new(window.clone())
    },
    arm_wake: crate::modal_timer::arm_timer,
    vsync,
    ..DesktopPlatform::EMPTY
};

fn vsync() -> bool {
    // SAFETY: DwmFlush takes no arguments and is safe to call from any thread.
    unsafe { windows_sys::Win32::Graphics::Dwm::DwmFlush() >= 0 }
}

/// The scale of the display at `point`.
fn display_scale_at(point: POINT) -> f64 {
    let (mut dpi, mut dpi_y) = (0, 0);
    // SAFETY: both pointers are valid for the call; the nearest display always exists, and an error
    // leaves the 0.
    unsafe {
        let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
    }
    if dpi == 0 { 1.0 } else { f64::from(dpi) / 96.0 }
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

fn key_codes(physical: PhysicalKey) -> KeyCodes {
    let PhysicalKey::Code(code) = physical else { return KeyCodes::default() };
    let key = key_map::virtual_key(code);
    // SAFETY: MapVirtualKeyW is a pure translation of a virtual-key code; no pointers.
    let scan_code = if key == 0 { 0 } else { unsafe { MapVirtualKeyW(key, MAPVK_VK_TO_VSC) } };
    KeyCodes { key, scan_code, extended: key_map::extended_key(code) }
}

unsafe fn opened(number: u64, sink: wndproc_hook::PointerSinkFn) -> Result<(), String> {
    open_with(number, |hwnd| {
        // SAFETY: the caller supplies the live window that winit created on this thread.
        unsafe { wndproc_hook::install(hwnd, sink, hwnd) }
    })
}

/// Display queries need the window even when the input hook fails.
pub(crate) fn open_with(number: u64, install: impl FnOnce(HWND) -> Result<(), String>) -> Result<(), String> {
    host_services::set_host_window(number);
    install(number as HWND)
}

unsafe fn closed(number: u64) {
    let hwnd = number as HWND;
    // SAFETY: this thread owns the window and the caller released its last reference.
    // The pending winit message goes with the window, and winit frees its data in WM_NCDESTROY.
    unsafe {
        wndproc_hook::remove(hwnd);
        host_services::release_capture_at_exit();
        DestroyWindow(hwnd);
    }
}
