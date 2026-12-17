//! `SkiaGlTarget`: a Ganesh GL direct context with the default framebuffer wrapped as an
//! `sk_surface_t` (APP-03, D-05).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaDrawingFactory.cs

use std::ffi::{c_char, c_void};
use std::ptr::{null, null_mut};
use std::sync::Arc;

use uno_gfx::{DrawingSession, GetProcAddressFn, GfxError, GlRenderTarget};
use uno_skia_sys as sys;

use crate::skia_drawing_session::SkiaDrawingSession;
use crate::skia_handles::{SkSurface, SkiaLibrary, encode_png_rgba, nn};

struct ProcLoader {
    get_proc: GetProcAddressFn,
    ctx: *mut c_void,
}

unsafe extern "C" fn gl_get_proc_trampoline(
    ctx: *mut c_void,
    name: *const c_char,
) -> sys::gr_gl_func_ptr {
    if ctx.is_null() {
        return None;
    }
    // SAFETY: ctx points to the ProcLoader kept alive by `SkiaGlTarget::new` for this call.
    let loader = unsafe { &*(ctx as *const ProcLoader) };
    let pointer = (loader.get_proc)(name, loader.ctx);
    if pointer.is_null() {
        None
    } else {
        // SAFETY: a GL proc address is an opaque function pointer Skia casts back to its type.
        Some(unsafe { std::mem::transmute::<*const c_void, unsafe extern "C" fn()>(pointer) })
    }
}

/// Clamps a framebuffer's GL_SAMPLES to Skia's max for RGBA8, floored at 0.
/// Uno `SkiaDrawingFactory.cs:211-214`: an unclamped count makes surface creation return
/// null instead of quietly downgrading MSAA.
fn clamp_sample_count(samples: i32, max: i32) -> i32 {
    samples.min(max).max(0)
}

/// GPU state for one GL context. `!Send`: created on and owned by the render thread (PITFALLS 11).
pub struct SkiaGlTarget {
    lib: Arc<SkiaLibrary>,
    context: *mut sys::gr_direct_context_t,
    surface: Option<SkSurface>,
    session: Option<SkiaDrawingSession>,
    width: u32,
    height: u32,
}

impl SkiaGlTarget {
    pub(crate) fn new(
        lib: Arc<SkiaLibrary>,
        get_proc: GetProcAddressFn,
        ctx: *mut c_void,
    ) -> Result<Self, GfxError> {
        let mut loader = ProcLoader { get_proc, ctx };
        let loader_ptr = &mut loader as *mut ProcLoader as *mut c_void;
        // SAFETY: loader_ptr is valid for the call; the assembled interface copies the pointers.
        let interface = unsafe {
            lib.sk.gr_glinterface_assemble_gl_interface(loader_ptr, Some(gl_get_proc_trampoline))
        };
        if interface.is_null() {
            return Err(GfxError::NullHandle("gr_glinterface_assemble_gl_interface"));
        }
        // SAFETY: interface is a live owned reference.
        if !unsafe { lib.sk.gr_glinterface_validate(interface) } {
            // SAFETY: release the reference we own.
            unsafe { lib.sk.gr_glinterface_unref(interface) };
            return Err(GfxError::NullHandle("gr_glinterface_validate"));
        }
        // SAFETY: interface is live; the C API's make_gl takes its own reference (sk_ref_sp).
        let context = unsafe { lib.sk.gr_direct_context_make_gl(interface) };
        // SAFETY: drop our reference; the context holds its own.
        unsafe { lib.sk.gr_glinterface_unref(interface) };
        let context = nn(context, "gr_direct_context_make_gl")?;
        Ok(Self {
            lib,
            context,
            surface: None,
            session: None,
            width: 0,
            height: 0,
        })
    }

