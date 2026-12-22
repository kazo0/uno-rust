//! EGL + GLES 3 window surface, and which Skia GL interface constructors accept that context.
use std::ffi::{CStr, c_char, c_int, c_void};

use uno_composition::frame_snapshot::replay;
use uno_element::composition_target;
use uno_gfx::GlRenderTarget;
use uno_gfx_skia::{SkiaDrawingFactory, SkiaGlTarget};
use uno_host_wasm::BrowserHost;

use super::log;

#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetDisplay(id: *mut c_void) -> *mut c_void;
    fn eglInitialize(d: *mut c_void, major: *mut c_int, minor: *mut c_int) -> u32;
    fn eglChooseConfig(d: *mut c_void, attrs: *const c_int, configs: *mut *mut c_void, size: c_int, count: *mut c_int) -> u32;
    fn eglCreateContext(d: *mut c_void, config: *mut c_void, share: *mut c_void, attrs: *const c_int) -> *mut c_void;
    fn eglCreateWindowSurface(d: *mut c_void, config: *mut c_void, window: *mut c_void, attrs: *const c_int) -> *mut c_void;
    fn eglMakeCurrent(d: *mut c_void, draw: *mut c_void, read: *mut c_void, context: *mut c_void) -> u32;
    fn eglSwapBuffers(d: *mut c_void, surface: *mut c_void) -> u32;
    fn eglDestroySurface(d: *mut c_void, surface: *mut c_void) -> u32;
    fn eglDestroyContext(d: *mut c_void, context: *mut c_void) -> u32;
    fn eglGetProcAddress(name: *const c_char) -> *const c_void;
    fn eglGetError() -> c_int;
}
#[link(name = "GLESv2")]
unsafe extern "C" {
    fn glGetString(name: u32) -> *const c_char;
    fn glGetError() -> u32;
}

extern "C" fn resolve(name: *const c_char, _: *mut c_void) -> *const c_void {
    // SAFETY: Skia passes a NUL-terminated GL function name.
    unsafe { eglGetProcAddress(name) }
}

unsafe extern "C" fn sys_resolve(_: *mut c_void, name: *const c_char) -> uno_skia_sys::gr_gl_func_ptr {
    // SAFETY: a GL proc address is an opaque function pointer Skia casts back.
    unsafe { std::mem::transmute(eglGetProcAddress(name)) }
}

/// Logs, for each libSkiaSharp constructor, whether it accepts this context.
fn probe_interfaces() {
    let sk = uno_skia_sys::load(std::env::var_os("UNO_SKIA_LIB").unwrap()).unwrap();
    // SAFETY: a context is current; every returned reference is released once.
    unsafe {
        let null = std::ptr::null_mut();
        for (name, interface) in [
            ("create_native", sk.gr_glinterface_create_native_interface()),
            ("assemble_gles", sk.gr_glinterface_assemble_gles_interface(null, Some(sys_resolve))),
            ("assemble_any", sk.gr_glinterface_assemble_interface(null, Some(sys_resolve))),
            ("assemble_gl (used today)", sk.gr_glinterface_assemble_gl_interface(null, Some(sys_resolve))),
        ] {
            let valid = !interface.is_null() && sk.gr_glinterface_validate(interface);
            let context = if valid { sk.gr_direct_context_make_gl(interface) } else { std::ptr::null_mut() };
            log(&format!("GL PROBE {name}: interface={} valid={valid} context={}", !interface.is_null(), !context.is_null()));
            if !context.is_null() {
                sk.gr_direct_context_release_resources_and_abandon_context(context);
                sk.gr_recording_context_unref(context.cast());
            }
            if !interface.is_null() {
                sk.gr_glinterface_unref(interface);
            }
        }
    }
}

pub struct Surface {
    display: *mut c_void,
    surface: *mut c_void,
    context: *mut c_void,
    target: Option<SkiaGlTarget>,
}

impl Surface {
    pub fn create(window: *mut c_void, factory: &SkiaDrawingFactory) -> Result<Surface, String> {
        // SAFETY: standard EGL setup on a live window; attribute lists end with EGL_NONE.
        unsafe {
            let display = eglGetDisplay(std::ptr::null_mut());
            eglInitialize(display, std::ptr::null_mut(), std::ptr::null_mut());
            // RGBA8888, stencil 8, ES3 renderable, window surface.
            let attrs = [0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3026, 8, 0x3040, 0x40, 0x3033, 4, 0x3038];
            let (mut config, mut count) = (std::ptr::null_mut(), 0);
            if eglChooseConfig(display, attrs.as_ptr(), &mut config, 1, &mut count) == 0 || count == 0 {
                return Err(format!("no EGL config {:#x}", eglGetError()));
            }
            let context = eglCreateContext(display, config, std::ptr::null_mut(), [0x3098, 3, 0x3038].as_ptr());
            let surface = eglCreateWindowSurface(display, config, window, [0x3038].as_ptr());
            // From here, dropping `this` frees the EGL objects.
            let mut this = Surface { display, surface, context, target: None };
            if eglMakeCurrent(display, surface, surface, context) == 0 {
                return Err(format!("eglMakeCurrent {:#x}", eglGetError()));
            }
            for name in [0x1F02, 0x1F01] {
                log(&format!("GL {}", CStr::from_ptr(glGetString(name)).to_string_lossy()));
            }
            probe_interfaces();
            this.target = Some(factory.create_gl_target(resolve, std::ptr::null_mut()).map_err(|e| e.to_string())?);
            log(&format!("GL target ready ({})", this.target.as_ref().unwrap().interface()));
            Ok(this)
        }
    }

    pub fn draw(&mut self, host: &mut BrowserHost) -> Result<(), String> {
        let now = host.clock_ns();
        let snapshot = composition_target::frame(host.content_root(), host.drawing_factory(), now).map_err(|e| e.to_string())?;
        let scale = host.content_root().rasterization_scale();
        let size = host.content_root().size();
        let (w, h) = ((size.width * scale).round() as u32, (size.height * scale).round() as u32);
        let target = self.target.as_mut().ok_or("no target")?;
        let session = target.begin(w, h, 0, 0, 8).map_err(|e| e.to_string())?;
        session.clear(0xFFFF_FFFF);
        replay(&snapshot, session);
        target.flush();
        // SAFETY: the surface and context are current on this thread.
        unsafe {
            let error = glGetError();
            if error != 0 {
                log(&format!("GL ERROR {error:#x}"));
            }
            if eglSwapBuffers(self.display, self.surface) == 0 {
                return Err(format!("eglSwapBuffers {:#x}", eglGetError()));
            }
        }
        Ok(())
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        self.target = None; // while the context is still current
        // SAFETY: all three are ours and unused after this.
        unsafe {
            eglMakeCurrent(self.display, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
            eglDestroySurface(self.display, self.surface);
            eglDestroyContext(self.display, self.context);
        }
    }
}
