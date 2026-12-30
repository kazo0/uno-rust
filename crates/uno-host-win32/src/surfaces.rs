//! Window surfaces for the Win32 host: softbuffer software presentation on the UI thread and
//! the Skia raster target the render thread replays into (APP-03, D-05).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Rendering/Win32GraphicsContext.cs

use std::ffi::{CStr, c_char, c_void};
use std::num::NonZeroU32;
use std::rc::Rc;

use glutin::config::{Config, ConfigTemplateBuilder, GlConfig as _};
use glutin::context::{
    ContextAttributesBuilder, NotCurrentContext, NotCurrentGlContext as _,
    PossiblyCurrentContext, PossiblyCurrentGlContext as _,
};
use glutin::display::{Display, DisplayApiPreference, GetGlDisplay as _, GlDisplay as _};
use glutin::surface::{
    GlSurface as _, Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface,
};
use raw_window_handle::{HasDisplayHandle as _, HasWindowHandle as _};
use uno_composition::FrameSnapshot;
use uno_composition::frame_snapshot::replay as replay_snapshot;
use uno_gfx::{DrawingFactory, GlRenderTarget, SoftwareRenderTarget};
use uno_gfx_skia::{SkiaDrawingFactory, SkiaGlTarget};
use winit::window::Window;

use crate::render_pacer::RenderPacer;
use crate::render_thread::{FramePixels, RenderTarget};

/// softbuffer surface used on the UI thread. softbuffer's `Surface` and `Buffer` are `!Send`,
/// so the render thread produces pixels and the UI thread copies them into the window buffer
/// (RESEARCH assumption A4, recorded in the README).
pub struct SoftwareSurface {
    _context: softbuffer::Context<Rc<Window>>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    size: (u32, u32),
}

impl SoftwareSurface {
    pub fn new(window: Rc<Window>) -> Result<Self, String> {
        let context = softbuffer::Context::new(window.clone())
            .map_err(|e| format!("softbuffer context: {e}"))?;
        let surface = softbuffer::Surface::new(&context, window)
            .map_err(|e| format!("softbuffer surface: {e}"))?;
        Ok(Self {
            _context: context,
            surface,
            size: (0, 0),
        })
    }

    /// Resizes the softbuffer surface; zero dimensions (minimized) are remembered but not applied.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
        if self.size == (width, height) {
            return Ok(());
        }
        let (Some(width_nz), Some(height_nz)) = (NonZeroU32::new(width), NonZeroU32::new(height))
        else {
            self.size = (0, 0);
            return Ok(());
        };
        self.surface
            .resize(width_nz, height_nz)
            .map_err(|e| format!("softbuffer resize: {e}"))?;
        self.size = (width, height);
        Ok(())
    }

    /// Copies RGBA8 pixels into the softbuffer window buffer as 0RGB `u32` and presents them.
    pub fn present_rgba(&mut self, pixels: &FramePixels) -> Result<(), String> {
        if self.size != (pixels.width, pixels.height) {
            self.resize(pixels.width, pixels.height)?;
        }
        let mut buffer = self
            .surface
            .buffer_mut()
            .map_err(|e| format!("softbuffer buffer: {e}"))?;
        let count = buffer
            .len()
            .min(pixels.width as usize * pixels.height as usize);
        for (dst, src) in buffer
            .iter_mut()
            .take(count)
            .zip(pixels.rgba.as_chunks::<4>().0)
        {
            *dst = ((src[0] as u32) << 16) | ((src[1] as u32) << 8) | (src[2] as u32);
        }
        buffer.present().map_err(|e| format!("softbuffer present: {e}"))?;
        Ok(())
    }
}

/// Skia raster target owned by the render thread for the software context. Paced by `DwmFlush`
/// after each presented frame, degrading to a timer on failure (`Win32RenderPacer`).
pub struct RasterTarget {
    factory: SkiaDrawingFactory,
    target: Option<Box<dyn SoftwareRenderTarget>>,
    pacer: RenderPacer,
    width: u32,
    height: u32,
}

