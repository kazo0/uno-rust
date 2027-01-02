//! The desktop entry point before a system has its own window host.

use std::num::NonZeroU32;

use glutin::display::DisplayApiPreference;
use glutin::surface::SwapInterval;

use crate::surfaces::{GlChoices, gl_target};
use crate::{DesktopPlatform, GpuSurface, SoftwareSurface};

const GL_CHOICES: GlChoices = GlChoices {
    #[cfg(target_os = "linux")]
    display: |_| DisplayApiPreference::EglThenGlx(Box::new(winit::platform::x11::register_xlib_error_hook)),
    #[cfg(target_os = "macos")]
    display: |_| DisplayApiPreference::Cgl,
    #[cfg(windows)]
    display: |handle| DisplayApiPreference::Wgl(Some(handle)),
    alpha_size: 8,
    swap_interval: SwapInterval::Wait(NonZeroU32::MIN),
};

/// Reject startup before creating a loop. Keep both real surface factories reachable
/// so the Linux size report measures the window code, even with dist LTO.
pub static NO_WINDOW: DesktopPlatform = DesktopPlatform {
    check: || std::hint::black_box(Err("there is no window host for this system yet; use --headless".to_string())),
    gpu: &[GpuSurface { name: "GL", make: |request| gl_target(request, GL_CHOICES) }],
    software_surface: |window| {
        let window = window.ok_or_else(|| "the host has no window".to_string())?;
        SoftwareSurface::new(window.clone())
    },
    ..DesktopPlatform::EMPTY
};

#[cfg(test)]
mod tests {
    use super::NO_WINDOW;
    use crate::{DesktopPlatform, HostConfig, left_over, run, run_application, run_with_input};

    #[test]
    fn no_window_rejects_every_entry_before_starting_the_host() {
        static PLATFORM: DesktopPlatform = DesktopPlatform {
            event_loop: |_| panic!("started a loop"),
            install_services: |_| panic!("installed services"),
            ..NO_WINDOW
        };
        let make = || -> Result<(), String> { panic!("made the app") };
        let frame = |_: &mut (), _| panic!("drew a frame");
        let expected = Err("there is no window host for this system yet; use --headless".to_string());
        assert_eq!(run(&PLATFORM, make, frame, HostConfig::default()), expected);
        assert_eq!(run_with_input(&PLATFORM, make, frame, None, HostConfig::default()), expected);
        assert_eq!(
            run_application(&PLATFORM, || panic!("made the app"), Default::default(), HostConfig::default()),
            expected
        );
        assert!(left_over().is_empty());
    }
}
