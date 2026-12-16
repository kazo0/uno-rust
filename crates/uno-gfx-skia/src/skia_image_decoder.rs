//! `SkiaImageDecoder`: image decode through libSkiaSharp's `sk_codec` with header-first size and
//! frame-count caps (LAYT-09, T-03-09).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaImageDecoder.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaImageDecoderBackend.cs

use std::ffi::OsStr;
use std::ptr::null;
use std::sync::Arc;

use uno_gfx::{check_image_caps, GfxError, Image, ImageEncoderDecoder, ImageFrames};
use uno_skia_sys as sys;

use crate::skia_handles::{encode_pixmap_to_png, SkCodec, SkPixmap, SkiaLibrary};
use crate::skia_image::{bgra_premul_info, SkiaImage};

/// The libSkiaSharp-backed `ImageEncoderDecoder`.
pub struct SkiaImageDecoder {
    lib: Arc<SkiaLibrary>,
}

impl SkiaImageDecoder {
    pub(crate) fn new(lib: Arc<SkiaLibrary>) -> Self {
        Self { lib }
    }

    /// Loads libSkiaSharp from `path` and builds a decoder over it.
    pub fn load(path: impl AsRef<OsStr>) -> Result<Self, GfxError> {
        Ok(Self {
            lib: SkiaLibrary::load(path)?,
        })
    }

    fn open_codec(&self, bytes: &[u8]) -> Result<SkCodec, GfxError> {
        SkCodec::from_bytes(&self.lib, bytes).ok_or(GfxError::Decode)
    }

    /// Reads and validates the header, returning `(width, height, frame_count)`.
    fn read_header(&self, codec: &SkCodec) -> Result<(u32, u32, u32), GfxError> {
        let (width, height) = codec.info_size();
        if width <= 0 || height <= 0 {
            return Err(GfxError::Decode);
        }
        // FrameInfo can be zero for single-frame images; a valid codec always has at least one frame.
        let frames = codec.frame_count().max(1) as u32;
        check_image_caps(width as u32, height as u32, frames)?;
        Ok((width as u32, height as u32, frames))
    }
}

impl ImageEncoderDecoder for SkiaImageDecoder {
    fn decode(&self, bytes: &[u8]) -> Result<ImageFrames, GfxError> {
        let codec = self.open_codec(bytes)?;
        let (width, height, frames) = self.read_header(&codec)?;
        let info = bgra_premul_info(width as i32, height as i32);
        let row_bytes = width as usize * 4;
        let loop_count = {
            let repetition = codec.repetition_count();
            (repetition >= 0).then_some(repetition as u32)
        };

        if frames < 2 {
            // FrameInfo can be zero for single-frame images: one plain GetPixels.
            let mut pixels = vec![0u8; row_bytes * height as usize];
            // SAFETY: codec and pixels are live; a null options pointer decodes frame 0 at native size.
            let result = unsafe {
                self.lib.sk.sk_codec_get_pixels(
                    codec.raw(),
                    &info,
                    pixels.as_mut_ptr().cast(),
                    row_bytes,
                    null(),
                )
            };
            if result != sys::sk_codec_result_t_SUCCESS_SK_CODEC_RESULT
                && result != sys::sk_codec_result_t_INCOMPLETE_INPUT_SK_CODEC_RESULT
            {
                return Err(GfxError::Decode);
            }
            let image = SkiaImage::from_pixels(&self.lib, &pixels, width as i32, height as i32)?;
            return Ok(ImageFrames::new(
                vec![Arc::new(image)],
                vec![0], // Uno SingleFrameDurations
                loop_count,
            ));
        }

        // Animated: decode each frame into one reused buffer, restoring the required reference frame
        // when it is not the immediately preceding one (Uno SkiaImageDecoder.cs:60-113).
        let mut buffer = vec![0u8; row_bytes * height as usize];
        let mut images: Vec<SkiaImage> = Vec::with_capacity(frames as usize);
        let mut durations = Vec::with_capacity(frames as usize);
        for index in 0..frames as i32 {
            let frame_info = codec.frame_info(index).ok_or(GfxError::Decode)?;
            let required_frame = frame_info.fRequiredFrame;
            if required_frame == -1 {
                buffer.fill(0);
            } else if required_frame != index - 1 {
                // The required frame is not the immediately preceding one: restore its pixels.
                buffer.fill(0);
                let previous = images
                    .get(required_frame as usize)
                    .ok_or(GfxError::Decode)?;
                previous.read_pixels_into(&mut buffer);
            }

            let options = sys::sk_codec_options_t {
                fZeroInitialized: sys::sk_codec_zero_initialized_t_NO_SK_CODEC_ZERO_INITIALIZED,
                fSubset: std::ptr::null_mut(),
                fFrameIndex: index,
                fPriorFrame: required_frame,
                fMaxDecodeMemory: 0,
            };
            // SAFETY: codec, info, buffer and options are live for the call.
            let result = unsafe {
                self.lib.sk.sk_codec_get_pixels(
                    codec.raw(),
                    &info,
                    buffer.as_mut_ptr().cast(),
                    row_bytes,
                    &options,
                )
            };
            if result != sys::sk_codec_result_t_SUCCESS_SK_CODEC_RESULT
                && result != sys::sk_codec_result_t_INCOMPLETE_INPUT_SK_CODEC_RESULT
            {
                return Err(GfxError::Decode);
            }

            let image = SkiaImage::from_pixels(&self.lib, &buffer, width as i32, height as i32)?;
            images.push(image);

            // Clamp zero-duration frames to 100 ms (Uno SkiaImageDecoder.cs:94).
            let duration = frame_info.fDuration;
            durations.push(if duration > 0 { duration as u32 } else { 100 });
        }

        Ok(ImageFrames::new(
            images
                .into_iter()
                .map(|image| Arc::new(image) as Arc<dyn Image>)
                .collect(),
            durations,
            loop_count,
        ))
    }

    fn decode_header(&self, bytes: &[u8]) -> Result<(u32, u32, u32), GfxError> {
        let codec = self.open_codec(bytes)?;
        self.read_header(&codec)
    }

    fn encode_png(&self, image: &dyn Image) -> Result<Vec<u8>, GfxError> {
        let Some(skia_image) = image.as_any().downcast_ref::<SkiaImage>() else {
            return Err(GfxError::PngEncode);
        };
        let pixmap = SkPixmap::new(&self.lib)?;
        // SAFETY: image and pixmap are live; peek fills the pixmap with the raster image's pixels.
        let peeked = unsafe {
            self.lib
                .sk
                .sk_image_peek_pixels(skia_image.raw(), pixmap.raw())
        };
        if !peeked {
            return Err(GfxError::PngEncode);
        }
        encode_pixmap_to_png(&self.lib, &pixmap)
    }
}