impl RasterTarget {
    pub fn new() -> Result<Self, String> {
        let factory = SkiaDrawingFactory::load_default().map_err(|e| e.to_string())?;
        Ok(Self {
            factory,
            target: None,
            pacer: RenderPacer::new(true),
            width: 0,
            height: 0,
        })
    }
}

impl RenderTarget for RasterTarget {
    fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
        if self.target.is_some() && (self.width, self.height) == (width, height) {
            return Ok(());
        }
        let target = self
            .factory
            .create_software_target(width, height)
            .map_err(|e| e.to_string())?;
        self.target = Some(target);
        self.width = width;
        self.height = height;
        Ok(())
    }

    fn replay(&mut self, snapshot: &FrameSnapshot, background: u32) -> Result<(), String> {
        let target = self.target.as_mut().ok_or("raster target not resized")?;
        target.session().clear(background);
        replay_snapshot(snapshot, target.session());
        Ok(())
    }

    fn present(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn after_present(&mut self) {
        self.pacer.wait_for_next_frame();
    }

    fn encode_png(&self) -> Result<Vec<u8>, String> {
        let target = self.target.as_ref().ok_or("raster target not resized")?;
        target.encode_png().map_err(|e| e.to_string())
    }

    fn take_pixels(&mut self) -> Option<FramePixels> {
        let target = self.target.as_ref()?;
        Some(FramePixels {
            width: self.width,
            height: self.height,
            rgba: target.read_pixels(),
        })
    }
}

/// The glutin pieces created on the UI thread and moved to the render thread. RESEARCH A4: the
/// WGL context is created on the UI thread (where the window lives) and made current on the
/// render thread; glutin's WGL context and window surface are `Send`, so only they move.
pub struct GlWindowParts {
    display: Display,
    context: NotCurrentContext,
    surface: Surface<WindowSurface>,
}

/// Makes the GL parts for a window that exists already, on the UI thread; for the start and for
/// the second attempt. A window takes one pixel format in its life, so the second attempt passes
/// the configuration of the first one as `known`.
pub fn create_gl_parts(
    window: &Window,
    known: Option<&Config>,
) -> Result<(GlWindowParts, Config), String> {
    let raw_window_handle = window
        .window_handle()
        .map_err(|e| format!("window handle: {e}"))?
        .as_raw();
    let config = match known {
        Some(config) => config.clone(),
        None => {
            let display_handle = window
                .display_handle()
                .map_err(|e| format!("display handle: {e}"))?
                .as_raw();
            let preference = DisplayApiPreference::WglThenEgl(Some(raw_window_handle));
            // SAFETY: both handles are those of the live window.
            let display = unsafe { Display::new(display_handle, preference) }
                .map_err(|e| format!("GL display: {e}"))?;
            let template = ConfigTemplateBuilder::new()
                .with_alpha_size(8)
                .compatible_with_native_window(raw_window_handle)
                .build();
            // SAFETY: the template names the live window.
            let configs = unsafe { display.find_configs(template) }
                .map_err(|e| format!("GL configurations: {e}"))?;
            pick_config(configs, |config| config.num_samples())
                .ok_or("no GL configuration fits")?
        }
    };
    let display = config.display();
    let context_attrs = ContextAttributesBuilder::new().build(Some(raw_window_handle));
    // SAFETY: the raw handle is the live window the display was created for.
    let context = unsafe { display.create_context(&config, &context_attrs) }
        .map_err(|e| format!("GL context: {e}"))?;
    let size = window.inner_size();
    let surface_attrs = SurfaceAttributesBuilder::<WindowSurface>::new().build(
        raw_window_handle,
        NonZeroU32::new(size.width).unwrap_or(NonZeroU32::MIN),
        NonZeroU32::new(size.height).unwrap_or(NonZeroU32::MIN),
    );
    // SAFETY: same live window handle; the surface stays tied to the window's lifetime.
    let surface = unsafe { display.create_window_surface(&config, &surface_attrs) }
        .map_err(|e| format!("GL window surface: {e}"))?;
    // Briefly make the context current to check the GL version, then detach it so the render
    // thread can make it current (Uno declines OpenGL < 2.0, e.g. the Microsoft GDI Generic
    // 1.1 software fallback, and lets negotiation fall through to the software context).
    let current = context
        .make_current(&surface)
        .map_err(|e| format!("make GL context current: {e}"))?;
    let version = gl_version_string(&display);
    let major = version.as_deref().and_then(parse_major).unwrap_or(0);
    if major < 2 {
        let _ = current.make_not_current();
        return Err(format!(
            "OpenGL version '{}' is below the 2.0 the renderer requires",
            version.as_deref().unwrap_or("(unknown)")
        ));
    }
    let context = current
        .make_not_current()
        .map_err(|e| format!("detach GL context: {e}"))?;
    let parts = GlWindowParts {
        display,
        context,
        surface,
    };
    Ok((parts, config))
}

