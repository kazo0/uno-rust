//! Window surfaces for desktop hosts: softbuffer software presentation on the UI thread and
//! the Skia raster target the render thread replays into (APP-03, D-05).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Rendering/Win32GraphicsContext.cs

use std::cell::Cell;
use std::ffi::{CStr, c_char, c_void};
use std::num::NonZeroU32;
use std::sync::Arc;

use glutin::config::{Config, ConfigTemplateBuilder, GlConfig as _};
use glutin::context::{
    ContextAttributesBuilder, NotCurrentContext, NotCurrentGlContext as _,
    PossiblyCurrentContext, PossiblyCurrentGlContext as _, Robustness,
};
use glutin::display::{Display, DisplayApiPreference, DisplayFeatures, GetGlDisplay as _, GlDisplay as _};
use glutin::surface::{
    GlSurface as _, Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface,
};
use raw_window_handle::{HasDisplayHandle as _, HasWindowHandle as _, RawWindowHandle};
use uno_composition::FrameSnapshot;
use uno_composition::frame_snapshot::replay as replay_snapshot;
use uno_gfx::{DrawingFactory, GlRenderTarget, SoftwareRenderTarget};
use uno_gfx_skia::{SkiaDrawingFactory, SkiaGlTarget};
use winit::window::Window;

use crate::GpuRequest;
use crate::render_pacer::RenderPacer;
use crate::render_thread::{CreateTarget, FramePixels, RenderTarget};

/// softbuffer surface used on the UI thread. softbuffer's `Surface` and `Buffer` are `!Send`,
/// so the render thread produces pixels and the UI thread copies them into the window buffer
/// (RESEARCH assumption A4, recorded in the README).
pub struct SoftwareSurface {
    _context: softbuffer::Context<Arc<Window>>,
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    size: (u32, u32),
}

