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
    /// A target in the native 32-bit order of the library. In the other order Skia blends with other
    /// rounding. The readouts name the order they want. Uno: `SKImageInfo.PlatformColorType` in
    /// SkiaDrawingFactory.cs:253.
    pub(crate) fn new(lib: Arc<SkiaLibrary>, width: u32, height: u32) -> Result<Self, GfxError> {
        // The browser keeps BGRA, although its native order is RGBA: its reference pictures were drawn
        // in BGRA, and in RGBA 3 of the 65 software pages differ from them by more than the policy
        // allows. Decided by the owner on 2026-12-30 (12-10-SUMMARY.md).
        let color_type = if cfg!(target_os = "emscripten") {
            sys::sk_colortype_t_BGRA_8888_SK_COLORTYPE
        } else {
            // SAFETY: takes nothing and returns a constant of the library.
            unsafe { lib.sk.sk_colortype_get_default_8888() }
        };
        Self::with_color_type(lib, width, height, color_type)
    }

    fn with_color_type(
        lib: Arc<SkiaLibrary>,
        width: u32,
        height: u32,
        color_type: sys::sk_colortype_t,
    ) -> Result<Self, GfxError> {
        let info = sys::sk_imageinfo_t {
            colorspace: null_mut(),
            width: width as i32,
            height: height as i32,
            colorType: color_type,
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

#[cfg(all(test, not(target_os = "emscripten")))]
mod tests {
    use uno_gfx::{ImageEncoderDecoder, RectF};

    use super::*;
    use crate::skia_image_decoder::SkiaImageDecoder;

    const BGRA: sys::sk_colortype_t = sys::sk_colortype_t_BGRA_8888_SK_COLORTYPE;
    const RGBA: sys::sk_colortype_t = sys::sk_colortype_t_RGBA_8888_SK_COLORTYPE;

    fn library() -> Arc<SkiaLibrary> {
        let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
        SkiaLibrary::load(path).expect("libSkiaSharp loads")
    }

    /// The colour type of the surface itself, from its own pixels.
    fn surface_color_type(target: &SkiaSoftwareTarget) -> sys::sk_colortype_t {
        let pixmap = SkPixmap::new(&target.lib).expect("pixmap");
        // SAFETY: surface and pixmap are live; info is a plain struct that the call fills.
        unsafe {
            assert!(target.lib.sk.sk_surface_peek_pixels(target.surface.raw(), pixmap.raw()));
            let mut info: sys::sk_imageinfo_t = std::mem::zeroed();
            target.lib.sk.sk_pixmap_get_info(pixmap.raw(), &mut info);
            info.colorType
        }
    }

    /// No caller can tell the order of the surface: both give the same bytes in every readout.
    /// Only colours of 0 and 255 on whole pixels, which are exact in both blending paths of Skia.
    #[test]
    fn readouts_do_not_depend_on_the_surface_order() {
        let lib = library();
        let decoder = SkiaImageDecoder::new(Arc::clone(&lib));
        let pngs = [BGRA, RGBA].map(|color_type| {
            let mut target = SkiaSoftwareTarget::with_color_type(Arc::clone(&lib), 2, 1, color_type)
                .expect("target");
            assert_eq!(surface_color_type(&target), color_type, "colour type of the surface");

            target.session().clear(0x80FF_0000);
            let second = RectF { x: 1.0, y: 0.0, width: 1.0, height: 1.0 };
            target.session().draw_rect_color(&second, 0xFFFF_8000);

            let bgra_premul = [0, 0, 128, 128, 0, 128, 255, 255];
            assert_eq!(target.read_pixels(), [255, 0, 0, 128, 255, 128, 0, 255], "read_pixels, type {color_type}");
            assert_eq!(target.read_pixels_bgra_premul(), bgra_premul, "read_pixels_bgra_premul, type {color_type}");

            let png = target.encode_png().expect("PNG");
            let mut decoded = [0u8; 8];
            decoder.decode(&png).expect("the PNG decodes").first_picture().expect("picture").copy_pixels(&mut decoded);
            assert_eq!(decoded, bgra_premul, "decoded PNG, type {color_type}");
            png
        });
        assert_eq!(pngs[0], pngs[1], "both types give the same PNG bytes");
    }

    #[test]
    fn target_has_the_native_order_of_the_library() {
        let target = SkiaSoftwareTarget::new(library(), 1, 1).expect("target");
        let native = if cfg!(target_os = "macos") { RGBA } else { BGRA };
        assert_eq!(surface_color_type(&target), native);
    }
}