/// The configuration with the fewest samples, the first of equals. Uno's legacy ChoosePixelFormat
/// never returns a multisample format (Win32GraphicsContext.cs:91-131); Skia rejects a GL_SAMPLES
/// above its RGBA8 max (G-03-1).
fn pick_config<C>(configs: impl Iterator<Item = C>, samples: impl Fn(&C) -> u8) -> Option<C> {
    configs.min_by_key(samples)
}

/// Reads `GL_VERSION` from the current GL context.
fn gl_version_string(display: &Display) -> Option<String> {
    let pointer = display.get_proc_address(c"glGetString");
    if pointer.is_null() {
        return None;
    }
    // SAFETY: glGetString has the GL signature (GLenum) -> const GLubyte*; the pointer comes
    // from the current GL context's proc loader.
    let get_string: unsafe extern "system" fn(u32) -> *const c_char =
        unsafe { std::mem::transmute(pointer) };
    // SAFETY: GL_VERSION is 0x1F02; the returned string is owned by GL and NUL-terminated.
    let value = unsafe { get_string(0x1F02) };
    if value.is_null() {
        return None;
    }
    // SAFETY: value is a NUL-terminated string valid while the context is current.
    Some(unsafe { CStr::from_ptr(value) }.to_string_lossy().into_owned())
}

/// Parses the major version from a GL_VERSION string like `"4.6.0 NVIDIA ..."`.
fn parse_major(version: &str) -> Option<i32> {
    version.split('.').next()?.trim().parse().ok()
}

extern "C" fn gl_proc(name: *const c_char, ctx: *mut c_void) -> *const c_void {
    if name.is_null() || ctx.is_null() {
        return std::ptr::null();
    }
    // SAFETY: ctx is the Display pointer kept alive by `GlSurface::_display`.
    let display = unsafe { &*(ctx as *const Display) };
    // SAFETY: name is a NUL-terminated C string supplied by Skia.
    let name = unsafe { CStr::from_ptr(name) };
    display.get_proc_address(name)
}

/// GL target owned by the render thread for the lifetime of the window: the current WGL
/// context, the window surface and the Ganesh direct context (PITFALLS 11: all GPU state lives
/// on the render thread). Swap interval 1 paces present at the display refresh.
pub struct GlSurface {
    // Field order matters for drop: the Ganesh context is released while the GL context is
    // still current, before the display, surface and context drop.
    gl: SkiaGlTarget,
    _display: Box<Display>,
    surface: Surface<WindowSurface>,
    context: PossiblyCurrentContext,
    width: u32,
    height: u32,
    framebuffer: u32,
    samples: i32,
    stencil_bits: i32,
    pacer: Option<RenderPacer>,
}