impl SoftwareSurface {
    pub fn new(window: Arc<Window>) -> Result<Self, String> {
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

/// The render thread's Skia raster target, paced by the display with a timer fallback.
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

/// Platform choices for creating the GL display and pacing its window surface.
#[derive(Clone, Copy)]
pub struct GlChoices {
    pub display: fn(RawWindowHandle) -> DisplayApiPreference,
    pub alpha_size: u8,
    pub swap_interval: SwapInterval,
}

/// Prepare the window and detached context here. Only the render thread starts Skia.
pub fn gl_target(request: GpuRequest<'_>, choices: GlChoices) -> Result<CreateTarget, String> {
    let window = request.window.ok_or("the host has no window")?;
    let format = &mut request.config.format;
    let known = match format.as_ref() {
        Some(value) => Some(value.downcast_ref::<Config>().ok_or("incompatible GL configuration")?),
        None => None,
    };
    let (parts, config) = create_gl_parts(window, known, choices)?;
    format.get_or_insert_with(|| Box::new(config));
    let log = request.config.log_reset;
    Ok(Box::new(move || {
        let target = GlSurface::new(parts)?;
        if log {
            println!("reset of the graphics driver: {}", target.reset_function());
        }
        Ok(Box::new(target))
    }))
}

/// The UI thread creates the window surface and detached context. The render thread
/// makes the context current and owns it for the rest of its lifetime.
pub struct GlWindowParts {
    display: Display,
    context: NotCurrentContext,
    /// The context tells about a reset (see [`robust_or_plain`]).
    robust: bool,
    surface: Surface<WindowSurface>,
    swap_interval: SwapInterval,
}

/// Makes the GL parts for a window that exists already, on the UI thread; for the start and for
/// the second attempt. A window takes one pixel format in its life, so the second attempt passes
/// the configuration of the first one as `known`.
pub fn create_gl_parts(
    window: &Window,
    known: Option<&Config>,
    choices: GlChoices,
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
            let preference = (choices.display)(raw_window_handle);
            // SAFETY: both handles are those of the live window.
            let display = unsafe { Display::new(display_handle, preference) }
                .map_err(|e| format!("GL display: {e}"))?;
            let template = ConfigTemplateBuilder::new()
                .with_alpha_size(choices.alpha_size)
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
    let (context, robust) = robust_or_plain(|robustness| {
        let attrs = ContextAttributesBuilder::new().with_robustness(robustness).build(Some(raw_window_handle));
        // SAFETY: the raw handle is the live window the display was created for.
        unsafe { display.create_context(&config, &attrs) }
    })
    .map_err(|e| format!("GL context: {e}"))?;
    // Without WGL_ARB_create_context glutin makes a plain context and says nothing.
    let robust = robust && display.supported_features().contains(DisplayFeatures::CONTEXT_ROBUSTNESS);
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
        robust,
        surface,
        swap_interval: choices.swap_interval,
    };
    Ok((parts, config))
}

/// The configuration with the fewest samples, the first of equals. Uno's legacy ChoosePixelFormat
/// never returns a multisample format (Win32GraphicsContext.cs:91-131); Skia rejects a GL_SAMPLES
/// above its RGBA8 max (G-03-1).
fn pick_config<C>(configs: impl Iterator<Item = C>, samples: impl Fn(&C) -> u8) -> Option<C> {
    configs.min_by_key(samples)
}

/// A context that tells about a reset of the graphics driver (`true`), or the plain one where the
/// driver refuses that. A plain context always answers "no reset" (D-05).
fn robust_or_plain<C, E: std::fmt::Display>(
    create: impl Fn(Robustness) -> Result<C, E>,
) -> Result<(C, bool), E> {
    match create(Robustness::RobustLoseContextOnReset) {
        Ok(context) => Ok((context, true)),
        Err(error) => {
            eprintln!("no robust GL context ({error}); a reset of the graphics driver stays unseen");
            create(Robustness::NotRobust).map(|context| (context, false))
        }
    }
}

type ResetStatus = unsafe extern "system" fn() -> u32;

/// One function, `GLenum (void)`, under the names of GL 4.5 and of the three robustness extensions.
const RESET_STATUS_NAMES: [&CStr; 4] = [
    c"glGetGraphicsResetStatus",
    c"glGetGraphicsResetStatusARB",
    c"glGetGraphicsResetStatusKHR",
    c"glGetGraphicsResetStatusEXT",
];

/// The first name that `lookup` finds, with its address. For a name that it does not know,
/// `wglGetProcAddress` answers null and with some drivers 1, 2, 3 or -1, which glutin hands on.
fn first_address<'a>(
    names: &[&'a CStr],
    lookup: impl Fn(&CStr) -> *const c_void,
) -> Option<(&'a CStr, *const c_void)> {
    names.iter().map(|&name| (name, lookup(name))).find(|found| !(-1..=3).contains(&(found.1 as isize)))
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

type GetError = unsafe extern "system" fn() -> u32;

thread_local! {
    /// `glGetError` of the driver, for the context of this render thread.
    static GET_ERROR: Cell<Option<GetError>> = const { Cell::new(None) };
}

/// `glGetError` as Skia gets it. Skia reads the errors until there is none, but after a reset a
/// robust context may answer `GL_CONTEXT_LOST` for good: that is "no error" here, or the window
/// would stand still. The loss itself comes from [`RenderTarget::reset_status`].
unsafe extern "system" fn get_error() -> u32 {
    const GL_CONTEXT_LOST: u32 = 0x0507;
    // SAFETY: loaded for the context that is current on this thread, as for each call of Skia.
    let error = GET_ERROR.get().map_or(0, |ask| unsafe { ask() });
    if error == GL_CONTEXT_LOST { 0 } else { error }
}

/// What Skia gets for `name`: what the driver has there, but [`get_error`] for `glGetError`.
fn proc_for_skia(name: &CStr, address: *const c_void) -> *const c_void {
    if name != c"glGetError" || address.is_null() {
        return address;
    }
    // SAFETY: the address of `GLenum glGetError(void)`.
    GET_ERROR.set(Some(unsafe { std::mem::transmute::<*const c_void, GetError>(address) }));
    get_error as GetError as *const c_void
}

extern "C" fn gl_proc(name: *const c_char, ctx: *mut c_void) -> *const c_void {
    if name.is_null() || ctx.is_null() {
        return std::ptr::null();
    }
    // SAFETY: ctx is the Display pointer kept alive by `GlSurface::_display`.
    let display = unsafe { &*(ctx as *const Display) };
    // SAFETY: name is a NUL-terminated C string supplied by Skia.
    let name = unsafe { CStr::from_ptr(name) };
    proc_for_skia(name, display.get_proc_address(name))
}

/// The render thread owns the current GL context, window surface and Ganesh direct context.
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
    /// Of `context`, and good for this one only, with its name. `None`: nobody to ask.
    reset_status: Option<(&'static CStr, ResetStatus)>,
}

impl GlSurface {
    pub fn new(parts: GlWindowParts) -> Result<Self, String> {
        let GlWindowParts {
            display,
            context,
            robust,
            surface,
            swap_interval,
        } = parts;
        let context = context
            .make_current(&surface)
            .map_err(|e| format!("make GL context current: {e}"))?;
        // Keep the context when the driver lacks swap control and pace after present.
        let pacer = match surface.set_swap_interval(&context, swap_interval) {
            Ok(()) => None,
            Err(error) => {
                eprintln!("set swap interval failed ({error}); pacing by the display");
                Some(RenderPacer::new(true))
            }
        };
        let display = Box::new(display);
        let (framebuffer, samples, stencil_bits) = query_gl_state(&display);
        let found = if robust {
            first_address(&RESET_STATUS_NAMES, |name| display.get_proc_address(name))
        } else {
            None
        };
        // SAFETY: the address belongs to one of the four names, which all have this signature in
        // the GL registry, and was looked up with the context current.
        let reset_status =
            found.map(|(name, it)| (name, unsafe { std::mem::transmute::<*const c_void, ResetStatus>(it) }));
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
            reset_status,
        })
    }

