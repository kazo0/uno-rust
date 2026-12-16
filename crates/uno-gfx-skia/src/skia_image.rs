//! `SkiaImage`: an `sk_image_t` handle behind `Image` (LAYT-09).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaImage.cs

use std::any::Any;
use std::ptr::null_mut;
use std::sync::Arc;

use uno_gfx::{GfxError, Image};
use uno_skia_sys as sys;

use crate::skia_handles::{nn, SkiaLibrary};

pub(crate) struct SkiaImage {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_image_t,
}

/// The image info Uno's decoder and readback use: BGRA8888 premultiplied.
pub(crate) fn bgra_premul_info(width: i32, height: i32) -> sys::sk_imageinfo_t {
    sys::sk_imageinfo_t {
        colorspace: null_mut(),
        width,
        height,
        colorType: sys::sk_colortype_t_BGRA_8888_SK_COLORTYPE,
        alphaType: sys::sk_alphatype_t_PREMUL_SK_ALPHATYPE,
    }
}

impl SkiaImage {
    /// Copies BGRA8888 premultiplied pixels into a new raster `sk_image_t`.
    pub(crate) fn from_pixels(
        lib: &Arc<SkiaLibrary>,
        pixels: &[u8],
        width: i32,
        height: i32,
    ) -> Result<Self, GfxError> {
        let info = bgra_premul_info(width, height);
        let row_bytes = width.max(0) as usize * 4;
        // SAFETY: info is valid and pixels covers height * row_bytes; Skia copies the pixels.
        let raw = nn(
            unsafe {
                lib.sk
                    .sk_image_new_raster_copy(&info, pixels.as_ptr().cast(), row_bytes)
            },
            "sk_image_new_raster_copy",
        )?;
        Ok(Self {
            lib: Arc::clone(lib),
            raw,
        })
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_image_t {
        self.raw
    }

    /// Copies this image's pixels into `dst` as BGRA8888 premultiplied, tightly packed.
    pub(crate) fn read_pixels_into(&self, dst: &mut [u8]) {
        let width = self.width() as i32;
        let height = self.height() as i32;
        if width <= 0 || height <= 0 {
            return;
        }
        let row_bytes = width as usize * 4;
        if dst.len() < row_bytes * height as usize {
            return;
        }
        let info = bgra_premul_info(width, height);
        // SAFETY: image is live; dst covers the full image.
        unsafe {
            self.lib.sk.sk_image_read_pixels(
                self.raw,
                &info,
                dst.as_mut_ptr().cast(),
                row_bytes,
                0,
                0,
                sys::sk_image_caching_hint_t_ALLOW_SK_IMAGE_CACHING_HINT,
            );
        }
    }
}

impl Image for SkiaImage {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn width(&self) -> u32 {
        // SAFETY: image is live.
        unsafe { self.lib.sk.sk_image_get_width(self.raw).max(0) as u32 }
    }

    fn height(&self) -> u32 {
        // SAFETY: image is live.
        unsafe { self.lib.sk.sk_image_get_height(self.raw).max(0) as u32 }
    }

    fn copy_pixels(&self, destination: &mut [u8]) {
        self.read_pixels_into(destination);
    }
}

impl Drop for SkiaImage {
    fn drop(&mut self) {
        // SAFETY: raw is an owned image reference; unref once on drop.
        unsafe { self.lib.sk.sk_image_unref(self.raw) };
    }
}