impl GlSurface {
    pub fn new(parts: GlWindowParts) -> Result<Self, String> {
        let GlWindowParts {
            display,
            context,
            surface,
        } = parts;
        let context = context
            .make_current(&surface)
            .map_err(|e| format!("make GL context current: {e}"))?;
        // Swap interval 1 blocks SwapBuffers at the display refresh. Drivers without
        // WGL_EXT_swap_control (e.g. the Microsoft software rasterizer) cannot set it; fall back
        // to DwmFlush pacing instead of failing the context (Uno logs a warning and continues).
        let pacer = match surface.set_swap_interval(
            &context,
            SwapInterval::Wait(NonZeroU32::MIN),
        ) {
            Ok(()) => None,
            Err(error) => {
                eprintln!("set swap interval failed ({error}); pacing with DwmFlush");
                Some(RenderPacer::new(true))
            }
        };
        let display = Box::new(display);
        let (framebuffer, samples, stencil_bits) = query_gl_state(&display);
        let factory = SkiaDrawingFactory::load_default().map_err(|e| e.to_string())?;
        let gl = factory
            .create_gl_target(gl_proc, display.as_ref() as *const Display as *mut c_void)
            .map_err(|e| e.to_string())?;
        Ok(Self {
            gl,
            _display: display,
            surface,
            context,
            width: 0,
            height: 0,
            framebuffer,
            samples,
            stencil_bits,
            pacer,
        })
    }
}

impl RenderTarget for GlSurface {
    fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
        self.width = width;
        self.height = height;
        Ok(())
    }

    fn replay(&mut self, snapshot: &FrameSnapshot, background: u32) -> Result<(), String> {
        let session = match self.gl.begin(
            self.width,
            self.height,
            self.framebuffer,
            self.samples,
            self.stencil_bits,
        ) {
            Ok(session) => session,
            Err(error) => {
                self.gl.abandon();
                return Err(error.to_string());
            }
        };
        session.clear(background);
        replay_snapshot(snapshot, session);
        self.gl.flush();
        Ok(())
    }

    fn present(&mut self) -> Result<(), String> {
        self.surface.swap_buffers(&self.context).map_err(|e| {
            // The context may be lost: Skia must not call into it when the target is dropped.
            self.gl.abandon();
            format!("swap buffers: {e}")
        })
    }

    fn after_present(&mut self) {
        if let Some(pacer) = &mut self.pacer {
            pacer.wait_for_next_frame();
        }
    }

    fn encode_png(&self) -> Result<Vec<u8>, String> {
        self.gl.encode_png().map_err(|e| e.to_string())
    }
}

/// Queries the bound framebuffer, sample and stencil counts of the current GL context.
fn query_gl_state(display: &Display) -> (u32, i32, i32) {
    let pointer = display.get_proc_address(c"glGetIntegerv");
    if pointer.is_null() {
        return (0, 0, 0);
    }
    // SAFETY: glGetIntegerv has the GL signature (GLenum, GLint*); the pointer comes from the
    // current GL context's proc loader.
    let get_integerv: unsafe extern "system" fn(u32, *mut i32) =
        unsafe { std::mem::transmute(pointer) };
    let (mut framebuffer, mut stencil_bits, mut samples) = (0i32, 0i32, 0i32);
    // SAFETY: the pointers are valid for the call and the current GL context is live.
    unsafe {
        get_integerv(0x8CA6, &mut framebuffer); // GL_FRAMEBUFFER_BINDING
        get_integerv(0x0D57, &mut stencil_bits); // GL_STENCIL_BITS
        get_integerv(0x80A9, &mut samples); // GL_SAMPLES
    }
    (
        framebuffer.max(0) as u32,
        samples.max(0),
        stencil_bits.max(0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pick_config_of_nothing_is_none() {
        assert_eq!(pick_config(std::iter::empty::<u8>(), |samples| *samples), None);
    }

    #[test]
    fn pick_config_takes_the_fewest_samples() {
        assert_eq!(pick_config([8, 0, 4].into_iter(), |samples| *samples), Some(0));
    }

    #[test]
    fn pick_config_takes_the_first_of_equals() {
        let configs = [("a", 4), ("b", 2), ("c", 2)];
        assert_eq!(pick_config(configs.into_iter(), |config| config.1), Some(("b", 2)));
    }
}