    /// The function that tells about a reset of the graphics driver, for the log.
    pub fn reset_function(&self) -> &'static str {
        self.reset_status.and_then(|(name, _)| name.to_str().ok()).unwrap_or("none")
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

    fn reset_status(&mut self) -> u32 {
        // SAFETY: loaded for `context`, which is current on this thread as long as the target lives.
        let status = self.reset_status.map_or(0, |(_, ask)| unsafe { ask() });
        if status != 0 {
            // The context is dead: Skia must not call into it when the target is dropped.
            self.gl.abandon();
        }
        status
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
    use std::cell::RefCell;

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

    /// A driver that knows the names of `known`, and answers `unknown` for all others.
    fn found(known: &[(&CStr, usize)], unknown: isize) -> Option<(&'static CStr, usize)> {
        let lookup = |name: &CStr| {
            known.iter().find(|it| it.0 == name).map_or(unknown as *const c_void, |it| it.1 as *const c_void)
        };
        first_address(&RESET_STATUS_NAMES, lookup).map(|(name, address)| (name, address as usize))
    }

    #[test]
    fn no_name_of_the_reset_question_is_no_answer() {
        for unknown in [0, 1, 2, 3, -1] {
            assert_eq!(found(&[], unknown), None, "{unknown}");
        }
    }

    #[test]
    fn the_first_name_that_is_found_is_used() {
        let [_, arb, khr, ext] = RESET_STATUS_NAMES;
        for unknown in [0, 1, 2, 3, -1] {
            assert_eq!(found(&[(khr, 0x3000), (arb, 0x2000)], unknown), Some((arb, 0x2000)), "{unknown}");
            assert_eq!(found(&[(ext, 0x4000)], unknown), Some((ext, 0x4000)), "{unknown}");
        }
    }

    thread_local! {
        /// What the driver of a test answers to `glGetError`, for good.
        static ERROR: Cell<u32> = const { Cell::new(0) };
        /// The names that Skia asked for.
        static ASKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    unsafe extern "system" fn error_of_the_driver() -> u32 {
        ERROR.get()
    }

    fn ask(address: *const c_void) -> u32 {
        // SAFETY: the address of one of the two functions of this file with this signature.
        unsafe { std::mem::transmute::<*const c_void, GetError>(address)() }
    }

    #[test]
    fn a_lost_context_is_no_error_for_skia() {
        let of_the_driver = error_of_the_driver as GetError as *const c_void;
        let for_skia = proc_for_skia(c"glGetError", of_the_driver);
        // None, the usual ones, out of memory, and a lost context.
        for (error, expected) in [(0, 0), (0x0500, 0x0500), (0x0502, 0x0502), (0x0505, 0x0505), (0x0507, 0)] {
            ERROR.set(error);
            assert_eq!(ask(for_skia), expected, "{error:#06x}");
        }
        for name in RESET_STATUS_NAMES.into_iter().chain([c"glGetString", c"glGetErrorX", c"GetError"]) {
            assert_eq!(proc_for_skia(name, of_the_driver), of_the_driver, "{name:?}");
        }
        assert!(proc_for_skia(c"glGetError", std::ptr::null()).is_null());
    }

    unsafe extern "system" fn string(name: u32) -> *const c_char {
        // GL_VERSION, or GL_SHADING_LANGUAGE_VERSION and the rest.
        if name == 0x1F02 { c"4.6.0".as_ptr() } else { c"4.60".as_ptr() }
    }

    unsafe extern "system" fn string_at(_: u32, _: u32) -> *const c_char {
        c"GL_ARB_none".as_ptr()
    }

    unsafe extern "system" fn no_integer(_: u32, value: *mut i32) {
        // SAFETY: Skia passes a place for one number.
        unsafe { *value = 0 };
    }

    /// A driver with only the three functions that Skia needs to find out what there is.
    extern "C" fn proc_of_a_poor_driver(name: *const c_char, _: *mut c_void) -> *const c_void {
        // SAFETY: a NUL-terminated name from Skia.
        let name = unsafe { CStr::from_ptr(name) };
        ASKED.with_borrow_mut(|asked| asked.push(name.to_string_lossy().into_owned()));
        match name.to_bytes() {
            b"glGetString" => string as unsafe extern "system" fn(u32) -> *const c_char as *const c_void,
            b"glGetStringi" => string_at as unsafe extern "system" fn(u32, u32) -> *const c_char as *const c_void,
            b"glGetIntegerv" => no_integer as unsafe extern "system" fn(u32, *mut i32) as *const c_void,
            _ => std::ptr::null(),
        }
    }

    /// [`proc_for_skia`] knows one name. A Skia that reads the errors through another one fails here.
    #[test]
    fn skia_asks_for_the_errors_by_one_name() {
        let skia = SkiaDrawingFactory::load_default().expect("load skia");
        assert!(skia.create_gl_target(proc_of_a_poor_driver, std::ptr::null_mut()).is_err());
        let asked = ASKED.take();
        assert!(asked.len() > 100, "{} names", asked.len());
        let errors: Vec<_> = asked.iter().filter(|name| name.contains("Error")).collect();
        assert_eq!(errors, ["glGetError"]);
    }

    #[test]
    fn a_driver_that_refuses_a_robust_context_gives_a_plain_one() {
        let refuses = |robustness| match robustness {
            Robustness::NotRobust => Ok("plain"),
            _ => Err("not supported"),
        };
        assert_eq!(robust_or_plain(refuses), Ok(("plain", false)));
        assert_eq!(robust_or_plain(Ok::<_, String>), Ok((Robustness::RobustLoseContextOnReset, true)));
        assert_eq!(robust_or_plain(|_| Err::<(), _>("no context")), Err("no context"));
    }
}