    /// Reads the current GL surface back and encodes it as PNG (before swap).
    pub fn encode_png(&self) -> Result<Vec<u8>, GfxError> {
        let surface = self
            .surface
            .as_ref()
            .ok_or(GfxError::NullHandle("sk_surface"))?;
        let (width, height) = (self.width, self.height);
        let mut pixels = vec![0u8; width as usize * height as usize * 4];
        let mut info = sys::sk_imageinfo_t {
            colorspace: null_mut(),
            width: width as i32,
            height: height as i32,
            colorType: sys::sk_colortype_t_RGBA_8888_SK_COLORTYPE,
            alphaType: sys::sk_alphatype_t_UNPREMUL_SK_ALPHATYPE,
        };
        // SAFETY: surface is live; pixels matches info's dimensions and row stride.
        let ok = unsafe {
            self.lib.sk.sk_surface_read_pixels(
                surface.raw(),
                &mut info,
                pixels.as_mut_ptr().cast(),
                width as usize * 4,
                0,
                0,
            )
        };
        if !ok {
            return Err(GfxError::PngEncode);
        }
        encode_png_rgba(&self.lib, width, height, &pixels)
    }
}

impl GlRenderTarget for SkiaGlTarget {
    fn begin(
        &mut self,
        width: u32,
        height: u32,
        framebuffer: u32,
        samples: i32,
        stencil_bits: i32,
    ) -> Result<&mut dyn DrawingSession, GfxError> {
        if width == 0 || height == 0 {
            return Err(GfxError::InvalidTargetSize { width, height });
        }
        // Wrap the framebuffer fresh each frame; the GR context is cached for its lifetime.
        self.surface = None;
        self.session = None;
        // SAFETY: context is the live direct context owned by this target.
        let max_samples = unsafe {
            self.lib
                .sk
                .gr_recording_context_get_max_surface_sample_count_for_color_type(
                    self.context as *mut sys::gr_recording_context_t,
                    sys::sk_colortype_t_RGBA_8888_SK_COLORTYPE,
                )
        };
        let samples = clamp_sample_count(samples, max_samples);
        let info = sys::gr_gl_framebufferinfo_t {
            fFBOID: framebuffer,
            // GL_RGBA8 (Uno `ToGlSizedFormat` for Rgba8888).
            fFormat: 0x8058,
            fProtected: false,
        };
        // SAFETY: info is a valid framebuffer description for the current GL context.
        let backend = unsafe {
            self.lib.sk.gr_backendrendertarget_new_gl(
                width as i32,
                height as i32,
                samples,
                stencil_bits,
                &info,
            )
        };
        let backend = nn(backend, "gr_backendrendertarget_new_gl")?;
        // SAFETY: context and backend are live; WrapBackendRenderTarget copies the backend struct.
        let raw = unsafe {
            self.lib.sk.sk_surface_new_backend_render_target(
                self.context as *mut sys::gr_recording_context_t,
                backend,
                sys::gr_surfaceorigin_t_BOTTOM_LEFT_GR_SURFACE_ORIGIN,
                sys::sk_colortype_t_RGBA_8888_SK_COLORTYPE,
                null_mut(),
                null(),
            )
        };
        // SAFETY: backend is ours and no longer needed after wrapping.
        unsafe { self.lib.sk.gr_backendrendertarget_delete(backend) };
        let surface = SkSurface::from_raw(&self.lib, raw)?;
        let canvas = surface.canvas()?;
        self.surface = Some(surface);
        self.session = Some(SkiaDrawingSession::new(Arc::clone(&self.lib), canvas));
        self.width = width;
        self.height = height;
        Ok(self.session.as_mut().expect("session"))
    }

    fn flush(&mut self) {
        // SAFETY: context is live; syncCpu=false submits without waiting for the CPU.
        unsafe {
            self.lib.sk.gr_direct_context_flush_and_submit(self.context, false);
        }
    }
}

impl Drop for SkiaGlTarget {
    fn drop(&mut self) {
        self.session = None;
        self.surface = None;
        // SAFETY: context is a live owned direct context; release GPU resources, then drop our ref.
        unsafe {
            self.lib.sk.gr_direct_context_release_resources_and_abandon_context(self.context);
            self.lib.sk.gr_recording_context_unref(
                self.context as *mut sys::gr_recording_context_t
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_msaa_framebuffer_stays_zero() {
        assert_eq!(clamp_sample_count(0, 4), 0);
    }

    #[test]
    fn sample_count_above_skia_max_is_clamped() {
        assert_eq!(clamp_sample_count(16, 4), 4);
    }

    #[test]
    fn supported_sample_count_passes_through() {
        assert_eq!(clamp_sample_count(4, 8), 4);
    }

    #[test]
    fn unrenderable_format_wraps_without_msaa() {
        assert_eq!(clamp_sample_count(8, 0), 0);
    }
}
