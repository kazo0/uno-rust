//! `SkiaSoftwareTarget`: a raster `sk_surface_t` target with pixel readback and PNG encoding.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/ISoftwareRenderTarget.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaPresentSession.cs

use std::ptr::null_mut;
use std::sync::Arc;

use uno_gfx::{DrawingSession, GfxError, SoftwareRenderTarget};
use uno_skia_sys as sys;

use crate::skia_drawing_session::SkiaDrawingSession;
use crate::skia_handles::{
    nn, SkData, SkDynamicMemoryWStream, SkPixmap, SkSurface, SkiaLibrary,
};

pub(crate) struct SkiaSoftwareTarget {
    lib: Arc<SkiaLibrary>,
    surface: SkSurface,
    session: SkiaDrawingSession,
    width: u32,
    height: u32,
}

impl SkiaSoftwareTarget {
    pub(crate) fn new(lib: Arc<SkiaLibrary>, width: u32, height: u32) -> Result<Self, GfxError> {
        let info = sys::sk_imageinfo_t {
            colorspace: null_mut(),
            width: width as i32,
            height: height as i32,
            colorType: sys::sk_colortype_t_BGRA_8888_SK_COLORTYPE,
            alphaType: sys::sk_alphatype_t_PREMUL_SK_ALPHATYPE,
        };
        let surface = SkSurface::new(&lib, &info)?;
        let canvas = surface.canvas()?;
        // SAFETY: canvas is live; clear makes the target transparent (Uno clears offscreen targets).
        unsafe { lib.sk.sk_canvas_clear(canvas, 0) };
        let session = SkiaDrawingSession::new(Arc::clone(&lib), canvas);
        Ok(Self {
            lib,
            surface,
            session,
            width,
            height,
        })
    }

    fn read_as(&self, mut info: sys::sk_imageinfo_t) -> Vec<u8> {
        let mut pixels = vec![0u8; (self.width as usize) * (self.height as usize) * 4];
        // SAFETY: surface is live; pixels matches info's size and row stride.
        let ok = unsafe {
            self.lib.sk.sk_surface_read_pixels(
                self.surface.raw(),
                &mut info,
                pixels.as_mut_ptr().cast(),
                (self.width as usize) * 4,
                0,
                0,
            )
        };
        if ok { pixels } else { Vec::new() }
    }
}

impl SoftwareRenderTarget for SkiaSoftwareTarget {
    fn width(&self) -> u32 {
        self.width
    }

    fn height(&self) -> u32 {
        self.height
    }

    fn session(&mut self) -> &mut dyn DrawingSession {
        &mut self.session
    }

    fn read_pixels(&self) -> Vec<u8> {
        self.read_as(sys::sk_imageinfo_t {
            colorspace: null_mut(),
            width: self.width as i32,
            height: self.height as i32,
            colorType: sys::sk_colortype_t_RGBA_8888_SK_COLORTYPE,
            alphaType: sys::sk_alphatype_t_UNPREMUL_SK_ALPHATYPE,
        })
    }

    fn read_pixels_bgra_premul(&self) -> Vec<u8> {
        self.read_as(crate::skia_image::bgra_premul_info(self.width as i32, self.height as i32))
    }

    fn encode_png(&self) -> Result<Vec<u8>, GfxError> {
        let pixmap = SkPixmap::new(&self.lib)?;
        // SAFETY: surface and pixmap are live.
        let peeked = unsafe { self.lib.sk.sk_surface_peek_pixels(self.surface.raw(), pixmap.raw()) };
        if !peeked {
            return Err(GfxError::PngEncode);
        }
        let stream = SkDynamicMemoryWStream::new(&self.lib)?;
        let options = sys::sk_pngencoder_options_t {
            fFilterFlags: sys::sk_pngencoder_filterflags_t_ALL_SK_PNGENCODER_FILTER_FLAGS,
            fZLibLevel: 6,
            fComments: null_mut(),
            fGainmap: std::ptr::null(),
            fGainmapInfo: std::ptr::null(),
        };
        // SAFETY: stream and pixmap are live; options is a valid options struct.
        let ok = unsafe {
            self.lib.sk.sk_pngencoder_encode(
                stream.raw().cast(),
                pixmap.raw(),
                &options,
            )
        };
        if !ok {
            return Err(GfxError::PngEncode);
        }
        // SAFETY: detach_as_data transfers ownership of the encoded bytes to the returned data.
        let data_raw = unsafe {
            self.lib
                .sk
                .sk_dynamicmemorywstream_detach_as_data(stream.raw())
        };
        let data = nn(data_raw, "sk_dynamicmemorywstream_detach_as_data")?;
        let data = SkData::from_raw(&self.lib, data).ok_or(GfxError::PngEncode)?;
        Ok(data.bytes().to_vec())
    }
}
